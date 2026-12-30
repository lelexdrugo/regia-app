//! The chronicler's operation (#493; F134, F154 and F155 of the dossier's inventory): the prototype's cases of
//! `tools/tests/test_cronista.py` on the engine's tick, as `controller_schedule.rs` runs the other operations: the
//! state's own database under `target/`, an injected clock, the local time injected as UTC, and the chronicler's
//! ports faked as the prototype fakes them: the moviola (`MoviolaFinta`), the registry's active projects (`attivi`),
//! the budget's gate (`budget_ok`) and the surface of its sessions (`LancioFinto`). Nothing starts a session, and the
//! only tracker read is the harness's fake `gh`, in the last two cases. Each case names the prototype's test it ports;
//! the values are the prototype's words, so a word the format changes fails here.
//!
//! Not ported, and why:
//! - `test_un_sync_che_fallisce_non_ferma_i_due`: the product has no `moviola sync` before the v0.1 (DD3 of the
//!   dossier's plan); a case checks that the chronicler asks for none.
//! - `test_la_spec_esiste_e_dice_le_regole`: the specification is the dossier's skill, not this repository's.
//! - `test_il_config_vero_ha_il_cronista_e_si_legge_senza_errori` reads the dossier's configuration, which names real
//!   projects: `controller_schedule.rs` checks a synthetic one of the same shape.
//!
//! Also: D1 for the chronicler (ADR 0001 §7), its gate with the usage probes refused, the default, the operation's
//! skips and cursors (#469/V10), the state file's operations (#469/V12), the prompt's golden, and the end-to-end
//! case of #493's Acceptance 2: a new synthetic project with its own git and remote, a tick with the product's
//! moviola, and a fake agent that records a milestone and commits it with the product's binary, as the session's
//! last phases do. 2026-10-22 is a Thursday.
//!
//! Last, the product's moviola with no file of issues (#826): it reads the tracker with a copy of its own of the
//! command's read, so on the tracker of the command's cases (`fixtures/moviola-write`) it must say what the command
//! says.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use jiff::civil::{Date, DateTime};
use jiff::tz::Offset;
use jiff::{Span, Timestamp};
use regia_agents::{
    Dry, LaunchError, LaunchRequest, LaunchSurface, Platform, Policy, ProbeConsent, Receipt, Role,
    ServiceId, Settings, SurfaceKind, WakeOutcome, WakeUp,
};
use regia_conformance::{
    fake_gh_for_run, lf, own_folders, read_json, regia_binary, workspace_root,
};
use regia_controller::engine::native::{StoreLock, StoreSignals};
use regia_controller::engine::{
    Controller, ControllerLock, Folders, Host, LaunchedStep, Liveness, Options, Ports, Precheck,
    PrecheckRun, StateError, Steps, TickError,
};
use regia_controller::precheck::automatic_gate;
use regia_controller::schedule::{
    ActiveProjects, BudgetGate, ChatSurface, Chronicler, Due, Moviola, Operations, PromptParts,
    ScheduleState, Source, StoreSchedule, active_projects, ascii_json, budget_closed,
    chronicler_prompt, line_operations, normalize,
};
use regia_core::moviola::{self, LinkSettings};
use regia_core::time::from_micros;
use regia_core::{
    IssueState, RawIssue, Tracker, TrackerBinding, TrackerConfigV1, TrackerError, base_labels,
    status_option_names,
};
use regia_exec::{Effort, ModelId, Output, Pin, Program};
use regia_i18n::Language;
use regia_identity::{env_var, prototype_env_var};
use regia_runtime::{TrackerMoviola, chronicler_agent};
use regia_store::{
    Clock as _, CursorName, Holder, LockStatus, ManualClock, ProjectId, Store, Ttl, WallTime,
};
use serde_json::{Map, Value, json};

mod common;
use common::Bin;

const HOLDER: &str = "controller-rust-test";
const THIEF: &str = "controller-ladro";

/// The product's binary, of another package, which the fake agent of the end-to-end case runs.
const BINARIES: [Bin; 1] = [Bin {
    package: "regia-cli",
    name: regia_identity::BIN_NAME,
}];

/// The prototype's `CRONISTA`: the chronicler at 19:00, every day.
fn chronicler_config() -> Value {
    json!({"operazioni": [{"nome": "cronista", "ora": "19:00", "giorni": "tutti", "azione": "cronista"}]})
}

/// The prototype's `DUE_SI`, with the product's word for the kind.
fn due_yes() -> Due {
    Due {
        due: true,
        reason: "delta dall'ultima milestone: 2 issue, 1 report, 3 commit".to_owned(),
        kind: Some("periodic".to_owned()),
    }
}

/// The prototype's `DUE_NO`.
fn due_no() -> Due {
    Due {
        due: false,
        reason: "tetto giornaliero: uno snapshot è già stato registrato oggi (01ABC)".to_owned(),
        kind: None,
    }
}

/// The prototype's `FATTI`.
fn facts() -> Value {
    json!({"schema": "moviola.fatti/v0", "progetto": "a", "ultima_milestone": "01ABC", "issue": {"chiuse": [], "cambiate": []}})
}

/// A synthetic specification of the chronicler: the prompt carries it whole.
const SPEC: &str = "# The chronicler (synthetic)\n\n1. Run `due`: when no snapshot is due, stop.\n2. Consolidate, \
                    then collect the facts.\n3. Write one milestone, with `in_breve`, and record it.\n";

/// The days of the cases are October's.
fn date(day: u32) -> Date {
    jiff::civil::date(2026, 10, 1) + Span::new().days(day - 1)
}

/// The UTC instant of a day of the cases' calendar, as the cases' local time.
fn instant(day: u32, hour: u32, minute: u32) -> String {
    format!("{}T{hour:02}:{minute:02}:00Z", date(day))
}

fn secs(day: u32, hour: u32, minute: u32) -> f64 {
    WallTime::parse_iso(&instant(day, hour, minute))
        .unwrap()
        .unix_secs_f64()
}

fn utc_local(secs: f64) -> Option<DateTime> {
    let at = WallTime::from_unix_secs_f64(secs)?;
    Some(Offset::UTC.to_datetime(from_micros(at.unix_micros())))
}

fn reserved() -> ProjectId {
    ProjectId::new("controller").unwrap()
}

fn ttl() -> Ttl {
    Ttl::from_secs(600).unwrap()
}

/// The format of the operations, as `operations_v1.toml` has it.
fn format() -> toml::Table {
    let file = workspace_root()
        .join("crates")
        .join("regia-controller")
        .join("formats")
        .join("operations_v1.toml");
    toml::from_str(
        &fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display())),
    )
    .expect("TOML")
}

/// The chronicler's specification relative to the regia's home, as the format names it.
fn spec_path() -> String {
    format()["chronicler"]["spec"]
        .as_str()
        .expect("the chronicler's spec")
        .to_owned()
}

/// The policy with no settings of the user: the compiled defaults.
fn policy() -> Policy {
    Policy::new(Settings::parse("").expect("settings")).expect("a policy")
}

// ---------- the fakes ----------

/// The precheck of `NESSUN_EVENTO`: idle, nothing to launch.
struct Idle;

impl Precheck for Idle {
    fn run(&self, _projects: &[String], _timeout_s: f64) -> PrecheckRun {
        let line = json!({"v": 1, "outcome": "idle", "exit": 3, "motivo": "nessun-evento", "cursore": [], "payload": {"progetti": []}, "t": "2026-10-22T00:00:00Z"});
        PrecheckRun::from_output(Some(3), &line.to_string())
    }
}

struct NoFolders;

impl Folders for NoFolders {
    fn folders(&self) -> Result<BTreeMap<String, Option<String>>, String> {
        Ok(BTreeMap::new())
    }
}

struct Nobody;

impl Liveness for Nobody {
    fn alive(&self, _pid: u32) -> bool {
        false
    }
}

/// The registry, as far as the operations read it: the projects with a session suspended or resuming, and the steps
/// it was told about, which must stay none.
#[derive(Default)]
struct Registry {
    suspended: Mutex<BTreeSet<String>>,
    launched: AtomicUsize,
}

impl Steps for Registry {
    fn launched(&self, step: &LaunchedStep<'_>, _at: f64) -> Result<String, StateError> {
        self.launched.fetch_add(1, Ordering::SeqCst);
        Ok(step.project.to_owned())
    }

    fn finished(&self, _key: &str, _at: f64) -> Result<(), StateError> {
        Ok(())
    }

    fn suspended_projects(&self) -> BTreeSet<String> {
        self.suspended.lock().unwrap().clone()
    }
}

type Hook = Box<dyn FnMut() + Send>;

/// The controller's lock in the state, renewed as its holder; it counts the renewals.
struct CountingLock {
    inner: StoreLock,
    renewals: AtomicUsize,
}

impl ControllerLock for CountingLock {
    fn renew(&self) -> Result<(), StateError> {
        self.renewals.fetch_add(1, Ordering::SeqCst);
        self.inner.renew()
    }
}

/// The cursors of the operations, with a failure in place of the state's own writes.
struct Cursors {
    inner: StoreSchedule,
    failing_write: Option<&'static str>,
}

impl ScheduleState for Cursors {
    fn operations(&self) -> Result<Map<String, Value>, StateError> {
        self.inner.operations()
    }

    fn started_by_hand(&self) -> Result<Map<String, Value>, StateError> {
        self.inner.started_by_hand()
    }

    fn write(&self, operations: &Map<String, Value>) -> Result<(), StateError> {
        match self.failing_write {
            Some(error) => Err(StateError::Failed(error.to_owned())),
            None => self.inner.write(operations),
        }
    }
}

/// The prototype's `MoviolaFinta`: `due` and `collect` by project, `collect`'s the prototype's `FATTI` where a case
/// gives none; the calls in order, as command and project; `during` runs inside one call, as a fall there.
struct FakeMoviola {
    due: BTreeMap<String, Result<Due, String>>,
    collect: BTreeMap<String, Result<Value, String>>,
    calls: Mutex<Vec<(String, String)>>,
    during: Mutex<Option<(&'static str, &'static str, Hook)>>,
}

impl FakeMoviola {
    fn new(
        due: Vec<(&'static str, Result<Due, String>)>,
        collect: Vec<(&'static str, Result<Value, String>)>,
    ) -> Arc<FakeMoviola> {
        Arc::new(FakeMoviola {
            due: due
                .into_iter()
                .map(|(project, answer)| (project.to_owned(), answer))
                .collect(),
            collect: collect
                .into_iter()
                .map(|(project, answer)| (project.to_owned(), answer))
                .collect(),
            calls: Mutex::new(Vec::new()),
            during: Mutex::new(None),
        })
    }

    fn call(&self, command: &str, project: &str) {
        self.calls
            .lock()
            .unwrap()
            .push((command.to_owned(), project.to_owned()));
        if let Some((on, of, hook)) = self.during.lock().unwrap().as_mut()
            && *on == command
            && *of == project
        {
            hook();
        }
    }

    fn calls(&self) -> Vec<(String, String)> {
        self.calls.lock().unwrap().clone()
    }

    /// The projects of the calls of `command`, as the prototype's `di`.
    fn of(&self, command: &str) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter(|(called, _)| called == command)
            .map(|(_, project)| project)
            .collect()
    }
}

impl Moviola for FakeMoviola {
    fn due(&self, project: &str, _folder: Option<&Path>, _now: Timestamp) -> Result<Due, String> {
        self.call("due", project);
        self.due
            .get(project)
            .cloned()
            .unwrap_or_else(|| Err(format!("no answer of `due` for {project}")))
    }

    fn collect(&self, project: &str, _folder: &Path, _now: Timestamp) -> Result<Value, String> {
        self.call("collect", project);
        self.collect
            .get(project)
            .cloned()
            .unwrap_or_else(|| Ok(facts()))
    }
}

type Projects = BTreeMap<String, Option<String>>;

/// In a case's answers of the registry, the case's project folder.
const HERE: &str = "{project}";

fn here() -> Option<String> {
    Some(HERE.to_owned())
}

/// The prototype's `attivi`: its answers in order, the last one for the rest.
struct FakeProjects(Mutex<Vec<Result<Projects, String>>>);

impl ActiveProjects for FakeProjects {
    fn active(&self) -> Result<Projects, String> {
        let mut answers = self.0.lock().unwrap();
        if answers.len() > 1 {
            answers.remove(0)
        } else {
            answers[0].clone()
        }
    }
}

/// The prototype's `budget_ok`: its answer, which a case changes between ticks.
struct FakeBudget(Mutex<(bool, Value)>);

impl BudgetGate for FakeBudget {
    fn check(&self, _now: WallTime) -> (bool, Value) {
        self.0.lock().unwrap().clone()
    }
}

/// The product's gate with the usage probes refused, the default: it reads nothing, and it is open.
struct ProbesRefused;

impl BudgetGate for ProbesRefused {
    fn check(&self, now: WallTime) -> (bool, Value) {
        automatic_gate(
            ProbeConsent::Refused,
            Platform::current(),
            || panic!("nothing is read with the probes refused"),
            now,
        )
        .unwrap_or_else(|reason| budget_closed(&reason))
    }
}

/// What the prototype's `LancioFinto` does at a launch: the session starts, or the launch fails after its effect.
#[derive(Clone, Copy)]
enum Launch {
    Starts,
    FailsAfter(&'static str),
}

/// The prototype's `LancioFinto` on the `cli` adapter: a session `sess-<label>`; `during` runs inside a launch, as a
/// fall while it starts.
struct Sessions {
    outcome: Launch,
    calls: Mutex<Vec<LaunchRequest>>,
    during: Mutex<Option<Hook>>,
}

impl Sessions {
    fn new(outcome: Launch) -> Arc<Sessions> {
        Arc::new(Sessions {
            outcome,
            calls: Mutex::new(Vec::new()),
            during: Mutex::new(None),
        })
    }

    fn calls(&self) -> Vec<LaunchRequest> {
        self.calls.lock().unwrap().clone()
    }

    fn labels(&self) -> Vec<String> {
        self.calls()
            .iter()
            .map(|call| call.label.as_str().to_owned())
            .collect()
    }
}

impl LaunchSurface for Sessions {
    fn kind(&self) -> SurfaceKind {
        SurfaceKind::Cli
    }

    fn launch(&self, request: &LaunchRequest) -> Result<Receipt, LaunchError> {
        self.calls.lock().unwrap().push(request.clone());
        if let Some(during) = self.during.lock().unwrap().as_mut() {
            during();
        }
        match self.outcome {
            Launch::Starts => {
                let mut receipt = Dry::new().launch(request)?;
                receipt.surface = SurfaceKind::Cli;
                receipt.session = Some(format!("sess-{}", request.label.as_str()));
                receipt.request = None;
                Ok(receipt)
            }
            Launch::FailsAfter(reason) => Err(LaunchError::AfterEffect(reason.to_owned())),
        }
    }

    fn wake(&self) -> WakeOutcome {
        WakeOutcome::fake()
    }
}

// ---------- a case ----------

/// How a case starts: the prototype's `ctl()` arguments, and the ports a case puts in place of the fakes.
struct Setup {
    config: Value,
    due: Vec<(&'static str, Result<Due, String>)>,
    collect: Vec<(&'static str, Result<Value, String>)>,
    /// The registry's answers, where [`HERE`] is the case's project folder; none: `a` and `b`, both there.
    active: Option<Vec<Result<Projects, String>>>,
    launch: Launch,
    failing_write: Option<&'static str>,
    /// The projects a run names (`--project`).
    only: Vec<String>,
    gate: Option<Arc<dyn BudgetGate>>,
    moviola: Option<Arc<dyn Moviola>>,
    surface: Option<Arc<dyn LaunchSurface + Send + Sync>>,
    /// Whether the hook has a chronicler at all.
    chronicler: bool,
}

impl Setup {
    /// The prototype's defaults: `a` due, `b` not, both active, the budget open, the sessions start.
    fn new() -> Setup {
        Setup {
            config: chronicler_config(),
            due: vec![("a", Ok(due_yes())), ("b", Ok(due_no()))],
            collect: Vec::new(),
            active: None,
            launch: Launch::Starts,
            failing_write: None,
            only: Vec::new(),
            gate: None,
            moviola: None,
            surface: None,
            chronicler: true,
        }
    }

    fn due(due: Vec<(&'static str, Result<Due, String>)>) -> Setup {
        Setup {
            due,
            ..Setup::new()
        }
    }
}

struct Case {
    home: PathBuf,
    project: PathBuf,
    clock: ManualClock,
    store: Store,
    holder: Holder,
    moviola: Arc<FakeMoviola>,
    budget: Arc<FakeBudget>,
    sessions: Arc<Sessions>,
    registry: Arc<Registry>,
    lock: Arc<CountingLock>,
    cursors: Arc<Cursors>,
    controller: Controller,
}

impl Case {
    /// The prototype's `ctl()`: the controller with the lock taken, the configuration given, the chronicler's ports
    /// faked, the specification in a home of the case, and the projects' folder in the case's.
    fn new(label: &str, setup: Setup) -> Case {
        let folder = regia_conformance::prepare_state_dir(&format!("chronicler-{label}"));
        let home = folder.join("home");
        let spec = home.join(spec_path());
        fs::create_dir_all(spec.parent().unwrap()).unwrap();
        fs::write(&spec, SPEC).unwrap();
        let project = folder.join("project");
        fs::create_dir_all(&project).unwrap();
        let clock = ManualClock::fixed(WallTime::parse_iso(&instant(21, 23, 0)).unwrap());
        let store = Store::at(&folder).unwrap().with_clock(clock.clone());
        let holder = Holder::new(HOLDER).unwrap();
        assert!(
            store
                .acquire_lock(&reserved(), &holder, ttl())
                .unwrap()
                .is_ok()
        );
        let registry = Arc::new(Registry::default());
        let placeholder = Controller::new(
            Options::default(),
            ports(
                &store,
                &clock,
                &holder,
                Arc::new(StoreLock::new(store.clone(), holder.clone())),
                registry.clone(),
            ),
            WakeUp::new(ProbeConsent::Refused),
        );
        let mut case = Case {
            home,
            project,
            clock: clock.clone(),
            store: store.clone(),
            holder: holder.clone(),
            moviola: FakeMoviola::new(Vec::new(), Vec::new()),
            budget: Arc::new(FakeBudget(Mutex::new((true, Value::Null)))),
            sessions: Sessions::new(Launch::Starts),
            registry,
            lock: Arc::new(CountingLock {
                inner: StoreLock::new(store.clone(), holder.clone()),
                renewals: AtomicUsize::new(0),
            }),
            cursors: Arc::new(Cursors {
                inner: StoreSchedule::new(store, holder),
                failing_write: setup.failing_write,
            }),
            controller: placeholder,
        };
        case.install(setup);
        case
    }

    /// New fakes on the same state, and the controller on them.
    fn install(&mut self, setup: Setup) {
        self.moviola = FakeMoviola::new(setup.due, setup.collect);
        self.budget = Arc::new(FakeBudget(Mutex::new((
            true,
            json!({"claude_5h_pct": 10.0}),
        ))));
        self.sessions = Sessions::new(setup.launch);
        let project = self.project.display().to_string();
        let active = setup
            .active
            .unwrap_or_else(|| {
                vec![Ok(Projects::from([
                    ("a".to_owned(), here()),
                    ("b".to_owned(), here()),
                ]))]
            })
            .into_iter()
            .map(|answer| {
                answer.map(|projects| {
                    projects
                        .into_iter()
                        .map(|(id, folder)| {
                            let folder = folder.map(|folder| {
                                if folder == HERE {
                                    project.clone()
                                } else {
                                    folder
                                }
                            });
                            (id, folder)
                        })
                        .collect()
                })
            })
            .collect();
        let fake_moviola: Arc<dyn Moviola> = self.moviola.clone();
        let fake_budget: Arc<dyn BudgetGate> = self.budget.clone();
        let fake_sessions: Arc<dyn LaunchSurface + Send + Sync> = self.sessions.clone();
        let mut operations = Operations::new(
            Source::Document(setup.config),
            self.cursors.clone(),
            ChatSurface::None,
        )
        .with_local(utc_local)
        .with_home(Some(self.home.clone()));
        if setup.chronicler {
            let chronicler = Chronicler::new(
                setup.moviola.unwrap_or(fake_moviola),
                Arc::new(FakeProjects(Mutex::new(active))),
                setup.gate.unwrap_or(fake_budget),
                setup.surface.unwrap_or(fake_sessions),
            )
            .with_agent(chronicler_agent(&policy()))
            .only(setup.only);
            operations = operations.with_chronicler(chronicler);
        }
        self.controller = Controller::new(
            Options::default(),
            ports(
                &self.store,
                &self.clock,
                &self.holder,
                self.lock.clone(),
                self.registry.clone(),
            ),
            WakeUp::new(ProbeConsent::Refused),
        )
        .with_before_precheck(Box::new(operations));
    }

    /// The prototype's `alle`: the clock moved forward to that instant, and a tick.
    fn at(&mut self, day: u32, hour: u32, minute: u32) -> Value {
        self.move_to(day, hour, minute);
        self.controller.tick(false).expect("a tick")
    }

    fn move_to(&self, day: u32, hour: u32, minute: u32) {
        let step = secs(day, hour, minute) - self.clock.now().unix_secs_f64();
        assert!(step >= 0.0, "the clock only moves forward");
        self.clock.advance(step);
    }

    /// The prototype's `rilascia_lock` and a new `ctl()` on the same state: the lock released by whoever holds it,
    /// as a controller that fell, and taken again by a new one, with new fakes.
    fn restart(&mut self, setup: Setup) {
        for holder in [self.holder.clone(), Holder::new(THIEF).unwrap()] {
            let _ = self.store.release_lock(&reserved(), &holder);
        }
        assert!(
            self.store
                .acquire_lock(&reserved(), &self.holder, ttl())
                .unwrap()
                .is_ok()
        );
        self.install(setup);
    }

    /// A theft of the controller's lock, to run inside a call: another controller takes it, as when this one falls
    /// there and the next one starts.
    fn theft(&self) -> Hook {
        let (store, holder) = (self.store.clone(), self.holder.clone());
        Box::new(move || {
            assert!(store.release_lock(&reserved(), &holder).unwrap().is_ok());
            assert!(
                store
                    .acquire_lock(&reserved(), &Holder::new(THIEF).unwrap(), ttl())
                    .unwrap()
                    .is_ok()
            );
        })
    }

    /// The state document after `record`'s tick, as the host writes it to `controller-stato.json`.
    fn status(&self, record: &Value) -> Value {
        let host = Host {
            pid: 1,
            holder: HOLDER.to_owned(),
            started: secs(21, 23, 0),
            interval_s: 900.0,
        };
        self.controller.status(record, &host)
    }

    /// The chronicler's entry in the cursor `operazioni`, read past the lock, as another controller would.
    fn entry(&self) -> Value {
        self.store
            .cursor(&reserved(), &CursorName::new("operazioni").unwrap())
            .unwrap()["ops"]["cronista"]
            .clone()
    }
}

fn ports(
    store: &Store,
    clock: &ManualClock,
    holder: &Holder,
    lock: Arc<dyn ControllerLock + Send + Sync>,
    registry: Arc<Registry>,
) -> Ports {
    Ports {
        clock: Arc::new(clock.clone()),
        precheck: Arc::new(Idle),
        folders: Arc::new(NoFolders),
        liveness: Arc::new(Nobody),
        surface: Arc::new(Dry::new()),
        lock,
        signals: Arc::new(StoreSignals::new(store.clone(), holder.clone())),
        steps: registry,
        ids: Arc::new(|| "id-fixed".to_owned()),
    }
}

/// The operations of a tick's line, as the prototype's `azioni`: name and action.
fn actions(record: &Value) -> Vec<(String, String)> {
    record["operazioni"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|voice| {
            (
                voice["nome"].as_str().unwrap().to_owned(),
                voice["azione"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The chronicler's voice of a tick's line: the one with its projects' rows.
fn chronicler_voice(record: &Value) -> &Value {
    let voices: Vec<&Value> = record["operazioni"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|voice| voice["nome"] == "cronista" && voice.get("progetti").is_some())
        .collect();
    assert_eq!(voices.len(), 1, "{record}");
    voices[0]
}

/// The rows of the chronicler's voice, as the prototype's `righe`: project and action.
fn rows(record: &Value) -> Vec<(String, String)> {
    chronicler_voice(record)["progetti"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["progetto"].as_str().unwrap().to_owned(),
                row["azione"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(name, action)| ((*name).to_owned(), (*action).to_owned()))
        .collect()
}

fn launched_a_not_b() -> Vec<(String, String)> {
    pairs(&[("a", "lanciata"), ("b", "non-dovuto")])
}

// ---------- TestOperazioneCronista: due, then a launch ----------

/// `test_dovuto_lancia_la_cronista_con_modello_spec_e_json`.
#[test]
fn a_snapshot_due_starts_the_chronicler_with_model_spec_and_json() {
    let mut case = Case::new("due", Setup::new());
    let record = case.at(22, 19, 5);
    assert_eq!(rows(&record), launched_a_not_b());
    let calls = case.sessions.calls();
    assert_eq!(calls.len(), 1);
    let launch = &calls[0];
    assert_eq!(launch.label.as_str(), "cronista-a");
    assert_eq!(
        launch.folder.canonicalize().unwrap(),
        case.project.canonicalize().unwrap()
    );
    assert_eq!(
        (
            launch.service,
            launch.model.as_ref().map(ModelId::as_str),
            launch.effort
        ),
        (ServiceId::Claude, Some("sonnet"), Some(Effort::Medium))
    );
    assert_eq!(
        chronicler_voice(&record)["progetti"][0]["adapter"],
        "cli",
        "the adapter of the run, as for the steps"
    );
    let prompt = &launch.prompt;
    assert!(prompt.contains(SPEC.trim()), "the whole spec");
    assert!(
        prompt.contains(&ascii_json(&due_yes().json())),
        "`due`'s JSON"
    );
    assert!(prompt.contains(&ascii_json(&facts())), "and `collect`'s");
    assert!(prompt.contains("sonnet / medium"));
    assert!(prompt.contains("- project: a"));
    assert_eq!(
        case.moviola.calls(),
        pairs(&[("due", "a"), ("collect", "a"), ("due", "b")])
    );
}

/// `test_la_riga_del_log_ha_la_decisione_per_progetto`: each project's row, and the summary the tick's line prints.
#[test]
fn the_tick_s_line_has_each_project_s_decision() {
    let mut case = Case::new("line", Setup::new());
    let record = case.at(22, 19, 5);
    let voice = chronicler_voice(&record);
    let (a, b) = (&voice["progetti"][0], &voice["progetti"][1]);
    assert_eq!(
        (
            &a["progetto"],
            &a["dovuto"],
            &a["tipo"],
            &a["azione"],
            &a["sessione"],
            &a["modello"]
        ),
        (
            &json!("a"),
            &json!(true),
            &json!("periodic"),
            &json!("lanciata"),
            &json!("sess-cronista-a"),
            &json!("sonnet")
        )
    );
    assert_eq!(
        (&b["progetto"], &b["dovuto"], &b["azione"]),
        (&json!("b"), &json!(false), &json!("non-dovuto"))
    );
    assert!(b["motivo"].as_str().unwrap().contains("tetto giornaliero"));
    assert_eq!(
        line_operations(&record),
        pairs(&[("cronista", "valutata (a lanciata, b non-dovuto)")])
    );
}

// ---------- not due: nothing ----------

/// `test_non_dovuto_non_lancia_nulla`.
#[test]
fn a_snapshot_not_due_starts_nothing() {
    let mut case = Case::new(
        "not-due",
        Setup::due(vec![("a", Ok(due_no())), ("b", Ok(due_no()))]),
    );
    let record = case.at(22, 19, 5);
    assert_eq!(
        rows(&record),
        pairs(&[("a", "non-dovuto"), ("b", "non-dovuto")])
    );
    assert!(case.sessions.calls().is_empty());
    assert!(case.moviola.of("collect").is_empty(), "not even collect");
}

/// `test_prima_dell_ora_non_fa_nulla`.
#[test]
fn before_the_hour_nothing_happens() {
    let mut case = Case::new("before", Setup::new());
    assert_eq!(actions(&case.at(22, 18, 59)), pairs(&[]));
    assert!(case.moviola.calls().is_empty());
}

// ---------- the budget ----------

/// `test_con_il_budget_alla_soglia_non_parte_nulla_e_non_segna_il_giorno`.
#[test]
fn with_the_budget_at_the_threshold_nothing_starts_and_the_day_is_not_marked() {
    let mut case = Case::new("budget-over", Setup::new());
    *case.budget.0.lock().unwrap() = (false, json!({"claude_5h_pct": 75.0}));
    let record = case.at(22, 19, 5);
    assert_eq!(actions(&record), pairs(&[("cronista", "rinviata-budget")]));
    assert_eq!(
        record["operazioni"][0]["budget"],
        json!({"claude_5h_pct": 75.0})
    );
    assert!(case.sessions.calls().is_empty());
    assert!(case.moviola.calls().is_empty(), "not even `due`");
    // The window freed itself: the same day, it starts.
    *case.budget.0.lock().unwrap() = (true, json!({"claude_5h_pct": 30.0}));
    assert_eq!(rows(&case.at(22, 20, 0)), launched_a_not_b());
}

/// `test_con_il_budget_sconosciuto_non_parte_nulla`.
#[test]
fn with_the_budget_unknown_nothing_starts() {
    let mut case = Case::new("budget-unknown", Setup::new());
    *case.budget.0.lock().unwrap() = (
        false,
        json!({"claude_5h_pct": null, "motivo": "sonda: troppe richieste (HTTP 429)"}),
    );
    assert_eq!(
        actions(&case.at(22, 19, 5)),
        pairs(&[("cronista", "rinviata-budget")])
    );
    assert!(case.sessions.calls().is_empty());
}

/// `test_il_budget_vero_legge_la_cache_della_sonda_con_la_regola_del_precheck`, its last part: a gate that cannot read
/// is closed, with no share of the window and the reason. The rule on the cache is `automatic_gate`'s unit test in
/// `regia-controller`.
#[test]
fn a_budget_that_does_not_read_is_closed_with_its_reason() {
    let (open, detail) = budget_closed("the cache is locked");
    assert!(!open);
    assert_eq!(
        detail,
        json!({"claude_5h_pct": null, "motivo": "the budget does not read: the cache is locked"})
    );
}

/// #493, Change 5: with the usage probes refused, the default, the gate reads nothing and is open, so the chronicler
/// is never held back for ever.
#[test]
fn with_the_probes_refused_the_chronicler_starts_every_day() {
    let mut case = Case::new(
        "probes-refused",
        Setup {
            gate: Some(Arc::new(ProbesRefused)),
            ..Setup::new()
        },
    );
    assert_eq!(rows(&case.at(22, 19, 5)), launched_a_not_b());
    assert_eq!(rows(&case.at(23, 19, 5)), launched_a_not_b());
    assert_eq!(case.sessions.labels(), ["cronista-a", "cronista-a"]);
}

// ---------- a session suspended: nothing ----------

/// `test_con_una_sospesa_non_lancia_e_non_segna_il_giorno` and `test_con_una_ripresa_in_corso_non_lancia`: the
/// registry gives the projects with a session suspended or resuming as one set.
#[test]
fn with_a_session_suspended_or_resuming_it_starts_nothing_and_does_not_mark_the_day() {
    let mut case = Case::new("suspended", Setup::new());
    case.registry
        .suspended
        .lock()
        .unwrap()
        .insert("a".to_owned());
    assert_eq!(
        actions(&case.at(22, 19, 5)),
        pairs(&[("cronista", "rinviata-sospesa")])
    );
    assert!(case.sessions.calls().is_empty());
    assert!(case.moviola.calls().is_empty());
    // It was resumed: the same day, it starts.
    case.registry.suspended.lock().unwrap().clear();
    assert_eq!(rows(&case.at(22, 20, 0)), launched_a_not_b());
}

// ---------- once a day ----------

/// `test_una_volta_al_giorno`.
#[test]
fn once_a_day() {
    let mut case = Case::new("once", Setup::new());
    assert_eq!(rows(&case.at(22, 19, 5)), launched_a_not_b());
    for (hour, minute) in [(19, 20), (23, 50)] {
        assert_eq!(
            actions(&case.at(22, hour, minute)),
            pairs(&[("cronista", "gia-eseguita-oggi")])
        );
    }
    assert_eq!(case.sessions.calls().len(), 1);
    assert_eq!(case.moviola.of("due"), ["a", "b"], "`due` once per project");
    assert_eq!(
        rows(&case.at(23, 19, 5)),
        launched_a_not_b(),
        "the day after"
    );
    assert_eq!(case.sessions.calls().len(), 2);
}

/// `test_lo_stato_sopravvive_a_un_riavvio`.
#[test]
fn the_state_survives_a_restart() {
    let mut case = Case::new("restart", Setup::new());
    case.at(22, 19, 5);
    case.restart(Setup::new());
    assert_eq!(
        actions(&case.at(22, 19, 30)),
        pairs(&[("cronista", "gia-eseguita-oggi")])
    );
    assert!(case.moviola.calls().is_empty());
    assert!(case.sessions.calls().is_empty());
}

/// `test_dopo_un_risveglio_la_recupera_nello_stesso_giorno`.
#[test]
fn after_a_wake_up_it_catches_up_the_same_day() {
    let mut case = Case::new("wake-up", Setup::new());
    case.at(22, 8, 0);
    assert_eq!(rows(&case.at(22, 22, 0)), launched_a_not_b());
}

/// `test_se_il_giorno_e_cambiato_la_salta_e_lo_registra`, and #469/V10: the chronicler's days skipped are in its entry.
#[test]
fn when_the_day_changed_it_is_skipped_and_recorded() {
    let mut case = Case::new("skipped", Setup::new());
    case.at(22, 8, 0);
    let record = case.at(23, 19, 5);
    assert_eq!(
        actions(&record),
        pairs(&[("cronista", "saltata"), ("cronista", "valutata")])
    );
    assert_eq!(record["operazioni"][0]["giorni"], json!(["2026-10-22"]));
    assert_eq!(case.entry()["saltate"], json!(["2026-10-22"]));
    assert_eq!(
        case.status(&record)["operazioni"]["cronista"]["saltate"],
        json!(["2026-10-22"])
    );
}

/// `test_lo_stato_per_progetto_e_nel_runtime_e_nello_stato_del_controller`, and #469/V10: each project's outcome is
/// in the cursor, and the state file lists each project's day and outcome.
#[test]
fn each_project_s_state_is_in_the_cursor_and_in_the_state_file() {
    let mut case = Case::new("state", Setup::new());
    let record = case.at(22, 19, 5);
    let status = case.status(&record);
    assert_eq!(status["operazioni"]["cronista"]["esito"], "completata");
    assert_eq!(
        status["operazioni"]["cronista"]["progetti"],
        json!({"a": ["2026-10-22", "lanciata"], "b": ["2026-10-22", "non-dovuto"]})
    );
    let entry = case.entry();
    assert_eq!(
        (&entry["giorno"], &entry["esito"], &entry["tentativi"]),
        (&json!("2026-10-22"), &json!("completata"), &json!(1))
    );
    let a = &entry["progetti"]["a"];
    assert_eq!(
        (&a["esito"], &a["adapter"], &a["sessione"]),
        (&json!("lanciata"), &json!("cli"), &json!("sess-cronista-a"))
    );
    assert_eq!(entry["progetti"]["b"]["esito"], "non-dovuto");
}

// ---------- robustness ----------

/// `test_un_progetto_che_fallisce_non_ferma_gli_altri`.
#[test]
fn a_project_that_fails_does_not_stop_the_others() {
    let mut case = Case::new(
        "one-fails",
        Setup::due(vec![
            ("a", Err("gh: rete assente".to_owned())),
            ("b", Ok(due_yes())),
        ]),
    );
    let record = case.at(22, 19, 5);
    assert_eq!(
        rows(&record),
        pairs(&[("a", "errore-due"), ("b", "lanciata")])
    );
    assert_eq!(
        chronicler_voice(&record)["progetti"][0]["motivo"],
        "gh: rete assente"
    );
    assert_eq!(case.sessions.labels(), ["cronista-b"]);
}

/// `test_un_errore_di_raccogli_non_lancia`.
#[test]
fn an_error_of_collect_starts_nothing() {
    let mut case = Case::new(
        "collect-fails",
        Setup {
            collect: vec![("a", Err("raccogli: tracker non raggiungibile".to_owned()))],
            ..Setup::new()
        },
    );
    assert_eq!(
        rows(&case.at(22, 19, 5)),
        pairs(&[("a", "errore-raccogli"), ("b", "non-dovuto")])
    );
    assert!(case.sessions.calls().is_empty());
}

/// `test_un_lancio_fallito_non_si_ripete`.
#[test]
fn a_failed_launch_is_not_repeated() {
    let mut case = Case::new(
        "launch-fails",
        Setup {
            launch: Launch::FailsAfter("avvio fallito"),
            ..Setup::new()
        },
    );
    let record = case.at(22, 19, 5);
    assert_eq!(
        rows(&record),
        pairs(&[("a", "errore-lancio"), ("b", "non-dovuto")])
    );
    assert_eq!(
        chronicler_voice(&record)["progetti"][0]["motivo"],
        "avvio fallito"
    );
    assert_eq!(
        actions(&case.at(22, 19, 20)),
        pairs(&[("cronista", "gia-eseguita-oggi")])
    );
    assert_eq!(case.sessions.calls().len(), 1);
}

/// In place of `test_un_sync_che_fallisce_non_ferma_i_due`: the product has no `moviola sync` before the v0.1 (DD3),
/// so the chronicler asks the moviola for `due` and `collect` only, and its voice has no `sync`.
#[test]
fn there_is_no_sync() {
    let mut case = Case::new(
        "no-sync",
        Setup::due(vec![("a", Ok(due_no())), ("b", Ok(due_no()))]),
    );
    let record = case.at(22, 19, 5);
    assert_eq!(
        rows(&record),
        pairs(&[("a", "non-dovuto"), ("b", "non-dovuto")])
    );
    assert!(chronicler_voice(&record).get("sync").is_none(), "{record}");
    assert_eq!(case.moviola.calls(), pairs(&[("due", "a"), ("due", "b")]));
}

/// `test_una_caduta_a_meta_non_ripete_il_progetto_gia_tentato`: the controller falls while it asks `due` of `b`, here
/// as the lock passing to another controller there, which ends the tick before any effect of `b`. The next controller
/// does not repeat `a`, launched already, and does `b` again: it fell before any effect.
#[test]
fn a_fall_halfway_does_not_repeat_the_project_already_tried() {
    let mut case = Case::new(
        "fall-halfway",
        Setup::due(vec![("a", Ok(due_yes())), ("b", Ok(due_yes()))]),
    );
    *case.moviola.during.lock().unwrap() = Some(("due", "b", case.theft()));
    case.move_to(22, 19, 5);
    let outcome = case.controller.tick(false);
    assert!(
        matches!(outcome, Err(TickError::LockLost(_))),
        "{outcome:?}"
    );
    assert_eq!(case.sessions.labels(), ["cronista-a"]);
    assert_eq!(case.entry()["progetti"]["b"]["esito"], "in-corso");
    case.restart(Setup::due(vec![("a", Ok(due_yes())), ("b", Ok(due_yes()))]));
    let record = case.at(22, 19, 20);
    assert_eq!(rows(&record), pairs(&[("b", "lanciata")]));
    assert_eq!(case.moviola.of("due"), ["b"]);
    assert_eq!(case.entry()["tentativi"], 2);
}

/// `test_una_caduta_durante_il_lancio_non_lo_ripete`: the controller falls while the session of `a` starts, here as
/// the lock passing to another controller there: the session may exist, so `a`, marked as launching right before it,
/// is not repeated.
#[test]
fn a_fall_during_the_launch_does_not_repeat_it() {
    let mut case = Case::new("fall-launch", Setup::new());
    *case.sessions.during.lock().unwrap() = Some(case.theft());
    case.move_to(22, 19, 5);
    let outcome = case.controller.tick(false);
    assert!(
        matches!(outcome, Err(TickError::LockLost(_))),
        "{outcome:?}"
    );
    assert_eq!(case.entry()["progetti"]["a"]["esito"], "lanciando");
    case.restart(Setup::new());
    let record = case.at(22, 19, 20);
    assert_eq!(rows(&record), pairs(&[("b", "non-dovuto")]));
    assert!(case.sessions.calls().is_empty());
}

/// `test_registro_illeggibile_riprova_al_giro_dopo`.
#[test]
fn an_unreadable_registry_is_tried_again_at_the_next_tick() {
    let mut case = Case::new(
        "registry-error",
        Setup {
            active: Some(vec![
                Err("regia progetti: exit 1".to_owned()),
                Ok(Projects::from([("a".to_owned(), here())])),
            ]),
            ..Setup::new()
        },
    );
    let record = case.at(22, 19, 5);
    assert_eq!(actions(&record), pairs(&[("cronista", "errore-registro")]));
    let voice = &record["operazioni"][0];
    assert_eq!(
        (&voice["progetti"], &voice["motivo"]),
        (&json!([]), &json!("regia progetti: exit 1"))
    );
    assert!(case.sessions.calls().is_empty());
    assert_eq!(case.entry()["esito"], "da-ritentare");
    assert_eq!(rows(&case.at(22, 19, 20)), pairs(&[("a", "lanciata")]));
}

/// `test_se_non_si_puo_scrivere_lo_stato_non_parte_nulla`.
#[test]
fn when_the_state_cannot_be_written_nothing_starts() {
    let mut case = Case::new(
        "no-write",
        Setup {
            failing_write: Some("occupato"),
            ..Setup::new()
        },
    );
    let record = case.at(22, 19, 5);
    assert!(case.sessions.calls().is_empty());
    assert!(case.moviola.calls().is_empty());
    assert_eq!(record["operazioni_errore"], "occupato");
    assert_eq!(record["decisione"], "attesa-idle", "the tick goes on");
}

// ---------- the controller's rules ----------

/// `test_non_prende_il_lock_del_progetto_e_non_e_un_passo`.
#[test]
fn it_takes_no_project_lock_and_is_no_step() {
    let mut case = Case::new("no-step", Setup::new());
    case.at(22, 19, 5);
    assert_eq!(
        case.registry.launched.load(Ordering::SeqCst),
        0,
        "no step in the registry"
    );
    let status = case
        .store
        .lock_status(&ProjectId::new("a").unwrap())
        .unwrap();
    assert!(
        matches!(status, LockStatus::Free),
        "the project's lock was not taken"
    );
    assert_eq!(
        case.sessions.labels(),
        ["cronista-a"],
        "no orchestrator's step"
    );
}

/// `test_solo_i_progetti_richiesti`.
#[test]
fn only_the_projects_asked_for() {
    let mut case = Case::new(
        "only",
        Setup {
            only: vec!["b".to_owned()],
            ..Setup::new()
        },
    );
    assert_eq!(rows(&case.at(22, 19, 5)), pairs(&[("b", "non-dovuto")]));
}

/// `test_senza_progetti_attivi_la_giornata_si_chiude`.
#[test]
fn without_active_projects_the_day_closes() {
    let mut case = Case::new(
        "no-projects",
        Setup {
            active: Some(vec![Ok(Projects::new())]),
            ..Setup::new()
        },
    );
    let record = case.at(22, 19, 5);
    assert_eq!(rows(&record), pairs(&[]));
    assert_eq!(
        record["operazioni"][0]["sintesi"],
        "nessun progetto da valutare"
    );
    assert_eq!(
        actions(&case.at(22, 19, 20)),
        pairs(&[("cronista", "gia-eseguita-oggi")])
    );
}

/// `test_il_lancio_finto_scrive_il_prompt_e_non_apre_nulla`: on `Dry` the session is the fake launcher's, with the
/// role's model and not the orchestrator's, and its prompt is the request `Dry` keeps; nothing enters the registry.
#[test]
fn the_fake_launcher_keeps_the_prompt_and_opens_nothing() {
    let dry = Arc::new(Dry::new());
    let mut case = Case::new(
        "dry",
        Setup {
            due: vec![("a", Ok(due_yes()))],
            active: Some(vec![Ok(Projects::from([("a".to_owned(), here())]))]),
            surface: Some(dry.clone()),
            ..Setup::new()
        },
    );
    let record = case.at(22, 19, 5);
    let a = &chronicler_voice(&record)["progetti"][0];
    assert_eq!(
        (&a["azione"], &a["adapter"], &a["modello"]),
        (&json!("lanciata"), &json!("finto"), &json!("sonnet"))
    );
    let requests = dry.requests();
    assert_eq!(requests.len(), 1);
    let prompt = requests[0]["prompt"].as_str().unwrap();
    assert!(
        prompt.starts_with("You are the CHRONICLER of the "),
        "{prompt}"
    );
    assert_eq!(case.registry.launched.load(Ordering::SeqCst), 0);
}

/// `test_il_raccogli_troppo_grande_non_entra_nel_prompt`.
#[test]
fn a_collect_too_large_stays_out_of_the_prompt() {
    let mut large = facts();
    large["commit"] = json!({"elenco": vec![json!({"hash": "a".repeat(40), "ts": "2026-10-22T09:00:00Z"}); 1500]});
    let mut case = Case::new(
        "large",
        Setup {
            collect: vec![("a", Ok(large))],
            ..Setup::new()
        },
    );
    case.at(22, 19, 5);
    let prompt = &case.sessions.calls()[0].prompt;
    assert!(prompt.contains("too large for the prompt"), "{prompt}");
    assert!(!prompt.contains(&"a".repeat(40)));
}

/// `test_il_modello_si_puo_cambiare_nella_voce`.
#[test]
fn the_model_can_be_changed_in_the_operation() {
    let mut config = chronicler_config();
    config["operazioni"][0]["modello"] = json!("haiku");
    config["operazioni"][0]["effort"] = json!("low");
    let mut case = Case::new(
        "model",
        Setup {
            config,
            ..Setup::new()
        },
    );
    case.at(22, 19, 5);
    let call = &case.sessions.calls()[0];
    assert_eq!(
        (call.model.as_ref().map(ModelId::as_str), call.effort),
        (Some("haiku"), Some(Effort::Low))
    );
}

/// `test_dal_modello_default_della_voce_cronista`: the agent of the chronicler's sessions is its role's, not the
/// orchestrator's.
#[test]
fn the_chronicler_s_agent_is_its_role_s() {
    let policy = policy();
    let agent = chronicler_agent(&policy);
    assert_eq!(
        (
            agent.service,
            agent.model.as_ref().map(ModelId::as_str),
            agent.effort
        ),
        (ServiceId::Claude, Some("sonnet"), Some(Effort::Medium))
    );
    assert_ne!(
        policy.assign(Role::Replanning, None).model,
        agent.model.as_ref().map(|model| model.as_str().to_owned()),
        "not the orchestrator's"
    );
}

// ---------- TestConfigECorredo ----------

/// `test_prompt_obbligatorio_solo_per_la_chat`.
#[test]
fn the_prompt_is_required_of_the_chat_only() {
    let (operations, errors) = normalize(&json!({"operazioni": [
        {"nome": "x", "ora": "19:00", "azione": "cronista"},
        {"nome": "y", "ora": "08:00", "azione": "chat"},
    ]}));
    assert_eq!(
        operations
            .iter()
            .map(|operation| operation.name.as_str())
            .collect::<Vec<_>>(),
        ["x"]
    );
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("prompt"), "{errors:?}");
}

/// `test_la_voce_cronista_di_models_yaml`: the chronicler's role in the compiled defaults, and the orchestrator's,
/// which does not change.
#[test]
fn the_chronicler_s_role_in_the_policy() {
    let policy = policy();
    let chronicler = policy.assign(Role::Chronicler, None);
    assert_eq!(
        (
            chronicler.service,
            chronicler.model.as_deref(),
            chronicler.effort
        ),
        (ServiceId::Claude, Some("sonnet"), "medium")
    );
    assert_eq!(
        policy.assign(Role::Replanning, None).model.as_deref(),
        Some("opus")
    );
}

/// `test_senza_la_voce_si_cade_sul_default_del_cronista_e_la_fonte_lo_dice`: settings that name another role leave
/// the chronicler's default. The prototype's source of a policy has no counterpart: an assignment names none.
#[test]
fn without_the_role_in_the_settings_the_chronicler_s_default_holds() {
    let settings =
        Settings::parse("[roles.code]\nmodel = \"sonnet\"\neffort = \"high\"\n").expect("settings");
    let policy = Policy::new(settings).expect("a policy");
    let agent = chronicler_agent(&policy);
    assert_eq!(
        (agent.model.as_ref().map(ModelId::as_str), agent.effort),
        (Some("sonnet"), Some(Effort::Medium))
    );
}

/// A tracker that answers with the issues it is given.
struct Issues(Vec<RawIssue>);

impl Tracker for Issues {
    fn open_issues(&self) -> Result<Vec<RawIssue>, TrackerError> {
        Ok(self.0.clone())
    }
}

/// An open issue, an Objective or not, with `body` and the status option `option`.
fn issue(number: u64, objective: bool, body: String, option: &str) -> RawIssue {
    let labels = if objective {
        vec![base_labels()[0].name.clone()]
    } else {
        Vec::new()
    };
    RawIssue {
        number,
        title: format!("Issue {number}"),
        state: IssueState::Open,
        state_reason: None,
        body,
        url: format!("https://github.com/acme/tasks/issues/{number}"),
        updated_at: "2026-10-14T10:00:00Z".to_owned(),
        created_at: None,
        closed_at: None,
        labels,
        parent: None,
        sub_issues: Vec::new(),
        blocked_by: Vec::new(),
        blocked_by_total: 0,
        status_option_id: Some(option.to_owned()),
        field_values: Vec::new(),
    }
}

/// A registry's block, with its status when `status` names one.
fn registry_block(id: &str, status: Option<&str>) -> String {
    let status = status
        .map(|status| format!("stato: {status}\n"))
        .unwrap_or_default();
    format!("<!-- regia:progetto\nid: {id}\ncartella: /srv/{id}\n{status}-->\n")
}

/// `test_i_progetti_attivi_escludono_gli_obiettivi_chiusi`: the active projects are the Objectives whose status, the
/// field's or the registry's, is neither done nor discarded; an option the configuration does not bind is no status.
/// The steps' folders are the engine's port, which this slice does not change.
#[test]
fn the_active_projects_leave_out_the_closed_objectives() {
    let names = status_option_names();
    let option = |index: usize| format!("opt-{index}");
    let options = names
        .iter()
        .enumerate()
        .map(|(index, name)| (name.clone(), option(index)))
        .collect();
    // Status::ALL's order: Inbox, Proposal, Approved, In progress, Decision, Done, Discarded.
    let (approved, in_progress, done, discarded) = (option(2), option(3), option(5), option(6));
    let issues = Issues(vec![
        issue(1, true, registry_block("a", None), &approved),
        issue(2, true, registry_block("b", None), &done),
        issue(3, true, registry_block("c", None), &discarded),
        issue(4, true, registry_block("d", None), &in_progress),
        issue(5, true, registry_block("e", Some(&names[5])), &approved),
        issue(6, true, registry_block("f", None), "opt-unknown"),
        issue(7, false, registry_block("g", None), &approved),
    ]);
    let config = TrackerConfigV1 {
        owner: "acme".to_owned(),
        repo: "tasks".to_owned(),
        project_id: "PVT_1".to_owned(),
        status_field_id: "PVTSSF_1".to_owned(),
        status_options: options,
        project_url: None,
        project_field_configured: false,
        project_field: Default::default(),
    };
    let binding = TrackerBinding::new(&config).expect("a binding");
    let active = active_projects(&issues, &binding, "acme").expect("the active projects");
    assert_eq!(
        active,
        Projects::from([
            ("a".to_owned(), Some("/srv/a".to_owned())),
            ("d".to_owned(), Some("/srv/d".to_owned())),
            ("f".to_owned(), Some("/srv/f".to_owned())),
        ])
    );
}

// ---------- D1 ----------

/// D1 (ADR 0001 §7): the lock is renewed at the tick's start and after its precheck, right before the session of
/// `a` starts, and after each project.
#[test]
fn the_lock_is_renewed_before_the_launch_and_after_each_project() {
    let mut case = Case::new("renewals", Setup::new());
    case.at(22, 19, 5);
    assert_eq!(case.sessions.calls().len(), 1);
    assert_eq!(case.lock.renewals.load(Ordering::SeqCst), 2 + 1 + 2);
}

/// D1: a lock that passed to another controller while `collect` ran starts no session; the tick ends, the thief
/// keeps the lock, and `a` stays in progress, which the next controller does again.
#[test]
fn a_lock_stolen_before_the_launch_starts_no_session() {
    let mut case = Case::new("d1", Setup::new());
    *case.moviola.during.lock().unwrap() = Some(("collect", "a", case.theft()));
    case.move_to(22, 19, 5);
    let outcome = case.controller.tick(false);
    assert!(
        matches!(outcome, Err(TickError::LockLost(_))),
        "{outcome:?}"
    );
    assert!(case.sessions.calls().is_empty());
    match case.store.lock_status(&reserved()).unwrap() {
        LockStatus::Held(view) => assert_eq!(view.holder(), Some(THIEF)),
        other => panic!("{other:?}"),
    }
    assert_eq!(case.entry()["progetti"]["a"]["esito"], "in-corso");
}

// ---------- #469/V10 and V12 ----------

/// #469/V10: without a chronicler the operation is checked and left alone, as before: no voice and no entry.
#[test]
fn without_a_chronicler_its_operation_is_left_alone() {
    let mut case = Case::new(
        "no-chronicler",
        Setup {
            chronicler: false,
            ..Setup::new()
        },
    );
    assert_eq!(actions(&case.at(22, 19, 5)), pairs(&[]));
    assert_eq!(case.entry(), Value::Null);
}

/// #469/V12: the state file lists every operation the product runs, with the prototype's keys, and the chronicler's
/// with each project's day and outcome. The idea search, which the product does not run (F315-F317 of the dossier's
/// inventory, to be decided), is not among them.
#[test]
fn the_state_file_lists_every_operation_run_with_the_prototype_s_keys() {
    let config = json!({"operazioni": [
        {"nome": "sera", "ora": "18:00", "giorni": "tutti", "azione": "chat", "prompt": "regia: brief"},
        {"nome": "cronista", "ora": "19:00", "giorni": "tutti", "azione": "cronista"},
        {"nome": "cerca-idee", "ora": "07:00", "giorni": "tutti", "azione": "cerca-idee"},
    ]});
    let mut case = Case::new(
        "v12",
        Setup {
            config,
            ..Setup::new()
        },
    );
    let record = case.at(22, 19, 5);
    let status = case.status(&record);
    let operations = status["operazioni"].as_object().unwrap();
    let keys = |name: &str| {
        operations[name]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>()
    };
    let set = |keys: &[&str]| {
        keys.iter()
            .map(|key| (*key).to_owned())
            .collect::<BTreeSet<_>>()
    };
    let common = [
        "aperta_dal",
        "esito",
        "giorno",
        "saltate",
        "ultima_lanciata",
    ];
    assert_eq!(
        operations.keys().map(String::as_str).collect::<Vec<_>>(),
        ["cronista", "sera"]
    );
    assert_eq!(keys("sera"), set(&common));
    assert_eq!(
        keys("cronista"),
        set(&[&common[..], &["progetti"]].concat())
    );
    assert_eq!(operations["sera"]["esito"], "da-aprire");
    assert_eq!(
        operations["cronista"]["progetti"]["a"],
        json!(["2026-10-22", "lanciata"])
    );
}

// ---------- the prompt's golden ----------

fn golden() -> PathBuf {
    workspace_root()
        .join("crates")
        .join("regia-conformance")
        .join("tests")
        .join("golden")
        .join("controller")
        .join("chronicler.en.txt")
}

/// The chronicler's prompt on fixed parts, against its golden: in English, with the product's commands, the
/// specification whole, the JSON of `due` and `collect` with what is past ASCII escaped, and the ask for `in_breve`.
/// `RECORD_CHRONICLER_PROMPT=1` writes it.
#[test]
fn the_prompt_is_its_golden() {
    let due = due_yes();
    let facts = json!({"schema": "moviola.fatti/v0", "progetto": "alpha", "ultima_milestone": null,
        "issue": {"chiuse": [{"numero": 7, "titolo": "Così è fatto"}], "cambiate": []}});
    let text = chronicler_prompt(&PromptParts {
        project: "alpha",
        folder: "/dossier/alpha",
        spec: SPEC,
        due: &due,
        facts: &ascii_json(&facts),
        model: Some("sonnet"),
        effort: Some("medium"),
        t: "2026-10-22T19:05:00Z",
    });
    for needle in [
        "nobody follows you in chat",
        "sonnet / medium",
        "`in_breve`",
        "moviola commit --project alpha`",
        "no `sync` and no `build`",
        "Cos\\u00ec \\u00e8 fatto",
    ] {
        assert!(text.contains(needle), "{needle} is not in the prompt");
    }
    let path = golden();
    if std::env::var_os("RECORD_CHRONICLER_PROMPT").is_some() {
        fs::create_dir_all(path.parent().unwrap()).expect("the goldens");
        fs::write(&path, &text).expect("the golden");
        return;
    }
    let golden = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .replace("\r\n", "\n");
    assert_eq!(text, golden, "the prompt is not its golden");
}

// ---------- end to end ----------

/// Git with no configuration of the machine.
#[cfg(windows)]
const NULL_DEVICE: &str = "nul";
#[cfg(not(windows))]
const NULL_DEVICE: &str = "/dev/null";
const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", NULL_DEVICE),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "t"),
    ("GIT_AUTHOR_EMAIL", "t@example.invalid"),
    ("GIT_COMMITTER_NAME", "t"),
    ("GIT_COMMITTER_EMAIL", "t@example.invalid"),
];

/// `git <args>` in `folder`, with no configuration of the machine and, when given, the instant of the commit.
fn git(folder: &Path, args: &[&str], date: Option<&str>) -> Output {
    let pin = Pin::resolve(Program::Git).expect("git");
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let launch = GIT_ENV.iter().fold(
        regia_exec::harness::program(&pin, &args, folder),
        |launch, (name, value)| launch.env(name, value),
    );
    let launch = match date {
        Some(date) => launch
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_DATE", date),
        None => launch
            .without("GIT_AUTHOR_DATE")
            .without("GIT_COMMITTER_DATE"),
    };
    let output = launch.run().expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn stdout(output: Output) -> String {
    String::from_utf8(output.stdout).unwrap()
}

/// What the product's binary did: its exit, and its stdout and stderr with LF line ends.
struct Ran {
    exit: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Where a run of the product finds the project's issues.
enum IssuesFrom {
    /// In this file, which the prototype's variable names.
    File(PathBuf),
    /// On the tracker, for which the fake `gh` at this path answers: no file, and no variable.
    Tracker(PathBuf),
}

/// Where a case runs the product: the case's folder, its registry and issues, and the clock.
struct Run {
    root: PathBuf,
    registry: PathBuf,
    issues: IssuesFrom,
    now: String,
}

impl Run {
    /// The product's binary on `args`, with the state folders in `rt/` of the case.
    fn product(&self, args: &[&str], stdin: Option<&str>) -> Ran {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let launch = own_folders(
            regia_exec::harness::launch(&regia_binary(), &args, &self.root),
            &self.root.join("rt"),
        );
        self.start(launch, stdin)
    }

    /// `launch` in the case: the registry in the prototype's variable and the issues where the case has them, the clock
    /// at `now`, git with no configuration of the machine; nothing of the machine's dossier or engine.
    fn start(&self, launch: regia_exec::Launch, stdin: Option<&str>) -> Ran {
        let (stall, rounds) = moviola::due_variables();
        let launch = launch
            .env(&env_var("NOW"), &self.now)
            .env(&env_var("LANG"), "en")
            .env(moviola::registry_variable(), &self.registry)
            .without(stall)
            .without(rounds)
            .without(&env_var("ENGINE"))
            .without(&prototype_env_var("HOME"));
        // Without the variable the product reads the tracker: it goes only where the machine's `gh` goes too.
        let launch = match &self.issues {
            IssuesFrom::File(file) => launch.env(moviola::issues_variable(), file),
            IssuesFrom::Tracker(gh) => launch
                .without(moviola::issues_variable())
                .env(&Program::Gh.env_name(), gh),
        };
        let launch = GIT_ENV
            .iter()
            .fold(launch, |launch, (name, value)| launch.env(name, value));
        let launch = match stdin {
            Some(input) => launch.stdin(input.as_bytes().to_vec()),
            None => launch,
        };
        let output = launch.run().expect("run the product");
        let text =
            |bytes: Vec<u8>| lf(&String::from_utf8(bytes).expect("the product writes UTF-8"));
        Ran {
            exit: output.status.code(),
            stdout: text(output.stdout),
            stderr: text(output.stderr),
        }
    }
}

/// A fake agent on the `cli` adapter: the session's last phases with the product's binary, as the specification asks
/// them of the chronicler, a milestone recorded from stdin and the moviola committed. It keeps the prompts it got and
/// what each command did.
struct Agent {
    run: Run,
    record: String,
    prompts: Mutex<Vec<String>>,
    ran: Mutex<Vec<Ran>>,
}

impl LaunchSurface for Agent {
    fn kind(&self) -> SurfaceKind {
        SurfaceKind::Cli
    }

    fn launch(&self, request: &LaunchRequest) -> Result<Receipt, LaunchError> {
        self.prompts.lock().unwrap().push(request.prompt.clone());
        let project = request
            .label
            .as_str()
            .strip_prefix("cronista-")
            .expect("the chronicler's label");
        let recorded = self.run.product(
            &[
                "moviola",
                "record",
                "milestone",
                "--project",
                project,
                "--file",
                "-",
            ],
            Some(&self.record),
        );
        let ok = recorded.exit == Some(0);
        self.ran.lock().unwrap().push(recorded);
        if ok {
            let committed = self
                .run
                .product(&["moviola", "commit", "--project", project], None);
            self.ran.lock().unwrap().push(committed);
        }
        let mut receipt = Dry::new().launch(request)?;
        receipt.surface = SurfaceKind::Cli;
        receipt.session = Some("sess-agent".to_owned());
        receipt.request = None;
        Ok(receipt)
    }

    fn wake(&self) -> WakeOutcome {
        WakeOutcome::fake()
    }
}

/// `remove_dir_all` that also removes the read-only files of `.git`, which Windows refuses to remove as they are.
fn remove(dir: &Path) {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            }
            out.push(path);
        }
    }
    let mut entries = Vec::new();
    walk(dir, &mut entries);
    for entry in entries {
        let mut permissions = fs::metadata(&entry).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        let _ = fs::set_permissions(&entry, permissions);
    }
    fs::remove_dir_all(dir).unwrap();
}

/// #493, Acceptance 2, with the prototype's `test_il_record_con_caratteri_non_ascii_arriva_intero` and
/// `test_esegui_moviola_lancia_la_cli_dal_repo_in_utf8`: on a new synthetic project, with its own git and remote and
/// no milestone, a tick of the controller with the product's moviola finds a snapshot due, gathers the facts and
/// starts the chronicler; the fake agent records a milestone whose text is past ASCII, `in_breve` included, from
/// stdin, and commits it. After it the milestone is in the moviola, whole, its commit is on the remote, and `due`
/// says why no other is due today in the catalog's Italian, whole. The product's moviola runs in the controller's
/// process, not as a command it starts, so no timeout of the prototype's `esegui_moviola` has a counterpart: D1
/// covers a long call.
#[test]
fn a_tick_on_a_new_project_ends_with_a_milestone_recorded_and_committed() {
    common::built(&BINARIES);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("chronicler-end-to-end");
    if root.exists() {
        remove(&root);
    }
    let (project, remote) = (root.join("project"), root.join("remote.git"));
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "-q", "--bare", "-b", "main"], None);
    git(&project, &["init", "-q", "-b", "main"], None);
    // The product's git passes on no identity of the environment: the project's own configuration gives it, with no
    // signing, no hooks and no line-break conversion.
    for (key, value) in [
        ("user.name", "t"),
        ("user.email", "t@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
        ("core.hooksPath", ".git/no-hooks"),
    ] {
        git(&project, &["config", key, value], None);
    }
    fs::write(project.join("README.md"), "A synthetic project.\n").unwrap();
    git(&project, &["add", "-A"], None);
    git(
        &project,
        &["commit", "-q", "-m", "first"],
        Some("2026-10-20T09:00:00Z"),
    );
    let remote_path = remote.display().to_string();
    git(&project, &["remote", "add", "origin", &remote_path], None);
    git(&project, &["push", "-q", "-u", "origin", "main"], None);
    let registry = root.join("registry.json");
    fs::write(
        &registry,
        json!([{"id": "p", "cartella": project.display().to_string()}]).to_string(),
    )
    .unwrap();
    let issues = root.join("issues.json");
    fs::write(&issues, "[]").unwrap();

    let now = instant(22, 19, 5);
    let title = "Così è già fatto → è «verde»";
    let in_brief = "Il progetto è all'inizio: c'è un primo commit, e la prossima tappa è già scritta → «verde».";
    let record = json!({"tipo": "milestone", "direzione": "principale", "genitori": [], "titolo": title,
        "salute": "in salute",
        "autore": {"ruolo": "cronista", "agente": "claude", "modello": "sonnet", "sessione": null},
        "snapshot": {"cambiato": ["à"], "direzione": "ì", "decisioni_aperte": [], "rischi": [], "prossimo": "→ ù",
            "in_breve": in_brief}});
    let agent = Arc::new(Agent {
        run: Run {
            root: root.clone(),
            registry,
            issues: IssuesFrom::File(issues.clone()),
            now: now.clone(),
        },
        record: record.to_string(),
        prompts: Mutex::new(Vec::new()),
        ran: Mutex::new(Vec::new()),
    });
    let product_moviola = || {
        TrackerMoviola::new(Language::En)
            .with_issues(issues.clone())
            .with_links(LinkSettings::default())
    };
    let mut case = Case::new(
        "end-to-end",
        Setup {
            active: Some(vec![Ok(Projects::from([(
                "p".to_owned(),
                Some(project.display().to_string()),
            )]))]),
            moviola: Some(Arc::new(product_moviola())),
            surface: Some(agent.clone()),
            ..Setup::new()
        },
    );
    let record = case.at(22, 19, 5);
    assert_eq!(rows(&record), pairs(&[("p", "lanciata")]), "{record}");
    let row = &chronicler_voice(&record)["progetti"][0];
    assert_eq!(
        (&row["dovuto"], &row["tipo"]),
        (&json!(true), &json!("periodic"))
    );
    assert!(
        row["motivo"].as_str().unwrap().contains("no milestone"),
        "{row}"
    );
    let prompts = agent.prompts.lock().unwrap().clone();
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].contains("\"due\":true"), "{}", prompts[0]);
    let ran = agent.ran.lock().unwrap();
    assert_eq!(ran.len(), 2, "record and commit");
    for done in ran.iter() {
        assert_eq!(done.exit, Some(0), "{}", done.stderr);
    }

    let moviola_folder = project.join(".regia").join("moviola");
    let lines = fs::read_to_string(moviola_folder.join("milestones.jsonl")).unwrap();
    let line: Value = serde_json::from_str(lines.lines().next().unwrap()).unwrap();
    assert_eq!(line["titolo"], title);
    let id = line["id"].as_str().unwrap().to_owned();
    let sidecar: Value = serde_json::from_str(
        &fs::read_to_string(moviola_folder.join(line["snapshot"].as_str().unwrap())).unwrap(),
    )
    .unwrap();
    assert_eq!(
        (
            &sidecar["prossimo"],
            &sidecar["cambiato"],
            &sidecar["in_breve"]
        ),
        (&json!("→ ù"), &json!(["à"]), &json!(in_brief))
    );

    let committed: Value = serde_json::from_str(&ran[1].stdout).unwrap();
    assert_eq!(committed["dossier"]["outcome"], "pushed", "{committed}");
    assert_eq!(
        stdout(git(&project, &["log", "-1", "--format=%s"], None)).trim_end(),
        format!("p: moviola {id}")
    );
    assert_eq!(
        stdout(git(&project, &["rev-parse", "HEAD"], None)),
        stdout(git(&remote, &["rev-parse", "main"], None)),
        "on the remote"
    );
    assert_eq!(
        stdout(git(
            &project,
            &["status", "--porcelain", "--untracked-files=all"],
            None
        )),
        "",
        "nothing left out of the commit"
    );

    // A change after the milestone, the same day: the daily cap holds the next snapshot back.
    fs::write(project.join("README.md"), "A synthetic project, changed.\n").unwrap();
    git(&project, &["add", "-A"], None);
    git(
        &project,
        &["commit", "-q", "-m", "second"],
        Some(&instant(22, 19, 30)),
    );
    let later = instant(22, 20, 0);
    let at = later.parse::<Timestamp>().unwrap();
    let due = TrackerMoviola::new(Language::It)
        .with_issues(issues)
        .with_links(LinkSettings::default())
        .due("p", Some(&project), at)
        .expect("due");
    assert!(!due.due);
    assert!(
        due.reason.contains("è già stato registrato oggi") && due.reason.contains(&id),
        "{}",
        due.reason
    );
}

// ---------- the tracker's issues, with no file of them (#826) ----------

/// The variable that makes [`the_moviola_on_the_tracker_in_this_process`] run, on the dossier it names, and the start of
/// its line: without it, it does nothing.
const ON_THE_TRACKER: &str = "REGIA_CHRONICLER_ON_THE_TRACKER";

/// The project of the command's cases.
const PROJECT: &str = "prova";

/// The moviola as `controller run` makes it, with neither a file of issues nor links of its own: on one line, what it
/// says is due and the facts it gathers, each an answer or the error in its place. The issues' variable, the state
/// folder and `gh` are the process's, which the other tests of this file share: so it runs in a process of its own,
/// started by [`Run::chronicler`], never by hand.
#[test]
#[ignore = "run by the tests on the tracker's issues, in a process of its own"]
fn the_moviola_on_the_tracker_in_this_process() {
    let Some(folder) = std::env::var_os(ON_THE_TRACKER).map(PathBuf::from) else {
        return;
    };
    let now = std::env::var(env_var("NOW")).expect("the run's clock");
    let now = now.parse::<Timestamp>().expect("an instant");
    let moviola = TrackerMoviola::new(Language::detect());
    let said = |answer: Result<Value, String>| answer.unwrap_or_else(|why| json!({"error": why}));
    let due = moviola.due(PROJECT, Some(&folder), now);
    let facts = moviola.collect(PROJECT, &folder, now);
    println!(
        "{ON_THE_TRACKER} {}",
        json!({"due": said(due.map(|due| due.json())), "collect": said(facts)})
    );
}

impl Run {
    /// What the chronicler's moviola says of the dossier `project`.
    fn chronicler(&self, project: &Path) -> Value {
        let args = [
            "the_moviola_on_the_tracker_in_this_process",
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ]
        .map(str::to_owned);
        let this = std::env::current_exe().expect("this test file");
        let launch = own_folders(
            regia_exec::harness::launch(&this, &args, &self.root),
            &self.root.join("rt"),
        );
        let ran = self.start(launch.env(ON_THE_TRACKER, project), None);
        let (_, said) = ran
            .stdout
            .lines()
            .find_map(|line| line.split_once(ON_THE_TRACKER))
            .unwrap_or_else(|| panic!("no answer: {}{}", ran.stdout, ran.stderr));
        serde_json::from_str(said.trim()).expect("the answer is JSON")
    }

    /// What `moviola due` and `moviola collect` say, in the same shape.
    fn command(&self) -> Value {
        let [due, collect] = ["due", "collect"].map(|command| {
            let ran = self.product(&["moviola", command, "--project", PROJECT], None);
            match ran.exit {
                Some(0) => serde_json::from_str(&ran.stdout).expect("the command prints JSON"),
                _ => json!({"error": ran.stderr.trim_end().strip_prefix("error: ")}),
            }
        });
        json!({"due": due, "collect": collect})
    }
}

/// The command's case whose scenario this is, as the prototype recorded it (`moviola_write.rs`): the tracker's
/// configuration it was given, and the issues it found.
fn recorded_case() -> (String, Value) {
    let recording: Value = read_json(&command_fixtures().join("oracle.json"));
    let steps = recording["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "cli-own-collect-from-the-tracker")
        .expect("the command's case on the tracker")["steps"]
        .as_array()
        .unwrap();
    let step = |key: &str, value: &str| steps.iter().find(|step| step[key] == value).unwrap();
    (
        step("path", "rt/tracker.json")["text"]
            .as_str()
            .unwrap()
            .to_owned(),
        step("op", "command")["expected"]["result"]["stdout"]["issue"].clone(),
    )
}

fn command_fixtures() -> PathBuf {
    workspace_root().join("fixtures").join("moviola-write")
}

/// What was said on a tracker, and the log of the fake `gh` that answered for it.
struct Said {
    answer: Value,
    calls: String,
}

impl Said {
    /// The read went through the fake: `call` is in its log.
    fn through_the_fake(&self, call: &str) -> bool {
        self.calls.lines().any(|line| line == call)
    }
}

/// What the chronicler and the command say, in this order, of a dossier with one commit whose issues are on the tracker
/// that `answers`, a file of the command's fixtures, plays. Each has a fake `gh` of its own.
fn on_the_tracker(label: &str, answers: &str) -> [Said; 2] {
    common::built(&BINARIES);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("chronicler-on-the-tracker")
        .join(label);
    if root.exists() {
        remove(&root);
    }
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(root.join("rt")).unwrap();
    fs::write(root.join("rt").join("tracker.json"), recorded_case().0).unwrap();
    git(&project, &["init", "-q"], None);
    fs::write(project.join("a.txt"), "a").unwrap();
    git(&project, &["add", "-A"], None);
    git(
        &project,
        &["commit", "-q", "-m", "first"],
        Some("2026-10-18T09:00:00Z"),
    );
    let registry = root.join("registry.json");
    fs::write(
        &registry,
        json!([{"id": PROJECT, "cartella": project.display().to_string()}]).to_string(),
    )
    .unwrap();
    let said = |reader: &str, ask: &dyn Fn(&Run) -> Value| {
        let (gh, log) = fake_gh_for_run(&root.join(reader), &command_fixtures().join(answers));
        let answer = ask(&Run {
            root: root.clone(),
            registry: registry.clone(),
            issues: IssuesFrom::Tracker(gh),
            now: "2026-10-20T12:00:00Z".to_owned(),
        });
        let calls = fs::read_to_string(log).unwrap_or_default();
        Said { answer, calls }
    };
    [
        said("chronicler", &|run| run.chronicler(&project)),
        said("command", &Run::command),
    ]
}

/// With no file of issues, neither its own nor the variable's, the chronicler's moviola reads the tracker and finds what
/// the command finds: the same `due`, the same facts, and the prototype's issues among them, so that the two copies of
/// the read are not wrong together.
#[test]
fn the_chronicler_reads_on_the_tracker_the_facts_of_the_command() {
    let [chronicler, command] = on_the_tracker("facts", "responses.json");
    assert_eq!(chronicler.answer, command.answer);
    let numbers = |issues: &Value, key: &str| -> Vec<u64> {
        let issues = issues.as_array().expect("a list of issues");
        assert!(!issues.is_empty());
        issues
            .iter()
            .map(|issue| issue[key].as_u64().unwrap())
            .collect()
    };
    let (found, recorded) = (&chronicler.answer["collect"]["issues"], recorded_case().1);
    for (theirs, ours) in [("chiuse", "closed"), ("cambiate", "changed")] {
        assert_eq!(
            numbers(&found[ours], "number"),
            numbers(&recorded[theirs], "numero"),
            "{ours}"
        );
    }
    for said in [&chronicler, &command] {
        assert!(said.through_the_fake("issues-all 0"), "{:?}", said.calls);
    }
}

/// A tracker that does not answer is an error of both reads, the command's with the reason `gh` gave: the chronicler
/// does not take it for a project where nothing happened.
#[test]
fn a_tracker_that_does_not_answer_tells_the_chronicler_why() {
    let [chronicler, command] = on_the_tracker("down", "responses-down.json");
    assert_eq!(chronicler.answer, command.answer);
    let down: Value = read_json(&command_fixtures().join("responses-down.json"));
    let reason = down["fail"]["error"].as_str().unwrap().trim();
    for read in ["due", "collect"] {
        let why = chronicler.answer[read]["error"].as_str();
        assert!(
            why.is_some_and(|why| why.ends_with(reason)),
            "{read}: {}",
            chronicler.answer
        );
    }
    for said in [&chronicler, &command] {
        assert!(said.through_the_fake("api fail"), "{:?}", said.calls);
    }
}
