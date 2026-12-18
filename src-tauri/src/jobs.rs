//! Window-less jobs (`resik --job <name>`), used by schedulers and manual checks.
//! Exit codes: 0 ok, 1 failed, 3 cancelled by the user.

use crate::applog::{self, Trigger};
use crate::cleaner::{self, guard::Guard, targets::{self, Action}};
use crate::paths::Os;
use crate::cli::{ElevatedAction, Job};
use crate::elevation::{self, Outcome};
use crate::paths::AppPaths;
use crate::platform;
use serde_json::json;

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
    let Ok(guard) = Guard::for_current_user() else {
        return 1;
    };
    let os = Os::current();
    let env = |k: &str| std::env::var(k).ok();
    let mut total = 0u64;
    println!("{:<24} {:>10} {:>9}  note", "target", "MB", "files");
    for t in targets::targets(os) {
        let m = cleaner::measure_target(&guard, os, t, &env);
        total += m.measure.bytes;
        let mut note = vec![];
        if matches!(t.action, Action::Command { .. }) {
            note.push("command, not measured".to_string());
        }
        if t.admin {
            note.push("admin".into());
        }
        if !m.refused.is_empty() {
            note.push(format!("{} path(s) refused by guard", m.refused.len()));
        }
        if !m.errors.is_empty() {
            note.push(format!("{} error(s)", m.errors.len()));
        }
        println!(
            "{:<24} {:>10.1} {:>9}  {}",
            t.id,
            m.measure.bytes as f64 / 1_048_576.0,
            m.measure.files,
            note.join(", ")
        );
    }
    println!("{:<24} {:>10.1}", "TOTAL", total as f64 / 1_048_576.0);
    0
}

pub fn run(job: Job) -> i32 {
    if let Some(code) = probe(job) {
        return code;
    }
    let Ok(paths) = AppPaths::from_env() else {
        return 1;
    };
    let now = chrono::Local::now();
    let logs = paths.logs_dir();
    let _ = applog::rotate(&logs, now.date_naive(), LOG_KEEP_DAYS);

    let (code, data) = match job {
        Job::Noop => (0, json!({})),
        Job::Capabilities | Job::Measure => (0, json!({})), // handled by probe()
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
