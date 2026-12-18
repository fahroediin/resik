//! Window-less jobs (`resik --job <name>`), used by schedulers and manual checks.
//! Exit codes: 0 ok, 1 failed, 3 cancelled by the user.

use crate::applog::{self, Trigger};
use crate::cli::{ElevatedAction, Job};
use crate::elevation::{self, Outcome};
use crate::paths::AppPaths;
use crate::platform;
use serde_json::json;

const LOG_KEEP_DAYS: u64 = 30;

pub fn run(job: Job) -> i32 {
    if job == Job::Capabilities {
        // Read-only probe: no data folder, no log entry.
        return match serde_json::to_string(&platform::capabilities()) {
            Ok(text) => {
                println!("{text}");
                0
            }
            Err(_) => 1,
        };
    }
    let Ok(paths) = AppPaths::from_env() else {
        return 1;
    };
    let now = chrono::Local::now();
    let logs = paths.logs_dir();
    let _ = applog::rotate(&logs, now.date_naive(), LOG_KEEP_DAYS);

    let (code, data) = match job {
        Job::Noop => (0, json!({})),
        Job::Capabilities => unreachable!("handled above"),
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
