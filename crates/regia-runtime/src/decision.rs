//! The app's decisions (#477), wired as `load_brief` is: the configuration, its binding, the tracker that serves the
//! port, and the core's memo, plan and writes. The app's commands call these (`get_task`, `decide_gate`,
//! `copy_context_pack`); the conformance test `decision_cross` calls [`prepare`] and [`Prepared::write`] on a fake `gh`,
//! next to the CLI on the same fixture, and compares the calls.
//!
//! A decision is prepared on what the tracker says now, not on what the webview sent: the task is read again, with
//! its memo, and its version must be the one the owner saw (threat model T12, T17). Those reads come before the
//! writes, which are the CLI's own.

use regia_core::decision::{self, Answer, Plan, Refusal, Verdict, Written};
use regia_core::pack::{self, PackWords};
use regia_core::{
    Memo, MemoOption, Status, Task, Tracker, TrackerBinding, TrackerConfigV1, TrackerError,
    V1Error, is_irreversible, last_memo, read_memo, spec_hash, waiting_on,
};
use regia_github::GhTracker;
use regia_i18n::Catalog;
use regia_identity::{config_dir, state_dir};

/// A task as the memo's pane shows it, read now.
#[derive(Debug, Clone)]
pub struct TaskDetail {
    pub task: Task,
    pub body: String,
    pub memo: Option<Memo>,
    /// The memo's comment as it is on the tracker, whole.
    pub memo_text: Option<String>,
    /// When the memo's comment was written.
    pub memo_at: Option<String>,
    /// The open tasks whose `blocked_by` names this one: what a decision unblocks.
    pub waiting_on: Vec<Task>,
    pub irreversible: bool,
    /// The memo asks for a working session with the owner: the label, or a memo with its gaps.
    pub session: bool,
    /// The version of what the owner sees: the spec and the memo (`decision::spec_hash`).
    pub spec_hash: String,
    /// The issue's address, from the configuration's owner and repo.
    pub url: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum DecideError {
    #[error("{}", crate::detected(.0))]
    Format(#[from] V1Error),
    #[error(transparent)]
    Tracker(#[from] TrackerError),
    #[error("#{0} is not an open task of the tracker")]
    NotFound(u64),
    #[error("#{0} changed after it was read: read it again before deciding")]
    Changed(u64),
    #[error("the memo of #{number} has no option {letter} to choose")]
    NoOption { number: u64, letter: String },
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(transparent)]
    NotWritten(#[from] decision::ApplyError),
}

/// What the owner asks for, as the app's command receives it.
#[derive(Debug, Clone, Copy)]
pub struct DecisionRequest<'a> {
    pub number: u64,
    pub verdict: Verdict,
    /// The letter of one of the memo's options.
    pub option: Option<&'a str>,
    /// The answer in the owner's words, for «Other».
    pub words: Option<&'a str>,
    pub why: Option<&'a str>,
    /// The version the owner saw, as `get_task` gave it.
    pub spec_hash: &'a str,
}

struct Wired {
    binding: TrackerBinding,
    tracker: GhTracker,
}

fn wired() -> Result<Wired, DecideError> {
    let config = TrackerConfigV1::load(
        state_dir().as_deref(),
        crate::dossier_dir().as_deref(),
        config_dir().as_deref(),
    )?;
    let binding = TrackerBinding::new(&config)?;
    Ok(Wired {
        binding,
        tracker: GhTracker::new(&config),
    })
}

/// Task `number` as the tracker has it now: the open issues, for the task and for those that wait on it, then its
/// comments, for the memo.
fn read(wired: &Wired, number: u64) -> Result<TaskDetail, DecideError> {
    let mut body = None;
    let mut tasks = Vec::new();
    for issue in wired.tracker.open_issues()? {
        if issue.number == number {
            body = Some(issue.body.clone());
        }
        tasks.push(wired.binding.resolve(issue)?);
    }
    let (Some(body), Some(task)) = (body, tasks.iter().find(|t| t.number == number).cloned())
    else {
        return Err(DecideError::NotFound(number));
    };
    if task.objective {
        return Err(DecideError::NotFound(number));
    }
    let comments = wired
        .tracker
        .comments(number)?
        .ok_or(DecideError::NotFound(number))?;
    let memo_text = last_memo(comments.iter().map(|comment| comment.body.as_str()));
    let memo_at = memo_text.and_then(|text| {
        comments
            .iter()
            .find(|comment| std::ptr::eq(comment.body.as_str(), text))
            .map(|comment| comment.created_at.clone())
    });
    let memo = memo_text.and_then(|text| read_memo(text).ok());
    let session = task
        .labels
        .iter()
        .any(|label| wired.binding.is_session_label(label))
        || memo.as_ref().is_some_and(|memo| memo.fields.gaps.is_some());
    Ok(TaskDetail {
        waiting_on: waiting_on(&tasks, number).into_iter().cloned().collect(),
        irreversible: is_irreversible(&body),
        session,
        spec_hash: spec_hash(&task.title, &body, memo_text),
        url: wired.tracker.issue_url(number),
        memo,
        memo_text: memo_text.map(str::to_owned),
        memo_at,
        body,
        task,
    })
}

/// `get_task`: task `number` with its memo, read now.
pub fn load_task(number: u64) -> Result<TaskDetail, DecideError> {
    read(&wired()?, number)
}

/// A decision checked and planned on the tracker's state, not yet written: the app asks for the native confirmation
/// in between, with the summary it computes from here.
pub struct Prepared {
    wired: Wired,
    pub detail: TaskDetail,
    pub plan: Plan,
}

/// The option `letter` of the memo's one question. A memo with several questions is answered in words.
fn chosen<'a>(detail: &'a TaskDetail, letter: &str) -> Result<&'a MemoOption, DecideError> {
    let missing = || DecideError::NoOption {
        number: detail.task.number,
        letter: letter.to_owned(),
    };
    match detail.memo.as_ref().map(|memo| memo.questions.as_slice()) {
        Some([question]) => question
            .options
            .iter()
            .find(|option| option.letter == letter)
            .ok_or_else(missing),
        _ => Err(missing()),
    }
}

/// Reads the task again, checks that it is the version the owner saw, and plans the writes.
pub fn prepare(request: &DecisionRequest<'_>) -> Result<Prepared, DecideError> {
    let wired = wired()?;
    let detail = read(&wired, request.number)?;
    if detail.spec_hash != request.spec_hash {
        return Err(DecideError::Changed(request.number));
    }
    // A Proposal is discarded with its status alone: an answer that comes with the discard was a Decision's, so the task has
    // moved since the owner saw it, and the answer would be lost (#972).
    if request.verdict == Verdict::Discard
        && detail.task.status == Some(Status::Proposal)
        && (request.option.is_some() || request.words.is_some())
    {
        return Err(DecideError::Changed(request.number));
    }
    let option = request
        .option
        .map(|letter| chosen(&detail, letter))
        .transpose()?;
    let answer = Answer {
        option,
        words: request.words,
        why: request.why,
    };
    let plan = decision::plan(detail.task.status, detail.session, request.verdict, &answer)?;
    Ok(Prepared {
        wired,
        detail,
        plan,
    })
}

impl Prepared {
    /// The writes, the CLI's: the comment, then the status, the closing ones written again after three seconds.
    pub fn write(&self) -> Result<Written, DecideError> {
        Ok(decision::apply(
            &self.wired.tracker,
            &self.wired.binding,
            self.detail.task.number,
            &self.plan,
            &std::thread::sleep,
        )?)
    }
}

/// «Copy for chat» (R08): the context pack of task `number`, in `catalog`'s language, read now. Its references are the
/// issue's address, from the configuration, then the memo's evidence.
pub fn context_pack(number: u64, catalog: &Catalog) -> Result<String, DecideError> {
    let detail = load_task(number)?;
    Ok(pack_of(&detail, catalog))
}

/// The pack of a task read.
pub fn pack_of(detail: &TaskDetail, catalog: &Catalog) -> String {
    let task = &detail.task;
    let status = task.status.map_or_else(
        || "-".to_owned(),
        |status| catalog.message(&format!("state-{}", status.id())),
    );
    let day = detail
        .memo_at
        .as_deref()
        .unwrap_or(task.updated_at.as_str())
        .get(..10)
        .unwrap_or_default()
        .to_owned();
    let project = task.project.as_deref().unwrap_or("-");
    let head = catalog.message_with(
        "memo-pack-head",
        "task",
        &format!("{project} · #{} ({status}, {day})", task.number),
    );
    let looking = |what: &str| catalog.message_with("moviola-pack-looking", "what", what);
    let references = |list: &str| catalog.message_with("moviola-pack-references", "list", list);
    let more = |n: usize| catalog.message_with("moviola-pack-more", "n", &n.to_string());
    let words = PackWords {
        head,
        looking: &looking,
        references: &references,
        none: catalog.message("moviola-pack-none"),
        more: &more,
        question: catalog.message("moviola-pack-question"),
        skill: catalog.message("moviola-pack-skill"),
    };
    let mut refs: Vec<String> = detail.url.iter().cloned().collect();
    if let Some(proofs) = detail
        .memo
        .as_ref()
        .and_then(|memo| memo.fields.proofs.as_deref())
    {
        for found in pack::references_in(proofs) {
            if !refs.contains(&found) {
                refs.push(found);
            }
        }
    }
    let summary = detail
        .memo
        .as_ref()
        .map(|memo| memo.question.as_str())
        .unwrap_or_default();
    pack::pack(&task.title, summary, &refs, &words)
}
