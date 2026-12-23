//! A session on a task, as the app opens it (#478): the task read now, the folder the registry of its project's
//! Objective names, and the prompt, composed by the core in the app's language. The webview sends a task's number;
//! the folder, the prompt and the service never come from it (threat model §3.1, §3.4).

use regia_core::{Registry, Status, Task, TrackerBinding, TrackerConfigV1, TrackerError, V1Error};
use regia_github::GhTracker;
use regia_i18n::Catalog;
use regia_identity::{config_dir, state_dir};

/// What a session is for, which says its prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Work on the task, as a worker of the skill does.
    Work,
    /// The deepening session on an idea just left, with the owner, one question at a time (`approfondimento.md` §4).
    Deepen,
}

/// The task a session would open on, read now.
#[derive(Debug, Clone)]
pub struct Target {
    pub task: Task,
    /// The folder of its project, as the registry writes it; `None` when the registry names none.
    pub folder: Option<String>,
    /// The issue's address, from the configuration.
    pub url: Option<String>,
}

impl Target {
    /// A worker is at work on it: the tracker says In progress. A second session would be a second attempt.
    pub fn in_progress(&self) -> bool {
        self.task.status == Some(Status::InProgress)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum TargetError {
    #[error("{}", crate::detected(.0))]
    Format(#[from] V1Error),
    #[error(transparent)]
    Tracker(#[from] TrackerError),
    #[error("#{0} is not an open task of the tracker")]
    NotFound(u64),
    #[error("#{0} has no project: its label is missing")]
    NoProject(u64),
}

/// Task `number` and its project's folder, from one read of the open issues: the task, then the first open Objective
/// with its project's label, as `project_folder` finds it.
///
/// # Errors
///
/// A configuration that does not load, a tracker that does not answer, a number that is no open task (an Objective is
/// none), a task without a project.
pub fn session_target(number: u64) -> Result<Target, TargetError> {
    let config = TrackerConfigV1::load(
        state_dir().as_deref(),
        crate::dossier_dir().as_deref(),
        config_dir().as_deref(),
    )?;
    let binding = TrackerBinding::new(&config)?;
    let tracker = GhTracker::new(&config);
    let mut task = None;
    let mut objectives = Vec::new();
    for mut issue in regia_core::Tracker::open_issues(&tracker)? {
        let body = std::mem::take(&mut issue.body);
        let resolved = binding.resolve(issue)?;
        if resolved.objective {
            objectives.push((resolved, body));
        } else if resolved.number == number {
            task = Some(resolved);
        }
    }
    let task = task.ok_or(TargetError::NotFound(number))?;
    let project = task.project.clone().ok_or(TargetError::NoProject(number))?;
    let folder = objectives
        .iter()
        .find(|(objective, _)| objective.project.as_deref() == Some(project.as_str()))
        .and_then(|(_, body)| Registry::parse(body).folder().map(str::to_owned));
    Ok(Target {
        url: regia_core::Tracker::issue_url(&tracker, number),
        folder,
        task,
    })
}

/// The prompt of a session on task `number`, in `catalog`'s language: the skill's own words for the work, or for the
/// deepening session. It names the task by its number alone; the skill reads the rest from the tracker.
pub fn session_prompt(purpose: Purpose, number: u64, catalog: &Catalog) -> String {
    let id = match purpose {
        Purpose::Work => "session-prompt",
        Purpose::Deepen => "session-prompt-deepen",
    };
    catalog.message_with(id, "n", &number.to_string())
}
