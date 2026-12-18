use super::{Capabilities, Launch, VirusEngine, quote_windows_arg};
use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};

pub fn capabilities() -> Capabilities {
    Capabilities {
        os: "windows",
        elevation: true,
        virus_engine: VirusEngine::Defender,
        scheduler: true,
        startup_toggle: true,
    }
}

/// Known folders, so a Documents folder moved to OneDrive or another drive is still protected.
pub fn user_folders() -> Vec<String> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures,
        FOLDERID_Videos, SHGetKnownFolderPath,
    };
    let ids = [
        FOLDERID_Documents,
        FOLDERID_Desktop,
        FOLDERID_Downloads,
        FOLDERID_Pictures,
        FOLDERID_Videos,
        FOLDERID_Music,
    ];
    let mut out = vec![];
    for id in ids {
        let mut raw: *mut u16 = std::ptr::null_mut();
        // SAFETY: id is a valid GUID; on success raw is a NUL-terminated string
        // allocated by the shell, which we free with CoTaskMemFree.
        unsafe {
            let hr = SHGetKnownFolderPath(&id, 0, std::ptr::null_mut(), &mut raw);
            if hr >= 0 && !raw.is_null() {
                let mut len = 0;
                while *raw.add(len) != 0 {
                    len += 1;
                }
                out.push(String::from_utf16_lossy(std::slice::from_raw_parts(raw, len)));
            }
            if !raw.is_null() {
                CoTaskMemFree(raw as *const _);
            }
        }
    }
    out
}

pub fn elevation_exe() -> io::Result<PathBuf> {
    std::env::current_exe()
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(std::iter::once(0)).collect()
}

/// UAC prompt via ShellExecuteEx "runas"; waits for the elevated process.
pub fn launch_elevated(exe: &Path, args: &[String]) -> io::Result<Launch> {
    let params = args.iter().map(|a| quote_windows_arg(a)).collect::<Vec<_>>().join(" ");
    let verb = wide(OsStr::new("runas"));
    let file = wide(exe.as_os_str());
    let parameters = wide(OsStr::new(&params));

    // SAFETY: SHELLEXECUTEINFOW is a plain C struct; all-zero is its documented empty state.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.nShow = 0; // SW_HIDE: the elevated copy has no window anyway

    // SAFETY: the wide strings outlive the call; info is fully initialised.
    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        if err == ERROR_CANCELLED {
            return Ok(Launch::Cancelled);
        }
        return Err(io::Error::from_raw_os_error(err as i32));
    }
    if info.hProcess.is_null() {
        return Err(io::Error::other("no process handle from ShellExecuteEx"));
    }
    let mut code: u32 = 1;
    // SAFETY: hProcess is a valid handle we own until CloseHandle.
    unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
    }
    Ok(Launch::Exited(code as i32))
}
