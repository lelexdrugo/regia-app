//! The app's controller and its console (#481, F38 of the dossier's plan): the resident controller on a thread of
//! the app, wired as `controller run` wires it, and the readers of what the controller leaves on this machine.
//!
//! - **The composition** is the command's (`regia-cli`'s `controller.rs`): [`Wiring::Live`] is `controller run`,
//!   [`Wiring::Dry`] is `controller run --launcher fake`, which starts nothing, resumes nothing and sends nothing. A
//!   test replaces the precheck, the registry's folders, the clock and the wait ([`ResidentSpec`]); nothing else.
//! - **The readers** turn the controller's files into typed values: the log's rounds ([`rounds`]), the warnings of
//!   its state file as the brief has them ([`controller_warnings`], the prototype's `avvisi_controller`), the steps
//!   registry ([`steps`]), the locks ([`locks`]), the budget ([`budget`]) and the dossiers' state ([`dossier`]).
//! - **The format's words are data.** They come from the controller's own format files, read here as they are, so
//!   these sources name none of them; a reader gives the format's English name of each word ([`Word`]), which the
//!   console says through its catalog, and the word itself for the details.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use regia_agents::{
    ChatHost, Cli, DryMessenger, Env, Https, LaunchSurface, Messenger, NoChatHost, Policy, Role,
    SurfaceKind, UsageProbes, chat_host, messenger,
};
use regia_controller::engine::native::{
    NativePrecheck, Processes, TrackerFolders, new_record, random_id,
};
use regia_controller::engine::{LaunchedStep, Options, StepReceipt};
use regia_controller::resident::{Config, HostPorts, Resident, StopSleep};
use regia_controller::resume::{
    CliResumer, DryResumer, Resume, Resumer, Settings as ResumeSettings, app_sender, release,
    releases,
};
use regia_controller::schedule::{
    ChatAgent, ChatSurface, Maintenance, Operations, Source, StoreSchedule, chat_surface_kind,
};
use regia_core::time;
use regia_core::{Registry, Status, Tracker, TrackerBinding, TrackerConfigV1};
use regia_git::{DossierProject, WarningsRequest, dossier_warnings, uncommitted_files};
use regia_github::GhTracker;
use regia_identity::{config_dir, state_dir};
pub use regia_store::Store;
use regia_store::{CursorName, LockStatus, MIN_INTERVAL_S, ProjectId, SystemClock};
use serde_json::{Map, Value, json};
use toml::Table;

pub use regia_agents::{ProbeConsent, Settings as AgentSettings};
pub use regia_controller::engine::{Folders, Precheck, PrecheckRun};
pub use regia_controller::resident::{Console, Exit, Notice, Sleep};
pub use regia_git::{Problem, Uncommitted, Warning};
pub use regia_store::{ManualClock, Reading, UsageStatus, WallTime, Window};

use crate::dossier_dir;

// ---------------------------------------------------------------------------------------------------------------
// The format's words.

/// The controller's four format files, as its crate reads them.
struct Format {
    controller: Table,
    precheck: Table,
    operations: Table,
    resume: Table,
}

fn format() -> &'static Format {
    static FORMAT: OnceLock<Format> = OnceLock::new();
    FORMAT.get_or_init(|| Format {
        controller: parse(include_str!(
            "../../regia-controller/formats/controller_v1.toml"
        )),
        precheck: parse(include_str!(
            "../../regia-controller/formats/precheck_v1.toml"
        )),
        operations: parse(include_str!(
            "../../regia-controller/formats/operations_v1.toml"
        )),
        resume: parse(include_str!(
            "../../regia-controller/formats/resume_v1.toml"
        )),
    })
}

/// A format that does not read is an empty one: every word reads as absent, and the console shows the raw lines.
fn parse(text: &str) -> Table {
    text.parse::<Table>().unwrap_or_default()
}

/// The value at `path`, the tables' names joined by dots.
fn at<'a>(table: &'a Table, path: &str) -> Option<&'a toml::Value> {
    let mut parts = path.split('.');
    let first = table.get(parts.next()?)?;
    parts.try_fold(first, |value, part| value.as_table()?.get(part))
}

/// A word no file of the controller holds: what a path the format lacks reads as, so its field reads as absent.
const ABSENT: &str = "\u{0}";

/// The word at `path`, or [`ABSENT`].
fn word<'a>(table: &'a Table, path: &str) -> &'a str {
    at(table, path)
        .and_then(toml::Value::as_str)
        .unwrap_or(ABSENT)
}

fn number(table: &Table, path: &str) -> Option<f64> {
    at(table, path).and_then(|value| {
        value
            .as_float()
            .or_else(|| value.as_integer().map(|n| n as f64))
    })
}

/// The format's own name of `found` among the words of the table at `path`.
fn name_in(table: &Table, path: &str, found: &str) -> Option<String> {
    let words = at(table, path)?.as_table()?;
    words
        .iter()
        .find(|(_, value)| value.as_str() == Some(found))
        .map(|(name, _)| name.clone())
}

/// A word of the controller's files: the format's English name of it, when the format knows it, and the word as
/// written. The console says the name through its catalog and shows the word only in the details.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Word {
    pub name: Option<String>,
    pub word: String,
}

impl Word {
    fn of(name: Option<String>, word: &str) -> Word {
        Word {
            name,
            word: word.to_owned(),
        }
    }
}

fn controller(path: &str) -> &'static str {
    word(&format().controller, path)
}

/// The decision of a round: the tick's, or the resume's, which ends a round before the precheck.
fn decision(found: &str) -> Word {
    let f = format();
    let name = name_in(&f.controller, "decisions", found)
        .or_else(|| name_in(&f.resume, "decisions", found));
    Word::of(name, found)
}

/// The precheck's outcome, by its word, and the name of its table.
fn outcome(found: &str) -> Word {
    let outcomes = at(&format().precheck, "outcomes").and_then(toml::Value::as_table);
    let name = outcomes.and_then(|outcomes| {
        outcomes
            .iter()
            .find(|(_, table)| at_value(table, "word") == Some(found))
            .map(|(name, _)| name.clone())
    });
    Word::of(name, found)
}

fn at_value<'a>(value: &'a toml::Value, key: &str) -> Option<&'a str> {
    value.as_table()?.get(key)?.as_str()
}

/// A reason of the precheck: among the reasons of its outcome when the outcome is known, else among all of them.
/// Its name is `<outcome>.<reason>`, so two outcomes' reasons never meet.
fn reason(outcome: &Word, found: &str) -> Word {
    let outcomes = at(&format().precheck, "outcomes").and_then(toml::Value::as_table);
    let name = outcomes.and_then(|outcomes| {
        outcomes
            .iter()
            .filter(|(name, _)| {
                outcome
                    .name
                    .as_deref()
                    .is_none_or(|known| known == name.as_str())
            })
            .find_map(|(name, table)| {
                let reasons = table.as_table()?.get("reasons")?.as_table()?;
                reasons
                    .iter()
                    .find(|(_, word)| word.as_str() == Some(found))
                    .map(|(reason, _)| format!("{name}.{reason}"))
            })
    });
    Word::of(name, found)
}

// ---------------------------------------------------------------------------------------------------------------
// The composition.

/// How the app's resident starts its steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wiring {
    /// On the agents' surfaces, as `controller run` starts them.
    Live,
    /// On nothing: `controller run --launcher fake`. Nothing is resumed and no message is sent.
    Dry,
}

/// What the app's resident runs on. The parts a test replaces are `None` on the machine.
pub struct ResidentSpec {
    /// The state folder: the database, the log and the state file.
    pub folder: PathBuf,
    pub wiring: Wiring,
    /// The rounds before it exits: 0 for ever, 1 for a single round.
    pub rounds: u64,
    /// The flag that asks it to stop, looked at during the wait.
    pub stop: Arc<AtomicBool>,
    /// Where its notices go.
    pub console: Arc<dyn Console>,
    /// The regia's home, whose configuration has the scheduled operations; `None` runs none.
    pub home: Option<PathBuf>,
    pub precheck: Option<Arc<dyn Precheck>>,
    pub folders: Option<Arc<dyn Folders>>,
    /// A clock that moves only when told, for the store and the ticks alike.
    pub clock: Option<ManualClock>,
    pub sleep: Option<Arc<dyn Sleep>>,
    /// Seconds between two rounds; `None` is the format's.
    pub interval_s: Option<f64>,
}

impl ResidentSpec {
    /// The machine's: the regia's home of this process, its precheck, its clock and the wait the flag cuts short.
    #[must_use]
    pub fn new(
        folder: PathBuf,
        wiring: Wiring,
        stop: Arc<AtomicBool>,
        console: Arc<dyn Console>,
    ) -> ResidentSpec {
        ResidentSpec {
            folder,
            wiring,
            rounds: 0,
            stop,
            console,
            home: dossier_dir(),
            precheck: None,
            folders: None,
            clock: None,
            sleep: None,
            interval_s: None,
        }
    }
}

/// The state folder of this machine, as every command finds it: the environment's, or the platform's.
///
/// # Errors
///
/// A system with no such folder, or one the store refuses, as inside the temporary folder.
pub fn state_folder() -> Result<PathBuf, String> {
    regia_store::default_folder().map_err(|error| error.to_string())
}

// The agents' settings as every command reads them: the reading of the composition root (`crate::agents`), under the
// name the app's controller and console call.
pub use crate::agents::agent_settings;

/// The agent of a step: its service, and the model and the effort it starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepAgent {
    pub service: String,
    pub model: Option<String>,
    pub effort: Option<String>,
}

impl StepAgent {
    fn of(options: &Options) -> StepAgent {
        StepAgent {
            service: options.service.id().to_owned(),
            model: options
                .model
                .as_ref()
                .map(|model| model.as_str().to_owned()),
            effort: options.effort.map(|effort| effort.as_str().to_owned()),
        }
    }
}

/// The agent of a step under `settings`, as the policy assigns the `replanning` role: the one a resident made with
/// them would start.
///
/// # Errors
///
/// A policy the settings make invalid.
pub fn step_agent(settings: AgentSettings) -> Result<StepAgent, String> {
    let policy = Policy::new(settings).map_err(|error| error.to_string())?;
    let options = Config::new(PathBuf::new())
        .options
        .assigned(&policy.assign(Role::Replanning, None));
    Ok(StepAgent::of(&options))
}

/// The agent `resident` starts its steps with, from the options its ticks run on: they are set when it is made, so
/// settings changed later do not change it (#954).
#[must_use]
pub fn resident_agent(resident: &Resident) -> StepAgent {
    StepAgent::of(&resident.config().options)
}

/// The flag each service's workers start with, as `regia-exec` builds their command lines: the permission mode the
/// controller's first start shows in plain words (D1 of the threat model). A test checks them against `regia-exec`.
pub const WORKER_PERMISSIONS: [(&str, &str); 2] = [
    ("claude", "--dangerously-skip-permissions"),
    ("codex", "--dangerously-bypass-approvals-and-sandbox"),
];

fn surface_of(kind: SurfaceKind, env: &Env) -> Arc<dyn LaunchSurface + Send + Sync> {
    Arc::from(regia_agents::surface(kind, env.clone()))
}

/// The command's rule: a scheduled chat opens on nothing with `Dry`, and on the format's surface otherwise.
fn chat_kind(kind: SurfaceKind) -> Option<SurfaceKind> {
    match kind {
        SurfaceKind::Dry => Some(SurfaceKind::Dry),
        SurfaceKind::Cli => None,
        _ => chat_surface_kind(),
    }
}

/// The resident of `spec`, with the hooks of `controller run`: the resume of the sessions the usage limit stopped,
/// then the scheduled operations. It reads and writes nothing until it runs.
///
/// # Errors
///
/// A policy the settings make invalid, or a state folder the store refuses.
pub fn resident(spec: ResidentSpec, settings: AgentSettings) -> Result<Resident, String> {
    let consent = settings.probe_consent();
    let policy = Policy::new(settings).map_err(|error| error.to_string())?;
    let folder = spec.folder.clone();
    let mut config = Config::new(folder.clone());
    config.rounds = spec.rounds;
    config.interval_s = spec.interval_s.unwrap_or(config.interval_s);
    config.options = config
        .options
        .clone()
        .assigned(&policy.assign(Role::Replanning, None));
    let dry = spec.wiring == Wiring::Dry;
    let env = Env::of_this_process();
    let kind = if dry {
        SurfaceKind::Dry
    } else {
        SurfaceKind::Auto
    };
    let chat = chat_kind(kind).map_or(ChatSurface::None, |chat| {
        ChatSurface::Open(surface_of(chat, &env))
    });
    let token_expiry: Option<Arc<dyn Fn() -> Option<String> + Send + Sync>> = (!dry).then(|| {
        let env = env.clone();
        Arc::new(move || UsageProbes::new(consent, env.clone(), Https::new()).claude_token_expiry())
            as Arc<dyn Fn() -> Option<String> + Send + Sync>
    });
    let store = Store::at(&folder).map_err(|error| error.to_string())?;
    let (store, clock): (Store, Arc<dyn regia_store::Clock>) = match &spec.clock {
        Some(clock) => (store.with_clock(clock.clone()), Arc::new(clock.clone())),
        None => (store, Arc::new(SystemClock)),
    };
    let sleep = spec
        .sleep
        .unwrap_or_else(|| Arc::new(StopSleep::new(Arc::clone(&spec.stop))));
    let precheck = spec.precheck.unwrap_or_else(|| {
        Arc::new(NativePrecheck {
            fixed: None,
            folder: Some(folder.clone()),
        })
    });
    let folders = spec.folders.unwrap_or_else(|| {
        Arc::new(TrackerFolders {
            folder: Some(folder.clone()),
        })
    });
    let agent = ChatAgent {
        service: config.options.service,
        model: config.options.model.clone(),
        effort: config.options.effort,
    };
    let ports = HostPorts {
        store: store.clone(),
        clock,
        sleep,
        precheck,
        folders,
        liveness: Arc::new(Processes::new()),
        surface: surface_of(kind, &env),
        ids: Arc::new(random_id),
        consent,
        token_expiry,
        console: spec.console,
        stop: spec.stop,
    };
    let pid = config.pid;
    let resident = Resident::new(config, ports)
        .with_before_precheck(Box::new(resume_of(&folder, &env, dry, pid)));
    let state = Arc::new(StoreSchedule::new(store, resident.holder().clone()));
    let source = Source::of_home(spec.home.as_deref());
    let maintenance = if dry {
        Maintenance::live(&folder).always_dry()
    } else {
        Maintenance::live(&folder)
    };
    let chronicler =
        crate::chronicler_of(&policy, surface_of(kind, &env), &folder, None, Vec::new());
    let operations = Operations::new(source, state, chat)
        .with_home(spec.home)
        .with_agent(agent)
        .with_maintenance(maintenance)
        .with_chronicler(chronicler);
    Ok(resident.with_before_precheck(Box::new(operations)))
}

/// The command's resume, with the opt-in file beside the state and the app's own label for its messages.
fn resume_of(folder: &Path, env: &Env, dry: bool, pid: u32) -> Resume {
    let (resumer, host, messenger): (Arc<dyn Resumer>, Arc<dyn ChatHost>, Arc<dyn Messenger>) =
        if dry {
            (
                Arc::new(DryResumer),
                Arc::new(NoChatHost),
                Arc::new(DryMessenger),
            )
        } else {
            (
                Arc::new(CliResumer::new(
                    Cli::new(env.clone()).with_state(folder.to_path_buf()),
                )),
                Arc::from(chat_host()),
                Arc::from(messenger()),
            )
        };
    let settings = ResumeSettings {
        opt_in: None,
        only_project: false,
        sender: Some(app_sender()),
    };
    Resume::new(folder, env.clone(), resumer, host)
        .with_settings(settings)
        .with_messenger(messenger)
        .with_pid(pid)
}

// ---------------------------------------------------------------------------------------------------------------
// The log.

/// What a line of the log is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundKind {
    /// A round of the tick, whatever it decided.
    Tick,
    /// A round that failed; the next one ran as usual.
    Failed,
    /// The machine was suspended, and a round ran at once.
    Wakeup,
}

/// What the precheck said in a round.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrecheckSeen {
    pub exit: Option<i64>,
    pub outcome: Option<Word>,
    pub reason: Option<Word>,
    pub error: Option<String>,
}

/// A project the round looked at, and what it did with it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProjectSeen {
    pub project: String,
    pub outcome: Option<Word>,
    pub reason: Option<Word>,
    pub action: Option<Word>,
    pub error: Option<String>,
}

/// A step the round launched, with its agent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LaunchSeen {
    pub project: Option<String>,
    pub adapter: Option<String>,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// A line of the log, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Round {
    pub kind: RoundKind,
    pub t: Option<String>,
    pub round: Option<i64>,
    pub decision: Option<Word>,
    pub precheck: Option<PrecheckSeen>,
    pub projects: Vec<ProjectSeen>,
    pub launched: Vec<LaunchSeen>,
    /// A failed round's error, as the log keeps it.
    pub error: Option<String>,
    /// The budget nobody could read reached the alarm at this round.
    pub budget_alarm: bool,
    /// The line as written, for the details.
    pub line: String,
}

fn text(object: &Map<String, Value>, key: &str) -> Option<String> {
    match object.get(key)? {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// A line of the log as a round; `None` for a line that is not one: the registry's, or one that does not read.
fn round_of(line: &str) -> Option<Round> {
    let object = serde_json::from_str::<Value>(line)
        .ok()?
        .as_object()?
        .clone();
    let found = text(&object, controller("record.decision"));
    let kind = match found.as_deref() {
        Some(word) if word == controller("resident.line.tick_failed") => RoundKind::Failed,
        Some(word) if word == controller("resident.line.wakeup") => RoundKind::Wakeup,
        Some(word) if word == controller("registry.drop_decision") => return None,
        _ => RoundKind::Tick,
    };
    let decision = match kind {
        RoundKind::Tick => found.as_deref().map(decision),
        RoundKind::Failed | RoundKind::Wakeup => None,
    };
    let precheck = object
        .get(controller("record.precheck"))
        .and_then(Value::as_object)
        .map(|seen| {
            let outcome =
                text(seen, controller("record.precheck_keys.outcome")).map(|found| outcome(&found));
            let reason = text(seen, controller("record.precheck_keys.reason"))
                .map(|found| reason(outcome.as_ref().unwrap_or(&Word::default()), &found));
            PrecheckSeen {
                exit: seen
                    .get(controller("record.precheck_keys.exit"))
                    .and_then(Value::as_i64),
                outcome,
                reason,
                error: text(seen, controller("record.precheck_keys.error")),
            }
        });
    let rows = object
        .get(controller("record.projects"))
        .and_then(Value::as_array);
    let projects = rows.map_or_else(Vec::new, |rows| {
        rows.iter()
            .filter_map(Value::as_object)
            .map(project_seen)
            .collect()
    });
    let launches = object
        .get(controller("record.launched"))
        .and_then(Value::as_array);
    let launched = launches.map_or_else(Vec::new, |launches| {
        launches
            .iter()
            .filter_map(Value::as_object)
            .map(launch_seen)
            .collect()
    });
    let error = match kind {
        RoundKind::Failed => text(&object, controller("resident.line.error")),
        _ => None,
    };
    let alarm = controller("budget.alarm");
    let budget_alarm = object
        .get(controller("record.budget"))
        .and_then(|budget| budget.get(alarm))
        == Some(&Value::Bool(true));
    Some(Round {
        kind,
        t: text(&object, controller("record.t")),
        round: object
            .get(controller("record.round"))
            .and_then(Value::as_i64),
        decision,
        precheck,
        projects,
        launched,
        error,
        budget_alarm,
        line: line.to_owned(),
    })
}

fn project_seen(row: &Map<String, Value>) -> ProjectSeen {
    let outcome = text(row, controller("row.outcome")).map(|found| outcome(&found));
    let reason = text(row, controller("row.reason"))
        .map(|found| reason(outcome.as_ref().unwrap_or(&Word::default()), &found));
    let action = text(row, controller("row.action"))
        .map(|found| Word::of(name_in(&format().controller, "actions", &found), &found));
    ProjectSeen {
        project: text(row, controller("row.project")).unwrap_or_default(),
        outcome,
        reason,
        action,
        error: text(row, controller("row.error")),
    }
}

fn launch_seen(launch: &Map<String, Value>) -> LaunchSeen {
    LaunchSeen {
        project: text(launch, controller("launched.project")),
        adapter: text(launch, controller("launched.adapter")),
        agent: text(launch, controller("launched.agent")),
        model: text(launch, controller("launched.model")),
        effort: text(launch, controller("launched.effort")),
    }
}

/// The log's last `limit` rounds, oldest first, from the log and the copies it moved aside, as many as it takes.
/// The order is the log's: the order the rounds ran in.
#[must_use]
pub fn rounds(folder: &Path, limit: usize) -> Vec<Round> {
    let log = controller("resident.log");
    let copies = number(&format().controller, "resident.log_copies").unwrap_or(0.0) as u32;
    let files = std::iter::once(folder.join(log))
        .chain((1..=copies).map(|n| folder.join(format!("{log}.{n}"))));
    let mut newest_first: Vec<Round> = Vec::new();
    for file in files {
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        newest_first.extend(content.lines().rev().filter_map(round_of));
        if newest_first.len() >= limit {
            break;
        }
    }
    newest_first.truncate(limit);
    newest_first.reverse();
    newest_first
}

// ---------------------------------------------------------------------------------------------------------------
// The state file: what the controller left for the owner, as the brief says it.

/// The budget nobody could read for `rounds` rounds: nothing starts by itself until it is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownBudget {
    pub rounds: u64,
    pub since: Option<String>,
    pub reason: Option<String>,
}

/// An operation of today the controller could not open by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToOpen {
    pub name: String,
    pub folder: Option<String>,
    pub prompt: Option<String>,
    pub reason: Option<String>,
}

/// A scheduled chat of today that did not open, because the one before is still open: the day is spent, and closing
/// that one does not open today's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldByPrevious {
    pub name: String,
    pub open_since: Option<String>,
}

/// A stopped session the controller will not resume by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToResume {
    pub project: Option<String>,
    pub session: Option<String>,
    pub resumes: Option<String>,
    pub how: Option<String>,
    pub reason: Option<String>,
}

/// The prototype's `avvisi_controller`: what the resident left for the owner, and how old it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerWarnings {
    pub last_round: Option<String>,
    /// The last round is older than three intervals: a controller stopped since then.
    pub stale: bool,
    pub budget: Option<UnknownBudget>,
    pub to_open: Vec<ToOpen>,
    pub held_by_previous: Vec<HeldByPrevious>,
    pub to_resume: Vec<ToResume>,
}

/// The scheduled chats of `today` held by the one before, in the state file `text`: each one's name and its entry, in
/// the file's order.
fn held_today(text: Option<&str>, today: &Value) -> Vec<(String, Map<String, Value>)> {
    let f = format();
    let day = word(&f.operations, "entry.day");
    let outcome = word(&f.operations, "entry.outcome");
    let held = Value::String(word(&f.operations, "outcomes.previous_open").to_owned());
    text.map(|text| entries_in_order(text, controller("status.operations")))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(name, entry)| Some((name, entry.as_object()?.clone())))
        .filter(|(_, entry)| entry.get(day) == Some(today) && entry.get(outcome) == Some(&held))
        .collect()
}

fn read_json(path: &Path) -> Option<Map<String, Value>> {
    serde_json::from_str::<Value>(&fs::read_to_string(path).ok()?)
        .ok()?
        .as_object()
        .cloned()
}

/// What the state file and the sessions to resume say to the owner at `now`, the prototype's rules: the alarm of
/// the unknown budget only once raised, the operations to open of `today` only, the scheduled chats of `today` held by
/// the one before, every session to resume. `None` when there is nothing to say, or nothing to read.
#[must_use]
pub fn controller_warnings(folder: &Path, now: &jiff::Zoned) -> Option<ControllerWarnings> {
    let file = folder.join(controller("resident.status"));
    let status = read_json(&file).unwrap_or_default();
    let last_round = text(&status, controller("status.last_round"));
    let interval = status
        .get(controller("status.interval"))
        .and_then(Value::as_f64)
        .unwrap_or(900.0);
    let stale = last_round
        .as_deref()
        .and_then(|t| time::rfc3339(&t.replace('Z', "+00:00")))
        .is_some_and(|last| {
            let since = now.timestamp().duration_since(last.timestamp());
            since.as_millis() as f64 / 1000.0 > 3.0 * interval
        });
    let unknown = status
        .get(controller("status.unknown_budget"))
        .and_then(Value::as_object);
    let raised = |budget: &&Map<String, Value>| {
        budget
            .get(controller("budget.alarm"))
            .and_then(Value::as_bool)
            == Some(true)
    };
    let budget = unknown.filter(raised).map(|budget| UnknownBudget {
        rounds: budget
            .get(controller("budget.rounds"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
        since: text(budget, controller("budget.since")),
        reason: text(budget, controller("budget.reason")),
    });
    let today = now.date().to_string();
    let open = |path: &str| word(&format().operations, path).to_owned();
    let entries = status
        .get(controller("status.to_open"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let to_open = entries
        .iter()
        .filter_map(Value::as_object)
        .filter(|entry| text(entry, &open("to_open.day")).as_deref() == Some(today.as_str()))
        .map(|entry| ToOpen {
            name: text(entry, &open("to_open.name")).unwrap_or_default(),
            folder: text(entry, &open("to_open.folder")),
            prompt: text(entry, &open("to_open.prompt")),
            reason: text(entry, &open("to_open.reason")),
        })
        .collect();
    let open_since = word(&format().operations, "entry.open_since");
    let text_of_file = fs::read_to_string(&file).ok();
    let held_by_previous = held_today(text_of_file.as_deref(), &Value::String(today))
        .into_iter()
        .map(|(name, entry)| HeldByPrevious {
            name,
            open_since: text(&entry, open_since),
        })
        .collect();
    let resume = |path: &str| word(&format().resume, path).to_owned();
    let to_resume = listed_to_resume(folder)
        .iter()
        .map(|entry| ToResume {
            project: text(entry, &resume("to_resume.project")),
            session: text(entry, &resume("to_resume.session")),
            resumes: text(entry, &resume("to_resume.resets")),
            how: text(entry, &resume("to_resume.how")),
            reason: text(entry, &resume("to_resume.reason")),
        })
        .collect();
    let warnings = ControllerWarnings {
        last_round,
        stale,
        budget,
        to_open,
        held_by_previous,
        to_resume,
    };
    let any = warnings.budget.is_some()
        || !warnings.to_open.is_empty()
        || !warnings.held_by_previous.is_empty()
        || !warnings.to_resume.is_empty();
    any.then_some(warnings)
}

// ---------------------------------------------------------------------------------------------------------------
// The sessions to resume by hand, and the ones the owner lets go (#992).

/// The sessions to resume by hand, as the last round listed them: each entry with the controller's own keys.
fn listed_to_resume(folder: &Path) -> Vec<Map<String, Value>> {
    let r = |path: &str| word(&format().resume, path);
    let sessions = read_json(&folder.join(r("files.to_resume")))
        .and_then(|mut file| file.remove(r("to_resume.sessions")));
    let Some(Value::Array(entries)) = sessions else {
        return Vec::new();
    };
    entries
        .into_iter()
        .filter_map(|entry| match entry {
            Value::Object(entry) => Some(entry),
            _ => None,
        })
        .collect()
}

/// The sessions of that list the owner let go, by the id the list shows: the ones a release that waits names, whoever
/// wrote it. They stay in the list until the next round, which closes them for their limit and stops waiting for them.
/// The releases' folder says it, so it holds whatever happens to the app meanwhile.
#[must_use]
pub fn released(folder: &Path) -> Vec<String> {
    let r = |path: &str| word(&format().resume, path);
    let named: BTreeSet<String> = releases(folder)
        .iter()
        .filter_map(|(_, release)| text(release, r("release.session")))
        .collect();
    if named.is_empty() {
        return Vec::new();
    }
    let every = named.contains(r("release.all"));
    listed_to_resume(folder)
        .iter()
        .filter_map(|entry| {
            let session = text(entry, r("to_resume.session"))?;
            let chat = text(entry, r("to_resume.surface_session"));
            let project = text(entry, r("to_resume.project")).unwrap_or_default();
            let gone = every
                || named.contains(&session)
                || named.contains(&format!("{project}/{session}"))
                || chat.is_some_and(|chat| named.contains(&chat));
            gone.then_some(session)
        })
        .collect()
}

/// Why a session was not let go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotReleased {
    /// It is not one of the sessions to resume by hand: nothing was written.
    NotListed,
    /// The release could not be written: why, as the system says it.
    NotWritten(String),
}

/// The owner won't resume `session`: writes its release, which the controller applies at its next round
/// ([`regia_controller::resume::release`]). Only for a session that is to resume by hand now, by the id the list shows:
/// never for an empty text, nor for the format's word for every session, whatever the list says. The session's project.
///
/// # Errors
///
/// A session that is not in the list, or a release that could not be written.
pub fn release_session(
    folder: &Path,
    session: &str,
    now: &jiff::Zoned,
) -> Result<Option<String>, NotReleased> {
    let r = |path: &str| word(&format().resume, path);
    let entry = listed_to_resume(folder)
        .into_iter()
        .find(|entry| text(entry, r("to_resume.session")).as_deref() == Some(session))
        .filter(|_| session != r("release.all"))
        .ok_or(NotReleased::NotListed)?;
    let at = now.timestamp().as_microsecond() as f64 / 1e6;
    release(folder, session, at).map_err(|error| NotReleased::NotWritten(error.to_string()))?;
    Ok(text(&entry, r("to_resume.project")))
}

// ---------------------------------------------------------------------------------------------------------------
// The brief's section of the controller (#450).

/// The keys of an operation to open, by the contract's name and the format's path of the controller's word.
const TO_OPEN_KEYS: [(&str, &str); 7] = [
    ("name", "to_open.name"),
    ("day", "to_open.day"),
    ("outcome", "to_open.outcome"),
    ("folder", "to_open.folder"),
    ("prompt", "to_open.prompt"),
    ("reason", "to_open.reason"),
    ("attempts", "to_open.attempts"),
];

/// The keys of a session to resume: the contract renames five of the controller's (`docs/contract`, #625).
const TO_RESUME_KEYS: [(&str, &str); 12] = [
    ("project", "to_resume.project"),
    ("session", "to_resume.session"),
    ("resumes", "to_resume.resets"),
    ("how", "to_resume.how"),
    ("host_command", "to_resume.command"),
    ("reason", "to_resume.reason"),
    ("folder", "to_resume.folder"),
    ("origin", "to_resume.origin"),
    ("surface", "to_resume.adapter"),
    ("service", "to_resume.agent"),
    ("host_session", "to_resume.surface_session"),
    ("transcript", "to_resume.transcript"),
];

/// The keys of the unknown budget.
const BUDGET_KEYS: [(&str, &str); 4] = [
    ("rounds", "budget.rounds"),
    ("since", "budget.since"),
    ("reason", "budget.reason"),
    ("alarm", "budget.alarm"),
];

/// Python's truth of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|x| x != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(object) => !object.is_empty(),
    }
}

/// The prototype's `float(value or 900)`: the interval in seconds, `None` where Python's `float` fails.
fn interval_s(value: Option<&Value>) -> Option<f64> {
    match value.filter(|value| truthy(value)) {
        None => Some(900.0),
        Some(Value::Bool(_)) => Some(1.0),
        Some(Value::Number(number)) => number.as_f64(),
        Some(Value::String(text)) => text.trim().parse().ok(),
        Some(_) => None,
    }
}

/// Python's `datetime.fromisoformat` of an instant with `Z` read as `+00:00`: `None` for a value that does not read,
/// and for one without an offset, which Python cannot compare with the aware instant of now.
fn aware_instant(value: &Value) -> Option<Timestamp> {
    let text = value.as_str()?.replace('Z', "+00:00");
    time::rfc3339(&text).map(|at| at.timestamp()).or_else(|| {
        [
            "%Y-%m-%dT%H:%M:%S%.f%:z",
            "%Y-%m-%d %H:%M:%S%.f%:z",
            "%Y-%m-%dT%H:%M%:z",
            "%Y-%m-%d %H:%M%:z",
        ]
        .iter()
        .find_map(|form| time::instant(&text, form))
    })
}

/// `entry` with the contract's names of the keys `keys` knows, from the words of `table`; a key it does not know is
/// left out, as the facade table refuses it.
fn renamed(entry: &Map<String, Value>, table: &Table, keys: &[(&str, &str)]) -> Map<String, Value> {
    keys.iter()
        .filter_map(|(name, path)| {
            entry
                .get(word(table, path))
                .map(|value| ((*name).to_owned(), value.clone()))
        })
        .collect()
}

/// The entries of the object at `key` of the JSON object `text`, in the file's order, which a map does not keep; the
/// last of a key written twice wins, as in Python. Empty when the value is not an object.
fn entries_in_order(text: &str, key: &str) -> Vec<(String, Value)> {
    use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, Visitor};

    struct Entries;
    impl<'de> Visitor<'de> for Entries {
        type Value = Vec<(String, Value)>;
        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("any value")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut out: Vec<(String, Value)> = Vec::new();
            while let Some((name, value)) = map.next_entry::<String, Value>()? {
                out.retain(|(known, _)| *known != name);
                out.push((name, value));
            }
            Ok(out)
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            while seq.next_element::<IgnoredAny>()?.is_some() {}
            Ok(Vec::new())
        }
        fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }
        fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }
        fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }
        fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }
        fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }
        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }
    }
    impl<'de> DeserializeSeed<'de> for Entries {
        type Value = Vec<(String, Value)>;
        fn deserialize<D: Deserializer<'de>>(
            self,
            deserializer: D,
        ) -> Result<Self::Value, D::Error> {
            deserializer.deserialize_any(self)
        }
    }

    struct Top<'k>(&'k str);
    impl<'de> Visitor<'de> for Top<'_> {
        type Value = Vec<(String, Value)>;
        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("an object")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut found = Vec::new();
            while let Some(name) = map.next_key::<String>()? {
                if name == self.0 {
                    found = map.next_value_seed(Entries)?;
                } else {
                    map.next_value::<IgnoredAny>()?;
                }
            }
            Ok(found)
        }
    }

    let mut deserializer = serde_json::Deserializer::from_str(text);
    serde::Deserializer::deserialize_map(&mut deserializer, Top(key)).unwrap_or_default()
}

/// The brief's section of the controller at `now`, the prototype's `avvisi_controller`, from the state file and the
/// sessions to resume in `folder`, the prototype's runtime: the unknown budget once its alarm is raised (raised as
/// Python reads it, any true value), the operations to open of `today`, the scheduled chats of `today` held by the
/// one before, and every session to resume. Each entry keeps the controller's keys the contract knows, by the
/// contract's names. `None` when there is nothing to say, or nothing to read: the brief never fails for it.
#[must_use]
pub fn brief_controller(
    folder: &Path,
    now: &jiff::Zoned,
    today: jiff::civil::Date,
) -> Option<regia_core::ControllerWarnings> {
    let f = format();
    let text = fs::read_to_string(folder.join(controller("resident.status"))).ok();
    let status = text
        .as_deref()
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();
    let today = Value::String(today.to_string());
    let last_round = status
        .get(controller("status.last_round"))
        .cloned()
        .unwrap_or(Value::Null);
    let stale = match (
        aware_instant(&last_round),
        interval_s(status.get(controller("status.interval"))),
    ) {
        (Some(last), Some(interval)) => {
            let since = now.timestamp().duration_since(last);
            since.as_micros() as f64 / 1e6 > 3.0 * interval
        }
        _ => false,
    };
    let budget = status
        .get(controller("status.unknown_budget"))
        .and_then(Value::as_object)
        .filter(|budget| budget.get(controller("budget.alarm")).is_some_and(truthy))
        .map(|budget| renamed(budget, &f.controller, &BUDGET_KEYS));
    let day = word(&f.operations, "to_open.day");
    let to_open: Vec<Map<String, Value>> = status
        .get(controller("status.to_open"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .filter(|entry| entry.get(day) == Some(&today))
        .map(|entry| renamed(entry, &f.operations, &TO_OPEN_KEYS))
        .collect();
    let open_since = word(&f.operations, "entry.open_since");
    let held_by_previous: Vec<regia_core::HeldChat> = held_today(text.as_deref(), &today)
        .into_iter()
        .map(|(name, entry)| regia_core::HeldChat {
            name,
            day: today.clone(),
            open_since: entry.get(open_since).cloned().unwrap_or(Value::Null),
        })
        .collect();
    let to_resume: Vec<Map<String, Value>> = listed_to_resume(folder)
        .iter()
        .map(|entry| renamed(entry, &f.resume, &TO_RESUME_KEYS))
        .collect();
    let any = budget.is_some()
        || !to_open.is_empty()
        || !held_by_previous.is_empty()
        || !to_resume.is_empty();
    any.then_some(regia_core::ControllerWarnings {
        last_round,
        stale,
        budget,
        to_open,
        held_by_previous,
        to_resume,
    })
}

/// The project of an Objective's registry as the dossier's warnings read it, with the keys the precheck reads of each
/// (`[dossier]` of its format).
pub(crate) fn dossier_project(id: Option<String>, registry: &Registry) -> DossierProject {
    let key = |path: &str| word(&format().precheck, path).to_owned();
    let raw = |name: &str| {
        registry
            .entries()
            .iter()
            .find(|(entry, _)| entry == name)
            .map(|(_, value)| value.clone())
    };
    DossierProject {
        id,
        folder: registry.folder().map(str::to_owned),
        repo: raw(&key("dossier.repo_key")),
        products: raw(&key("dossier.products_key")),
        sites: raw(&key("dossier.sites_key")),
    }
}

/// The resident that wrote the state file last: its holder and process, and when its last round ran.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LastResident {
    pub holder: Option<String>,
    pub pid: Option<u64>,
    pub last_round: Option<String>,
    pub interval_s: Option<u64>,
}

#[must_use]
pub fn last_resident(folder: &Path) -> Option<LastResident> {
    let status = read_json(&folder.join(controller("resident.status")))?;
    Some(LastResident {
        holder: text(&status, controller("status.holder")),
        pid: status.get(controller("status.pid")).and_then(Value::as_u64),
        last_round: text(&status, controller("status.last_round")),
        interval_s: status
            .get(controller("status.interval"))
            .and_then(Value::as_f64)
            .map(|s| s as u64),
    })
}

// ---------------------------------------------------------------------------------------------------------------
// The steps registry and the locks.

/// A step of the registry: the project, its agent and its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub project: Option<String>,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub adapter: Option<String>,
    pub state: Option<Word>,
    /// Its state is the format's word of a step that ended: the registry keeps those of the last seven days too.
    pub finished: bool,
    pub started: Option<String>,
    pub updated: Option<String>,
}

fn reserved() -> Result<ProjectId, String> {
    ProjectId::new(controller("reserved_project")).map_err(|error| error.to_string())
}

/// An instant of a record, as the feed writes one: the controller keeps its own as a number of seconds, which the console
/// would show as it is (#932). A text stays as written.
fn instant(record: &Map<String, Value>, key: &str) -> Option<String> {
    let Some(Value::Number(seconds)) = record.get(key) else {
        return text(record, key);
    };
    #[allow(clippy::cast_possible_truncation)]
    let millis = (seconds.as_f64()? * 1000.0) as i64;
    Timestamp::from_millisecond(millis)
        .ok()
        .map(|at| at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
}

/// The steps of the registry, in the registry's order of keys: the ones still open, and the ones finished in the last
/// week, which the controller keeps at each save (`keep_finished_s` of its format).
///
/// # Errors
///
/// A state the store cannot read.
pub fn steps(store: &Store) -> Result<Vec<Step>, String> {
    let cursor =
        CursorName::new(controller("registry.cursor")).map_err(|error| error.to_string())?;
    let registry = store
        .cursor(&reserved()?, &cursor)
        .map_err(|error| error.to_string())?;
    let records = registry
        .get(controller("registry.steps"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let field = |record: &Map<String, Value>, name: &str| {
        text(record, controller(&format!("registry.record.{name}")))
    };
    Ok(records
        .values()
        .filter_map(Value::as_object)
        .map(|record| Step {
            project: field(record, "project"),
            agent: field(record, "agent"),
            model: field(record, "model"),
            effort: field(record, "effort"),
            adapter: field(record, "adapter"),
            state: field(record, "state").map(|found| {
                Word::of(
                    name_in(&format().controller, "registry.states", &found),
                    &found,
                )
            }),
            finished: field(record, "state").as_deref()
                == Some(controller("registry.states.finished")),
            started: instant(record, controller("registry.record.started_t")),
            updated: instant(record, controller("registry.record.updated_t")),
        })
        .collect())
}

/// A lock as the console shows it: whose project, who holds it and until when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockRow {
    pub project: String,
    /// The controller's own lock.
    pub controller: bool,
    pub state: LockState,
    pub holder: Option<String>,
    pub expires_in_s: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockState {
    Free,
    Held,
    Expired,
    /// Another process was writing it: read again later.
    Busy,
    Unreadable,
}

/// The controller's lock, then each of `projects`' in the order given.
///
/// # Errors
///
/// A state the store cannot read.
pub fn locks(store: &Store, projects: &BTreeSet<String>) -> Result<Vec<LockRow>, String> {
    let reserved = reserved()?;
    let mut rows = Vec::new();
    let ids = std::iter::once(reserved.clone()).chain(
        projects
            .iter()
            .filter_map(|project| ProjectId::new(project.clone()).ok()),
    );
    for id in ids {
        let status = store.lock_status(&id).map_err(|error| error.to_string())?;
        let (state, view) = match &status {
            LockStatus::Free => (LockState::Free, None),
            LockStatus::Held(view) => (LockState::Held, Some(view)),
            LockStatus::Expired(view) => (LockState::Expired, Some(view)),
            LockStatus::Contended => (LockState::Busy, None),
            LockStatus::Unreadable => (LockState::Unreadable, None),
        };
        rows.push(LockRow {
            project: id.as_str().to_owned(),
            controller: id == reserved,
            state,
            holder: view.and_then(|view| view.holder()).map(str::to_owned),
            expires_in_s: view.map(|view| view.expires_in_s()),
        });
    }
    Ok(rows)
}

/// Who holds the controller's lock, as far as the state says now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControllerHolder {
    /// A lock that has not expired, and its holder when the row names one.
    Held(Option<String>),
    /// Nobody holds it, its holder let it expire, or its row is no lock: whoever asks for it has it.
    Free,
    /// The state did not say: another program holds it, or it does not read. That is not a free lock (#980).
    Unknown,
}

/// The holder of the controller's lock. In a state another program holds, the lock the last write left names its holder
/// all the same; when it names none, that program may be taking it now, and nobody knows.
#[must_use]
pub fn controller_holder(store: &Store) -> ControllerHolder {
    let Ok(lock) = reserved() else {
        return ControllerHolder::Unknown;
    };
    let held =
        |view: &regia_store::LockView| ControllerHolder::Held(view.holder().map(str::to_owned));
    match store.lock_status(&lock) {
        Ok(LockStatus::Held(view)) => held(&view),
        Ok(LockStatus::Free | LockStatus::Expired(_) | LockStatus::Unreadable) => {
            ControllerHolder::Free
        }
        Ok(LockStatus::Contended) | Err(_) => match store.last_lock(&lock) {
            Ok(LockStatus::Held(view)) => held(&view),
            _ => ControllerHolder::Unknown,
        },
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The budget and the dossiers.

/// The budget as `budget --cache` reads it: from the store's cache, which a probe refreshes past its age. With the
/// probes refused nothing is read, not even the cache, and each provider says so ([`UsageStatus::ProbeOff`]).
///
/// # Errors
///
/// A state the store cannot use.
pub fn budget(store: &Store, consent: ProbeConsent) -> Result<Reading, String> {
    let probes = UsageProbes::new(consent, Env::of_this_process(), Https::new());
    if probes.consent() == ProbeConsent::Refused {
        return Ok(probes.read());
    }
    store
        .budget(MIN_INTERVAL_S, false, || {
            Ok::<_, std::convert::Infallible>(probes.read())
        })
        .map_err(|error| error.to_string())
}

/// The budget with the probes refused: what [`budget`] answers then, without a store.
#[must_use]
pub fn budget_refused() -> Reading {
    UsageProbes::new(ProbeConsent::Refused, Env::of_this_process(), Https::new()).read()
}

/// The state of the registry's dossiers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dossiers {
    /// The registry's projects.
    pub projects: Vec<String>,
    pub warnings: Vec<Warning>,
    /// The files not committed, by project. A project whose dossier was not looked at is missing.
    pub uncommitted: BTreeMap<String, Uncommitted>,
}

/// The state of each project's dossier: the warnings of `regia-git` for the registry's projects, the same source
/// the brief's «Dossier da sistemare» reads (#450), then how many files each has not committed (#819), which the
/// brief does not say; both within `deadline`, the counts last so that they take no time from the warnings. The
/// tasks in progress keep their workers' branches out of the warnings.
///
/// # Errors
///
/// A tracker's configuration or a tracker that does not read.
pub fn dossier(deadline: Duration) -> Result<Dossiers, String> {
    let config = TrackerConfigV1::load(
        state_dir().as_deref(),
        dossier_dir().as_deref(),
        config_dir().as_deref(),
    )
    .map_err(|error| {
        crate::config_message(
            &error,
            &regia_i18n::Catalog::new(regia_i18n::Language::detect()),
        )
    })?;
    let binding = TrackerBinding::new(&config).map_err(|error| error.to_string())?;
    let issues = GhTracker::new(&config)
        .open_issues()
        .map_err(|error| error.to_string())?;
    let (projects, in_progress) = registry_dossiers(issues, &binding);
    let ids = projects
        .iter()
        .filter_map(|project| project.id.clone())
        .collect();
    let request = WarningsRequest {
        projects,
        deadline: Instant::now().checked_add(deadline),
        in_progress,
        owner: Some(config.owner.clone()),
    };
    let warnings = dossier_warnings(&request);
    let uncommitted = uncommitted_files(&request, &warnings);
    Ok(Dossiers {
        projects: ids,
        warnings,
        uncommitted,
    })
}

/// The dossiers of the registry's Objectives, with the keys the precheck reads of each (`[dossier]` of its format),
/// and the tasks in progress. An issue whose status the binding does not know counts as not in progress.
fn registry_dossiers(
    issues: Vec<regia_core::RawIssue>,
    binding: &TrackerBinding,
) -> (Vec<DossierProject>, BTreeSet<u64>) {
    let (mut projects, mut in_progress) = (Vec::new(), BTreeSet::new());
    for mut issue in issues {
        let body = std::mem::take(&mut issue.body);
        let mut plain = issue.clone();
        plain.status_option_id = None;
        if binding
            .resolve(issue)
            .is_ok_and(|task| task.status == Some(Status::InProgress))
        {
            in_progress.insert(plain.number);
        }
        let Ok(task) = binding.resolve(plain) else {
            continue;
        };
        if !task.objective {
            continue;
        }
        let id = task.project.clone().filter(|id| !id.is_empty());
        if id.as_ref().is_some_and(|id| {
            projects
                .iter()
                .any(|project: &DossierProject| project.id.as_ref() == Some(id))
        }) {
            continue;
        }
        projects.push(dossier_project(id, &Registry::parse(&body)));
    }
    (projects, in_progress)
}

/// The step registry's projects and the last rounds', for the locks to look at.
#[must_use]
pub fn known_projects(steps: &[Step], rounds: &[Round]) -> BTreeSet<String> {
    let from_steps = steps.iter().filter_map(|step| step.project.clone());
    let from_rounds = rounds
        .iter()
        .flat_map(|round| round.projects.iter().map(|row| row.project.clone()));
    from_steps
        .chain(from_rounds)
        .filter(|project| !project.is_empty())
        .collect()
}

/// The format's words this module reads, by name, for a test that builds the controller's files from them.
#[doc(hidden)]
#[must_use]
pub fn format_word(file: &str, path: &str) -> Option<String> {
    let f = format();
    let table = match file {
        "controller" => &f.controller,
        "precheck" => &f.precheck,
        "operations" => &f.operations,
        "resume" => &f.resume,
        _ => return None,
    };
    at(table, path).map(|value| {
        value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned)
    })
}

/// Everything a test needs to fake a round's precheck: the line of an idle precheck with no new event, by the
/// format's words, and its exit.
#[doc(hidden)]
#[must_use]
pub fn idle_precheck_line(t: &str) -> (i32, String) {
    let p = &format().precheck;
    let exit = at(p, "outcomes.idle.exit")
        .and_then(toml::Value::as_integer)
        .unwrap_or(3);
    let mut line = Map::new();
    line.insert(
        word(p, "line.keys.version").to_owned(),
        Value::from(
            at(p, "line.version")
                .and_then(toml::Value::as_integer)
                .unwrap_or(1),
        ),
    );
    line.insert(
        word(p, "line.keys.outcome").to_owned(),
        Value::from(word(p, "outcomes.idle.word")),
    );
    line.insert(word(p, "line.keys.exit").to_owned(), Value::from(exit));
    line.insert(
        word(p, "line.keys.reason").to_owned(),
        Value::from(word(p, "outcomes.idle.reasons.no_event")),
    );
    line.insert(word(p, "line.keys.t").to_owned(), Value::from(t));
    (
        i32::try_from(exit).unwrap_or(3),
        Value::Object(line).to_string(),
    )
}

/// Takes the controller's lock as `holder` for ten minutes, as another controller of this machine would, or
/// releases it: for a test. Whether it was taken.
///
/// # Errors
///
/// A holder that is blank, or a state the store cannot use.
#[doc(hidden)]
pub fn hold_controller_lock(store: &Store, holder: &str, take: bool) -> Result<bool, String> {
    let holder = regia_store::Holder::new(holder).map_err(|error| error.to_string())?;
    let outcome = if take {
        let ttl = regia_store::Ttl::from_secs(600).map_err(|error| error.to_string())?;
        store.acquire_lock(&reserved()?, &holder, ttl)
    } else {
        store.release_lock(&reserved()?, &holder)
    };
    outcome
        .map(|outcome| outcome.is_ok())
        .map_err(|error| error.to_string())
}

/// Holds the state for as long as `meanwhile` runs, as the transaction of another program does: for a test.
///
/// # Errors
///
/// A state the store cannot use.
#[doc(hidden)]
pub fn hold_state(store: &Store, meanwhile: impl FnOnce()) -> Result<(), String> {
    let text = |error: &dyn std::fmt::Display| error.to_string();
    let project = ProjectId::new("another").map_err(|error| text(&error))?;
    let holder = regia_store::Holder::new("another program").map_err(|error| text(&error))?;
    let name = CursorName::new("another").map_err(|error| text(&error))?;
    let ttl = regia_store::Ttl::from_secs(600).map_err(|error| text(&error))?;
    store
        .acquire_lock(&project, &holder, ttl)
        .map_err(|error| text(&error))?;
    store
        .as_holder(&project, &holder)
        .write_cursor(&project, &name, |_| {
            meanwhile();
            (None, ())
        })
        .map(|_| ())
        .map_err(|error| text(&error))
}

/// The transcript of `session`, in `folder`, goes on and stops at a usage limit at `when`, an instant in seconds, whose
/// hour comes ten minutes later: invented lines, in the shape an agent writes them. For a test. The transcript's path.
///
/// # Errors
///
/// A transcript that cannot be written.
#[doc(hidden)]
pub fn reach_a_limit(folder: &Path, session: &str, when: f64) -> Result<PathBuf, String> {
    let line = |kind: &str, at: f64, model: &str, said: &str| {
        #[allow(clippy::cast_possible_truncation)]
        let at = Timestamp::from_second(at as i64)
            .map(|at| at.strftime("%Y-%m-%dT%H:%M:%S.000Z").to_string())
            .unwrap_or_default();
        json!({
            "type": kind, "timestamp": at, "sessionId": session, "entrypoint": "sdk-cli",
            "message": { "role": kind, "model": model, "content": [{ "type": "text", "text": said }] },
        })
    };
    let mut limit = line(
        "assistant",
        when,
        "<synthetic>",
        "The session limit is reached",
    );
    limit["error"] = json!("rate_limit");
    limit["isApiErrorMessage"] = json!(true);
    limit["apiErrorStatus"] = json!(429);
    limit["quotaLimits"] = json!({ "status": "rejected", "resetsAt": when + 600.0 });
    let path = folder.join(format!("{session}.jsonl"));
    let mut transcript = fs::read_to_string(&path).unwrap_or_default();
    for entry in [
        line("user", when - 60.0, "", "Index the old maps"),
        line("assistant", when - 30.0, "a-model", "Half of them are done"),
        limit,
    ] {
        transcript.push_str(&format!("{entry}\n"));
    }
    fs::write(&path, transcript).map_err(|error| error.to_string())?;
    Ok(path)
}

/// A step of `project` that a usage limit stopped at `when`, an instant in seconds, and that the controller resumed in
/// vain as often as it may: the next round leaves `session` to resume by hand. For a test.
///
/// # Errors
///
/// A state the store cannot use, or a transcript that cannot be written.
#[doc(hidden)]
pub fn stop_a_step(
    store: &Store,
    folder: &Path,
    project: &str,
    session: &str,
    when: f64,
) -> Result<(), String> {
    let transcript = reach_a_limit(folder, session, when)?;
    let receipt = StepReceipt {
        adapter: SurfaceKind::Cli.id().to_owned(),
        agent: "claude".to_owned(),
        model: None,
        effort: None,
        session: Some(session.to_owned()),
        transcript: Some(transcript.display().to_string()),
        pid: None,
        log: None,
        started: true,
        surface_session: None,
        marker: None,
    };
    let step = LaunchedStep {
        project,
        folder: &folder.display().to_string(),
        prompt: "",
        receipt: &receipt,
    };
    let (key, mut record) = new_record(&step, when - 3600.0);
    let attempts = at(&format().resume, "max_failed").and_then(toml::Value::as_integer);
    record[word(&format().resume, "record.failed")] = json!(attempts);
    let cursor =
        CursorName::new(controller("registry.cursor")).map_err(|error| error.to_string())?;
    let mut registry = store
        .cursor(&reserved()?, &cursor)
        .map_err(|error| error.to_string())?;
    if !registry.is_object() {
        registry = json!({ controller("registry.v"): 1, controller("registry.steps"): {} });
    }
    registry[controller("registry.steps")][key.as_str()] = record;
    store
        .write_cursor(&reserved()?, &cursor, registry)
        .map_err(|error| error.to_string())
}

/// A precheck that answers the same line at every round: idle, nothing new.
#[doc(hidden)]
pub struct IdlePrecheck;

impl Precheck for IdlePrecheck {
    fn run(&self, _projects: &[String], _timeout_s: f64) -> PrecheckRun {
        let (exit, line) = idle_precheck_line("2026-01-01T00:00:00Z");
        PrecheckRun::from_output(Some(exit), &line)
    }
}

/// A registry with no project.
#[doc(hidden)]
pub struct NoFolders;

impl Folders for NoFolders {
    fn folders(&self) -> Result<BTreeMap<String, Option<String>>, String> {
        Ok(BTreeMap::new())
    }
}

#[cfg(test)]
mod tests;
