//! Run keys and Startup folders, switched through `StartupApproved` like Task Manager does.

use super::{Item, SetError};
use std::io;
use std::path::{Path, PathBuf};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, REG_BINARY};
use winreg::{HKEY, RegValue};

const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";

enum Place {
    Run(&'static str),
    /// Under this environment variable.
    Folder(&'static str),
}

struct Source {
    id: &'static str,
    hive: HKEY,
    place: Place,
    approved: &'static str,
}

const SOURCES: [Source; 5] = [
    Source { id: "user-run", hive: HKEY_CURRENT_USER, place: Place::Run(RUN), approved: "Run" },
    Source { id: "machine-run", hive: HKEY_LOCAL_MACHINE, place: Place::Run(RUN), approved: "Run" },
    Source { id: "machine-run32", hive: HKEY_LOCAL_MACHINE, place: Place::Run(RUN32), approved: "Run32" },
    Source { id: "user-folder", hive: HKEY_CURRENT_USER, place: Place::Folder("APPDATA"), approved: "StartupFolder" },
    Source {
        id: "machine-folder",
        hive: HKEY_LOCAL_MACHINE,
        place: Place::Folder("ProgramData"),
        approved: "StartupFolder",
    },
];

/// The lowest bit of the first byte is "switched off"; no value means on.
fn is_enabled(value: Option<&[u8]>) -> bool {
    value.and_then(|v| v.first()).is_none_or(|state| state & 1 == 0)
}

/// What Task Manager writes: the state, then when it was switched off.
fn approved_value(enabled: bool, now: u64) -> [u8; 12] {
    let mut value = [0; 12];
    value[0] = if enabled { 2 } else { 3 };
    if !enabled {
        value[4..].copy_from_slice(&now.to_le_bytes());
    }
    value
}

/// Browsers add a long hash to their entry's name.
fn display_name(raw: &str) -> &str {
    let name = raw.strip_suffix(".lnk").or(raw.strip_suffix(".url")).unwrap_or(raw);
    match name.rsplit_once('_') {
        Some((start, hash)) if hash.len() == 32 && hash.bytes().all(|b| b.is_ascii_hexdigit()) => start,
        _ => name,
    }
}

fn read_approved(parent: &RegKey, path: &str, name: &str) -> bool {
    let value = parent.open_subkey(path).and_then(|key| key.get_raw_value(name));
    is_enabled(value.ok().as_ref().map(|v| &*v.bytes))
}

/// Write, then read back, so a silently refused change is never shown as done.
fn write_approved(parent: &RegKey, path: &str, name: &str, enabled: bool) -> io::Result<()> {
    // FILETIME: 100 ns steps since 1601.
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let now = 116_444_736_000_000_000 + (unix.as_nanos() / 100) as u64;
    let value = RegValue { bytes: approved_value(enabled, now).to_vec().into(), vtype: REG_BINARY };
    let (key, _) = parent.create_subkey_with_flags(path, KEY_SET_VALUE)?;
    key.set_raw_value(name, &value)?;
    if read_approved(parent, path, name) == enabled {
        Ok(())
    } else {
        Err(io::Error::other("the change did not stick"))
    }
}

/// Names and commands of one source.
fn entries(source: &Source) -> Vec<(String, String)> {
    match source.place {
        Place::Run(path) => {
            let Ok(key) = RegKey::predef(source.hive).open_subkey(path) else { return vec![] };
            key.enum_values()
                .flatten()
                .filter(|(name, _)| !name.is_empty())
                .map(|(name, _)| {
                    let command = key.get_value::<String, _>(&name).unwrap_or_default();
                    (name, command)
                })
                .collect()
        }
        Place::Folder(variable) => {
            let Some(base) = std::env::var_os(variable) else { return vec![] };
            folder_entries(&PathBuf::from(base).join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
        }
    }
}

fn folder_entries(dir: &Path) -> Vec<(String, String)> {
    let Ok(files) = std::fs::read_dir(dir) else { return vec![] };
    files
        .flatten()
        .filter(|f| f.file_type().is_ok_and(|t| !t.is_dir()))
        .map(|f| (f.file_name().to_string_lossy().into_owned(), f.path().to_string_lossy().into_owned()))
        .filter(|(name, _)| !name.eq_ignore_ascii_case("desktop.ini"))
        .collect()
}

pub fn list() -> Vec<Item> {
    let mut items = vec![];
    for source in &SOURCES {
        let hive = RegKey::predef(source.hive);
        let approved = format!(r"{APPROVED}\{}", source.approved);
        let shared = source.hive == HKEY_LOCAL_MACHINE;
        for (name, command) in entries(source) {
            items.push(Item {
                id: format!("{}|{name}", source.id),
                name: display_name(&name).to_string(),
                command,
                enabled: Some(read_approved(&hive, &approved, &name)),
                all_users: shared,
                needs_admin: shared,
            });
        }
    }
    items
}

pub fn set(item: &Item, enabled: bool) -> Result<(), SetError> {
    let (source, name) = item.id.split_once('|').ok_or(SetError::NotFound)?;
    let source = SOURCES.iter().find(|s| s.id == source).ok_or(SetError::NotFound)?;
    let path = format!(r"{APPROVED}\{}", source.approved);
    Ok(write_approved(&RegKey::predef(source.hive), &path, name, enabled)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lowest_bit_decides() {
        assert!(is_enabled(None));
        assert!(is_enabled(Some(&[])));
        for on in [0x02, 0x06] {
            assert!(is_enabled(Some(&[on, 0, 0, 0])), "{on:#x}");
        }
        for off in [0x03, 0x07] {
            assert!(!is_enabled(Some(&[off, 0, 0, 0])), "{off:#x}");
        }
    }

    #[test]
    fn written_values_have_the_task_manager_shape() {
        assert_eq!(approved_value(true, 0x0102), [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(approved_value(false, 0x0102), [3, 0, 0, 0, 2, 1, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn names_lose_file_endings_and_browser_hashes() {
        assert_eq!(display_name("Tailscale.lnk"), "Tailscale");
        assert_eq!(display_name("MicrosoftEdgeAutoLaunch_C46CFC0629905CC775E70B50EA8A519C"), "MicrosoftEdgeAutoLaunch");
        assert_eq!(display_name("Docker Desktop"), "Docker Desktop");
        assert_eq!(display_name("my_tool"), "my_tool");
    }

    /// Works on its own key, never on the real startup list.
    #[test]
    fn switching_round_trip_on_a_test_key() {
        let path = format!(r"Software\Resik-test-{}", uuid::Uuid::new_v4());
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let check = || -> io::Result<()> {
            assert!(read_approved(&user, &path, "App"), "a missing value means on");
            write_approved(&user, &path, "App", false)?;
            assert!(!read_approved(&user, &path, "App"));
            assert!(read_approved(&user, &path, "Other"));
            write_approved(&user, &path, "App", true)?;
            assert!(read_approved(&user, &path, "App"));
            Ok(())
        };
        let result = check();
        user.delete_subkey_all(&path).unwrap();
        result.unwrap();
    }

    #[test]
    fn folders_list_files_but_not_desktop_ini() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("desktop.ini"), "").unwrap();
        std::fs::write(dir.path().join("Tool.lnk"), "").unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        let got = folder_entries(dir.path());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, "Tool.lnk");
        assert!(folder_entries(&dir.path().join("missing")).is_empty());
    }

    #[test]
    fn ids_are_unique_and_only_shared_items_need_admin() {
        let items = list();
        let ids: std::collections::HashSet<_> = items.iter().map(|i| &i.id).collect();
        assert_eq!(ids.len(), items.len());
        assert!(items.iter().all(|i| i.needs_admin == i.all_users && i.enabled.is_some()));
    }

    #[test]
    fn the_elevated_side_refuses_the_users_own_items() {
        for item in list().iter().filter(|i| !i.needs_admin) {
            assert!(matches!(super::super::set_as_admin(&item.id, true), Err(SetError::NotFound)));
        }
        assert!(matches!(super::super::set_as_admin("user-run|nope", true), Err(SetError::NotFound)));
    }
}
