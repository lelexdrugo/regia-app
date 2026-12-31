//! `regia controller run` as a command (#469, F27), the binary against a fixture: the state of the trace `no-work` of
//! #436, with the live controller's lock held as a running Python controller holds it, the tracker's answers on the
//! fake `gh`, and the dailies due at the fixture's instant in a synthetic regia's home.
//!
//! - Acceptance 2: `--once --shadow` runs on a fresh copy and launches nothing. Every file of the live state folder is
//!   the same after the run, byte for byte; the programs a launch would start are the `probe` in its beating mode, and
//!   none beats; the copy has the shadow's line, its chat on `Dry`, and the live lock released. The agents' app is the
//!   fake `orca` with no worker (#599/V9 of the dossier, fixed by #743): the precheck reads the workers of the tasks in
//!   progress from it, a read a beating probe would take for a launch, and its log may hold those reads only.
//! - The prototype's command line: a second controller exits 3 (`test_secondo_controller_da_riga_di_comando_esce_3`),
//!   and a wrong argument exits 1, not clap's 2 (`test_argomenti_errati_escono_1_non_2`, with its fourth case, the
//!   parser's own errors).
//! - The text: a round's line in each language, from the catalogs.
//! - #576/V9 (#765): with a step of the app stopped by the usage limit, past its hour, a live round sends it the resume's
//!   message through the fake `orca`; a shadow round of the same state sends nothing, and no registry is left with the
//!   attempt being sent.
//! - #769: the line of a round that starts nothing, by `--shadow` or by `--launcher fake`, ends by saying so; a live
//!   round's does not.
//! - #768: a precheck that fails leaves its whole sentence in the round's line of the log, in the state file and, on one
//!   line, in the terminal; a read that never started, a hung `gh` and an error of `gh` leave three of them.

use std::collections::BTreeMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use regia_agents::claude_slug;
use regia_conformance::{
    FIXTURE_NOW, StateRow, app_config_dir, bin_dir, fixture_for_rust, fixtures_root,
    prepare_state_dir, read_json, regia_binary, write_state,
};
use regia_controller::engine::native::new_record;
use regia_controller::engine::{LaunchedStep, StepReceipt};
use regia_core::{TrackerAnchor, anchor_file};
use regia_exec::Program;
use regia_exec::harness::launch;
use regia_identity::{env_var, prototype_env_var};
use regia_store::{CursorName, Holder, LockStatus, ProjectId, Store};
use serde_json::{Map, Value, json};

const DOSSIER: &str = "{dossier}";
const LIVE_HOLDER: &str = "controller-4242-live0000";

fn case_file(name: &str) -> Value {
    read_json(
        &fixtures_root()
            .join("controller")
            .join("cases")
            .join("no-work")
            .join(name),
    )
}

/// `{dossier}` replaced by `dossier` in every string of `value`.
fn placed(value: &Value, dossier: &str) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace(DOSSIER, dossier)),
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| placed(item, dossier)).collect())
        }
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, item)| (key.clone(), placed(item, dossier)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The answers of the fake `gh`, as `tests/controller.rs` makes them: the comments keyed by issue become that issue's.
fn fake_gh_responses(responses: &Value) -> Value {
    let mut out = responses.clone();
    let mut issues = Map::new();
    for (number, data) in responses["comments"].as_object().into_iter().flatten() {
        let mut issue = data["repository"]["issue"].clone();
        if let Some(comments) = issue.get_mut("comments").and_then(Value::as_object_mut) {
            comments
                .entry("pageInfo")
                .or_insert(json!({"hasNextPage": false, "endCursor": null}));
        }
        if let Some(nodes) = issue
            .pointer_mut("/comments/nodes")
            .and_then(Value::as_array_mut)
        {
            for node in nodes {
                let url = format!(
                    "https://tracker.invalid/issues/{number}#issuecomment-{}",
                    node["databaseId"]
                );
                node.as_object_mut()
                    .expect("a comment")
                    .entry("url")
                    .or_insert(json!(url));
            }
        }
        issues.insert(number.clone(), issue);
    }
    out.as_object_mut().expect("the answers").remove("comments");
    out["issues"] = Value::Object(issues);
    out
}

/// A run's folders: the harness's (home, settings, fake `gh`), the live state folder inside it, its shadow copy beside
/// it, the regia's home and the projects' dossier.
struct Fixture {
    run: PathBuf,
    live: PathBuf,
    copy: PathBuf,
    home: PathBuf,
    responses: PathBuf,
    beat: PathBuf,
    probes: PathBuf,
    /// The fake `orca`, and the log of its calls.
    orca: PathBuf,
    orca_log: PathBuf,
}

/// The calls of the fake `orca` a run may make: the reads of the agents' app the precheck makes (#599), and the resume's
/// status message to a stopped session of the app (#576), which launches nothing. A run that starts nothing sends no
/// message: its resume is dry, and [`Fixture::orca_sends`] counts them apart.
const ORCA_READS: [&str; 5] = [
    "worker-list",
    "task-list",
    "worker-read",
    "worker-show",
    "send",
];

/// The fake `orca` of a run's folder, answering that there is no worker, with the log of its calls beside it.
fn fake_orca(run: &Path) -> (PathBuf, PathBuf) {
    let dir = run.join("fake-orca");
    fs::create_dir_all(&dir).unwrap();
    let target = dir.join(format!("orca{}", std::env::consts::EXE_SUFFIX));
    regia_conformance::place_fake(
        &bin_dir().join(format!("fake-orca{}", std::env::consts::EXE_SUFFIX)),
        &target,
    );
    let answers = dir.join("answers.json");
    let none = json!({"orca": {"worker_list": [{"scope": {"source": "all"}, "workers": [], "page": {"hasMore": false, "nextCursor": null}}], "task_lists": {}, "transcripts": {}, "shows": {}}});
    fs::write(&answers, none.to_string()).unwrap();
    let log = dir.join("calls.log");
    fs::write(
        dir.join("fixture.json"),
        json!({"responses": answers, "log": log}).to_string(),
    )
    .unwrap();
    (target, log)
}

impl Fixture {
    /// The calls of the fake `orca` that are not the precheck's reads: none, unless a launch went through the agents' app.
    fn orca_calls_besides_the_reads(&self) -> Vec<String> {
        let calls = fs::read_to_string(&self.orca_log).unwrap_or_default();
        let read = |line: &str| {
            let words: Vec<&str> = line.split_whitespace().collect();
            words.first() == Some(&"orchestration")
                && words.get(1).is_some_and(|verb| ORCA_READS.contains(verb))
        };
        calls
            .lines()
            .filter(|line| !read(line))
            .map(str::to_owned)
            .collect()
    }

    /// The resume's messages through the fake `orca` (#576).
    fn orca_sends(&self) -> usize {
        let calls = fs::read_to_string(&self.orca_log).unwrap_or_default();
        calls
            .lines()
            .filter(|line| {
                line.split_whitespace()
                    .take(2)
                    .eq(["orchestration", "send"])
            })
            .count()
    }
}

impl Fixture {
    fn new(label: &str) -> Fixture {
        let run = prepare_state_dir(&format!("controller-run-{label}"));
        let (live, copy, home, dossier) = (
            run.join("live"),
            run.join("live-shadow"),
            run.join("home"),
            run.join("dossier"),
        );
        for folder in [
            &live,
            &home.join("config"),
            &dossier.join("alpha"),
            &dossier.join("beta"),
        ] {
            fs::create_dir_all(folder).unwrap();
        }
        let slashed = dossier.display().to_string().replace('\\', "/");
        let state = placed(&case_file("state.json"), &slashed);
        let rows: Vec<StateRow> = state["documents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| StateRow {
                kind: row["tipo"].as_str().unwrap().to_owned(),
                key: row["chiave"].as_str().unwrap().to_owned(),
                doc: row["doc"].clone(),
            })
            .collect();
        write_state(&live, &rows);
        for (name, content) in state["files"].as_object().unwrap() {
            let text = content.as_str().map_or_else(
                || serde_json::to_string_pretty(content).unwrap(),
                str::to_owned,
            );
            fs::write(live.join(name), text).unwrap();
        }
        // A trace of the controller before: what the shadow reads back, and where it adds its own line.
        fs::write(
            live.join("controller.log"),
            "{\"v\":1,\"giro\":7,\"decisione\":\"attesa-idle\"}\n",
        )
        .unwrap();
        let config = json!({"operazioni": [{"nome": "giornalieri", "ora": "00:00", "giorni": "tutti", "azione": "chat", "prompt": "regia: giornalieri"}]});
        fs::write(
            home.join("config").join("controller.json"),
            config.to_string(),
        )
        .unwrap();
        let responses = run.join("responses.json");
        fs::write(
            &responses,
            fake_gh_responses(&placed(&case_file("responses.json"), &slashed)).to_string(),
        )
        .unwrap();
        let probes = run.join("probes");
        fs::create_dir_all(&probes).unwrap();
        let probe = bin_dir().join(format!("probe{}", std::env::consts::EXE_SUFFIX));
        for program in ["claude", "codex", "orca"] {
            regia_conformance::place_fake(
                &probe,
                &probes.join(format!("{program}{}", std::env::consts::EXE_SUFFIX)),
            );
        }
        let (orca, orca_log) = fake_orca(&run);
        Fixture {
            beat: run.join("a-launch-ran.txt"),
            run,
            live,
            copy,
            home,
            responses,
            probes,
            orca,
            orca_log,
        }
    }

    /// The command against the fixture: the live state folder, the regia's home, and every program a launch would
    /// start a beating probe, by its variable and first on the path; by its variable, the agents' app is the fake
    /// `orca`, whose reads are the precheck's and no launch.
    fn command(&self, args: &[&str], language: &str) -> Ran {
        self.program(&regia_binary(), args, language)
    }

    /// [`command`](Self::command) with another binary of the product.
    fn program(&self, binary: &Path, args: &[&str], language: &str) -> Ran {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let (launch, _) =
            fixture_for_rust(launch(binary, &args, &self.run), &self.responses, &self.run);
        let path = std::env::join_paths(std::iter::once(self.probes.clone()).chain(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
        ))
        .unwrap();
        let mut launch = launch
            .env(&prototype_env_var("RUNTIME"), &self.live)
            .env(&prototype_env_var("HOME"), &self.home)
            .env(&env_var("LANG"), language)
            .env("PATH", path)
            .env("REGIA_PROBE_MODE", "beat")
            .env("REGIA_PROBE_BEAT", &self.beat);
        for program in [Program::Claude, Program::Codex] {
            let name = program.name().to_owned();
            launch = launch.env(
                &program.env_name(),
                self.probes
                    .join(format!("{name}{}", std::env::consts::EXE_SUFFIX)),
            );
        }
        let launch = launch.env(&Program::Orca.env_name(), &self.orca);
        let output = launch.run().expect("the command runs");
        Ran {
            code: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
        }
    }
}

/// What a run of the command left: its exit code and what it printed.
struct Ran {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Every file under `folder`, by its path from there, with its bytes.
fn files(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, folder: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let name = path
                    .strip_prefix(root)
                    .unwrap()
                    .display()
                    .to_string()
                    .replace('\\', "/");
                out.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(folder, folder, &mut out);
    out
}

fn digest(files: &BTreeMap<String, Vec<u8>>) -> String {
    let mut hasher = DefaultHasher::new();
    files.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn stdout(run: &Ran) -> String {
    String::from_utf8_lossy(&run.stdout).into_owned()
}

fn stderr(run: &Ran) -> String {
    String::from_utf8_lossy(&run.stderr).into_owned()
}

fn controller_lock(folder: &Path) -> LockStatus {
    Store::at(folder)
        .unwrap()
        .lock_status(&ProjectId::new("controller").unwrap())
        .unwrap()
}

/// Acceptance 2.
#[test]
fn a_shadow_round_runs_on_a_fresh_copy_and_launches_nothing() {
    let fixture = Fixture::new("shadow");
    let before = files(&fixture.live);
    assert!(
        before.contains_key(regia_store::database_name().as_str())
            && before.contains_key("tracker.json")
    );
    let run = fixture.command(&["controller", "run", "--once", "--shadow"], "en");
    assert_eq!(run.code, Some(0), "{}\n{}", stdout(&run), stderr(&run));
    let after = files(&fixture.live);
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>(),
        "no file added to the live folder, none removed"
    );
    assert!(
        after == before,
        "the live folder is the same, byte for byte"
    );
    println!(
        "live folder: {} files, digest {} before and {} after",
        before.len(),
        digest(&before),
        digest(&after)
    );
    assert!(
        !fixture.beat.exists(),
        "no program a launch starts was started"
    );
    assert_eq!(
        fixture.orca_calls_besides_the_reads(),
        Vec::<String>::new(),
        "no launch through the agents' app"
    );
    assert_eq!(
        fixture.orca_sends(),
        0,
        "no message: the shadow's resume is dry"
    );
    match controller_lock(&fixture.live) {
        LockStatus::Held(view) => assert_eq!(
            view.holder(),
            Some(LIVE_HOLDER),
            "the live controller keeps its lock"
        ),
        other => panic!("{other:?}"),
    }

    let out = stdout(&run);
    assert!(out.contains(&fixture.copy.display().to_string()), "{out}");
    assert!(
        out.contains(LIVE_HOLDER),
        "the copy's lock of the live controller is released, and the run says so: {out}"
    );
    assert!(
        out.contains("round 1 2026-01-10T09:00:00Z: precheck exit 3 idle/"),
        "{out}"
    );
    assert!(out.contains("[operations: giornalieri lanciata]"), "{out}");
    assert!(
        fixture
            .copy
            .join(regia_controller::shadow::MARKER)
            .is_file()
    );
    let log: Vec<Value> = fs::read_to_string(fixture.copy.join("controller.log"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        log.len(),
        2,
        "the trace before, then the shadow's line beside it"
    );
    let shadow = &log[1];
    assert_eq!(
        (
            shadow["giro"].clone(),
            shadow["decisione"].clone(),
            shadow["lanciati"].clone()
        ),
        (json!(1), json!("attesa-idle"), json!([]))
    );
    assert_eq!(
        (
            shadow["operazioni"][0]["azione"].clone(),
            shadow["operazioni"][0]["adapter"].clone()
        ),
        (json!("lanciata"), json!("finto")),
        "the chat on Dry"
    );
    let status: Value = read_json(&fixture.copy.join("controller-stato.json"));
    assert_eq!(status["operazioni"]["giornalieri"]["esito"], "lanciata");
    assert_eq!(
        controller_lock(&fixture.copy),
        LockStatus::Free,
        "the shadow's own lock is released at its exit"
    );
    let cursor = Store::at(&fixture.copy)
        .unwrap()
        .cursor(
            &ProjectId::new("controller").unwrap(),
            &regia_store::CursorName::new("operazioni").unwrap(),
        )
        .unwrap();
    assert_eq!(
        cursor["ops"]["giornalieri"]["esito"], "lanciata",
        "the cursor of the operations is the copy's"
    );

    // A second run replaces the copy, which carries its marker; a folder without it is left alone, and the run stops.
    let again = fixture.command(&["controller", "run", "--once", "--shadow"], "en");
    assert_eq!(again.code, Some(0), "{}", stderr(&again));
    assert_eq!(
        fs::read_to_string(fixture.copy.join("controller.log"))
            .unwrap()
            .lines()
            .count(),
        2,
        "a fresh copy, not the old one"
    );
    fs::remove_file(fixture.copy.join(regia_controller::shadow::MARKER)).unwrap();
    let refused = fixture.command(&["controller", "run", "--once", "--shadow"], "en");
    assert_eq!(refused.code, Some(1), "{}", stdout(&refused));
    assert!(
        stderr(&refused).contains("is not a shadow copy"),
        "{}",
        stderr(&refused)
    );
    assert!(
        fixture.copy.join("controller.log").is_file(),
        "the folder is left as it is"
    );
    assert!(files(&fixture.live) == before);
}

/// `test_secondo_controller_da_riga_di_comando_esce_3`: the live controller's lock, on the live folder, refuses the run.
#[test]
fn a_second_controller_from_the_command_line_exits_3() {
    let fixture = Fixture::new("second");
    let run = fixture.command(&["controller", "run", "--once", "--launcher", "fake"], "en");
    assert_eq!(run.code, Some(3), "{}", stderr(&run));
    assert!(
        stderr(&run).contains(&format!(
            "controller: another controller is active ({LIVE_HOLDER})"
        )),
        "{}",
        stderr(&run)
    );
    assert!(
        !fixture.live.join("controller-stato.json").exists()
            && fs::read_to_string(fixture.live.join("controller.log"))
                .unwrap()
                .lines()
                .count()
                == 1,
        "no round ran"
    );
    let italian = fixture.command(&["controller", "run", "--once", "--launcher", "fake"], "it");
    assert_eq!(italian.code, Some(3));
    assert!(
        stderr(&italian).contains("un altro controller è attivo"),
        "{}",
        stderr(&italian)
    );
    assert!(!fixture.beat.exists());
    assert_eq!(fixture.orca_calls_besides_the_reads(), Vec::<String>::new());
    assert_eq!(fixture.orca_sends(), 0);
}

/// `test_argomenti_errati_escono_1_non_2`, with its fourth case: the parser's own errors exit 1 too, and the fixed clock
/// of more than one round.
#[test]
fn wrong_arguments_exit_1_not_2() {
    let fixture = Fixture::new("arguments");
    for args in [
        &["--interval", "x"][..],
        &["--launcher", "boh"],
        &["--interval=-3"],
        &["--interval", "-3"],
        &["--max-steps", "0"],
        &["--rounds", "-1"],
        &["--nope"],
        &["--rounds", "2"],
    ] {
        let argv: Vec<&str> = ["controller", "run"]
            .into_iter()
            .chain(args.iter().copied())
            .collect();
        let run = fixture.command(&argv, "en");
        assert_eq!(run.code, Some(1), "{args:?}: {}", stderr(&run));
    }
    let fixed = fixture.command(&["controller", "run", "--rounds", "2"], "en");
    assert!(
        stderr(&fixed).contains("fixes the clock"),
        "{}",
        stderr(&fixed)
    );
    assert_eq!(
        fixture.command(&["controller"], "en").code,
        Some(1),
        "no subcommand"
    );
    let help = fixture.command(&["controller", "run", "--help"], "en");
    assert_eq!(help.code, Some(0));
    assert!(
        stdout(&help).contains("--shadow") && stdout(&help).contains("--launcher"),
        "{}",
        stdout(&help)
    );
    assert!(files(&fixture.live).contains_key("tracker.json"));
    assert!(
        !fixture.live.join("controller-stato.json").exists(),
        "no round ran"
    );
}

/// A round's line in Italian, with the prototype's words: the catalog's `giro`, `operazioni` and `precheck exit`.
#[test]
fn a_round_s_line_in_italian() {
    let fixture = Fixture::new("italian");
    let run = fixture.command(&["controller", "run", "--once", "--shadow"], "it");
    assert_eq!(run.code, Some(0), "{}", stderr(&run));
    let out = stdout(&run);
    assert!(
        out.contains("giro in ombra")
            && out.contains("giro 1 2026-01-10T09:00:00Z: precheck exit 3 idle/"),
        "{out}"
    );
    assert!(out.contains("[operazioni: giornalieri lanciata]"), "{out}");
}

// ---------- #576/V9 (#765): a step of the app stopped by the usage limit, past its hour ----------

/// The session of the step on the app the next cases add, and its chat in the app, which the message goes to.
const APP_SESSION: &str = "s-passo";
const APP_CHAT: &str = "claude_shadow_1";

/// The end of a round's line in a run that starts nothing (#769), in each language.
const DRY_RUN: [(&str, &str); 2] = [
    ("en", "[dry run: nothing was launched, resumed or sent]"),
    (
        "it",
        "[a secco: niente è stato lanciato, ripreso o inviato]",
    ),
];

/// The line of the run's only round, among what the command printed.
fn round_line(out: &str) -> &str {
    let lines: Vec<&str> = out
        .lines()
        .filter(|line| line.starts_with("round 1 ") || line.starts_with("giro 1 "))
        .collect();
    assert_eq!(lines.len(), 1, "{out}");
    lines[0]
}

/// The registry of the steps in a state folder, by key: the controller's cursor `passi`.
fn registry(folder: &Path) -> Map<String, Value> {
    let doc = Store::at(folder)
        .unwrap()
        .cursor(
            &ProjectId::new("controller").unwrap(),
            &CursorName::new("passi").unwrap(),
        )
        .unwrap();
    doc.get("passi")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// The outcomes of the resume's messages a record of the registry holds, in order.
fn outcomes(record: &Value) -> Vec<Value> {
    record["nudge"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|attempt| attempt["esito"].clone())
        .collect()
}

/// The last line of a state folder's `controller.log`: the round's own.
fn last_line(folder: &Path) -> Value {
    let log = fs::read_to_string(folder.join("controller.log")).unwrap();
    serde_json::from_str(log.lines().last().unwrap()).unwrap()
}

impl Fixture {
    /// A step the controller launched in a chat of the app, in the live registry: stopped by the usage limit an hour
    /// before the fixture's instant, its hour ten minutes past, as the prototype's `passo_orca` of `test_ripresa_orca.py`.
    /// Its transcript is synthetic, with the shape of a real one, in the run's own folder. A live round wakes it with
    /// the resume's message. Its key in the registry.
    fn stopped_app_step(&self) -> String {
        let now = FIXTURE_NOW.parse::<jiff::Timestamp>().unwrap().as_second();
        let stamp = |at: i64| {
            jiff::Timestamp::from_second(at)
                .unwrap()
                .strftime("%Y-%m-%dT%H:%M:%S.000Z")
                .to_string()
        };
        let (limit_at, resets) = (now - 3600, now - 600);
        let work = self.run.join("work");
        fs::create_dir_all(&work).unwrap();
        let transcript = self
            .run
            .join("claude")
            .join("projects")
            .join(claude_slug(&work))
            .join(format!("{APP_SESSION}.jsonl"));
        fs::create_dir_all(transcript.parent().unwrap()).unwrap();
        let entries = [
            json!({"type": "user", "timestamp": stamp(limit_at - 60), "sessionId": APP_SESSION, "entrypoint": "sdk-ts",
                   "message": {"role": "user", "content": "passo"}}),
            json!({"type": "assistant", "timestamp": stamp(limit_at), "sessionId": APP_SESSION, "entrypoint": "sdk-ts",
                   "message": {"role": "assistant", "model": "<synthetic>", "content": [{"type": "text", "text": "You've hit your session limit \u{b7} resets 11pm (Europe/Rome)"}]},
                   "apiError": "usage_limit_reached", "error": "rate_limit", "isApiErrorMessage": true, "apiErrorStatus": 429,
                   "quotaLimits": {"status": "rejected", "resetsAt": resets, "rateLimitType": "five_hour", "isUsingOverage": false}}),
        ];
        fs::write(
            &transcript,
            entries
                .iter()
                .map(|entry| format!("{entry}\n"))
                .collect::<String>(),
        )
        .unwrap();
        let receipt = StepReceipt {
            adapter: "orca".to_owned(),
            agent: "claude".to_owned(),
            model: None,
            effort: None,
            session: Some(APP_SESSION.to_owned()),
            transcript: Some(transcript.display().to_string()),
            pid: None,
            log: None,
            started: true,
            surface_session: Some(APP_CHAT.to_owned()),
            marker: Some("passo".to_owned()),
        };
        let folder = work.display().to_string();
        let (key, record) = new_record(
            &LaunchedStep {
                project: "alpha",
                folder: &folder,
                prompt: "passo",
                receipt: &receipt,
            },
            (limit_at - 120) as f64,
        );
        let store = Store::at(&self.live).unwrap();
        store
            .write_cursor(
                &ProjectId::new("controller").unwrap(),
                &CursorName::new("passi").unwrap(),
                json!({"v": 1, "passi": {key.as_str(): record}}),
            )
            .unwrap();
        key
    }

    /// The live controller of the fixture gone: its lock released, so a run on the live folder takes it.
    fn without_the_live_controller(&self) {
        let store = Store::at(&self.live).unwrap();
        let released = store
            .release_lock(
                &ProjectId::new("controller").unwrap(),
                &Holder::new(LIVE_HOLDER).unwrap(),
            )
            .unwrap();
        assert!(released.is_ok());
        assert_eq!(controller_lock(&self.live), LockStatus::Free);
    }
}

/// The control: a live round, on the state the shadow round below copies, sends the step of the app its message
/// (`controller.py` 1580–1583), from the app's own label, through the fake `orca`; the registry has the message the app
/// took, and the round's summary names it as the prototype's `_chiudi_giro` does (#576/V8). The run starts nothing
/// else: the launcher `cli` opens no chat, no operation is due, the precheck finds no work and nothing wakes the token.
#[test]
fn a_live_round_sends_the_resume_s_message_to_a_stopped_step_of_the_app() {
    let fixture = Fixture::new("nudge-live");
    let key = fixture.stopped_app_step();
    fixture.without_the_live_controller();
    fs::write(
        fixture.home.join("config").join("controller.json"),
        json!({"operazioni": []}).to_string(),
    )
    .unwrap();
    let run = fixture.command(
        &[
            "controller",
            "run",
            "--once",
            "--launcher",
            "cli",
            "--no-wake",
        ],
        "it",
    );
    assert_eq!(run.code, Some(0), "{}\n{}", stdout(&run), stderr(&run));
    assert_eq!(fixture.orca_sends(), 1, "the message, through the app");
    let send = fs::read_to_string(&fixture.orca_log)
        .unwrap()
        .lines()
        .find(|line| line.starts_with("orchestration send"))
        .map(str::to_owned)
        .unwrap();
    assert!(
        send.contains(&format!("--to orca_session_id:{APP_CHAT}"))
            && send.contains(&format!(
                "--from {}",
                regia_controller::resume::app_sender()
            )),
        "{send}"
    );
    assert!(
        !fixture.beat.exists(),
        "no program a launch starts was started"
    );
    assert_eq!(
        fixture.orca_calls_besides_the_reads(),
        Vec::<String>::new(),
        "no launch through the agents' app"
    );
    let record = &registry(&fixture.live)[&key];
    assert_eq!(outcomes(record), [json!("inviato")], "{record}");
    assert_eq!(
        record["nudge"][0]["messaggio"], "msg-fake",
        "the app's id of the message"
    );
    let line = last_line(&fixture.live);
    assert_eq!(
        line["nudge"],
        json!([{"progetto": "alpha", "sessione": APP_SESSION, "canale": "passo", "esito": "inviato", "inviato": record["nudge"][0]["inviato"]}])
    );
    let out = stdout(&run);
    assert!(
        out.contains(&format!(
            "[messaggio di ripresa: {APP_SESSION} (passo: inviato)]"
        )),
        "the summary names the message: {out}"
    );
    assert!(
        round_line(&out).ends_with("(passo: inviato)]"),
        "a live round's line ends as the prototype's: {out}"
    );
    for (_, dry_run) in DRY_RUN {
        assert!(!out.contains(dry_run), "not a dry run: {out}");
    }
}

/// #769: the same state in a round of `--launcher fake` on the live folder. No message reaches the fake `orca`, and the
/// round's line, whose parts read as a live round's, ends by saying that nothing went. The live registry keeps the
/// attempt as sent, without the app's id: the difference `docs/contract/commands.md` declares.
#[test]
fn a_fake_launcher_s_round_says_that_nothing_was_sent() {
    for (language, dry_run) in DRY_RUN {
        let fixture = Fixture::new(&format!("nudge-fake-{language}"));
        let key = fixture.stopped_app_step();
        fixture.without_the_live_controller();
        let run = fixture.command(
            &["controller", "run", "--once", "--launcher", "fake"],
            language,
        );
        assert_eq!(run.code, Some(0), "{}\n{}", stdout(&run), stderr(&run));
        assert_eq!(fixture.orca_sends(), 0, "no message: the resume is dry");
        assert_eq!(fixture.orca_calls_besides_the_reads(), Vec::<String>::new());
        assert!(!fixture.beat.exists());
        let record = &registry(&fixture.live)[&key];
        assert_eq!(outcomes(record), [json!("inviato")], "{record}");
        assert_eq!(
            record["nudge"][0].get("messaggio"),
            Some(&Value::Null),
            "no id of a message: {record}"
        );
        let out = stdout(&run);
        let line = round_line(&out);
        assert!(
            line.contains(&format!("{APP_SESSION} (passo: inviato)]")),
            "the parts of the line stay: {out}"
        );
        assert!(line.ends_with(dry_run), "{out}");
    }
}

/// Change 2 of #765 (#576/V9): the same state in a shadow round. The shadow decides as the live controller would, so
/// its round goes as far as the message, and sends nothing: no `send` reaches the fake `orca`, the live folder is the
/// same byte for byte, so its registry has no attempt at all, and the copy's registry has none left being sent. What
/// the copy keeps is the dry messenger's attempt, closed at once without the app's id, as #576 has it for the runs that
/// start nothing (whether such a run should spend the attempt is #576/V13's).
#[test]
fn a_shadow_round_sends_no_resume_message_to_a_stopped_step_of_the_app() {
    let fixture = Fixture::new("nudge-shadow");
    let key = fixture.stopped_app_step();
    let before = files(&fixture.live);
    let run = fixture.command(&["controller", "run", "--once", "--shadow"], "en");
    assert_eq!(run.code, Some(0), "{}\n{}", stdout(&run), stderr(&run));
    assert_eq!(
        fixture.orca_sends(),
        0,
        "no message: the shadow's resume is dry"
    );
    assert_eq!(fixture.orca_calls_besides_the_reads(), Vec::<String>::new());
    assert!(!fixture.beat.exists());
    assert!(
        files(&fixture.live) == before,
        "the live folder is the same, byte for byte"
    );
    let live = &registry(&fixture.live)[&key];
    assert!(
        live.get("nudge").is_none(),
        "the live registry has no attempt: {live}"
    );
    let copy = &registry(&fixture.copy)[&key];
    assert!(
        !outcomes(copy).contains(&json!("in-invio")),
        "no attempt left being sent in the copy: {copy}"
    );
    assert_eq!(
        (outcomes(copy), copy["nudge"][0]["messaggio"].clone()),
        (vec![json!("inviato")], Value::Null),
        "the dry messenger's attempt: {copy}"
    );
    // The round reached the message, as the live round above: the shadow's zero is not a round that never got there.
    let line = last_line(&fixture.copy);
    assert_eq!(
        (
            line["nudge"][0]["sessione"].clone(),
            line["nudge"][0]["canale"].clone()
        ),
        (json!(APP_SESSION), json!("passo")),
        "{line}"
    );
    let out = stdout(&run);
    assert!(round_line(&out).ends_with(DRY_RUN[0].1), "{out}");
}

// ---------- #768: why the precheck failed ----------

/// The command the anchor's sentence ends with, what to do about it, in either language.
const ANCHOR_AGAIN: &str = "init derive";

impl Fixture {
    /// A fixture whose live folder a round of this run may take, with no operation due.
    fn alone(label: &str) -> Fixture {
        let fixture = Fixture::new(label);
        fixture.without_the_live_controller();
        fs::write(
            fixture.home.join("config").join("controller.json"),
            json!({"operazioni": []}).to_string(),
        )
        .unwrap();
        fixture
    }

    /// The app's anchor names another owner than the fixture's `tracker.json`: the tracker is never asked.
    fn anchored_elsewhere(&self) {
        let tracker: Value = read_json(&self.live.join("tracker.json"));
        let text = |key: &str| tracker[key].as_str().unwrap().to_owned();
        let anchor = TrackerAnchor {
            owner: "example-other".to_owned(),
            repo: text("repo"),
            project_number: tracker["project_number"].as_u64().unwrap(),
            project_id: text("project_id"),
            statuses: None,
        };
        let config = app_config_dir(&self.run);
        fs::create_dir_all(&config).unwrap();
        fs::write(anchor_file(&config), anchor.file_text()).unwrap();
    }

    /// The fake `gh` with `value` under `key` of its answers.
    fn answering(&self, key: &str, value: Value) {
        let mut answers: Value = read_json(&self.responses);
        answers[key] = value;
        fs::write(&self.responses, answers.to_string()).unwrap();
    }

    /// A live round that launches nothing, and the sentence it left in the log, the same in the state file.
    fn failed_round(&self, language: &str) -> (String, String) {
        let args = [
            "controller",
            "run",
            "--once",
            "--launcher",
            "cli",
            "--no-wake",
        ];
        let run = self.command(&args, language);
        assert_eq!(run.code, Some(0), "{}\n{}", stdout(&run), stderr(&run));
        let line = last_line(&self.live);
        assert_eq!(
            (&line["decisione"], &line["precheck"]["exit"]),
            (&json!("attesa-errore"), &json!(1)),
            "{line}"
        );
        let status: Value = read_json(&self.live.join("controller-stato.json"));
        assert_eq!(status["precheck"], line["precheck"], "the state file's");
        let sentence = line["precheck"]["errore"].as_str();
        let sentence = sentence.unwrap_or_else(|| panic!("no sentence: {line}"));
        (sentence.to_owned(), round_line(&stdout(&run)).to_owned())
    }

    /// The detail of the precheck's own line, which the format cuts, with `deadline_s` seconds for the tick.
    fn precheck_detail(&self, deadline_s: &str, language: &str) -> String {
        let binary = bin_dir().join(format!("precheck{}", std::env::consts::EXE_SUFFIX));
        let run = self.program(&binary, &["--scadenza-s", deadline_s], language);
        let out = stdout(&run);
        let line: Value = serde_json::from_str(out.lines().last().unwrap()).unwrap();
        assert_eq!(line["outcome"], "error", "{line}");
        line["payload"]["dettaglio"].as_str().unwrap().to_owned()
    }
}

/// What the failing fake `gh` says on its stderr, on two lines, longer than the precheck's own line keeps.
fn refusal() -> String {
    format!(
        "HTTP 502: the kettle is empty{}\n  fill it, then ask again",
        " and cold".repeat(40)
    )
}

/// Acceptance 1: a `tracker.json` the app's anchor does not match, on long paths. The log and the state file have the
/// sentence to its last line, what to do, where the precheck's own line has its first 300 characters.
#[test]
fn a_failed_precheck_s_whole_sentence_is_in_the_log_and_in_the_state_file() {
    for language in ["en", "it"] {
        let fixture = Fixture::alone(&format!(
            "why-{language}-in-a-folder-whose-name-is-long-enough-to-push-what-to-do-out-of-the-cut"
        ));
        fixture.anchored_elsewhere();
        let (sentence, line) = fixture.failed_round(language);
        let last = sentence.lines().last().unwrap();
        assert!(last.contains(ANCHOR_AGAIN), "{sentence}");
        let detail = fixture.precheck_detail("30", language);
        assert_eq!(detail.chars().count(), 300, "{detail}");
        assert!(
            sentence.starts_with(&detail) && !detail.contains(ANCHOR_AGAIN),
            "{sentence}"
        );
        assert!(line.contains(last.trim()), "{line}");
    }
}

/// Acceptance 4: `gh` fails, and the round's line has what it said on one line, after the decision, in both languages.
#[test]
fn a_failed_gh_s_words_are_on_the_round_s_line() {
    for (language, label) in [("en", "error"), ("it", "errore")] {
        let fixture = Fixture::alone(&format!("why-gh-{language}"));
        fixture.answering("fail", json!({"error": refusal(), "exit": 1}));
        let (sentence, line) = fixture.failed_round(language);
        let whole = format!("tracker unavailable: gh api graphql: {}", refusal());
        assert_eq!(sentence, whole);
        let said = whole.replace("\n  ", " ");
        assert!(
            line.ends_with(&format!(
                " error/tracker -> attesa-errore [{label}: {said}]"
            )),
            "{line}"
        );
    }
}

/// Acceptance 2: a read that never started because the time was over, a call to `gh` that hangs, and an error of `gh`
/// leave three sentences. The tick's deadline is the precheck's argument, as no round has an option for it. The first
/// two are shorter than the format's cut, so the detail read here is the whole sentence a round would log.
#[test]
fn a_deadline_a_hung_gh_and_an_error_of_gh_read_differently() {
    let fixture = Fixture::alone("why-three");
    let never = fixture.precheck_detail("0", "en");
    fixture.answering("hang", json!({"issues 0": 60}));
    // On a loaded machine the call can come too late to start, or to say that it hangs: that run proves nothing.
    let calls = fixture.run.join("fake-gh").join("calls.log");
    let hung = (0..3)
        .map(|_| fixture.precheck_detail("8", "en"))
        .find(|_| {
            fs::read_to_string(&calls)
                .unwrap_or_default()
                .lines()
                .any(|call| call == "issues 0 hang")
        })
        .expect("a call that hung");
    fixture.answering("fail", json!({"error": refusal(), "exit": 1}));
    let refused = fixture.precheck_detail("30", "en");
    println!("never started: {never}\nhung: {hung}\nrefused: {refused}");
    assert_eq!(never, "the tick's deadline ran out");
    assert!(hung.contains("gh did not finish within"), "{hung}");
    assert!(refused.contains("HTTP 502"), "{refused}");
    for detail in [&never, &hung] {
        assert!(detail.chars().count() < 300, "{detail}");
    }
}
