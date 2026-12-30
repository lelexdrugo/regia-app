//! The moviola's registry and the settings of its links, composed here as the other reads are (the app and the
//! CLI call this crate, neither composes it): the projects of the registry as the prototype's `moviola serve
//! --tutti` takes them, and for each project the remote of its own repo, read through `regia-git` (the only
//! crate that starts `git`) and reduced to its web page before it goes anywhere.

use std::path::Path;

use regia_core::moviola::{
    self, DueReason, Exception, ExportError, ExportRequest, LinkSettings, Project, normalize_remote,
};
use regia_core::{
    EntryError, Registry, Tracker, TrackerBinding, TrackerConfigV1, TrackerError, V1Error,
    project_entry,
};
use regia_git::Git;
use regia_github::GhTracker;
use regia_i18n::{Arg, Catalog};
use regia_identity::{config_dir, state_dir};

use crate::chronicler::DossierGit;
use crate::dossier_dir;

#[derive(Debug, thiserror::Error)]
pub enum MoviolaError {
    /// In the catalog's words, which the app shows as they are (#685).
    #[error("{}", crate::detected(.0))]
    Format(#[from] V1Error),
    #[error(transparent)]
    Tracker(#[from] TrackerError),
    #[error(transparent)]
    Entry(#[from] EntryError),
}

/// The projects of the registry whose folder is a folder on this machine, read from the tracker: see
/// [`registry_projects`].
pub fn moviola_projects() -> Result<Vec<Project>, MoviolaError> {
    let config = TrackerConfigV1::load(
        state_dir().as_deref(),
        dossier_dir().as_deref(),
        config_dir().as_deref(),
    )?;
    let binding = TrackerBinding::new(&config)?;
    registry_projects(&GhTracker::new(&config), &binding, &config.owner)
}

/// The projects of the registry with a folder on this machine, with the title of their entry: the entry of each
/// open Objective as `projects` builds it, so the registry's own `id` and title win over the Objective's, and the
/// first of two entries with one id is kept. Only the Objectives count, and their status plays no part: an option
/// the configuration does not bind on some issue does not stop the list.
pub fn registry_projects(
    tracker: &impl Tracker,
    binding: &TrackerBinding,
    owner: &str,
) -> Result<Vec<Project>, MoviolaError> {
    let mut projects: Vec<Project> = Vec::new();
    for mut issue in tracker.open_issues()? {
        let body = std::mem::take(&mut issue.body);
        issue.status_option_id = None;
        let task = binding.resolve(issue)?;
        if !task.objective {
            continue;
        }
        let entry = project_entry(&task, &Registry::parse(&body), owner)?;
        let text = |key: &str| {
            entry
                .get(key)
                .and_then(|value| value.as_str())
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        let (Some(id), Some(folder)) = (text("id"), text("folder")) else {
            continue;
        };
        if Path::new(&folder).is_dir() && !projects.iter().any(|project| project.id == id) {
            projects.push(Project {
                id,
                folder: folder.into(),
                title: text("title"),
            });
        }
    }
    Ok(projects)
}

/// What the links of every project share: the tracker's owner, repo and Project, by the prototype's rule. A local
/// configuration that does not read is an error, which names it; with none, or the dossier's unreadable, the links
/// have no URL. The remote is not here: it is each project's own ([`project_links`]).
pub fn tracker_links() -> Result<LinkSettings, MoviolaError> {
    let config = TrackerConfigV1::load_for_links(
        state_dir().as_deref(),
        dossier_dir().as_deref(),
        config_dir().as_deref(),
    )?;
    Ok(
        config.map_or_else(LinkSettings::default, |config| LinkSettings {
            owner: Some(config.owner),
            repo: Some(config.repo),
            project_url: config.project_url,
            remote: None,
        }),
    )
}

/// The web page of the repo in `folder`, from the URL of its `origin`: the prototype's `url_remote`. `None` when
/// there is no `origin`, when git does not answer, or when the URL is not a web one. The URL as git gives it may
/// carry credentials, and it does not leave this function: `normalize_remote` drops them.
pub fn project_remote(folder: &Path) -> Option<String> {
    let url = Git::resolve().ok()?.origin_url(folder)?;
    normalize_remote(&url)
}

/// The settings of the links of the project in `folder`: those the tracker gives, with the remote of this
/// project's repo and no other.
pub fn project_links(tracker: &LinkSettings, folder: &Path) -> LinkSettings {
    LinkSettings {
        remote: project_remote(folder),
        ..tracker.clone()
    }
}

/// The words of `moviola export` in `catalog`'s language: a message of the catalog by its id, its arguments as text.
/// The core names the ids and lays out the document; the CLI and the app give it these words.
pub fn export_words(catalog: &Catalog) -> impl Fn(&str, &[(&str, &str)]) -> String + '_ {
    move |id, args| {
        let args: Vec<(&str, Arg<'_>)> = args
            .iter()
            .map(|(name, value)| (*name, Arg::Text(value)))
            .collect();
        catalog.message_args(id, &args)
    }
}

/// An error of `moviola export` in `catalog`'s words; one of reading the moviola's files as the core says it.
pub fn export_error(error: &ExportError, catalog: &Catalog) -> String {
    match error {
        ExportError::Empty(folder) => catalog.message_with(
            "moviola-export-empty",
            "folder",
            &folder.display().to_string(),
        ),
        ExportError::UnknownDirection { direction, known } => catalog.message_args(
            "moviola-export-unknown-direction",
            &[
                ("direction", Arg::Text(direction)),
                ("known", Arg::Text(&known.join(", "))),
            ],
        ),
        ExportError::Range(error) => {
            catalog.message_with("moviola-export-not-a-date", "value", &error.0)
        }
        ExportError::Moviola(error) => error.to_string(),
    }
}

/// `moviola export` of the project in `request.folder`, as the CLI and the app compose it: the tracker's part of the
/// links as `tracker_links` reads it, the remote of the project's own repo for its commits and whether each commit is
/// on this machine, both through `regia-git`, and the words of `catalog`. The document, or why there is none in the
/// catalog's words.
pub fn export_story(
    request: &ExportRequest<'_>,
    tracker: &LinkSettings,
    catalog: &Catalog,
) -> Result<String, String> {
    let settings = project_links(tracker, request.folder);
    let git = DossierGit(Git::resolve().ok());
    moviola::export(request, &settings, &git, &export_words(catalog))
        .map_err(|error| export_error(&error, catalog))
}

/// Why a snapshot is due, or not, in `catalog`'s words; the Italian ones are the prototype's sentences. `moviola due`
/// and the chronicler both say it from here (#880).
pub fn due_reason(reason: &DueReason, catalog: &Catalog) -> String {
    match reason {
        DueReason::Manual => catalog.message("moviola-due-manual"),
        DueReason::Exceptions(found) => found
            .iter()
            .map(|found| due_exception(found, catalog))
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

fn due_exception(exception: &Exception, catalog: &Catalog) -> String {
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
            due_reason(&found, &en),
            "stall: #40 in progress with no update for 16 h; #50 is at round 2 (cap 2)"
        );
        let changes = DueReason::Changes {
            since_start: true,
            issues: 1,
            reports: 0,
            commits: 1,
        };
        assert_eq!(
            due_reason(&changes, &en),
            "changes since the start (no milestone): issues 1, reports 0, commits 1"
        );
        assert_eq!(
            due_reason(
                &DueReason::EndOfPhase(vec![Json::Int(38), Json::Int(40)]),
                &en
            ),
            "end of a phase: the parent issue closed, #38, #40"
        );
    }
}
