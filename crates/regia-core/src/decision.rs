//! The owner's decision on a task that waits for them, written as the skill writes it (#477, the dossier's
//! skill reference of the dailies, §5): the answer to a Decision is a comment on behalf of the owner, then the status
//! approved; a Proposal is approved or discarded with its status alone. A Decision is discarded with the same answer,
//! whose comment ends with a line that says so, then the status discarded (#972).
//!
//! The writes are the CLI's, call for call: [`apply`] runs the sequence of `comment --on-behalf-of-owner` (the labels
//! read once, then the signed comment) and then the sequence of `task status` (the issue's node, the close or the
//! reopen, the status, and for a status that closes the issue the same status again three seconds later). The
//! conformance test `decision_cross` runs both on the same fake `gh` and compares the calls. The CLI's own copy of
//! the status sequence is `set_status` of `regia-cli`, private to that crate.
//!
//! The comment carries no session: the app has none, so its marker says `-`, as a CLI run without one does. And it
//! records no id in a step: the owner's comment must stay an event for the controller.

use std::sync::OnceLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::comment::{SignatureRole, comment_id, sign};
use crate::memo::{MemoOption, answer_prefix};
use crate::model::{IssueState, Status, Task};
use crate::pystr;
use crate::tracker::Tracker;
use crate::v1::TrackerBinding;

/// The pause before a closing status is written again (T11 of the dossier's conformance study), as `task status`.
pub const REWRITE_AFTER: Duration = Duration::from_secs(3);

/// The longest answer and the longest reason, in bytes (threat model §3.4: 8 KiB).
pub const MAX_ANSWER_BYTES: usize = 8 * 1024;

#[derive(Deserialize)]
struct File {
    decision: DecisionWords,
}

/// A decision's words, as format v1 writes them.
#[derive(Deserialize)]
struct DecisionWords {
    discarded: String,
}

/// The line that ends the comment of a Decision discarded, in format v1. The status is a second write: without the line,
/// one that fails would leave on the issue an answer that reads as an approval (#972).
pub fn discarded_line() -> &'static str {
    static LINE: OnceLock<String> = OnceLock::new();
    LINE.get_or_init(|| {
        let file: File =
            toml::from_str(crate::v1::VOCABULARY).expect("the embedded v1 vocabulary is valid");
        file.decision.discarded
    })
}

/// What the owner does with a task that waits for them (threat model §3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Approve,
    Discard,
    Answer,
}

/// The owner's answer: one of the memo's options, or words of their own, and an optional reason.
#[derive(Debug, Clone, Copy, Default)]
pub struct Answer<'a> {
    pub option: Option<&'a MemoOption>,
    pub words: Option<&'a str>,
    pub why: Option<&'a str>,
}

/// The writes of a decision, in their order: the owner's comment, then the status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub comment: Option<String>,
    pub status: Option<Status>,
}

/// Why a decision is not written. None of them reaches the tracker.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("the task does not wait for the owner")]
    NotWaiting,
    #[error("a Decision is answered: approve and discard are a Proposal's")]
    DecisionIsAnswered,
    #[error("the answer has no option and no words")]
    EmptyAnswer,
    #[error("the answer is longer than {MAX_ANSWER_BYTES} bytes")]
    TooLong,
    #[error("the session's first road opens a chat with the owner and writes nothing")]
    SessionOpensAChat,
}

/// The comment of an answer: the prefix of format v1, the option's letter and title or the owner's words, and the
/// reason after a blank line.
pub fn answer_body(answer: &Answer<'_>) -> Result<String, Refusal> {
    let words = answer.words.map(pystr::strip).filter(|w| !w.is_empty());
    let why = answer.why.map(pystr::strip).filter(|w| !w.is_empty());
    if words.is_some_and(|w| w.len() > MAX_ANSWER_BYTES)
        || why.is_some_and(|w| w.len() > MAX_ANSWER_BYTES)
    {
        return Err(Refusal::TooLong);
    }
    let said = match (answer.option, words) {
        (Some(option), _) => format!("{}) {}", option.letter, option.title),
        (None, Some(words)) => words.to_owned(),
        (None, None) => return Err(Refusal::EmptyAnswer),
    };
    let mut body = format!("{} {said}", answer_prefix());
    if let Some(why) = why {
        body.push_str("\n\n");
        body.push_str(why);
    }
    Ok(body)
}

/// The writes of `verdict` on a task in `status`. A Decision is answered: the comment, then approved; a session's
/// memo (`session`) opens a chat with its road A and writes nothing, and its road B is the comment with the status as it
/// is (the dailies' reference, §4). A Proposal is approved or discarded with its status alone, or answered as a Decision is.
/// Discarding a Decision is the answer «don't do it»: the comment, which ends by saying so ([`discarded_line`]), then
/// discarded.
pub fn plan(
    status: Option<Status>,
    session: bool,
    verdict: Verdict,
    answer: &Answer<'_>,
) -> Result<Plan, Refusal> {
    let waiting = status.filter(|status| status.waits_on_owner());
    let Some(status) = waiting else {
        return Err(Refusal::NotWaiting);
    };
    let letter = answer.option.map(|option| option.letter.as_str());
    match (status, verdict) {
        (Status::Proposal, Verdict::Approve) => Ok(Plan {
            comment: None,
            status: Some(Status::Approved),
        }),
        (Status::Proposal, Verdict::Discard) => Ok(Plan {
            comment: None,
            status: Some(Status::Discarded),
        }),
        (Status::Decision, Verdict::Approve) => Err(Refusal::DecisionIsAnswered),
        (_, Verdict::Discard) => Ok(Plan {
            comment: Some(format!("{}\n\n{}", answer_body(answer)?, discarded_line())),
            status: Some(Status::Discarded),
        }),
        (_, Verdict::Answer) if session && letter == Some("A") => Err(Refusal::SessionOpensAChat),
        (_, Verdict::Answer) => Ok(Plan {
            comment: Some(answer_body(answer)?),
            status: (!(session && letter == Some("B"))).then_some(Status::Approved),
        }),
        (_, Verdict::Approve) => Err(Refusal::DecisionIsAnswered),
    }
}

/// What a decision wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Written {
    pub comment_url: Option<String>,
    pub comment_id: Option<u64>,
    pub status: Option<Status>,
}

/// A write that failed. With the comment written and the status not, the comment stays: writing it again would make
/// two.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ApplyError {
    #[error("nothing was written: {0}")]
    NotWritten(String),
    #[error("the comment is written, the status is not: {error}")]
    StatusNotWritten { written: Written, error: String },
}

/// The writes of `plan` on issue `number`, in the CLI's order and with the CLI's calls. `pause` waits before a closing
/// status is written again: the real one sleeps, the tests' does not.
pub fn apply(
    tracker: &dyn Tracker,
    binding: &TrackerBinding,
    number: u64,
    plan: &Plan,
    pause: &dyn Fn(Duration),
) -> Result<Written, ApplyError> {
    let mut written = Written::default();
    if let Some(body) = &plan.comment {
        // `comment` reads the labels once, for the step of its session, before it signs: the app has no step, but the
        // read stays, so the two make the same calls. Its failure stops nothing, as in the CLI.
        let _ = tracker.labels(number);
        let printed = tracker
            .add_comment(number, &sign(body, SignatureRole::Owner, None))
            .map_err(|error| ApplyError::NotWritten(error.to_string()))?;
        let url = pystr::strip(&printed).to_owned();
        written.comment_id = comment_id(&url);
        written.comment_url = (!url.is_empty()).then_some(url);
    }
    if let Some(status) = plan.status {
        if let Err(error) = set_status(tracker, binding, number, status, pause) {
            return Err(if plan.comment.is_some() {
                ApplyError::StatusNotWritten { written, error }
            } else {
                ApplyError::NotWritten(error)
            });
        }
        written.status = Some(status);
    }
    Ok(written)
}

/// `task status`, call for call: the node of the issue, the close or the reopen the status asks for, then the status;
/// a closing status is written again after [`REWRITE_AFTER`].
pub fn set_status(
    tracker: &dyn Tracker,
    binding: &TrackerBinding,
    number: u64,
    status: Status,
    pause: &dyn Fn(Duration),
) -> Result<(), String> {
    let option = binding
        .option_id(status)
        .ok_or_else(|| format!("the config binds no option to `{}`", status.id()))?;
    let issue = tracker
        .issue_node(number)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("issue #{number} not found"))?;
    match status.close_reason() {
        Some(reason) if issue.state == IssueState::Open => tracker
            .close_issue(&issue.id, reason)
            .map_err(|error| error.to_string())?,
        None if issue.state == IssueState::Closed => tracker
            .reopen_issue(&issue.id)
            .map_err(|error| error.to_string())?,
        _ => {}
    }
    write_status(tracker, &issue.id, option)?;
    if status.close_reason().is_some() {
        pause(REWRITE_AFTER);
        write_status(tracker, &issue.id, option)?;
    }
    Ok(())
}

fn write_status(tracker: &dyn Tracker, issue: &str, option: &str) -> Result<(), String> {
    let item = tracker
        .project_item(issue)
        .map_err(|error| error.to_string())?;
    tracker
        .set_status_option(&item, option)
        .map_err(|error| error.to_string())
}

/// The version of what the owner saw: the spec's title and body, and the memo's text (empty without one), as a
/// SHA-256 in hex. A decision is written only on the version it was taken on (threat model T12, T17).
pub fn spec_hash(title: &str, body: &str, memo: Option<&str>) -> String {
    let mut hasher = Sha256::new();
    for part in [title, body, memo.unwrap_or("")] {
        hasher.update(part.as_bytes());
        hasher.update([0]);
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The open tasks that wait on `number`: those whose `blocked_by` names it, the inverse of the brief's `blocked_by`
/// (#397/D20), in the tracker's order. What a decision unblocks, and what a discard would free without anyone deciding
/// it (the dailies' reference, §5: the answer «don't do it»).
pub fn waiting_on(tasks: &[Task], number: u64) -> Vec<&Task> {
    tasks
        .iter()
        .filter(|task| task.state == IssueState::Open && task.number != number)
        .filter(|task| {
            task.blocked_by
                .iter()
                .any(|(blocker, _)| *blocker == number)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::model::CloseReason;
    use crate::tracker::{IssueRef, RawIssue, TrackerError};
    use crate::v1::TrackerConfigV1;

    fn option(letter: &str, title: &str) -> MemoOption {
        MemoOption {
            letter: letter.into(),
            text: title.into(),
            title: title.into(),
            detail: String::new(),
        }
    }

    #[test]
    fn the_body_is_the_prefix_the_option_and_the_reason() {
        let chosen = option("B", "keep it for a week");
        let body = answer_body(&Answer {
            option: Some(&chosen),
            words: None,
            why: Some("  a week is enough  "),
        })
        .unwrap();
        assert_eq!(
            body,
            format!(
                "{} B) keep it for a week\n\na week is enough",
                answer_prefix()
            )
        );
        let words = answer_body(&Answer {
            words: Some(" my own words "),
            ..Answer::default()
        })
        .unwrap();
        assert_eq!(words, format!("{} my own words", answer_prefix()));
        assert_eq!(
            answer_body(&Answer {
                words: Some("   "),
                ..Answer::default()
            }),
            Err(Refusal::EmptyAnswer)
        );
        let long = "x".repeat(MAX_ANSWER_BYTES + 1);
        assert_eq!(
            answer_body(&Answer {
                words: Some(&long),
                ..Answer::default()
            }),
            Err(Refusal::TooLong)
        );
    }

    #[test]
    fn each_verdict_has_the_skill_s_writes() {
        let chosen = option("A", "first");
        let road_b = option("B", "answer here");
        let answer = Answer {
            option: Some(&chosen),
            ..Answer::default()
        };
        let approved = Some(Status::Approved);
        let discarded = Some(Status::Discarded);
        let p = |status, session, verdict, answer: &Answer<'_>| {
            plan(Some(status), session, verdict, answer)
                .map(|plan| (plan.comment.is_some(), plan.status))
        };
        let none = Answer::default();
        assert_eq!(
            p(Status::Proposal, false, Verdict::Approve, &none),
            Ok((false, approved))
        );
        assert_eq!(
            p(Status::Proposal, false, Verdict::Discard, &none),
            Ok((false, discarded))
        );
        assert_eq!(
            p(Status::Proposal, false, Verdict::Answer, &answer),
            Ok((true, approved))
        );
        assert_eq!(
            p(Status::Decision, false, Verdict::Answer, &answer),
            Ok((true, approved))
        );
        assert_eq!(
            p(Status::Decision, false, Verdict::Discard, &answer),
            Ok((true, discarded))
        );
        assert_eq!(
            p(Status::Decision, false, Verdict::Discard, &none),
            Err(Refusal::EmptyAnswer)
        );
        assert_eq!(
            p(Status::Decision, false, Verdict::Approve, &none),
            Err(Refusal::DecisionIsAnswered)
        );
        assert_eq!(
            p(Status::Decision, true, Verdict::Answer, &answer),
            Err(Refusal::SessionOpensAChat)
        );
        let b = Answer {
            option: Some(&road_b),
            ..Answer::default()
        };
        assert_eq!(
            p(Status::Decision, true, Verdict::Answer, &b),
            Ok((true, None))
        );
        assert_eq!(
            p(Status::Approved, false, Verdict::Answer, &answer),
            Err(Refusal::NotWaiting)
        );
        assert_eq!(
            plan(None, false, Verdict::Approve, &none),
            Err(Refusal::NotWaiting)
        );
    }

    /// #972: the comment of a Decision discarded is its answer's, reason included, and then the line that says it is
    /// discarded; no other comment has that line. A Proposal answered in words is one comment, and approved.
    #[test]
    fn only_the_comment_of_a_discarded_decision_says_it_is_discarded() {
        let chosen = option("A", "leave the hedge as it is");
        let answers = [
            Answer {
                option: Some(&chosen),
                words: None,
                why: Some("nobody sees it from the road"),
            },
            Answer {
                words: Some("1: A; 2: B"),
                ..Answer::default()
            },
        ];
        let line = discarded_line();
        assert_eq!(line.lines().count(), 1);
        for answer in &answers {
            let said = answer_body(answer).unwrap();
            let writes = |status, verdict| plan(Some(status), false, verdict, answer).unwrap();
            let discarded = Plan {
                comment: Some(format!("{said}\n\n{line}")),
                status: Some(Status::Discarded),
            };
            assert_eq!(writes(Status::Decision, Verdict::Discard), discarded);
            let answered = Plan {
                comment: Some(said),
                status: Some(Status::Approved),
            };
            assert_eq!(writes(Status::Decision, Verdict::Answer), answered);
            assert_eq!(writes(Status::Proposal, Verdict::Answer), answered);
            assert_eq!(writes(Status::Proposal, Verdict::Discard).comment, None);
        }
        let words = plan(Some(Status::Proposal), false, Verdict::Answer, &answers[1]);
        assert_eq!(
            words.unwrap().comment,
            Some(format!("{} 1: A; 2: B", answer_prefix()))
        );
    }

    /// A tracker that records the calls, by the names the fake `gh` logs them with.
    struct Recorder {
        calls: RefCell<Vec<String>>,
        state: IssueState,
        fail_status: bool,
    }

    impl Recorder {
        fn new(state: IssueState) -> Self {
            Self {
                calls: RefCell::new(Vec::new()),
                state,
                fail_status: false,
            }
        }

        fn call(&self, call: String) {
            self.calls.borrow_mut().push(call);
        }
    }

    impl Tracker for Recorder {
        fn open_issues(&self) -> Result<Vec<RawIssue>, TrackerError> {
            unreachable!("a decision does not list the issues")
        }

        fn labels(&self, number: u64) -> Result<Vec<String>, TrackerError> {
            self.call(format!("labels {number}"));
            Ok(Vec::new())
        }

        fn add_comment(&self, number: u64, body: &str) -> Result<String, TrackerError> {
            self.call(format!(
                "comment {number} {}",
                body.lines().last().unwrap_or("")
            ));
            Ok("https://tracker.invalid/issues/5#issuecomment-9301\n".into())
        }

        fn issue_node(&self, number: u64) -> Result<Option<IssueRef>, TrackerError> {
            self.call(format!("issue {number}"));
            Ok(Some(IssueRef {
                id: format!("ISSUE_{number}"),
                state: self.state,
            }))
        }

        fn project_item(&self, issue: &str) -> Result<String, TrackerError> {
            self.call(format!("node {issue}"));
            Ok(format!("ITEM_{issue}"))
        }

        fn set_status_option(&self, item: &str, option: &str) -> Result<(), TrackerError> {
            if self.fail_status {
                return Err(TrackerError::Refused("refused".into()));
            }
            self.call(format!("status {item} {option}"));
            Ok(())
        }

        fn close_issue(&self, issue: &str, reason: CloseReason) -> Result<(), TrackerError> {
            self.call(format!("close {issue} {reason:?}"));
            Ok(())
        }

        fn reopen_issue(&self, issue: &str) -> Result<(), TrackerError> {
            self.call(format!("reopen {issue}"));
            Ok(())
        }
    }

    /// The synthetic tracker of the fixtures, as `policy`'s tests read it.
    fn binding() -> TrackerBinding {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/brief/tracker.json"
        );
        TrackerBinding::new(&TrackerConfigV1::read(std::path::Path::new(path)).unwrap()).unwrap()
    }

    #[test]
    fn the_writes_are_the_cli_s_in_its_order() {
        let binding = binding();
        let tracker = Recorder::new(IssueState::Open);
        let pauses = RefCell::new(Vec::new());
        let plan = Plan {
            comment: Some(format!("{} A) first", answer_prefix())),
            status: Some(Status::Discarded),
        };
        let written = apply(&tracker, &binding, 5, &plan, &|d| {
            pauses.borrow_mut().push(d)
        })
        .unwrap();
        let option = binding.option_id(Status::Discarded).unwrap();
        let signed = sign("x", SignatureRole::Owner, None);
        let owner_marker = signed.lines().last().unwrap();
        assert_eq!(
            *tracker.calls.borrow(),
            [
                "labels 5".to_owned(),
                format!("comment 5 {owner_marker}"),
                "issue 5".to_owned(),
                "close ISSUE_5 NotPlanned".to_owned(),
                "node ISSUE_5".to_owned(),
                format!("status ITEM_ISSUE_5 {option}"),
                "node ISSUE_5".to_owned(),
                format!("status ITEM_ISSUE_5 {option}"),
            ]
        );
        assert_eq!(*pauses.borrow(), [REWRITE_AFTER]);
        assert_eq!(written.comment_id, Some(9301));
        assert_eq!(written.status, Some(Status::Discarded));
    }

    #[test]
    fn approving_a_closed_proposal_reopens_it_and_writes_once() {
        let binding = binding();
        let tracker = Recorder::new(IssueState::Closed);
        let plan = Plan {
            comment: None,
            status: Some(Status::Approved),
        };
        apply(&tracker, &binding, 8, &plan, &|_| panic!("no pause")).unwrap();
        let calls = tracker.calls.borrow();
        assert_eq!(calls[..3], ["issue 8", "reopen ISSUE_8", "node ISSUE_8"]);
        assert_eq!(calls.len(), 4);
    }

    #[test]
    fn a_status_that_fails_after_the_comment_keeps_the_comment() {
        let binding = binding();
        let mut tracker = Recorder::new(IssueState::Open);
        tracker.fail_status = true;
        let plan = Plan {
            comment: Some(format!("{} A) first", answer_prefix())),
            status: Some(Status::Approved),
        };
        let error = apply(&tracker, &binding, 5, &plan, &|_| {}).unwrap_err();
        let ApplyError::StatusNotWritten { written, .. } = error else {
            panic!("{error:?}")
        };
        assert_eq!(written.comment_id, Some(9301));
        let only_status = Plan {
            comment: None,
            status: Some(Status::Approved),
        };
        assert!(matches!(
            apply(&tracker, &binding, 5, &only_status, &|_| {}),
            Err(ApplyError::NotWritten(_))
        ));
    }

    #[test]
    fn the_hash_changes_with_the_spec_and_the_memo() {
        let base = spec_hash("t", "body", Some("memo"));
        assert_eq!(base.len(), 64);
        assert_eq!(base, spec_hash("t", "body", Some("memo")));
        assert_ne!(base, spec_hash("t", "body!", Some("memo")));
        assert_ne!(base, spec_hash("t", "body", Some("memo 2")));
        assert_ne!(base, spec_hash("t", "body", None));
        assert_ne!(spec_hash("ab", "c", None), spec_hash("a", "bc", None));
    }
}
