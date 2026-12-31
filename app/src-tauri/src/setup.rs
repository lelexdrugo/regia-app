//! The guided setup (#483): the prototype's six steps over the engine of `regia-runtime` (`setup`, #928), which plans
//! what `regia init` plans and writes nothing before the user has seen the list.
//!
//! - **`get_setup_status`** reads the state of the setup (the steps, what each one misses, the plan with its words) and
//!   keeps it here, on the Rust side, with the desk project and the language it was read with: applying the plan is
//!   checked against that state, which never goes through the webview. The webview may give the desk project's id,
//!   which the agents' skill needs when no installed copy gives it; nothing else. A `gh` the owner has not confirmed
//!   (threat model T06, #911) is not started: the state says so, and the programs' own area confirms it.
//! - **`run_setup_step`** takes one value of a closed list, never a path, a command or an `owner/repo`: apply the plan
//!   the state showed, or answer the usage probes. What it would write is listed in the system's own window first
//!   (threat model §3.8); without a yes nothing is written, and an action with nothing to write asks nothing. Then the
//!   state is read again. The principal is not here: the setup shows the settings' area of the agents' services,
//!   whose change asks its own confirmation, so there is one way to change it.
//! - No step turns the controller on: the setup explains it, and the console starts it (#481).

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use regia_core::init::{Detail, Item, RenderError, Scope, SkillHint, WriteFailure};
use regia_core::{TrackerConfigV1, V1Error};
#[cfg(not(test))]
use regia_exec::confirmed;
use regia_exec::confirmed::Change;
use regia_i18n::{Arg, Catalog, Language};
use regia_runtime::setup::{
    self as engine, ActError, Action, DeskProject, Machine, Missing, Place, ProbeConsent,
    SetupState, StepId,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime, State};

use crate::controller::{Confirm, Native};
use crate::programs::{ProgramChange, Programs};
use crate::settings::Store;

/// The steps, as the prototype names them in its addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum SetupStepName {
    Welcome,
    Tools,
    Github,
    Tracker,
    Services,
    Finish,
}

impl From<StepId> for SetupStepName {
    fn from(id: StepId) -> SetupStepName {
        match id {
            StepId::Welcome => SetupStepName::Welcome,
            StepId::Tools => SetupStepName::Tools,
            StepId::Github => SetupStepName::Github,
            StepId::Tracker => SetupStepName::Tracker,
            StepId::Services => SetupStepName::Services,
            StepId::Finish => SetupStepName::Finish,
        }
    }
}

/// Where an item of the plan is, as `init plan` says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ItemScope {
    Environment,
    Tracker,
    Local,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ItemOutcome {
    Present,
    Missing,
    Different,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ItemAction {
    None,
    Create,
    Update,
    Manual,
    Install,
}

/// An item of the plan: its id, scope, outcome and action as `init plan --json` has them, and in the catalog's words the
/// name the screens show for it and its detail, the one `init plan` prints but where that speaks of the command line
/// (#944).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SetupItemView {
    pub item: String,
    pub name: String,
    pub scope: ItemScope,
    pub outcome: ItemOutcome,
    pub action: ItemAction,
    pub detail: String,
}

/// What a step misses, and why: a case for each, which the webview words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum SetupMissing {
    /// A step before this one is not done, so this one is not checked.
    Unchecked { step: SetupStepName },
    /// A program is not found: why. Only gh stops the setup.
    Program { program: String, why: String },
    /// gh is found, and not confirmed: it was not started.
    Unconfirmed { change: ProgramChange },
    /// gh is there and the plan cannot be computed: why.
    Plan { why: String },
    /// An item of the plan that is not present.
    Item { item: SetupItemView },
    /// gh is signed in as `login`, and the tracker this machine is configured with is `owner`'s.
    Login { login: String, owner: String },
    /// This machine's configuration or anchor does not read, or they disagree.
    Configuration { why: String },
    /// The local configuration says something else than the tracker found: the setup does not replace it.
    LocalDifferent { path: String },
    /// The local configuration, or the anchor of the app, is still to write.
    LocalToWrite,
    /// The agents' settings do not read.
    Settings { why: String },
    /// The usage probes have no answer yet.
    Probes,
    /// The tracker found is not the configured one (another Project, or none under the title the setup plans).
    OtherTracker { configured: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SetupStepView {
    pub id: SetupStepName,
    pub done: bool,
    pub missing: Vec<SetupMissing>,
}

/// Where applying the plan writes: what the system's window lists before it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum SetupPlaceView {
    /// The tracker `owner/repo` on GitHub: how many writes.
    Tracker { repo: String, writes: u32 },
    /// A copy of the agents' skill on this computer.
    Folder { path: String },
    /// A file of this computer.
    File { path: String },
}

/// The tracker the plan is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SetupTrackerView {
    /// `owner/repo`, on one line.
    pub repo: String,
    pub project_title: String,
}

/// The answer to the usage probes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ProbesAnswer {
    Granted,
    Refused,
}

/// The setup as the core read it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SetupView {
    /// The six steps, in order.
    pub steps: Vec<SetupStepView>,
    /// The account gh is signed in as, when the plan read it.
    pub login: Option<String>,
    pub tracker: Option<SetupTrackerView>,
    /// The items of the plan, in its order.
    pub items: Vec<SetupItemView>,
    /// The writes to the tracker applying the plan would make: each one's item, in order.
    pub writes: Vec<String>,
    /// Where applying the plan writes, in order; none when it would write nothing.
    pub places: Vec<SetupPlaceView>,
    /// Applying can start: there is a plan, and nothing only the user can settle stops it.
    pub can_apply: bool,
    /// `None` while there is no answer, which is no consent.
    pub probes: Option<ProbesAnswer>,
    /// The desk project the skill is rendered with, as given; `None` for the one of the installed copies.
    pub desk: Option<String>,
    /// The skill needs the desk project's id, and neither the field nor an installed copy gives it.
    pub needs_desk: bool,
    /// The id the installed copies name, when no project can have it and the field gives no other (#846): the screen
    /// says so, and nothing changes it but the owner.
    pub desk_unusable: Option<String>,
    /// The page of the tracker's board, as this machine's configuration names it (#820): the last step opens it, for the
    /// views only the owner can make.
    pub board_url: Option<String>,
}

/// What the webview may ask the setup to do: a closed list, without parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum SetupStep {
    /// The writes of the plan the state showed.
    ApplyPlan,
    /// Yes to the usage probes.
    GrantProbes,
    /// No to the usage probes.
    RefuseProbes,
}

impl SetupStep {
    fn action(self) -> Action {
        match self {
            SetupStep::ApplyPlan => Action::ApplyPlan,
            SetupStep::GrantProbes => Action::SetProbes(ProbeConsent::Granted),
            SetupStep::RefuseProbes => Action::SetProbes(ProbeConsent::Refused),
        }
    }
}

/// What a step did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum SetupOutcome {
    /// Written.
    Done,
    /// Nothing to write: no window was opened.
    Nothing,
    /// The system's window had no yes: nothing was written.
    Declined,
    /// The plan changed since it was shown: nothing was written, and the state is read again.
    Changed,
    /// Something only the user can settle stops the plan: nothing was written.
    Blocked,
    /// A write failed half way, or the action could not run: why.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SetupAnswer {
    pub outcome: SetupOutcome,
    /// Why it failed, in the app's language.
    pub reason: Option<String>,
    /// The setup as it is now.
    pub view: SetupView,
}

/// What the setup read of the machine: its state, or the change that keeps gh from starting.
pub enum Read {
    State(Box<SetupState>),
    Unconfirmed(Change),
}

/// What the setup needs of the machine. A test's stand-in reads a machine of its own under `target/`.
pub trait SetupSource: Send + Sync {
    /// Whether this machine has a tracker's configuration, readable or not: without one the app opens the setup.
    fn configured(&self) -> bool;
    /// The folders the setup reads and writes.
    fn machine(&self) -> Machine;
    /// The state, with the desk project `desk` for the skill and `catalog`'s words for the writes.
    fn read(&self, desk: Option<&DeskProject>, catalog: &Catalog) -> Read;
    /// Runs `action` from the state `shown`.
    ///
    /// # Errors
    ///
    /// As the engine's `act`.
    fn act(
        &self,
        action: &Action,
        shown: &SetupState,
        catalog: &Catalog,
    ) -> Result<engine::Acted, ActError>;
}

/// Whether `machine` has a tracker's configuration, as every command looks for it: one that does not read counts, so
/// the brief says why.
pub fn configured_on(machine: &Machine) -> bool {
    !matches!(
        TrackerConfigV1::load(
            machine.state_dir.as_deref(),
            machine.regia_home.as_deref(),
            machine.config_dir.as_deref(),
        ),
        Err(V1Error::Missing(_))
    )
}

/// This machine's: its folders as every command finds them, its gh as the crates resolve it, judged first by the check
/// of the confirmed programs. A smoke run's are the run's own folders and its fake gh.
#[cfg(not(test))]
pub struct MachineSetup;

#[cfg(not(test))]
impl SetupSource for MachineSetup {
    fn configured(&self) -> bool {
        configured_on(&Machine::detect())
    }

    fn machine(&self) -> Machine {
        Machine::detect()
    }

    fn read(&self, desk: Option<&DeskProject>, catalog: &Catalog) -> Read {
        if let Some(change) = unconfirmed_gh() {
            return Read::Unconfirmed(change);
        }
        Read::State(Box::new(engine::read_state(
            &Machine::detect(),
            desk,
            catalog,
        )))
    }

    fn act(
        &self,
        action: &Action,
        shown: &SetupState,
        catalog: &Catalog,
    ) -> Result<engine::Acted, ActError> {
        engine::act(action, shown, &Machine::detect(), catalog)
    }
}

/// What changed since the owner confirmed gh, when the check is on and would refuse it.
#[cfg(not(test))]
fn unconfirmed_gh() -> Option<Change> {
    use regia_exec::{Pin, Program};
    let gh = Pin::resolve(Program::Gh).ok()?;
    let held = confirmed::held()?;
    confirmed::judge(&held, &gh)
}

/// What a read keeps for the step after it.
#[derive(Clone)]
struct Held {
    state: SetupState,
    desk: Option<DeskProject>,
    /// The language the state was read in: applying uses its words, the base labels' and the dry run's.
    language: Language,
}

/// The setup, managed by Tauri.
pub struct Setup {
    source: Arc<dyn SetupSource>,
    held: Mutex<Option<Held>>,
    /// One step at a time.
    acting: Mutex<()>,
    /// In place of the system's window: a smoke run's, which says yes, or a test's.
    confirm: Option<Arc<dyn Confirm>>,
}

impl Setup {
    pub fn new(source: Arc<dyn SetupSource>) -> Setup {
        Setup {
            source,
            held: Mutex::new(None),
            acting: Mutex::new(()),
            confirm: None,
        }
    }

    /// The questions answered by `confirm` instead of the system's window.
    #[cfg(any(test, feature = "smoke"))]
    pub fn with_confirm(mut self, confirm: Arc<dyn Confirm>) -> Setup {
        self.confirm = Some(confirm);
        self
    }

    fn confirm_of<R: Runtime>(&self, app: &AppHandle<R>) -> Arc<dyn Confirm> {
        self.confirm
            .clone()
            .unwrap_or_else(|| Arc::new(Native { app: app.clone() }))
    }

    /// Whether this machine has a tracker's configuration.
    pub fn configured(&self) -> bool {
        self.source.configured()
    }

    /// Reads the state with `desk`, in `language`, keeps it, and gives its view.
    pub fn read(&self, desk: Option<DeskProject>, language: Language) -> SetupView {
        let catalog = Catalog::new(language);
        match self.source.read(desk.as_ref(), &catalog) {
            Read::State(state) => {
                let view = view_of(&state, desk.as_ref(), &self.source.machine(), &catalog);
                *self.lock() = Some(Held {
                    state: *state,
                    desk,
                    language,
                });
                view
            }
            Read::Unconfirmed(change) => {
                *self.lock() = None;
                unconfirmed_view(&change, desk.as_ref())
            }
        }
    }

    /// The desk project's id: the one the owner gave the setup, else the one the installed copies of the skill name, as
    /// it is.
    pub fn desk(&self) -> Option<String> {
        let given = self
            .lock()
            .as_ref()
            .and_then(|held| held.desk.as_ref().map(|desk| desk.as_str().to_owned()));
        given.or_else(|| engine::installed_desk(&self.source.machine()))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Held>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `step` from the state the last read kept: its writes listed in `confirm` first, then, on a yes, made; then
    /// the state read again, in `language`.
    ///
    /// # Errors
    ///
    /// No state was read before.
    pub fn run(
        &self,
        step: SetupStep,
        confirm: &dyn Confirm,
        language: Language,
    ) -> Result<SetupAnswer, String> {
        let _one = self.acting.lock().unwrap_or_else(PoisonError::into_inner);
        let words = Catalog::new(language);
        let Some(held) = self.lock().clone() else {
            return Err(words.message("setup-run-unread"));
        };
        let action = step.action();
        let machine = self.source.machine();
        let answer = |outcome, reason| SetupAnswer {
            outcome,
            reason,
            view: view_of(&held.state, held.desk.as_ref(), &machine, &words),
        };
        if action == Action::ApplyPlan && !held.state.can_apply() {
            return Ok(answer(SetupOutcome::Blocked, None));
        }
        let places = action.writes(&held.state, &machine);
        if places.is_empty() {
            return Ok(answer(SetupOutcome::Nothing, None));
        }
        let (title, text) = question(step, &places, &words);
        if !confirm.confirm(&title, &text) {
            return Ok(answer(SetupOutcome::Declined, None));
        }
        let read_in = Catalog::new(held.language);
        let (outcome, reason) = match self.source.act(&action, &held.state, &read_in) {
            Ok(_) => (SetupOutcome::Done, None),
            Err(ActError::Changed) => (SetupOutcome::Changed, None),
            Err(ActError::Blocked) => (SetupOutcome::Blocked, None),
            Err(ActError::Write { failure, writes }) => {
                let item = failed_item(&failure, writes.last().map(|(item, _)| item), &words);
                let said = engine::write_failure(&failure, &read_in);
                (
                    SetupOutcome::Failed,
                    Some(regia_core::text::normalize(&words.message_with(
                        "setup-run-write-failed",
                        "item",
                        &format!("{item}: {said}"),
                    ))),
                )
            }
            Err(ActError::Other(why)) => (
                SetupOutcome::Failed,
                Some(regia_core::text::normalize(&why)),
            ),
        };
        let view = self.read(held.desk, language);
        Ok(SetupAnswer {
            outcome,
            reason,
            view,
        })
    }
}

/// What a failed write was making, by the name the screens show: the skill, with the copy that could not be written, or
/// the item of the tracker's write that failed, the last one.
fn failed_item(failure: &WriteFailure, last: Option<&String>, words: &Catalog) -> String {
    match failure {
        WriteFailure::Skill { destination, .. } => {
            format!(
                "{}, {destination}",
                engine::item_name(Scope::Local, "", words)
            )
        }
        _ => last.map_or_else(String::new, |item| {
            engine::item_name(Scope::Tracker, item, words)
        }),
    }
}

/// The system's window before `step`: its title, and where it writes, a line each.
fn question(step: SetupStep, places: &[Place], words: &Catalog) -> (String, String) {
    let (title, intro) = match step {
        SetupStep::ApplyPlan => ("setup-confirm-apply-title", "setup-confirm-apply-intro"),
        SetupStep::GrantProbes => ("setup-confirm-grant-title", "setup-confirm-grant-intro"),
        SetupStep::RefuseProbes => ("setup-confirm-refuse-title", "setup-confirm-refuse-intro"),
    };
    let mut text = words.message(intro);
    for place in places {
        text.push('\n');
        text.push_str(&match place {
            Place::Tracker {
                owner,
                repo,
                writes,
            } => words.message_args(
                "setup-confirm-tracker",
                &[
                    ("repo", Arg::Text(&format!("{owner}/{repo}"))),
                    ("n", Arg::Number(writes.len() as u64)),
                ],
            ),
            Place::Folder(path) => {
                words.message_with("setup-confirm-folder", "path", &shown_path(path))
            }
            Place::File(path) => {
                words.message_with("setup-confirm-file", "path", &shown_path(path))
            }
        });
    }
    text.push('\n');
    text.push_str(&words.message("setup-confirm-after"));
    (words.message(title), text)
}

/// A path for the webview and the window: one line, normalized (threat model T19).
fn shown_path(path: &Path) -> String {
    crate::ipc::line(&engine::python_path(path))
}

fn item_view(item: &Item, catalog: &Catalog) -> SetupItemView {
    use regia_core::init::{Action as A, Outcome as O, Scope as S};
    SetupItemView {
        item: crate::ipc::line(&item.name),
        name: crate::ipc::line(&engine::item_name(item.scope, &item.name, catalog)),
        scope: match item.scope {
            S::Environment => ItemScope::Environment,
            S::Tracker => ItemScope::Tracker,
            S::Local => ItemScope::Local,
            S::Manual => ItemScope::Manual,
        },
        outcome: match item.outcome {
            O::Present => ItemOutcome::Present,
            O::Missing => ItemOutcome::Missing,
            O::Different => ItemOutcome::Different,
            O::Error => ItemOutcome::Error,
        },
        action: match item.action {
            A::None => ItemAction::None,
            A::Create => ItemAction::Create,
            A::Update => ItemAction::Update,
            A::Manual => ItemAction::Manual,
            A::Install => ItemAction::Install,
        },
        detail: regia_core::text::normalize(&engine::app_detail(&item.detail, catalog)),
    }
}

fn missing_view(missing: &Missing, catalog: &Catalog) -> SetupMissing {
    let said = |text: &str| regia_core::text::normalize(text);
    match missing {
        Missing::Unchecked(step) => SetupMissing::Unchecked {
            step: (*step).into(),
        },
        Missing::Program { program, why } => SetupMissing::Program {
            program: program.to_string(),
            why: said(why),
        },
        Missing::Plan(why) => SetupMissing::Plan { why: said(why) },
        Missing::Item(item) => SetupMissing::Item {
            item: item_view(item, catalog),
        },
        Missing::Login { login, owner } => SetupMissing::Login {
            login: crate::ipc::line(login),
            owner: crate::ipc::line(owner),
        },
        Missing::Configuration(why) => SetupMissing::Configuration { why: said(why) },
        Missing::LocalDifferent(path) => SetupMissing::LocalDifferent {
            path: shown_path(path),
        },
        Missing::LocalToWrite => SetupMissing::LocalToWrite,
        Missing::Settings(why) => SetupMissing::Settings { why: said(why) },
        Missing::Probes => SetupMissing::Probes,
        Missing::OtherTracker { configured } => SetupMissing::OtherTracker {
            configured: crate::ipc::line(configured),
        },
    }
}

/// Whether the skill misses the desk project's value: its item says it cannot be rendered without it.
fn needs_desk(items: &[Item]) -> bool {
    let no_desk = |error: &RenderError| matches!(error, RenderError::NoValue { name, .. } if name == "DESK_PROJECT");
    items.iter().any(|item| match &item.detail {
        Detail::SkillUnrenderable { error } => no_desk(error),
        Detail::SkillCopies {
            hint: SkillHint::Unrenderable(error),
            ..
        } => no_desk(error),
        _ => false,
    })
}

/// The view of `state`, read with `desk`, on `machine`, in `catalog`'s words.
fn view_of(
    state: &SetupState,
    desk: Option<&DeskProject>,
    machine: &Machine,
    catalog: &Catalog,
) -> SetupView {
    let items = state.plan.as_ref().map_or(&[][..], |plan| &plan.items[..]);
    let login = items.iter().find_map(|item| match &item.detail {
        Detail::GhSignedIn { login, .. }
        | Detail::GhScopesHidden { login }
        | Detail::GhScopesMissing { login, .. } => Some(crate::ipc::line(login)),
        _ => None,
    });
    let places = Action::ApplyPlan
        .writes(state, machine)
        .iter()
        .map(|place| match place {
            Place::Tracker {
                owner,
                repo,
                writes,
            } => SetupPlaceView::Tracker {
                repo: crate::ipc::line(&format!("{owner}/{repo}")),
                writes: u32::try_from(writes.len()).unwrap_or(u32::MAX),
            },
            Place::Folder(path) => SetupPlaceView::Folder {
                path: shown_path(path),
            },
            Place::File(path) => SetupPlaceView::File {
                path: shown_path(path),
            },
        })
        .collect();
    SetupView {
        steps: state
            .steps
            .iter()
            .map(|step| SetupStepView {
                id: step.id.into(),
                done: step.done,
                missing: step
                    .missing
                    .iter()
                    .map(|missing| missing_view(missing, catalog))
                    .collect(),
            })
            .collect(),
        login,
        tracker: state.plan.as_ref().map(|plan| SetupTrackerView {
            repo: crate::ipc::line(&format!(
                "{}/{}",
                plan.owner.as_deref().unwrap_or("?"),
                plan.repo
            )),
            project_title: crate::ipc::line(&plan.project_title),
        }),
        items: items.iter().map(|item| item_view(item, catalog)).collect(),
        writes: state
            .writes
            .iter()
            .map(|(item, _)| crate::ipc::line(item))
            .collect(),
        places,
        can_apply: state.can_apply(),
        probes: state.probes.map(|probes| match probes {
            ProbeConsent::Granted => ProbesAnswer::Granted,
            ProbeConsent::Refused => ProbesAnswer::Refused,
        }),
        desk: desk.map(|desk| desk.as_str().to_owned()),
        needs_desk: needs_desk(items),
        desk_unusable: match desk {
            Some(_) => None,
            None => engine::installed_desk(machine)
                .filter(|desk| DeskProject::parse(desk).is_err())
                .map(|desk| crate::ipc::line(&desk)),
        },
        board_url: board_of(machine),
    }
}

/// The board's page in the configuration every command reads on `machine`; none without one, or when it names none.
fn board_of(machine: &Machine) -> Option<String> {
    TrackerConfigV1::load(
        machine.state_dir.as_deref(),
        machine.regia_home.as_deref(),
        machine.config_dir.as_deref(),
    )
    .ok()?
    .project_url
    .map(|url| crate::ipc::address(&url))
}

/// The view while gh is not confirmed: the tools step says so, and nothing after it is checked.
fn unconfirmed_view(change: &Change, desk: Option<&DeskProject>) -> SetupView {
    let after_tools = |id| SetupStepView {
        id,
        done: false,
        missing: vec![SetupMissing::Unchecked {
            step: SetupStepName::Tools,
        }],
    };
    SetupView {
        steps: vec![
            SetupStepView {
                id: SetupStepName::Welcome,
                done: true,
                missing: Vec::new(),
            },
            SetupStepView {
                id: SetupStepName::Tools,
                done: false,
                missing: vec![SetupMissing::Unconfirmed {
                    change: ProgramChange::of(change),
                }],
            },
            after_tools(SetupStepName::Github),
            after_tools(SetupStepName::Tracker),
            after_tools(SetupStepName::Services),
            after_tools(SetupStepName::Finish),
        ],
        login: None,
        tracker: None,
        items: Vec::new(),
        writes: Vec::new(),
        places: Vec::new(),
        can_apply: false,
        probes: None,
        desk: desk.map(|desk| desk.as_str().to_owned()),
        needs_desk: false,
        desk_unusable: None,
        board_url: None,
    }
}

/// A desk project's id as the webview sends it: one a project can have.
fn checked_desk(text: &str, words: &Catalog) -> Result<DeskProject, String> {
    DeskProject::parse(text).map_err(|_| {
        words.message_args(
            "setup-desk-invalid",
            &[("max", Arg::Number(DeskProject::MAX as u64))],
        )
    })
}

/// The state of the setup on this machine (`get_setup_status`), with the desk project `desk` when the webview gives
/// one. Off the main thread: it waits for the owner's answer about the programs, then for gh.
#[tauri::command(async)]
pub fn get_setup_status(
    setup: State<'_, Setup>,
    store: State<'_, Store>,
    programs: State<'_, Programs>,
    desk: Option<String>,
) -> Result<SetupView, String> {
    let language = store.load().speaks();
    let desk = desk
        .map(|desk| checked_desk(&desk, &Catalog::new(language)))
        .transpose()?;
    // As the first brief: the question about the programs at start is answered first, at most ten minutes.
    programs.wait_settled(Duration::from_secs(600));
    Ok(setup.read(desk, language))
}

/// A step of the setup (`run_setup_step`): one value of a closed list, its writes confirmed in the system's window.
/// Off the main thread: the window waits for the owner, and the writes for gh.
#[tauri::command(async, rename_all = "snake_case")]
pub fn run_setup_step<R: Runtime>(
    app: AppHandle<R>,
    setup: State<'_, Setup>,
    store: State<'_, Store>,
    step_id: SetupStep,
) -> Result<SetupAnswer, String> {
    let confirm = setup.confirm_of(&app);
    setup.run(step_id, confirm.as_ref(), store.load().speaks())
}

#[cfg(test)]
pub mod tests;
