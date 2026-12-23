//! The console's readers on synthetic files, written with the format's own words, and the app's resident on a
//! `Dry` wiring in a state folder of the test's own, under `target/`: the store refuses the temporary folder.

use std::sync::atomic::AtomicBool;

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

fn at_noon(day: &str) -> chrono::DateTime<chrono::FixedOffset> {
    chrono::DateTime::parse_from_rfc3339(&format!("{day}T12:00:00+00:00")).unwrap()
}

/// The prototype's `avvisi_controller`: the alarm once raised, the operations of today only, every session to
/// resume, and a last round older than three intervals reads as a controller stopped since.
#[test]
fn the_state_file_says_what_the_brief_says() {
    let folder = folder("console-status");
    assert_eq!(
        controller_warnings(&folder, at_noon("2026-12-16")),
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

    let warnings = controller_warnings(&folder, at_noon("2026-12-16")).unwrap();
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
        warnings.to_resume[0].how.as_deref(),
        Some("a fixture's way")
    );
    assert!(
        warnings.stale,
        "an hour later than three intervals of 900 s"
    );
    let early = chrono::DateTime::parse_from_rfc3339("2026-12-16T11:30:00+00:00").unwrap();
    assert!(!controller_warnings(&folder, early).unwrap().stale);
    fs::write(folder.join(c("resident.status")), status(false).to_string()).unwrap();
    assert_eq!(
        controller_warnings(&folder, at_noon("2026-12-16"))
            .unwrap()
            .budget,
        None,
        "no alarm raised, no alarm said"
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
    assert_eq!(controller_holder(&store), None, "released at the exit");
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
        controller_holder(&store).as_deref(),
        Some(other.as_str()),
        "another's lock is left alone"
    );
    assert!(
        steps(&store).unwrap().is_empty(),
        "a Dry round launches nothing"
    );
}
