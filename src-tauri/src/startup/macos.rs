//! LaunchAgents are listed only: macOS has no public way to switch Login Items
//! for another app, so the page offers the OS settings instead.

use super::{Item, SetError};
use std::path::{Path, PathBuf};

fn agents(dir: &Path, all_users: bool) -> Vec<Item> {
    let Ok(files) = std::fs::read_dir(dir) else { return vec![] };
    files
        .flatten()
        .filter_map(|f| {
            let path = f.path();
            let file = path.file_name()?.to_str()?.to_string();
            let name = file.strip_suffix(".plist")?.to_string();
            Some(Item {
                id: format!("{}|{file}", if all_users { "all" } else { "user" }),
                name,
                command: path.to_string_lossy().into_owned(),
                enabled: None,
                all_users,
                needs_admin: false,
            })
        })
        .collect()
}

pub fn list() -> Vec<Item> {
    let mut items = agents(Path::new("/Library/LaunchAgents"), true);
    if let Some(home) = std::env::var_os("HOME") {
        items.extend(agents(&PathBuf::from(home).join("Library/LaunchAgents"), false));
    }
    items
}

pub fn set(_item: &Item, _enabled: bool) -> Result<(), SetError> {
    Err(SetError::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_property_lists_only() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("com.example.tool.plist"), "").unwrap();
        std::fs::write(dir.path().join(".DS_Store"), "").unwrap();
        let got = agents(dir.path(), false);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].id.as_str(), got[0].enabled), ("user|com.example.tool.plist", None));
    }
}
