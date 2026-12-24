//! «Leave an idea» (#478; R13 of the dossier's inventory, F032 in the app): the app's `task new`, an issue in the
//! project's Inbox with the owner's words as they are, which the orchestrator formulates later. The calls are the CLI's,
//! in its order (`task new` of regia-cli): the open issues, for the project's Objective; the count of its sub-issues,
//! under GitHub's cap; the issue, with the project's label and the draft's; its status; the Project's field that mirrors
//! the project label, whose failure is only a warning; the link under the Objective. The conformance test `idea_cross`
//! runs both on a fake `gh` and compares the calls and the writes.
//!
//! Two differences with the CLI, declared: the app records no line in the sessions' log, because it is no agent's
//! session; and the title is the first line of the owner's words, cut, because the app asks for one text.
//!
//! A project the app has just made may not be in the tracker's list yet: [`leave_idea_in`] is told its Objective and its
//! folder ([`Made`]), makes the same calls, and uses what it was told only where the list does not show the project
//! (#846).

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use regia_core::{
    ConfigFile, FieldError, Maturity, Mirror, ParentFull, ParentRoom, Registry, Status, Tracker,
    TrackerBinding, TrackerConfigV1, TrackerError, TrackerLabels, V1Error,
    archive_children_command, config_file, created_issue_number,
};
use regia_exec::{Pin, Program};
use regia_github::GhTracker;
use regia_identity::{BIN_NAME, config_dir, state_dir};

use crate::project::{Made, objective_of, open_issues};

/// The most the owner's words may weigh, in bytes: well under GitHub's cap on a body.
pub const MAX_IDEA_BYTES: usize = 16 * 1024;

/// The most a title takes from the first line, in characters.
pub const TITLE_CHARS: usize = 80;

#[derive(Debug, thiserror::Error)]
pub enum IdeaError {
    #[error("{}", crate::detected(.0))]
    Format(#[from] V1Error),
    #[error(transparent)]
    Tracker(#[from] TrackerError),
    /// Nothing to say: no words, or none a title can start with.
    #[error("an idea needs some words")]
    Empty,
    #[error("the idea is longer than {MAX_IDEA_BYTES} bytes")]
    TooLong,
    #[error("unknown project '{0}': create it with `project new`")]
    UnknownProject(String),
    /// The Objective is at GitHub's cap of sub-issues: the words of the CLI's refusal (`regia_core::sub_issues`).
    #[error(transparent)]
    ParentFull(#[from] ParentFull),
    /// The issue exists: what failed came after it, and it is not created again. The folder of its project, as for
    /// [`Left::folder`], so a session can still open on it.
    #[error("#{number} was created, then: {reason}")]
    After {
        number: u64,
        reason: String,
        folder: Option<String>,
    },
    #[error("{0}")]
    Refused(String),
}

/// The idea as the tracker has it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Left {
    pub number: u64,
    pub title: String,
    /// The project's Objective, under which the issue is.
    pub parent: u64,
    /// The issue's address, built from the configuration.
    pub url: Option<String>,
    /// The Project's field was not written: the label is, and stays the source.
    pub field_warning: Option<String>,
    /// The project's folder, as the registry of its Objective writes it: where a session on the idea opens, without
    /// reading the tracker again right after the issue was created.
    pub folder: Option<String>,
}

/// The title of an idea: its first line with words, without the marks of a Markdown list, heading or quote in front
/// (a title is an argument, and one cannot start with a dash), at most [`TITLE_CHARS`] characters, a cut one ending
/// with `…`. `None` when no line has words.
pub fn title_of(text: &str) -> Option<String> {
    let line = text
        .lines()
        .map(|line| {
            line.trim_start_matches(|c: char| {
                c.is_whitespace() || matches!(c, '-' | '#' | '*' | '>' | '+')
            })
            .trim_end()
        })
        .find(|line| !line.is_empty())?;
    let line: String = line.chars().filter(|c| !c.is_control()).collect();
    if line.chars().count() <= TITLE_CHARS {
        return Some(line);
    }
    let mut cut: String = line.chars().take(TITLE_CHARS - 1).collect();
    cut = cut.trim_end().to_owned();
    cut.push('…');
    Some(cut)
}

/// The owner's words checked before any call: some words, and not too many.
///
/// # Errors
///
/// No words a title can start with, or more than [`MAX_IDEA_BYTES`].
pub fn checked(text: &str) -> Result<String, IdeaError> {
    if text.len() > MAX_IDEA_BYTES {
        return Err(IdeaError::TooLong);
    }
    title_of(text).ok_or(IdeaError::Empty)
}

/// The configuration's file the mirror writes the field's ids back into, by the loader's rule, as the CLI's.
pub(crate) struct ConfigOnDisk {
    path: Option<PathBuf>,
}

impl ConfigOnDisk {
    pub(crate) fn of_this_machine() -> ConfigOnDisk {
        ConfigOnDisk {
            path: config_file(state_dir().as_deref(), crate::dossier_dir().as_deref()),
        }
    }

    fn path(&self) -> Result<&PathBuf, String> {
        self.path.as_ref().ok_or_else(|| {
            "no configuration file: neither the state folder nor the dossier is known".to_owned()
        })
    }
}

impl ConfigFile for ConfigOnDisk {
    fn read(&self) -> Result<String, String> {
        let path = self.path()?;
        fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn write(&mut self, text: &str) -> Result<(), String> {
        let path = self.path()?;
        replace(path, text).map_err(|error| format!("{}: {error}", path.display()))
    }
}

/// `text` at `path` through a new file beside it, flushed and moved into place: a reader finds the old file or the
/// new one. A file that could not be moved is removed. The principal's change writes `agents.toml` with it too.
pub(crate) fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let folder = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stamp = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
    let temporary = folder.join(format!(".{name}.{}.{stamp}.tmp", std::process::id()));
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        });
    let moved = written.and_then(|()| fs::rename(&temporary, path));
    if moved.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    moved
}

fn not_found(number: u64) -> TrackerError {
    TrackerError::Refused(format!("issue #{number} not found"))
}

/// The command that frees room under a full `parent`, if it runs on this machine, as the CLI decides it: the
/// prototype's entry point in the dossier (`tools/regia.py`, which the facade looks for) and an interpreter for it.
/// This crate does not depend on the facade, so the two conditions are repeated here.
fn archive_children(parent: u64) -> Option<String> {
    let dossier = crate::dossier_dir()?;
    let runs =
        dossier.join("tools").join("regia.py").is_file() && Pin::resolve(Program::Python).is_ok();
    runs.then(|| archive_children_command(BIN_NAME, parent))
}

/// The idea on `tracker`, call for call as the CLI's `task new --project <project> --title <title> --body <text>`.
/// `file` is where the mirror writes the field's ids back; `made` is the project when this process has just made it, used
/// where the list does not show it yet.
///
/// # Errors
///
/// Before the issue: words that do not make a title, a project without an open Objective, a full Objective, a
/// tracker that refuses. After it: [`IdeaError::After`], with the issue's number.
pub fn leave_on(
    tracker: &dyn Tracker,
    binding: &TrackerBinding,
    config: &TrackerConfigV1,
    file: &mut dyn ConfigFile,
    project: &str,
    made: Option<&Made>,
    text: &str,
) -> Result<Left, IdeaError> {
    let title = checked(text)?;
    let issues = open_issues::<IdeaError>(tracker, binding)?;
    let Made {
        number: parent,
        folder,
    } = objective_of(&issues, project)
        .map(|issue| Made {
            number: issue.task.number,
            folder: Registry::parse(&issue.body).folder().map(str::to_owned),
        })
        .or_else(|| made.cloned())
        .ok_or_else(|| IdeaError::UnknownProject(project.to_owned()))?;
    let count = tracker
        .sub_issue_count(parent)?
        .ok_or_else(|| not_found(parent))?;
    if ParentRoom::of(count) == ParentRoom::Full {
        return Err(ParentFull {
            parent,
            count,
            archive: archive_children(parent),
        }
        .into());
    }
    let names = TrackerLabels::new(tracker);
    let labels = [
        binding.project_label(project),
        binding
            .maturity_label_on(Maturity::Draft, names.names())
            .to_owned(),
    ];
    let printed = tracker.create_issue(&title, text, &labels)?;
    let number = created_issue_number(&printed).ok_or_else(|| {
        IdeaError::Refused(format!("gh issue create printed no issue's URL: {printed}"))
    })?;
    let after = |reason: String| IdeaError::After {
        number,
        reason,
        folder: folder.clone(),
    };
    regia_core::decision::set_status(tracker, binding, number, Status::Inbox, &std::thread::sleep)
        .map_err(after)?;
    let mut mirror = Mirror::new(tracker, binding, file, config.project_field.clone());
    let field_warning = mirror
        .write_issue(number, project)
        .err()
        .map(|error: FieldError| error.to_string());
    let parent_issue = tracker
        .issue_node(parent)
        .map_err(|error| after(error.to_string()))?
        .ok_or_else(|| after(not_found(parent).to_string()))?;
    let child = tracker
        .issue_node(number)
        .map_err(|error| after(error.to_string()))?
        .ok_or_else(|| after(not_found(number).to_string()))?;
    tracker
        .add_sub_issue(&parent_issue.id, &child.id, false)
        .map_err(|error| after(error.to_string()))?;
    Ok(Left {
        number,
        title,
        parent,
        url: tracker.issue_url(number),
        field_warning,
        folder,
    })
}

/// The idea on the machine's tracker: the configuration as the CLI loads it, and `gh`.
///
/// # Errors
///
/// As [`leave_on`], and a configuration that does not load.
pub fn leave_idea(project: &str, text: &str) -> Result<Left, IdeaError> {
    leave_idea_in(project, None, text)
}

/// [`leave_idea`] in a project this process may have just made, `made`.
///
/// # Errors
///
/// As [`leave_idea`].
pub fn leave_idea_in(project: &str, made: Option<&Made>, text: &str) -> Result<Left, IdeaError> {
    checked(text)?;
    let config = TrackerConfigV1::load(
        state_dir().as_deref(),
        crate::dossier_dir().as_deref(),
        config_dir().as_deref(),
    )?;
    let binding = TrackerBinding::new(&config)?;
    let tracker = GhTracker::new(&config);
    let mut file = ConfigOnDisk::of_this_machine();
    leave_on(&tracker, &binding, &config, &mut file, project, made, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_is_the_first_line_with_words_without_its_marks() {
        assert_eq!(
            title_of("a calendar for the meetings\nmore").as_deref(),
            Some("a calendar for the meetings")
        );
        assert_eq!(
            title_of("\n\n  - a list item first  \n").as_deref(),
            Some("a list item first")
        );
        assert_eq!(title_of("## a heading\nbody").as_deref(), Some("a heading"));
        assert_eq!(title_of("--no-option").as_deref(), Some("no-option"));
        assert_eq!(title_of(" \n - \n# \n"), None);
        let long = "word ".repeat(40);
        let title = title_of(&long).unwrap();
        assert!(title.ends_with('…'), "{title}");
        assert!(title.chars().count() <= TITLE_CHARS, "{title}");
    }

    #[test]
    fn the_words_are_checked_before_any_call() {
        assert!(matches!(checked("  \n"), Err(IdeaError::Empty)));
        assert!(matches!(
            checked(&"x".repeat(MAX_IDEA_BYTES + 1)),
            Err(IdeaError::TooLong)
        ));
        assert_eq!(checked("an idea").unwrap(), "an idea");
    }
}
