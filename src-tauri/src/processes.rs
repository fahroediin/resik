//! The process list, what each process uses, and ending processes.
//!
//! A process is always named by pid and start time together, because the OS
//! hands the pid of a finished process to a new one.

use crate::paths::Os;
use crate::platform;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Counters as the OS keeps them, from the start of the process.
#[derive(Debug, Clone, Default)]
pub struct Raw {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    /// What the list groups by: usually the name, on macOS the app bundle.
    pub app: String,
    pub memory: u64,
    pub cpu_time: Duration,
    /// Bytes read and written.
    pub io: u64,
    /// Only compared for equality; the unit differs per OS.
    pub started: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lock {
    /// The session or the whole system stops without it.
    System,
    /// Resik itself or its web view.
    Resik,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub pid: u32,
    pub name: String,
    pub app: String,
    /// Percent of all cores together.
    pub cpu: f32,
    pub memory: u64,
    /// Bytes per second.
    pub io: u64,
    /// Text, because JavaScript numbers cannot hold a Windows time exactly.
    pub started: String,
    pub locked: Option<Lock>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub pid: u32,
    pub started: String,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub ended: u32,
    /// Admin rights are needed for these.
    pub denied: Vec<Target>,
    /// On the locked list, so nothing was tried.
    pub locked: u32,
    pub failed: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Ended,
    Denied,
    Failed,
}

/// Names without `.exe`, in lower case.
fn locked_names(os: Os) -> &'static [&'static str] {
    match os {
        Os::Windows => &[
            "system", "secure system", "registry", "memory compression", "smss", "csrss", "wininit", "winlogon",
            "services", "lsass", "svchost", "msmpeng", "fontdrvhost", "dwm",
        ],
        Os::Mac => &[
            "kernel_task", "launchd", "windowserver", "loginwindow", "dock", "finder", "systemuiserver", "coreaudiod",
            "mds", "mds_stores",
        ],
        Os::Linux => &[
            "systemd", "kthreadd", "xorg", "xwayland", "gnome-shell", "plasmashell", "kwin_wayland", "kwin_x11",
            "dbus-daemon", "pipewire", "pulseaudio",
        ],
    }
}

/// Lower case and without `.exe`, so one spelling covers all of them.
pub fn plain_name(name: &str) -> String {
    let name = name.to_lowercase();
    name.strip_suffix(".exe").map(String::from).unwrap_or(name)
}

fn is_system(p: &Raw, os: Os) -> bool {
    let name = plain_name(&p.name);
    let by_id = match os {
        Os::Windows => false,
        Os::Mac => p.pid == 1,
        // Kernel threads are the children of kthreadd, which is always pid 2.
        Os::Linux => p.pid == 1 || p.pid == 2 || p.parent == 2 || name.starts_with("systemd-"),
    };
    by_id || locked_names(os).contains(&name.as_str())
}

/// Every running Resik and everything it started. Going by name as well keeps
/// the window safe from its own elevated copy.
fn own_processes(all: &[Raw], me: u32) -> HashSet<u32> {
    let mut own: HashMap<u32, u64> = all
        .iter()
        .filter(|p| p.pid == me || plain_name(&p.name) == "resik")
        .map(|p| (p.pid, p.started))
        .collect();
    loop {
        let before = own.len();
        for p in all {
            // A child is never older than its parent; if it is, the parent's pid was reused.
            if own.get(&p.parent).is_some_and(|started| p.started >= *started) {
                own.insert(p.pid, p.started);
            }
        }
        if own.len() == before {
            return own.into_keys().collect();
        }
    }
}

fn lock_of(p: &Raw, os: Os, own: &HashSet<u32>) -> Option<Lock> {
    if own.contains(&p.pid) {
        Some(Lock::Resik)
    } else if is_system(p, os) {
        Some(Lock::System)
    } else {
        None
    }
}

type Counters = HashMap<(u32, u64), (Duration, u64)>;

fn counters(all: &[Raw]) -> Counters {
    all.iter().map(|p| ((p.pid, p.started), (p.cpu_time, p.io))).collect()
}

/// Turn two readings of the counters into rates.
fn rows(before: &Counters, now: Vec<Raw>, elapsed: Duration, cores: usize, os: Os, me: u32) -> Vec<Row> {
    let own = own_processes(&now, me);
    let seconds = elapsed.as_secs_f64().max(0.001);
    now.into_iter()
        .map(|p| {
            let (cpu_time, io) = before.get(&(p.pid, p.started)).copied().unwrap_or((p.cpu_time, p.io));
            let busy = p.cpu_time.saturating_sub(cpu_time).as_secs_f64();
            Row {
                pid: p.pid,
                cpu: (busy / seconds / cores as f64 * 100.0).min(100.0) as f32,
                memory: p.memory,
                io: (p.io.saturating_sub(io) as f64 / seconds) as u64,
                started: p.started.to_string(),
                locked: lock_of(&p, os, &own),
                name: p.name,
                app: p.app,
            }
        })
        .collect()
}

/// Remembers the previous reading, so each sample can show rates.
pub struct Watch {
    before: Counters,
    at: Instant,
}

impl Watch {
    pub fn new() -> Self {
        Self { before: counters(&platform::processes()), at: Instant::now() }
    }

    pub fn sample(&mut self) -> Vec<Row> {
        let now = platform::processes();
        let elapsed = self.at.elapsed();
        self.at = Instant::now();
        let before = std::mem::replace(&mut self.before, counters(&now));
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        rows(&before, now, elapsed, cores, Os::current(), std::process::id())
    }
}

/// End processes after checking each again: still the same one, and not locked.
pub fn end(targets: &[Target]) -> Report {
    end_with(targets, &platform::processes(), Os::current(), std::process::id(), &platform::end_processes)
}

type EndAll<'a> = &'a dyn Fn(&[(u32, u64)]) -> Vec<End>;

fn end_with(
    targets: &[Target],
    all: &[Raw],
    os: Os,
    me: u32,
    end: EndAll,
) -> Report {
    let own = own_processes(all, me);
    let mut report = Report::default();
    let mut tried = vec![];
    for target in targets {
        match all.iter().find(|p| p.pid == target.pid && p.started.to_string() == target.started) {
            None => report.ended += 1, // it has finished on its own
            Some(p) if lock_of(p, os, &own).is_some() => report.locked += 1,
            Some(p) => tried.push((p.pid, p.started)),
        }
    }
    for ((pid, started), result) in tried.iter().zip(end(&tried)) {
        match result {
            End::Ended => report.ended += 1,
            End::Denied => report.denied.push(Target { pid: *pid, started: started.to_string() }),
            End::Failed => report.failed += 1,
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(pid: u32, parent: u32, name: &str) -> Raw {
        Raw { pid, parent, name: name.into(), app: name.into(), started: u64::from(pid) * 10, ..Raw::default() }
    }

    fn target(p: &Raw) -> Target {
        Target { pid: p.pid, started: p.started.to_string() }
    }

    #[test]
    fn locked_list_per_os() {
        let locked = |os, name: &str| is_system(&raw(50, 40, name), os);
        for name in ["System", "Registry", "csrss.exe", "LSASS.EXE", "svchost.exe", "MsMpEng.exe", "dwm.exe"] {
            assert!(locked(Os::Windows, name), "{name}");
        }
        for name in ["chrome.exe", "explorer.exe", "systemsettings.exe", "notsvchost.exe"] {
            assert!(!locked(Os::Windows, name), "{name}");
        }
        for name in ["launchd", "WindowServer", "Finder", "mds_stores"] {
            assert!(locked(Os::Mac, name), "{name}");
        }
        assert!(!locked(Os::Mac, "Safari"));
        for name in ["gnome-shell", "systemd-journald", "systemd", "Xwayland", "pipewire"] {
            assert!(locked(Os::Linux, name), "{name}");
        }
        assert!(!locked(Os::Linux, "firefox"));
    }

    #[test]
    fn unix_locks_the_first_process_and_kernel_threads() {
        assert!(is_system(&raw(1, 0, "init"), Os::Linux));
        assert!(is_system(&raw(1, 0, "launchd"), Os::Mac));
        assert!(is_system(&raw(77, 2, "kworker/0:1"), Os::Linux));
        assert!(!is_system(&raw(77, 2, "bash"), Os::Mac), "pid 2 means nothing on macOS");
        assert!(!is_system(&raw(78, 1, "nginx"), Os::Linux));
    }

    #[test]
    fn resik_and_its_web_view_are_locked() {
        let all = [
            raw(10, 5, "resik.exe"),
            raw(11, 10, "msedgewebview2.exe"),
            raw(12, 11, "msedgewebview2.exe"),
            raw(13, 5, "msedgewebview2.exe"),
            raw(14, 5, "resik.exe"),
        ];
        let own = own_processes(&all, 10);
        let locks: Vec<_> = all.iter().map(|p| lock_of(p, Os::Windows, &own)).collect();
        // A second Resik window is locked by name, another app's web view is not.
        assert_eq!(locks, [Some(Lock::Resik), Some(Lock::Resik), Some(Lock::Resik), None, Some(Lock::Resik)]);
    }

    #[test]
    fn a_reused_parent_pid_does_not_make_an_older_process_ours() {
        let mut older = raw(11, 10, "chrome.exe");
        older.started = 1;
        let all = [raw(10, 5, "resik.exe"), older];
        assert_eq!(own_processes(&all, 10), HashSet::from([10]));
    }

    #[test]
    fn rates_come_from_the_difference_between_two_readings() {
        let mut first = raw(20, 1, "a.exe");
        first.cpu_time = Duration::from_secs(10);
        first.io = 1000;
        let mut second = first.clone();
        second.cpu_time = Duration::from_secs(12);
        second.io = 5000;
        second.memory = 7;
        let got = rows(&counters(&[first]), vec![second], Duration::from_secs(2), 4, Os::Windows, 1);
        // 2 s of CPU time in 2 s on one of four cores.
        assert_eq!((got[0].cpu, got[0].io, got[0].memory), (25.0, 2000, 7));
        assert_eq!(got[0].started, "200");
    }

    #[test]
    fn a_new_process_with_an_old_pid_starts_from_zero() {
        let mut old = raw(20, 1, "a.exe");
        old.cpu_time = Duration::from_secs(1);
        let mut new = raw(20, 1, "b.exe");
        new.started = 999;
        new.cpu_time = Duration::from_secs(50);
        new.io = 9_000_000;
        let got = rows(&counters(&[old]), vec![new], Duration::from_secs(2), 4, Os::Windows, 1);
        assert_eq!((got[0].cpu, got[0].io), (0.0, 0));
    }

    #[test]
    fn ending_skips_locked_processes_and_reused_pids() {
        let all = [raw(30, 1, "a.exe"), raw(31, 1, "b.exe"), raw(32, 1, "lsass.exe"), raw(33, 1, "c.exe")];
        let mut stale = target(&all[3]);
        stale.started = "1".into();
        let wanted = [target(&all[0]), target(&all[1]), target(&all[2]), stale];
        let tried = std::cell::RefCell::new(vec![]);
        let fake = |list: &[(u32, u64)]| {
            tried.borrow_mut().extend_from_slice(list);
            list.iter().map(|(pid, _)| if *pid == 31 { End::Denied } else { End::Ended }).collect()
        };
        let report = end_with(&wanted, &all, Os::Windows, 1, &fake);
        assert_eq!(*tried.borrow(), [(30, 300), (31, 310)], "locked and stale ones are never tried");
        // The stale one has already finished, which is what was asked for.
        assert_eq!(report, Report { ended: 2, denied: vec![target(&all[1])], locked: 1, failed: 0 });
    }

    #[test]
    fn this_machine_lists_this_test_with_real_numbers() {
        let all = platform::processes();
        let me = all.iter().find(|p| p.pid == std::process::id()).expect("own process is listed");
        assert!(me.memory > 0 && me.started > 0 && me.name.contains("resik"), "{me:?}");
        assert!(all.len() > 3 && all.iter().all(|p| !p.name.is_empty() && !p.app.is_empty()));
    }

    #[test]
    fn ends_a_real_process_but_only_with_the_right_start_time() {
        let mut child = if cfg!(windows) {
            std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn()
        } else {
            std::process::Command::new("sleep").arg("60").spawn()
        }
        .unwrap();
        let found = platform::processes().into_iter().find(|p| p.pid == child.id()).expect("child is listed");
        assert_eq!(platform::end_processes(&[(found.pid, found.started + 1)]), [End::Ended], "someone else's pid");
        assert!(child.try_wait().unwrap().is_none(), "the child must still run");
        assert_eq!(platform::end_processes(&[(found.pid, found.started)]), [End::Ended]);
        assert!(!child.wait().unwrap().success());
    }
}
