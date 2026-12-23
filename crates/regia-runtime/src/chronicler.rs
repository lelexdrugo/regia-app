//! The chronicler's moviola (#493): `moviola due` and `moviola collect` as the controller asks them before a
//! session, composed here, where the moviola's links are, so that `controller run` and the app's resident read the
//! same. The composition is the one of the command (`regia-cli`'s `moviola due` and `moviola collect`), in the same
//! order: the project's issues (the file of the prototype's variable when it names one, else the tracker's), the caps
//! of `due` from the prototype's variables, the tracker's links, and the dossier's git. The project's folder is the
//! registry's, which the controller already read, and the clock the controller's.
//!
//! `due`'s reason is the catalog's sentence, as the command prints it: this module repeats the command's mapping
//! until the two compositions are one (#493/V2).

use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use regia_agents::{LaunchSurface, Policy, Role};
use regia_controller::schedule::{
    ChatAgent, Chronicler, Due, Moviola, PrecheckBudget, TrackerProjects,
};
use regia_core::moviola::pyjson::{self, Json, Object};
use regia_core::moviola::{
    self, CollectError, DueReason, DueSettings, Exception, LinkSettings, ProjectGit,
};
use regia_core::{Tracker, TrackerBinding, TrackerConfigV1};
use regia_git::Git;
use regia_github::GhTracker;
use regia_i18n::{Catalog, Language, config_message};
use regia_identity::{config_dir, state_dir};
use regia_store::WallTime;
use serde_json::Value;

use crate::{dossier_dir, tracker_links};

/// The chronicler of a resident on the state folder `folder`, whose sessions start on `surface` (the steps' own,
/// `Dry` for a run that starts nothing): the moviola and the active projects from the tracker, the precheck's
/// budget gate with the clock `fixed` when the run fixes one, the agent of the `chronicler` role, and only
/// `projects` when the run names some.
#[must_use]
pub fn chronicler_of(
    policy: &Policy,
    surface: Arc<dyn LaunchSurface + Send + Sync>,
    folder: &Path,
    fixed: Option<WallTime>,
    projects: Vec<String>,
) -> Chronicler {
    Chronicler::new(
        Arc::new(TrackerMoviola::new(Language::detect())),
        Arc::new(TrackerProjects {
            folder: Some(folder.to_path_buf()),
        }),
        Arc::new(PrecheckBudget {
            folder: Some(folder.to_path_buf()),
            fixed,
        }),
        surface,
    )
    .with_agent(chronicler_agent(policy))
    .only(projects)
}

/// The agent of the chronicler's sessions when its operation names no model or effort: the `chronicler` role's,
/// not the orchestrator's.
#[must_use]
pub fn chronicler_agent(policy: &Policy) -> ChatAgent {
    let assignment = policy.assign(Role::Chronicler, None);
    ChatAgent {
        service: assignment.service,
        model: assignment.model_id(),
        effort: Some(assignment.effort_level()),
    }
}

/// The moviola of `controller run` and of the app's resident: the tracker's issues, or a file of them.
pub struct TrackerMoviola {
    language: Language,
    issues: Option<PathBuf>,
    links: Option<LinkSettings>,
}

/// One call's reads, with the catalog of its sentences, which no other thread shares.
struct Reads {
    catalog: Catalog,
    issues: Option<PathBuf>,
}

impl TrackerMoviola {
    /// The moviola that reads the tracker, unless the prototype's variable names a file of issues; its sentences in
    /// `language`.
    #[must_use]
    pub fn new(language: Language) -> TrackerMoviola {
        TrackerMoviola {
            language,
            issues: None,
            links: None,
        }
    }

    /// The issues from `file`, read without the network, in place of the tracker's and of the variable's.
    #[must_use]
    pub fn with_issues(mut self, file: PathBuf) -> TrackerMoviola {
        self.issues = Some(file);
        self
    }

    /// These links, in place of the tracker's configuration's.
    #[must_use]
    pub fn with_links(mut self, links: LinkSettings) -> TrackerMoviola {
        self.links = Some(links);
        self
    }

    fn reads(&self) -> Reads {
        Reads {
            catalog: Catalog::new(self.language),
            issues: self.issues.clone(),
        }
    }

    /// The links this moviola names, else the tracker's configuration's.
    fn links(&self) -> Result<LinkSettings, String> {
        match &self.links {
            Some(links) => Ok(links.clone()),
            None => tracker_links().map_err(|error| error.to_string()),
        }
    }
}

impl Reads {
    /// The project's folder, as the command takes the registry's: none is an unknown project.
    fn folder<'a>(&self, project: &str, folder: Option<&'a Path>) -> Result<&'a Path, String> {
        folder
            .filter(|folder| !folder.as_os_str().is_empty())
            .ok_or_else(|| {
                self.catalog
                    .message_with("moviola-unknown-project", "project", project)
            })
    }

    /// The issues of `project`: the file this moviola names, else the prototype's variable's, else the tracker's.
    fn issues(&self, project: &str) -> Result<Vec<Object>, String> {
        let variable = std::env::var_os(moviola::issues_variable())
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let Some(file) = self.issues.clone().or(variable) else {
            return self.tracker_issues(project);
        };
        let catalog = &self.catalog;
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
    fn tracker_issues(&self, project: &str) -> Result<Vec<Object>, String> {
        let catalog = &self.catalog;
        let failed = |reason: &dyn Display| {
            catalog.message_with("moviola-issues-tracker", "reason", &reason.to_string())
        };
        let config = TrackerConfigV1::load(
            state_dir().as_deref(),
            dossier_dir().as_deref(),
            config_dir().as_deref(),
        )
        .map_err(|error| failed(&config_message(&error, catalog)))?;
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

    /// `due`'s caps from the prototype's variables, by their defaults where they are not set.
    fn due_settings(&self) -> Result<DueSettings, String> {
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
                            self.catalog
                                .message_with("moviola-not-a-whole-number", "value", &text)
                        )
                    })
            }
        };
        Ok(DueSettings {
            stall_hours: read(stall, defaults.stall_hours)?,
            round_cap: read(rounds, defaults.round_cap)?,
        })
    }

    fn collect_error(&self, error: &CollectError) -> String {
        match error {
            CollectError::Since(value) => {
                self.catalog
                    .message_with("moviola-since-invalid", "since", value)
            }
            CollectError::Moviola(error) => error.to_string(),
        }
    }
}

/// The dossier's git, through `regia-git`: also `moviola export`'s ([`crate::export_story`]).
pub(crate) struct DossierGit(pub(crate) Option<Git>);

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

impl Moviola for TrackerMoviola {
    fn due(&self, project: &str, folder: Option<&Path>, now: DateTime<Utc>) -> Result<Due, String> {
        let reads = self.reads();
        let folder = reads.folder(project, folder)?;
        let issues = reads.issues(project)?;
        let settings = reads.due_settings()?;
        let links = self.links()?;
        let git = DossierGit(Git::resolve().ok());
        let due = moviola::due(project, folder, &issues, false, now, settings, &links, &git)
            .map_err(|error| reads.collect_error(&error))?;
        let kind = due
            .kind
            .and_then(|kind| serde_json::to_value(kind).ok())
            .and_then(|kind| kind.as_str().map(str::to_owned));
        Ok(Due {
            due: due.due,
            reason: reason(&due.reason, &reads.catalog),
            kind,
        })
    }

    fn collect(&self, project: &str, folder: &Path, now: DateTime<Utc>) -> Result<Value, String> {
        let reads = self.reads();
        let folder = reads.folder(project, Some(folder))?;
        let issues = reads.issues(project)?;
        let links = self.links()?;
        let git = DossierGit(Git::resolve().ok());
        let facts = moviola::collect(project, folder, None, &issues, now, &links, &git)
            .map_err(|error| reads.collect_error(&error))?;
        serde_json::to_value(&facts).map_err(|error| error.to_string())
    }
}

/// `due`'s reason in the catalog's words, as `moviola due` prints it.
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
