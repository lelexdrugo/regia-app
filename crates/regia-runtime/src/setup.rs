//! The engine of `init` and of the app's guided setup (#928): the plan of the tracker and of this machine computed
//! against this machine's `gh` and home, the writes of `apply`, the local configuration `derive` writes with the anchor
//! of the app, the agents' skill this binary carries, and the atomic write they share. The CLI and the app call the
//! same functions; the arguments, the text, the JSON and the exit codes stay with the CLI (`regia-cli/src/init.rs`).
//!
//! The words of the writes are the catalog's, and the caller gives the catalog: the base labels `apply` creates in the
//! user's language, and the placeholders a dry run answers its writes with.
//!
//! `derive` anchors the app to the tracker it derives, in the app's configuration folder (threat model T08, V17), when
//! it writes this machine's configuration, with no destination given and not in a dry run.
//!
//! The guided setup's state and actions are in [`guide`]: the six steps the app shows, read only, and the writes it
//! makes, each one a value of a closed list.
//!
//! The words of the plan (an item's detail, why the skill cannot be rendered, why a write failed) are in [`words`],
//! for the CLI and the app alike (#483).

mod consent;
mod guide;
mod replay;
mod words;

pub use guide::{
    ActError, Acted, Action, DeskProject, Missing, Place, SetupState, Step, StepId, act, act_with,
    installed_desk, read_state, read_state_with,
};
pub use words::{app_detail, item_detail, item_name, render_error, write_failure};
// The answer to the usage probes, which an action takes, and the service a state names: a caller needs no other crate to
// name them.
pub use regia_agents::{ProbeConsent, ServiceId};

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use regia_core::init::{
    Applied, InitError, InitReads, LabelWords, LocalConfig, Placeholders, Plan, PlanOptions, Skill,
    SkillValues, default_project_title, default_repo, new_project_statuses,
};
use regia_core::{BaseLabel, base_labels};
use regia_core::{anchor_file, local_config_file};
use regia_github::GhInit;
use regia_i18n::{Catalog, Language};
use regia_identity::{config_dir, config_dir_var, prototype_env_var, state_dir};
use serde_json::Value;

use crate::dossier_dir;

include!(concat!(env!("OUT_DIR"), "/skills.rs"));

/// The folders of a machine that the setup reads and writes: the home that holds the agents' copies of the skill, the
/// state folder of the local configuration, the configuration folder of the anchor and of the agents' settings, and the
/// folder of the regia system while the prototype exists. [`Machine::detect`] finds this machine's as every command
/// finds them; a test gives its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Machine {
    pub home: Option<PathBuf>,
    pub state_dir: Option<PathBuf>,
    pub config_dir: Option<PathBuf>,
    pub regia_home: Option<PathBuf>,
}

impl Machine {
    /// This machine's folders, from the environment, as every command reads them.
    #[must_use]
    pub fn detect() -> Machine {
        Machine {
            home: home(),
            state_dir: state_dir(),
            config_dir: config_dir(),
            regia_home: dossier_dir(),
        }
    }

    /// The local configuration of the state folder, where every command looks for it first.
    ///
    /// # Errors
    ///
    /// No state folder.
    pub fn local_config(&self) -> Result<PathBuf, String> {
        let dir = self
            .state_dir
            .as_deref()
            .ok_or_else(|| format!("no state folder: set {}", prototype_env_var("RUNTIME")))?;
        Ok(local_config_file(dir))
    }

    /// The anchor of the app's configuration folder, where `derive` anchors the app to the tracker it derives.
    ///
    /// # Errors
    ///
    /// No configuration folder.
    pub fn anchor(&self) -> Result<PathBuf, String> {
        let dir = self
            .config_dir
            .as_deref()
            .ok_or_else(|| format!("no configuration folder: set {}", config_dir_var()))?;
        Ok(anchor_file(dir))
    }
}

/// A plan computed against this machine's `gh`, with the calls it made.
#[derive(Debug, Clone)]
pub struct Planned {
    pub plan: Plan,
    /// The calls made to `gh`, one line each, in order, failed ones too.
    pub calls: Vec<String>,
}

/// The plan `options` describe, against the tracker through this machine's `gh` and the copies of the skills in the
/// home.
///
/// # Errors
///
/// A plan that cannot be computed: `gh` cannot run, or an answer does not read where the plan stops on it.
pub fn plan(options: &PlanOptions) -> Result<Planned, InitError> {
    let mut gh = GhInit::new();
    let plan = regia_core::init::plan(options, &mut gh)?;
    Ok(Planned {
        plan,
        calls: gh.calls(),
    })
}

/// `apply` through this machine's `gh`: what it did, and the calls it made.
///
/// # Errors
///
/// A plan that cannot be computed, the first or the one after the writes.
pub fn apply(
    options: &PlanOptions,
    dry_run: bool,
    placeholders: &Placeholders,
) -> Result<(Applied, Vec<String>), InitError> {
    let mut gh = GhInit::new();
    let applied = regia_core::init::apply(options, dry_run, placeholders, &mut gh)?;
    Ok((applied, gh.calls()))
}

/// What the plan of the tracker `owner/repo` and its Project `project_title` looks at, for a command that only reads:
/// the skills of this binary, rendered with the folder of the regia system that `REGIA_HOME` names and with the desk
/// project `desk`, and the words of the base labels in `catalog`'s language. Without an owner: the user `gh` is signed
/// in as; without a repo or a title: the prototype's.
#[must_use]
pub fn plan_options(
    owner: Option<String>,
    repo: Option<String>,
    project_title: Option<String>,
    desk: Option<&str>,
    catalog: &Catalog,
) -> PlanOptions {
    plan_options_on(
        &Machine::detect(),
        owner,
        repo,
        project_title,
        desk,
        catalog,
    )
}

/// [`plan_options`] on `machine`'s home and folder of the regia system.
fn plan_options_on(
    machine: &Machine,
    owner: Option<String>,
    repo: Option<String>,
    project_title: Option<String>,
    desk: Option<&str>,
    catalog: &Catalog,
) -> PlanOptions {
    PlanOptions {
        owner,
        repo: repo.unwrap_or_else(default_repo),
        project_title: project_title.unwrap_or_else(default_project_title),
        writes: false,
        skills: embedded_skills(),
        home: machine.home.clone(),
        values: SkillValues {
            regia_home: machine
                .regia_home
                .as_ref()
                .map(|dossier| dossier.to_string_lossy().into_owned()),
            desk_project: desk.map(str::to_owned),
            ..SkillValues::default()
        },
        installs: false,
        overwrite_skills: false,
        label_words: label_words(catalog),
    }
}

/// The words `apply` creates a missing base label with when the tracker has none by its v1 name: the English ones, for
/// a tracker whose labels are English, and those of `catalog`, the user's language, for a tracker with none, as `setup`
/// writes them.
#[must_use]
pub fn label_words(catalog: &Catalog) -> LabelWords {
    let words = |catalog: &Catalog| {
        base_labels()
            .iter()
            .map(|label| (label.id.clone(), label_words_of(catalog, label)))
            .collect()
    };
    LabelWords {
        english: words(&Catalog::new(Language::En)),
        user: words(catalog),
    }
}

/// The name and the description of one base label in `catalog`'s language, by its id (`labels.ftl`): the words `setup`
/// creates it with, and the ones of [`label_words`].
#[must_use]
pub fn label_words_of(catalog: &Catalog, label: &BaseLabel) -> (String, String) {
    let key = label.id.replace(':', "-");
    (
        catalog.message(&format!("label-{key}-name")),
        catalog.message(&format!("label-{key}-description")),
    )
}

/// The words a dry run answers its writes with, in `catalog`'s language: the ids a write would give.
#[must_use]
pub fn placeholders(catalog: &Catalog) -> Placeholders {
    Placeholders {
        repo_id: catalog.message("init-apply-placeholder-repo"),
        owner_id: catalog.message("init-apply-placeholder-owner"),
        project_id: catalog.message("init-apply-placeholder-project"),
        status_field_id: catalog.message("init-apply-placeholder-status-field"),
        option_ids: new_project_statuses()
            .iter()
            .map(|name| catalog.message_with("init-apply-placeholder-option", "name", name))
            .collect(),
    }
}

/// The skills this binary carries.
#[must_use]
pub fn embedded_skills() -> Vec<Skill> {
    EMBEDDED_SKILLS
        .iter()
        .map(|(name, files)| Skill {
            name: (*name).to_owned(),
            files: files
                .iter()
                .map(|(path, bytes)| ((*path).to_owned(), bytes.to_vec()))
                .collect(),
        })
        .collect()
}

/// The home that holds the agents' copies of the skills, found as Python's `Path.home()` finds it: `USERPROFILE` on
/// Windows, else `HOMEDRIVE` and `HOMEPATH`; `HOME` elsewhere. Not the system's known folder, which ignores the
/// environment a run is given; none when the environment names none, and then nothing is installed.
#[must_use]
pub fn home() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    if cfg!(windows) {
        var("USERPROFILE").map(PathBuf::from).or_else(|| {
            Some(PathBuf::from(var("HOMEDRIVE").unwrap_or_default()).join(var("HOMEPATH")?))
        })
    } else {
        var("HOME").map(PathBuf::from)
    }
}

/// The local configuration of the state folder, where every command looks for it first.
///
/// # Errors
///
/// No state folder on this system.
pub fn default_destination() -> Result<PathBuf, String> {
    Machine::detect().local_config()
}

/// What `derive` did with the local configuration. Each but the first holds the destination as Python's `pathlib`
/// prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Derived {
    /// The tracker is not ready: nothing was written.
    NotReady,
    /// The destination said the same already; the anchor was written again when it is this machine's.
    Same(String),
    /// The destination says something else, and the call did not replace it: nothing was written.
    Different(String),
    /// A dry run would write the destination.
    WouldWrite(String),
    Written(String),
}

/// `derive`: the local configuration, written only from a ready tracker, and over a file that says something else only
/// with `overwrite`; a file that says the same is left as it is. Both anchor the app to that tracker, after the
/// configuration is in place, when it is this machine's: a file at a destination `given` is another machine's and
/// anchors nothing. A dry run writes neither, and says what it would do.
///
/// # Errors
///
/// No state folder or no configuration folder when one is needed, and a file that could not be written.
pub fn derive(
    plan: &Plan,
    given: Option<&str>,
    overwrite: bool,
    dry_run: bool,
) -> Result<Derived, String> {
    derive_on(&Machine::detect(), plan, given, overwrite, dry_run)
}

/// [`derive`] on `machine`'s folders.
fn derive_on(
    machine: &Machine,
    plan: &Plan,
    given: Option<&str>,
    overwrite: bool,
    dry_run: bool,
) -> Result<Derived, String> {
    let Some(config) = plan.local_config() else {
        return Ok(Derived::NotReady);
    };
    let destination = match given {
        Some(given) => PathBuf::from(given),
        None => machine.local_config()?,
    };
    // The anchor is this machine's: only the configuration of its state folder moves it. A destination given is a
    // file for another machine, and leaves the anchor as it is (#456/V21); a dry run writes nothing.
    let anchor = if given.is_none() && !dry_run {
        Some(machine.anchor()?)
    } else {
        None
    };
    let shown = python_path(&destination);
    if destination.exists() {
        let existing = fs::read_to_string(&destination)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        if existing.is_some_and(|existing| config.same_as(&existing)) {
            if let Some(anchor) = &anchor {
                write_anchor(anchor, &config)?;
            }
            return Ok(Derived::Same(shown));
        }
        if !overwrite {
            return Ok(Derived::Different(shown));
        }
    }
    if dry_run {
        return Ok(Derived::WouldWrite(shown));
    }
    write_atomically(&destination, &config.file_text())
        .map_err(|error| format!("{shown}: {error}"))?;
    if let Some(anchor) = &anchor {
        write_anchor(anchor, &config)?;
    }
    Ok(Derived::Written(shown))
}

/// The anchor of `config` at `path`, written as the configuration is: whole or not at all.
fn write_anchor(path: &Path, config: &LocalConfig) -> Result<(), String> {
    write_atomically(path, &config.anchor().file_text())
        .map_err(|error| format!("{}: {error}", python_path(path)))
}

/// A path as Python's `pathlib` prints it: its parts joined with the system's separator.
#[must_use]
pub fn python_path(path: &Path) -> String {
    path.components().collect::<PathBuf>().display().to_string()
}

/// Writes `text` at `path` as the prototype does: into a new temporary file beside it, flushed to the disk, then
/// moved into its place, so a reader finds the old file or the new one, never half of one. The folder is created if
/// it is missing; a temporary file that could not be moved is removed.
///
/// # Errors
///
/// The folder, the temporary file or the move could not be made.
pub fn write_atomically(path: &Path, text: &str) -> io::Result<()> {
    let folder = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    fs::create_dir_all(&folder)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (temporary, mut file) = new_temporary(&folder, &name)?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    let moved = written.and_then(|()| fs::rename(&temporary, path));
    if moved.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    moved
}

/// A file of `folder` no one else has, named after `name`.
fn new_temporary(folder: &Path, name: &str) -> io::Result<(PathBuf, fs::File)> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.subsec_nanos());
    for attempt in 0..100_u32 {
        let path = folder.join(format!(
            "{name}.{}-{stamp:x}-{attempt}.tmp",
            std::process::id()
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no temporary name is free",
    ))
}
