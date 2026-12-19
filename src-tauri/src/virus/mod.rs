//! Virus scans with the engine the computer already has: Microsoft Defender on
//! Windows, ClamAV on macOS and Linux when the user installed it. Resik never
//! removes or quarantines anything itself.

pub mod clamav;
pub mod defender;

use crate::paths::{AppPaths, Os};
use crate::scan::Progress;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Request {
    /// Defender only.
    Quick,
    /// Defender only.
    Full,
    Downloads,
    Home,
    Folder { path: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Low,
    Moderate,
    High,
    Severe,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Still needs the user's attention.
    Open,
    Cleaned,
    Quarantined,
    Removed,
    Allowed,
    Blocked,
    /// Over, but the engine does not say how.
    Closed,
    /// ClamAV only reports; the file is where it was.
    Found,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Threat {
    pub name: String,
    pub severity: Severity,
    pub state: State,
    pub time: Option<String>,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// None when the engine does not say.
    pub files: Option<u64>,
    /// Files the engine could not open.
    pub unreadable: u64,
    pub threats: Vec<Threat>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Quick,
    Full,
    Folder(PathBuf),
}

/// Folders must exist and be absolute, so a name can never be read as an option.
fn target(os: Os, request: &Request, home: Option<PathBuf>, downloads: Option<PathBuf>) -> Result<Target, String> {
    let folder = |path: Option<PathBuf>| match path {
        Some(p) if p.is_absolute() && p.is_dir() => Ok(Target::Folder(p)),
        _ => Err("the folder does not exist".to_string()),
    };
    match request {
        Request::Quick | Request::Full if os != Os::Windows => Err("only Defender has this scan".into()),
        Request::Quick => Ok(Target::Quick),
        Request::Full => Ok(Target::Full),
        Request::Home => folder(home),
        Request::Downloads => folder(downloads),
        Request::Folder { path } => folder(Some(path.into())),
    }
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// The real Downloads folder when the OS tells (it can be moved or have a local name).
pub fn downloads() -> Option<PathBuf> {
    #[cfg(not(target_os = "macos"))]
    if let Some(found) = crate::platform::downloads() {
        return Some(found.into());
    }
    Some(home()?.join("Downloads"))
}

pub fn scan(request: &Request, progress: &Progress) -> Result<Report, String> {
    let os = Os::current();
    let target = target(os, request, home(), downloads())?;
    match (os, &target) {
        (Os::Windows, _) => defender::scan(&target, progress),
        (_, Target::Folder(path)) => clamav::scan(path, progress),
        _ => Err("only Defender has this scan".into()),
    }
}

/// Newest first.
pub fn history(paths: &AppPaths) -> Result<Vec<Threat>, String> {
    match Os::current() {
        Os::Windows => defender::history(),
        _ => Ok(clamav::history(&paths.logs_dir())),
    }
}

/// On Linux the definitions belong to the system, so this runs on the elevated side.
pub fn update() -> Result<(), String> {
    match Os::current() {
        Os::Windows => defender::update(),
        _ => clamav::update(),
    }
}

/// What the log keeps of a scan; the ClamAV history is read back from it.
pub fn log_entry(request: &Request, outcome: &Result<Report, String>, cancelled: bool, seconds: u64) -> Value {
    let (status, report, detail) = match outcome {
        _ if cancelled => ("cancelled", None, None),
        Ok(report) => ("done", Some(report), None),
        Err(detail) => ("failed", None, Some(detail)),
    };
    json!({ "request": request, "status": status, "seconds": seconds, "report": report, "detail": detail })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_absolute_folders_are_scanned() {
        let dir = tempfile::tempdir().unwrap();
        let ask = |path: &str| target(Os::current(), &Request::Folder { path: path.into() }, None, None);
        let real = dir.path().to_string_lossy().into_owned();
        assert_eq!(ask(&real), Ok(Target::Folder(dir.path().into())));
        for bad in ["", "-Scan", "--remove", "relative", &format!("{real}/missing")] {
            assert!(ask(bad).is_err(), "{bad}");
        }
        assert!(target(Os::current(), &Request::Home, None, None).is_err());
    }

    #[test]
    fn quick_and_full_are_for_defender() {
        for request in [Request::Quick, Request::Full] {
            assert!(target(Os::Windows, &request, None, None).is_ok());
            assert!(target(Os::Linux, &request, None, None).is_err());
            assert!(target(Os::Mac, &request, None, None).is_err());
        }
    }

    #[test]
    fn requests_from_the_page_are_read() {
        let read = |text: &str| serde_json::from_str::<Request>(text).ok();
        assert_eq!(read(r#"{"kind":"quick"}"#), Some(Request::Quick));
        assert_eq!(read(r#"{"kind":"folder","path":"/a"}"#), Some(Request::Folder { path: "/a".into() }));
        assert_eq!(read(r#"{"kind":"folder"}"#), None);
        assert_eq!(read(r#"{"kind":"format"}"#), None);
    }
}
