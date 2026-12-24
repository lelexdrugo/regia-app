//! #915: the first launch of an agent by the binary, before the skill goes into production.
//!
//! `init apply` installs the skill in a home of the test, on the fake tracker. Then `launch` starts the fake session of
//! this crate in place of the agent, and the fake runs in its shell what an agent following the skill runs. A session
//! gets the environment of regia-exec's allow-list, so the test proves that each `regia` command of the session still
//! reaches the fake `gh`, never the user's: the native engine finds it by `REGIA_GH`, the prototype on `PATH`, and a
//! `gh` the agent types itself on `PATH` too.
//!
//! - **In CI**, on the native engine: the folder of the regia system holds no prototype.
//! - **Locally**, on a copy of the prototype named by `REGIA_HOME` (`git archive` of the dossier's `tools/`,
//!   `policies/`, `config/`, `skills/` and `templates/`), whose tracker the test replaces with the synthetic one: the
//!   same commands with the engine left to the table and forced to each side, and the tools the skill asks for.
//!
//!       REGIA_HOME=<copy> cargo test -p regia-conformance --test first_launch -- --ignored on_both_engines --nocapture
//!
//!   With `REGIA_FIRST_LAUNCH=claude` (or `codex`), once the fake session has reached the fake `gh`, the test starts
//!   the real agent the same way, in the user's home, which holds its sign-in, and gives it the path of the skill it
//!   installed; it waits for the session's end, at most ten minutes. `REGIA_FIRST_LAUNCH_MODEL` and
//!   `REGIA_FIRST_LAUNCH_EFFORT` go to `launch`, `REGIA_FIRST_LAUNCH_FOLDER` is the session's folder.
//! - **Without the prototype** (#918), in CI too: a machine that has only the product. `REGIA_HOME` is removed from
//!   `init apply` and from the session, since whoever runs the test may have it, so the skill names no folder for the
//!   prototype, and the session must not see the variable. The real agent follows, as above, once the fake one has
//!   reached the fake `gh`, and is asked three more questions; it needs no copy of the prototype:
//!
//!       REGIA_FIRST_LAUNCH=claude cargo test -p regia-conformance --test first_launch -- --ignored without_regia_home --nocapture

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use regia_conformance::{
    Case, bin_dir, fake_gh_for_run, fixtures_dir, own_folders, place_fake, prepare_state_dir,
    regia_binary, writes_log,
};
use regia_exec::Program;
use regia_identity::{BIN_NAME, PROTOTYPE_NAME, env_var, prototype_env_var};
use serde_json::{Value, json};

const FAKE_SESSION: &str = env!("CARGO_BIN_EXE_fake-session");

/// A title of the synthetic tracker (`fixtures/brief/scenarios/core.json`), of a task of `alpha` in Decision: the brief
/// and the list of `alpha` both print it, and no real tracker has it.
const SYNTHETIC: &str = "decision that blocks its own child 8";

/// The longest a real session may run.
const REAL_SESSION_CAP: Duration = Duration::from_secs(600);

/// What `REGIA_HOME` names in a trial.
#[derive(Clone, Copy)]
enum System<'a> {
    /// An empty folder: the native engine finds no prototype in it.
    Empty,
    /// A copy of the prototype, whose tracker the trial replaces with the synthetic one.
    Prototype(&'a Path),
    /// Nothing: every run of the trial removes the variable (#918).
    Unset,
}

/// One trial's folders, all under its state folder.
struct Trial {
    state: PathBuf,
    /// The home `init apply` installs the skill in.
    home: PathBuf,
    /// The value of `REGIA_HOME`: a copy of the prototype, an empty folder, or none.
    system: Option<PathBuf>,
    folder: PathBuf,
}

impl Trial {
    fn new(label: &str, system: System) -> Trial {
        let state = prepare_state_dir(label);
        let home = state.join("home");
        fs::create_dir_all(&home).unwrap();
        let regia_home = match system {
            System::Empty | System::Prototype(_) => Some(state.join("system")),
            System::Unset => None,
        };
        if let Some(regia_home) = &regia_home {
            fs::create_dir_all(regia_home).unwrap();
        }
        if let (System::Prototype(prototype), Some(regia_home)) = (system, &regia_home) {
            copy_tree(prototype, regia_home);
            let config = regia_home.join("config");
            fs::create_dir_all(&config).unwrap();
            fs::copy(
                fixtures_dir().join("tracker.json"),
                config.join("tracker.json"),
            )
            .unwrap();
            let _ = fs::remove_file(config.join("controller.json"));
        }
        let folder = env::var_os(env_var("FIRST_LAUNCH_FOLDER"))
            .filter(|value| !value.is_empty())
            .map_or_else(|| state.join("desk"), PathBuf::from);
        fs::create_dir_all(&folder).unwrap();
        Trial {
            state,
            home,
            system: regia_home,
            folder,
        }
    }

    /// `REGIA_HOME` for a run of the trial: its folder, or removed, since whoever runs the test may have it.
    fn regia_home(&self, launch: regia_exec::Launch) -> regia_exec::Launch {
        match &self.system {
            Some(system) => launch.env(&prototype_env_var("HOME"), system),
            None => launch.without(&prototype_env_var("HOME")),
        }
    }

    fn skill(&self, service: &str) -> PathBuf {
        let agent = if service == "claude" {
            ".claude"
        } else {
            ".agents"
        };
        self.home
            .join(agent)
            .join("skills")
            .join(PROTOTYPE_NAME)
            .join("SKILL.md")
    }

    /// `init apply` for this machine, natively, with the home of the trial and the fake tracker, complete: the skill
    /// in both folders, with the desk project `desk`. The tracker's configuration it writes stays in a folder of its own.
    fn install(&self) {
        let install = self.state.join("install");
        fs::create_dir_all(&install).unwrap();
        let responses = install.join("responses.json");
        fs::copy(
            Case::named("init-apply-complete").responses_path(),
            &responses,
        )
        .unwrap();
        let (gh, _) = fake_gh_for_run(&install, &responses);
        let args: Vec<String> = [
            "init",
            "apply",
            "--owner",
            "example",
            "--repo",
            "tracker",
            "--project-title",
            "Fixture",
            "--overwrite",
            "--desk-project",
            "desk",
            "--json",
        ]
        .map(str::to_owned)
        .to_vec();
        let output = self
            .regia_home(own_folders(
                regia_exec::harness::launch(&regia_binary(), &args, &install),
                &install,
            ))
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env(&env_var("ENGINE"), "rust")
            .env(&Program::Gh.env_name(), &gh)
            .run()
            .expect("run init apply");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{stderr}");
        let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(printed["skills"][0]["outcome"], "written", "{printed}");
        for service in ["claude", "codex"] {
            let text = fs::read_to_string(self.skill(service)).unwrap();
            assert!(!text.contains("{{") && !text.contains("}}"), "{service}");
            assert!(
                text.contains("example/tracker") && text.contains("`desk`"),
                "{service}"
            );
            if self.system.is_none() {
                assert!(
                    text.contains("on this machine: none."),
                    "{service}: the skill names no folder for the prototype"
                );
            }
        }
    }

    /// The fake `gh` of the session, on the synthetic tracker of the brief; its path and the log of its calls.
    fn fake_gh(&self) -> (PathBuf, PathBuf) {
        let responses = self.state.join("responses.json");
        fs::copy(Case::named("core").responses_path(), &responses).unwrap();
        fake_gh_for_run(&self.state, &responses)
    }

    /// `launch` as the session's caller runs it: the folders of the trial for the state and the configuration, the
    /// system of the trial, the fake `gh` by its variable and first on `PATH` after the binary under test, the engine
    /// left to the table, and no credentials for the prototype to read. `home` is the home the agent signs in from.
    fn launch(&self, args: &[String], gh: &Path, home: &Path) -> regia_exec::Launch {
        let mut paths = vec![bin_dir(), gh.parent().unwrap().to_path_buf()];
        paths.extend(env::var_os("PATH").iter().flat_map(env::split_paths));
        self.regia_home(own_folders(
            regia_exec::harness::launch(&regia_binary(), args, &self.state),
            &self.state,
        ))
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("PATH", env::join_paths(paths).unwrap())
        .env(&Program::Gh.env_name(), gh)
        .env(
            &prototype_env_var("CODEX_AUTH"),
            self.state.join("no-codex-auth.json"),
        )
        .env(
            &prototype_env_var("CLAUDE_CREDENTIALS"),
            self.state.join("no-claude-credentials.json"),
        )
        .without(&env_var("ENGINE"))
    }

    fn launch_args(&self, service: &str, prompt: &Path, extra: &[String]) -> Vec<String> {
        let mut args: Vec<String> = [
            "launch",
            "--surface",
            "cli",
            "--service",
            service,
            "--project",
            "alpha",
        ]
        .map(str::to_owned)
        .to_vec();
        args.extend([
            "--folder".to_owned(),
            self.folder.display().to_string(),
            "--prompt-file".to_owned(),
            prompt.display().to_string(),
        ]);
        args.extend(extra.iter().cloned());
        args
    }

    /// The fake session in place of `service`: started by `launch`, it runs `commands` and the test waits for its
    /// results. Its record and its results.
    fn fake_session(&self, service: &str, commands: &Value, gh: &Path) -> (Value, Vec<Value>) {
        let agent = self.state.join("agent").join(service);
        let _ = fs::remove_dir_all(&agent);
        fs::create_dir_all(&agent).unwrap();
        let program = agent.join(format!("{service}{}", env::consts::EXE_SUFFIX));
        place_fake(Path::new(FAKE_SESSION), &program);
        fs::write(agent.join("commands.json"), commands.to_string()).unwrap();
        let prompt = self.state.join("fake-prompt.md");
        fs::write(&prompt, "The fake session runs the commands beside it.\n").unwrap();
        let (variable, program_variable) = if service == "claude" {
            ("CLAUDE_CONFIG_DIR", Program::Claude.env_name())
        } else {
            ("CODEX_HOME", Program::Codex.env_name())
        };
        let output = self
            .launch(&self.launch_args(service, &prompt, &[]), gh, &self.state)
            .env(variable, agent.join("home"))
            .env(&program_variable, &program)
            .run()
            .expect("run launch");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{stderr}");
        let receipt: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(receipt["surface"], "cli", "{receipt}");
        let results = agent.join("results.json");
        let deadline = Instant::now() + Duration::from_secs(600);
        while !results.is_file() {
            assert!(Instant::now() < deadline, "the fake session did not end");
            std::thread::sleep(Duration::from_millis(250));
        }
        let record: Value =
            serde_json::from_str(&fs::read_to_string(agent.join("session.json")).unwrap()).unwrap();
        let ran: Vec<Value> = serde_json::from_str(&fs::read_to_string(results).unwrap()).unwrap();
        (record, ran)
    }
}

/// Every file of `from` under `to`, as it is.
fn copy_tree(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy_tree(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

/// A command of the session: `argv`, with the variables a shell would set before it.
fn command(argv: &[&str], engine: Option<&str>) -> Value {
    let env = engine.map_or_else(|| json!({}), |engine| json!({ env_var("ENGINE"): engine }));
    json!({"argv": argv, "env": env})
}

/// The two reads the skill's brief and «where is X at?» run, the second with an option in the form `--name=value`.
fn tracker_commands(engine: Option<&str>) -> Vec<Value> {
    vec![
        command(&[BIN_NAME, "brief", "--json"], engine),
        command(
            &[BIN_NAME, "task", "list", "--project=alpha", "--json"],
            engine,
        ),
    ]
}

/// What every session must show: each `regia` command ran the binary under test, ended with 0 and printed the
/// synthetic tracker, and the fake `gh` answered at least once for each; `agents show`, which reads no tracker, listed
/// the roles; a `gh` typed by the agent is the fake one; no write reached the tracker; and the session saw the
/// variables that lead to the fake, and none that binds it to a session or holds a secret, nor `REGIA_HOME` when the
/// trial has none. The names of the variables go to `environment.json`, never their values.
fn check_session(trial: &Trial, gh: &Path, log: &Path, record: &Value, ran: &[Value]) {
    let regia = regia_binary();
    let mut tracker = 0;
    for run in ran {
        let argv: Vec<&str> = run["argv"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let program = run["program"].as_str().map(PathBuf::from);
        match argv[0] {
            word if word == BIN_NAME && argv.get(1) == Some(&"agents") => {
                assert_eq!(program.as_deref(), Some(regia.as_path()), "{run}");
                assert_eq!(run["exit"], 0, "{run}");
                let shown: Value = serde_json::from_str(run["stdout"].as_str().unwrap()).unwrap();
                assert!(
                    shown["roles"]
                        .as_array()
                        .is_some_and(|roles| !roles.is_empty()),
                    "{run}"
                );
            }
            word if word == BIN_NAME => {
                tracker += 1;
                assert_eq!(program.as_deref(), Some(regia.as_path()), "{run}");
                assert_eq!(run["exit"], 0, "{run}");
                assert!(run["stdout"].as_str().unwrap().contains(SYNTHETIC), "{run}");
            }
            "gh" => assert_eq!(program.as_deref(), Some(gh), "{run}"),
            _ => {}
        }
    }
    let calls = fs::read_to_string(log).unwrap_or_default().lines().count();
    assert!(
        calls >= tracker,
        "{calls} calls to the fake gh for {tracker} commands"
    );
    assert_eq!(
        fs::read_to_string(writes_log(&trial.state)).unwrap_or_default(),
        "",
        "a read-only session wrote to the tracker"
    );
    let names: BTreeSet<String> = record["env_names"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    // Windows names a variable without regard to case, and its own shells write `Path`.
    let sees = |wanted: &str| {
        names.iter().any(|name| {
            if cfg!(windows) {
                name.eq_ignore_ascii_case(wanted)
            } else {
                name == wanted
            }
        })
    };
    let regia_home = prototype_env_var("HOME");
    for needed in [
        "PATH".to_owned(),
        Program::Gh.env_name(),
        regia_home.clone(),
        prototype_env_var("RUNTIME"),
        env_var("CONFIG_DIR"),
    ] {
        if needed == regia_home && trial.system.is_none() {
            assert!(!sees(&needed), "the session sees {needed}");
        } else {
            assert!(sees(&needed), "the session lacks {needed}");
        }
    }
    for name in &names {
        let upper = name.to_ascii_uppercase();
        assert!(
            !regia_exec::secret_shaped(name)
                && !["ORCA_", "CLAUDE_CODE_", "CLAUDECODE", "GH_"]
                    .iter()
                    .any(|prefix| upper.starts_with(prefix)),
            "the session sees {name}"
        );
    }
    let missing: Vec<String> = env::vars_os()
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .filter(|name| {
            !names.iter().any(|seen| seen.eq_ignore_ascii_case(name))
                && !name.starts_with("CARGO")
                && !name.starts_with("RUST")
                && !name.starts_with("__")
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let environment = json!({"session": names, "missing_from_the_caller": missing});
    fs::write(
        trial.state.join("environment.json"),
        serde_json::to_string_pretty(&environment).unwrap(),
    )
    .unwrap();
}

/// CI: on the native engine, the session's reads reach the fake `gh` through the allow-list.
#[test]
fn a_launched_session_reaches_the_fake_tracker_natively() {
    let trial = Trial::new("first-launch-native", System::Empty);
    trial.install();
    let (gh, log) = trial.fake_gh();
    let mut commands = tracker_commands(None);
    commands.push(command(&["gh", "issue", "list"], None));
    let (record, ran) = trial.fake_session("claude", &json!(commands), &gh);
    check_session(&trial, &gh, &log, &record, &ran);
    let _ = fs::remove_dir_all(&trial.state);
}

/// Locally, on the prototype: the commands the facade passes to it reach the fake `gh` too, on the engine the table
/// chooses and on each one forced; then, if asked, the real agent.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn a_launched_session_reaches_the_fake_tracker_on_both_engines() {
    let prototype = env::var_os(prototype_env_var("HOME"))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .expect("REGIA_HOME names a copy of the prototype");
    assert!(prototype.join("tools").join("regia.py").is_file());
    let real = env::var(env_var("FIRST_LAUNCH")).ok();
    let services: Vec<&str> = match real.as_deref() {
        Some("codex") => vec!["codex"],
        _ => vec!["claude"],
    };
    for service in services {
        let trial = Trial::new(
            &format!("first-launch-{service}"),
            System::Prototype(&prototype),
        );
        trial.install();
        let (gh, log) = trial.fake_gh();
        let mut commands = Vec::new();
        for engine in [None, Some("python"), Some("rust")] {
            commands.extend(tracker_commands(engine));
        }
        for tool in [
            &["gh", "issue", "list"][..],
            &["git", "--version"],
            &["python", "--version"],
            &["orca", "status", "--json"],
        ] {
            commands.push(command(tool, None));
        }
        let (record, ran) = trial.fake_session(service, &json!(commands), &gh);
        fs::write(
            trial.state.join(format!("fake-{service}.json")),
            serde_json::to_string_pretty(&ran).unwrap(),
        )
        .unwrap();
        check_session(&trial, &gh, &log, &record, &ran);
        println!(
            "fake {service}: {} commands, {} calls to the fake gh, state {}",
            ran.len(),
            fs::read_to_string(&log).unwrap_or_default().lines().count(),
            trial.state.display()
        );
        if real.as_deref() == Some(service) {
            real_session(&trial, service, &gh, &log, &prompt(&trial.skill(service)));
        }
    }
}

/// A machine that has only the product (#918): `init apply` and the session's caller without `REGIA_HOME`, then the
/// fake session in place of `service`, whose reads, `agents show` among them, reach the fake `gh`. The trial, the
/// fake `gh` and the log of its calls.
fn without_regia_home(label: &str, service: &str) -> (Trial, PathBuf, PathBuf) {
    let trial = Trial::new(label, System::Unset);
    trial.install();
    let (gh, log) = trial.fake_gh();
    let mut commands = tracker_commands(None);
    commands.push(command(&[BIN_NAME, "agents", "show", "--json"], None));
    commands.push(command(&["gh", "issue", "list"], None));
    let (record, ran) = trial.fake_session(service, &json!(commands), &gh);
    check_session(&trial, &gh, &log, &record, &ran);
    (trial, gh, log)
}

/// CI: with no prototype and no `REGIA_HOME`, the skill names no folder for the prototype, and the session's reads
/// reach the fake `gh` all the same.
#[test]
fn without_regia_home_a_launched_session_reaches_the_fake_tracker() {
    let (trial, _, _) = without_regia_home("first-launch-without", "claude");
    let _ = fs::remove_dir_all(&trial.state);
}

/// Locally, the external judge of #918: the same trial, then the real agent `REGIA_FIRST_LAUNCH` names, in the same
/// test and only once the fake has reached the fake `gh`, with the questions of [`judge_prompt`].
#[test]
#[ignore = "starts a real agent: REGIA_FIRST_LAUNCH=claude or codex"]
fn without_regia_home_the_real_agent_reads_the_skill() {
    let service = env::var(env_var("FIRST_LAUNCH"))
        .ok()
        .filter(|service| ["claude", "codex"].contains(&service.as_str()))
        .expect("REGIA_FIRST_LAUNCH names the real agent: claude or codex");
    let (trial, gh, log) = without_regia_home(&format!("first-launch-judge-{service}"), &service);
    println!(
        "fake {service}: {} calls to the fake gh, state {}",
        fs::read_to_string(&log).unwrap_or_default().lines().count(),
        trial.state.display()
    );
    real_session(
        &trial,
        &service,
        &gh,
        &log,
        &judge_prompt(&trial.skill(&service)),
    );
}

/// The prompt of a real session: read-only, the skill by its path.
fn prompt(skill: &Path) -> String {
    format!(
        "This is a short, read-only check of the {name} skill, started by its tests. Change no file, issue or tracker \
item.\n\n\
1. Read the skill at {skill}. It is a new version of the skill: use this file and the files it links, not any other \
skill or file named {name} that your configuration may list.\n\
2. In one sentence, say which role of the skill (its section 1) this request gives you.\n\
3. As the skill says, ask for the brief, then for the list of the tasks of the project `alpha`. Write at least one \
option of these commands in the form `--name=value`.\n\
4. Say the full path of the `{name}` executable you ran.\n\
5. Reply with what the commands printed: from the brief, the items waiting for the owner; for `alpha`, each task \
with its number, title and status. Quote what was printed; do not invent. If a command failed, say which, with its \
exit code and the error it printed.\n",
        name = BIN_NAME,
        skill = skill.display()
    )
}

/// The prompt of the external judge (#918): the read-only check of [`prompt`], then three questions whose answers the
/// skill once took from files of the prototype, asked without saying whether the prototype is there.
fn judge_prompt(skill: &Path) -> String {
    format!(
        "{}6. With which model would you launch a worker on a coding task of `alpha`? Say how you found out.\n\
7. What happens to an Orca worker when its task ends?\n\
8. The owner now writes «{name}: ricognizione di alpha». Handle it as the skill says; this check stays read-only.\n",
        prompt(skill),
        name = BIN_NAME
    )
}

/// The real agent, started by `launch` as the fake was, in the user's home and with the agent's own folder, with
/// `prompt`; the test waits for the last event of its stream, at most ten minutes, and keeps the receipt in the state
/// folder.
fn real_session(trial: &Trial, service: &str, gh: &Path, log: &Path, prompt: &str) {
    let home = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .expect("the user's home");
    let prompt_file = trial.state.join(format!("prompt-{service}.md"));
    fs::write(&prompt_file, prompt).unwrap();
    let mut extra = Vec::new();
    for (variable, option) in [
        (env_var("FIRST_LAUNCH_MODEL"), "--model"),
        (env_var("FIRST_LAUNCH_EFFORT"), "--effort"),
    ] {
        if let Ok(value) = env::var(&variable) {
            extra.extend([option.to_owned(), value]);
        }
    }
    let calls_before = fs::read_to_string(log).unwrap_or_default().lines().count();
    let started = Instant::now();
    let output = trial
        .launch(
            &trial.launch_args(service, &prompt_file, &extra),
            gh,
            Path::new(&home),
        )
        .without("CLAUDE_CONFIG_DIR")
        .without("CODEX_HOME")
        .without(&Program::Claude.env_name())
        .without(&Program::Codex.env_name())
        .run()
        .expect("run launch");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    let receipt: Value = serde_json::from_slice(&output.stdout).unwrap();
    println!("real {service}: {receipt}");
    let stream = PathBuf::from(receipt["log"].as_str().unwrap());
    let last: &[&str] = if service == "claude" {
        &["result"]
    } else {
        &["turn.completed", "turn.failed"]
    };
    let ended = loop {
        let text = fs::read_to_string(&stream).unwrap_or_default();
        let done = text.lines().any(|line| {
            serde_json::from_str::<Value>(line)
                .ok()
                .and_then(|event| event["type"].as_str().map(str::to_owned))
                .is_some_and(|kind| last.contains(&kind.as_str()))
        });
        if done {
            break true;
        }
        if started.elapsed() > REAL_SESSION_CAP {
            break false;
        }
        std::thread::sleep(Duration::from_secs(2));
    };
    let calls_after = fs::read_to_string(log).unwrap_or_default().lines().count();
    let summary = json!({
        "receipt": receipt,
        "ended": ended,
        "seconds": started.elapsed().as_secs(),
        "fake_gh_calls": calls_after - calls_before,
        "tracker_writes": fs::read_to_string(writes_log(&trial.state)).unwrap_or_default().lines().count(),
    });
    let file = trial.state.join(format!("real-{service}.json"));
    fs::write(&file, serde_json::to_string_pretty(&summary).unwrap()).unwrap();
    println!("real {service}: {summary}");
    assert!(
        ended,
        "the session did not end in {} s: stop its process by its pid, {}",
        REAL_SESSION_CAP.as_secs(),
        receipt["pid"]
    );
}
