//! XDG autostart (`*.desktop` files), used on Linux. A system entry is switched
//! off by a copy with `Hidden=true` in the user's folder, as the XDG spec says.

use super::{Item, SetError};
use crate::storage::with_suffix;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Folders {
    pub user: PathBuf,
    /// First one wins when a file name repeats.
    pub system: Vec<PathBuf>,
    /// Names in XDG_CURRENT_DESKTOP, such as "ubuntu" and "GNOME".
    pub desktops: Vec<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Entry {
    name: String,
    exec: String,
    enabled: bool,
    only: Vec<String>,
    not: Vec<String>,
}

const OFF_KEYS: [&str; 2] = ["Hidden", "X-GNOME-Autostart-enabled"];

fn key_of(line: &str) -> &str {
    line.split('=').next().unwrap_or_default().trim()
}

fn is_main_header(line: &str) -> bool {
    line.trim() == "[Desktop Entry]"
}

fn parse(text: &str) -> Option<Entry> {
    let mut lines = text.lines().skip_while(|l| !is_main_header(l));
    lines.next()?;
    let mut entry = Entry { enabled: true, ..Entry::default() };
    let names = |value: &str| value.split(';').filter(|n| !n.is_empty()).map(String::from).collect();
    for line in lines.take_while(|l| !l.trim_start().starts_with('[')) {
        let Some((_, value)) = line.split_once('=') else { continue };
        let value = value.trim();
        match key_of(line) {
            "Name" => entry.name = value.into(),
            "Exec" => entry.exec = value.into(),
            "Hidden" if value == "true" => entry.enabled = false,
            "X-GNOME-Autostart-enabled" if value == "false" => entry.enabled = false,
            "OnlyShowIn" => entry.only = names(value),
            "NotShowIn" => entry.not = names(value),
            _ => {}
        }
    }
    Some(entry)
}

impl Entry {
    fn shown_on(&self, desktops: &[String]) -> bool {
        (self.only.is_empty() || self.only.iter().any(|d| desktops.contains(d)))
            && !self.not.iter().any(|d| desktops.contains(d))
    }
}

/// The same file with only its on/off keys changed.
fn with_enabled(text: &str, enabled: bool) -> Option<String> {
    parse(text)?;
    let (mut out, mut seen, mut in_main) = (String::new(), false, false);
    for line in text.lines() {
        if line.trim_start().starts_with('[') {
            in_main = !seen && is_main_header(line);
        } else if in_main && OFF_KEYS.contains(&key_of(line)) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
        if in_main && !seen {
            seen = true;
            if !enabled {
                out.push_str("Hidden=true\n");
            }
        }
    }
    Some(out)
}

fn files(dir: &Path) -> Vec<(String, Entry)> {
    let Ok(files) = fs::read_dir(dir) else { return vec![] };
    files
        .flatten()
        .filter_map(|f| {
            let name = f.file_name().into_string().ok().filter(|n| n.ends_with(".desktop"))?;
            Some((name, parse(&fs::read_to_string(f.path()).ok()?)?))
        })
        .collect()
}

pub fn list(folders: &Folders) -> Vec<Item> {
    // Lowest priority first, so the file that counts is the last one seen.
    let mut found: BTreeMap<String, (Entry, bool)> = BTreeMap::new();
    for dir in folders.system.iter().rev() {
        found.extend(files(dir).into_iter().map(|(file, entry)| (file, (entry, true))));
    }
    for (file, mut entry) in files(&folders.user) {
        let system = found.remove(&file).map(|(system, _)| system);
        // Other tools write copies that hold nothing but the switch.
        if let Some(system) = &system {
            if entry.name.is_empty() {
                entry.name = system.name.clone();
            }
            if entry.exec.is_empty() {
                entry.exec = system.exec.clone();
            }
        }
        found.insert(file, (entry, system.is_some()));
    }
    found
        .into_iter()
        .filter(|(_, (entry, _))| entry.shown_on(&folders.desktops))
        .map(|(file, (entry, all_users))| Item {
            name: if entry.name.is_empty() { file.trim_end_matches(".desktop").into() } else { entry.name },
            command: entry.exec,
            enabled: Some(entry.enabled),
            all_users,
            needs_admin: false,
            id: file,
        })
        .collect()
}

pub fn set(folders: &Folders, id: &str, enabled: bool) -> Result<(), SetError> {
    // Only names that were just listed, so an id can never be a path elsewhere.
    if !list(folders).iter().any(|i| i.id == id) {
        return Err(SetError::NotFound);
    }
    let target = folders.user.join(id);
    let text = std::iter::once(&folders.user)
        .chain(&folders.system)
        .find_map(|dir| fs::read_to_string(dir.join(id)).ok())
        .ok_or(SetError::NotFound)?;
    let text = with_enabled(&text, enabled).ok_or(SetError::NotFound)?;
    fs::create_dir_all(&folders.user)?;
    let tmp = with_suffix(&target, ".tmp");
    fs::write(&tmp, text)?;
    // Replaces a link instead of writing through it into an app's own file.
    fs::rename(&tmp, &target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "[Desktop Entry]\nType=Application\nName=Tailscale\nName[id]=Tailscale Indonesia\nExec=/usr/bin/tailscale up\n\n[Desktop Action quit]\nName=Quit\nHidden=true\n";

    fn folders(root: &Path) -> Folders {
        let f = Folders {
            user: root.join("user"),
            system: vec![root.join("sys1"), root.join("sys2")],
            desktops: vec!["ubuntu".into(), "GNOME".into()],
        };
        for dir in &f.system {
            fs::create_dir_all(dir).unwrap();
        }
        f
    }

    #[test]
    fn reads_only_the_main_group() {
        let e = parse(APP).unwrap();
        assert_eq!((e.name.as_str(), e.exec.as_str(), e.enabled), ("Tailscale", "/usr/bin/tailscale up", true));
        assert_eq!(parse("Name=x\n"), None);
    }

    #[test]
    fn both_off_switches_are_understood() {
        assert!(!parse("[Desktop Entry]\nName=a\nHidden=true\n").unwrap().enabled);
        assert!(!parse("[Desktop Entry]\nName=a\nX-GNOME-Autostart-enabled=false\n").unwrap().enabled);
    }

    #[test]
    fn switching_changes_nothing_but_the_switch() {
        let off = with_enabled(APP, false).unwrap();
        assert!(!parse(&off).unwrap().enabled);
        assert!(off.contains("Name[id]=Tailscale Indonesia"));
        assert!(off.ends_with("[Desktop Action quit]\nName=Quit\nHidden=true\n"), "other groups stay: {off}");
        assert_eq!(off.matches("Hidden=").count(), 2);

        let gnome = "[Desktop Entry]\nName=a\nX-GNOME-Autostart-enabled=false\n";
        assert!(parse(&with_enabled(gnome, true).unwrap()).unwrap().enabled);
        assert_eq!(with_enabled("nothing here", true), None);
    }

    #[test]
    fn a_system_entry_is_switched_off_with_a_copy_in_the_user_folder() {
        let dir = tempfile::tempdir().unwrap();
        let f = folders(dir.path());
        let system = f.system[0].join("tailscale.desktop");
        fs::write(&system, APP).unwrap();

        let before = list(&f);
        assert_eq!(before.len(), 1);
        assert_eq!((before[0].enabled, before[0].all_users, before[0].needs_admin), (Some(true), true, false));

        set(&f, "tailscale.desktop", false).unwrap();
        assert_eq!(fs::read_to_string(&system).unwrap(), APP, "the system file is untouched");
        let off = list(&f);
        assert_eq!((off.len(), off[0].enabled, off[0].all_users), (1, Some(false), true));

        set(&f, "tailscale.desktop", true).unwrap();
        assert_eq!(list(&f)[0].enabled, Some(true));
    }

    #[test]
    fn entries_for_other_desktops_are_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let f = folders(dir.path());
        let write = |name: &str, extra: &str| {
            fs::write(f.system[1].join(name), format!("[Desktop Entry]\nName={name}\nExec=x\n{extra}\n")).unwrap();
        };
        write("kde.desktop", "OnlyShowIn=KDE;");
        write("gnome.desktop", "OnlyShowIn=GNOME;Unity;");
        write("notgnome.desktop", "NotShowIn=GNOME;");
        write("readme.txt", "");
        let ids: Vec<_> = list(&f).into_iter().map(|i| i.id).collect();
        assert_eq!(ids, ["gnome.desktop"]);
    }

    #[test]
    fn unknown_names_and_paths_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let f = folders(dir.path());
        fs::write(dir.path().join("outside.desktop"), APP).unwrap();
        for id in ["missing.desktop", "../outside.desktop", ""] {
            assert!(matches!(set(&f, id, false), Err(SetError::NotFound)), "{id}");
        }
        assert!(!f.user.exists());
    }
}
