//! #482: the levers changed from the app's settings leave what the CLI leaves.
//!
//! - **A project's levers.** The same synthetic tracker (the `project-set-levers` case of `fixtures/project/`, where
//!   alpha's Objective has wip 3 and priority 2) answers two fake `gh`s. On one the CLI runs `project set --project
//!   alpha --wip 4 --priority 1`; on the other the app's path runs in process, `regia-runtime`'s `set_levers`, the
//!   function the app's command calls. The calls compare equal, reads included and in order, and so do the writes,
//!   the Objective's body and the comment on stdin included. A lever already at its value writes nothing on either side.
//! - **The budget's levers.** `policy set` with an expiry and a note, a second value without an expiry, the expiry
//!   dropped (`policy reset` then `policy set` of every value), and `policy reset`, on the CLI and on the app's
//!   `PolicySources`, each in a state folder of its own on the same clock: the override's bytes compare equal.
//! - **The principal.** Acceptance 1: the app's change of the principal changes what the CLI's `agents show` answers,
//!   and keeps the rest of the user's file.
//!
//! Neither side has a session. The app's path reads its folders, its clock and its `gh` from the environment, as the
//! app does: this one test sets them for each case, in turn, so no other test of this binary sees them.

use std::fs;
use std::path::{Path, PathBuf};

use regia_agents::ServiceId;
use regia_conformance::{
    FIXTURE_NOW, FIXTURE_TODAY, SESSION_VARIABLES, app_config_dir, fake_gh_for_run,
    fixture_for_rust, own_folders, prepare_state_dir, read_json, regia_binary, workspace_root,
    writes_of_run,
};
use regia_core::policy;
use regia_exec::{Program, harness};
use regia_i18n::{Catalog, Language};
use regia_identity::{config_dir_var, env_var, prototype_env_var};
use regia_runtime::levers::{LeversError, PolicySources, project_levers, set_levers};
use serde_json::{Value, json};

/// The case's tracker, in the state folder: alpha's Objective is #1, with wip 3 and priority 2, and `gh issue comment`
/// prints comment 9401.
fn responses(state: &Path) -> PathBuf {
    let source = workspace_root().join("fixtures/project/cases/project-set-levers/responses.json");
    let responses: Value = read_json(&source);
    let path = state.join("levers-responses.json");
    fs::write(&path, responses.to_string()).expect("the responses");
    path
}

fn lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The calls with the leading reads of the open issues in one order: the product reads their pages at once (#572), so
/// the log has them in the order the threads ended. Only that leading run is sorted.
fn ordered(mut calls: Vec<String>) -> Vec<String> {
    let lists = calls
        .iter()
        .take_while(|call| call.starts_with("issues"))
        .count();
    calls[..lists].sort();
    calls
}

/// The CLI on one fake `gh`, in English: the calls it made.
fn cli(state: &Path, args: &[&str]) -> Vec<String> {
    let responses = responses(state);
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let launch = harness::launch(&regia_binary(), &args, state);
    let (launch, _) = fixture_for_rust(launch, &responses, state);
    let output = launch
        .env(&env_var("LANG"), "en")
        .run()
        .expect("regia runs");
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    ordered(lines(&state.join("fake-gh").join("calls.log")))
}

/// The CLI without a tracker, its folders in `state`, on the fixtures' clock: stdout, after a success.
fn regia(state: &Path, args: &[&str]) -> String {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let output = own_folders(harness::launch(&regia_binary(), &args, state), state)
        .env(&env_var("NOW"), FIXTURE_NOW)
        .env(&env_var("LANG"), "en")
        .without(&prototype_env_var("HOME"))
        .run()
        .expect("regia runs");
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The app's environment, as the app reads it: its `gh` is the fake of `state`, its folders are `state`'s, its clock
/// is the fixtures', and there is no dossier and no session. Returns the fake's log.
fn as_the_app(state: &Path) -> PathBuf {
    let (gh, log) = fake_gh_for_run(state, &responses(state));
    // SAFETY: the only test of this binary that reads or writes the environment sets it here, between its cases.
    unsafe {
        std::env::set_var(Program::Gh.env_name(), &gh);
        std::env::set_var("HOME", state);
        std::env::set_var("USERPROFILE", state);
        std::env::set_var(prototype_env_var("RUNTIME"), state);
        std::env::set_var(config_dir_var(), app_config_dir(state));
        std::env::set_var(env_var("NOW"), FIXTURE_NOW);
        std::env::set_var(env_var("TODAY"), FIXTURE_TODAY);
        std::env::remove_var(prototype_env_var("HOME"));
        for name in SESSION_VARIABLES {
            std::env::remove_var(name);
        }
    }
    log
}

fn english() -> Catalog {
    Catalog::new(Language::En)
}

fn override_of(state: &Path) -> Option<Vec<u8>> {
    fs::read(state.join(policy::local_file_name())).ok()
}

fn service(stdout: &str) -> String {
    let assignment: Value =
        serde_json::from_str(stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    assignment["service"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn the_levers_from_the_app_leave_what_the_cli_leaves() {
    // A project's levers: the same calls and the same writes.
    let cli_state = prepare_state_dir("levers-cross-cli");
    let cli_calls = cli(
        &cli_state,
        &[
            "project",
            "set",
            "--project",
            "alpha",
            "--wip",
            "4",
            "--priority",
            "1",
        ],
    );
    let app_state = prepare_state_dir("levers-cross-app");
    let log = as_the_app(&app_state);
    let set = set_levers("alpha", Some(4), Some(1), &english()).expect("the levers are set");
    let app_calls = ordered(lines(&log));
    assert!(!cli_calls.is_empty(), "the CLI called the fake");
    assert_eq!(app_calls, cli_calls, "the calls");
    let (cli_writes, app_writes) = (writes_of_run(&cli_state), writes_of_run(&app_state));
    assert_eq!(app_writes, cli_writes, "the writes");
    assert!(set.written && set.warning.is_none(), "{set:?}");
    assert_eq!(set.comment, Some(9401));
    assert_eq!(
        (set.levers.objective, set.levers.wip, set.levers.priority),
        (1, Some(4), Some(1))
    );
    assert_eq!(set.changed.len(), 2, "{:?}", set.changed);
    let comments: Vec<&Value> = app_writes
        .iter()
        .filter(|write| write["argv"].get(1) == Some(&json!("comment")))
        .collect();
    assert_eq!(comments.len(), 1, "one comment: {app_writes:#?}");
    println!(
        "project set: {} calls, {} writes, the same",
        app_calls.len(),
        app_writes.len()
    );

    // The read the settings screen shows: alpha's levers, as its Objective has them.
    let read = project_levers().expect("the levers read");
    let alpha = read
        .iter()
        .find(|levers| levers.project == "alpha")
        .expect("alpha");
    assert_eq!(
        (alpha.objective, alpha.wip, alpha.priority),
        (1, Some(3), Some(2))
    );

    // A lever already at its value: neither side writes, and the calls are the same.
    let cli_state = prepare_state_dir("levers-cross-same-cli");
    let cli_calls = cli(
        &cli_state,
        &["project", "set", "--project", "alpha", "--wip", "3"],
    );
    let app_state = prepare_state_dir("levers-cross-same-app");
    let log = as_the_app(&app_state);
    let same = set_levers("alpha", Some(3), None, &english()).expect("nothing to change");
    assert_eq!(ordered(lines(&log)), cli_calls, "the calls");
    assert!(writes_of_run(&app_state).is_empty() && writes_of_run(&cli_state).is_empty());
    assert!(!same.written && same.comment.is_none());

    // A value the CLI refuses is refused before any call.
    let before = lines(&log).len();
    assert!(matches!(
        set_levers("alpha", Some(11), None, &english()),
        Err(LeversError::Lever(_))
    ));
    assert!(matches!(
        set_levers("alpha", None, None, &english()),
        Err(LeversError::Nothing)
    ));
    assert_eq!(lines(&log).len(), before, "nothing was called");

    // The budget's levers: the same override, byte for byte, at each change.
    let cli_state = prepare_state_dir("levers-cross-policy-cli");
    let app_state = prepare_state_dir("levers-cross-policy-app");
    as_the_app(&app_state);
    let sources = PolicySources::of_this_machine().expect("the app's sources");
    assert_eq!(
        sources.folder, app_state,
        "the state folder of the environment"
    );
    regia(
        &cli_state,
        &[
            "policy",
            "set",
            "automatic_max_pct=80",
            "proposal_caps=off",
            "--until",
            "3d",
            "--note",
            "a quiet week",
        ],
    );
    let policy = sources
        .set(
            &[
                "automatic_max_pct=80".to_owned(),
                "proposal_caps=off".to_owned(),
            ],
            Some("3d"),
            Some("a quiet week"),
        )
        .expect("the override is written");
    assert!(policy.with_local && policy.automatic_max_pct == 80.0 && !policy.proposal_caps);
    let first = override_of(&app_state).expect("the app's override");
    assert_eq!(
        Some(first.clone()),
        override_of(&cli_state),
        "with an expiry"
    );

    regia(&cli_state, &["policy", "set", "new_per_week=3"]);
    sources
        .set(&["new_per_week=3".to_owned()], None, None)
        .expect("a second value");
    assert_eq!(
        override_of(&app_state),
        override_of(&cli_state),
        "the expiry in use kept"
    );

    regia(&cli_state, &["policy", "reset"]);
    regia(
        &cli_state,
        &[
            "policy",
            "set",
            "automatic_max_pct=80",
            "proposal_caps=off",
            "new_per_week=3",
            "--note",
            "open-ended",
        ],
    );
    let open = sources
        .set_without_expiry(&[], Some("open-ended"))
        .expect("the expiry dropped");
    assert!(open.with_local && open.new_per_week == 3);
    assert_eq!(
        override_of(&app_state),
        override_of(&cli_state),
        "no expiry, the values kept"
    );
    assert_ne!(override_of(&app_state), Some(first));

    regia(&cli_state, &["policy", "reset"]);
    let (removed, reset) = sources.reset().expect("the override removed");
    assert!(removed && !reset.with_local);
    assert_eq!(
        (override_of(&app_state), override_of(&cli_state)),
        (None, None)
    );

    // The principal: `agents show` answers the new one, and the user's file keeps the rest.
    let state = prepare_state_dir("levers-cross-principal");
    let config = app_config_dir(&state);
    fs::create_dir_all(&config).expect("the configuration folder");
    let mine = "# my agents\nprobes = \"refused\"\n";
    fs::write(config.join("agents.toml"), mine).expect("the user's settings");
    let show = |role: &str| {
        service(&regia(
            &state,
            &["agents", "show", "--role", role, "--json"],
        ))
    };
    assert_eq!(
        (show("replanning"), show("adversarial_review")),
        ("claude".to_owned(), "codex".to_owned())
    );
    let (settings, changed) =
        regia_runtime::agents::set_principal_in(&config, ServiceId::Codex).expect("the principal");
    assert!(changed && settings.principal == Some(ServiceId::Codex));
    assert_eq!(
        (show("replanning"), show("adversarial_review")),
        ("codex".to_owned(), "claude".to_owned())
    );
    assert_eq!(
        fs::read_to_string(config.join("agents.toml")).expect("the file"),
        format!("principal = \"codex\"\n{mine}")
    );
}
