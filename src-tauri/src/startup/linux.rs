use super::desktop::{self, Folders};
use super::{Item, SetError};
use std::path::PathBuf;

fn absolute(key: &str) -> Option<PathBuf> {
    std::env::var_os(key).map(PathBuf::from).filter(|p| p.is_absolute())
}

fn folders() -> Option<Folders> {
    let config = absolute("XDG_CONFIG_HOME").or_else(|| Some(absolute("HOME")?.join(".config")))?;
    let list = |key: &str, default: &str| {
        let value = std::env::var(key).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.into());
        value.split(':').map(String::from).collect::<Vec<_>>()
    };
    Some(Folders {
        user: config.join("autostart"),
        system: list("XDG_CONFIG_DIRS", "/etc/xdg")
            .iter()
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map(|p| p.join("autostart"))
            .collect(),
        desktops: list("XDG_CURRENT_DESKTOP", ""),
    })
}

pub fn list() -> Vec<Item> {
    folders().map(|f| desktop::list(&f)).unwrap_or_default()
}

pub fn set(item: &Item, enabled: bool) -> Result<(), SetError> {
    desktop::set(&folders().ok_or(SetError::NotFound)?, &item.id, enabled)
}
