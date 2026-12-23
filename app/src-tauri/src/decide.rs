//! The memo's decisions in the app (#477; F033 and F059 of the inventory): `get_task` reads a task and its memo,
//! `decide_gate` writes the owner's decision with the CLI's calls, `copy_context_pack` puts the task's context pack on
//! the clipboard (R08).
//!
//! The webview sends a number, a decision, a letter, words and the version it showed, nothing else. The core reads the
//! task again, plans the writes on what the tracker says now (`regia_runtime::decision`), asks the native confirmation
//! of an irreversible decision (threat model §3.8, V26), and keeps every outcome in the decisions' journal, next to the
//! console's. A decision that is not irreversible asks nothing: the webview's eight seconds to undo come first, and
//! the write starts only after them.

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use regia_core::decision::{ApplyError, MAX_ANSWER_BYTES, Plan, Written};
use regia_i18n::Catalog;
use regia_runtime::{DecideError, DecisionRequest, Prepared, TaskDetail, config_message};
use tauri::{AppHandle, Runtime, State};

use crate::controller::{Confirm, Native};
use crate::ipc::{DecidedOutcome, DoneView, GateDecision, StatusView, TaskDetailView};
use crate::settings::Store;

/// The decisions' journal, one JSON line per outcome, in the folder of the console's.
pub const JOURNAL: &str = "decision-journal.jsonl";

/// A line of the journal: the decision as `decide_gate` answered it, and the owner's words when the answer had no
/// option, which the dailies' note quotes (#479). A line written before the words were kept reads without them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    #[serde(flatten)]
    pub done: DoneView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
}

/// The tracker as the decisions see it: the machine's, through `regia_runtime`, or a test's.
pub trait Desk: Send + Sync {
    /// Task `number` and its memo, read now.
    fn task(&self, number: u64) -> Result<TaskDetail, DecideError>;
    /// The task read again and the writes planned on it; nothing is written yet.
    fn prepare(&self, request: &DecisionRequest<'_>) -> Result<Box<dyn Ready>, DecideError>;
}

/// A decision planned on the task as the tracker has it now: what the confirmation shows, then the writes.
pub trait Ready: Send {
    fn detail(&self) -> &TaskDetail;
    fn plan(&self) -> &Plan;
    fn write(&self) -> Result<Written, DecideError>;
}

impl Ready for Prepared {
    fn detail(&self) -> &TaskDetail {
        &self.detail
    }

    fn plan(&self) -> &Plan {
        &self.plan
    }

    fn write(&self) -> Result<Written, DecideError> {
        Prepared::write(self)
    }
}

/// The machine's tracker: the configuration of the environment and `gh`, as the CLI reads them.
#[cfg(not(feature = "smoke"))]
pub struct MachineDesk;

#[cfg(not(feature = "smoke"))]
impl Desk for MachineDesk {
    fn task(&self, number: u64) -> Result<TaskDetail, DecideError> {
        regia_runtime::load_task(number)
    }

    fn prepare(&self, request: &DecisionRequest<'_>) -> Result<Box<dyn Ready>, DecideError> {
        Ok(Box::new(regia_runtime::prepare(request)?))
    }
}

/// A smoke run's: it reads no tracker and writes nothing.
#[cfg(feature = "smoke")]
pub struct UnwiredDesk;

#[cfg(feature = "smoke")]
impl Desk for UnwiredDesk {
    fn task(&self, number: u64) -> Result<TaskDetail, DecideError> {
        Err(DecideError::NotFound(number))
    }

    fn prepare(&self, request: &DecisionRequest<'_>) -> Result<Box<dyn Ready>, DecideError> {
        Err(DecideError::NotFound(request.number))
    }
}

/// The clipboard, written by the core alone: the webview never reads it (threat model §3.9).
pub trait Clipboard: Send + Sync {
    fn write(&self, text: &str) -> Result<(), String>;
}

#[cfg(not(feature = "smoke"))]
pub use system::SystemClipboard;

#[cfg(not(feature = "smoke"))]
mod system {
    use std::sync::mpsc::{self, Sender};
    use std::sync::{Mutex, PoisonError};

    type Job = (String, Sender<Result<(), String>>);

    /// The system's clipboard, on a thread of its own made at the first copy. The thread keeps the handle for the
    /// app's life: on Linux the copied text is served by the process that owns it, and goes away with the handle.
    #[derive(Default)]
    pub struct SystemClipboard {
        jobs: Mutex<Option<Sender<Job>>>,
    }

    fn start() -> Sender<Job> {
        let (jobs, received) = mpsc::channel::<Job>();
        std::thread::spawn(move || {
            let mut held: Option<arboard::Clipboard> = None;
            for (text, answer) in received {
                if held.is_none() {
                    held = arboard::Clipboard::new().ok();
                }
                let done = match held.as_mut() {
                    Some(clipboard) => clipboard.set_text(text).map_err(|error| error.to_string()),
                    None => Err(UNAVAILABLE.to_owned()),
                };
                let _ = answer.send(done);
            }
        });
        jobs
    }

    const UNAVAILABLE: &str = "the system's clipboard is not available";

    impl super::Clipboard for SystemClipboard {
        fn write(&self, text: &str) -> Result<(), String> {
            let (answer, done) = mpsc::channel();
            {
                let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
                let sent = jobs
                    .get_or_insert_with(start)
                    .send((text.to_owned(), answer));
                // The thread ended: a new one takes the copy.
                if let Err(mpsc::SendError(job)) = sent {
                    let fresh = start();
                    let _ = fresh.send(job);
                    *jobs = Some(fresh);
                }
            }
            done.recv().map_err(|_| UNAVAILABLE.to_owned())?
        }
    }
}

/// A smoke run's: it never touches the system's clipboard.
#[cfg(feature = "smoke")]
pub struct NoClipboard;

#[cfg(feature = "smoke")]
impl Clipboard for NoClipboard {
    fn write(&self, _text: &str) -> Result<(), String> {
        Err("a smoke run does not touch the clipboard".to_owned())
    }
}

/// The decisions, managed by Tauri: the tracker, the clipboard, and the journal's folder.
pub struct Decisions {
    desk: Arc<dyn Desk>,
    clipboard: Arc<dyn Clipboard>,
    /// Where the journal is: `None` keeps no journal.
    dir: Option<PathBuf>,
    /// In place of the native dialog: a smoke run's, which says no, or a test's.
    confirm: Option<Arc<dyn Confirm>>,
    now: Arc<dyn Fn() -> chrono::DateTime<chrono::Utc> + Send + Sync>,
    /// One decision at a time: two clicks never write two comments at once.
    writing: Mutex<()>,
}

impl Decisions {
    pub fn new(
        desk: Arc<dyn Desk>,
        clipboard: Arc<dyn Clipboard>,
        dir: Option<PathBuf>,
    ) -> Decisions {
        Decisions {
            desk,
            clipboard,
            dir,
            confirm: None,
            now: Arc::new(chrono::Utc::now),
            writing: Mutex::new(()),
        }
    }

    /// The questions answered by `confirm` instead of a native dialog.
    #[cfg(any(test, feature = "smoke"))]
    pub fn with_confirm(mut self, confirm: Arc<dyn Confirm>) -> Decisions {
        self.confirm = Some(confirm);
        self
    }

    /// On a clock of the test's own.
    #[cfg(test)]
    pub fn with_clock(
        mut self,
        now: Arc<dyn Fn() -> chrono::DateTime<chrono::Utc> + Send + Sync>,
    ) -> Decisions {
        self.now = now;
        self
    }

    /// The decision of `request`: read again, planned, confirmed when irreversible, written; every outcome in the
    /// journal. The confirmation's summary is the core's, from the task read now, not from the webview's arguments.
    fn decide(
        &self,
        request: &DecisionRequest<'_>,
        confirm: &dyn Confirm,
        catalog: &Catalog,
        said: &dyn Fn(&DecideError) -> String,
    ) -> DoneView {
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut done = DoneView {
            at: (self.now)().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            number: request.number,
            title: String::new(),
            decision: gate_decision(request),
            option: request.option.map(str::to_owned),
            outcome: DecidedOutcome::Failed,
            status: None,
            comment_url: None,
            reason: None,
        };
        let ready = match self.desk.prepare(request) {
            Ok(ready) => ready,
            Err(error) => {
                done.outcome = match error {
                    DecideError::Changed(_) => DecidedOutcome::Changed,
                    _ => DecidedOutcome::Failed,
                };
                done.reason = Some(said(&error));
                return self.record(done, request.words);
            }
        };
        done.title = crate::ipc::line(&ready.detail().task.title);
        if ready.detail().irreversible
            && !confirm.confirm(
                &catalog.message("decide-confirm-title"),
                &summary(ready.as_ref(), catalog),
            )
        {
            done.outcome = DecidedOutcome::Declined;
            return self.record(done, request.words);
        }
        match ready.write() {
            Ok(written) => {
                done.outcome = DecidedOutcome::Written;
                done.status = written.status.map(StatusView::from);
                done.comment_url = written.comment_url;
            }
            Err(DecideError::NotWritten(ApplyError::StatusNotWritten { written, error })) => {
                done.outcome = DecidedOutcome::Partial;
                done.comment_url = written.comment_url;
                done.reason = Some(error);
            }
            Err(error) => done.reason = Some(said(&error)),
        }
        self.record(done, request.words)
    }

    /// Appends `done` to the journal, and gives it back. A journal not written does not undo a write: it is said on
    /// the standard error, as the console's.
    fn record(&self, done: DoneView, words: Option<&str>) -> DoneView {
        let Some(dir) = &self.dir else {
            return done;
        };
        let entry = Entry {
            done,
            words: words.map(str::to_owned),
        };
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
            eprintln!("decisions: the journal was not written: {error}");
        }
        entry.done
    }

    /// The journal's lines from `from` on, to the second, oldest first: the dailies' answers (#479). A decision being
    /// written finishes first, so its line is there. A line that does not read is skipped.
    pub fn since(&self, from: chrono::DateTime<chrono::Utc>) -> Vec<Entry> {
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(text) = self
            .dir
            .as_ref()
            .and_then(|dir| fs::read_to_string(dir.join(JOURNAL)).ok())
        else {
            return Vec::new();
        };
        text.lines()
            .filter_map(|line| serde_json::from_str::<Entry>(line).ok())
            .filter(|entry| {
                chrono::DateTime::parse_from_rfc3339(&entry.done.at)
                    .is_ok_and(|at| at.timestamp() >= from.timestamp())
            })
            .collect()
    }

    /// «Done today»: the journal's decisions of the local day, oldest first. A line that does not read is skipped.
    pub fn today(&self) -> Vec<DoneView> {
        let Some(text) = self
            .dir
            .as_ref()
            .and_then(|dir| fs::read_to_string(dir.join(JOURNAL)).ok())
        else {
            return Vec::new();
        };
        let local = |at: &str| {
            chrono::DateTime::parse_from_rfc3339(at)
                .ok()
                .map(|at| at.with_timezone(&chrono::Local).date_naive())
        };
        let today = (self.now)().with_timezone(&chrono::Local).date_naive();
        text.lines()
            .filter_map(|line| serde_json::from_str::<DoneView>(line).ok())
            .filter(|done| local(&done.at) == Some(today))
            .collect()
    }
}

fn gate_decision(request: &DecisionRequest<'_>) -> GateDecision {
    match request.verdict {
        regia_core::decision::Verdict::Approve => GateDecision::Approve,
        regia_core::decision::Verdict::Discard => GateDecision::Discard,
        regia_core::decision::Verdict::Answer => GateDecision::Answer,
    }
}

/// What the native confirmation says: the task, the comment and the status the core will write, from the task read
/// now (threat model T01, T17).
fn summary(ready: &dyn Ready, catalog: &Catalog) -> String {
    let task = &ready.detail().task;
    let mut lines = vec![format!(
        "#{} · {}",
        task.number,
        crate::ipc::line(&task.title)
    )];
    if let Some(comment) = &ready.plan().comment {
        lines.push(catalog.message_with("decide-confirm-comment", "body", comment));
    }
    lines.push(match ready.plan().status {
        Some(status) => catalog.message_with(
            "decide-confirm-status",
            "status",
            &catalog.message(&format!("state-{}", status.id())),
        ),
        None => catalog.message("decide-confirm-no-status"),
    });
    lines.push(catalog.message("decide-confirm-question"));
    lines.join("\n\n")
}

/// An issue number as the webview may send it: from 1.
fn number(task_ref: u32) -> Result<u64, String> {
    (task_ref > 0)
        .then_some(u64::from(task_ref))
        .ok_or_else(|| "not an issue number".to_owned())
}

/// An error of the tracker's configuration in the catalog's words and the app's language, as the brief says it; any
/// other as it is.
fn said(error: &DecideError, store: &Store) -> String {
    match error {
        DecideError::Format(error) => config_message(error, &Catalog::new(store.load().speaks())),
        other => other.to_string(),
    }
}

/// The memo's pane: task `task_ref`, read now, with its memo and what each choice writes. Off the main thread: reading
/// the tracker takes seconds.
#[tauri::command(async, rename_all = "snake_case")]
pub fn get_task(
    decisions: State<'_, Decisions>,
    store: State<'_, Store>,
    task_ref: u32,
) -> Result<TaskDetailView, String> {
    let detail = decisions
        .desk
        .task(number(task_ref)?)
        .map_err(|error| said(&error, &store))?;
    Ok(TaskDetailView::from(&detail))
}

/// The owner's decision on task `task_ref` (threat model §3.4): `option` is the letter of one of the memo's options;
/// `answer_text` is the answer in the owner's words without one, and the reason after it with one; `spec_hash` is the
/// version `get_task` gave. The answer says what was written; arguments of another shape are refused before the core.
#[tauri::command(async, rename_all = "snake_case")]
#[allow(
    clippy::too_many_arguments,
    reason = "a command's arguments are the IPC's, one by one, as the threat model lists them (§3.4)"
)]
pub fn decide_gate<R: Runtime>(
    app: AppHandle<R>,
    decisions: State<'_, Decisions>,
    store: State<'_, Store>,
    task_ref: u32,
    decision: GateDecision,
    option: Option<String>,
    answer_text: Option<String>,
    spec_hash: String,
) -> Result<DoneView, String> {
    let number = number(task_ref)?;
    if option.as_deref().is_some_and(|letter| {
        !(letter.len() == 1 && letter.bytes().all(|b| b.is_ascii_uppercase()))
    }) {
        return Err("not an option's letter".to_owned());
    }
    if answer_text
        .as_deref()
        .is_some_and(|text| text.len() > MAX_ANSWER_BYTES)
    {
        return Err(format!(
            "the answer is longer than {MAX_ANSWER_BYTES} bytes"
        ));
    }
    if !(spec_hash.len() == 64 && spec_hash.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err("not a version of the task".to_owned());
    }
    let (words, why) = match option {
        Some(_) => (None, answer_text.as_deref()),
        None => (answer_text.as_deref(), None),
    };
    let request = DecisionRequest {
        number,
        verdict: decision.into(),
        option: option.as_deref(),
        words,
        why,
        spec_hash: &spec_hash,
    };
    let catalog = Catalog::new(store.load().speaks());
    let confirm: Arc<dyn Confirm> = decisions
        .confirm
        .clone()
        .unwrap_or_else(|| Arc::new(Native { app }));
    let said = |error: &DecideError| said(error, &store);
    Ok(decisions.decide(&request, confirm.as_ref(), &catalog, &said))
}

/// «Copy for chat» (R08): the context pack of task `task_ref`, composed by the core in the app's language and written
/// to the clipboard by the core; the webview hears only whether it was.
#[tauri::command(async, rename_all = "snake_case")]
pub fn copy_context_pack(
    decisions: State<'_, Decisions>,
    store: State<'_, Store>,
    task_ref: u32,
) -> Result<(), String> {
    let detail = decisions
        .desk
        .task(number(task_ref)?)
        .map_err(|error| said(&error, &store))?;
    let text = regia_runtime::pack_of(&detail, &Catalog::new(store.load().speaks()));
    decisions.clipboard.write(&text)
}

#[cfg(test)]
pub(crate) mod tests;
