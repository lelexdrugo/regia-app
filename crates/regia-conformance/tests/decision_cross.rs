//! #477: a decision taken in the app makes the CLI's calls to `gh` (Acceptance 1), and «Copy for chat» cites the
//! configuration's address (Acceptance 2, the core's half; the clipboard's is in the app's tests).
//!
//! The same synthetic tracker (the `task` cases', with a memo added on #5) answers two fake `gh`s. On one the CLI runs
//! what the skill runs for each case (`giornalieri.md` §5 of the dossier): `comment --on-behalf-of-owner` and then
//! `task status approved` for a Decision answered, `task status approved` for a Proposal approved, `task status
//! discarded` for a Proposal discarded. A Proposal answered in words has the calls of a Decision answered, and a Decision
//! discarded the comment, which ends by saying so, and then `task status discarded` (#972). On the other the app's path runs in process: `regia-runtime`'s `prepare` and
//! `write`, the functions `decide_gate` calls. The calls compare equal, reads included and in order, and so do the
//! writes, bodies included.
//!
//! One declared difference: before its writes the app reads the task again, the open issues and the issue's
//! comments, to check that it is the version the owner saw (threat model T12, T17). The CLI has no such read: the
//! test takes those leading reads off, by name, and then compares the rest. Neither side has a session: the CLI runs
//! without one, as `fixture_for_rust` makes it, and the app never has one.
//!
//! The app's path reads its folders and its `gh` from the environment, as the app does: one test sets them for each
//! case, in turn, so no other test of this binary sees them.

use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{
    SESSION_VARIABLES, app_config_dir, fake_gh_for_run, fixture_for_rust, prepare_state_dir,
    read_json, regia_binary, workspace_root, writes_of_run,
};
use regia_core::decision::{Verdict, discarded_line};
use regia_exec::Program;
use regia_i18n::{Catalog, Language};
use regia_identity::{config_dir_var, env_var, prototype_env_var};
use regia_runtime::{DecisionRequest, context_pack, load_task, prepare};
use serde_json::{Value, json};

/// The memo the orchestrator left on #5, in the template's words.
const MEMO: &str = "**Decisione richiesta: keep the synthetic cache?**\n- **Contesto:** A synthetic task.\n\
- **Prove:** https://github.com/example/tracker/issues/3\n- **Opzioni:** A) keep it · B) drop it\n\
- **Consiglio:** A, it is cheap.\n- **Se non rispondi:** resto fermo\n\n— regia · orchestratore\n\
<!-- regia:autore ruolo=orchestratore sessione=fixture-step -->";

/// The address the configuration's owner and repo give #5 (`fixtures/brief/tracker.json`).
const URL_OF_5: &str = "https://github.com/example/tracker/issues/5";

/// The `task` cases' tracker, with the memo on #5 and the address `gh issue comment` prints.
fn responses(state: &Path) -> PathBuf {
    let source = workspace_root().join("fixtures/task/cases/status-comment-owner/responses.json");
    let mut responses: Value = read_json(&source);
    responses["issues"]["5"]["comments"]["nodes"]
        .as_array_mut()
        .expect("the comments of #5")
        .push(json!({
            "body": MEMO,
            "createdAt": "2026-01-09T14:00:00Z",
            "databaseId": 9105,
            "url": "https://tracker.invalid/issues/5#issuecomment-9105",
        }));
    responses["cli"] =
        json!({"issue comment": "https://tracker.invalid/issues/5#issuecomment-9301\n"});
    let path = state.join("decision-responses.json");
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

/// The CLI, as the skill runs it, each command in turn on one fake `gh`: the calls it made, by kind.
fn cli(label: &str, commands: &[&[&str]]) -> (PathBuf, Vec<String>) {
    let state = prepare_state_dir(label);
    let responses = responses(&state);
    for command in commands {
        let args: Vec<String> = command.iter().map(|arg| (*arg).to_owned()).collect();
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
    }
    let calls = lines(&state.join("fake-gh").join("calls.log"));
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

/// The app's path on one case: the task read as `get_task` reads it, then the decision as `decide_gate` takes it. The
/// calls of the decision alone, by kind.
fn app(
    label: &str,
    number: u64,
    verdict: Verdict,
    option: Option<&str>,
    words: Option<&str>,
) -> (PathBuf, Vec<String>) {
    let state = prepare_state_dir(label);
    let responses = responses(&state);
    let log = as_the_app(&state, &responses);
    let detail = load_task(number).expect("get_task reads the task");
    let before = lines(&log).len();
    let request = DecisionRequest {
        number,
        verdict,
        option,
        words,
        why: None,
        spec_hash: &detail.spec_hash,
    };
    let prepared = prepare(&request).expect("the decision is prepared");
    prepared.write().expect("the decision is written");
    let calls = lines(&log)[before..].to_vec();
    (state, calls)
}

/// The app's calls with its declared reads taken off the front: the open issues, then the issue's comments.
fn without_the_check(calls: &[String], number: u64) -> &[String] {
    let issue = format!("issue {number}");
    let lists = calls
        .iter()
        .take_while(|call| call.starts_with("issues"))
        .count();
    assert!(lists > 0, "the app reads the task again first: {calls:?}");
    assert_eq!(
        calls.get(lists),
        Some(&issue),
        "then the issue's comments: {calls:?}"
    );
    &calls[lists + 1..]
}

fn compare(case: &str, number: u64, cli: (PathBuf, Vec<String>), app: (PathBuf, Vec<String>)) {
    let (cli_state, cli_calls) = cli;
    let (app_state, app_calls) = app;
    assert!(!cli_calls.is_empty(), "{case}: the CLI called the fake");
    assert_eq!(
        without_the_check(&app_calls, number),
        cli_calls.as_slice(),
        "{case}: the calls"
    );
    let (cli_writes, app_writes) = (writes_of_run(&cli_state), writes_of_run(&app_state));
    assert!(!cli_writes.is_empty(), "{case}: the CLI wrote");
    assert_eq!(app_writes, cli_writes, "{case}: the writes");
    println!(
        "{case}: {} calls, {} writes, the same",
        cli_calls.len(),
        cli_writes.len()
    );
}

#[test]
fn a_decision_from_the_app_makes_the_cli_s_calls() {
    let body = "Decisione: A) keep it";
    compare(
        "a Decision answered",
        5,
        cli(
            "decision-cross-cli-answer",
            &[
                &["comment", "5", "--body", body, "--on-behalf-of-owner"],
                &["task", "status", "5", "approved"],
            ],
        ),
        app(
            "decision-cross-app-answer",
            5,
            Verdict::Answer,
            Some("A"),
            None,
        ),
    );
    compare(
        "a Proposal approved",
        4,
        cli(
            "decision-cross-cli-approve",
            &[&["task", "status", "4", "approved"]],
        ),
        app(
            "decision-cross-app-approve",
            4,
            Verdict::Approve,
            None,
            None,
        ),
    );
    compare(
        "a Proposal discarded",
        4,
        cli(
            "decision-cross-cli-discard",
            &[&["task", "status", "4", "discarded"]],
        ),
        app(
            "decision-cross-app-discard",
            4,
            Verdict::Discard,
            None,
            None,
        ),
    );
    let discarded = "Decisione: A) keep it\n\nIl task si scarta: il lavoro non si fa.";
    assert_eq!(discarded, format!("{body}\n\n{}", discarded_line()));
    compare(
        "a Decision discarded",
        5,
        cli(
            "decision-cross-cli-drop",
            &[
                &["comment", "5", "--body", discarded, "--on-behalf-of-owner"],
                &["task", "status", "5", "discarded"],
            ],
        ),
        app(
            "decision-cross-app-drop",
            5,
            Verdict::Discard,
            Some("A"),
            None,
        ),
    );
    let words = "1: A; 2: B";
    compare(
        "a Proposal answered in words",
        4,
        cli(
            "decision-cross-cli-words",
            &[
                &[
                    "comment",
                    "4",
                    "--body",
                    &format!("Decisione: {words}"),
                    "--on-behalf-of-owner",
                ],
                &["task", "status", "4", "approved"],
            ],
        ),
        app(
            "decision-cross-app-words",
            4,
            Verdict::Answer,
            None,
            Some(words),
        ),
    );

    // The answer's comment is the owner's, with no session, and says the option: what the precheck counts as an answer.
    let state = prepare_state_dir("decision-cross-body");
    let responses = responses(&state);
    as_the_app(&state, &responses);
    let detail = load_task(5).expect("get_task");
    let memo = detail.memo.as_ref().expect("the memo of #5");
    assert_eq!(memo.questions[0].recommended.as_deref(), Some("A"));
    assert_eq!(detail.url.as_deref(), Some(URL_OF_5));
    let request = DecisionRequest {
        number: 5,
        verdict: Verdict::Answer,
        option: Some("A"),
        words: None,
        why: Some("cheap enough"),
        spec_hash: &detail.spec_hash,
    };
    let plan = prepare(&request).expect("prepared").plan;
    assert_eq!(
        plan.comment.as_deref(),
        Some("Decisione: A) keep it\n\ncheap enough")
    );

    // A version the owner did not see is refused before any write (T12, T17), and so is an option the memo lacks.
    let before = writes_of_run(&state).len();
    let stale = DecisionRequest {
        spec_hash: "0000",
        ..request
    };
    assert!(matches!(
        prepare(&stale),
        Err(regia_runtime::DecideError::Changed(5))
    ));
    let missing = DecisionRequest {
        option: Some("C"),
        ..request
    };
    assert!(matches!(
        prepare(&missing),
        Err(regia_runtime::DecideError::NoOption { .. })
    ));
    // So is a discard that comes with an answer once the task is a Proposal: only a Decision has an answer to lose (#972).
    let proposal = load_task(4).expect("get_task");
    let moved = DecisionRequest {
        number: 4,
        verdict: Verdict::Discard,
        option: None,
        words: Some("1: A; 2: B"),
        why: None,
        spec_hash: &proposal.spec_hash,
    };
    assert!(matches!(
        prepare(&moved),
        Err(regia_runtime::DecideError::Changed(4))
    ));
    assert_eq!(writes_of_run(&state).len(), before, "nothing was written");

    // «Copy for chat»: the core's pack names the task by the configuration's address, then the memo's evidence.
    let pack = context_pack(5, &Catalog::new(Language::En)).expect("the pack");
    let references = pack.lines().nth(2).expect("the references' line");
    assert!(
        references.contains(&format!(
            "{URL_OF_5}, https://github.com/example/tracker/issues/3"
        )),
        "{pack}"
    );
    assert_eq!(pack.lines().count(), 5, "{pack}");
    assert!(
        pack.lines()
            .nth(1)
            .unwrap()
            .contains("keep the synthetic cache?"),
        "{pack}"
    );
}
