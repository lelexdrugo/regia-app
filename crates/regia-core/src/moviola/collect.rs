//! `collect` (the prototype's `raccogli.py` and the helpers of its `fonti.py`, §7 of the dossier's
//! `docs/moviola/CONTRATTO.md`): the facts since the last milestone, as pointers only, for the chronicler, who reads them
//! and then calls `record`. Nothing of an issue's, a commit's or a decision's content: issues' numbers with their URL and
//! status, reports' paths, commits' hashes, lines of the decisions, and the aggregates (numbers the moviola makes) of the
//! tasks with activity in the window. The answer has the product's names, provisional until the gate of the names (#223
//! of the dossier); the aggregates' rows go as they are written.
//!
//! Limits the prototype declares, kept: the tracker gives an issue's last update and not when it closed, so a closed issue
//! is one closed with an update after the start; a report is dated by its file's name, a day; a decision by the date at
//! the head of its line.
//!
//! Where it differs: the issues come from the caller, which reads the tracker or a file; the commits from the caller's
//! git (`ProjectGit`); a link on the way to the decisions, or a decisions' file that is a link, is refused or skipped as the
//! moviola's reads do with the reports (threat model T05); an issue whose number is not a whole number is an error.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::OnceLock;

use chrono::{DateTime, Utc};
use regex::Regex;
use serde::Serialize;

use super::files::{Place, moviola_dir, read_objects};
use super::format::format;
use super::pyjson::{Json, Object};
use super::record::milestones;
use super::report::read_reports;
use super::store::INSTANT;
use super::{LinkSettings, MoviolaError, ProjectGit, parse_ts};
use crate::model::{IssueState, Task};
use crate::pystr;

/// The most commits the facts list, the newest (`commit_dal`'s `limite`).
pub const COMMIT_LIMIT: usize = 200;

/// The prototype's variable that names a file of the issues, in place of the tracker (`MOVIOLA_TASKS`).
pub fn issues_variable() -> &'static str {
    &format().issue.variable
}

/// Where the window of the facts starts (`risolvi_dal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SinceFrom {
    /// The last milestone, the default.
    LastMilestone,
    /// A milestone named by its id.
    Milestone,
    /// A date or an instant.
    Date,
    /// The start: no milestone yet.
    Start,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Since {
    pub from: SinceFrom,
    pub value: Option<String>,
    pub ts: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IssueFact {
    pub number: Json,
    pub url: Json,
    pub status: Json,
    pub updated: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub objective: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub parent: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Issues {
    pub closed: Vec<IssueFact>,
    pub changed: Vec<IssueFact>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReportFact {
    pub path: String,
    pub task: i128,
    pub kind: Json,
    pub date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check_outcomes: Option<Vec<Json>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitFact {
    pub hash: String,
    pub ts: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Commits {
    pub list: Vec<CommitFact>,
    pub truncated: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DecisionFact {
    pub file: String,
    pub line: usize,
    pub date: String,
}

/// The facts (`moviola.fatti/v0`).
#[derive(Debug, Clone, Serialize)]
pub struct Facts {
    pub schema: String,
    pub project: String,
    pub since: Since,
    pub until: String,
    pub last_milestone: Option<String>,
    pub issues: Issues,
    pub reports: Vec<ReportFact>,
    pub commits: Commits,
    pub decisions: Vec<DecisionFact>,
    pub aggregates: Vec<Object>,
}

#[derive(Debug, thiserror::Error)]
pub enum CollectError {
    /// `--since` names neither a milestone of the project nor a date.
    #[error("`{0}` is neither a milestone of this project nor a date")]
    Since(String),
    #[error(transparent)]
    Moviola(#[from] MoviolaError),
}

/// The window's start (`risolvi_dal`): how it was given, its value, its instant, and the milestone it is when it is one.
pub(crate) struct Start {
    pub since: SinceFrom,
    pub value: Option<String>,
    pub at: Option<DateTime<Utc>>,
    pub milestone: Option<String>,
}

fn text(record: &Object, key: &str) -> String {
    record.value(key).as_str().unwrap_or_default().to_owned()
}

fn resolve_since(since: Option<&str>, milestones: &[Object]) -> Result<Start, CollectError> {
    let keys = &format().milestone;
    let Some(since) = since else {
        return Ok(match milestones.last() {
            Some(last) => Start {
                since: SinceFrom::LastMilestone,
                value: Some(text(last, &keys.id)),
                at: parse_ts(&text(last, &keys.ts)),
                milestone: Some(text(last, &keys.id)),
            },
            None => Start {
                since: SinceFrom::Start,
                value: None,
                at: None,
                milestone: None,
            },
        });
    };
    if let Some(milestone) = milestones
        .iter()
        .find(|milestone| milestone.value(&keys.id).as_str() == Some(since))
    {
        return Ok(Start {
            since: SinceFrom::Milestone,
            value: Some(since.to_owned()),
            at: parse_ts(&text(milestone, &keys.ts)),
            milestone: Some(since.to_owned()),
        });
    }
    match parse_ts(since) {
        Some(at) => Ok(Start {
            since: SinceFrom::Date,
            value: Some(since.to_owned()),
            at: Some(at),
            milestone: None,
        }),
        None => Err(CollectError::Since(since.to_owned())),
    }
}

fn decision_line() -> &'static Regex {
    static LINE: OnceLock<Regex> = OnceLock::new();
    LINE.get_or_init(|| {
        Regex::new(r"\A- (\d{4}-\d{2}-\d{2}) ·").expect("the pattern of a decision")
    })
}

/// Whether `name` is an archive of the decisions as the prototype's `glob("decisioni-*.md")` finds it: without regard to
/// case on Windows.
pub(super) fn is_archive(name: &str) -> bool {
    let keys = &format().decisions;
    let (name, prefix, suffix) = if cfg!(windows) {
        (
            name.to_lowercase(),
            keys.archive_prefix.to_lowercase(),
            keys.archive_suffix.to_lowercase(),
        )
    } else {
        (
            name.to_owned(),
            keys.archive_prefix.clone(),
            keys.archive_suffix.clone(),
        )
    };
    name.len() >= prefix.len() + suffix.len()
        && name.starts_with(&prefix)
        && name.ends_with(&suffix)
}

/// `_decisioni`: the entries of the archives of the decisions, by name, then of the decisions' file, from `day` on.
fn decisions(folder: &Path, day: Option<&str>) -> Result<Vec<DecisionFact>, MoviolaError> {
    let keys = &format().decisions;
    let dir = folder.join(&keys.folder);
    match fs::symlink_metadata(&dir) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => {
            return Err(MoviolaError::Read {
                file: keys.folder.clone(),
                source,
            });
        }
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(MoviolaError::Link(keys.folder.clone()));
        }
        Ok(metadata) if !metadata.is_dir() => return Ok(Vec::new()),
        Ok(_) => {}
    }
    let entries = fs::read_dir(&dir).map_err(|source| MoviolaError::Read {
        file: keys.folder.clone(),
        source,
    })?;
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| MoviolaError::Read {
            file: keys.folder.clone(),
            source,
        })?;
        if let Some(name) = entry.file_name().to_str().filter(|name| is_archive(name)) {
            names.push(name.to_owned());
        }
    }
    names.sort();
    names.push(keys.file.clone());
    let mut out = Vec::new();
    for name in names {
        let path = dir.join(&name);
        let shown = format!("{}/{name}", keys.folder);
        if !fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_file()) {
            continue;
        }
        let bytes = fs::read(&path).map_err(|source| MoviolaError::Read {
            file: shown.clone(),
            source,
        })?;
        let text = String::from_utf8(bytes).map_err(|_| MoviolaError::Invalid {
            place: shown.clone(),
            problem: "not UTF-8".to_owned(),
        })?;
        for (index, line) in pystr::split_lines(&text).into_iter().enumerate() {
            let Some(captures) = decision_line().captures(line) else {
                continue;
            };
            let date = captures[1].to_owned();
            if day.is_none_or(|day| date.as_str() >= day) {
                out.push(DecisionFact {
                    file: shown.clone(),
                    line: index + 1,
                    date,
                });
            }
        }
    }
    Ok(out)
}

/// `commit_dal`: the commits of `log` (`git log --format=%H%x09%cI`) after `since`, oldest first, the last
/// [`COMMIT_LIMIT`], and how many were cut. No log, no commits.
pub fn commits_since(log: Option<&str>, since: Option<DateTime<Utc>>) -> Commits {
    let Some(log) = log else {
        return Commits {
            list: Vec::new(),
            truncated: 0,
        };
    };
    let mut list: Vec<CommitFact> = pystr::split_lines(log)
        .into_iter()
        .filter_map(|line| {
            let (hash, when) = line.split_once('\t').unwrap_or((line, ""));
            let at = parse_ts(when)?;
            since.is_none_or(|since| at > since).then(|| CommitFact {
                hash: hash.to_owned(),
                ts: at.format(INSTANT).to_string(),
            })
        })
        .collect();
    list.sort_by(|a, b| (&a.ts, &a.hash).cmp(&(&b.ts, &b.hash)));
    let truncated = list.len().saturating_sub(COMMIT_LIMIT);
    Commits {
        list: list.split_off(truncated),
        truncated,
    }
}

/// The issues by number (`sorted(issue, key=lambda x: x["number"])`); a number that is not a whole number is an error.
pub(crate) fn by_number(issues: &[Object]) -> Result<Vec<&Object>, MoviolaError> {
    let key = &format().issue.number;
    let mut keyed = Vec::new();
    for issue in issues {
        match issue.get(key) {
            Some(Json::Int(number)) => keyed.push((*number, issue)),
            _ => {
                return Err(MoviolaError::Invalid {
                    place: format().issue.variable.clone(),
                    problem: format!("an issue's `{key}` is not a whole number"),
                });
            }
        }
    }
    keyed.sort_by_key(|(number, _)| *number);
    Ok(keyed.into_iter().map(|(_, issue)| issue).collect())
}

/// An issue's last update, read as the prototype's `parse_ts` reads it.
pub(crate) fn updated(issue: &Object) -> Option<DateTime<Utc>> {
    issue
        .value(&format().issue.updated)
        .as_str()
        .and_then(parse_ts)
}

/// `raccogli`: the facts of `project`, whose dossier is `folder`, from `since` (a milestone's id, a date or an instant;
/// the last milestone when `None`) to `now`. `issues` are the tracker's, in the prototype's shape ([`issue_record`]).
pub fn collect(
    project: &str,
    folder: &Path,
    since: Option<&str>,
    issues: &[Object],
    now: DateTime<Utc>,
    links: &LinkSettings,
    git: &dyn ProjectGit,
) -> Result<Facts, CollectError> {
    let format = format();
    let milestones = milestones(folder)?;
    let start = resolve_since(since, &milestones)?;
    let day = start.at.map(|at| at.format("%Y-%m-%d").to_string());
    let ts = start.at.map(|at| at.format(INSTANT).to_string());

    let keys = &format.issue;
    let (mut closed, mut changed) = (Vec::new(), Vec::new());
    for issue in by_number(issues)? {
        let Some(at) = updated(issue) else { continue };
        if start.at.is_some_and(|start| at <= start) {
            continue;
        }
        let number = issue.value(&keys.number).clone();
        let given = issue.value(&keys.url);
        let url = if given.truthy() {
            given.clone()
        } else {
            match &number {
                Json::Int(n) => u64::try_from(*n)
                    .ok()
                    .and_then(|n| links.issue_url(n))
                    .map_or(Json::Null, Json::Str),
                _ => Json::Null,
            }
        };
        let fact = IssueFact {
            number,
            url,
            status: issue.value(&keys.status).clone(),
            updated: at.format(INSTANT).to_string(),
            objective: issue.value(&keys.objective).truthy(),
            parent: issue.value(&keys.subs).truthy(),
        };
        if issue.value(&keys.state).as_str() == Some(keys.closed.as_str()) {
            closed.push(fact);
        } else {
            changed.push(fact);
        }
    }

    let mk = &format.milestone;
    let mut covered: Vec<String> = Vec::new();
    if start.milestone.is_some() {
        let ts = ts.clone().unwrap_or_default();
        for milestone in &milestones {
            if text(milestone, &mk.ts) <= ts
                && let Some(Json::List(reports)) = milestone
                    .value(&mk.refs)
                    .as_object()
                    .map(|refs| refs.value(&format.refs.report))
            {
                covered.extend(reports.iter().filter_map(Json::as_str).map(str::to_owned));
            }
        }
    }
    let folder_prefix = format.report.folder.join("/");
    let outcome = &format.check.outcome;
    let mut reports = Vec::new();
    for report in read_reports(folder)? {
        let path = format!("{folder_prefix}/{}", report.file);
        let Some(date) = report.date.clone() else {
            continue;
        };
        if day.as_ref().is_some_and(|day| date < *day) || covered.contains(&path) {
            continue;
        }
        let mut outcomes: Vec<Json> = Vec::new();
        for check in &report.checks {
            let value = check.value(outcome);
            if value.truthy() && !outcomes.iter().any(|known| known.py_eq(value)) {
                outcomes.push(value.clone());
            }
        }
        if !outcomes.iter().all(|value| value.as_str().is_some()) {
            return Err(MoviolaError::Invalid {
                place: path,
                problem: format!("outcomes of `{}` that do not sort", format.report.checks),
            }
            .into());
        }
        outcomes.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        reports.push(ReportFact {
            path,
            task: report.task,
            kind: report.kind.clone(),
            date,
            check_outcomes: (!outcomes.is_empty()).then_some(outcomes),
        });
    }

    let commits = commits_since(git.log(folder).as_deref(), start.at);
    let ak = &format.aggregate;
    let mut aggregates = Vec::new();
    for (place, row) in aggregate_rows(folder)? {
        if let Some(start) = start.at {
            let window = row.value(&ak.window);
            if !window.truthy() {
                continue;
            }
            let end = match window {
                Json::List(ends) if ends.len() >= 2 => ends[1].as_str().and_then(parse_ts),
                _ => None,
            };
            let end = end.ok_or_else(|| {
                place.invalid(format!("`{}` has no end that is an instant", ak.window))
            })?;
            if end <= start {
                continue;
            }
        }
        aggregates.push(row);
    }
    let last = milestones.last().map(|last| text(last, &mk.id));
    Ok(Facts {
        schema: format.schemas.facts.clone(),
        project: project.to_owned(),
        since: Since {
            from: start.since,
            value: start.value,
            ts,
        },
        until: now.format(INSTANT).to_string(),
        last_milestone: last,
        issues: Issues { closed, changed },
        reports,
        commits,
        decisions: decisions(folder, day.as_deref())?,
        aggregates,
    })
}

/// The aggregates' rows as written (`dati.aggregati`).
pub(crate) fn aggregate_rows(folder: &Path) -> Result<Vec<(Place, Object)>, MoviolaError> {
    let dir = moviola_dir(folder)?;
    read_objects(dir.as_deref(), &format().aggregates)
}

/// A task of the tracker as the prototype's `regia --json task list` gives it, in the keys `due` and `collect` read: its
/// number, URL, status by its v1 label, state, last update, whether it is an Objective, and its sub-issues.
pub fn issue_record(task: &Task) -> Object {
    let keys = &format().issue;
    let state = |state: IssueState| {
        Json::Str(if state == IssueState::Closed {
            keys.closed.clone()
        } else {
            keys.open.clone()
        })
    };
    let mut out = Object::new();
    out.insert(keys.number.clone(), Json::Int(i128::from(task.number)));
    out.insert(keys.url.clone(), Json::Str(task.url.clone()));
    out.insert(
        keys.status.clone(),
        task.status
            .and_then(crate::v1::status_label)
            .map_or(Json::Null, Json::Str),
    );
    out.insert(keys.state.clone(), state(task.state));
    out.insert(keys.updated.clone(), Json::Str(task.updated_at.clone()));
    out.insert(keys.objective.clone(), Json::Bool(task.objective));
    let subs = task
        .sub_issues
        .iter()
        .map(|(number, sub)| Json::List(vec![Json::Int(i128::from(*number)), state(*sub)]))
        .collect();
    out.insert(keys.subs.clone(), Json::List(subs));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commits_after_the_start_oldest_first_and_the_last_ones_only() {
        let log = "b\t2026-10-19T20:00:00+02:00\na\t2026-10-18T09:00:00Z\nnot a line\nc\t2026-10-19T18:00:00Z";
        let all = commits_since(Some(log), None);
        assert_eq!(
            all.list
                .iter()
                .map(|commit| commit.hash.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(
            all.list[1].ts, "2026-10-19T18:00:00Z",
            "an offset becomes UTC"
        );
        let since = commits_since(Some(log), parse_ts("2026-10-19T18:00:00Z"));
        assert!(since.list.is_empty(), "after, not at: {since:?}");
        assert_eq!(
            commits_since(None, None),
            Commits {
                list: Vec::new(),
                truncated: 0
            }
        );
        let many: String = (0..205)
            .map(|n| format!("{n:040x}\t2026-10-19T{:02}:{:02}:00Z\n", n / 60, n % 60))
            .collect();
        let cut = commits_since(Some(&many), None);
        assert_eq!((cut.list.len(), cut.truncated), (COMMIT_LIMIT, 5));
        assert_eq!(cut.list[0].hash, format!("{:040x}", 5));
    }

    #[test]
    fn an_archive_of_the_decisions_is_the_prototype_s_glob() {
        assert!(
            is_archive("decisioni-2026-10.md")
                && is_archive("decisioni-.md")
                && !is_archive("decisioni.md")
        );
        assert!(!is_archive("xdecisioni-2026-10.md") && !is_archive("decisioni-2026-10.txt"));
    }
}
