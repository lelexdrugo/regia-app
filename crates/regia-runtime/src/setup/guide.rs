//! The guided setup's state and actions (#928), for the app's six steps (`welcome`, `tools`, `github`, `tracker`,
//! `services`, `finish`), which do what `regia init` does and write nothing before the user has seen the list.
//!
//! - **The state** ([`read_state`]), read only: for each step whether it is done, what is missing and why, as data
//!   ([`Missing`]) the app words. The plan is the one `init apply` computes first for this machine: the scope that
//!   writes, the skill to install, no destination; a dry run over the same answers gives the writes it would make, so
//!   `gh` is asked once. A token with `read:project` alone is enough for `init plan` and not for this plan: the setup
//!   writes.
//! - **The tracker it plans** is the one this machine's configuration names, its anchor checked, or the one its anchor
//!   names; with neither, the prototype's default under the user `gh` is signed in as. The login is compared with the
//!   owner of that tracker (threat model T22): another login is said in the state, and the plan is not applied.
//! - **The actions** ([`Action`]) are a closed list with fixed parameters: none takes a path, a command or an
//!   `owner/repo`. Each says where it writes ([`Action::writes`]), for the confirmation. Applying the plan takes the
//!   state the user saw, plans again and stops, writing nothing, if the plan is not the same; it never replaces a local
//!   configuration that says something else, nor a copy of the skill changed by hand. No action starts the controller.
//! - **The usage probes** are read as the settings hold the answer: granted, refused, or none yet. Nothing here opens a
//!   credentials file.

use std::path::PathBuf;

use regia_agents::{ProbeConsent, SETTINGS_FILE, ServiceId, Settings as AgentSettings};
use regia_core::init::{
    self, Applying, Detail, InitReads, InitWrite, InitWrites, InstallOutcome, Item, Plan,
    PlanOptions, Scope, SkillInstall, SkillValues, WriteFailure, check_skill,
};
use regia_core::{TrackerAnchor, TrackerConfigV1, V1Error};
use regia_exec::{ExecError, Pin, Program};
use regia_github::GhInit;
use regia_i18n::Catalog;
use serde::Serialize;

use super::replay::{Recording, Replaying};
use super::{Derived, Machine, consent, derive_on, embedded_skills, placeholders, plan_options_on};
use crate::config_message;
use crate::project::valid_id;

/// The id of the desk project, which the agents' skill names: one a project can have ([`valid_id`]), since the desk is a
/// project like the others (#846), and short enough for its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeskProject(String);

impl DeskProject {
    /// The longest id whose project's label GitHub takes: fifty characters, less the label's prefix.
    pub const MAX: usize = 41;

    /// # Errors
    ///
    /// A text that is not a project's id.
    pub fn parse(text: &str) -> Result<DeskProject, String> {
        if valid_id(text) && text.len() <= Self::MAX {
            Ok(DeskProject(text.to_owned()))
        } else {
            Err(format!("`{text}` is not a project id"))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The desk project's id the installed copies of the agents' skill name on `machine`, as the installer recorded it: the
/// one a plan without a desk project renders the skill with. It may be one no project can have, written before the rule
/// of [`DeskProject`]: the app says so, and never changes it by itself.
#[must_use]
pub fn installed_desk(machine: &Machine) -> Option<String> {
    let home = machine.home.as_ref()?;
    embedded_skills().iter().find_map(|skill| {
        let copies =
            [".claude", ".agents"].map(|folder| home.join(folder).join("skills").join(&skill.name));
        let none = SkillValues::default();
        check_skill(skill, &none, &copies, std::path::MAIN_SEPARATOR)
            .ok()?
            .values
            .desk_project
    })
}

/// The steps of the guided setup, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepId {
    Welcome,
    Tools,
    Github,
    Tracker,
    Services,
    Finish,
}

/// A step: done when nothing it misses stops it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub id: StepId,
    pub done: bool,
    pub missing: Vec<Missing>,
}

impl Step {
    fn new(id: StepId, missing: Vec<Missing>) -> Step {
        Step {
            id,
            done: missing.iter().all(|missing| !missing.blocks()),
            missing,
        }
    }
}

/// What a step misses, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Missing {
    /// A step before this one is not done, so this one is not checked.
    Unchecked(StepId),
    /// A program is not found, with `regia-exec`'s reason. Only `gh` stops the setup.
    Program { program: Program, why: String },
    /// `gh` is there and the plan cannot be computed: why.
    Plan(String),
    /// An item of the plan that is not present, as the plan has it: its detail is what `init plan` words.
    Item(Item),
    /// `gh` is signed in as `login`, and the tracker this machine is configured with belongs to `owner` (threat model
    /// T22): nothing is written.
    Login { login: String, owner: String },
    /// This machine's configuration or anchor does not read, or they disagree, in the catalog's words: the setup does
    /// not write over them.
    Configuration(String),
    /// The local configuration says something else than the tracker the plan found: the setup does not replace it.
    LocalDifferent(PathBuf),
    /// The local configuration, or the anchor of the app, is still to write: applying the plan writes it.
    LocalToWrite,
    /// The agents' settings do not read: the setup does not write over them.
    Settings(String),
    /// The user has not answered the usage probes yet.
    Probes,
    /// The tracker the plan finds is not the one this machine is configured with or anchored to: not its Project
    /// `configured` (another, or none under the title the setup plans), or its statuses bound otherwise. The setup does
    /// not move the anchor and creates no second Project: `init derive` and `init apply --project-title` do.
    OtherTracker { configured: String },
}

impl Missing {
    /// Whether it keeps its step from being done: all but a program other than `gh`, and a step by hand.
    #[must_use]
    pub fn blocks(&self) -> bool {
        match self {
            Missing::Program { program, .. } => *program == Program::Gh,
            Missing::Item(item) => item.scope != Scope::Manual,
            _ => true,
        }
    }
}

/// The tracker this machine is configured with, which the setup plans and the login is compared with.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Expected {
    owner: String,
    repo: String,
    project_id: String,
}

/// What applying the plan starts from: the plan's options and the configuration it was computed against.
#[derive(Debug, Clone)]
struct Shown {
    options: PlanOptions,
    expected: Option<Expected>,
}

/// The guided setup as it is on this machine, read only.
#[derive(Debug, Clone)]
pub struct SetupState {
    /// The six steps, in order.
    pub steps: Vec<Step>,
    /// Each program the app starts, where it was found or why not.
    pub programs: Vec<(Program, Result<PathBuf, String>)>,
    /// The plan as `init apply` for this machine computes it first; `None` when it was not computed.
    pub plan: Option<Plan>,
    /// The writes applying the plan would make to the tracker, each with its item, in order.
    pub writes: Vec<(String, InitWrite)>,
    /// What applying the plan would do with each skill.
    pub skills: Vec<SkillInstall>,
    /// What applying the plan would do with the local configuration; `None` while the tracker has writes to make, after
    /// which it is derived, or without a plan.
    pub local: Option<Derived>,
    /// The anchor of the app is the one of the configuration the plan derives.
    pub anchored: bool,
    /// The user's answer to the usage probes: `None` while there is none, which is no consent.
    pub probes: Option<ProbeConsent>,
    /// The service the orchestrator starts.
    pub principal: ServiceId,
    /// Something only the user can settle stops every write of the plan: `apply`'s own blockers, another login, a
    /// configuration that does not read or a local configuration that says something else.
    blocked: bool,
    shown: Option<Shown>,
}

impl SetupState {
    /// The step `id`.
    #[must_use]
    pub fn step(&self, id: StepId) -> &Step {
        self.steps
            .iter()
            .find(|step| step.id == id)
            .expect("the state has the six steps")
    }

    /// Whether applying the plan can start: there is a plan, and nothing only the user can settle stops it.
    #[must_use]
    pub fn can_apply(&self) -> bool {
        self.shown.is_some() && !self.blocked
    }

    /// Whether applying the plan would write nothing: no write to the tracker, no skill to install, and the local
    /// configuration and the anchor already in place.
    fn settled(&self) -> bool {
        self.writes.is_empty()
            && self
                .skills
                .iter()
                .all(|skill| skill.outcome != InstallOutcome::WouldWrite)
            && matches!(self.local, Some(Derived::Same(_)))
            && self.anchored
    }
}

/// Where an action writes: what the app asks the user to confirm before it runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The tracker `owner/repo` on GitHub, through `gh`: the writes, each with its item.
    Tracker {
        owner: String,
        repo: String,
        writes: Vec<(String, InitWrite)>,
    },
    /// A folder of this machine: a copy of the agents' skill.
    Folder(PathBuf),
    /// A file of this machine.
    File(PathBuf),
}

/// The setup's writes: a closed list, with fixed parameters. The service the orchestrator starts is the settings' to
/// change, so there is one way to change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// The writes of the plan the state showed: the tracker's, the agents' skill, then the local configuration and the
    /// anchor of the app.
    ApplyPlan,
    /// The user's answer to the usage probes, in the agents' settings.
    SetProbes(ProbeConsent),
}

impl Action {
    /// Where the action would write on `machine`, from the state `state`: nothing when it would write nothing.
    #[must_use]
    pub fn writes(&self, state: &SetupState, machine: &Machine) -> Vec<Place> {
        let settings = || {
            machine
                .config_dir
                .as_ref()
                .map(|dir| Place::File(dir.join(SETTINGS_FILE)))
                .into_iter()
                .collect()
        };
        match self {
            Action::ApplyPlan => {
                if !state.can_apply() || state.settled() {
                    return Vec::new();
                }
                let mut places = Vec::new();
                if let (Some(plan), false) = (&state.plan, state.writes.is_empty()) {
                    places.push(Place::Tracker {
                        owner: plan.owner.clone().unwrap_or_default(),
                        repo: plan.repo.clone(),
                        writes: state.writes.clone(),
                    });
                }
                for skill in &state.skills {
                    if skill.outcome == InstallOutcome::WouldWrite {
                        places.extend(
                            skill
                                .copies
                                .iter()
                                .filter(|copy| !copy.write.is_empty() || !copy.remove.is_empty())
                                .map(|copy| Place::Folder(copy.destination.clone())),
                        );
                    }
                }
                if matches!(state.local, None | Some(Derived::WouldWrite(_))) {
                    places.extend(machine.local_config().ok().map(Place::File));
                }
                if !matches!(state.local, Some(Derived::Same(_))) || !state.anchored {
                    places.extend(machine.anchor().ok().map(Place::File));
                }
                places
            }
            Action::SetProbes(consent) if state.probes != Some(*consent) => settings(),
            Action::SetProbes(_) => Vec::new(),
        }
    }
}

/// What an action did.
#[derive(Debug, Clone)]
pub enum Acted {
    /// The plan applied: the writes made to the tracker, each with its item, the skills' installations, and what became
    /// of the local configuration; `None` when there was nothing to write.
    Applied {
        writes: Vec<(String, InitWrite)>,
        skills: Vec<SkillInstall>,
        local: Option<Derived>,
    },
    /// The agents' settings: whether the file changed.
    Settings { changed: bool },
}

/// Why an action wrote nothing, or stopped half way.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActError {
    /// The plan, or this machine's configuration, is not the one the state showed: nothing was written.
    #[error("the plan changed since it was shown: read the setup again")]
    Changed,
    /// The state has no plan, or something only the user can settle stops it (the state says what): nothing was written.
    #[error("the plan cannot be applied as it is: see what the setup misses")]
    Blocked,
    /// A write to the tracker or to a copy of the skill failed, the last of `writes`: what it said.
    #[error("a write failed")]
    Write {
        writes: Vec<(String, InitWrite)>,
        failure: WriteFailure,
    },
    #[error("{0}")]
    Other(String),
}

/// The state of the setup on `machine`, through this machine's `gh` and programs, with the desk project `desk` for the
/// skill and the words of `catalog` for the writes.
#[must_use]
pub fn read_state(machine: &Machine, desk: Option<&DeskProject>, catalog: &Catalog) -> SetupState {
    read_state_with(machine, &mut GhInit::new(), &Pin::resolve, desk, catalog)
}

/// [`read_state`] through the port `gh` and the programs `resolve` finds.
#[must_use]
pub fn read_state_with<P: InitReads + InitWrites>(
    machine: &Machine,
    gh: &mut P,
    resolve: &dyn Fn(Program) -> Result<Pin, ExecError>,
    desk: Option<&DeskProject>,
    catalog: &Catalog,
) -> SetupState {
    let programs: Vec<(Program, Result<PathBuf, String>)> = Program::GUARDED
        .into_iter()
        .map(|program| {
            let found = resolve(program)
                .map(|pin| pin.path().to_path_buf())
                .map_err(|error| error.to_string());
            (program, found)
        })
        .collect();
    let gh_found = programs
        .iter()
        .any(|(program, found)| *program == Program::Gh && found.is_ok());
    let settings = match &machine.config_dir {
        Some(dir) => AgentSettings::load(dir).map_err(|error| error.to_string()),
        None => Ok(AgentSettings::default()),
    };
    let expected = expected(machine, catalog);
    let options = setup_options(
        machine,
        expected.as_ref().ok().cloned().flatten(),
        desk,
        catalog,
    );
    let mut state = SetupState {
        steps: Vec::new(),
        programs,
        plan: None,
        writes: Vec::new(),
        skills: Vec::new(),
        local: None,
        anchored: false,
        probes: settings.as_ref().ok().and_then(|settings| settings.probes),
        principal: settings
            .as_ref()
            .ok()
            .and_then(|settings| settings.principal)
            .unwrap_or(ServiceId::Claude),
        blocked: true,
        shown: None,
    };
    let tools: Vec<Missing> = state
        .programs
        .iter()
        .filter_map(|(program, found)| {
            let why = found.as_ref().err()?;
            Some(Missing::Program {
                program: *program,
                why: why.clone(),
            })
        })
        .collect();
    let (github, tracker) = if gh_found {
        let dry = init::apply(&options, true, &placeholders(catalog), gh);
        match dry {
            Err(error) => (
                vec![Missing::Plan(error.to_string())],
                vec![Missing::Unchecked(StepId::Github)],
            ),
            Ok(applied) => {
                let github = github_missing(
                    &applied.plan,
                    expected.as_ref().ok().and_then(Option::as_ref),
                );
                let mut blocked = matches!(applied.outcome, Applying::Blocked(_))
                    || github
                        .iter()
                        .any(|missing| matches!(missing, Missing::Login { .. }));
                let tracker = if github.iter().any(Missing::blocks) {
                    vec![Missing::Unchecked(StepId::Github)]
                } else {
                    let (missing, stops) =
                        tracker_missing(machine, &applied, &expected, &mut state);
                    blocked |= stops;
                    missing
                };
                state.writes = applied.writes;
                state.skills = applied.skills;
                state.plan = Some(applied.plan);
                state.blocked = blocked;
                state.shown = Some(Shown {
                    options,
                    expected: expected.ok().flatten(),
                });
                (github, tracker)
            }
        }
    } else {
        (
            vec![Missing::Unchecked(StepId::Tools)],
            vec![Missing::Unchecked(StepId::Tools)],
        )
    };
    let services = match &settings {
        Err(error) => vec![Missing::Settings(error.clone())],
        Ok(settings) if settings.probes.is_none() => vec![Missing::Probes],
        Ok(_) => Vec::new(),
    };
    let mut steps = vec![
        Step::new(StepId::Welcome, Vec::new()),
        Step::new(StepId::Tools, tools),
        Step::new(StepId::Github, github),
        Step::new(StepId::Tracker, tracker),
        Step::new(StepId::Services, services),
    ];
    let mut finish: Vec<Missing> = steps
        .iter()
        .find(|step| !step.done)
        .map(|step| Missing::Unchecked(step.id))
        .into_iter()
        .collect();
    if let Some(plan) = &state.plan {
        finish.extend(
            plan.items
                .iter()
                .filter(|item| item.scope == Scope::Manual)
                .cloned()
                .map(Missing::Item),
        );
    }
    steps.push(Step::new(StepId::Finish, finish));
    state.steps = steps;
    state
}

/// The plan's options for the setup: `init apply`'s for this machine, on the tracker `expected` names or, without it,
/// the prototype's default under the user `gh` is signed in as.
fn setup_options(
    machine: &Machine,
    expected: Option<Expected>,
    desk: Option<&DeskProject>,
    catalog: &Catalog,
) -> PlanOptions {
    let (owner, repo) = expected.map_or((None, None), |expected| {
        (Some(expected.owner), Some(expected.repo))
    });
    PlanOptions {
        writes: true,
        installs: true,
        overwrite_skills: false,
        ..plan_options_on(
            machine,
            owner,
            repo,
            None,
            desk.map(DeskProject::as_str),
            catalog,
        )
    }
}

/// The tracker this machine's configuration names, its anchor checked; with no configuration, the one its anchor names;
/// `None` with neither. An error, in the catalog's words, for a configuration or an anchor that does not read, or that
/// disagree.
fn expected(machine: &Machine, catalog: &Catalog) -> Result<Option<Expected>, String> {
    let loaded = TrackerConfigV1::load(
        machine.state_dir.as_deref(),
        machine.regia_home.as_deref(),
        machine.config_dir.as_deref(),
    );
    match loaded {
        Ok(config) => Ok(Some(Expected {
            owner: config.owner,
            repo: config.repo,
            project_id: config.project_id,
        })),
        Err(V1Error::Missing(_)) => {
            let Ok(path) = machine.anchor() else {
                return Ok(None);
            };
            match TrackerAnchor::read(&path) {
                Ok(anchor) => Ok(anchor.map(|anchor| Expected {
                    owner: anchor.owner,
                    repo: anchor.repo,
                    project_id: anchor.project_id,
                })),
                Err(error) => Err(config_message(&error, catalog)),
            }
        }
        Err(error) => Err(config_message(&error, catalog)),
    }
}

/// What the step `github` misses: the item of `gh` when it is not present, and a login that is not the owner of the
/// tracker this machine is configured with.
fn github_missing(plan: &Plan, expected: Option<&Expected>) -> Vec<Missing> {
    let mut missing: Vec<Missing> = plan
        .items
        .iter()
        .filter(|item| item.scope == Scope::Environment && item.outcome != init::Outcome::Present)
        .cloned()
        .map(Missing::Item)
        .collect();
    let login = plan.items.iter().find_map(|item| match &item.detail {
        Detail::GhSignedIn { login, .. }
        | Detail::GhScopesHidden { login }
        | Detail::GhScopesMissing { login, .. } => Some(login.clone()),
        _ => None,
    });
    if let (Some(login), Some(expected)) = (login, expected)
        && !login.eq_ignore_ascii_case(&expected.owner)
    {
        missing.push(Missing::Login {
            login,
            owner: expected.owner.clone(),
        });
    }
    missing
}

/// What the step `tracker` misses, and whether something in it stops every write: the configuration that does not
/// read, a tracker that is not the configured one, the items of the tracker and of the skills that are not present, and
/// the local configuration and the anchor. Fills in the state's `local` and `anchored`.
fn tracker_missing(
    machine: &Machine,
    applied: &init::Applied,
    expected: &Result<Option<Expected>, String>,
    state: &mut SetupState,
) -> (Vec<Missing>, bool) {
    let mut missing: Vec<Missing> = expected
        .as_ref()
        .err()
        .map(|error| Missing::Configuration(error.clone()))
        .into_iter()
        .collect();
    let mut stops = expected.is_err();
    let anchor = machine
        .anchor()
        .ok()
        .and_then(|path| TrackerAnchor::read(&path).ok().flatten());
    let config = applied.plan.local_config();
    // The configured Project, found under the title the setup plans; and an anchor the configuration would not move,
    // statuses included when the anchor has them (one written before #685 gets them from the next derive).
    let found = applied
        .plan
        .items
        .iter()
        .find_map(|item| match &item.detail {
            Detail::ProjectFound { id, .. } => Some(id.as_str()),
            _ => None,
        });
    let moved = match (&anchor, &config) {
        (Some(anchor), Some(config)) => {
            let new = config.anchor();
            (
                &anchor.owner,
                &anchor.repo,
                anchor.project_number,
                &anchor.project_id,
            ) != (&new.owner, &new.repo, new.project_number, &new.project_id)
                || (anchor.statuses.is_some() && anchor.statuses != new.statuses)
        }
        _ => false,
    };
    if let Ok(Some(expected)) = expected
        && (found != Some(expected.project_id.as_str()) || moved)
    {
        missing.push(Missing::OtherTracker {
            configured: expected.project_id.clone(),
        });
        stops = true;
    }
    missing.extend(
        applied
            .plan
            .items
            .iter()
            .filter(|item| {
                matches!(item.scope, Scope::Tracker | Scope::Local)
                    && item.outcome != init::Outcome::Present
            })
            .cloned()
            .map(Missing::Item),
    );
    state.anchored = match (&anchor, &config) {
        (Some(anchor), Some(config)) => *anchor == config.anchor(),
        _ => false,
    };
    if !applied.writes.is_empty() {
        // The tracker is not complete yet: the configuration comes after the writes.
        missing.push(Missing::LocalToWrite);
        return (missing, stops);
    }
    match derive_on(machine, &applied.plan, None, false, true) {
        Err(error) => {
            missing.push(Missing::Configuration(error));
            stops = true;
        }
        Ok(derived) => {
            match &derived {
                Derived::Different(_) => {
                    let path = machine.local_config().unwrap_or_default();
                    missing.push(Missing::LocalDifferent(path));
                    stops = true;
                }
                Derived::WouldWrite(_) => missing.push(Missing::LocalToWrite),
                Derived::Same(_) if !state.anchored => missing.push(Missing::LocalToWrite),
                Derived::Same(_) | Derived::NotReady | Derived::Written(_) => {}
            }
            state.local = Some(derived);
        }
    }
    (missing, stops)
}

/// Runs `action` on `machine`, from the state `shown` the user saw, through this machine's `gh`.
///
/// # Errors
///
/// As [`ActError`] says: nothing is written but for a write that failed half way.
pub fn act(
    action: &Action,
    shown: &SetupState,
    machine: &Machine,
    catalog: &Catalog,
) -> Result<Acted, ActError> {
    act_with(action, shown, machine, &mut GhInit::new(), catalog)
}

/// [`act`] through the port `gh`.
///
/// # Errors
///
/// As [`act`].
pub fn act_with<P: InitReads + InitWrites>(
    action: &Action,
    shown: &SetupState,
    machine: &Machine,
    gh: &mut P,
    catalog: &Catalog,
) -> Result<Acted, ActError> {
    let settings_dir = || {
        machine
            .config_dir
            .clone()
            .ok_or_else(|| ActError::Other("this system has no configuration folder".to_owned()))
    };
    match action {
        Action::ApplyPlan => apply_shown(shown, machine, gh, catalog),
        Action::SetProbes(consent) => consent::set_probes(&settings_dir()?, *consent)
            .map(|changed| Acted::Settings { changed })
            .map_err(ActError::Other),
    }
}

/// The plan `shown` applied: planned again, its reads kept; stopped, with nothing written, if the plan or the
/// configuration is not the one shown; else `apply` from those reads, then the local configuration and the anchor.
fn apply_shown<P: InitReads + InitWrites>(
    shown: &SetupState,
    machine: &Machine,
    gh: &mut P,
    catalog: &Catalog,
) -> Result<Acted, ActError> {
    let (
        Some(plan),
        Some(Shown {
            options,
            expected: seen,
        }),
    ) = (&shown.plan, &shown.shown)
    else {
        return Err(ActError::Blocked);
    };
    if shown.blocked {
        return Err(ActError::Blocked);
    }
    // The configuration as it was shown: one that no longer reads is a change too, never no configuration.
    if !matches!(expected(machine, catalog), Ok(now) if now == *seen) {
        return Err(ActError::Changed);
    }
    let placeholders = placeholders(catalog);
    let mut recording = Recording::new(gh);
    let again = init::apply(options, true, &placeholders, &mut recording)
        .map_err(|error| ActError::Other(error.to_string()))?;
    let same = again.plan.owner == plan.owner
        && again.plan.repo == plan.repo
        && again.plan.project_title == plan.project_title
        && again.plan.items == plan.items
        && again.writes == shown.writes;
    if !same {
        return Err(ActError::Changed);
    }
    if shown.settled() {
        return Ok(Acted::Applied {
            writes: Vec::new(),
            skills: again.skills,
            local: None,
        });
    }
    let answers = recording.into_answers();
    let applied = init::apply(
        options,
        false,
        &placeholders,
        &mut Replaying::new(answers, gh),
    )
    .map_err(|error| ActError::Other(error.to_string()))?;
    match applied.outcome {
        Applying::Blocked(_) => Err(ActError::Blocked),
        Applying::Failed(failure) => Err(ActError::Write {
            writes: applied.writes,
            failure,
        }),
        Applying::Done => {
            let local =
                derive_on(machine, &applied.plan, None, false, false).map_err(ActError::Other)?;
            Ok(Acted::Applied {
                writes: applied.writes,
                skills: applied.skills,
                local: Some(local),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desk_project_is_an_id() {
        assert_eq!(DeskProject::parse("desk-1").unwrap().as_str(), "desk-1");
        for bad in ["", "-x", "a b", "a/b", "{{x}}", "Desk_1", "desk.1"] {
            assert!(DeskProject::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn only_gh_among_the_programs_and_no_step_by_hand_stop_a_step() {
        let program = |program| Missing::Program {
            program,
            why: String::new(),
        };
        assert!(program(Program::Gh).blocks());
        assert!(!program(Program::Codex).blocks());
        let views = Item {
            name: "manual".into(),
            scope: Scope::Manual,
            outcome: init::Outcome::Missing,
            action: init::Action::Manual,
            detail: Detail::ProjectViews,
        };
        let step = Step::new(StepId::Finish, vec![Missing::Item(views)]);
        assert!(step.done);
        assert!(!Step::new(StepId::Services, vec![Missing::Probes]).done);
    }
}
