//! The console's readers on synthetic files, written with the format's own words, and the app's resident on a
//! `Dry` wiring in a state folder of the test's own, under `target/`: the store refuses the temporary folder.

use std::sync::atomic::AtomicBool;

use regia_core::time;
use regia_store::{Holder, Ttl};
use serde_json::json;

use super::*;

fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-state")
        .join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// An object from the format's words: `(key, value)` pairs, the keys already read from the format.
fn object(pairs: &[(&str, Value)]) -> Value {
    Value::Object(
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect(),
    )
}

fn c(path: &str) -> &'static str {
    controller(path)
}

fn p(path: &str) -> &'static str {
    word(&format().precheck, path)
}

/// Every word this module reads is in the format: a renamed key would otherwise read as absent, silently.
#[test]
fn the_words_read_here_are_in_the_format() {
    let controller_paths = [
        "reserved_project",
        "record.t",
        "record.round",
        "record.decision",
        "record.precheck",
        "record.projects",
        "record.launched",
        "record.budget",
        "record.precheck_keys.exit",
        "record.precheck_keys.outcome",
        "record.precheck_keys.reason",
        "record.precheck_keys.error",
        "row.project",
        "row.outcome",
        "row.reason",
        "row.action",
        "row.error",
        "launched.project",
        "launched.adapter",
        "launched.agent",
        "launched.model",
        "launched.effort",
        "budget.alarm",
        "budget.rounds",
        "budget.since",
        "budget.reason",
        "status.last_round",
        "status.interval",
        "status.unknown_budget",
        "status.to_open",
        "status.holder",
        "status.pid",
        "registry.cursor",
        "registry.steps",
        "registry.drop_decision",
        "registry.record.project",
        "registry.record.agent",
        "registry.record.model",
        "registry.record.effort",
        "registry.record.adapter",
        "registry.record.state",
        "registry.record.started_t",
        "registry.record.updated_t",
        "resident.log",
        "resident.status",
        "resident.log_copies",
        "resident.line.error",
        "resident.line.tick_failed",
        "resident.line.wakeup",
    ];
    for path in controller_paths {
        assert!(
            at(&format().controller, path).is_some(),
            "controller_v1.toml has no {path}"
        );
    }
    for path in [
        "to_open.name",
        "to_open.day",
        "to_open.folder",
        "to_open.prompt",
        "to_open.reason",
    ] {
        assert!(
            at(&format().operations, path).is_some(),
            "operations_v1.toml has no {path}"
        );
    }
    let resume = [
        "files.to_resume",
        "to_resume.sessions",
        "to_resume.project",
        "to_resume.session",
        "to_resume.resets",
        "to_resume.how",
        "to_resume.reason",
        "to_resume.surface_session",
        "release.session",
        "release.all",
    ];
    for path in resume {
        assert!(
            at(&format().resume, path).is_some(),
            "resume_v1.toml has no {path}"
        );
    }
    let precheck = [
        "dossier.repo_key",
        "dossier.products_key",
        "dossier.sites_key",
        "line.keys.outcome",
        "outcomes.idle.reasons.no_event",
    ];
    for path in precheck {
        assert!(
            at(&format().precheck, path).is_some(),
            "precheck_v1.toml has no {path}"
        );
    }
    // Each decision, outcome and reason of the format finds its own name back.
    for table in ["decisions", "actions", "registry.states"] {
        for (name, found) in at(&format().controller, table)
            .and_then(toml::Value::as_table)
            .unwrap()
        {
            assert_eq!(
                name_in(&format().controller, table, found.as_str().unwrap()).as_deref(),
                Some(name.as_str())
            );
        }
    }
    for (name, found) in at(&format().resume, "decisions")
        .and_then(toml::Value::as_table)
        .unwrap()
    {
        assert_eq!(
            decision(found.as_str().unwrap()).name.as_deref(),
            Some(name.as_str())
        );
    }
    let idle = outcome(p("outcomes.idle.word"));
    assert_eq!(idle.name.as_deref(), Some("idle"));
    assert_eq!(
        reason(&idle, p("outcomes.idle.reasons.budget"))
            .name
            .as_deref(),
        Some("idle.budget")
    );
    assert_eq!(
        reason(&Word::default(), p("outcomes.error.reasons.tracker"))
            .name
            .as_deref(),
        Some("error.tracker")
    );
    assert_eq!(
        decision("an-unknown-word"),
        Word {
            name: None,
            word: "an-unknown-word".into()
        }
    );
}

/// A tick's line, a failed round's, a wake-up's, the registry's and a line that does not read: the console gets
/// the rounds, oldest first, with the format's names, and skips the rest. The limit reaches into the copy.
#[test]
fn the_log_reads_as_rounds_with_the_format_s_names() {
    let folder = folder("console-log");
    let precheck = object(&[
        (c("record.precheck_keys.exit"), json!(3)),
        (
            c("record.precheck_keys.outcome"),
            json!(p("outcomes.idle.word")),
        ),
        (
            c("record.precheck_keys.reason"),
            json!(p("outcomes.idle.reasons.wip_limit")),
        ),
    ]);
    let row = object(&[
        (c("row.project"), json!("alpha")),
        (c("row.outcome"), json!(p("outcomes.new_activity.word"))),
        (
            c("row.reason"),
            json!(p("outcomes.new_activity.reasons.ready")),
        ),
        (c("row.action"), json!(c("actions.skipped_alive"))),
    ]);
    let launch = object(&[
        (c("launched.project"), json!("beta")),
        (c("launched.agent"), json!("claude")),
        (c("launched.model"), json!("opus")),
    ]);
    let tick = |round: i64, decision: &str| {
        object(&[
            (c("record.t"), json!(format!("2026-12-16T10:0{round}:00Z"))),
            (c("record.round"), json!(round)),
            (c("record.decision"), json!(decision)),
            (c("record.precheck"), precheck.clone()),
            (c("record.projects"), json!([row.clone()])),
            (c("record.launched"), json!([launch.clone()])),
            (
                c("record.budget"),
                object(&[(c("budget.alarm"), json!(true))]),
            ),
        ])
    };
    let failed = object(&[
        (c("record.round"), json!(3)),
        (c("record.decision"), json!(c("resident.line.tick_failed"))),
        (c("resident.line.error"), json!("disk full")),
    ]);
    let wakeup = object(&[
        (c("record.round"), json!(4)),
        (c("record.decision"), json!(c("resident.line.wakeup"))),
    ]);
    let dropped = object(&[(c("record.decision"), json!(c("registry.drop_decision")))]);
    let log = c("resident.log");
    fs::write(
        folder.join(format!("{log}.1")),
        format!("{}\n", tick(1, c("decisions.launch"))),
    )
    .unwrap();
    let lines = [
        tick(2, c("decisions.no_launch")).to_string(),
        "not json".to_owned(),
        failed.to_string(),
        dropped.to_string(),
        wakeup.to_string(),
    ];
    fs::write(folder.join(log), lines.join("\n") + "\n").unwrap();

    let all = rounds(&folder, 10);
    assert_eq!(
        all.iter().map(|round| round.kind).collect::<Vec<_>>(),
        [
            RoundKind::Tick,
            RoundKind::Tick,
            RoundKind::Failed,
            RoundKind::Wakeup
        ]
    );
    assert_eq!(
        all.iter().map(|round| round.round).collect::<Vec<_>>(),
        [Some(1), Some(2), Some(3), Some(4)],
        "oldest first, from the copy on"
    );
    let second = &all[1];
    assert_eq!(
        second
            .decision
            .as_ref()
            .and_then(|word| word.name.as_deref()),
        Some("no_launch")
    );
    let seen = second.precheck.as_ref().unwrap();
    assert_eq!(
        (
            seen.exit,
            seen.outcome.as_ref().and_then(|w| w.name.as_deref())
        ),
        (Some(3), Some("idle"))
    );
    assert_eq!(
        seen.reason.as_ref().and_then(|w| w.name.as_deref()),
        Some("idle.wip_limit")
    );
    let project = &second.projects[0];
    assert_eq!(
        (
            project.project.as_str(),
            project.action.as_ref().and_then(|w| w.name.as_deref())
        ),
        ("alpha", Some("skipped_alive"))
    );
    assert_eq!(
        project.reason.as_ref().and_then(|w| w.name.as_deref()),
        Some("new_activity.ready")
    );
    assert_eq!(
        (
            second.launched[0].project.as_deref(),
            second.launched[0].model.as_deref()
        ),
        (Some("beta"), Some("opus"))
    );
    assert!(second.budget_alarm);
    assert_eq!(all[2].error.as_deref(), Some("disk full"));
    assert_eq!(
        rounds(&folder, 2)
            .iter()
            .map(|round| round.round)
            .collect::<Vec<_>>(),
        [Some(3), Some(4)],
        "the newest two"
    );
    assert!(
        rounds(&folder.join("missing"), 5).is_empty(),
        "no log, no round"
    );
}

fn at_noon(day: &str) -> jiff::Zoned {
    time::rfc3339(&format!("{day}T12:00:00+00:00")).unwrap()
}

/// The prototype's `avvisi_controller`: the alarm once raised, the operations of today only, every session to
/// resume, and a last round older than three intervals reads as a controller stopped since.
#[test]
fn the_state_file_says_what_the_brief_says() {
    let folder = folder("console-status");
    assert_eq!(
        controller_warnings(&folder, &at_noon("2026-12-16")),
        None,
        "nothing to read, nothing to say"
    );
    let o = |path: &str| word(&format().operations, path).to_owned();
    let entry = |name: &str, day: &str| json!({ o("to_open.name"): name, o("to_open.day"): day, o("to_open.folder"): "/fixture/alpha", o("to_open.reason"): "a fixture's reason" });
    let budget = |alarm: bool| {
        object(&[
            (c("budget.rounds"), json!(5)),
            (c("budget.since"), json!("2026-12-16T09:00:00Z")),
            (c("budget.alarm"), json!(alarm)),
        ])
    };
    let operation = |day: &str, outcome: &str| json!({ o("entry.day"): day, o("entry.outcome"): o(outcome), o("entry.open_since"): "2026-12-15T07:00:00Z" });
    let held = || {
        json!({
            "held": operation("2026-12-16", "outcomes.previous_open"),
            "held yesterday": operation("2026-12-15", "outcomes.previous_open"),
            "opened": operation("2026-12-16", "outcomes.launched"),
        })
    };
    let status = |alarm: bool| {
        object(&[
            (c("status.last_round"), json!("2026-12-16T11:00:00Z")),
            (c("status.interval"), json!(900.0)),
            (c("status.unknown_budget"), budget(alarm)),
            (
                c("status.to_open"),
                json!([
                    entry("today", "2026-12-16"),
                    entry("yesterday", "2026-12-15")
                ]),
            ),
            (c("status.operations"), held()),
        ])
    };
    fs::write(folder.join(c("resident.status")), status(true).to_string()).unwrap();
    let r = |path: &str| word(&format().resume, path).to_owned();
    let sessions = json!({ r("to_resume.sessions"): [{ r("to_resume.project"): "alpha", r("to_resume.session"): "s-1", r("to_resume.how"): "a fixture's way" }] });
    fs::write(
        folder.join(word(&format().resume, "files.to_resume")),
        sessions.to_string(),
    )
    .unwrap();

    let warnings = controller_warnings(&folder, &at_noon("2026-12-16")).unwrap();
    assert_eq!(
        warnings.budget,
        Some(UnknownBudget {
            rounds: 5,
            since: Some("2026-12-16T09:00:00Z".into()),
            reason: None
        })
    );
    assert_eq!(
        warnings
            .to_open
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        ["today"]
    );
    assert_eq!(
        warnings.held_by_previous,
        [HeldByPrevious {
            name: "held".into(),
            open_since: Some("2026-12-15T07:00:00Z".into())
        }],
        "today's chat held by the one before, as the brief has it (#932)"
    );
    let brief = brief_controller(
        &folder,
        &at_noon("2026-12-16"),
        jiff::civil::date(2026, 12, 16),
    )
    .unwrap();
    assert_eq!(
        brief
            .held_by_previous
            .iter()
            .map(|chat| (chat.name.as_str(), chat.open_since.as_str()))
            .collect::<Vec<_>>(),
        [("held", Some("2026-12-15T07:00:00Z"))]
    );
    assert_eq!(
        warnings.to_resume[0].how.as_deref(),
        Some("a fixture's way")
    );
    assert!(
        warnings.stale,
        "an hour later than three intervals of 900 s"
    );
    let early = time::rfc3339("2026-12-16T11:30:00+00:00").unwrap();
    assert!(!controller_warnings(&folder, &early).unwrap().stale);
    fs::write(folder.join(c("resident.status")), status(false).to_string()).unwrap();
    assert_eq!(
        controller_warnings(&folder, &at_noon("2026-12-16"))
            .unwrap()
            .budget,
        None,
        "no alarm raised, no alarm said"
    );
}

/// #949/V3, #932: the registry keeps a finished step for a week, as the controller saves it, so the reader gives it beside
/// the ones at work, and tells them apart by the format's word; a step finished before that is gone.
#[test]
fn a_finished_step_stays_a_week_in_the_registry_and_is_told_apart() {
    use regia_controller::engine::native::StoreSteps;
    use regia_controller::engine::{LaunchedStep, StepReceipt, Steps as _};

    const DAY: f64 = 86_400.0;
    let now = 1_766_000_000.0;
    let store = Store::at(folder("console-steps-finished")).unwrap();
    let holder = Holder::new("the-steps-test").unwrap();
    let ttl = Ttl::from_secs(600).unwrap();
    assert!(
        store
            .acquire_lock(&reserved().unwrap(), &holder, ttl)
            .unwrap()
            .is_ok()
    );
    let registry = StoreSteps::new(store.clone(), holder);
    registry.load().unwrap();
    let receipt = StepReceipt {
        adapter: "surface".to_owned(),
        agent: "service".to_owned(),
        model: None,
        effort: None,
        session: None,
        transcript: None,
        pid: None,
        log: None,
        started: true,
        surface_session: None,
        marker: None,
    };
    let launch = |project: &str, at: f64| {
        let step = LaunchedStep {
            project,
            folder: "/fixture",
            prompt: "",
            receipt: &receipt,
        };
        registry.launched(&step, at).unwrap()
    };
    for (project, launched, finished) in [
        ("long-ago", now - 9.0 * DAY, now - 8.0 * DAY),
        ("ended-first", now - 2.0 * DAY, now - 1.9 * DAY),
        ("ended-later", now - 1.0 * DAY, now - 0.9 * DAY),
    ] {
        let key = launch(project, launched);
        registry.finished(&key, finished).unwrap();
    }
    launch("at-work", now);

    let found = steps(&store).unwrap();
    let of = |finished: bool| {
        found
            .iter()
            .filter(|step| step.finished == finished)
            .filter_map(|step| step.project.as_deref())
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(of(false), BTreeSet::from(["at-work"]));
    assert_eq!(
        of(true),
        BTreeSet::from(["ended-first", "ended-later"]),
        "the last week's, still in the registry"
    );
    let at_work = found.iter().find(|step| !step.finished).unwrap();
    assert_eq!(
        (at_work.started.as_deref(), at_work.updated.as_deref()),
        (Some("2025-12-17T19:33:20Z"), Some("2025-12-17T19:33:20Z")),
        "the controller's seconds as an instant"
    );
}

/// #481 acceptance 3: with the probes refused the budget is read from nothing, without an error, and each provider
/// says so; the console shows «not measured» from it.
#[test]
fn with_the_probes_refused_nothing_is_read() {
    let reading = budget_refused();
    assert!(!reading.providers.is_empty());
    for (_, usage) in &reading.providers {
        assert_eq!(usage.status, UsageStatus::ProbeOff);
        assert!(usage.windows.is_empty());
    }
    let store = Store::at(folder("console-budget")).unwrap();
    let from_store = budget(&store, ProbeConsent::Refused).unwrap();
    assert!(
        from_store
            .providers
            .iter()
            .all(|(_, usage)| usage.status == UsageStatus::ProbeOff),
        "no cache, no probe"
    );
}

/// The permission mode the first start shows is the one `regia-exec` starts the workers with.
#[test]
fn the_permission_flags_are_regia_exec_s() {
    let claude = format!("{:?}", regia_exec::claude::print(None, None));
    let file = std::env::current_dir().unwrap().join("last.txt");
    let last = regia_exec::AbsolutePath::new(&file).unwrap();
    let codex = format!("{:?}", regia_exec::codex::exec(None, &last, None, None));
    for (service, flag) in WORKER_PERMISSIONS {
        let line = if service == "claude" { &claude } else { &codex };
        assert!(
            line.contains(flag),
            "{service} starts without {flag}: {line}"
        );
    }
}

struct Quiet;

impl Console for Quiet {
    fn notice(&self, _notice: &Notice) {}
}

fn dry(folder: &Path, rounds: u64) -> ResidentSpec {
    let mut spec = ResidentSpec::new(
        folder.to_path_buf(),
        Wiring::Dry,
        Arc::new(AtomicBool::new(false)),
        Arc::new(Quiet),
    );
    spec.rounds = rounds;
    spec.home = None;
    spec.precheck = Some(Arc::new(IdlePrecheck));
    spec.folders = Some(Arc::new(NoFolders));
    spec
}

/// R07 and #481 acceptance 2: one round is one tick under the lock, and a lock another controller holds stops the
/// resident before any round, naming the holder. The lock is released at the exit.
#[test]
fn a_dry_resident_runs_one_round_and_respects_another_holder() {
    let folder = folder("console-dry");
    let exit = resident(dry(&folder, 1), AgentSettings::default())
        .unwrap()
        .run();
    assert_eq!(exit, Exit::Done);
    let ran = rounds(&folder, 10);
    assert_eq!(ran.len(), 1, "one round");
    assert_eq!(
        ran[0]
            .decision
            .as_ref()
            .and_then(|word| word.name.as_deref()),
        Some("idle")
    );
    assert!(ran[0].launched.is_empty(), "nothing launched");
    let store = Store::at(&folder).unwrap();
    assert_eq!(
        controller_holder(&store),
        ControllerHolder::Free,
        "released at the exit"
    );
    let locks = locks(&store, &BTreeSet::from(["alpha".to_owned()])).unwrap();
    assert_eq!(
        locks
            .iter()
            .map(|lock| (lock.project.as_str(), lock.controller, lock.state))
            .collect::<Vec<_>>(),
        [
            (c("reserved_project"), true, LockState::Free),
            ("alpha", false, LockState::Free)
        ]
    );
    assert!(
        last_resident(&folder)
            .and_then(|last| last.last_round)
            .is_some(),
        "the state file is written"
    );

    let other = Holder::new(format!("{}-424242-0badc0de", c("reserved_project"))).unwrap();
    let ttl = Ttl::from_secs(600).unwrap();
    assert!(
        store
            .acquire_lock(&reserved().unwrap(), &other, ttl)
            .unwrap()
            .is_ok()
    );
    let exit = resident(dry(&folder, 1), AgentSettings::default())
        .unwrap()
        .run();
    assert_eq!(
        exit,
        Exit::AnotherController {
            holder: Some(other.as_str().to_owned())
        }
    );
    assert_eq!(
        rounds(&folder, 10).len(),
        1,
        "no round under another's lock"
    );
    assert_eq!(
        controller_holder(&store),
        ControllerHolder::Held(Some(other.as_str().to_owned())),
        "another's lock is left alone"
    );
    assert!(
        steps(&store).unwrap().is_empty(),
        "a Dry round launches nothing"
    );
}

/// #980: a state another program holds never reads as one whose lock is free. The lock the last write left names its
/// holder all the same; without one, or with one that expired, nobody knows until that program lets go.
#[test]
fn a_busy_state_never_reads_as_a_free_lock() {
    let clock = ManualClock::new(WallTime::now(), 1000.0, "rust/test");
    let store = Store::at(folder("console-busy"))
        .unwrap()
        .with_clock(clock.clone())
        .with_busy_wait(Duration::from_millis(5));
    let while_held = |expected: ControllerHolder| {
        hold_state(&store, || assert_eq!(controller_holder(&store), expected)).unwrap();
    };
    while_held(ControllerHolder::Unknown);
    assert_eq!(controller_holder(&store), ControllerHolder::Free);

    let holder = format!("{}-424242-0badc0de", c("reserved_project"));
    assert!(hold_controller_lock(&store, &holder, true).unwrap());
    let held = ControllerHolder::Held(Some(holder));
    while_held(held.clone());
    assert_eq!(controller_holder(&store), held);

    clock.advance(601.0);
    while_held(ControllerHolder::Unknown);
    assert_eq!(controller_holder(&store), ControllerHolder::Free, "expired");
}

/// An instant the controller keeps as a number of seconds, as the feed writes it: cut to the second, a text as it is,
/// and nothing for a number no date holds.
#[test]
fn a_number_of_seconds_is_an_instant_of_the_feed() {
    for (kept, written) in [
        (json!(1_768_032_000.999), Some("2026-01-10T08:00:00Z")),
        (json!(1_768_032_000), Some("2026-01-10T08:00:00Z")),
        (json!(-0.5), Some("1969-12-31T23:59:59Z")),
        (json!("as written"), Some("as written")),
        (json!(1e300), None),
        (json!(-1e300), None),
        (json!(null), None),
    ] {
        let record = json!({ "t": kept });
        assert_eq!(
            instant(record.as_object().unwrap(), "t").as_deref(),
            written,
            "{kept}"
        );
    }
}

// ---------- a session the owner lets go (#992) ----------

/// A project with a task ready at every round: a controller that waits for nobody starts an agent on it.
struct Ready;

impl Precheck for Ready {
    fn run(&self, _projects: &[String], _timeout_s: f64) -> PrecheckRun {
        let ready = |keys: [&str; 2]| {
            json!({
                p(keys[0]): p("outcomes.new_activity.word"),
                p(keys[1]): p("outcomes.new_activity.reasons.ready"),
            })
        };
        let mut entry = ready(["project.outcome", "project.reason"]);
        entry[p("project.id")] = json!("alpha");
        let mut line = ready(["line.keys.outcome", "line.keys.reason"]);
        line[p("line.keys.exit")] = json!(0);
        line[p("line.keys.payload")] = json!({ p("payload.projects"): [entry] });
        PrecheckRun::from_output(Some(0), &line.to_string())
    }
}

struct AlphaIn(PathBuf);

impl Folders for AlphaIn {
    fn folders(&self) -> Result<BTreeMap<String, Option<String>>, String> {
        Ok([("alpha".to_owned(), Some(self.0.display().to_string()))].into())
    }
}

const START_S: i64 = 1_792_000_000;

/// The controller of a state folder of the test's own, a round at a time: each round is the app's resident of one round,
/// on fake agents and a fake precheck, a quarter of an hour after the one before.
struct Turns {
    folder: PathBuf,
    clock: ManualClock,
    seconds: std::cell::Cell<i64>,
}

impl Turns {
    fn new(name: &str) -> Turns {
        #[allow(clippy::cast_precision_loss)]
        let start = WallTime::from_unix_secs_f64(START_S as f64).unwrap();
        Turns {
            folder: folder(name),
            clock: ManualClock::fixed(start),
            seconds: std::cell::Cell::new(START_S),
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn seconds(&self) -> f64 {
        self.seconds.get() as f64
    }

    fn now(&self) -> jiff::Zoned {
        Timestamp::from_second(self.seconds.get())
            .unwrap()
            .to_zoned(jiff::tz::TimeZone::UTC)
    }

    /// A step of `project` stopped an hour ago, which the controller will not resume by itself.
    fn stopped(&self, project: &str, session: &str) {
        let store = Store::at(&self.folder)
            .unwrap()
            .with_clock(self.clock.clone());
        stop_a_step(
            &store,
            &self.folder,
            project,
            session,
            self.seconds() - 3600.0,
        )
        .unwrap();
    }

    /// The next round: what it decided, and the projects it started an agent on.
    fn round(&self) -> (String, Vec<String>) {
        self.clock.advance(900.0);
        self.seconds.set(self.seconds.get() + 900);
        let mut spec = dry(&self.folder, 1);
        spec.precheck = Some(Arc::new(Ready));
        spec.folders = Some(Arc::new(AlphaIn(self.folder.clone())));
        spec.clock = Some(self.clock.clone());
        let exit = resident(spec, AgentSettings::default()).unwrap().run();
        assert_eq!(exit, Exit::Done);
        let last = rounds(&self.folder, 1).pop().expect("a round in the log");
        (
            last.decision.and_then(|word| word.name).unwrap_or_default(),
            last.launched
                .into_iter()
                .filter_map(|launch| launch.project)
                .collect(),
        )
    }

    /// The sessions the console shows to resume by hand.
    fn listed(&self) -> Vec<String> {
        controller_warnings(&self.folder, &self.now())
            .map(|warnings| warnings.to_resume)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|stopped| stopped.session)
            .collect()
    }

    fn let_go(&self, session: &str) -> Result<Option<String>, NotReleased> {
        release_session(&self.folder, session, &self.now())
    }

    /// The files of the releases that wait.
    fn waiting(&self) -> usize {
        fs::read_dir(self.folder.join(word(&format().resume, "files.releases")))
            .map_or(0, Iterator::count)
    }
}

fn waits() -> (String, Vec<String>) {
    ("to_resume".to_owned(), Vec::new())
}

fn starts() -> (String, Vec<String>) {
    ("launch".to_owned(), vec!["alpha".to_owned()])
}

/// #992, acceptances 1 and 2: with a session to resume by hand no round starts anything, however many go by. Once the
/// owner lets it go, by the id the list shows, the next round takes it out of the list and starts the step that waited.
/// The same limit does not bring it back; a new one does.
#[test]
fn a_session_let_go_frees_the_controller_until_its_next_limit() {
    let turns = Turns::new("console-let-go");
    turns.stopped("beta", "s-one");
    for _ in 0..3 {
        assert_eq!(turns.round(), waits(), "nobody let it go");
    }
    assert_eq!(turns.listed(), ["s-one"]);
    assert!(released(&turns.folder).is_empty());

    assert_eq!(turns.let_go("s-one"), Ok(Some("beta".to_owned())));
    assert_eq!(turns.listed(), ["s-one"], "in the list until the round");
    assert_eq!(released(&turns.folder), ["s-one"]);

    assert_eq!(turns.round(), starts());
    assert_eq!((turns.listed().len(), turns.waiting()), (0, 0));
    assert!(released(&turns.folder).is_empty());
    for _ in 0..3 {
        assert_ne!(turns.round().0, "to_resume");
        assert!(turns.listed().is_empty(), "the limit is still the same");
    }

    reach_a_limit(&turns.folder, "s-one", turns.seconds() - 60.0).unwrap();
    assert_eq!(turns.round(), waits(), "it stopped at a new limit");
    assert_eq!(turns.listed(), ["s-one"]);
    assert!(released(&turns.folder).is_empty(), "nobody let it go again");
}

/// #992, acceptance 5: of two sessions, the one let go leaves and the other still holds the controller.
#[test]
fn a_session_let_go_leaves_the_others_to_hold_the_controller() {
    let turns = Turns::new("console-let-one-go");
    turns.stopped("beta", "s-one");
    turns.stopped("gamma", "s-two");
    assert_eq!(turns.round(), waits());
    assert_eq!(turns.listed(), ["s-one", "s-two"]);

    turns.let_go("s-one").unwrap();
    assert_eq!(released(&turns.folder), ["s-one"]);
    assert_eq!(turns.round(), waits(), "the other one is still there");
    assert_eq!(turns.listed(), ["s-two"]);

    turns.let_go("s-two").unwrap();
    assert_eq!(turns.round(), starts());
}

/// #992, acceptance 3: only a session of the list can be let go, by the id the list shows. Nothing else writes a file:
/// not an empty text, not another session, not the key of the record, not the word for every session, which the list
/// itself cannot make good.
#[test]
fn only_a_session_of_the_list_can_be_let_go() {
    let turns = Turns::new("console-let-go-refused");
    assert_eq!(
        turns.let_go("s-one"),
        Err(NotReleased::NotListed),
        "no list"
    );
    turns.stopped("beta", "s-one");
    turns.round();
    let every = word(&format().resume, "release.all");
    for wrong in ["", " ", every, "s-two", "S-ONE", "s-one ", "beta/s-one"] {
        assert_eq!(
            turns.let_go(wrong),
            Err(NotReleased::NotListed),
            "{wrong:?} was let go"
        );
    }
    assert_eq!(turns.waiting(), 0, "nothing written");

    let r = |path: &str| word(&format().resume, path).to_owned();
    let list = json!({ r("to_resume.sessions"): [
        { r("to_resume.session"): every },
        { r("to_resume.session"): "" },
        { r("to_resume.project"): "beta" },
    ] });
    fs::write(turns.folder.join(r("files.to_resume")), list.to_string()).unwrap();
    for wrong in [every, ""] {
        assert_eq!(turns.let_go(wrong), Err(NotReleased::NotListed));
    }
    assert_eq!(turns.waiting(), 0, "nothing written");
}

/// A release that cannot be written is said, with the system's words, and the session is not among the released ones.
#[test]
fn a_release_that_is_not_written_is_an_error() {
    let turns = Turns::new("console-let-go-unwritten");
    turns.stopped("beta", "s-one");
    turns.round();
    let folder = turns.folder.join(word(&format().resume, "files.releases"));
    fs::write(folder, "a file where the folder goes").unwrap();
    assert!(matches!(
        turns.let_go("s-one"),
        Err(NotReleased::NotWritten(error)) if !error.is_empty()
    ));
    assert!(released(&turns.folder).is_empty());
}

/// The prototype's command line writes releases too, for a session, its chat, its record's key or every one: the list
/// says them all let go, and only the ones it has.
#[test]
fn a_release_the_command_line_wrote_counts_as_well() {
    let turns = Turns::new("console-let-go-by-hand");
    let r = |path: &str| word(&format().resume, path).to_owned();
    let session = |id: &str, chat: &str| json!({ r("to_resume.project"): "beta", r("to_resume.session"): id, r("to_resume.surface_session"): chat });
    let list =
        json!({ r("to_resume.sessions"): [session("s-one", "c-one"), session("s-two", "c-two")] });
    fs::write(turns.folder.join(r("files.to_resume")), list.to_string()).unwrap();
    release(&turns.folder, "s-gone", turns.seconds()).unwrap();
    assert!(released(&turns.folder).is_empty());
    release(&turns.folder, "c-two", turns.seconds()).unwrap();
    assert_eq!(released(&turns.folder), ["s-two"]);
    release(&turns.folder, "beta/s-one", turns.seconds()).unwrap();
    assert_eq!(released(&turns.folder), ["s-one", "s-two"]);
    fs::remove_dir_all(turns.folder.join(r("files.releases"))).unwrap();
    assert!(released(&turns.folder).is_empty());
    release(&turns.folder, &r("release.all"), turns.seconds()).unwrap();
    assert_eq!(released(&turns.folder), ["s-one", "s-two"]);
}
