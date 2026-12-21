//! The cleaner's guard (design 7.3). Paths are compared as text per OS rules,
//! so every OS's list is tested on every CI runner.
//!
//! Two kinds of protected folder:
//! - `no_wipe`: refused when the target is the folder itself or one of its
//!   parents; folders inside are fine (C:\Windows\Temp, ~/.cache/thumbnails).
//! - `no_touch`: refused anywhere at or inside it (Documents, Downloads,
//!   cloud folders, and on macOS/Linux the system trees, which hold no targets).

use crate::paths::{MissingEnv, Os};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Malformed(&'static str),
    TooShallow,
    Protected(String),
    UserFiles(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(why) => write!(f, "malformed path: {why}"),
            Self::TooShallow => write!(f, "path is too close to the root"),
            Self::Protected(p) => write!(f, "protected folder or its parent: {p}"),
            Self::UserFiles(p) => write!(f, "inside a folder with user files: {p}"),
        }
    }
}

const MIN_DEPTH: usize = 3;

#[derive(Debug, Clone)]
struct Entry {
    parts: Vec<String>,
    text: String,
}

#[derive(Debug, Clone)]
pub struct Guard {
    os: Os,
    no_wipe: Vec<Entry>,
    no_touch: Vec<Entry>,
}

fn is_plain(seg: &str) -> bool {
    !seg.is_empty() && seg != "." && seg != ".."
}

/// Split an absolute path into comparable parts. Windows keeps the drive as
/// the first part; Windows and macOS compare without case.
pub(crate) fn parts(os: Os, text: &str) -> Result<Vec<String>, Refusal> {
    let fold = |s: &str| if os == Os::Linux { s.to_string() } else { s.to_lowercase() };
    let out: Vec<String> = match os {
        Os::Windows => {
            let trimmed = text.trim_end_matches(['\\', '/']);
            let mut it = trimmed.split(['\\', '/']);
            let drive = it.next().unwrap_or("");
            let b = drive.as_bytes();
            if b.len() != 2 || !b[0].is_ascii_alphabetic() || b[1] != b':' {
                return Err(Refusal::Malformed("expected a drive letter path like C:\\..."));
            }
            let mut v = vec![fold(drive)];
            for seg in it {
                if !is_plain(seg) {
                    return Err(Refusal::Malformed("empty, . or .. segment"));
                }
                v.push(fold(seg));
            }
            v
        }
        Os::Mac | Os::Linux => {
            let rest = text.strip_prefix('/').ok_or(Refusal::Malformed("must be absolute"))?;
            let rest = rest.trim_end_matches('/');
            if rest.is_empty() {
                return Ok(vec![]);
            }
            let mut v = vec![];
            for seg in rest.split('/') {
                if !is_plain(seg) {
                    return Err(Refusal::Malformed("empty, . or .. segment"));
                }
                v.push(fold(seg));
            }
            v
        }
    };
    Ok(out)
}

pub(crate) fn starts_with(path: &[String], prefix: &[String]) -> bool {
    path.len() >= prefix.len() && path[..prefix.len()] == *prefix
}

impl Guard {
    /// Build the protected lists for `os`. `known` holds the real locations of
    /// user folders (Windows known folders, XDG user dirs) when they differ
    /// from the defaults.
    pub fn build(
        os: Os,
        env: &dyn Fn(&str) -> Option<String>,
        known: Vec<String>,
    ) -> Result<Guard, MissingEnv> {
        let get = |k: &str| env(k).filter(|v| !v.is_empty());
        let sep = os.separator();
        let under = |base: &str, rel: &str| format!("{}{sep}{rel}", base.trim_end_matches(['/', '\\']));
        let mut no_wipe: Vec<String> = vec![];
        let mut no_touch: Vec<String> = known;

        let home = match os {
            Os::Windows => get("USERPROFILE").ok_or(MissingEnv("USERPROFILE"))?,
            _ => get("HOME").ok_or(MissingEnv("HOME"))?,
        };
        no_wipe.push(home.clone());
        let user_dirs: &[&str] = match os {
            Os::Mac => &["Documents", "Desktop", "Downloads", "Pictures", "Movies", "Music", "Dropbox"],
            _ => &["Documents", "Desktop", "Downloads", "Pictures", "Videos", "Music", "Dropbox"],
        };
        no_touch.extend(user_dirs.iter().map(|d| under(&home, d)));

        match os {
            Os::Windows => {
                if let Some(drive) = get("SystemDrive") {
                    no_wipe.push(format!("{drive}\\"));
                }
                if let Some(root) = get("SystemRoot") {
                    no_wipe.push(under(&root, "System32"));
                    no_wipe.push(root);
                }
                for key in ["ProgramFiles", "ProgramFiles(x86)", "ProgramData", "APPDATA", "LOCALAPPDATA"] {
                    no_wipe.extend(get(key));
                }
                no_wipe.push(under(&home, "AppData"));
                for key in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
                    no_touch.extend(get(key));
                }
                no_touch.push(under(&home, "iCloudDrive"));
            }
            Os::Mac => {
                no_touch.extend(
                    ["/System", "/Library", "/Applications", "/usr", "/bin", "/sbin", "/private"]
                        .map(String::from),
                );
                no_wipe.push("/var".into());
                for rel in ["Library", "Library/Caches", "Library/Application Support"] {
                    no_wipe.push(under(&home, rel));
                }
                no_touch.push(under(&home, "Library/Mobile Documents"));
                no_touch.push(under(&home, "Library/CloudStorage"));
            }
            Os::Linux => {
                no_touch.extend(
                    ["/usr", "/etc", "/bin", "/sbin", "/lib", "/lib32", "/lib64", "/libx32", "/boot"]
                        .map(String::from),
                );
                no_wipe.push("/var".into());
                for rel in [".cache", ".config", ".local/share"] {
                    no_wipe.push(under(&home, rel));
                }
                for key in ["XDG_CACHE_HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME"] {
                    no_wipe.extend(get(key).filter(|v| v.starts_with('/')));
                }
            }
        }

        // A folder can have a second spelling (a link, or an 8.3 short name such as
        // RUNNER~1), so its real location is protected as well.
        let real = |text: &String| {
            let found = (os == Os::current()).then(|| std::fs::canonicalize(text).ok())??;
            Some(plain(&found.to_string_lossy()))
        };
        let entries = |list: Vec<String>| {
            let real: Vec<String> = list.iter().filter_map(real).collect();
            list.into_iter()
                .chain(real)
                .filter_map(|text| parts(os, &text).ok().map(|parts| Entry { parts, text }))
                .collect::<Vec<_>>()
        };
        Ok(Guard { os, no_wipe: entries(no_wipe), no_touch: entries(no_touch) })
    }

    /// Guard for the user running Resik, with the OS's real user folders.
    pub fn for_current_user() -> Result<Guard, MissingEnv> {
        let env = |k: &str| std::env::var(k).ok();
        Self::build(Os::current(), &env, crate::platform::user_folders())
    }

    /// Ok if the cleaner may empty this folder (or delete this file).
    pub fn check(&self, path: &str) -> Result<(), Refusal> {
        let p = parts(self.os, path)?;
        for e in &self.no_touch {
            if starts_with(&p, &e.parts) {
                return Err(Refusal::UserFiles(e.text.clone()));
            }
            if starts_with(&e.parts, &p) {
                return Err(Refusal::Protected(e.text.clone()));
            }
        }
        for e in &self.no_wipe {
            if starts_with(&e.parts, &p) {
                return Err(Refusal::Protected(e.text.clone()));
            }
        }
        if p.len() < MIN_DEPTH {
            return Err(Refusal::TooShallow);
        }
        Ok(())
    }
}

/// A canonical path in the spelling the lists use: without the `\\?\` prefix of
/// Windows and with /var and /tmp as macOS users know them.
pub fn plain(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\") {
        return rest.into();
    }
    match path.strip_prefix("/private") {
        Some(rest) if rest.starts_with("/var/") || rest.starts_with("/tmp/") => rest.into(),
        _ => path.into(),
    }
}

/// Read `user-dirs.dirs` (XDG user folders). Entries that point at the home
/// folder itself are dropped: the home folder is protected anyway.
pub fn parse_user_dirs(text: &str, home: &str) -> Vec<String> {
    let home = home.trim_end_matches('/');
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            if !key.starts_with("XDG_") || !key.ends_with("_DIR") {
                return None;
            }
            let value = value.trim().trim_matches('"');
            let path = match value.strip_prefix("$HOME") {
                Some(rest) => format!("{home}{rest}"),
                None => value.to_string(),
            };
            let path = path.trim_end_matches('/').to_string();
            (path.starts_with('/') && path != home).then_some(path)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::Os;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> =
            pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |k: &str| map.get(k).cloned()
    }

    fn windows() -> Guard {
        let e = env(&[
            ("USERPROFILE", r"C:\Users\budi"),
            ("SystemDrive", "C:"),
            ("SystemRoot", r"C:\Windows"),
            ("ProgramFiles", r"C:\Program Files"),
            ("ProgramFiles(x86)", r"C:\Program Files (x86)"),
            ("ProgramData", r"C:\ProgramData"),
            ("APPDATA", r"C:\Users\budi\AppData\Roaming"),
            ("LOCALAPPDATA", r"C:\Users\budi\AppData\Local"),
            ("OneDrive", r"C:\Users\budi\OneDrive"),
        ]);
        // Documents moved into OneDrive, as Windows does when backup is on.
        let known = vec![r"C:\Users\budi\OneDrive\Documents".to_string(), r"D:\Foto".to_string()];
        Guard::build(Os::Windows, &e, known).unwrap()
    }

    fn macos() -> Guard {
        Guard::build(Os::Mac, &env(&[("HOME", "/Users/budi")]), vec![]).unwrap()
    }

    fn linux() -> Guard {
        let known = vec!["/home/budi/Dokumen".to_string(), "/home/budi/Unduhan".to_string()];
        Guard::build(Os::Linux, &env(&[("HOME", "/home/budi")]), known).unwrap()
    }

    fn refused(g: &Guard, paths: &[&str]) {
        for p in paths {
            assert!(g.check(p).is_err(), "{p} must be refused");
        }
    }

    fn allowed(g: &Guard, paths: &[&str]) {
        for p in paths {
            assert_eq!(g.check(p), Ok(()), "{p} must be allowed");
        }
    }

    // T-01 Windows
    #[test]
    fn windows_protected_folders_and_their_parents_are_refused() {
        let g = windows();
        refused(&g, &[
            r"C:\",
            r"C:\Users",
            r"C:\Users\budi",
            r"C:\Windows",
            r"C:\Windows\System32",
            r"C:\Program Files",
            r"C:\Program Files (x86)",
            r"C:\ProgramData",
            r"C:\Users\budi\AppData",
            r"C:\Users\budi\AppData\Roaming",
            r"C:\Users\budi\AppData\Local",
            r"C:\Users\budi\Desktop",
            r"C:\Users\budi\Downloads",
            r"C:\Users\budi\Pictures",
            r"C:\Users\budi\OneDrive",
            r"D:\Foto",
            r"D:\",
        ]);
    }

    #[test]
    fn windows_user_files_are_refused_even_deep_inside() {
        let g = windows();
        refused(&g, &[
            r"C:\Users\budi\OneDrive\Documents\cache",
            r"C:\Users\budi\Downloads\temp",
            r"C:\Users\budi\Desktop\Temp",
            r"D:\Foto\2026\cache",
            r"c:\users\BUDI\downloads\x", // case does not matter on Windows
        ]);
    }

    #[test]
    fn windows_cache_folders_are_allowed() {
        let g = windows();
        allowed(&g, &[
            r"C:\Users\budi\AppData\Local\Temp",
            r"C:\Windows\Temp",
            r"C:\Windows\SoftwareDistribution\Download",
            r"C:\Users\budi\AppData\Local\Google\Chrome\User Data\Default\Cache",
            r"C:\Users\budi\AppData\Roaming\discord\Cache",
            r"C:\Program Files (x86)\Steam\steamapps\shadercache",
        ]);
    }

    #[test]
    fn malformed_paths_are_refused() {
        let g = windows();
        refused(&g, &[
            "",
            r"Users\budi\AppData\Local\Temp",
            r"C:\Users\budi\AppData\Local\Temp\..\..\Roaming",
            r"C:\Users\budi\AppData\Local\.\Temp",
            r"\\server\share\cache\x",
            r"C:\Temp", // only two components
        ]);
    }

    // T-01 macOS
    #[test]
    fn macos_protected_folders_are_refused() {
        let g = macos();
        refused(&g, &[
            "/",
            "/System",
            "/System/Library/Caches",
            "/Library",
            "/Applications",
            "/usr",
            "/usr/local",
            "/bin",
            "/sbin",
            "/private",
            "/private/var",
            "/Users",
            "/Users/budi",
            "/Users/budi/Library",
            "/Users/budi/Library/Caches",
            "/Users/budi/Documents/old/cache",
            "/Users/budi/Library/Mobile Documents/x/cache",
            "/Users/budi/Library/CloudStorage/Dropbox/cache",
            "/users/BUDI/documents/x",
        ]);
    }

    #[test]
    fn macos_cache_folders_are_allowed() {
        let g = macos();
        allowed(&g, &[
            "/Users/budi/Library/Caches/Google/Chrome",
            "/Users/budi/Library/Logs",
            "/Users/budi/Library/Developer/Xcode/DerivedData",
            "/Users/budi/.Trash",
        ]);
    }

    // T-01 Linux
    #[test]
    fn linux_protected_folders_are_refused() {
        let g = linux();
        refused(&g, &[
            "/",
            "/usr",
            "/usr/lib/x",
            "/etc",
            "/bin",
            "/sbin",
            "/lib",
            "/lib64",
            "/boot",
            "/var",
            "/home",
            "/home/budi",
            "/home/budi/.cache",
            "/home/budi/.config",
            "/home/budi/.local",
            "/home/budi/.local/share",
            "/home/budi/Dokumen/cache",
            "/home/budi/Unduhan",
        ]);
    }

    #[test]
    fn linux_is_case_sensitive_and_allows_cache_folders() {
        let g = linux();
        allowed(&g, &[
            "/home/budi/.cache/thumbnails",
            "/home/budi/.cache/google-chrome",
            "/home/budi/.local/share/Trash",
            "/home/budi/.config/Code/Cache",
            "/home/budi/dokumen/cache", // not the protected Dokumen
        ]);
    }

    #[test]
    fn user_dirs_file_is_parsed() {
        let text = "# comment\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_DOCUMENTS_DIR=\"$HOME/Dokumen\"\n\
                    XDG_MUSIC_DIR=\"/media/data/Musik\"\nXDG_TEMPLATES_DIR=\"$HOME/\"\nBROKEN\n";
        assert_eq!(
            parse_user_dirs(text, "/home/budi"),
            vec!["/home/budi/Desktop", "/home/budi/Dokumen", "/media/data/Musik"]
        );
    }
}
