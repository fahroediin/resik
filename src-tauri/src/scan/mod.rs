//! Disk analysis (design 6.3): a parallel, read-only walk that reports folder
//! sizes, very large files and node_modules per project. Nothing here deletes.
//!
//! Sizes are what files occupy on disk. Two limits are known: on Windows a file
//! with several hard links (mostly WinSxS) counts once per link, and folder
//! entries themselves are not counted.

pub mod mounts;

use crate::paths::Os;
use crate::platform::{self, DiskSpace};
use crate::storage;
use mounts::MountRules;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// Deeper folders are counted as unreadable instead of risking the stack.
const MAX_DEPTH: usize = 1000;
/// Deeper folders are counted but not listed: serde_json stops reading at 128
/// levels, and every folder takes two.
const LISTED_DEPTH: usize = 40;
const STACK_BYTES: usize = 64 * 1024 * 1024;
const SUMMARY_FOLDERS: usize = 10;

#[derive(Debug, Clone)]
pub struct Options {
    /// Smaller folders are added to their parent instead of being listed.
    pub min_node_bytes: u64,
    pub big_file_bytes: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self { min_node_bytes: 10 * 1024 * 1024, big_file_bytes: 1024 * 1024 * 1024 }
    }
}

/// Shared with the caller while a scan runs on another thread.
#[derive(Debug, Default)]
pub struct Progress {
    folders: AtomicU64,
    bytes: AtomicU64,
    cancelled: AtomicBool,
}

impl Progress {
    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Relaxed)
    }

    pub fn add(&self, items: u64, bytes: u64) {
        self.folders.fetch_add(items, Relaxed);
        self.bytes.fetch_add(bytes, Relaxed);
    }

    /// Numbers that another process counted.
    pub fn set(&self, folders: u64, bytes: u64) {
        self.folders.store(folders, Relaxed);
        self.bytes.store(bytes, Relaxed);
    }

    /// Folders visited and bytes counted so far.
    pub fn snapshot(&self) -> (u64, u64) {
        (self.folders.load(Relaxed), self.bytes.load(Relaxed))
    }
}

#[derive(Debug)]
pub enum ScanError {
    Root(io::Error),
    Cancelled,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Node {
    pub name: String,
    pub bytes: u64,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Hibernation,
    PageFile,
    DockerDisk,
    VirtualDisk,
    IosFirmware,
    DiskImage,
    MemoryDump,
    SnapPackage,
    Other,
}

impl FileKind {
    pub fn from_name(name: &str) -> Self {
        let name = name.to_lowercase();
        match name.as_str() {
            "hiberfil.sys" => return Self::Hibernation,
            "pagefile.sys" | "swapfile.sys" | "swapfile" | "swap.img" => return Self::PageFile,
            "docker_data.vhdx" | "docker.raw" => return Self::DockerDisk,
            _ => {}
        }
        match name.rsplit_once('.').map_or("", |(_, ext)| ext) {
            "vhdx" | "vhd" | "vmdk" | "vdi" | "qcow2" => Self::VirtualDisk,
            "ipsw" => Self::IosFirmware,
            "iso" | "dmg" => Self::DiskImage,
            "dmp" => Self::MemoryDump,
            "snap" => Self::SnapPackage,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BigFile {
    pub path: String,
    pub bytes: u64,
    pub kind: FileKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectModules {
    /// The folder that holds node_modules.
    pub path: String,
    pub bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scan {
    pub tree: Node,
    pub files: u64,
    pub folders: u64,
    /// Folders that could not be read, usually for lack of permission.
    pub unreadable: u64,
    pub big_files: Vec<BigFile>,
    pub node_modules: Vec<ProjectModules>,
}

/// What one folder adds to its parent.
struct Part {
    node: Node,
    files: u64,
    folders: u64,
    unreadable: u64,
    big_files: Vec<BigFile>,
    node_modules: Vec<ProjectModules>,
}

struct Walk<'a> {
    options: &'a Options,
    progress: &'a Progress,
    mounts: MountRules,
    root_device: u64,
    /// Files with more than one hard link that were already counted.
    seen: Mutex<HashSet<(u64, u64)>>,
}

pub fn scan(root: &Path, options: &Options, progress: &Progress) -> Result<Scan, ScanError> {
    let meta = fs::metadata(root).map_err(ScanError::Root)?;
    let entries = fs::read_dir(root).map_err(ScanError::Root)?;
    let walk = Walk {
        options,
        progress,
        mounts: MountRules::load(root),
        root_device: device(&meta),
        seen: Mutex::default(),
    };
    // Walking mostly waits for the file system, so twice the cores is faster than one each.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get() * 2).clamp(4, 16);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(STACK_BYTES)
        .build()
        .map_err(|e| ScanError::Root(io::Error::other(e)))?;

    let name = display_path(Os::current(), &root.to_string_lossy());
    let mut part = pool.install(|| walk.folder(root, name, Ok(entries), 0, false));
    if progress.cancelled.load(Relaxed) {
        return Err(ScanError::Cancelled);
    }
    part.big_files.sort_by_key(|f| std::cmp::Reverse(f.bytes));
    part.node_modules.sort_by_key(|p| std::cmp::Reverse(p.bytes));
    Ok(Scan {
        tree: part.node,
        files: part.files,
        folders: part.folders,
        unreadable: part.unreadable,
        big_files: part.big_files,
        node_modules: part.node_modules,
    })
}

impl Walk<'_> {
    fn folder(
        &self,
        path: &Path,
        name: String,
        entries: io::Result<fs::ReadDir>,
        depth: usize,
        in_modules: bool,
    ) -> Part {
        let is_modules = name == "node_modules";
        let mut part = Part {
            node: Node { name, bytes: 0, children: vec![] },
            files: 0,
            folders: 1,
            unreadable: 0,
            big_files: vec![],
            node_modules: vec![],
        };
        self.progress.folders.fetch_add(1, Relaxed);
        if self.progress.cancelled.load(Relaxed) {
            return part;
        }
        let mut subfolders = vec![];
        match entries {
            Ok(entries) if depth < MAX_DEPTH => {
                for entry in entries {
                    let Ok(entry) = entry else {
                        part.unreadable = 1;
                        break;
                    };
                    self.entry(&entry, &mut part, &mut subfolders);
                }
            }
            _ => part.unreadable = 1,
        }
        self.progress.bytes.fetch_add(part.node.bytes, Relaxed);

        let parts: Vec<Part> = subfolders
            .into_par_iter()
            .map(|(path, name)| {
                let entries = fs::read_dir(&path);
                self.folder(&path, name, entries, depth + 1, in_modules || is_modules)
            })
            .collect();
        for sub in parts {
            part.node.bytes += sub.node.bytes;
            part.files += sub.files;
            part.folders += sub.folders;
            part.unreadable += sub.unreadable;
            part.big_files.extend(sub.big_files);
            part.node_modules.extend(sub.node_modules);
            if sub.node.bytes >= self.options.min_node_bytes && depth < LISTED_DEPTH {
                part.node.children.push(sub.node);
            }
        }
        part.node.children.sort_by_key(|n| std::cmp::Reverse(n.bytes));

        if is_modules && !in_modules {
            let project = path.parent().unwrap_or(path);
            part.node_modules.push(ProjectModules { path: shown(project), bytes: part.node.bytes });
        }
        part
    }

    fn entry(&self, entry: &fs::DirEntry, part: &mut Part, subfolders: &mut Vec<(PathBuf, String)>) {
        // Not followed: this is the entry itself, also when it is a link.
        let Ok(meta) = entry.metadata() else { return };
        // On Windows is_symlink also covers junctions and volume mount points, but
        // not cloud placeholders, so OneDrive folders are still entered.
        if meta.file_type().is_symlink() {
            return;
        }
        if meta.is_dir() {
            let path = entry.path();
            if self.mounts.may_enter(&path, device(&meta) == self.root_device) {
                subfolders.push((path, entry.file_name().to_string_lossy().into_owned()));
            }
            return;
        }
        if !meta.is_file() || !self.first_link(&meta) {
            return;
        }
        let bytes = platform::size_on_disk(&entry.path(), &meta);
        part.files += 1;
        part.node.bytes += bytes;
        if bytes >= self.options.big_file_bytes {
            part.big_files.push(BigFile {
                path: shown(&entry.path()),
                bytes,
                kind: FileKind::from_name(&entry.file_name().to_string_lossy()),
            });
        }
    }

    #[cfg(unix)]
    fn first_link(&self, meta: &Metadata) -> bool {
        use std::os::unix::fs::MetadataExt;
        meta.nlink() < 2 || self.seen.lock().unwrap().insert((meta.dev(), meta.ino()))
    }

    #[cfg(not(unix))]
    fn first_link(&self, _meta: &Metadata) -> bool {
        true
    }
}

#[cfg(unix)]
fn device(meta: &Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::dev(meta)
}

/// Other volumes are only reachable through links here, which are never followed.
#[cfg(not(unix))]
fn device(_meta: &Metadata) -> u64 {
    0
}

fn shown(path: &Path) -> String {
    display_path(Os::current(), &path.to_string_lossy())
}

/// The system drive, or on macOS the data volume so firmlinks are not counted twice.
pub fn default_root(os: Os, env: &dyn Fn(&str) -> Option<String>) -> String {
    match os {
        Os::Windows => format!("{}\\", env("SystemDrive").unwrap_or_else(|| "C:".into())),
        Os::Mac => MAC_DATA.into(),
        Os::Linux => "/".into(),
    }
}

const MAC_DATA: &str = "/System/Volumes/Data";

/// The path as users know it: `/Users/...` rather than `/System/Volumes/Data/Users/...`.
pub fn display_path(os: Os, path: &str) -> String {
    match path.strip_prefix(MAC_DATA) {
        Some("") if os == Os::Mac => "/".into(),
        Some(rest) if os == Os::Mac && rest.starts_with('/') => rest.into(),
        _ => path.into(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderSize {
    pub name: String,
    pub bytes: u64,
}

/// The last result, kept in `last-scan.json` for the overview page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub finished_at: String,
    pub root: String,
    pub counted: u64,
    pub disk: Option<DiskSpace>,
    /// Used space the scan did not see. Only meaningful when a whole disk was scanned.
    pub uncounted: Option<u64>,
    pub files: u64,
    pub folders: u64,
    pub unreadable: u64,
    pub top_folders: Vec<FolderSize>,
    pub big_files: Vec<BigFile>,
    pub node_modules_bytes: u64,
}

impl Summary {
    pub fn new(scan: &Scan, disk: Option<DiskSpace>, finished_at: String) -> Self {
        let counted = scan.tree.bytes;
        Self {
            finished_at,
            root: scan.tree.name.clone(),
            counted,
            disk,
            uncounted: disk.map(|d| d.total.saturating_sub(d.free).saturating_sub(counted)),
            files: scan.files,
            folders: scan.folders,
            unreadable: scan.unreadable,
            top_folders: scan
                .tree
                .children
                .iter()
                .take(SUMMARY_FOLDERS)
                .map(|n| FolderSize { name: n.name.clone(), bytes: n.bytes })
                .collect(),
            big_files: scan.big_files.clone(),
            node_modules_bytes: scan.node_modules.iter().map(|p| p.bytes).sum(),
        }
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        storage::write_json(file, self)
    }

    /// Missing or damaged files simply mean "no earlier result".
    pub fn load(file: &Path) -> Option<Self> {
        storage::read_json(file)
    }

    /// What changes once `path` went to the Recycle Bin or Trash: its bytes, and the large
    /// files and node_modules inside it, leave the result.
    pub fn forget(&mut self, os: Os, path: &str, bytes: u64, node_modules_bytes: u64) {
        let fold = |s: &str| if os == Os::Windows { s.to_lowercase() } else { s.to_string() };
        let sep = os.separator();
        let gone = fold(path.trim_end_matches(sep));
        let inside = |other: &str| {
            let other = fold(other);
            other == gone || other.strip_prefix(&gone).is_some_and(|rest| rest.starts_with(sep))
        };
        let root = self.root.trim_end_matches(sep).to_string();
        self.counted = self.counted.saturating_sub(bytes);
        self.node_modules_bytes = self.node_modules_bytes.saturating_sub(node_modules_bytes);
        self.big_files.retain(|f| !inside(&f.path));
        self.top_folders.retain(|f| !inside(&format!("{root}{sep}{}", f.name)));
        for folder in &mut self.top_folders {
            let place = fold(&format!("{root}{sep}{}", folder.name));
            if gone.strip_prefix(&place).is_some_and(|rest| rest.starts_with(sep)) {
                folder.bytes = folder.bytes.saturating_sub(bytes);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    const KB: usize = 1024;

    fn write(path: &Path, bytes: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![7u8; bytes]).unwrap();
        fs::File::options().write(true).open(path).unwrap().sync_all().unwrap();
    }

    fn options() -> Options {
        Options { min_node_bytes: 0, big_file_bytes: 1024 * 1024 * 1024 }
    }

    fn run(root: &Path, o: &Options) -> Scan {
        scan(root, o, &Progress::default()).unwrap()
    }

    fn child<'a>(n: &'a Node, name: &str) -> &'a Node {
        n.children.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("no child {name}"))
    }

    // T-06: the total equals a direct sum of the test tree (under 1% apart).
    #[test]
    fn total_matches_the_files_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let mut expected = 0u64;
        for a in 0..6 {
            for b in 0..5 {
                let size = (a * 5 + b + 1) * 16 * KB;
                write(&dir.path().join(format!("a{a}/b{b}/c/file.bin")), size);
                expected += size as u64;
            }
        }
        let s = run(dir.path(), &options());
        let diff = s.tree.bytes.abs_diff(expected);
        assert!(diff * 100 < expected, "got {}, expected {expected}", s.tree.bytes);
        assert_eq!(s.files, 30);
        assert_eq!(s.folders, 1 + 6 + 30 + 30);
        assert_eq!(s.unreadable, 0);
    }

    #[test]
    fn children_are_sorted_and_add_up() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("small/x"), 64 * KB);
        write(&dir.path().join("large/x"), 512 * KB);
        write(&dir.path().join("loose.bin"), 64 * KB);
        let s = run(dir.path(), &options());
        let names: Vec<_> = s.tree.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["large", "small"]);
        let inside: u64 = s.tree.children.iter().map(|c| c.bytes).sum();
        assert!(s.tree.bytes > inside, "loose files belong to the parent");
    }

    #[test]
    fn small_folders_are_folded_into_their_parent() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("small/x"), 64 * KB);
        write(&dir.path().join("large/x"), 512 * KB);
        let s = run(dir.path(), &Options { min_node_bytes: 256 * KB as u64, ..options() });
        assert_eq!(s.tree.children.len(), 1);
        assert!(s.tree.bytes >= 576 * KB as u64, "folded folders still count");
    }

    #[test]
    fn links_are_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        write(&dir.path().join("outside/huge.bin"), 1024 * KB);
        write(&root.join("own.bin"), 64 * KB);
        make_dir_link(&dir.path().join("outside"), &root.join("link"));
        let s = run(&root, &options());
        assert_eq!(s.files, 1);
        assert!(s.tree.bytes < 512 * KB as u64);
    }

    #[cfg(unix)]
    #[test]
    fn hard_links_count_once_and_sparse_files_count_what_they_use() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("a.bin"), 1024 * KB);
        fs::hard_link(dir.path().join("a.bin"), dir.path().join("b.bin")).unwrap();
        fs::File::create(dir.path().join("sparse.img")).unwrap().set_len(1 << 30).unwrap();
        let s = run(dir.path(), &options());
        assert!(s.tree.bytes < 1600 * KB as u64, "got {}", s.tree.bytes);
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_folders_are_counted_not_fatal() {
        use std::os::unix::fs::PermissionsExt;
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("ok/x"), 64 * KB);
        let locked = dir.path().join("locked");
        fs::create_dir(&locked).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let s = run(dir.path(), &options());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(s.unreadable, 1);
        assert_eq!(s.files, 1);
    }

    #[test]
    fn missing_root_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let r = scan(&dir.path().join("none"), &options(), &Progress::default());
        assert!(matches!(r, Err(ScanError::Root(_))));
    }

    #[test]
    fn cancel_stops_the_scan() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("a/x"), 64 * KB);
        let p = Progress::default();
        p.cancel();
        assert!(matches!(scan(dir.path(), &options(), &p), Err(ScanError::Cancelled)));
    }

    #[test]
    fn progress_ends_at_the_totals() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("a/x"), 64 * KB);
        write(&dir.path().join("b/y"), 64 * KB);
        let p = Progress::default();
        let s = scan(dir.path(), &options(), &p).unwrap();
        assert_eq!(p.snapshot(), (s.folders, s.tree.bytes));
    }

    #[test]
    fn node_modules_are_totalled_per_project_without_nested_ones() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("web/app/node_modules/react/index.js"), 64 * KB);
        write(&dir.path().join("web/app/node_modules/react/node_modules/dep/i.js"), 64 * KB);
        write(&dir.path().join("web/site/node_modules/vue/index.js"), 64 * KB);
        let s = run(dir.path(), &options());
        assert_eq!(s.node_modules.len(), 2);
        assert!(s.node_modules[0].path.ends_with("app"), "largest project first");
        assert!(s.node_modules[0].bytes >= 128 * KB as u64);
        assert_eq!(child(child(&s.tree, "web"), "app").children[0].name, "node_modules");
    }

    #[test]
    fn big_files_are_listed_with_a_label() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("phone/iPhone_26.ipsw"), 512 * KB);
        write(&dir.path().join("disk.vhdx"), 1024 * KB);
        write(&dir.path().join("note.txt"), 16 * KB);
        let s = run(dir.path(), &Options { big_file_bytes: 256 * KB as u64, ..options() });
        let got: Vec<_> = s.big_files.iter().map(|f| f.kind).collect();
        assert_eq!(got, [FileKind::VirtualDisk, FileKind::IosFirmware]);
    }

    #[test]
    fn labels() {
        for (name, kind) in [
            ("hiberfil.sys", FileKind::Hibernation),
            ("PAGEFILE.SYS", FileKind::PageFile),
            ("swapfile.sys", FileKind::PageFile),
            ("swapfile", FileKind::PageFile),
            ("swap.img", FileKind::PageFile),
            ("docker_data.vhdx", FileKind::DockerDisk),
            ("Docker.raw", FileKind::DockerDisk),
            ("ext4.vhdx", FileKind::VirtualDisk),
            ("win.iso", FileKind::DiskImage),
            ("App.dmg", FileKind::DiskImage),
            ("MEMORY.DMP", FileKind::MemoryDump),
            ("core22_1.snap", FileKind::SnapPackage),
            ("film.mkv", FileKind::Other),
        ] {
            assert_eq!(FileKind::from_name(name), kind, "{name}");
        }
    }

    #[test]
    fn default_root_and_display_path_per_os() {
        let env = |k: &str| (k == "SystemDrive").then(|| "D:".to_string());
        assert_eq!(default_root(Os::Windows, &env), "D:\\");
        assert_eq!(default_root(Os::Windows, &|_| None), "C:\\");
        assert_eq!(default_root(Os::Mac, &env), "/System/Volumes/Data");
        assert_eq!(default_root(Os::Linux, &env), "/");
        assert_eq!(display_path(Os::Mac, "/System/Volumes/Data/Users/budi"), "/Users/budi");
        assert_eq!(display_path(Os::Mac, "/System/Volumes/Data"), "/");
        assert_eq!(display_path(Os::Mac, "/System/Volumes/Database"), "/System/Volumes/Database");
        assert_eq!(display_path(Os::Linux, "/home/budi"), "/home/budi");
    }

    #[test]
    fn summary_is_saved_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("tree/a/x"), 64 * KB);
        let s = run(&dir.path().join("tree"), &options());
        let space = platform::disk_space(dir.path()).unwrap();
        assert!(space.total > 0 && space.free <= space.total);
        let summary = Summary::new(&s, Some(space), "2026-12-19T10:00:00+07:00".into());
        assert_eq!(summary.counted, s.tree.bytes);
        assert_eq!(summary.uncounted, Some((space.total - space.free).saturating_sub(s.tree.bytes)));
        let file = dir.path().join("data/last-scan.json");
        summary.save(&file).unwrap();
        assert_eq!(Summary::load(&file), Some(summary));
        fs::write(&file, "broken").unwrap();
        assert_eq!(Summary::load(&file), None);
    }

    #[test]
    fn a_moved_folder_leaves_the_saved_summary() {
        let gb = 1024 * 1024 * 1024;
        let big = |path: &str, bytes| BigFile { path: path.into(), bytes, kind: FileKind::Other };
        let mut summary = Summary {
            finished_at: "2026-12-21T10:00:00+07:00".into(),
            root: r"C:\".into(),
            counted: 100 * gb,
            disk: None,
            uncounted: None,
            files: 10,
            folders: 5,
            unreadable: 0,
            top_folders: vec![
                FolderSize { name: "Users".into(), bytes: 60 * gb },
                FolderSize { name: "Games".into(), bytes: 30 * gb },
            ],
            big_files: vec![
                big(r"C:\Users\budi\Downloads\old.iso", 4 * gb),
                big(r"C:\Users\budi\Videos\a.mp4", 2 * gb),
                big(r"C:\Games\x.pak", 3 * gb),
            ],
            node_modules_bytes: 5 * gb,
        };
        // Case does not matter on Windows.
        summary.forget(Os::Windows, r"c:\users\budi\downloads", 10 * gb, gb);
        assert_eq!(summary.counted, 90 * gb);
        assert_eq!(summary.top_folders[0].bytes, 50 * gb);
        assert_eq!(summary.top_folders[1].bytes, 30 * gb);
        assert_eq!(summary.big_files.len(), 2, "the file inside is gone from the list");
        assert_eq!(summary.node_modules_bytes, 4 * gb);

        summary.forget(Os::Windows, r"C:\Games", 30 * gb, 0);
        assert_eq!(summary.top_folders.len(), 1, "a moved top folder leaves the list");
        assert_eq!(summary.big_files.len(), 1);
        assert_eq!(summary.counted, 60 * gb);

        let mut linux = Summary { root: "/home/budi".into(), top_folders: vec![FolderSize { name: "Unduhan".into(), bytes: 8 * gb }], big_files: vec![big("/home/budi/Unduhan2/x", gb)], ..summary };
        linux.forget(Os::Linux, "/home/budi/Unduhan", 8 * gb, 0);
        assert!(linux.top_folders.is_empty());
        assert_eq!(linux.big_files.len(), 1, "a folder with a longer name is another folder");
    }

    #[cfg(windows)]
    fn make_dir_link(target: &Path, link: &Path) {
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(ok);
    }

    #[cfg(unix)]
    fn make_dir_link(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).unwrap();
    }
}
