//! The decisions on a tracker of paper: synthetic tasks, a memo of the core's corpus, writes recorded and never sent.
//! The real sequence of calls is proved on a fake `gh`, next to the CLI's, by the conformance test `decision_cross`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use jiff::{SignedDuration, Timestamp};
use regia_core::decision::{self, Answer, ApplyError, Plan, Written};
use regia_core::time::{self, Zone};
use regia_core::{
    Brief, BriefTask, DueMark, IssueState, Status, Task, TextPart, read_memo, spec_hash,
};
use regia_i18n::{Catalog, Language};
use regia_runtime::{DecideError, DecisionRequest, TaskDetail};

use super::{Clipboard, Decisions, Desk, JOURNAL, Ready};
use crate::controller::tests::Answer as Confirmation;
use crate::ipc::{DecidedOutcome, DoneDecision, StatusView, TaskDetailView};

/// A memo of three options, B recommended, from the core's corpus: its words are format v1's, which stay out of the
/// app's sources.
pub(crate) const MEMO: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/regia-core/corpus/memo/single.md"
));

/// Another question, of the same corpus.
const OTHER_MEMO: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/regia-core/corpus/memo/no-options.md"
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
        memo_text: memo.map(str::to_owned),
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
    /// How many times one task was read.
    pub reads: AtomicUsize,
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

    /// The tracker says `detail` of its task from now on; without one, it does not answer about any.
    fn says(&self, detail: Option<&TaskDetail>) {
        let mut tasks = self.tasks.lock().unwrap();
        match detail {
            Some(detail) => drop(tasks.insert(detail.task.number, detail.clone())),
            None => tasks.clear(),
        }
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
        self.reads.fetch_add(1, Ordering::SeqCst);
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
        "2026-12-21T12:00:00Z".parse::<jiff::Timestamp>().unwrap(),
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
    *clock.lock().unwrap() += jiff::SignedDuration::from_hours(24);
    decisions.decide(
        &request(&gate, decision::Verdict::Answer, Some("B")),
        no.as_ref(),
        &catalog(),
        &said,
    );
    let today = decisions.today(&crate::ipc::tests::brief());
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
            DoneDecision::Answer,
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

/// A memo of the core's corpus.
macro_rules! corpus {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/regia-core/corpus/memo/",
            $name,
            ".md"
        ))
    };
}

/// #969, acceptance 1 and 2: a memo with several questions gives each the number it has in the memo, and an answer by
/// those numbers, which the webview sends as words, is one comment, as it was sent, and the status.
#[test]
fn a_memo_with_several_questions_is_answered_by_their_numbers() {
    for (memo, letters, unread, sent) in [
        (
            corpus!("three-questions"),
            &["A", "C", "B"][..],
            &[][..],
            "1: A; 2: C; 3: B",
        ),
        (
            corpus!("first-unlettered"),
            &["A", "B"],
            &["1"],
            "2: A; 3: B",
        ),
    ] {
        let gate = detail(5, Status::Decision, Some(memo));
        let view = TaskDetailView::from(&gate);
        let shown = view.memo.expect("the memo");
        assert_eq!(shown.unread, unread);
        let answer = shown
            .questions
            .iter()
            .zip(letters)
            .map(|(question, letter)| format!("{}: {letter}", question.number.expect("a number")))
            .collect::<Vec<_>>()
            .join("; ");
        assert_eq!(answer, sent, "as the webview composes it (Memo.svelte)");
        assert!(
            shown
                .questions
                .iter()
                .flat_map(|question| &question.options)
                .all(|option| option.writes.is_none()),
            "no letter alone answers a memo with several questions"
        );

        let paper = Paper::with([gate.clone()]);
        let dir = folder("numbers");
        let decisions = Decisions::new(
            Arc::clone(&paper) as Arc<dyn Desk>,
            Arc::new(Recorded::default()),
            Some(dir.clone()),
        );
        let ask = DecisionRequest {
            words: Some(&answer),
            ..request(&gate, decision::Verdict::Answer, None)
        };
        let done = decisions.decide(&ask, Confirmation::new(false).as_ref(), &catalog(), &said);
        assert_eq!(done.outcome, DecidedOutcome::Written);
        let plan = Plan {
            comment: Some(format!("{} {sent}", view.answer_prefix)),
            status: Some(Status::Approved),
        };
        assert_eq!(paper.written(), [(5, plan)], "one comment, and no other");
        assert_eq!(journal(&dir)[0]["words"], sent);
    }
}

/// #969: in a memo with several questions the pane has each option to its end, also one whose title the core cuts; and
/// the recommended one marked, question by question.
#[test]
fn each_option_of_several_questions_is_whole() {
    let gate = detail(5, Status::Decision, Some(corpus!("three-questions")));
    let core = gate.memo.clone().expect("the memo").questions;
    let shown = TaskDetailView::from(&gate)
        .memo
        .expect("the memo")
        .questions;
    let (cut, long) = (&core[1].options[2], &shown[1].options[2]);
    assert!(cut.title.ends_with('…') && cut.detail.is_empty(), "{cut:?}");
    assert_eq!((&long.title, long.detail.as_str()), (&cut.text, ""));
    assert_eq!(shown[0].options[1].detail, core[0].options[1].detail);
    let recommended: Vec<Vec<&str>> = shown
        .iter()
        .map(|question| {
            let marked = question.options.iter().filter(|option| option.recommended);
            marked.map(|option| option.letter.as_str()).collect()
        })
        .collect();
    assert_eq!(recommended, [vec!["A"], vec!["C"], vec![]]);
}

/// #969: the pane has the memo's whole comment, as written but for the signature, with nothing hidden in it; and one
/// longer than the core's cap says that it is cut.
#[test]
fn the_whole_memo_reaches_the_pane() {
    let whole = |memo: &str| {
        let view = TaskDetailView::from(&detail(5, Status::Decision, Some(memo)));
        view.memo.expect("the memo").whole
    };
    let memo = corpus!("three-questions").replace("\r\n", "\n");
    let shown = whole(&memo);
    let (text, signature) = memo.split_at(shown.text.len());
    assert_eq!(shown.text, text);
    assert!(signature.contains("<!--") && !shown.text.contains("<!--"));
    let last = memo.lines().rfind(|line| line.starts_with("- **"));
    assert!(shown.text.ends_with(last.expect("the last field")));
    assert!(!shown.truncated);

    let hidden = whole(&memo.replacen("the plain one", "<b>the</b> \u{202e}plain one", 1));
    assert!(hidden.text.contains("<b>the</b> ‹U+202E›plain one"));
    let long = whole(&format!("{memo}\n{}", "x".repeat(300 * 1024)));
    assert!(long.truncated);
}

/// An option of more than 120 characters, whose title the core's reader cuts.
const LONG_OPTION: &str = "keep the old catalogue open to everyone for one more season, with a short note on each page that says where the new one is kept";

/// #972: with one question too, the pane has an option to its last word.
#[test]
fn an_option_is_whole_in_a_memo_of_one_question() {
    let memo = MEMO.replacen("drop the cache now", LONG_OPTION, 1);
    let gate = detail(5, Status::Decision, Some(&memo));
    let core = &gate.memo.as_ref().expect("the memo").questions[0].options[0];
    assert!(LONG_OPTION.chars().count() >= 120 && core.title.ends_with('…'));
    let shown = TaskDetailView::from(&gate).memo.expect("the memo");
    let options = &shown.questions[0].options;
    assert_eq!(
        (options[0].title.as_str(), options[0].detail.as_str()),
        (LONG_OPTION, "")
    );
    assert!(options.iter().all(|option| option.writes.is_some()));
}

/// #972, acceptance 1 and 2: the issue's text reaches the pane whole, the proposal first and the data block that opens it
/// last, as it was written; an issue with no text has none; one longer than the core's cap says that it is cut.
#[test]
fn the_issue_s_text_reaches_the_pane_with_its_data_last() {
    let shown = |body: &str| {
        let mut proposal = detail(4, Status::Proposal, None);
        proposal.body = body.to_owned();
        TaskDetailView::from(&proposal).body
    };
    let data = "```yaml\nproject: garden\nsize: S\n```";
    let paragraphs: String = (1..=130)
        .map(|n| {
            format!("Paragraph {n}: what the <b>shed</b> holds, and [who](https://example.invalid) passes by it in a week.\n\n")
        })
        .collect();
    let text = format!("**In brief.** The shed moves.\n\n{paragraphs}The last line.");
    assert!(text.len() >= 12_000);
    let whole = shown(&format!("{data}\n\n{text}\n")).expect("the text");
    assert_eq!(whole.text, format!("{text}\n\n{data}"));
    assert!(!whole.truncated);

    assert_eq!(shown(""), None);
    assert_eq!(shown(" \r\n"), None);
    let hidden = shown("the \u{202e}shed").expect("the text");
    assert_eq!(hidden.text, "the ‹U+202E›shed");
    let long = shown(&format!("{data}\n\n{}", "x".repeat(300 * 1024))).expect("the text");
    assert!(long.truncated && long.text.starts_with("xx"));
}

/// #972, acceptance 3 and 11: a Proposal answered in words is one comment, and approved. A Decision discarded is one
/// comment too, the answer it was given and the line that says it is discarded, which the pane has; then discarded.
#[test]
fn a_proposal_is_answered_in_words_and_a_decision_is_discarded_with_its_answer() {
    let proposal = detail(4, Status::Proposal, None);
    let gate = detail(5, Status::Decision, Some(MEMO));
    let shown = TaskDetailView::from(&gate);
    assert_eq!(shown.discard, None, "nothing to write without an answer");
    let answered = shown.memo.as_ref().expect("the memo").questions[0].options[0]
        .writes
        .clone()
        .and_then(|writes| writes.comment)
        .expect("the comment of A");
    let why = "it costs more than it gives";
    let ending = shown.discard_line.as_str();
    let cases = [
        (
            DecisionRequest {
                words: Some("1: A; 2: B"),
                ..request(&proposal, decision::Verdict::Answer, None)
            },
            format!("{} 1: A; 2: B", shown.answer_prefix),
            Status::Approved,
        ),
        (
            DecisionRequest {
                why: Some(why),
                ..request(&gate, decision::Verdict::Discard, Some("A"))
            },
            format!("{answered}\n\n{why}\n\n{ending}"),
            Status::Discarded,
        ),
        (
            DecisionRequest {
                words: Some("none of them"),
                ..request(&gate, decision::Verdict::Discard, None)
            },
            format!("{} none of them\n\n{ending}", shown.answer_prefix),
            Status::Discarded,
        ),
    ];
    for (ask, comment, status) in cases {
        let paper = Paper::with([gate.clone(), proposal.clone()]);
        let decisions = Decisions::new(
            Arc::clone(&paper) as Arc<dyn Desk>,
            Arc::new(Recorded::default()),
            None,
        );
        let done = decisions.decide(&ask, Confirmation::new(false).as_ref(), &catalog(), &said);
        assert_eq!(done.outcome, DecidedOutcome::Written, "{ask:?}");
        assert_eq!(done.option.as_deref(), ask.option);
        let plan = Plan {
            comment: Some(comment),
            status: Some(status),
        };
        assert_eq!(
            paper.written(),
            [(ask.number, plan)],
            "one comment, and no other"
        );
    }
}

/// The evidence of a memo with the four kinds of #820: a link with words, an address in full, a path, and a link the core
/// does not open.
const EVIDENCE: &str = "the [plan](https://github.com/example/garden/issues/7), \
    https://github.com/example/garden/blob/main/shed.md, `{dati}/SHED-1/sizes.csv` and [press](javascript:alert(1))";

/// [`MEMO`] with [`EVIDENCE`] in place of its own.
fn linked_memo() -> String {
    let memo = detail(5, Status::Decision, Some(MEMO))
        .memo
        .expect("the memo");
    let own = memo.fields.proofs.expect("its evidence");
    let text = MEMO.replacen(&own, EVIDENCE, 1);
    assert!(text.contains(EVIDENCE));
    text
}

/// #820, acceptance 4: the core splits the memo's evidence into words and links. The first two of the four are links; the
/// path and the link it does not open stay as they were written, in the words.
#[test]
fn the_evidence_of_a_memo_has_its_links_apart() {
    let view = TaskDetailView::from(&detail(5, Status::Decision, Some(&linked_memo())));
    let words = |text: &str| TextPart::Words {
        text: text.to_owned(),
    };
    let link = |text: &str, url: &str, host: Option<&str>| TextPart::Link {
        text: text.to_owned(),
        url: url.to_owned(),
        host: host.map(str::to_owned),
    };
    let file = "https://github.com/example/garden/blob/main/shed.md";
    assert_eq!(
        view.memo.expect("the memo").proofs.expect("the evidence"),
        [
            words("the "),
            link(
                "plan",
                "https://github.com/example/garden/issues/7",
                Some("github.com")
            ),
            words(", "),
            link(file, file, None),
            words(", `{dati}/SHED-1/sizes.csv` and [press](javascript:alert(1))"),
        ]
    );
}

/// The memos the interface's proofs render, by name: those of the corpus as this build reads them, one whose questions 1
/// and 2 have the same number, one with an option of more than 120 characters, and one with links in its evidence.
fn harness_memos() -> String {
    let linked = linked_memo();
    let same = corpus!("three-questions").replacen("\n2. ", "\n1. ", 1);
    let long = MEMO.replacen("drop the cache now", LONG_OPTION, 1);
    let memos: BTreeMap<&str, crate::ipc::MemoView> = [
        ("three-questions", corpus!("three-questions")),
        ("first-unlettered", corpus!("first-unlettered")),
        ("lettered-and-not", corpus!("lettered-and-not")),
        ("plain-list", corpus!("plain-list")),
        ("bold-headings", corpus!("bold-headings")),
        ("open-points", corpus!("open-points")),
        ("same-number", &same),
        ("long-option", &long),
        ("links", &linked),
    ]
    .into_iter()
    .map(|(name, text)| {
        let text = text.replace("\r\n", "\n");
        let view = TaskDetailView::from(&detail(5, Status::Decision, Some(&text)));
        (name, view.memo.expect("the memo"))
    })
    .collect();
    serde_json::to_string_pretty(&memos).unwrap() + "\n"
}

fn harness_memos_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui/harness/memos.json")
}

/// The words of format v1 that the interface's fixtures hold, the harness's and the guided demo's, are the core's (#972).
#[test]
fn the_fixtures_have_the_words_of_the_core() {
    let read = |path: &str| {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path);
        let text = std::fs::read_to_string(path).expect("the fixture");
        serde_json::from_str::<serde_json::Value>(&text).expect("JSON")
    };
    let view = TaskDetailView::from(&detail(5, Status::Decision, None));
    for words in [
        &read("../ui/harness/decisions.json"),
        &read("../ui/src/lib/demo/sample.json")["format"],
    ] {
        assert_eq!(words["answer_prefix"], view.answer_prefix.as_str());
        assert_eq!(words["discard_line"], view.discard_line.as_str());
    }
}

#[test]
fn the_harness_has_the_memos_of_this_build() {
    let committed = std::fs::read_to_string(harness_memos_path()).expect("harness/memos.json");
    assert_eq!(
        committed.replace("\r\n", "\n"),
        harness_memos(),
        "stale harness: run the ignored test write_harness_memos"
    );
}

#[test]
#[ignore = "writes app/ui/harness/memos.json"]
fn write_harness_memos() {
    std::fs::write(harness_memos_path(), harness_memos()).unwrap();
}

/// Noon on this machine, so a few hours before and after are the same day in every zone.
fn noon() -> Timestamp {
    let noon = jiff::civil::date(2026, 12, 21).at(12, 0, 0, 0);
    time::at(noon, Zone::System.offset_of_local(noon).unwrap())
}

/// The app on `paper`, with its journal in `dir` and a clock the test moves: called again, it is the app restarted.
pub(crate) fn app(paper: &Arc<Paper>, dir: &Path, clock: &Arc<Mutex<Timestamp>>) -> Decisions {
    let clock = Arc::clone(clock);
    Decisions::new(
        Arc::clone(paper) as Arc<dyn Desk>,
        Arc::new(Recorded::default()),
        Some(dir.to_owned()),
    )
    .with_clock(Arc::new(move || *clock.lock().unwrap()))
}

/// The brief of a read whose queue is `waiting`.
fn queue(waiting: &[&TaskDetail]) -> Brief {
    let mut brief = crate::ipc::tests::brief();
    brief.waiting_on_owner = waiting
        .iter()
        .map(|detail| BriefTask {
            task: detail.task.clone(),
            metrics: None,
            due: DueMark::default(),
        })
        .collect();
    brief.session = brief.waiting_on_owner.clone();
    brief
}

/// Whether the task of `detail`, waiting in a read that began at `began`, is still in the queue once `app` settled it.
fn asks(app: &Decisions, detail: &TaskDetail, began: Timestamp) -> bool {
    let mut brief = queue(&[detail]);
    app.settle(&mut brief, began);
    assert_eq!(
        brief.waiting_on_owner.len(),
        brief.session.len(),
        "the two lists agree"
    );
    !brief.waiting_on_owner.is_empty()
}

fn answer(app: &Decisions, detail: &TaskDetail, verdict: decision::Verdict, option: Option<&str>) {
    app.decide(
        &request(detail, verdict, option),
        Confirmation::new(true).as_ref(),
        &catalog(),
        &said,
    );
}

/// #968, acceptance 1 to 3. An answer written is the answer to its own question: the read made just after it, which may
/// still give the state of before, does not ask it again; another memo or another status does, at once, and so does the
/// same question once no read can be that old. All of it after a restart too. The task is read once more only where the
/// two could be taken for each other.
#[test]
fn a_task_that_asks_again_is_back_in_the_queue() {
    let gate = detail(5, Status::Decision, Some(MEMO));
    let proposal = detail(4, Status::Proposal, None);
    let asking = detail(5, Status::Decision, Some(OTHER_MEMO));
    let silent = detail(5, Status::Decision, None);
    let done = detail(5, Status::Approved, Some(MEMO));
    let stopped = detail(4, Status::Decision, None);
    let after = SignedDuration::from_secs;
    // The answered task; what the queue and the tracker say of it; the seconds from the answer to the read; whether it is
    // in the queue, and how many more reads that took.
    let cases = [
        (
            "a read from just after",
            &gate,
            &gate,
            Some(&gate),
            5,
            false,
            1,
        ),
        ("one from before", &gate, &gate, Some(&gate), -5, false, 1),
        (
            "just after, and approved by now",
            &gate,
            &gate,
            Some(&done),
            5,
            false,
            1,
        ),
        (
            "just after, and no answer since",
            &gate,
            &gate,
            None,
            5,
            false,
            1,
        ),
        (
            "another memo at once",
            &gate,
            &asking,
            Some(&asking),
            5,
            true,
            1,
        ),
        ("no memo at once", &gate, &silent, Some(&silent), 5, true, 1),
        (
            "the same memo later",
            &gate,
            &gate,
            Some(&gate),
            121,
            true,
            0,
        ),
        (
            "another memo later",
            &gate,
            &asking,
            Some(&asking),
            7200,
            true,
            0,
        ),
        (
            "a Proposal just approved",
            &proposal,
            &proposal,
            Some(&proposal),
            5,
            false,
            1,
        ),
        (
            "approved, then stopped on a Decision",
            &proposal,
            &stopped,
            Some(&stopped),
            5,
            true,
            0,
        ),
    ];
    for (name, answered, queued, says, seconds, back, reads) in cases {
        let paper = Paper::with([answered.clone()]);
        let dir = folder("asks-again");
        let clock = Arc::new(Mutex::new(noon()));
        let on = app(&paper, &dir, &clock);
        match answered.task.status {
            Some(Status::Proposal) => answer(&on, answered, decision::Verdict::Approve, None),
            _ => answer(&on, answered, decision::Verdict::Answer, Some("A")),
        }
        paper.says(says);
        let began = noon() + after(seconds);
        *clock.lock().unwrap() = began + after(3);
        for (when, app) in [("app on", &on), ("restarted", &app(&paper, &dir, &clock))] {
            let before = paper.reads.load(Ordering::SeqCst);
            assert_eq!(asks(app, queued, began), back, "{name}, {when}");
            let read = paper.reads.load(Ordering::SeqCst) - before;
            assert_eq!(read, reads, "{name}, {when}: more reads of the tracker");
        }
        // The answer of before stays in «Done today», whatever the task asks now.
        let today = on.today(&queue(&[queued]));
        assert_eq!(
            (today.len(), today[0].outcome),
            (1, DecidedOutcome::Written),
            "{name}"
        );
    }
}

/// The comment on the tracker and the status where it was: half written, or a session's second road, which leaves the
/// status to the agents. Answering again would make two comments, so the same question is not asked again, for as long as
/// the app is on and after a restart that day; another one is.
#[test]
fn a_comment_without_its_status_is_not_asked_for_again() {
    let mut session = detail(5, Status::Decision, Some(MEMO));
    session.session = true;
    for (name, gate, half) in [
        (
            "half written",
            detail(5, Status::Decision, Some(MEMO)),
            true,
        ),
        ("a session's second road", session, false),
    ] {
        let paper = Paper::with([gate.clone()]);
        paper.status_fails.store(half, Ordering::SeqCst);
        let dir = folder("comment-alone");
        let clock = Arc::new(Mutex::new(noon()));
        let on = app(&paper, &dir, &clock);
        answer(&on, &gate, decision::Verdict::Answer, Some("B"));
        let line = &journal(&dir)[0];
        let outcome = if half { "partial" } else { "written" };
        assert_eq!(
            (&line["outcome"], &line["status"]),
            (&outcome.into(), &serde_json::Value::Null)
        );

        let later = noon() + SignedDuration::from_hours(3);
        *clock.lock().unwrap() = later;
        assert!(!asks(&on, &gate, later), "{name}: three hours later");
        assert!(
            !asks(&app(&paper, &dir, &clock), &gate, later),
            "{name}: restarted"
        );
        let asking = detail(5, Status::Decision, Some(OTHER_MEMO));
        paper.says(Some(&asking));
        assert!(asks(&on, &asking, later), "{name}: another question");
        paper.says(Some(&gate));

        let tomorrow = noon() + SignedDuration::from_hours(24);
        *clock.lock().unwrap() = tomorrow;
        assert!(!asks(&on, &gate, tomorrow), "{name}: the app still on");
        assert!(
            on.today(&queue(&[&gate])).is_empty(),
            "{name}: «Done today» is of today"
        );
        assert!(
            asks(&app(&paper, &dir, &clock), &gate, tomorrow),
            "{name}: restarted the day after, as before #968"
        );
    }
}

/// #968, acceptance 4: a deferral is a line of the journal and nothing on the tracker, not even a read; it holds until
/// this machine's midnight, across a restart too, and ends before if the question changed or the owner went on to decide.
#[test]
fn a_deferral_lasts_until_the_day_ends() {
    let gate = detail(5, Status::Decision, Some(MEMO));
    let paper = Paper::with([gate.clone()]);
    let dir = folder("deferral");
    let clock = Arc::new(Mutex::new(noon()));
    let on = app(&paper, &dir, &clock);
    assert!(on.defer(5, &gate.spec_hash).is_err(), "never shown");
    on.show(&gate);
    assert!(on.defer(5, &"0".repeat(64)).is_err(), "another version");
    on.show(&detail(6, Status::Approved, None));
    let approved = detail(6, Status::Approved, None).spec_hash;
    assert!(on.defer(6, &approved).is_err(), "it does not wait");
    assert!(!dir.join(JOURNAL).exists(), "nothing kept of those");

    let kept = on.defer(5, &gate.spec_hash).unwrap();
    assert_eq!(
        (
            kept.decision,
            kept.outcome,
            kept.title.as_str(),
            kept.status
        ),
        (
            DoneDecision::Defer,
            DecidedOutcome::Deferred,
            "Synthetic task 5",
            None
        )
    );
    let midnight = noon() + SignedDuration::from_hours(12);
    assert_eq!(
        kept.until,
        Some(super::stamp(midnight)),
        "this machine's midnight"
    );
    assert_eq!(journal(&dir).len(), 1);
    assert!(
        journal(&dir)[0].get("until").is_none(),
        "the day's end is not kept: it is of this machine"
    );
    assert!(
        paper.written().is_empty() && paper.reads.load(Ordering::SeqCst) == 0,
        "the tracker never heard"
    );

    let holds = |app: &Decisions, detail: &TaskDetail| {
        assert!(
            asks(app, detail, noon()),
            "a deferred task still waits: the dailies list it"
        );
        app.today(&queue(&[detail]))
            .iter()
            .any(|done| done.decision == DoneDecision::Defer)
    };
    let restarted = || app(&paper, &dir, &clock);
    *clock.lock().unwrap() = midnight - SignedDuration::from_secs(1);
    assert!(
        holds(&on, &gate) && holds(&restarted(), &gate),
        "until the last second"
    );
    assert!(
        on.today(&queue(&[])).is_empty(),
        "answered elsewhere: nothing is deferred any more"
    );

    let mut commented = gate.clone();
    commented.task.updated_at = "2026-12-20T09:00:01Z".to_owned();
    assert!(
        !holds(&on, &commented),
        "the task changed after it was deferred"
    );
    let mut older = gate.clone();
    older.task.updated_at = "2026-12-20T08:59:59Z".to_owned();
    assert!(holds(&on, &older), "a read from before is no change");
    assert!(
        !holds(&on, &detail(5, Status::Proposal, Some(MEMO))),
        "another status"
    );

    *clock.lock().unwrap() = midnight;
    assert!(
        !holds(&on, &gate) && !holds(&restarted(), &gate),
        "back with the new day"
    );

    // The owner went on to decide, and nothing was written: the task is in the queue, not deferred.
    *clock.lock().unwrap() = noon();
    answer(&on, &gate, decision::Verdict::Approve, None);
    assert!(
        !holds(&on, &gate),
        "the last thing done is a decision that failed"
    );
    let rows: Vec<_> = on
        .today(&queue(&[&gate]))
        .iter()
        .map(|done| done.outcome)
        .collect();
    assert_eq!(rows, [DecidedOutcome::Failed]);
}

/// A deferral comes to the core eight seconds after the owner pressed: one pressed just before midnight is of the day that
/// was ending. A decision's time is its outcome's instead, however long the system's window waited.
#[test]
fn a_row_is_of_the_day_it_was_made_in() {
    struct Slow(Arc<Mutex<Timestamp>>);
    impl crate::controller::Confirm for Slow {
        fn confirm(&self, _title: &str, _text: &str) -> bool {
            *self.0.lock().unwrap() += SignedDuration::from_mins(5);
            true
        }
        fn tell(&self, _title: &str, _text: &str) {}
    }
    let mut gate = detail(5, Status::Decision, Some(MEMO));
    gate.irreversible = true;
    let paper = Paper::with([gate.clone()]);
    let dir = folder("midnight");
    let midnight = noon() + SignedDuration::from_hours(12);
    let clock = Arc::new(Mutex::new(midnight + SignedDuration::from_secs(5)));
    let on = app(&paper, &dir, &clock);
    on.show(&gate);
    let kept = on.defer(5, &gate.spec_hash).unwrap();
    assert_eq!(
        kept.until,
        Some(super::stamp(midnight)),
        "pressed at three seconds to midnight"
    );
    assert!(on.today(&queue(&[&gate])).is_empty(), "so it is over");

    let started = *clock.lock().unwrap();
    let ask = request(&gate, decision::Verdict::Answer, Some("A"));
    let done = on.decide(&ask, &Slow(Arc::clone(&clock)), &catalog(), &said);
    let written = started + SignedDuration::from_mins(5);
    assert_eq!(done.at, super::stamp(written));
    assert!(
        !asks(&on, &gate, written - SignedDuration::from_secs(1)),
        "read while the window waited"
    );
}

/// The lines written before #968 have no question, and one of a later version may have words this one does not know: the
/// first read as they did and hold nothing, the second is skipped.
#[test]
fn a_journal_of_before_still_reads() {
    let dir = folder("before");
    std::fs::create_dir_all(&dir).unwrap();
    let at = super::stamp(noon());
    let line = |number: u64, decision: &str, outcome: &str, rest: &str| {
        format!(
            r#"{{"at":"{at}","number":{number},"title":"t","decision":"{decision}","option":null,"outcome":"{outcome}","status":null,"comment_url":null,"reason":null{rest}}}"#
        )
    };
    let lines = [
        line(5, "answer", "partial", r#","words":"a week""#),
        line(4, "approve", "declined", ""),
        line(3, "postpone", "postponed", ""),
    ];
    std::fs::write(dir.join(JOURNAL), lines.join("\n") + "\n").unwrap();
    let gate = detail(5, Status::Decision, Some(MEMO));
    let clock = Arc::new(Mutex::new(noon()));
    let on = app(&Paper::with([gate.clone()]), &dir, &clock);
    let numbers: Vec<u64> = on
        .today(&queue(&[&gate]))
        .iter()
        .map(|done| done.number)
        .collect();
    assert_eq!(numbers, [5, 4]);
    assert_eq!(on.since(noon())[0].words.as_deref(), Some("a week"));
    assert!(
        asks(&on, &gate, noon()),
        "an answer of before says no question to compare"
    );
}

/// A journal that cannot be written does not bring a question back while the app is on.
#[test]
fn what_the_journal_does_not_take_stays_in_memory() {
    let gate = detail(5, Status::Decision, Some(MEMO));
    let paper = Paper::with([gate.clone()]);
    let dir = folder("unwritable");
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    std::fs::write(&dir, "a file where the folder should be").unwrap();
    let clock = Arc::new(Mutex::new(noon()));
    let on = app(&paper, &dir, &clock);
    answer(&on, &gate, decision::Verdict::Answer, Some("A"));
    assert!(!asks(&on, &gate, noon()));
    assert_eq!(on.today(&queue(&[])).len(), 1);
    std::fs::remove_file(&dir).unwrap();
}
