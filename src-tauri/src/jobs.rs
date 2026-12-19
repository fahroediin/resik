//! Window-less jobs (`resik --job <name>`), used by schedulers and manual checks.
//! Exit codes: 0 ok, 1 failed, 3 cancelled by the user.

use crate::applog::{self, Trigger};
use crate::cleaner::run::{self as clean, Cleaner};
use crate::paths::Os;
use crate::cli::{ElevatedAction, Job};
use crate::elevation::{self, Outcome};
use crate::notify::{self, Message};
use crate::paths::AppPaths;
use crate::platform;
use crate::scan::{self, Progress, ScanError, Summary};
use crate::schedule::{self, Task};
use crate::settings::{self, Settings};
use crate::virus;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Instant;

const LOG_KEEP_DAYS: u64 = 30;

/// Read-only probes: they change nothing and write no log entry.
fn probe(job: Job) -> Option<i32> {
    match job {
        Job::Capabilities => Some(match serde_json::to_string(&platform::capabilities()) {
            Ok(text) => {
                println!("{text}");
                0
            }
            Err(_) => 1,
        }),
        Job::Measure => Some(print_measure()),
        _ => None,
    }
}

fn print_measure() -> i32 {
    let Ok(cleaner) = Cleaner::for_this_computer() else {
        return 1;
    };
    let mb = |bytes: u64| bytes as f64 / 1_048_576.0;
    let mut total = 0u64;
    println!("{:<24} {:>10}  state", "target", "MB");
    for item in cleaner.list() {
        total += item.bytes.unwrap_or(0);
        let size = item.bytes.map_or("?".into(), |b| format!("{:.1}", mb(b)));
        println!("{:<24} {size:>10}  {:?}{}", item.id, item.state, if item.admin { ", admin" } else { "" });
    }
    println!("{:<24} {:>10.1}", "TOTAL", mb(total));
    0
}

fn analyze(paths: &AppPaths) -> (i32, serde_json::Value) {
    const GB: f64 = 1_073_741_824.0;
    let gb = |bytes: u64| bytes as f64 / GB;
    let root = scan::default_root(Os::current(), &|k| std::env::var(k).ok());
    let root = Path::new(&root);
    let started = Instant::now();
    let result = match scan::scan(root, &scan::Options::default(), &Progress::default()) {
        Ok(result) => result,
        Err(ScanError::Cancelled) => return (3, json!({"status": "cancelled"})),
        Err(ScanError::Root(e)) => return (1, json!({"status": "failed", "detail": e.to_string()})),
    };
    let seconds = started.elapsed().as_secs_f64();
    let space = platform::disk_space(root).ok();
    let summary = Summary::new(&result, space, chrono::Local::now().to_rfc3339());

    println!("{}: {:.1} GB in {} files, {} folders", summary.root, gb(summary.counted), summary.files, summary.folders);
    println!("{seconds:.1} s, {} folders not readable", summary.unreadable);
    if let (Some(disk), Some(uncounted)) = (summary.disk, summary.uncounted) {
        println!("disk used {:.1} GB, not counted {:.1} GB", gb(disk.total - disk.free), gb(uncounted));
    }
    println!("\nlargest folders");
    for f in &summary.top_folders {
        println!("{:>8.1} GB  {}", gb(f.bytes), f.name);
    }
    println!("\nfiles over 1 GB");
    for f in &summary.big_files {
        println!("{:>8.1} GB  {} ({:?})", gb(f.bytes), f.path, f.kind);
    }
    println!("\nnode_modules: {:.1} GB in {} projects", gb(summary.node_modules_bytes), result.node_modules.len());
    for p in result.node_modules.iter().take(5) {
        println!("{:>8.1} GB  {}", gb(p.bytes), p.path);
    }
    if let Err(e) = summary.save(&paths.last_scan_file()) {
        return (1, json!({"status": "failed", "detail": e.to_string()}));
    }
    (0, json!({"status": "ok", "bytes": summary.counted, "seconds": seconds.round()}))
}

/// The clean-up the user planned. Returns the log entry and what to tell.
fn scheduled_clean(cleaner: Result<Cleaner, String>, settings: &Settings) -> (bool, Value, Message) {
    let lang = settings.language.unwrap_or(settings.schedule.language);
    let outcomes = cleaner.and_then(|c| {
        let ids = c.scheduled(settings.clean_targets.as_deref());
        c.run(&ids, &Progress::default())
    });
    match outcomes {
        Ok(targets) => {
            let ok = targets.is_empty() || targets.iter().any(|t| t.status != clean::Status::Failed);
            let freed = targets.iter().filter_map(|t| t.freed).sum();
            (ok, json!({ "targets": targets, "adminCancelled": false }), notify::cleaned(ok.then_some(freed), lang))
        }
        Err(e) => (false, json!({ "error": e }), notify::cleaned(None, lang)),
    }
}

fn scheduled_scan(settings: &Settings) -> (bool, Value, Message) {
    let request = if cfg!(windows) { virus::Request::Quick } else { virus::Request::Downloads };
    let started = Instant::now();
    let outcome = virus::scan(&request, &Progress::default());
    let lang = settings.language.unwrap_or(settings.schedule.language);
    let entry = virus::log_entry(&request, &outcome, false, started.elapsed().as_secs());
    (outcome.is_ok(), entry, notify::scanned(&outcome, lang))
}

/// Work started by the OS. A task left behind by old settings does nothing and is taken out.
fn scheduled(task: Task, paths: &AppPaths) -> i32 {
    let settings = settings::load(&paths.settings_file());
    if !settings.schedule.plan(task).is_on() {
        let _ = schedule::remove(paths, task);
        return 0;
    }
    let (ok, mut entry, message) = match task {
        Task::Clean => scheduled_clean(Cleaner::for_this_computer(), &settings),
        Task::Scan => scheduled_scan(&settings),
    };
    if settings.schedule.notify || message.urgent {
        entry["notified"] = match notify::show(&message) {
            Ok(()) => json!(true),
            Err(e) => json!(e),
        };
    }
    let _ = applog::append(&paths.logs_dir(), chrono::Local::now(), task.log_kind(), Trigger::Schedule, entry);
    i32::from(!ok)
}

/// The uninstaller's part. Writes no log: that would bring the data folder back.
fn leave(paths: &AppPaths, data_too: bool) -> i32 {
    let result = schedule::remove_all(paths).and_then(|()| if data_too { schedule::wipe(paths) } else { Ok(()) });
    notify::forget();
    i32::from(result.is_err())
}

pub fn run(job: Job) -> i32 {
    if let Some(code) = probe(job) {
        return code;
    }
    let Ok(paths) = AppPaths::from_env() else {
        return 1;
    };
    if matches!(job, Job::RemoveSchedules | Job::RemoveData) {
        return leave(&paths, job == Job::RemoveData);
    }
    let now = chrono::Local::now();
    let logs = paths.logs_dir();
    let _ = applog::rotate(&logs, now.date_naive(), LOG_KEEP_DAYS);

    let (code, data) = match job {
        Job::Clean => return scheduled(Task::Clean, &paths),
        Job::Scan => return scheduled(Task::Scan, &paths),
        Job::Noop => (0, json!({})),
        // Handled above.
        Job::Capabilities | Job::Measure | Job::RemoveSchedules | Job::RemoveData => (0, json!({})),
        Job::Analyze => analyze(&paths),
        Job::ElevationCheck => {
            let outcome =
                elevation::run_as_admin(&paths.data_dir, ElevatedAction::Noop, &json!({"ping": "resik"}));
            match outcome {
                Outcome::Done(v) if v["ping"] == "resik" => (0, json!({"status": "ok"})),
                Outcome::Done(v) => (1, json!({"status": "mismatch", "result": v})),
                Outcome::Cancelled => (3, json!({"status": "cancelled"})),
                Outcome::Failed(why) => (1, json!({"status": "failed", "detail": why})),
            }
        }
    };
    let _ = applog::append(&logs, now, job.name(), Trigger::Manual, data);
    code
}
