//! Apps that start with the session, and switching them off without removing them.
//! Each OS keeps its own switch; Resik uses that one, so the OS settings agree.

use serde::Serialize;
use std::fmt;
use std::io;

#[allow(dead_code)] // compiled everywhere so its tests run on every host
mod desktop;
#[cfg(windows)]
#[path = "windows.rs"]
mod imp;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Picks the item again in `set`. Never a path.
    pub id: String,
    pub name: String,
    pub command: String,
    /// None when the OS does not tell (macOS).
    pub enabled: Option<bool>,
    /// Starts for every user of this computer.
    pub all_users: bool,
    pub needs_admin: bool,
}

#[derive(Debug)]
pub enum SetError {
    NotFound,
    /// Switching this one needs admin rights.
    Denied,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Unsupported,
    Io(io::Error),
}

impl fmt::Display for SetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => write!(f, "startup item not found"),
            Self::Denied => write!(f, "admin rights are needed"),
            Self::Unsupported => write!(f, "not available on this system"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl From<io::Error> for SetError {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::PermissionDenied { Self::Denied } else { Self::Io(e) }
    }
}

pub fn list() -> Vec<Item> {
    let mut items = imp::list();
    items.sort_by_key(|i| i.name.to_lowercase());
    items
}

pub fn find(id: &str) -> Option<Item> {
    list().into_iter().find(|i| i.id == id)
}

pub fn set(id: &str, enabled: bool) -> Result<(), SetError> {
    let item = find(id).ok_or(SetError::NotFound)?;
    imp::set(&item, enabled)
}

/// Elevated side. Only items shared by all users: the admin may be someone
/// else, and their own startup list must not change by accident.
pub fn set_as_admin(id: &str, enabled: bool) -> Result<(), SetError> {
    match find(id) {
        Some(item) if item.needs_admin => imp::set(&item, enabled),
        _ => Err(SetError::NotFound),
    }
}
