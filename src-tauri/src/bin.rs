//! What is in the Recycle Bin or Trash: list it, delete one item for good, or put it back.
//! The page only names an item by its id, and an id counts only while a fresh list of the
//! bin holds it, so nothing outside the bin can be deleted from here.
//! macOS offers no such list, so the page does not show this there.

use crate::cleaner::fsops::{self, NameFilter, Rule};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use trash::TrashItem;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BinItem {
    pub id: String,
    pub name: String,
    /// The folder it came from.
    pub folder: String,
    /// Where it was, `folder` and `name` together.
    pub path: String,
    /// Seconds since 1970; none when the bin does not say.
    pub deleted_at: Option<i64>,
    /// None for a folder, which has to be counted first, or when it cannot be read.
    pub bytes: Option<u64>,
    pub is_folder: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSize {
    pub id: String,
    pub bytes: u64,
    /// A part could not be read.
    pub at_least: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Deletion {
    Deleted,
    /// It left the bin before, for example through the file manager.
    Missing,
    /// Some or all of it is still in the bin.
    Kept { detail: String },
    Failed { detail: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Restoration {
    Restored,
    Missing,
    /// Something with its name is already there.
    Occupied,
    /// The folder it came from is gone.
    NoFolder,
    Failed { detail: String },
}

#[cfg(not(target_os = "macos"))]
use trash::os_limited as os;

#[cfg(target_os = "macos")]
mod os {
    use trash::{Error, TrashItem};

    fn unsupported<T>() -> Result<T, Error> {
        Err(Error::Unknown { description: "not available on macOS".into() })
    }
    pub fn list() -> Result<Vec<TrashItem>, Error> {
        unsupported()
    }
    pub fn purge_all(_items: [&TrashItem; 1]) -> Result<(), Error> {
        unsupported()
    }
    pub fn restore_all(_items: [TrashItem; 1]) -> Result<(), Error> {
        unsupported()
    }
}

fn id_of(item: &TrashItem) -> String {
    item.id.to_string_lossy().into_owned()
}

/// The one item with this id. Two that read the same are none: better to do nothing.
fn find(items: Vec<TrashItem>, id: &str) -> Option<TrashItem> {
    let mut found = items.into_iter().filter(|item| id_of(item) == id);
    let item = found.next()?;
    found.next().is_none().then_some(item)
}

/// The file or folder inside the bin. Windows names it in the id; Linux keeps it beside
/// the `.trashinfo` file that the id names.
fn content(item: &TrashItem) -> Option<PathBuf> {
    let id = Path::new(&item.id);
    if cfg!(windows) {
        return Some(id.to_path_buf());
    }
    Some(id.parent()?.parent()?.join("files").join(id.file_stem()?))
}

fn describe(item: &TrashItem) -> BinItem {
    let meta = content(item).and_then(|p| fs::symlink_metadata(p).ok());
    let is_folder = meta.as_ref().is_some_and(|m| m.is_dir());
    BinItem {
        id: id_of(item),
        name: item.name.to_string_lossy().into_owned(),
        folder: item.original_parent.to_string_lossy().into_owned(),
        path: item.original_path().to_string_lossy().into_owned(),
        deleted_at: (item.time_deleted > 0).then_some(item.time_deleted),
        bytes: meta.filter(|m| !m.is_dir()).map(|m| m.len()),
        is_folder,
    }
}

pub fn items() -> Result<Vec<BinItem>, String> {
    Ok(os::list().map_err(|e| e.to_string())?.iter().map(describe).collect())
}

/// Counting a large folder takes a while, so the list comes first and this after it.
pub fn folder_sizes() -> Result<Vec<FolderSize>, String> {
    let all = Rule { min_age: Duration::ZERO, name: NameFilter::Any };
    let items = os::list().map_err(|e| e.to_string())?;
    let count = |item: &TrashItem| {
        let measure = fsops::measure(&content(item)?, &all).ok()?;
        (!measure.unreadable).then(|| FolderSize { id: id_of(item), bytes: measure.bytes, at_least: measure.partial })
    };
    Ok(items.iter().filter(|item| describe(item).is_folder).filter_map(count).collect())
}

/// Deletes one item for good. Says so only when a new list no longer has it.
pub fn delete(id: &str) -> (Option<BinItem>, Deletion) {
    let failed = |e: trash::Error| Deletion::Failed { detail: e.to_string() };
    let item = match os::list() {
        Ok(items) => find(items, id),
        Err(e) => return (None, failed(e)),
    };
    let Some(item) = item else {
        return (None, Deletion::Missing);
    };
    let about = describe(&item);
    let done = os::purge_all([&item]);
    let left = match os::list() {
        Ok(items) => items.iter().any(|i| i.id == item.id),
        Err(e) => return (Some(about), failed(e)),
    };
    let outcome = match done {
        _ if !left => Deletion::Deleted,
        Ok(()) => Deletion::Kept { detail: String::new() },
        Err(e) => Deletion::Kept { detail: e.to_string() },
    };
    (Some(about), outcome)
}

/// Puts one item back. Never replaces anything and never makes the folder again.
pub fn restore(id: &str) -> (Option<BinItem>, Restoration) {
    let item = match os::list() {
        Ok(items) => find(items, id),
        Err(e) => return (None, Restoration::Failed { detail: e.to_string() }),
    };
    let Some(item) = item else {
        return (None, Restoration::Missing);
    };
    let about = describe(&item);
    let place = item.original_path();
    if let Some(problem) = blocked(&item.original_parent, &place) {
        return (Some(about), problem);
    }
    let outcome = match os::restore_all([item]) {
        Err(trash::Error::RestoreCollision { .. }) => Restoration::Occupied,
        Err(e) => Restoration::Failed { detail: e.to_string() },
        Ok(()) if fs::symlink_metadata(&place).is_ok() => Restoration::Restored,
        Ok(()) => Restoration::Failed { detail: String::new() },
    };
    (Some(about), outcome)
}

fn blocked(folder: &Path, place: &Path) -> Option<Restoration> {
    if !folder.is_dir() {
        return Some(Restoration::NoFolder);
    }
    // Also sees a link that leads nowhere, which `exists` would miss.
    fs::symlink_metadata(place).is_ok().then_some(Restoration::Occupied)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str) -> TrashItem {
        TrashItem { id: id.into(), name: "old.iso".into(), original_parent: "/home/budi".into(), time_deleted: -1 }
    }

    #[test]
    fn only_an_id_from_the_list_counts() {
        let bin = || vec![item(r"C:\$Recycle.Bin\S-1\$R1.iso"), item(r"C:\$Recycle.Bin\S-1\$R2.iso")];
        assert_eq!(find(bin(), r"C:\$Recycle.Bin\S-1\$R2.iso").unwrap().id, r"C:\$Recycle.Bin\S-1\$R2.iso");
        for other in ["", "old.iso", r"C:\Users\budi\Documents\work.docx", r"C:\$Recycle.Bin\S-1", r"C:\$Recycle.Bin\S-1\$R2.iso\..\x"] {
            assert!(find(bin(), other).is_none(), "{other}");
        }
        assert!(find(vec![item("same"), item("same")], "same").is_none(), "two alike: do nothing");
    }

    #[test]
    fn an_unknown_date_is_left_out() {
        assert_eq!(describe(&item("/nowhere/info/old.iso.trashinfo")).deleted_at, None);
    }

    #[test]
    fn restoring_needs_the_folder_and_a_free_name() {
        let dir = tempfile::tempdir().unwrap();
        let place = dir.path().join("old.iso");
        assert_eq!(blocked(dir.path(), &place), None);
        fs::write(&place, b"new").unwrap();
        assert_eq!(blocked(dir.path(), &place), Some(Restoration::Occupied));
        let gone = dir.path().join("gone");
        assert_eq!(blocked(&gone, &gone.join("old.iso")), Some(Restoration::NoFolder));
    }

    /// Uses this computer's real Recycle Bin or Trash, so CI runs it on purpose.
    #[cfg(not(target_os = "macos"))]
    #[test]
    #[ignore]
    fn one_item_is_deleted_and_the_other_comes_back() {
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap();
        let dir = tempfile::tempdir_in(home).unwrap();
        let [folder, file, plain] = ["resik-bin-folder", "resik-bin-file.txt", "not-in-the-bin.txt"].map(|n| dir.path().join(n));
        fs::create_dir_all(folder.join("inside")).unwrap();
        fs::write(folder.join("inside").join("a.bin"), vec![1u8; 4096]).unwrap();
        fs::write(&file, b"keep me").unwrap();
        fs::write(&plain, b"mine").unwrap();
        trash::delete_all([&folder, &file]).unwrap();

        let listed = |path: &Path| items().unwrap().into_iter().find(|i| Path::new(&i.path) == path);
        let (in_bin, kept) = (listed(&folder).expect("folder listed"), listed(&file).expect("file listed"));
        assert!(in_bin.is_folder && in_bin.bytes.is_none());
        assert_eq!(folder_sizes().unwrap().iter().find(|s| s.id == in_bin.id).unwrap().bytes, 4096);
        assert_eq!((kept.bytes, kept.is_folder), (Some(7), false));
        assert!(kept.deleted_at.is_some());

        // A normal file is not in the bin, so its path deletes nothing.
        assert_eq!(delete(&plain.to_string_lossy()).1, Deletion::Missing);
        assert_eq!(fs::read(&plain).unwrap(), b"mine");

        assert_eq!(delete(&in_bin.id).1, Deletion::Deleted);
        assert!(listed(&folder).is_none() && !folder.exists());
        assert_eq!(delete(&in_bin.id).1, Deletion::Missing);
        assert!(listed(&file).is_some(), "the other item stays");

        fs::write(&file, b"newer").unwrap();
        assert_eq!(restore(&kept.id).1, Restoration::Occupied);
        assert_eq!(fs::read(&file).unwrap(), b"newer", "nothing was replaced");
        fs::remove_file(&file).unwrap();
        assert_eq!(restore(&kept.id).1, Restoration::Restored);
        assert_eq!(fs::read(&file).unwrap(), b"keep me");
        assert!(listed(&file).is_none());
    }

    /// Windows keeps what another program holds open. On Linux an open file can go.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn what_is_in_use_stays_in_the_bin() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir_in(std::env::var_os("USERPROFILE").unwrap()).unwrap();
        let folder = dir.path().join("resik-bin-locked");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("free.txt"), b"x").unwrap();
        fs::write(folder.join("locked.txt"), b"x").unwrap();
        trash::delete(&folder).unwrap();
        let find = || items().unwrap().into_iter().find(|i| Path::new(&i.path) == folder);
        let item = find().unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(Path::new(&item.id).join("locked.txt")).unwrap();
        let outcome = delete(&item.id).1;
        assert!(matches!(outcome, Deletion::Kept { .. }), "{outcome:?}");
        assert!(find().is_some(), "still listed");
        drop(lock);
        assert_eq!(delete(&item.id).1, Deletion::Deleted);
    }
}
