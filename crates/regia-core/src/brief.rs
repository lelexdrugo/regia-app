//! What waits for the owner, what is ready, what is running. The queue is a pure function of the tracker's
//! issues and of the day the due dates count from ([`build_brief`]).
//!
//! The sections that read the local machine (what the controller left, the dossiers' git state, the
//! commitments outside the tracker, Codex's token, the last standup) have their types here, and
//! `regia-runtime` reads them: a brief without them is empty there, never an all-clear by mistake, because
//! [`Brief::not_ported`] names what this implementation does not produce.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

use crate::checks::Finding;
use crate::due::{DueMark, IgnoredDue, with_due_dates};
use crate::graph::{GraphOrder, Metrics, graph_order};
use crate::model::{DueDate, Status, Task};
use crate::v1::TrackerBinding;

/// The per-project key for tasks with no status.
pub const UNSET_STATUS: &str = "unset";

/// The section of the commitments outside the tracker, whose findings come from the checks.
pub const OUTSIDE_TRACKER: &str = "outside_tracker";

/// The key of the warning on Codex's token, which this implementation reads only with the consent to the
/// probes (ADR 0001 §6): without it the brief names the key in [`Brief::not_ported`].
pub const CODEX_TOKEN: &str = "token_codex";

/// The prototype's checks this implementation does not run yet (#450), in the prototype's order. The
/// section of the commitments outside the tracker lacks their findings, so the brief names each in
/// [`Brief::not_ported`] as `outside_tracker:<id>`. Provisional ids until #223, from section 10.4 of the
/// dossier's map of names.
pub const CHECKS_NOT_PORTED: [&str; 7] = [
    "report-fields",
    "credential-in-evidence",
    "harness-missing",
    "harness-claude-md",
    "harness-path",
    "harness-stale",
    "dispatch-out-of-scope",
];

/// What this implementation does not produce, as the brief declares it: the checks it does not run, each as
/// `outside_tracker:<id>`. A part that is absent means "nothing to report", so absence alone would read as an
/// all-clear: the output names it instead.
#[must_use]
pub fn not_ported() -> Vec<String> {
    CHECKS_NOT_PORTED
        .iter()
        .map(|check| format!("{OUTSIDE_TRACKER}:{check}"))
        .collect()
}

/// What the resident controller left for the owner on this machine, the prototype's `avvisi_controller`: an
/// alarm of the budget nobody could read, today's operations it could not open, today's scheduled chats held
/// by the one before, and the sessions to resume by hand. The entries are the controller's own, with the
/// contract's names of the keys the contract knows: its files are written by the prototype still, and they are
/// read as they are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ControllerWarnings {
    /// When the last round ran, as the controller wrote it.
    pub last_round: Value,
    /// The last round is older than three intervals: a controller stopped since then.
    pub stale: bool,
    /// The unknown budget, once its alarm is raised.
    pub budget: Option<Map<String, Value>>,
    pub to_open: Vec<Map<String, Value>>,
    /// Its name stays the prototype's until #223 names it.
    #[serde(rename = "precedente_aperta")]
    pub held_by_previous: Vec<HeldChat>,
    pub to_resume: Vec<Map<String, Value>>,
}

/// A scheduled chat of today that did not start, because the one before has no closing file yet (#209).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeldChat {
    pub name: String,
    pub day: Value,
    /// Since when the chat before is open. Its name stays the prototype's until #223 names it.
    #[serde(rename = "aperta_dal")]
    pub open_since: Value,
}

/// What is wrong with a dossier, a worker's branch or a product's clone, by the contract's names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DossierProblem {
    FolderMissing,
    NotARepo,
    DetachedHead,
    NoRemote,
    NoUpstream,
    NotPushed,
    GitFailed,
    /// A worker's branch with commits neither the remote nor the main branch has.
    BranchNotPushed,
    /// A product the registry names with no clone where it says.
    ProductWithoutClone,
}

/// A warning of the dossiers to fix, with the keys the prototype gives it: the first five always, the others
/// only on the warnings that have them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DossierWarning {
    pub project: Option<String>,
    pub folder: String,
    pub problem: DossierProblem,
    pub branch: Option<String>,
    pub ahead: Option<u64>,
    /// Only when there is something to say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// A product's warning: the product's repo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// A worker's branch: its task, null when its name gives none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<Option<u64>>,
    /// A worker's branch: whether it was ever pushed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub never_pushed: Option<bool>,
    /// A worker's branch that a gate keeps here on purpose: only when true.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub expected: bool,
    /// The registry declares where the product's clone is: only when true. Its name stays the prototype's
    /// until #223 names it.
    #[serde(rename = "sede", skip_serializing_if = "std::ops::Not::not")]
    pub site_declared: bool,
}

/// A project's findings in the section of the commitments outside the tracker: how many, the first ones, and how
/// many more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutsideTrackerProject {
    pub total: u64,
    pub items: Vec<Finding>,
    pub more: u64,
}

/// The commitments that seem to be outside the tracker, by project in the order of their first finding, as the
/// prototype groups them for its brief.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutsideTracker(pub Vec<(String, OutsideTrackerProject)>);

impl OutsideTracker {
    /// `findings` grouped by project, the first `max` of each.
    #[must_use]
    pub fn of(findings: Vec<Finding>, max: usize) -> OutsideTracker {
        let mut projects: Vec<(String, Vec<Finding>)> = Vec::new();
        for finding in findings {
            match projects
                .iter_mut()
                .find(|(project, _)| *project == finding.project)
            {
                Some((_, list)) => list.push(finding),
                None => projects.push((finding.project.clone(), vec![finding])),
            }
        }
        OutsideTracker(
            projects
                .into_iter()
                .map(|(project, mut items)| {
                    let total = items.len();
                    items.truncate(max);
                    let shown = items.len();
                    let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
                    (
                        project,
                        OutsideTrackerProject {
                            total: count(total),
                            items,
                            more: count(total - shown),
                        },
                    )
                })
                .collect(),
        )
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for OutsideTracker {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (project, section) in &self.0 {
            map.serialize_entry(project, section)?;
        }
        map.end()
    }
}

/// How the last standup ended, by the contract's provisional names (#223).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StandupOutcome {
    Done,
    ChecksFailed,
    SummaryFailed,
    ScriptFailed,
    CollectionFailed,
    SkippedForBudget,
}

impl StandupOutcome {
    /// The contract's name, as the JSON writes it.
    pub fn id(self) -> &'static str {
        match self {
            StandupOutcome::Done => "done",
            StandupOutcome::ChecksFailed => "checks_failed",
            StandupOutcome::SummaryFailed => "summary_failed",
            StandupOutcome::ScriptFailed => "script_failed",
            StandupOutcome::CollectionFailed => "collection_failed",
            StandupOutcome::SkippedForBudget => "skipped_for_budget",
        }
    }
}

/// The last standup the generator made (#605): its day, how it ended, its folder, and its audio, null unless it is
/// done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Standup {
    pub date: String,
    pub outcome: StandupOutcome,
    pub folder: String,
    pub audio: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BriefTask {
    #[serde(flatten)]
    pub task: Task,
    /// Present on the sections ordered by the graph.
    #[serde(flatten)]
    pub metrics: Option<Metrics>,
    #[serde(flatten)]
    pub due: DueMark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GraphWarnings {
    pub cycles: Vec<Vec<u64>>,
    pub truncated: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children_waiting: Vec<(u64, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Brief {
    pub waiting_on_owner: Vec<BriefTask>,
    pub ready: Vec<BriefTask>,
    pub in_progress: Vec<BriefTask>,
    pub by_project: BTreeMap<String, BTreeMap<String, u64>>,
    /// The tasks of `waiting_on_owner` that need a working session with the owner.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub session: Vec<BriefTask>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graph: Option<GraphWarnings>,
    /// Due dates that could not be read, of every open task in scope, in or out of the sections.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub due_ignored: Vec<IgnoredDue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub controller: Option<ControllerWarnings>,
    /// The warning that Codex's token expires: a sentence in the prototype's language, data, as the prototype
    /// writes it. Its name stays the prototype's until #223 names it.
    #[serde(rename = "token_codex", skip_serializing_if = "Option::is_none")]
    pub codex_token: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dossier: Vec<DossierWarning>,
    #[serde(skip_serializing_if = "OutsideTracker::is_empty")]
    pub outside_tracker: OutsideTracker,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub standup: Option<Standup>,
    /// What this implementation does not produce: [`not_ported`], and the warning on Codex's token when the
    /// probes are refused.
    pub not_ported: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct BriefOptions {
    pub project: Option<String>,
    /// The day due dates count from. `None` is today's date on this machine, from the system's zone. Two
    /// ways to be told the day: `REGIA_TODAY`, read by `regia-runtime` before this (the conformance
    /// fixtures are recorded on a fixed day, and `live-check` runs without it), and this field.
    ///
    /// **Declared difference from the prototype (#435/V6, #559):** the prototype's Python takes the zone from
    /// the `TZ` variable, which on Windows chrono ignores. With `TZ` set to a zone other than the system's, the
    /// two can count from different days between local midnights, and a due date of that day reads as due
    /// today on one and overdue or due soon on the other. No test can show it: a day from the real clock
    /// against fixtures of a fixed one gives the same brief in every zone.
    pub today: Option<NaiveDate>,
}

fn ordered(mut tasks: Vec<Task>, graph: &GraphOrder) -> Vec<BriefTask> {
    tasks.sort_by_key(|task| graph.sort_key(task.number));
    tasks
        .into_iter()
        .map(|task| {
            let metrics = graph.metrics_of(task.number);
            BriefTask {
                task,
                metrics: Some(metrics),
                due: DueMark::default(),
            }
        })
        .collect()
}

/// `tasks` are all the open issues: the scope filters the sections, not the graph. The sections of the local
/// machine are empty: `regia-runtime` reads them.
pub fn build_brief(tasks: Vec<Task>, binding: &TrackerBinding, options: &BriefOptions) -> Brief {
    let today = options
        .today
        .unwrap_or_else(|| chrono::Local::now().date_naive());
    let graph = graph_order(&tasks);
    // An empty name scopes nothing and counts nowhere, as in the prototype.
    let scope = options
        .project
        .as_deref()
        .filter(|project| !project.is_empty());
    let scoped: Vec<Task> = tasks
        .into_iter()
        .filter(|task| scope.is_none() || task.project.as_deref() == scope)
        .collect();

    let mut by_project: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    for task in &scoped {
        if let Some(project) = task.project.as_ref().filter(|project| !project.is_empty()) {
            let counts = by_project.entry(project.clone()).or_default();
            if !task.objective {
                let key = task.status.map_or(UNSET_STATUS, Status::id).to_owned();
                *counts.entry(key).or_insert(0) += 1;
            }
        }
    }

    let mut waiting = Vec::new();
    let mut ready = Vec::new();
    let mut in_progress = Vec::new();
    // A task outside the sections does not change the brief, but a due date it cannot read is listed.
    let mut due_ignored = Vec::new();
    for task in scoped {
        if task.objective {
            continue;
        }
        if task.status.is_some_and(Status::waits_on_owner) {
            waiting.push(task);
        } else if task.is_ready() {
            ready.push(task);
        } else if task.status == Some(Status::InProgress) {
            in_progress.push(BriefTask {
                task,
                metrics: None,
                due: DueMark::default(),
            });
        } else if let Some(DueDate::Malformed(value)) = &task.due {
            due_ignored.push(IgnoredDue {
                number: task.number,
                value: value.clone(),
            });
        }
    }
    let mut sections = [
        ordered(waiting, &graph),
        ordered(ready, &graph),
        in_progress,
    ];
    for section in &mut sections {
        let (entries, ignored) = with_due_dates(std::mem::take(section), today);
        *section = entries;
        due_ignored.extend(ignored);
    }
    let [waiting_on_owner, ready, in_progress] = sections;
    due_ignored.sort_by_key(|ignored| ignored.number);

    let session = waiting_on_owner
        .iter()
        .filter(|entry| {
            entry
                .task
                .labels
                .iter()
                .any(|l| binding.is_session_label(l))
        })
        .cloned()
        .collect();
    let warnings = (!graph.cycles.is_empty()
        || !graph.truncated.is_empty()
        || !graph.children_waiting.is_empty())
    .then(|| GraphWarnings {
        cycles: graph.cycles.clone(),
        truncated: graph.truncated.clone(),
        children_waiting: graph.children_waiting.clone(),
    });

    Brief {
        waiting_on_owner,
        ready,
        in_progress,
        by_project,
        session,
        graph: warnings,
        due_ignored,
        controller: None,
        codex_token: None,
        dossier: Vec::new(),
        outside_tracker: OutsideTracker::default(),
        standup: None,
        not_ported: not_ported(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::CheckId;

    fn finding(project: &str, location: &str) -> Finding {
        Finding {
            check: CheckId::InboxStale,
            project: project.to_owned(),
            location: location.to_owned(),
            text: "t".to_owned(),
            why: "w".to_owned(),
            url: None,
        }
    }

    /// The section groups the findings by project in the order of their first finding, keeps the first `max` of each
    /// and says how many more, as the prototype does for its brief; the JSON keeps that order.
    #[test]
    fn the_outside_tracker_section_groups_and_cuts_as_the_prototype() {
        let findings = vec![
            finding("zeta", "#1"),
            finding("alpha", "#2"),
            finding("zeta", "#3"),
            finding("zeta", "#4"),
        ];
        let section = OutsideTracker::of(findings, 2);
        let names: Vec<&str> = section.0.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["zeta", "alpha"]);
        let zeta = &section.0[0].1;
        assert_eq!((zeta.total, zeta.items.len(), zeta.more), (3, 2, 1));
        assert_eq!(zeta.items[1].location, "#3");
        let alpha = &section.0[1].1;
        assert_eq!((alpha.total, alpha.items.len(), alpha.more), (1, 1, 0));
        let json = serde_json::to_string(&section).unwrap();
        assert!(json.starts_with("{\"zeta\":{\"total\":3,"), "{json}");
        assert!(OutsideTracker::of(Vec::new(), 10).is_empty());
    }

    /// A dossier's warning has the prototype's keys: the first five always, the others only where the prototype
    /// has them, `task` null on a worker's branch whose name gives none.
    #[test]
    fn a_dossier_warning_has_the_prototype_s_keys() {
        let plain = DossierWarning {
            project: Some("alpha".to_owned()),
            folder: "/fake/alpha".to_owned(),
            problem: DossierProblem::NoRemote,
            branch: None,
            ahead: None,
            detail: None,
            repo: None,
            task: None,
            never_pushed: None,
            expected: false,
            site_declared: false,
        };
        assert_eq!(
            serde_json::to_value(&plain).unwrap(),
            serde_json::json!({"project": "alpha", "folder": "/fake/alpha", "problem": "no_remote", "branch": null, "ahead": null})
        );
        let worker = DossierWarning {
            problem: DossierProblem::BranchNotPushed,
            branch: Some("w/x".to_owned()),
            ahead: Some(2),
            task: Some(None),
            never_pushed: Some(true),
            expected: true,
            ..plain.clone()
        };
        let value = serde_json::to_value(&worker).unwrap();
        assert_eq!(value["task"], Value::Null);
        assert_eq!(value["never_pushed"], true);
        assert_eq!(value["expected"], true);
        assert!(value.get("detail").is_none() && value.get("sede").is_none());
        let product = DossierWarning {
            problem: DossierProblem::ProductWithoutClone,
            repo: Some("o/r".to_owned()),
            detail: Some("d".to_owned()),
            site_declared: true,
            ..plain
        };
        let value = serde_json::to_value(&product).unwrap();
        assert_eq!(
            (&value["problem"], &value["repo"], &value["sede"]),
            (
                &serde_json::json!("product_without_clone"),
                &serde_json::json!("o/r"),
                &serde_json::json!(true)
            )
        );
    }

    /// The brief names the seven checks it does not run, in the prototype's order, as `outside_tracker:<id>`.
    #[test]
    fn the_checks_not_ported_are_declared() {
        let declared = not_ported();
        assert_eq!(declared.len(), 7);
        assert_eq!(declared[0], "outside_tracker:report-fields");
        assert_eq!(declared[6], "outside_tracker:dispatch-out-of-scope");
    }

    #[test]
    fn a_standup_s_outcome_is_named_as_the_json_writes_it() {
        for outcome in [
            StandupOutcome::Done,
            StandupOutcome::ChecksFailed,
            StandupOutcome::SummaryFailed,
            StandupOutcome::ScriptFailed,
            StandupOutcome::CollectionFailed,
            StandupOutcome::SkippedForBudget,
        ] {
            assert_eq!(serde_json::to_value(outcome).unwrap(), outcome.id());
        }
    }
}
