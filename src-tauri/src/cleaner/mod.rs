//! Safe cleaner (design 6.4 and 7.3): a fixed list of cache targets per OS,
//! a guard that refuses anything near system or user files, and file
//! operations that never follow links and never remove the target itself.

pub mod fsops;
pub mod guard;
pub mod program;
pub mod run;
pub mod targets;

use crate::paths::Os;
use fsops::{CleanReport, FsError, Measure, Rule};
use guard::{Guard, Refusal};
use crate::scan::Progress;
use std::path::PathBuf;
use std::time::Duration;
use targets::{Action, Target};

const DAY: Duration = Duration::from_secs(86_400);

#[derive(Debug, Default)]
pub struct TargetMeasure {
    pub measure: Measure,
    pub refused: Vec<(PathBuf, Refusal)>,
    pub errors: Vec<(PathBuf, FsError)>,
}

#[derive(Debug, Default)]
pub struct TargetClean {
    pub report: CleanReport,
    pub refused: Vec<(PathBuf, Refusal)>,
    pub errors: Vec<(PathBuf, FsError)>,
}

/// Resolve a target's paths and split them into allowed and refused.
fn allowed_paths(
    guard: &Guard,
    os: Os,
    target: &Target,
    env: &dyn Fn(&str) -> Option<String>,
) -> (Vec<PathBuf>, Vec<(PathBuf, Refusal)>) {
    let mut ok = vec![];
    let mut refused = vec![];
    for loc in target.locations() {
        for path in loc.resolve(os, env) {
            // Also where the path really leads, should a folder on the way be a link.
            let real = std::fs::canonicalize(&path).map(|p| guard::plain(&p.to_string_lossy()));
            let check = guard.check(&path.to_string_lossy()).and_then(|()| match &real {
                Ok(real) => guard.check(real),
                Err(_) => Ok(()),
            });
            match check {
                Ok(()) => ok.push(path),
                Err(why) => refused.push((path, why)),
            }
        }
    }
    (ok, refused)
}

/// Size of what cleaning this target would free. For a command, of the folders it empties.
pub fn measure_target(
    guard: &Guard,
    os: Os,
    target: &Target,
    env: &dyn Fn(&str) -> Option<String>,
) -> TargetMeasure {
    let (paths, refused) = allowed_paths(guard, os, target, env);
    let mut out = TargetMeasure { refused, ..Default::default() };
    for path in paths {
        let result = match target.action {
            Action::Contents { min_age_days, name } => {
                fsops::measure(&path, &Rule { min_age: DAY * min_age_days, name })
            }
            Action::File => fsops::measure_file(&path),
            Action::Command { .. } | Action::RecycleBin => {
                fsops::measure(&path, &Rule { min_age: Duration::ZERO, name: fsops::NameFilter::Any })
            }
        };
        match result {
            Ok(m) => {
                out.measure.bytes += m.bytes;
                out.measure.files += m.files;
                out.measure.unreadable |= m.unreadable;
                out.measure.partial |= m.partial;
            }
            Err(e) => out.errors.push((path, e)),
        }
    }
    out
}

/// Clean one folder or file target. Commands are run by `run`.
pub fn clean_target(
    guard: &Guard,
    os: Os,
    target: &Target,
    env: &dyn Fn(&str) -> Option<String>,
    progress: &Progress,
) -> TargetClean {
    let (paths, refused) = allowed_paths(guard, os, target, env);
    let mut out = TargetClean { refused, ..Default::default() };
    for path in paths {
        let result = match target.action {
            Action::Contents { min_age_days, name } => {
                fsops::clean(&path, &Rule { min_age: DAY * min_age_days, name }, progress)
            }
            Action::File => fsops::clean_file(&path, progress),
            Action::Command { .. } | Action::RecycleBin => continue,
        };
        match result {
            Ok(r) => out.report.add(r),
            Err(e) => out.errors.push((path, e)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::Os;
    use std::fs;
    use targets::{Action, Base, Group, Location, Target};

    // The path looks harmless, but a link on the way leads into Documents.
    #[test]
    fn a_link_on_the_way_into_user_files_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().to_string_lossy().into_owned();
        fs::create_dir_all(dir.path().join("Documents/cache")).unwrap();
        fs::write(dir.path().join("Documents/cache/thesis.docx"), [2u8; 64]).unwrap();
        fsops::tests::make_dir_link(&dir.path().join("Documents"), &dir.path().join("app"));
        let env = |k: &str| matches!(k, "USERPROFILE" | "HOME").then(|| home.clone());
        let guard = guard::Guard::build(Os::current(), &env, vec![]).unwrap();
        const LINKED: &[Location] = &[Location { base: Base::Home, rel: &["app", "cache"] }];
        let t = Target::test_target("linked", Group::App, LINKED, sample().action);
        let c = clean_target(&guard, Os::current(), &t, &env, &Progress::default());
        assert_eq!((c.report.deleted_files, c.refused.len()), (0, 1));
        assert!(dir.path().join("Documents/cache/thesis.docx").exists());
    }

    // The home folder itself has a second spelling: a link, or an 8.3 short name on Windows.
    #[test]
    fn user_files_stay_protected_when_the_home_folder_is_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let (real, alias) = (dir.path().join("real"), dir.path().join("alias"));
        fs::create_dir_all(real.join("Documents/cache")).unwrap();
        fs::write(real.join("Documents/cache/thesis.docx"), [2u8; 64]).unwrap();
        fsops::tests::make_dir_link(&real, &alias);
        fsops::tests::make_dir_link(&real.join("Documents"), &real.join("app"));
        let home = alias.to_string_lossy().into_owned();
        let env = |k: &str| matches!(k, "USERPROFILE" | "HOME").then(|| home.clone());
        let guard = guard::Guard::build(Os::current(), &env, vec![]).unwrap();
        const LINKED: &[Location] = &[Location { base: Base::Home, rel: &["app", "cache"] }];
        let t = Target::test_target("linked", Group::App, LINKED, sample().action);
        let c = clean_target(&guard, Os::current(), &t, &env, &Progress::default());
        assert_eq!((c.report.deleted_files, c.refused.len()), (0, 1));
        assert!(real.join("Documents/cache/thesis.docx").exists());
    }

    const LOCS: &[Location] = &[
        Location { base: Base::Home, rel: &["app-cache"] },
        Location { base: Base::Home, rel: &["Documents"] },
    ];

    fn sample() -> Target {
        Target::test_target("sample", Group::App, LOCS, Action::Contents { min_age_days: 0, name: fsops::NameFilter::Any })
    }

    #[test]
    fn guard_runs_on_every_resolved_path_before_anything_is_touched() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().to_string_lossy().into_owned();
        fs::create_dir_all(dir.path().join("app-cache")).unwrap();
        fs::write(dir.path().join("app-cache/a.bin"), [1u8; 64]).unwrap();
        fs::create_dir_all(dir.path().join("Documents")).unwrap();
        fs::write(dir.path().join("Documents/thesis.docx"), [2u8; 64]).unwrap();

        let key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
        let env = |k: &str| (k == key).then(|| home.clone());
        let guard = guard::Guard::build(Os::current(), &env, vec![]).unwrap();
        let t = sample();

        let m = measure_target(&guard, Os::current(), &t, &env);
        assert_eq!(m.measure.bytes, 64, "only the allowed folder is measured");
        assert_eq!(m.refused.len(), 1);

        let c = clean_target(&guard, Os::current(), &t, &env, &Progress::default());
        assert_eq!(c.report.deleted_files, 1);
        assert_eq!(c.refused.len(), 1);
        assert!(dir.path().join("Documents/thesis.docx").exists(), "user files are never touched");
        assert!(!dir.path().join("app-cache/a.bin").exists());
    }
}
