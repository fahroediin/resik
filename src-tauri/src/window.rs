//! The window: commands the UI may call, and the live data feed.

use crate::applog::{self, Trigger};
use crate::cleaner::{self, guard::Guard};
use crate::cli::ElevatedAction;
use crate::elevation::{self, Outcome, StartupSwitch};
use crate::health::{self, Details};
use crate::monitor::Monitor;
use crate::paths::AppPaths;
use crate::platform::{self, Capabilities};
use crate::processes::{self, Report, Target, Watch};
use crate::settings::{self, Settings};
use crate::startup;
use crate::storage;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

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

#[tauri::command(async)]
fn measure_cleanable() -> Result<Cleanable, String> {
    let guard = Guard::for_current_user().map_err(|e| format!("{} is not set", e.0))?;
    let result = Cleanable {
        bytes: cleaner::measure_default(&guard),
        finished_at: chrono::Local::now().to_rfc3339(),
    };
    storage::write_json(&paths()?.last_measure_file(), &result).map_err(|e| e.to_string())?;
    Ok(result)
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
    let data = match paths() {
        Ok(paths) => paths.data_dir,
        Err(detail) => return Answer::Failed { detail },
    };
    match elevation::run_as_admin(&data, action, &payload) {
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

/// System Settings > General > Login Items.
#[cfg(target_os = "macos")]
#[tauri::command]
fn open_login_items() -> Result<(), String> {
    let page = "x-apple.systempreferences:com.apple.LoginItems-Settings.extension";
    tauri_plugin_opener::open_url(page, None::<&str>).map_err(|e| e.to_string())
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
fn open_login_items() -> Result<(), String> {
    Err("macOS only".into())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            app_info,
            get_settings,
            save_settings,
            system_details,
            last_cleanable,
            measure_cleanable,
            watch_processes,
            end_processes,
            startup_items,
            set_startup,
            open_login_items
        ])
        .manage(WatchProcesses::default())
        .setup(|app| {
            let handle = app.handle().clone();
            std::thread::spawn(move || feed(handle));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Resik");
}
