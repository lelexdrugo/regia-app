//! The programs the app starts are the ones the owner confirmed (threat model T06, V13 and V26), with the check of
//! `regia-exec` on, as the app turns it on at its start (`regia_runtime::programs::arm`).
//!
//! - **V13**, one test a case: a program in the current folder, one in the dossier, and one in a folder put on `PATH`
//!   after the start never start in place of the confirmed one; the confirmed file replaced between two starts, or
//!   while the app runs, is asked again and refused until the yes.
//! - **V26**: the fake confirmation says no, nothing starts, and the confirmations' file stays byte for byte.
//! - **Every crate** that starts a program in the app passes the check, and so does the controller's round, which
//!   ends, records the refusal and has no way to ask anything. The CLI, which never turns the check on, starts what it
//!   started before, whatever the confirmations' file says.
//!
//! The check and the environment belong to the whole process: every test takes the lock, and sets both itself.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use regia_agents::{Env, LaunchSurface, ServiceId, SurfaceKind};
use regia_conformance::{
    SESSION_VARIABLES, app_config_dir, bin_dir, fake_gh_for_run, fixture_for_rust, place_fake,
    prepare_state_dir, read_json, regia_binary, workspace_root,
};
use regia_exec::confirmed::{self, Change, Confirmed};
use regia_exec::terminal::System;
use regia_exec::{Args, ExecError, Pin, Program, harness};
use regia_i18n::{Catalog, Language};
use regia_identity::{config_dir_var, env_var, prototype_env_var};
use regia_runtime::console::{
    Exit, Folders, ManualClock, Notice, Precheck, PrecheckRun, ResidentSpec, Sleep, WallTime,
    Wiring,
};
use regia_runtime::programs::{self, Asked, Standing};
use serde_json::{Value, json};

const PROBE: &str = env!("CARGO_BIN_EXE_probe");

/// The stand-in for an agent that opens a session, as `claude -p` does.
const FAKE_SESSION: &str = env!("CARGO_BIN_EXE_fake-session");

static LOCK: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn scratch(label: &str) -> PathBuf {
    let dir = bin_dir().join("confirmed-programs").join(label);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// The probe, placed as `name` into `folder` ([`place_fake`]): it prints the path it was started by, so a hard link
/// that shares the probe's file still tells which path ran.
fn probe_in(folder: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(folder).unwrap();
    let path = folder.join(exe(name));
    place_fake(Path::new(PROBE), &path);
    path
}

/// Another file, of another size, in place of the one at `path`, as an update leaves it: the probe with bytes after
/// its end, which it still runs as.
fn replace(path: &Path) {
    let mut bytes = fs::read(PROBE).unwrap();
    bytes.extend_from_slice(&[0; 4096]);
    fs::remove_file(path).unwrap();
    fs::write(path, bytes).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert_ne!(
        fs::metadata(PROBE).unwrap().len(),
        fs::metadata(path).unwrap().len()
    );
}

fn same_file(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).unwrap() == fs::canonicalize(b).unwrap()
}

/// The file that ran, as the probe says; or why nothing ran.
fn ran(pin: &Pin, cwd: &Path) -> Result<PathBuf, ExecError> {
    let output = pin.launch(Args::new(), cwd).run()?;
    let report: Value = serde_json::from_slice(&output.stdout).expect("the probe's report");
    Ok(PathBuf::from(report["exe"].as_str().expect("its path")))
}

fn unconfirmed(outcome: Result<PathBuf, ExecError>) -> Change {
    match outcome {
        Err(ExecError::Unconfirmed { change, .. }) => change,
        other => panic!("not refused as unconfirmed: {other:?}"),
    }
}

fn last_refusal(program: Program) -> confirmed::Refusal {
    confirmed::refusals()
        .into_iter()
        .find(|refusal| refusal.program == program)
        .unwrap_or_else(|| panic!("no refusal of {program}"))
}

/// Sets and removes variables of this process.
fn environment(set: &[(&str, &OsStr)], removed: &[&str]) {
    // SAFETY: every test of this binary holds the lock while it reads or writes the environment.
    unsafe {
        for (name, value) in set {
            std::env::set_var(name, value);
        }
        for name in removed {
            std::env::remove_var(name);
        }
    }
}

/// No variable that names a program or a dossier: the search alone.
fn no_program_variables() {
    let names: Vec<String> = Program::ALL
        .into_iter()
        .map(Program::env_name)
        .chain([prototype_env_var("HOME")])
        .collect();
    environment(&[], &names.iter().map(String::as_str).collect::<Vec<_>>());
}

fn english() -> Catalog {
    Catalog::new(Language::En)
}

/// V13: the app's current folder holds a `gh`, and `PATH` names it with `.` and with a relative entry. Resolved as
/// every crate resolves it, `gh` is the confirmed one; a pin straight at the planted file is refused, and the refusal
/// is kept.
#[test]
fn v13_a_program_in_the_current_folder_never_starts() {
    let _serial = serial();
    let dir = scratch("cwd");
    let real = probe_in(&dir.join("real"), "gh");
    let here = dir.join("here");
    let planted = probe_in(&here, "gh");
    no_program_variables();
    let path = std::env::join_paths([PathBuf::from("."), PathBuf::from("here"), dir.join("real")])
        .unwrap();
    environment(&[("PATH", path.as_os_str())], &[]);
    confirmed::require([Confirmed::of(&Pin::at(Program::Gh, &real).unwrap())]);
    let before = std::env::current_dir().unwrap();
    std::env::set_current_dir(&here).unwrap();

    let resolved = Pin::resolve(Program::Gh);
    let named = Pin::named(
        Program::Gh,
        Path::new("gh"),
        &regia_exec::Search::of_this_process(),
    );
    std::env::set_current_dir(&before).unwrap();
    for pin in [resolved.unwrap(), named.unwrap()] {
        assert!(same_file(&ran(&pin, &here).unwrap(), &real), "{pin:?}");
    }
    let change = unconfirmed(ran(&Pin::at(Program::Gh, &planted).unwrap(), &here));
    assert_eq!(change, Change::Moved { from: real.clone() });
    assert_eq!(last_refusal(Program::Gh).path, planted);
}

/// V13: the dossier holds a `gh` in a folder of `PATH`. The search never looks inside the dossier, so the confirmed
/// one starts; a variable that names the dossier's file is taken as a path the owner gave, and that path is asked
/// about and refused until then.
#[test]
fn v13_a_program_in_the_dossier_never_starts() {
    let _serial = serial();
    let dir = scratch("dossier");
    let dossier = dir.join("dossier");
    let planted = probe_in(&dossier.join("tools"), "gh");
    let real = probe_in(&dir.join("real"), "gh");
    no_program_variables();
    let path = std::env::join_paths([dossier.join("tools"), dir.join("real")]).unwrap();
    environment(
        &[
            ("PATH", path.as_os_str()),
            (&prototype_env_var("HOME"), dossier.as_os_str()),
        ],
        &[],
    );
    let kept = Confirmed::of(&Pin::at(Program::Gh, &real).unwrap());
    confirmed::require([kept.clone()]);
    assert!(same_file(
        &ran(&Pin::resolve(Program::Gh).unwrap(), &dir).unwrap(),
        &real
    ));

    environment(&[(&Program::Gh.env_name(), planted.as_os_str())], &[]);
    let pin = Pin::resolve(Program::Gh).unwrap();
    assert_eq!(pin.path(), planted);
    assert_eq!(
        unconfirmed(ran(&pin, &dir)),
        Change::Moved { from: real.clone() }
    );
    let seen = programs::survey(&[kept]);
    assert_eq!(
        seen[0].standing,
        Standing::ToConfirm(Change::Moved { from: real })
    );
    no_program_variables();
}

/// V13: a folder put on `PATH` after the start, ahead of the confirmed `gh`'s, gets a `gh`. The next resolution finds
/// it, and it is refused, with the confirmed path in the reason; nothing falls back to the old file in silence.
#[test]
fn v13_a_folder_put_on_the_path_after_the_start_starts_nothing_unconfirmed() {
    let _serial = serial();
    let dir = scratch("later");
    let real = probe_in(&dir.join("real"), "gh");
    no_program_variables();
    environment(&[("PATH", dir.join("real").as_os_str())], &[]);
    let kept = Confirmed::of(&Pin::resolve(Program::Gh).unwrap());
    confirmed::require([kept.clone()]);

    let planted = probe_in(&dir.join("later"), "gh");
    let path = std::env::join_paths([dir.join("later"), dir.join("real")]).unwrap();
    environment(&[("PATH", path.as_os_str())], &[]);
    let pin = Pin::resolve(Program::Gh).unwrap();
    assert_eq!(pin.path(), planted);
    let change = unconfirmed(ran(&pin, &dir));
    assert_eq!(change, Change::Moved { from: real.clone() });
    assert!(
        ExecError::Unconfirmed {
            program: Program::Gh,
            path: planted.clone(),
            change,
        }
        .to_string()
        .contains(&real.display().to_string()),
        "the reason names the confirmed path"
    );
    assert_eq!(
        programs::survey(&[kept])[0].standing,
        Standing::ToConfirm(Change::Moved { from: real })
    );
}

/// V13: between two starts the confirmed file is replaced. The next start asks about it, as the same path with a new
/// file, and until the yes it does not start; after the yes it does.
#[test]
fn v13_a_file_replaced_between_two_starts_is_asked_again() {
    let _serial = serial();
    let dir = scratch("between");
    let config = dir.join("config");
    let real = probe_in(&dir.join("real"), "gh");
    no_program_variables();
    environment(&[("PATH", dir.join("real").as_os_str())], &[]);
    programs::write(
        &config,
        &[Confirmed::of(&Pin::resolve(Program::Gh).unwrap())],
    )
    .unwrap();
    replace(&real);

    // The next start, as the app's: the check on with the file's confirmations, then the survey.
    let read = programs::arm(Some(&config));
    let seen = programs::survey(&read.confirmed);
    assert_eq!(seen[0].standing, Standing::ToConfirm(Change::Replaced));
    let pin = Pin::resolve(Program::Gh).unwrap();
    assert_eq!(unconfirmed(ran(&pin, &dir)), Change::Replaced);

    let catalog = english();
    let questions = Mutex::new(Vec::new());
    let ask = |answer: bool| {
        let questions = &questions;
        move |_: &str, text: &str| {
            questions.lock().unwrap().push(text.to_owned());
            answer
        }
    };
    let bytes = fs::read(config.join(programs::FILE)).unwrap();
    assert_eq!(
        programs::ask_and_keep(Some(&config), &read.confirmed, &seen, &catalog, &ask(false)),
        Ok(Asked::No)
    );
    assert_eq!(fs::read(config.join(programs::FILE)).unwrap(), bytes);
    let asked = questions.lock().unwrap()[0].clone();
    assert!(
        asked.contains("gh")
            && asked.contains(&catalog.message("settings-programs-change-replaced")),
        "{asked}"
    );
    let Ok(Asked::Yes(after)) =
        programs::ask_and_keep(Some(&config), &read.confirmed, &seen, &catalog, &ask(true))
    else {
        panic!("the yes was not kept")
    };
    confirmed::require(after);
    assert!(same_file(&ran(&pin, &dir).unwrap(), &real));
}

/// V13: while the app runs the confirmed file is replaced. The pin resolved before refuses it, a new pin is refused
/// as unconfirmed, and the survey the app runs before an owner's gesture asks about it; after the yes it starts.
#[test]
fn v13_a_file_replaced_while_the_app_runs_is_refused_then_asked() {
    let _serial = serial();
    let dir = scratch("during");
    let config = dir.join("config");
    let real = probe_in(&dir.join("real"), "gh");
    no_program_variables();
    environment(&[("PATH", dir.join("real").as_os_str())], &[]);
    let before = Pin::resolve(Program::Gh).unwrap();
    let kept = vec![Confirmed::of(&before)];
    confirmed::require(kept.clone());
    assert!(same_file(&ran(&before, &dir).unwrap(), &real));

    replace(&real);
    assert!(
        matches!(ran(&before, &dir), Err(ExecError::Changed { .. })),
        "the pin resolved before the change"
    );
    let now = Pin::resolve(Program::Gh).unwrap();
    assert_eq!(unconfirmed(ran(&now, &dir)), Change::Replaced);
    let seen = programs::survey(&kept);
    assert_eq!(seen[0].standing, Standing::ToConfirm(Change::Replaced));
    let Ok(Asked::Yes(after)) =
        programs::ask_and_keep(Some(&config), &kept, &seen, &english(), &|_, _| true)
    else {
        panic!("the yes was not kept")
    };
    confirmed::require(after);
    assert!(same_file(&ran(&now, &dir).unwrap(), &real));
}

/// V26: the fake confirmation says no. Nothing starts, neither the program asked about nor one never confirmed, and
/// the confirmations' file is the same, byte for byte.
#[test]
fn v26_a_no_starts_nothing_and_leaves_the_file_as_it_was() {
    let _serial = serial();
    let dir = scratch("no");
    let config = dir.join("config");
    let (gh, git) = (
        probe_in(&dir.join("bin"), "gh"),
        probe_in(&dir.join("bin"), "git"),
    );
    no_program_variables();
    environment(&[("PATH", dir.join("bin").as_os_str())], &[]);
    let git_pin = Pin::resolve(Program::Git).unwrap();
    programs::write(&config, &[Confirmed::of(&git_pin)]).unwrap();
    replace(&git);
    let bytes = fs::read(config.join(programs::FILE)).unwrap();

    let read = programs::arm(Some(&config));
    let seen = programs::survey(&read.confirmed);
    assert_eq!(seen[0].standing, Standing::ToConfirm(Change::New));
    assert_eq!(seen[1].standing, Standing::ToConfirm(Change::Replaced));
    let asked = std::cell::Cell::new(0);
    let no = |_: &str, _: &str| {
        asked.set(asked.get() + 1);
        false
    };
    assert_eq!(
        programs::ask_and_keep(Some(&config), &read.confirmed, &seen, &english(), &no),
        Ok(Asked::No)
    );
    assert_eq!(asked.get(), 1, "one question for both");
    assert_eq!(fs::read(config.join(programs::FILE)).unwrap(), bytes);
    for (program, path) in [(Program::Gh, &gh), (Program::Git, &git)] {
        let pin = Pin::at(program, path).unwrap();
        unconfirmed(ran(&pin, &dir));
    }
    assert_eq!(confirmed::held(), Some(read.confirmed));
}

/// A tracker that answers nothing: the levers' read of the app, on the fake `gh` of `state`.
fn as_the_app(state: &Path) -> PathBuf {
    let responses =
        workspace_root().join("fixtures/project/cases/project-set-levers/responses.json");
    let copy = state.join("responses.json");
    fs::write(&copy, read_json::<Value>(&responses).to_string()).unwrap();
    let (gh, log) = fake_gh_for_run(state, &copy);
    let config = app_config_dir(state);
    environment(
        &[
            (&Program::Gh.env_name(), gh.as_os_str()),
            ("HOME", state.as_os_str()),
            ("USERPROFILE", state.as_os_str()),
            (&prototype_env_var("RUNTIME"), state.as_os_str()),
            (&config_dir_var(), config.as_os_str()),
        ],
        &SESSION_VARIABLES,
    );
    log
}

/// Acceptance 3: with the check on and nothing confirmed, every crate that starts a program in the app is refused
/// before anything starts, and the refusal is kept even where the crate turns the failure into an absence (`git`'s
/// remote). Each crate is reached as the app reaches it.
#[test]
fn every_crate_that_starts_a_program_in_the_app_passes_the_check() {
    let _serial = serial();
    let state = prepare_state_dir("confirmed-crates");
    let bin = state.join("bin");
    no_program_variables();
    confirmed::require([]);

    // regia-git: a read of the remote, which says «none» on any failure.
    let git = probe_in(&bin, "git");
    let remote = regia_git::Git::at(Pin::at(Program::Git, &git).unwrap()).origin_url(&state);
    assert_eq!(remote, None);
    assert_eq!(last_refusal(Program::Git).path, git);

    // regia-agents: the Cli surface's wake-up of claude, and the terminal, which is not guarded, with that agent.
    let claude = probe_in(&bin, "claude");
    let agent = Pin::at(Program::Claude, &claude).unwrap();
    let woke = regia_agents::Cli::new(Env::of_this_process())
        .with_pin(ServiceId::Claude, agent.clone())
        .with_state(state.join("steps"))
        .wake();
    assert!(format!("{woke:?}").contains("not confirmed"), "{woke:?}");
    let terminal = probe_in(&bin, "terminal");
    let opened = regia_agents::open_with(
        System::this(),
        ServiceId::Claude,
        &state,
        Some(&state.join("steps")),
        &agent,
        &Pin::at(Program::Terminal, &terminal).unwrap(),
        &Env::of_this_process(),
    );
    assert!(
        opened
            .as_ref()
            .is_err_and(|error| error.contains("not confirmed")),
        "{opened:?}"
    );
    assert_eq!(last_refusal(Program::Claude).path, claude);

    // regia-github, through the levers' read of the app: the fake `gh` never answers.
    let calls = as_the_app(&state);
    let levers = regia_runtime::levers::project_levers();
    assert!(
        levers
            .as_ref()
            .is_err_and(|error| error.to_string().contains("not confirmed")),
        "{levers:?}"
    );
    assert!(!calls.exists(), "the fake gh ran");

    // regia-update: the token of a draft's check, from `gh`.
    let token = regia_update::Token::from_gh();
    assert!(
        token
            .as_ref()
            .is_err_and(|error| error.to_string().contains("not confirmed")),
        "the token was read"
    );
    assert!(!calls.exists(), "the fake gh ran");

    // regia-facade: the prototype's interpreter, named as the variable names it.
    let python = probe_in(&bin, "python");
    let prototype =
        regia_facade::PythonPrototype::in_dossier(&state, Some(python.display().to_string()));
    let outcome = prototype.launch(&["brief".to_owned()]).unwrap().run();
    assert!(
        matches!(outcome, Err(ExecError::Unconfirmed { .. })),
        "{outcome:?}"
    );
    no_program_variables();
}

// ---------- the controller's round, as the app's host wires it ----------

const T0: &str = "2026-10-21T10:00:00Z";

/// The precheck's answer of a round with work on project `a` (the prototype's words).
struct Work;

impl Precheck for Work {
    fn run(&self, _projects: &[String], _timeout_s: f64) -> PrecheckRun {
        let text = json!({
            "v": 1, "outcome": "new-activity", "exit": 0, "motivo": "pronti", "cursore": [], "t": T0,
            "payload": {"progetti": [
                {"id": "a", "esito": "new-activity", "motivo": "pronti", "eventi": 1, "pronti": 1}
            ]}
        })
        .to_string();
        PrecheckRun::from_output(Some(0), &text)
    }
}

struct OneFolder(PathBuf);

impl Folders for OneFolder {
    fn folders(&self) -> Result<BTreeMap<String, Option<String>>, String> {
        Ok([("a".to_owned(), Some(self.0.display().to_string()))].into())
    }
}

struct NoSleep;

impl Sleep for NoSleep {
    fn sleep(&self, _secs: f64) {}
}

#[derive(Default)]
struct Notices(Mutex<Vec<Notice>>);

impl regia_runtime::console::Console for Notices {
    fn notice(&self, notice: &Notice) {
        self.0.lock().unwrap().push(notice.clone());
    }
}

/// Acceptance 4: a round of the controller in the app, with an agent nobody confirmed. The round ends, the refusal is
/// kept with its reason, and the round, which holds no confirmation at all, opens no window: a refused start is all
/// it can do.
#[test]
fn the_controller_s_round_ends_records_the_refusal_and_asks_nothing() {
    let _serial = serial();
    let state = prepare_state_dir("confirmed-round");
    let bin = state.join("bin");
    let (claude, host) = (probe_in(&bin, "claude"), probe_in(&bin, "orca"));
    let work = state.join("work-a");
    fs::create_dir_all(&work).unwrap();
    no_program_variables();
    let config = app_config_dir(&state);
    environment(
        &[
            (&Program::Claude.env_name(), claude.as_os_str()),
            (&Program::Orca.env_name(), host.as_os_str()),
            ("HOME", state.as_os_str()),
            ("USERPROFILE", state.as_os_str()),
            (&prototype_env_var("RUNTIME"), state.as_os_str()),
            (&config_dir_var(), config.as_os_str()),
            (&env_var("NOW"), OsStr::new(T0)),
        ],
        &SESSION_VARIABLES,
    );
    confirmed::require([]);

    let mut spec = ResidentSpec::new(
        state.clone(),
        Wiring::Live,
        Arc::new(AtomicBool::new(false)),
        Arc::new(Notices::default()),
    );
    spec.rounds = 1;
    spec.home = None;
    spec.precheck = Some(Arc::new(Work));
    spec.folders = Some(Arc::new(OneFolder(work)));
    spec.clock = Some(ManualClock::fixed(WallTime::parse_iso(T0).unwrap()));
    spec.sleep = Some(Arc::new(NoSleep));
    let settings = regia_runtime::agent_settings().expect("the agents' settings");
    let mut resident = regia_runtime::console::resident(spec, settings).expect("the resident");
    let exit = resident.run();
    assert!(matches!(exit, Exit::Done), "{exit:?}");

    let refused = last_refusal(Program::Claude);
    assert_eq!((refused.path, refused.change), (claude, Change::New));
    let log = fs::read_to_string(state.join("controller.log")).unwrap_or_default();
    assert!(log.contains("not confirmed"), "the round's log: {log}");
    no_program_variables();
}

/// The CLI never turns the check on: with a confirmations' file that does not read, and with one that confirms
/// another `gh`, it starts its `gh` as before.
#[test]
fn the_cli_starts_what_it_started_before() {
    let _serial = serial();
    let responses =
        workspace_root().join("fixtures/project/cases/project-set-levers/responses.json");
    for (label, file) in [
        ("unreadable", "[gh\npath = ".to_owned()),
        (
            "another",
            format!(
                "[gh]\npath = {:?}\nsize = 1\nmodified_ns = 1\n",
                bin_dir().join(exe("gh"))
            ),
        ),
    ] {
        let state = prepare_state_dir(&format!("confirmed-cli-{label}"));
        let config = app_config_dir(&state);
        fs::create_dir_all(&config).unwrap();
        fs::write(config.join(programs::FILE), file).unwrap();
        let copy = state.join("responses.json");
        fs::write(&copy, read_json::<Value>(&responses).to_string()).unwrap();
        let args: Vec<String> = [
            "project",
            "set",
            "--project",
            "alpha",
            "--wip",
            "3",
            "--priority",
            "2",
        ]
        .map(str::to_owned)
        .to_vec();
        let (launch, calls) = fixture_for_rust(
            harness::launch(&regia_binary(), &args, &state),
            &copy,
            &state,
        );
        let output = launch
            .env(&env_var("LANG"), "en")
            .run()
            .expect("regia runs");
        assert!(
            output.status.success(),
            "{label}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let called = fs::read_to_string(&calls).unwrap_or_default();
        assert!(!called.is_empty(), "{label}: the CLI's gh did not run");
    }
}

// ---------- what the console shows of the refused starts ----------

/// A refusal its caller turns into an absence is among the rows the console shows (`regia_runtime::programs::refusals`):
/// the remote of git, which says «none» on any failure, and the `Auto` surface, which with the host of the chats not
/// confirmed and claude confirmed falls back on `claude -p` and goes on. Each row has the program, the path it would
/// have started, what changed, and when, in UTC.
#[test]
fn a_refusal_its_caller_turns_into_an_absence_is_in_the_console_s_rows() {
    let _serial = serial();
    let state = prepare_state_dir("confirmed-console");
    let bin = state.join("bin");
    no_program_variables();
    // claude is the fake that opens a session, as `claude -p` does: the probe ends without one, and the launch would
    // fail after its effect instead of going on.
    fs::create_dir_all(&bin).unwrap();
    let claude = bin.join(exe("claude"));
    place_fake(Path::new(FAKE_SESSION), &claude);
    let agent = Pin::at(Program::Claude, &claude).unwrap();
    confirmed::require([Confirmed::of(&agent)]);

    let git = probe_in(&bin, "git");
    let remote = regia_git::Git::at(Pin::at(Program::Git, &git).unwrap()).origin_url(&state);
    assert_eq!(remote, None, "the remote is none, as on any failure");

    let host = probe_in(&bin, "orca");
    let auto = regia_agents::Auto::new(
        regia_agents::Orca::new(Env::of_this_process())
            .with_pin(Pin::at(Program::Orca, &host).unwrap())
            .with_state(state.join("steps")),
        // The fake writes its transcript under the agent's folder, which it requires: one of this test.
        regia_agents::Cli::new(
            Env::of_this_process().with("CLAUDE_CONFIG_DIR", state.join("claude-home")),
        )
        .with_pin(ServiceId::Claude, agent.clone())
        .with_state(state.join("steps")),
    );
    let request =
        regia_agents::LaunchRequest::new(ServiceId::Claude, "console-refused", &state, "a step")
            .unwrap();
    let receipt = auto
        .launch(&request)
        .expect("the work goes on with claude -p");
    assert_eq!(
        (receipt.surface, receipt.session.is_some()),
        (SurfaceKind::Cli, true),
        "{receipt:?}"
    );
    // The fake ends once it has written its results: waited for, so that nothing of it outlives the test.
    let results = bin.join("results.json");
    let deadline = Instant::now() + Duration::from_secs(60);
    while !results.is_file() {
        assert!(Instant::now() < deadline, "the fake session did not end");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        receipt
            .warnings
            .iter()
            .any(|warning| warning.contains("not confirmed")),
        "{:?}",
        receipt.warnings
    );

    let rows = programs::refusals();
    let row = |program: Program| {
        rows.iter()
            .find(|row| row.program == program)
            .unwrap_or_else(|| panic!("no row of {program}: {rows:?}"))
            .clone()
    };
    let utc = |at: &str| at.len() == 20 && at.as_bytes()[10] == b'T' && at.ends_with('Z');
    let git_row = row(Program::Git);
    assert_eq!(
        (git_row.path.as_str(), git_row.change.clone()),
        (programs::shown(&git).as_str(), Change::New)
    );
    assert!(utc(&git_row.at), "{}", git_row.at);
    let host_row = row(Program::Orca);
    assert_eq!(
        (host_row.path.as_str(), host_row.change.clone()),
        (programs::shown(&host).as_str(), Change::New)
    );
    assert!(utc(&host_row.at), "{}", host_row.at);
    no_program_variables();
}
