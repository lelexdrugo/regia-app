//! The console's feed on synthetic state, written with the format's own words, in a stand of the test's own under
//! `target/`: the log's rounds in the order they ran, with the failures marked and the reasons by name; the owner's
//! actions apart from the controller's work; the quota «not measured» when the probes are refused; one card a
//! project, with its dossier as the brief's source gives it.

use std::fs;

use serde_json::{Value, json};

use super::*;
use crate::controller::tests::{Answer, Stand};

fn c(path: &str) -> String {
    rt::format_word("controller", path)
        .unwrap_or_else(|| panic!("the controller's format has no {path}"))
}

fn p(path: &str) -> String {
    rt::format_word("precheck", path)
        .unwrap_or_else(|| panic!("the precheck's format has no {path}"))
}

fn object(pairs: &[(String, Value)]) -> Value {
    Value::Object(pairs.iter().cloned().collect())
}

fn noon() -> jiff::Zoned {
    regia_core::time::rfc3339("2026-12-16T12:00:00+00:00").unwrap()
}

fn quiet() -> ConsoleReads {
    ConsoleReads::new(Arc::new(QuietReads), false)
}

fn name(word: Option<&WordView>) -> Option<&str> {
    word.and_then(|word| word.name.as_deref())
}

/// Every decision the console counts as a failure is a word of the formats: a renamed one would never be marked.
#[test]
fn the_failures_are_words_of_the_formats() {
    for decision in FAILED_DECISIONS {
        let path = format!("decisions.{decision}");
        let found =
            rt::format_word("controller", &path).or_else(|| rt::format_word("resume", &path));
        assert!(found.is_some(), "no decision {decision} in the formats");
    }
    assert!(rt::format_word("controller", "actions.launch_error").is_some());
}

/// N19, N20, N21: the rounds in the order they ran, the same at each read, each marked when it failed, the reason
/// a round or a project was skipped by its name; the owner's actions in a list of their own. A cursor asks for the
/// newest rounds and says whether older ones are there.
#[test]
fn the_feed_keeps_the_log_s_order_and_marks_the_failures() {
    let stand = Arc::new(Stand::new("console-feed"));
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
    let row = |project: &str, action: &str| {
        object(&[
            (c("row.project"), json!(project)),
            (c("row.action"), json!(c(action))),
        ])
    };
    let tick = |round: i64, decision: &str, projects: Vec<Value>| {
        object(&[
            (
                c("record.t"),
                json!(format!("2026-12-16T10:{round:02}:00Z")),
            ),
            (c("record.round"), json!(round)),
            (c("record.decision"), json!(c(decision))),
            (c("record.precheck"), precheck.clone()),
            (c("record.projects"), Value::Array(projects)),
        ])
    };
    let failed = object(&[
        (c("record.round"), json!(3)),
        (c("record.decision"), json!(c("resident.line.tick_failed"))),
        (c("resident.line.error"), json!("disk full")),
    ]);
    let wakeup = object(&[
        (c("record.round"), json!(5)),
        (c("record.decision"), json!(c("resident.line.wakeup"))),
    ]);
    let lines = [
        tick(
            1,
            "decisions.no_launch",
            vec![row("beta", "actions.skipped_alive")],
        ),
        tick(2, "decisions.precheck_broken", Vec::new()),
        failed,
        tick(
            4,
            "decisions.launch",
            vec![
                row("alpha", "actions.launch_error"),
                row("beta", "actions.launched"),
            ],
        ),
        wakeup,
    ];
    let log: String = lines.iter().map(|line| format!("{line}\n")).collect();
    fs::write(stand.state().join(c("resident.log")), log).unwrap();

    let host = stand.host().with_confirm(Answer::new(false));
    host.stop().unwrap();
    let reads = quiet();
    let shown = feed(&host, &reads, None, &noon(), &[]).unwrap();
    let order: Vec<Option<i64>> = shown.rounds.iter().map(|round| round.round).collect();
    assert_eq!(
        order,
        [Some(1), Some(2), Some(3), Some(4), Some(5)],
        "the order they ran in"
    );
    let failures: Vec<bool> = shown.rounds.iter().map(|round| round.failure).collect();
    assert_eq!(failures, [false, true, true, true, false]);
    let first = &shown.rounds[0];
    assert_eq!(name(first.decision.as_ref()), Some("no_launch"));
    let reason = first
        .precheck
        .as_ref()
        .and_then(|precheck| precheck.reason.as_ref());
    assert_eq!(
        name(reason),
        Some("idle.wip_limit"),
        "why the round launched nothing, by its name"
    );
    assert_eq!(
        name(first.projects[0].action.as_ref()),
        Some("skipped_alive"),
        "why a project was skipped"
    );
    assert_eq!(shown.rounds[2].error.as_deref(), Some("disk full"));
    assert!(!shown.more);
    let journal: Vec<(JournalAction, JournalOutcome)> = shown
        .journal
        .iter()
        .map(|entry| (entry.action, entry.outcome))
        .collect();
    assert_eq!(
        journal,
        [(JournalAction::Stop, JournalOutcome::Done)],
        "the owner's action, apart from the rounds"
    );
    assert_eq!(
        feed(&host, &reads, None, &noon(), &[]).unwrap().rounds,
        shown.rounds,
        "the same order at each read"
    );

    let newest = feed(&host, &reads, Some(2), &noon(), &[]).unwrap();
    assert_eq!(
        newest
            .rounds
            .iter()
            .map(|round| round.round)
            .collect::<Vec<_>>(),
        [Some(4), Some(5)]
    );
    assert!(newest.more, "older rounds are there");
    assert_eq!(
        feed(&host, &reads, Some(0), &noon(), &[])
            .unwrap()
            .rounds
            .len(),
        1,
        "at least one"
    );

    let cards: Vec<(&str, Option<&str>)> = shown
        .projects
        .cards
        .iter()
        .map(|card| {
            (
                card.project.as_str(),
                name(card.last.as_ref().and_then(|row| row.action.as_ref())),
            )
        })
        .collect();
    assert_eq!(
        cards,
        [("alpha", Some("launch_error")), ("beta", Some("launched"))],
        "one card a project, the newest round's row"
    );
    assert_eq!(
        shown.projects.cards[0].last_t.as_deref(),
        Some("2026-12-16T10:04:00Z")
    );
}

/// N11: with the probes refused each provider says it was not measured, and has no window, so no number to show:
/// the console says «not measured», never a missing value. Not read yet, and read with an error, are two other
/// states; a window read shows its remainder and its reset.
#[test]
fn the_refused_probes_read_as_not_measured() {
    let refused = budget_view(Some(Ok(rt::budget_refused())));
    assert!(refused.read && refused.error.is_none());
    assert!(!refused.providers.is_empty());
    for provider in &refused.providers {
        assert_eq!(
            provider.status,
            UsageState::ProbeOff,
            "{}",
            provider.provider
        );
        assert!(
            provider.windows.is_empty(),
            "{}: no window, so no number",
            provider.provider
        );
    }
    assert!(!budget_view(None).read, "not read yet");
    let failed = budget_view(Some(Err("the cache does not read".to_owned())));
    assert_eq!(
        (failed.read, failed.error.as_deref()),
        (true, Some("the cache does not read"))
    );

    let open = Window::Open {
        used_pct: 42.5,
        remaining_pct: 57.5,
        reset: "2026-12-16 15:00".to_owned(),
        reset_in_s: 5400,
    };
    let shown = window_view("five_hour", &open);
    assert_eq!(
        (shown.state, shown.remaining_pct, shown.reset_in_s),
        (WindowState::Open, Some(57.5), Some(5400))
    );
    let unknown = window_view(
        "seven_day",
        &Window::Unknown {
            reason: "http 429".to_owned(),
        },
    );
    assert_eq!(
        (
            unknown.state,
            unknown.remaining_pct,
            unknown.reason.as_deref()
        ),
        (WindowState::Unknown, None, Some("http 429"))
    );
}

fn warning(project: Option<&str>, folder: &str, problem: rt::Problem) -> Warning {
    Warning {
        project: project.map(str::to_owned),
        folder: folder.to_owned(),
        problem,
        branch: None,
        ahead: None,
        detail: None,
        repo: None,
        task: None,
        never_pushed: None,
        expected: false,
        site: false,
    }
}

/// N1: a project's card shows its dossier from the source of the brief's «Dossier da sistemare» (#450): the
/// registry's projects by name, each warning under its project, one without a project under its folder.
#[test]
fn a_project_s_card_shows_its_dossier() {
    let warnings = vec![
        Warning {
            ahead: Some(2),
            ..warning(Some("alpha"), "projects/alpha", rt::Problem::NotPushed)
        },
        Warning {
            branch: Some("worker/alpha-7".to_owned()),
            ..warning(
                Some("alpha"),
                "projects/alpha",
                rt::Problem::BranchNotPushed,
            )
        },
        warning(None, "projects/orphan", rt::Problem::FolderMissing),
    ];
    let view = projects_view(
        Some(Ok(rt::Dossiers {
            projects: vec!["gamma".to_owned(), "alpha".to_owned()],
            warnings,
            uncommitted: BTreeMap::from([("gamma".to_owned(), Uncommitted::Files(0))]),
        })),
        &[],
    );
    assert!(view.read && view.error.is_none());
    let names: Vec<&str> = view
        .cards
        .iter()
        .map(|card| card.project.as_str())
        .collect();
    assert_eq!(names, ["alpha", "gamma", "projects/orphan"]);
    let problems: Vec<DossierProblem> = view.cards[0]
        .dossier
        .iter()
        .map(|dossier| dossier.problem)
        .collect();
    assert_eq!(
        problems,
        [DossierProblem::NotPushed, DossierProblem::BranchNotPushed]
    );
    assert_eq!(view.cards[0].dossier[0].ahead, Some(2));
    assert!(view.cards[1].dossier.is_empty(), "a dossier in order");
    assert_eq!(view.cards[1].uncommitted, Some(0), "a dossier in order");
    assert!(!projects_view(None, &[]).read, "not read yet");
    let failed = projects_view(Some(Err("the tracker does not answer".to_owned())), &[]);
    assert_eq!(
        (failed.read, failed.error.as_deref()),
        (true, Some("the tracker does not answer"))
    );
}

/// #819: a card has the count of the files not committed, a zero too. A count git did not give is git's failure, said
/// once; a project nobody looked at, seen only in a round or with no folder in the registry, has neither, so no screen
/// can take it for one in order.
#[test]
fn a_card_has_a_count_only_when_git_gave_it() {
    let projects = ["clean", "changed", "unread", "silent", "nowhere"];
    let round = rt::Round {
        kind: rt::RoundKind::Tick,
        t: None,
        round: None,
        decision: None,
        precheck: None,
        projects: vec![rt::ProjectSeen {
            project: "visited".to_owned(),
            ..rt::ProjectSeen::default()
        }],
        launched: Vec::new(),
        error: None,
        budget_alarm: false,
        line: String::new(),
    };
    let found = rt::Dossiers {
        projects: projects.map(str::to_owned).to_vec(),
        warnings: vec![warning(
            Some("silent"),
            "projects/silent",
            rt::Problem::GitFailed,
        )],
        uncommitted: [
            ("clean", Uncommitted::Files(0)),
            ("changed", Uncommitted::Files(3)),
            ("unread", Uncommitted::NotRead),
            ("silent", Uncommitted::NotRead),
        ]
        .map(|(id, count)| (id.to_owned(), count))
        .into(),
    };
    let view = projects_view(Some(Ok(found)), &[round]);
    let cards: Vec<(&str, Option<u64>, Vec<DossierProblem>)> = view
        .cards
        .iter()
        .map(|card| {
            let problems = card.dossier.iter().map(|shown| shown.problem).collect();
            (card.project.as_str(), card.uncommitted, problems)
        })
        .collect();
    assert_eq!(
        cards,
        [
            ("changed", Some(3), vec![]),
            ("clean", Some(0), vec![]),
            ("nowhere", None, vec![]),
            ("silent", None, vec![DossierProblem::GitFailed]),
            ("unread", None, vec![DossierProblem::GitFailed]),
            ("visited", None, vec![]),
        ]
    );
}

/// The state file's warnings reach the console in the brief's own shape (`ControllerView`, #476/V11), and a
/// controller whose last round is older than three intervals reads as stopped since.
#[test]
fn the_state_file_s_warnings_are_the_brief_s() {
    let stand = Arc::new(Stand::new("console-warnings"));
    let unknown = object(&[
        (c("budget.alarm"), json!(true)),
        (c("budget.rounds"), json!(4)),
        (c("budget.since"), json!("2026-12-16T09:00:00Z")),
    ]);
    let status = object(&[
        (c("status.last_round"), json!("2026-12-16T10:00:00Z")),
        (c("status.interval"), json!(900)),
        (c("status.unknown_budget"), unknown),
    ]);
    fs::write(stand.state().join(c("resident.status")), status.to_string()).unwrap();
    let host = stand.host();
    let shown = feed(&host, &quiet(), None, &noon(), &[]).unwrap();
    let warnings: ControllerView = shown.warnings.expect("the alarm is raised");
    assert!(
        warnings.stale,
        "two hours after the last round, with a quarter of an hour between rounds"
    );
    let budget = warnings.budget.expect("the unknown budget");
    assert_eq!(
        (budget.rounds, budget.since.as_deref()),
        (4, Some("2026-12-16T09:00:00Z"))
    );
}

/// The status a fresh install shows: off, no consent, the permission mode the question will name, the minutes
/// between rounds; another holder's lock names the holder.
#[test]
fn the_status_names_the_mode_and_the_holder() {
    let stand = Arc::new(Stand::new("console-status-view"));
    let host = stand.host().with_confirm(Answer::new(true));
    let fresh = status_view(&host, &host.status());
    assert_eq!(
        (
            fresh.state,
            fresh.consent_at.as_deref(),
            fresh.blocked_by.as_deref()
        ),
        (ControllerStateView::Off, None, None)
    );
    let flags: Vec<&str> = fresh
        .permissions
        .iter()
        .map(|permission| permission.flag.as_str())
        .collect();
    assert_eq!(
        flags,
        [
            "--dangerously-skip-permissions",
            "--dangerously-bypass-approvals-and-sandbox"
        ]
    );
    assert!(fresh.minutes > 0);

    let holder = stand.take_lock();
    let answer = Answer::new(true);
    let status = host
        .start(
            answer.as_ref(),
            &regia_i18n::Catalog::new(regia_i18n::Language::En),
        )
        .unwrap();
    let blocked = status_view(&host, &status);
    assert_eq!(
        (blocked.state, blocked.blocked_by.as_deref()),
        (ControllerStateView::Blocked, Some(holder.as_str()))
    );
    assert!(
        blocked.consent_at.is_some(),
        "the yes is the consent, though another controller holds the lock"
    );
    host.stop().unwrap();
}

const FIRST: &str =
    "principal = \"claude\"\n\n[roles.replanning]\nmodel = \"model-one\"\neffort = \"high\"\n";
const SECOND: &str =
    "principal = \"codex\"\n\n[roles.replanning]\nmodel = \"model-two\"\neffort = \"medium\"\n";

fn agent(service: &str, model: &str, effort: &str) -> Option<AgentView> {
    Some(AgentView {
        service: service.to_owned(),
        model: Some(model.to_owned()),
        effort: Some(effort.to_owned()),
    })
}

/// The agent the console shows at work, and the one it shows for the next start.
fn agents(host: &ControllerHost) -> (Option<AgentView>, Option<AgentView>) {
    let view = status_view(host, &host.status());
    (view.agent, view.next_agent)
}

/// #954 acceptance 1: the console names the agent the controller started with, also once the settings name another,
/// which it shows beside it; off, it shows the one of the settings alone, for the next start; and once it is turned off
/// and on again the new one is at work and there is no other. The agent of a round is the one the console named.
#[test]
fn the_console_names_the_agent_at_work_and_beside_it_the_one_chosen_since() {
    let stand = Arc::new(Stand::new("console-agent"));
    let host = stand.host();
    let yes = Answer::new(true);
    let english = Catalog::new(regia_i18n::Language::En);
    let first = agent("claude", "model-one", "high");
    let second = agent("codex", "model-two", "medium");

    stand.choose(FIRST);
    assert_eq!(agents(&host), (None, first.clone()), "off");
    host.start(yes.as_ref(), &english).unwrap();
    assert_eq!(agents(&host), (first.clone(), None), "on, as chosen");

    stand.choose(SECOND);
    assert_eq!(
        agents(&host),
        (first.clone(), second.clone()),
        "on, and the settings name another since"
    );
    let launched = stand.first_launch().expect("a round starts an agent");
    assert_eq!(
        agent(
            launched.agent.as_deref().unwrap(),
            launched.model.as_deref().unwrap(),
            launched.effort.as_deref().unwrap()
        ),
        first,
        "the agent that starts after the change is the one the console names"
    );
    for (text, changed) in [
        (
            FIRST.replace("claude", "codex"),
            ("codex", "model-one", "high"),
        ),
        (
            FIRST.replace("model-one", "model-two"),
            ("claude", "model-two", "high"),
        ),
        (FIRST.replace("high", "low"), ("claude", "model-one", "low")),
    ] {
        stand.choose(&text);
        let (service, model, effort) = changed;
        assert_eq!(
            agents(&host),
            (first.clone(), agent(service, model, effort)),
            "one of the three is enough"
        );
    }
    stand.choose(FIRST);
    assert_eq!(agents(&host), (first.clone(), None), "chosen back");
    stand.choose("principal = 3\n");
    assert_eq!(
        agents(&host),
        (first, None),
        "settings that do not read name no other"
    );

    stand.choose(SECOND);
    host.stop().unwrap();
    assert!(host.idle(Duration::from_secs(5)));
    assert_eq!(agents(&host), (None, second.clone()), "off again");
    host.start(yes.as_ref(), &english).unwrap();
    assert_eq!(agents(&host), (second, None), "on again: only the new one");
    host.quit();
}

/// Each way a controller can start makes a new one, which reads the settings then (#954): the resume after a pause, the
/// round asked for, whose agent is at work while the controller is off, and the app's start.
#[test]
fn every_start_of_the_controller_takes_the_agent_chosen_by_then() {
    let stand = Arc::new(Stand::new("console-agent-starts"));
    let host = stand.host();
    let yes = Answer::new(true);
    let english = Catalog::new(regia_i18n::Language::En);
    let first = agent("claude", "model-one", "high");
    let second = agent("codex", "model-two", "medium");

    stand.choose(FIRST);
    host.start(yes.as_ref(), &english).unwrap();
    stand.choose(SECOND);
    host.pause().unwrap();
    let view = status_view(&host, &host.status());
    assert_eq!(
        (view.state, view.next_agent),
        (ControllerStateView::Paused, second.clone()),
        "paused, the next start's is the one chosen"
    );
    assert!(host.idle(Duration::from_secs(5)));
    assert_eq!(
        agents(&host),
        (None, second.clone()),
        "paused, none at work"
    );
    host.resume(None, &english).unwrap();
    assert_eq!(agents(&host), (second.clone(), None), "resumed");
    host.stop().unwrap();
    assert!(host.idle(Duration::from_secs(5)));

    stand.choose(FIRST);
    let round = host.round(yes.as_ref(), &english).unwrap();
    let shown = status_view(&host, &round);
    if shown.round {
        assert_eq!(
            (shown.state, shown.agent, shown.next_agent),
            (ControllerStateView::Off, first.clone(), first.clone()),
            "a round asked for, with its own agent, and off after it"
        );
    }
    assert!(host.idle(Duration::from_secs(5)));
    assert_eq!(agents(&host), (None, first.clone()), "and off after it");

    host.start(yes.as_ref(), &english).unwrap();
    host.quit();
    stand.choose(SECOND);
    let again = stand.host();
    again.boot().unwrap();
    assert_eq!(agents(&again), (second, None), "the app's start");
    again.quit();
}

/// #958: what waits for the round under way is said, the controller or one round, beside the agent of that round and,
/// always, the one the wait will end with, which follows the settings until then.
#[test]
fn the_console_says_what_waits_for_the_round_under_way() {
    let stand = Arc::new(Stand::new("console-waiting"));
    let host = stand.host();
    let yes = Answer::new(true);
    let english = Catalog::new(regia_i18n::Language::En);
    let first = agent("claude", "model-one", "high");
    let second = agent("codex", "model-two", "medium");
    let said = |status: &Status| {
        let view = serde_json::to_value(status_view(&host, status)).unwrap();
        (
            view["state"].clone(),
            view["stopping"].clone(),
            view["waiting"].clone(),
        )
    };

    stand.choose(FIRST);
    let on = host.start(yes.as_ref(), &english).unwrap();
    assert_eq!(said(&on), (json!("on"), json!(false), json!(null)));
    let held = stand.hold_a_round();
    let off = host.stop().unwrap();
    assert_eq!(said(&off), (json!("off"), json!(true), json!(null)));
    let again = host.start(yes.as_ref(), &english).unwrap();
    assert_eq!(
        said(&again),
        (json!("on"), json!(true), json!("controller"))
    );
    assert_eq!(
        agents(&host),
        (first.clone(), first.clone()),
        "the same agent is still the one it will start with"
    );
    stand.choose(SECOND);
    assert_eq!(agents(&host), (first.clone(), second.clone()));

    host.stop().unwrap();
    let round = host.round(yes.as_ref(), &english).unwrap();
    assert_eq!(said(&round), (json!("off"), json!(true), json!("round")));
    assert_eq!(agents(&host), (first, second.clone()));
    held.open();
    assert!(host.idle(Duration::from_secs(5)), "the round had its turn");
    assert_eq!(stand.residents(2), 2);
    host.start(yes.as_ref(), &english).unwrap();
    assert_eq!(agents(&host), (second, None));
    host.quit();
}

/// A start the check of the confirmed programs refused reaches the feed through the programs' source, as the app's
/// command reads it: the program, what changed, the path, and when, in UTC; with none, the feed has none.
#[test]
fn a_refused_start_reaches_the_feed() {
    use std::path::PathBuf;
    use std::time::{Duration, UNIX_EPOCH};

    use regia_exec::Program;
    use regia_exec::confirmed::{Change, Confirmed, Refusal};
    use regia_runtime::programs::{Confirmations, Seen};

    use crate::programs::{Programs, ProgramsSource};

    struct Refusing;
    impl ProgramsSource for Refusing {
        fn dir(&self) -> Option<PathBuf> {
            None
        }
        fn survey(&self, _confirmed: &[Confirmed]) -> Vec<Seen> {
            panic!("the console surveys no program")
        }
        fn trust(&self, _confirmed: &[Confirmed]) {}
        fn refusals(&self) -> Vec<Refusal> {
            vec![
                Refusal {
                    program: Program::Git,
                    path: PathBuf::from("bin").join("git"),
                    change: Change::New,
                    at: UNIX_EPOCH + Duration::from_secs(1_798_100_000),
                },
                Refusal {
                    program: Program::Claude,
                    path: PathBuf::from("bin").join("claude\u{202e}"),
                    change: Change::Moved {
                        from: PathBuf::from("old").join("claude"),
                    },
                    at: UNIX_EPOCH + Duration::from_secs(1_798_100_060),
                },
            ]
        }
    }

    let stand = Arc::new(Stand::new("console-refused"));
    let host = stand.host();
    let programs = Programs::new(Arc::new(Refusing), Confirmations::default());
    let shown = feed(&host, &quiet(), None, &noon(), &programs.refused()).unwrap();
    assert_eq!(shown.refused.len(), 2);
    let (git, claude) = (&shown.refused[0], &shown.refused[1]);
    assert_eq!(
        (
            git.program.as_str(),
            git.change,
            git.at.as_str(),
            git.from.as_deref()
        ),
        ("git", ProgramChange::New, "2026-12-24T08:13:20Z", None)
    );
    assert_eq!(
        (claude.program.as_str(), claude.change),
        ("claude", ProgramChange::Moved)
    );
    assert!(
        claude.from.is_some() && !claude.path.contains('\u{202e}'),
        "the paths are made visible: {claude:?}"
    );
    assert!(
        feed(&host, &quiet(), None, &noon(), &[])
            .unwrap()
            .refused
            .is_empty()
    );
}

/// Where a value names the old words: `adapter` anywhere, `agent` anywhere but the controller's own agent, the
/// object that pairs a service with its model and effort (`status.agent`).
fn old_names(value: &Value, path: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                let at = format!("{path}.{key}");
                let own_agent = key == "agent"
                    && path.ends_with(".status")
                    && (inner.is_null() || inner.get("service").is_some());
                if key == "adapter" || (key == "agent" && !own_agent) {
                    found.push(at.clone());
                }
                old_names(inner, &at, found);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                old_names(item, &format!("{path}[{index}]"), found);
            }
        }
        _ => {}
    }
}

/// D12, D13: the console's views say `surface` for how a step was started and `service` for who runs it, as the
/// rest of the contract does, though the controller's log and registry keep their older names; the harness's
/// fixture, which stands for the app before the screens, says the same.
#[test]
fn the_views_say_surface_and_service() {
    let text = |found: &str| Some(found.to_owned());
    let round = rt::Round {
        kind: rt::RoundKind::Tick,
        t: text("2026-12-16T10:04:00Z"),
        round: Some(4),
        decision: None,
        precheck: None,
        projects: Vec::new(),
        launched: vec![rt::LaunchSeen {
            project: text("alpha"),
            adapter: text("surface-a"),
            agent: text("service-a"),
            model: text("opus"),
            effort: text("high"),
        }],
        error: None,
        budget_alarm: false,
        line: String::new(),
    };
    let step = rt::Step {
        project: text("alpha"),
        agent: text("service-b"),
        model: text("gpt"),
        effort: text("medium"),
        adapter: text("surface-b"),
        state: None,
        finished: true,
        started: None,
        updated: None,
    };
    let round = serde_json::to_value(round_view(&round)).unwrap();
    let step = serde_json::to_value(step_view(&step)).unwrap();
    let launch = &round["launched"][0];
    assert_eq!(
        (&launch["surface"], &launch["service"]),
        (&json!("surface-a"), &json!("service-a"))
    );
    assert_eq!(
        (&step["surface"], &step["service"], &step["finished"]),
        (&json!("surface-b"), &json!("service-b"), &json!(true))
    );
    let mut found = Vec::new();
    old_names(&round, "round", &mut found);
    old_names(&step, "step", &mut found);
    assert!(found.is_empty(), "the old names are back: {found:?}");

    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui/harness/console.json");
    let consoles: Value = serde_json::from_str(&fs::read_to_string(&fixture).unwrap()).unwrap();
    let mut found = Vec::new();
    old_names(&consoles, "console", &mut found);
    assert!(
        found.is_empty(),
        "the harness's console says the old names: {found:?}"
    );
    assert!(
        consoles["demo"]["rounds"]
            .as_array()
            .is_some_and(|rounds| rounds
                .iter()
                .any(|round| round["launched"][0]["surface"].is_string())),
        "the fixture still has launches to look at"
    );
}

/// #992, acceptances 3 and 4: a session to resume by hand is let go, the app is closed and opened again before the
/// controller's next round, and the console still has it in the list, among the ones let go, with the owner's action in
/// the journal. The next round takes it out. A session that is not in the list changes nothing, and the answer says so
/// in the app's language.
#[test]
fn a_session_let_go_stays_so_across_a_restart_until_the_next_round() {
    let catalog = Catalog::new(regia_i18n::Language::En);
    let stand = Arc::new(Stand::new("console-let-go-restart"));
    let an_hour_ago = jiff::Timestamp::now().as_second() as f64 - 3600.0;
    rt::stop_a_step(&stand.store(), &stand.state(), "beta", "s-one", an_hour_ago).unwrap();
    let a_round = |host: &ControllerHost| {
        host.round(Answer::new(true).as_ref(), &catalog).unwrap();
        assert!(host.idle(Duration::from_secs(5)));
    };
    let shown = |host: &ControllerHost| {
        let feed = feed(host, &quiet(), None, &noon(), &[]).unwrap();
        let listed: Vec<Option<String>> = feed
            .warnings
            .map(|warnings| warnings.to_resume)
            .unwrap_or_default()
            .into_iter()
            .map(|stopped| stopped.session)
            .collect();
        let told = feed
            .journal
            .into_iter()
            .filter(|entry| entry.action == JournalAction::ReleaseSession)
            .map(|entry| (entry.outcome, entry.detail.unwrap_or_default()))
            .collect::<Vec<_>>();
        (listed, feed.status.released, told)
    };
    let one = || vec![Some("s-one".to_owned())];

    let host = stand.host();
    a_round(&host);
    assert_eq!(shown(&host), (one(), None, vec![]));
    for wrong in ["", "*", "s-two"] {
        assert_eq!(
            let_go(&host, wrong, &catalog),
            Err(catalog.message("console-release-not-listed")),
            "{wrong:?}"
        );
    }
    assert_eq!(shown(&host), (one(), None, vec![]), "nothing changed");
    let released = Some(vec!["s-one".to_owned()]);
    assert_eq!(let_go(&host, "s-one", &catalog).unwrap().released, released);
    drop(host);

    let again = stand.host();
    let told = vec![(JournalOutcome::Done, "beta · s-one".to_owned())];
    assert_eq!(shown(&again), (one(), released, told.clone()));
    a_round(&again);
    assert_eq!(shown(&again), (vec![], None, told), "the round applied it");
}
