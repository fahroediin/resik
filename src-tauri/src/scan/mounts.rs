//! Which mounted folders belong to the scanned disk. Other disks, network
//! shares and virtual file systems are left out, and nothing is counted twice.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

struct Mount {
    device: String,
    /// Folder (or btrfs subvolume) of the file system that is mounted.
    fs_root: PathBuf,
    point: PathBuf,
    kind: String,
}

/// Mount points below the scanned folder, and whether to enter them.
pub struct MountRules(HashMap<PathBuf, bool>);

impl MountRules {
    /// Only Linux needs the list; elsewhere comparing devices is enough.
    pub fn load(root: &Path) -> Self {
        let text = if cfg!(target_os = "linux") {
            std::fs::read("/proc/self/mountinfo").unwrap_or_default()
        } else {
            vec![]
        };
        Self::parse(&String::from_utf8_lossy(&text), root)
    }

    pub fn parse(mountinfo: &str, root: impl AsRef<Path>) -> Self {
        let root = root.as_ref();
        let mounts: Vec<Mount> = mountinfo.lines().filter_map(parse_line).collect();
        // The mount that holds the scanned folder. A later mount on the same point hides earlier ones.
        let Some(base) = mounts
            .iter()
            .filter(|m| root.starts_with(&m.point))
            .max_by_key(|m| m.point.components().count())
        else {
            return Self(HashMap::new());
        };
        let mut counted = vec![&base.fs_root];
        let mut rules = HashMap::new();
        for m in mounts.iter().filter(|m| m.point != root && m.point.starts_with(root)) {
            // Subvolumes of one btrfs disk share its space, so they belong to the
            // scan unless that part of the disk is already covered (or is a parent
            // of it, such as a snapshot folder).
            let enter = m.kind == "btrfs"
                && m.device == base.device
                && !counted.iter().any(|c| m.fs_root.starts_with(c) || c.starts_with(&m.fs_root));
            if enter {
                counted.push(&m.fs_root);
            }
            rules.insert(m.point.clone(), enter);
        }
        Self(rules)
    }

    pub fn may_enter(&self, path: &Path, same_device: bool) -> bool {
        self.0.get(path).copied().unwrap_or(same_device)
    }
}

/// `id parent major:minor fs_root mount_point options [optional...] - type source options`
fn parse_line(line: &str) -> Option<Mount> {
    let (left, right) = line.split_once(" - ")?;
    let mut fields = left.split(' ').skip(2);
    Some(Mount {
        device: fields.next()?.into(),
        fs_root: unescape(fields.next()?).into(),
        point: unescape(fields.next()?).into(),
        kind: right.split(' ').next()?.into(),
    })
}

/// The kernel writes space, tab, newline and backslash as octal.
fn unescape(text: &str) -> String {
    text.replace("\\040", " ").replace("\\011", "\t").replace("\\012", "\n").replace("\\134", "\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    const WSL: &str = "\
70 60 8:48 / / rw,relatime - ext4 /dev/sdd rw,discard
71 70 0:30 / /proc rw - proc proc rw
72 70 0:40 / /mnt/c rw - 9p C:\\134 rw
73 70 8:48 / /mnt/wslg/distro ro,relatime shared:1 - ext4 /dev/sdd rw
74 70 0:41 / /mnt/with\\040space rw - tmpfs none rw
";

    const FEDORA: &str = "\
60 1 0:33 /root / rw shared:1 - btrfs /dev/nvme0n1p3 rw,subvol=/root
61 60 0:33 /home /home rw shared:2 - btrfs /dev/nvme0n1p3 rw,subvol=/home
62 60 0:33 /home /srv/home-again rw - btrfs /dev/nvme0n1p3 rw,subvol=/home
63 60 259:2 / /boot rw - ext4 /dev/nvme0n1p2 rw
64 60 0:50 / /data rw - btrfs /dev/sdb1 rw
";

    #[test]
    fn every_other_mount_is_skipped_even_the_same_disk_seen_again() {
        let m = MountRules::parse(WSL, "/");
        for p in ["/proc", "/mnt/c", "/mnt/wslg/distro", "/mnt/with space"] {
            assert!(!m.may_enter(Path::new(p), true), "{p}");
        }
        assert!(m.may_enter(Path::new("/home"), true));
        assert!(!m.may_enter(Path::new("/unknown"), false), "other device, not in the list");
    }

    #[test]
    fn btrfs_subvolumes_of_the_same_disk_are_entered_once() {
        let m = MountRules::parse(FEDORA, "/");
        assert!(m.may_enter(Path::new("/home"), false));
        assert!(!m.may_enter(Path::new("/srv/home-again"), false));
        assert!(!m.may_enter(Path::new("/boot"), false));
        assert!(!m.may_enter(Path::new("/data"), false));
    }

    #[test]
    fn mounts_outside_the_scanned_folder_do_not_matter() {
        let m = MountRules::parse(FEDORA, "/home");
        assert!(m.may_enter(Path::new("/home/budi"), true));
        assert!(!m.may_enter(Path::new("/home/usb"), false));
    }

    #[test]
    fn broken_lines_are_ignored() {
        let m = MountRules::parse("garbage\n\n1 2 3\n", "/");
        assert!(m.may_enter(Path::new("/x"), true));
        assert!(!m.may_enter(Path::new("/x"), false));
    }
}
