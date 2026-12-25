//! `dispatch-out-of-scope`: a dispatch of the app of agents still in progress for more than a week, whose task's title
//! names no worker of the product. A step looks only at the workers of the tasks in progress, so nobody sees such a
//! dispatch, and it stays open. The check only says so: the owner closes it, or a step on the owner's word.
//!
//! What comes here is data the adapter read: each dispatch's title and the instant it started, never an id of the app.
//! The project the findings go to, their place, the days and the sentences are data of the format.

use jiff::Timestamp;

use super::{CheckId, Finding, days_between, format, why};

/// A dispatch still in progress whose task's title names no worker: its title, `None` or empty when it has none, and
/// the instant it started, `None` when the app did not say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dispatch {
    pub title: Option<String>,
    pub started: Option<Timestamp>,
}

/// Why the dispatches were not read, with the adapter's reason. The two are apart by type (#932): without the app the
/// check does not apply, and nobody has to hear of it; with the app silent it did not run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DispatchesUnread {
    /// The app of agents is not on this computer.
    #[error("{0}")]
    NotInstalled(String),
    /// It is, and it did not start, did not answer, or not in time.
    #[error("{0}")]
    NoAnswer(String),
}

/// The days past which a dispatch in progress is a finding: more, not as many.
pub fn out_of_scope_days() -> u64 {
    format().dispatches.days
}

/// The one project the findings go to: the dispatches belong to no project, and the product's own takes them.
pub fn out_of_scope_project() -> &'static str {
    &format().dispatches.project
}

/// A finding for each of `dispatches` in progress for more than `days` at `now`, the oldest first, with its age in
/// whole days and its title. One with no instant gives none, as its age is not known; one with no title, or an empty
/// one, is named by the format's words for it.
pub fn dispatches_out_of_scope(
    dispatches: &[Dispatch],
    project: &str,
    now: Timestamp,
    days: u64,
) -> Vec<Finding> {
    let words = &format().dispatches;
    let mut dated: Vec<(&Dispatch, Timestamp)> = dispatches
        .iter()
        .filter_map(|dispatch| dispatch.started.map(|started| (dispatch, started)))
        .collect();
    // Stable: two that started at the same instant keep the order read.
    dated.sort_by_key(|(_, started)| *started);
    #[allow(clippy::cast_precision_loss)]
    let limit = days as f64;
    dated
        .into_iter()
        .filter_map(|(dispatch, started)| {
            let age = Some(days_between(now, started)).filter(|age| *age > limit)?;
            let title = dispatch
                .title
                .as_deref()
                .filter(|title| !title.is_empty())
                .unwrap_or(&words.no_title);
            // Whole days, as Python's `int` of a positive number.
            #[allow(clippy::cast_possible_truncation)]
            let whole = age.trunc() as i64;
            Some(Finding::new(
                CheckId::DispatchOutOfScope,
                project,
                words.location.clone(),
                title,
                why(
                    "dispatch_out_of_scope",
                    &[("age", &whole.to_string()), ("days", &days.to_string())],
                ),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;

    use super::*;

    fn now() -> Timestamp {
        "2026-03-10T12:00:00Z".parse().unwrap()
    }

    fn dispatch(title: &str, age: SignedDuration) -> Dispatch {
        Dispatch {
            title: Some(title.to_owned()),
            started: Some(now() - age),
        }
    }

    fn texts(findings: &[Finding]) -> Vec<&str> {
        findings
            .iter()
            .map(|finding| finding.text.as_str())
            .collect()
    }

    /// More than the days, not as many; the oldest first; one with no instant gives none.
    #[test]
    fn past_the_days_the_oldest_first() {
        let week = SignedDuration::from_hours(24 * 7);
        let found = dispatches_out_of_scope(
            &[
                dispatch("b", SignedDuration::from_hours(24 * 9)),
                dispatch("exactly", week),
                dispatch("a", SignedDuration::from_hours(24 * 30)),
                Dispatch {
                    title: Some("no instant".into()),
                    started: None,
                },
                dispatch("just past", week + SignedDuration::from_micros(1)),
                dispatch("fresh", SignedDuration::from_hours(24)),
            ],
            "p",
            now(),
            out_of_scope_days(),
        );
        assert_eq!(texts(&found), ["a", "b", "just past"]);
        assert!(found.iter().all(|finding| finding.url.is_none()));
        assert_eq!(found[0].check, CheckId::DispatchOutOfScope);
        assert_eq!(found[0].project, "p");
    }

    /// The age is in whole days, cut down; the threshold is the one given; an empty title takes the format's words, a
    /// blank one is cut to nothing, as the prototype cuts every text.
    #[test]
    fn the_age_is_cut_to_days_and_an_empty_title_is_named() {
        let found = dispatches_out_of_scope(
            &[
                dispatch("", SignedDuration::from_hours(7 * 24 + 23)),
                dispatch(" ", SignedDuration::from_hours(24 * 8)),
                Dispatch {
                    title: None,
                    started: Some(now() - SignedDuration::from_hours(24 * 9)),
                },
            ],
            "p",
            now(),
            out_of_scope_days(),
        );
        let words = &format().dispatches;
        assert_eq!(
            texts(&found),
            [words.no_title.as_str(), "", words.no_title.as_str()]
        );
        assert!(found[0].why.contains(" 9 "), "{}", found[0].why);
        assert!(found[2].why.contains(" 7 "), "{}", found[2].why);
        let one = dispatches_out_of_scope(
            &[dispatch("x", SignedDuration::from_hours(24 * 2))],
            "p",
            now(),
            1,
        );
        assert_eq!(one.len(), 1);
        assert!(one[0].why.contains("(") && one[0].why.contains(" 1)"));
    }

    /// The check of a project gives the findings only with the dispatches, and last, at the format's days.
    #[test]
    fn the_check_of_a_project_runs_it_last_and_only_with_the_dispatches() {
        assert_eq!(out_of_scope_days(), 7);
        let thresholds = super::super::Thresholds::defaults();
        let dispatches = [
            dispatch(
                "past",
                SignedDuration::from_hours(24 * 7) + SignedDuration::from_hours(2),
            ),
            dispatch("under", SignedDuration::from_hours(24 * 6)),
        ];
        let mut inputs = super::super::ProjectInputs {
            project: "p",
            state: Some("- \u{270b} ask\n"),
            ..super::super::ProjectInputs::default()
        };
        let without = super::super::check_project(&inputs, now(), &thresholds);
        inputs.dispatches = Some(&dispatches);
        let with = super::super::check_project(&inputs, now(), &thresholds);
        assert_eq!(with[..with.len() - 1], without[..]);
        assert_eq!(texts(&with[with.len() - 1..]), ["past"]);
        inputs.dispatches = Some(&[]);
        assert_eq!(
            super::super::check_project(&inputs, now(), &thresholds),
            without
        );
    }
}
