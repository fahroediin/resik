mod analysis;
mod applog;
mod bin;
#[allow(dead_code)]
mod cleaner;
mod cli;
#[allow(dead_code)]
mod elevation;
mod health;
mod jobs;
mod monitor;
mod notify;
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
mod schedule;
mod startup;
mod storage;
mod tools;
mod trash;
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
