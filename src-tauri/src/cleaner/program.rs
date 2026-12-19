//! Full paths of the official tools a target may run. Admin tools are only
//! taken from system folders, never from PATH, which any program can change.

use crate::paths::Os;
use std::path::{Path, PathBuf};

const UNIX_SYSTEM: &[&str] = &["/usr/bin", "/bin", "/usr/sbin", "/sbin"];
/// Apps started from the macOS Dock or a Linux menu often miss these in PATH.
const UNIX_USUAL: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin", "/home/linuxbrew/.linuxbrew/bin"];

pub fn find(os: Os, program: &str, admin: bool, env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    candidates(os, program, admin, env).into_iter().find(|p| p.is_file())
}

fn candidates(os: Os, program: &str, admin: bool, env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    if program == "powershell.exe" {
        let Some(root) = env("SystemRoot") else { return vec![] };
        return vec![Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe")];
    }
    // /usr/bin/xcrun always exists and offers to install Xcode when it is missing.
    if program == "xcrun" && !Path::new("/Applications/Xcode.app").exists() {
        return vec![];
    }
    let in_system = || UNIX_SYSTEM.iter().map(|d| Path::new(d).join(program)).collect();
    if admin || program == "xcrun" {
        return if os == Os::Windows { vec![] } else { in_system() };
    }
    let mut folders: Vec<PathBuf> = env("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if os == Os::Windows {
        folders.extend(env("LOCALAPPDATA").map(|d| Path::new(&d).join("pnpm")));
        folders.extend(env("APPDATA").map(|d| Path::new(&d).join("npm")));
    } else {
        folders.extend(UNIX_USUAL.iter().map(PathBuf::from));
        folders.extend(env("HOME").iter().flat_map(|h| [".local/share/pnpm", "Library/pnpm"].map(|d| Path::new(h).join(d))));
    }
    folders.retain(|f| f.is_absolute());
    let names = if os == Os::Windows { vec![format!("{program}.exe"), format!("{program}.cmd")] } else { vec![program.into()] };
    folders.iter().flat_map(|f| names.iter().map(move |n| f.join(n))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_tools_never_come_from_path() {
        let env = |k: &str| match k {
            "PATH" => Some("/tmp/evil".to_string()),
            "SystemRoot" => Some(r"C:\Windows".to_string()),
            _ => None,
        };
        for os in [Os::Mac, Os::Linux] {
            let found = candidates(os, "apt-get", true, &env);
            assert!(!found.is_empty() && found.iter().all(|p| !p.starts_with("/tmp")), "{found:?}");
        }
        assert!(candidates(Os::Windows, "apt-get", true, &env).is_empty());
        let shell = candidates(Os::Windows, "powershell.exe", true, &env);
        assert!(shell.len() == 1 && shell[0].starts_with(r"C:\Windows"));
    }

    #[test]
    fn user_tools_come_from_absolute_path_entries_only() {
        let dir = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) { "pnpm.cmd" } else { "pnpm" };
        std::fs::write(dir.path().join(name), "").unwrap();
        let joined = std::env::join_paths([Path::new("relative"), dir.path()]).unwrap();
        let env = |k: &str| (k == "PATH").then(|| joined.to_string_lossy().into_owned());
        assert_eq!(find(Os::current(), "pnpm", false, &env), Some(dir.path().join(name)));
        assert_eq!(candidates(Os::current(), "pnpm", false, &env).iter().filter(|p| p.is_relative()).count(), 0);
    }
}
