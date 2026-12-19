//! Activity log: one JSON line per event, one file per day.
//! Rotation only ever touches files named `resik-YYYY-MM-DD.jsonl`.

use chrono::{DateTime, Days, Local, NaiveDate};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Trigger {
    Manual,
    Schedule,
}

#[derive(Serialize)]
struct Entry<'a> {
    time: String,
    kind: &'a str,
    trigger: Trigger,
    data: serde_json::Value,
}

pub fn file_name(date: NaiveDate) -> String {
    format!("resik-{}.jsonl", date.format("%Y-%m-%d"))
}

fn date_from_name(name: &str) -> Option<NaiveDate> {
    let date = name.strip_prefix("resik-")?.strip_suffix(".jsonl")?;
    if date.len() != 10 {
        return None;
    }
    NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()
}

pub fn append(
    dir: &Path,
    now: DateTime<Local>,
    kind: &str,
    trigger: Trigger,
    data: serde_json::Value,
) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let line = serde_json::to_string(&Entry { time: now.to_rfc3339(), kind, trigger, data })?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(file_name(now.date_naive())))?;
    writeln!(file, "{line}")
}

/// Entries of one kind, newest first. Lines that cannot be read are left out.
pub fn read(dir: &Path, kind: &str) -> Vec<serde_json::Value> {
    let Ok(entries) = fs::read_dir(dir) else { return vec![] };
    let mut files: Vec<_> = entries
        .flatten()
        .filter(|e| e.file_name().to_str().and_then(date_from_name).is_some())
        .map(|e| e.path())
        .collect();
    files.sort();
    let mut out = vec![];
    for text in files.iter().filter_map(|f| fs::read_to_string(f).ok()) {
        let lines = text.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok());
        out.extend(lines.filter(|e| e["kind"] == kind));
    }
    out.reverse();
    out
}

/// Delete Resik log files dated before `today - keep_days`. Returns how many were removed.
pub fn rotate(dir: &Path, today: NaiveDate, keep_days: u64) -> io::Result<usize> {
    let Some(cutoff) = today.checked_sub_days(Days::new(keep_days)) else {
        return Ok(0);
    };
    remove_where(dir, |date| date < cutoff)
}

/// Delete every Resik log file.
pub fn remove_all(dir: &Path) -> io::Result<usize> {
    remove_where(dir, |_| true)
}

fn remove_where(dir: &Path, unwanted: impl Fn(NaiveDate) -> bool) -> io::Result<usize> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e),
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(date) = name.to_str().and_then(date_from_name) else {
            continue;
        };
        if !unwanted(date) {
            continue;
        }
        let path = entry.path();
        let is_plain_file = fs::symlink_metadata(&path).map(|m| m.is_file()).unwrap_or(false);
        if is_plain_file && fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, NaiveDate, TimeZone};
    use std::fs;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn file_name_uses_the_date() {
        assert_eq!(file_name(day(2026, 12, 18)), "resik-2026-12-18.jsonl");
    }

    #[test]
    fn append_writes_one_json_line_per_entry() {
        let dir = tempfile::tempdir().unwrap();
        let now = Local.with_ymd_and_hms(2026, 12, 18, 9, 30, 0).unwrap();
        append(dir.path(), now, "noop", Trigger::Manual, serde_json::json!({"a": 1})).unwrap();
        append(dir.path(), now, "clean", Trigger::Schedule, serde_json::json!({})).unwrap();
        let text = fs::read_to_string(dir.path().join("resik-2026-12-18.jsonl")).unwrap();
        let lines: Vec<serde_json::Value> =
            text.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["kind"], "noop");
        assert_eq!(lines[0]["trigger"], "manual");
        assert_eq!(lines[0]["data"]["a"], 1);
        assert_eq!(lines[1]["trigger"], "schedule");
        assert!(lines[0]["time"].as_str().unwrap().starts_with("2026-12-18T09:30:00"));
    }

    // T-08: rotation deletes only Resik's own dated log files older than the window.
    #[test]
    fn rotate_only_deletes_old_resik_logs() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let today = day(2026, 12, 18);
        let keep = ["resik-2026-12-18.jsonl", "resik-2026-11-18.jsonl"]; // today, today-30
        let old = ["resik-2026-11-17.jsonl", "resik-2026-06-01.jsonl"]; // today-31, older
        let foreign = ["notes.txt", "resik-bad.jsonl", "resik-2020-01-01.jsonl.bak"];
        for f in keep.iter().chain(old.iter()).chain(foreign.iter()) {
            fs::write(d.join(f), "x").unwrap();
        }
        fs::create_dir(d.join("resik-2020-01-01.jsonl")).unwrap();

        let removed = rotate(d, today, 30).unwrap();

        assert_eq!(removed, 2);
        for f in keep.iter().chain(foreign.iter()) {
            assert!(d.join(f).exists(), "{f} must stay");
        }
        for f in old {
            assert!(!d.join(f).exists(), "{f} must be removed");
        }
        assert!(d.join("resik-2020-01-01.jsonl").is_dir(), "directories are never removed");
    }

    #[test]
    fn rotate_on_missing_dir_is_fine() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(rotate(&dir.path().join("none"), day(2026, 12, 18), 30).unwrap(), 0);
    }
}
