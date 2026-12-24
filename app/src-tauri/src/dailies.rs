//! The dailies' chat in the settings, beside the app's own dailies (`daily.rs`): when the controller opens the chat
//! by itself, and the button that opens it now. The webview sends an hour, days and a switch; never a path, a prompt
//! or a program.
//!
//! - `get_dailies_schedule`: the schedule of the controller's configuration, the last chat and whether it is still
//!   open, and whether the chats' host is on this machine, so the button says beforehand what it would do.
//! - `set_dailies_schedule`: the hour, the days and the switch of the configuration's dailies entry, and nothing else
//!   of the file, through `regia-runtime`; the controller reads it at its next tick. A reversible lever: no
//!   confirmation of the system.
//! - `start_dailies`: the CLI's `dailies start`, through the same function, never forced: over a chat still open it
//!   opens nothing.
//! - `get_dailies_file`: whether the configuration's file is committed in the home's git. A save from the app leaves
//!   it changed, and the app does not commit it; the area says so. Its own command, asked once the form is drawn, so
//!   the form never waits on git, whose read has a deadline of its own.

use std::sync::Arc;

use regia_runtime::dailies::{Configured, DailiesSchedule, ScheduleRead, Started};

use serde::{Deserialize, Serialize};
use tauri::State;

/// What the configuration says of the schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum DailiesConfigured {
    /// The app has no regia's home, so no configuration.
    NoHome,
    /// The home has no configuration of the scheduled operations.
    Missing,
    /// The configuration, or its dailies entry, does not read: `reason` says why.
    Unreadable,
    /// The configuration has no dailies entry.
    NoEntry,
    Schedule,
}

/// The settings' view of the dailies' chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DailiesView {
    pub configured: DailiesConfigured,
    pub reason: Option<String>,
    /// The hour and minute of the machine's local time, the days (0 is Monday), the switch: with a schedule only.
    pub hour: Option<u32>,
    pub minute: Option<u32>,
    pub days: Vec<u32>,
    pub active: Option<bool>,
    /// When the last chat started, as an instant, and whether it has no closing file yet.
    pub last_launched: Option<String>,
    pub open: bool,
    /// The name of the closing file that would close it, in the dossier's dailies folder.
    pub closing_file: Option<String>,
    /// The chats' host is on this machine: without it the button opens nothing.
    pub host: bool,
    pub state_error: Option<String>,
}

impl DailiesView {
    fn of(read: &ScheduleRead, host: bool) -> DailiesView {
        let (configured, reason, schedule) = match &read.configured {
            Configured::NoHome => (DailiesConfigured::NoHome, None, None),
            Configured::Missing => (DailiesConfigured::Missing, None, None),
            Configured::Unreadable(reason) => {
                (DailiesConfigured::Unreadable, Some(reason.clone()), None)
            }
            Configured::NoEntry => (DailiesConfigured::NoEntry, None, None),
            Configured::Schedule(schedule) => (DailiesConfigured::Schedule, None, Some(schedule)),
        };
        let last = read.last.as_ref();
        DailiesView {
            configured,
            reason,
            hour: schedule.map(|schedule| schedule.hour.0),
            minute: schedule.map(|schedule| schedule.hour.1),
            days: schedule
                .map(|schedule| schedule.days.iter().copied().collect())
                .unwrap_or_default(),
            active: schedule.map(|schedule| schedule.active),
            last_launched: last.map(|last| last.launched_at.clone()),
            open: last.is_some_and(|last| last.open),
            closing_file: last.and_then(|last| {
                last.closing_file
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            }),
            host,
            state_error: read.state_error.clone(),
        }
    }
}

/// Whether the configuration's file is committed in the home's git.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum FileState {
    /// No regia's home, or no configuration's file in it.
    NoHome,
    /// The home is no repo of its own: nothing to commit, and no error.
    NoRepo,
    Clean,
    /// Changed since its last commit, or never committed: the area says so, with what to do.
    Uncommitted,
    /// git did not answer within its deadline, did not start, or is not confirmed: nothing is said.
    Unknown,
}

/// The configuration's file of the dailies' schedule, as git names it in the home, and whether it is committed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DailiesFileView {
    /// Relative to the home: never where the home is.
    pub file: Option<String>,
    pub state: FileState,
}

impl DailiesFileView {
    fn of(read: Option<(String, regia_runtime::dailies::FileState)>) -> DailiesFileView {
        use regia_runtime::dailies::FileState as Read;
        match read {
            None => DailiesFileView {
                file: None,
                state: FileState::NoHome,
            },
            Some((file, state)) => DailiesFileView {
                file: Some(crate::ipc::line(&file)),
                state: match state {
                    Read::NoRepo => FileState::NoRepo,
                    Read::Clean => FileState::Clean,
                    Read::Uncommitted => FileState::Uncommitted,
                    Read::Unknown => FileState::Unknown,
                },
            },
        }
    }
}

/// The deadline of the git read of the configuration's file: a local `git status` of one file.
#[cfg(not(any(test, feature = "smoke")))]
const FILE_DEADLINE: std::time::Duration = std::time::Duration::from_secs(5);

/// A new schedule, as the webview asks it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DailiesChange {
    pub hour: u32,
    pub minute: u32,
    pub days: Vec<u32>,
    pub active: bool,
}

impl DailiesChange {
    /// The schedule asked, checked: an hour of the day, at least one day of the week and no day twice.
    pub fn schedule(&self) -> Result<DailiesSchedule, String> {
        if self.hour > 23 || self.minute > 59 {
            return Err("not an hour of the day".to_owned());
        }
        let days: std::collections::BTreeSet<u32> = self.days.iter().copied().collect();
        if days.is_empty() || days.len() != self.days.len() || days.iter().any(|day| *day > 6) {
            return Err("the days are one to seven days of the week, each once".to_owned());
        }
        Ok(DailiesSchedule {
            hour: (self.hour, self.minute),
            days,
            active: self.active,
        })
    }
}

/// What the button did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum DailiesStart {
    /// The chat is open in the host.
    Launched { session: Option<String> },
    /// The last chat has no closing file yet: nothing opened.
    HeldByPrevious {
        launched_at: String,
        closing_file: String,
    },
    /// The host was not there: nothing opened, and the brief still says the chat of today is to open.
    Unavailable { reason: String },
    /// The launch fell after its effect: the chat may exist, look in the host before trying again.
    LaunchFailed { reason: String },
}

impl DailiesStart {
    fn of(started: Started) -> DailiesStart {
        match started {
            Started::Launched { session, .. } => DailiesStart::Launched { session },
            Started::HeldByPrevious {
                launched_at,
                closing_file,
            } => DailiesStart::HeldByPrevious {
                launched_at,
                closing_file: closing_file
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            },
            Started::Unavailable { reason } => DailiesStart::Unavailable { reason },
            Started::LaunchFailed { reason } => DailiesStart::LaunchFailed { reason },
        }
    }
}

/// What the commands need of the machine. A smoke run's and a test's stand-in reads no home and starts nothing.
pub trait DailiesSource: Send + Sync {
    fn read(&self) -> Result<ScheduleRead, String>;
    fn host(&self) -> bool;
    fn set(&self, schedule: &DailiesSchedule) -> Result<bool, String>;
    fn start(&self) -> Result<Started, String>;
    /// The configuration's file, as git names it in the home, and whether it is committed; `None` without a home.
    fn file(&self) -> Option<(String, regia_runtime::dailies::FileState)>;
}

/// This machine's: the regia's home of this process, its state folder, the chats' host, through `regia-runtime`.
#[cfg(not(any(test, feature = "smoke")))]
pub struct MachineDailies;

#[cfg(not(any(test, feature = "smoke")))]
impl DailiesSource for MachineDailies {
    fn read(&self) -> Result<ScheduleRead, String> {
        regia_runtime::dailies::schedule()
    }

    fn host(&self) -> bool {
        regia_runtime::dailies::host_installed()
    }

    fn set(&self, schedule: &DailiesSchedule) -> Result<bool, String> {
        regia_runtime::dailies::set_schedule(schedule).map_err(|error| error.to_string())
    }

    fn start(&self) -> Result<Started, String> {
        regia_runtime::dailies::start(false).map_err(|error| error.to_string())
    }

    fn file(&self) -> Option<(String, regia_runtime::dailies::FileState)> {
        regia_runtime::dailies::file_state(FILE_DEADLINE)
    }
}

/// A smoke run's, and the tests': no regia's home, no host.
#[cfg(any(test, feature = "smoke"))]
pub struct UnwiredDailies;

#[cfg(any(test, feature = "smoke"))]
impl DailiesSource for UnwiredDailies {
    fn read(&self) -> Result<ScheduleRead, String> {
        Ok(ScheduleRead {
            configured: Configured::NoHome,
            last: None,
            state_error: None,
        })
    }

    fn host(&self) -> bool {
        false
    }

    fn set(&self, _schedule: &DailiesSchedule) -> Result<bool, String> {
        Err("this run has no regia's home".to_owned())
    }

    fn start(&self) -> Result<Started, String> {
        Err("this run starts nothing".to_owned())
    }

    fn file(&self) -> Option<(String, regia_runtime::dailies::FileState)> {
        None
    }
}

/// The dailies' chat, managed by Tauri.
pub struct DailiesChat {
    source: Arc<dyn DailiesSource>,
}

impl DailiesChat {
    pub fn new(source: Arc<dyn DailiesSource>) -> DailiesChat {
        DailiesChat { source }
    }

    pub fn view(&self) -> Result<DailiesView, String> {
        Ok(DailiesView::of(&self.source.read()?, self.source.host()))
    }

    pub fn set(&self, change: &DailiesChange) -> Result<DailiesView, String> {
        self.source.set(&change.schedule()?)?;
        self.view()
    }

    pub fn start(&self) -> Result<DailiesStart, String> {
        self.source.start().map(DailiesStart::of)
    }

    pub fn file(&self) -> DailiesFileView {
        DailiesFileView::of(self.source.file())
    }
}

/// The schedule, the last chat and the host. Off the main thread: it reads the state database.
#[tauri::command(async)]
pub fn get_dailies_schedule(dailies: State<'_, DailiesChat>) -> Result<DailiesView, String> {
    dailies.view()
}

/// Whether the configuration's file is committed. Off the main thread: git, within its deadline.
#[tauri::command(async)]
pub fn get_dailies_file(dailies: State<'_, DailiesChat>) -> DailiesFileView {
    dailies.file()
}

/// The dailies entry's hour, days and switch, then the view read again.
#[tauri::command(async)]
pub fn set_dailies_schedule(
    dailies: State<'_, DailiesChat>,
    change: DailiesChange,
) -> Result<DailiesView, String> {
    dailies.set(&change)
}

/// Opens now the dailies' chat in the host, never over a chat still open. Off the main thread: the host takes time.
#[tauri::command(async)]
pub fn start_dailies<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    dailies: State<'_, DailiesChat>,
    programs: State<'_, crate::programs::Programs>,
    store: State<'_, crate::settings::Store>,
) -> Result<DailiesStart, String> {
    // The host of the chats replaced since the last question is asked about first (threat model T06).
    programs.before_gesture(
        programs.confirm_of(&app).as_ref(),
        &regia_i18n::Catalog::new(store.load().speaks()),
    );
    dailies.start()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_holds_only_as_an_hour_and_days_of_the_week() {
        let change = |hour, minute, days: &[u32]| DailiesChange {
            hour,
            minute,
            days: days.to_vec(),
            active: true,
        };
        assert_eq!(
            change(9, 0, &[4, 0])
                .schedule()
                .map(|schedule| schedule.days),
            Ok([0, 4].into_iter().collect())
        );
        for wrong in [
            change(24, 0, &[0]),
            change(9, 60, &[0]),
            change(9, 0, &[]),
            change(9, 0, &[7]),
            change(9, 0, &[1, 1]),
        ] {
            assert!(wrong.schedule().is_err(), "{wrong:?}");
        }
        let extra = serde_json::from_str::<DailiesChange>(
            r#"{"hour": 9, "minute": 0, "days": [0], "active": true, "folder": "C:/x"}"#,
        );
        assert!(
            extra.is_err(),
            "a field the change does not know is refused"
        );
    }

    /// The file is named relative to the home, on one line; each state of the read is its own, and no home is none.
    #[test]
    fn the_file_s_view_names_it_relative_to_the_home() {
        use regia_runtime::dailies::FileState as Read;
        for (read, state) in [
            (Read::NoRepo, FileState::NoRepo),
            (Read::Clean, FileState::Clean),
            (Read::Uncommitted, FileState::Uncommitted),
            (Read::Unknown, FileState::Unknown),
        ] {
            let view = DailiesFileView::of(Some(("config/controller.json".to_owned(), read)));
            assert_eq!(
                (view.file.as_deref(), view.state),
                (Some("config/controller.json"), state)
            );
        }
        let none = DailiesChat::new(Arc::new(UnwiredDailies)).file();
        assert_eq!((none.file, none.state), (None, FileState::NoHome));
    }

    #[test]
    fn the_view_names_the_closing_file_never_its_folder() {
        let read = ScheduleRead {
            configured: Configured::Schedule(DailiesSchedule {
                hour: (9, 0),
                days: [0, 1, 2, 3, 4].into_iter().collect(),
                active: true,
            }),
            last: Some(regia_runtime::dailies::LastChat {
                launched_at: "2026-10-22T09:00:00Z".to_owned(),
                open: true,
                closing_file: std::path::PathBuf::from("home")
                    .join("closings")
                    .join("2026-10-22-0900.md"),
            }),
            state_error: None,
        };
        let view = DailiesView::of(&read, true);
        assert_eq!(view.closing_file.as_deref(), Some("2026-10-22-0900.md"));
        assert_eq!(
            (view.hour, view.minute, view.days.len()),
            (Some(9), Some(0), 5)
        );
        assert!(view.open && view.host);
        assert!(matches!(
            DailiesChat::new(Arc::new(UnwiredDailies)).start(),
            Err(_)
        ));
    }
}
