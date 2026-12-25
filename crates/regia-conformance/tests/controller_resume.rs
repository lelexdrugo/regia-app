//! The resume of the sessions a usage limit stopped (#470, F28): the prototype's cases of
//! `tools/tests/test_sospese_controller.py` on the engine's tick, with the state's own database under `target/`, an
//! injected clock that does not move inside a tick (the prototype's `Orologio`), synthetic transcripts with the shape of
//! real ones (never real ones), and the precheck, the launch, the resume and the app's index faked:
//!
//! - `GiroConSospese`, `ProgettoOccupato`, `OrcaMaiViaCli`, `OptInDelTitolare`, `Riavvio`, `SenzaSospese`: 28 cases;
//! - `test_con_una_sospesa_non_lancia_nulla_e_non_segna_il_giorno` of `test_controller_seguito.py`, with the scheduled
//!   operations after the resume (#469/V14);
//! - Acceptance 1 of #470: a session stopped by the limit is resumed once, and only after the hour of its reset.
//!
//! The values are the prototype's words, so a word the format changes fails here. The prototype's `rilascia --tutte` is
//! a command without a name in the facade table yet (✋C): its case writes the release with the library.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use jiff::civil::DateTime;
use jiff::tz::Offset;
use regia_agents::{
    ChatHost, Dry, Env, Known, LaunchError, LaunchRequest, LaunchSurface, Messenger, OrcaWorkers,
    ProbeConsent, Receipt, StatusMessage, SurfaceKind, WakeOutcome, WakeUp, claude_slug,
};
use regia_controller::engine::native::{StoreLock, StoreSignals, StoreSteps, new_record};
use regia_controller::engine::{
    BeforePrecheck, Controller, Folders, Host, LaunchedStep, Liveness, Options, Ports, Precheck,
    PrecheckRun, StateError, StepReceipt, Steps, TickContext, TickError,
};
use regia_controller::resident::{
    Config, Console, Exit, HostPorts, Notice, Resident, Sleep, Summary,
};
use regia_controller::resume::{
    OptIn, Resume, ResumeReceipt, Resumer, Settings, app_sender, read_opt_in, release, releases,
};
use regia_controller::schedule::{ChatAgent, ChatSurface, Operations, Source, StoreSchedule};
use regia_core::time::from_micros;
use regia_exec::{Pin, Program};
use regia_i18n::{Catalog, Language};
use regia_store::{
    Clock as _, CursorName, Holder, LockStatus, ManualClock, ProjectId, Store, Ttl, WallTime,
};
use serde_json::{Map, Value, json};

const T0: f64 = 1_792_000_000.0;
/// The limit was written an hour ago; its hour is half an hour ahead, or ten minutes past.
const LIMIT_T: f64 = T0 - 3600.0;
const WAITING: f64 = T0 + 1800.0;
const PAST: f64 = T0 - 600.0;
const SID: &str = "aaaaaaaa-1111-2222-3333-444444444444";
const CWD: &str = "C:\\Users\\prova\\progetto";
const HOLDER: &str = "controller-resume-test";

fn reserved() -> ProjectId {
    ProjectId::new("controller").unwrap()
}

fn registry_name() -> CursorName {
    CursorName::new("passi").unwrap()
}

fn ttl() -> Ttl {
    Ttl::from_secs(600).unwrap()
}

/// The prototype's `_iso`: UTC, to the second.
fn iso(at: f64) -> String {
    regia_agents::suspension::iso(at).unwrap()
}

// ---------- the transcripts, as `test_sospese.py` builds them ----------

fn stamp(at: f64) -> String {
    #[allow(clippy::cast_possible_truncation)]
    let utc = jiff::Timestamp::from_microsecond((at * 1e6) as i64).unwrap();
    utc.strftime("%Y-%m-%dT%H:%M:%S.000Z").to_string()
}

fn user(at: f64, text: &str, sid: &str, entrypoint: &str) -> Value {
    json!({"type": "user", "timestamp": stamp(at), "sessionId": sid, "cwd": CWD, "entrypoint": entrypoint,
           "message": {"role": "user", "content": [{"type": "text", "text": text}]}})
}

fn answer(at: f64, text: &str, sid: &str, entrypoint: &str) -> Value {
    json!({"type": "assistant", "timestamp": stamp(at), "sessionId": sid, "cwd": CWD, "entrypoint": entrypoint,
           "message": {"role": "assistant", "model": "claude-test", "content": [{"type": "text", "text": text}]}})
}

/// The limit as Claude Code writes it: a synthetic message, a 429, `quotaLimits`.
fn limit(at: f64, resets: f64, sid: &str, entrypoint: &str) -> Value {
    json!({"type": "assistant", "timestamp": stamp(at), "sessionId": sid, "cwd": CWD, "entrypoint": entrypoint,
           "message": {"role": "assistant", "model": "<synthetic>", "stop_reason": "stop_sequence",
                       "content": [{"type": "text", "text": "You've hit your session limit \u{b7} resets 11pm (Europe/Rome)"}]},
           "apiError": "usage_limit_reached", "error": "rate_limit", "isApiErrorMessage": true, "apiErrorStatus": 429,
           "quotaLimits": {"status": "rejected", "resetsAt": resets, "rateLimitType": "five_hour", "isUsingOverage": false},
           "apiErrorParams": {"rate_limit_info": {"status": "rejected", "resetsAt": resets}}})
}

/// The entries Claude Code writes around the messages, which do not change the session's state.
fn around(at: f64) -> Vec<Value> {
    [
        "queue-operation",
        "last-prompt",
        "mode",
        "cost-state",
        "attachment",
    ]
    .iter()
    .map(|kind| json!({"type": kind, "timestamp": stamp(at)}))
    .collect()
}

fn notice(at: f64, sid: &str, entrypoint: &str) -> Value {
    user(
        at,
        "<task-notification>\n<task-id>abc</task-id>\n</task-notification>",
        sid,
        entrypoint,
    )
}

fn write(path: &Path, entries: &[Value]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text: String = entries.iter().map(|entry| format!("{entry}\n")).collect();
    fs::write(path, text).unwrap();
}

fn append(path: &Path, entries: &[Value]) {
    let mut all: Vec<Value> = fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    all.extend(entries.iter().cloned());
    write(path, &all);
}

fn touch(path: &Path, at: f64) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs_f64(at))
        .unwrap();
}

// ---------- the fakes ----------

/// The prototype's `PrecheckFinto`: its answers in order, the last for the rest; it counts its calls.
struct FakePrecheck {
    answers: Mutex<Vec<PrecheckRun>>,
    calls: AtomicUsize,
}

impl Precheck for FakePrecheck {
    fn run(&self, _projects: &[String], _timeout_s: f64) -> PrecheckRun {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let mut answers = self.answers.lock().unwrap();
        if answers.len() > 1 {
            answers.remove(0)
        } else {
            answers[0].clone()
        }
    }
}

/// The prototype's `LAVORO`: work for `projects`.
fn work(projects: &[&str]) -> PrecheckRun {
    let entries: Vec<Value> = projects.iter().map(|id| json!({"id": id, "esito": "new-activity", "motivo": "pronti", "eventi": 1, "pronti": 1})).collect();
    let line = json!({"v": 1, "outcome": "new-activity", "exit": 0, "motivo": "pronti", "cursore": [], "payload": {"progetti": entries}, "t": "2026-10-21T10:00:00Z"});
    PrecheckRun::from_output(Some(0), &line.to_string())
}

struct FakeFolders(String);

impl Folders for FakeFolders {
    fn folders(&self) -> Result<BTreeMap<String, Option<String>>, String> {
        Ok(["a", "b"]
            .iter()
            .map(|id| ((*id).to_owned(), Some(self.0.clone())))
            .collect())
    }
}

/// The prototype's `LancioFinto`: a receipt with a pid and a session, nothing started.
struct FakeSurface {
    pid: Option<u32>,
    launched: Mutex<Vec<String>>,
}

impl LaunchSurface for FakeSurface {
    fn kind(&self) -> SurfaceKind {
        SurfaceKind::Cli
    }

    fn launch(&self, request: &LaunchRequest) -> Result<Receipt, LaunchError> {
        let project = request.label.as_str().to_owned();
        self.launched.lock().unwrap().push(project.clone());
        let mut receipt = Dry::new().launch(request)?;
        receipt.surface = SurfaceKind::Cli;
        receipt.pid = self.pid;
        receipt.session = Some(format!("sess-{project}"));
        receipt.request = None;
        Ok(receipt)
    }

    fn wake(&self) -> WakeOutcome {
        WakeOutcome::fake()
    }
}

/// The processes alive: those of the set, or every one.
#[derive(Default)]
struct FakeLiveness {
    alive: Mutex<BTreeSet<u32>>,
    all: AtomicBool,
}

impl Liveness for FakeLiveness {
    fn alive(&self, pid: u32) -> bool {
        self.all.load(Ordering::SeqCst) || self.alive.lock().unwrap().contains(&pid)
    }
}

/// The prototype's `RiprendiFinto`: the sessions it was asked to resume; a receipt with pid 7000 + n, or the error.
#[derive(Default)]
struct FakeResumer {
    calls: Mutex<Vec<String>>,
    error: Mutex<Option<String>>,
    /// What the agent writes in the transcript once resumed, as a real one would.
    answers: Mutex<Option<PathBuf>>,
}

impl FakeResumer {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Resumer for FakeResumer {
    fn resume(&self, record: &Map<String, Value>) -> Result<ResumeReceipt, String> {
        let session = ["sessione_resume", "sessione"]
            .iter()
            .find_map(|key| {
                record
                    .get(*key)
                    .and_then(Value::as_str)
                    .filter(|text| !text.is_empty())
            })
            .unwrap_or_default()
            .to_owned();
        let n = {
            let mut calls = self.calls.lock().unwrap();
            calls.push(session.clone());
            calls.len()
        };
        if let Some(error) = self.error.lock().unwrap().clone() {
            return Err(error);
        }
        if let Some(path) = self.answers.lock().unwrap().as_ref() {
            append(
                path,
                &[
                    user(T0 + 1.0, "Continue where you left off", &session, "sdk-cli"),
                    answer(T0 + 2.0, "riprendo", &session, "sdk-cli"),
                ],
            );
        }
        let pid = u32::try_from(7000 + n).unwrap();
        Ok(ResumeReceipt {
            pid: Some(pid),
            log: Some(format!("ripresa-{n}.log")),
            session: Some(session),
            transcript: None,
        })
    }
}

/// The prototype's `cerca_orca`: what the app's index answers, `{}` by default (it answers, and knows no chat).
struct FakeHost(Mutex<Option<Known>>);

impl ChatHost for FakeHost {
    fn known(&self, _folder: &str) -> Option<Known> {
        self.0.lock().unwrap().clone()
    }
}

// ---------- a case ----------

/// How a step is registered, as the prototype's `passo` writes it.
struct StepOf {
    adapter: &'static str,
    origin: &'static str,
    pid: Option<u32>,
    state: &'static str,
    surface_session: Option<&'static str>,
    started: f64,
}

impl Default for StepOf {
    fn default() -> StepOf {
        StepOf {
            adapter: "cli",
            origin: "controller",
            pid: None,
            state: "lanciato",
            surface_session: None,
            started: T0 - 7200.0,
        }
    }
}

struct Case {
    folder: PathBuf,
    work: PathBuf,
    claude: PathBuf,
    clock: ManualClock,
    store: Store,
    holder: Holder,
    precheck: Arc<FakePrecheck>,
    surface: Arc<FakeSurface>,
    liveness: Arc<FakeLiveness>,
    resumer: Arc<FakeResumer>,
    host: Arc<FakeHost>,
    /// How the resume's messages are sent (#576): nowhere by default.
    messenger: Option<Arc<dyn Messenger>>,
    /// The outcomes another writer of the registry meddles with at the next start (#576/V12): none by default.
    meddling: Vec<&'static str>,
    /// Whether another controller takes the lock once the tick saved and read the registry again (#938): no by default.
    steal: bool,
    /// That other controller, once the controller is started with `steal`.
    thief: Option<Arc<Thief>>,
    steps: Option<Arc<StoreSteps>>,
    controller: Option<Controller>,
}

impl Case {
    fn new(label: &str) -> Case {
        let folder = regia_conformance::prepare_state_dir(&format!("resume-{label}"));
        let work = folder.join("work");
        fs::create_dir_all(&work).unwrap();
        let clock = ManualClock::fixed(WallTime::from_unix_secs_f64(T0).unwrap());
        let store = Store::at(&folder).unwrap().with_clock(clock.clone());
        Case {
            claude: folder.join("claude"),
            work,
            clock,
            store,
            holder: Holder::new(HOLDER).unwrap(),
            precheck: Arc::new(FakePrecheck {
                answers: Mutex::new(vec![work_of_two()]),
                calls: AtomicUsize::new(0),
            }),
            surface: Arc::new(FakeSurface {
                pid: Some(4242),
                launched: Mutex::new(Vec::new()),
            }),
            liveness: Arc::new(FakeLiveness::default()),
            resumer: Arc::new(FakeResumer::default()),
            host: Arc::new(FakeHost(Mutex::new(Some(Known::new())))),
            messenger: None,
            meddling: Vec::new(),
            steal: false,
            thief: None,
            steps: None,
            controller: None,
            folder,
        }
    }

    fn work_text(&self) -> String {
        self.work.display().to_string()
    }

    fn env(&self) -> Env {
        Env::from_pairs([("CLAUDE_CONFIG_DIR", self.claude.as_os_str())])
    }

    fn transcript_path(&self, name: &str) -> PathBuf {
        self.claude
            .join("projects")
            .join(claude_slug(&self.work))
            .join(format!("{name}.jsonl"))
    }

    fn transcript(&self, name: &str, entries: &[Value]) -> PathBuf {
        let path = self.transcript_path(name);
        write(&path, entries);
        path
    }

    /// The registry as stored, by key.
    fn registry(&self) -> Map<String, Value> {
        let doc = self.store.cursor(&reserved(), &registry_name()).unwrap();
        doc.get("passi")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    }

    fn put(&self, key: String, record: Value) {
        let mut records = self.registry();
        records.insert(key, record);
        self.store
            .write_cursor(
                &reserved(),
                &registry_name(),
                json!({"v": 1, "passi": records}),
            )
            .unwrap();
    }

    /// The prototype's `passo`: a step already in the registry, as the controller writes it at the launch, with its
    /// transcript.
    fn step(&self, project: &str, name: &str, entries: &[Value], of: &StepOf) -> String {
        let path = self.transcript(name, entries);
        let receipt = StepReceipt {
            adapter: of.adapter.to_owned(),
            agent: "claude".to_owned(),
            model: None,
            effort: None,
            session: Some(name.to_owned()),
            transcript: Some(path.display().to_string()),
            pid: of.pid,
            log: None,
            started: true,
            surface_session: of.surface_session.map(str::to_owned),
            marker: (of.adapter == "orca").then(|| "prompt".to_owned()),
        };
        let folder = self.work_text();
        let (key, mut record) = new_record(
            &LaunchedStep {
                project,
                folder: &folder,
                prompt: "prompt",
                receipt: &receipt,
            },
            of.started,
        );
        record["origine"] = json!(of.origin);
        record["stato"] = json!(of.state);
        self.put(key.clone(), record);
        key
    }

    /// The prototype's `sospesa`: the limit followed by the entries around it and a subagent's notice; `claude -p`
    /// writes the entrypoint `sdk-cli`, the app's chats `sdk-ts`.
    fn suspended(&self, name: &str, project: &str, resets: f64, of: &StepOf) -> String {
        let entrypoint = if of.adapter == "orca" {
            "sdk-ts"
        } else {
            "sdk-cli"
        };
        let mut entries = vec![
            user(LIMIT_T - 60.0, "passo", name, entrypoint),
            answer(LIMIT_T - 30.0, "fatto", name, entrypoint),
            limit(LIMIT_T, resets, name, entrypoint),
        ];
        entries.extend(around(LIMIT_T + 1.0));
        entries.push(notice(LIMIT_T + 200.0, name, entrypoint));
        self.step(project, name, &entries, of)
    }

    /// A step on the app, with the app's id of its chat.
    fn app() -> StepOf {
        StepOf {
            adapter: "orca",
            surface_session: Some("claude_o_1"),
            ..StepOf::default()
        }
    }

    /// The controller of a run: the registry read once the lock is taken, the steps still launched back in memory, the
    /// resume first and then the hooks given.
    fn start(
        &mut self,
        settings: Settings,
        opt_in: Option<OptIn>,
        more: Vec<Box<dyn regia_controller::engine::BeforePrecheck>>,
    ) {
        let _ = self.store.release_lock(&reserved(), &self.holder);
        assert!(
            self.store
                .acquire_lock(&reserved(), &self.holder, ttl())
                .unwrap()
                .is_ok()
        );
        let steps = Arc::new(StoreSteps::new(self.store.clone(), self.holder.clone()));
        steps.load().unwrap();
        let registry: Arc<dyn Steps> = if self.meddling.is_empty() {
            steps.clone()
        } else {
            Arc::new(Meddling {
                inner: steps.clone(),
                store: self.store.clone(),
                armed: Mutex::new(std::mem::take(&mut self.meddling)),
            })
        };
        let registry: Arc<dyn Steps> = if self.steal {
            let thief = Arc::new(Thief {
                inner: registry,
                store: self.store.clone(),
                holder: self.holder.clone(),
                saved: AtomicBool::new(false),
                at_theft: Mutex::new(None),
                saves_after: AtomicUsize::new(0),
            });
            self.thief = Some(thief.clone());
            thief
        } else {
            registry
        };
        let ports = Ports {
            clock: Arc::new(self.clock.clone()),
            precheck: self.precheck.clone(),
            folders: Arc::new(FakeFolders(self.work_text())),
            liveness: self.liveness.clone(),
            surface: self.surface.clone(),
            lock: Arc::new(StoreLock::new(self.store.clone(), self.holder.clone())),
            signals: Arc::new(StoreSignals::new(self.store.clone(), self.holder.clone())),
            steps: registry,
            ids: Arc::new(|| "id-fixed".to_owned()),
        };
        let mut resume = Resume::new(
            &self.folder,
            self.env(),
            self.resumer.clone(),
            self.host.clone(),
        )
        .with_settings(settings)
        .with_pid(1);
        if let Some(opt_in) = opt_in {
            resume = resume.with_opt_in(opt_in);
        }
        if let Some(messenger) = &self.messenger {
            resume = resume.with_messenger(messenger.clone());
        }
        let mut controller = Controller::new(
            Options::default(),
            ports,
            WakeUp::new(ProbeConsent::Refused),
        )
        .with_before_precheck(Box::new(resume));
        for hook in more {
            controller = controller.with_before_precheck(hook);
        }
        for step in steps.launched_steps(T0) {
            controller.restore(step);
        }
        self.steps = Some(steps);
        self.controller = Some(controller);
    }

    /// The prototype's `ctl()` with the opt-in empty, then `prendi_lock`.
    fn ctl(&mut self) {
        self.start(Settings::default(), Some(OptIn::default()), Vec::new());
    }

    fn tick(&mut self) -> Value {
        self.controller
            .as_mut()
            .expect("a controller")
            .tick(false)
            .expect("a tick")
    }

    fn advance(&self, secs: f64) {
        self.clock.advance(secs);
    }

    fn launched(&self) -> Vec<String> {
        self.surface.launched.lock().unwrap().clone()
    }

    fn prechecks(&self) -> usize {
        self.precheck.calls.load(Ordering::SeqCst)
    }

    /// `da-riprendere.json`, as the brief reads it.
    fn to_resume(&self) -> Option<Value> {
        fs::read(self.folder.join("da-riprendere.json"))
            .ok()
            .map(|bytes| serde_json::from_slice(&bytes).unwrap())
    }

    fn first_to_resume(&self) -> Value {
        self.to_resume().unwrap()["sessioni"][0].clone()
    }

    fn status(&self, record: &Value) -> Value {
        let host = Host {
            pid: 1,
            holder: HOLDER.to_owned(),
            started: T0,
            interval_s: 900.0,
        };
        self.controller.as_ref().unwrap().status(record, &host)
    }

    fn the_record(&self) -> Value {
        self.registry().values().next().cloned().unwrap()
    }
}

fn work_of_two() -> PrecheckRun {
    work(&["a", "b"])
}

fn actions(record: &Value) -> BTreeMap<String, String> {
    record["progetti"]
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

fn decision(record: &Value) -> &str {
    record["decisione"].as_str().unwrap_or_default()
}

// ---------- GiroConSospese ----------

/// `test_sospesa_scaduta_una_ripresa_nessun_lancio_e_il_precheck_non_parte`.
#[test]
fn a_session_past_its_hour_is_resumed_nothing_launches_and_the_precheck_does_not_run() {
    let mut case = Case::new("past-resumed");
    case.suspended(
        "s-a",
        "a",
        PAST,
        &StepOf {
            pid: Some(4242),
            ..StepOf::default()
        },
    );
    case.ctl();
    let record = case.tick();
    assert_eq!(decision(&record), "ripresa");
    assert_eq!(case.resumer.calls(), ["s-a"]);
    assert!(case.launched().is_empty());
    assert_eq!(
        case.prechecks(),
        0,
        "no precheck: the series of a stall does not grow"
    );
    assert_eq!(record["lanciati"], json!([]));
    let resume = &record["riprese"][0];
    assert_eq!(
        (
            &resume["sessione"],
            &resume["adapter"],
            &resume["attesa"],
            &resume["effettivo"],
            &resume["pid"]
        ),
        (
            &json!("s-a"),
            &json!("cli"),
            &json!(iso(PAST)),
            &json!(iso(T0)),
            &json!(7001)
        )
    );
    assert_eq!(
        Summary::of(&record).resumes,
        [("s-a".to_owned(), "cli".to_owned())],
        "the summary says `ripresa: s-a (cli)`"
    );
    let stored = case.the_record();
    assert_eq!(
        (&stored["stato"], &stored["pid"]),
        (&json!("in-ripresa"), &json!(7001))
    );
}

/// `test_sospesa_non_scaduta_non_lancia_nulla_e_lo_dice_con_l_ora_attesa`.
#[test]
fn a_session_before_its_hour_launches_nothing_and_says_until_when() {
    let mut case = Case::new("waiting");
    case.suspended("s-a", "a", WAITING, &StepOf::default());
    case.ctl();
    let record = case.tick();
    assert_eq!(decision(&record), "attesa-sospesa");
    assert_eq!(
        record["attesa"],
        json!({"fino_a": iso(WAITING), "sessioni": 1})
    );
    assert!(case.resumer.calls().is_empty() && case.launched().is_empty() && case.prechecks() == 0);
    assert_eq!(
        Summary::of(&record).suspended_until,
        Some(iso(WAITING)),
        "the summary says `sospese fino a …`"
    );
}

/// `test_non_scaduta_e_scaduta_insieme_si_riprende_la_scaduta_e_non_si_lancia`.
#[test]
fn of_a_session_waiting_and_one_past_its_hour_the_past_one_is_resumed() {
    let mut case = Case::new("waiting-and-past");
    case.suspended("s-attesa", "a", WAITING, &StepOf::default());
    case.suspended("s-scaduta", "b", PAST, &StepOf::default());
    case.ctl();
    let record = case.tick();
    assert_eq!(
        (decision(&record), case.resumer.calls(), case.launched()),
        ("ripresa", vec!["s-scaduta".to_owned()], Vec::new())
    );
}

/// `test_una_sola_ripresa_per_giro_la_seconda_al_giro_dopo`.
#[test]
fn one_resume_a_tick_the_second_at_the_next_one() {
    let mut case = Case::new("one-a-tick");
    case.suspended("s-1", "a", PAST - 100.0, &StepOf::default());
    case.suspended("s-2", "b", PAST, &StepOf::default());
    case.liveness.all.store(true, Ordering::SeqCst);
    case.ctl();
    assert_eq!(decision(&case.tick()), "ripresa");
    assert_eq!(case.resumer.calls(), ["s-1"], "the oldest first");
    assert_eq!(decision(&case.tick()), "ripresa");
    assert_eq!(case.resumer.calls(), ["s-1", "s-2"]);
    assert!(case.launched().is_empty());
    assert_eq!(case.prechecks(), 0);
}

/// `test_ripresa_riuscita_poi_il_precheck_riprende_a_lanciare`.
#[test]
fn once_the_resume_answered_the_precheck_launches_again() {
    let mut case = Case::new("resumed-then-launch");
    let key = case.suspended(
        "s-a",
        "a",
        PAST,
        &StepOf {
            pid: Some(4242),
            ..StepOf::default()
        },
    );
    case.ctl();
    case.tick();
    // The session answers: its transcript no longer ends with the limit; the resumed process ended.
    append(
        &case.transcript_path("s-a"),
        &[
            user(T0 - 500.0, "Continue where you left off", "s-a", "sdk-cli"),
            answer(T0 - 400.0, "riprendo", "s-a", "sdk-cli"),
        ],
    );
    case.advance(900.0);
    let record = case.tick();
    assert_eq!(decision(&record), "lancio");
    assert_eq!(case.launched(), ["a"]);
    assert_eq!(case.registry()[&key]["stato"], "finito");
}

/// `test_ripresa_che_non_parte_si_ritenta_poi_passa_a_da_riprendere`.
#[test]
fn a_resume_that_does_not_start_is_tried_again_then_left_to_the_owner() {
    let mut case = Case::new("resume-fails");
    case.suspended("s-a", "a", PAST, &StepOf::default());
    *case.resumer.error.lock().unwrap() = Some("claude non trovato".to_owned());
    case.ctl();
    let first = case.tick();
    assert_eq!(
        (decision(&first), case.launched()),
        ("ripresa-errore", Vec::new())
    );
    assert!(
        first["ripresa_errore"]["errore"]
            .as_str()
            .unwrap()
            .contains("claude non trovato")
    );
    assert_eq!(decision(&case.tick()), "ripresa-errore");
    let third = case.tick();
    assert_ne!(
        decision(&third),
        "ripresa-errore",
        "two attempts failed: the owner's"
    );
    assert_eq!(case.resumer.calls().len(), 2);
    assert!(
        case.first_to_resume()["motivo"]
            .as_str()
            .unwrap()
            .contains("fallita")
    );
}

/// `test_ripresa_conclusa_con_limite_invariato_conta_come_fallita`.
#[test]
fn a_resume_that_ended_with_the_same_limit_counts_as_failed() {
    let mut case = Case::new("same-limit");
    case.suspended("s-a", "a", PAST, &StepOf::default());
    case.ctl();
    case.tick();
    case.tick();
    case.tick();
    assert_eq!(case.resumer.calls(), ["s-a", "s-a"]);
    assert!(
        case.first_to_resume()["motivo"]
            .as_str()
            .unwrap()
            .contains("fallita")
    );
}

// ---------- ProgettoOccupato ----------

/// `test_sospesa_che_il_controller_non_riprende_ferma_tutti_finche_c_e`: a chat of the app (not to resume from here)
/// past its hour; while one is stopped, nothing else starts.
#[test]
fn a_session_the_controller_does_not_resume_stops_everything_while_it_is_there() {
    let mut case = Case::new("app-stops-all");
    case.suspended(
        "s-a",
        "a",
        PAST,
        &StepOf {
            started: T0 - 4.0 * 3600.0,
            ..Case::app()
        },
    );
    case.ctl();
    let record = case.tick();
    assert_eq!(decision(&record), "attesa-da-riprendere");
    assert!(case.launched().is_empty() && case.prechecks() == 0 && case.resumer.calls().is_empty());
    assert_eq!(record["attesa_da_riprendere"][0]["sessione"], "s-a");
}

/// `test_con_solo_progetto_il_progetto_resta_occupato_oltre_il_lock_e_gli_altri_ripartono`.
#[test]
fn with_only_its_project_held_the_project_stays_busy_past_its_lock_and_the_others_go_on() {
    let mut case = Case::new("only-project");
    case.suspended(
        "s-a",
        "a",
        PAST,
        &StepOf {
            started: T0 - 4.0 * 3600.0,
            ..Case::app()
        },
    );
    assert!(
        !matches!(
            case.store
                .lock_status(&ProjectId::new("a").unwrap())
                .unwrap(),
            LockStatus::Held(_)
        ),
        "the project's own lock is gone"
    );
    case.start(
        Settings {
            only_project: true,
            ..Settings::default()
        },
        Some(OptIn::default()),
        Vec::new(),
    );
    let record = case.tick();
    assert_eq!(
        actions(&record),
        BTreeMap::from([
            ("a".to_owned(), "saltato-sospesa".to_owned()),
            ("b".to_owned(), "lanciato".to_owned())
        ])
    );
    assert_eq!(case.launched(), ["b"]);
    assert!(case.resumer.calls().is_empty());
}

/// `test_rilascio_del_titolare_sblocca_e_vale_solo_per_quel_limite`.
#[test]
fn the_owner_s_release_unblocks_and_holds_for_that_limit_only() {
    let mut case = Case::new("release");
    let key = case.suspended("s-a", "a", PAST, &Case::app());
    case.ctl();
    assert_eq!(decision(&case.tick()), "attesa-da-riprendere");
    // The owner closed the chat without the button.
    release(&case.folder, "s-a", T0).unwrap();
    let record = case.tick();
    assert_eq!(
        record["rilasci"],
        json!([{"progetto": "a", "sessione": "s-a"}])
    );
    assert_eq!(decision(&record), "lancio");
    assert_eq!(case.launched(), ["a"], "one step a tick, now also on `a`");
    assert!(releases(&case.folder).is_empty(), "the release is spent");
    assert_eq!(case.registry()[&key]["stato"], "finito");
    // The transcript still ends with the same limit: it does not open again.
    case.advance(900.0);
    assert_ne!(decision(&case.tick()), "attesa-da-riprendere");
    // A new limit of the same session opens it again.
    append(
        &case.transcript_path("s-a"),
        &[
            user(T0 + 100.0, "Continue where you left off", "s-a", "sdk-ts"),
            answer(T0 + 110.0, "fatto", "s-a", "sdk-ts"),
            limit(T0 + 200.0, T0 - 100.0, "s-a", "sdk-ts"),
        ],
    );
    case.advance(900.0);
    assert_eq!(decision(&case.tick()), "attesa-da-riprendere");
}

/// `test_rilascio_tutte_e_riga_di_comando`: the release of every session (the command line is ✋C: no name yet).
#[test]
fn a_release_of_every_session_closes_them_all() {
    let mut case = Case::new("release-all");
    case.suspended(
        "s-1",
        "a",
        PAST,
        &StepOf {
            surface_session: Some("claude_o_1"),
            ..Case::app()
        },
    );
    case.suspended(
        "s-2",
        "b",
        PAST - 5.0,
        &StepOf {
            surface_session: Some("claude_o_2"),
            ..Case::app()
        },
    );
    release(&case.folder, "*", T0).unwrap();
    assert_eq!(
        releases(&case.folder)
            .iter()
            .map(|(_, request)| request["sessione"].clone())
            .collect::<Vec<_>>(),
        [json!("*")]
    );
    case.ctl();
    let record = case.tick();
    assert_eq!(record["rilasci"].as_array().map(Vec::len), Some(2));
    assert_eq!(decision(&record), "lancio");
}

/// `test_rilascio_di_una_sessione_che_non_c_e_resta_un_giorno_poi_si_butta`.
#[test]
fn a_release_of_a_session_that_is_not_there_stays_a_day_then_goes() {
    let mut case = Case::new("release-unknown");
    let path = release(&case.folder, "mai-vista", T0).unwrap();
    case.ctl();
    case.tick();
    assert!(path.exists());
    case.advance(86_400.0 + 10.0);
    case.tick();
    assert!(!path.exists());
}

/// `test_passo_in_ripresa_tiene_occupato_il_progetto`: "Continue" written a minute ago, no answer yet.
#[test]
fn a_step_being_resumed_keeps_its_project_busy() {
    let mut case = Case::new("resuming-busy");
    case.step(
        "a",
        "s-r",
        &[
            limit(LIMIT_T, PAST, "s-r", "sdk-cli"),
            user(T0 - 60.0, "Continue where you left off", "s-r", "sdk-cli"),
        ],
        &StepOf::default(),
    );
    case.ctl();
    let record = case.tick();
    assert_eq!(
        actions(&record),
        BTreeMap::from([
            ("a".to_owned(), "saltato-sospesa".to_owned()),
            ("b".to_owned(), "lanciato".to_owned())
        ])
    );
}

// ---------- OrcaMaiViaCli ----------

/// `test_sessione_orca_scaduta_non_si_riprende_via_cli_e_finisce_in_da_riprendere`.
#[test]
fn a_session_of_the_app_past_its_hour_is_never_resumed_from_here_and_is_to_resume_by_hand() {
    let mut case = Case::new("app-to-resume");
    case.suspended("s-a", "a", PAST, &Case::app());
    case.ctl();
    let record = case.tick();
    assert!(case.resumer.calls().is_empty());
    assert!(record.get("riprese").is_none());
    let document = case.to_resume().unwrap();
    assert_eq!(document["sessioni"].as_array().map(Vec::len), Some(1));
    let voice = &document["sessioni"][0];
    assert_eq!(
        (
            &voice["progetto"],
            &voice["sessione"],
            &voice["adapter"],
            &voice["riprende"]
        ),
        (
            &json!("a"),
            &json!("s-a"),
            &json!("orca"),
            &json!(iso(PAST))
        )
    );
    assert!(voice["motivo"].as_str().unwrap().contains("Orca"));
    let how = voice["come"].as_str().unwrap();
    assert!(how.contains("pulsante Continue"));
    assert!(
        !how.replace("mai `claude --resume`", "")
            .contains("claude --resume"),
        "it does not suggest the command line"
    );
}

/// `test_transcript_di_chat_orca_anche_se_il_registro_dice_cli`.
#[test]
fn a_transcript_of_an_app_s_chat_is_never_resumed_even_if_the_registry_says_cli() {
    let mut case = Case::new("app-transcript");
    case.step(
        "a",
        "s-x",
        &[
            answer(LIMIT_T - 30.0, "fatto", SID, "sdk-ts"),
            limit(LIMIT_T, PAST, "s-x", "sdk-ts"),
        ],
        &StepOf::default(),
    );
    case.ctl();
    case.tick();
    assert!(case.resumer.calls().is_empty());
    assert!(
        case.first_to_resume()["motivo"]
            .as_str()
            .unwrap()
            .contains("sdk-ts")
    );
}

/// `test_orca_scaduta_ma_in_attesa_di_un_altra_sospesa_non_riprende_nulla`.
#[test]
fn a_session_of_the_app_past_its_hour_while_another_waits_resumes_nothing() {
    let mut case = Case::new("app-and-waiting");
    case.suspended("s-o", "a", PAST, &Case::app());
    case.suspended("s-c", "b", WAITING, &StepOf::default());
    case.ctl();
    let record = case.tick();
    assert_eq!(
        (decision(&record), case.resumer.calls()),
        ("attesa-sospesa", Vec::new())
    );
    assert_eq!(case.first_to_resume()["sessione"], "s-o");
}

/// `test_worker_di_orca_dei_nostri_passi_sono_da_riprendere_con_il_comando_orca`: a step on the app, registered with its
/// id; a worker that session started is stopped.
#[test]
fn the_workers_of_our_steps_on_the_app_are_to_resume_by_hand_with_the_app_s_command() {
    let mut case = Case::new("app-workers");
    case.step(
        "a",
        "s-passo",
        &[
            answer(T0 - 5000.0, "fatto", SID, "sdk-ts"),
            user(T0 - 4000.0, "fine", SID, "sdk-ts"),
        ],
        &StepOf {
            adapter: "orca",
            surface_session: Some("claude_ORC_1"),
            ..StepOf::default()
        },
    );
    let preamble = "You are a dispatched worker.\nYour coordinator's Orca session ID is: orca_session_id:claude_ORC_1\n\
                    orca orchestration send --type heartbeat --task-id task_0123456789ab --dispatch-id ctx_0123456789ab";
    let worker = case.transcript(
        "w-1",
        &[
            user(T0 - 3000.0, preamble, "w-1", "sdk-ts"),
            answer(LIMIT_T, "fatto", "w-1", "sdk-ts"),
            limit(LIMIT_T + 5.0, PAST, "w-1", "sdk-ts"),
        ],
    );
    touch(&worker, T0 - 3000.0);
    case.ctl();
    case.tick();
    let voice = case.first_to_resume();
    assert_eq!(
        (&voice["origine"], &voice["sessione"], &voice["progetto"]),
        (&json!("worker-orca"), &json!("w-1"), &json!("a"))
    );
    assert!(
        voice["comando_orca"]
            .as_str()
            .unwrap()
            .contains("--to dispatch:ctx_0123456789ab")
    );
    assert!(case.resumer.calls().is_empty());
}

// ---------- OptInDelTitolare ----------

impl Case {
    /// A chat of the owner, outside the regia, stopped.
    fn owners_chat(&self, name: &str) -> PathBuf {
        self.transcript(
            name,
            &[
                answer(LIMIT_T - 30.0, "fatto", name, "cli"),
                limit(LIMIT_T, PAST, name, "cli"),
            ],
        )
    }
}

/// `test_opt_in_vuoto_le_chat_del_titolare_sono_ignorate`.
#[test]
fn with_an_empty_opt_in_the_owner_s_chats_are_left_alone() {
    let mut case = Case::new("opt-in-empty");
    touch(&case.owners_chat("chat-1"), T0);
    case.ctl();
    let record = case.tick();
    assert_eq!(decision(&record), "lancio");
    assert_eq!(record["sospese"], json!([]));
    assert!(case.resumer.calls().is_empty());
    assert_eq!(case.to_resume().unwrap()["sessioni"], json!([]));
    assert!(
        case.registry()
            .values()
            .all(|record| !matches!(record["origine"].as_str(), Some("optin" | "worker-orca")))
    );
}

/// `test_opt_in_senza_file_nel_runtime_e_come_vuoto`.
#[test]
fn an_opt_in_without_its_file_in_the_state_folder_is_empty() {
    let mut case = Case::new("opt-in-no-file");
    case.owners_chat("chat-1");
    assert_eq!(
        read_opt_in(&case.folder.join("ripresa-optin.json")),
        OptIn::default()
    );
    case.start(Settings::default(), None, Vec::new());
    assert_eq!(decision(&case.tick()), "lancio");
}

/// `test_opt_in_per_id_si_riprende_se_orca_non_la_conosce`.
#[test]
fn a_session_allowed_by_its_id_is_resumed_when_the_app_does_not_know_it() {
    let mut case = Case::new("opt-in-by-id");
    touch(&case.owners_chat("chat-ok"), T0);
    case.start(
        Settings::default(),
        Some(OptIn {
            sessions: vec!["chat-ok".to_owned()],
            folders: Vec::new(),
        }),
        Vec::new(),
    );
    let record = case.tick();
    assert_eq!(
        (decision(&record), case.resumer.calls()),
        ("ripresa", vec!["chat-ok".to_owned()])
    );
    assert_eq!(record["riprese"][0]["adapter"], "cli");
}

/// `test_opt_in_di_una_chat_di_orca_o_con_orca_muto_non_si_riprende`.
#[test]
fn an_allowed_session_the_app_shows_or_an_app_that_does_not_answer_resumes_nothing() {
    let mut case = Case::new("opt-in-app");
    touch(&case.owners_chat("chat-orca"), T0);
    *case.host.0.lock().unwrap() = Some(Known::from([(
        "chat-orca".to_owned(),
        Some("claude_x_1".to_owned()),
    )]));
    let opt_in = OptIn {
        sessions: vec!["chat-orca".to_owned()],
        folders: Vec::new(),
    };
    case.start(Settings::default(), Some(opt_in.clone()), Vec::new());
    case.tick();
    assert!(case.resumer.calls().is_empty());
    assert!(
        case.first_to_resume()["motivo"]
            .as_str()
            .unwrap()
            .contains("Orca")
    );
    // The app does not answer: fail-closed.
    *case.host.0.lock().unwrap() = None;
    case.start(Settings::default(), Some(opt_in), Vec::new());
    case.tick();
    assert!(case.resumer.calls().is_empty());
    assert!(
        case.first_to_resume()["motivo"]
            .as_str()
            .unwrap()
            .contains("non risponde")
    );
}

// ---------- Riavvio ----------

/// `test_controller_riavviato_ritrova_i_passi_e_non_rilancia`.
#[test]
fn a_restarted_controller_finds_its_steps_and_launches_none_again() {
    let mut case = Case::new("restart-steps");
    *case.precheck.answers.lock().unwrap() = vec![work(&["a"])];
    case.liveness.all.store(true, Ordering::SeqCst);
    case.ctl();
    let first = case.tick();
    assert_eq!(
        first["lanciati"]
            .as_array()
            .unwrap()
            .iter()
            .map(|launch| launch["progetto"].clone())
            .collect::<Vec<_>>(),
        [json!("a")]
    );
    let stored = case.the_record();
    for key in [
        "progetto",
        "adapter",
        "agente",
        "modello",
        "effort",
        "sessione",
        "sessione_resume",
        "transcript",
        "pid",
        "avviato",
        "stato",
    ] {
        assert!(stored.get(key).is_some(), "{key}");
    }
    assert_eq!(
        (
            &stored["progetto"],
            &stored["adapter"],
            &stored["agente"],
            &stored["sessione"],
            &stored["pid"],
            &stored["stato"]
        ),
        (
            &json!("a"),
            &json!("cli"),
            &json!("claude"),
            &json!("sess-a"),
            &json!(4242),
            &json!("lanciato")
        )
    );
    // A new controller, the process restarted: the same memory from the state.
    case.advance(60.0);
    case.liveness.all.store(false, Ordering::SeqCst);
    case.liveness.alive.lock().unwrap().insert(4242);
    case.surface.launched.lock().unwrap().clear();
    case.ctl();
    assert_eq!(case.controller.as_ref().unwrap().alive_projects(), ["a"]);
    let second = case.tick();
    assert_eq!(second["progetti"][0]["azione"], "saltato-passo-vivo");
    assert!(case.launched().is_empty());
}

/// `test_controller_riavviato_ritrova_la_sospesa_e_la_riprende`.
#[test]
fn a_restarted_controller_finds_the_suspended_session_and_resumes_it() {
    let mut case = Case::new("restart-suspended");
    case.suspended(
        "s-a",
        "a",
        PAST,
        &StepOf {
            pid: Some(4242),
            ..StepOf::default()
        },
    );
    case.ctl();
    assert_eq!(
        case.controller.as_ref().unwrap().alive_projects(),
        ["a"],
        "the step still launched is back in memory"
    );
    let record = case.tick();
    assert_eq!(
        (decision(&record), case.resumer.calls()),
        ("ripresa", vec!["s-a".to_owned()])
    );
}

/// `test_passo_finito_prima_del_riavvio_e_sospeso_al_riavvio_viene_riaperto`.
#[test]
fn a_step_finished_before_the_restart_and_suspended_is_opened_again() {
    let mut case = Case::new("finished-suspended");
    case.suspended(
        "s-a",
        "a",
        PAST,
        &StepOf {
            pid: Some(4242),
            state: "finito",
            ..StepOf::default()
        },
    );
    case.ctl();
    let record = case.tick();
    assert_eq!(
        (decision(&record), case.resumer.calls()),
        ("ripresa", vec!["s-a".to_owned()])
    );
}

/// `test_passo_orca_la_sessione_si_ritrova_dal_transcript_e_poi_e_sospesa`: registered without the session to resume
/// (the file was not there at the launch); the transcript starts with the marker the receipt gave (#462/V7).
#[test]
fn a_step_on_the_app_finds_its_session_by_the_receipt_s_marker_and_then_is_suspended() {
    let mut case = Case::new("app-marker");
    let prompt = "Sei un passo di orchestratore della regia sul progetto a (prova)";
    let marker: String = prompt.chars().take(60).collect();
    let receipt = StepReceipt {
        adapter: "orca".to_owned(),
        agent: "claude".to_owned(),
        model: None,
        effort: None,
        session: Some("claude_o_9".to_owned()),
        transcript: None,
        pid: None,
        log: None,
        started: true,
        surface_session: Some("claude_o_9".to_owned()),
        marker: Some(marker),
    };
    let folder = case.work_text();
    let (key, record) = new_record(
        &LaunchedStep {
            project: "a",
            folder: &folder,
            prompt,
            receipt: &receipt,
        },
        T0 - 3000.0,
    );
    assert_eq!(record["sessione_resume"], Value::Null);
    case.put(key.clone(), record);
    let found = case.transcript(
        "uuid-trovato",
        &[
            user(T0 - 2900.0, prompt, "uuid-trovato", "sdk-ts"),
            answer(LIMIT_T, "fatto", "uuid-trovato", "sdk-ts"),
            limit(LIMIT_T + 1.0, PAST, "uuid-trovato", "sdk-ts"),
        ],
    );
    touch(&found, T0 - 2900.0);
    case.ctl();
    case.tick();
    let stored = &case.registry()[&key];
    assert_eq!(
        (&stored["sessione_resume"], &stored["stato"]),
        (&json!("uuid-trovato"), &json!("sospesa"))
    );
    assert_eq!(case.first_to_resume()["sessione"], "uuid-trovato");
    assert!(case.resumer.calls().is_empty());
}

// ---------- SenzaSospese ----------

/// `test_senza_sospese_il_giro_e_quello_di_prima`.
#[test]
fn without_suspended_sessions_the_tick_is_as_before() {
    let mut case = Case::new("none");
    case.ctl();
    let record = case.tick();
    assert_eq!(
        (decision(&record), &record["sospese"]),
        ("lancio", &json!([]))
    );
    assert_eq!(
        case.to_resume(),
        Some(json!({"v": 1, "aggiornato": iso(T0), "sessioni": []}))
    );
}

/// `test_no_ripresa_salta_tutto`: `--no-resume` leaves the hook out.
#[test]
fn without_the_resume_everything_is_skipped() {
    let case = Case::new("no-resume");
    case.suspended("s-a", "a", WAITING, &StepOf::default());
    let _ = case.store.release_lock(&reserved(), &case.holder);
    assert!(
        case.store
            .acquire_lock(&reserved(), &case.holder, ttl())
            .unwrap()
            .is_ok()
    );
    let steps = Arc::new(StoreSteps::new(case.store.clone(), case.holder.clone()));
    steps.load().unwrap();
    let ports = Ports {
        clock: Arc::new(case.clock.clone()),
        precheck: case.precheck.clone(),
        folders: Arc::new(FakeFolders(case.work_text())),
        liveness: case.liveness.clone(),
        surface: case.surface.clone(),
        lock: Arc::new(StoreLock::new(case.store.clone(), case.holder.clone())),
        signals: Arc::new(StoreSignals::new(case.store.clone(), case.holder.clone())),
        steps: steps.clone(),
        ids: Arc::new(|| "id-fixed".to_owned()),
    };
    let mut controller = Controller::new(
        Options::default(),
        ports,
        WakeUp::new(ProbeConsent::Refused),
    );
    for step in steps.launched_steps(T0) {
        controller.restore(step);
    }
    let record = controller.tick(false).unwrap();
    assert_eq!(decision(&record), "lancio");
    assert!(record.get("sospese").is_none());
}

/// `test_lo_stato_del_controller_riporta_le_sospese`.
#[test]
fn the_state_file_lists_the_suspended_sessions() {
    let mut case = Case::new("status");
    case.suspended("s-a", "a", WAITING, &StepOf::default());
    case.ctl();
    let record = case.tick();
    let status = case.status(&record);
    assert_eq!(status["sospese"][0]["progetto"], "a");
    assert_eq!(status["decisione"], "attesa-sospesa");
    assert_eq!(status["da_riprendere"], 0);
}

// ---------- #469/V14: the scheduled operations after the resume ----------

struct FakeChat(Mutex<usize>);

impl LaunchSurface for FakeChat {
    fn kind(&self) -> SurfaceKind {
        SurfaceKind::Orca
    }

    fn launch(&self, request: &LaunchRequest) -> Result<Receipt, LaunchError> {
        *self.0.lock().unwrap() += 1;
        let mut receipt = Dry::new().launch(request)?;
        receipt.session = Some("chat-1".to_owned());
        Ok(receipt)
    }

    fn wake(&self) -> WakeOutcome {
        WakeOutcome::fake()
    }
}

fn utc_local(secs: f64) -> Option<DateTime> {
    let at = WallTime::from_unix_secs_f64(secs)?;
    Some(Offset::UTC.to_datetime(from_micros(at.unix_micros())))
}

fn utc_secs(text: &str) -> f64 {
    WallTime::parse_iso(text).unwrap().unix_secs_f64()
}

/// `test_con_una_sospesa_non_lancia_nulla_e_non_segna_il_giorno` (`test_controller_seguito.py`): with a session
/// suspended the dailies' chat waits, the tick's decision is the resume's, and the day is not spent.
#[test]
fn with_a_suspended_session_the_dailies_wait_and_the_tick_waits_for_it() {
    let mut case = Case::new("schedule-suspended");
    case.clock.advance(utc_secs("2026-10-22T09:00:00Z") - T0);
    let now = case.clock.now().unix_secs_f64();
    case.put(
        "a/s1".to_owned(),
        json!({"progetto": "a", "stato": "sospesa", "origine": "controller", "adapter": "cli", "agente": "claude", "sessione": "s1",
               "riprende": now + 36_000.0, "riprende_iso": "2030-01-01T00:00:00Z"}),
    );
    let chat = Arc::new(FakeChat(Mutex::new(0)));
    let config = json!({"operazioni": [{"nome": "giornalieri", "ora": "08:30", "giorni": "lun-ven", "azione": "chat", "prompt": "regia: giornalieri"}]});
    let operations = Operations::new(
        Source::Document(config),
        Arc::new(StoreSchedule::new(case.store.clone(), case.holder.clone())),
        ChatSurface::Open(chat.clone()),
    )
    .with_local(utc_local)
    .with_home(Some(case.work.clone()))
    .with_closings(case.folder.join("giornalieri"))
    .with_agent(ChatAgent::default());
    case.start(
        Settings::default(),
        Some(OptIn::default()),
        vec![Box::new(operations)],
    );
    let record = case.tick();
    assert_eq!(
        record["operazioni"],
        json!([{"nome": "giornalieri", "azione": "rinviata-sospesa"}])
    );
    assert_eq!(
        decision(&record),
        "attesa-sospesa",
        "the resume's decision (#469/V14)"
    );
    assert_eq!(*chat.0.lock().unwrap(), 0);
    // The suspended session was resumed meanwhile: the same day the chat opens.
    let steps = case.steps.clone().unwrap();
    let mut finished = steps.records()["a/s1"].clone();
    finished["stato"] = json!("finito");
    steps
        .save_records(Map::from_iter([("a/s1".to_owned(), finished)]), now)
        .unwrap();
    case.clock.advance(5.0 * 3600.0);
    let record = case.tick();
    assert_eq!(record["operazioni"][0]["azione"], "lanciata");
    assert_eq!(*chat.0.lock().unwrap(), 1);
}

// ---------- Acceptance 1 ----------

/// Acceptance 1 of #470: a synthetic transcript stopped by the limit is resumed once, and only after the hour of its
/// reset (with the prototype's minute of margin), on the injected clock; neither the next ticks nor a restart resume it
/// again.
#[test]
fn a_session_stopped_by_the_limit_is_resumed_once_after_its_reset() {
    let mut case = Case::new("acceptance-1");
    let resets = T0 + 300.0;
    case.suspended("s-a", "a", resets, &StepOf::default());
    *case.resumer.answers.lock().unwrap() = Some(case.transcript_path("s-a"));
    case.ctl();
    assert_eq!(decision(&case.tick()), "attesa-sospesa", "before the reset");
    case.advance(resets + 59.0 - T0);
    assert_eq!(
        decision(&case.tick()),
        "attesa-sospesa",
        "a minute of margin after the reset"
    );
    assert!(case.resumer.calls().is_empty());
    case.advance(1.0);
    let record = case.tick();
    assert_eq!(decision(&record), "ripresa");
    assert_eq!(record["riprese"][0]["attesa"], json!(iso(resets)));
    for _ in 0..3 {
        case.advance(900.0);
        assert_ne!(decision(&case.tick()), "ripresa");
    }
    case.ctl();
    case.advance(900.0);
    assert_ne!(
        decision(&case.tick()),
        "ripresa",
        "a restart does not resume it again"
    );
    assert_eq!(case.resumer.calls(), ["s-a"], "resumed once");
    assert_eq!(case.the_record()["stato"], "finito");
}

// ---------- #576: the message that wakes a session of the app (`test_ripresa_orca.py`) ----------

/// The step's chat in the app, and the worker it started: the prototype's `PASSO_ORCA` and `PREAMBOLO`.
const STEP_CHAT: &str = "claude_ORC_1";
const PREAMBLE: &str = "You are a dispatched worker.\nYour coordinator's Orca session ID is: orca_session_id:claude_ORC_1\n\
                        orca orchestration send --type heartbeat --task-id task_0123456789ab --dispatch-id ctx_0123456789ab";
const WORKER_TO: &str = "dispatch:ctx_0123456789ab";
const STEP_TO: &str = "orca_session_id:claude_ORC_1";
/// The line the app of agents writes in a session for an orchestration message.
const ORCA_LINE: &str = "You have 1 orchestration message. Run `orca orchestration check`.";

/// A messenger that reads the registry when it is asked to send, then sends through the fake: what the record said of
/// the message while it was being sent (`test_il_tentativo_e_scritto_nel_registro_prima_dell_invio`).
struct Watching {
    inner: OrcaWorkers,
    store: Store,
    seen: Mutex<Vec<String>>,
}

impl Messenger for Watching {
    fn send(&self, message: &StatusMessage<'_>) -> Result<Option<String>, String> {
        let doc = self.store.cursor(&reserved(), &registry_name()).unwrap();
        for record in doc["passi"].as_object().into_iter().flat_map(Map::values) {
            if let Some(outcome) = record["nudge"]
                .as_array()
                .and_then(|attempts| attempts.last())
                .and_then(|attempt| attempt["esito"].as_str())
            {
                self.seen.lock().unwrap().push(outcome.to_owned());
            }
        }
        self.inner.send(message)
    }
}

/// Another writer of the registry (#576/V12): right before a save of the controller that holds a record whose last
/// message has an armed outcome, it changes that record as stored, once for each outcome armed. The save's version
/// check then keeps the stored copy, as when a record changed between the read and the save.
struct Meddling {
    inner: Arc<StoreSteps>,
    store: Store,
    armed: Mutex<Vec<&'static str>>,
}

impl Steps for Meddling {
    fn launched(&self, step: &LaunchedStep<'_>, at: f64) -> Result<String, StateError> {
        self.inner.launched(step, at)
    }

    fn finished(&self, key: &str, at: f64) -> Result<(), StateError> {
        self.inner.finished(key, at)
    }

    fn suspended_projects(&self) -> BTreeSet<String> {
        self.inner.suspended_projects()
    }

    fn records(&self) -> Map<String, Value> {
        self.inner.records()
    }

    fn save_records(&self, records: Map<String, Value>, at: f64) -> Result<(), StateError> {
        let mut armed = self.armed.lock().unwrap();
        for (key, record) in &records {
            let last = record["nudge"]
                .as_array()
                .and_then(|attempts| attempts.last())
                .and_then(|attempt| attempt["esito"].as_str());
            let Some(place) =
                last.and_then(|outcome| armed.iter().position(|armed| *armed == outcome))
            else {
                continue;
            };
            armed.remove(place);
            let mut doc = self.store.cursor(&reserved(), &registry_name()).unwrap();
            let stored = &mut doc["passi"][key.as_str()];
            stored["aggiornato_t"] = json!(stored["aggiornato_t"].as_f64().unwrap_or(T0) + 1.0);
            self.store
                .write_cursor(&reserved(), &registry_name(), doc)
                .unwrap();
        }
        drop(armed);
        self.inner.save_records(records, at)
    }
}

impl Case {
    /// The fake `orca` of this case, answering `orca` as the fixture says, its calls in a log beside it: the resume's
    /// messages go through it. The messenger on it.
    fn fake_orca(&self, orca: Value) -> OrcaWorkers {
        let dir = self.folder.join("fake-orca");
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join(format!("orca{}", std::env::consts::EXE_SUFFIX));
        regia_conformance::place_fake(Path::new(env!("CARGO_BIN_EXE_fake-orca")), &target);
        let answers = dir.join("answers.json");
        fs::write(&answers, json!({"orca": orca}).to_string()).unwrap();
        fs::write(
            dir.join("fixture.json"),
            json!({"responses": answers, "log": dir.join("calls.log")}).to_string(),
        )
        .unwrap();
        OrcaWorkers::new().with_pin(Pin::at(Program::Orca, &target).unwrap())
    }

    /// The messages through the fake: who sent each, and to whom.
    fn sends(&self) -> Vec<(String, String)> {
        let log =
            fs::read_to_string(self.folder.join("fake-orca").join("calls.log")).unwrap_or_default();
        log.lines()
            .map(|line| line.split(' ').collect::<Vec<_>>())
            .filter(|words| words.get(1) == Some(&"send"))
            .map(|words| {
                let after = |flag: &str| {
                    words
                        .iter()
                        .position(|word| *word == flag)
                        .and_then(|at| words.get(at + 1))
                        .map(|word| (*word).to_owned())
                        .unwrap_or_default()
                };
                (after("--from"), after("--to"))
            })
            .collect()
    }

    fn sent_to(&self) -> Vec<String> {
        self.sends().into_iter().map(|(_, to)| to).collect()
    }

    /// The run's controller with the app's sender, its messages through the fake.
    fn nudge_ctl(&mut self) {
        self.start(
            Settings {
                sender: Some(app_sender()),
                ..Settings::default()
            },
            Some(OptIn::default()),
            Vec::new(),
        );
    }

    /// The lines of `controller.log` of the messages.
    fn nudge_lines(&self) -> Vec<Value> {
        let log = fs::read_to_string(self.folder.join("controller.log")).unwrap_or_default();
        log.lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|line| line["decisione"] == "nudge-orca")
            .collect()
    }

    /// The record of a session, by its id.
    fn of(&self, session: &str) -> Value {
        self.registry()
            .values()
            .find(|record| record["sessione_resume"] == session || record["sessione"] == session)
            .cloned()
            .unwrap()
    }

    /// The prototype's `passo_orca`: the step launched in a chat of the app, stopped by the limit, or already resumed.
    fn app_step(&self, stopped: bool) -> PathBuf {
        let of = StepOf {
            adapter: "orca",
            surface_session: Some(STEP_CHAT),
            state: if stopped { "lanciato" } else { "finito" },
            ..StepOf::default()
        };
        if stopped {
            self.suspended("s-passo", "a", PAST, &of);
        } else {
            self.step(
                "a",
                "s-passo",
                &[
                    user(T0 - 4000.0, "prompt", "s-passo", "sdk-ts"),
                    answer(T0 - 3900.0, "fatto", "s-passo", "sdk-ts"),
                ],
                &of,
            );
        }
        self.transcript_path("s-passo")
    }

    /// The prototype's `worker`: a worker that step started (its preamble names the coordinator), stopped by the limit.
    fn app_worker(&self) -> PathBuf {
        let path = self.transcript(
            "w-1",
            &[
                user(T0 - 3000.0, PREAMBLE, "w-1", "sdk-ts"),
                answer(LIMIT_T, "fatto", "w-1", "sdk-ts"),
                limit(LIMIT_T + 5.0, PAST, "w-1", "sdk-ts"),
            ],
        );
        touch(&path, T0 - 3000.0);
        path
    }

    /// The prototype's `riprende`: the session answers `after` seconds past the clock, after `said`.
    fn answers(&self, path: &Path, session: &str, said: &str, after: f64) {
        let at = self.clock.now().unix_secs_f64().trunc() + after;
        append(
            path,
            &[
                user(at, said, session, "sdk-ts"),
                answer(at + 3.0, "riprendo", session, "sdk-ts"),
            ],
        );
    }

    fn reasons(&self) -> BTreeMap<String, String> {
        let sessions = self.to_resume().unwrap()["sessioni"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        sessions
            .iter()
            .map(|voice| {
                (
                    voice["sessione"].as_str().unwrap().to_owned(),
                    voice["motivo"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }
}

/// One message a limit (`controller.py` 1551 and 1580–1583): written in the record before it is sent, none again within
/// the window, after a restart, or for the same reset written again; past the window without an answer the session is
/// the owner's, with the command by hand; a new limit is a new message. The prototype's
/// `test_il_tentativo_e_scritto_nel_registro_prima_dell_invio`, `test_transcript_fermo_la_voce_va_in_da_riprendere_come_oggi_e_non_si_rimanda`,
/// `test_dopo_il_riavvio_del_controller_nessun_secondo_messaggio_per_lo_stesso_limite` and
/// `test_un_nuovo_limite_e_un_nuovo_tentativo_lo_stesso_no`.
#[test]
fn one_message_a_limit_written_before_it_is_sent() {
    let mut case = Case::new("nudge-once");
    case.app_step(false);
    let worker = case.app_worker();
    let watching = Arc::new(Watching {
        inner: case.fake_orca(json!({})),
        store: case.store.clone(),
        seen: Mutex::new(Vec::new()),
    });
    case.messenger = Some(watching.clone());
    case.nudge_ctl();
    let first = case.tick();
    assert_eq!(case.sends(), [(app_sender(), WORKER_TO.to_owned())]);
    assert_eq!(
        *watching.seen.lock().unwrap(),
        ["in-invio"],
        "the registry says it while it is sent"
    );
    assert_eq!(case.to_resume().unwrap()["sessioni"], json!([]));
    assert!(
        !["attesa-da-riprendere", "attesa-sospesa"].contains(&decision(&first)),
        "the tick goes on: {}",
        decision(&first)
    );
    // Still at the limit: the app's line, and the limit again with the same reset. The same limit.
    append(
        &worker,
        &[
            user(
                T0 + 2.0,
                "You have 1 orchestration message.",
                "w-1",
                "sdk-ts",
            ),
            limit(T0 + 4.0, PAST, "w-1", "sdk-ts"),
        ],
    );
    case.advance(300.0);
    case.tick();
    assert_eq!(case.sends().len(), 1);
    assert_eq!(
        case.to_resume().unwrap()["sessioni"],
        json!([]),
        "within the window: nothing listed"
    );
    // A restart: the memory is the registry.
    case.nudge_ctl();
    case.advance(600.0);
    let past = case.tick();
    let voice = case.first_to_resume();
    assert_eq!(
        (&voice["origine"], &voice["sessione"]),
        (&json!("worker-orca"), &json!("w-1"))
    );
    assert!(
        voice["motivo"]
            .as_str()
            .unwrap()
            .contains("nessuna risposta"),
        "{voice}"
    );
    assert!(
        voice["comando_orca"]
            .as_str()
            .unwrap()
            .contains(&format!("--to {WORKER_TO}")),
        "the way by hand stays open"
    );
    assert_eq!(decision(&past), "attesa-da-riprendere");
    case.advance(900.0);
    case.tick();
    assert_eq!(case.sends().len(), 1, "one message a limit");
    assert_eq!(case.of("w-1")["nudge"][0]["esito"], "nessuna-risposta");
    assert_eq!(
        case.nudge_lines()
            .iter()
            .map(|line| line["esito"].clone())
            .collect::<Vec<_>>(),
        [json!("inviato"), json!("nessuna-risposta")]
    );
    // The session goes on, works, and meets a new limit with another reset: a new message.
    case.answers(&worker, "w-1", ORCA_LINE, 0.0);
    let now = case.clock.now().unix_secs_f64().trunc();
    append(
        &worker,
        &[limit(now + 3000.0, now - 100.0, "w-1", "sdk-ts")],
    );
    case.advance(900.0);
    case.tick();
    assert_eq!(case.sends().len(), 2);
}

/// The step first, then its worker (`controller.py` 1567–1575): while the step is stopped its worker waits, and gets its
/// message once the step went on. The prototype's `test_passo_e_worker_sullo_stesso_limite_prima_il_passo`.
#[test]
fn the_step_first_then_its_worker() {
    let mut case = Case::new("nudge-step-first");
    let step = case.app_step(true);
    let worker = case.app_worker();
    case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
    case.nudge_ctl();
    let first = case.tick();
    assert_eq!(case.sent_to(), [STEP_TO], "the worker waits");
    assert_eq!(
        first["nudge"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["canale"].clone())
            .collect::<Vec<_>>(),
        [json!("passo")]
    );
    assert_eq!(case.to_resume().unwrap()["sessioni"], json!([]));
    case.advance(30.0);
    case.tick();
    assert_eq!(
        case.sends().len(),
        1,
        "the step is still in its window: the worker still waits"
    );
    case.answers(&step, "s-passo", ORCA_LINE, 5.0);
    case.advance(900.0);
    let third = case.tick();
    assert_eq!(
        case.sent_to(),
        [STEP_TO, WORKER_TO],
        "then the worker, still stopped"
    );
    assert_eq!(
        third["nudge"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["canale"].clone())
            .collect::<Vec<_>>(),
        [json!("worker")]
    );
    case.answers(&worker, "w-1", ORCA_LINE, 5.0);
    case.advance(900.0);
    case.tick();
    assert_eq!(case.to_resume().unwrap()["sessioni"], json!([]));
    assert_eq!(
        (
            case.of("s-passo")["nudge"][0]["esito"].clone(),
            case.of("w-1")["nudge"][0]["esito"].clone()
        ),
        (json!("ripreso"), json!("ripreso"))
    );
    let channels: Vec<Value> = case
        .nudge_lines()
        .iter()
        .map(|line| line["canale"].clone())
        .collect();
    assert_eq!(
        channels,
        [
            json!("passo"),
            json!("passo"),
            json!("worker"),
            json!("worker")
        ]
    );
}

/// `test_il_passo_non_riprende_il_worker_resta_al_titolare_senza_messaggio`: a step that did not answer its message
/// leaves its worker to the owner, without a message.
#[test]
fn a_worker_whose_step_did_not_go_on_is_left_to_the_owner_without_a_message() {
    let mut case = Case::new("nudge-step-silent");
    case.app_step(true);
    case.app_worker();
    case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
    case.nudge_ctl();
    case.tick();
    case.advance(900.0);
    case.tick();
    let reasons = case.reasons();
    assert!(
        reasons["s-passo"].contains("nessuna risposta"),
        "{reasons:?}"
    );
    assert!(reasons["w-1"].contains("non è ripreso"), "{reasons:?}");
    assert_eq!(case.sent_to(), [STEP_TO]);
    let voice = case.to_resume().unwrap()["sessioni"]
        .as_array()
        .unwrap()
        .iter()
        .find(|voice| voice["sessione"] == "s-passo")
        .cloned()
        .unwrap();
    assert!(
        voice["comando_orca"]
            .as_str()
            .unwrap()
            .contains(&format!("orca orchestration send --to {STEP_TO}")),
        "{voice}"
    );
}

/// At most `MAX_NUDGE_24H` messages to one session within a day (`controller.py` 1576–1577; the prototype has no test
/// of it): three messages for earlier limits within the day stop the fourth, until the oldest is a day old.
#[test]
fn at_most_three_messages_a_day_to_one_session() {
    let mut case = Case::new("nudge-cap");
    case.app_step(true);
    let key = case.registry().keys().next().cloned().unwrap();
    let mut record = case.registry()[&key].clone();
    let earlier = |n: f64, at: f64| json!({"limite": iso(T0 - n * 20_000.0), "canale": "passo", "t": at, "inviato": iso(at), "esito": "ripreso"});
    record["nudge"] = json!([
        earlier(4.0, T0 - 80_000.0),
        earlier(3.0, T0 - 7200.0),
        earlier(2.0, T0 - 3600.0)
    ]);
    case.put(key, record);
    case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
    case.nudge_ctl();
    let capped = case.tick();
    assert!(case.sends().is_empty());
    assert!(
        case.reasons()["s-passo"].contains("3 messaggi di ripresa in 24 ore"),
        "{:?}",
        case.reasons()
    );
    assert_eq!(decision(&capped), "attesa-da-riprendere");
    // The oldest is now past a day: two within it, and the message goes.
    case.advance(7000.0);
    case.tick();
    assert_eq!(case.sent_to(), [STEP_TO]);
}

/// Without a sender nothing is sent (`controller.py` 1563–1566): the session stays to resume by hand as before, no
/// attempt is spent, and a line of the log says so (#576). Once there is a sender the message goes. The prototype's
/// `test_senza_mittente_la_voce_e_come_oggi_e_il_tentativo_non_si_consuma`.
#[test]
fn without_a_sender_the_session_stays_to_resume_by_hand() {
    let mut case = Case::new("nudge-no-sender");
    case.app_step(false);
    case.app_worker();
    case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
    case.ctl();
    case.tick();
    let voice = case.first_to_resume();
    let reason = voice["motivo"].as_str().unwrap();
    assert!(
        reason.contains("nessun mittente") && reason.contains("non si riprende via CLI"),
        "{reason}"
    );
    assert!(
        voice["comando_orca"]
            .as_str()
            .unwrap()
            .contains(&format!("--to {WORKER_TO}"))
    );
    assert!(case.sends().is_empty());
    assert!(case.of("w-1").get("nudge").is_none(), "no attempt spent");
    let lines = case.nudge_lines();
    assert_eq!(lines.len(), 1);
    assert_eq!(
        (
            &lines[0]["esito"],
            &lines[0]["canale"],
            &lines[0]["sessione"]
        ),
        (&json!("senza-mittente"), &json!("worker"), &json!("w-1"))
    );
    // Restarted with a sender.
    case.nudge_ctl();
    case.advance(900.0);
    case.tick();
    assert_eq!(case.sends(), [(app_sender(), WORKER_TO.to_owned())]);
}

/// A line of `controller.log` for each message and for its outcome, with the prototype's fields (`controller.py`
/// 1516–1523, `_log_nudge`): the instant it was sent, the transcript's size before and after, how long the answer took.
/// The prototype's `test_un_messaggio_poi_transcript_cresciuto_nessuna_voce_e_giro_non_bloccato`.
#[test]
fn each_message_and_its_outcome_is_a_line_of_the_log() {
    let mut case = Case::new("nudge-lines");
    case.app_step(false);
    let worker = case.app_worker();
    case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
    case.nudge_ctl();
    let first = case.tick();
    assert_eq!(
        first["nudge"],
        json!([{"progetto": "a", "sessione": "w-1", "canale": "worker", "esito": "inviato", "inviato": iso(T0)}])
    );
    assert_eq!(
        case.of("w-1")["stato"],
        "sospesa",
        "the outcome is judged at a later tick"
    );
    case.answers(&worker, "w-1", ORCA_LINE, 5.0);
    case.advance(900.0);
    let second = case.tick();
    assert_eq!(case.to_resume().unwrap()["sessioni"], json!([]));
    assert_ne!(decision(&second), "attesa-da-riprendere");
    let record = case.of("w-1");
    assert_eq!(
        (
            &record["stato"],
            &record["nudge"][0]["esito"],
            &record["nudge"][0]["causa"]
        ),
        (&json!("finito"), &json!("ripreso"), &json!("messaggio"))
    );
    assert_eq!(case.sends().len(), 1);
    let lines = case.nudge_lines();
    assert_eq!(lines.len(), 2, "one for the message, one for its outcome");
    let (sent, outcome) = (&lines[0], &lines[1]);
    for line in &lines {
        let mut keys: Vec<&str> = line
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        let mut prototype = [
            "v",
            "t",
            "giro",
            "decisione",
            "progetto",
            "sessione",
            "canale",
            "limite",
            "esito",
            "inviato",
            "messaggio",
            "errore",
            "causa",
            "causa_testo",
            "dimensione_prima",
            "dimensione_dopo",
            "attesa_s",
        ];
        prototype.sort_unstable();
        assert_eq!(keys, prototype, "the fields of `_log_nudge`");
    }
    assert_eq!(
        (
            &sent["esito"],
            &sent["canale"],
            &sent["progetto"],
            &sent["messaggio"]
        ),
        (
            &json!("inviato"),
            &json!("worker"),
            &json!("a"),
            &json!("msg-fake")
        )
    );
    assert_eq!(
        (&sent["giro"], &outcome["giro"], &sent["limite"]),
        (&json!(1), &json!(2), &json!(iso(PAST)))
    );
    assert_eq!(
        (&outcome["esito"], &outcome["attesa_s"]),
        (&json!("ripreso"), &json!(8)),
        "the answer came 8 s after the message"
    );
    assert!(
        outcome["dimensione_dopo"].as_u64().unwrap()
            > outcome["dimensione_prima"].as_u64().unwrap()
    );
    assert_eq!(outcome["inviato"], iso(T0));
}

/// Only the line the app of agents writes for the message makes it `ripreso` (`controller.py` 1531–1542, `_chiudi_nudge`):
/// the button or a text of the owner after the message are `ripresa-altrimenti`, with the cause. The prototype's
/// `CheCosaHaRipreso`.
#[test]
fn only_the_line_of_the_message_makes_it_resumed() {
    let cases = [
        (
            "button",
            "Continue where you left off.",
            "ripresa-altrimenti",
            "continue",
        ),
        (
            "owner",
            "Il limite è stato ripristinato. Riprendi tu ed eventuali worker/sottoagenti",
            "ripresa-altrimenti",
            "altro",
        ),
        ("message", ORCA_LINE, "ripreso", "messaggio"),
    ];
    for (label, said, outcome, cause) in cases {
        let mut case = Case::new(&format!("nudge-cause-{label}"));
        case.app_step(false);
        let worker = case.app_worker();
        case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
        case.nudge_ctl();
        case.tick();
        case.answers(&worker, "w-1", said, 5.0);
        case.advance(900.0);
        case.tick();
        let attempt = case.of("w-1")["nudge"][0].clone();
        let line = case.nudge_lines().last().cloned().unwrap();
        assert_eq!(
            (&attempt["esito"], &attempt["causa"]),
            (&json!(outcome), &json!(cause)),
            "{label}"
        );
        assert_eq!(
            (&line["esito"], &line["causa"]),
            (&json!(outcome), &json!(cause)),
            "{label}"
        );
        let start: String = said.chars().take(60).collect();
        assert_eq!(line["causa_testo"], start, "{label}");
    }
}

/// A message the app of agents refuses leaves its session to the owner, and the tick goes on (`controller.py`
/// 1584–1588): the attempt is `errore`, spent for this limit. The refusal is the sender's, as a build of Orca that
/// checked `--from` would give it (#576/V5). The prototype's `test_errore_di_orca_la_voce_resta_nessuna_eccezione_nessun_secondo_tentativo`.
#[test]
fn a_refused_message_leaves_the_session_to_the_owner_and_the_tick_goes_on() {
    let mut case = Case::new("nudge-refused");
    case.app_step(false);
    case.app_worker();
    case.messenger = Some(Arc::new(
        case.fake_orca(json!({"send_refused": {app_sender(): "terminal_not_found"}})),
    ));
    case.nudge_ctl();
    let record = case.tick();
    let reason = case.first_to_resume()["motivo"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        reason.contains("non inviato") && reason.contains("terminal_not_found"),
        "{reason}"
    );
    assert_eq!(record["nudge"][0]["esito"], "errore");
    assert!(
        record["nudge"][0]["errore"]
            .as_str()
            .unwrap()
            .contains("terminal_not_found")
    );
    assert_eq!(case.of("w-1")["nudge"][0]["esito"], "errore");
    case.advance(900.0);
    case.tick();
    assert_eq!(case.sends().len(), 1, "no second message for this limit");
    assert!(
        case.nudge_lines()[0]["errore"]
            .as_str()
            .unwrap()
            .contains("terminal_not_found")
    );
    assert!(
        case.first_to_resume()["motivo"]
            .as_str()
            .unwrap()
            .contains("non inviato")
    );
}

/// The outcomes of the lines of `controller.log` of the messages, in order.
fn outcomes(case: &Case) -> Vec<Value> {
    case.nudge_lines()
        .iter()
        .map(|line| line["esito"].clone())
        .collect()
}

/// A message whose attempt the registry did not keep is not sent (#576/V12; `controller.py` 1580–1583, the attempt saved
/// before `self.invia`): another writer changed the record between the read and the save, so the save kept the stored
/// copy. Nothing goes and no line is written; the next tick starts again from the registry and sends one. So with the
/// outcome `nessuna-risposta` (`_esito_nudge`, 1525–1529: the registry saved, then the line): its line waits for its save.
#[test]
fn a_message_the_registry_did_not_keep_is_not_sent_and_the_next_tick_sends_one() {
    let mut case = Case::new("nudge-not-kept");
    case.app_step(true);
    case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
    case.meddling = vec!["in-invio", "nessuna-risposta"];
    case.nudge_ctl();
    let first = case.tick();
    assert!(
        case.sends().is_empty(),
        "the attempt was not kept: nothing is sent"
    );
    assert!(
        case.of("s-passo").get("nudge").is_none(),
        "the registry kept the other writer's copy"
    );
    assert!(
        first["nudge"].as_array().is_none_or(Vec::is_empty) && outcomes(&case).is_empty(),
        "no message, no line"
    );
    case.advance(60.0);
    case.tick();
    assert_eq!(case.sent_to(), [STEP_TO], "the next tick sends it");
    assert_eq!(case.of("s-passo")["nudge"][0]["esito"], "inviato");
    case.advance(60.0);
    case.tick();
    assert_eq!(case.sends().len(), 1, "one message a limit");
    // Past the window without an answer, the outcome the registry did not keep: no line yet.
    case.advance(900.0);
    case.tick();
    assert_eq!(case.of("s-passo")["nudge"][0]["esito"], "inviato");
    assert_eq!(outcomes(&case), [json!("inviato")]);
    case.advance(60.0);
    case.tick();
    assert_eq!(case.of("s-passo")["nudge"][0]["esito"], "nessuna-risposta");
    assert_eq!(
        outcomes(&case),
        [json!("inviato"), json!("nessuna-risposta")],
        "one line, once it is kept"
    );
    assert_eq!(case.sends().len(), 1);
}

/// The line of an outcome closed by reading the transcript again is written only once the registry kept it (#576/V12;
/// `_esito_nudge`, `controller.py` 1525–1529: the registry saved, then the line): the step went on by the message, but
/// another writer changed its record meanwhile, so the save kept the stored copy and no line is written; the next tick
/// closes it again, keeps it, and writes its line once.
#[test]
fn the_line_of_an_outcome_the_registry_did_not_keep_is_written_once_it_is_kept() {
    let mut case = Case::new("nudge-outcome-not-kept");
    let step = case.app_step(true);
    case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
    case.meddling = vec!["ripreso"];
    case.nudge_ctl();
    case.tick();
    assert_eq!(case.sent_to(), [STEP_TO]);
    case.answers(&step, "s-passo", ORCA_LINE, 5.0);
    // Within the window: the outcome is the one read again from the transcript.
    case.advance(300.0);
    case.tick();
    assert_eq!(
        case.of("s-passo")["nudge"][0]["esito"],
        "inviato",
        "the other writer's copy"
    );
    assert_eq!(
        outcomes(&case),
        [json!("inviato")],
        "no line for an outcome not kept"
    );
    case.advance(60.0);
    case.tick();
    assert_eq!(case.of("s-passo")["nudge"][0]["esito"], "ripreso");
    assert_eq!(
        outcomes(&case),
        [json!("inviato"), json!("ripreso")],
        "one line, once it is kept"
    );
    assert_eq!(case.sends().len(), 1);
}

// ---------- #764: a change the registry drops is said, and three ticks in a row of it are the owner's ----------

impl Case {
    /// The lines of `controller.log` of the registry's drops.
    fn drop_lines(&self) -> Vec<Value> {
        let log = fs::read_to_string(self.folder.join("controller.log")).unwrap_or_default();
        log.lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|line| line["decisione"] == "registro-scarto")
            .collect()
    }
}

/// #576/V15: another writer changes the step's record right before each save of its message's attempt, three ticks in a
/// row. Each drop is a line of `controller.log` from the first, with its saves in a row; one or two list nothing, the
/// third lists the session in `da-riprendere.json` with the catalog's reason and every entry's keys, and the tick waits
/// for it. Once a save keeps the attempt the message goes, once, and the entry leaves.
#[test]
fn an_attempt_the_registry_drops_three_ticks_in_a_row_leaves_the_session_to_the_owner() {
    let mut case = Case::new("nudge-dropped-thrice");
    case.app_step(true);
    let key = case.registry().keys().next().cloned().unwrap();
    case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
    case.meddling = vec!["in-invio"; 3];
    case.nudge_ctl();
    for ticks in 1..=2 {
        let record = case.tick();
        assert_eq!(
            case.to_resume().unwrap()["sessioni"],
            json!([]),
            "{ticks} drop(s) in a row list nothing"
        );
        assert_ne!(decision(&record), "attesa-da-riprendere");
        assert_eq!(
            case.drop_lines().last().unwrap()["scartati"],
            json!({key.as_str(): ticks})
        );
        case.advance(60.0);
    }
    let third = case.tick();
    let reason = json!(Catalog::new(Language::detect()).message_with(
        "controller-resume-not-kept",
        "rounds",
        "3"
    ));
    let voice = case.first_to_resume();
    let mut keys: Vec<&str> = voice
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "adapter",
            "agente",
            "cartella",
            "comando_orca",
            "come",
            "motivo",
            "origine",
            "progetto",
            "riprende",
            "sessione",
            "sessione_orca",
            "transcript"
        ]
    );
    assert_eq!(
        (&voice["sessione"], &voice["motivo"]),
        (&json!("s-passo"), &reason)
    );
    assert_eq!(
        (
            decision(&third),
            &third["attesa_da_riprendere"][0]["motivo"]
        ),
        ("attesa-da-riprendere", &reason)
    );
    let lines = case.drop_lines();
    assert_eq!(
        lines[0],
        json!({"v": 1, "t": iso(T0), "decisione": "registro-scarto", "scartati": {key.as_str(): 1}})
    );
    assert_eq!(
        (lines.len(), &lines[2]["scartati"]),
        (3, &json!({key.as_str(): 3})),
        "the line says it too"
    );
    assert!(case.sends().is_empty());
    case.advance(60.0);
    let fourth = case.tick();
    assert_eq!(case.sent_to(), [STEP_TO]);
    assert_eq!(case.to_resume().unwrap()["sessioni"], json!([]));
    assert_ne!(decision(&fourth), "attesa-da-riprendere");
    assert_eq!(case.drop_lines().len(), 3, "a kept save adds no line");
}

/// Two drops in a row, then a save that keeps the attempt: nothing is listed at any tick, each drop is a line, and the
/// message goes at the third tick.
#[test]
fn two_attempts_the_registry_drops_list_nothing_and_the_next_tick_sends() {
    let mut case = Case::new("nudge-dropped-twice");
    case.app_step(true);
    case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
    case.meddling = vec!["in-invio"; 2];
    case.nudge_ctl();
    for _ in 0..3 {
        let record = case.tick();
        assert_eq!(case.to_resume().unwrap()["sessioni"], json!([]));
        assert_ne!(decision(&record), "attesa-da-riprendere");
        case.advance(60.0);
    }
    let counts: Vec<Value> = case
        .drop_lines()
        .iter()
        .map(|line| line["scartati"]["a/s-passo"].clone())
        .collect();
    assert_eq!(counts, [json!(1), json!(2)]);
    assert_eq!(case.sent_to(), [STEP_TO]);
}

/// Another writer of the registry within a tick: it changes a record as stored, then the tick's registry saves its own
/// change of that record, which the version check drops.
struct OtherWriter {
    store: Store,
    key: String,
}

impl BeforePrecheck for OtherWriter {
    fn before(
        &mut self,
        _record: &mut Map<String, Value>,
        tick: &TickContext<'_>,
    ) -> Result<bool, TickError> {
        let mut doc = self.store.cursor(&reserved(), &registry_name()).unwrap();
        doc["passi"][self.key.as_str()]["aggiornato_t"] = json!(tick.now() + 1.0);
        self.store
            .write_cursor(&reserved(), &registry_name(), doc)
            .unwrap();
        let mut ours = tick.steps().records()[&self.key].clone();
        ours["modello"] = json!("ours");
        tick.steps()
            .save_records(Map::from_iter([(self.key.clone(), ours)]), tick.now())?;
        Ok(false)
    }
}

struct Quiet;

impl Console for Quiet {
    fn notice(&self, _notice: &Notice) {}
}

struct NoSleep;

impl Sleep for NoSleep {
    fn sleep(&self, _secs: f64) {}
}

/// The line of a drop is written while the tick runs: the tick's own line, which the resident writes once the tick
/// ended, stays the log's last, as `controller_resume_cross.rs` and the prototype's readers take it.
#[test]
fn the_line_of_a_drop_comes_before_the_tick_s_own_line() {
    let case = Case::new("drop-line-order");
    let key = case.step(
        "a",
        "s-a",
        &[user(T0 - 60.0, "passo", "s-a", "sdk-cli")],
        &StepOf {
            state: "finito",
            ..StepOf::default()
        },
    );
    let idle = PrecheckRun::from_output(Some(3), &json!({"v": 1, "outcome": "idle", "exit": 3, "motivo": "nessun-evento", "payload": {"progetti": []}}).to_string());
    let mut config = Config::new(&case.folder);
    config.rounds = 1;
    let ports = HostPorts {
        store: case.store.clone(),
        clock: Arc::new(case.clock.clone()),
        sleep: Arc::new(NoSleep),
        precheck: Arc::new(FakePrecheck {
            answers: Mutex::new(vec![idle]),
            calls: AtomicUsize::new(0),
        }),
        folders: Arc::new(FakeFolders(case.work_text())),
        liveness: case.liveness.clone(),
        surface: case.surface.clone(),
        ids: Arc::new(|| "id-fixed".to_owned()),
        consent: ProbeConsent::Refused,
        token_expiry: None,
        console: Arc::new(Quiet),
        stop: Arc::new(AtomicBool::new(false)),
    };
    let writer = OtherWriter {
        store: case.store.clone(),
        key: key.clone(),
    };
    assert_eq!(
        Resident::new(config, ports)
            .with_before_precheck(Box::new(writer))
            .run(),
        Exit::Done
    );
    let log = fs::read_to_string(case.folder.join("controller.log")).unwrap();
    let lines: Vec<Value> = log
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        lines
            .iter()
            .map(|line| line["decisione"].clone())
            .collect::<Vec<_>>(),
        [json!("registro-scarto"), json!("attesa-idle")],
        "{log}"
    );
    assert_eq!(lines[0]["scartati"], json!({key.as_str(): 1}));
}

/// #765 (#576/V8): the summary of a tick names the messages the tick tried, each with its session, its channel and its
/// outcome, as the prototype's `[messaggio di ripresa: <sessione> (<canale>: <esito>), …]` (`controller.py` 1667,
/// from `rec["nudge"]`): the step's message at the first tick; nothing at the next one, within the window, which tries
/// none; and a message the app refused, with its outcome.
#[test]
fn the_summary_of_a_tick_names_the_messages_it_tried() {
    let mut case = Case::new("nudge-summary");
    case.app_step(true);
    case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
    case.nudge_ctl();
    let first = case.tick();
    assert_eq!(case.sent_to(), [STEP_TO]);
    assert_eq!(
        Summary::of(&first).messages,
        [(
            "s-passo".to_owned(),
            "passo".to_owned(),
            "inviato".to_owned()
        )]
    );
    case.advance(60.0);
    let second = case.tick();
    assert_eq!(
        case.sends().len(),
        1,
        "within the window, no second message"
    );
    assert_eq!(
        Summary::of(&second).messages,
        Vec::new(),
        "a tick that tries no message names none"
    );

    let mut refused = Case::new("nudge-summary-refused");
    refused.app_step(true);
    refused.messenger = Some(Arc::new(
        refused.fake_orca(json!({"send_refused": {app_sender(): "terminal_not_found"}})),
    ));
    refused.nudge_ctl();
    let record = refused.tick();
    assert_eq!(
        Summary::of(&record).messages,
        [(
            "s-passo".to_owned(),
            "passo".to_owned(),
            "errore".to_owned()
        )]
    );
}

// ---------- #938: the lock lost right before a resume ----------

/// The holder of the lock that takes it from the controller (#938).
const THIEF: &str = "another-controller";

/// Another controller (#938): once the tick saved the registry, it takes the lock when the tick reads the registry
/// again, the last read before the resume's effect, as a release and a takeover; it keeps the registry as stored at
/// that moment, and counts the saves the tick asks after it.
struct Thief {
    inner: Arc<dyn Steps>,
    store: Store,
    holder: Holder,
    saved: AtomicBool,
    at_theft: Mutex<Option<Value>>,
    saves_after: AtomicUsize,
}

impl Thief {
    fn stolen(&self) -> bool {
        self.at_theft.lock().unwrap().is_some()
    }
}

impl Steps for Thief {
    fn launched(&self, step: &LaunchedStep<'_>, at: f64) -> Result<String, StateError> {
        self.inner.launched(step, at)
    }

    fn finished(&self, key: &str, at: f64) -> Result<(), StateError> {
        self.inner.finished(key, at)
    }

    fn suspended_projects(&self) -> BTreeSet<String> {
        self.inner.suspended_projects()
    }

    fn records(&self) -> Map<String, Value> {
        let records = self.inner.records();
        if self.saved.load(Ordering::SeqCst) && !self.stolen() {
            assert!(
                self.store
                    .release_lock(&reserved(), &self.holder)
                    .unwrap()
                    .is_ok()
            );
            assert!(
                self.store
                    .acquire_lock(&reserved(), &Holder::new(THIEF).unwrap(), ttl())
                    .unwrap()
                    .is_ok()
            );
            let stored = self.store.cursor(&reserved(), &registry_name()).unwrap();
            *self.at_theft.lock().unwrap() = Some(stored);
        }
        records
    }

    fn save_records(&self, records: Map<String, Value>, at: f64) -> Result<(), StateError> {
        if self.stolen() {
            self.saves_after.fetch_add(1, Ordering::SeqCst);
        }
        let saved = self.inner.save_records(records, at);
        if saved.is_ok() {
            self.saved.store(true, Ordering::SeqCst);
        }
        saved
    }
}

impl Case {
    /// One tick of a controller whose lock another one takes right before the resume's effect (#938): the tick ends
    /// with the lock lost, the other controller still holds it, and the registry is as stored when it took it, without
    /// a save asked after.
    fn tick_with_the_lock_stolen(&mut self) {
        let outcome = self.controller.as_mut().expect("a controller").tick(false);
        assert!(
            matches!(outcome, Err(TickError::LockLost(_))),
            "{outcome:?}"
        );
        match self.store.lock_status(&reserved()).unwrap() {
            LockStatus::Held(view) => assert_eq!(view.holder(), Some(THIEF)),
            other => panic!("{other:?}"),
        }
        let thief = self.thief.as_ref().expect("a thief");
        let at_theft = thief.at_theft.lock().unwrap().clone();
        assert_eq!(
            Some(self.store.cursor(&reserved(), &registry_name()).unwrap()),
            at_theft,
            "the registry as it was when the lock passed"
        );
    }

    /// The saves the tick asked once the lock passed.
    fn saves_after_the_theft(&self) -> usize {
        self.thief
            .as_ref()
            .expect("a thief")
            .saves_after
            .load(Ordering::SeqCst)
    }
}

/// D1 at the resume of a session (`resume_one`): a lock taken by another controller after the tick's last read of the
/// registry starts no resume, records no attempt (past the format's attempts the session would be the owner's), and the
/// tick ends with the lock lost, not with a resume error.
#[test]
fn a_lock_stolen_before_a_resume_resumes_nothing_and_counts_no_attempt() {
    let mut case = Case::new("938-resume");
    case.suspended("s-a", "a", PAST, &StepOf::default());
    case.steal = true;
    case.ctl();
    case.tick_with_the_lock_stolen();
    assert!(
        case.resumer.calls().is_empty(),
        "{:?}",
        case.resumer.calls()
    );
    let record = case.the_record();
    assert_eq!(record["stato"], "sospesa", "{record}");
    assert_eq!(record["riprese"], json!([]), "{record}");
    assert_eq!(record.get("ripresa_fallita"), None, "{record}");
    assert_eq!(case.saves_after_the_theft(), 0);
    assert!(case.launched().is_empty());
}

/// D1 at the message that wakes a session of the app (#507): a lock taken by another controller after the tick's last
/// read of the registry sends no message and writes no attempt, not even one the registry's fence would refuse (past
/// three a day the session would be the owner's), and the tick ends with the lock lost.
#[test]
fn a_lock_stolen_before_a_message_sends_nothing_and_writes_no_attempt() {
    let mut case = Case::new("938-message");
    case.app_step(true);
    case.messenger = Some(Arc::new(case.fake_orca(json!({}))));
    case.steal = true;
    case.nudge_ctl();
    case.tick_with_the_lock_stolen();
    assert!(case.sends().is_empty(), "{:?}", case.sends());
    let record = case.of("s-passo");
    assert_eq!(record["stato"], "sospesa", "{record}");
    assert_eq!(record.get("nudge"), None, "{record}");
    assert_eq!(
        case.saves_after_the_theft(),
        0,
        "no attempt written once the lock passed"
    );
}
