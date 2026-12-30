//! What each call to GitHub took, for a reader that reports its times (the precheck, #912): what it asked for, when it
//! was asked, when it had its place among the running calls, when it ended and how. Kept in memory for the life of the
//! tracker; nothing here changes what a call does.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How a call ended, or that it has not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallOutcome {
    /// Still waiting for its place, or still running.
    Running,
    /// `gh` ran to its end and printed an answer, whatever the answer says.
    Answered,
    /// `gh` could not start, ended with an error, or was stopped at its limit.
    Failed,
    /// It never ran: the deadline it was given came first.
    Late,
}

/// One call to GitHub, as [`crate::GhTracker::calls_made`] gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallRecord {
    /// What the call asked for, by its query: `list`, `list-ends`, `issue`, `comments`, `recent`, ...
    pub kind: &'static str,
    pub asked: Instant,
    /// When it had its place; `None` while it waits for one, or when it never had one.
    pub started: Option<Instant>,
    pub ended: Option<Instant>,
    /// The time `gh` was given, when the call had a deadline; `None` for `regia-exec`'s own limit.
    pub limit: Option<Duration>,
    pub outcome: CallOutcome,
}

/// The calls of a tracker, in the order they were asked.
#[derive(Debug, Default)]
pub(crate) struct CallLog(Mutex<Vec<CallRecord>>);

impl CallLog {
    fn with<T>(&self, change: impl FnOnce(&mut Vec<CallRecord>) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// A call is asked: its entry, for the two steps after.
    pub(crate) fn asked(&self, kind: &'static str) -> usize {
        self.with(|records| {
            records.push(CallRecord {
                kind,
                asked: Instant::now(),
                started: None,
                ended: None,
                limit: None,
                outcome: CallOutcome::Running,
            });
            records.len() - 1
        })
    }

    /// The call has its place, and `gh` starts with `limit`.
    pub(crate) fn started(&self, entry: usize, limit: Option<Duration>) {
        self.with(|records| {
            if let Some(record) = records.get_mut(entry) {
                record.started = Some(Instant::now());
                record.limit = limit;
            }
        });
    }

    /// The call ended: answered by `gh`, or not; a call that never started was late for its deadline.
    pub(crate) fn ended(&self, entry: usize, answered: bool) {
        self.with(|records| {
            if let Some(record) = records.get_mut(entry) {
                record.ended = Some(Instant::now());
                record.outcome = match (record.started, answered) {
                    (None, _) => CallOutcome::Late,
                    (Some(_), true) => CallOutcome::Answered,
                    (Some(_), false) => CallOutcome::Failed,
                };
            }
        });
    }

    pub(crate) fn records(&self) -> Vec<CallRecord> {
        self.with(|records| records.clone())
    }
}

/// What a query asks for, in a word, by the parts that tell the adapter's queries apart. Only the report of the times
/// reads it: a query this does not know is `other`.
pub(crate) fn kind_of(query: &str) -> &'static str {
    let has = |part: &str| query.contains(part);
    if has("mutation") {
        "write"
    } else if has("projectItems(first:5)") {
        if has("issue(number:$n)") {
            "issue"
        } else {
            "list"
        }
    } else if has("nodes{number updatedAt labels(") {
        "list-ends"
    } else if has("blockedBy(first:100") {
        "blockers"
    } else if has("subIssues(first:100") {
        "sub-issues"
    } else if has("labels:[$e]") {
        "recent-label"
    } else if has("filterBy:{since:$since}") {
        "recent"
    } else if has("issue(number:$n)") && has("comments(") {
        "comments"
    } else if has("states:[CLOSED]") {
        "closed"
    } else {
        "other"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The adapter's queries each have their word, and the log keeps a call's steps in its own entry.
    #[test]
    fn the_queries_have_their_kinds_and_the_log_its_steps() {
        let words: Vec<&str> = [
            crate::ISSUES_QUERY,
            crate::PAGE_QUERY,
            crate::ISSUE_QUERY,
            crate::ENDS_QUERY,
            crate::BLOCKERS_QUERY,
            crate::SUB_ISSUES_QUERY,
            crate::COMMENTS_QUERY,
            crate::checks::RECENT_COMMENTS_QUERY,
            crate::checks::RECENT_OF_LABEL_QUERY,
            crate::checks::CLOSED_QUERY,
            crate::EDITED_QUERY,
        ]
        .into_iter()
        .map(kind_of)
        .collect();
        assert_eq!(
            words,
            [
                "list",
                "list",
                "issue",
                "list-ends",
                "blockers",
                "sub-issues",
                "comments",
                "recent",
                "recent-label",
                "closed",
                "other"
            ]
        );
        let log = CallLog::default();
        let first = log.asked("list");
        let second = log.asked("comments");
        let third = log.asked("comments");
        let fourth = log.asked("recent-label");
        log.started(second, Some(Duration::from_secs(3)));
        log.ended(second, true);
        log.ended(third, false);
        log.started(fourth, None);
        log.ended(fourth, false);
        let records = log.records();
        assert_eq!(
            (records[third].outcome, records[fourth].outcome),
            (CallOutcome::Late, CallOutcome::Failed),
            "a call that never started was late; one that started and did not answer failed"
        );
        assert_eq!(
            (records[first].outcome, records[first].started),
            (CallOutcome::Running, None)
        );
        assert_eq!(
            (
                records[second].kind,
                records[second].outcome,
                records[second].limit
            ),
            (
                "comments",
                CallOutcome::Answered,
                Some(Duration::from_secs(3))
            )
        );
        assert!(records[second].ended >= records[second].started);
    }
}
