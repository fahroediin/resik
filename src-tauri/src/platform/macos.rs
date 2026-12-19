use super::{Capabilities, Launch, VirusEngine, app_bundle, applescript_string, sh_quote};
use crate::processes::Raw;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};

pub fn capabilities() -> Capabilities {
    Capabilities {
        os: "macos",
        elevation: true,
        virus_engine: VirusEngine::ClamAv,
        scheduler: true,
        // Modern Login Items have no public API to switch them; Resik only lists them.
        startup_toggle: false,
    }
}

/// macOS user folders cannot be relocated; the guard's defaults cover them.
pub fn user_folders() -> Vec<String> {
    vec![]
}

pub fn elevation_exe() -> io::Result<PathBuf> {
    std::env::current_exe()
}

/// macOS admin dialog through `do shell script ... with administrator privileges`.
pub fn launch_elevated(exe: &Path, args: &[String]) -> io::Result<Launch> {
    let command = std::iter::once(exe.to_string_lossy().into_owned())
        .chain(args.iter().cloned())
        .map(|word| sh_quote(&word))
        .collect::<Vec<_>>()
        .join(" ");
    let script = format!("do shell script {} with administrator privileges", applescript_string(&command));
    let output = Command::new("/usr/bin/osascript").arg("-e").arg(script).output()?;
    if output.status.success() {
        return Ok(Launch::Exited(0));
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("(-128)") {
        // -128 = userCanceledErr
        return Ok(Launch::Cancelled);
    }
    Ok(Launch::Exited(output.status.code().unwrap_or(1).max(1)))
}

fn read_processes(which: ProcessesToUpdate<'_>, what: ProcessRefreshKind) -> Vec<Raw> {
    let Ok(mut system) = System::new() else { return vec![] };
    system.refresh_processes_specifics(which, true, what);
    system
        .processes()
        .values()
        .filter(|p| p.status() != ProcessStatus::Zombie)
        .map(|p| {
            let exe = p.exe().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
            let name = p.name().to_string_lossy().into_owned();
            let name = if name.is_empty() { format!("pid {}", p.pid()) } else { name };
            let disk = p.disk_usage();
            Raw {
                pid: p.pid().as_u32(),
                parent: p.parent().map_or(0, Pid::as_u32),
                app: app_bundle(&exe).map(String::from).unwrap_or_else(|| name.clone()),
                name,
                memory: p.memory(),
                cpu_time: std::time::Duration::from_millis(p.accumulated_cpu_time()),
                io: disk.total_read_bytes.saturating_add(disk.total_written_bytes),
                started: p.start_time(),
            }
        })
        .filter(|p| p.pid != 0)
        .collect()
}

pub fn processes() -> Vec<Raw> {
    let what = ProcessRefreshKind::nothing().with_cpu().with_memory().with_disk_usage().with_exe(UpdateKind::Always);
    read_processes(ProcessesToUpdate::All, what)
}

pub fn process_started(pid: u32) -> Option<u64> {
    let pids = [Pid::from_u32(pid)];
    let found = read_processes(ProcessesToUpdate::Some(&pids), ProcessRefreshKind::nothing());
    found.into_iter().find(|p| p.pid == pid).map(|p| p.started)
}
