//! Measuring and emptying one target folder (design 7.3).
//! - links, junctions and mount points are never followed and never removed;
//! - the target folder itself is never removed, only what is inside;
//! - a subfolder is removed only when this clean emptied it;
//! - files that are locked or not permitted are skipped and counted;
//! - on Windows a file is deleted through a handle whose real location was checked,
//!   so swapping a folder for a junction half-way leads nowhere (see `Deleter`).

use crate::platform::{self, Deleter, is_link_like};
use crate::scan::Progress;
use std::fs::{self, Metadata};
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameFilter {
    Any,
    PrefixSuffix(&'static str, &'static str),
}

impl NameFilter {
    fn matches(self, name: &str) -> bool {
        match self {
            Self::Any => true,
            Self::PrefixSuffix(p, s) => name.starts_with(p) && name.ends_with(s),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    /// Files modified more recently than this are kept.
    pub min_age: Duration,
    pub name: NameFilter,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Measure {
    pub bytes: u64,
    pub files: u64,
    /// The folder itself may not be listed, usually for lack of admin rights.
    pub unreadable: bool,
    /// This folder or one inside it may not be listed, so there can be more than `bytes`.
    pub partial: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CleanReport {
    pub freed_bytes: u64,
    pub deleted_files: u64,
    /// Locked, in use or not permitted.
    pub skipped_files: u64,
    /// Links, junctions and mount points left alone.
    pub skipped_links: u64,
}

impl CleanReport {
    pub fn add(&mut self, other: CleanReport) {
        self.freed_bytes += other.freed_bytes;
        self.deleted_files += other.deleted_files;
        self.skipped_files += other.skipped_files;
        self.skipped_links += other.skipped_links;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FsError {
    TargetIsLink,
    NotADirectory,
    NotAFile,
    Io(String),
}

impl From<io::Error> for FsError {
    fn from(e: io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

/// Device id, to notice mount points on Unix. Windows mount points are reparse points.
#[cfg(unix)]
fn device(meta: &Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.dev()
}

#[cfg(not(unix))]
fn device(_meta: &Metadata) -> u64 {
    0
}

struct Walk<'a> {
    rule: Rule,
    now: SystemTime,
    /// None while measuring.
    delete: Option<(Deleter, &'a Progress)>,
    dev: u64,
    measure: Measure,
    report: CleanReport,
}

impl Walk<'_> {
    fn eligible(&self, name: &str, meta: &Metadata) -> bool {
        if !self.rule.name.matches(name) {
            return false;
        }
        // A modified time in the future counts as brand new.
        let age = meta
            .modified()
            .ok()
            .and_then(|m| self.now.duration_since(m).ok())
            .unwrap_or(Duration::ZERO);
        age >= self.rule.min_age
    }

    /// Returns true when something inside `dir` was deleted.
    fn visit(&mut self, dir: &Path) -> bool {
        let Ok(entries) = fs::read_dir(dir) else {
            self.report.skipped_files += 1;
            self.measure.partial = true;
            return false;
        };
        let mut deleted_any = false;
        for entry in entries.flatten() {
            if self.delete.as_ref().is_some_and(|(_, progress)| progress.is_cancelled()) {
                return deleted_any;
            }
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                self.report.skipped_files += 1;
                continue;
            };
            if is_link_like(&meta) {
                self.report.skipped_links += 1;
                continue;
            }
            if meta.is_dir() {
                if device(&meta) != self.dev {
                    self.report.skipped_links += 1; // another filesystem mounted here
                    continue;
                }
                if self.visit(&path) {
                    deleted_any = true;
                    let empty = fs::read_dir(&path).map(|mut d| d.next().is_none()).unwrap_or(false);
                    if let (Some((deleter, _)), true) = (&self.delete, empty) {
                        let _ = deleter.remove_dir(&path);
                    }
                }
                continue;
            }
            let name = entry.file_name();
            if !self.eligible(&name.to_string_lossy(), &meta) {
                continue;
            }
            let Some((deleter, progress)) = &self.delete else {
                self.measure.bytes += meta.len();
                self.measure.files += 1;
                continue;
            };
            match deleter.remove_file(&path) {
                Ok(()) => {
                    progress.add(1, meta.len());
                    self.report.freed_bytes += meta.len();
                    self.report.deleted_files += 1;
                    deleted_any = true;
                }
                Err(_) => self.report.skipped_files += 1,
            }
        }
        deleted_any
    }
}

/// None = target does not exist.
fn open_dir(dir: &Path) -> Result<Option<Metadata>, FsError> {
    match fs::symlink_metadata(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
        Ok(meta) if is_link_like(&meta) => Err(FsError::TargetIsLink),
        Ok(meta) if !meta.is_dir() => Err(FsError::NotADirectory),
        Ok(meta) => Ok(Some(meta)),
    }
}

fn walk<'a>(dir: &Path, rule: &Rule, delete: Option<&'a Progress>) -> Result<Walk<'a>, FsError> {
    let found = open_dir(dir)?;
    let delete = match (delete, &found) {
        (Some(progress), Some(_)) => Some((Deleter::inside(dir)?, progress)),
        _ => None,
    };
    let mut w = Walk {
        rule: *rule,
        now: SystemTime::now(),
        delete,
        dev: 0,
        measure: Measure::default(),
        report: CleanReport::default(),
    };
    if let Some(meta) = found {
        w.dev = device(&meta);
        w.measure.unreadable = fs::read_dir(dir).is_err();
        w.visit(dir);
    }
    Ok(w)
}

pub fn measure(dir: &Path, rule: &Rule) -> Result<Measure, FsError> {
    walk(dir, rule, None).map(|w| w.measure)
}

pub fn clean(dir: &Path, rule: &Rule, progress: &Progress) -> Result<CleanReport, FsError> {
    walk(dir, rule, Some(progress)).map(|w| w.report)
}

fn open_file(file: &Path) -> Result<Option<Metadata>, FsError> {
    match fs::symlink_metadata(file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
        Ok(meta) if is_link_like(&meta) => Err(FsError::TargetIsLink),
        Ok(meta) if !meta.is_file() => Err(FsError::NotAFile),
        Ok(meta) => Ok(Some(meta)),
    }
}

/// For single-file targets such as MEMORY.DMP.
pub fn measure_file(file: &Path) -> Result<Measure, FsError> {
    Ok(open_file(file)?.map(|m| Measure { bytes: m.len(), files: 1, ..Default::default() }).unwrap_or_default())
}

pub fn clean_file(file: &Path, progress: &Progress) -> Result<CleanReport, FsError> {
    let Some(meta) = open_file(file)? else {
        return Ok(CleanReport::default());
    };
    let folder = file.parent().ok_or(FsError::NotAFile)?;
    let removed = platform::Deleter::inside(folder)?.remove_file(file);
    if removed.is_ok() {
        progress.add(1, meta.len());
    }
    Ok(match removed {
        Ok(()) => CleanReport { freed_bytes: meta.len(), deleted_files: 1, ..Default::default() },
        Err(_) => CleanReport { skipped_files: 1, ..Default::default() },
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    const DAY: Duration = Duration::from_secs(86_400);

    fn write(path: &Path, bytes: usize, age_days: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![b'x'; bytes]).unwrap();
        let when = SystemTime::now() - DAY * age_days as u32;
        File::options().write(true).open(path).unwrap().set_modified(when).unwrap();
    }

    fn clean(dir: &Path, rule: &Rule) -> Result<CleanReport, FsError> {
        super::clean(dir, rule, &Progress::default())
    }

    fn clean_file(file: &Path) -> Result<CleanReport, FsError> {
        super::clean_file(file, &Progress::default())
    }

    // The folder is swapped for a link after it was checked, before the delete.
    #[cfg(windows)]
    #[test]
    fn a_path_that_leads_outside_through_a_swapped_folder_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("precious");
        write(&outside.join("photo.jpg"), 100, 30);
        fs::create_dir_all(outside.join("empty")).unwrap();
        let t = dir.path().join("cache");
        write(&t.join("own.bin"), 10, 30);
        let deleter = Deleter::inside(&t).unwrap();
        make_dir_link(&outside, &t.join("sub"));
        assert!(deleter.remove_file(&t.join("sub/photo.jpg")).is_err());
        assert!(deleter.remove_dir(&t.join("sub/empty")).is_err());
        assert!(deleter.remove_dir(&t.join("sub")).is_err(), "nor the link itself");
        assert!(outside.join("photo.jpg").exists() && outside.join("empty").exists());
        assert!(deleter.remove_file(&t.join("own.bin")).is_ok());
    }

    #[test]
    fn read_only_files_are_cache_files_too() {
        let dir = tempfile::tempdir().unwrap();
        let t = dir.path().join("cache");
        write(&t.join("pack.idx"), 10, 5);
        let mut permissions = fs::metadata(t.join("pack.idx")).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(t.join("pack.idx"), permissions).unwrap();
        assert_eq!(clean(&t, &rule(0)).unwrap().deleted_files, 1);
    }

    fn rule(days: u64) -> Rule {
        Rule { min_age: DAY * days as u32, name: NameFilter::Any }
    }

    #[cfg(unix)]
    #[test]
    fn a_closed_folder_inside_makes_the_size_a_minimum() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("open.bin"), 100, 0);
        write(&dir.path().join("closed/hidden.bin"), 900, 0);
        let closed = dir.path().join("closed");
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(&closed).is_ok() {
            return; // root reads everything
        }
        let m = measure(dir.path(), &Rule { min_age: Duration::ZERO, name: NameFilter::Any }).unwrap();
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(m, Measure { bytes: 100, files: 1, unreadable: false, partial: true });
    }

    #[test]
    fn measure_counts_only_eligible_files() {
        let dir = tempfile::tempdir().unwrap();
        let t = dir.path().join("cache");
        write(&t.join("old.bin"), 1000, 5);
        write(&t.join("sub/old2.bin"), 500, 5);
        write(&t.join("new.bin"), 300, 0);
        let m = measure(&t, &rule(2)).unwrap();
        assert_eq!(m, Measure { bytes: 1500, files: 2, ..Default::default() });
        assert_eq!(measure(&t, &rule(0)).unwrap().bytes, 1800);
    }

    // T-03
    #[test]
    fn clean_keeps_new_files_and_the_target_itself() {
        let dir = tempfile::tempdir().unwrap();
        let t = dir.path().join("cache");
        write(&t.join("old.bin"), 1000, 5);
        write(&t.join("new.bin"), 300, 0);
        write(&t.join("emptied/old.bin"), 10, 5);
        write(&t.join("mixed/old.bin"), 10, 5);
        write(&t.join("mixed/new.bin"), 10, 0);
        fs::create_dir_all(t.join("already-empty")).unwrap();

        let r = clean(&t, &rule(2)).unwrap();

        assert!(t.is_dir(), "the target folder itself stays");
        assert!(!t.join("old.bin").exists());
        assert!(t.join("new.bin").exists());
        assert!(!t.join("emptied").exists(), "a folder emptied by the clean is removed");
        assert!(t.join("mixed/new.bin").exists());
        assert!(!t.join("mixed/old.bin").exists());
        assert!(t.join("already-empty").exists(), "folders we did not empty are left alone");
        assert_eq!(r.freed_bytes, 1020);
        assert_eq!(r.deleted_files, 3);
        assert_eq!(r.skipped_files, 0);
    }

    #[test]
    fn name_filter_limits_what_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let t = dir.path().join("Explorer");
        write(&t.join("thumbcache_256.db"), 100, 5);
        write(&t.join("iconcache_16.db"), 100, 5);
        let r = clean(&t, &Rule { min_age: Duration::ZERO, name: NameFilter::PrefixSuffix("thumbcache_", ".db") })
            .unwrap();
        assert_eq!(r.deleted_files, 1);
        assert!(t.join("iconcache_16.db").exists());
    }

    // T-02
    #[test]
    fn links_inside_a_target_are_neither_followed_nor_removed() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("precious");
        write(&outside.join("photo.jpg"), 100, 30);
        let t = dir.path().join("cache");
        write(&t.join("old.bin"), 10, 30);
        make_dir_link(&outside, &t.join("link-to-precious"));

        let r = clean(&t, &rule(0)).unwrap();

        assert!(outside.join("photo.jpg").exists(), "files behind a link are untouched");
        assert!(fs::symlink_metadata(t.join("link-to-precious")).is_ok(), "the link itself stays");
        assert_eq!(r.deleted_files, 1);
        assert_eq!(r.skipped_links, 1);
        assert_eq!(measure(&t, &rule(0)).unwrap().files, 0, "measure does not follow links either");
    }

    #[test]
    fn a_target_that_is_itself_a_link_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("precious");
        write(&outside.join("photo.jpg"), 100, 30);
        let t = dir.path().join("cache");
        make_dir_link(&outside, &t);
        assert_eq!(clean(&t, &rule(0)), Err(FsError::TargetIsLink));
        assert_eq!(measure(&t, &rule(0)), Err(FsError::TargetIsLink));
        assert!(outside.join("photo.jpg").exists());
    }

    #[test]
    fn missing_target_measures_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let t = dir.path().join("none");
        assert_eq!(measure(&t, &rule(0)).unwrap(), Measure::default());
        assert_eq!(clean(&t, &rule(0)).unwrap(), CleanReport::default());
    }

    // T-04
    #[cfg(windows)]
    #[test]
    fn locked_files_are_skipped_and_counted() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let t = dir.path().join("cache");
        write(&t.join("locked.bin"), 10, 5);
        write(&t.join("free.bin"), 10, 5);
        let _hold = File::options().read(true).share_mode(0).open(t.join("locked.bin")).unwrap();
        let r = clean(&t, &rule(0)).unwrap();
        assert_eq!((r.deleted_files, r.skipped_files), (1, 1));
        assert!(t.join("locked.bin").exists());
    }

    #[cfg(unix)]
    #[test]
    fn files_without_permission_are_skipped_and_counted() {
        use std::os::unix::fs::PermissionsExt;
        if unsafe { libc::geteuid() } == 0 {
            return; // root ignores permissions
        }
        let dir = tempfile::tempdir().unwrap();
        let t = dir.path().join("cache");
        write(&t.join("ro/stuck.bin"), 10, 5);
        write(&t.join("free.bin"), 10, 5);
        fs::set_permissions(t.join("ro"), fs::Permissions::from_mode(0o555)).unwrap();
        let r = clean(&t, &rule(0)).unwrap();
        fs::set_permissions(t.join("ro"), fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!((r.deleted_files, r.skipped_files), (1, 1));
        assert!(t.join("ro/stuck.bin").exists());
    }

    #[test]
    fn single_file_target() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("win").join("MEMORY.DMP");
        write(&f, 700, 0);
        assert_eq!(measure_file(&f).unwrap(), Measure { bytes: 700, files: 1, ..Default::default() });
        let r = clean_file(&f).unwrap();
        assert_eq!((r.freed_bytes, r.deleted_files), (700, 1));
        assert!(!f.exists());
        assert_eq!(clean_file(&f).unwrap(), CleanReport::default());
    }

    #[cfg(windows)]
    pub fn make_dir_link(target: &Path, link: &Path) {
        fs::create_dir_all(link.parent().unwrap()).unwrap();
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
    pub fn make_dir_link(target: &Path, link: &Path) {
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(target, link).unwrap();
    }
}
