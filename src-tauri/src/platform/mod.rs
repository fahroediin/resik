//! Platform layer (design 7.1). Everything that differs per OS lives behind
//! this module; the rest of the app asks `capabilities()` instead of guessing.

use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[cfg(windows)]
#[path = "windows.rs"]
mod imp;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VirusEngine {
    Defender,
    ClamAv,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub os: &'static str,
    /// An admin prompt is available (UAC, macOS dialog, pkexec).
    pub elevation: bool,
    pub virus_engine: VirusEngine,
    pub scheduler: bool,
    /// Startup items can be switched on and off from Resik.
    pub startup_toggle: bool,
}

pub fn capabilities() -> Capabilities {
    imp::capabilities()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    Exited(i32),
    /// The user closed or declined the admin prompt.
    Cancelled,
    /// The prompt was answered but admin rights were refused (wrong password, policy).
    Denied,
}

/// Map a pkexec exit code. Kept here, not in linux.rs, so it is tested on every host.
pub fn launch_from_pkexec(code: Option<i32>) -> Launch {
    match code {
        Some(126) => Launch::Cancelled,
        Some(127) => Launch::Denied,
        Some(code) => Launch::Exited(code),
        None => Launch::Exited(1),
    }
}

/// Symlinks everywhere, plus junctions, mount points and other reparse points on Windows.
#[cfg(windows)]
pub fn is_link_like(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_type().is_symlink() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
pub fn is_link_like(meta: &std::fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

/// Real locations of the user's own folders (Documents, Downloads, ...) when
/// the OS lets users move them. The cleaner's guard never touches these.
pub fn user_folders() -> Vec<String> {
    imp::user_folders()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskSpace {
    pub total: u64,
    pub free: u64,
}

/// Size of the disk that holds `path`.
#[cfg(windows)]
pub fn disk_space(path: &Path) -> io::Result<DiskSpace> {
    imp::disk_space(path)
}

#[cfg(unix)]
#[allow(clippy::unnecessary_cast)] // the field types differ between macOS and Linux
pub fn disk_space(path: &Path) -> io::Result<DiskSpace> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes())?;
    // SAFETY: statvfs is a plain C struct; path is NUL-terminated and outlives the call.
    let info = unsafe {
        let mut info: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut info) != 0 {
            return Err(io::Error::last_os_error());
        }
        info
    };
    let block = info.f_frsize as u64;
    Ok(DiskSpace { total: info.f_blocks as u64 * block, free: info.f_bfree as u64 * block })
}

/// Space a file really occupies, which for sparse or compressed files is
/// less than its length.
#[cfg(windows)]
pub fn size_on_disk(path: &Path, meta: &std::fs::Metadata) -> u64 {
    imp::size_on_disk(path, meta)
}

#[cfg(unix)]
pub fn size_on_disk(_path: &Path, meta: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::blocks(meta) * 512
}

/// Whether this process already has admin rights.
#[cfg(windows)]
pub fn is_admin() -> bool {
    // SAFETY: takes no arguments and only reads the process token.
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

#[cfg(unix)]
pub fn is_admin() -> bool {
    // SAFETY: geteuid cannot fail.
    unsafe { libc::geteuid() == 0 }
}

/// The file to run with admin rights (the AppImage itself on Linux).
pub fn elevation_exe() -> io::Result<PathBuf> {
    imp::elevation_exe()
}

/// Run `exe args...` through the OS admin prompt and wait for it.
pub fn launch_elevated(exe: &Path, args: &[String]) -> io::Result<Launch> {
    imp::launch_elevated(exe, args)
}

/// Quote one argument for a Windows command line (CommandLineToArgvW rules).
#[allow(dead_code)]
pub fn quote_windows_arg(arg: &str) -> String {
    let needs_quotes = arg.is_empty() || arg.chars().any(|c| matches!(c, ' ' | '\t' | '\n' | '\x0b' | '"'));
    if !needs_quotes {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('"');
    out
}

/// Quote one word for a POSIX shell.
#[allow(dead_code)]
pub fn sh_quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// Make an AppleScript string literal.
#[allow(dead_code)]
pub fn applescript_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    // T-07 (skeleton): capabilities match the OS the binary was built for.
    #[test]
    fn capabilities_match_the_build_os() {
        let c = capabilities();
        #[cfg(windows)]
        {
            assert_eq!(c.os, "windows");
            assert_eq!(c.virus_engine, VirusEngine::Defender);
            assert!(c.elevation);
        }
        #[cfg(target_os = "macos")]
        {
            assert_eq!(c.os, "macos");
            assert_eq!(c.virus_engine, VirusEngine::ClamAv);
        }
        #[cfg(target_os = "linux")]
        {
            assert_eq!(c.os, "linux");
            assert_eq!(c.virus_engine, VirusEngine::ClamAv);
        }
    }

    #[test]
    fn windows_argument_quoting() {
        assert_eq!(quote_windows_arg("abc"), "abc");
        assert_eq!(quote_windows_arg(""), "\"\"");
        assert_eq!(quote_windows_arg("a b"), "\"a b\"");
        assert_eq!(quote_windows_arg(r#"a"b"#), r#""a\"b""#);
        assert_eq!(quote_windows_arg(r"C:\dir with space\"), r#""C:\dir with space\\""#);
        assert_eq!(quote_windows_arg(r#"a\"b"#), r#""a\\\"b""#);
        assert_eq!(quote_windows_arg(r"C:\no\space"), r"C:\no\space");
    }

    #[test]
    fn posix_shell_quoting() {
        assert_eq!(sh_quote("abc"), "'abc'");
        assert_eq!(sh_quote("it's"), r"'it'\''s'");
        assert_eq!(sh_quote("a b; rm -rf /"), "'a b; rm -rf /'");
    }

    // pkexec: 126 = dialog dismissed, 127 = wrong password or policy said no.
    #[test]
    fn pkexec_exit_codes() {
        assert_eq!(launch_from_pkexec(Some(0)), Launch::Exited(0));
        assert_eq!(launch_from_pkexec(Some(1)), Launch::Exited(1));
        assert_eq!(launch_from_pkexec(Some(126)), Launch::Cancelled);
        assert_eq!(launch_from_pkexec(Some(127)), Launch::Denied);
        assert_eq!(launch_from_pkexec(None), Launch::Exited(1));
    }

    #[test]
    fn applescript_string_quoting() {
        assert_eq!(applescript_string(r#"a"b\c"#), r#""a\"b\\c""#);
    }
}
