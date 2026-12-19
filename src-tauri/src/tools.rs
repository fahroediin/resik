//! Running the tools the OS already has: hidden, without questions, and stoppable.

use crate::platform;
use crate::scan::Progress;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// A command without a console window that gets no input and whose output is dropped.
pub fn quiet(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
        // Only Windows' own PowerShell modules: the user's module folder is writable
        // by any program, and some of these commands run with admin rights.
        if let Some(windows) = platform::env("SystemRoot") {
            let modules = Path::new(&windows).join(r"System32\WindowsPowerShell\v1.0\Modules");
            command.env("PSModulePath", modules);
        }
    }
    command
}

/// What the program printed; any failure reads as "no answer".
pub fn output(program: &Path, args: &[&str]) -> String {
    let result = quiet(program).args(args).stdout(Stdio::piped()).output();
    result.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// Wait for the end. On cancel, or after `limit`, the program is ended and the answer is None.
pub fn wait(child: &mut Child, progress: &Progress, limit: Duration) -> io::Result<Option<ExitStatus>> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if progress.is_cancelled() || started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Full path, so a powershell.exe elsewhere on PATH is never started.
pub fn powershell() -> PathBuf {
    let windows = platform::env("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    Path::new(&windows).join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
}

pub fn run_powershell(script: &str) -> String {
    output(&powershell(), &["-NoProfile", "-NonInteractive", "-Command", script])
}

/// Apps started from a desktop often have a short PATH, so usual folders are added.
pub fn find(name: &str) -> Option<PathBuf> {
    let path = std::env::var("PATH").unwrap_or_default();
    path.split(':')
        .chain(["/usr/bin", "/usr/sbin", "/usr/local/bin", "/opt/homebrew/bin", "/home/linuxbrew/.linuxbrew/bin"])
        .filter(|dir| dir.starts_with('/'))
        .map(|dir| Path::new(dir).join(name))
        .find(|p| p.is_file())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn powershell_never_loads_modules_of_the_user() {
        let folders = run_powershell("$env:PSModulePath").to_lowercase();
        assert!(folders.contains("system32"), "{folders}");
        assert!(!folders.contains(r"\users\") && !folders.contains("documents"), "{folders}");
    }
}
