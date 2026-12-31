//! The options of `regia controller run` that go past the resident's configuration, each by its effect (#821): the binary
//! itself, so the same cases hold whatever file wires the controller. `tests/controller_run.rs` has the command's own
//! behavior, and the unit tests of the command that the rounds, the interval, the limits, the model and the effort reach
//! the configuration.
//!
//! Every case is a round of the controller's trace `work`, a task ready on alpha and nothing on beta (`budget-unknown` for
//! `--no-wake`), at the fixtures' instant, on a state folder of its own and the fake `gh`. The agents are the `probe`, which
//! ends at once, and their app is the fake `orca`, which knows no launch: a launch that tries it fails before any effect and
//! leaves the call in the fake's log.
//!
//! The usage in the probes' cache was read at the fixtures' instant, with the user's consent given: a precheck, or a gate of
//! the chronicler, on the machine's clock finds it too old and asks the provider again. The variables of the credentials
//! name files that do not exist, so there is no token to ask with.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use regia_agents::{Platform, claude_slug};
use regia_conformance::{
    FIXTURE_NOW, StateRow, app_config_dir, bin_dir, fixture_for_rust, fixtures_root, place_fake,
    prepare_state_dir, read_json, regia_binary, state_rows, write_state,
};
use regia_core::moviola::{due_variables, issues_variable};
use regia_exec::Program;
use regia_exec::harness::launch;
use regia_identity::{env_var, prototype_env_var};
use serde_json::{Value, json};

/// The session of a chat of the owner, stopped by the usage limit, that the regia did not start.
const CHAT: &str = "chat-of-the-owner";

fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// `path` inside a string of a JSON text.
fn in_json(path: &Path) -> String {
    let quoted = json!(path).to_string();
    quoted[1..quoted.len() - 1].to_owned()
}

/// An operation due at any hour of any day.
fn operation(name: &str, action: &str) -> Value {
    json!({"nome": name, "ora": "00:00", "giorni": "tutti", "azione": action, "prompt": "regia: giornalieri"})
}

fn operations(list: &[Value]) -> String {
    json!({"operazioni": list}).to_string()
}

/// The row of the probes' cache: Claude's usage as the case `name` of the traces has it, `usage`, read a minute before the
/// fixtures' instant.
fn usage_row(usage: &Value) -> StateRow {
    let at = FIXTURE_NOW
        .parse::<jiff::Timestamp>()
        .unwrap()
        .checked_sub(jiff::SignedDuration::from_secs(60))
        .unwrap()
        .strftime("%Y-%m-%dT%H:%M:%S.000+00:00")
        .to_string();
    let mut reading = usage["provider"]["claude"].clone();
    let fields = reading.as_object_mut().unwrap();
    fields.remove("eta_s");
    fields.remove("da_cache");
    let (valid, valid_at) = if reading["stato"] == "ok" {
        (reading.clone(), json!(at))
    } else {
        (Value::Null, Value::Null)
    };
    StateRow {
        kind: "cache".to_owned(),
        key: "budget".to_owned(),
        doc: json!({"provider": {"claude": {"valido": valid, "valido_il": valid_at, "ultimo": reading}}, "ultimo_tentativo": at}),
    }
}

/// A run's folders.
struct Fixture {
    /// The harness's folder, which is the state folder and the machine's home too.
    run: PathBuf,
    home: PathBuf,
    dossier: PathBuf,
    responses: PathBuf,
    claude: PathBuf,
    orca: PathBuf,
    orca_log: PathBuf,
}

/// What a round left: its line of the log, and the calls the fake `orca` had besides the precheck's reads.
struct Round {
    line: Value,
    host_calls: Vec<String>,
}

impl Fixture {
    /// The state and the tracker of the trace `case`, with no controller and no step, and no operation in the regia's home.
    fn new(label: &str, case: &str) -> Fixture {
        let run = prepare_state_dir(&format!("controller-options-{label}"));
        let file = |name: &str| -> Value {
            read_json(
                &fixtures_root()
                    .join("controller")
                    .join("cases")
                    .join(case)
                    .join(name),
            )
        };
        let (home, dossier, bin) = (run.join("home"), run.join("dossier"), run.join("bin"));
        for folder in [
            &home.join("config"),
            &home.join("skills/regia/references"),
            &dossier.join("alpha"),
            &dossier.join("beta"),
            &app_config_dir(&run),
            &bin,
        ] {
            fs::create_dir_all(folder).unwrap();
        }
        let state = file("state.json");
        let mut rows: Vec<StateRow> = state["documents"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| matches!(row["chiave"].as_str(), Some("alpha" | "beta")))
            .map(|row| StateRow {
                kind: row["tipo"].as_str().unwrap().to_owned(),
                key: row["chiave"].as_str().unwrap().to_owned(),
                doc: row["doc"].clone(),
            })
            .collect();
        rows.push(usage_row(&file("case.json")["usage"]));
        write_state(&run, &rows);
        fs::write(
            run.join("tracker.json"),
            state["files"]["tracker.json"].to_string(),
        )
        .unwrap();
        fs::write(
            app_config_dir(&run).join(regia_agents::SETTINGS_FILE),
            "probes = \"granted\"\n",
        )
        .unwrap();
        fs::write(
            home.join("skills/regia/references/cronista.md"),
            "Tell the story.\n",
        )
        .unwrap();
        fs::write(home.join("config/controller.json"), operations(&[])).unwrap();

        let mut answers: Value = serde_json::from_str(
            &file("responses.json")
                .to_string()
                .replace("{dossier}", &in_json(&dossier)),
        )
        .unwrap();
        let fields = answers.as_object_mut().unwrap();
        fields.remove("comments");
        fields.insert("issues".to_owned(), json!({}));
        let pages = fields["issue_pages"].clone();
        fields.insert("all_pages".to_owned(), pages);
        let responses = run.join("responses.json");
        fs::write(&responses, answers.to_string()).unwrap();

        let (claude, orca) = (bin.join(exe("claude")), bin.join(exe("orca")));
        place_fake(&bin_dir().join(exe("probe")), &claude);
        place_fake(&bin_dir().join(exe("fake-orca")), &orca);
        let (host_answers, orca_log) = (bin.join("answers.json"), bin.join("calls.log"));
        fs::write(&host_answers, json!({"orca": {}}).to_string()).unwrap();
        fs::write(
            bin.join("fixture.json"),
            json!({"responses": host_answers, "log": orca_log}).to_string(),
        )
        .unwrap();
        Fixture {
            run,
            home,
            dossier,
            responses,
            claude,
            orca,
            orca_log,
        }
    }

    /// The operations of the regia's home.
    fn scheduled(self, list: &[Value]) -> Fixture {
        fs::write(self.home.join("config/controller.json"), operations(list)).unwrap();
        self
    }

    /// A chat of the owner in beta's folder, stopped an hour before the fixtures' instant by a limit gone ten minutes
    /// before it. The file of an opt-in that names it, which is not the one beside the state.
    fn stopped_chat(&self) -> String {
        let now = FIXTURE_NOW.parse::<jiff::Timestamp>().unwrap().as_second();
        let stamp = |at: i64| {
            jiff::Timestamp::from_second(at)
                .unwrap()
                .strftime("%Y-%m-%dT%H:%M:%S.000Z")
                .to_string()
        };
        let work = self.dossier.join("beta");
        let entries = [
            json!({"type": "user", "timestamp": stamp(now - 3660), "sessionId": CHAT, "cwd": work, "entrypoint": "cli",
                   "message": {"role": "user", "content": "a question"}}),
            json!({"type": "assistant", "timestamp": stamp(now - 3600), "sessionId": CHAT, "cwd": work, "entrypoint": "cli",
                   "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "You've hit your session limit \u{b7} resets 11pm (Europe/Rome)"}]},
                   "apiError": "usage_limit_reached", "error": "rate_limit", "isApiErrorMessage": true, "apiErrorStatus": 429,
                   "quotaLimits": {"status": "rejected", "resetsAt": now - 600, "rateLimitType": "five_hour", "isUsingOverage": false}}),
        ];
        let folder = self.run.join("claude/projects").join(claude_slug(&work));
        fs::create_dir_all(&folder).unwrap();
        let text: String = entries.iter().map(|entry| format!("{entry}\n")).collect();
        fs::write(folder.join(format!("{CHAT}.jsonl")), text).unwrap();
        let opt_in = self.run.join("allowed.json");
        fs::write(&opt_in, json!({"sessioni": [CHAT]}).to_string()).unwrap();
        opt_in.display().to_string()
    }

    /// One round of the command with `options`.
    fn round(&self, options: &[&str]) -> Round {
        let args: Vec<String> = ["controller", "run", "--once"]
            .iter()
            .chain(options)
            .map(|arg| (*arg).to_owned())
            .collect();
        let (launch, _) = fixture_for_rust(
            launch(&regia_binary(), &args, &self.run),
            &self.responses,
            &self.run,
        );
        // What the shell of whoever runs the tests may set, and a round would follow out of this folder: another file of
        // issues, other credentials, a file of the precheck's times, a probe that never ends.
        let (stall, rounds) = due_variables();
        let launch = [
            env_var("PRECHECK_TIMES"),
            prototype_env_var("CLAUDE_CARTELLE"),
            "REGIA_PROBE_MODE".to_owned(),
            issues_variable().to_owned(),
            stall.to_owned(),
            rounds.to_owned(),
        ]
        .iter()
        .fold(launch, |launch, name| launch.without(name));
        let output = launch
            // The maintenance cleans the product's cache, which on Linux this variable moves and elsewhere the home.
            .env("XDG_CACHE_HOME", self.run.join("cache"))
            .env(&prototype_env_var("HOME"), &self.home)
            .env(&env_var("LANG"), "en")
            .env("CLAUDE_CONFIG_DIR", self.run.join("claude"))
            .env(&Program::Claude.env_name(), &self.claude)
            .env(&Program::Codex.env_name(), &self.claude)
            .env(&Program::Orca.env_name(), &self.orca)
            .run()
            .expect("the command runs");
        let said = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.status.code(), Some(0), "{options:?}: {said}");
        let log = fs::read_to_string(self.run.join("controller.log")).expect("the log");
        let host_calls = fs::read_to_string(&self.orca_log)
            .unwrap_or_default()
            .lines()
            .filter(|call| !call.starts_with("orchestration "))
            .map(str::to_owned)
            .collect();
        Round {
            line: serde_json::from_str(log.lines().last().unwrap()).unwrap(),
            host_calls,
        }
    }
}

impl Round {
    /// The projects a step started for, each with the surface that took it.
    fn launched(&self) -> Vec<(&str, &str)> {
        self.line["lanciati"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|step| {
                (
                    step["progetto"].as_str().unwrap(),
                    step["adapter"].as_str().unwrap(),
                )
            })
            .collect()
    }

    /// What the operation `name` did in the round.
    fn operation(&self, name: &str) -> &Value {
        self.line["operazioni"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|voice| voice["nome"] == name)
            .unwrap_or_else(|| panic!("no operation {name}: {}", self.line))
    }

    /// The projects the chronicler looked at, each with the surface that took its session.
    fn chronicled(&self) -> Vec<(&str, Option<&str>)> {
        self.operation("cronista")["progetti"]
            .as_array()
            .unwrap_or_else(|| panic!("no project: {}", self.line))
            .iter()
            .map(|row| (row["progetto"].as_str().unwrap(), row["adapter"].as_str()))
            .collect()
    }
}

/// Where a session was started, by the row of the log that says how it went: on nothing, by the adapter's name, or, for the
/// probe, which ends without opening a session, by the error of who tried it last.
fn started_on<'a>(row: &'a Value, error: &str) -> &'a str {
    let text = row[error].as_str().unwrap_or_default();
    match row["adapter"].as_str() {
        Some(adapter) => adapter,
        None if text.starts_with("claude exited with code 0") => "a process",
        None if text.starts_with("Orca is not reachable") => "the app",
        None if text.starts_with("the cli launcher opens no chat") => "nowhere",
        None => panic!("neither started nor tried: {row}"),
    }
}

/// `--launcher` says where the step, the scheduled chat and the chronicler's sessions start, and whether the maintenance
/// deletes: `fake` starts and deletes nothing; `cli` starts processes and opens no chat; `auto`, the default, tries the
/// agents' app first, for the chat too, and falls back to a process; `orca` does not fall back.
#[test]
fn the_launcher_is_where_everything_starts() {
    // The maintenance only counts on its first day: here it has had one, two days before, whatever the machine's zone.
    let counted = StateRow {
        kind: "cursore".to_owned(),
        key: "controller:operazioni".to_owned(),
        doc: json!({"valore": {"v": 1, "ops": {"pulizia": {"giorno": "2026-01-08", "esito": "a-secco", "t": "2026-01-08T09:00:00Z"}}},
                    "aggiornato": "2026-01-08T09:00:00.000+00:00"}),
    };
    let all = [
        operation("giornalieri", "chat"),
        operation("cronista", "cronista"),
        operation("pulizia", "manutenzione"),
    ];
    let mut calls = BTreeMap::new();
    for (label, options, sessions, chat, maintenance) in [
        (
            "fake",
            &["--launcher", "fake"][..],
            "finto",
            "finto",
            "a-secco",
        ),
        (
            "cli",
            &["--launcher", "cli"],
            "a process",
            "nowhere",
            "eseguita",
        ),
        ("default", &[], "a process", "the app", "eseguita"),
        (
            "auto",
            &["--launcher", "auto"],
            "a process",
            "the app",
            "eseguita",
        ),
        (
            "orca",
            &["--launcher", "orca"],
            "the app",
            "the app",
            "eseguita",
        ),
    ] {
        let fixture = Fixture::new(&format!("launcher-{label}"), "work").scheduled(&all);
        write_state(&fixture.run, std::slice::from_ref(&counted));
        let round = fixture.round(options);
        let line = &round.line;
        let step = match line["lanciati"].get(0) {
            Some(step) => started_on(step, "errore"),
            None => started_on(&line["progetti"][0], "errore"),
        };
        assert_eq!(step, sessions, "{label}: the step: {line}");
        let rows = round.operation("cronista")["progetti"].as_array().unwrap();
        let on: Vec<&str> = rows.iter().map(|row| started_on(row, "motivo")).collect();
        assert_eq!(on, [sessions; 2], "{label}: the chronicler: {line}");
        assert_eq!(
            started_on(round.operation("giornalieri"), "motivo"),
            chat,
            "{label}: the chat: {line}"
        );
        assert_eq!(
            round.operation("pulizia")["azione"],
            maintenance,
            "{label}: {line}"
        );
        calls.insert(label, round.host_calls.len());
    }
    // The errors of `orca` say that the app was asked for all four, the chat, the chronicler's two and the step: with `auto`
    // it is asked as many times, before the processes, and with `fake` and `cli` never.
    let asked = calls["orca"];
    assert!(asked > 0);
    let expected = [
        ("auto", asked),
        ("cli", 0),
        ("default", asked),
        ("fake", 0),
        ("orca", asked),
    ];
    assert_eq!(calls, BTreeMap::from(expected));
}

/// `--project` reaches the precheck, which finds alpha's work only when alpha is asked for, and the chronicler.
#[test]
fn only_the_projects_asked_for_reach_the_precheck_and_the_chronicler() {
    for (label, options, launched, chronicled) in [
        ("all", &[][..], &["alpha"][..], &["alpha", "beta"][..]),
        ("alpha", &["--project", "alpha"], &["alpha"], &["alpha"]),
        ("beta", &["--project", "beta"], &[], &["beta"]),
        (
            "both",
            &["--project", "alpha", "--project", "beta"],
            &["alpha"],
            &["alpha", "beta"],
        ),
    ] {
        let round = Fixture::new(&format!("project-{label}"), "work")
            .scheduled(&[operation("cronista", "cronista")])
            .round(&[&["--launcher", "fake"], options].concat());
        let projects: Vec<&str> = round
            .launched()
            .iter()
            .map(|(project, _)| *project)
            .collect();
        assert_eq!(projects, launched, "{label}: {}", round.line);
        let projects: Vec<&str> = round
            .chronicled()
            .iter()
            .map(|(project, _)| *project)
            .collect();
        assert_eq!(projects, chronicled, "{label}: {}", round.line);
    }
}

/// `--no-wake`: with Claude's usage unknown and work ready, the token's wake-up is not tried. Where the probes never read
/// Claude the usage is no unknown, and nothing is woken either way.
#[test]
fn no_wake_leaves_the_token_alone() {
    let wakes = |label: &str, options: &[&str]| {
        let round = Fixture::new(&format!("wake-{label}"), "budget-unknown")
            .round(&[&["--launcher", "fake"], options].concat());
        !round.line["sveglia"].is_null()
    };
    assert_eq!(
        wakes("control", &[]),
        Platform::current().probes_read_claude()
    );
    assert!(!wakes("off", &["--no-wake"]));
}

/// `--opt-in` allows a session the regia did not start: a chat of the owner the usage limit stopped, which nobody can
/// resume from here, holds the whole round. With `--only-project-of-resumed` it holds only its own project, beta, and
/// alpha's step starts. With `--no-resume` nobody looks at it.
#[test]
fn the_options_of_the_resume_reach_it() {
    let round = |label: &str, options: &dyn Fn(&str) -> Vec<String>| {
        let fixture = Fixture::new(&format!("resume-{label}"), "work");
        let options = options(&fixture.stopped_chat());
        let mut args = vec!["--launcher", "fake"];
        args.extend(options.iter().map(String::as_str));
        let round = fixture.round(&args);
        let to_resume = fixture.run.join("da-riprendere.json");
        let listed = to_resume.is_file().then(|| {
            read_json::<Value>(&to_resume)["sessioni"]
                .as_array()
                .unwrap()
                .iter()
                .map(|voice| voice["sessione"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        });
        (round, listed)
    };
    let args = |list: &[&str]| list.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
    let started = [("alpha", "finto")];

    let (none, listed) = round("control", &|_| Vec::new());
    assert_eq!(none.launched(), started, "{}", none.line);
    assert_eq!(listed, Some(Vec::new()), "the resume looked, and saw none");

    let (held, listed) = round("opt-in", &|file| args(&["--opt-in", file]));
    assert_eq!(held.launched(), [], "{}", held.line);
    assert_eq!(held.line["decisione"], "attesa-da-riprendere");
    assert_eq!(listed, Some(vec![CHAT.to_owned()]));

    let (only, listed) = round("only", &|file| {
        args(&["--opt-in", file, "--only-project-of-resumed"])
    });
    assert_eq!(only.launched(), started, "{}", only.line);
    assert_eq!(listed, Some(vec![CHAT.to_owned()]));

    let (off, listed) = round("off", &|file| args(&["--opt-in", file, "--no-resume"]));
    assert_eq!(off.launched(), started, "{}", off.line);
    assert_eq!(listed, None, "nobody looked");
}

/// `--config` names the file of the operations in place of the one in the regia's home, which stays the home: the
/// chronicler of the file finds its specification there.
#[test]
fn the_operations_come_from_the_file_of_the_option() {
    let names = |round: &Round| -> Vec<String> {
        round.line["operazioni"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|voice| voice["nome"].as_str().unwrap().to_owned())
            .collect()
    };
    let home = [operation("giornalieri", "chat")];
    let control = Fixture::new("config-home", "work")
        .scheduled(&home)
        .round(&["--launcher", "fake"]);
    assert_eq!(names(&control), ["giornalieri"], "{}", control.line);

    let fixture = Fixture::new("config-file", "work").scheduled(&home);
    let file = fixture.run.join("mine.json");
    fs::write(&file, operations(&[operation("cronista", "cronista")])).unwrap();
    let mine = fixture.round(&[
        "--launcher",
        "fake",
        "--config",
        &file.display().to_string(),
    ]);
    assert_eq!(names(&mine), ["cronista"], "{}", mine.line);
    assert_eq!(
        mine.chronicled(),
        [("alpha", Some("finto")), ("beta", Some("finto"))]
    );
}

/// `REGIA_NOW` reaches the precheck and the chronicler's gate, not only the round. The precheck says its instant, and starts
/// a step only on a usage it reads as fresh. The gate takes an old usage of the same window too, so what tells its clock is
/// the cache: on the machine's clock it asks the provider again, and the instant of that attempt stays in the row. Where the
/// probes never read Claude nobody asks, and only the round's and the precheck's instants are left to see.
#[test]
fn the_fixed_clock_reaches_the_precheck_and_the_chronicler() {
    let fixture = Fixture::new("clock", "work").scheduled(&[operation("cronista", "cronista")]);
    let cache = || -> Vec<Value> {
        let rows = state_rows(&fixture.run);
        let rows = rows.as_array().unwrap().iter();
        rows.filter(|row| row["kind"] == "cache").cloned().collect()
    };
    let before = cache();
    assert_eq!(before.len(), 1);
    let round = fixture.round(&["--launcher", "fake"]);
    let line = &round.line;
    assert_eq!(
        (&line["t"], &line["precheck"]["t"]),
        (&json!(FIXTURE_NOW), &json!(FIXTURE_NOW)),
        "{line}"
    );
    assert_eq!(
        round.launched(),
        [("alpha", "finto")],
        "the precheck's usage: {line}"
    );
    assert_eq!(round.operation("cronista")["azione"], "valutata", "{line}");
    assert_eq!(cache(), before, "nobody asked the provider again");
    let rows = state_rows(&fixture.run);
    let written = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["key"] == "controller:operazioni")
        .unwrap_or_else(|| panic!("no cursor of the operations: {rows}"));
    assert_eq!(
        written["doc"]["aggiornato"], "2026-01-10T09:00:00.000+00:00",
        "the state's clock"
    );
    if Platform::current().probes_read_claude() {
        assert_eq!(line["budget"]["claude_5h_pct"], 20.0, "{line}");
    }
}
