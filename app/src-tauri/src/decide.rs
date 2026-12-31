//! The memo's decisions in the app (#477; F033 and F059 of the inventory): `get_task` reads a task and its memo,
//! `decide_gate` writes the owner's decision with the CLI's calls, `copy_context_pack` puts the task's context pack on
//! the clipboard (R08).
//!
//! The webview sends a number, a decision, a letter, words and the version it showed, nothing else. The core reads the
//! task again, plans the writes on what the tracker says now (`regia_runtime::decision`), asks the native confirmation
//! of an irreversible decision (threat model §3.8, V26), and keeps every outcome in the decisions' journal, next to the
//! console's. A decision that is not irreversible asks nothing: the webview's eight seconds to undo come first, and
//! the write starts only after them.
//!
//! The journal also says what is still in the queue (#968). An answer is the answer to one question: a task that waits
//! again is back, and only a read too early to know the answer is corrected ([`Decisions::settle`]). A deferral
//! (`defer_gate`) lasts until the day ends on this machine, or until its task changes, across a restart too
//! ([`Decisions::today`]); it writes nothing to the tracker.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use jiff::{SignedDuration, Timestamp};
use regia_core::decision::{ApplyError, MAX_ANSWER_BYTES, Plan, Written};
use regia_core::time::{self, Zone};
use regia_core::{Brief, Status, Task};
use regia_i18n::Catalog;
use regia_runtime::{DecideError, DecisionRequest, Prepared, TaskDetail, config_message};
use tauri::{AppHandle, Runtime, State};

use crate::controller::{Confirm, Native};
use crate::ipc::{
    DecidedOutcome, DoneDecision, DoneView, GateDecision, StatusView, TaskDetailView,
};
use crate::settings::Store;

/// The decisions' journal, one JSON line per outcome, in the folder of the console's.
pub const JOURNAL: &str = "decision-journal.jsonl";

/// How long after a write the tracker may still give the status of before (#968). GitHub promises no figure: this is far
/// more than the seconds it takes, and far less than an agent needs to ask the same question again.
const STALE: SignedDuration = SignedDuration::from_mins(2);

/// The webview's seconds to undo (`UNDO_SECONDS`): a deferral reaches the core once they are over.
const UNDO: SignedDuration = SignedDuration::from_secs(8);

/// The question an answer or a deferral was about (#968): the task's status, the version of its spec and memo the owner
/// saw, and when the tracker said it changed last.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Question {
    pub status: Option<StatusView>,
    pub spec_hash: String,
    pub updated_at: String,
}

impl Question {
    fn of(detail: &TaskDetail) -> Question {
        Question {
            status: detail.task.status.map(StatusView::from),
            spec_hash: detail.spec_hash.clone(),
            updated_at: detail.task.updated_at.clone(),
        }
    }

    /// Whether `task`, as a read of the whole queue gives it, may ask something else by now: another status, or a change
    /// after the one the owner saw. A new memo is a comment, and a comment moves `updated_at`; so does one that asks
    /// nothing, and telling them apart would take a read of each deferred task.
    fn moved(&self, task: &Task) -> bool {
        let later = match (
            time::rfc3339(&self.updated_at),
            time::rfc3339(&task.updated_at),
        ) {
            (Some(seen), Some(now)) => now.timestamp() > seen.timestamp(),
            _ => self.updated_at != task.updated_at,
        };
        later || self.status != task.status.map(StatusView::from)
    }
}

/// A line of the journal: the decision or the deferral as the core answered it; the owner's words when the answer had no
/// option, which the dailies' note quotes (#479); and the question it was about (#968). A line written before either was
/// kept reads without it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    #[serde(flatten)]
    pub done: DoneView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<Question>,
}

impl Entry {
    pub(crate) fn at(&self) -> Option<Timestamp> {
        time::rfc3339(&self.done.at).map(|at| at.timestamp())
    }

    fn deferral(&self) -> bool {
        self.done.decision == DoneDecision::Defer
    }

    /// The answer reached the tracker: all of it, or its comment alone.
    fn reached(&self) -> bool {
        matches!(
            self.done.outcome,
            DecidedOutcome::Written | DecidedOutcome::Partial
        )
    }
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
    /// Where the journal is: `None` keeps it in memory.
    dir: Option<PathBuf>,
    /// The lines the journal did not take, for as long as the app is on: what was answered stays answered (#968).
    unsaved: Mutex<Vec<Entry>>,
    /// The title and the question of each task as `get_task` last gave it: what a deferral is about.
    shown: Mutex<BTreeMap<u64, (String, Question)>>,
    /// When the app started.
    started: Timestamp,
    /// In place of the native dialog: a smoke run's, which says no, or a test's.
    confirm: Option<Arc<dyn Confirm>>,
    now: Arc<dyn Fn() -> Timestamp + Send + Sync>,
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
            unsaved: Mutex::default(),
            shown: Mutex::default(),
            started: Timestamp::now(),
            confirm: None,
            now: Arc::new(Timestamp::now),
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
    pub fn with_clock(mut self, now: Arc<dyn Fn() -> Timestamp + Send + Sync>) -> Decisions {
        self.started = now();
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
            option: request.option.map(str::to_owned),
            ..blank(
                request.number,
                gate_decision(request).into(),
                DecidedOutcome::Failed,
            )
        };
        let ready = match self.desk.prepare(request) {
            Ok(ready) => ready,
            Err(error) => {
                done.outcome = match error {
                    DecideError::Changed(_) => DecidedOutcome::Changed,
                    _ => DecidedOutcome::Failed,
                };
                done.reason = Some(said(&error));
                return self.record((self.now)(), done, request.words, None);
            }
        };
        let question = Some(Question::of(ready.detail()));
        done.title = crate::ipc::line(&ready.detail().task.title);
        if ready.detail().irreversible
            && !confirm.confirm(
                &catalog.message("decide-confirm-title"),
                &summary(ready.as_ref(), catalog),
            )
        {
            done.outcome = DecidedOutcome::Declined;
            return self.record((self.now)(), done, request.words, question);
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
        // The time is the outcome's: the native confirmation may have waited for minutes.
        self.record((self.now)(), done, request.words, question)
    }

    /// The deferral of task `number` in the version `spec_hash`, as `get_task` showed it (#968): a line of the journal,
    /// and nothing read or written on the tracker. Its time is the owner's press, eight seconds ago, so one made just
    /// before midnight is not of the day after.
    fn defer(&self, number: u64, spec_hash: &str) -> Result<DoneView, String> {
        let shown = self
            .shown
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&number)
            .cloned();
        // Before the wait for a decision being written, which may last as long as the system's window.
        let at = (self.now)();
        let (title, question) = shown
            .filter(|(_, question)| question.spec_hash == spec_hash)
            .ok_or_else(|| format!("#{number} was not shown in that version"))?;
        if !matches!(
            question.status,
            Some(StatusView::Decision | StatusView::Proposal)
        ) {
            return Err(format!("#{number} does not wait for the owner"));
        }
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let done = DoneView {
            title,
            ..blank(number, DoneDecision::Defer, DecidedOutcome::Deferred)
        };
        Ok(self.record(
            at.checked_sub(UNDO).unwrap_or(at),
            done,
            None,
            Some(question),
        ))
    }

    /// Keeps task `detail` as the memo's pane shows it.
    fn show(&self, detail: &TaskDetail) {
        let shown = (crate::ipc::line(&detail.task.title), Question::of(detail));
        self.shown
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(detail.task.number, shown);
    }

    /// Appends `done`, of the instant `at`, to the journal, and gives it back dated. A journal not written does not undo
    /// a write: it is said on the standard error, as the console's, and the line stays in memory.
    fn record(
        &self,
        at: Timestamp,
        mut done: DoneView,
        words: Option<&str>,
        question: Option<Question>,
    ) -> DoneView {
        done.at = stamp(at);
        let entry = Entry {
            done,
            words: words.map(str::to_owned),
            question,
        };
        let line = serde_json::to_string(&entry).unwrap_or_default();
        let appended = self.dir.as_ref().map(|dir| {
            fs::create_dir_all(dir)
                .and_then(|()| {
                    fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(dir.join(JOURNAL))
                })
                .and_then(|mut file| writeln!(file, "{line}"))
        });
        if let Some(Err(error)) = &appended {
            eprintln!("decisions: the journal was not written: {error}");
        }
        let view = dated(&entry.done, at);
        if !matches!(appended, Some(Ok(()))) {
            self.unsaved
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(entry);
        }
        view
    }

    /// The journal's lines, oldest first, then those it did not take. A line that does not read is skipped.
    fn lines(&self) -> Vec<Entry> {
        let text = self
            .dir
            .as_ref()
            .and_then(|dir| fs::read_to_string(dir.join(JOURNAL)).ok())
            .unwrap_or_default();
        let unsaved = self.unsaved.lock().unwrap_or_else(PoisonError::into_inner);
        text.lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .chain(unsaved.iter().cloned())
            .collect()
    }

    /// Takes out of the queue of `brief`, whose read began at `began`, the tasks it still has there only because it is
    /// older than the owner's answer, and those whose answer left the status as it was (#968). Any other task that waits
    /// is asking, whatever was answered before.
    pub fn settle(&self, brief: &mut Brief, began: Timestamp) {
        let lines = self.lines();
        let answered: Vec<u64> = brief
            .waiting_on_owner
            .iter()
            .map(|entry| &entry.task)
            .filter(|task| {
                lines
                    .iter()
                    .rev()
                    .find(|line| line.done.number == task.number && line.reached())
                    .is_some_and(|line| self.answers(line, task, began))
            })
            .map(|task| task.number)
            .collect();
        for section in [&mut brief.waiting_on_owner, &mut brief.session] {
            section.retain(|entry| !answered.contains(&entry.task.number));
        }
    }

    /// Whether the answer of `line` is the answer to what `task` asks, in a read that began at `began`. With the status
    /// written, only while the read may be older than the write. With the comment alone (half written, or a session's
    /// road that leaves the status to the agents) for as long as the app is on, or the day: answering again would make
    /// two comments. Another status is another question; behind the same one the task is read once more, and another
    /// memo or spec is another question. With no answer from the tracker, the question is taken for the one answered.
    fn answers(&self, line: &Entry, task: &Task, began: Timestamp) -> bool {
        let (Some(question), Some(at)) = (&line.question, line.at()) else {
            return false;
        };
        let lasts = if line.done.status.is_some() {
            at.checked_add(STALE).is_ok_and(|until| began < until)
        } else {
            at >= self.started || same_day(at, (self.now)())
        };
        if !lasts || question.status != task.status.map(StatusView::from) {
            return false;
        }
        match self.desk.task(task.number) {
            Ok(now) if now.task.status.is_some_and(Status::waits_on_owner) => {
                let now = Question::of(&now);
                now.status == question.status && now.spec_hash == question.spec_hash
            }
            _ => true,
        }
    }

    /// The journal's lines from `from` on, to the second, oldest first: the dailies' answers (#479). A decision being
    /// written finishes first, so its line is there. A line that does not read is skipped.
    pub fn since(&self, from: Timestamp) -> Vec<Entry> {
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut lines = self.lines();
        lines.retain(|line| {
            line.at()
                .is_some_and(|at| at.as_second() >= from.as_second())
        });
        lines
    }

    /// «Done today»: the journal's decisions of the local day, oldest first, and of its deferrals those that still hold
    /// their task out of the queue of `brief` (#968): the last thing done to a task that waits, and did not move since.
    pub fn today(&self, brief: &Brief) -> Vec<DoneView> {
        let (lines, now) = (self.lines(), (self.now)());
        let holds = |index: usize, line: &Entry| {
            let number = line.done.number;
            !lines[index + 1..]
                .iter()
                .any(|later| later.done.number == number)
                && brief
                    .waiting_on_owner
                    .iter()
                    .find(|entry| entry.task.number == number)
                    .zip(line.question.as_ref())
                    .is_some_and(|(entry, question)| !question.moved(&entry.task))
        };
        lines
            .iter()
            .enumerate()
            .filter_map(|(index, line)| {
                let at = line.at().filter(|at| same_day(*at, now))?;
                (!line.deferral() || holds(index, line)).then(|| dated(&line.done, at))
            })
            .collect()
    }
}

/// A row of the journal with nothing written yet.
fn blank(number: u64, decision: DoneDecision, outcome: DecidedOutcome) -> DoneView {
    DoneView {
        at: String::new(),
        until: None,
        number,
        title: String::new(),
        decision,
        option: None,
        outcome,
        status: None,
        comment_url: None,
        reason: None,
    }
}

fn stamp(at: Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Whether two instants fall on the same day of this machine.
pub(crate) fn same_day(a: Timestamp, b: Timestamp) -> bool {
    Zone::System.local(a).date() == Zone::System.local(b).date()
}

/// `done`, made at `at`, with the end of its day on this machine: the next midnight, or where the clock skips it the
/// instant it does.
fn dated(done: &DoneView, at: Timestamp) -> DoneView {
    let day = Zone::System.local(at).date();
    let midnight = day.tomorrow().unwrap_or(day).at(0, 0, 0, 0);
    let offset = Zone::System
        .offset_of_local(midnight)
        .unwrap_or_else(|| Zone::System.offset(at));
    DoneView {
        until: Some(stamp(time::at(midnight, offset))),
        ..done.clone()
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
    decisions.show(&detail);
    Ok(TaskDetailView::from(&detail))
}

/// A version of a task, as `get_task` gives it: a SHA-256 in hex.
fn version(spec_hash: &str) -> Result<(), String> {
    (spec_hash.len() == 64 && spec_hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(())
        .ok_or_else(|| "not a version of the task".to_owned())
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
    version(&spec_hash)?;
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

/// «Defer» (#968, threat model §3.4), once its seconds to undo are over: the core keeps on this machine that task
/// `task_ref`, in the version `spec_hash` `get_task` gave, is out of the queue until the day ends. The title and the
/// question come from what the core showed, not from the webview, and nothing goes to the tracker.
#[tauri::command(async, rename_all = "snake_case")]
pub fn defer_gate(
    decisions: State<'_, Decisions>,
    task_ref: u32,
    spec_hash: String,
) -> Result<DoneView, String> {
    let number = number(task_ref)?;
    version(&spec_hash)?;
    decisions.defer(number, &spec_hash)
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
