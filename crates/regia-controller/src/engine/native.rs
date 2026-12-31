//! The ports of a tick on this machine: the precheck in process, the registry's folders from the tracker,
//! the liveness of a process and the reaping of the sessions this host started, the controller's lock, the
//! postponements and the steps registry in the state database. The prototype's `esegui_precheck`,
//! folders of its registry, `processo_vivo`, `rinnova_lock`, the cursor of `_segna_rinvio` and `sospese.Registro`.
//!
//! Every write of the state here is the lock holder's: one transaction checks that the controller's lock is
//! still this controller's, then writes (#507 of the dossier, #582, ADR 0001 §7). A controller that stood still
//! past its lock's expiry, and that another one replaced, writes neither a postponement nor a record.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use regia_core::{
    Registry, Tracker, TrackerBinding, TrackerConfigV1, TrackerLabels, project_entry,
};
use regia_github::GhTracker;
use regia_identity::{config_dir, prototype_env_var, state_dir};
use regia_store::{
    Clock, CursorName, Fenced, Holder, LockOutcome, ProjectId, Store, StoreError, Ttl, ViewField,
    WallTime,
};
use serde_json::{Map, Value, json};

use super::words::format as words;
use super::{
    AliveStep, ControllerLock, Folders, LaunchedStep, Liveness, LockLost, Precheck, PrecheckRun,
    Signals, StateError, Steps, iso,
};
use crate::precheck::{Fault, Verdict, evaluate, live_sources_in};
use crate::resident::Sleep;

/// How long the controller's lock lasts from a renewal: the prototype's `LOCK_TTL_S`, the TTL both languages
/// share (ADR 0001 §7). Longer than a precheck and a launch; a tick renews it at each of its launch points.
pub const LOCK_TTL_S: u64 = 600;

/// The pause before a state that did not answer is asked again.
const RETRY_PAUSE_S: f64 = 2.0;

/// How long a run that ends goes on asking a state that does not answer, for what it must not leave undone: a step it
/// launched, still to write down, and its lock, still to release. A try takes three seconds and more, and the app gives
/// the whole end fifteen.
const CLOSING: Duration = Duration::from_secs(6);

/// The precheck of this crate, in this process: the same reads and line as the `precheck` command, and beside the line
/// the whole sentence of an error, which the line cuts (#768). The tick's deadline is checked between the reads of the
/// tracker, and each call to the tracker ends by it, a hung one too (#912, which closes #465/V5); `timeout_s` has no
/// process to stop.
#[derive(Debug, Clone, Default)]
pub struct NativePrecheck {
    /// The clock of the reads, when a run fixes it.
    pub fixed: Option<WallTime>,
    /// The state folder, when a run names one in place of the environment's: a shadow run's copy.
    pub folder: Option<PathBuf>,
}

impl Precheck for NativePrecheck {
    fn run(&self, projects: &[String], _timeout_s: f64) -> PrecheckRun {
        let options = crate::precheck::Options {
            projects: projects.to_vec(),
            ..crate::precheck::Options::default()
        };
        let now = self.fixed.unwrap_or_else(WallTime::now);
        let verdict = match live_sources_in(self.folder.as_deref(), options.deadline_s, self.fixed)
        {
            Ok(sources) => evaluate(&sources, &options, now),
            Err(detail) => Verdict::of_fault(&Fault::internal(detail)),
        };
        let (exit, line) = verdict.line(now);
        PrecheckRun {
            error: verdict.error,
            ..PrecheckRun::from_output(Some(i32::from(exit)), &line)
        }
    }
}

/// The folder of each project, from the registry of the Objectives in the tracker, as `projects` reads it.
#[derive(Debug, Clone, Default)]
pub struct TrackerFolders {
    /// The state folder whose `tracker.json` is read, when a run names one: a shadow run's copy.
    pub folder: Option<PathBuf>,
}

impl TrackerFolders {
    /// The configuration the folders read, its binding and the tracker it names.
    fn tracker(&self) -> Result<(TrackerConfigV1, TrackerBinding, GhTracker), String> {
        let dossier = std::env::var_os(prototype_env_var("HOME"))
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let state = self.folder.clone().or_else(state_dir);
        // An anchor that stops the file is said in the catalog's words (#750): the error of the launch's row.
        let config = TrackerConfigV1::load(
            state.as_deref(),
            dossier.as_deref(),
            config_dir().as_deref(),
        )
        .map_err(|error| crate::detected(&error))?;
        let binding = TrackerBinding::new(&config).map_err(|error| crate::detected(&error))?;
        let tracker = GhTracker::new(&config);
        Ok((config, binding, tracker))
    }
}

impl Folders for TrackerFolders {
    fn folders(&self) -> Result<BTreeMap<String, Option<String>>, String> {
        let (config, binding, tracker) = self.tracker()?;
        let mut folders = BTreeMap::new();
        for mut issue in tracker.open_issues().map_err(|error| error.to_string())? {
            let body = std::mem::take(&mut issue.body);
            issue.status_option_id = None;
            let task = binding.resolve(issue).map_err(|error| error.to_string())?;
            if !task.objective {
                continue;
            }
            let entry = project_entry(&task, &Registry::parse(&body), &config.owner)
                .map_err(|error| error.to_string())?;
            let text = |key: &str| entry.get(key).and_then(Value::as_str).map(str::to_owned);
            if let Some(id) = text("id") {
                folders.insert(id, text("folder"));
            }
        }
        Ok(folders)
    }

    /// The parked label as the tracker names it, from one read of the repo's labels: its v1 name unless the tracker has
    /// only its id. `None` when the configuration does not load; a read that fails gives the v1 name.
    fn parked_label(&self) -> Option<String> {
        let (_, binding, tracker) = self.tracker().ok()?;
        let labels = TrackerLabels::new(&tracker);
        Some(binding.parked_label_on(labels.names()).to_owned())
    }
}

/// Whether the process `pid` exists and runs. On Unix a child of this process that already ended (a zombie)
/// is not alive, and asking reaps it; a process of another user is alive. On Windows the process is opened
/// for its exit code only, and one that cannot be opened for want of rights exists.
#[cfg(unix)]
#[must_use]
pub fn process_alive(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    if pid <= 0 {
        return false;
    }
    let mut status: libc::c_int = 0;
    // SAFETY: waitpid takes plain values and writes only to `status`, which outlives the call.
    if unsafe { libc::waitpid(pid, &raw mut status, libc::WNOHANG) } == pid {
        return false;
    }
    // SAFETY: signal 0 sends nothing: it only asks whether the process exists.
    if unsafe { libc::kill(pid, 0) } == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(windows)]
#[must_use]
pub fn process_alive(pid: u32) -> bool {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    if pid == 0 {
        return false;
    }
    // SAFETY: OpenProcess takes plain values; a handle it returns is owned from here.
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if raw.is_null() {
        return std::io::Error::last_os_error().raw_os_error()
            == i32::try_from(ERROR_ACCESS_DENIED).ok();
    }
    // SAFETY: a non-null handle OpenProcess just returned, owned by no one else.
    let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut code: u32 = 0;
    // SAFETY: the handle is open, and `code` outlives the call.
    let read = unsafe { GetExitCodeProcess(handle.as_raw_handle(), &raw mut code) } != 0;
    read && i32::try_from(code).ok() == Some(STILL_ACTIVE)
}

/// The processes of this machine, and the sessions this host started: each is reaped once it ended, at the
/// tick after, whether its step is still in the tick's memory or past its limit (#460/V5). Without this a
/// controller that lives on keeps on Unix a zombie for every launch until it exits.
#[derive(Debug, Default)]
pub struct Processes {
    started: Mutex<BTreeSet<u32>>,
}

impl Processes {
    #[must_use]
    pub fn new() -> Processes {
        Processes::default()
    }

    /// The sessions started and not yet reaped.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.started.lock().map_or(0, |started| started.len())
    }
}

impl Liveness for Processes {
    fn alive(&self, pid: u32) -> bool {
        process_alive(pid)
    }

    fn adopt(&self, pid: u32) {
        if let Ok(mut started) = self.started.lock() {
            started.insert(pid);
        }
    }

    fn reap(&self) {
        if let Ok(mut started) = self.started.lock() {
            started.retain(|pid| process_alive(*pid));
        }
    }
}

fn reserved() -> Result<ProjectId, StateError> {
    ProjectId::new(words().reserved_project.clone())
        .map_err(|error| StateError::Failed(error.to_string()))
}

/// Whose the lock is now that it is not this controller's.
fn whose(holder: Option<&Value>) -> String {
    match holder {
        Some(Value::String(holder)) => format!("{holder} holds it"),
        Some(other) => format!("{other} holds it"),
        None => "nobody holds it".to_owned(),
    }
}

/// The lock passed to someone else, or to nobody: `what` was neither read nor written.
fn lost(what: &str, holder: Option<&Value>) -> StateError {
    let now = whose(holder);
    StateError::LockLost(LockLost(format!(
        "the controller's lock is no longer ours ({now}): {what} is left alone"
    )))
}

/// What became of an operation as the lock's holder.
fn fenced<T>(
    outcome: Result<Fenced<T>, regia_store::StoreError>,
    what: &str,
) -> Result<T, StateError> {
    match outcome {
        Ok(Fenced::Done(value)) => Ok(value),
        Ok(Fenced::LockLost { holder }) => Err(lost(what, holder.as_ref())),
        Err(error) => Err(StateError::Failed(error.to_string())),
    }
}

/// How a controller waits for a state that does not answer: another program holds the database, or an antivirus its file.
/// That says nothing of whose the lock is, so the controller does nothing until it knows (#980). It asks again after a
/// pause until the state answers, a stop is asked, or the tries have failed in a row for as long as the lock lasts: by
/// then the lock has expired, and nobody renewed it.
///
/// The time runs from the first try that failed, not from the last renewal: a machine that wakes up with the lock expired
/// and its disk busy has as long to find out whose the lock is.
#[derive(Clone)]
pub struct Patience {
    clock: Arc<dyn Clock>,
    sleep: Arc<dyn Sleep>,
    stop: Arc<AtomicBool>,
    lasts: Duration,
    /// Since when the tries have failed in a row. Clones share it: the lock and the registry are the same state.
    failing: Arc<Mutex<Option<Since>>>,
    /// Since when the run has been ending.
    ending: Arc<Mutex<Option<Since>>>,
}

/// A moment on the controller's clock, and on one that moves even when that clock is fixed (`REGIA_NOW`).
type Since = (f64, Instant);

impl std::fmt::Debug for Patience {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Patience")
            .field("lasts", &self.lasts)
            .finish_non_exhaustive()
    }
}

impl Patience {
    /// The patience of a controller on `clock`, which pauses with `sleep` and gives up at once when `stop` is set.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>, sleep: Arc<dyn Sleep>, stop: Arc<AtomicBool>) -> Patience {
        Patience {
            clock,
            sleep,
            stop,
            lasts: Duration::from_secs(LOCK_TTL_S),
            failing: Arc::default(),
            ending: Arc::default(),
        }
    }

    /// What `ask` answers, asked again while the state does not answer. A lost lock is an answer.
    ///
    /// # Errors
    ///
    /// The lock is lost; or the state did not answer until a stop was asked, or for as long as the lock lasts.
    pub fn until_answered<T>(
        &self,
        ask: impl FnMut() -> Result<T, StateError>,
    ) -> Result<T, StateError> {
        self.ask_until(|| self.stop.load(Ordering::SeqCst), ask)
    }

    /// As [`Patience::until_answered`], for a write that must not be left undone: a stop gives it a few seconds more.
    ///
    /// # Errors
    ///
    /// As [`Patience::until_answered`].
    pub fn until_written<T>(
        &self,
        ask: impl FnMut() -> Result<T, StateError>,
    ) -> Result<T, StateError> {
        self.ask_until(|| self.stop.load(Ordering::SeqCst) && self.closed(), ask)
    }

    fn ask_until<T>(
        &self,
        ends: impl Fn() -> bool,
        mut ask: impl FnMut() -> Result<T, StateError>,
    ) -> Result<T, StateError> {
        loop {
            let error = match ask() {
                Err(StateError::Failed(error)) => error,
                answer => {
                    if let Ok(mut failing) = self.failing.lock() {
                        *failing = None;
                    }
                    return answer;
                }
            };
            if self.past(&self.failing, self.lasts) {
                return Err(StateError::Failed(format!(
                    "the controller could not use its state for {} minutes, as long as its lock lasts: {error}",
                    self.lasts.as_secs() / 60
                )));
            }
            self.pause();
            if ends() {
                return Err(StateError::Failed(error));
            }
        }
    }

    /// A pause, which a stop cuts short but not to nothing: the state is asked again, not hammered.
    pub(crate) fn pause(&self) {
        self.sleep.sleep(RETRY_PAUSE_S);
        if self.stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The state has not answered for as long as the lock lasts: the controller gives up.
    #[must_use]
    pub fn gave_up(&self) -> bool {
        self.failing.lock().is_ok_and(|failing| failing.is_some())
            && self.past(&self.failing, self.lasts)
    }

    /// A run that ends has no more time for a state that does not answer: [`CLOSING`] from the first time this is asked.
    pub(crate) fn closed(&self) -> bool {
        self.past(&self.ending, CLOSING)
    }

    /// Whether `span` has passed since the moment in `since`, which is now when it has none yet.
    fn past(&self, since: &Mutex<Option<Since>>, span: Duration) -> bool {
        let Ok(mut since) = since.lock() else {
            return true;
        };
        let now = self.clock.monotonic();
        let (first, at) = *since.get_or_insert_with(|| (now, Instant::now()));
        now - first >= span.as_secs_f64() || at.elapsed() >= span
    }
}

/// The controller's lock in the state database: renewed by its holder, for [`LOCK_TTL_S`].
#[derive(Debug, Clone)]
pub struct StoreLock {
    store: Store,
    holder: Holder,
    patience: Option<Patience>,
}

impl StoreLock {
    #[must_use]
    pub fn new(store: Store, holder: Holder) -> StoreLock {
        StoreLock {
            store,
            holder,
            patience: None,
        }
    }

    /// Waits for a state that does not answer, where a renewal would fail at once.
    #[must_use]
    pub fn patient(mut self, patience: Patience) -> StoreLock {
        self.patience = Some(patience);
        self
    }

    /// One try. The lock is lost when its row is another's or gone; a state that does not answer says neither (#980).
    fn try_renew(&self) -> Result<(), StateError> {
        let failed = |error: String| StateError::Failed(error);
        let ttl = Ttl::from_secs(LOCK_TTL_S).map_err(|error| failed(error.to_string()))?;
        let outcome = self
            .store
            .renew_lock(&reserved()?, &self.holder, ttl)
            .map_err(|error| failed(error.to_string()))?;
        let ours = Some(self.holder.as_str());
        let holder = match &outcome {
            renewed if renewed.is_ok() => return Ok(()),
            LockOutcome::Contended { current }
                if current.as_ref().is_none_or(|lock| lock.holder() == ours) =>
            {
                return Err(failed(StoreError::InUse.to_string()));
            }
            refused => refused
                .lock()
                .and_then(|lock| lock.field(ViewField::Holder)),
        };
        Err(StateError::LockLost(LockLost(format!(
            "the controller's lock is no longer ours ({})",
            whose(holder)
        ))))
    }
}

impl ControllerLock for StoreLock {
    fn renew(&self) -> Result<(), StateError> {
        match &self.patience {
            Some(patience) => patience.until_answered(|| self.try_renew()),
            None => self.try_renew(),
        }
    }
}

/// The postponements in the state database: one cursor with a name per project, written in a transaction that
/// first checks the controller's lock is still `holder`'s (#582, the residue #467/V4). The prototype writes it
/// without that check; a postponement written after the lock passed would hide a project's stall from the
/// controller that holds it now.
#[derive(Debug, Clone)]
pub struct StoreSignals {
    store: Store,
    holder: Holder,
}

impl StoreSignals {
    /// The postponements of the controller whose lock `holder` holds.
    #[must_use]
    pub fn new(store: Store, holder: Holder) -> StoreSignals {
        StoreSignals { store, holder }
    }
}

impl Signals for StoreSignals {
    fn postpone(&self, project: &str, value: Value) -> Result<(), StateError> {
        let failed = |error: String| StateError::Failed(error);
        let project = ProjectId::new(project).map_err(|error| failed(error.to_string()))?;
        let name = CursorName::new(words().postpone.cursor.clone())
            .map_err(|error| failed(error.to_string()))?;
        let lock = reserved()?;
        let written =
            self.store
                .as_holder(&lock, &self.holder)
                .write_cursor(&project, &name, |_| (Some(value), ()));
        fenced(written, "the postponement")
    }
}

/// A random id of eight hexadecimal digits, as the prototype's `uuid4().hex[:8]`.
#[must_use]
pub fn random_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos()),
    );
    format!("{:08x}", hasher.finish() & 0xffff_ffff)
}

/// The steps registry in the state database, in the prototype's document: the cursor `passi` of the reserved
/// project, `{"v": 1, "passi": {key: record}}`, which both controllers read and write. D2 of ADR 0001 §7 is not
/// inherited (the counterexample of round 2 of `0001-review-codex.md`):
///
/// - **read after the lock.** Building it reads nothing; [`StoreSteps::load`] reads in a transaction that first
///   checks the controller's lock is `holder`'s, so the registry cannot be read before the lock is taken;
/// - **saved record by record, with a version check.** In one transaction that first checks the lock (#507), each
///   record this controller changed since its last load or save goes over the stored one only where the stored
///   record is still the version the change started from; where another writer changed it, the stored one stays,
///   and so does every record this controller did not change, also one added after the load. Then the
///   prototype's rule of what is kept: the open records, and the finished ones of the last week.
/// - **the version is the state's reading (#764).** A change is checked against the registry as a read of the state
///   gives it back, not as this controller holds it: a number that does not come back equal from the JSON (a file's
///   date with 17 digits) would fail the check and drop the next change. The prototype has no check: it writes the
///   whole document, and its JSON gives every number back as it was.
///
/// After a save the memory is the document as written; a change the check dropped is counted, by key, in
/// [`StoreSteps::dropped`], and the save says it in a line of `controller.log` beside the database.
#[derive(Debug)]
pub struct StoreSteps {
    store: Store,
    holder: Holder,
    patience: Option<Patience>,
    memory: Mutex<Memory>,
}

/// What a controller knows of the registry.
#[derive(Debug, Default)]
struct Memory {
    /// The records, by key.
    records: Map<String, Value>,
    /// Each record as a read of the state gives it back at the last load or save: the version a change is checked
    /// against.
    bases: Map<String, Value>,
    /// The keys of the records changed since.
    changed: BTreeSet<String>,
    /// The keys whose change the version check dropped, each with how many saves of it in a row it dropped.
    dropped: BTreeMap<String, u32>,
}

fn registry_cursor() -> Result<CursorName, StateError> {
    CursorName::new(words().registry.cursor.clone())
        .map_err(|error| StateError::Failed(error.to_string()))
}

/// The records of a stored registry; none when it is missing or does not read as one.
fn stored_records(doc: &Value) -> Map<String, Value> {
    doc.get(&words().registry.steps)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// The records as the next read of the state gives them back: written and read as `regia-store` writes and reads a
/// cursor, with `serde_json` both ways, so each number is the one that read will give, whatever its digits do on the
/// way (#764).
fn read_back(records: &Map<String, Value>) -> Map<String, Value> {
    serde_json::to_string(records)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| records.clone())
}

/// The line of `controller.log` of a save that dropped changes (#764): the tick's version, the instant the save was
/// given, the format's decision, then each key it dropped with how many saves of it in a row dropped it. A save runs
/// within a tick, so this line comes before the tick's own, which its host writes once the tick ended.
fn drop_line(counts: &BTreeMap<String, u32>, dropped: &BTreeSet<String>, at: f64) -> Value {
    let (head, r) = (&words().record, &words().registry);
    let keys: Map<String, Value> = dropped
        .iter()
        .map(|key| (key.clone(), json!(counts.get(key).copied().unwrap_or(1))))
        .collect();
    json!({head.v.as_str(): words().version, head.t.as_str(): iso(at), head.decision.as_str(): r.drop_decision, r.dropped.as_str(): keys})
}

/// The prototype's rule of what a save keeps: the open records, and the finished ones updated within a week.
fn keep_recent(records: &mut Map<String, Value>, at: f64) {
    let r = &words().registry;
    let states = &r.states;
    let open = [
        &states.launched,
        &states.suspended,
        &states.resuming,
        &states.to_resume,
    ];
    records.retain(|_, record| {
        let state = record.get(&r.record.state).and_then(Value::as_str);
        let updated = record
            .get(&r.record.updated_t)
            .and_then(Value::as_f64)
            .filter(|updated| *updated != 0.0)
            .unwrap_or(at);
        state.is_some_and(|state| open.iter().any(|open| open.as_str() == state))
            || at - updated < r.keep_finished_s
    });
}

impl StoreSteps {
    /// The registry of the controller whose lock `holder` holds, not read yet: [`StoreSteps::load`] reads it, once
    /// the lock is taken.
    #[must_use]
    pub fn new(store: Store, holder: Holder) -> StoreSteps {
        StoreSteps {
            store,
            holder,
            patience: None,
            memory: Mutex::new(Memory::default()),
        }
    }

    /// Waits for a state that does not answer, where a load or a save would fail at once: a step just launched whose
    /// record is not written is one the next tick does not know, and launches again (#980).
    #[must_use]
    pub fn patient(mut self, patience: Patience) -> StoreSteps {
        self.patience = Some(patience);
        self
    }

    /// Reads the registry, in a transaction that first checks the lock is still `holder`'s: the number of records.
    ///
    /// # Errors
    ///
    /// The lock is not `holder`'s, or the state cannot be read.
    pub fn load(&self) -> Result<usize, StateError> {
        let (lock, name) = (reserved()?, registry_cursor()?);
        let ask = || {
            fenced(
                self.store
                    .as_holder(&lock, &self.holder)
                    .cursor(&lock, &name),
                "the steps registry",
            )
        };
        let doc = match &self.patience {
            Some(patience) => patience.until_answered(ask),
            None => ask(),
        }?;
        let records = stored_records(&doc);
        let mut memory = self.memory()?;
        *memory = Memory {
            bases: records.clone(),
            records,
            ..Memory::default()
        };
        Ok(memory.records.len())
    }

    /// The records, by key.
    #[must_use]
    pub fn records(&self) -> Map<String, Value> {
        self.memory
            .lock()
            .map(|memory| memory.records.clone())
            .unwrap_or_default()
    }

    /// The keys whose change a save dropped because the stored record was no longer the version the change started
    /// from, each with how many saves of it in a row dropped it; a key leaves once a save keeps its change (#764). Each
    /// save that drops one says it in a line of `controller.log`, with these counts.
    #[must_use]
    pub fn dropped(&self) -> BTreeMap<String, u32> {
        self.memory
            .lock()
            .map(|memory| memory.dropped.clone())
            .unwrap_or_default()
    }

    /// The steps a controller launched that are still launched, for the tick's memory after a restart, so the
    /// window between a launch and the step's start does not launch the project again (F136, Choice 1 of the
    /// dossier's #102): each with its pid, its session and its key, at its launch, or at `started` without one.
    /// By their launch, so a project launched twice is the later launch.
    #[must_use]
    pub fn launched_steps(&self, started: f64) -> Vec<AliveStep> {
        let r = &words().registry;
        let mut steps: Vec<(f64, AliveStep)> = self
            .records()
            .into_iter()
            .filter_map(|(key, record)| {
                let text = |name: &str| record.get(name).and_then(Value::as_str);
                if text(&r.record.origin) != Some(r.origins.controller.as_str())
                    || text(&r.record.state) != Some(r.states.launched.as_str())
                {
                    return None;
                }
                let project = text(&r.record.project)?.to_owned();
                let launched = record
                    .get(&r.record.started_t)
                    .and_then(Value::as_f64)
                    .filter(|t| *t != 0.0);
                let pid = record
                    .get(&r.record.pid)
                    .and_then(Value::as_u64)
                    .and_then(|pid| u32::try_from(pid).ok());
                let session = text(&r.record.session).map(str::to_owned);
                Some((
                    launched.unwrap_or(0.0),
                    AliveStep {
                        project,
                        pid,
                        t: launched.unwrap_or(started),
                        session,
                        key,
                    },
                ))
            })
            .collect();
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        steps.into_iter().map(|(_, step)| step).collect()
    }

    fn memory(&self) -> Result<MutexGuard<'_, Memory>, StateError> {
        self.memory
            .lock()
            .map_err(|_| StateError::Failed("the registry's memory is poisoned".to_owned()))
    }

    fn save(&self, memory: &mut Memory, at: f64) -> Result<(), StateError> {
        let (lock, name) = (reserved()?, registry_cursor()?);
        let r = &words().registry;
        let known: &Memory = memory;
        let write = || {
            let written = self.store.as_holder(&lock, &self.holder).write_cursor(
                &lock,
                &name,
                |stored| {
                    let mut merged = stored_records(&stored);
                    let mut dropped = BTreeSet::new();
                    for key in &known.changed {
                        // The version check: the stored record is still the one this change started from.
                        if merged.get(key) == known.bases.get(key) {
                            match known.records.get(key) {
                                Some(record) => merged.insert(key.clone(), record.clone()),
                                None => merged.remove(key),
                            };
                        } else {
                            dropped.insert(key.clone());
                        }
                    }
                    keep_recent(&mut merged, at);
                    let doc =
                        json!({r.v.as_str(): 1, r.steps.as_str(): Value::Object(merged.clone())});
                    (Some(doc), (merged, dropped))
                },
            );
            fenced(written, "the steps registry")
        };
        let (merged, dropped) = match &self.patience {
            Some(patience) => patience.until_written(write),
            None => write(),
        }?;
        memory.bases = read_back(&merged);
        memory.records = merged;
        let changed = std::mem::take(&mut memory.changed);
        for key in changed {
            if dropped.contains(&key) {
                *memory.dropped.entry(key).or_insert(0) += 1;
            } else {
                memory.dropped.remove(&key);
            }
        }
        if !dropped.is_empty() {
            // Not silent (#764), beside the database as the resume's lines: a log that cannot be written fails no tick.
            let _ = crate::resident::append_line(
                self.store.folder(),
                &drop_line(&memory.dropped, &dropped, at),
            );
        }
        Ok(())
    }
}

/// The record of a step just launched, as the prototype's `sospese.nuovo_record` writes it, and its key, as
/// its key of a step: the session to resume, else the session, else the second of the launch.
#[must_use]
pub fn new_record(step: &LaunchedStep<'_>, at: f64) -> (String, Value) {
    let (w, r) = (&words().registry.record, step.receipt);
    let own = r.adapter == words().adapters.own_sessions;
    let resume = if own && (r.transcript.is_none() || r.session == r.surface_session) {
        None
    } else {
        r.session.clone()
    };
    let mut record = Map::new();
    record.insert(w.project.clone(), json!(step.project));
    record.insert(w.folder.clone(), json!(step.folder));
    record.insert(w.origin.clone(), json!(words().registry.origins.controller));
    record.insert(w.adapter.clone(), json!(r.adapter));
    record.insert(w.agent.clone(), json!(r.agent));
    record.insert(w.model.clone(), json!(r.model));
    record.insert(w.effort.clone(), json!(r.effort));
    record.insert(w.session.clone(), json!(r.session));
    record.insert(w.resume.clone(), json!(resume));
    record.insert(w.surface_session.clone(), json!(r.surface_session));
    record.insert(w.transcript.clone(), json!(r.transcript));
    record.insert(w.pid.clone(), json!(r.pid));
    record.insert(w.log.clone(), json!(r.log));
    record.insert(
        w.marker.clone(),
        json!(if own { r.marker.clone() } else { None }),
    );
    record.insert(w.started_t.clone(), json!(at));
    record.insert(w.started.clone(), json!(iso(at)));
    record.insert(w.state.clone(), json!(words().registry.states.launched));
    record.insert(w.updated_t.clone(), json!(at));
    record.insert(w.resumes.clone(), json!([]));
    let given = |id: &Option<String>| id.clone().filter(|id| !id.is_empty());
    #[allow(clippy::cast_possible_truncation)]
    let id = given(&resume)
        .or_else(|| given(&r.session))
        .unwrap_or_else(|| format!("t{}", at.trunc() as i64));
    (format!("{}/{id}", step.project), Value::Object(record))
}

impl Steps for StoreSteps {
    fn launched(&self, step: &LaunchedStep<'_>, at: f64) -> Result<String, StateError> {
        let (key, record) = new_record(step, at);
        let mut memory = self.memory()?;
        memory.records.insert(key.clone(), record);
        memory.changed.insert(key.clone());
        self.save(&mut memory, at)?;
        Ok(key)
    }

    fn finished(&self, key: &str, at: f64) -> Result<(), StateError> {
        let r = &words().registry;
        let mut memory = self.memory()?;
        let Some(Value::Object(record)) = memory.records.get_mut(key) else {
            return Ok(());
        };
        if record.get(&r.record.state).and_then(Value::as_str) != Some(r.states.launched.as_str()) {
            return Ok(());
        }
        record.insert(r.record.state.clone(), json!(r.states.finished));
        record.insert(r.record.updated_t.clone(), json!(at));
        memory.changed.insert(key.to_owned());
        self.save(&mut memory, at)
    }

    fn suspended_projects(&self) -> BTreeSet<String> {
        let r = &words().registry;
        let busy = [r.states.suspended.as_str(), r.states.resuming.as_str()];
        StoreSteps::records(self)
            .values()
            .filter(|record| {
                record
                    .get(&r.record.state)
                    .and_then(Value::as_str)
                    .is_some_and(|state| busy.contains(&state))
            })
            .filter_map(|record| {
                record
                    .get(&r.record.project)
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .collect()
    }

    fn records(&self) -> Map<String, Value> {
        StoreSteps::records(self)
    }

    /// Each record over the one of its key, then the save record by record with its version check: a record another
    /// writer changed meanwhile stays as stored. With none, the save still applies what is kept.
    fn save_records(&self, records: Map<String, Value>, at: f64) -> Result<(), StateError> {
        let mut memory = self.memory()?;
        for (key, record) in records {
            memory.records.insert(key.clone(), record);
            memory.changed.insert(key);
        }
        self.save(&mut memory, at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_random_id_has_eight_hexadecimal_digits_and_repeats_not() {
        let (a, b) = (random_id(), random_id());
        assert_eq!(a.len(), 8);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    /// Under a clock that does not move, as `REGIA_NOW` fixes it, a state that never answers is given up all the same.
    #[test]
    fn a_patience_runs_out_on_a_clock_that_stands_still() {
        struct Moment;
        impl Sleep for Moment {
            fn sleep(&self, _secs: f64) {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        let clock = regia_store::ManualClock::fixed(WallTime::from_unix_micros(0).unwrap());
        let mut patience = Patience::new(Arc::new(clock), Arc::new(Moment), Arc::default());
        patience.lasts = Duration::from_millis(60);
        let mut asked = 0;
        let answer: Result<(), StateError> = patience.until_answered(|| {
            asked += 1;
            Err(StateError::Failed("busy".to_owned()))
        });
        assert!(matches!(answer, Err(StateError::Failed(_))), "{answer:?}");
        assert!(asked > 1, "asked again before giving up");
    }

    #[test]
    fn no_pid_is_alive_that_is_not_a_process() {
        assert!(!process_alive(0));
        assert!(process_alive(std::process::id()), "this process lives");
    }
}
