//! Platform layer (design 7.1). Everything that differs per OS lives behind
//! this module; the rest of the app asks `capabilities()` instead of guessing.

use crate::cleaner::fsops::Measure;
use crate::optimize::Hibernation;
use crate::processes::{End, Raw};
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

/// The user's Downloads folder as the OS knows it.
#[cfg(not(target_os = "macos"))]
pub fn downloads() -> Option<String> {
    imp::downloads()
}

/// Environment variables, except that Windows itself is asked for its system
/// folders: a normal user can set those variables for an elevated process too.
pub fn env(key: &str) -> Option<String> {
    #[cfg(windows)]
    if matches!(key, "SystemRoot" | "ProgramData" | "ProgramFiles" | "ProgramFiles(x86)") {
        return imp::system_folder(key);
    }
    std::env::var(key).ok()
}

/// Deletes only what really lies inside one folder.
#[cfg(windows)]
pub use imp::Deleter;

/// Elevated clean-ups on Unix only run official tools, so no one else can
/// change a folder between the check and the delete here.
#[cfg(unix)]
pub struct Deleter;

#[cfg(unix)]
impl Deleter {
    pub fn inside(_root: &Path) -> io::Result<Self> {
        Ok(Self)
    }

    pub fn remove_file(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    pub fn remove_dir(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_dir(path)
    }
}

/// None where the computer cannot hibernate, or the OS gives no say over it.
pub fn hibernation() -> Option<Hibernation> {
    #[cfg(windows)]
    return imp::hibernation();
    #[cfg(not(windows))]
    None
}

/// What the Windows Recycle Bin holds; elsewhere the trash is a normal folder.
pub fn recycle_bin() -> Option<Measure> {
    #[cfg(windows)]
    return imp::recycle_bin();
    #[cfg(not(windows))]
    None
}

pub fn empty_recycle_bin() -> io::Result<()> {
    #[cfg(windows)]
    return imp::empty_recycle_bin();
    #[cfg(not(windows))]
    Err(io::Error::from(io::ErrorKind::Unsupported))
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

/// Every process the OS tells about, without the idle one.
pub fn processes() -> Vec<Raw> {
    imp::processes()
}

/// End each process that still has this pid and start time. One that has
/// already finished counts as ended. Answers come in the same order.
#[cfg(windows)]
pub fn end_processes(targets: &[(u32, u64)]) -> Vec<End> {
    targets.iter().map(|(pid, started)| imp::end_process(*pid, *started)).collect()
}

/// Asks first, so an app can save its work, and forces what is still there after 3 s.
#[cfg(unix)]
pub fn end_processes(targets: &[(u32, u64)]) -> Vec<End> {
    use std::time::{Duration, Instant};
    let alive = |(pid, started): &(u32, u64)| imp::process_started(*pid) == Some(*started);
    let signal = |target: &(u32, u64), signal: i32| -> End {
        if !alive(target) {
            return End::Ended;
        }
        // SAFETY: kill takes plain numbers; the pid was just matched to a live process.
        if unsafe { libc::kill(target.0 as libc::pid_t, signal) } == 0 {
            return End::Ended;
        }
        match io::Error::last_os_error().raw_os_error() {
            Some(libc::ESRCH) => End::Ended,
            Some(libc::EPERM) => End::Denied,
            _ => End::Failed,
        }
    };
    let mut results: Vec<End> = targets.iter().map(|t| signal(t, libc::SIGTERM)).collect();
    let waiting = |results: &[End]| targets.iter().zip(results).any(|(t, r)| *r == End::Ended && alive(t));
    let deadline = Instant::now() + Duration::from_secs(3);
    while waiting(&results) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    for (target, result) in targets.iter().zip(results.iter_mut()) {
        if *result == End::Ended && alive(target) {
            *result = signal(target, libc::SIGKILL);
        }
    }
    results
}

/// `/proc/<pid>/stat`. Kept here, not in linux.rs, so it is tested on every host.
#[cfg(any(target_os = "linux", test))]
#[derive(Debug, PartialEq, Eq)]
struct ProcStat {
    name: String,
    state: char,
    parent: u32,
    /// User and system time, in clock ticks.
    cpu_ticks: u64,
    started: u64,
}

#[cfg(any(target_os = "linux", test))]
fn parse_proc_stat(text: &str) -> Option<ProcStat> {
    // The name may hold spaces and brackets, so it ends at the last one.
    let (open, close) = (text.find('(')?, text.rfind(')')?);
    let rest: Vec<&str> = text.get(close + 1..)?.split_whitespace().collect();
    let number = |i: usize| rest.get(i)?.parse::<u64>().ok();
    Some(ProcStat {
        name: text.get(open + 1..close)?.into(),
        state: rest.first()?.chars().next()?,
        parent: number(1)? as u32,
        cpu_ticks: number(11)? + number(12)?,
        started: number(19)?,
    })
}

/// "/Applications/Safari.app/Contents/..." belongs to "Safari"; the outermost bundle counts.
#[cfg(any(target_os = "macos", test))]
fn app_bundle(exe: &str) -> Option<&str> {
    exe.split('/').find_map(|part| part.strip_suffix(".app")).filter(|name| !name.is_empty())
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

    #[test]
    fn proc_stat_survives_odd_names() {
        let text = "812 (tmux: (srv) x) S 1 812 812 0 -1 4194304 1 2 3 4 70 30 0 0 20 0 1 0 5544 1000 200";
        let expected = ProcStat { name: "tmux: (srv) x".into(), state: 'S', parent: 1, cpu_ticks: 100, started: 5544 };
        assert_eq!(parse_proc_stat(text), Some(expected));
        assert_eq!(parse_proc_stat("812 (cut"), None);
        assert_eq!(parse_proc_stat(""), None);
    }

    #[test]
    fn helpers_belong_to_the_outermost_bundle() {
        let helper = "/Applications/Google Chrome.app/Contents/Frameworks/Helper.app/Contents/MacOS/Helper";
        assert_eq!(app_bundle(helper), Some("Google Chrome"));
        assert_eq!(app_bundle("/usr/sbin/cron"), None);
    }
}
