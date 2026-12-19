//! Virus protection and drive health, read once when the overview opens.
//! The questions go to tools the OS already has; answers are parsed here so
//! every format is tested on every host.

use crate::paths::Os;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VirusState {
    Active,
    /// Another antivirus is in charge (Defender only).
    Passive,
    Off,
    /// ClamAV is present.
    Installed,
    /// ClamAV is not present.
    Missing,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Virus {
    pub state: VirusState,
    pub real_time: bool,
    pub definition_age_days: Option<u32>,
    pub last_scan: Option<String>,
}

impl Virus {
    fn only(state: VirusState) -> Self {
        Self { state, real_time: false, definition_age_days: None, last_scan: None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Health {
    Healthy,
    Warning,
    Failing,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct Drive {
    pub name: String,
    pub bytes: u64,
    pub health: Health,
}

#[derive(Debug, Clone, Serialize)]
pub struct Details {
    pub virus: Virus,
    /// Empty when the OS does not tell; the page then leaves the section out.
    pub drives: Vec<Drive>,
}

pub fn details() -> Details {
    match Os::current() {
        Os::Windows => parse_windows(&output(&powershell(), &["-NoProfile", "-NonInteractive", "-Command", WINDOWS_QUERY])),
        Os::Mac => Details {
            virus: clamav(),
            drives: parse_macos_drives(&output(
                Path::new("/usr/sbin/system_profiler"),
                &["SPNVMeDataType", "-json"],
            )),
        },
        Os::Linux => Details { virus: clamav(), drives: linux_drives() },
    }
}

/// Run a program without a console window; any failure reads as "no answer".
fn output(program: &Path, args: &[&str]) -> String {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// Full path, so a powershell.exe elsewhere on PATH is never started.
fn powershell() -> PathBuf {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    Path::new(&windows).join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
}

/// CIM numbers instead of the Get-* cmdlets' texts, which follow the display language.
const WINDOWS_QUERY: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
function Iso($d) { if ($d) { $d.ToString('yyyy-MM-ddTHH:mm:ssK') } }
$s = Get-CimInstance -Namespace root/Microsoft/Windows/Defender -ClassName MSFT_MpComputerStatus
$v = if ($s) {
  $last = @($s.QuickScanEndTime, $s.FullScanEndTime) | Where-Object { $_ } | Sort-Object | Select-Object -Last 1
  @{ mode = "$($s.AMRunningMode)"; enabled = [bool]$s.AntivirusEnabled; realTime = [bool]$s.RealTimeProtectionEnabled
     age = $s.AntivirusSignatureAge; lastScan = (Iso $last) }
}
$d = @(Get-CimInstance -Namespace root/Microsoft/Windows/Storage -ClassName MSFT_PhysicalDisk |
  ForEach-Object { @{ name = "$($_.FriendlyName)".Trim(); size = $_.Size; health = $_.HealthStatus } })
@{ defender = $v; disks = $d } | ConvertTo-Json -Depth 4 -Compress
"#;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Defender {
    mode: String,
    enabled: bool,
    real_time: bool,
    age: Option<u64>,
    last_scan: Option<String>,
}

fn parse_windows(text: &str) -> Details {
    let report: Value = serde_json::from_str(text).unwrap_or_default();
    let virus = match serde_json::from_value::<Defender>(report["defender"].clone()) {
        Ok(d) => Virus {
            state: if d.mode.contains("Passive") || d.mode.contains("EDR") {
                VirusState::Passive
            } else if d.enabled && d.mode == "Normal" {
                VirusState::Active
            } else {
                VirusState::Off
            },
            real_time: d.real_time,
            // "Never updated" is reported as the largest number the field can hold.
            definition_age_days: d.age.filter(|a| *a < 65_535).map(|a| a as u32),
            last_scan: d.last_scan,
        },
        Err(_) => Virus::only(VirusState::Unknown),
    };
    let disks = match &report["disks"] {
        Value::Array(list) => list.iter().collect(),
        Value::Null => vec![],
        one => vec![one],
    };
    let drives = disks
        .into_iter()
        .map(|d| Drive {
            name: text_of(&d["name"]),
            bytes: d["size"].as_u64().unwrap_or(0),
            health: match d["health"].as_u64() {
                Some(0) => Health::Healthy,
                Some(1) => Health::Warning,
                Some(2) => Health::Failing,
                _ => Health::Unknown,
            },
        })
        .collect();
    Details { virus, drives }
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn parse_macos_drives(text: &str) -> Vec<Drive> {
    let report: Value = serde_json::from_str(text).unwrap_or_default();
    let controllers = report["SPNVMeDataType"].as_array().cloned().unwrap_or_default();
    controllers
        .iter()
        .flat_map(|c| c["_items"].as_array().cloned().unwrap_or_default())
        .map(|d| Drive {
            name: text_of(&d["_name"]),
            bytes: d["size_in_bytes"].as_u64().unwrap_or(0),
            health: match d["smart_status"].as_str() {
                Some("Verified") => Health::Healthy,
                Some("Failing") => Health::Failing,
                _ => Health::Unknown,
            },
        })
        .collect()
}

fn parse_smartctl(text: &str) -> Option<Drive> {
    let report: Value = serde_json::from_str(text).ok()?;
    let passed = report["smart_status"]["passed"].as_bool()?;
    Some(Drive {
        name: text_of(&report["model_name"]),
        bytes: report["user_capacity"]["bytes"].as_u64().unwrap_or(0),
        health: if passed { Health::Healthy } else { Health::Failing },
    })
}

fn linux_drives() -> Vec<Drive> {
    let Some(smartctl) = find_tool("smartctl") else { return vec![] };
    let Ok(blocks) = std::fs::read_dir("/sys/block") else { return vec![] };
    blocks
        .flatten()
        .map(|b| b.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("nvme") || name.starts_with("sd"))
        .filter_map(|name| parse_smartctl(&output(&smartctl, &["-j", "-i", "-H", &format!("/dev/{name}")])))
        .collect()
}

fn clamav() -> Virus {
    let found = find_tool("clamscan").or_else(|| find_tool("clamdscan"));
    Virus::only(if found.is_some() { VirusState::Installed } else { VirusState::Missing })
}

/// Apps started from a desktop often have a short PATH, so usual folders are added.
fn find_tool(name: &str) -> Option<PathBuf> {
    let path = std::env::var("PATH").unwrap_or_default();
    path.split(':')
        .chain(["/usr/bin", "/usr/sbin", "/usr/local/bin", "/opt/homebrew/bin", "/home/linuxbrew/.linuxbrew/bin"])
        .filter(|dir| dir.starts_with('/'))
        .map(|dir| Path::new(dir).join(name))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS: &str = r#"{"defender":{"mode":"Normal","enabled":true,"realTime":true,"age":0,"lastScan":"2026-12-18T09:30:00+07:00"},
        "disks":[{"name":"NVMe KIOXIA 512GB","size":512110190592,"health":0},{"name":"HDD","size":1000,"health":1},{"name":"Old","size":5,"health":2}]}"#;

    #[test]
    fn windows_defender_active() {
        let d = parse_windows(WINDOWS);
        let v = d.virus;
        assert_eq!(v.state, VirusState::Active);
        assert!(v.real_time);
        assert_eq!(v.definition_age_days, Some(0));
        assert_eq!(v.last_scan.as_deref(), Some("2026-12-18T09:30:00+07:00"));
        let health: Vec<_> = d.drives.iter().map(|s| s.health).collect();
        assert_eq!(health, [Health::Healthy, Health::Warning, Health::Failing]);
    }

    #[test]
    fn windows_defender_passive_off_and_never_updated() {
        let state = |mode: &str, enabled: bool| {
            let text = format!(
                r#"{{"defender":{{"mode":"{mode}","enabled":{enabled},"realTime":false,"age":4294967295,"lastScan":null}},"disks":null}}"#
            );
            parse_windows(&text).virus
        };
        assert_eq!(state("Passive Mode", true).state, VirusState::Passive);
        assert_eq!(state("Normal", false).state, VirusState::Off);
        assert_eq!(state("Not running", true).state, VirusState::Off);
        assert_eq!(state("Normal", true).definition_age_days, None);
    }

    // PowerShell 5.1 writes a one-item list as a plain object.
    #[test]
    fn windows_single_disk_and_missing_parts() {
        let d = parse_windows(r#"{"defender":null,"disks":{"name":"SSD","size":10,"health":0}}"#);
        assert_eq!(d.virus.state, VirusState::Unknown);
        assert_eq!(d.drives.len(), 1);
        let broken = parse_windows("not json");
        assert_eq!(broken.virus.state, VirusState::Unknown);
        assert!(broken.drives.is_empty());
    }

    #[test]
    fn macos_nvme_report() {
        let text = r#"{"SPNVMeDataType":[{"_name":"Apple SSD Controller","_items":[
            {"_name":"APPLE SSD AP0512Q","size_in_bytes":500277792768,"smart_status":"Verified"}]}]}"#;
        let got = parse_macos_drives(text);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].name.as_str(), got[0].health), ("APPLE SSD AP0512Q", Health::Healthy));
        assert_eq!(got[0].bytes, 500_277_792_768);
        assert_eq!(parse_macos_drives(&text.replace("Verified", "Failing"))[0].health, Health::Failing);
        assert!(parse_macos_drives("").is_empty());
    }

    #[test]
    fn linux_smartctl_report() {
        let text = r#"{"model_name":"Samsung SSD 980","user_capacity":{"bytes":1000204886016},"smart_status":{"passed":true}}"#;
        let got = parse_smartctl(text).unwrap();
        assert_eq!((got.name.as_str(), got.health), ("Samsung SSD 980", Health::Healthy));
        assert_eq!(parse_smartctl(&text.replace("true", "false")).unwrap().health, Health::Failing);
        // Without admin rights smartctl answers without smart_status: show nothing.
        assert!(parse_smartctl(r#"{"model_name":"X"}"#).is_none());
    }
}
