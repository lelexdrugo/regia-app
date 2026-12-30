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
//! - **One at a time** (#958). A resident asked to stop finishes its round first. A start asked for meanwhile, whichever
//!   way, answers at once and waits: that resident's end makes the new one. A stop, a pause or a quit calls it off.
//! - **No wait under the mutex** (#958). The app's main thread asks for the status, and the native dialogs need that
//!   thread: a round that finishes, an answer to come and the reads of a start are all waited for with nothing held.
//! - **The agent** is the resident's own, set when it is made (#954): each start, resume, round and app's start makes
//!   a new one, which reads the settings then and never again. The status says which one is at work, from the resident
//!   and not from the settings, which may name another by now.
//! - **The journal** keeps what the owner did, appended and never rewritten (#439/D14): each action with its time and
//!   how it ended. A start is written once it is known (#961): done when its resident holds the lock, and never before.
//!   Called off by then, it runs no round. A word another version wrote is kept as it is.
//! - **The native confirmation** (§3.8, V26) asks before anything starts at the webview's request. The tray's menu is
//!   a native gesture already: it pauses and resumes without asking again.

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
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
/// How long the window's command waits, off the main thread, to answer how its start ended: the lock takes a moment,
/// unless another program keeps the state busy.
const SETTLE_WAIT: Duration = Duration::from_millis(500);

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
    /// The one round asked for is called off, and the controller stays as it was (#961).
    CancelRound,
    Quit,
    /// A stopped session the owner won't resume is let go: the controller stops waiting for it (#992).
    ReleaseSession,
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
    /// A start the owner called off before its resident was at work: no round ran (#961).
    Cancelled,
    Failed,
}

/// A word of the journal: one this version writes, or another version's, which is kept and shown as it was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Word<T> {
    Known(T),
    Other(String),
}

/// A line of the journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub t: String,
    pub action: Word<Action>,
    pub outcome: Word<Outcome>,
    /// The holder of a lock, or an error, as it was; the session let go, with its project.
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

impl Ended {
    /// How the journal has a start that ended so before its resident was at work.
    fn outcome(&self) -> (Outcome, Option<String>) {
        match self {
            Ended::Another(holder) => (Outcome::Blocked, holder.clone()),
            Ended::LockLost(error) | Ended::Failed(error) => (Outcome::Failed, Some(error.clone())),
        }
    }
}

/// What starts once the round under way ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waiting {
    /// The controller, turned on or resumed.
    Controller,
    /// One round.
    Round,
}

/// What the console reads of the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub state: State,
    /// A resident of a single round is running.
    pub round: bool,
    /// A resident was asked to stop and finishes its round.
    pub stopping: bool,
    /// The start that waits for that round to end.
    pub waiting: Option<Waiting>,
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
    /// Asks it to stop at its round's end, when it releases the lock.
    stop: Arc<AtomicBool>,
    /// The start that made it, until it is known whether it took the lock.
    starting: Option<Coming>,
}

impl Running {
    fn stopping(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
}

/// A resident made: it reads and writes nothing until it runs.
struct Made {
    agent: StepAgent,
    stop: Arc<AtomicBool>,
    /// Runs it. What it is given hears that it holds the lock, and says whether it goes on.
    run: Box<dyn FnOnce(OnLock) -> Exit + Send>,
}

type OnLock = Box<dyn FnOnce() -> bool + Send>;

/// A start on its way: from the owner's gesture until its resident is at work, or it is known that none will be. Once
/// the resident is made, it goes with it ([`Running::starting`]). Whoever takes it out of its place writes how it
/// ended, so the journal has it once.
#[derive(Clone, Copy)]
struct Coming {
    /// Tells it from the next one, once it was called off.
    id: u64,
    action: Action,
    rounds: u64,
    /// The consent is given with it.
    consent: bool,
    /// The owner agreed: only the round under way, if there is one, is left to wait for.
    agreed: bool,
}

struct Inner {
    prefs: Prefs,
    /// The one place for a resident, at work or finishing its round: so there are never two.
    resident: Option<Running>,
    /// The one place for a start on its way: so there are never two.
    coming: Option<Coming>,
    /// The starts so far, for their ids.
    starts: u64,
    /// The action of the last one the owner agreed to.
    last: Option<Action>,
    ended: Option<Ended>,
    journal: Vec<Entry>,
    /// The app is quitting, and waits at most until then: nothing starts any more.
    quitting: Option<Instant>,
    /// The quits asked for and not taken back ([`ControllerHost::stay`]).
    quits: u32,
}

impl Inner {
    fn at_work(&self) -> Option<&Running> {
        self.resident
            .as_ref()
            .filter(|resident| !resident.stopping())
    }

    /// The start on its way, the one of a resident that is not at work yet included.
    fn on_its_way(&self) -> Option<Coming> {
        let made = self.resident.as_ref();
        self.coming.or(made.and_then(|resident| resident.starting))
    }

    /// The start the owner agreed to, not made yet.
    fn agreed(&self) -> Option<Coming> {
        self.coming.filter(|start| start.agreed)
    }

    fn consented(&self) -> bool {
        self.prefs
            .consent
            .as_ref()
            .is_some_and(|consent| consent.mode == mode())
    }

    /// Whether `action` may go on its way: with no resident at work, no other start and no quit; a resume, of a
    /// controller that is paused or was left on.
    fn open_to(&self, action: Action) -> bool {
        self.quitting.is_none()
            && self.coming.is_none()
            && self.at_work().is_none()
            && (action != Action::Resume || self.prefs.desired != Desired::Off)
    }

    /// Puts a start on its way, the owner still to agree.
    fn book(&mut self, action: Action, rounds: u64) -> Coming {
        self.starts += 1;
        let start = Coming {
            id: self.starts,
            action,
            rounds,
            consent: false,
            agreed: false,
        };
        self.coming = Some(start);
        start
    }
}

/// What the host shares with its resident's thread, which at its end gives its place to the start that waits for it.
/// `inner` is held for a moment at a time (#958): never for a round, for an answer or for the reads of a start.
struct Shared {
    engine: Arc<dyn Engine>,
    /// Where `controller.toml` and the journal are: `None` keeps them in memory only.
    dir: Option<PathBuf>,
    now: Arc<dyn Fn() -> String + Send + Sync>,
    notices: Arc<Notices>,
    inner: Mutex<Inner>,
    /// A resident ended, or a start is no longer on its way.
    changed: Condvar,
    /// Hears of a change that no action answers for.
    listener: OnceLock<Box<dyn Fn() + Send + Sync>>,
    quit_wait: Duration,
}

/// The controller of the app, managed by Tauri.
pub struct ControllerHost {
    shared: Arc<Shared>,
    /// In place of the native dialog: a smoke run's, which says no, or a test's.
    confirm: Option<Arc<dyn Confirm>>,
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

impl Shared {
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
            action: Word::Known(action),
            outcome: Word::Known(outcome),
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

    /// The owner's answer to `booked`. A no starts nothing; a yes keeps the consent, `first` when it is the one, and the
    /// choice. The answer to a start called off meanwhile is to nothing any more: the journal has how it ended already.
    fn answer(self: &Arc<Self>, booked: Coming, first: bool, yes: bool) -> Result<(), String> {
        let mut inner = self.lock();
        if inner.coming.is_none_or(|start| start.id != booked.id) {
            return Ok(());
        }
        inner.coming = None;
        if !yes {
            self.record(
                &mut inner,
                booked.action,
                Outcome::NotConfirmed,
                None,
                false,
            );
            self.changed.notify_all();
            return Ok(());
        }
        let mut prefs = inner.prefs.clone();
        if first {
            prefs.consent = Some(Consent {
                at: (self.now)(),
                mode: mode(),
            });
        }
        if booked.action != Action::Round {
            prefs.desired = Desired::On;
        }
        if prefs != inner.prefs {
            if let Err(error) = self.save(&prefs) {
                let detail = Some(error.clone());
                self.record(&mut inner, booked.action, Outcome::Failed, detail, false);
                self.changed.notify_all();
                return Err(error);
            }
            inner.prefs = prefs;
        }
        inner.ended = None;
        inner.last = Some(booked.action);
        inner.coming = Some(Coming {
            consent: first,
            agreed: true,
            ..booked
        });
        let waits = inner.resident.is_some();
        drop(inner);
        if !waits {
            self.make(booked);
        }
        Ok(())
    }

    /// Makes the resident of `start` and puts it to work, unless the start was called off by then. A start that waited
    /// comes here at the end of the round, so the lock and the settings are the ones of that moment. Its line comes when
    /// the resident is at work, or with the reason why none is.
    fn make(self: &Arc<Self>, start: Coming) {
        let made = self.resident(start.rounds);
        let mut inner = self.lock();
        let Some(start) = inner.coming.take_if(|coming| coming.id == start.id) else {
            return;
        };
        match made.and_then(|made| self.put_to_work(made, start)) {
            Ok(running) => inner.resident = Some(running),
            Err(ended) => {
                let (outcome, detail) = ended.outcome();
                inner.ended = Some(ended);
                self.record(&mut inner, start.action, outcome, detail, start.consent);
            }
        }
        self.changed.notify_all();
    }

    /// The resident is at work: its start is done, and it goes on, unless the start was called off by then (#961).
    fn began(&self) -> bool {
        let mut inner = self.lock();
        let start = inner
            .resident
            .as_mut()
            .and_then(|resident| resident.starting.take());
        if let Some(start) = start {
            self.record(&mut inner, start.action, Outcome::Done, None, start.consent);
            self.changed.notify_all();
        }
        start.is_some()
    }

    /// A resident of `rounds` rounds on the settings of now, unless another controller holds the lock.
    fn resident(&self, rounds: u64) -> Result<Made, Ended> {
        let folder = self.engine.folder().map_err(Ended::Failed)?;
        let store = self.engine.store(&folder).map_err(Ended::Failed)?;
        // A state that does not say whose the lock is refuses nothing here: the resident asks for the lock itself, and
        // waits for the answer (#980).
        if let rt::ControllerHolder::Held(holder) = rt::controller_holder(&store) {
            return Err(Ended::Another(holder));
        }
        let settings = self.engine.settings().map_err(Ended::Failed)?;
        let stop = Arc::new(AtomicBool::new(false));
        let spec = self
            .engine
            .spec(folder, rounds, Arc::clone(&stop), self.notices.clone());
        let resident = rt::resident(spec, settings).map_err(Ended::Failed)?;
        Ok(Made {
            agent: rt::resident_agent(&resident),
            stop,
            run: Box::new(move |on_lock| resident.with_on_lock(on_lock).run()),
        })
    }

    fn put_to_work(self: &Arc<Self>, made: Made, start: Coming) -> Result<Running, Ended> {
        let (shared, stop, run) = (Arc::clone(self), Arc::clone(&made.stop), made.run);
        std::thread::Builder::new()
            .name("controller".to_owned())
            .spawn(move || {
                // It looks at the flag only after a round: one asked to stop before it was at work runs none.
                let exit = if stop.load(Ordering::SeqCst) {
                    Exit::Stopped
                } else {
                    let host = Arc::clone(&shared);
                    let on_lock: OnLock = Box::new(move || host.began());
                    let run = std::panic::AssertUnwindSafe(move || run(on_lock));
                    std::panic::catch_unwind(run).unwrap_or_else(|_| {
                        Exit::Failed("the controller's thread panicked".to_owned())
                    })
                };
                shared.over(exit);
            })
            .map_err(|error| Ended::Failed(error.to_string()))?;
        Ok(Running {
            round: start.rounds == 1,
            agent: made.agent,
            stop: made.stop,
            starting: Some(start),
        })
    }

    /// The end of the resident, on its own thread, the lock released: keeps why when nobody asked for it, and gives its
    /// place to the start that waited for it. One that was never at work ends its own start so too.
    fn over(self: &Arc<Self>, exit: Exit) {
        let next = {
            let mut inner = self.lock();
            let resident = inner.resident.take();
            let asked = resident.as_ref().is_some_and(Running::stopping);
            if !asked {
                inner.ended = match exit {
                    Exit::Done | Exit::Stopped => None,
                    Exit::AnotherController { holder } => Some(Ended::Another(holder)),
                    Exit::LockLost(error) => Some(Ended::LockLost(error)),
                    Exit::BadConfig(bad) => Some(Ended::Failed(format!("{bad:?}"))),
                    Exit::Failed(error) => Some(Ended::Failed(error)),
                };
            }
            if let Some(start) = resident.and_then(|resident| resident.starting) {
                let (outcome, detail) = inner
                    .ended
                    .as_ref()
                    .map_or((Outcome::Done, None), Ended::outcome);
                self.record(&mut inner, start.action, outcome, detail, start.consent);
            }
            inner.agreed()
        };
        if let Some(start) = next {
            self.make(start);
        }
        self.changed.notify_all();
        if let Some(listener) = self.listener.get() {
            listener();
        }
    }

    /// Nothing new from here on: calls off the start on its way, the one of a resident not at work yet included, and asks
    /// the resident to stop at its round's end, when it releases the lock.
    fn halt(&self, inner: &mut Inner) {
        let made = inner
            .resident
            .as_mut()
            .and_then(|resident| resident.starting.take());
        if let Some(start) = inner.coming.take().or(made) {
            self.record(inner, start.action, Outcome::Cancelled, None, start.consent);
        }
        if let Some(resident) = &inner.resident {
            resident.stop.store(true, Ordering::SeqCst);
        }
        self.changed.notify_all();
    }

    /// Waits, for [`SETTLE_WAIT`] at most and with nothing held, until it is known how the start just made ended. One that
    /// waits for a round has no resident of its own yet, and is not waited for.
    fn settle(&self) {
        let _ = self
            .changed
            .wait_timeout_while(self.lock(), SETTLE_WAIT, |inner| {
                inner
                    .at_work()
                    .is_some_and(|resident| resident.starting.is_some())
            });
    }

    /// Stops what runs and what waits, whatever becomes of the file, and keeps `desired` as the owner's choice.
    fn lessen(&self, inner: &mut Inner, action: Action, desired: Desired) -> Result<(), String> {
        self.halt(inner);
        inner.ended = None;
        inner.prefs.desired = desired;
        let saved = self.save(&inner.prefs);
        let outcome = saved.as_ref().map_or(Outcome::Failed, |()| Outcome::Done);
        self.record(inner, action, outcome, saved.clone().err(), false);
        saved
    }
}

impl ControllerHost {
    pub fn new(engine: Arc<dyn Engine>, dir: Option<PathBuf>) -> ControllerHost {
        let inner = Inner {
            prefs: read_prefs(dir.as_ref()),
            resident: None,
            coming: None,
            starts: 0,
            last: None,
            ended: None,
            journal: read_journal(dir.as_ref()),
            quitting: None,
            quits: 0,
        };
        ControllerHost {
            shared: Arc::new(Shared {
                engine,
                dir,
                now: Arc::new(utc_now),
                notices: Arc::default(),
                inner: Mutex::new(inner),
                changed: Condvar::new(),
                listener: OnceLock::new(),
                quit_wait: QUIT_WAIT,
            }),
            confirm: None,
        }
    }

    /// The questions answered by `confirm` instead of a native dialog.
    #[cfg(any(test, feature = "smoke"))]
    pub fn with_confirm(mut self, confirm: Arc<dyn Confirm>) -> ControllerHost {
        self.confirm = Some(confirm);
        self
    }

    /// Calls `listener` whenever the state changes with no action to answer for it: a resident that ended, and with it
    /// the start that waited for its end. Off the main thread, with nothing held; the first listener stays.
    pub fn on_change(&self, listener: impl Fn() + Send + Sync + 'static) {
        let _ = self.shared.listener.set(Box::new(listener));
    }

    /// The state folder.
    pub fn folder(&self) -> Result<PathBuf, String> {
        self.shared.engine.folder()
    }

    /// The state's store, on the engine's clock.
    pub fn store(&self, folder: &std::path::Path) -> Result<rt::Store, String> {
        self.shared.engine.store(folder)
    }

    pub fn settings(&self) -> Result<AgentSettings, String> {
        self.shared.engine.settings()
    }

    /// The questions' answerer this host was given, in place of the caller's native dialog.
    pub fn confirm_override(&self) -> Option<Arc<dyn Confirm>> {
        self.confirm.clone()
    }

    pub fn status(&self) -> Status {
        let inner = self.shared.lock();
        let round = inner.at_work().map(|resident| resident.round);
        let coming = inner.agreed().map(|start| match start.action {
            Action::Round => Waiting::Round,
            _ => Waiting::Controller,
        });
        let state = match (inner.prefs.desired, round) {
            (_, Some(false)) => State::On,
            // On from the owner's yes, though its resident is still to be made.
            (Desired::On, _) if coming == Some(Waiting::Controller) => State::On,
            (Desired::On, _) => match inner.ended {
                Some(Ended::Another(_)) => State::Blocked,
                Some(_) => State::Failed,
                None => State::Off,
            },
            (Desired::Paused, _) => State::Paused,
            (Desired::Off, _) => State::Off,
        };
        let problem = self
            .shared
            .notices
            .problem
            .lock()
            .ok()
            .and_then(|kept| kept.clone());
        let resident = inner.resident.as_ref();
        Status {
            state,
            round: round == Some(true),
            stopping: resident.is_some_and(Running::stopping),
            waiting: coming.filter(|_| resident.is_some()),
            agent: resident.map(|resident| resident.agent.clone()),
            consent: inner.prefs.consent.clone().filter(|_| inner.consented()),
            ended: inner.ended.clone(),
            problem,
            desired: inner.prefs.desired,
        }
    }

    pub fn journal(&self) -> Vec<Entry> {
        self.shared.lock().journal.clone()
    }

    /// The question of a start, a resume or a round: what it does, the permission mode in plain words and its flags,
    /// and, the first time, that the yes is the consent.
    fn question(action: Action, first: bool, catalog: &Catalog) -> String {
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

    /// A start, a resume or a round of the owner's. `confirm` asks first, with nothing held while the answer is to come,
    /// and then the answer is how it ended, when it is known at once: this is the window's command, off the main thread,
    /// and the window reads the journal after it. `None` asks nothing, as the tray's own gesture, and needs the consent
    /// given before.
    fn begin(
        &self,
        action: Action,
        rounds: u64,
        confirm: Option<&dyn Confirm>,
        catalog: &Catalog,
    ) -> Result<Status, String> {
        let shared = &self.shared;
        let booked = {
            let mut inner = shared.lock();
            let first = !inner.consented();
            if !inner.open_to(action) {
                shared.record(&mut inner, action, Outcome::NotNow, None, false);
                None
            } else if first && confirm.is_none() {
                shared.record(&mut inner, action, Outcome::NotConfirmed, None, false);
                None
            } else {
                Some((inner.book(action, rounds), first))
            }
        };
        if let Some((booked, first)) = booked {
            let yes = confirm.is_none_or(|confirm| {
                confirm.confirm(
                    &catalog.message("console-confirm-title"),
                    &Self::question(action, first, catalog),
                )
            });
            shared.answer(booked, first, yes)?;
            if confirm.is_some() {
                shared.settle();
            }
        }
        Ok(self.status())
    }

    /// Turns the controller on: the native confirmation, the consent the first time, then a resident for ever.
    pub fn start(&self, confirm: &dyn Confirm, catalog: &Catalog) -> Result<Status, String> {
        self.begin(Action::Start, 0, Some(confirm), catalog)
    }

    /// Resumes a paused controller, or retries one another controller blocked: a new resident under the lock's rule.
    /// From the webview `confirm` asks first; from the tray it is `None`.
    pub fn resume(
        &self,
        confirm: Option<&dyn Confirm>,
        catalog: &Catalog,
    ) -> Result<Status, String> {
        self.begin(Action::Resume, 0, confirm, catalog)
    }

    /// One round now, when the controller is not on: one tick under the lock's rule (R07).
    pub fn round(&self, confirm: &dyn Confirm, catalog: &Catalog) -> Result<Status, String> {
        self.begin(Action::Round, 1, Some(confirm), catalog)
    }

    /// Pauses: no new round, the lock released at the current round's end. Where the controller is not on, the console asks
    /// this to call off the one round that waits: the controller stays off or paused, as it was (#960), and the journal says
    /// that the round was called off, or that it could not be once it had begun, never that the controller was paused
    /// (#961). A start whose question is open is called off too.
    pub fn pause(&self) -> Result<Status, String> {
        {
            let shared = &self.shared;
            let mut inner = shared.lock();
            let coming = inner.on_its_way();
            let one_round = coming.map(|start| start.action).or(inner.last) == Some(Action::Round);
            match (inner.prefs.desired, coming) {
                (Desired::On, _) => shared.lessen(&mut inner, Action::Pause, Desired::Paused)?,
                (kept, Some(_)) if one_round => {
                    shared.lessen(&mut inner, Action::CancelRound, kept)?;
                }
                (_, coming) => {
                    if coming.is_some() {
                        shared.halt(&mut inner);
                    }
                    let action = if one_round {
                        Action::CancelRound
                    } else {
                        Action::Pause
                    };
                    shared.record(&mut inner, action, Outcome::NotNow, None, false);
                }
            }
        }
        Ok(self.status())
    }

    /// Turns the controller off: no new round, the lock released at the current round's end.
    pub fn stop(&self) -> Result<Status, String> {
        self.shared
            .lessen(&mut self.shared.lock(), Action::Stop, Desired::Off)?;
        Ok(self.status())
    }

    /// The owner won't resume `session`, one of those the controller left to resume by hand: from its next round, whenever
    /// that is, the controller waits for it no more (#992). The journal has the session with its project, or why the
    /// release was not written; a session that is not in the list changes nothing, and has no line.
    pub fn release_session(&self, session: &str) -> Result<Status, rt::NotReleased> {
        let folder = self.folder().map_err(rt::NotReleased::NotWritten)?;
        let now = regia_core::time::Zone::System.now();
        let released = rt::release_session(&folder, session, &now);
        let told = match &released {
            Ok(project) => {
                let named: Vec<&str> = project.as_deref().into_iter().chain([session]).collect();
                Some((Outcome::Done, named.join(" · ")))
            }
            Err(rt::NotReleased::NotWritten(error)) => Some((Outcome::Failed, error.clone())),
            Err(rt::NotReleased::NotListed) => None,
        };
        if let Some((outcome, detail)) = told {
            let mut inner = self.shared.lock();
            let action = Action::ReleaseSession;
            self.shared
                .record(&mut inner, action, outcome, Some(detail), false);
        }
        released.map(|_| self.status())
    }

    /// «Quit»: the resident stops and releases the lock, waited for at most [`QUIT_WAIT`] from the first call, however
    /// many ways the app ends in. The owner's choice stays, so the app's next start finds the controller as it was.
    pub fn quit(&self) {
        let shared = &self.shared;
        let by = Instant::now() + shared.quit_wait;
        let mut inner = shared.lock();
        let by = *inner.quitting.get_or_insert(by);
        inner.quits += 1;
        let was_on = inner.at_work().is_some() || inner.coming.is_some();
        shared.halt(&mut inner);
        if was_on {
            shared.record(&mut inner, Action::Quit, Outcome::Done, None, false);
        }
        let left = by.saturating_duration_since(Instant::now());
        let _ = shared
            .changed
            .wait_timeout_while(inner, left, |inner| inner.resident.is_some());
    }

    /// The owner asked to quit, and [`Self::quit`] follows on another thread: from here on nothing starts, and no
    /// [`Self::stay`] takes it back.
    pub fn quit_asked(&self) {
        let mut inner = self.shared.lock();
        inner.quits += 1;
        inner
            .quitting
            .get_or_insert(Instant::now() + self.shared.quit_wait);
    }

    /// The app that quit for an update stays, because its installer did not start (#999): takes that [`Self::quit`] back,
    /// and a controller that was on is on again, as at the app's start. A round still under way is waited for by the new
    /// resident, as by any start. One that was blocked or had failed waits for the owner's «Resume», as it did (ADR 0002,
    /// §1). With another quit asked for meanwhile the app is still ending, and nothing starts.
    pub fn stay(&self) -> Result<Status, String> {
        let waits_for_owner = {
            let mut inner = self.shared.lock();
            inner.quits = inner.quits.saturating_sub(1);
            if inner.quits == 0 {
                inner.quitting = None;
            }
            inner.ended.is_some()
        };
        if waits_for_owner {
            return Ok(self.status());
        }
        self.boot()
    }

    /// At the app's start, at login too: a controller left on starts again only with a consent to the current
    /// permission mode; without one it is off, and stays off until the owner starts it.
    pub fn boot(&self) -> Result<Status, String> {
        let booked = {
            let mut inner = self.shared.lock();
            if inner.prefs.desired == Desired::On && !inner.consented() {
                inner.prefs.desired = Desired::Off;
                self.shared.save(&inner.prefs)?;
            }
            (inner.prefs.desired == Desired::On && inner.open_to(Action::Start))
                .then(|| inner.book(Action::Start, 0))
        };
        if let Some(booked) = booked {
            self.shared.answer(booked, false, true)?;
        }
        Ok(self.status())
    }

    /// Whether closing the window keeps the app in the tray: the controller is on or paused.
    pub fn keeps_running(&self) -> bool {
        self.shared.lock().prefs.desired != Desired::Off
    }

    /// Whether the first close has to be explained, marking it explained.
    pub fn first_close(&self) -> bool {
        let mut inner = self.shared.lock();
        if inner.prefs.close_told {
            return false;
        }
        inner.prefs.close_told = true;
        // Within the mutex, as every other save: outside it, a stop at the same moment could be written over.
        if let Err(error) = self.shared.save(&inner.prefs) {
            eprintln!("console: {error}");
        }
        true
    }

    /// Waits until no resident runs and no start is on its way, for a test.
    #[cfg(test)]
    pub fn idle(&self, within: Duration) -> bool {
        self.shared
            .changed
            .wait_timeout_while(self.shared.lock(), within, |inner| {
                inner.resident.is_some() || inner.coming.is_some()
            })
            .is_ok_and(|(_, waited)| !waited.timed_out())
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
