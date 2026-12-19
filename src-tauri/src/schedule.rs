//! Automatic clean-up and virus scan, started by the scheduler of the OS while
//! Resik is closed: Task Scheduler, a LaunchAgent or a systemd user timer.
//!
//! Scheduled work never has admin rights. Resik is installed in a folder the user
//! can write to, so a task with admin rights would hand them, without a prompt, to
//! any program that replaces the file.

use crate::applog;
use crate::paths::{AppPaths, Os};
use crate::platform;
use crate::settings::Lang;
use crate::storage;
use crate::tools;
use crate::virus::clamav;
use chrono::{Datelike, Days, Local, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{fs, io};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Every {
    #[default]
    Off,
    Daily,
    Weekly,
    Monthly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub every: Every,
    /// Weekly: 1 = Monday to 7 = Sunday. Monthly: 1 to 28, so every month has it.
    pub day: u8,
    pub hour: u8,
}

impl Default for Plan {
    fn default() -> Self {
        Self { every: Every::Off, day: 7, hour: 12 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Schedule {
    pub clean: Plan,
    pub scan: Plan,
    /// Found threats are always told.
    pub notify: bool,
    /// What the window showed when this was saved; used while the setting follows the system.
    pub language: Lang,
}

impl Default for Schedule {
    fn default() -> Self {
        Self { clean: Plan::default(), scan: Plan::default(), notify: true, language: Lang::Id }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Clean,
    Scan,
}

pub const TASKS: [Task; 2] = [Task::Clean, Task::Scan];

impl Task {
    /// Also the name of its `--job`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Scan => "scan",
        }
    }

    /// Kind of its log entries, the same as for a run from the window.
    pub fn log_kind(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Scan => clamav::KIND,
        }
    }
}

impl Schedule {
    pub fn plan(&self, task: Task) -> Plan {
        match task {
            Task::Clean => self.clean,
            Task::Scan => self.scan,
        }
    }

    pub fn check(&self) -> Result<(), String> {
        TASKS.iter().try_for_each(|task| self.plan(*task).check(*task))
    }
}

impl Plan {
    pub fn is_on(&self) -> bool {
        self.every != Every::Off
    }

    fn check(&self, task: Task) -> Result<(), String> {
        let fits = match (task, self.every) {
            (_, Every::Off) => true,
            (Task::Clean, Every::Daily) | (Task::Scan, Every::Monthly) => false,
            (_, Every::Daily) => true,
            (_, Every::Weekly) => (1..=7).contains(&self.day),
            (_, Every::Monthly) => (1..=28).contains(&self.day),
        };
        if fits && self.hour < 24 { Ok(()) } else { Err(format!("not a valid plan for {}", task.name())) }
    }

    /// The first run after `now`. None when the plan is off.
    pub fn next_run(&self, now: NaiveDateTime) -> Option<NaiveDateTime> {
        (0..=62).find_map(|ahead| {
            let date = now.date().checked_add_days(Days::new(ahead))?;
            let fits = match self.every {
                Every::Off => false,
                Every::Daily => true,
                Every::Weekly => date.weekday().number_from_monday() == u32::from(self.day),
                Every::Monthly => date.day() == u32::from(self.day),
            };
            date.and_hms_opt(u32::from(self.hour), 0, 0).filter(|time| fits && *time > now)
        })
    }
}

/// For the text and attributes of XML.
pub fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

fn weekday(plan: &Plan) -> &'static str {
    WEEKDAYS[usize::from(plan.day.clamp(1, 7)) - 1]
}

/// The first run lies in the future: Windows would start a missed one at once.
fn windows_task(exe: &str, task: Task, plan: &Plan, now: NaiveDateTime) -> Option<String> {
    const MONTHS: &str = "<January/><February/><March/><April/><May/><June/><July/><August/><September/><October/><November/><December/>";
    let start = plan.next_run(now)?.format("%Y-%m-%dT%H:%M:%S");
    let every = match plan.every {
        Every::Off => return None,
        Every::Daily => "<ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>".into(),
        Every::Weekly => format!(
            "<ScheduleByWeek><DaysOfWeek><{}/></DaysOfWeek><WeeksInterval>1</WeeksInterval></ScheduleByWeek>",
            weekday(plan)
        ),
        Every::Monthly => format!(
            "<ScheduleByMonth><DaysOfMonth><Day>{}</Day></DaysOfMonth><Months>{MONTHS}</Months></ScheduleByMonth>",
            plan.day
        ),
    };
    Some(format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><CalendarTrigger><StartBoundary>{start}</StartBoundary><Enabled>true</Enabled>{every}</CalendarTrigger></Triggers>
  <Principals><Principal id="Author"><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT4H</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author"><Exec><Command>{}</Command><Arguments>--job {}</Arguments></Exec></Actions>
</Task>
"#,
        xml(exe),
        task.name()
    ))
}

fn agent_label(task: Task) -> String {
    format!("{}.{}", crate::paths::APP_ID, task.name())
}

fn launch_agent(exe: &str, task: Task, plan: &Plan) -> Option<String> {
    let day = match plan.every {
        Every::Off => return None,
        Every::Daily => String::new(),
        Every::Weekly => format!("<key>Weekday</key><integer>{}</integer>", plan.day),
        Every::Monthly => format!("<key>Day</key><integer>{}</integer>", plan.day),
    };
    Some(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{}</string>
  <key>ProgramArguments</key><array><string>{}</string><string>--job</string><string>{}</string></array>
  <key>StartCalendarInterval</key><dict>{day}<key>Hour</key><integer>{}</integer><key>Minute</key><integer>0</integer></dict>
  <key>ProcessType</key><string>Background</string>
</dict>
</plist>
"#,
        agent_label(task),
        xml(exe),
        task.name(),
        plan.hour
    ))
}

/// `%` and `$` are special in a unit file, also inside quotes.
fn unit_quote(text: &str) -> String {
    let safe = text.replace('\\', r"\\").replace('"', "\\\"").replace('%', "%%").replace('$', "$$");
    format!("\"{safe}\"")
}

/// The service and the timer.
fn systemd_units(exe: &str, task: Task, plan: &Plan) -> Option<(String, String)> {
    let day = match plan.every {
        Every::Off => return None,
        Every::Daily => "*-*-*".into(),
        Every::Weekly => format!("{} *-*-*", &weekday(plan)[..3]),
        Every::Monthly => format!("*-*-{:02}", plan.day),
    };
    let about = format!("Resik scheduled {}", task.name());
    let service = format!(
        "[Unit]\nDescription={about}\n\n[Service]\nType=oneshot\nNice=10\nExecStart={} --job {}\n",
        unit_quote(exe),
        task.name()
    );
    let timer = format!(
        "[Unit]\nDescription={about}\n\n[Timer]\nOnCalendar={day} {:02}:00:00\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n",
        plan.hour
    );
    Some((service, timer))
}

/// Why this computer cannot run schedules right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Blocked {
    NoSystemd,
    /// macOS runs the app from a temporary place until it is moved to Applications.
    MoveApp,
}

fn blocked(os: Os, exe: &str) -> Option<Blocked> {
    match os {
        Os::Linux if !platform::capabilities().scheduler => Some(Blocked::NoSystemd),
        Os::Mac if exe.contains("/AppTranslocation/") || exe.starts_with("/Volumes/") => Some(Blocked::MoveApp),
        _ => None,
    }
}

fn exe() -> Result<String, String> {
    platform::elevation_exe().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string())
}

fn run(program: &Path, args: &[&str]) -> Result<(), String> {
    let result = tools::quiet(program).args(args).stderr(std::process::Stdio::piped()).output();
    let output = result.map_err(|e| format!("{}: {e}", program.display()))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!("{}: {}", program.display(), String::from_utf8_lossy(&output.stderr).trim()))
}

fn remove_if_there(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
        _ => Ok(()),
    }
}

/// The scheduler of one OS, with the folder it reads (unused on Windows).
struct Scheduler {
    os: Os,
    folder: PathBuf,
    data: PathBuf,
    exe: String,
}

impl Scheduler {
    fn new(paths: &AppPaths) -> Result<Self, String> {
        let os = Os::current();
        let parent = |p: &Path| p.parent().map(Path::to_path_buf).ok_or("no settings folder");
        let folder = match os {
            Os::Windows => PathBuf::new(),
            // ~/Library/Application Support/<id> and ~/.config/resik
            Os::Mac => parent(&parent(&paths.config_dir)?)?.join("LaunchAgents"),
            Os::Linux => parent(&paths.config_dir)?.join("systemd/user"),
        };
        Ok(Self { os, folder, data: paths.data_dir.clone(), exe: exe()? })
    }

    fn schtasks() -> PathBuf {
        let windows = platform::env("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        Path::new(&windows).join(r"System32\schtasks.exe")
    }

    fn systemctl(args: &[&str]) -> Result<(), String> {
        let program = tools::find("systemctl").ok_or("systemctl not found")?;
        run(&program, &[&["--user"], args].concat())
    }

    fn agent_domain() -> String {
        #[cfg(unix)]
        // SAFETY: getuid only reads the id of this process and cannot fail.
        return format!("gui/{}", unsafe { libc::getuid() });
        #[cfg(not(unix))]
        String::new()
    }

    fn unit(&self, task: Task, kind: &str) -> PathBuf {
        self.folder.join(format!("resik-{}.{kind}", task.name()))
    }

    fn agent(&self, task: Task) -> PathBuf {
        self.folder.join(format!("{}.plist", agent_label(task)))
    }

    /// Registered, switched on, and pointing at this copy of Resik.
    fn is_healthy(&self, task: Task, plan: &Plan) -> bool {
        let same = |path: &Path, wanted: &str| fs::read_to_string(path).is_ok_and(|text| text == wanted);
        match self.os {
            Os::Windows => is_task_of(&self.windows_query(task), &self.exe),
            Os::Mac => launch_agent(&self.exe, task, plan).is_some_and(|text| same(&self.agent(task), &text)),
            Os::Linux => systemd_units(&self.exe, task, plan).is_some_and(|(service, timer)| {
                let link = self.folder.join(format!("timers.target.wants/resik-{}.timer", task.name()));
                same(&self.unit(task, "service"), &service)
                    && same(&self.unit(task, "timer"), &timer)
                    && fs::symlink_metadata(link).is_ok()
            }),
        }
    }

    /// Empty when there is no such task.
    fn windows_query(&self, task: Task) -> String {
        tools::output(&Self::schtasks(), &["/Query", "/TN", &windows_name(task), "/XML"])
    }

    fn add(&self, task: Task, plan: &Plan) -> Result<(), String> {
        let failed = |e: io::Error| e.to_string();
        match self.os {
            Os::Windows => {
                let text = windows_task(&self.exe, task, plan, Local::now().naive_local()).ok_or("the plan is off")?;
                let file = self.data.join("schedule.xml");
                fs::create_dir_all(&self.data).map_err(failed)?;
                let bytes: Vec<u8> = std::iter::once(0xFEFF).chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect();
                fs::write(&file, bytes).map_err(failed)?;
                let result = run(
                    &Self::schtasks(),
                    &["/Create", "/TN", &windows_name(task), "/XML", &file.to_string_lossy(), "/F"],
                );
                let _ = fs::remove_file(&file);
                result
            }
            Os::Mac => {
                let text = launch_agent(&self.exe, task, plan).ok_or("the plan is off")?;
                self.remove(task)?;
                fs::create_dir_all(&self.folder).map_err(failed)?;
                let file = self.agent(task);
                fs::write(&file, text).map_err(failed)?;
                // Unloading the old one ends a moment after launchctl does.
                let mut result = Ok(());
                for _ in 0..5 {
                    let file = file.to_string_lossy();
                    result = run(Path::new("/bin/launchctl"), &["bootstrap", &Self::agent_domain(), &file]);
                    if result.is_ok() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(400));
                }
                result.inspect_err(|_| drop(fs::remove_file(&file)))
            }
            Os::Linux => {
                let (service, timer) = systemd_units(&self.exe, task, plan).ok_or("the plan is off")?;
                self.remove(task)?;
                fs::create_dir_all(&self.folder).map_err(failed)?;
                fs::write(self.unit(task, "service"), service).map_err(failed)?;
                fs::write(self.unit(task, "timer"), timer).map_err(failed)?;
                let name = format!("resik-{}.timer", task.name());
                Self::systemctl(&["daemon-reload"])
                    .and_then(|()| Self::systemctl(&["enable", "--now", &name]))
                    .inspect_err(|_| drop(self.remove(task)))
            }
        }
    }

    /// Fine when there is nothing to remove.
    fn remove(&self, task: Task) -> Result<(), String> {
        match self.os {
            Os::Windows => {
                if self.windows_query(task).is_empty() {
                    return Ok(());
                }
                run(&Self::schtasks(), &["/Delete", "/TN", &windows_name(task), "/F"])
            }
            Os::Mac => {
                let file = self.agent(task);
                if file.exists() {
                    let name = format!("{}/{}", Self::agent_domain(), agent_label(task));
                    // Fails when it was not loaded, which is what we want anyway.
                    let _ = run(Path::new("/bin/launchctl"), &["bootout", &name]);
                }
                remove_if_there(&file)
            }
            Os::Linux => {
                let (service, timer) = (self.unit(task, "service"), self.unit(task, "timer"));
                if !service.exists() && !timer.exists() {
                    return Ok(());
                }
                let name = format!("resik-{}.timer", task.name());
                let _ = Self::systemctl(&["disable", "--now", &name]);
                // Forget the last run, or a later plan would start at once to catch up.
                let _ = Self::systemctl(&["clean", "--what=state", &name]);
                remove_if_there(&service)?;
                remove_if_there(&timer)?;
                let _ = Self::systemctl(&["daemon-reload"]);
                Ok(())
            }
        }
    }
}

fn windows_name(task: Task) -> String {
    match task {
        Task::Clean => r"\Resik\Clean".into(),
        Task::Scan => r"\Resik\Scan".into(),
    }
}

/// schtasks answers in the console code page, so letters outside ASCII are left out on both sides.
fn is_task_of(answer: &str, exe: &str) -> bool {
    let plain = |text: &str| text.chars().filter(|c| c.is_ascii() && *c != '?').collect::<String>().to_lowercase();
    let answer = plain(answer);
    answer.contains(&plain(&format!("<Command>{}</Command>", xml(exe)))) && !answer.contains("<enabled>false</enabled>")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Last {
    pub time: String,
    pub ok: bool,
    /// Clean-ups only.
    pub freed: Option<u64>,
    /// Scans only.
    pub threats: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskStatus {
    /// The plan is on, but the OS does not have it (any more) or it starts another copy.
    pub broken: bool,
    pub next: Option<String>,
    pub last: Option<Last>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub blocked: Option<Blocked>,
    /// There is an engine for scheduled scans.
    pub can_scan: bool,
    pub clean: TaskStatus,
    pub scan: TaskStatus,
}

fn last_run(logs: &Path, task: Task) -> Option<Last> {
    let entry = applog::read(logs, task.log_kind()).into_iter().find(|e| e["trigger"] == "schedule")?;
    let (time, data) = (entry["time"].as_str()?.to_string(), &entry["data"]);
    Some(match task {
        Task::Clean => {
            let targets = data["targets"].as_array().map(Vec::as_slice).unwrap_or_default();
            Last {
                time,
                ok: data["error"].is_null() && (targets.is_empty() || targets.iter().any(|t| t["status"] != "failed")),
                freed: Some(targets.iter().filter_map(|t| t["freed"].as_u64()).sum()),
                threats: None,
            }
        }
        Task::Scan => Last {
            time,
            ok: data["status"] == "done",
            freed: None,
            threats: data["report"]["threats"].as_array().map(|t| t.len() as u64),
        },
    })
}

pub fn status(paths: &AppPaths, schedule: &Schedule) -> Result<Status, String> {
    let scheduler = Scheduler::new(paths)?;
    let blocked = blocked(scheduler.os, &scheduler.exe);
    let of = |task: Task| {
        let plan = schedule.plan(task);
        let next = plan.next_run(Local::now().naive_local());
        TaskStatus {
            broken: plan.is_on() && blocked.is_none() && !scheduler.is_healthy(task, &plan),
            next: next.map(|time| time.format("%Y-%m-%dT%H:%M:%S").to_string()),
            last: last_run(&paths.logs_dir(), task),
        }
    };
    Ok(Status {
        blocked,
        can_scan: scheduler.os == Os::Windows || clamav::is_installed(),
        clean: of(Task::Clean),
        scan: of(Task::Scan),
    })
}

/// Bring the OS in line with `new`; what is already right is left alone.
pub fn apply(paths: &AppPaths, old: &Schedule, new: &Schedule) -> Result<(), String> {
    new.check()?;
    let scheduler = Scheduler::new(paths)?;
    for task in TASKS {
        let plan = new.plan(task);
        if !plan.is_on() {
            scheduler.remove(task)?;
        } else if plan != old.plan(task) || !scheduler.is_healthy(task, &plan) {
            if blocked(scheduler.os, &scheduler.exe).is_some() {
                return Err("schedules are not available here".into());
            }
            scheduler.add(task, &plan)?;
        }
    }
    Ok(())
}

pub fn remove(paths: &AppPaths, task: Task) -> Result<(), String> {
    Scheduler::new(paths)?.remove(task)
}

/// Take every schedule out, also after one of them fails.
pub fn remove_all(paths: &AppPaths) -> Result<(), String> {
    let results = TASKS.map(|task| remove(paths, task));
    results.into_iter().collect()
}

/// Delete the files Resik made for itself. Anything else in those folders stays,
/// and so does a folder that still holds something.
pub fn wipe(paths: &AppPaths) -> Result<(), String> {
    let settings = paths.settings_file();
    let mut files = vec![paths.data_dir.join("schedule.xml")];
    for file in [&settings, &paths.last_scan_file(), &paths.last_measure_file()] {
        files.extend([file.clone(), storage::with_suffix(file, ".tmp"), storage::with_suffix(file, ".bak")]);
    }
    files.iter().try_for_each(|file| remove_if_there(file))?;
    applog::remove_all(&paths.logs_dir()).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(paths.ipc_dir()).into_iter().flatten().flatten() {
        // Requests to the elevated side are named after their id.
        let name = entry.file_name();
        if name.to_str().and_then(|n| n.get(..36)).is_some_and(|id| uuid::Uuid::try_parse(id).is_ok()) {
            remove_if_there(&entry.path())?;
        }
    }
    for folder in [paths.logs_dir(), paths.ipc_dir(), paths.data_dir.clone(), paths.config_dir.clone()] {
        let _ = fs::remove_dir(folder);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::applog::Trigger;
    use chrono::NaiveDate;
    use serde_json::json;

    const WEEKLY: Plan = Plan { every: Every::Weekly, day: 7, hour: 12 };
    const MONTHLY: Plan = Plan { every: Every::Monthly, day: 5, hour: 3 };
    const DAILY: Plan = Plan { every: Every::Daily, day: 7, hour: 20 };
    const OFF: Plan = Plan { every: Every::Off, day: 7, hour: 12 };

    /// 19 December 2026 is a Saturday.
    fn at(day: u32, hour: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(hour, 0, 0).unwrap()
    }

    #[test]
    fn everything_is_off_until_the_user_asks() {
        let schedule = Schedule::default();
        assert!(!schedule.clean.is_on() && !schedule.scan.is_on() && schedule.notify);
        assert_eq!(serde_json::from_str::<Schedule>("{}").unwrap(), schedule);
        assert_eq!(schedule.check(), Ok(()));
    }

    #[test]
    fn plans_are_checked() {
        let with = |clean, scan| Schedule { clean, scan, ..Schedule::default() }.check().is_ok();
        assert!(with(WEEKLY, DAILY) && with(MONTHLY, WEEKLY));
        assert!(!with(DAILY, OFF), "no daily clean-up");
        assert!(!with(OFF, MONTHLY), "no monthly scan");
        for bad in [Plan { day: 0, ..WEEKLY }, Plan { day: 8, ..WEEKLY }, Plan { day: 29, ..MONTHLY }, Plan { hour: 24, ..WEEKLY }] {
            assert!(!with(bad, OFF), "{bad:?}");
        }
    }

    #[test]
    fn next_run_is_always_ahead() {
        assert_eq!(OFF.next_run(at(19, 9)), None);
        assert_eq!(DAILY.next_run(at(19, 9)), Some(at(19, 20)));
        assert_eq!(DAILY.next_run(at(19, 20)), Some(at(20, 20)));
        assert_eq!(WEEKLY.next_run(at(19, 9)), Some(at(20, 12)));
        assert_eq!(WEEKLY.next_run(at(20, 12)), Some(at(27, 12)));
        let january = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap().and_hms_opt(3, 0, 0);
        assert_eq!(MONTHLY.next_run(at(19, 9)), january);
    }

    // T-07: what each OS is given, checked on every host.
    #[test]
    fn windows_task_text() {
        let exe = r"C:\Users\Budi & Ani\AppData\Local\Resik\resik.exe";
        let text = windows_task(exe, Task::Clean, &WEEKLY, at(20, 13)).unwrap();
        assert!(text.contains("<StartBoundary>2026-12-27T12:00:00</StartBoundary>"), "{text}");
        assert!(text.contains("<DaysOfWeek><Sunday/></DaysOfWeek>"));
        assert!(text.contains(r"<Command>C:\Users\Budi &amp; Ani\AppData\Local\Resik\resik.exe</Command>"));
        assert!(text.contains("<Arguments>--job clean</Arguments>"));
        assert!(text.contains("<StartWhenAvailable>true</StartWhenAvailable>"));
        assert!(windows_task(exe, Task::Scan, &DAILY, at(19, 9)).unwrap().contains("<DaysInterval>1</DaysInterval>"));
        assert!(windows_task(exe, Task::Clean, &MONTHLY, at(19, 9)).unwrap().contains("<Day>5</Day>"));
        assert_eq!(windows_task(exe, Task::Clean, &OFF, at(19, 9)), None);
    }

    #[test]
    fn no_schedule_ever_gets_admin_rights() {
        for plan in [WEEKLY, MONTHLY, DAILY] {
            let text = windows_task("resik.exe", Task::Clean, &plan, at(19, 9)).unwrap();
            assert!(text.contains("<RunLevel>LeastPrivilege</RunLevel>") && !text.contains("HighestAvailable"));
        }
    }

    #[test]
    fn launch_agent_text() {
        let text = launch_agent("/Applications/Resik & co.app/Contents/MacOS/resik", Task::Scan, &WEEKLY).unwrap();
        assert!(text.contains("<string>io.github.fahroediin.resik.scan</string>"), "{text}");
        assert!(text.contains("<string>/Applications/Resik &amp; co.app/Contents/MacOS/resik</string><string>--job</string><string>scan</string>"));
        assert!(text.contains("<key>Weekday</key><integer>7</integer><key>Hour</key><integer>12</integer>"));
        assert!(launch_agent("/a", Task::Clean, &MONTHLY).unwrap().contains("<key>Day</key><integer>5</integer>"));
        assert!(!launch_agent("/a", Task::Scan, &DAILY).unwrap().contains("day</key>"));
    }

    #[test]
    fn systemd_text() {
        let (service, timer) = systemd_units("/home/budi/100% $x \"a\"/resik", Task::Clean, &WEEKLY).unwrap();
        assert!(service.contains(r#"ExecStart="/home/budi/100%% $$x \"a\"/resik" --job clean"#), "{service}");
        assert!(timer.contains("OnCalendar=Sun *-*-* 12:00:00\nPersistent=true"), "{timer}");
        assert!(systemd_units("/a", Task::Clean, &MONTHLY).unwrap().1.contains("OnCalendar=*-*-05 03:00:00"));
        assert!(systemd_units("/a", Task::Scan, &DAILY).unwrap().1.contains("OnCalendar=*-*-* 20:00:00"));
    }

    #[test]
    fn a_moved_or_disabled_task_is_noticed() {
        let exe = "C:\\Users\\Jos\u{e9}\\resik.exe";
        let answer = "<Enabled>true</Enabled><Command>C:\\Users\\Jos\u{fffd}\\resik.exe</Command>";
        assert!(is_task_of(answer, exe));
        assert!(!is_task_of(answer, r"D:\resik.exe"));
        assert!(!is_task_of(&answer.replace("true", "false"), exe));
        assert!(!is_task_of("", r"D:\resik.exe"));
    }

    #[test]
    fn mac_apps_outside_applications_cannot_be_scheduled() {
        assert_eq!(blocked(Os::Mac, "/private/var/folders/x/AppTranslocation/1/d/Resik.app/a"), Some(Blocked::MoveApp));
        assert_eq!(blocked(Os::Mac, "/Volumes/Resik/Resik.app/a"), Some(Blocked::MoveApp));
        assert_eq!(blocked(Os::Mac, "/Applications/Resik.app/a"), None);
    }

    #[test]
    fn last_run_skips_runs_from_the_window() {
        let dir = tempfile::tempdir().unwrap();
        let add = |kind: &str, trigger, data| applog::append(dir.path(), Local::now(), kind, trigger, data).unwrap();
        assert_eq!(last_run(dir.path(), Task::Clean), None);
        let targets = json!({"targets": [{"status": "cleaned", "freed": 30}, {"status": "failed", "freed": 0}, {"status": "cleaned", "freed": 12}]});
        add("clean", Trigger::Schedule, targets);
        add("clean", Trigger::Manual, json!({"targets": []}));
        add(clamav::KIND, Trigger::Schedule, json!({"status": "done", "report": {"threats": [1, 2]}}));
        let clean = last_run(dir.path(), Task::Clean).unwrap();
        assert_eq!((clean.ok, clean.freed), (true, Some(42)));
        assert_eq!(last_run(dir.path(), Task::Scan).unwrap().threats, Some(2));
        add(clamav::KIND, Trigger::Schedule, json!({"status": "failed", "report": null}));
        let scan = last_run(dir.path(), Task::Scan).unwrap();
        assert_eq!((scan.ok, scan.threats), (false, None));
    }

    fn paths_in(dir: &Path) -> AppPaths {
        let base = dir.to_string_lossy().into_owned();
        AppPaths::resolve(Os::current(), &|_| Some(base.clone())).unwrap()
    }

    // L-04 / M-07: adds, changes and removes a real schedule. Run by hand:
    // cargo test -- --ignored --nocapture real_scheduler
    #[test]
    #[ignore = "changes the scheduler of this computer for a moment"]
    fn real_scheduler_round_trip() {
        let paths = AppPaths::from_env().unwrap();
        let off = Schedule::default();
        let status = |s: &Schedule| status(&paths, s).unwrap();
        // Off in the settings, so even a run in between would do nothing.
        let on = Schedule { clean: WEEKLY, ..off.clone() };
        assert!(!Scheduler::new(&paths).unwrap().is_healthy(Task::Clean, &WEEKLY), "already in use here");
        assert!(status(&on).clean.broken);
        apply(&paths, &off, &on).unwrap();
        println!("added: {:?}", status(&on).clean);
        assert!(!status(&on).clean.broken);
        let monthly = Schedule { clean: MONTHLY, ..off.clone() };
        apply(&paths, &on, &monthly).unwrap();
        assert!(!status(&monthly).clean.broken);
        apply(&paths, &monthly, &off).unwrap();
        assert!(status(&monthly).clean.broken, "gone again");
        apply(&paths, &off, &off).unwrap();
    }

    #[test]
    fn wipe_takes_resiks_own_files_only() {
        let dir = tempfile::tempdir().unwrap();
        let paths = paths_in(dir.path());
        let logs = paths.logs_dir();
        fs::create_dir_all(&logs).unwrap();
        fs::create_dir_all(paths.ipc_dir()).unwrap();
        fs::create_dir_all(&paths.config_dir).unwrap();
        let request = paths.ipc_dir().join("11111111-1111-4111-8111-111111111111.in.json");
        let own = [paths.settings_file(), paths.last_scan_file(), logs.join("resik-2026-12-19.jsonl"), request];
        let foreign = [logs.join("catatan.txt"), dir.path().join("foto.jpg")];
        for file in own.iter().chain(&foreign) {
            fs::write(file, "x").unwrap();
        }
        wipe(&paths).unwrap();
        assert!(own.iter().all(|f| !f.exists()));
        assert!(foreign.iter().all(|f| f.exists()));
        assert!(!paths.ipc_dir().exists(), "empty folders go");

        fs::remove_file(&foreign[0]).unwrap();
        wipe(&paths).unwrap();
        assert!(!paths.data_dir.exists() && dir.path().exists());
        assert_eq!(wipe(&paths), Ok(()), "nothing left is fine too");
    }
}
