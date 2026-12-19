//! What the cleaner page works with: the list of targets on this computer and
//! a run over the chosen ones. The elevated side uses the same code.

use super::fsops::{CleanReport, Measure};
use super::guard::Guard;
use super::targets::{self, Action, Group, Target};
use super::{clean_target, measure_target, program};
use crate::paths::Os;
use crate::platform;
use crate::processes::plain_name;
use crate::scan::Progress;
use crate::tools;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

const COMMAND_LIMIT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Ready,
    Empty,
    /// Its app is open and has to be closed first.
    Running,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: &'static str,
    pub group: Group,
    /// None when only an admin or the tool itself can tell.
    pub bytes: Option<u64>,
    /// Only an admin can see all of it, so it is at least `bytes`.
    pub at_least: bool,
    pub admin: bool,
    pub select_all: bool,
    pub state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Cleaned,
    Running,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub id: String,
    pub status: Status,
    /// None when the tool does not say.
    pub freed: Option<u64>,
    pub deleted: u64,
    /// Files in use or without permission.
    pub skipped: u64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub detail: Option<String>,
}

impl Outcome {
    pub fn unchanged(id: &str, status: Status, detail: Option<String>) -> Self {
        Self { id: id.into(), status, freed: Some(0), deleted: 0, skipped: 0, detail }
    }
}

/// The size to show, and whether it is only a minimum. What an ordinary user cannot read
/// counts for admin targets alone: the others are cleaned without admin rights.
fn known_size(admin: bool, m: &Measure) -> (Option<u64>, bool) {
    let more = admin && m.partial;
    if m.bytes == 0 && (m.unreadable || more) { (None, false) } else { (Some(m.bytes), more) }
}

/// What "select all" covers, and whether that is only a minimum.
pub fn total(items: &[Item]) -> (u64, bool) {
    let all = || items.iter().filter(|i| i.select_all);
    (all().filter_map(|i| i.bytes).sum(), all().any(|i| i.at_least || i.bytes.is_none()))
}

type Env = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

pub struct Cleaner {
    os: Os,
    guard: Guard,
    env: Env,
    targets: &'static [Target],
    running: fn() -> HashSet<String>,
}

fn running_apps() -> HashSet<String> {
    platform::processes().into_iter().flat_map(|p| [plain_name(&p.name), plain_name(&p.app)]).collect()
}

impl Cleaner {
    pub fn for_this_computer() -> Result<Self, String> {
        Ok(Self {
            os: Os::current(),
            guard: Guard::for_current_user().map_err(|e| format!("{} is not set", e.0))?,
            env: Box::new(platform::env),
            targets: targets::targets(Os::current()),
            running: running_apps,
        })
    }

    fn is_running(target: &Target, apps: &HashSet<String>) -> bool {
        target.close_first.iter().any(|name| apps.contains(&plain_name(name)))
    }

    /// Targets that exist here, measured in parallel. Read-only.
    pub fn list(&self) -> Vec<Item> {
        let apps = (self.running)();
        self.targets.par_iter().filter_map(|t| self.item(t, &apps)).collect()
    }

    fn item(&self, t: &Target, apps: &HashSet<String>) -> Option<Item> {
        let (bytes, at_least) = match t.action {
            Action::Command { program, .. } => {
                program::find(self.os, program, t.admin, &self.env)?;
                self.size(t)
            }
            Action::RecycleBin => (platform::recycle_bin().map(|m| m.bytes), false),
            Action::Contents { .. } | Action::File => {
                if !self.exists(t) {
                    return None;
                }
                self.size(t)
            }
        };
        let state = if bytes == Some(0) {
            State::Empty
        } else if Self::is_running(t, apps) {
            State::Running
        } else {
            State::Ready
        };
        Some(Item { id: t.id, group: t.group, bytes, at_least, admin: t.admin, select_all: t.select_all, state })
    }

    fn exists(&self, t: &Target) -> bool {
        !super::allowed_paths(&self.guard, self.os, t, &self.env).0.is_empty()
    }

    fn size(&self, t: &Target) -> (Option<u64>, bool) {
        if t.locations().is_empty() {
            return (None, false);
        }
        known_size(t.admin, &measure_target(&self.guard, self.os, t, &self.env).measure)
    }

    fn measured(&self, t: &Target) -> Option<u64> {
        self.size(t).0
    }

    /// Split ids into those for this process and those that need admin rights.
    pub fn split(&self, ids: &[String]) -> Result<(Vec<String>, Vec<String>), String> {
        let mut own = vec![];
        let mut admin = vec![];
        for id in ids {
            if self.find(id)?.admin { admin.push(id.clone()) } else { own.push(id.clone()) }
        }
        Ok((own, admin))
    }

    fn find(&self, id: &str) -> Result<&'static Target, String> {
        self.targets.iter().find(|t| t.id == id).ok_or_else(|| format!("unknown target: {id}"))
    }

    /// What a scheduled clean-up covers: the user's choice, or the default one the page
    /// starts with, but never the trash and never anything that needs admin rights.
    pub fn scheduled(&self, chosen: Option<&[String]>) -> Vec<String> {
        let wanted = |t: &Target| match chosen {
            Some(ids) => ids.iter().any(|id| id == t.id),
            None => t.select_all && t.group != Group::Developer,
        };
        let allowed = |t: &&Target| !t.admin && t.group != Group::Trash && wanted(t);
        let ids: Vec<_> = self.targets.iter().filter(allowed).map(|t| t.id).collect();
        let here = self.list();
        here.iter().filter(|i| i.state != State::Empty && ids.contains(&i.id)).map(|i| i.id.into()).collect()
    }

    /// Clean one by one. Ids are checked before anything is touched.
    pub fn run(&self, ids: &[String], progress: &Progress) -> Result<Vec<Outcome>, String> {
        let chosen = ids.iter().map(|id| self.find(id)).collect::<Result<Vec<_>, _>>()?;
        Ok(chosen.into_iter().map(|t| self.clean(t, progress)).collect())
    }

    /// The elevated side takes admin targets only: anything else in a request is refused.
    pub fn run_as_admin(&self, ids: &[String], progress: &Progress) -> Result<Vec<Outcome>, String> {
        let (own, _) = self.split(ids)?;
        if let Some(id) = own.first() {
            return Err(format!("not an admin target: {id}"));
        }
        self.run(ids, progress)
    }

    fn clean(&self, t: &Target, progress: &Progress) -> Outcome {
        if progress.is_cancelled() {
            return Outcome::unchanged(t.id, Status::Cancelled, None);
        }
        // Checked now, not when the list was made: the app may have been opened since.
        if !t.close_first.is_empty() && Self::is_running(t, &(self.running)()) {
            return Outcome::unchanged(t.id, Status::Running, None);
        }
        match t.action {
            Action::Contents { .. } | Action::File => {
                let result = clean_target(&self.guard, self.os, t, &self.env, progress);
                let CleanReport { freed_bytes, deleted_files, skipped_files, .. } = result.report;
                let problem = result
                    .errors
                    .first()
                    .map(|(path, e)| format!("{}: {e:?}", path.display()))
                    .or(result.refused.first().map(|(path, why)| format!("{}: {why}", path.display())));
                let status = if progress.is_cancelled() {
                    Status::Cancelled
                } else if problem.is_some() && deleted_files == 0 {
                    Status::Failed
                } else {
                    Status::Cleaned
                };
                Outcome {
                    id: t.id.into(),
                    status,
                    freed: Some(freed_bytes),
                    deleted: deleted_files,
                    skipped: skipped_files,
                    detail: problem,
                }
            }
            Action::RecycleBin => {
                let before = platform::recycle_bin().unwrap_or_default();
                match platform::empty_recycle_bin() {
                    Ok(()) => {
                        let after = platform::recycle_bin().unwrap_or_default();
                        let freed = before.bytes.saturating_sub(after.bytes);
                        let deleted = before.files.saturating_sub(after.files);
                        progress.add(deleted, freed);
                        Outcome { freed: Some(freed), deleted, skipped: after.files, ..Outcome::unchanged(t.id, Status::Cleaned, None) }
                    }
                    Err(e) => Outcome::unchanged(t.id, Status::Failed, Some(e.to_string())),
                }
            }
            Action::Command { program, args } => {
                let Some(path) = program::find(self.os, program, t.admin, &self.env) else {
                    return Outcome::unchanged(t.id, Status::Failed, Some(format!("{program} not found")));
                };
                let before = self.measured(t);
                match run_command(&path, args, progress) {
                    Ok(()) => {
                        let freed = before.map(|b| b.saturating_sub(self.measured(t).unwrap_or(0)));
                        progress.add(0, freed.unwrap_or(0));
                        Outcome { freed, ..Outcome::unchanged(t.id, Status::Cleaned, None) }
                    }
                    Err(_) if progress.is_cancelled() => Outcome::unchanged(t.id, Status::Cancelled, None),
                    Err(detail) => Outcome::unchanged(t.id, Status::Failed, Some(detail)),
                }
            }
        }
    }
}

/// Fixed arguments, no shell, no window, no questions. Stopped on cancel or after ten minutes.
fn run_command(path: &Path, args: &[&str], progress: &Progress) -> Result<(), String> {
    let mut command = tools::quiet(path);
    command.args(args);
    // Scripts such as pnpm look for node beside themselves.
    if let Some(folder) = path.parent() {
        let old = std::env::var_os("PATH").unwrap_or_default();
        let all = std::iter::once(folder.to_path_buf()).chain(std::env::split_paths(&old));
        if let Ok(joined) = std::env::join_paths(all) {
            command.env("PATH", joined);
        }
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    match tools::wait(&mut child, progress, COMMAND_LIMIT).map_err(|e| e.to_string())? {
        Some(status) if status.success() => Ok(()),
        Some(status) => Err(status.to_string()),
        None => Err("stopped".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaner::fsops::NameFilter;
    use crate::cleaner::targets::{Base, Location};
    use std::fs;
    use std::time::Instant;

    const NOW: Action = Action::Contents { min_age_days: 0, name: NameFilter::Any };
    const CACHE: &[Location] = &[Location { base: Base::Home, rel: &["app", "cache"] }];
    const BROWSER: &[Location] = &[Location { base: Base::Home, rel: &["browser", "cache"] }];
    const EMPTY: &[Location] = &[Location { base: Base::Home, rel: &["empty", "cache"] }];
    const MISSING: &[Location] = &[Location { base: Base::Home, rel: &["missing", "cache"] }];
    const PRECIOUS: &[Location] = &[Location { base: Base::Home, rel: &["Documents", "cache"] }];
    const TARGETS: &[Target] = &[
        Target::test_target("app", Group::App, CACHE, NOW),
        Target { close_first: &["Browser.exe"], ..Target::test_target("browser", Group::Browser, BROWSER, NOW) },
        Target { close_first: &["browser"], ..Target::test_target("empty", Group::App, EMPTY, NOW) },
        Target::test_target("missing", Group::App, MISSING, NOW),
        Target::test_target("precious", Group::App, PRECIOUS, NOW),
        Target { admin: true, ..Target::test_target("machine", Group::System, CACHE, NOW) },
    ];

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn sample(running: fn() -> HashSet<String>) -> (tempfile::TempDir, Cleaner) {
        let dir = tempfile::tempdir().unwrap();
        for (folder, size) in [("app/cache", 100), ("browser/cache", 50), ("Documents/cache", 10)] {
            let folder = dir.path().join(folder);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("a.bin"), vec![1u8; size]).unwrap();
        }
        fs::create_dir_all(dir.path().join("empty/cache")).unwrap();
        let home = dir.path().to_string_lossy().into_owned();
        let env = move |k: &str| matches!(k, "HOME" | "USERPROFILE").then(|| home.clone());
        let guard = Guard::build(Os::current(), &env, vec![]).unwrap();
        (dir, Cleaner { os: Os::current(), guard, env: Box::new(env), targets: TARGETS, running })
    }

    #[test]
    fn schedules_leave_out_trash_admin_and_developer_targets() {
        const PLANNED: &[Target] = &[
            Target::test_target("app", Group::App, CACHE, NOW),
            Target::test_target("tools", Group::Developer, BROWSER, NOW),
            Target::test_target("trash", Group::Trash, BROWSER, NOW),
            Target { admin: true, ..Target::test_target("machine", Group::System, CACHE, NOW) },
            Target::test_target("empty", Group::App, EMPTY, NOW),
        ];
        let (_dir, mut cleaner) = sample(HashSet::new);
        cleaner.targets = PLANNED;
        assert_eq!(cleaner.scheduled(None), ids(&["app"]));
        let all = ids(&["app", "tools", "trash", "machine", "empty", "from-an-old-version"]);
        assert_eq!(cleaner.scheduled(Some(&all)), ids(&["app", "tools"]), "a chosen trash stays out too");
        assert_eq!(cleaner.scheduled(Some(&[])), ids(&[]));
    }

    #[test]
    fn a_size_is_a_minimum_when_only_an_admin_can_read_all() {
        let m = |bytes, unreadable, partial| Measure { bytes, files: 1, unreadable, partial };
        assert_eq!(known_size(true, &m(795, false, true)), (Some(795), true));
        assert_eq!(known_size(true, &m(795, false, false)), (Some(795), false));
        // Nothing seen but something closed: not "already clean".
        assert_eq!(known_size(true, &m(0, false, true)), (None, false));
        assert_eq!(known_size(true, &m(0, true, true)), (None, false));
        assert_eq!(known_size(true, &m(0, false, false)), (Some(0), false));
        // Without admin rights a closed folder stays closed while cleaning too.
        assert_eq!(known_size(false, &m(795, false, true)), (Some(795), false));
        assert_eq!(known_size(false, &m(0, false, true)), (Some(0), false));
        assert_eq!(known_size(false, &m(0, true, true)), (None, false));
    }

    #[test]
    fn the_total_is_a_minimum_when_a_part_is_unknown() {
        let item = |bytes, at_least, select_all| Item {
            id: "a", group: Group::System, bytes, at_least, admin: true, select_all, state: State::Ready,
        };
        assert_eq!(total(&[item(Some(5), false, true), item(Some(7), false, true)]), (12, false));
        assert_eq!(total(&[item(Some(5), false, true), item(Some(7), true, true)]), (12, true));
        assert_eq!(total(&[item(Some(5), false, true), item(None, false, true)]), (5, true));
        assert_eq!(total(&[item(Some(5), false, true), item(None, false, false)]), (5, false));
    }

    #[test]
    fn lists_what_exists_and_is_allowed_with_its_state() {
        let (_dir, cleaner) = sample(|| HashSet::from(["browser".into()]));
        let got: Vec<_> = cleaner.list().iter().map(|i| (i.id, i.bytes, i.state)).collect();
        assert_eq!(
            got,
            [
                ("app", Some(100), State::Ready),
                ("browser", Some(50), State::Running),
                ("empty", Some(0), State::Empty),
                ("machine", Some(100), State::Ready),
            ]
        );
    }

    #[test]
    fn cleans_only_the_chosen_targets_and_leaves_open_apps_alone() {
        let (dir, cleaner) = sample(|| HashSet::from(["browser".into()]));
        let progress = Progress::default();
        let got = cleaner.run(&ids(&["app", "browser", "precious"]), &progress).unwrap();
        let seen: Vec<_> = got.iter().map(|o| (o.status, o.freed, o.deleted)).collect();
        assert_eq!(seen[0], (Status::Cleaned, Some(100), 1));
        assert_eq!(seen[1], (Status::Running, Some(0), 0));
        assert_eq!(seen[2], (Status::Failed, Some(0), 0));
        assert_eq!(progress.snapshot(), (1, 100));
        assert!(!dir.path().join("app/cache/a.bin").exists());
        assert!(dir.path().join("browser/cache/a.bin").exists());
        assert!(dir.path().join("Documents/cache/a.bin").exists());
    }

    // The real target list on a made-up home folder: what is listed goes, all else stays.
    #[test]
    fn real_targets_leave_everything_else_in_the_home_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let (gone, chosen): (&[&str], &[&str]) = match Os::current() {
            Os::Windows => (
                &["AppData/Local/npm-cache/_cacache/a", "AppData/Local/Microsoft/Windows/Explorer/thumbcache_32.db"],
                &["npm", "thumbnails"],
            ),
            Os::Mac => (&[".npm/_cacache/a", ".Trash/old.txt"], &["npm", "trash"]),
            Os::Linux => (
                &[".cache/thumbnails/normal/a.png", ".local/share/Trash/files/old.txt", ".local/share/Trash/info/old.trashinfo"],
                &["thumbnails", "trash"],
            ),
        };
        let kept = [
            "Documents/thesis.docx", "Downloads/a.zip", ".ssh/id", ".npmrc", ".cache/other/a", ".config/app/settings",
            "AppData/Local/Microsoft/Windows/Explorer/settings.db", "AppData/Roaming/app/data", "Library/Preferences/a.plist",
        ];
        for file in gone.iter().chain(&kept) {
            let file = root.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "sample").unwrap();
        }
        let env = move |k: &str| {
            let sub = |s: &str| Some(root.join(s).to_string_lossy().into_owned());
            match k {
                "HOME" | "USERPROFILE" => Some(root.to_string_lossy().into_owned()),
                "LOCALAPPDATA" => sub(r"AppData\Local"),
                "APPDATA" => sub(r"AppData\Roaming"),
                _ => None,
            }
        };
        let guard = Guard::build(Os::current(), &env, vec![]).unwrap();
        let targets = targets::targets(Os::current());
        let cleaner = Cleaner { os: Os::current(), guard, env: Box::new(env), targets, running: HashSet::new };
        let got = cleaner.run(&ids(chosen), &Progress::default()).unwrap();
        assert!(got.iter().all(|o| o.status == Status::Cleaned && o.deleted > 0 && o.skipped == 0), "{got:?}");
        assert!(gone.iter().all(|f| !dir.path().join(f).exists()));
        for file in kept {
            assert!(dir.path().join(file).exists(), "{file} must stay");
        }
    }

    #[test]
    fn an_unknown_id_stops_everything_before_the_first_delete() {
        let (dir, cleaner) = sample(HashSet::new);
        assert!(cleaner.run(&ids(&["app", "../../etc"]), &Progress::default()).is_err());
        assert!(dir.path().join("app/cache/a.bin").exists());
    }

    #[test]
    fn the_elevated_side_refuses_targets_that_need_no_admin() {
        let (dir, cleaner) = sample(HashSet::new);
        assert!(cleaner.run_as_admin(&ids(&["machine", "browser"]), &Progress::default()).is_err());
        assert!(dir.path().join("app/cache/a.bin").exists());
        assert_eq!(cleaner.split(&ids(&["app", "machine"])).unwrap(), (ids(&["app"]), ids(&["machine"])));
        let got = cleaner.run_as_admin(&ids(&["machine"]), &Progress::default()).unwrap();
        assert_eq!(got[0].freed, Some(100));
    }

    #[test]
    fn a_cancelled_run_deletes_nothing_more() {
        let (dir, cleaner) = sample(HashSet::new);
        let progress = Progress::default();
        progress.cancel();
        let got = cleaner.run(&ids(&["app"]), &progress).unwrap();
        assert_eq!(got[0].status, Status::Cancelled);
        assert!(dir.path().join("app/cache/a.bin").exists());
    }

    #[test]
    fn commands_report_success_failure_and_stop() {
        let (shell, flag) = if cfg!(windows) { ("cmd.exe", "/C") } else { ("sh", "-c") };
        let folder = if cfg!(windows) { r"C:\Windows\System32" } else { "/bin" };
        let path = Path::new(folder).join(shell);
        let go = |text: &str, p: &Progress| run_command(&path, &[flag, text], p);
        assert_eq!(go("exit 0", &Progress::default()), Ok(()));
        assert!(go("exit 3", &Progress::default()).unwrap_err().contains('3'));
        let stopped = Progress::default();
        stopped.cancel();
        let started = Instant::now();
        let wait = if cfg!(windows) { "ping -n 30 127.0.0.1 >nul" } else { "exec sleep 30" };
        assert!(go(wait, &stopped).is_err());
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
