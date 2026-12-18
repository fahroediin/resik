use super::{Capabilities, Launch, VirusEngine, applescript_string, sh_quote};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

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
