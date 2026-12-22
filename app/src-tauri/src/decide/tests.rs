//! The decisions on a tracker of paper: synthetic tasks, a memo of the core's corpus, writes recorded and never sent.
//! The real sequence of calls is proved on a fake `gh`, next to the CLI's, by the conformance test `decision_cross`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use regia_core::decision::{self, Answer, ApplyError, Plan, Written};
use regia_core::{IssueState, Status, Task, read_memo, spec_hash};
use regia_i18n::{Catalog, Language};
use regia_runtime::{DecideError, DecisionRequest, TaskDetail};

use super::{Clipboard, Decisions, Desk, JOURNAL, Ready};
use crate::controller::tests::Answer as Confirmation;
use crate::ipc::{DecidedOutcome, GateDecision, StatusView, TaskDetailView};

/// A memo of three options, B recommended, from the core's corpus: its words are format v1's, which stay out of the
/// app's sources.
pub(crate) const MEMO: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/regia-core/corpus/memo/single.md"
));

pub(crate) fn task(number: u64, status: Status, title: &str) -> Task {
    Task {
        number,
        title: title.to_owned(),
        state: IssueState::Open,
        state_reason: None,
        status: Some(status),
        project: Some("alpha".to_owned()),
        project_field: None,
        maturity: None,
        objective: false,
        labels: Vec::new(),
        parent: None,
        sub_issues: Vec::new(),
        blocked_by: Vec::new(),
        blocked_by_total: 0,
        url: format!("https://github.com/example/tracker/issues/{number}"),
        updated_at: "2026-12-20T09:00:00Z".to_owned(),
        created_at: None,
        closed_at: None,
        due: None,
    }
}

/// A task waiting for the owner, with `memo` when given, as `regia_runtime::load_task` would read it.
pub(crate) fn detail(number: u64, status: Status, memo: Option<&str>) -> TaskDetail {
    let task = task(number, status, &format!("Synthetic task {number}"));
    let body = "A synthetic spec.".to_owned();
    TaskDetail {
        spec_hash: spec_hash(&task.title, &body, memo),
        url: Some(task.url.clone()),
        task,
        body,
        memo: memo.map(|text| read_memo(text).expect("a memo of the corpus")),
        memo_at: memo.map(|_| "2026-12-21T08:00:00Z".to_owned()),
        waiting_on: Vec::new(),
        irreversible: false,
        session: false,
    }
}

/// The tracker of paper: its tasks, the plans it was asked to write, and whether the status fails after the comment.
#[derive(Default)]
pub(crate) struct Paper {
    pub tasks: Mutex<BTreeMap<u64, TaskDetail>>,
    pub writes: Arc<Mutex<Vec<(u64, Plan)>>>,
    pub status_fails: Arc<AtomicBool>,
}

impl Paper {
    pub(crate) fn with(tasks: impl IntoIterator<Item = TaskDetail>) -> Arc<Paper> {
        let paper = Paper::default();
        *paper.tasks.lock().unwrap() = tasks
            .into_iter()
            .map(|detail| (detail.task.number, detail))
            .collect();
        Arc::new(paper)
    }

    pub(crate) fn written(&self) -> Vec<(u64, Plan)> {
        self.writes.lock().unwrap().clone()
    }
}

struct PaperReady {
    detail: TaskDetail,
    plan: Plan,
    writes: Arc<Mutex<Vec<(u64, Plan)>>>,
    status_fails: bool,
}

impl Ready for PaperReady {
    fn detail(&self) -> &TaskDetail {
        &self.detail
    }

    fn plan(&self) -> &Plan {
        &self.plan
    }

    fn write(&self) -> Result<Written, DecideError> {
        let number = self.detail.task.number;
        self.writes
            .lock()
            .unwrap()
            .push((number, self.plan.clone()));
        let comment_url = self
            .plan
            .comment
            .as_ref()
            .map(|_| format!("{}#issuecomment-9301", self.detail.task.url));
        if self.status_fails && self.plan.comment.is_some() {
            return Err(DecideError::NotWritten(ApplyError::StatusNotWritten {
                written: Written {
                    comment_url,
                    comment_id: Some(9301),
                    status: None,
                },
                error: "the tracker did not answer".to_owned(),
            }));
        }
        Ok(Written {
            comment_url,
            comment_id: Some(9301),
            status: self.plan.status,
        })
    }
}

impl Desk for Paper {
    fn task(&self, number: u64) -> Result<TaskDetail, DecideError> {
        let tasks = self.tasks.lock().unwrap();
        tasks
            .get(&number)
            .cloned()
            .ok_or(DecideError::NotFound(number))
    }

    /// `regia_runtime::prepare`'s checks, on paper: the version, the letter of a memo of one question, the core's plan.
    fn prepare(&self, request: &DecisionRequest<'_>) -> Result<Box<dyn Ready>, DecideError> {
        let detail = self.task(request.number)?;
        if detail.spec_hash != request.spec_hash {
            return Err(DecideError::Changed(request.number));
        }
        let plan = {
            let option = match request.option {
                None => None,
                Some(letter) => {
                    let questions = detail.memo.as_ref().map(|memo| &memo.questions);
                    let option =
                        questions
                            .filter(|questions| questions.len() == 1)
                            .and_then(|questions| {
                                questions[0]
                                    .options
                                    .iter()
                                    .find(|option| option.letter == letter)
                            });
                    Some(option.ok_or_else(|| DecideError::NoOption {
                        number: request.number,
                        letter: letter.to_owned(),
                    })?)
                }
            };
            let answer = Answer {
                option,
                words: request.words,
                why: request.why,
            };
            decision::plan(detail.task.status, detail.session, request.verdict, &answer)?
        };
        Ok(Box::new(PaperReady {
            detail,
            plan,
            writes: Arc::clone(&self.writes),
            status_fails: self.status_fails.load(Ordering::SeqCst),
        }))
    }
}

/// The clipboard of a test: what was copied, never the system's.
#[derive(Default)]
pub(crate) struct Recorded {
    pub copied: Mutex<Vec<String>>,
}

impl Clipboard for Recorded {
    fn write(&self, text: &str) -> Result<(), String> {
        self.copied.lock().unwrap().push(text.to_owned());
        Ok(())
    }
}

/// A folder of the test's own under `target/`, empty.
pub(crate) fn folder(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../target/test-decisions/{name}-{}",
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// No task, no journal, a clipboard of paper and a confirmation that says no: the decisions of a test about something
/// else.
pub(crate) fn quiet() -> Decisions {
    Decisions::new(Paper::with([]), Arc::new(Recorded::default()), None)
        .with_confirm(Confirmation::new(false))
}

fn catalog() -> Catalog {
    Catalog::new(Language::En)
}

fn request<'a>(
    detail: &'a TaskDetail,
    verdict: decision::Verdict,
    option: Option<&'a str>,
) -> DecisionRequest<'a> {
    DecisionRequest {
        number: detail.task.number,
        verdict,
        option,
        words: None,
        why: None,
        spec_hash: &detail.spec_hash,
    }
}

fn said(error: &DecideError) -> String {
    error.to_string()
}

fn journal(dir: &std::path::Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(dir.join(JOURNAL))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// V26 (threat model §3.8): an irreversible decision asks the native confirmation with the core's summary, and
/// without the yes writes nothing; the journal keeps the refusal. With the yes, the writes are the planned ones.
#[test]
fn an_irreversible_decision_writes_only_after_the_native_yes() {
    let mut gate = detail(5, Status::Decision, Some(MEMO));
    gate.irreversible = true;
    let paper = Paper::with([gate.clone()]);
    let dir = folder("irreversible");
    let no = Confirmation::new(false);
    let decisions = Decisions::new(
        Arc::clone(&paper) as Arc<dyn Desk>,
        Arc::new(Recorded::default()),
        Some(dir.clone()),
    );
    let ask = request(&gate, decision::Verdict::Answer, Some("A"));
    let done = decisions.decide(&ask, no.as_ref(), &catalog(), &said);
    assert_eq!(done.outcome, DecidedOutcome::Declined);
    assert!(
        paper.written().is_empty(),
        "nothing written without the yes"
    );
    let asked = no.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "asked once");
    for words in ["#5 · Synthetic task 5", ") drop the cache now", "Approved"] {
        assert!(
            asked[0].contains(words),
            "the summary says {words:?}: {}",
            asked[0]
        );
    }

    let yes = Confirmation::new(true);
    let done = decisions.decide(&ask, yes.as_ref(), &catalog(), &said);
    assert_eq!(done.outcome, DecidedOutcome::Written);
    assert_eq!(done.status, Some(StatusView::Approved));
    let written = paper.written();
    assert_eq!(written.len(), 1);
    assert!(
        written[0]
            .1
            .comment
            .as_deref()
            .is_some_and(|comment| comment.ends_with("A) drop the cache now")),
        "{written:?}"
    );
    let outcomes: Vec<_> = journal(&dir)
        .iter()
        .map(|entry| entry["outcome"].clone())
        .collect();
    assert_eq!(outcomes, ["declined", "written"]);
}

/// A decision that can be undone asks nothing: the webview's eight seconds came before the call.
#[test]
fn a_reversible_decision_asks_nothing() {
    let gate = detail(5, Status::Decision, Some(MEMO));
    let paper = Paper::with([gate.clone()]);
    let no = Confirmation::new(false);
    let decisions = Decisions::new(
        Arc::clone(&paper) as Arc<dyn Desk>,
        Arc::new(Recorded::default()),
        None,
    );
    let mut ask = request(&gate, decision::Verdict::Answer, Some("B"));
    ask.why = Some("a week is enough");
    let done = decisions.decide(&ask, no.as_ref(), &catalog(), &said);
    assert_eq!(done.outcome, DecidedOutcome::Written);
    assert!(no.asked.lock().unwrap().is_empty(), "no question");
    let comment = paper.written()[0].1.comment.clone().unwrap();
    assert!(
        comment.contains("B) keep it for a week") && comment.ends_with("\n\na week is enough"),
        "{comment}"
    );
}

/// T17: a task changed after the owner read it is not written, and the journal says so; a letter the memo does not
/// have, a Decision approved instead of answered, a task that does not wait: nothing written, each said.
#[test]
fn what_the_core_refuses_writes_nothing() {
    let gate = detail(5, Status::Decision, Some(MEMO));
    let started = detail(6, Status::InProgress, None);
    let paper = Paper::with([gate.clone(), started.clone()]);
    let dir = folder("refused");
    let decisions = Decisions::new(
        Arc::clone(&paper) as Arc<dyn Desk>,
        Arc::new(Recorded::default()),
        Some(dir.clone()),
    );
    let no = Confirmation::new(false);
    let mut stale = request(&gate, decision::Verdict::Answer, Some("A"));
    let old = "0".repeat(64);
    stale.spec_hash = &old;
    let cases = [
        (stale, DecidedOutcome::Changed, "changed after it was read"),
        (
            request(&gate, decision::Verdict::Answer, Some("D")),
            DecidedOutcome::Failed,
            "no option D",
        ),
        (
            request(&gate, decision::Verdict::Approve, None),
            DecidedOutcome::Failed,
            "approve and discard are a Proposal's",
        ),
        (
            request(&started, decision::Verdict::Approve, None),
            DecidedOutcome::Failed,
            "does not wait for the owner",
        ),
    ];
    for (ask, outcome, reason) in cases {
        let done = decisions.decide(&ask, no.as_ref(), &catalog(), &said);
        assert_eq!(done.outcome, outcome, "{ask:?}");
        assert!(
            done.reason
                .as_deref()
                .is_some_and(|said| said.contains(reason)),
            "{done:?}"
        );
    }
    assert!(paper.written().is_empty());
    assert_eq!(journal(&dir).len(), 4, "every outcome in the journal");
    assert!(no.asked.lock().unwrap().is_empty());
}

/// The comment written and the status not: the outcome says so with the comment's address, so the webview never
/// writes the comment again.
#[test]
fn a_status_not_written_is_partial() {
    let gate = detail(5, Status::Decision, Some(MEMO));
    let paper = Paper::with([gate.clone()]);
    paper.status_fails.store(true, Ordering::SeqCst);
    let decisions = Decisions::new(
        Arc::clone(&paper) as Arc<dyn Desk>,
        Arc::new(Recorded::default()),
        None,
    );
    let done = decisions.decide(
        &request(&gate, decision::Verdict::Answer, Some("C")),
        Confirmation::new(false).as_ref(),
        &catalog(),
        &said,
    );
    assert_eq!(done.outcome, DecidedOutcome::Partial);
    assert_eq!(
        done.comment_url.as_deref(),
        Some("https://github.com/example/tracker/issues/5#issuecomment-9301")
    );
    assert_eq!(done.reason.as_deref(), Some("the tracker did not answer"));
}

/// «Done today»: the journal's decisions of the local day, with their choice and outcome; yesterday's stay out.
#[test]
fn done_today_reads_the_journal_of_the_day() {
    let gate = detail(5, Status::Decision, Some(MEMO));
    let proposal = detail(4, Status::Proposal, None);
    let paper = Paper::with([gate.clone(), proposal.clone()]);
    let dir = folder("today");
    let clock = Arc::new(Mutex::new(
        chrono::DateTime::parse_from_rfc3339("2026-12-21T12:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc),
    ));
    let now = Arc::clone(&clock);
    let decisions = Decisions::new(
        Arc::clone(&paper) as Arc<dyn Desk>,
        Arc::new(Recorded::default()),
        Some(dir),
    )
    .with_clock(Arc::new(move || *now.lock().unwrap()));
    let no = Confirmation::new(false);
    decisions.decide(
        &request(&proposal, decision::Verdict::Discard, None),
        no.as_ref(),
        &catalog(),
        &said,
    );
    *clock.lock().unwrap() += chrono::Duration::days(1);
    decisions.decide(
        &request(&gate, decision::Verdict::Answer, Some("B")),
        no.as_ref(),
        &catalog(),
        &said,
    );
    let today = decisions.today();
    assert_eq!(today.len(), 1, "yesterday's discard stays out: {today:?}");
    let done = &today[0];
    assert_eq!(
        (
            done.number,
            done.decision,
            done.option.as_deref(),
            done.outcome,
            done.status
        ),
        (
            5,
            GateDecision::Answer,
            Some("B"),
            DecidedOutcome::Written,
            Some(StatusView::Approved)
        )
    );
    assert_eq!(done.title, "Synthetic task 5");
}

/// The memo's pane: options in the memo's order, the recommended one marked and none chosen, what each writes as the
/// core plans it (D27), and the tasks the decision unblocks (#397/D20). A Proposal is approved or discarded with its
/// status alone; a Decision is answered, not approved.
#[test]
fn the_view_shows_the_memo_and_what_each_choice_writes() {
    let mut gate = detail(5, Status::Decision, Some(MEMO));
    gate.waiting_on = vec![task(8, Status::Approved, "Synthetic follower")];
    let view = TaskDetailView::from(&gate);
    let memo = view.memo.as_ref().expect("the memo");
    assert_eq!(memo.questions.len(), 1);
    let options = &memo.questions[0].options;
    let letters: Vec<_> = options
        .iter()
        .map(|option| option.letter.as_str())
        .collect();
    assert_eq!(letters, ["A", "B", "C"]);
    let recommended: Vec<_> = options.iter().map(|option| option.recommended).collect();
    assert_eq!(recommended, [false, true, false]);
    let writes = options[0].writes.as_ref().expect("A writes");
    assert!(
        writes
            .comment
            .as_deref()
            .is_some_and(|comment| comment.ends_with("A) drop the cache now"))
    );
    assert_eq!(writes.status, Some(StatusView::Approved));
    assert_eq!((view.approve.clone(), view.discard.clone()), (None, None));
    assert_eq!(view.blocks.len(), 1);
    assert_eq!(view.blocks[0].number, 8);
    assert_eq!(view.spec_hash, gate.spec_hash);
    assert!(
        view.answer_prefix
            .chars()
            .all(|c| c.is_alphabetic() || c == ':')
    );

    let proposal = TaskDetailView::from(&detail(4, Status::Proposal, None));
    assert!(proposal.memo.is_none());
    let approve = proposal.approve.expect("a Proposal is approved");
    let discard = proposal.discard.expect("and discarded");
    assert_eq!(
        (
            approve.comment,
            approve.status,
            discard.comment,
            discard.status
        ),
        (
            None,
            Some(StatusView::Approved),
            None,
            Some(StatusView::Discarded)
        )
    );
}
