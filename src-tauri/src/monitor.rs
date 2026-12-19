//! Live system numbers for the overview page: CPU, memory, disks, uptime.

use crate::paths::Os;
use crate::scan;
use serde::Serialize;
use sysinfo::{DiskRefreshKind, Disks, System};

#[derive(Debug, Clone, Serialize)]
pub struct Disk {
    pub name: String,
    pub mount: String,
    #[serde(skip)]
    fs: String,
    pub total: u64,
    pub free: u64,
    /// The disk the OS runs from.
    pub system: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// Percent of all cores together.
    pub cpu: f32,
    pub memory_used: u64,
    pub memory_total: u64,
    pub disks: Vec<Disk>,
    pub uptime_seconds: u64,
}

pub struct Monitor {
    system: System,
    disks: Disks,
    root: String,
}

fn only_space() -> DiskRefreshKind {
    DiskRefreshKind::nothing().with_storage()
}

fn system_root() -> String {
    scan::default_root(Os::current(), &|k| std::env::var(k).ok())
}

fn user_disks(disks: &Disks, root: &str) -> Vec<Disk> {
    let disks = disks
        .iter()
        .map(|d| Disk {
            name: d.name().to_string_lossy().into_owned(),
            mount: d.mount_point().to_string_lossy().into_owned(),
            fs: d.file_system().to_string_lossy().into_owned(),
            total: d.total_space(),
            free: d.available_space(),
            system: false,
        })
        .collect();
    pick_disks(disks, Os::current(), root)
}

/// The same disks as in a sample, read once.
pub fn disks() -> Vec<Disk> {
    Disks::new_with_refreshed_list_specifics(only_space())
        .map(|disks| user_disks(&disks, &system_root()))
        .unwrap_or_default()
}

impl Monitor {
    pub fn new() -> Result<Self, sysinfo::Error> {
        let mut system = System::new()?;
        // CPU use is a difference between two readings; this is the first one.
        system.refresh_cpu_usage();
        Ok(Self {
            system,
            disks: Disks::new_with_refreshed_list_specifics(only_space())?,
            root: system_root(),
        })
    }

    pub fn sample(&mut self) -> Sample {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.disks.refresh_specifics(true, only_space());
        Sample {
            cpu: self.system.global_cpu_usage().clamp(0.0, 100.0),
            memory_used: self.system.used_memory(),
            memory_total: self.system.total_memory(),
            disks: user_disks(&self.disks, &self.root),
            uptime_seconds: System::uptime().unwrap_or(0),
        }
    }
}

/// Keep the disks a user would recognise, each once, the system disk first.
fn pick_disks(mut disks: Vec<Disk>, os: Os, root: &str) -> Vec<Disk> {
    // On macOS the data volume is part of what users see as "/".
    let system = if os == Os::Mac { "/" } else { root };
    disks.retain(|d| d.total > 0 && is_user_disk(d, os));
    for d in &mut disks {
        d.system = d.mount == system;
    }
    disks.sort_by(|a, b| {
        (!a.system, a.mount.len(), &a.mount).cmp(&(!b.system, b.mount.len(), &b.mount))
    });
    if os == Os::Linux {
        // btrfs subvolumes and bind mounts repeat the same device.
        let mut seen = std::collections::HashSet::new();
        disks.retain(|d| seen.insert(d.name.clone()));
    }
    disks
}

fn is_user_disk(d: &Disk, os: Os) -> bool {
    match os {
        Os::Windows => true,
        Os::Mac => d.mount == "/" || d.mount.starts_with("/Volumes/"),
        Os::Linux => {
            let real = d.name.starts_with("/dev/") || d.fs == "zfs";
            real && d.fs != "squashfs" && !d.name.starts_with("/dev/loop") && !d.mount.starts_with("/boot")
        }
    }
}

#[cfg(test)]
impl Disk {
    pub fn test(mount: &str, system: bool) -> Self {
        Self { name: String::new(), mount: mount.into(), fs: String::new(), total: 1, free: 0, system }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(name: &str, mount: &str, fs: &str, total: u64) -> Disk {
        Disk { name: name.into(), mount: mount.into(), fs: fs.into(), total, free: total / 2, system: false }
    }

    fn mounts(disks: &[Disk]) -> Vec<&str> {
        disks.iter().map(|d| d.mount.as_str()).collect()
    }

    #[test]
    fn windows_lists_the_system_drive_first_and_skips_empty_drives() {
        let all = vec![
            disk("Data", "D:\\", "NTFS", 100),
            disk("", "E:\\", "", 0),
            disk("", "C:\\", "NTFS", 200),
        ];
        let got = pick_disks(all, Os::Windows, "C:\\");
        assert_eq!(mounts(&got), ["C:\\", "D:\\"]);
        assert!(got[0].system && !got[1].system);
    }

    #[test]
    fn macos_shows_one_entry_for_the_system_volume() {
        let all = vec![
            disk("Macintosh HD", "/", "apfs", 500),
            disk("Macintosh HD", "/System/Volumes/Data", "apfs", 500),
            disk("VM", "/System/Volumes/VM", "apfs", 500),
            disk("USB", "/Volumes/USB", "exfat", 64),
        ];
        let got = pick_disks(all, Os::Mac, "/System/Volumes/Data");
        assert_eq!(mounts(&got), ["/", "/Volumes/USB"]);
        assert!(got[0].system);
    }

    #[test]
    fn linux_skips_images_boot_and_the_same_disk_seen_again() {
        let all = vec![
            disk("/dev/loop3", "/snap/core22/1", "squashfs", 70),
            disk("/dev/nvme0n1p3", "/", "btrfs", 500),
            disk("/dev/nvme0n1p3", "/home", "btrfs", 500),
            disk("/dev/nvme0n1p1", "/boot/efi", "vfat", 1),
            disk("/dev/sda1", "/media/budi/USB", "ext4", 64),
            disk("tmpfs", "/run", "tmpfs", 8),
        ];
        let got = pick_disks(all, Os::Linux, "/");
        assert_eq!(mounts(&got), ["/", "/media/budi/USB"]);
    }

    #[test]
    fn samples_this_machine() {
        let mut m = Monitor::new().unwrap();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        let s = m.sample();
        assert!((0.0..=100.0).contains(&s.cpu), "cpu {}", s.cpu);
        assert!(s.memory_total > 0 && s.memory_used <= s.memory_total);
        assert!(s.uptime_seconds > 0);
        assert!(s.disks.iter().all(|d| d.total > 0 && d.free <= d.total));
    }
}
