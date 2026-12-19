//! Command-line modes. Anything not on these allowlists is rejected,
//! so the binary can never be told to run arbitrary work with admin rights.

use std::fmt;
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    Window,
    Job(Job),
    Elevated(ElevatedArgs),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Noop,
    ElevationCheck,
    /// Print what this OS build supports as JSON (CI smoke test C-02).
    Capabilities,
    /// Print what each cleaner target would free on this machine. Read-only.
    Measure,
    /// Analyse the system disk, print the result and keep a summary.
    Analyze,
    /// Started by the scheduler: the clean-up the user planned.
    Clean,
    /// Started by the scheduler: the virus scan the user planned.
    Scan,
    /// Started by the uninstaller: take the schedules out of the OS.
    RemoveSchedules,
    /// Started by the uninstaller when the user also wants the data gone.
    RemoveData,
}

impl Job {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "noop" => Some(Self::Noop),
            "elevation-check" => Some(Self::ElevationCheck),
            "capabilities" => Some(Self::Capabilities),
            "measure" => Some(Self::Measure),
            "analyze" => Some(Self::Analyze),
            "clean" => Some(Self::Clean),
            "scan" => Some(Self::Scan),
            "remove-schedules" => Some(Self::RemoveSchedules),
            "remove-data" => Some(Self::RemoveData),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Noop => "noop",
            Self::ElevationCheck => "elevation-check",
            Self::Capabilities => "capabilities",
            Self::Measure => "measure",
            Self::Analyze => "analyze",
            Self::Clean => "clean",
            Self::Scan => "scan",
            Self::RemoveSchedules => "remove-schedules",
            Self::RemoveData => "remove-data",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevatedAction {
    Noop,
    EndProcesses,
    StartupSet,
    Analyze,
    Clean,
    /// Linux: the ClamAV definitions belong to the system.
    UpdateDefinitions,
    /// Windows: Defender restarts the computer and scans before Windows starts.
    OfflineScan,
    /// One fixed action of the optimize page.
    Optimize,
}

impl ElevatedAction {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "noop" => Some(Self::Noop),
            "end-processes" => Some(Self::EndProcesses),
            "startup-set" => Some(Self::StartupSet),
            "analyze" => Some(Self::Analyze),
            "clean" => Some(Self::Clean),
            "update-definitions" => Some(Self::UpdateDefinitions),
            "offline-scan" => Some(Self::OfflineScan),
            "optimize" => Some(Self::Optimize),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Noop => "noop",
            Self::EndProcesses => "end-processes",
            Self::StartupSet => "startup-set",
            Self::Analyze => "analyze",
            Self::Clean => "clean",
            Self::UpdateDefinitions => "update-definitions",
            Self::OfflineScan => "offline-scan",
            Self::Optimize => "optimize",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RequestId(Uuid);

impl RequestId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn parse(text: &str) -> Option<Self> {
        Uuid::try_parse(text).ok().map(Self)
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.hyphenated())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ElevatedArgs {
    pub action: ElevatedAction,
    pub id: RequestId,
    /// Resik data folder of the user who asked for elevation. Validated before use.
    pub user_data: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CliError {
    UnknownJob(String),
    UnknownAction(String),
    MissingValue(&'static str),
    Duplicate(&'static str),
    BadRequestId,
    Unexpected(String),
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownJob(j) => write!(f, "unknown job: {j}"),
            Self::UnknownAction(a) => write!(f, "unknown elevated action: {a}"),
            Self::MissingValue(flag) => write!(f, "missing value for {flag}"),
            Self::Duplicate(flag) => write!(f, "{flag} given twice"),
            Self::BadRequestId => write!(f, "--id must be a UUID"),
            Self::Unexpected(arg) => write!(f, "unexpected argument: {arg}"),
        }
    }
}

pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Mode, CliError> {
    let mut it = args.into_iter();
    let Some(first) = it.next() else {
        return Ok(Mode::Window);
    };
    match first.as_str() {
        "--job" => {
            let name = it.next().ok_or(CliError::MissingValue("--job"))?;
            let job = Job::from_name(&name).ok_or(CliError::UnknownJob(name))?;
            if let Some(extra) = it.next() {
                return Err(CliError::Unexpected(extra));
            }
            Ok(Mode::Job(job))
        }
        "--elevated" => {
            let name = it.next().ok_or(CliError::MissingValue("--elevated"))?;
            let action = ElevatedAction::from_name(&name).ok_or(CliError::UnknownAction(name))?;
            let mut id = None;
            let mut user_data = None;
            while let Some(flag) = it.next() {
                match flag.as_str() {
                    "--id" => {
                        if id.is_some() {
                            return Err(CliError::Duplicate("--id"));
                        }
                        let value = it.next().ok_or(CliError::MissingValue("--id"))?;
                        id = Some(RequestId::parse(&value).ok_or(CliError::BadRequestId)?);
                    }
                    "--user-data" => {
                        if user_data.is_some() {
                            return Err(CliError::Duplicate("--user-data"));
                        }
                        user_data = Some(it.next().ok_or(CliError::MissingValue("--user-data"))?);
                    }
                    _ => return Err(CliError::Unexpected(flag)),
                }
            }
            Ok(Mode::Elevated(ElevatedArgs {
                action,
                id: id.ok_or(CliError::MissingValue("--id"))?,
                user_data: user_data.ok_or(CliError::MissingValue("--user-data"))?,
            }))
        }
        _ => Err(CliError::Unexpected(first)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";
    const DATA: &str = r"C:\Users\budi\AppData\Local\Resik";

    fn p(args: &[&str]) -> Result<Mode, CliError> {
        parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn no_args_opens_window() {
        assert_eq!(p(&[]), Ok(Mode::Window));
    }

    #[test]
    fn known_jobs_parse() {
        assert_eq!(p(&["--job", "noop"]), Ok(Mode::Job(Job::Noop)));
        assert_eq!(p(&["--job", "elevation-check"]), Ok(Mode::Job(Job::ElevationCheck)));
        assert_eq!(p(&["--job", "capabilities"]), Ok(Mode::Job(Job::Capabilities)));
        assert_eq!(p(&["--job", "measure"]), Ok(Mode::Job(Job::Measure)));
        assert_eq!(p(&["--job", "analyze"]), Ok(Mode::Job(Job::Analyze)));
        for job in [Job::Clean, Job::Scan, Job::RemoveSchedules, Job::RemoveData] {
            assert_eq!(p(&["--job", job.name()]), Ok(Mode::Job(job)));
        }
    }

    #[test]
    fn unknown_job_is_rejected() {
        assert_eq!(p(&["--job", "format-c"]), Err(CliError::UnknownJob("format-c".into())));
    }

    #[test]
    fn job_needs_a_name() {
        assert_eq!(p(&["--job"]), Err(CliError::MissingValue("--job")));
    }

    #[test]
    fn elevated_parses_all_parts() {
        match p(&["--elevated", "noop", "--id", ID, "--user-data", DATA]).unwrap() {
            Mode::Elevated(a) => {
                assert_eq!(a.action, ElevatedAction::Noop);
                assert_eq!(a.id.to_string(), ID);
                assert_eq!(a.user_data, DATA);
            }
            other => panic!("unexpected mode {other:?}"),
        }
    }

    #[test]
    fn elevated_flags_may_come_in_any_order() {
        assert!(matches!(
            p(&["--elevated", "noop", "--user-data", DATA, "--id", ID]),
            Ok(Mode::Elevated(_))
        ));
    }

    #[test]
    fn every_elevated_action_parses_back_from_its_name() {
        for action in [ElevatedAction::Noop, ElevatedAction::EndProcesses, ElevatedAction::StartupSet, ElevatedAction::Analyze, ElevatedAction::Clean, ElevatedAction::UpdateDefinitions, ElevatedAction::OfflineScan] {
            assert_eq!(ElevatedAction::from_name(action.name()), Some(action));
        }
    }

    // T-05: anything outside the allowlist never runs with admin rights.
    #[test]
    fn elevated_unknown_action_is_rejected() {
        assert_eq!(
            p(&["--elevated", "run-cmd", "--id", ID, "--user-data", DATA]),
            Err(CliError::UnknownAction("run-cmd".into()))
        );
    }

    #[test]
    fn elevated_bad_id_is_rejected() {
        assert_eq!(
            p(&["--elevated", "noop", "--id", "../../evil", "--user-data", DATA]),
            Err(CliError::BadRequestId)
        );
    }

    #[test]
    fn elevated_requires_id_and_user_data() {
        assert_eq!(
            p(&["--elevated", "noop", "--user-data", DATA]),
            Err(CliError::MissingValue("--id"))
        );
        assert_eq!(p(&["--elevated", "noop", "--id", ID]), Err(CliError::MissingValue("--user-data")));
        assert_eq!(p(&["--elevated"]), Err(CliError::MissingValue("--elevated")));
    }

    #[test]
    fn elevated_rejects_duplicate_and_unknown_flags() {
        assert_eq!(
            p(&["--elevated", "noop", "--id", ID, "--id", ID, "--user-data", DATA]),
            Err(CliError::Duplicate("--id"))
        );
        assert_eq!(
            p(&["--elevated", "noop", "--id", ID, "--user-data", DATA, "--exec", "cmd"]),
            Err(CliError::Unexpected("--exec".into()))
        );
    }

    #[test]
    fn extra_arguments_are_rejected() {
        assert_eq!(p(&["--job", "noop", "extra"]), Err(CliError::Unexpected("extra".into())));
        assert_eq!(p(&["hello"]), Err(CliError::Unexpected("hello".into())));
    }
}
