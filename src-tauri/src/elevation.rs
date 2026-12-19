//! Admin rights per action (design 7.2).
//!
//! The normal app writes `<id>.in.json` into its own `ipc` folder and starts
//! `resik --elevated <action> --id <id> --user-data <data dir>` through the OS
//! prompt (UAC, macOS admin dialog, pkexec). The elevated copy validates the
//! data folder, refuses links, runs one allowlisted action and writes
//! `<id>.out.json`. No path ever comes from outside except the validated
//! data folder, so an elevated Resik cannot be steered into writing elsewhere.

use crate::analysis::{self, while_ticking};
use crate::cleaner::run::Cleaner;
use crate::cli::{ElevatedAction, ElevatedArgs, RequestId};
use crate::optimize;
use crate::paths::{APP_ID, Os};
use crate::platform::{self, Launch, is_link_like};
use crate::processes::{self, Target};
use crate::scan::Progress;
use crate::startup;
use crate::virus;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElevationError {
    BadUserData(&'static str),
    LinkInPath,
    NotOwned,
    MissingRequest,
    Io(String),
    Action(String),
}

impl fmt::Display for ElevationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadUserData(why) => write!(f, "invalid --user-data: {why}"),
            Self::LinkInPath => write!(f, "a link was found in the data path"),
            Self::NotOwned => write!(f, "data folder is not owned by its home user"),
            Self::MissingRequest => write!(f, "request file not found"),
            Self::Io(e) => write!(f, "file error: {e}"),
            Self::Action(e) => write!(f, "action failed: {e}"),
        }
    }
}

impl From<std::io::Error> for ElevationError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

impl From<serde_json::Error> for ElevationError {
    fn from(e: serde_json::Error) -> Self {
        Self::Io(e.to_string())
    }
}

/// What the caller gets back.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Done(Value),
    Cancelled,
    Failed(String),
}

/// Payload of `startup-set`.
#[derive(Serialize, Deserialize)]
pub struct StartupSwitch {
    pub id: String,
    pub enabled: bool,
}

#[derive(Serialize, Deserialize)]
struct RequestFile {
    action: String,
    payload: Value,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "lowercase")]
enum ResponseFile {
    Ok { result: Value },
    Error { message: String },
}

// ---------------------------------------------------------------- shape of --user-data

fn is_plain_segment(s: &str) -> bool {
    !s.is_empty() && s != "." && s != ".."
}

/// Check the data folder path as text against the per-OS rule in design 7.2.
pub fn check_user_data_shape(os: Os, raw: &str) -> Result<(), ElevationError> {
    let bad = ElevationError::BadUserData;
    match os {
        Os::Windows => {
            let parts: Vec<&str> = raw.split('\\').collect();
            let [drive, users, name, appdata, local, resik] = parts.as_slice() else {
                return Err(bad("expected <drive>:\\Users\\<name>\\AppData\\Local\\Resik"));
            };
            let drive_ok = drive.len() == 2
                && drive.as_bytes()[0].is_ascii_alphabetic()
                && drive.as_bytes()[1] == b':';
            let fixed_ok = users.eq_ignore_ascii_case("Users")
                && appdata.eq_ignore_ascii_case("AppData")
                && local.eq_ignore_ascii_case("Local")
                && resik.eq_ignore_ascii_case("Resik");
            if drive_ok && fixed_ok && is_plain_segment(name) {
                Ok(())
            } else {
                Err(bad("not a Resik data folder inside a user profile"))
            }
        }
        Os::Mac | Os::Linux => {
            let rest = raw.strip_prefix('/').ok_or(bad("must be absolute"))?;
            let parts: Vec<&str> = rest.split('/').collect();
            if !parts.iter().all(|p| is_plain_segment(p)) {
                return Err(bad("empty, . or .. segment"));
            }
            let ok = if os == Os::Mac {
                matches!(
                    parts.as_slice(),
                    ["Users", _name, "Library", "Application Support", app] if *app == APP_ID
                )
            } else {
                parts.len() >= 3 && parts[0] == "home" && parts[parts.len() - 1] == "resik"
            };
            if ok { Ok(()) } else { Err(bad("not a Resik data folder inside a home folder")) }
        }
    }
}

// ---------------------------------------------------------------- links and ownership

fn ensure_not_link(path: &Path) -> Result<(), ElevationError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if is_link_like(&meta) => Err(ElevationError::LinkInPath),
        Ok(_) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Validate `--user-data` on the elevated side: shape, no links from the home
/// folder down, and (on Unix) ownership by the home folder's user.
pub fn validate_user_data(os: Os, raw: &str) -> Result<PathBuf, ElevationError> {
    check_user_data_shape(os, raw)?;
    let data = PathBuf::from(raw);
    // Skip the top two levels (C:\ and C:\Users, / and /home or /Users).
    let chain: Vec<&Path> = data.ancestors().collect();
    for path in chain.iter().take(chain.len().saturating_sub(2)) {
        ensure_not_link(path)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let home = chain[chain.len().saturating_sub(3)];
        let owner = fs::metadata(home)?.uid();
        if owner == 0 || fs::metadata(&data)?.uid() != owner {
            return Err(ElevationError::NotOwned);
        }
        // pkexec tells us who asked; it must be the owner of this data folder.
        let caller = std::env::var("PKEXEC_UID").ok().and_then(|v| v.parse::<u32>().ok());
        if caller.is_some_and(|uid| uid != owner) {
            return Err(ElevationError::NotOwned);
        }
    }
    Ok(data)
}

// ---------------------------------------------------------------- request files

pub fn ipc_dir(data: &Path) -> PathBuf {
    data.join("ipc")
}

pub fn in_path(data: &Path, id: &RequestId) -> PathBuf {
    ipc_dir(data).join(format!("{id}.in.json"))
}

pub fn out_path(data: &Path, id: &RequestId) -> PathBuf {
    ipc_dir(data).join(format!("{id}.out.json"))
}

/// Written by the elevated side while a long action runs.
fn progress_path(data: &Path, id: &RequestId) -> PathBuf {
    ipc_dir(data).join(format!("{id}.progress"))
}

/// Created by the caller to stop a long action: the elevated process cannot
/// be ended from a normal one.
fn cancel_path(data: &Path, id: &RequestId) -> PathBuf {
    ipc_dir(data).join(format!("{id}.cancel"))
}

const CHANNEL_EVERY: Duration = Duration::from_millis(300);

/// Always the same length, so a reader never sees half of a longer text.
fn progress_line((folders, bytes): (u64, u64)) -> String {
    format!("{folders:020} {bytes:020}")
}

fn parse_progress(text: &str) -> Option<(u64, u64)> {
    let (folders, bytes) = text.split_once(' ')?;
    Some((folders.parse().ok()?, bytes.parse().ok()?))
}

/// Elevated side: pass progress on and listen for a stop. The one file that is
/// written keeps its handle, so it cannot be swapped for a link half-way.
fn report_progress(file: &mut File, cancel: &Path, progress: &Progress) {
    let _ = file.rewind().and_then(|()| file.write_all(progress_line(progress.snapshot()).as_bytes()));
    if fs::symlink_metadata(cancel).is_ok() {
        progress.cancel();
    }
}

/// Caller side of `report_progress`.
fn follow_progress(data: &Path, id: &RequestId, progress: &Progress) {
    let text = fs::read_to_string(progress_path(data, id)).unwrap_or_default();
    if let Some((folders, bytes)) = parse_progress(&text) {
        progress.set(folders, bytes);
    }
    if progress.is_cancelled() {
        let _ = OpenOptions::new().write(true).create_new(true).open(cancel_path(data, id));
    }
}

pub fn new_request(data: &Path, action: ElevatedAction, payload: &Value) -> Result<RequestId, ElevationError> {
    let ipc = ipc_dir(data);
    fs::create_dir_all(&ipc)?;
    ensure_not_link(&ipc)?;
    let id = RequestId::new();
    let body = RequestFile { action: action.name().to_string(), payload: payload.clone() };
    fs::write(in_path(data, &id), serde_json::to_vec(&body)?)?;
    Ok(id)
}

fn respond<T: Serialize>(result: Result<T, String>) -> ResponseFile {
    match result {
        Ok(result) => ResponseFile::Ok { result: json!(result) },
        Err(message) => ResponseFile::Error { message },
    }
}

fn run_action(action: ElevatedAction, payload: Value, progress: &Progress) -> ResponseFile {
    match action {
        ElevatedAction::Noop => ResponseFile::Ok { result: payload },
        ElevatedAction::EndProcesses => match serde_json::from_value::<Vec<Target>>(payload) {
            Ok(targets) => ResponseFile::Ok { result: json!(processes::end(&targets)) },
            Err(e) => ResponseFile::Error { message: e.to_string() },
        },
        ElevatedAction::Analyze => respond(
            serde_json::from_value(payload)
                .map_err(|e| e.to_string())
                .and_then(|request| analysis::run(&request, progress)),
        ),
        ElevatedAction::Clean => respond(
            serde_json::from_value::<Vec<String>>(payload)
                .map_err(|e| e.to_string())
                .and_then(|ids| Cleaner::for_this_computer()?.run_as_admin(&ids, progress)),
        ),
        ElevatedAction::UpdateDefinitions if Os::current() == Os::Linux => respond(virus::update()),
        ElevatedAction::UpdateDefinitions => respond::<()>(Err("needs no admin rights here".into())),
        ElevatedAction::OfflineScan => respond(virus::defender::offline_scan()),
        ElevatedAction::Optimize => respond(
            serde_json::from_value(payload)
                .map_err(|e| e.to_string())
                .and_then(|action| optimize::run(action, progress)),
        ),
        ElevatedAction::StartupSet => respond(
            serde_json::from_value::<StartupSwitch>(payload)
                .map_err(|e| e.to_string())
                .and_then(|s| startup::set_as_admin(&s.id, s.enabled).map_err(|e| e.to_string())),
        ),
    }
}

/// Elevated side: read the request, run the action, write the response.
pub fn handle_request(data: &Path, action: ElevatedAction, id: &RequestId) -> Result<(), ElevationError> {
    ensure_not_link(data)?;
    ensure_not_link(&ipc_dir(data))?;
    let request_path = in_path(data, id);
    let text = match fs::read(&request_path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(ElevationError::MissingRequest),
        Err(e) => return Err(e.into()),
    };
    let request: RequestFile = serde_json::from_slice(&text)?;
    let response = if request.action == action.name() {
        let progress = Progress::default();
        if matches!(action, ElevatedAction::Analyze | ElevatedAction::Clean | ElevatedAction::Optimize) {
            let path = progress_path(data, id);
            let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
            give_to_data_owner(data, &path);
            let cancel = cancel_path(data, id);
            while_ticking(
                CHANNEL_EVERY,
                || report_progress(&mut file, &cancel, &progress),
                || run_action(action, request.payload, &progress),
            )
        } else {
            run_action(action, request.payload, &progress)
        }
    } else {
        ResponseFile::Error { message: "action does not match the request".into() }
    };
    // create_new never follows or overwrites an existing file or link.
    let out = out_path(data, id);
    let mut file = OpenOptions::new().write(true).create_new(true).open(&out)?;
    file.write_all(&serde_json::to_vec(&response)?)?;
    drop(file);
    give_to_data_owner(data, &out);
    Ok(())
}

#[cfg(unix)]
fn give_to_data_owner(data: &Path, file: &Path) {
    use std::os::unix::fs::MetadataExt;
    if unsafe { libc::geteuid() } != 0 {
        return;
    }
    if let Ok(meta) = fs::metadata(data) {
        let _ = std::os::unix::fs::chown(file, Some(meta.uid()), Some(meta.gid()));
    }
}

#[cfg(not(unix))]
fn give_to_data_owner(_data: &Path, _file: &Path) {}

fn cleanup(data: &Path, id: &RequestId) {
    let _ = fs::remove_file(in_path(data, id));
    let _ = fs::remove_file(out_path(data, id));
    let _ = fs::remove_file(progress_path(data, id));
    let _ = fs::remove_file(cancel_path(data, id));
}

/// Caller side: read the response and remove both files.
pub fn take_response(data: &Path, id: &RequestId) -> Result<Value, ElevationError> {
    let text = fs::read(out_path(data, id));
    cleanup(data, id);
    match serde_json::from_slice::<ResponseFile>(&text?)? {
        ResponseFile::Ok { result } => Ok(result),
        ResponseFile::Error { message } => Err(ElevationError::Action(message)),
    }
}

/// Caller side: run one allowlisted action with admin rights.
pub fn run_as_admin(data: &Path, action: ElevatedAction, payload: &Value) -> Outcome {
    run_as_admin_with(data, action, payload, &Progress::default())
}

/// The same, for a long action: `progress` follows along and can stop it.
pub fn run_as_admin_with(data: &Path, action: ElevatedAction, payload: &Value, progress: &Progress) -> Outcome {
    let id = match new_request(data, action, payload) {
        Ok(id) => id,
        Err(e) => return Outcome::Failed(e.to_string()),
    };
    let exe = match platform::elevation_exe() {
        Ok(exe) => exe,
        Err(e) => {
            cleanup(data, &id);
            return Outcome::Failed(e.to_string());
        }
    };
    let args = vec![
        "--elevated".to_string(),
        action.name().to_string(),
        "--id".to_string(),
        id.to_string(),
        "--user-data".to_string(),
        data.to_string_lossy().into_owned(),
    ];
    let launched = while_ticking(
        CHANNEL_EVERY,
        || follow_progress(data, &id, progress),
        || platform::launch_elevated(&exe, &args),
    );
    match launched {
        Ok(Launch::Exited(0)) => match take_response(data, &id) {
            Ok(value) => Outcome::Done(value),
            Err(e) => Outcome::Failed(e.to_string()),
        },
        Ok(Launch::Exited(code)) => {
            cleanup(data, &id);
            Outcome::Failed(format!("elevated process exited with code {code}"))
        }
        Ok(Launch::Cancelled) => {
            cleanup(data, &id);
            Outcome::Cancelled
        }
        Ok(Launch::Denied) => {
            cleanup(data, &id);
            Outcome::Failed("admin rights were not granted".into())
        }
        Err(e) => {
            cleanup(data, &id);
            Outcome::Failed(e.to_string())
        }
    }
}

/// Entry point of `resik --elevated ...`. Exit codes: 0 ok, 1 action failed, 4 invalid data folder.
pub fn run_elevated_side(args: ElevatedArgs) -> i32 {
    let data = match validate_user_data(Os::current(), &args.user_data) {
        Ok(data) => data,
        Err(_) => return 4,
    };
    match handle_request(&data, args.action, &args.id) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::Os;
    use serde_json::json;
    use std::fs;

    // --- shape of --user-data, checked as text so every OS rule is tested on every host ---

    #[test]
    fn windows_user_data_shape() {
        let ok = r"C:\Users\budi\AppData\Local\Resik";
        assert!(check_user_data_shape(Os::Windows, ok).is_ok());
        assert!(check_user_data_shape(Os::Windows, r"D:\Users\budi\AppData\Local\Resik").is_ok());
        for bad in [
            r"C:\Windows\System32",
            r"C:\Users\budi\AppData\Local\Other",
            r"C:\Users\budi\AppData\Local\Resik\..\..\x",
            r"C:\Users\..\AppData\Local\Resik",
            r"\\server\share\Users\budi\AppData\Local\Resik",
            r"C:\Users\budi\AppData\Roaming\Resik",
            "",
        ] {
            assert!(check_user_data_shape(Os::Windows, bad).is_err(), "{bad} must be rejected");
        }
    }

    #[test]
    fn macos_user_data_shape() {
        let ok = "/Users/budi/Library/Application Support/io.github.fahroediin.resik";
        assert!(check_user_data_shape(Os::Mac, ok).is_ok());
        for bad in [
            "/var/root/Library/Application Support/io.github.fahroediin.resik",
            "/Users/budi/../root/Library/Application Support/io.github.fahroediin.resik",
            "/Users/budi/Library/Application Support/other",
            "Users/budi/Library/Application Support/io.github.fahroediin.resik",
        ] {
            assert!(check_user_data_shape(Os::Mac, bad).is_err(), "{bad} must be rejected");
        }
    }

    #[test]
    fn linux_user_data_shape() {
        assert!(check_user_data_shape(Os::Linux, "/home/budi/.local/share/resik").is_ok());
        assert!(check_user_data_shape(Os::Linux, "/home/budi/data/resik").is_ok());
        for bad in [
            "/etc/resik",
            "/root/.local/share/resik",
            "/home/resik",
            "/home/budi/.local/share/other",
            "/home/budi/../root/resik",
            "/home/budi/./resik",
        ] {
            assert!(check_user_data_shape(Os::Linux, bad).is_err(), "{bad} must be rejected");
        }
    }

    // --- request/response files ---

    #[test]
    fn request_round_trip_echoes_payload_and_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        let id = new_request(data, ElevatedAction::Noop, &json!({"ping": "resik"})).unwrap();
        assert!(in_path(data, &id).exists());

        handle_request(data, ElevatedAction::Noop, &id).unwrap();
        assert!(out_path(data, &id).exists());

        let result = take_response(data, &id).unwrap();
        assert_eq!(result, json!({"ping": "resik"}));
        assert!(!in_path(data, &id).exists());
        assert!(!out_path(data, &id).exists());
    }

    #[test]
    fn handling_without_a_request_file_fails() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("ipc")).unwrap();
        let id = RequestId::new();
        assert!(handle_request(dir.path(), ElevatedAction::Noop, &id).is_err());
        assert!(!out_path(dir.path(), &id).exists());
    }

    #[test]
    fn link_as_ipc_dir_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let elsewhere = dir.path().join("elsewhere");
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&elsewhere).unwrap();
        make_dir_link(&elsewhere, &data.join("ipc"));

        let id = RequestId::new();
        fs::write(elsewhere.join(format!("{id}.in.json")), r#"{"payload":{}}"#).unwrap();
        assert_eq!(
            handle_request(&data, ElevatedAction::Noop, &id),
            Err(ElevationError::LinkInPath)
        );
        assert!(!elsewhere.join(format!("{id}.out.json")).exists());
    }

    #[cfg(windows)]
    fn make_dir_link(target: &std::path::Path, link: &std::path::Path) {
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[cfg(unix)]
    fn make_dir_link(target: &std::path::Path, link: &std::path::Path) {
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    #[test]
    fn progress_and_cancel_cross_the_process_border() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        let id = new_request(data, ElevatedAction::Analyze, &json!({})).unwrap();
        let (elevated, caller) = (Progress::default(), Progress::default());
        let mut file = File::create_new(progress_path(data, &id)).unwrap();

        for numbers in [(12, 3_000_000_000), (u64::MAX, 7)] {
            elevated.set(numbers.0, numbers.1);
            report_progress(&mut file, &cancel_path(data, &id), &elevated);
            follow_progress(data, &id, &caller);
            assert_eq!(caller.snapshot(), numbers);
        }
        assert!(!elevated.is_cancelled());

        caller.cancel();
        follow_progress(data, &id, &caller);
        report_progress(&mut file, &cancel_path(data, &id), &elevated);
        assert!(elevated.is_cancelled());

        drop(file);
        cleanup(data, &id);
        assert_eq!(fs::read_dir(ipc_dir(data)).unwrap().count(), 0);
    }

    #[test]
    fn admin_actions_check_their_payload_again() {
        let refused = |action, payload| matches!(run_action(action, payload, &Progress::default()), ResponseFile::Error { .. });
        assert!(refused(ElevatedAction::EndProcesses, json!({"pid": 4})));
        assert!(refused(ElevatedAction::StartupSet, json!({"id": "../../x", "enabled": false})));

        assert!(refused(ElevatedAction::Analyze, json!({"mount": "../../etc"})));
        assert!(refused(ElevatedAction::Clean, json!(["C:\\Users"])));
        assert!(refused(ElevatedAction::Clean, json!(["npm"])), "not an admin target");
        assert!(refused(ElevatedAction::Optimize, json!("format")));
        assert!(refused(ElevatedAction::Optimize, json!(["trim", "D:"])));

        // This test's own process is locked, whatever the request says.
        let me = processes::Watch::new().sample().into_iter().find(|p| p.pid == std::process::id()).unwrap();
        let payload = json!([{ "pid": me.pid, "started": me.started }]);
        let ResponseFile::Ok { result } = run_action(ElevatedAction::EndProcesses, payload, &Progress::default()) else { panic!() };
        assert_eq!((&result["locked"], &result["ended"]), (&json!(1), &json!(0)));
    }
}
