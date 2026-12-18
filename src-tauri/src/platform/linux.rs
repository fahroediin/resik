use super::{Capabilities, Launch, VirusEngine, launch_from_pkexec};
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

pub fn capabilities() -> Capabilities {
    Capabilities {
        os: "linux",
        elevation: find_in_path("pkexec").is_some(),
        virus_engine: VirusEngine::ClamAv,
        scheduler: true,
        startup_toggle: true,
    }
}

/// XDG user folders from `user-dirs.dirs` (they are often translated, e.g. "Dokumen").
pub fn user_folders() -> Vec<String> {
    let Some(home) = std::env::var("HOME").ok().filter(|h| h.starts_with('/')) else {
        return vec![];
    };
    let config = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|c| c.starts_with('/'))
        .unwrap_or_else(|| format!("{home}/.config"));
    std::fs::read_to_string(format!("{config}/user-dirs.dirs"))
        .map(|text| crate::cleaner::guard::parse_user_dirs(&text, &home))
        .unwrap_or_default()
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
