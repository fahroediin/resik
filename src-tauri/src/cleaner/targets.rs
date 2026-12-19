//! The cleaner's fixed target list per OS (design 6.4). Only cache folders:
//! no logins, history, bookmarks, passwords or site data. A `*` segment means
//! "each real folder here" (browser profiles), expanded without following links.

use super::fsops::NameFilter;
use crate::paths::Os;
use crate::platform::is_link_like;
use serde::Serialize;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Home,
    /// The user's temp folder (Windows).
    Temp,
    LocalAppData,
    RoamingAppData,
    WinDir,
    ProgramData,
    ProgramFilesX86,
    /// /var/cache, only to see how much a package manager keeps.
    VarCache,
    XdgCache,
    XdgConfig,
    XdgData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    pub base: Base,
    pub rel: &'static [&'static str],
}

impl Location {
    pub fn new(base: Base, rel: &'static [&'static str]) -> Self {
        Self { base, rel }
    }

    /// The base folder on `os`, or None when that machine does not have it.
    pub fn base_text(&self, os: Os, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
        let get = |k: &str| env(k).filter(|v| !v.is_empty());
        let xdg = |key: &str, fallback: &str| match get(key) {
            Some(v) if v.starts_with('/') => Some(v),
            _ => get("HOME").map(|h| format!("{}/{fallback}", h.trim_end_matches('/'))),
        };
        match (os, self.base) {
            (Os::Windows, Base::Home) => get("USERPROFILE"),
            (Os::Windows, Base::Temp) => get("TEMP"),
            (Os::Windows, Base::LocalAppData) => get("LOCALAPPDATA"),
            (Os::Windows, Base::RoamingAppData) => get("APPDATA"),
            (Os::Windows, Base::WinDir) => get("SystemRoot"),
            (Os::Windows, Base::ProgramData) => get("ProgramData"),
            (Os::Windows, Base::ProgramFilesX86) => get("ProgramFiles(x86)"),
            (Os::Mac | Os::Linux, Base::Home) => get("HOME"),
            (Os::Linux, Base::VarCache) => Some("/var/cache".into()),
            (Os::Linux, Base::XdgCache) => xdg("XDG_CACHE_HOME", ".cache"),
            (Os::Linux, Base::XdgConfig) => xdg("XDG_CONFIG_HOME", ".config"),
            (Os::Linux, Base::XdgData) => xdg("XDG_DATA_HOME", ".local/share"),
            _ => None,
        }
    }

    pub fn join_text(&self, os: Os, base: &str) -> String {
        let sep = os.separator();
        let mut text = base.trim_end_matches(['/', '\\']).to_string();
        for seg in self.rel {
            text.push(sep);
            text.push_str(seg);
        }
        text
    }

    /// Existing paths for this location under `base`, with `*` expanded.
    pub fn expand(&self, _os: Os, base: &str) -> Vec<PathBuf> {
        let start = base.trim_end_matches(['/', '\\']);
        let mut current = vec![PathBuf::from(if start.is_empty() { base } else { start })];
        for seg in self.rel {
            if *seg == "*" {
                current = current
                    .iter()
                    .filter_map(|p| fs::read_dir(p).ok())
                    .flat_map(|d| d.flatten())
                    .filter(|e| fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_dir() && !is_link_like(&m)))
                    .map(|e| e.path())
                    .collect();
            } else {
                current.iter_mut().for_each(|p| p.push(seg));
            }
        }
        current.retain(|p| fs::symlink_metadata(p).is_ok());
        current
    }

    pub fn resolve(&self, os: Os, env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
        self.base_text(os, env).map(|b| self.expand(os, &b)).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    System,
    Browser,
    App,
    Developer,
    Trash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Empty the folders, keeping files newer than `min_age_days`.
    Contents { min_age_days: u32, name: NameFilter },
    /// Delete one file.
    File,
    /// Run an official tool with fixed arguments.
    Command { program: &'static str, args: &'static [&'static str] },
    /// Windows empties its own Recycle Bin, on every drive.
    RecycleBin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub id: &'static str,
    pub group: Group,
    /// For a command only where its size can be read.
    pub(super) locs: &'static [Location],
    pub action: Action,
    pub admin: bool,
    /// Process names that must not be running (browsers, apps).
    pub close_first: &'static [&'static str],
    /// Included when the user picks "select all".
    pub select_all: bool,
}

impl Target {
    pub fn locations(&self) -> &'static [Location] {
        self.locs
    }

    #[cfg(test)]
    pub const fn test_target(id: &'static str, group: Group, locs: &'static [Location], action: Action) -> Self {
        Self { id, group, locs, action, admin: false, close_first: &[], select_all: true }
    }
}

/// Programs a Command target may run.
pub const ALLOWED_PROGRAMS: &[&str] =
    &["powershell.exe", "xcrun", "apt-get", "dnf", "journalctl", "brew", "pnpm"];

macro_rules! loc {
    ($base:ident $(, $seg:expr)* $(,)?) => {
        Location { base: Base::$base, rel: &[$($seg),*] }
    };
}

const ANY: NameFilter = NameFilter::Any;

const fn folder(
    id: &'static str,
    group: Group,
    locs: &'static [Location],
    min_age_days: u32,
    close_first: &'static [&'static str],
) -> Target {
    Target {
        id,
        group,
        locs,
        action: Action::Contents { min_age_days, name: ANY },
        admin: false,
        close_first,
        select_all: !matches!(group, Group::Trash),
    }
}

const fn command(id: &'static str, group: Group, program: &'static str, args: &'static [&'static str]) -> Target {
    Target {
        id,
        group,
        locs: &[],
        action: Action::Command { program, args },
        admin: false,
        close_first: &[],
        select_all: !matches!(group, Group::Trash),
    }
}

const fn sized(mut t: Target, locs: &'static [Location]) -> Target {
    t.locs = locs;
    t
}

const fn admin(mut t: Target) -> Target {
    t.admin = true;
    t
}

use Group::{App, Browser, Developer, System, Trash};

const WINDOWS: &[Target] = &[
    folder("user-temp", System, &[loc!(Temp)], 2, &[]),
    admin(folder("windows-temp", System, &[loc!(WinDir, "Temp")], 2, &[])),
    admin(folder("windows-update", System, &[loc!(WinDir, "SoftwareDistribution", "Download")], 10, &[])),
    admin(command(
        "delivery-optimization",
        System,
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", "Delete-DeliveryOptimizationCache -Force"],
    )),
    folder("crash-dumps", System, &[loc!(LocalAppData, "CrashDumps")], 0, &[]),
    admin(folder(
        "error-reports",
        System,
        &[
            loc!(ProgramData, "Microsoft", "Windows", "WER", "ReportArchive"),
            loc!(ProgramData, "Microsoft", "Windows", "WER", "ReportQueue"),
        ],
        0,
        &[],
    )),
    Target {
        id: "memory-dump",
        group: System,
        locs: &[loc!(WinDir, "MEMORY.DMP")],
        action: Action::File,
        admin: true,
        close_first: &[],
        select_all: true,
    },
    Target {
        id: "thumbnails",
        group: System,
        locs: &[loc!(LocalAppData, "Microsoft", "Windows", "Explorer")],
        action: Action::Contents { min_age_days: 0, name: NameFilter::PrefixSuffix("thumbcache_", ".db") },
        admin: false,
        close_first: &[],
        select_all: true,
    },
    folder(
        "chrome",
        Browser,
        &[
            loc!(LocalAppData, "Google", "Chrome", "User Data", "*", "Cache"),
            loc!(LocalAppData, "Google", "Chrome", "User Data", "*", "Code Cache"),
            loc!(LocalAppData, "Google", "Chrome", "User Data", "*", "GPUCache"),
        ],
        0,
        &["chrome.exe"],
    ),
    folder(
        "edge",
        Browser,
        &[
            loc!(LocalAppData, "Microsoft", "Edge", "User Data", "*", "Cache"),
            loc!(LocalAppData, "Microsoft", "Edge", "User Data", "*", "Code Cache"),
            loc!(LocalAppData, "Microsoft", "Edge", "User Data", "*", "GPUCache"),
        ],
        0,
        &["msedge.exe"],
    ),
    folder(
        "brave",
        Browser,
        &[
            loc!(LocalAppData, "BraveSoftware", "Brave-Browser", "User Data", "*", "Cache"),
            loc!(LocalAppData, "BraveSoftware", "Brave-Browser", "User Data", "*", "Code Cache"),
            loc!(LocalAppData, "BraveSoftware", "Brave-Browser", "User Data", "*", "GPUCache"),
        ],
        0,
        &["brave.exe"],
    ),
    folder("firefox", Browser, &[loc!(LocalAppData, "Mozilla", "Firefox", "Profiles", "*", "cache2")], 0, &["firefox.exe"]),
    folder("opera", Browser, &[loc!(LocalAppData, "Opera Software", "Opera Stable", "Cache")], 0, &["opera.exe"]),
    folder(
        "discord",
        App,
        &[loc!(RoamingAppData, "discord", "Cache"), loc!(RoamingAppData, "discord", "Code Cache"), loc!(RoamingAppData, "discord", "GPUCache")],
        0,
        &["Discord.exe"],
    ),
    folder(
        "teams",
        App,
        &[
            loc!(RoamingAppData, "Microsoft", "Teams", "Cache"),
            loc!(RoamingAppData, "Microsoft", "Teams", "Code Cache"),
            loc!(RoamingAppData, "Microsoft", "Teams", "GPUCache"),
        ],
        0,
        &["Teams.exe"],
    ),
    folder(
        "vscode",
        App,
        &[
            loc!(RoamingAppData, "Code", "Cache"),
            loc!(RoamingAppData, "Code", "CachedData"),
            loc!(RoamingAppData, "Code", "Code Cache"),
            loc!(RoamingAppData, "Code", "GPUCache"),
        ],
        0,
        &["Code.exe"],
    ),
    folder(
        "slack",
        App,
        &[loc!(RoamingAppData, "Slack", "Cache"), loc!(RoamingAppData, "Slack", "Code Cache"), loc!(RoamingAppData, "Slack", "GPUCache")],
        0,
        &["slack.exe"],
    ),
    folder("spotify", App, &[loc!(LocalAppData, "Spotify", "Data")], 0, &["Spotify.exe"]),
    folder("steam-shaders", App, &[loc!(ProgramFilesX86, "Steam", "steamapps", "shadercache")], 0, &["steam.exe"]),
    folder("npm", Developer, &[loc!(LocalAppData, "npm-cache", "_cacache")], 0, &[]),
    folder("pip", Developer, &[loc!(LocalAppData, "pip", "cache")], 0, &[]),
    folder("yarn", Developer, &[loc!(LocalAppData, "Yarn", "Cache")], 0, &[]),
    command("pnpm", Developer, "pnpm", &["store", "prune"]),
    folder("gradle", Developer, &[loc!(Home, ".gradle", "caches")], 0, &[]),
    folder("nuget", Developer, &[loc!(LocalAppData, "NuGet", "v3-cache")], 0, &[]),
    Target {
        id: "recycle-bin",
        group: Trash,
        locs: &[],
        action: Action::RecycleBin,
        admin: false,
        close_first: &[],
        select_all: false,
    },
];

const MACOS: &[Target] = &[
    folder("user-logs", System, &[loc!(Home, "Library", "Logs")], 7, &[]),
    folder("crash-reports", System, &[loc!(Home, "Library", "Logs", "DiagnosticReports")], 0, &[]),
    folder("safari", Browser, &[loc!(Home, "Library", "Caches", "com.apple.Safari")], 0, &["Safari"]),
    folder("chrome", Browser, &[loc!(Home, "Library", "Caches", "Google", "Chrome")], 0, &["Google Chrome"]),
    folder("edge", Browser, &[loc!(Home, "Library", "Caches", "Microsoft Edge")], 0, &["Microsoft Edge"]),
    folder("brave", Browser, &[loc!(Home, "Library", "Caches", "BraveSoftware", "Brave-Browser")], 0, &["Brave Browser"]),
    folder("firefox", Browser, &[loc!(Home, "Library", "Caches", "Firefox", "Profiles", "*", "cache2")], 0, &["firefox"]),
    folder("opera", Browser, &[loc!(Home, "Library", "Caches", "com.operasoftware.Opera")], 0, &["Opera"]),
    folder(
        "discord",
        App,
        &[
            loc!(Home, "Library", "Application Support", "discord", "Cache"),
            loc!(Home, "Library", "Application Support", "discord", "Code Cache"),
            loc!(Home, "Library", "Application Support", "discord", "GPUCache"),
        ],
        0,
        &["Discord"],
    ),
    folder(
        "vscode",
        App,
        &[
            loc!(Home, "Library", "Application Support", "Code", "Cache"),
            loc!(Home, "Library", "Application Support", "Code", "CachedData"),
            loc!(Home, "Library", "Application Support", "Code", "Code Cache"),
            loc!(Home, "Library", "Application Support", "Code", "GPUCache"),
        ],
        0,
        &["Code", "Visual Studio Code"],
    ),
    folder(
        "slack",
        App,
        &[
            loc!(Home, "Library", "Application Support", "Slack", "Cache"),
            loc!(Home, "Library", "Application Support", "Slack", "Code Cache"),
            loc!(Home, "Library", "Application Support", "Slack", "GPUCache"),
        ],
        0,
        &["Slack"],
    ),
    folder("spotify", App, &[loc!(Home, "Library", "Caches", "com.spotify.client")], 0, &["Spotify"]),
    folder("xcode-derived-data", Developer, &[loc!(Home, "Library", "Developer", "Xcode", "DerivedData")], 0, &["Xcode"]),
    command("simulators", Developer, "xcrun", &["simctl", "delete", "unavailable"]),
    folder("npm", Developer, &[loc!(Home, ".npm", "_cacache")], 0, &[]),
    folder("pip", Developer, &[loc!(Home, "Library", "Caches", "pip")], 0, &[]),
    folder("yarn", Developer, &[loc!(Home, "Library", "Caches", "Yarn")], 0, &[]),
    command("pnpm", Developer, "pnpm", &["store", "prune"]),
    folder("gradle", Developer, &[loc!(Home, ".gradle", "caches")], 0, &[]),
    folder("nuget", Developer, &[loc!(Home, ".local", "share", "NuGet", "v3-cache")], 0, &[]),
    command("homebrew", Developer, "brew", &["cleanup"]),
    folder("trash", Trash, &[loc!(Home, ".Trash")], 0, &[]),
];

const LINUX: &[Target] = &[
    folder("thumbnails", System, &[loc!(XdgCache, "thumbnails")], 0, &[]),
    admin(sized(command("apt", System, "apt-get", &["clean"]), &[loc!(VarCache, "apt", "archives")])),
    admin(command("dnf", System, "dnf", &["clean", "packages"])),
    admin(command("journal", System, "journalctl", &["--vacuum-time=2weeks"])),
    folder("chrome", Browser, &[loc!(XdgCache, "google-chrome")], 0, &["chrome"]),
    folder("chromium", Browser, &[loc!(XdgCache, "chromium")], 0, &["chromium"]),
    folder("edge", Browser, &[loc!(XdgCache, "microsoft-edge")], 0, &["msedge"]),
    folder("brave", Browser, &[loc!(XdgCache, "BraveSoftware", "Brave-Browser")], 0, &["brave"]),
    folder("firefox", Browser, &[loc!(XdgCache, "mozilla", "firefox", "*", "cache2")], 0, &["firefox", "firefox-bin"]),
    folder("opera", Browser, &[loc!(XdgCache, "opera")], 0, &["opera"]),
    folder(
        "discord",
        App,
        &[loc!(XdgConfig, "discord", "Cache"), loc!(XdgConfig, "discord", "Code Cache"), loc!(XdgConfig, "discord", "GPUCache")],
        0,
        &["Discord"],
    ),
    folder(
        "vscode",
        App,
        &[
            loc!(XdgConfig, "Code", "Cache"),
            loc!(XdgConfig, "Code", "CachedData"),
            loc!(XdgConfig, "Code", "Code Cache"),
            loc!(XdgConfig, "Code", "GPUCache"),
        ],
        0,
        &["code"],
    ),
    folder(
        "slack",
        App,
        &[loc!(XdgConfig, "Slack", "Cache"), loc!(XdgConfig, "Slack", "Code Cache"), loc!(XdgConfig, "Slack", "GPUCache")],
        0,
        &["slack"],
    ),
    folder("spotify", App, &[loc!(XdgCache, "spotify")], 0, &["spotify"]),
    folder("npm", Developer, &[loc!(Home, ".npm", "_cacache")], 0, &[]),
    folder("pip", Developer, &[loc!(XdgCache, "pip")], 0, &[]),
    folder("yarn", Developer, &[loc!(XdgCache, "yarn")], 0, &[]),
    command("pnpm", Developer, "pnpm", &["store", "prune"]),
    folder("gradle", Developer, &[loc!(Home, ".gradle", "caches")], 0, &[]),
    folder("nuget", Developer, &[loc!(XdgData, "NuGet", "v3-cache")], 0, &[]),
    command("homebrew", Developer, "brew", &["cleanup"]),
    folder("trash", Trash, &[loc!(XdgData, "Trash", "files"), loc!(XdgData, "Trash", "info")], 0, &[]),
];

pub fn targets(os: Os) -> &'static [Target] {
    match os {
        Os::Windows => WINDOWS,
        Os::Mac => MACOS,
        Os::Linux => LINUX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaner::guard::Guard;
    use crate::paths::Os;
    use std::collections::{HashMap, HashSet};

    fn fake_env(os: Os) -> HashMap<String, String> {
        let pairs: &[(&str, &str)] = match os {
            Os::Windows => &[
                ("USERPROFILE", r"C:\Users\budi"),
                ("TEMP", r"C:\Users\budi\AppData\Local\Temp"),
                ("SystemDrive", "C:"),
                ("SystemRoot", r"C:\Windows"),
                ("ProgramFiles", r"C:\Program Files"),
                ("ProgramFiles(x86)", r"C:\Program Files (x86)"),
                ("ProgramData", r"C:\ProgramData"),
                ("APPDATA", r"C:\Users\budi\AppData\Roaming"),
                ("LOCALAPPDATA", r"C:\Users\budi\AppData\Local"),
            ],
            Os::Mac => &[("HOME", "/Users/budi")],
            Os::Linux => &[("HOME", "/home/budi")],
        };
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    const ALL: [Os; 3] = [Os::Windows, Os::Mac, Os::Linux];

    #[test]
    fn ids_are_unique_and_every_os_has_targets() {
        for os in ALL {
            let list = targets(os);
            assert!(list.len() >= 10, "{os:?} has too few targets");
            let ids: HashSet<_> = list.iter().map(|t| t.id).collect();
            assert_eq!(ids.len(), list.len(), "duplicate id on {os:?}");
        }
    }

    // Every folder in the list, once resolved, must pass the guard on its own OS.
    #[test]
    fn every_target_location_passes_the_guard() {
        for os in ALL {
            let env = fake_env(os);
            let lookup = |k: &str| env.get(k).cloned();
            let guard = Guard::build(os, &lookup, vec![]).unwrap();
            for t in targets(os) {
                for loc in t.locations() {
                    let text = loc.base_text(os, &lookup).map(|b| loc.join_text(os, &b));
                    let Some(text) = text else { continue }; // base not set on this machine
                    // Wildcard segments stand for one real folder name.
                    let probe = text.replace('*', "Default");
                    assert_eq!(guard.check(&probe), Ok(()), "{os:?} target {} -> {probe}", t.id);
                }
            }
        }
    }

    #[test]
    fn trash_is_never_in_select_all_and_commands_are_fixed() {
        for os in ALL {
            for t in targets(os) {
                if t.group == Group::Trash {
                    assert!(!t.select_all, "{} must not be in select all", t.id);
                }
                if let Action::Command { program, args } = t.action {
                    assert!(ALLOWED_PROGRAMS.contains(&program), "{program} not allowed");
                    for a in args {
                        assert!(!a.contains('{') && !a.contains('$'), "templated argument {a}");
                    }
                }
            }
        }
    }

    // As root nothing walks through folders that other users can change.
    #[test]
    fn unix_admin_targets_are_commands_only() {
        for os in [Os::Mac, Os::Linux] {
            for t in targets(os).iter().filter(|t| t.admin) {
                assert!(matches!(t.action, Action::Command { .. }), "{}", t.id);
            }
        }
    }

    #[test]
    fn expected_targets_exist() {
        let ids = |os| targets(os).iter().map(|t| t.id).collect::<HashSet<_>>();
        for id in ["user-temp", "windows-temp", "windows-update", "chrome", "firefox", "npm", "recycle-bin"] {
            assert!(ids(Os::Windows).contains(id), "windows {id}");
        }
        for id in ["user-logs", "xcode-derived-data", "safari", "trash"] {
            assert!(ids(Os::Mac).contains(id), "macos {id}");
        }
        for id in ["thumbnails", "apt", "journal", "trash"] {
            assert!(ids(Os::Linux).contains(id), "linux {id}");
        }
    }

    #[test]
    fn wildcards_expand_to_real_folders_only() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().to_string_lossy().into_owned();
        for p in ["User Data/Default/Cache", "User Data/Profile 1/Cache", "User Data/System Profile"] {
            std::fs::create_dir_all(dir.path().join(p)).unwrap();
        }
        std::fs::write(dir.path().join("User Data/Local State"), "{}").unwrap();
        let loc = Location::new(Base::Home, &["User Data", "*", "Cache"]);
        let mut found: Vec<String> = loc
            .expand(Os::current(), &base)
            .iter()
            .map(|p| p.strip_prefix(dir.path()).unwrap().to_string_lossy().replace('\\', "/"))
            .collect();
        found.sort();
        assert_eq!(found, ["User Data/Default/Cache", "User Data/Profile 1/Cache"]);
    }
}
