use super::{Capabilities, Launch, VirusEngine};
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

/// Inside an AppImage the binary sits in a FUSE mount root cannot read,
/// so elevate the AppImage file itself.
pub fn elevation_exe() -> io::Result<PathBuf> {
    match std::env::var_os("APPIMAGE") {
        Some(path) => Ok(PathBuf::from(path)),
        None => std::env::current_exe(),
    }
}

/// pkexec: exit 126 = dialog dismissed, 127 = not authorised.
pub fn launch_elevated(exe: &Path, args: &[String]) -> io::Result<Launch> {
    let pkexec = find_in_path("pkexec")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "pkexec is not available"))?;
    let status = Command::new(pkexec).arg(exe).args(args).status()?;
    Ok(match status.code() {
        Some(126) | Some(127) => Launch::Cancelled,
        Some(code) => Launch::Exited(code),
        None => Launch::Exited(1),
    })
}
