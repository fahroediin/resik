//! Moving one folder or file the user picked in the disk analysis to the Recycle Bin or
//! Trash. Never deletes for good. Its guard is the reverse of the cleaner's: user files
//! may go, system folders and the folders that hold other needed folders may not.

use crate::cleaner::guard::{parts, plain, starts_with};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use crate::paths::{MissingEnv, Os};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    Malformed,
    Root,
    System,
    Resik,
    Parent,
    Link,
    Missing,
    Unreadable,
}

/// What the confirmation should add.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Warning {
    None,
    AppData,
}

type Parts = Vec<String>;

#[derive(Debug, Clone)]
pub struct TrashGuard {
    os: Os,
    /// Moving these or anything inside them is refused.
    system: Vec<Parts>,
    resik: Vec<Parts>,
    /// Only these folders and their parents are refused; what is inside may go.
    parents: Vec<Parts>,
    /// Folders whose children are refused too: C:\Users holds every profile.
    holders: Vec<Parts>,
    /// Inside these an app may reset or break without its folder.
    app_data: Vec<Parts>,
    /// macOS and Linux: everything outside these is the system's.
    open: Vec<Parts>,
}

/// Names at the root of any Windows disk that belong to Windows.
const WINDOWS_ROOT: &[&str] = &[
    "system volume information",
    "recovery",
    "boot",
    "bootmgr",
    "pagefile.sys",
    "hiberfil.sys",
    "swapfile.sys",
    "dumpstack.log",
    "dumpstack.log.tmp",
    "windows.old",
    "config.msi",
];

impl TrashGuard {
    /// `known` holds the real locations of the user folders, `own` the program and data
    /// folders of Resik.
    pub fn build(
        os: Os,
        env: &dyn Fn(&str) -> Option<String>,
        known: Vec<String>,
        own: Vec<String>,
    ) -> Result<TrashGuard, MissingEnv> {
        let get = |k: &str| env(k).filter(|v| !v.is_empty());
        let sep = os.separator();
        let under = |base: &str, rel: &str| format!("{}{sep}{rel}", base.trim_end_matches(['/', '\\']));
        let home = match os {
            Os::Windows => get("USERPROFILE").ok_or(MissingEnv("USERPROFILE"))?,
            _ => get("HOME").ok_or(MissingEnv("HOME"))?,
        };
        let profiles = home.trim_end_matches(['/', '\\']).rsplit_once(['/', '\\']).map(|(p, _)| p.to_string());
        let profiles = profiles.filter(|p| !p.is_empty()).unwrap_or_else(|| sep.to_string());

        let user_dirs: &[&str] = match os {
            Os::Mac => &["Documents", "Desktop", "Downloads", "Pictures", "Movies", "Music", "Dropbox"],
            _ => &["Documents", "Desktop", "Downloads", "Pictures", "Videos", "Music", "Dropbox"],
        };
        let mut parents: Vec<String> = known;
        parents.push(home.clone());
        parents.extend(user_dirs.iter().map(|d| under(&home, d)));
        let mut holders = vec![profiles];
        let mut system: Vec<String> = vec![];
        let mut app_data: Vec<String> = vec![];
        let mut open: Vec<String> = vec![];
        match os {
            Os::Windows => {
                for key in ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"] {
                    system.extend(get(key));
                }
                for key in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
                    parents.extend(get(key));
                }
                let data = under(&home, "AppData");
                for rel in ["Local", "Roaming", "LocalLow"] {
                    parents.push(under(&data, rel));
                }
                parents.extend(get("APPDATA"));
                parents.extend(get("LOCALAPPDATA"));
                parents.push(under(&home, "iCloudDrive"));
                parents.push(data.clone());
                app_data.push(data);
            }
            Os::Mac => {
                let library = under(&home, "Library");
                for rel in ["Application Support", "Caches", "Containers", "Mobile Documents", "CloudStorage"] {
                    parents.push(under(&library, rel));
                }
                parents.push(library.clone());
                app_data.push(library);
                open.push(home.clone());
                holders.push("/Volumes".into());
                open.push("/Volumes".into());
            }
            Os::Linux => {
                for rel in [".config", ".local", ".local/share", ".cache"] {
                    parents.push(under(&home, rel));
                }
                app_data.push(under(&home, ".config"));
                app_data.push(under(&home, ".local/share"));
                open.push(home.clone());
                // Disks the desktop mounts: /media/<user>/<disk>, /run/media/<user>/<disk>, /mnt/<disk>.
                for base in ["/media", "/run/media"] {
                    parents.push(base.into());
                    if let Some(user) = home.rsplit('/').next() {
                        let mine = format!("{base}/{user}");
                        holders.push(mine.clone());
                        open.push(mine);
                    }
                }
                holders.push("/mnt".into());
                open.push("/mnt".into());
            }
        }
        // A folder can have a second spelling (a link, an 8.3 short name), so its real
        // location counts as well.
        let real = |text: &String| {
            let found = (os == Os::current()).then(|| std::fs::canonicalize(text).ok())??;
            Some(plain(&found.to_string_lossy()))
        };
        let split = |list: Vec<String>| {
            let real: Vec<String> = list.iter().filter_map(real).collect();
            list.iter().chain(&real).filter_map(|t| parts(os, t).ok()).collect::<Vec<_>>()
        };
        Ok(TrashGuard {
            os,
            system: split(system),
            resik: split(own),
            parents: split(parents),
            holders: split(holders),
            app_data: split(app_data),
            open: split(open),
        })
    }

    /// Guard for the user running Resik.
    pub fn for_current_user() -> Result<TrashGuard, MissingEnv> {
        let env = |k: &str| std::env::var(k).ok();
        let mut own: Vec<String> = vec![];
        if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_string_lossy().into_owned())) {
            own.push(dir);
        }
        if let Ok(paths) = crate::paths::AppPaths::from_env() {
            own.push(paths.data_dir.to_string_lossy().into_owned());
            own.push(paths.config_dir.to_string_lossy().into_owned());
        }
        Self::build(Os::current(), &env, crate::platform::user_folders(), own)
    }

    /// The rules on the path as written.
    pub fn check_text(&self, path: &str) -> Result<Warning, Refusal> {
        let p = parts(self.os, path).map_err(|_| Refusal::Malformed)?;
        let root = if self.os == Os::Windows { 1 } else { 0 };
        if p.len() <= root {
            return Err(Refusal::Root);
        }
        if self.resik.iter().any(|r| starts_with(&p, r)) {
            return Err(Refusal::Resik);
        }
        let holder_child = self.holders.iter().any(|h| p.len() == h.len() + 1 && starts_with(&p, h));
        if holder_child || self.parents.iter().chain(&self.holders).chain(&self.open).any(|x| starts_with(x, &p)) {
            return Err(Refusal::Parent);
        }
        let system_root = self.os == Os::Windows && (p[1].starts_with('$') || WINDOWS_ROOT.contains(&p[1].as_str()));
        let outside = !self.open.is_empty() && !self.open.iter().any(|o| starts_with(&p, o));
        if system_root || outside || self.system.iter().any(|s| starts_with(&p, s)) {
            return Err(Refusal::System);
        }
        Ok(if self.app_data.iter().any(|a| starts_with(&p, a)) { Warning::AppData } else { Warning::None })
    }
}

impl TrashGuard {
    /// The rules on the path as written, then on the disk: it must be there, must not be a
    /// link or mount point, and its real location must pass the rules too.
    pub fn check(&self, path: &str) -> Result<Warning, Refusal> {
        let written = self.check_text(path)?;
        let meta = fs::symlink_metadata(path).map_err(|e| match e.kind() {
            ErrorKind::NotFound => Refusal::Missing,
            _ => Refusal::Unreadable,
        })?;
        // Junctions and Windows mount points count as links here too.
        if meta.file_type().is_symlink() || is_mount_point(Path::new(path), &meta) {
            return Err(Refusal::Link);
        }
        let real = fs::canonicalize(path).map_err(|_| Refusal::Unreadable)?;
        let real = self.check_text(&plain(&real.to_string_lossy()))?;
        Ok(if written == Warning::AppData || real == Warning::AppData { Warning::AppData } else { Warning::None })
    }
}

/// A folder on another disk than its parent: moving it would take the whole disk.
#[cfg(unix)]
fn is_mount_point(path: &Path, meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    let parent = path.parent().and_then(|p| fs::metadata(p).ok());
    meta.is_dir() && parent.is_none_or(|p| p.dev() != meta.dev())
}

#[cfg(not(unix))]
fn is_mount_point(_path: &Path, _meta: &fs::Metadata) -> bool {
    false
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Outcome {
    Moved,
    Refused { reason: Refusal },
    Failed { detail: String },
}

/// What the page may offer for one path.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Verdict {
    Allowed { warning: Warning },
    Refused { reason: Refusal },
}

pub fn verdict(guard: &TrashGuard, path: &str) -> Verdict {
    match guard.check(path) {
        Ok(warning) => Verdict::Allowed { warning },
        Err(reason) => Verdict::Refused { reason },
    }
}

/// Checks again, then moves. The OS call only ever recycles: where it cannot, it fails and
/// the item stays where it is.
pub fn move_to_trash(guard: &TrashGuard, path: &str) -> Outcome {
    if let Err(reason) = guard.check(path) {
        return Outcome::Refused { reason };
    }
    #[allow(unused_mut)]
    let mut context = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        // The Finder way asks for permission to control Finder; the file manager way does not.
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        context.set_delete_method(DeleteMethod::NsFileManager);
    }
    match context.delete(path) {
        Ok(()) => Outcome::Moved,
        Err(e) => Outcome::Failed { detail: e.to_string() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |k: &str| map.get(k).cloned()
    }

    fn windows() -> TrashGuard {
        let e = env(&[
            ("USERPROFILE", r"C:\Users\budi"),
            ("SystemDrive", "C:"),
            ("SystemRoot", r"C:\Windows"),
            ("ProgramFiles", r"C:\Program Files"),
            ("ProgramFiles(x86)", r"C:\Program Files (x86)"),
            ("ProgramW6432", r"C:\Program Files"),
            ("ProgramData", r"C:\ProgramData"),
            ("APPDATA", r"C:\Users\budi\AppData\Roaming"),
            ("LOCALAPPDATA", r"C:\Users\budi\AppData\Local"),
            ("OneDrive", r"C:\Users\budi\OneDrive"),
        ]);
        let known = vec![r"C:\Users\budi\OneDrive\Documents".to_string(), r"D:\Foto".to_string()];
        let own = vec![r"C:\Users\budi\AppData\Local\Resik".to_string()];
        TrashGuard::build(Os::Windows, &e, known, own).unwrap()
    }

    fn macos() -> TrashGuard {
        let own = vec!["/Applications/Resik.app".to_string(), "/Users/budi/Library/Application Support/io.github.fahroediin.resik".to_string()];
        TrashGuard::build(Os::Mac, &env(&[("HOME", "/Users/budi")]), vec![], own).unwrap()
    }

    fn linux() -> TrashGuard {
        let known = vec!["/home/budi/Dokumen".to_string(), "/home/budi/Unduhan".to_string()];
        let own = vec!["/usr/bin".to_string(), "/home/budi/.local/share/io.github.fahroediin.resik".to_string()];
        TrashGuard::build(Os::Linux, &env(&[("HOME", "/home/budi")]), known, own).unwrap()
    }

    fn expect(g: &TrashGuard, refusal: Refusal, paths: &[&str]) {
        for p in paths {
            assert_eq!(g.check_text(p), Err(refusal), "{p}");
        }
    }

    fn allowed(g: &TrashGuard, warning: Warning, paths: &[&str]) {
        for p in paths {
            assert_eq!(g.check_text(p), Ok(warning), "{p}");
        }
    }

    #[test]
    fn windows_user_files_may_go() {
        let g = windows();
        allowed(&g, Warning::None, &[
            r"C:\Users\budi\Downloads\old.iso",
            r"C:\Users\budi\Downloads\project",
            r"C:\Users\budi\OneDrive\Documents\draft",
            r"C:\Users\budi\Apple\MobileSync\Backup",
            r"C:\Users\budi\code\app\node_modules",
            r"C:\Games\Old",
            r"D:\Foto\2019",
            r"D:\Backup",
            r"c:\users\BUDI\downloads\x", // case does not matter on Windows
        ]);
        allowed(&g, Warning::AppData, &[
            r"C:\Users\budi\AppData\Local\Docker",
            r"C:\Users\budi\AppData\Roaming\Code\Cache",
            r"C:\Users\budi\AppData\LocalLow\Unity",
        ]);
    }

    #[test]
    fn windows_system_folders_stay() {
        let g = windows();
        expect(&g, Refusal::System, &[
            r"C:\Windows",
            r"C:\Windows\Installer",
            r"C:\Program Files\App",
            r"C:\Program Files (x86)\Steam",
            r"C:\ProgramData\Microsoft",
            r"C:\pagefile.sys",
            r"C:\hiberfil.sys",
            r"C:\swapfile.sys",
            r"C:\System Volume Information",
            r"C:\$Recycle.Bin\S-1-5-21",
            r"D:\$RECYCLE.BIN",
            r"C:\Recovery",
            r"C:\Windows.old",
        ]);
        expect(&g, Refusal::Root, &[r"C:\", r"D:\"]);
        expect(&g, Refusal::Malformed, &["", r"Users\budi", r"C:\Users\budi\..\x", r"\\server\share\x"]);
    }

    #[test]
    fn windows_folders_that_hold_others_stay() {
        let g = windows();
        expect(&g, Refusal::Parent, &[
            r"C:\Users",
            r"C:\Users\budi",
            r"C:\Users\other",
            r"C:\Users\Public",
            r"C:\Users\budi\Downloads",
            r"C:\Users\budi\Desktop",
            r"C:\Users\budi\Documents",
            r"C:\Users\budi\OneDrive",
            r"C:\Users\budi\OneDrive\Documents",
            r"C:\Users\budi\AppData",
            r"C:\Users\budi\AppData\Local",
            r"C:\Users\budi\AppData\Roaming",
            r"C:\Users\budi\AppData\LocalLow",
            r"D:\Foto",
        ]);
        expect(&g, Refusal::Resik, &[r"C:\Users\budi\AppData\Local\Resik", r"C:\Users\budi\AppData\Local\Resik\logs"]);
    }

    #[test]
    fn macos_rules() {
        let g = macos();
        allowed(&g, Warning::None, &[
            "/Users/budi/Downloads/old.dmg",
            "/Users/budi/Movies/clip",
            "/Volumes/Data/backup",
            "/users/BUDI/downloads/x",
        ]);
        allowed(&g, Warning::AppData, &[
            "/Users/budi/Library/Developer/CoreSimulator",
            "/Users/budi/Library/Caches/Homebrew",
        ]);
        expect(&g, Refusal::System, &["/System/Library", "/Library/Caches", "/Applications/Xcode.app", "/usr/local", "/private/var/vm", "/tmp/x", "/Users/other/Downloads/x"]);
        expect(&g, Refusal::Root, &["/"]);
        expect(&g, Refusal::Parent, &[
            "/Users",
            "/Users/budi",
            "/Users/other",
            "/Users/budi/Downloads",
            "/Users/budi/Movies",
            "/Users/budi/Library",
            "/Users/budi/Library/Application Support",
            "/Users/budi/Library/Caches",
            "/Volumes",
            "/Volumes/Data",
        ]);
        expect(&g, Refusal::Resik, &["/Applications/Resik.app/Contents", "/Users/budi/Library/Application Support/io.github.fahroediin.resik"]);
    }

    #[test]
    fn linux_rules() {
        let g = linux();
        allowed(&g, Warning::None, &[
            "/home/budi/Unduhan/old.iso",
            "/home/budi/Downloads/x",
            "/home/budi/.npm",
            "/media/budi/USB/old",
            "/run/media/budi/USB/old",
            "/mnt/data/backup",
        ]);
        allowed(&g, Warning::AppData, &["/home/budi/.config/Code/Cache", "/home/budi/.local/share/Steam"]);
        expect(&g, Refusal::System, &["/usr/share", "/etc/x", "/var/log", "/opt/app", "/tmp/x", "/home/other/x", "/snap/x"]);
        expect(&g, Refusal::Root, &["/"]);
        expect(&g, Refusal::Parent, &[
            "/home",
            "/home/budi",
            "/home/other",
            "/home/budi/Dokumen",
            "/home/budi/Unduhan",
            "/home/budi/.config",
            "/home/budi/.local",
            "/home/budi/.local/share",
            "/home/budi/.cache",
            "/media",
            "/media/budi",
            "/media/budi/USB",
            "/run/media/budi/USB",
            "/mnt",
            "/mnt/data",
        ]);
        expect(&g, Refusal::Resik, &["/usr/bin/resik", "/home/budi/.local/share/io.github.fahroediin.resik"]);
        assert_eq!(g.check_text("/home/budi/Dokumen/x"), Ok(Warning::None), "case-sensitive: inside is fine");
    }

    /// A guard whose home is a fresh folder, so tests on every OS stay inside it.
    fn home() -> (tempfile::TempDir, std::path::PathBuf, TrashGuard) {
        let dir = tempfile::tempdir().unwrap();
        let home = std::path::PathBuf::from(crate::cleaner::guard::plain(&std::fs::canonicalize(dir.path()).unwrap().to_string_lossy()));
        let text = home.to_string_lossy().into_owned();
        let pairs = [("HOME", text.as_str()), ("USERPROFILE", text.as_str()), ("SystemRoot", r"C:\Windows")];
        let e = env(&pairs);
        let guard = TrashGuard::build(Os::current(), &e, vec![], vec![]).unwrap();
        (dir, home, guard)
    }

    #[test]
    fn the_disk_is_checked_too() {
        let (_dir, home, g) = home();
        let folder = home.join("old");
        std::fs::create_dir_all(folder.join("inside")).unwrap();
        std::fs::write(home.join("big.iso"), b"x").unwrap();
        let s = |p: &std::path::Path| p.to_string_lossy().into_owned();
        assert_eq!(g.check(&s(&folder)), Ok(Warning::None));
        assert_eq!(g.check(&s(&home.join("big.iso"))), Ok(Warning::None));
        assert_eq!(g.check(&s(&home.join("gone"))), Err(Refusal::Missing));
        assert_eq!(g.check(&s(&home)), Err(Refusal::Parent));
    }

    #[test]
    fn links_are_refused_and_their_targets_stay() {
        let (_dir, home, g) = home();
        let target = home.join("target");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("keep.txt"), b"keep").unwrap();
        let link = home.join("link");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, &link).unwrap();
        #[cfg(windows)]
        {
            let status = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&link)
                .arg(&target)
                .output()
                .unwrap();
            assert!(status.status.success());
        }
        let link = link.to_string_lossy().into_owned();
        assert_eq!(g.check(&link), Err(Refusal::Link));
        assert_eq!(move_to_trash(&g, &link), Outcome::Refused { reason: Refusal::Link });
        assert!(target.join("keep.txt").exists());
    }

    #[test]
    fn dot_dot_and_user_folders_are_refused_on_disk_too() {
        let (_dir, home, g) = home();
        let inner = home.join("Documents");
        std::fs::create_dir_all(&inner).unwrap();
        // The parent folder spelled through `..` never reaches the disk check.
        let sneaky = format!("{}{}x{}..", home.to_string_lossy(), std::path::MAIN_SEPARATOR, std::path::MAIN_SEPARATOR);
        assert_eq!(g.check(&sneaky), Err(Refusal::Malformed));
        assert_eq!(g.check(&inner.to_string_lossy()), Err(Refusal::Parent));
    }

    #[test]
    fn refused_paths_are_never_moved() {
        let (_dir, home, g) = home();
        assert_eq!(move_to_trash(&g, &home.to_string_lossy()), Outcome::Refused { reason: Refusal::Parent });
        assert!(home.exists());
        assert_eq!(move_to_trash(&g, &home.join("gone").to_string_lossy()), Outcome::Refused { reason: Refusal::Missing });
    }

    /// Moves real files to this computer's Recycle Bin or Trash, so CI runs it on purpose.
    #[test]
    #[ignore]
    fn a_picked_folder_goes_to_the_trash() {
        let dir = tempfile::tempdir_in(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap()).unwrap();
        let picked = dir.path().join("resik-trash-test");
        std::fs::create_dir_all(picked.join("inside")).unwrap();
        std::fs::write(picked.join("inside").join("a.bin"), vec![1u8; 4096]).unwrap();
        let g = TrashGuard::for_current_user().unwrap();
        assert_eq!(move_to_trash(&g, &picked.to_string_lossy()), Outcome::Moved);
        assert!(!picked.exists(), "it left its place");
        #[cfg(not(target_os = "macos"))]
        let found = trash::os_limited::list().unwrap().into_iter().any(|item| item.name == "resik-trash-test");
        #[cfg(target_os = "macos")]
        let found = std::fs::read_dir(std::path::Path::new(&std::env::var("HOME").unwrap()).join(".Trash"))
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("resik-trash-test"));
        assert!(found, "it is in the trash, not gone");
    }
}
