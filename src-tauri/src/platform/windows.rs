use super::{Capabilities, DiskSpace, Launch, VirusEngine, quote_windows_arg};
use crate::processes::{End, Raw};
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

pub fn disk_space(path: &Path) -> io::Result<DiskSpace> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let path = wide(path.as_os_str());
    let (mut total, mut free) = (0u64, 0u64);
    // SAFETY: path is NUL-terminated; the out pointers are valid u64s.
    let ok = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), std::ptr::null_mut(), &mut total, &mut free) };
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(DiskSpace { total, free }) }
}

/// The folder listing already holds the length, so only files whose length
/// can mislead (sparse, compressed, cloud-only) cost an extra call.
pub fn size_on_disk(path: &Path, meta: &std::fs::Metadata) -> u64 {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Foundation::SetLastError;
    use windows_sys::Win32::Storage::FileSystem::{GetCompressedFileSizeW, INVALID_FILE_SIZE};
    // SPARSE_FILE | REPARSE_POINT | COMPRESSED | OFFLINE | RECALL_ON_DATA_ACCESS
    const MISLEADING: u32 = 0x200 | 0x400 | 0x800 | 0x1000 | 0x40_0000;
    if meta.file_attributes() & MISLEADING == 0 {
        return meta.len();
    }
    let path = wide(path.as_os_str());
    let mut high = 0u32;
    // SAFETY: path is NUL-terminated and high is a valid u32. The last error is
    // cleared first because INVALID_FILE_SIZE is also a legal low half.
    unsafe {
        SetLastError(0);
        let low = GetCompressedFileSizeW(path.as_ptr(), &mut high);
        if low == INVALID_FILE_SIZE && GetLastError() != 0 {
            return meta.len();
        }
        (u64::from(high) << 32) | u64::from(low)
    }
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

/// One call returns every process, protected ones included, with the private
/// working set that Task Manager shows as memory.
pub fn processes() -> Vec<Raw> {
    use windows_sys::Wdk::System::SystemInformation::NtQuerySystemInformation;
    use windows_sys::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;
    const SYSTEM_PROCESS_INFORMATION_CLASS: i32 = 5;
    const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;

    // u64 elements, because the records must be 8-byte aligned.
    let mut buffer: Vec<u64> = vec![0; 64 * 1024];
    let mut status = STATUS_INFO_LENGTH_MISMATCH;
    for _ in 0..8 {
        let mut needed = 0u32;
        // SAFETY: the buffer is writable for the length passed.
        status = unsafe {
            NtQuerySystemInformation(
                SYSTEM_PROCESS_INFORMATION_CLASS,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * 8) as u32,
                &mut needed,
            )
        };
        if status != STATUS_INFO_LENGTH_MISMATCH {
            break;
        }
        // Some room to spare: the list can grow between two calls.
        buffer = vec![0; needed as usize / 8 + 16 * 1024];
    }
    if status < 0 {
        return vec![];
    }

    let mut out = vec![];
    let mut at = buffer.as_ptr().cast::<u8>();
    loop {
        // SAFETY: the kernel wrote a chain of records into the buffer, each at the
        // offset named by the one before; names point into the same buffer.
        let (info, name) = unsafe {
            let info = &*at.cast::<SYSTEM_PROCESS_INFORMATION>();
            let name = if info.ImageName.Buffer.is_null() {
                String::new()
            } else {
                let length = usize::from(info.ImageName.Length) / 2;
                String::from_utf16_lossy(std::slice::from_raw_parts(info.ImageName.Buffer, length))
            };
            (info, name)
        };
        // Start of this block: private working set, two counters, cycles, then three times.
        let head = |i: usize| u64::from_ne_bytes(info.Reserved1[i * 8..i * 8 + 8].try_into().unwrap());
        // Read and written bytes follow three operation counts.
        let io = (info.Reserved7[3] as u64).saturating_add(info.Reserved7[4] as u64);
        let pid = info.UniqueProcessId as usize as u32;
        // Pid 0 is the idle time; without threads it has ended but is still held open.
        if pid != 0 && !name.is_empty() && (info.NumberOfThreads > 0 || info.WorkingSetSize > 0) {
            out.push(Raw {
                pid,
                parent: info.Reserved2 as usize as u32,
                app: name.clone(),
                name,
                memory: head(0),
                started: head(3),
                cpu_time: std::time::Duration::from_nanos(head(4).saturating_add(head(5)).saturating_mul(100)),
                io,
            });
        }
        if info.NextEntryOffset == 0 {
            return out;
        }
        // SAFETY: the offset leads to the next record inside the buffer.
        at = unsafe { at.add(info.NextEntryOffset as usize) };
    }
}

pub fn end_process(pid: u32, started: u64) -> End {
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, FILETIME, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, TerminateProcess,
    };
    // SAFETY: the handle is checked before use and closed once; the out pointers
    // are valid. While the handle is open the pid cannot be reused, so the
    // process compared by start time is the one that is ended.
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return match GetLastError() {
                ERROR_INVALID_PARAMETER => End::Ended, // no such process
                ERROR_ACCESS_DENIED => End::Denied,
                _ => End::Failed,
            };
        }
        let mut times: [FILETIME; 4] = std::mem::zeroed();
        let [created, exited, kernel, user] = &mut times;
        let mut code = 0;
        let same = |c: &FILETIME| (u64::from(c.dwHighDateTime) << 32 | u64::from(c.dwLowDateTime)) == started;
        let result = if GetProcessTimes(handle, created, exited, kernel, user) == 0
            || GetExitCodeProcess(handle, &mut code) == 0
        {
            End::Failed
        } else if !same(created) || code != STILL_ACTIVE as u32 || TerminateProcess(handle, 1) != 0 {
            End::Ended
        } else if GetLastError() == ERROR_ACCESS_DENIED {
            End::Denied
        } else {
            End::Failed
        };
        CloseHandle(handle);
        result
    }
}
