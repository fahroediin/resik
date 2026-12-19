//! ClamAV, only when the user installed it. It reports; files stay where they are.

use super::{Report, Severity, State, Threat};
use crate::applog;
use crate::cleaner::program;
use crate::paths::Os;
use crate::platform;
use crate::scan::Progress;
use crate::tools;
use serde::Serialize;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};

const SCAN_LIMIT: Duration = Duration::from_secs(48 * 3600);
const UPDATE_LIMIT: Duration = Duration::from_secs(30 * 60);
const DATABASES: &[&str] = &["/var/lib/clamav", "/opt/homebrew/var/lib/clamav", "/usr/local/var/lib/clamav"];
/// The kind of log line that a scan leaves.
pub const KIND: &str = "virus-scan";

pub fn is_installed() -> bool {
    tools::find("clamscan").is_some()
}

/// Days since the newest definition file; None when there is none yet.
pub fn definition_age_days() -> Option<u32> {
    DATABASES.iter().filter_map(|dir| newest(Path::new(dir))).min()
}

fn newest(dir: &Path) -> Option<u32> {
    let is_database = |name: &str| {
        (name.starts_with("daily.") || name.starts_with("main.")) && (name.ends_with("cvd") || name.ends_with("cld"))
    };
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|f| is_database(&f.file_name().to_string_lossy()))
        .filter_map(|f| f.metadata().ok()?.modified().ok())
        .map(|t| (SystemTime::now().duration_since(t).unwrap_or_default().as_secs() / 86_400) as u32)
        .min()
}

/// `clamscan` prints one line per file and then a summary.
#[derive(Default)]
struct Reader {
    files: u64,
    unreadable: u64,
    found: Vec<(String, String)>,
    summary: bool,
}

impl Reader {
    /// True when the line stands for one file.
    fn line(&mut self, line: &str) -> bool {
        if line.contains("SCAN SUMMARY") {
            self.summary = true;
        }
        if self.summary || !line.starts_with('/') {
            return false;
        }
        self.files += 1;
        if let Some((path, name)) = line.strip_suffix(" FOUND").and_then(|l| l.rsplit_once(": ")) {
            self.found.push((path.into(), name.into()));
        } else if line.ends_with("ERROR") || line.ends_with("Access denied.") || line.ends_with("Permission denied") {
            self.unreadable += 1;
        }
        true
    }

    /// Code 2 also comes when single files could not be read; without a summary nothing was scanned.
    fn report(self, code: Option<i32>, time: &str) -> Result<Report, String> {
        if !self.summary || !matches!(code, Some(0..=2)) {
            return Err(format!("clamscan ended with {code:?}"));
        }
        let threats = self.found.into_iter().map(|(path, name)| Threat {
            name,
            severity: Severity::Unknown,
            state: State::Found,
            time: Some(time.into()),
            path,
        });
        Ok(Report { files: Some(self.files), unreadable: self.unreadable, threats: threats.collect() })
    }
}

pub fn scan(folder: &Path, progress: &Progress) -> Result<Report, String> {
    let tool = tools::find("clamscan").ok_or("ClamAV is not installed")?;
    scan_with(&tool, folder, progress)
}

fn scan_with(tool: &Path, folder: &Path, progress: &Progress) -> Result<Report, String> {
    let mut command = tools::quiet(tool);
    // Links are not followed, so a folder is never left.
    command.args(["--recursive", "--stdout", "--follow-dir-symlinks=0", "--follow-file-symlinks=0"]).arg(folder);
    let mut child = command.env("LC_ALL", "C").stdout(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let out = child.stdout.take().ok_or("no output")?;
    let (status, reader) = std::thread::scope(|threads| {
        let reading = threads.spawn(move || {
            let mut reader = Reader::default();
            // Bytes, because file names need not be valid text.
            for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
                if reader.line(String::from_utf8_lossy(&line).trim_end()) {
                    progress.add(1, 0);
                }
            }
            reader
        });
        let status = tools::wait(&mut child, progress, SCAN_LIMIT);
        (status, reading.join().unwrap_or_default())
    });
    let status = status.map_err(|e| e.to_string())?.ok_or("stopped")?;
    reader.report(status.code(), &chrono::Local::now().to_rfc3339())
}

/// Debian, Ubuntu and Fedora update in the background with this service. While it runs it
/// holds the log file, and a second freshclam ends at once with an error.
const SERVICE: &str = "clamav-freshclam";

/// Starts the service again when dropped, however the update ended.
struct Paused(PathBuf);

impl Paused {
    fn service() -> Option<Self> {
        let systemctl = program::find(Os::Linux, "systemctl", true, &platform::env)?;
        if tools::output(&systemctl, &["is-active", SERVICE]).trim() != "active" {
            return None;
        }
        let paused = Self(systemctl);
        paused.tell("stop");
        Some(paused)
    }

    fn tell(&self, what: &str) {
        let _ = tools::quiet(&self.0).args([what, SERVICE]).status();
    }
}

impl Drop for Paused {
    fn drop(&mut self) {
        self.tell("start");
    }
}

/// macOS: as the user, whose Homebrew owns the files. Linux: on the elevated side, from system folders.
pub fn update() -> Result<(), String> {
    let tool: Option<PathBuf> = match Os::current() {
        Os::Linux => program::find(Os::Linux, "freshclam", true, &platform::env),
        _ => tools::find("freshclam"),
    };
    let tool = tool.ok_or("freshclam not found")?;
    let _paused = if Os::current() == Os::Linux { Paused::service() } else { None };
    let mut child = tools::quiet(&tool).arg("--quiet").spawn().map_err(|e| e.to_string())?;
    match tools::wait(&mut child, &Progress::default(), UPDATE_LIMIT).map_err(|e| e.to_string())? {
        Some(status) if status.success() => Ok(()),
        status => Err(format!("freshclam ended with {status:?}")),
    }
}

/// Finds from Resik's own log, as ClamAV keeps no history.
pub fn history(logs: &Path) -> Vec<Threat> {
    let threats = applog::read(logs, KIND).into_iter().flat_map(|e| {
        serde_json::from_value::<Vec<Threat>>(e["data"]["report"]["threats"].clone()).unwrap_or_default()
    });
    threats.take(500).collect()
}

pub fn last_scan(logs: &Path) -> Option<String> {
    let done = applog::read(logs, KIND).into_iter().find(|e| e["data"]["status"] == "done")?;
    Some(done["time"].as_str()?.into())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    guide: Vec<&'static str>,
    /// A system service already updates the definitions; it also keeps `freshclam` locked.
    auto_update: bool,
}

pub fn info(os: Os) -> Info {
    let service = || tools::output(Path::new("/usr/bin/systemctl"), &["is-active", "clamav-freshclam.service"]);
    Info { guide: install_guide(os), auto_update: os == Os::Linux && service().trim() == "active" }
}

/// Commands for the user to run; Resik never installs anything itself.
fn install_guide(os: Os) -> Vec<&'static str> {
    match os {
        Os::Windows => vec![],
        Os::Mac => vec![
            "brew install clamav",
            r#"sed '/^Example/d' "$(brew --prefix)/etc/clamav/freshclam.conf.sample" > "$(brew --prefix)/etc/clamav/freshclam.conf""#,
            "freshclam",
        ],
        Os::Linux => linux_guide(&std::fs::read_to_string("/etc/os-release").unwrap_or_default()),
    }
}

/// Empty when the distribution is not known.
fn linux_guide(os_release: &str) -> Vec<&'static str> {
    let families: Vec<&str> = os_release
        .lines()
        .filter_map(|l| l.strip_prefix("ID=").or_else(|| l.strip_prefix("ID_LIKE=")))
        .flat_map(|v| v.trim_matches(['"', '\'']).split_whitespace())
        .collect();
    let is = |names: &[&str]| names.iter().any(|n| families.contains(n));
    if is(&["debian", "ubuntu"]) {
        vec!["sudo apt install clamav"]
    } else if is(&["fedora", "rhel"]) {
        vec!["sudo dnf install clamav clamav-update", "sudo freshclam"]
    } else if is(&["arch"]) {
        vec!["sudo pacman -S clamav", "sudo freshclam"]
    } else if is(&["suse", "opensuse"]) {
        vec!["sudo zypper install clamav", "sudo freshclam"]
    } else {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::applog::Trigger;
    use crate::virus::{self, Request};

    const OUTPUT: &str = "Loading:    12s, ETA:   0s [===>]\n/home/budi/a.txt: OK\n/home/budi/empty: Empty file\n\
        /home/budi/odd: name.zip: Win.Test.Thing-1 FOUND\n/home/budi/secret: Access denied.\n\n\
        ----------- SCAN SUMMARY -----------\nKnown viruses: 8700000\nScanned files: 2\n/not/a/file: OK\n";

    fn read(text: &str) -> Reader {
        let mut reader = Reader::default();
        for line in text.lines() {
            reader.line(line);
        }
        reader
    }

    #[test]
    fn output_is_counted_per_file() {
        let report = read(OUTPUT).report(Some(1), "now").unwrap();
        assert_eq!((report.files, report.unreadable), (Some(4), 1));
        assert_eq!(report.threats.len(), 1);
        assert_eq!(report.threats[0].path, "/home/budi/odd: name.zip");
        assert_eq!((report.threats[0].name.as_str(), report.threats[0].state), ("Win.Test.Thing-1", State::Found));
    }

    #[test]
    fn code_two_is_a_failure_only_without_a_summary() {
        assert!(read(OUTPUT).report(Some(2), "now").is_ok());
        assert!(read("ERROR: Can't open database\n").report(Some(2), "now").is_err());
        assert!(read(OUTPUT).report(None, "now").is_err());
    }

    #[test]
    fn guide_follows_the_distribution() {
        assert_eq!(linux_guide("NAME=x\nID=ubuntu\nID_LIKE=debian\n"), ["sudo apt install clamav"]);
        assert!(linux_guide("ID=linuxmint\nID_LIKE=\"ubuntu debian\"")[0].contains("apt"));
        assert!(linux_guide("ID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"")[0].contains("dnf"));
        assert!(linux_guide("ID=manjaro\nID_LIKE=arch")[0].contains("pacman"));
        assert!(linux_guide("ID=nixos").is_empty());
    }

    #[test]
    fn history_comes_from_the_log_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let log = |text: &str, cancelled| {
            let outcome = read(text).report(Some(1), "now");
            let entry = virus::log_entry(&Request::Home, &outcome, cancelled, 3);
            applog::append(dir.path(), chrono::Local::now(), KIND, Trigger::Manual, entry).unwrap();
        };
        assert!(history(dir.path()).is_empty() && last_scan(dir.path()).is_none());
        log(OUTPUT, false);
        log(&OUTPUT.replace("Thing-1", "Thing-2"), false);
        log(OUTPUT, true);
        let names: Vec<_> = history(dir.path()).into_iter().map(|t| t.name).collect();
        assert_eq!(names, ["Win.Test.Thing-2", "Win.Test.Thing-1"]);
        assert!(last_scan(dir.path()).is_some());
    }

    #[test]
    fn newest_definition_counts() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(newest(dir.path()), None);
        std::fs::write(dir.path().join("mirrors.dat"), "").unwrap();
        assert_eq!(newest(dir.path()), None);
        std::fs::write(dir.path().join("daily.cld"), "").unwrap();
        assert_eq!(newest(dir.path()), Some(0));
    }

    // A stand-in for clamscan, so reading, counting and stopping run for real.
    #[cfg(unix)]
    #[test]
    fn a_running_scan_is_counted_and_can_be_stopped() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let script = |name: &str, body: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let good = script(
            "good",
            "for last; do :; done\necho \"$last/a: OK\"\necho \"$last/b: X FOUND\"\necho '--- SCAN SUMMARY ---'\nexit 1",
        );
        let progress = Progress::default();
        // Another test may start a program while the new file is still open in it.
        let report = loop {
            match scan_with(&good, dir.path(), &progress) {
                Err(e) if e.contains("busy") => std::thread::sleep(Duration::from_millis(20)),
                result => break result.unwrap(),
            }
        };
        assert_eq!((report.files, progress.snapshot().0), (Some(2), 2));
        assert_eq!(report.threats[0].path, dir.path().join("b").to_string_lossy());

        let slow = script("slow", "exec sleep 30");
        let progress = Progress::default();
        progress.cancel();
        let started = std::time::Instant::now();
        assert!(scan_with(&slow, dir.path(), &progress).is_err());
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
