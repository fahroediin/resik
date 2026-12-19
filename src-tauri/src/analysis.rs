//! One disk analysis as the page asks for it, with or without admin rights.

use crate::monitor::{self, Disk};
use crate::paths::Os;
use crate::platform;
use crate::scan::{self, Node, Options, Progress, ProjectModules, ScanError, Summary};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

#[derive(Debug, Serialize, Deserialize)]
pub struct Request {
    /// Mount point of one of the listed disks, never a free path.
    pub mount: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub summary: Summary,
    pub tree: Node,
    pub node_modules: Vec<ProjectModules>,
    pub seconds: f64,
}

/// Where the walk starts for a disk the user picked; None when it is not a known disk.
fn root_of(mount: &str, disks: &[Disk], system_root: String) -> Option<String> {
    let disk = disks.iter().find(|d| d.mount == mount)?;
    Some(if disk.system { system_root } else { disk.mount.clone() })
}

pub fn run(request: &Request, progress: &Progress) -> Result<Report, String> {
    let system_root = scan::default_root(Os::current(), &|k| std::env::var(k).ok());
    let root = root_of(&request.mount, &monitor::disks(), system_root).ok_or("this disk is not connected")?;
    walk(Path::new(&root), progress)
}

fn walk(root: &Path, progress: &Progress) -> Result<Report, String> {
    let started = Instant::now();
    let result = scan::scan(root, &Options::default(), progress).map_err(|e| match e {
        ScanError::Cancelled => "cancelled".to_string(),
        ScanError::Root(e) => e.to_string(),
    })?;
    let summary = Summary::new(&result, platform::disk_space(root).ok(), chrono::Local::now().to_rfc3339());
    let seconds = started.elapsed().as_secs_f64();
    Ok(Report { summary, tree: result.tree, node_modules: result.node_modules, seconds })
}

/// Call `tick` now and then while `work` runs; stops right after the work is done.
pub fn while_ticking<T>(every: Duration, mut tick: impl FnMut() + Send, work: impl FnOnce() -> T) -> T {
    let (done, waiting) = mpsc::channel::<()>();
    std::thread::scope(|threads| {
        threads.spawn(move || {
            while waiting.recv_timeout(every) == Err(RecvTimeoutError::Timeout) {
                tick();
            }
        });
        let result = work();
        drop(done);
        result
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_disks_are_analysed() {
        let disks = [Disk::test("/", true), Disk::test("/Volumes/USB", false)];
        let root = |mount| root_of(mount, &disks, "/System/Volumes/Data".into());
        assert_eq!(root("/").as_deref(), Some("/System/Volumes/Data"));
        assert_eq!(root("/Volumes/USB").as_deref(), Some("/Volumes/USB"));
        for other in ["/etc", "/Volumes/USB/..", ""] {
            assert_eq!(root(other), None, "{other}");
        }
        let request = Request { mount: "/no/such/disk".into() };
        assert!(run(&request, &Progress::default()).is_err());
    }

    #[test]
    fn a_report_survives_the_trip_from_the_elevated_process() {
        let dir = tempfile::tempdir().unwrap();
        // Deeper than serde_json would read back if every level were listed.
        let deep = dir.path().join(["d"; 70].join("/"));
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("x"), vec![1u8; 11 * 1024 * 1024]).unwrap();
        let report = walk(dir.path(), &Progress::default()).unwrap();
        assert_eq!(report.summary.counted, report.tree.bytes);
        let text = serde_json::to_string(&serde_json::json!({ "result": report })).unwrap();
        let back: serde_json::Value = serde_json::from_str(&text).unwrap();
        let back: Report = serde_json::from_value(back["result"].clone()).unwrap();
        assert_eq!(back.tree.bytes, report.tree.bytes);
        assert_eq!(back.tree.children.len(), 1);
    }

    #[test]
    fn ticks_until_the_work_is_done() {
        let mut ticks = 0;
        let started = Instant::now();
        let result = while_ticking(Duration::from_millis(10), || ticks += 1, || {
            std::thread::sleep(Duration::from_millis(100));
            7
        });
        assert_eq!(result, 7);
        assert!(ticks > 0);
        while_ticking(Duration::from_secs(60), || {}, || {});
        assert!(started.elapsed() < Duration::from_secs(30), "does not wait for the next tick");
    }
}
