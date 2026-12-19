// Parts not yet called outside tests are wired up later: Trigger::Schedule by schedules (Tahap 11).
mod analysis;
#[allow(dead_code)]
mod applog;
#[allow(dead_code)]
mod cleaner;
mod cli;
#[allow(dead_code)]
mod elevation;
mod health;
mod jobs;
mod monitor;
#[allow(dead_code)]
mod optimize;
#[allow(dead_code)]
mod paths;
#[allow(dead_code)]
mod platform;
mod processes;
#[allow(dead_code)]
mod scan;
#[allow(dead_code)]
mod settings;
mod startup;
mod storage;
mod tools;
mod virus;
mod window;

use cli::Mode;

/// Process entry: pick the mode from the command line. Returns the exit code.
pub fn entry(args: Vec<String>) -> i32 {
    match cli::parse(args) {
        Ok(Mode::Window) => {
            window::run();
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
