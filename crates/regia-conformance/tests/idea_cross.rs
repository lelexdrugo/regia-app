//! #478, Acceptance 1 and the conformance line «`task new` from the app equal to the CLI»: an idea left in the app makes
//! the calls to `gh` of `task new --project <p> --title <first line> --body <words>`, the defaults of the CLI (Inbox,
//! draft) included, and so one issue in Inbox and nothing else.
//!
//! The same synthetic tracker (the `new-blocked` case of `fixtures/task/`, whose `gh issue create` prints #9) answers
//! two fake `gh`s. On one the CLI runs `task new`; on the other the app's path runs in process, `regia-runtime`'s
//! `leave_idea`, the function the app's command calls. The calls compare equal, reads included and in order, and so do
//! the writes, the body on stdin included. Neither side has a session, and the app records no line in the sessions' log:
//! that log is not a call to `gh`, so the comparison does not see it (the difference is declared in the module).
//!
//! The app's path reads its folders and its `gh` from the environment, as the app does: one test sets them for each
//! case, in turn, so no other test of this binary sees them.

use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{
    SESSION_VARIABLES, app_config_dir, fake_gh_for_run, fixture_for_rust, prepare_state_dir,
    read_json, regia_binary, workspace_root, writes_of_run,
};
use regia_exec::Program;
use regia_identity::{config_dir_var, env_var, prototype_env_var};
use regia_runtime::idea::title_of;
use regia_runtime::{IdeaError, leave_idea};
use serde_json::{Value, json};

/// The owner's words, as the app's field holds them: a first line, an empty one, and more.
const WORDS: &str = "A calendar for the meetings\n\nReaders want to put the meetings in their own calendar. \
Accents stay: è, à, ü.\n- a list item\n";

/// The `task new` case's tracker, where `gh issue create` prints #9; with a refusal of the status's write when asked.
fn responses(state: &Path, refuse_status: bool) -> PathBuf {
    let source = workspace_root().join("fixtures/task/cases/new-blocked/responses.json");
    let mut responses: Value = read_json(&source);
    if refuse_status {
        responses["mutation_errors"] = json!({
            "updateProjectV2ItemFieldValue": [
                {"when": {"o": "opt-a1"}, "message": "the status field refused the write"}
            ]
        });
    }
    let path = state.join("idea-responses.json");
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

/// The calls with the leading reads of the open issues in one order: the product reads their pages and the walk of
/// their cursors at once (#572), so the log has them in the order the threads ended. Only that leading run is sorted.
fn ordered(mut calls: Vec<String>) -> Vec<String> {
    let lists = calls
        .iter()
        .take_while(|call| call.starts_with("issues"))
        .count();
    calls[..lists].sort();
    calls
}

/// The CLI on one fake `gh`: the calls it made, by kind.
fn cli(label: &str, args: &[&str]) -> (PathBuf, Vec<String>) {
    let state = prepare_state_dir(label);
    let responses = responses(&state, false);
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let launch = regia_exec::harness::launch(&regia_binary(), &args, &state);
    let (launch, _) = fixture_for_rust(launch, &responses, &state);
    let output = launch
        .env(&env_var("LANG"), "en")
        .run()
        .expect("regia runs");
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let calls = ordered(lines(&state.join("fake-gh").join("calls.log")));
    (state, calls)
}

/// The app's environment, as the app reads it: its `gh` is the fake of `state`, its folders are `state`'s, and there is
/// no dossier and no session. Returns the fake's log.
fn as_the_app(state: &Path, responses: &Path) -> PathBuf {
    let (gh, log) = fake_gh_for_run(state, responses);
    // SAFETY: the only test of this binary that reads or writes the environment sets it here, between its cases.
    unsafe {
        std::env::set_var(Program::Gh.env_name(), &gh);
        std::env::set_var("HOME", state);
        std::env::set_var("USERPROFILE", state);
        std::env::set_var(prototype_env_var("RUNTIME"), state);
        std::env::set_var(config_dir_var(), app_config_dir(state));
        std::env::remove_var(prototype_env_var("HOME"));
        for name in SESSION_VARIABLES {
            std::env::remove_var(name);
        }
    }
    log
}

#[test]
fn an_idea_from_the_app_makes_the_cli_s_calls_and_one_issue_in_the_inbox() {
    let title = title_of(WORDS).expect("a title");
    assert_eq!(title, "A calendar for the meetings");
    let (cli_state, cli_calls) = cli(
        "idea-cross-cli",
        &[
            "task",
            "new",
            "--project",
            "alpha",
            "--title",
            &title,
            "--body",
            WORDS,
        ],
    );

    let app_state = prepare_state_dir("idea-cross-app");
    let log = as_the_app(&app_state, &responses(&app_state, false));
    let left = leave_idea("alpha", WORDS).expect("the idea is left");
    let app_calls = ordered(lines(&log));

    assert!(!cli_calls.is_empty(), "the CLI called the fake");
    assert_eq!(app_calls, cli_calls, "the calls");
    let (cli_writes, app_writes) = (writes_of_run(&cli_state), writes_of_run(&app_state));
    assert_eq!(app_writes, cli_writes, "the writes");

    // One issue, in the Inbox, under the project's Objective, with the owner's words as they are.
    assert_eq!((left.number, left.parent), (9, 1));
    assert_eq!(left.title, title);
    assert_eq!(
        left.url.as_deref(),
        Some("https://github.com/example/tracker/issues/9")
    );
    let created: Vec<&Value> = app_writes
        .iter()
        .filter(|write| write["argv"].get(1) == Some(&json!("create")))
        .collect();
    assert_eq!(created.len(), 1, "one issue: {app_writes:#?}");
    assert_eq!(created[0]["stdin"], json!(WORDS), "the words, as they are");
    let argv = created[0]["argv"].to_string();
    assert!(
        argv.contains("progetto:alpha") && argv.contains("maturità:abbozzo"),
        "{argv}"
    );
    let inbox = app_writes
        .iter()
        .find(|write| write["mutation"] == json!("updateProjectV2ItemFieldValue"))
        .expect("the status");
    assert_eq!(inbox["variables"]["o"], json!("opt-a1"), "Inbox");
    // The tracker of the case has no field «Progetto»: its mirror is a warning, and no write.
    assert!(left.field_warning.is_some());
    println!(
        "{} calls, {} writes, the same",
        app_calls.len(),
        app_writes.len()
    );

    // Words without a title are refused before any call.
    let before = lines(&log).len();
    assert!(matches!(
        leave_idea("alpha", " \n- \n"),
        Err(IdeaError::Empty)
    ));
    assert!(matches!(
        leave_idea(
            "alpha",
            &"x".repeat(regia_runtime::idea::MAX_IDEA_BYTES + 1)
        ),
        Err(IdeaError::TooLong)
    ));
    assert_eq!(lines(&log).len(), before, "nothing was called");

    // A project without an Objective is refused before the issue.
    let state = prepare_state_dir("idea-cross-unknown");
    let log = as_the_app(&state, &responses(&state, false));
    assert!(matches!(
        leave_idea("nowhere", WORDS),
        Err(IdeaError::UnknownProject(_))
    ));
    assert!(
        writes_of_run(&state).is_empty(),
        "no write: {:?}",
        lines(&log)
    );

    // A failure after the issue says its number: the issue is not created again.
    let state = prepare_state_dir("idea-cross-after");
    as_the_app(&state, &responses(&state, true));
    match leave_idea("alpha", WORDS) {
        Err(IdeaError::After { number, .. }) => assert_eq!(number, 9),
        other => panic!("{other:?}"),
    }
    let creates = writes_of_run(&state)
        .iter()
        .filter(|write| write["argv"].get(1) == Some(&json!("create")))
        .count();
    assert_eq!(creates, 1);

    // On a tracker set up in English both sides give the draft the name the tracker has, its id, after one read of the
    // repo's labels: the fake would refuse the v1 name, as `gh` does a label the repo has not.
    let english = |state: &Path| -> PathBuf {
        let path = responses(state, false);
        let mut answers: Value = read_json(&path);
        let mut labels: Vec<String> = regia_core::base_labels()
            .into_iter()
            .map(|label| label.id)
            .collect();
        labels.push(format!("{}alpha", regia_core::project_label_prefix()));
        answers["labels"] = json!(labels);
        fs::write(&path, answers.to_string()).expect("the responses");
        path
    };
    let cli_state = prepare_state_dir("idea-cross-english-cli");
    let args: Vec<String> = [
        "task",
        "new",
        "--project",
        "alpha",
        "--title",
        &title,
        "--body",
        WORDS,
    ]
    .iter()
    .map(|arg| (*arg).to_owned())
    .collect();
    let launch = regia_exec::harness::launch(&regia_binary(), &args, &cli_state);
    let (launch, _) = fixture_for_rust(launch, &english(&cli_state), &cli_state);
    let output = launch
        .env(&env_var("LANG"), "en")
        .run()
        .expect("regia runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cli_calls = ordered(lines(&cli_state.join("fake-gh").join("calls.log")));
    let app_state = prepare_state_dir("idea-cross-english-app");
    let log = as_the_app(&app_state, &english(&app_state));
    leave_idea("alpha", WORDS).expect("the idea is left on a tracker set up in English");
    assert_eq!(ordered(lines(&log)), cli_calls, "the calls, in English");
    let app_writes = writes_of_run(&app_state);
    assert_eq!(
        app_writes,
        writes_of_run(&cli_state),
        "the writes, in English"
    );
    assert_eq!(
        cli_calls
            .iter()
            .filter(|call| call.ends_with("/labels?per_page=100&page=1"))
            .count(),
        1,
        "one read of the labels: {cli_calls:?}"
    );
    let draft = regia_core::base_labels().remove(1);
    let argv = app_writes
        .iter()
        .find(|write| write["argv"].get(1) == Some(&json!("create")))
        .map(|write| write["argv"].to_string())
        .expect("the issue");
    assert!(
        argv.contains(&format!("\"{}\"", draft.id)) && !argv.contains(&draft.name),
        "{argv}"
    );
}
