use super::{Capabilities, Launch, ProcStat, VirusEngine, launch_from_pkexec, parse_proc_stat};
use crate::cleaner::guard::parse_user_dirs;
use crate::processes::Raw;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_in_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")?
        .to_str()?
        .split(':')
        .map(|dir| Path::new(dir).join(name))
        .find(|p| p.is_file())
}

/// The systemd of this user is running and can be talked to.
fn has_systemd_user() -> bool {
    std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|dir| Path::new(&dir).join("systemd/private").exists())
}

pub fn capabilities() -> Capabilities {
    Capabilities {
        os: "linux",
        elevation: find_in_path("pkexec").is_some(),
        virus_engine: VirusEngine::ClamAv,
        scheduler: has_systemd_user(),
        startup_toggle: true,
    }
}

/// The file with the user's XDG folders (often translated, e.g. "Dokumen") and the home folder.
fn user_dirs_file() -> Option<(String, String)> {
    let home = std::env::var("HOME").ok().filter(|h| h.starts_with('/'))?;
    let config = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|c| c.starts_with('/'))
        .unwrap_or_else(|| format!("{home}/.config"));
    Some((std::fs::read_to_string(format!("{config}/user-dirs.dirs")).ok()?, home))
}

pub fn user_folders() -> Vec<String> {
    user_dirs_file().map(|(text, home)| parse_user_dirs(&text, &home)).unwrap_or_default()
}

pub fn downloads() -> Option<String> {
    let (text, home) = user_dirs_file()?;
    let line = text.lines().find(|l| l.trim_start().starts_with("XDG_DOWNLOAD_DIR="))?;
    parse_user_dirs(line, &home).pop()
}

/// Inside an AppImage the binary sits in a FUSE mount root cannot read,
/// so elevate the AppImage file itself.
pub fn elevation_exe() -> io::Result<PathBuf> {
    match std::env::var_os("APPIMAGE") {
        Some(path) => Ok(PathBuf::from(path)),
        None => std::env::current_exe(),
    }
}

pub fn launch_elevated(exe: &Path, args: &[String]) -> io::Result<Launch> {
    let pkexec = find_in_path("pkexec")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "pkexec is not available"))?;
    let status = Command::new(pkexec).arg(exe).args(args).status()?;
    Ok(launch_from_pkexec(status.code()))
}

fn read_stat(pid: u32) -> Option<ProcStat> {
    // Names need not be UTF-8.
    let text = std::fs::read(format!("/proc/{pid}/stat")).ok()?;
    parse_proc_stat(&String::from_utf8_lossy(&text)).filter(|s| !matches!(s.state, 'Z' | 'X'))
}

pub fn process_started(pid: u32) -> Option<u64> {
    read_stat(pid).map(|s| s.started)
}

/// The kernel cuts names at 15 bytes; the command line often has the rest.
fn full_name(pid: u32, short: String) -> String {
    if short.len() < 15 {
        return short;
    }
    let command = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let first = command.split(|b| *b == 0).next().unwrap_or_default();
    let name = String::from_utf8_lossy(first.rsplit(|b| *b == b'/').next().unwrap_or_default()).into_owned();
    if name.starts_with(&short) { name } else { short }
}

pub fn processes() -> Vec<Raw> {
    // SAFETY: sysconf only reads system constants.
    let (page, ticks) = unsafe {
        (libc::sysconf(libc::_SC_PAGESIZE).max(1) as u64, libc::sysconf(libc::_SC_CLK_TCK).max(1) as f64)
    };
    let Ok(entries) = std::fs::read_dir("/proc") else { return vec![] };
    entries
        .flatten()
        .filter_map(|entry| {
            let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
            let stat = read_stat(pid)?;
            // Resident minus shared pages: what ending the process gives back.
            let pages: Vec<u64> = std::fs::read_to_string(format!("/proc/{pid}/statm"))
                .unwrap_or_default()
                .split_whitespace()
                .map(|n| n.parse().unwrap_or(0))
                .collect();
            let private = pages.get(1).unwrap_or(&0).saturating_sub(*pages.get(2).unwrap_or(&0));
            // Readable for the user's own processes only; others show 0.
            let io = std::fs::read_to_string(format!("/proc/{pid}/io"))
                .unwrap_or_default()
                .lines()
                .filter_map(|l| l.strip_prefix("read_bytes: ").or(l.strip_prefix("write_bytes: ")))
                .filter_map(|n| n.parse::<u64>().ok())
                .sum();
            let name = full_name(pid, stat.name);
            Some(Raw {
                pid,
                parent: stat.parent,
                app: name.clone(),
                name,
                memory: private * page,
                cpu_time: std::time::Duration::from_secs_f64(stat.cpu_ticks as f64 / ticks),
                io,
                started: stat.started,
            })
        })
        .collect()
}
