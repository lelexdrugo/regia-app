//! A new project, for the CLI and the app alike (#846): what `project new` writes once its arguments are checked, call
//! for call as the prototype does it, so there is one way to make a project, as there is one guided setup (#928). The
//! arguments, the text, the JSON, the exit codes and the dossier's repo (`--repo`) stay with the CLI
//! (`regia-cli/src/project.rs`).
//!
//! - [`create`] writes the label, the Objective with its registry, its status, the Project's field that mirrors the
//!   project label, whose failure is a warning, and the scaffold of the folder. An error after the Objective says its
//!   number ([`ProjectError::After`]): the project exists by then.
//! - [`complete`] does again, on an Objective that is there, what comes after it: each part is written only where it is
//!   missing, so a run that stopped half way is finished and no second Objective is made.
//!
//! The app makes one project by itself, the desk, where the ideas go before they have a project of their own:
//! [`look`] reads whether the tracker has a project already, and [`ready_desk`] makes the desk or finishes it. The app
//! records no line in the sessions' log, because it is no agent's session: the one difference with the CLI.

use std::fs;
use std::path::{Component, Path, PathBuf};

use regia_core::{
    ConfigFile, DEFAULT_PAUSE, FieldError, Mirror, ObjectiveWords, ProjectLever, Registry,
    ScaffoldFile, ScaffoldValues, Status, Task, Tracker, TrackerBinding, TrackerConfigV1,
    TrackerError, TrackerLabels, V1Error, created_issue_number, default_playbook, no_products_word,
    objective_body, project_field_keys, registry_key, scaffold_agents, scaffold_claude,
    scaffold_files, scaffold_folder, scaffold_folders, scaffold_root_files,
};
use regia_exec::DossierPath;
use regia_github::GhTracker;
use regia_i18n::Catalog;
use regia_identity::{BIN_NAME, config_dir, state_dir};

use crate::clock::Now;
use crate::idea::ConfigOnDisk;
use crate::setup::DeskProject;

/// The longest description GitHub takes for a label, as the prototype cuts it: in characters.
pub const LABEL_DESCRIPTION: usize = 100;

/// What `project new` gives a project when its options say nothing, and the app the desk.
pub const DEFAULT_PRIORITY: &str = "3";
pub const DEFAULT_WIP: &str = "2";
pub const DEFAULT_AUTO: &str = "no";
pub const DEFAULT_COLOR: &str = "5319e7";

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("{}", crate::detected(.0))]
    Format(#[from] V1Error),
    #[error(transparent)]
    Tracker(#[from] TrackerError),
    #[error("the project '{0}' exists already")]
    Exists(String),
    /// The tracker is not the one the owner said yes to: nothing was written.
    #[error("the tracker changed since it was shown")]
    Changed,
    #[error("{0}")]
    Refused(String),
    /// The Objective exists: what failed came after it, and it is not made again.
    #[error("{reason}")]
    After { number: u64, reason: String },
}

/// A project's id, as the prototype takes it: lowercase letters, digits and dashes, not starting with a dash. The one
/// rule of `project new`, of the desk the setup names and of the projects an idea goes to.
#[must_use]
pub fn valid_id(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The first `count` characters of `text`, as Python cuts a string.
#[must_use]
pub fn truncated(text: &str, count: usize) -> String {
    text.chars().take(count).collect()
}

/// An open issue as a write needs it: its labels and its body, which in an Objective holds the registry.
#[derive(Debug, Clone)]
pub struct OpenIssue {
    /// The issue, without its status: an option the configuration does not bind stops no write.
    pub task: Task,
    pub body: String,
    /// It has a status in the Project, whichever it is.
    pub placed: bool,
}

/// The open issues, every page of them, in the tracker's order.
///
/// # Errors
///
/// A tracker that does not answer, or an issue that does not read.
pub fn open_issues<E: From<TrackerError> + From<V1Error>>(
    tracker: &dyn Tracker,
    binding: &TrackerBinding,
) -> Result<Vec<OpenIssue>, E> {
    let mut out = Vec::new();
    for mut issue in tracker.open_issues()? {
        let placed = issue.status_option_id.take().is_some();
        let body = issue.body.clone();
        out.push(OpenIssue {
            task: binding.resolve(issue)?,
            body,
            placed,
        });
    }
    Ok(out)
}

/// The Objective of `project` among `issues`: the last one, as in the prototype's map.
#[must_use]
pub fn objective_of<'a>(issues: &'a [OpenIssue], project: &str) -> Option<&'a OpenIssue> {
    issues
        .iter()
        .rfind(|issue| issue.task.objective && issue.task.project.as_deref() == Some(project))
}

/// The tracker a project is made on, with its configuration.
#[derive(Clone, Copy)]
pub struct On<'a> {
    pub tracker: &'a dyn Tracker,
    pub binding: &'a TrackerBinding,
    pub config: &'a TrackerConfigV1,
}

/// What a new project is made with: the values of `project new`, checked.
#[derive(Debug, Clone, Copy)]
pub struct NewProject<'a> {
    pub id: &'a str,
    pub title: &'a str,
    /// The dossier's folder, as the registry keeps it: absolute, or empty for none, and then no scaffold.
    pub folder: &'a str,
    /// `None` for the prototype's general playbook.
    pub playbook: Option<&'a str>,
    pub objective: &'a str,
    pub definition_of_done: &'a str,
    /// Empty for the catalog's «to come».
    pub mandate: &'a str,
    pub priority: u64,
    pub wip: u64,
    pub auto_defaults: &'a str,
    pub color: &'a str,
    /// The dossier's repo, `<owner>/<name>`, which the caller has made.
    pub repo: Option<&'a str>,
    pub products: Option<&'a [String]>,
}

/// A project made: its Objective, and each file of the scaffold written, as the prototype names it and as a path of the
/// dossier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Created {
    pub number: u64,
    pub scaffold: Vec<(String, DossierPath)>,
}

/// Makes the project `new`: its label, its Objective, then the rest ([`complete`]). `file` is where the mirror writes
/// the field's ids back, and `warn` hears each warning as it comes, in the catalog's words.
///
/// # Errors
///
/// The tracker's refusal of the label or of the issue; after the issue, [`ProjectError::After`].
pub fn create(
    on: On<'_>,
    file: &mut dyn ConfigFile,
    new: &NewProject<'_>,
    catalog: &Catalog,
    warn: &mut dyn FnMut(&str),
) -> Result<Created, ProjectError> {
    let label = on.binding.project_label(new.id);
    on.tracker
        .create_label(&label, new.color, &truncated(new.title, LABEL_DESCRIPTION))?;
    let playbook = new.playbook.unwrap_or_else(|| default_playbook());
    let mut registry = vec![
        (registry_key("id"), new.id.to_owned()),
        (registry_key("folder"), new.folder.to_owned()),
        (registry_key("playbook"), playbook.to_owned()),
        (ProjectLever::Priority.key(), new.priority.to_string()),
        (ProjectLever::Wip.key(), new.wip.to_string()),
        (registry_key("auto_defaults"), new.auto_defaults.to_owned()),
    ];
    if let Some(repo) = new.repo {
        registry.push((registry_key("repo"), repo.to_owned()));
    }
    if let Some(products) = new.products {
        let joined = if products.is_empty() {
            no_products_word().to_owned()
        } else {
            products.join(", ")
        };
        registry.push((registry_key("products"), joined));
    }
    let (objective, done, mandate, to_come) = (
        catalog.message("project-objective-heading"),
        catalog.message("project-definition-of-done-heading"),
        catalog.message("project-mandate-heading"),
        catalog.message("project-mandate-to-come"),
    );
    let words = ObjectiveWords {
        objective: &objective,
        definition_of_done: &done,
        mandate: &mandate,
        mandate_to_come: &to_come,
    };
    let body = objective_body(
        &registry,
        &words,
        new.objective,
        new.definition_of_done,
        new.mandate,
    );
    let names = TrackerLabels::new(on.tracker);
    let labels = [
        label,
        on.binding.objective_label_on(names.names()).to_owned(),
    ];
    let printed =
        on.tracker
            .create_issue(&format!("[{}] {}", new.id, new.title), &body, &labels)?;
    let number = created_issue_number(&printed).ok_or_else(|| {
        ProjectError::Refused(format!("gh issue create printed no issue's URL: {printed}"))
    })?;
    let scaffold = complete(on, file, new, number, true, catalog, warn)?;
    Ok(Created { number, scaffold })
}

/// What comes after the Objective `number` of the project `new`: its status, unless it has one already (`place`), its
/// value in the Project's field, and the scaffold of its folder, each file only where nothing is at its path. The files
/// written.
///
/// # Errors
///
/// [`ProjectError::After`], with the Objective's number.
pub fn complete(
    on: On<'_>,
    file: &mut dyn ConfigFile,
    new: &NewProject<'_>,
    number: u64,
    place: bool,
    catalog: &Catalog,
    warn: &mut dyn FnMut(&str),
) -> Result<Vec<(String, DossierPath)>, ProjectError> {
    let after = |reason: String| ProjectError::After { number, reason };
    if place {
        regia_core::decision::set_status(
            on.tracker,
            on.binding,
            number,
            Status::Approved,
            &std::thread::sleep,
        )
        .map_err(after)?;
    }
    mirror_new(on, file, number, new.id, catalog, warn);
    let date = Now::read()
        .map_err(after)?
        .today()
        .strftime("%Y-%m-%d")
        .to_string();
    if new.folder.is_empty() {
        return Ok(Vec::new());
    }
    let values = ScaffoldValues {
        id: new.id,
        title: new.title,
        objective: number,
        repo: &format!("{}/{}", on.config.owner, on.config.repo),
        date: &date,
    };
    write_scaffold(new.folder, &values, new.products.unwrap_or_default()).map_err(after)
}

/// The words of a mirror's error: the user's language for the mirror's own, and the tracker's refusal in its own words,
/// as the prototype prints it.
#[must_use]
pub fn field_reason(error: &FieldError, catalog: &Catalog) -> String {
    match error {
        FieldError::NotConfigured => {
            let (id, options) = project_field_keys();
            catalog.message_with(
                "project-field-not-configured",
                "keys",
                &format!("{id}, {options}"),
            )
        }
        FieldError::NoOption(project) => {
            catalog.message_with("project-field-no-option", "project", project)
        }
        FieldError::IssueMissing(number) => {
            catalog.message_with("project-field-issue-missing", "number", &number.to_string())
        }
        FieldError::ConfigInvalid(keys) => {
            catalog.message_with("project-field-config-invalid", "keys", keys)
        }
        FieldError::Tracker(TrackerError::Refused(text) | TrackerError::Unavailable(text))
        | FieldError::ConfigFile(text) => text.clone(),
        FieldError::Tracker(error @ TrackerError::BadResponse(_)) => error.to_string(),
    }
}

/// Issue `number`'s value, `project`, in the Project's field. A failure is a warning: the label is written, and it stays
/// the source.
pub fn mirror_value(
    mirror: &mut Mirror<'_>,
    binding: &TrackerBinding,
    number: u64,
    project: &str,
    catalog: &Catalog,
    warn: &mut dyn FnMut(&str),
) {
    if let Err(error) = mirror.write_issue(number, project) {
        warn(&format!(
            "{} ({}); {}",
            catalog.message("project-field-not-written"),
            field_reason(&error, catalog),
            catalog.message_with(
                "project-field-label-source",
                "label",
                &binding.project_label(project)
            )
        ));
    }
}

/// The field of a new project: its option added, the field created with it when the Project has none, then the value of
/// its Objective, `objective`. When the tracker changed the ids of the options it had, the items lost their value: a
/// warning, and a fill puts it back before the Objective's. A failure is a warning, and the project is made all the
/// same.
fn mirror_new(
    on: On<'_>,
    file: &mut dyn ConfigFile,
    objective: u64,
    project: &str,
    catalog: &Catalog,
    warn: &mut dyn FnMut(&str),
) {
    let mut mirror = Mirror::new(
        on.tracker,
        on.binding,
        file,
        on.config.project_field.clone(),
    );
    let options = mirror.add_option(project).and_then(|changed| {
        if changed {
            warn(&catalog.message("project-field-ids-changed"));
            // The writes that fail are left to `project mirror`, as the prototype leaves them.
            mirror.fill(false, DEFAULT_PAUSE, &mut std::thread::sleep)?;
        }
        Ok(())
    });
    match options {
        Ok(()) => mirror_value(&mut mirror, on.binding, objective, project, catalog, warn),
        Err(error) => warn(&format!(
            "{} ({}); {}",
            catalog.message_with("project-field-not-updated", "project", project),
            field_reason(&error, catalog),
            catalog.message("project-field-label-stays")
        )),
    }
}

/// `folder` as Python's `pathlib` holds it: its separators the platform's, and no `.` part.
#[must_use]
pub fn pathlib(folder: &str) -> PathBuf {
    Path::new(folder)
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .collect()
}

/// The scaffold written in `folder`, as the prototype writes it: each model only where nothing is at its path, its
/// folder made first; then the prototype's empty folders and the moviola's; then the dossier's `AGENTS.md` and
/// `CLAUDE.md` in its root, made or given what they lack, never overwritten (#539 of the dossier); then the moviola's
/// rule. Each file written, as the prototype names it and as a path of the dossier.
fn write_scaffold(
    folder: &str,
    values: &ScaffoldValues<'_>,
    products: &[String],
) -> Result<Vec<(String, DossierPath)>, String> {
    let root = pathlib(folder);
    let base = root.join(scaffold_folder());
    let files = scaffold_files(values);
    let listed = |path: &Path, relative: &str| -> Result<(String, DossierPath), String> {
        Ok((
            path.display().to_string(),
            DossierPath::parse(relative).map_err(|error| error.to_string())?,
        ))
    };
    let write = |file: &ScaffoldFile| -> Result<Option<(String, DossierPath)>, String> {
        let path = file
            .segments
            .iter()
            .fold(base.clone(), |path, segment| path.join(segment));
        if path.exists() {
            return Ok(None);
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        fs::write(&path, &file.text).map_err(|error| format!("{}: {error}", path.display()))?;
        listed(
            &path,
            &format!("{}/{}", scaffold_folder(), file.segments.join("/")),
        )
        .map(Some)
    };
    let mut written = Vec::new();
    for file in files.iter().filter(|file| !file.added) {
        written.extend(write(file)?);
    }
    for name in scaffold_folders() {
        let path = base.join(&name);
        fs::create_dir_all(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    let [agents, claude] = scaffold_root_files();
    for name in [agents, claude] {
        let path = root.join(name);
        let existing = if path.exists() {
            Some(fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?)
        } else {
            None
        };
        let made = if name == agents {
            scaffold_agents(existing.as_deref(), values, products)
        } else {
            scaffold_claude(existing.as_deref())
        };
        if let Some(bytes) = made {
            fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
            written.push(listed(&path, name)?);
        }
    }
    for file in files.iter().filter(|file| file.added) {
        written.extend(write(file)?);
    }
    Ok(written)
}

/// A project whose Objective this process has just made or found, for whoever writes in it next: the tracker's list may
/// not show it yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    pub number: u64,
    /// The folder its registry names.
    pub folder: Option<String>,
}

/// What the desk needs, which the owner sees before saying yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeskPlan {
    /// The tracker has no project: the desk is made, with this folder.
    Create { folder: String },
    /// The desk's Objective is there and its folder is not: a run that stopped half way, finished in the folder its
    /// registry names.
    Complete { number: u64, folder: String },
}

impl DeskPlan {
    #[must_use]
    pub fn folder(&self) -> &str {
        match self {
            DeskPlan::Create { folder } | DeskPlan::Complete { folder, .. } => folder,
        }
    }

    /// The desk's Objective, when it is on the tracker already.
    #[must_use]
    pub fn number(&self) -> Option<u64> {
        match self {
            DeskPlan::Create { .. } => None,
            DeskPlan::Complete { number, .. } => Some(*number),
        }
    }
}

/// The desk as the tracker and this machine have it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// The tracker has a project already: an idea goes there, and nothing is made.
    Exists,
    Desk(DeskPlan),
}

/// Whether the folder a registry names holds a project here: the scaffold's own folder is in it.
fn scaffolded(folder: &str) -> bool {
    pathlib(folder).join(scaffold_folder()).is_dir()
}

/// [`look`] on `issues`, the tracker's open ones: `made` is the desk this process made a moment ago, `folder` the one a
/// new desk would have.
fn standing(
    issues: &[OpenIssue],
    desk: &DeskProject,
    made: Option<&Made>,
    folder: &str,
) -> Standing {
    let desk = desk.as_str();
    let other = issues.iter().any(|issue| {
        issue.task.objective
            && issue
                .task
                .project
                .as_deref()
                .is_some_and(|project| project != desk)
    });
    // The list first; what this process made when the list does not show it yet.
    let found = objective_of(issues, desk)
        .map(|issue| Made {
            number: issue.task.number,
            folder: Registry::parse(&issue.body).folder().map(str::to_owned),
        })
        .or_else(|| made.cloned());
    match found {
        None if other => Standing::Exists,
        None => Standing::Desk(DeskPlan::Create {
            folder: folder.to_owned(),
        }),
        Some(Made { number, folder }) => match folder {
            Some(folder) if Path::new(&folder).is_absolute() => {
                // A run of this process that did not finish goes on, whatever its folder holds.
                let unfinished = made.is_some_and(|made| made.number == number);
                if unfinished || (!other && !scaffolded(&folder)) {
                    Standing::Desk(DeskPlan::Complete { number, folder })
                } else {
                    Standing::Exists
                }
            }
            _ => Standing::Exists,
        },
    }
}

/// This machine's tracker, as the CLI loads it.
struct Loaded {
    config: TrackerConfigV1,
    binding: TrackerBinding,
    tracker: GhTracker,
}

impl Loaded {
    fn read() -> Result<Loaded, V1Error> {
        let config = TrackerConfigV1::load(
            state_dir().as_deref(),
            crate::dossier_dir().as_deref(),
            config_dir().as_deref(),
        )?;
        Ok(Loaded {
            binding: TrackerBinding::new(&config)?,
            tracker: GhTracker::new(&config),
            config,
        })
    }

    fn on(&self) -> On<'_> {
        On {
            tracker: &self.tracker,
            binding: &self.binding,
            config: &self.config,
        }
    }
}

/// Whether this machine's tracker has a project, and what the desk needs when it has none: read only. `made` is the desk
/// this process made and did not finish, and `folder` the one a new desk would have. The tracker's repo comes with it,
/// `<owner>/<name>`.
///
/// # Errors
///
/// A configuration that does not load, or a tracker that does not answer.
pub fn look(
    desk: &DeskProject,
    made: Option<&Made>,
    folder: &str,
) -> Result<(Standing, String), ProjectError> {
    let loaded = Loaded::read()?;
    let issues = open_issues::<ProjectError>(&loaded.tracker, &loaded.binding)?;
    Ok((
        standing(&issues, desk, made, folder),
        format!("{}/{}", loaded.config.owner, loaded.config.repo),
    ))
}

/// The desk on this machine's tracker, as `plan` showed it to the owner: made as `project new` makes a project, reads
/// included, or finished from its Objective on. The list is read again first, as `project new` reads it: when it no
/// longer says what the owner saw, nothing is written. A new desk's folder is made before anything on the tracker, the
/// one step `project new` does not take: a folder that cannot be made stops here, and the owner can choose another, which
/// an Objective whose registry names it would not allow.
///
/// # Errors
///
/// [`ProjectError::Changed`]; the tracker's refusals; [`ProjectError::After`] once the Objective is there.
pub fn ready_desk(
    desk: &DeskProject,
    plan: &DeskPlan,
    catalog: &Catalog,
    warn: &mut dyn FnMut(&str),
) -> Result<Made, ProjectError> {
    let loaded = Loaded::read()?;
    let on = loaded.on();
    let mut file = ConfigOnDisk::of_this_machine();
    let issues = open_issues::<ProjectError>(on.tracker, on.binding)?;
    let listed = objective_of(&issues, desk.as_str());
    let (title, objective, done) = (
        catalog.message("first-desk-title"),
        catalog.message("first-desk-objective"),
        catalog.message("first-desk-done"),
    );
    let lever = |lever: ProjectLever, value: &str| {
        lever
            .parse(value)
            .map_err(|error| ProjectError::Refused(error.to_string()))
    };
    let new = NewProject {
        id: desk.as_str(),
        title: &title,
        folder: plan.folder(),
        playbook: None,
        objective: &objective,
        definition_of_done: &done,
        mandate: "",
        priority: lever(ProjectLever::Priority, DEFAULT_PRIORITY)?,
        wip: lever(ProjectLever::Wip, DEFAULT_WIP)?,
        auto_defaults: DEFAULT_AUTO,
        color: DEFAULT_COLOR,
        repo: None,
        products: None,
    };
    let number = match (plan, listed) {
        (DeskPlan::Create { folder }, None) => {
            fs::create_dir_all(folder)
                .map_err(|error| ProjectError::Refused(format!("{folder}: {error}")))?;
            create(on, &mut file, &new, catalog, warn)?.number
        }
        (DeskPlan::Create { .. }, Some(_)) => return Err(ProjectError::Changed),
        // Listed or not yet: the Objective was made a moment ago, or the look read it.
        (DeskPlan::Complete { number, .. }, listed) => {
            if listed.is_some_and(|issue| issue.task.number != *number) {
                return Err(ProjectError::Changed);
            }
            let place = listed.is_none_or(|issue| !issue.placed);
            complete(on, &mut file, &new, *number, place, catalog, warn)?;
            *number
        }
    };
    Ok(Made {
        number,
        folder: Some(new.folder.to_owned()),
    })
}

/// The folder of a project made a moment ago becomes a workspace of the host app, where a session on it can then open.
///
/// # Errors
///
/// The host missing, not reachable or refusing: the session opens another way.
pub fn add_to_host(folder: &Path) -> Result<(), String> {
    regia_agents::add_to_host(folder, regia_agents::Env::of_this_process())
}

/// The folder the app proposes for the project `id` under `home`: one of its own in the app's folder there, with a
/// number after its name when that one already holds something. In the home itself when a file has the app's name there.
#[must_use]
pub fn proposed_folder(home: &Path, id: &str) -> PathBuf {
    let own = home.join(BIN_NAME);
    free_folder(if own.is_file() { home } else { &own }, id)
}

/// The folder of the project `id` where the owner chose `chosen`: that one when it is empty or not there yet; else a new
/// one inside it, so the project never mixes with files that were there before.
#[must_use]
pub fn chosen_folder(chosen: &Path, id: &str) -> PathBuf {
    if vacant(chosen) {
        chosen.to_path_buf()
    } else {
        free_folder(chosen, id)
    }
}

/// `<parent>/<id>`, or the first of `<id>-2`, `<id>-3` that holds nothing.
fn free_folder(parent: &Path, id: &str) -> PathBuf {
    (1_u32..)
        .map(|n| {
            if n == 1 {
                parent.join(id)
            } else {
                parent.join(format!("{id}-{n}"))
            }
        })
        .find(|folder| vacant(folder))
        .unwrap_or_else(|| parent.join(id))
}

/// Nothing is at `folder`, or a folder that holds nothing.
fn vacant(folder: &Path) -> bool {
    match fs::read_dir(folder) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => !folder.exists(),
    }
}

/// `folder` as the registry can keep it: absolute, one line of text, without the mark that ends the registry's block.
#[must_use]
pub fn registry_folder(folder: &Path) -> Option<String> {
    let text = folder.to_str()?;
    let fits = folder.is_absolute() && !text.chars().any(char::is_control) && !text.contains("-->");
    fits.then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use regia_core::IssueState;

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("project-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn values() -> ScaffoldValues<'static> {
        ScaffoldValues {
            id: "gamma",
            title: "A title",
            objective: 9,
            repo: "example/tracker",
            date: "2026-01-10",
        }
    }

    #[test]
    fn an_id_is_lowercase_letters_digits_and_dashes() {
        for id in ["a", "a-b", "0", "9x-"] {
            assert!(valid_id(id), "{id}");
        }
        for id in ["", "-a", "A", "a b", "a_b", "è"] {
            assert!(!valid_id(id), "{id}");
        }
    }

    /// #846, Acceptance 5: an id the setup takes is one `project new` takes and one an idea can go to, whose rule is the
    /// label of the agents' launches; and what any of them refuses, the setup refuses. `Desk_1` is the setup's old rule.
    #[test]
    fn an_id_the_setup_takes_is_one_a_project_can_have() {
        let long = |count: usize| "d".repeat(count);
        let ids = [
            "desk",
            "scrivania",
            "desk-1",
            "0",
            "9x-",
            "Desk_1",
            "Desk",
            "desk_1",
            "desk.1",
            "-desk",
            "",
            "a b",
            "è",
            &long(DeskProject::MAX),
            &long(DeskProject::MAX + 1),
            &long(64),
            &long(65),
        ];
        let mut taken = 0;
        for id in ids {
            let setup = DeskProject::parse(id).is_ok();
            let (new, idea) = (valid_id(id), regia_agents::Label::parse(id).is_ok());
            assert!(
                !setup || (new && idea),
                "{id}: the setup takes it, project new {new}, an idea {idea}"
            );
            assert!(
                setup || !(new && idea) || id.len() > DeskProject::MAX,
                "{id}: refused by the setup alone"
            );
            taken += usize::from(setup);
        }
        assert_eq!(taken, 6);
        // GitHub takes fifty characters for a label's name, and the project's label is its prefix and the id.
        assert_eq!(
            regia_core::project_label_prefix().len() + DeskProject::MAX,
            50
        );
    }

    #[test]
    fn a_description_is_cut_in_characters() {
        assert_eq!(truncated("àèìòù", 3), "àèì");
        assert_eq!(truncated("ab", 100), "ab");
    }

    /// A second run writes nothing: each file is there, and a file that was there before is left as it is and not
    /// listed. The folders are made, the moviola's too, and an empty moviola reads as none.
    #[test]
    fn the_scaffold_writes_only_what_is_not_there() {
        let root = scratch("twice");
        let folder = root.display().to_string();
        let existing = root
            .join(scaffold_folder())
            .join(&scaffold_files(&values())[2].segments[0]);
        fs::create_dir_all(existing.parent().unwrap()).unwrap();
        fs::write(&existing, "mine\n").unwrap();
        let first = write_scaffold(&folder, &values(), &[]).unwrap();
        assert_eq!(
            first.len(),
            6,
            "three models, the root's two files and the moviola's rule"
        );
        assert_eq!(fs::read_to_string(&existing).unwrap(), "mine\n");
        assert_eq!(
            first.last().unwrap().1.as_str(),
            format!("{}/moviola/.gitignore", scaffold_folder())
        );
        for name in scaffold_folders() {
            assert!(root.join(scaffold_folder()).join(name).is_dir());
        }
        assert!(
            write_scaffold(&folder, &values(), &[]).unwrap().is_empty(),
            "nothing the second time"
        );
        let project = regia_core::moviola::Project {
            id: "gamma".to_owned(),
            folder: root.clone(),
            title: None,
        };
        let summary = regia_core::moviola::portfolio(&[project]).unwrap();
        assert_eq!(
            (
                summary[0].milestones,
                summary[0].directions,
                summary[0].last.is_none()
            ),
            (0, 0, true)
        );
        fs::remove_dir_all(&root).unwrap();
    }

    /// The folder as pathlib holds it: no `.` part, and the platform's separators.
    #[test]
    fn a_folder_is_named_as_pathlib_names_it() {
        assert_eq!(pathlib("./proj"), PathBuf::from("proj"));
        assert_eq!(pathlib("proj/./x/"), Path::new("proj").join("x"));
        assert_eq!(pathlib("."), PathBuf::new());
    }

    /// An open issue of the project `id`, an Objective whose registry names `folder`.
    fn objective(number: u64, id: &str, folder: Option<&str>) -> OpenIssue {
        let registry = folder.map_or_else(String::new, |folder| {
            format!("{}: {folder}\n", registry_key("folder"))
        });
        OpenIssue {
            task: Task {
                number,
                title: format!("[{id}] synthetic"),
                state: IssueState::Open,
                state_reason: None,
                status: None,
                project: Some(id.to_owned()),
                project_field: None,
                maturity: None,
                objective: true,
                labels: Vec::new(),
                parent: None,
                sub_issues: Vec::new(),
                blocked_by: Vec::new(),
                blocked_by_total: 0,
                url: format!("https://tracker.invalid/issues/{number}"),
                updated_at: "2026-01-02T03:04:05Z".to_owned(),
                created_at: None,
                closed_at: None,
                due: None,
            },
            body: format!(
                "<!-- {}\n{}: {id}\n{registry}-->\n",
                regia_core::registry_marker(),
                registry_key("id")
            ),
            placed: true,
        }
    }

    /// #846, points 6 and 7: no project, and the desk is to make; any other project, or a desk whose folder is here, and
    /// nothing is made; a desk whose folder is not here yet is finished in the folder its registry names, not in the one
    /// proposed; and what this process made and did not finish goes on, listed or not.
    #[test]
    fn a_project_there_stops_the_first_one_and_a_half_made_desk_is_finished() {
        let desk = DeskProject::parse("desk").unwrap();
        let root = scratch("standing");
        let (here, away) = (root.join("here"), root.join("away"));
        fs::create_dir_all(here.join(scaffold_folder())).unwrap();
        let (here, away) = (here.display().to_string(), away.display().to_string());
        let new =
            |issues: &[OpenIssue], made: Option<&Made>| standing(issues, &desk, made, "proposed");
        let complete = |folder: &str| {
            Standing::Desk(DeskPlan::Complete {
                number: 7,
                folder: folder.to_owned(),
            })
        };
        assert_eq!(
            new(&[], None),
            Standing::Desk(DeskPlan::Create {
                folder: "proposed".to_owned()
            })
        );
        assert_eq!(new(&[objective(3, "alpha", None)], None), Standing::Exists);
        assert_eq!(
            new(&[objective(7, "desk", Some(&here))], None),
            Standing::Exists
        );
        assert_eq!(
            new(&[objective(7, "desk", Some(&away))], None),
            complete(&away)
        );
        assert_eq!(new(&[objective(7, "desk", None)], None), Standing::Exists);
        assert_eq!(
            new(&[objective(7, "desk", Some("elsewhere/desk"))], None),
            Standing::Exists
        );
        let both = [
            objective(3, "alpha", None),
            objective(7, "desk", Some(&away)),
        ];
        assert_eq!(new(&both, None), Standing::Exists);
        // Made a moment ago by this process: the list may not show it, and its folder may be written already.
        let made = Made {
            number: 7,
            folder: Some(here.clone()),
        };
        assert_eq!(new(&[], Some(&made)), complete(&here));
        assert_eq!(
            new(&[objective(7, "desk", Some(&here))], Some(&made)),
            complete(&here)
        );
        fs::remove_dir_all(&root).unwrap();
    }

    /// The folder proposed is one that holds nothing, and so is the one made in a folder chosen that holds something.
    #[test]
    fn a_new_project_never_takes_a_folder_that_holds_something() {
        let root = scratch("folders");
        let own = root.join(BIN_NAME);
        assert_eq!(proposed_folder(&root, "desk"), own.join("desk"));
        fs::create_dir_all(own.join("desk")).unwrap();
        assert_eq!(
            proposed_folder(&root, "desk"),
            own.join("desk"),
            "an empty one is free"
        );
        fs::write(own.join("desk").join("notes.md"), "mine\n").unwrap();
        assert_eq!(proposed_folder(&root, "desk"), own.join("desk-2"));
        let empty = root.join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert_eq!(chosen_folder(&empty, "desk"), empty);
        assert_eq!(
            chosen_folder(&own.join("desk"), "desk"),
            own.join("desk").join("desk")
        );
        let taken = root.join("taken");
        fs::create_dir_all(&taken).unwrap();
        fs::write(taken.join(BIN_NAME), "a file with the app's name").unwrap();
        assert_eq!(proposed_folder(&taken, "desk"), taken.join("desk"));
        assert!(registry_folder(&empty).is_some());
        assert!(registry_folder(Path::new("relative/desk")).is_none());
        assert!(registry_folder(&root.join("a\nb")).is_none());
        assert!(registry_folder(&root.join("a --> b")).is_none());
        fs::remove_dir_all(&root).unwrap();
    }
}
