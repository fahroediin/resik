// Parts not yet called outside tests are wired up later: settings and
// capabilities by the UI (Tahap 5), Trigger::Schedule by schedules (Tahap 11).
#[allow(dead_code)]
mod applog;
#[allow(dead_code)]
mod cleaner;
mod cli;
#[allow(dead_code)]
mod elevation;
mod jobs;
#[allow(dead_code)]
mod paths;
#[allow(dead_code)]
mod platform;
#[allow(dead_code)]
mod scan;
#[allow(dead_code)]
mod settings;

use cli::Mode;

/// Process entry: pick the mode from the command line. Returns the exit code.
pub fn entry(args: Vec<String>) -> i32 {
    match cli::parse(args) {
        Ok(Mode::Window) => {
            run();
            0
        }
        Ok(Mode::Job(job)) => jobs::run(job),
        Ok(Mode::Elevated(args)) => elevation::run_elevated_side(args),
        Err(e) => {
            eprintln!("resik: {e}");
            2
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .run(tauri::generate_context!())
        .expect("error while running Resik");
}
