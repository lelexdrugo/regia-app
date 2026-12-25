//! `due` (the prototype's `due.py`, §7 of the dossier's `docs/moviola/CONTRATTO.md`): is a snapshot due? In order of
//! precedence: asked by hand, an exception, the end of a phase, the period. The cap is one milestone a day for each
//! project, exceptions aside, and the day is UTC's, as the store's instants are.
//!
//! - **by hand**: the owner's explicit request, so the cap does not stop it.
//! - **exception**, facts after the last milestone only: a report with a check that found defects, or of kind `failed`;
//!   an issue in progress with no update for the stall's hours, not already covered by a milestone made after the stall
//!   began; a task at the cap of rounds or past it.
//! - **end of a phase**: a parent issue (an Objective, or one with sub-issues) closed after the last milestone.
//! - **the period**: no milestone today, and some change: issues changed or closed, reports, commits.
//!
//! The answer says why with data, which the caller writes in the reader's language.

use std::path::Path;

use jiff::{SignedDuration, Timestamp};
use serde::Serialize;

use super::collect::{CollectError, by_number, collect, updated};
use super::format::format;
use super::pyjson::{Json, Object};
use super::record::milestones;
use super::report::read_reports;
use super::{LinkSettings, MoviolaError, ProjectGit, parse_ts};

/// Why a snapshot is due, the kind the prototype gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DueKind {
    Manual,
    Exception,
    EndOfPhase,
    Periodic,
}

/// One exception (`_eccezioni`).
#[derive(Debug, Clone)]
pub enum Exception {
    /// A report of kind `failed`: its task and its path.
    Failed { task: i128, path: String },
    /// A report with a check that found defects.
    Defects { task: i128, path: String },
    /// An issue in progress with no update for `hours`.
    Stall { number: Json, hours: i64 },
    /// A task at the cap of rounds.
    Rounds { task: Json, round: Json, cap: i64 },
}

/// What the answer says, with its data.
#[derive(Debug, Clone)]
pub enum DueReason {
    Manual,
    Exceptions(Vec<Exception>),
    /// A milestone already today: its id.
    DailyCap(String),
    NoChange,
    /// Parent issues closed: their numbers.
    EndOfPhase(Vec<Json>),
    /// Changes since the last milestone, or since the start when there is none.
    Changes {
        since_start: bool,
        issues: usize,
        reports: usize,
        commits: usize,
    },
}

#[derive(Debug, Clone)]
pub struct Due {
    pub due: bool,
    pub reason: DueReason,
    pub kind: Option<DueKind>,
}

/// The stall's hours and the cap of rounds (`ORE_STALLO`, `TETTO_ROUND`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DueSettings {
    pub stall_hours: i64,
    pub round_cap: i64,
}

impl Default for DueSettings {
    fn default() -> DueSettings {
        DueSettings {
            stall_hours: format().due.stall_hours,
            round_cap: format().due.round_cap,
        }
    }
}

/// The prototype's variables of the stall's hours and of the cap of rounds.
pub fn due_variables() -> (&'static str, &'static str) {
    let due = &format().due;
    (&due.stall_variable, &due.round_cap_variable)
}

/// The label the tracker gives an issue in progress, as the issues carry it.
fn in_progress() -> Option<String> {
    crate::v1::status_label(crate::model::Status::InProgress)
}

/// `(round or 0) >= cap`, as Python compares: what is false counts 0, `True` 1, a number itself; another value
/// does not compare with a number (`TypeError`), so nothing.
fn at_cap(round: &Json, cap: i64) -> Option<bool> {
    match round {
        round if !round.truthy() => Some(0 >= cap),
        Json::Bool(_) => Some(1 >= cap),
        Json::Int(value) => Some(*value >= i128::from(cap)),
        Json::Float(value) => Some(*value >= cap as f64),
        _ => None,
    }
}

/// `due`: whether a snapshot of `project`, whose dossier is `folder`, is due at `now`. `manual` is the owner's request.
#[allow(clippy::too_many_arguments)]
pub fn due(
    project: &str,
    folder: &Path,
    issues: &[Object],
    manual: bool,
    now: Timestamp,
    settings: DueSettings,
    links: &LinkSettings,
    git: &dyn ProjectGit,
) -> Result<Due, CollectError> {
    if manual {
        return Ok(Due {
            due: true,
            reason: DueReason::Manual,
            kind: Some(DueKind::Manual),
        });
    }
    let format = format();
    let milestones = milestones(folder)?;
    let facts = collect(project, folder, None, issues, now, links, git)?;
    let today = now.strftime("%Y-%m-%d").to_string();
    let mk = &format.milestone;
    let instant = |milestone: &Object| {
        let ts = milestone.value(&mk.ts).as_str().unwrap_or_default();
        parse_ts(ts).ok_or_else(|| MoviolaError::NotAnInstant {
            id: milestone
                .value(&mk.id)
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            ts: ts.to_owned(),
        })
    };
    let mut made_today = None;
    for milestone in &milestones {
        if instant(milestone)?.strftime("%Y-%m-%d").to_string() == today {
            made_today = Some(
                milestone
                    .value(&mk.id)
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            );
        }
    }

    let mut exceptions = Vec::new();
    let reports = read_reports(folder)?;
    for fact in &facts.reports {
        let name = fact.path.rsplit('/').next().unwrap_or_default();
        let Some(report) = reports.iter().rev().find(|report| report.file == name) else {
            continue;
        };
        if report.kind.as_str() == Some(format.report.failed.as_str()) {
            exceptions.push(Exception::Failed {
                task: report.task,
                path: fact.path.clone(),
            });
        } else if report.checks.iter().any(|check| {
            check.value(&format.check.outcome).as_str() == Some(format.due.defects.as_str())
        }) {
            exceptions.push(Exception::Defects {
                task: report.task,
                path: fact.path.clone(),
            });
        }
    }
    let last = milestones.last().map(instant).transpose()?;
    let label = in_progress();
    let keys = &format.issue;
    for issue in by_number(issues)? {
        let Some(at) = updated(issue) else { continue };
        let open = issue.value(&keys.state).as_str() == Some(keys.open.as_str());
        let stalled = label
            .as_deref()
            .is_some_and(|label| issue.value(&keys.status).as_str() == Some(label));
        if !(open && stalled) {
            continue;
        }
        // Hours past what an instant holds never begin a stall, where the prototype stops on an `OverflowError`.
        let Some(begins) = SignedDuration::try_from_hours(settings.stall_hours)
            .and_then(|hours| at.checked_add(hours).ok())
        else {
            continue;
        };
        if begins <= now && last.is_none_or(|last| last <= begins) {
            let hours = now.duration_since(at).as_secs().div_euclid(3600);
            exceptions.push(Exception::Stall {
                number: issue.value(&keys.number).clone(),
                hours,
            });
        }
    }
    let ak = &format.aggregate;
    let invalid = |problem: String| MoviolaError::Invalid {
        place: format.aggregates.clone(),
        problem,
    };
    for row in &facts.aggregates {
        let round = row.value(&ak.round);
        if !at_cap(round, settings.round_cap)
            .ok_or_else(|| invalid(format!("`{}` is not a number", ak.round)))?
        {
            continue;
        }
        // The prototype names the task and the round of a row at the cap: a row without them stops it (`KeyError`).
        for key in [&ak.task, &ak.round] {
            if !row.contains_key(key) {
                return Err(invalid(format!("a row at the cap of rounds has no `{key}`")).into());
            }
        }
        exceptions.push(Exception::Rounds {
            task: row.value(&ak.task).clone(),
            round: round.clone(),
            cap: settings.round_cap,
        });
    }
    if !exceptions.is_empty() {
        return Ok(Due {
            due: true,
            reason: DueReason::Exceptions(exceptions),
            kind: Some(DueKind::Exception),
        });
    }

    let phase: Vec<Json> = facts
        .issues
        .closed
        .iter()
        .filter(|fact| fact.parent || fact.objective)
        .map(|fact| fact.number.clone())
        .collect();
    let issues = facts.issues.closed.len() + facts.issues.changed.len();
    let (reports, commits) = (facts.reports.len(), facts.commits.list.len());
    let changed = issues + reports + commits > 0;
    if let Some(id) = made_today {
        let reason = if !phase.is_empty() || changed {
            DueReason::DailyCap(id)
        } else {
            DueReason::NoChange
        };
        return Ok(Due {
            due: false,
            reason,
            kind: None,
        });
    }
    if !phase.is_empty() {
        return Ok(Due {
            due: true,
            reason: DueReason::EndOfPhase(phase),
            kind: Some(DueKind::EndOfPhase),
        });
    }
    if changed {
        let reason = DueReason::Changes {
            since_start: milestones.is_empty(),
            issues,
            reports,
            commits,
        };
        return Ok(Due {
            due: true,
            reason,
            kind: Some(DueKind::Periodic),
        });
    }
    Ok(Due {
        due: false,
        reason: DueReason::NoChange,
        kind: None,
    })
}
