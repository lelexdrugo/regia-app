//! `moviola due`, `moviola collect`, `moviola record` and `moviola commit` (#492 of the dossier): the prototype's
//! `due`, `raccogli` and `registra`, and the chronicler's commit, with names that stay provisional until the gate of the
//! names (#223). Each prints its JSON on stdout, or says why it did nothing in the catalog's words on stderr, with
//! exit 1, as `consolidate` does.
//!
//! In the prototype's order:
//! - **the project's folder**: as for `consolidate`, `--registry`, else the prototype's variable, else the tracker's
//!   registry.
//! - **the issues** (`due` but by hand, `collect`): the file `--tracker` names, else the one of the prototype's variable,
//!   read without the network; else the project's issues on the tracker, Objectives and closed ones included, each
//!   in the keys of the prototype's `regia --json task list` (`issue_record`). An empty name counts as none.
//! - **the clock**: `REGIA_NOW`'s, else the machine's: the instant `due` and `collect` ask at, and a milestone's when
//!   `--ts` does not give one. The prototype's `--adesso` is this variable here.
//! - **the links** of the issues that carry no URL: the tracker's configuration by the prototype's rule
//!   (`regia_runtime::tracker_links`), read before the facts, where the prototype reads it while it gathers them.
//! - **the record** (`record milestone`, `record direction`): the file `--file` names, or stdin for `-`, as Python's JSON.
//! - **git**: the dossier's own, through `regia-git`, for the commits since the window's start and the hashes a record
//!   cites. A git that cannot run answers nothing, as the prototype's `_git` gives for a failed call.
//! - **`due`'s caps**: the stall's hours and the cap of rounds, from the prototype's variables, read as Python's
//!   `int()` reads them; one that is not a whole number is an error, where the prototype stops when it loads.

use std::fmt::Display;
use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use regia_core::moviola::pyjson::{self, Json, Object};
use regia_core::moviola::{
    self, CollectError, DueReason, DueSettings, Exception, LinkSettings, MilestoneRequest, Problem,
    ProblemKind, ProjectGit, RecordError,
};
use regia_core::{Tracker, TrackerBinding};
use regia_git::{Checkpoint, Git, Outcome};
use regia_github::GhTracker;
use regia_i18n::Catalog;
use serde_json::json;

use super::{project_folder_of, registry_file};
use crate::clock::Clock;

/// The dossier's git, through `regia-git`.
pub(super) struct DossierGit(Option<Git>);

impl ProjectGit for DossierGit {
    fn log(&self, folder: &Path) -> Option<String> {
        self.0.as_ref()?.commit_log(folder)
    }

    fn has_commit(&self, folder: &Path, hash: &str) -> bool {
        self.0
            .as_ref()
            .is_some_and(|git| git.has_commit(folder, hash))
    }

    fn full_hash(&self, folder: &Path, hash: &str) -> Option<String> {
        self.0.as_ref()?.commit_hash(folder, hash)
    }
}

pub(super) fn dossier_git() -> DossierGit {
    DossierGit(Git::resolve().ok())
}

fn now() -> Result<DateTime<Utc>, String> {
    Ok(Clock::read()?.now.with_timezone(&Utc))
}

/// The answer as JSON, as its type writes it: the keys in their order, a record's in its own.
macro_rules! json_text {
    ($answer:expr) => {
        serde_json::to_string_pretty(&$answer).map_err(|error| error.to_string())
    };
}

fn folder(project: &str, registry: Option<&Path>, catalog: &Catalog) -> Result<PathBuf, String> {
    project_folder_of(
        project,
        registry_file(registry, std::env::var_os(moviola::registry_variable())).as_deref(),
        catalog,
    )
}

/// The issues of `project`: the file `--tracker` names, else the prototype's variable's, else the tracker's.
fn issues(project: &str, tracker: Option<&Path>, catalog: &Catalog) -> Result<Vec<Object>, String> {
    let Some(file) = registry_file(tracker, std::env::var_os(moviola::issues_variable())) else {
        return tracker_issues(project, catalog);
    };
    let unreadable = |reason: &dyn Display| {
        format!(
            "{}: {reason}",
            catalog.message_with(
                "moviola-issues-unreadable",
                "file",
                &file.display().to_string()
            )
        )
    };
    let text = std::fs::read_to_string(&file).map_err(|error| unreadable(&error))?;
    let Json::List(items) = pyjson::loads(&text).map_err(|error| unreadable(&error))? else {
        return Err(catalog.message("moviola-issues-not-a-list"));
    };
    items
        .into_iter()
        .map(|item| match item {
            Json::Object(issue) => Ok(issue),
            _ => Err(catalog.message("moviola-issues-not-objects")),
        })
        .collect()
}

/// The project's issues on the tracker, closed ones and Objectives included: those with the project's label.
fn tracker_issues(project: &str, catalog: &Catalog) -> Result<Vec<Object>, String> {
    let failed = |reason: &dyn Display| {
        catalog.message_with("moviola-issues-tracker", "reason", &reason.to_string())
    };
    let config = crate::tracker_config().map_err(|reason| failed(&reason))?;
    let binding = TrackerBinding::new(&config).map_err(|error| failed(&error))?;
    let mut out = Vec::new();
    for raw in GhTracker::new(&config)
        .all_issues()
        .map_err(|error| failed(&error))?
    {
        let task = binding.resolve(raw).map_err(|error| failed(&error))?;
        if task.project.as_deref() == Some(project) {
            out.push(moviola::issue_record(&task));
        }
    }
    Ok(out)
}

/// The tracker's owner, repo and Project, for the URL of an issue that carries none.
fn links() -> Result<LinkSettings, String> {
    regia_runtime::tracker_links().map_err(|error| error.to_string())
}

/// `due`'s caps from the prototype's variables, by their defaults where they are not set.
fn due_settings(catalog: &Catalog) -> Result<DueSettings, String> {
    let (stall, rounds) = moviola::due_variables();
    let defaults = DueSettings::default();
    let read = |name: &str, default: i64| match std::env::var_os(name) {
        None => Ok(default),
        Some(value) => {
            let text = value.to_string_lossy().into_owned();
            pyjson::int_of_text(&text)
                .and_then(|value| i64::try_from(value).ok())
                .ok_or_else(|| {
                    format!(
                        "{name}: {}",
                        catalog.message_with("moviola-not-a-whole-number", "value", &text)
                    )
                })
        }
    };
    Ok(DueSettings {
        stall_hours: read(stall, defaults.stall_hours)?,
        round_cap: read(rounds, defaults.round_cap)?,
    })
}

/// `moviola due`: `{due, reason, kind}`, the reason in the catalog's words.
pub(super) fn due(
    project: &str,
    registry: Option<&Path>,
    manual: bool,
    tracker: Option<&Path>,
    catalog: &Catalog,
) -> Result<String, String> {
    let folder = folder(project, registry, catalog)?;
    let issues = if manual {
        Vec::new()
    } else {
        issues(project, tracker, catalog)?
    };
    let now = now()?;
    let settings = due_settings(catalog)?;
    let links = if manual {
        LinkSettings::default()
    } else {
        links()?
    };
    let due = moviola::due(
        project,
        &folder,
        &issues,
        manual,
        now,
        settings,
        &links,
        &dossier_git(),
    )
    .map_err(|error| collect_error(&error, catalog))?;
    json_text!(json!({"due": due.due, "reason": reason(&due.reason, catalog), "kind": due.kind}))
}

/// `moviola collect`: the facts, as pointers.
pub(super) fn collect(
    project: &str,
    registry: Option<&Path>,
    since: Option<&str>,
    tracker: Option<&Path>,
    catalog: &Catalog,
) -> Result<String, String> {
    let folder = folder(project, registry, catalog)?;
    let issues = issues(project, tracker, catalog)?;
    let now = now()?;
    let links = links()?;
    let facts = moviola::collect(
        project,
        &folder,
        since,
        &issues,
        now,
        &links,
        &dossier_git(),
    )
    .map_err(|error| collect_error(&error, catalog))?;
    json_text!(facts)
}

/// `moviola record milestone`.
pub(super) fn record_milestone(
    project: &str,
    registry: Option<&Path>,
    file: &Path,
    ts: Option<&str>,
    catalog: &Catalog,
) -> Result<String, String> {
    let folder = folder(project, registry, catalog)?;
    let record = read_record(file, catalog)?;
    let git = dossier_git();
    let request = MilestoneRequest {
        project,
        folder: &folder,
        record: &record,
        ts,
        now: now()?,
        random: moviola::random_bits(),
        git: &git,
    };
    json_text!(moviola::record_milestone(&request).map_err(|error| record_error(&error, catalog))?)
}

/// `moviola record direction`.
pub(super) fn record_direction(
    project: &str,
    registry: Option<&Path>,
    file: &Path,
    catalog: &Catalog,
) -> Result<String, String> {
    let folder = folder(project, registry, catalog)?;
    let record = read_record(file, catalog)?;
    json_text!(
        moviola::record_direction(&folder, &record)
            .map_err(|error| record_error(&error, catalog))?
    )
}

/// `moviola record undo`.
pub(super) fn undo(
    project: &str,
    registry: Option<&Path>,
    id: &str,
    catalog: &Catalog,
) -> Result<String, String> {
    let folder = folder(project, registry, catalog)?;
    json_text!(moviola::undo(project, &folder, id).map_err(|error| record_error(&error, catalog))?)
}

/// `moviola commit`: the chronicler's last step (S3 of the dossier's `da-decidere.md`). The moviola's folder alone,
/// committed and pushed as `checkpoint` commits the dossier's named files, with its fetch, fast-forward and push, and
/// without them: a step of the orchestrator may be writing the dossier's state or decisions at that moment, which is why
/// the prototype's chronicler never runs `checkpoint`. A writer's lock or temporary file stays out. The outcome is in
/// `checkpoint`'s keys, and one that is not a commit is not an error: exit 0, as `checkpoint`'s.
pub(super) fn commit(
    project: &str,
    registry: Option<&Path>,
    message: Option<&str>,
    catalog: &Catalog,
) -> Result<String, String> {
    let folder = folder(project, registry, catalog)?;
    let clock = Clock::read()?;
    let message = match message {
        Some(message) => message.to_owned(),
        None => {
            let last = moviola::read_milestones(&folder)
                .ok()
                .and_then(|milestones| milestones.last().map(|milestone| milestone.id.clone()));
            match last {
                Some(id) => format!("{project}: moviola {id}"),
                None => format!("{project}: moviola"),
            }
        }
    };
    let files = [moviola::versioned_folder()];
    let shown = folder.display().to_string();
    let request = Checkpoint {
        folder: &shown,
        message: &message,
        files: &files,
        date: clock.commit_date(),
    };
    let dossier = regia_git::sync_only(&request, &moviola::is_transient);
    let ok = dossier.outcome != Outcome::Unavailable;
    json_text!(json!({"ok": ok, "project": project, "dossier": dossier}))
}

/// The record in `file`, or on stdin for `-`, as Python's `json.loads` reads it.
fn read_record(file: &Path, catalog: &Catalog) -> Result<Json, String> {
    let shown = file.display().to_string();
    let text = if file.as_os_str() == "-" {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).map(|_| text)
    } else {
        std::fs::read_to_string(file)
    };
    let text = text.map_err(|error| {
        format!(
            "{}: {error}",
            catalog.message_with("moviola-record-unreadable", "file", &shown)
        )
    })?;
    pyjson::loads(&text).map_err(|error| {
        format!(
            "{shown}: {}",
            catalog.message_with("moviola-record-not-json", "reason", &error.to_string())
        )
    })
}

fn collect_error(error: &CollectError, catalog: &Catalog) -> String {
    match error {
        CollectError::Since(value) => catalog.message_with("moviola-since-invalid", "since", value),
        CollectError::Moviola(error) => error.to_string(),
    }
}

/// Why `record` wrote nothing, in the prototype's sentences: a refused record lists its problems, one a line.
fn record_error(error: &RecordError, catalog: &Catalog) -> String {
    match error {
        RecordError::Invalid(problems) => problems.iter().fold(
            catalog.message("moviola-invalid-record"),
            |text, problem| format!("{text}\n  - {}", problem_text(problem, catalog)),
        ),
        RecordError::Moviola(error) => error.to_string(),
        RecordError::NotFound { id, project } => format!(
            "{} {project}",
            catalog.message_with("moviola-undo-not-found", "id", id)
        ),
        RecordError::Parent { id, children } => format!(
            "{id} {}",
            catalog.message_with("moviola-undo-parent", "children", &children.join(", "))
        ),
        RecordError::DirectionInUse {
            direction,
            id,
            users,
        } => format!(
            "{} {id} {}",
            catalog.message_with("moviola-undo-direction-opened", "direction", direction),
            catalog.message_with("moviola-undo-direction-used", "users", &users.join(", "))
        ),
    }
}

/// A problem of a record: its path, then what is wrong with it; `--ts`'s is a sentence of its own.
fn problem_text(problem: &Problem, catalog: &Catalog) -> String {
    let plain = |id: &str| catalog.message(id);
    let with = |id: &str, name: &str, value: &str| catalog.message_with(id, name, value);
    let sentence = match &problem.kind {
        ProblemKind::NotAnInstant(ts) => return with("moviola-problem-not-an-instant", "ts", ts),
        ProblemKind::NotAnObject => plain("moviola-problem-not-an-object"),
        ProblemKind::Produced => plain("moviola-problem-produced"),
        ProblemKind::Unknown => plain("moviola-problem-unknown"),
        ProblemKind::Missing => plain("moviola-problem-missing"),
        ProblemKind::Numeric => plain("moviola-problem-numeric"),
        ProblemKind::Url => plain("moviola-problem-url"),
        ProblemKind::TooLong { length, max } => with(
            "moviola-problem-too-long",
            "length",
            &format!("{length} > {max}"),
        ),
        ProblemKind::NotAString => plain("moviola-problem-not-a-string"),
        ProblemKind::Empty => plain("moviola-problem-empty"),
        ProblemKind::NotAListOfStrings => plain("moviola-problem-not-a-list-of-strings"),
        ProblemKind::NotANonEmptyString => plain("moviola-problem-not-a-non-empty-string"),
        ProblemKind::NotAListOfObjects => plain("moviola-problem-not-a-list-of-objects"),
        ProblemKind::IssueNumbers => plain("moviola-problem-issue-numbers"),
        ProblemKind::DuplicateNumbers => plain("moviola-problem-duplicate-numbers"),
        ProblemKind::CommitHashes => plain("moviola-problem-commit-hashes"),
        ProblemKind::NoCommit(hash) => with("moviola-problem-no-commit", "hash", hash),
        ProblemKind::ReportPaths => plain("moviola-problem-report-paths"),
        ProblemKind::ReportOutside(report) => {
            with("moviola-problem-report-outside", "report", report)
        }
        ProblemKind::NoReport(report) => with("moviola-problem-no-report", "report", report),
        ProblemKind::OneOf { words, quoted } => {
            let words: Vec<String> = words
                .iter()
                .map(|word| {
                    if *quoted {
                        format!("«{word}»")
                    } else {
                        word.clone()
                    }
                })
                .collect();
            with("moviola-problem-one-of", "words", &words.join(", "))
        }
        ProblemKind::StringOrNull => plain("moviola-problem-string-or-null"),
        ProblemKind::Slug => plain("moviola-problem-slug"),
        ProblemKind::DirectionExists(direction) => {
            with("moviola-problem-direction-exists", "direction", direction)
        }
        ProblemKind::ParentIds => plain("moviola-problem-parent-ids"),
        ProblemKind::NoParent(id) => with("moviola-problem-no-parent", "id", id),
        ProblemKind::DuplicateIds => plain("moviola-problem-duplicate-ids"),
        ProblemKind::NoParents => plain("moviola-problem-no-parents"),
        ProblemKind::DirectionMismatch => plain("moviola-problem-direction-mismatch"),
        ProblemKind::NoDirection(direction) => {
            with("moviola-problem-no-direction", "direction", direction)
        }
        ProblemKind::NotAMilestone => plain("moviola-problem-not-a-milestone"),
        ProblemKind::ReasonRequired => plain("moviola-problem-reason-required"),
        ProblemKind::Immutable => plain("moviola-problem-immutable"),
    };
    format!("{}: {sentence}", problem.path)
}

/// Why a snapshot is due, or not, in the prototype's sentences.
fn reason(reason: &DueReason, catalog: &Catalog) -> String {
    match reason {
        DueReason::Manual => catalog.message("moviola-due-manual"),
        DueReason::Exceptions(found) => found
            .iter()
            .map(|found| exception(found, catalog))
            .collect::<Vec<_>>()
            .join("; "),
        DueReason::DailyCap(id) => catalog.message_with("moviola-due-daily-cap", "id", id),
        DueReason::NoChange => catalog.message("moviola-due-no-change"),
        DueReason::EndOfPhase(numbers) => {
            let numbers: Vec<String> = numbers
                .iter()
                .map(|number| format!("#{}", number.py_str()))
                .collect();
            catalog.message_with("moviola-due-end-of-phase", "issues", &numbers.join(", "))
        }
        DueReason::Changes {
            since_start,
            issues,
            reports,
            commits,
        } => {
            let since = catalog.message(if *since_start {
                "moviola-due-changes-since-start"
            } else {
                "moviola-due-changes-since-last"
            });
            let counts = [
                ("moviola-due-issues", issues),
                ("moviola-due-reports", reports),
                ("moviola-due-commits", commits),
            ]
            .map(|(id, count)| catalog.message_with(id, "n", &count.to_string()));
            format!("{since}: {}", counts.join(", "))
        }
    }
}

fn exception(exception: &Exception, catalog: &Catalog) -> String {
    match exception {
        Exception::Failed { task, path } => format!(
            "{} ({path})",
            catalog.message_with("moviola-due-failed", "task", &task.to_string())
        ),
        Exception::Defects { task, path } => format!(
            "{} ({path})",
            catalog.message_with("moviola-due-defects", "task", &task.to_string())
        ),
        Exception::Stall { number, hours } => format!(
            "{} {}",
            catalog.message_with("moviola-due-stall", "issue", &number.py_str()),
            catalog.message_with("moviola-due-stall-hours", "hours", &hours.to_string())
        ),
        Exception::Rounds { task, round, cap } => format!(
            "#{} {} ({})",
            task.py_str(),
            catalog.message_with("moviola-due-rounds", "round", &round.py_str()),
            catalog.message_with("moviola-due-cap", "cap", &cap.to_string())
        ),
    }
}

#[cfg(test)]
mod tests {
    use regia_core::moviola::pyjson::Json;
    use regia_i18n::Language;

    use super::*;

    fn problem(path: &str, kind: ProblemKind) -> Problem {
        Problem {
            path: path.to_owned(),
            kind,
        }
    }

    /// One problem a line, each after its path; `--ts`'s is a sentence of its own. The Italian ones are the
    /// prototype's, word for word, which the conformance tests compare (`tests/moviola_write.rs`).
    #[test]
    fn a_refused_record_lists_its_problems_one_a_line() {
        let error = RecordError::Invalid(vec![
            problem("snapshot.risks[0]", ProblemKind::Numeric),
            problem(
                "health",
                ProblemKind::OneOf {
                    words: vec!["healthy".to_owned(), "at risk".to_owned()],
                    quoted: true,
                },
            ),
            problem("--ts", ProblemKind::NotAnInstant("yesterday".to_owned())),
            problem(
                "snapshot.changed[0]",
                ProblemKind::TooLong {
                    length: 2001,
                    max: 2000,
                },
            ),
        ]);
        assert_eq!(
            record_error(&error, &Catalog::new(Language::En)),
            "invalid record:\n  - snapshot.risks[0]: a number given by the chronicler; the moviola makes the numbers\n  - health: must be \
             one of «healthy», «at risk»\n  - --ts «yesterday» is not an ISO 8601 instant\n  - snapshot.changed[0]: text too long (2001 > 2000 \
             characters)"
        );
    }

    /// The pieces of a reason, joined as the prototype joins its sentence.
    #[test]
    fn why_a_snapshot_is_due_joins_its_pieces() {
        let en = Catalog::new(Language::En);
        let found = DueReason::Exceptions(vec![
            Exception::Stall {
                number: Json::Int(40),
                hours: 16,
            },
            Exception::Rounds {
                task: Json::Int(50),
                round: Json::Int(2),
                cap: 2,
            },
        ]);
        assert_eq!(
            reason(&found, &en),
            "stall: #40 in progress with no update for 16 h; #50 is at round 2 (cap 2)"
        );
        let changes = DueReason::Changes {
            since_start: true,
            issues: 1,
            reports: 0,
            commits: 1,
        };
        assert_eq!(
            reason(&changes, &en),
            "changes since the start (no milestone): issues 1, reports 0, commits 1"
        );
        assert_eq!(
            reason(
                &DueReason::EndOfPhase(vec![Json::Int(38), Json::Int(40)]),
                &en
            ),
            "end of a phase: the parent issue closed, #38, #40"
        );
        let undo = RecordError::DirectionInUse {
            direction: "branch".to_owned(),
            id: "01A".to_owned(),
            users: vec!["01B".to_owned(), "01C".to_owned()],
        };
        assert_eq!(
            record_error(&undo, &en),
            "the direction «branch» opened by 01A is used by 01B, 01C"
        );
        let not_found = RecordError::NotFound {
            id: "01A".to_owned(),
            project: "alpha".to_owned(),
        };
        assert_eq!(
            record_error(&not_found, &en),
            "milestone 01A not found in alpha"
        );
    }
}
