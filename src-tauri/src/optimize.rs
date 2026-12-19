//! The optimize page: what the OS says about TRIM, hibernation, swap and
//! snapshots, and a few fixed actions done by the OS's own tools. Answers are
//! parsed here so every format is tested on every host.

use crate::applog;
use crate::cleaner::program;
use crate::paths::Os;
use crate::platform;
use crate::scan::Progress;
use crate::tools;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Trim {
    /// The disk is an SSD, or takes TRIM; None when the OS does not tell.
    pub supported: Option<bool>,
    pub enabled: Option<bool>,
    /// The OS does it by itself on a schedule.
    pub automatic: Option<bool>,
    pub last: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HibernationState {
    Full,
    /// Only Fast Startup; the Hibernate menu is gone.
    Reduced,
    Off,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hibernation {
    pub state: HibernationState,
    pub bytes: u64,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Swap {
    pub total: u64,
    pub used: u64,
    /// Compressed memory instead of disk space.
    pub zram: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Snapshots {
    pub count: usize,
    pub newest: Option<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub trim: Trim,
    /// Windows, when the computer can hibernate at all.
    pub hibernation: Option<Hibernation>,
    /// Linux.
    pub swap: Option<Swap>,
    /// macOS.
    pub snapshots: Option<Snapshots>,
}

/// `logs` is Resik's own log: the OS only dates the runs of its own schedule.
pub fn status(logs: &Path) -> Report {
    let mut report = system_status();
    report.trim.last = later(report.trim.last, last_own_trim(logs));
    report
}

fn last_own_trim(logs: &Path) -> Option<String> {
    let done = |e: &Value| e["data"]["action"] == "trim" && e["data"]["answer"]["status"] == "done";
    applog::read(logs, "optimize").into_iter().find(done)?["time"].as_str().map(String::from)
}

/// The later of two dates, which may be in different time zones.
fn later(a: Option<String>, b: Option<String>) -> Option<String> {
    let time = |d: &Option<String>| d.as_deref().and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok());
    if time(&b) > time(&a) { b } else { a }
}

fn system_status() -> Report {
    match Os::current() {
        Os::Windows => Report {
            trim: parse_windows_trim(&tools::run_powershell(WINDOWS_TRIM)),
            hibernation: platform::hibernation(),
            ..Report::default()
        },
        Os::Mac => Report {
            trim: parse_mac_trim(&tools::output(
                Path::new("/usr/sbin/system_profiler"),
                &["SPNVMeDataType", "SPSerialATADataType", "-json"],
            )),
            snapshots: parse_snapshots(&tools::output(
                Path::new("/usr/bin/tmutil"),
                &["listlocalsnapshots", "/"],
            )),
            ..Report::default()
        },
        Os::Linux => Report {
            trim: Trim { supported: linux_discard(Path::new("/sys/block")), ..linux_timer() },
            swap: std::fs::read_to_string("/proc/swaps").ok().map(|text| parse_swaps(&text)),
            ..Report::default()
        },
    }
}

/// CIM numbers, because texts follow the display language. Each part may fail alone.
const WINDOWS_TRIM: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$ns = 'root/Microsoft/Windows/Storage'
$letter = $env:SystemDrive.Substring(0, 1)
$part = Get-CimInstance -Namespace $ns -ClassName MSFT_Partition | Where-Object { $_.DriveLetter -eq $letter }
$media = if ($part) {
  $disk = Get-CimInstance -Namespace $ns -ClassName MSFT_PhysicalDisk -Filter "DeviceId='$($part.DiskNumber)'"
  $disk.CimInstanceProperties['MediaType'].Value
}
$off = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem').DisableDeleteNotification
$task = Get-ScheduledTask -TaskPath '\Microsoft\Windows\Defrag\' -TaskName ScheduledDefrag
$last = ($task | Get-ScheduledTaskInfo).LastRunTime
@{ media = $media; off = $off; task = $(if ($task) { [int]$task.State })
   last = $(if ($last) { $last.ToString('yyyy-MM-ddTHH:mm:ssK') }) } | ConvertTo-Json -Compress
"#;

fn parse_windows_trim(text: &str) -> Trim {
    let Ok(report) = serde_json::from_str::<Value>(text) else { return Trim::default() };
    Trim {
        supported: match report["media"].as_u64() {
            Some(3) => Some(false),
            Some(4) => Some(true),
            _ => None,
        },
        // Windows leaves the value out when TRIM has its default: on.
        enabled: Some(report["off"].as_u64().unwrap_or(0) == 0),
        automatic: report["task"].as_u64().map(|state| state != 1),
        // "Never ran" is a date in 1999.
        last: report["last"].as_str().filter(|d| *d > "2000").map(String::from),
    }
}

fn parse_mac_trim(text: &str) -> Trim {
    fn answers(value: &Value, out: &mut Vec<bool>) {
        match value {
            Value::Array(list) => list.iter().for_each(|v| answers(v, out)),
            Value::Object(map) => {
                for (key, value) in map {
                    match value.as_str() {
                        Some(text) if key.ends_with("trim_support") => out.push(text == "Yes"),
                        _ => answers(value, out),
                    }
                }
            }
            _ => {}
        }
    }
    let mut found = vec![];
    answers(&serde_json::from_str(text).unwrap_or_default(), &mut found);
    let enabled = (!found.is_empty()).then(|| found.contains(&true));
    Trim { enabled, ..Trim::default() }
}

/// None when tmutil gave no answer at all.
fn parse_snapshots(text: &str) -> Option<Snapshots> {
    if text.trim().is_empty() {
        return None;
    }
    let mut dates: Vec<&str> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("com.apple.TimeMachine."))
        .map(|l| l.trim_end_matches(".local"))
        .collect();
    dates.sort_unstable();
    let newest = dates
        .last()
        .and_then(|d| chrono::NaiveDateTime::parse_from_str(d, "%Y-%m-%d-%H%M%S").ok())
        .and_then(|d| d.and_local_timezone(chrono::Local).earliest())
        .map(|d| d.to_rfc3339());
    Some(Snapshots { count: dates.len(), newest })
}

/// Whether any real disk accepts discards.
fn linux_discard(blocks: &Path) -> Option<bool> {
    let virtual_disk = |name: &str| ["loop", "zram", "ram", "sr"].iter().any(|p| name.starts_with(p));
    let mut answer = None;
    for block in std::fs::read_dir(blocks).ok()?.flatten() {
        if virtual_disk(&block.file_name().to_string_lossy()) {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(block.path().join("queue/discard_max_bytes")) {
            let takes = text.trim().parse::<u64>().is_ok_and(|n| n > 0);
            answer = Some(answer.unwrap_or(false) || takes);
        }
    }
    answer
}

fn linux_timer() -> Trim {
    let Some(systemctl) = tools::find("systemctl") else { return Trim::default() };
    let state = tools::output(&systemctl, &["show", "fstrim.timer", "--property=LoadState,ActiveState"]);
    // Older systemd does not know the option and answers nothing; the date is then left out.
    let last = tools::output(&systemctl, &["show", "fstrim.timer", "--property=LastTriggerUSec", "--timestamp=unix"]);
    parse_timer(&state, &last)
}

fn parse_timer(state: &str, last: &str) -> Trim {
    let has = |line: &str| state.lines().any(|l| l.trim() == line);
    let seconds = last.trim().strip_prefix("LastTriggerUSec=@").and_then(|s| s.parse::<i64>().ok());
    Trim {
        automatic: state.contains("ActiveState=").then(|| has("LoadState=loaded") && has("ActiveState=active")),
        last: seconds
            .filter(|s| *s > 0)
            .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
            .map(|d| d.with_timezone(&chrono::Local).to_rfc3339()),
        ..Trim::default()
    }
}

fn parse_swaps(text: &str) -> Swap {
    let mut swap = Swap { total: 0, used: 0, zram: false };
    for line in text.lines().skip(1) {
        // The name may hold spaces (written as \040), the numbers come from the end.
        let parts: Vec<&str> = line.split_whitespace().collect();
        let [name, _, size, used, _] = parts[..] else { continue };
        let bytes = |kib: &str| kib.parse::<u64>().unwrap_or(0) * 1024;
        swap.total += bytes(size);
        swap.used += bytes(used);
        swap.zram |= name.starts_with("/dev/zram");
    }
    swap
}

// ---------------------------------------------------------------- actions

/// All that may be asked for. The elevated side accepts these names and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Trim,
    ComponentCleanup,
    HibernateFull,
    HibernateReduced,
    HibernateOff,
    /// Reads only, but Windows tells it to admins alone.
    RestorePoints,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePoints {
    pub count: u64,
    pub newest: Option<String>,
    pub used: u64,
    /// The most Windows may use; None without a limit or with protection off.
    pub limit: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    pub restart_needed: bool,
    pub restore_points: Option<RestorePoints>,
}

#[derive(Debug, PartialEq)]
struct Step {
    tool: &'static str,
    args: Vec<String>,
    /// A failure here does not matter.
    optional: bool,
}

fn steps(os: Os, action: Action, drive: &str) -> Option<Vec<Step>> {
    let step = |tool, args: &[&str]| Step { tool, args: args.iter().map(|a| a.to_string()).collect(), optional: false };
    Some(match (os, action) {
        (Os::Windows, Action::Trim) => vec![step("defrag.exe", &[drive, "/L"])],
        (Os::Windows, Action::ComponentCleanup) => {
            vec![step("Dism.exe", &["/Online", "/Cleanup-Image", "/StartComponentCleanup", "/NoRestart"])]
        }
        (Os::Windows, Action::HibernateOff) => vec![step("powercfg.exe", &["/hibernate", "off"])],
        (Os::Windows, Action::HibernateFull) => {
            vec![step("powercfg.exe", &["/hibernate", "on"]), step("powercfg.exe", &["/hibernate", "/type", "full"])]
        }
        // Windows refuses the small type while a size of its own is set.
        (Os::Windows, Action::HibernateReduced) => vec![
            Step { optional: true, ..step("powercfg.exe", &["/hibernate", "/size", "0"]) },
            step("powercfg.exe", &["/hibernate", "/type", "reduced"]),
        ],
        (Os::Linux, Action::Trim) => vec![step("fstrim", &["--all"])],
        _ => return None,
    })
}

/// Admin tools come from the system folders only.
fn tool_path(os: Os, tool: &str) -> Option<PathBuf> {
    if os == Os::Windows {
        let path = Path::new(&platform::env("SystemRoot")?).join("System32").join(tool);
        return path.is_file().then_some(path);
    }
    program::find(os, tool, true, &platform::env)
}

const LIMIT: Duration = Duration::from_secs(3 * 60 * 60);

/// Needs admin rights. `progress` holds the percentage, where the tool tells one.
pub fn run(action: Action, progress: &Progress) -> Result<Done, String> {
    let os = Os::current();
    if (os, action) == (Os::Windows, Action::RestorePoints) {
        let restore_points = parse_restore_points(&tools::run_powershell(RESTORE_POINTS));
        let restore_points = Some(restore_points.ok_or("the restore points could not be read")?);
        return Ok(Done { restore_points, ..Done::default() });
    }
    let drive = system_drive();
    let mut done = Done::default();
    for step in steps(os, action, &drive).ok_or("not available on this system")? {
        let tool = tool_path(os, step.tool).ok_or_else(|| format!("{} not found", step.tool))?;
        match ended(step.tool, run_tool(&tool, &step.args, progress)?) {
            Ok(restart) => done.restart_needed |= restart,
            Err(_) if step.optional => {}
            Err(e) => return Err(e),
        }
    }
    Ok(done)
}

/// "C:" on Windows, "/" elsewhere.
pub fn system_drive() -> String {
    if !cfg!(windows) {
        return "/".into();
    }
    platform::env("SystemRoot").and_then(|root| root.get(..2).map(String::from)).unwrap_or_else(|| "C:".into())
}

fn run_tool(tool: &Path, args: &[String], progress: &Progress) -> Result<Option<i32>, String> {
    let mut child = tools::quiet(tool).args(args).stdout(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let mut out = child.stdout.take().ok_or("no output")?;
    let status = std::thread::scope(|threads| {
        threads.spawn(move || {
            let mut buffer = [0; 1024];
            let mut tail = String::new();
            while let Ok(n @ 1..) = out.read(&mut buffer) {
                tail.push_str(&String::from_utf8_lossy(&buffer[..n]));
                if let Some(percent) = last_percent(&tail) {
                    progress.set(percent, 0);
                }
                // Keep the unfinished end only; DISM redraws one line over and over.
                let cut = tail.rfind(['\r', '\n']).map_or(0, |i| i + 1);
                tail.drain(..cut);
            }
        });
        tools::wait(&mut child, progress, LIMIT)
    });
    Ok(status.map_err(|e| e.to_string())?.ok_or("stopped")?.code())
}

/// "[=====      20.0%      ]", with a comma in some languages.
fn last_percent(text: &str) -> Option<u64> {
    let before = &text[..text.rfind('%')?];
    let start = before.rfind(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').map_or(0, |i| {
        i + before[i..].chars().next().map_or(1, char::len_utf8)
    });
    let whole = before[start..].split(['.', ',']).next()?;
    whole.parse().ok().filter(|p| *p <= 100)
}

/// Ok(true) means Windows wants a restart to finish.
fn ended(tool: &str, code: Option<i32>) -> Result<bool, String> {
    match (tool, code) {
        (_, Some(0)) => Ok(false),
        ("Dism.exe", Some(3010)) => Ok(true),
        // Some file systems were trimmed, others do not support it.
        ("fstrim", Some(64)) => Ok(false),
        (_, Some(code)) => Err(format!("{tool} ended with code {code}")),
        (_, None) => Err(format!("{tool} was stopped")),
    }
}

/// Any error ends it without an answer, so "could not be read" never looks like "none".
const RESTORE_POINTS: &str = r#"
$ErrorActionPreference = 'Stop'
$volume = (Get-CimInstance Win32_Volume -Filter "DriveLetter='$env:SystemDrive'").DeviceID
$storage = @(Get-CimInstance Win32_ShadowStorage | Where-Object { $_.Volume.DeviceID -eq $volume })
$points = @(Get-CimInstance -Namespace root/default -ClassName SystemRestore)
$newest = $points | ForEach-Object { "$($_.CreationTime)".Substring(0, 14) } | Sort-Object | Select-Object -Last 1
$used = 0; $limit = $null
foreach ($s in $storage) { $used += $s.UsedSpace; $limit += $s.MaxSpace }
@{ count = $points.Count; newest = $newest; used = $used; limit = $limit } | ConvertTo-Json -Compress
"#;

fn parse_restore_points(text: &str) -> Option<RestorePoints> {
    let report: Value = serde_json::from_str(text).ok()?;
    let newest = report["newest"]
        .as_str()
        // Stored in UTC.
        .and_then(|d| chrono::NaiveDateTime::parse_from_str(d, "%Y%m%d%H%M%S").ok())
        .map(|d| d.and_utc().with_timezone(&chrono::Local).to_rfc3339());
    Some(RestorePoints {
        count: report["count"].as_u64()?,
        newest,
        used: report["used"].as_u64()?,
        // "No limit" is the largest number the field can hold.
        limit: report["limit"].as_u64().filter(|n| *n > 0 && *n < i64::MAX as u64),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trim_by_resik_counts_as_the_last_run() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(last_own_trim(dir.path()), None);
        let add = |day, action: &str, status: &str| {
            let now = chrono::TimeZone::with_ymd_and_hms(&chrono::Local, 2026, 12, day, 0, 22, 57).unwrap();
            let data = serde_json::json!({ "action": action, "answer": { "status": status } });
            applog::append(dir.path(), now, "optimize", applog::Trigger::Manual, data).unwrap();
            now.to_rfc3339()
        };
        let own = add(20, "trim", "done");
        add(21, "trim", "cancelled");
        add(22, "restore-points", "done");
        assert_eq!(last_own_trim(dir.path()), Some(own.clone()));

        let schedule = Some("2026-12-12T18:03:03+07:00".to_string());
        assert_eq!(later(schedule.clone(), Some(own.clone())), Some(own.clone()));
        assert_eq!(later(schedule.clone(), None), schedule);
        assert_eq!(later(None, Some(own.clone())), Some(own));
        // 01:00 in Jakarta is earlier than 20:00 UTC the day before.
        let utc = Some("2026-12-19T20:00:00Z".to_string());
        assert_eq!(later(utc.clone(), Some("2026-12-20T01:00:00+07:00".into())), utc);
        assert_eq!(later(None, None), None);
    }

    #[test]
    fn windows_trim_report() {
        let got = parse_windows_trim(r#"{"media":4,"off":0,"task":3,"last":"2026-12-12T18:03:03+07:00"}"#);
        assert_eq!(
            got,
            Trim {
                supported: Some(true),
                enabled: Some(true),
                automatic: Some(true),
                last: Some("2026-12-12T18:03:03+07:00".into())
            }
        );
        let other = parse_windows_trim(r#"{"media":3,"off":1,"task":1,"last":"1999-11-30T00:00:00+07:00"}"#);
        assert_eq!(
            other,
            Trim { supported: Some(false), enabled: Some(false), automatic: Some(false), last: None }
        );
        let missing = parse_windows_trim(r#"{"media":null,"off":null,"task":null,"last":null}"#);
        assert_eq!((missing.supported, missing.enabled, missing.automatic), (None, Some(true), None));
        assert_eq!(parse_windows_trim(""), Trim::default());
    }

    #[test]
    fn mac_trim_and_snapshots() {
        let nvme = r#"{"SPNVMeDataType":[{"_name":"c","_items":[{"_name":"APPLE SSD","spnvme_trim_support":"Yes"}]}],"SPSerialATADataType":[]}"#;
        assert_eq!(parse_mac_trim(nvme).enabled, Some(true));
        let sata = r#"{"SPSerialATADataType":[{"_items":[{"spsata_trim_support":"No"}]}]}"#;
        assert_eq!(parse_mac_trim(sata).enabled, Some(false));
        assert_eq!(parse_mac_trim("").enabled, None);

        let text = "Snapshots for disk /:\ncom.apple.TimeMachine.2026-12-18-101500.local\ncom.apple.TimeMachine.2026-12-17-091500.local\ncom.apple.os.update-ABC\n";
        let got = parse_snapshots(text).unwrap();
        assert_eq!(got.count, 2);
        assert!(got.newest.unwrap().starts_with("2026-12-18T10:15:00"));
        assert_eq!(parse_snapshots("Snapshots for disk /:\n"), Some(Snapshots { count: 0, newest: None }));
        assert_eq!(parse_snapshots(""), None);
    }

    #[test]
    fn linux_timer_states() {
        let on = parse_timer("LoadState=loaded\nActiveState=active\n", "LastTriggerUSec=@1765497600\n");
        assert_eq!(on.automatic, Some(true));
        assert!(on.last.unwrap().starts_with("2025-12-1"));
        let off = parse_timer("LoadState=loaded\nActiveState=inactive\n", "LastTriggerUSec=\n");
        assert_eq!((off.automatic, off.last), (Some(false), None));
        assert_eq!(parse_timer("LoadState=not-found\nActiveState=inactive\n", "").automatic, Some(false));
        assert_eq!(parse_timer("", "").automatic, None);
    }

    #[test]
    fn linux_discard_skips_virtual_disks() {
        let dir = tempfile::tempdir().unwrap();
        let disk = |name: &str, max: &str| {
            let queue = dir.path().join(name).join("queue");
            std::fs::create_dir_all(&queue).unwrap();
            std::fs::write(queue.join("discard_max_bytes"), max).unwrap();
        };
        assert_eq!(linux_discard(dir.path()), None);
        disk("loop0", "4096\n");
        disk("zram0", "4096\n");
        assert_eq!(linux_discard(dir.path()), None);
        disk("sda", "0\n");
        assert_eq!(linux_discard(dir.path()), Some(false));
        disk("nvme0n1", "2199023255040\n");
        assert_eq!(linux_discard(dir.path()), Some(true));
        assert_eq!(linux_discard(&dir.path().join("missing")), None);
    }

    #[test]
    fn swaps_are_summed() {
        let head = "Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n";
        assert_eq!(parse_swaps(head), Swap { total: 0, used: 0, zram: false });
        let two = format!("{head}/dev/sda2 partition 1024 512 -2\n/dev/zram0 partition 2048 0 100\n");
        assert_eq!(parse_swaps(&two), Swap { total: 3072 * 1024, used: 512 * 1024, zram: true });
    }

    #[test]
    fn each_system_only_runs_its_own_actions() {
        for action in [Action::ComponentCleanup, Action::HibernateFull, Action::HibernateOff, Action::HibernateReduced] {
            assert!(steps(Os::Windows, action, "C:").is_some());
            assert!(steps(Os::Linux, action, "/").is_none() && steps(Os::Mac, action, "/").is_none());
        }
        assert!(steps(Os::Mac, Action::Trim, "/").is_none(), "macOS is only informed");
        let trim = steps(Os::Windows, Action::Trim, "C:").unwrap();
        assert_eq!((trim[0].tool, trim[0].args.join(" ")), ("defrag.exe", "C: /L".to_string()));
        // A component clean-up must never make updates permanent.
        let cleanup = steps(Os::Windows, Action::ComponentCleanup, "C:").unwrap();
        assert!(!cleanup[0].args.iter().any(|a| a.eq_ignore_ascii_case("/ResetBase")));
    }

    #[test]
    fn unknown_actions_are_refused() {
        assert_eq!(serde_json::from_str::<Action>("\"hibernate-off\"").unwrap(), Action::HibernateOff);
        for bad in ["\"format\"", "\"Trim\"", "[\"trim\", \"D:\"]", "{\"trim\":\"D:\"}"] {
            assert!(serde_json::from_str::<Action>(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn dism_percentages() {
        assert_eq!(last_percent("\r[===     5.8%      ] \r[=====   20.0%      ] "), Some(20));
        assert_eq!(last_percent("[==========100,0%==========]"), Some(100));
        assert_eq!(last_percent("é20%"), Some(20));
        assert_eq!(last_percent("Version: 10.0"), None);
        assert_eq!(last_percent("%"), None);
    }

    #[test]
    fn exit_codes() {
        assert_eq!(ended("Dism.exe", Some(0)), Ok(false));
        assert_eq!(ended("Dism.exe", Some(3010)), Ok(true));
        assert_eq!(ended("fstrim", Some(64)), Ok(false));
        assert!(ended("fstrim", Some(32)).is_err());
        assert!(ended("powercfg.exe", Some(3010)).is_err());
        assert!(ended("Dism.exe", None).is_err());
    }

    #[test]
    fn restore_point_report() {
        let got = parse_restore_points(r#"{"count":2,"newest":"20261218021530","used":8589934592,"limit":10737418240}"#);
        let got = got.unwrap();
        assert_eq!((got.count, got.used, got.limit), (2, 8 << 30, Some(10 << 30)));
        let newest = chrono::DateTime::parse_from_rfc3339(&got.newest.unwrap()).unwrap();
        assert_eq!(newest.to_utc().to_rfc3339(), "2026-12-18T02:15:30+00:00");
        let none = parse_restore_points(r#"{"count":0,"newest":null,"used":0,"limit":null}"#).unwrap();
        assert_eq!(none, RestorePoints::default());
        let unlimited = parse_restore_points(r#"{"count":0,"newest":null,"used":0,"limit":18446744073709551615}"#);
        assert_eq!(unlimited.unwrap().limit, None);
        assert_eq!(parse_restore_points(""), None);
        assert_eq!(parse_restore_points("{}"), None);
    }

    // Reads this computer only.
    #[test]
    fn status_of_this_computer() {
        let report = status(Path::new(""));
        assert_eq!(report.swap.is_some(), cfg!(target_os = "linux"));
        assert!(cfg!(windows) || report.hibernation.is_none());
        #[cfg(windows)]
        assert!(report.trim.enabled.is_some());
    }

    #[cfg(windows)]
    #[test]
    fn windows_tools_exist_and_progress_is_read() {
        for tool in ["defrag.exe", "Dism.exe", "powercfg.exe"] {
            assert!(tool_path(Os::Windows, tool).is_some(), "{tool}");
        }
        assert!(tool_path(Os::Windows, "missing.exe").is_none());
        let progress = Progress::default();
        let cmd = tool_path(Os::Windows, "cmd.exe").unwrap();
        let args = ["/c", "echo [== 42.0% ]& exit 5"].map(String::from);
        assert_eq!(run_tool(&cmd, &args, &progress), Ok(Some(5)));
        assert_eq!(progress.snapshot().0, 42);
    }
}
