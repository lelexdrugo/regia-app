//! The dailies' chat for the CLI and the app alike: its schedule in the controller's configuration, read and changed,
//! and its start by hand with the rule of one chat waiting. The CLI's `dailies start` and the app's button call
//! [`start`]; the app's settings call [`schedule`] and [`set_schedule`].
//!
//! - **Where**: the configuration is the regia's home's, the file the controller reads at every tick, so a change
//!   holds from its next tick without a restart; the state is this machine's state folder. Neither comes from the
//!   caller: a command passes no path.
//! - **The chat** opens only on the format's surface, the one its owner sees, never on one that falls back to a
//!   session with nobody in front. Without that surface nothing opens, and the schedule's chat of today stays to open
//!   in the brief.
//! - **The agent** is the step's, by the `replanning` role, where the entry names no model or effort: the schedule's.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDateTime;
use regia_agents::{Env, Policy, Role};
use regia_controller::resident::Config;
use regia_controller::schedule::{
    ChatAgent, ChatSurface, Source, Start, chat_surface_kind, dailies_schedule, last_chat,
    start_dailies, system_local, with_dailies_schedule,
};
use regia_exec::confirmed::{self, Confirmed};
use regia_exec::{DossierPath, ExecError, Limits, Pin, Program};
// The core's types of the schedule and of the start, for the app, which reaches the controller only through here.
pub use regia_controller::schedule::{
    DailiesSchedule, LastChat, SettingError, StartError, Started,
};
use regia_store::Store;

use crate::agents::agent_settings;
use crate::clock::Now;
use crate::dossier_dir;

/// What a start by hand, or a reading of the last chat, works on. The machine's is [`Spec::of_this_machine`]; a test
/// gives its own.
pub struct Spec {
    /// The state folder: the cursors of the operations and of the start by hand.
    pub state: PathBuf,
    /// The regia's home: the configuration, and the chat's folder when the entry names none.
    pub home: Option<PathBuf>,
    pub chat: ChatSurface,
    pub agent: ChatAgent,
    /// The closing files, in place of the chat's folder's.
    pub closings: Option<PathBuf>,
    pub local: Arc<dyn Fn(f64) -> Option<NaiveDateTime> + Send + Sync>,
    pub now: f64,
}

/// The step's agent under the agents' settings, as the controller gives it to a scheduled chat.
///
/// # Errors
///
/// Settings that do not read, or a policy they make invalid.
pub fn chat_agent() -> Result<ChatAgent, String> {
    let policy = Policy::new(agent_settings()?).map_err(|error| error.to_string())?;
    let options = Config::new(PathBuf::new())
        .options
        .assigned(&policy.assign(Role::Replanning, None));
    Ok(ChatAgent {
        service: options.service,
        model: options.model,
        effort: options.effort,
    })
}

impl Spec {
    /// This machine's: its state folder, the regia's home of this process, the format's surface of a chat, the step's
    /// agent, the machine's local time and its clock, which `REGIA_NOW` fixes.
    ///
    /// # Errors
    ///
    /// No state folder, settings that do not read, or a `REGIA_NOW` that is not an instant.
    pub fn of_this_machine() -> Result<Spec, String> {
        let state = regia_store::default_folder().map_err(|error| error.to_string())?;
        let chat = chat_surface_kind().map_or(ChatSurface::None, |kind| {
            ChatSurface::Open(Arc::from(regia_agents::surface(
                kind,
                Env::of_this_process(),
            )))
        });
        let now = Now::read()?.utc();
        Ok(Spec {
            state,
            home: dossier_dir(),
            chat,
            agent: chat_agent()?,
            closings: None,
            local: Arc::new(system_local),
            now: now.timestamp_micros() as f64 / 1e6,
        })
    }

    fn store(&self) -> Result<Store, StartError> {
        Store::at(&self.state).map_err(|error| StartError::State(error.to_string()))
    }
}

/// Opens now the chat of the dailies on `spec`, with the rule of one chat waiting; `force` passes over it.
///
/// # Errors
///
/// As the core's start: no dailies entry, a request that does not hold, a state that does not read or write.
pub fn start_with(spec: &Spec, force: bool) -> Result<Started, StartError> {
    let store = spec.store()?;
    let source = Source::of_home(spec.home.as_deref());
    start_dailies(
        &Start {
            source: &source,
            store: &store,
            chat: &spec.chat,
            agent: &spec.agent,
            home: spec.home.as_deref(),
            closings: spec.closings.as_deref(),
            local: spec.local.as_ref(),
            now: spec.now,
        },
        force,
    )
}

/// Opens now the chat of the dailies on this machine.
///
/// # Errors
///
/// As [`start_with`], and a machine whose state folder, settings or clock do not read.
pub fn start(force: bool) -> Result<Started, StartError> {
    let spec = Spec::of_this_machine().map_err(StartError::State)?;
    start_with(&spec, force)
}

/// The configuration's file of the scheduled operations under `home`.
#[must_use]
pub fn config_file(home: &Path) -> Option<PathBuf> {
    match Source::of_home(Some(home)) {
        Source::File(path) => Some(path),
        Source::None | Source::Document(_) => None,
    }
}

/// What the configuration says of the dailies' schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Configured {
    /// This process has no regia's home, so no configuration: nothing is scheduled.
    NoHome,
    /// The home has no configuration of the operations.
    Missing,
    /// The configuration, or its dailies entry, does not read: the reason, without the file's place.
    Unreadable(String),
    /// The configuration has no dailies entry.
    NoEntry,
    Schedule(DailiesSchedule),
}

/// The dailies' schedule and the last chat, as the settings show them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleRead {
    pub configured: Configured,
    /// The last chat of the dailies, when one started and the state reads.
    pub last: Option<LastChat>,
    /// Why the state did not read, when it did not.
    pub state_error: Option<String>,
}

/// What the configuration of `home` says of the dailies' schedule.
#[must_use]
pub fn configured_in(home: Option<&Path>) -> Configured {
    let Some(file) = home.and_then(config_file) else {
        return Configured::NoHome;
    };
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Configured::Missing,
        Err(error) => return Configured::Unreadable(error.kind().to_string()),
    };
    match dailies_schedule(&text) {
        Ok(schedule) => Configured::Schedule(schedule),
        Err(SettingError::NoEntry(_)) => Configured::NoEntry,
        Err(error) => Configured::Unreadable(error.to_string()),
    }
}

/// The schedule and the last chat on `spec`.
#[must_use]
pub fn schedule_with(spec: &Spec) -> ScheduleRead {
    let configured = configured_in(spec.home.as_deref());
    let source = Source::of_home(spec.home.as_deref());
    let last = spec.store().and_then(|store| {
        last_chat(
            &source,
            &store,
            spec.home.as_deref(),
            spec.closings.as_deref(),
        )
    });
    match last {
        Ok(last) => ScheduleRead {
            configured,
            last,
            state_error: None,
        },
        Err(error) => ScheduleRead {
            configured,
            last: None,
            state_error: Some(error.to_string()),
        },
    }
}

/// The schedule and the last chat on this machine.
///
/// # Errors
///
/// A machine whose state folder, settings or clock do not read.
pub fn schedule() -> Result<ScheduleRead, String> {
    Spec::of_this_machine().map(|spec| schedule_with(&spec))
}

/// Why the schedule was not changed. Nothing was written in any case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleError {
    /// This process has no regia's home.
    NoHome,
    /// The home has no configuration of the operations.
    Missing,
    /// The configuration refused the change: see the core's reasons.
    Setting(SettingError),
    /// The file could not be read or written.
    Io(String),
}

impl std::fmt::Display for ScheduleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScheduleError::NoHome => f.write_str(
                "this app has no regia's home, so there is no configuration of the scheduled operations",
            ),
            ScheduleError::Missing => {
                f.write_str("the regia's home has no configuration of the scheduled operations")
            }
            ScheduleError::Setting(error) => error.fmt(f),
            ScheduleError::Io(error) => f.write_str(error),
        }
    }
}

impl std::error::Error for ScheduleError {}

/// The dailies' schedule `schedule` in the configuration of `home`, through a new file beside the old one, so a
/// reader finds the old file or the new one. Whether the file changed.
///
/// # Errors
///
/// No configuration, one that does not read or refuses the change, or a file that cannot be written.
pub fn set_schedule_in(home: &Path, schedule: &DailiesSchedule) -> Result<bool, ScheduleError> {
    let file = config_file(home).ok_or(ScheduleError::NoHome)?;
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(ScheduleError::Missing);
        }
        Err(error) => return Err(ScheduleError::Io(error.kind().to_string())),
    };
    let Some(edited) = with_dailies_schedule(&text, schedule).map_err(ScheduleError::Setting)?
    else {
        return Ok(false);
    };
    crate::idea::replace(&file, &edited)
        .map_err(|error| ScheduleError::Io(error.kind().to_string()))?;
    Ok(true)
}

/// The dailies' schedule `schedule` in the configuration of this process's regia's home.
///
/// # Errors
///
/// As [`set_schedule_in`], and no regia's home.
pub fn set_schedule(schedule: &DailiesSchedule) -> Result<bool, ScheduleError> {
    let home = dossier_dir().ok_or(ScheduleError::NoHome)?;
    set_schedule_in(&home, schedule)
}

/// Whether the configuration's file of the scheduled operations is committed in the home's git. A save from the app
/// leaves it changed there, and the app does not commit it: the settings say so, with what to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    /// The home is no repo of its own: there is nothing to commit, and that is no error.
    NoRepo,
    Clean,
    /// Changed since its last commit, or never committed.
    Uncommitted,
    /// git did not answer within its deadline, did not start, or is not confirmed: nothing is said of the file.
    Unknown,
}

/// The configuration's file of the scheduled operations under `home`, as git names it there: relative, with `/`.
#[must_use]
pub fn config_name(home: &Path) -> Option<String> {
    let file = config_file(home)?;
    let parts: Vec<String> = file
        .strip_prefix(home)
        .ok()?
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(parts.join("/"))
}

/// Whether the configuration's file under `home` is committed: `git status` of that file alone, on `git`, within
/// `limit`, a read that can be stopped at its deadline. A home with no repo of its own is [`FileState::NoRepo`] and
/// starts nothing. A git that `held`, the confirmations the check holds while it is on, would refuse is not started:
/// a read of the settings never stands in the place of a refused start of the owner's.
pub fn file_state_in(
    home: &Path,
    git: Result<Pin, ExecError>,
    held: Option<&[Confirmed]>,
    limit: Duration,
) -> FileState {
    if !regia_git::is_repo(home) {
        return FileState::NoRepo;
    }
    let path = config_name(home).and_then(|name| DossierPath::parse(&name).ok());
    let (Ok(git), Some(path)) = (git, path) else {
        return FileState::Unknown;
    };
    if held.is_some_and(|held| confirmed::judge(held, &git).is_some()) {
        return FileState::Unknown;
    }
    let run = git
        .launch(regia_exec::git::status(&path), home)
        .limits(Limits {
            timeout: limit,
            ..Limits::default()
        })
        .run();
    match run {
        Ok(output) if output.status.success() => {
            if output.stdout.iter().all(u8::is_ascii_whitespace) {
                FileState::Clean
            } else {
                FileState::Uncommitted
            }
        }
        _ => FileState::Unknown,
    }
}

/// [`file_state_in`] on this process's regia's home, its git and the check's confirmations: the file's name and its
/// state; `None` without a home, or without a configuration's file in it.
#[must_use]
pub fn file_state(limit: Duration) -> Option<(String, FileState)> {
    let home = dossier_dir()?;
    let name = config_name(&home)?;
    let held = confirmed::held();
    let state = file_state_in(&home, Pin::resolve(Program::Git), held.as_deref(), limit);
    Some((name, state))
}

/// Whether the host of the chats is on this machine: without it the button cannot open the chat.
#[must_use]
pub fn host_installed() -> bool {
    regia_agents::host_installed(Env::of_this_process())
}
