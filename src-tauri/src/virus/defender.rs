//! Microsoft Defender through its own command-line tool and CIM classes.

use super::{Report, Severity, State, Target, Threat};
use crate::platform;
use crate::scan::Progress;
use crate::tools;
use chrono::{DateTime, Local, TimeDelta};
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A full scan of a big disk can take many hours.
const SCAN_LIMIT: Duration = Duration::from_secs(48 * 3600);
const UPDATE_LIMIT: Duration = Duration::from_secs(15 * 60);

fn tool() -> PathBuf {
    let programs = platform::env("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into());
    Path::new(&programs).join(r"Windows Defender\MpCmdRun.exe")
}

/// The scan itself runs inside the Defender service; it stops when our
/// MpCmdRun ends. (`-Scan -Cancel` needs admin rights and is not used.)
pub fn scan(target: &Target, progress: &Progress) -> Result<Report, String> {
    let mut command = tools::quiet(&tool());
    command.arg("-Scan").arg("-ScanType");
    match target {
        Target::Quick => command.arg("1"),
        Target::Full => command.arg("2"),
        Target::Folder(path) => command.arg("3").arg("-File").arg(path),
    };
    // The history has whole seconds.
    let started = Local::now() - TimeDelta::seconds(1);
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let Some(status) = tools::wait(&mut child, progress, SCAN_LIMIT).map_err(|e| e.to_string())? else {
        return Err("stopped".into());
    };
    report(status.code(), since(ask()?, started))
}

/// Exit code 2 means either "threats left" or "the scan failed"; the history tells which.
fn report(code: Option<i32>, threats: Vec<Threat>) -> Result<Report, String> {
    if code != Some(0) && threats.is_empty() {
        return Err(format!("MpCmdRun ended with {code:?}"));
    }
    Ok(Report { files: None, unreadable: 0, threats })
}

pub fn update() -> Result<(), String> {
    let mut child = tools::quiet(&tool()).arg("-SignatureUpdate").spawn().map_err(|e| e.to_string())?;
    match tools::wait(&mut child, &Progress::default(), UPDATE_LIMIT).map_err(|e| e.to_string())? {
        Some(status) if status.success() => Ok(()),
        status => Err(format!("MpCmdRun ended with {status:?}")),
    }
}

/// Elevated side only. Windows restarts by itself and scans before it starts.
pub fn offline_scan() -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Windows only".into());
    }
    let answer = tools::run_powershell(OFFLINE_SCAN);
    if answer.trim() == "ok" { Ok(()) } else { Err("the offline scan did not start".into()) }
}

const OFFLINE_SCAN: &str = r#"
$ErrorActionPreference = 'Stop'
$r = Invoke-CimMethod -Namespace root/Microsoft/Windows/Defender -ClassName MSFT_MpWDOScan -MethodName Start
if ($r.ReturnValue -eq 0) { 'ok' }
"#;

/// Numbers instead of texts, which follow the display language. Any error ends it
/// without an answer, so "could not be read" never looks like "no threats".
const HISTORY_QUERY: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
function Iso($d) { if ($d) { $d.ToString('yyyy-MM-ddTHH:mm:ssK') } }
$ns = 'root/Microsoft/Windows/Defender'
$known = @{}
Get-CimInstance -Namespace $ns -ClassName MSFT_MpThreat | ForEach-Object { $known["$($_.ThreatID)"] = $_ }
$list = @(Get-CimInstance -Namespace $ns -ClassName MSFT_MpThreatDetection | ForEach-Object {
  $t = $known["$($_.ThreatID)"]
  @{ id = "$($_.ThreatID)"; name = "$($t.ThreatName)"; severity = $t.SeverityID; active = [bool]$t.IsActive
     status = $_.ThreatStatusID; first = (Iso $_.InitialDetectionTime); last = (Iso $_.LastThreatStatusChangeTime)
     resources = @($_.Resources) }
})
@{ threats = $list } | ConvertTo-Json -Depth 5 -Compress
"#;

#[derive(Deserialize)]
struct Detection {
    id: String,
    name: String,
    severity: Option<u64>,
    active: bool,
    status: Option<u64>,
    first: Option<String>,
    last: Option<String>,
    #[serde(default)]
    resources: Value,
}

/// A threat with the time of its last change, for telling new ones from old ones.
type Dated = (Threat, Option<DateTime<Local>>);

fn ask() -> Result<Vec<Dated>, String> {
    read(&tools::run_powershell(HISTORY_QUERY)).ok_or_else(|| "the Defender history could not be read".into())
}

/// None when Defender gave no answer.
fn read(text: &str) -> Option<Vec<Dated>> {
    let report: Value = serde_json::from_str(text).ok()?;
    let list = match report.get("threats")? {
        Value::Array(list) => list.clone(),
        Value::Null => vec![],
        one => vec![one.clone()], // PowerShell 5.1 may unwrap a list of one
    };
    let parse = |t: &Option<String>| Some(DateTime::parse_from_rfc3339(t.as_deref()?).ok()?.with_timezone(&Local));
    let mut out: Vec<Dated> = list
        .into_iter()
        .filter_map(|d| serde_json::from_value::<Detection>(d).ok())
        .map(|d| {
            let changed = parse(&d.last).max(parse(&d.first));
            let threat = Threat {
                name: if d.name.is_empty() { format!("ID {}", d.id) } else { d.name },
                severity: match d.severity {
                    Some(1) => Severity::Low,
                    Some(2) => Severity::Moderate,
                    Some(4) => Severity::High,
                    Some(5) => Severity::Severe,
                    _ => Severity::Unknown,
                },
                state: state(d.active, d.status),
                path: place(&d.resources),
                time: d.first.or(d.last),
            };
            (threat, changed)
        })
        .collect();
    out.sort_by_key(|(_, changed)| std::cmp::Reverse(*changed));
    Some(out)
}

fn state(active: bool, status: Option<u64>) -> State {
    match status {
        _ if active => State::Open,
        Some(2) => State::Cleaned,
        Some(3) => State::Quarantined,
        Some(4) => State::Removed,
        Some(5) => State::Allowed,
        Some(6) => State::Blocked,
        _ => State::Closed,
    }
}

/// "file:_C:\a.exe" is the file C:\a.exe; other kinds (registry, web page) stay readable.
fn place(resources: &Value) -> String {
    let all: Vec<&str> = match resources {
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        Value::String(one) => vec![one],
        _ => vec![],
    };
    let best = all.iter().find(|r| r.starts_with("file:")).or(all.first());
    best.map(|r| r.split_once(":_").map_or(*r, |(_, rest)| rest).to_string()).unwrap_or_default()
}

fn since(all: Vec<Dated>, started: DateTime<Local>) -> Vec<Threat> {
    all.into_iter().filter(|(_, changed)| changed.is_some_and(|c| c >= started)).map(|(t, _)| t).collect()
}

pub fn history() -> Result<Vec<Threat>, String> {
    Ok(ask()?.into_iter().map(|(t, _)| t).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes Defender find something, so it only runs in the workflow "Admin actions".
    #[cfg(windows)]
    #[test]
    #[ignore = "puts the EICAR test file on the disk"]
    fn a_real_folder_scan_reports_eicar() {
        assert!(std::env::var_os("CI").is_some(), "only for a throwaway CI machine");
        let dir = tempfile::tempdir().unwrap();
        // In two parts, so that neither this file nor the test program is a find itself.
        let text = [r"X5O!P%@AP[4\PZX54(P^)7CC)7}$EICAR-STANDARD-", "ANTIVIRUS-TEST-FILE!$H+H*"].concat();
        std::fs::write(dir.path().join("eicar.com"), text).unwrap();
        std::fs::write(dir.path().join("note.txt"), "clean").unwrap();
        let report = scan(&Target::Folder(dir.path().into()), &Progress::default()).unwrap();
        println!("{report:?}");
        assert_eq!(report.threats.len(), 1);
        assert!(report.threats[0].name.contains("EICAR"));
        assert!(report.threats[0].path.ends_with("eicar.com"));
        assert!(history().unwrap().iter().any(|t| t.name.contains("EICAR")));
    }

    const TWO: &str = r#"{"threats":[
        {"id":"1","name":"PUA:Win32/Old","severity":1,"active":false,"status":106,"first":"2025-05-16T09:55:34+07:00","last":"2025-05-22T09:14:12+07:00","resources":["file:_C:\\Users\\budi\\old.exe"]},
        {"id":"2","name":"Virus:DOS/Test","severity":5,"active":false,"status":3,"first":"2026-12-19T17:30:05+07:00","last":"2026-12-19T17:30:06+07:00","resources":["containerfile:_C:\\a.zip","file:_C:\\a.zip->test.com"]}]}"#;

    #[test]
    fn history_is_read_newest_first() {
        let got: Vec<_> = read(TWO).unwrap().into_iter().map(|(t, _)| t).collect();
        assert_eq!(got[0].name, "Virus:DOS/Test");
        assert_eq!((got[0].severity, got[0].state), (Severity::Severe, State::Quarantined));
        assert_eq!(got[0].path, r"C:\a.zip->test.com");
        assert_eq!((got[1].severity, got[1].state), (Severity::Low, State::Closed));
        assert_eq!(got[1].path, r"C:\Users\budi\old.exe");
    }

    #[test]
    fn only_threats_since_the_start_belong_to_a_scan() {
        let at = |t: &str| DateTime::parse_from_rfc3339(t).unwrap().with_timezone(&Local);
        assert_eq!(since(read(TWO).unwrap(), at("2026-12-19T17:30:00+07:00")).len(), 1);
        assert_eq!(since(read(TWO).unwrap(), at("2026-12-19T17:31:00+07:00")).len(), 0);
    }

    #[test]
    fn an_active_threat_is_open_whatever_its_status() {
        assert_eq!(state(true, Some(3)), State::Open);
        assert_eq!(state(false, Some(5)), State::Allowed);
        assert_eq!(state(false, None), State::Closed);
    }

    #[test]
    fn odd_answers_are_survived() {
        assert!(read(r#"{"threats":null}"#).unwrap().is_empty());
        let one = r#"{"threats":{"id":"7","name":"","severity":null,"active":true,"status":1,"first":null,"last":null,"resources":"regkey:_HKCU\\Run"}}"#;
        let got = read(one).unwrap();
        assert_eq!((got[0].0.name.as_str(), got[0].0.path.as_str()), ("ID 7", r"HKCU\Run"));
        assert!(since(got, Local::now()).is_empty(), "without a time it cannot be new");
    }

    #[test]
    fn no_answer_is_not_the_same_as_no_threats() {
        for silent in ["", "{}", "error: access denied"] {
            assert!(read(silent).is_none(), "{silent}");
        }
        assert!(read(r#"{"threats":[]}"#).is_some());
    }

    #[test]
    fn exit_code_two_is_a_failure_only_without_threats() {
        let threats = || read(TWO).unwrap().into_iter().map(|(t, _)| t).collect::<Vec<_>>();
        assert!(report(Some(2), vec![]).is_err());
        assert!(report(None, vec![]).is_err());
        assert_eq!(report(Some(2), threats()).unwrap().threats.len(), 2);
        assert_eq!(report(Some(0), threats()).unwrap().threats.len(), 2);
        assert!(report(Some(0), vec![]).unwrap().threats.is_empty());
    }
}
