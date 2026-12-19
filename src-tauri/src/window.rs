//! The window: commands the UI may call, and the live data feed.

use crate::analysis::{self, while_ticking};
use crate::applog::{self, Trigger};
use crate::cleaner::run::{self as clean, Cleaner};
use crate::cli::ElevatedAction;
use crate::elevation::{self, Outcome, StartupSwitch};
use crate::health::{self, Details};
use crate::monitor::Monitor;
use crate::notify;
use crate::optimize;
use crate::paths::{AppPaths, Os};
use crate::platform::{self, Capabilities};
use crate::processes::{self, Report, Target, Watch};
use crate::scan::{Progress, Summary};
use crate::schedule::{self, Schedule};
use crate::settings::{self, Settings};
use crate::startup;
use crate::storage;
use crate::virus;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

const FEED_EVERY: Duration = Duration::from_secs(2);

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    admin: bool,
    capabilities: Capabilities,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cleanable {
    finished_at: String,
    bytes: u64,
    /// A part could not be read. Files from before 1.0.1 do not say.
    #[serde(default)]
    at_least: bool,
}

fn paths() -> Result<AppPaths, String> {
    AppPaths::from_env().map_err(|e| format!("{} is not set", e.0))
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        admin: platform::is_admin(),
        capabilities: platform::capabilities(),
    }
}

#[tauri::command]
fn get_settings() -> Settings {
    paths().map(|p| settings::load(&p.settings_file())).unwrap_or_default()
}

#[tauri::command]
fn save_settings(settings: Settings) -> Result<(), String> {
    settings::save(&paths()?.settings_file(), &settings).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn system_details() -> Details {
    health::details()
}

#[tauri::command]
fn last_cleanable() -> Option<Cleanable> {
    storage::read_json(&paths().ok()?.last_measure_file())
}

/// The sum for the overview: everything that "select all" covers.
fn remember_cleanable(items: &[clean::Item]) -> Result<Cleanable, String> {
    let (bytes, at_least) = clean::total(items);
    let result = Cleanable { bytes, at_least, finished_at: chrono::Local::now().to_rfc3339() };
    storage::write_json(&paths()?.last_measure_file(), &result).map_err(|e| e.to_string())?;
    Ok(result)
}

#[tauri::command(async)]
fn measure_cleanable() -> Result<Cleanable, String> {
    remember_cleanable(&Cleaner::for_this_computer()?.list())
}

#[tauri::command(async)]
fn clean_items() -> Result<Vec<clean::Item>, String> {
    let items = Cleaner::for_this_computer()?.list();
    let _ = remember_cleanable(&items);
    Ok(items)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CleanReport {
    targets: Vec<clean::Outcome>,
    /// The admin prompt was declined, so its targets were left alone.
    admin_cancelled: bool,
}

/// Admin targets go first, while the user is still looking at the prompt.
#[tauri::command(async)]
fn clean(ids: Vec<String>, app: AppHandle) -> Result<CleanReport, String> {
    let cleaner = Cleaner::for_this_computer()?;
    let (mut own, mut admin) = cleaner.split(&ids)?;
    if platform::is_admin() {
        own.append(&mut admin);
    }
    let tasks = app.state::<Tasks>();
    let progress = tasks.cleaning.start().ok_or("a clean-up is already running")?;
    // Each side counts for itself; the page sees the sum.
    let as_admin = Progress::default();
    let started = Instant::now();
    let tell = || {
        if progress.is_cancelled() {
            as_admin.cancel();
        }
        let (a, b) = (progress.snapshot(), as_admin.snapshot());
        let seconds = started.elapsed().as_secs();
        let _ = app.emit("cleaning", json!({ "files": a.0 + b.0, "bytes": a.1 + b.1, "seconds": seconds }));
    };
    let report = while_ticking(Duration::from_millis(300), tell, || {
        let mut targets = vec![];
        let mut admin_cancelled = false;
        if !admin.is_empty() {
            let all = |status, detail: Option<String>| {
                admin.iter().map(|id| clean::Outcome::unchanged(id, status, detail.clone())).collect()
            };
            targets = match as_admin_with::<Vec<clean::Outcome>>(ElevatedAction::Clean, json!(admin), &as_admin) {
                Answer::Done { result } => result,
                Answer::Failed { detail } => all(clean::Status::Failed, Some(detail)),
                Answer::Cancelled | Answer::Denied => {
                    admin_cancelled = true;
                    all(clean::Status::Cancelled, None)
                }
            };
        }
        // The ids were checked by split, so this cannot fail any more.
        targets.extend(cleaner.run(&own, &progress).unwrap_or_default());
        CleanReport { targets, admin_cancelled }
    });
    tasks.cleaning.finish();
    log("clean", json!(report));
    Ok(report)
}

#[tauri::command]
fn cancel_clean(tasks: State<Tasks>) {
    tasks.cleaning.stop();
}

fn is_seen(window: &WebviewWindow) -> bool {
    window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false)
}

/// Samples are only taken while someone can see them.
fn feed(app: AppHandle) {
    let Ok(mut monitor) = Monitor::new() else { return };
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    while let Some(window) = app.get_webview_window("main") {
        if is_seen(&window) && window.emit("sample", monitor.sample()).is_err() {
            return;
        }
        std::thread::sleep(FEED_EVERY);
    }
}

/// Counts up whenever the process page opens or closes. A feed ends once its own
/// turn is over, so closing and reopening quickly never leaves two running.
#[derive(Default)]
struct WatchProcesses(AtomicU64);

#[tauri::command]
fn watch_processes(on: bool, app: AppHandle, state: State<WatchProcesses>) {
    let turn = state.0.fetch_add(1, Ordering::SeqCst) + 1;
    if on {
        std::thread::spawn(move || process_feed(app, turn));
    }
}

fn process_feed(app: AppHandle, turn: u64) {
    let mut watch = Watch::new();
    std::thread::sleep(Duration::from_millis(500));
    while let Some(window) = app.get_webview_window("main") {
        if app.state::<WatchProcesses>().0.load(Ordering::SeqCst) != turn {
            return;
        }
        if is_seen(&window) && window.emit("processes", watch.sample()).is_err() {
            return;
        }
        std::thread::sleep(FEED_EVERY);
    }
}

/// How an action ended that may need admin rights.
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
enum Answer<T> {
    Done { result: T },
    Denied,
    Cancelled,
    Failed { detail: String },
}

fn as_admin<T: DeserializeOwned>(action: ElevatedAction, payload: Value) -> Answer<T> {
    as_admin_with(action, payload, &Progress::default())
}

fn as_admin_with<T: DeserializeOwned>(action: ElevatedAction, payload: Value, progress: &Progress) -> Answer<T> {
    let data = match paths() {
        Ok(paths) => paths.data_dir,
        Err(detail) => return Answer::Failed { detail },
    };
    match elevation::run_as_admin_with(&data, action, &payload, progress) {
        Outcome::Done(value) => match serde_json::from_value(value) {
            Ok(result) => Answer::Done { result },
            Err(e) => Answer::Failed { detail: e.to_string() },
        },
        Outcome::Cancelled => Answer::Cancelled,
        Outcome::Failed(detail) => Answer::Failed { detail },
    }
}

/// A log that cannot be written never stops the action itself.
fn log(kind: &str, data: Value) {
    if let Ok(paths) = paths() {
        let _ = applog::append(&paths.logs_dir(), chrono::Local::now(), kind, Trigger::Manual, data);
    }
}

#[tauri::command(async)]
fn end_processes(name: String, targets: Vec<Target>, admin: bool) -> Answer<Report> {
    let answer = if admin {
        as_admin(ElevatedAction::EndProcesses, json!(targets))
    } else {
        Answer::Done { result: processes::end(&targets) }
    };
    log("end-processes", json!({ "name": name, "admin": admin, "answer": answer }));
    answer
}

#[tauri::command(async)]
fn startup_items() -> Vec<startup::Item> {
    startup::list()
}

#[tauri::command(async)]
fn set_startup(id: String, enabled: bool, admin: bool) -> Answer<()> {
    let answer = if admin {
        as_admin(ElevatedAction::StartupSet, json!(StartupSwitch { id: id.clone(), enabled }))
    } else {
        match startup::set(&id, enabled) {
            Ok(()) => Answer::Done { result: () },
            Err(startup::SetError::Denied) => Answer::Denied,
            Err(e) => Answer::Failed { detail: e.to_string() },
        }
    };
    log("startup-set", json!({ "id": id, "enabled": enabled, "admin": admin, "answer": answer }));
    answer
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum MacSettings {
    /// General > Login Items
    LoginItems,
    /// Privacy & Security > Full Disk Access
    FullDiskAccess,
}

#[tauri::command]
fn open_mac_settings(page: MacSettings) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("macOS only".into());
    }
    let url = match page {
        MacSettings::LoginItems => "x-apple.systempreferences:com.apple.LoginItems-Settings.extension",
        MacSettings::FullDiskAccess => "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
    };
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// A long action that can be stopped. One at a time.
#[derive(Default)]
struct Task(Mutex<Option<Arc<Progress>>>);

#[derive(Default)]
struct Tasks {
    analysis: Task,
    cleaning: Task,
    virus: Task,
    optimize: Task,
}

impl Task {
    fn start(&self) -> Option<Arc<Progress>> {
        let mut slot = self.0.lock().unwrap();
        if slot.is_some() {
            return None;
        }
        Some(slot.insert(Arc::default()).clone())
    }

    fn stop(&self) -> bool {
        self.0.lock().unwrap().as_ref().map(|p| p.cancel()).is_some()
    }

    fn finish(&self) {
        *self.0.lock().unwrap() = None;
    }

    fn is_running(&self) -> bool {
        self.0.lock().unwrap().is_some()
    }
}

#[tauri::command(async)]
fn analyze(mount: String, admin: bool, app: AppHandle) -> Answer<analysis::Report> {
    let tasks = app.state::<Tasks>();
    let Some(progress) = tasks.analysis.start() else {
        return Answer::Failed { detail: "an analysis is already running".into() };
    };
    let started = Instant::now();
    let request = analysis::Request { mount };
    let tell = || {
        let (folders, bytes) = progress.snapshot();
        let seconds = started.elapsed().as_secs();
        let _ = app.emit("analysis", json!({ "folders": folders, "bytes": bytes, "seconds": seconds }));
    };
    let answer = while_ticking(Duration::from_millis(500), tell, || {
        if admin {
            as_admin_with(ElevatedAction::Analyze, json!(request), &progress)
        } else {
            match analysis::run(&request, &progress) {
                Ok(result) => Answer::Done { result },
                Err(detail) => Answer::Failed { detail },
            }
        }
    });
    tasks.analysis.finish();
    let answer = if progress.is_cancelled() { Answer::Cancelled } else { answer };

    let outcome = match &answer {
        Answer::Done { result } => {
            if let Ok(paths) = paths() {
                let _ = result.summary.save(&paths.last_scan_file());
            }
            json!({ "status": "done", "bytes": result.summary.counted, "seconds": result.seconds.round() })
        }
        Answer::Failed { detail } => json!({ "status": "failed", "detail": detail }),
        _ => json!({ "status": "cancelled" }),
    };
    log("analyze", json!({ "mount": request.mount, "admin": admin, "answer": outcome }));
    answer
}

#[tauri::command]
fn cancel_analysis(tasks: State<Tasks>) {
    tasks.analysis.stop();
}

#[tauri::command]
fn last_analysis() -> Option<Summary> {
    Summary::load(&paths().ok()?.last_scan_file())
}

/// The system's own folder dialog, opened at Downloads.
#[tauri::command(async)]
fn pick_folder(window: WebviewWindow) -> Option<String> {
    let mut dialog = window.dialog().file().set_parent(&window);
    if let Some(folder) = virus::downloads() {
        dialog = dialog.set_directory(folder);
    }
    Some(dialog.blocking_pick_folder()?.into_path().ok()?.to_string_lossy().into_owned())
}

#[tauri::command(async)]
fn scan_virus(request: virus::Request, app: AppHandle) -> Answer<virus::Report> {
    let tasks = app.state::<Tasks>();
    let Some(progress) = tasks.virus.start() else {
        return Answer::Failed { detail: "a scan is already running".into() };
    };
    let started = Instant::now();
    let tell = || {
        let seconds = started.elapsed().as_secs();
        let _ = app.emit("virus", json!({ "files": progress.snapshot().0, "seconds": seconds }));
    };
    let outcome = while_ticking(Duration::from_millis(500), tell, || virus::scan(&request, &progress));
    tasks.virus.finish();
    let cancelled = progress.is_cancelled();
    log(virus::clamav::KIND, virus::log_entry(&request, &outcome, cancelled, started.elapsed().as_secs()));
    match outcome {
        _ if cancelled => Answer::Cancelled,
        Ok(result) => Answer::Done { result },
        Err(detail) => Answer::Failed { detail },
    }
}

#[tauri::command]
fn cancel_virus(tasks: State<Tasks>) {
    tasks.virus.stop();
}

#[tauri::command(async)]
fn virus_history() -> Result<Vec<virus::Threat>, String> {
    virus::history(&paths()?)
}

#[tauri::command(async)]
fn update_definitions() -> Answer<()> {
    let answer = if Os::current() == Os::Linux && !platform::is_admin() {
        as_admin(ElevatedAction::UpdateDefinitions, Value::Null)
    } else {
        match virus::update() {
            Ok(()) => Answer::Done { result: () },
            Err(detail) => Answer::Failed { detail },
        }
    };
    log("update-definitions", json!({ "answer": answer }));
    answer
}

/// The computer restarts right after this succeeds; the page has asked first.
#[tauri::command(async)]
fn offline_scan() -> Answer<()> {
    let answer = as_admin(ElevatedAction::OfflineScan, Value::Null);
    log("offline-scan", json!({ "answer": answer }));
    answer
}

#[tauri::command]
fn open_windows_security() -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Windows only".into());
    }
    tauri_plugin_opener::open_url("windowsdefender://threat", None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn clamav_info() -> virus::clamav::Info {
    virus::clamav::info(Os::current())
}

#[tauri::command(async)]
fn optimize_status() -> optimize::Report {
    optimize::status(&paths().map(|p| p.logs_dir()).unwrap_or_default())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Optimized {
    #[serde(flatten)]
    done: optimize::Done,
    /// Free space on the system disk around the action.
    free_before: Option<u64>,
    free_after: Option<u64>,
}

/// Runs to its end: there is no stop, and closing the window does not break it off.
#[tauri::command(async)]
fn optimize(action: optimize::Action, app: AppHandle) -> Answer<Optimized> {
    let tasks = app.state::<Tasks>();
    let Some(progress) = tasks.optimize.start() else {
        return Answer::Failed { detail: "another action is still running".into() };
    };
    let root = format!("{}{}", optimize::system_drive(), if cfg!(windows) { "\\" } else { "" });
    let free = || platform::disk_space(std::path::Path::new(&root)).ok().map(|s| s.free);
    let free_before = free();
    let started = Instant::now();
    let tell = || {
        let seconds = started.elapsed().as_secs();
        let _ = app.emit("optimize", json!({ "percent": progress.snapshot().0, "seconds": seconds }));
    };
    let answer = while_ticking(Duration::from_millis(500), tell, || {
        if !platform::is_admin() {
            return as_admin_with::<optimize::Done>(ElevatedAction::Optimize, json!(action), &progress);
        }
        match optimize::run(action, &progress) {
            Ok(result) => Answer::Done { result },
            Err(detail) => Answer::Failed { detail },
        }
    });
    tasks.optimize.finish();
    let answer = match answer {
        Answer::Done { result } => Answer::Done { result: Optimized { done: result, free_before, free_after: free() } },
        Answer::Failed { detail } => Answer::Failed { detail },
        Answer::Cancelled => Answer::Cancelled,
        Answer::Denied => Answer::Denied,
    };
    log("optimize", json!({ "action": action, "answer": answer }));
    answer
}

#[tauri::command(async)]
fn schedule_status() -> Result<schedule::Status, String> {
    let paths = paths()?;
    schedule::status(&paths, &settings::load(&paths.settings_file()).schedule)
}

/// The scheduler of the OS comes first: settings never promise a run that is not planned.
#[tauri::command(async)]
fn set_schedule(schedule: Schedule) -> Result<schedule::Status, String> {
    let paths = paths()?;
    let file = paths.settings_file();
    let old = settings::load(&file);
    schedule::apply(&paths, &old.schedule, &schedule)?;
    let new = Settings { schedule, ..old };
    settings::save(&file, &new).map_err(|e| e.to_string())?;
    schedule::status(&paths, &new.schedule)
}

#[tauri::command]
fn open_logs() -> Result<(), String> {
    let folder = paths()?.logs_dir();
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    tauri_plugin_opener::open_path(folder, None::<&str>).map_err(|e| e.to_string())
}

/// Take out the schedules, then Resik's own files, and close: the next start is like the first.
#[tauri::command(async)]
fn remove_everything(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    let tasks = app.state::<Tasks>();
    if [&tasks.analysis, &tasks.cleaning, &tasks.virus, &tasks.optimize].iter().any(|t| t.is_running()) {
        return Err("an action is still running".into());
    }
    let paths = paths()?;
    schedule::remove_all(&paths)?;
    schedule::wipe(&paths)?;
    notify::forget();
    let _ = window.clear_all_browsing_data();
    app.exit(0);
    Ok(())
}

/// Windows asks for admin rights by itself here.
#[tauri::command]
fn open_system_protection() -> Result<(), String> {
    let windows = platform::env("SystemRoot").filter(|_| cfg!(windows)).ok_or("Windows only")?;
    let tool = std::path::Path::new(&windows).join(r"System32\SystemPropertiesProtection.exe");
    tauri_plugin_opener::open_path(tool, None::<&str>).map_err(|e| e.to_string())
}

/// WebKitGTK's DMABUF renderer doubles the memory of this small UI (286 against 154 MB).
/// A value the user set wins.
#[cfg(target_os = "linux")]
fn use_light_renderer() {
    const SWITCH: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    if std::env::var_os(SWITCH).is_none() {
        // SAFETY: called first in `run`, while this is the only thread.
        unsafe { std::env::set_var(SWITCH, "1") };
    }
}

/// The part of `free` (screen without taskbar or dock, minus the window frame) that the
/// window takes; None when the wanted size fits.
fn fitting(wanted: (f64, f64), free: (f64, f64)) -> Option<(f64, f64)> {
    let size = (wanted.0.min(free.0), wanted.1.min(free.1));
    (size != wanted && size.0 > 0.0 && size.1 > 0.0).then_some(size)
}

/// On a small or strongly scaled screen the window would reach past the edges, with its
/// title bar buttons out of reach.
fn fit_screen(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.current_monitor()?.or(window.primary_monitor()?) else { return Ok(()) };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let free = area.size.to_logical::<f64>(scale);
    let inner = window.inner_size()?.to_logical::<f64>(scale);
    let outer = window.outer_size()?.to_logical::<f64>(scale);
    let frame = (outer.width - inner.width, outer.height - inner.height);
    let room = (free.width - frame.0, free.height - frame.1);
    let Some((width, height)) = fitting((inner.width, inner.height), room) else { return Ok(()) };
    // The smallest size comes first: it would hold the window at its old size.
    let (min_width, min_height) = MIN_SIZE;
    window.set_min_size(Some(tauri::LogicalSize::new(min_width.min(width), min_height.min(height))))?;
    window.set_size(tauri::LogicalSize::new(width, height))?;
    let corner = area.position.to_logical::<f64>(scale);
    window.set_position(tauri::LogicalPosition::new(
        corner.x + (room.0 - width) / 2.0,
        corner.y + (room.1 - height) / 2.0,
    ))
}

/// The same as minWidth and minHeight in tauri.conf.json.
const MIN_SIZE: (f64, f64) = (960.0, 640.0);

pub fn run() {
    #[cfg(target_os = "linux")]
    use_light_renderer();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            app_info,
            get_settings,
            save_settings,
            system_details,
            last_cleanable,
            measure_cleanable,
            clean_items,
            clean,
            cancel_clean,
            watch_processes,
            end_processes,
            startup_items,
            set_startup,
            open_mac_settings,
            analyze,
            cancel_analysis,
            last_analysis,
            pick_folder,
            scan_virus,
            cancel_virus,
            virus_history,
            update_definitions,
            offline_scan,
            open_windows_security,
            clamav_info,
            optimize_status,
            optimize,
            open_system_protection,
            schedule_status,
            set_schedule,
            open_logs,
            remove_everything
        ])
        .manage(WatchProcesses::default())
        .manage(Tasks::default())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = fit_screen(&window);
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || feed(handle));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while starting Resik")
        .run(|app, event| {
            // Elevated work would go on alone; give its stop signal time to be written.
            if matches!(event, RunEvent::Exit) {
                let tasks = app.state::<Tasks>();
                if tasks.analysis.stop() | tasks.cleaning.stop() | tasks.virus.stop() {
                    std::thread::sleep(Duration::from_millis(800));
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_shrinks_to_a_small_screen_only() {
        assert_eq!(fitting((1100.0, 720.0), (1920.0, 1040.0)), None);
        assert_eq!(fitting((1100.0, 720.0), (1100.0, 720.0)), None);
        // 1366x768 at 125 %, and a small Mac screen.
        assert_eq!(fitting((1100.0, 720.0), (1092.0, 544.0)), Some((1092.0, 544.0)));
        assert_eq!(fitting((1100.0, 720.0), (1024.0, 650.0)), Some((1024.0, 650.0)));
        assert_eq!(fitting((1100.0, 720.0), (0.0, 0.0)), None, "a screen without a size is no answer");
    }

    #[test]
    fn the_smallest_size_is_that_of_the_configuration() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let window = &conf["app"]["windows"][0];
        assert_eq!((window["minWidth"].as_f64(), window["minHeight"].as_f64()), (Some(MIN_SIZE.0), Some(MIN_SIZE.1)));
    }
}
