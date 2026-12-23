//! The writes that name a base label give it the name the tracker has: `project new`, `task new` and `task maturity`
//! read the repo's labels once, right before the write, and write a label's id where the tracker has the id and not the
//! v1 name, as a tracker set up in English has them; on a tracker with the prototype's labels they are the prototype's
//! writes, whatever the user's language. The app's idea is `idea_cross`'s, and `init apply` is `init`'s.
//!
//! The tracker is the fake `gh` with the fixture's `labels`: it answers the read of the repo's labels from them and from
//! those the run created, and refuses, as `gh` does, a write that names a label the repo does not have. The cases are the
//! prototype's recordings, run with the labels of each tracker added to their answers; on a tracker set up in English
//! their writes are expected with each base label's v1 name and description in English.
//!
//! - **A tracker set up in English** (Acceptance 1): in one state folder, so that the labels `setup` creates are the
//!   repo's for the commands after it, `setup` in English, then `project new`, `task new` and `task maturity`, each with
//!   the English names, and each with one read of the labels.
//! - **A tracker with the prototype's labels** (Acceptance 2): with `REGIA_LANG=en`, the same commands write what the
//!   prototype recorded, byte for byte.
//! - **The control** (Acceptance 5): on the English tracker, a write that goes back to the v1 name, here because the read
//!   of the labels fails, is refused by the fake and fails the command.
//! - **Both names on the tracker**: `task maturity` takes off the other maturity by the name the issue carries, read
//!   from the issue only then.
//!
//! **What differs, and why**: in English the body of the Objective that `project new` writes has the catalog's English
//! headings, where the recording has the Italian ones; the body is compared apart, by what it holds of the case's
//! arguments, and every argument of every write, the labels included, as it is.

use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{
    Case, fixture_for_rust, json_diff, prepare_state_dir, read_json, regia_binary, writes_of_run,
};
use regia_core::base_labels;
use regia_i18n::{Catalog, Language};
use regia_identity::env_var;
use serde_json::{Value, json};

/// The read of the repo's labels, as the fake logs it.
const LABEL_READ: &str = "api GET repos/example/tracker/labels?per_page=100&page=1";

/// The cases run, by command: their recorded writes are the prototype's.
const PROJECT_NEW: &str = "project-new-no-folder";
const TASK_NEW: &str = "new-blocked";
const TASK_MATURITY: &str = "maturity-ready";
const SETUP: &str = "setup-labels";

/// The labels of the tracker besides the base ones: the projects of the cases.
fn project_labels() -> Vec<String> {
    let prefix = regia_core::project_label_prefix();
    vec![format!("{prefix}alpha"), format!("{prefix}beta")]
}

/// The base labels as a tracker set up in English names them: their ids.
fn english_names() -> Vec<String> {
    base_labels().into_iter().map(|label| label.id).collect()
}

/// The base labels as the prototype names them.
fn prototype_names() -> Vec<String> {
    base_labels().into_iter().map(|label| label.name).collect()
}

/// The answers of `case`, with the repo's `labels`, and with `change` made, written in `state` for one run.
fn responses_with(
    state: &Path,
    case: &Case,
    labels: &[String],
    change: impl FnOnce(&mut Value),
) -> PathBuf {
    let mut responses: Value = read_json(&case.responses_path());
    responses["labels"] = json!(labels);
    change(&mut responses);
    let path = state.join(format!("responses-{}.json", case.name));
    fs::write(&path, responses.to_string()).expect("the run's responses");
    path
}

/// What a run in `state` did: its exit code, its stderr, the writes and the calls it added to the fake's logs.
struct Run {
    exit: Option<i32>,
    stderr: String,
    writes: Vec<Value>,
    calls: Vec<String>,
}

fn calls_of(state: &Path) -> Vec<String> {
    fs::read_to_string(state.join("fake-gh").join("calls.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The binary on `case`'s arguments in `state`, natively, in `language`, against `responses`.
fn run(state: &Path, case: &Case, responses: &Path, language: &str) -> Run {
    assert!(
        case.spec.state.is_empty() && case.spec.dossier.is_none(),
        "{}",
        case.name
    );
    let (writes, calls) = (writes_of_run(state).len(), calls_of(state).len());
    let launch = regia_exec::harness::launch(&regia_binary(), &case.spec.args, state);
    let (launch, _) = fixture_for_rust(launch, responses, state);
    let output = launch
        .env(&env_var("LANG"), language)
        .run()
        .expect("regia runs");
    Run {
        exit: output.status.code(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        writes: writes_of_run(state).split_off(writes),
        calls: calls_of(state).split_off(calls),
    }
}

/// `writes` as they are compared in English: the body of the Objective `project new` writes has the user's headings
/// (the declared difference), so it is checked to hold the case's words and left out; any other write is as it is.
fn comparable(case: &Case, writes: &[Value]) -> Vec<Value> {
    let mut out = writes.to_vec();
    if case.name == PROJECT_NEW {
        for write in &mut out {
            if let Some(body) = write["stdin"].as_str() {
                for word in ["zeta", "O.", "D."] {
                    assert!(body.contains(word), "{word} in {body}");
                }
                write["stdin"] = Value::Null;
            }
        }
    }
    out
}

/// `writes` with each base label's v1 name as its id, and its v1 description as its English one: what the prototype's
/// writes are on a tracker set up in English.
fn in_english(writes: &[Value]) -> Vec<Value> {
    let english = Catalog::new(Language::En);
    let mut out = writes.to_vec();
    for write in &mut out {
        let Some(argv) = write.get_mut("argv").and_then(Value::as_array_mut) else {
            continue;
        };
        for arg in argv {
            for label in base_labels() {
                if arg.as_str() == Some(label.name.as_str()) {
                    *arg = json!(label.id);
                } else if arg.as_str() == Some(label.description.as_str()) {
                    let key = format!("label-{}-description", label.id.replace(':', "-"));
                    *arg = json!(english.message(&key));
                }
            }
        }
    }
    out
}

/// Acceptance 1: on a repo with no base label, `setup` in English creates them by their ids, and from then on the
/// writes give them those names, each after one read of the repo's labels: none names a label the repo has not, or the
/// fake would refuse it.
#[test]
fn a_tracker_set_up_in_english_gets_the_english_names_in_every_write() {
    let state = prepare_state_dir("labels-english-chain");
    let mut labels = project_labels();
    labels.push("bug".to_owned());
    for (name, reads) in [
        (SETUP, 0),
        (PROJECT_NEW, 1),
        (TASK_NEW, 1),
        (TASK_MATURITY, 1),
    ] {
        let case = Case::named(name);
        let responses = responses_with(&state, &case, &labels, |_| {});
        let run = run(&state, &case, &responses, "en");
        assert_eq!(run.exit, Some(0), "{name}: {}", run.stderr);
        let diff = json_diff(
            &Value::Array(comparable(&case, &run.writes)),
            &Value::Array(comparable(&case, &in_english(&case.writes()))),
        );
        assert!(diff.is_empty(), "{name}: the writes\n{}", diff.join("\n"));
        assert_eq!(
            run.calls.iter().filter(|call| *call == LABEL_READ).count(),
            reads,
            "{name}: the reads of the labels, {:?}",
            run.calls
        );
        let written = serde_json::to_string(&run.writes).unwrap();
        for v1 in prototype_names() {
            assert!(!written.contains(&v1), "{name}: {v1} in {written}");
        }
    }
    let created: Vec<String> = writes_of_run(&state)
        .iter()
        .filter(|write| write["argv"].get(1) == Some(&json!("create")))
        .flat_map(|write| write["argv"].as_array().cloned().unwrap_or_default())
        .filter_map(|arg| arg.as_str().map(str::to_owned))
        .collect();
    for id in english_names() {
        assert!(created.contains(&id), "{id} in {created:?}");
    }
}

/// Acceptance 2: on a tracker with the prototype's labels, an English user's `project new`, `task new` and `task
/// maturity` write what the prototype recorded, in its order, after one read of the labels each.
#[test]
fn a_tracker_with_the_prototype_s_labels_gets_the_prototype_s_writes_in_english() {
    let mut labels = prototype_names();
    labels.extend(project_labels());
    for name in [PROJECT_NEW, TASK_NEW, TASK_MATURITY] {
        let state = prepare_state_dir(&format!("labels-prototype-{name}"));
        let case = Case::named(name);
        let responses = responses_with(&state, &case, &labels, |_| {});
        let run = run(&state, &case, &responses, "en");
        assert_eq!(run.exit, Some(0), "{name}: {}", run.stderr);
        assert_eq!(
            comparable(&case, &run.writes),
            comparable(&case, &case.writes()),
            "{name}: the prototype's writes"
        );
        assert_eq!(
            run.calls.iter().filter(|call| *call == LABEL_READ).count(),
            1,
            "{name}: {:?}",
            run.calls
        );
    }
}

/// Acceptance 5, the control: on the English tracker, a write that names the v1 label fails. The read of the labels
/// fails here, so the command falls back on the v1 name, which the repo does not have, and the fake refuses it as `gh`
/// does; nothing is written.
#[test]
fn a_write_back_to_the_v1_name_fails_on_a_tracker_set_up_in_english() {
    let mut labels = english_names();
    labels.extend(project_labels());
    let state = prepare_state_dir("labels-control");
    let case = Case::named(TASK_MATURITY);
    let responses = responses_with(&state, &case, &labels, |responses| {
        responses["rest"]["GET repos/example/tracker/labels?per_page=100&page=1"] =
            json!({"error": "gh: Server Error (HTTP 500)", "exit": 1});
    });
    let run = run(&state, &case, &responses, "en");
    let ready = &base_labels()[2];
    assert_eq!(run.exit, Some(1), "{}", run.stderr);
    assert!(
        run.stderr.contains(&format!("'{}' not found", ready.name)),
        "{}",
        run.stderr
    );
    assert!(run.writes.is_empty(), "{:?}", run.writes);
}

/// On a tracker that has both names of the maturities, `task maturity` adds the v1 name and takes off the other maturity
/// by the name the issue carries, read from the issue only then.
#[test]
fn with_both_names_the_other_maturity_goes_by_the_name_the_issue_carries() {
    let mut labels = prototype_names();
    labels.extend(english_names());
    labels.extend(project_labels());
    let (draft, ready) = (&base_labels()[1], &base_labels()[2]);
    let state = prepare_state_dir("labels-both");
    let case = Case::named(TASK_MATURITY);
    let responses = responses_with(&state, &case, &labels, |responses| {
        responses["views"]["3"] = json!({"labels": [{"name": draft.id}]});
    });
    let run = run(&state, &case, &responses, "it");
    assert_eq!(run.exit, Some(0), "{}", run.stderr);
    assert_eq!(run.calls, [LABEL_READ, "issue view", "issue edit"]);
    let argv = run.writes[0]["argv"].clone();
    assert_eq!(
        argv,
        json!([
            "issue",
            "edit",
            "3",
            "--repo",
            "example/tracker",
            "--add-label",
            ready.name,
            "--remove-label",
            draft.id
        ])
    );
}
