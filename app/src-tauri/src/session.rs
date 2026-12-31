//! Sessions on a task and ideas (#478; R10 and R13 of the dossier's inventory, F032 and F011 in the app).
//!
//! - `leave_idea`: the app's `task new`, one issue in the project's Inbox with the owner's words. With «Let's discuss
//!   it» the issue comes first, and then a session opens on it: the deepening session, which is a conversation, so in
//!   the host app when there is one, otherwise in the system's terminal, never with no interface.
//! - `run_first_project_step` ([`first`]): the first project of a new tracker (#846), which ends in an idea and its
//!   session as «Let's discuss it» does.
//! - `get_session`, `open_session`: a session on a task, in the host app (the core hands it the folder and the prompt,
//!   and stops there), with no interface (the agent runs detached and the app reads its log and transcript), or in the
//!   system's terminal (the agent started there, the prompt on the clipboard, never in the terminal's arguments).
//! - `get_session_transcript`, `stop_session`, `list_sessions`: what the app reads of the sessions it opened, and the
//!   stop of one it holds.
//!
//! The webview sends a task's number, a project's id, the owner's words, a mode, a session's reference: never a path,
//! a prompt or a program. The core reads the task again, takes the folder from the registry, composes the prompt, and
//! refuses a second session on a task a worker is at work on (#439/D24). A session keeps the service it started with,
//! whatever the principal becomes after (#439/D17): its record says it, and the view reads the record.

pub mod first;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use regia_core::{Status, normalize_document};
use regia_i18n::Catalog;
use regia_runtime::project::{DeskPlan, Made, ProjectError, Standing};
use regia_runtime::session::{
    EntryKind, HeldProcess, Label, LaunchError, LaunchRequest, Receipt, ServiceId, read_page,
};
use regia_runtime::setup::DeskProject;
use regia_runtime::{IdeaError, Left, Purpose, Target, session_prompt};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime, State};

use crate::controller::{Confirm, Native};
use crate::decide::Clipboard;
use crate::ipc::{StatusView, line};
use crate::settings::Store;

/// The records' file, in the settings' folder: the sessions the app opened, newest last.
pub const RECORDS: &str = "sessions.json";

/// The records kept: the newest.
const KEPT: usize = 100;

/// The entries of a page of a log or a transcript.
const PAGE_LINES: usize = 200;

/// The most an entry shows, in bytes: an agent's message can be long, and the view pages them.
const ENTRY_BYTES: usize = 8 * 1024;

/// How long the same words left in the same project answer the issue already made, instead of a second one.
const SAME_IDEA: Duration = Duration::from_secs(10 * 60);

/// Where a session runs, as the webview asks for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum SessionMode {
    /// In the host app: the core hands it the folder and the prompt, and stops there.
    Host,
    /// Detached, with no interface: the app reads its log and transcript, and can stop it.
    Headless,
    /// In the system's terminal, with the prompt on the clipboard.
    Terminal,
}

/// What a session is, as far as the app knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum SessionState {
    /// Detached and running, held by the app.
    Running,
    /// Handed over to the host app or the terminal: the app does not follow it.
    Opened,
    /// Stopped by the owner.
    Stopped,
    /// Ended by itself.
    Ended,
    /// Started before the app restarted: the app reads it, and no longer holds its process.
    Unheld,
}

/// What a log or a transcript is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum TranscriptSource {
    Log,
    Transcript,
}

/// A session the app opened, as the webview sees it: no path, no prompt, no id of another program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SessionRecordView {
    /// The core's own reference, handed back to read or stop it.
    pub reference: String,
    pub number: u64,
    pub title: String,
    pub mode: SessionMode,
    /// The service it started with, which it keeps.
    pub service: String,
    /// When it started, in UTC (`YYYY-MM-DDTHH:MM:SSZ`).
    pub started: String,
    pub state: SessionState,
    /// What went wrong after it started, in the core's words.
    pub reason: Option<String>,
    /// Its transcript is known: the agent wrote it, or will.
    pub transcript: bool,
    /// On a system whose terminal does not start the agent: the agent's program, to start by hand.
    pub command: Option<String>,
}

/// The session screen of a task (`get_session`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SessionView {
    pub number: u64,
    pub title: String,
    pub project: Option<String>,
    pub status: Option<StatusView>,
    /// The issue's address, from the configuration.
    pub url: Option<String>,
    /// The prompt a session would get, composed by the core.
    pub prompt: String,
    /// The host app is on this machine: a session can open there.
    pub host: bool,
    /// The principal service now: a new session starts with it.
    pub principal: String,
    /// The registry names the project's folder: a session can open.
    pub folder: bool,
    /// A worker is at work on the task, by the tracker: no second session (#439/D24).
    pub busy: bool,
    /// The task is an idea in the Inbox: its session is the deep-dive, a conversation, never with no interface.
    pub deepen: bool,
    /// The newest session the app opened on the task.
    pub record: Option<SessionRecordView>,
    /// Why the session asked for with the idea did not open, while there is none: the other ways are on the screen.
    pub refused: Option<String>,
}

/// An entry of a log or a transcript, normalized: the agent's text, shown as text (threat model T19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SessionEntryView {
    /// `prompt`, `agent`, `tool`, `result`, `note`.
    pub kind: String,
    pub text: String,
    pub truncated: bool,
}

/// A page of a log or a transcript (`get_session_transcript`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SessionPage {
    pub entries: Vec<SessionEntryView>,
    /// The cursor of the next page.
    pub next: u64,
    /// More lines are there already.
    pub more: bool,
    pub state: SessionState,
}

/// What `leave_idea` did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct IdeaView {
    pub number: u64,
    pub title: String,
    pub url: Option<String>,
    /// The same words were left in the same project a moment ago: this is that issue, and nothing was written.
    pub again: bool,
    /// The issue exists, and something after it failed: its status, its link, or the Project's field.
    pub warning: Option<String>,
    /// The session opened on it, with «Let's discuss it».
    pub session: Option<SessionRecordView>,
    /// Why the session did not open: the issue stays, and only the session is offered again.
    pub session_error: Option<String>,
}

/// A process the app holds: the session with no interface.
pub trait Process: Send {
    fn running(&mut self) -> bool;
    fn stop(&mut self) -> Result<(), String>;
}

impl Process for HeldProcess {
    fn running(&mut self) -> bool {
        HeldProcess::running(self)
    }

    fn stop(&mut self) -> Result<(), String> {
        HeldProcess::stop(self)
    }
}

/// What the system's terminal did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    /// The agent started in it; otherwise `command` says how to start it.
    pub starts_the_agent: bool,
    pub command: String,
}

/// What the sessions need of the machine: the tracker, the agents' surfaces, the system's terminal. A test's stand-in
/// starts nothing.
pub trait Machine: Send + Sync {
    fn target(&self, number: u64) -> Result<Target, String>;
    fn principal(&self) -> ServiceId;
    fn host_installed(&self) -> bool;
    fn host(&self, request: &LaunchRequest) -> Result<Receipt, LaunchError>;
    fn headless(
        &self,
        request: &LaunchRequest,
    ) -> (Result<Receipt, LaunchError>, Option<Box<dyn Process>>);
    fn terminal(&self, service: ServiceId, folder: &Path) -> Result<Opened, String>;
    /// The idea in `project`, which the app may have just made: `made`.
    fn idea(&self, project: &str, made: Option<&Made>, text: &str) -> Result<Left, IdeaError>;
    /// The home the first project's folder is proposed under.
    fn home(&self) -> Option<PathBuf>;
    /// Whether the tracker has a project, and what the desk needs without one, with the tracker's name.
    fn first(
        &self,
        desk: &DeskProject,
        made: Option<&Made>,
        folder: &str,
    ) -> Result<(Standing, String), String>;
    /// The desk project made, or finished.
    fn ready(
        &self,
        desk: &DeskProject,
        plan: &DeskPlan,
        catalog: &Catalog,
        warn: &mut dyn FnMut(&str),
    ) -> Result<Made, ProjectError>;
    /// The folder of a project just made, known to the host app.
    fn add_to_host(&self, folder: &Path) -> Result<(), String>;
}

/// The machine's: the configuration and `gh` as the CLI reads them, the surfaces as `controller run` builds them, the
/// principal of the agents' settings, all through `regia_runtime::session`.
#[cfg(not(feature = "smoke"))]
pub struct MachineSessions;

#[cfg(not(feature = "smoke"))]
impl Machine for MachineSessions {
    fn target(&self, number: u64) -> Result<Target, String> {
        regia_runtime::session_target(number).map_err(|error| error.to_string())
    }

    fn principal(&self) -> ServiceId {
        regia_runtime::session::principal()
    }

    fn host_installed(&self) -> bool {
        regia_runtime::session::host_installed()
    }

    fn host(&self, request: &LaunchRequest) -> Result<Receipt, LaunchError> {
        regia_runtime::session::open_host(request)
    }

    fn headless(
        &self,
        request: &LaunchRequest,
    ) -> (Result<Receipt, LaunchError>, Option<Box<dyn Process>>) {
        let held = regia_runtime::session::open_headless(request);
        (
            held.outcome,
            held.process
                .map(|process| Box::new(process) as Box<dyn Process>),
        )
    }

    fn terminal(&self, service: ServiceId, folder: &Path) -> Result<Opened, String> {
        regia_runtime::session::open_terminal(service, folder).map(|opened| Opened {
            starts_the_agent: opened.starts_the_agent,
            command: opened.command,
        })
    }

    fn idea(&self, project: &str, made: Option<&Made>, text: &str) -> Result<Left, IdeaError> {
        regia_runtime::leave_idea_in(project, made, text)
    }

    fn home(&self) -> Option<PathBuf> {
        regia_runtime::setup::home()
    }

    fn first(
        &self,
        desk: &DeskProject,
        made: Option<&Made>,
        folder: &str,
    ) -> Result<(Standing, String), String> {
        regia_runtime::project::look(desk, made, folder).map_err(|error| error.to_string())
    }

    fn ready(
        &self,
        desk: &DeskProject,
        plan: &DeskPlan,
        catalog: &Catalog,
        warn: &mut dyn FnMut(&str),
    ) -> Result<Made, ProjectError> {
        regia_runtime::project::ready_desk(desk, plan, catalog, warn)
    }

    fn add_to_host(&self, folder: &Path) -> Result<(), String> {
        regia_runtime::project::add_to_host(folder)
    }
}

/// A smoke run's: it starts nothing and writes nothing. It reads the tracker only for the first project's look, on the
/// run's own folders and its fake gh, as the setup does.
#[cfg(feature = "smoke")]
pub struct UnwiredSessions;

#[cfg(feature = "smoke")]
impl Machine for UnwiredSessions {
    fn target(&self, number: u64) -> Result<Target, String> {
        Err(format!("#{number}: a smoke run reads no tracker"))
    }

    fn principal(&self) -> ServiceId {
        ServiceId::Claude
    }

    fn host_installed(&self) -> bool {
        false
    }

    fn host(&self, _: &LaunchRequest) -> Result<Receipt, LaunchError> {
        Err(LaunchError::before("a smoke run starts nothing"))
    }

    fn headless(
        &self,
        _: &LaunchRequest,
    ) -> (Result<Receipt, LaunchError>, Option<Box<dyn Process>>) {
        (Err(LaunchError::before("a smoke run starts nothing")), None)
    }

    fn terminal(&self, _: ServiceId, _: &Path) -> Result<Opened, String> {
        Err("a smoke run starts nothing".to_owned())
    }

    fn idea(&self, _: &str, _: Option<&Made>, _: &str) -> Result<Left, IdeaError> {
        Err(IdeaError::Refused(
            "a smoke run writes no tracker".to_owned(),
        ))
    }

    fn home(&self) -> Option<PathBuf> {
        regia_runtime::setup::home()
    }

    fn first(
        &self,
        desk: &DeskProject,
        made: Option<&Made>,
        folder: &str,
    ) -> Result<(Standing, String), String> {
        regia_runtime::project::look(desk, made, folder).map_err(|error| error.to_string())
    }

    fn ready(
        &self,
        _: &DeskProject,
        _: &DeskPlan,
        _: &Catalog,
        _: &mut dyn FnMut(&str),
    ) -> Result<Made, ProjectError> {
        Err(ProjectError::Refused(
            "a smoke run writes no tracker".to_owned(),
        ))
    }

    fn add_to_host(&self, _: &Path) -> Result<(), String> {
        Err("a smoke run starts nothing".to_owned())
    }
}

/// A session the app opened, as its file keeps it. The paths stay in the core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    reference: String,
    number: u64,
    title: String,
    mode: SessionMode,
    service: ServiceId,
    started: String,
    state: SessionState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    log: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    transcript: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    command: Option<String>,
}

impl Record {
    fn view(&self) -> SessionRecordView {
        SessionRecordView {
            reference: self.reference.clone(),
            number: self.number,
            title: line(&self.title),
            mode: self.mode,
            service: self.service.id().to_owned(),
            started: self.started.clone(),
            state: self.state,
            reason: self.reason.as_deref().map(line),
            transcript: self.transcript.is_some(),
            command: self.command.clone(),
        }
    }
}

/// Words left a moment ago, by project and text, with the issue they made and its project's folder.
struct Recent {
    project: String,
    text: String,
    at: Instant,
    view: IdeaView,
    folder: Option<String>,
}

/// What a session needs of a task: the tracker's, or the idea's own while the tracker's list may not show it yet.
struct Subject {
    title: String,
    project: Option<String>,
    status: Option<Status>,
    folder: Option<String>,
    url: Option<String>,
    /// Why the session asked for with the idea did not open.
    refused: Option<String>,
}

/// One opening: the task, its project's folder, the way and the purpose.
struct Opening<'a> {
    number: u64,
    title: &'a str,
    project: Option<&'a str>,
    folder: Option<&'a str>,
    mode: SessionMode,
    purpose: Purpose,
    /// Why it opens this way and not the one tried first.
    because: Option<String>,
}

/// The sessions and the ideas, managed by Tauri.
pub struct Sessions {
    machine: Arc<dyn Machine>,
    clipboard: Arc<dyn Clipboard>,
    /// Where the records are: `None` keeps them in memory only.
    dir: Option<PathBuf>,
    /// In place of the native dialog: a smoke run's, which says no, or a test's.
    confirm: Option<Arc<dyn Confirm>>,
    now: Arc<dyn Fn() -> Timestamp + Send + Sync>,
    records: Mutex<Vec<Record>>,
    processes: Mutex<Vec<(String, Box<dyn Process>)>>,
    /// One opening at a time: two clicks never open two sessions.
    opening: Mutex<()>,
    recent: Mutex<Vec<Recent>>,
    /// The first project between one step and the next (#846).
    first: Mutex<first::First>,
    /// In place of the system's folder picker: a smoke run's, which chooses none, or a test's.
    picker: Option<Arc<dyn first::PickFolder>>,
    /// The host app is on this machine, as the app found it when it started.
    host: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Sessions {
    /// The sessions of `machine`, with the records of `dir`: one that was running is read as started before the app
    /// restarted, since its process is no longer held.
    pub fn new(
        machine: Arc<dyn Machine>,
        clipboard: Arc<dyn Clipboard>,
        dir: Option<PathBuf>,
    ) -> Sessions {
        let mut records: Vec<Record> = dir
            .as_ref()
            .and_then(|dir| std::fs::read_to_string(dir.join(RECORDS)).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        for record in &mut records {
            if record.state == SessionState::Running {
                record.state = SessionState::Unheld;
            }
        }
        Sessions {
            host: machine.host_installed(),
            machine,
            clipboard,
            dir,
            confirm: None,
            now: Arc::new(Timestamp::now),
            records: Mutex::new(records),
            processes: Mutex::default(),
            opening: Mutex::new(()),
            recent: Mutex::default(),
            first: Mutex::default(),
            picker: None,
        }
    }

    /// The host app is on this machine, as the app found it when it started: a search of its program, no process.
    pub fn host_installed(&self) -> bool {
        self.host
    }

    /// The questions answered by `confirm` instead of a native dialog.
    #[cfg(any(test, feature = "smoke"))]
    pub fn with_confirm(mut self, confirm: Arc<dyn Confirm>) -> Sessions {
        self.confirm = Some(confirm);
        self
    }

    /// The folder chosen by `picker` instead of the system's window.
    #[cfg(feature = "smoke")]
    pub fn with_picker(mut self, picker: Arc<dyn first::PickFolder>) -> Sessions {
        self.picker = Some(picker);
        self
    }

    fn save(&self, records: &[Record]) {
        let Some(dir) = &self.dir else { return };
        let start = records.len().saturating_sub(KEPT);
        let text = serde_json::to_string_pretty(&records[start..]).unwrap_or_default();
        let written = std::fs::create_dir_all(dir).and_then(|()| {
            let temporary = dir.join(format!(".{RECORDS}.tmp"));
            std::fs::write(&temporary, text)
                .and_then(|()| std::fs::rename(&temporary, dir.join(RECORDS)))
        });
        if let Err(error) = written {
            eprintln!("sessions: the records were not written: {error}");
        }
    }

    /// The states of the records, brought to what the held processes say: one that ended by itself is ended.
    fn refresh(&self) -> Vec<Record> {
        let mut processes = lock(&self.processes);
        let mut records = lock(&self.records);
        let mut changed = false;
        for record in records.iter_mut() {
            if record.state != SessionState::Running {
                continue;
            }
            let alive = processes
                .iter_mut()
                .find(|(reference, _)| *reference == record.reference)
                .is_some_and(|(_, process)| process.running());
            if !alive {
                record.state = SessionState::Ended;
                changed = true;
            }
        }
        processes.retain(|(reference, _)| {
            records.iter().any(|record| {
                record.reference == *reference && record.state == SessionState::Running
            })
        });
        if changed {
            self.save(&records);
        }
        records.clone()
    }

    fn add(&self, record: Record, process: Option<Box<dyn Process>>) -> SessionRecordView {
        let view = record.view();
        if let Some(process) = process {
            lock(&self.processes).push((record.reference.clone(), process));
        }
        let mut records = lock(&self.records);
        records.push(record);
        self.save(&records);
        view
    }

    /// A reference no record has yet: the task and the second it started, then `-2`, `-3`.
    fn reference(&self, number: u64, started: &Timestamp) -> String {
        let records = lock(&self.records);
        let stem = format!("{number}-{}", started.strftime("%Y%m%dT%H%M%S"));
        (1..)
            .map(|n| {
                if n == 1 {
                    stem.clone()
                } else {
                    format!("{stem}-{n}")
                }
            })
            .find(|candidate| !records.iter().any(|record| record.reference == *candidate))
            .unwrap_or(stem)
    }

    /// Task `number` as the tracker has it now; an idea the app left a moment ago is known even when the tracker's list
    /// does not show it, or its project, yet (#846).
    fn subject(&self, number: u64) -> Result<Subject, String> {
        let left = lock(&self.recent)
            .iter()
            .find(|left| left.view.number == number && left.at.elapsed() < SAME_IDEA)
            .map(|left| Subject {
                title: left.view.title.clone(),
                project: Some(left.project.clone()),
                status: Some(Status::Inbox),
                folder: left.folder.clone(),
                url: left.view.url.clone(),
                refused: left.view.session_error.clone(),
            });
        match (self.machine.target(number), left) {
            (Ok(target), left) => {
                let (folder, refused) =
                    left.map_or((None, None), |left| (left.folder, left.refused));
                Ok(Subject {
                    title: target.task.title,
                    project: target.task.project,
                    status: target.task.status,
                    folder: target.folder.or(folder),
                    url: target.url,
                    refused,
                })
            }
            (Err(_), Some(left)) => Ok(left),
            (Err(error), None) => Err(error),
        }
    }

    /// The session screen of task `number`, read now.
    fn view(&self, number: u64, catalog: &Catalog) -> Result<SessionView, String> {
        let subject = self.subject(number)?;
        let records = self.refresh();
        let record = records.iter().rev().find(|record| record.number == number);
        let held = record.is_some_and(|record| record.state == SessionState::Running);
        Ok(SessionView {
            number,
            title: line(&subject.title),
            project: subject.project.as_deref().map(line),
            status: subject.status.map(StatusView::from),
            url: subject.url.as_deref().map(crate::ipc::address),
            prompt: session_prompt(purpose_of(subject.status), number, catalog),
            host: self.host,
            principal: self.machine.principal().id().to_owned(),
            folder: subject.folder.is_some(),
            busy: subject.status == Some(Status::InProgress) && !held,
            deepen: purpose_of(subject.status) == Purpose::Deepen,
            refused: subject.refused.filter(|_| record.is_none()),
            record: record.map(Record::view),
        })
    }

    /// The session `opening` describes: the task read now for a session asked for it, the idea's own task and folder
    /// for a deepening session.
    fn open(
        &self,
        opening: Opening<'_>,
        confirm: &dyn Confirm,
        catalog: &Catalog,
    ) -> Result<SessionRecordView, Refused> {
        let Opening {
            number,
            title,
            project,
            folder,
            mode,
            purpose,
            because,
        } = opening;
        let Some(folder) = folder else {
            return Err(catalog.message("session-no-folder").into());
        };
        if purpose == Purpose::Deepen && mode == SessionMode::Headless {
            return Err(catalog.message("session-deepen-headless").into());
        }
        let records = self.refresh();
        if records
            .iter()
            .any(|record| record.number == number && record.state == SessionState::Running)
        {
            return Err(catalog.message("session-busy").into());
        }
        let service = self.machine.principal();
        let prompt = session_prompt(purpose, number, catalog);
        let label = project
            .filter(|project| Label::parse(project).is_ok())
            .unwrap_or("session");
        let started = (self.now)();
        let mut record = Record {
            reference: self.reference(number, &started),
            number,
            title: title.to_owned(),
            mode,
            service,
            started: started.strftime("%Y-%m-%dT%H:%M:%SZ").to_string(),
            state: SessionState::Opened,
            reason: because,
            log: None,
            transcript: None,
            command: None,
        };
        match mode {
            SessionMode::Host => {
                let request = LaunchRequest::new(service, label, Path::new(folder), &prompt)
                    .map_err(Refused::from)?;
                let receipt = self.machine.host(&request).map_err(Refused::from)?;
                record.transcript = receipt.transcript.map(PathBuf::from);
                Ok(self.add(record, None))
            }
            SessionMode::Headless => {
                let request = LaunchRequest::new(service, label, Path::new(folder), &prompt)
                    .map_err(Refused::from)?;
                if !confirm.confirm(
                    &catalog.message("session-headless-confirm-title"),
                    &format!(
                        "#{number} · {}\n\n{}",
                        line(title),
                        catalog.message_with("session-headless-confirm", "n", &number.to_string())
                    ),
                ) {
                    return Err(catalog.message("session-declined").into());
                }
                let (outcome, process) = self.machine.headless(&request);
                match outcome {
                    Ok(receipt) => {
                        record.state = SessionState::Running;
                        record.log = receipt.log.map(PathBuf::from);
                        record.transcript = receipt.transcript.map(PathBuf::from);
                    }
                    // Nothing runs: no record, and the owner may start it again.
                    Err(error) if process.is_none() => return Err(error.into()),
                    // Something runs: held, so it can be stopped, with what went wrong.
                    Err(error) => {
                        record.state = SessionState::Running;
                        record.reason = Some(error.to_string());
                    }
                }
                Ok(self.add(record, process))
            }
            SessionMode::Terminal => {
                let opened = self.machine.terminal(service, Path::new(folder))?;
                if !opened.starts_the_agent {
                    record.command = Some(opened.command);
                }
                if let Err(error) = self.clipboard.write(&prompt) {
                    record.reason = Some(error);
                }
                Ok(self.add(record, None))
            }
        }
    }

    /// A session on task `number` as the owner asks for it: the task read again, refused when a worker is at work.
    fn open_task(
        &self,
        number: u64,
        mode: SessionMode,
        confirm: &dyn Confirm,
        catalog: &Catalog,
    ) -> Result<SessionRecordView, String> {
        let _one = lock(&self.opening);
        let subject = self.subject(number)?;
        if subject.status == Some(Status::InProgress) {
            return Err(catalog.message("session-busy"));
        }
        let opening = Opening {
            number,
            title: &subject.title,
            project: subject.project.as_deref(),
            folder: subject.folder.as_deref(),
            mode,
            purpose: purpose_of(subject.status),
            because: None,
        };
        self.open(opening, confirm, catalog)
            .map_err(|refused| refused.text)
    }

    fn page(
        &self,
        reference: &str,
        source: TranscriptSource,
        cursor: u64,
    ) -> Result<SessionPage, String> {
        let records = self.refresh();
        let record = records
            .iter()
            .find(|record| record.reference == reference)
            .ok_or("no session of the app has this reference")?;
        let path = match source {
            TranscriptSource::Log => record.log.as_ref(),
            TranscriptSource::Transcript => record.transcript.as_ref(),
        };
        let Some(path) = path else {
            return Ok(SessionPage {
                entries: Vec::new(),
                next: cursor,
                more: false,
                state: record.state,
            });
        };
        let page = read_page(record.service, path, cursor, PAGE_LINES);
        Ok(SessionPage {
            entries: page
                .entries
                .into_iter()
                .map(|entry| shown(entry.kind, &entry.text))
                .collect(),
            next: page.next,
            more: page.more,
            state: record.state,
        })
    }

    fn stop(&self, reference: &str) -> Result<SessionRecordView, String> {
        let mut processes = lock(&self.processes);
        let at = processes
            .iter()
            .position(|(held, _)| held == reference)
            .ok_or("the app does not hold this session's process")?;
        processes[at].1.stop()?;
        processes.remove(at);
        drop(processes);
        let mut records = lock(&self.records);
        let record = records
            .iter_mut()
            .find(|record| record.reference == reference)
            .ok_or("no session of the app has this reference")?;
        record.state = SessionState::Stopped;
        let view = record.view();
        self.save(&records);
        Ok(view)
    }

    /// The sessions the app opened, newest first, at most twenty.
    fn list(&self) -> Vec<SessionRecordView> {
        self.refresh()
            .iter()
            .rev()
            .take(20)
            .map(Record::view)
            .collect()
    }

    /// The idea, then, with «Let's discuss it», the deepening session on it: in the host app when there is one, else in
    /// the system's terminal. The same words in the same project a moment ago answer the issue they made.
    fn leave(
        &self,
        project: &str,
        text: &str,
        discuss: bool,
        confirm: &dyn Confirm,
        catalog: &Catalog,
    ) -> Result<IdeaView, String> {
        let _one = lock(&self.opening);
        self.leave_in(project, None, text, discuss, confirm, catalog)
    }

    /// [`Self::leave`] in a project the app may have just made, `made`, for a caller that holds the opening: its folder
    /// is made known to the host app before the session opens there.
    fn leave_in(
        &self,
        project: &str,
        made: Option<&Made>,
        text: &str,
        discuss: bool,
        confirm: &dyn Confirm,
        catalog: &Catalog,
    ) -> Result<IdeaView, String> {
        {
            let mut recent = lock(&self.recent);
            recent.retain(|left| left.at.elapsed() < SAME_IDEA);
            if let Some(left) = recent
                .iter()
                .find(|left| left.project == project && left.text == text)
            {
                return Ok(IdeaView {
                    again: true,
                    ..left.view.clone()
                });
            }
        }
        let (left, warning) = match self.machine.idea(project, made, text) {
            Ok(left) => {
                let warning = left.field_warning.clone();
                (left, warning)
            }
            Err(IdeaError::After {
                number,
                reason,
                folder,
            }) => (
                Left {
                    number,
                    title: regia_runtime::idea::title_of(text).unwrap_or_default(),
                    parent: 0,
                    url: None,
                    field_warning: None,
                    folder,
                },
                Some(reason),
            ),
            Err(error) => return Err(error.to_string()),
        };
        let mut view = IdeaView {
            number: left.number,
            title: line(&left.title),
            url: left.url.as_deref().map(crate::ipc::address),
            again: false,
            warning: warning.as_deref().map(line),
            session: None,
            session_error: None,
        };
        if discuss {
            let opened = self.deepen(&left, project, made.is_some(), confirm, catalog);
            match opened {
                Ok(record) => view.session = Some(record),
                Err(error) => view.session_error = Some(line(&error)),
            }
        }
        lock(&self.recent).push(Recent {
            project: project.to_owned(),
            text: text.to_owned(),
            at: Instant::now(),
            view: view.clone(),
            folder: left.folder,
        });
        Ok(view)
    }

    /// The deepening session on an idea just left: a conversation, so the host app first, and the terminal when the
    /// host is not there or cannot take it before any effect; the terminal's record says why. The folder of a `new`
    /// project is none of the host's workspaces yet: it is added first.
    fn deepen(
        &self,
        left: &Left,
        project: &str,
        new: bool,
        confirm: &dyn Confirm,
        catalog: &Catalog,
    ) -> Result<SessionRecordView, String> {
        let open = |mode, because| {
            let opening = Opening {
                number: left.number,
                title: &left.title,
                project: Some(project),
                folder: left.folder.as_deref(),
                mode,
                purpose: Purpose::Deepen,
                because,
            };
            self.open(opening, confirm, catalog)
        };
        let mut because = None;
        if self.host {
            let added = match (new, left.folder.as_deref()) {
                (true, Some(folder)) => self.machine.add_to_host(Path::new(folder)),
                _ => Ok(()),
            };
            let refused = match added.map(|()| open(SessionMode::Host, None)) {
                Ok(Ok(record)) => return Ok(record),
                // Something may have started in the host: never a second session in the terminal.
                Ok(Err(refused)) if !refused.before => return Err(refused.text),
                Ok(Err(refused)) => refused.text,
                Err(reason) => reason,
            };
            because = Some(catalog.message_with("session-host-refused", "reason", &line(&refused)));
        }
        open(SessionMode::Terminal, because.clone()).map_err(|refused| match because {
            Some(because) => format!("{because} {}", refused.text),
            None => refused.text,
        })
    }
}

/// What a session is for, by the task's status: an idea in the Inbox gets the deep-dive, a conversation (the session
/// «Let's discuss it» opens, and a retry of it); any other task gets the work.
fn purpose_of(status: Option<Status>) -> Purpose {
    if status == Some(Status::Inbox) {
        Purpose::Deepen
    } else {
        Purpose::Work
    }
}

/// Why an opening did not happen, and whether nothing had started yet: then the terminal may take a deep-dive the host
/// could not. It is the launch's own [`LaunchError::before_effect`], never the words of a message.
#[derive(Debug)]
struct Refused {
    text: String,
    before: bool,
}

impl From<String> for Refused {
    fn from(text: String) -> Refused {
        Refused { text, before: true }
    }
}

impl From<LaunchError> for Refused {
    fn from(error: LaunchError) -> Refused {
        Refused {
            before: error.before_effect(),
            text: error.to_string(),
        }
    }
}

/// An entry as the webview shows it: normalized, capped.
fn shown(kind: EntryKind, text: &str) -> SessionEntryView {
    let normalized = normalize_document(text);
    let mut text = normalized.text;
    let mut truncated = normalized.truncated;
    if text.len() > ENTRY_BYTES {
        let mut end = ENTRY_BYTES;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        truncated = true;
    }
    SessionEntryView {
        kind: kind.id().to_owned(),
        text,
        truncated,
    }
}

/// An issue number as the webview may send it: from 1.
fn number(task_ref: u32) -> Result<u64, String> {
    (task_ref > 0)
        .then_some(u64::from(task_ref))
        .ok_or_else(|| "not an issue number".to_owned())
}

/// A reference as the core gives one: the task, the second, and a counter.
fn reference(session_ref: &str) -> Result<&str, String> {
    let valid = !session_ref.is_empty()
        && session_ref.len() <= 40
        && session_ref
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'-' || byte == b'T');
    valid
        .then_some(session_ref)
        .ok_or_else(|| "not a session's reference".to_owned())
}

/// A project's id as the registry writes one.
fn checked_project(project: &str) -> Result<&str, String> {
    Label::parse(project)
        .map(|_| project)
        .map_err(|_| "not a project's id".to_owned())
}

fn confirm_of<R: Runtime>(sessions: &Sessions, app: AppHandle<R>) -> Arc<dyn Confirm> {
    sessions
        .confirm
        .clone()
        .unwrap_or_else(|| Arc::new(Native { app }))
}

/// The session screen of task `task_ref`. Off the main thread: the tracker takes seconds.
#[tauri::command(async, rename_all = "snake_case")]
pub fn get_session(
    sessions: State<'_, Sessions>,
    store: State<'_, Store>,
    task_ref: u32,
) -> Result<SessionView, String> {
    sessions.view(number(task_ref)?, &Catalog::new(store.load().speaks()))
}

/// A session on task `task_ref` in `mode` (threat model §3.4): the core reads the task again, refuses one a worker is
/// at work on, takes the folder from the registry and composes the prompt. With no interface it asks the native
/// confirmation first: the agent runs with its permissions bypassed.
#[tauri::command(async, rename_all = "snake_case")]
pub fn open_session<R: Runtime>(
    app: AppHandle<R>,
    sessions: State<'_, Sessions>,
    store: State<'_, Store>,
    programs: State<'_, crate::programs::Programs>,
    task_ref: u32,
    mode: SessionMode,
) -> Result<SessionRecordView, String> {
    // An agent replaced since the last question is asked about first (threat model T06).
    programs.before_gesture(
        programs.confirm_of(&app).as_ref(),
        &Catalog::new(store.load().speaks()),
    );
    let confirm = confirm_of(&sessions, app);
    sessions.open_task(
        number(task_ref)?,
        mode,
        confirm.as_ref(),
        &Catalog::new(store.load().speaks()),
    )
}

/// A page of the log or the transcript of the session `session_ref`, from line `cursor`: normalized text.
#[tauri::command(async, rename_all = "snake_case")]
pub fn get_session_transcript(
    sessions: State<'_, Sessions>,
    session_ref: String,
    source: TranscriptSource,
    cursor: u64,
) -> Result<SessionPage, String> {
    sessions.page(reference(&session_ref)?, source, cursor)
}

/// Stops the session `session_ref`, which the app holds: its process and what it started.
#[tauri::command(async, rename_all = "snake_case")]
pub fn stop_session(
    sessions: State<'_, Sessions>,
    session_ref: String,
) -> Result<SessionRecordView, String> {
    sessions.stop(reference(&session_ref)?)
}

/// The sessions the app opened, newest first: references only.
#[tauri::command(async, rename_all = "snake_case")]
pub fn list_sessions(sessions: State<'_, Sessions>) -> Vec<SessionRecordView> {
    sessions.list()
}

/// The owner's idea in project `project_id`, as `text`; with `discuss`, the session on it after the issue.
#[tauri::command(async, rename_all = "snake_case")]
pub fn leave_idea<R: Runtime>(
    app: AppHandle<R>,
    sessions: State<'_, Sessions>,
    store: State<'_, Store>,
    project_id: String,
    text: String,
    discuss: bool,
) -> Result<IdeaView, String> {
    if text.len() > regia_runtime::idea::MAX_IDEA_BYTES {
        return Err(IdeaError::TooLong.to_string());
    }
    let confirm = confirm_of(&sessions, app);
    sessions.leave(
        checked_project(&project_id)?,
        &text,
        discuss,
        confirm.as_ref(),
        &Catalog::new(store.load().speaks()),
    )
}

/// The end of work of the regia's workers in the host app (#478, R06): a reading a minute while the app runs, where the
/// host is; the setting is read at each one, and a new one starts the memory of what was seen again.
#[cfg(not(feature = "smoke"))]
pub fn watch_end_of_work<R: Runtime>(app: AppHandle<R>) {
    use tauri::Manager as _;
    std::thread::spawn(move || {
        let mut memory = regia_runtime::session::EndMemory::default();
        loop {
            std::thread::sleep(Duration::from_secs(60));
            if !app.state::<Sessions>().host_installed() {
                continue;
            }
            let setting = end_of_work(app.state::<Store>().load().host_tabs);
            if let Err(error) = regia_runtime::session::end_of_work(setting, &mut memory) {
                eprintln!("sessions: the end of work was not read: {error}");
            }
        }
    });
}

/// The setting as the host's end of work names it.
pub fn end_of_work(tabs: crate::settings::HostTabs) -> regia_runtime::session::EndOfWork {
    match tabs {
        crate::settings::HostTabs::KeepOpen => regia_runtime::session::EndOfWork::KeepOpen,
        crate::settings::HostTabs::Close => regia_runtime::session::EndOfWork::Close,
    }
}

#[cfg(test)]
pub(crate) mod tests;
