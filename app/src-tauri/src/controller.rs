//! The controller in the app (#481, F38 of the dossier's plan; ADR 0002): off until the owner consents, then on a
//! thread of the app, as `controller run` runs it in a terminal (`regia_runtime::console`).
//!
//! - **Off by default** (D1 of the threat model). A fresh install has no `controller.toml`, and nothing runs at any
//!   hour. The first start shows the workers' permission mode in plain words and asks for a consent, kept with the
//!   mode it was given for: another mode asks again, and the app's start never turns the controller on without it.
//! - **One controller across the processes** (R07, F137–F139). The resident takes the lock before anything else;
//!   another holder's lock stops it before any round, and the console names the holder. The app never retries by
//!   itself.
//! - **Pause** asks the resident to stop between two rounds, and it releases the lock; **resume** starts a new
//!   resident, which takes the lock under the same rule. While paused no resident exists, so no round runs.
//! - **One round** runs a resident of a single round, when the controller is not on.
//! - **The agent** is the resident's own, set when it is made (#954): each start, resume, round and app's start makes
//!   a new one, which reads the settings then and never again. The status says which one is at work, from the resident
//!   and not from the settings, which may name another by now.
//! - **The journal** keeps what the owner did, appended and never rewritten (#439/D14): each action with its time and
//!   how it ended.
//! - **The native confirmation** (§3.8, V26) asks before anything starts at the webview's request. The tray's menu is
//!   a native gesture already: it pauses and resumes without asking again.

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use regia_i18n::Catalog;
use regia_runtime::console::{
    self as rt, AgentSettings, Console, Exit, Notice, ResidentSpec, StepAgent, WORKER_PERMISSIONS,
    Wiring,
};
use serde::{Deserialize, Serialize};

/// The owner's choices, in the configuration folder beside `interface.toml`.
pub const FILE: &str = "controller.toml";
/// The owner's actions, one JSON line each, beside it.
pub const JOURNAL: &str = "console-journal.jsonl";
/// The actions the console shows, the newest.
const JOURNAL_KEPT: usize = 200;
/// How long «Quit» waits for a round under way before the app exits; the lock of a round that did not end
/// expires after its TTL (600 s), as a resident that dies does.
const QUIT_WAIT: Duration = Duration::from_secs(15);

/// What the owner asked the controller to be.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Desired {
    #[default]
    Off,
    On,
    Paused,
}

/// The owner's consent to the workers' permission mode, and the mode it was given for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Consent {
    pub at: String,
    pub mode: String,
}

/// `controller.toml`. A file that does not read is the default: off, no consent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub desired: Desired,
    pub consent: Option<Consent>,
    /// The first close of the window said what closing does.
    pub close_told: bool,
}

/// The minutes between two rounds, as the format of the controller sets them.
pub fn minutes() -> u64 {
    let seconds = rt::format_word("controller", "resident.interval_s")
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(900.0);
    (seconds / 60.0).round() as u64
}

/// The permission mode of the workers, as the consent keeps it: each service and its flag.
pub fn mode() -> String {
    WORKER_PERMISSIONS
        .iter()
        .map(|(service, flag)| format!("{service} {flag}"))
        .collect::<Vec<_>>()
        .join("; ")
}

/// What the owner did, as the journal keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Start,
    Pause,
    Resume,
    Stop,
    Round,
    Quit,
}

/// How an action ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Done,
    /// The native confirmation was declined, or closed.
    NotConfirmed,
    /// Another controller holds the lock: nothing started.
    Blocked,
    /// It could not run now: the controller was not in a state that allows it.
    NotNow,
    Failed,
}

/// A line of the journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub t: String,
    pub action: Action,
    pub outcome: Outcome,
    /// The holder of a lock, or an error, as it was.
    pub detail: Option<String>,
    /// The consent was given with this action.
    #[serde(default)]
    pub consent: bool,
}

/// The state the console shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Off,
    On,
    Paused,
    /// On, but another controller holds the lock: nothing runs here.
    Blocked,
    /// On, but its resident ended with an error.
    Failed,
}

/// Why the last resident ended without being asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Another(Option<String>),
    LockLost(String),
    Failed(String),
}

/// What the console reads of the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub state: State,
    /// A resident of a single round is running.
    pub round: bool,
    /// A resident was asked to stop and finishes its round.
    pub stopping: bool,
    /// The agent of the resident at work, the one it started with; `None` when none is, a round asked for and a round
    /// that ends before a stop included.
    pub agent: Option<StepAgent>,
    pub consent: Option<Consent>,
    pub ended: Option<Ended>,
    /// The resident's own problem: its log or state file not written.
    pub problem: Option<String>,
    pub desired: Desired,
}

/// The native questions of the controller (§3.8). The real one is a system dialog; the tests answer by themselves.
pub trait Confirm: Send + Sync {
    /// Whether the owner says yes to `text`.
    fn confirm(&self, title: &str, text: &str) -> bool;
    /// Tells the owner `text`, with only an OK.
    fn tell(&self, title: &str, text: &str);
}

/// How the host makes a resident and reads the agents' settings: the machine's, a smoke run's, a test's.
pub trait Engine: Send + Sync {
    /// The state folder.
    fn folder(&self) -> Result<PathBuf, String>;
    /// A resident's spec for `rounds` rounds.
    fn spec(
        &self,
        folder: PathBuf,
        rounds: u64,
        stop: Arc<AtomicBool>,
        console: Arc<dyn Console>,
    ) -> ResidentSpec;
    fn settings(&self) -> Result<AgentSettings, String>;
    /// The state's store, on the engine's clock.
    fn store(&self, folder: &std::path::Path) -> Result<rt::Store, String> {
        rt::Store::at(folder).map_err(|error| error.to_string())
    }
}

/// The machine's engine: the state folder of the environment, the agents' settings, and the resident of
/// `controller run` (`Wiring::Live`), or the one that starts nothing (`Wiring::Dry`, a smoke run's).
pub struct Machine {
    pub wiring: Wiring,
}

impl Engine for Machine {
    fn folder(&self) -> Result<PathBuf, String> {
        rt::state_folder()
    }

    fn spec(
        &self,
        folder: PathBuf,
        rounds: u64,
        stop: Arc<AtomicBool>,
        console: Arc<dyn Console>,
    ) -> ResidentSpec {
        let mut spec = ResidentSpec::new(folder, self.wiring, stop, console);
        spec.rounds = rounds;
        if self.wiring == Wiring::Dry {
            // A run that starts nothing reads no tracker either: an idle precheck at every round.
            spec.home = None;
            spec.precheck = Some(Arc::new(rt::IdlePrecheck));
            spec.folders = Some(Arc::new(rt::NoFolders));
        }
        spec
    }

    fn settings(&self) -> Result<AgentSettings, String> {
        rt::agent_settings()
    }
}

/// The resident's notices: the rounds are in its log, so only a log or a state file it could not write is kept.
#[derive(Default)]
struct Notices {
    problem: Mutex<Option<String>>,
}

impl Console for Notices {
    fn notice(&self, notice: &Notice) {
        let problem = match notice {
            Notice::LogNotWritten(error) | Notice::StatusNotWritten(error) => Some(error.clone()),
            _ => return,
        };
        if let Ok(mut kept) = self.problem.lock() {
            *kept = problem;
        }
    }
}

/// A resident on its thread.
struct Running {
    round: bool,
    /// What it starts its steps with, whatever the settings say after its start.
    agent: StepAgent,
    stop: Arc<AtomicBool>,
    handle: JoinHandle<Exit>,
}

struct Inner {
    prefs: Prefs,
    running: Option<Running>,
    /// A resident asked to stop that may still finish its round.
    stopping: Option<Running>,
    ended: Option<Ended>,
    journal: Vec<Entry>,
}

/// The controller of the app, managed by Tauri.
pub struct ControllerHost {
    engine: Arc<dyn Engine>,
    /// Where `controller.toml` and the journal are: `None` keeps them in memory only.
    dir: Option<PathBuf>,
    now: Arc<dyn Fn() -> String + Send + Sync>,
    /// In place of the native dialog: a smoke run's, which says no, or a test's.
    confirm: Option<Arc<dyn Confirm>>,
    notices: Arc<Notices>,
    inner: Mutex<Inner>,
}

/// The system's clock, to the second, in UTC.
fn utc_now() -> String {
    jiff::Timestamp::now()
        .strftime("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

fn read_prefs(dir: Option<&PathBuf>) -> Prefs {
    dir.and_then(|dir| fs::read_to_string(dir.join(FILE)).ok())
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default()
}

fn read_journal(dir: Option<&PathBuf>) -> Vec<Entry> {
    let Some(text) = dir.and_then(|dir| fs::read_to_string(dir.join(JOURNAL)).ok()) else {
        return Vec::new();
    };
    let mut entries: Vec<Entry> = text
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let extra = entries.len().saturating_sub(JOURNAL_KEPT);
    entries.drain(..extra);
    entries
}

impl ControllerHost {
    pub fn new(engine: Arc<dyn Engine>, dir: Option<PathBuf>) -> ControllerHost {
        let inner = Inner {
            prefs: read_prefs(dir.as_ref()),
            running: None,
            stopping: None,
            ended: None,
            journal: read_journal(dir.as_ref()),
        };
        ControllerHost {
            engine,
            dir,
            now: Arc::new(utc_now),
            confirm: None,
            notices: Arc::default(),
            inner: Mutex::new(inner),
        }
    }

    /// The questions answered by `confirm` instead of a native dialog.
    #[cfg(any(test, feature = "smoke"))]
    pub fn with_confirm(mut self, confirm: Arc<dyn Confirm>) -> ControllerHost {
        self.confirm = Some(confirm);
        self
    }

    /// The state folder.
    pub fn folder(&self) -> Result<PathBuf, String> {
        self.engine.folder()
    }

    /// The state's store, on the engine's clock.
    pub fn store(&self, folder: &std::path::Path) -> Result<rt::Store, String> {
        self.engine.store(folder)
    }

    pub fn settings(&self) -> Result<AgentSettings, String> {
        self.engine.settings()
    }

    /// The questions' answerer this host was given, in place of the caller's native dialog.
    pub fn confirm_override(&self) -> Option<Arc<dyn Confirm>> {
        self.confirm.clone()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn save(&self, prefs: &Prefs) -> Result<(), String> {
        let Some(dir) = &self.dir else { return Ok(()) };
        let text = toml::to_string(prefs).map_err(|error| error.to_string())?;
        fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        let partial = dir.join(format!("{FILE}.partial"));
        fs::write(&partial, text)
            .and_then(|()| fs::rename(&partial, dir.join(FILE)))
            .map_err(|error| format!("{}: {error}", dir.join(FILE).display()))
    }

    fn record(
        &self,
        inner: &mut Inner,
        action: Action,
        outcome: Outcome,
        detail: Option<String>,
        consent: bool,
    ) {
        let entry = Entry {
            t: (self.now)(),
            action,
            outcome,
            detail,
            consent,
        };
        if let Some(dir) = &self.dir {
            let line = serde_json::to_string(&entry).unwrap_or_default();
            let appended = fs::create_dir_all(dir)
                .and_then(|()| {
                    fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(dir.join(JOURNAL))
                })
                .and_then(|mut file| writeln!(file, "{line}"));
            if let Err(error) = appended {
                eprintln!("console: the journal was not written: {error}");
            }
        }
        inner.journal.push(entry);
        let extra = inner.journal.len().saturating_sub(JOURNAL_KEPT);
        inner.journal.drain(..extra);
    }

    /// Joins the residents that ended by themselves, and keeps why a continuous one ended.
    fn reap(inner: &mut Inner) {
        if inner
            .stopping
            .as_ref()
            .is_some_and(|running| running.handle.is_finished())
            && let Some(stopped) = inner.stopping.take()
        {
            let _ = stopped.handle.join();
        }
        if inner
            .running
            .as_ref()
            .is_some_and(|running| running.handle.is_finished())
        {
            let Some(ended) = inner.running.take() else {
                return;
            };
            let exit = ended
                .handle
                .join()
                .unwrap_or_else(|_| Exit::Failed("the controller's thread panicked".to_owned()));
            inner.ended = match exit {
                Exit::Done | Exit::Stopped => None,
                Exit::AnotherController { holder } => Some(Ended::Another(holder)),
                Exit::LockLost(error) => Some(Ended::LockLost(error)),
                Exit::BadConfig(bad) => Some(Ended::Failed(format!("{bad:?}"))),
                Exit::Failed(error) => Some(Ended::Failed(error)),
            };
        }
    }

    fn consented(prefs: &Prefs) -> bool {
        prefs
            .consent
            .as_ref()
            .is_some_and(|consent| consent.mode == mode())
    }

    pub fn status(&self) -> Status {
        let mut inner = self.lock();
        Self::reap(&mut inner);
        let running = inner.running.as_ref().map(|running| running.round);
        let state = match (inner.prefs.desired, running) {
            (_, Some(false)) => State::On,
            (Desired::On, _) => match inner.ended {
                Some(Ended::Another(_)) => State::Blocked,
                Some(_) => State::Failed,
                None => State::Off,
            },
            (Desired::Paused, _) => State::Paused,
            (Desired::Off, _) => State::Off,
        };
        let consent = inner
            .prefs
            .consent
            .clone()
            .filter(|consent| consent.mode == mode());
        let problem = self
            .notices
            .problem
            .lock()
            .ok()
            .and_then(|kept| kept.clone());
        let agent = inner.running.as_ref().or(inner.stopping.as_ref());
        Status {
            state,
            round: running == Some(true),
            stopping: inner.stopping.is_some(),
            agent: agent.map(|resident| resident.agent.clone()),
            consent,
            ended: inner.ended.clone(),
            problem,
            desired: inner.prefs.desired,
        }
    }

    pub fn journal(&self) -> Vec<Entry> {
        self.lock().journal.clone()
    }

    /// The question of a start, a resume or a round: what it does, the permission mode in plain words and its flags,
    /// and, the first time, that the yes is the consent.
    fn question(&self, action: Action, first: bool, catalog: &Catalog) -> String {
        let what = match action {
            Action::Resume => catalog.message("console-confirm-resume"),
            Action::Round => catalog.message("console-confirm-round"),
            _ => catalog.message_with("console-confirm-start", "minutes", &minutes().to_string()),
        };
        let mut text = vec![
            what,
            catalog.message("console-permission-mode"),
            catalog.message_with("console-permission-flags", "flags", &mode()),
        ];
        if first {
            text.push(catalog.message("console-consent-first"));
        }
        text.join("\n\n")
    }

    /// Asks `confirm` and keeps the consent on a yes; `None` asks nothing, as the tray's own gesture. Whether to go on.
    fn ask(
        &self,
        inner: &mut Inner,
        action: Action,
        confirm: Option<&dyn Confirm>,
        catalog: &Catalog,
    ) -> Result<bool, String> {
        let first = !Self::consented(&inner.prefs);
        let Some(confirm) = confirm else {
            return Ok(!first);
        };
        let title = catalog.message("console-confirm-title");
        if !confirm.confirm(&title, &self.question(action, first, catalog)) {
            self.record(inner, action, Outcome::NotConfirmed, None, false);
            return Ok(false);
        }
        if first {
            inner.prefs.consent = Some(Consent {
                at: (self.now)(),
                mode: mode(),
            });
            self.save(&inner.prefs)?;
        }
        Ok(true)
    }

    /// Starts a resident of `rounds` rounds, unless another controller holds the lock. Whether it started.
    fn launch(
        &self,
        inner: &mut Inner,
        action: Action,
        rounds: u64,
        consent: bool,
    ) -> Result<bool, String> {
        if let Some(stopped) = inner.stopping.take() {
            // A resident asked to stop releases the lock at its round's end: wait for it, or the new one would
            // find this app's own lock.
            let _ = stopped.handle.join();
        }
        inner.ended = None;
        let folder = self.engine.folder()?;
        let store = self.engine.store(&folder)?;
        if let Some(holder) = rt::controller_holder(&store) {
            inner.ended = Some(Ended::Another(Some(holder.clone())));
            self.record(inner, action, Outcome::Blocked, Some(holder), consent);
            return Ok(false);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let spec = self
            .engine
            .spec(folder, rounds, Arc::clone(&stop), self.notices.clone());
        let resident = rt::resident(spec, self.engine.settings()?);
        let mut resident = match resident {
            Ok(resident) => resident,
            Err(error) => {
                inner.ended = Some(Ended::Failed(error.clone()));
                self.record(inner, action, Outcome::Failed, Some(error), consent);
                return Ok(false);
            }
        };
        let agent = rt::resident_agent(&resident);
        let handle = std::thread::Builder::new()
            .name("controller".to_owned())
            .spawn(move || resident.run())
            .map_err(|error| error.to_string())?;
        inner.running = Some(Running {
            round: rounds == 1,
            agent,
            stop,
            handle,
        });
        self.record(inner, action, Outcome::Done, None, consent);
        Ok(true)
    }

    /// Asks the running resident to stop at its round's end; it releases the lock then.
    fn halt(inner: &mut Inner) {
        if let Some(running) = inner.running.take() {
            running.stop.store(true, Ordering::SeqCst);
            inner.stopping = Some(running);
        }
    }

    /// Turns the controller on: the native confirmation, the consent the first time, then a resident for ever.
    pub fn start(&self, confirm: &dyn Confirm, catalog: &Catalog) -> Result<Status, String> {
        {
            let mut inner = self.lock();
            Self::reap(&mut inner);
            if inner.running.is_some() {
                self.record(&mut inner, Action::Start, Outcome::NotNow, None, false);
            } else {
                let first = !Self::consented(&inner.prefs);
                if self.ask(&mut inner, Action::Start, Some(confirm), catalog)? {
                    inner.prefs.desired = Desired::On;
                    self.save(&inner.prefs)?;
                    self.launch(&mut inner, Action::Start, 0, first)?;
                }
            }
        }
        Ok(self.status())
    }

    /// Pauses: no new round, the lock released at the current round's end.
    pub fn pause(&self) -> Result<Status, String> {
        {
            let mut inner = self.lock();
            Self::reap(&mut inner);
            if inner.prefs.desired == Desired::On {
                Self::halt(&mut inner);
                inner.ended = None;
                inner.prefs.desired = Desired::Paused;
                self.save(&inner.prefs)?;
                self.record(&mut inner, Action::Pause, Outcome::Done, None, false);
            } else {
                self.record(&mut inner, Action::Pause, Outcome::NotNow, None, false);
            }
        }
        Ok(self.status())
    }

    /// Resumes a paused controller, or retries one another controller blocked: a new resident under the lock's rule.
    /// From the webview `confirm` asks first; from the tray it is `None`.
    pub fn resume(
        &self,
        confirm: Option<&dyn Confirm>,
        catalog: &Catalog,
    ) -> Result<Status, String> {
        {
            let mut inner = self.lock();
            Self::reap(&mut inner);
            let resumable = matches!(inner.prefs.desired, Desired::Paused | Desired::On)
                && inner.running.is_none();
            if !resumable {
                self.record(&mut inner, Action::Resume, Outcome::NotNow, None, false);
            } else if !Self::consented(&inner.prefs) && confirm.is_none() {
                self.record(
                    &mut inner,
                    Action::Resume,
                    Outcome::NotConfirmed,
                    None,
                    false,
                );
            } else {
                let first = !Self::consented(&inner.prefs);
                if self.ask(&mut inner, Action::Resume, confirm, catalog)? {
                    inner.prefs.desired = Desired::On;
                    self.save(&inner.prefs)?;
                    self.launch(&mut inner, Action::Resume, 0, first)?;
                }
            }
        }
        Ok(self.status())
    }

    /// Turns the controller off: no new round, the lock released at the current round's end.
    pub fn stop(&self) -> Result<Status, String> {
        {
            let mut inner = self.lock();
            Self::reap(&mut inner);
            Self::halt(&mut inner);
            inner.ended = None;
            inner.prefs.desired = Desired::Off;
            self.save(&inner.prefs)?;
            self.record(&mut inner, Action::Stop, Outcome::Done, None, false);
        }
        Ok(self.status())
    }

    /// One round now, when the controller is not on: one tick under the lock's rule (R07).
    pub fn round(&self, confirm: &dyn Confirm, catalog: &Catalog) -> Result<Status, String> {
        {
            let mut inner = self.lock();
            Self::reap(&mut inner);
            if inner.running.is_some() {
                self.record(&mut inner, Action::Round, Outcome::NotNow, None, false);
            } else {
                let first = !Self::consented(&inner.prefs);
                if self.ask(&mut inner, Action::Round, Some(confirm), catalog)? {
                    self.launch(&mut inner, Action::Round, 1, first)?;
                }
            }
        }
        Ok(self.status())
    }

    /// «Quit»: the resident stops and releases the lock, waited for at most [`QUIT_WAIT`]. The owner's choice stays,
    /// so the app's next start finds the controller as it was.
    pub fn quit(&self) {
        let mut inner = self.lock();
        Self::reap(&mut inner);
        let was_running = inner.running.is_some();
        Self::halt(&mut inner);
        if was_running {
            self.record(&mut inner, Action::Quit, Outcome::Done, None, false);
        }
        let Some(stopping) = inner.stopping.take() else {
            return;
        };
        drop(inner);
        let deadline = Instant::now() + QUIT_WAIT;
        while !stopping.handle.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        if stopping.handle.is_finished() {
            let _ = stopping.handle.join();
        }
    }

    /// At the app's start, at login too: a controller left on starts again only with a consent to the current
    /// permission mode; without one it is off, and stays off until the owner starts it.
    pub fn boot(&self) -> Result<Status, String> {
        {
            let mut inner = self.lock();
            if inner.prefs.desired == Desired::On {
                if Self::consented(&inner.prefs) {
                    self.launch(&mut inner, Action::Start, 0, false)?;
                } else {
                    inner.prefs.desired = Desired::Off;
                    self.save(&inner.prefs)?;
                }
            }
        }
        Ok(self.status())
    }

    /// Whether closing the window keeps the app in the tray: the controller is on or paused.
    pub fn keeps_running(&self) -> bool {
        self.lock().prefs.desired != Desired::Off
    }

    /// Whether the first close has to be explained, marking it explained.
    pub fn first_close(&self) -> bool {
        let mut inner = self.lock();
        if inner.prefs.close_told {
            return false;
        }
        inner.prefs.close_told = true;
        let prefs = inner.prefs.clone();
        drop(inner);
        if let Err(error) = self.save(&prefs) {
            eprintln!("console: {error}");
        }
        true
    }

    /// Waits until no resident runs, for a test.
    #[cfg(test)]
    pub fn idle(&self, within: Duration) -> bool {
        let deadline = Instant::now() + within;
        while Instant::now() < deadline {
            {
                let mut inner = self.lock();
                Self::reap(&mut inner);
                if inner.running.is_none() && inner.stopping.is_none() {
                    return true;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }
}

/// The system's dialog, from the core, modal on the main window (§3.8), as `update.rs` shows its own: on the main
/// thread, answered to the caller's.
pub struct Native<R: tauri::Runtime> {
    pub app: tauri::AppHandle<R>,
}

impl<R: tauri::Runtime> Native<R> {
    fn show(
        &self,
        title: &str,
        text: &str,
        buttons: rfd::MessageButtons,
    ) -> rfd::MessageDialogResult {
        use tauri::Manager as _;
        let (sent, received) = std::sync::mpsc::channel();
        let window = self.app.get_webview_window("main");
        let (title, text) = (title.to_owned(), text.to_owned());
        let shown = self.app.run_on_main_thread(move || {
            let mut dialog = rfd::AsyncMessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title(title)
                .set_description(text)
                .set_buttons(buttons);
            if let Some(window) = window
                .as_ref()
                .filter(|window| window.is_visible().unwrap_or(false))
            {
                dialog = dialog.set_parent(window);
            }
            let answer = dialog.show();
            std::thread::spawn(move || {
                let _ = sent.send(tauri::async_runtime::block_on(answer));
            });
        });
        if shown.is_err() {
            return rfd::MessageDialogResult::Cancel;
        }
        received.recv().unwrap_or(rfd::MessageDialogResult::Cancel)
    }
}

impl<R: tauri::Runtime> Confirm for Native<R> {
    fn confirm(&self, title: &str, text: &str) -> bool {
        matches!(
            self.show(title, text, rfd::MessageButtons::YesNo),
            rfd::MessageDialogResult::Yes | rfd::MessageDialogResult::Ok
        )
    }

    fn tell(&self, title: &str, text: &str) {
        self.show(title, text, rfd::MessageButtons::Ok);
    }
}

/// A smoke run's answer to the question about its programs: yes, so the fixture's own programs start there, with the
/// check on, and no window opens (`app-smoke`).
#[cfg(feature = "smoke")]
pub struct Agree;

#[cfg(feature = "smoke")]
impl Confirm for Agree {
    fn confirm(&self, _title: &str, _text: &str) -> bool {
        true
    }

    fn tell(&self, _title: &str, _text: &str) {}
}

/// A smoke run's answer: always no, so the controller never starts there (`app-smoke`, no launch before consent).
#[cfg(feature = "smoke")]
pub struct Refuse;

#[cfg(feature = "smoke")]
impl Confirm for Refuse {
    fn confirm(&self, _title: &str, _text: &str) -> bool {
        false
    }

    fn tell(&self, _title: &str, _text: &str) {}
}

#[cfg(test)]
pub mod tests;
