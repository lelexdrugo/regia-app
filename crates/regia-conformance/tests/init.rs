//! #456 and #458: `init`, `init plan`, `init derive` and `init apply` in the binary, against the prototype
//! (`tools/inizializza.py` of the dossier).
//!
//! - **The cases** (Acceptance 1 and 2 of #456): the binary with no prototype, so the native engine answers, on each
//!   case of those commands in the `setup` family, gives the prototype's exit code; its JSON through the table, every
//!   key and none more, or its Italian text; stderr when the prototype wrote some; the calls to `gh` the prototype
//!   made, as its `chiamate_gh` lists them; the writes to the tracker the prototype made, none but for `apply`, each
//!   as the fake `gh` logs it; and the files the case names, byte for byte.
//! - **The controls**: a key the prototype did not print, or one byte of the written file, is a difference.
//! - **What the fixtures cannot hold**, with the prototype's expectations (`test_inizializza.py`,
//!   `test_config_locale.py`): the skills against their copies, a `gh` that is not there, a wrong argument, the
//!   default destination, `init` alone, the plan without any configuration.
//!
//! Against a copy of the prototype, named by `REGIA_HOME` (`git archive` of the dossier's `tools/`, `policies/`,
//! `config/tracker.json` and `skills/`), locally:
//!
//!     REGIA_HOME=<copy> cargo test -p regia-conformance --test init -- --ignored
//!
//! - **The calls**: the prototype, run on each case, calls `gh` as the product does, prints the same, and writes the
//!   same files.
//! - **The skills and the exits**: on the same copies of the same skills both sides print the same plan; without `gh`
//!   both exit 1, on a wrong argument both exit 2.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{
    Case, CliRun, FIXTURE_NOW, Recorded, app_config_dir, fixed_now_driver, fixture_for_python,
    fixture_for_rust, fixtures_dir, json_diff, lf, log_var, place_args, prepare_case_state,
    prepare_dossier, prepare_state_dir, regia_binary, run_case_on_dossier, translate_python,
    unplace_json, unplace_text, writes_of_run, written_files,
};
use regia_core::init::{
    SKILL_RECORD, Skill, SkillValues, check_skill, default_project_title, default_repo,
    install_copy, render,
};
use regia_core::v1::StatusAnchor;
use regia_core::{TrackerAnchor, TrackerConfigV1, anchor_file};
use regia_exec::{Output, Pin, Program, python};
use regia_facade::PROTOTYPE_LIMITS;
use regia_identity::{BIN_NAME, PROTOTYPE_NAME, env_var, prototype_env_var};
use serde_json::{Value, json};

/// The commands of `init` this binary runs natively.
const PORTED: [&str; 4] = ["init", "init plan", "init derive", "init apply"];

/// The cases of the ported commands.
fn cases() -> Vec<Case> {
    Case::of_family("setup")
        .into_iter()
        .filter(|case| PORTED.contains(&case.command_name().as_str()))
        .collect()
}

/// The variables of a native run: Italian, the prototype's language, and a folder of the regia system with no prototype
/// in it, so the facade finds none and the native engine answers: the value of the skill's `{{REGIA_HOME}}`.
fn native_env(state: &Path) -> Vec<(String, OsString)> {
    vec![
        (env_var("LANG"), "it".into()),
        (prototype_env_var("HOME"), state.join("system").into()),
    ]
}

/// The one declared difference of the recorded cases (#885): the product installs the skill itself, so where the
/// prototype's item of the skill names its script, the product's names `init apply`. Nothing else is rewritten.
fn declared(text: &str) -> String {
    text.replace(
        "python tools/install_skills.py",
        &format!("{BIN_NAME} init apply"),
    )
}

/// The product's JSON without what it declares beyond the prototype's (#885): the `skills` of `apply`, when it installed
/// nothing, as in the recorded cases, which write another machine's file.
fn without_declared(mut rust: Value) -> Value {
    if rust.get("skills") == Some(&json!([])) {
        rust.as_object_mut().unwrap().remove("skills");
    }
    rust
}

fn declared_json(value: &Value) -> Value {
    serde_json::from_str(&declared(&value.to_string())).unwrap()
}

/// The real binary on `case`, natively.
fn native(label: &str, case: &Case) -> CliRun {
    run_case_on_dossier(label, case, native_env)
}

/// The binary natively on `args`, in a state folder of its own, with the fake `gh` answering `responses`, and the
/// variables of `extra` last.
fn run_with(
    label: &str,
    args: &[&str],
    responses: &Value,
    extra: impl FnOnce(&Path) -> Vec<(String, OsString)>,
) -> (Output, PathBuf) {
    let state = prepare_state_dir(label);
    (run_in(&state, args, responses, extra), state)
}

/// [`run_with`] in the state folder `state`, as it is: a second run sees what the first left, its home included.
fn run_in(
    state: &Path,
    args: &[&str],
    responses: &Value,
    extra: impl FnOnce(&Path) -> Vec<(String, OsString)>,
) -> Output {
    let file = state.join("responses.json");
    fs::write(&file, responses.to_string()).unwrap();
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let (mut launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&regia_binary(), &args, state),
        &file,
        state,
    );
    for (name, value) in native_env(state).into_iter().chain(extra(state)) {
        launch = launch.env(&name, value);
    }
    launch.run().expect("run regia")
}

/// The calls the fake `gh` answered in a run, by kind, as it logs them.
fn gh_calls(state: &Path, file: &str) -> Vec<String> {
    fs::read_to_string(state.join(file))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The kind the fake `gh` logs a call by, from the line the prototype lists it with in `chiamate_gh`: a mutation by its
/// name, a REST write by its method and path, the Projects read as `owner`, a REST read by its path.
fn kind_of(call: &str) -> String {
    if let Some(query) = call.strip_prefix("gh api graphql -f query=") {
        if let Some(mutation) = query.strip_prefix("mutation{") {
            let name: String = mutation
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            return format!("mutation {name}");
        }
        return "owner".to_owned();
    }
    if let Some(write) = call.strip_prefix("gh api -X ") {
        let mut words = write.split(' ');
        let method = words.next().unwrap_or_default();
        let path = words.next().unwrap_or_default();
        return format!("api {method} {path}");
    }
    let path = call
        .strip_prefix("gh api -i ")
        .or_else(|| call.strip_prefix("gh api "))
        .unwrap_or(call);
    format!("api GET {path}")
}

/// The native output, parsed, with the dossier's folder as the placeholder.
fn native_json(run: &CliRun) -> Result<Value, String> {
    let stdout = lf(&String::from_utf8_lossy(&run.stdout));
    let rust: Value = serde_json::from_str(&stdout)
        .map_err(|error| format!("rust printed no JSON ({error}): {stdout}"))?;
    Ok(run
        .dossier
        .as_ref()
        .map_or_else(|| rust.clone(), |dossier| unplace_json(&rust, dossier)))
}

/// Every way the native run differs from what the prototype did on `case`, whose written files are `written`.
fn differences(case: &Case, run: &CliRun, written: Option<&Value>) -> Vec<String> {
    let mut out = Vec::new();
    if run.exit != Some(i32::from(case.spec.exit)) {
        out.push(format!(
            "exit: rust {:?}, python {}; stderr: {}",
            run.exit,
            case.spec.exit,
            run.stderr.trim()
        ));
    }
    match case.recorded() {
        Recorded::Json(python) => {
            match (
                native_json(run),
                translate_python(&case.command_name(), &python),
            ) {
                (Ok(rust), Ok(translated)) => {
                    out.extend(
                        json_diff(&without_declared(rust), &declared_json(&translated))
                            .into_iter()
                            .map(|line| format!("stdout {line}")),
                    );
                    let listed: Vec<String> = python["chiamate_gh"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|call| kind_of(call.as_str().unwrap()))
                        .collect();
                    let answered = gh_calls(&run.state, "fake-gh/calls.log");
                    if answered != listed {
                        out.push(format!("gh calls: the fake answered {answered:?}, the prototype listed {listed:?}"));
                    }
                }
                (Err(error), _) => out.push(format!("stdout: {error}")),
                (_, Err(error)) => out.push(format!(
                    "stdout: the table does not cover the prototype's output: {error}"
                )),
            }
        }
        Recorded::Text(python) => {
            let stdout = lf(&String::from_utf8_lossy(&run.stdout));
            let stdout = run
                .dossier
                .as_ref()
                .map_or_else(|| stdout.clone(), |dossier| unplace_text(&stdout, dossier));
            let python = declared(&python);
            if stdout != python {
                out.push(format!("stdout: rust {stdout:?}, python {python:?}"));
            }
        }
    }
    if run.stderr.trim().is_empty() != case.recorded_stderr().trim().is_empty() {
        out.push(format!(
            "stderr: rust {:?}, python {:?}",
            run.stderr,
            case.recorded_stderr()
        ));
    }
    // Only `apply` writes to the tracker: the writes the prototype made, in order, as the fake `gh` logs both sides'.
    let expected = case.writes();
    if run.writes != expected {
        out.push(format!(
            "writes to the tracker: rust {:?}, python {expected:?}",
            run.writes
        ));
    }
    if let Some(written) = written {
        let dossier = run
            .dossier
            .as_ref()
            .expect("a case with written files has a dossier");
        let rust = written_files(dossier, &case.spec.written);
        out.extend(
            json_diff(&rust, written)
                .into_iter()
                .map(|line| format!("written {line}")),
        );
    }
    out
}

/// Acceptance 1 and 2 of #456, and the cases of `apply` for #458: each case of `init` alone, `plan`, `derive` and
/// `apply`, natively, is what the prototype did.
#[test]
fn every_plan_and_derive_case_natively_gives_the_prototype_s_outcome() {
    let cases = cases();
    assert!(
        cases.len() >= 20,
        "the cases of the plan and of derive are missing: {}",
        cases.len()
    );
    let applies = cases
        .iter()
        .filter(|case| case.command_name() == "init apply")
        .count();
    assert!(applies >= 3, "the cases of apply are missing: {applies}");
    for case in &cases {
        let run = native(&format!("native-{}", case.name), case);
        let diff = differences(case, &run, case.written().as_ref());
        assert!(diff.is_empty(), "case {}:\n{}", case.name, diff.join("\n"));
        // Each state folder holds a copy of the fake gh, and the runners' disk is short: a run that compared equal
        // leaves nothing behind; one that did not keeps its folder, to be read.
        let _ = fs::remove_dir_all(&run.state);
    }
}

/// The controls: a key the prototype did not print, at the top or in an item, is a difference, and so is one byte of
/// the written file.
#[test]
fn a_key_more_or_a_byte_less_is_a_difference() {
    let case = Case::named("init-plan-ready");
    let run = native("native-control-key", &case);
    assert!(
        differences(&case, &run, None).is_empty(),
        "the run itself compares equal"
    );
    let Recorded::Json(python) = case.recorded() else {
        panic!("a JSON case")
    };
    let python = translate_python(&case.command_name(), &python).unwrap();
    let mut rust = native_json(&run).unwrap();
    rust["more"] = json!(true);
    rust["items"][0]["more"] = json!(1);
    let diff = json_diff(&rust, &python);
    println!("the control's differences:\n{}", diff.join("\n"));
    assert!(
        diff.iter()
            .any(|line| line.contains("more") && line.contains("only in rust")),
        "{diff:?}"
    );
    assert!(
        diff.iter()
            .any(|line| line.contains("items") && line.contains("only in rust")),
        "{diff:?}"
    );

    let case = Case::named("init-derive-written");
    let run = native("native-control-byte", &case);
    let mut written = case.written().unwrap();
    let text = written["tracker.json"].as_str().unwrap().to_owned();
    assert!(
        differences(&case, &run, Some(&written)).is_empty(),
        "the run itself compares equal"
    );
    written["tracker.json"] = json!(text.replacen("\n}", "}", 1));
    let diff = differences(&case, &run, Some(&written));
    assert!(
        diff.iter().any(|line| line.starts_with("written")),
        "a missing line break must show: {diff:?}"
    );
}

/// #685, #456/V21 (threat model T08, V17): every recorded case of `derive` writes at a `--destination`, a file for
/// another machine, and leaves the app's anchor as it was: an anchor naming another tracker is still there, byte for
/// byte, after each run, while each run stays the prototype's, the file it writes byte for byte.
#[test]
fn derive_to_a_destination_leaves_the_anchor_as_it_was() {
    let other = TrackerAnchor {
        owner: "example-other".into(),
        repo: "tracker".into(),
        project_number: 1,
        project_id: "PROJECT_FIXTURE".into(),
        statuses: None,
    };
    for name in [
        "init-derive-written",
        "init-derive-same",
        "init-derive-overwrite",
        "init-derive-different",
        "init-derive-not-ready",
    ] {
        let case = Case::named(name);
        let run = run_case_on_dossier(&format!("native-anchor-{name}"), &case, |state| {
            let config = app_config_dir(state);
            fs::create_dir_all(&config).unwrap();
            fs::write(anchor_file(&config), other.file_text()).unwrap();
            native_env(state)
        });
        let diff = differences(&case, &run, case.written().as_ref());
        assert!(diff.is_empty(), "{name}: {}", diff.join("\n"));
        let anchor = fs::read_to_string(anchor_file(&app_config_dir(&run.state))).unwrap();
        assert_eq!(anchor, other.file_text(), "{name}: the anchor changed");
        let _ = fs::remove_dir_all(&run.state);
    }
}

/// #456 round 2, Acceptance 2, and #685: without a destination, `derive` anchors the app to the tracker it derives, in
/// the configuration folder the harness moves into the run's own folder: the repo, the Project, and the status field
/// with its options as the derived file has them (#456/V16). A refusal anchors nothing; a file written, or already the
/// same, anchors it. The derived file then loads against the anchor beside it.
#[test]
fn derive_anchors_the_app_in_the_configuration_folder_of_its_run() {
    let responses = responses_of("init-derive-written");
    let golden = Case::named("init-derive-written").written().unwrap()["tracker.json"]
        .as_str()
        .unwrap()
        .to_owned();
    let derived: Value = serde_json::from_str(&golden).unwrap();
    let options = derived["status_options"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, id)| (name.clone(), id.as_str().unwrap().to_owned()))
        .collect();
    let statuses = StatusAnchor {
        field_id: derived["status_field_id"].as_str().unwrap().to_owned(),
        options,
    };
    let expected = TrackerAnchor {
        owner: "example".into(),
        repo: "tracker".into(),
        project_number: 1,
        project_id: "PROJECT_FIXTURE".into(),
        statuses: Some(statuses),
    };
    let args = [
        "init",
        "derive",
        "--owner",
        "example",
        "--repo",
        "tracker",
        "--project-title",
        "Fixture",
        "--json",
    ];
    let (refused, state) = run_with("native-anchor-refused", &args, &responses, |_| Vec::new());
    assert_eq!(refused.status.code(), Some(3), "the synthetic file differs");
    assert!(
        !anchor_file(&app_config_dir(&state)).exists(),
        "a refusal anchors nothing"
    );
    let _ = fs::remove_dir_all(&state);
    let overwrite: Vec<&str> = args.iter().copied().chain(["--overwrite"]).collect();
    let written = run_with("native-anchor-written", &overwrite, &responses, |_| {
        Vec::new()
    });
    let same = run_with("native-anchor-same", &args, &responses, |state| {
        fs::write(state.join("tracker.json"), &golden).unwrap();
        Vec::new()
    });
    for (outcome, (output, state)) in [("written", written), ("same", same)] {
        let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            (output.status.code(), &printed["outcome"]),
            (Some(0), &json!(outcome)),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let config = app_config_dir(&state);
        assert_eq!(
            TrackerAnchor::read(&anchor_file(&config)).unwrap(),
            Some(expected.clone()),
            "{outcome}"
        );
        let loaded = TrackerConfigV1::load(Some(&state), None, Some(&config)).unwrap();
        assert_eq!(
            loaded.status_field_id,
            derived["status_field_id"].as_str().unwrap(),
            "{outcome}"
        );
        let _ = fs::remove_dir_all(&state);
    }
}

/// `init apply` on the recorded cases' tracker, with `extra` after the tracker's arguments.
fn apply_args<'a>(extra: &[&'a str]) -> Vec<&'a str> {
    [
        "init",
        "apply",
        "--owner",
        "example",
        "--repo",
        "tracker",
        "--project-title",
        "Fixture",
    ]
    .into_iter()
    .chain(extra.iter().copied())
    .collect()
}

/// The responses of the case `name`, changed by `change`.
fn responses_changed(name: &str, change: impl FnOnce(&mut Value)) -> Value {
    let mut responses = responses_of(name);
    change(&mut responses);
    responses
}

/// #458 (#685/V5, #456/V21; threat model T08, V17): on a complete tracker `apply` with no destination writes this
/// machine's configuration and anchors the app to the tracker, its status field and options included, as the file
/// has them; at a `--destination` it leaves the anchor as it was; a dry run writes neither the file nor the anchor.
#[test]
fn apply_anchors_the_app_only_without_a_destination_and_not_in_a_dry_run() {
    let responses = responses_of("init-apply-complete");
    let args = apply_args(&["--overwrite", "--json", "--desk-project", "desk"]);
    let (output, state) = run_with("native-apply-anchor", &args, &responses, |_| Vec::new());
    let stderr = String::from_utf8_lossy(&output.stderr);
    let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        (output.status.code(), &printed["config"]["outcome"]),
        (Some(0), &json!("written")),
        "{stderr}"
    );
    assert_eq!(printed["writes"], json!([]), "a complete tracker");
    let local = state.join("tracker.json");
    assert_eq!(
        printed["config"]["destination"],
        json!(local.display().to_string())
    );
    let derived: Value = serde_json::from_str(&fs::read_to_string(&local).unwrap()).unwrap();
    let anchor = TrackerAnchor::read(&anchor_file(&app_config_dir(&state)))
        .unwrap()
        .expect("an anchor");
    assert_eq!(
        (
            anchor.owner.as_str(),
            anchor.repo.as_str(),
            anchor.project_number
        ),
        ("example", "tracker", 1)
    );
    let statuses = anchor.statuses.expect("the statuses anchored");
    assert_eq!(
        statuses.field_id,
        derived["status_field_id"].as_str().unwrap()
    );
    let options: Vec<(String, String)> = derived["status_options"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, id)| (name.clone(), id.as_str().unwrap().to_owned()))
        .collect();
    assert_eq!(
        statuses.options,
        options.into_iter().collect::<BTreeMap<_, _>>()
    );
    let _ = fs::remove_dir_all(&state);

    let other = TrackerAnchor {
        owner: "example-other".into(),
        repo: "tracker".into(),
        project_number: 1,
        project_id: "PROJECT_FIXTURE".into(),
        statuses: None,
    };
    let args = apply_args(&["--destination", "out.json", "--json"]);
    let (output, state) = run_with(
        "native-apply-anchor-elsewhere",
        &args,
        &responses,
        |state| {
            let config = app_config_dir(state);
            fs::create_dir_all(&config).unwrap();
            fs::write(anchor_file(&config), other.file_text()).unwrap();
            Vec::new()
        },
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        state.join("out.json").is_file(),
        "the file for another machine"
    );
    assert_eq!(
        fs::read_to_string(anchor_file(&app_config_dir(&state))).unwrap(),
        other.file_text(),
        "the anchor stays"
    );
    let _ = fs::remove_dir_all(&state);

    let args = apply_args(&[
        "--overwrite",
        "--dry-run",
        "--json",
        "--desk-project",
        "desk",
    ]);
    let (output, state) = run_with("native-apply-anchor-dry", &args, &responses, |_| Vec::new());
    let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        (output.status.code(), &printed["config"]["outcome"]),
        (Some(0), &json!("would_write"))
    );
    assert!(
        !anchor_file(&app_config_dir(&state)).exists(),
        "a dry run anchors nothing"
    );
    assert_eq!(
        fs::read(state.join("tracker.json")).unwrap(),
        fs::read(fixtures_dir().join("tracker.json")).unwrap(),
        "nor writes the file"
    );
    let _ = fs::remove_dir_all(&state);
}

/// Acceptance 2 of #458, `test_gh_senza_scope_project_blocca_ogni_scrittura` and
/// `test_applica_con_read_project_rifiuta_e_chiede_project`: a token without the scope `project`, even with
/// `read:project`, stops every write, in a dry run too: exit 4, the catalog's message in the user's language with the
/// command that adds the scope, and no write reaches `gh`, on a tracker where much is missing.
#[test]
fn without_the_scope_project_apply_writes_nothing_and_says_so() {
    let responses = responses_changed("init-apply-dry-run", |responses| {
        responses["rest"]["GET user"]["headers"]["X-Oauth-Scopes"] = json!("read:project, repo");
    });
    for (language, refusal) in [
        ("it", "niente da scrivere: gh: "),
        ("en", "nothing to write: gh: "),
    ] {
        for extra in [&["--json"][..], &["--dry-run", "--json"]] {
            let (output, state) =
                run_with("native-apply-scope", &apply_args(extra), &responses, |_| {
                    vec![(env_var("LANG"), language.into())]
                });
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(
                output.status.code(),
                Some(4),
                "{language} {extra:?}: {stderr}"
            );
            assert!(
                stderr.starts_with(refusal) && stderr.contains("`gh auth refresh -s project`"),
                "{language} {extra:?}: {stderr}"
            );
            let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(
                (
                    &printed["writes"],
                    &printed["config"],
                    &printed["exit_code"]
                ),
                (&json!([]), &Value::Null, &json!(4))
            );
            assert_eq!(printed["ready"], json!(false));
            assert!(writes_of_run(&state).is_empty(), "{language} {extra:?}");
            let calls = gh_calls(&state, "fake-gh/calls.log");
            assert!(
                calls
                    .iter()
                    .all(|call| call.starts_with("api GET ") || call == "owner"),
                "reads only: {calls:?}"
            );
            let _ = fs::remove_dir_all(&state);
        }
    }
}

/// #452/V10 for `init plan` and `init apply`: a tracker set up in English has the base labels by their canonical ids;
/// both find each of them, the tracker is ready, and `apply` writes nothing to it.
#[test]
fn labels_of_a_tracker_set_up_in_english_are_found_by_plan_and_apply() {
    let ids = json!([
        {"name": "type:objective"},
        {"name": "maturity:draft"},
        {"name": "maturity:ready"},
        {"name": "parked"},
        {"name": "session"},
        {"name": "progetto:alpha"}
    ]);
    let responses = responses_changed("init-apply-complete", |responses| {
        responses["rest"]["GET repos/example/tracker/labels?per_page=100&page=1"]["body"] = ids;
    });
    let plan_args = [
        "init",
        "plan",
        "--owner",
        "example",
        "--repo",
        "tracker",
        "--project-title",
        "Fixture",
        "--json",
    ];
    let apply_args = apply_args(&["--destination", "out.json", "--json"]);
    for args in [&plan_args[..], &apply_args] {
        let (output, state) = run_with("native-english-labels", args, &responses, |_| Vec::new());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {stderr}");
        let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(printed["ready"], json!(true), "{args:?}: {printed}");
        let labels: Vec<&Value> = printed["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["item"].as_str().unwrap().starts_with("etichetta:"))
            .collect();
        assert_eq!(labels.len(), 5);
        let v1: Vec<String> = regia_core::base_labels()
            .into_iter()
            .map(|label| label.description)
            .collect();
        for label in labels {
            assert_eq!(
                (&label["outcome"], &label["action"]),
                (&json!("present"), &json!("none")),
                "{label}"
            );
            // #885 (#814/V4): described in the tracker's language, English, for an Italian user too.
            assert!(
                !v1.contains(&label["detail"].as_str().unwrap().to_owned()),
                "{label}"
            );
            if label["item"] == "etichetta:parcheggiato" {
                assert_eq!(
                    label["detail"],
                    "Out of the backlog that gets drained: the reason is in a comment"
                );
            }
        }
        assert!(writes_of_run(&state).is_empty(), "{args:?}");
        if args[1] == "apply" {
            assert_eq!(printed["writes"], json!([]));
            assert_eq!(printed["config"]["outcome"], json!("written"));
        }
        let _ = fs::remove_dir_all(&state);
    }
}

/// `init apply` creates a missing base label in the language of the base labels the repo has: on a repo with none, in
/// the user's language, English here, by the labels' ids and English descriptions; on a repo with some by their v1
/// names, with the v1 words of the two it lacks, the prototype's writes, for an English user too. A dry run says them.
#[test]
fn apply_creates_a_missing_label_in_the_language_of_the_repo_s_labels() {
    let args = apply_args(&["--destination", "out.json", "--dry-run", "--json"]);
    let english = || vec![(env_var("LANG"), OsString::from("en"))];
    let label_commands = |output: &Output| -> Vec<String> {
        let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
        printed["writes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|write| write["command"].as_str())
            .filter(|command| command.contains("/labels "))
            .map(str::to_owned)
            .collect()
    };
    let none = responses_changed("init-apply-dry-run", |responses| {
        responses["rest"]["GET repos/example/tracker/labels?per_page=100&page=1"]["body"] =
            json!([{"name": format!("{}alpha", regia_core::project_label_prefix())}]);
    });
    let (output, state) = run_with("native-apply-english-labels", &args, &none, |_| english());
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let commands = label_commands(&output);
    let labels = regia_core::base_labels();
    assert_eq!(commands.len(), labels.len(), "{commands:?}");
    for (command, label) in commands.iter().zip(&labels) {
        assert!(
            command.contains(&format!("-f name={} -f color={} ", label.id, label.color))
                && !command.contains(&label.description),
            "{command}"
        );
    }
    let _ = fs::remove_dir_all(&state);
    let recorded = responses_of("init-apply-dry-run");
    let (output, state) = run_with("native-apply-v1-labels", &args, &recorded, |_| english());
    let missing: Vec<String> = labels
        .iter()
        .skip(3)
        .map(|label| {
            format!(
                "-f name={} -f color={} -f description={}",
                label.name, label.color, label.description
            )
        })
        .collect();
    let commands = label_commands(&output);
    assert_eq!(commands.len(), 2, "{commands:?}");
    for (command, words) in commands.iter().zip(&missing) {
        assert!(command.ends_with(words.as_str()), "{command}");
    }
    let _ = fs::remove_dir_all(&state);
}

/// `test_a_secco_non_chiama_la_porta_di_scrittura_e_elenca_le_scritture`, `test_la_skill_non_si_tocca_e_si_segnala_il_comando`
/// and `test_le_voci_manuali_si_stampano_e_basta`, in text: a dry run prints each write it would make with its command
/// line, as the prototype recorded them, then each step left to the user, the skill's included, and nothing else.
#[test]
fn apply_in_text_says_each_write_then_what_is_left_by_hand() {
    let case = Case::named("init-apply-dry-run");
    let recorded = match case.recorded() {
        Recorded::Json(python) => python,
        Recorded::Text(_) => panic!("the case is recorded in JSON"),
    };
    let args = apply_args(&["--destination", "out.json", "--dry-run"]);
    let (output, state) = run_with(
        "native-apply-text",
        &args,
        &responses_of("init-apply-dry-run"),
        |_| Vec::new(),
    );
    let stdout = lf(&String::from_utf8_lossy(&output.stdout));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(stderr.trim().is_empty(), "{stderr}");
    let expected: Vec<String> = recorded["scritture"]
        .as_array()
        .unwrap()
        .iter()
        .map(|write| {
            format!(
                "sarebbe scritto: {}\n    {}",
                write["voce"].as_str().unwrap(),
                write["comando"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(expected.len(), 4);
    let skill = format!("skill:{PROTOTYPE_NAME}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines.len(),
        10,
        "four writes of two lines, two steps: {stdout}"
    );
    let (writes, by_hand) = lines.split_at(8);
    assert_eq!(writes.join("\n"), expected.join("\n"));
    assert!(
        by_hand[0].starts_with(&format!("da fare a mano ({skill}): ")),
        "{stdout}"
    );
    let manual = recorded["voci"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["voce"] == "manuale:viste-del-project")
        .unwrap();
    assert_eq!(
        by_hand[1],
        format!(
            "da fare a mano (manuale:viste-del-project): {}",
            manual["dettaglio"].as_str().unwrap()
        )
    );
    assert!(writes_of_run(&state).is_empty(), "a dry run");
    assert!(!state.join("out.json").exists(), "nor the file");
    let _ = fs::remove_dir_all(&state);
}

/// `test_destinazione_diversa_senza_sovrascrivi_esce_con_3`: on a complete tracker, a destination that says something
/// else stays as it is without `--overwrite`, and `apply` exits with 3.
#[test]
fn apply_leaves_a_different_file_without_overwrite_and_exits_3() {
    let args = apply_args(&["--destination", "out.json", "--json"]);
    let (output, state) = run_with(
        "native-apply-different",
        &args,
        &responses_of("init-apply-complete"),
        |state| {
            fs::write(state.join("out.json"), "{}\n").unwrap();
            Vec::new()
        },
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(!stderr.trim().is_empty(), "the refusal is said");
    let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        (
            &printed["writes"],
            &printed["config"]["outcome"],
            &printed["exit_code"]
        ),
        (&json!([]), &json!("different"), &json!(3))
    );
    assert_eq!(fs::read_to_string(state.join("out.json")).unwrap(), "{}\n");
    let _ = fs::remove_dir_all(&state);
}

/// V18 and T22 for the writes of `apply`: the core's environment holds tokens, a foreign host, a browser, a pager and
/// debugging, and none of them reaches `gh` on any call, the writes included, REST and GraphQL: each gets github.com
/// and no prompt. The fake `gh` keeps no state, so after the writes the plan computed again still lacks them, and
/// `apply` ends with 4.
#[test]
fn the_writes_of_apply_reach_gh_without_the_secrets_around_the_core() {
    let canaries = [
        ("GH_TOKEN", "canary-gh"),
        ("GITHUB_TOKEN", "canary-github"),
        ("GH_ENTERPRISE_TOKEN", "canary-enterprise"),
        ("GH_HOST", "evil.example"),
        ("GH_BROWSER", "canary-browser"),
        ("GH_EDITOR", "canary-editor"),
        ("GH_PAGER", "canary-pager"),
        ("GH_DEBUG", "api"),
        ("GH_PATH", "canary-path"),
    ];
    let responses = responses_changed("init-apply-dry-run", |responses| {
        responses["rest"]["POST repos/example/tracker/labels"] = json!({"body": {}});
        responses["mutations"] = json!({
            "updateProjectV2Field": {"updateProjectV2Field": {"projectV2Field": {"id": "FIELD_FIXTURE"}}},
            "createProjectV2Field": {"createProjectV2Field": {"projectV2Field": {"id": "FIELD_NEW"}}}
        });
        let mut names: Vec<&str> = canaries.iter().map(|(name, _)| *name).collect();
        names.push("GH_PROMPT_DISABLED");
        responses["seen_env"] = json!(names);
    });
    let args = apply_args(&["--destination", "out.json", "--json"]);
    let (output, state) = run_with("native-apply-environment", &args, &responses, |_| {
        canaries
            .iter()
            .map(|(name, value)| ((*name).to_owned(), OsString::from(value)))
            .collect()
    });
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(4), "{stderr}");
    let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
    let items: Vec<&str> = printed["writes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|write| write["item"].as_str().unwrap())
        .collect();
    assert_eq!(
        items,
        [
            "etichetta:parcheggiato",
            "etichetta:sessione",
            "status",
            "progetto"
        ]
    );
    assert_eq!(writes_of_run(&state).len(), 4, "made, through the fake");
    let seen: Vec<Value> = fs::read_to_string(state.join("fake-gh").join("seen-env.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let posts = seen
        .iter()
        .filter(|call| call["args"][1] == "-X" && call["args"][2] == "POST")
        .count();
    let queries = seen
        .iter()
        .filter(|call| call["args"][1] == "graphql")
        .count();
    assert_eq!(posts, 2, "{seen:?}");
    assert!(
        queries >= 4,
        "two reads of the Projects and two mutations: {seen:?}"
    );
    for call in &seen {
        let env = &call["env"];
        for name in [
            "GH_TOKEN",
            "GITHUB_TOKEN",
            "GH_ENTERPRISE_TOKEN",
            "GH_BROWSER",
            "GH_EDITOR",
            "GH_DEBUG",
            "GH_PATH",
        ] {
            assert_eq!(env[name], Value::Null, "{name} reached gh: {call}");
        }
        assert_eq!(env["GH_HOST"], json!("github.com"), "{call}");
        assert_eq!(env["GH_PROMPT_DISABLED"], json!("1"), "{call}");
        assert_ne!(env["GH_PAGER"], json!("canary-pager"), "{call}");
    }
    let _ = fs::remove_dir_all(&state);
}

/// The plan of `init-plan-ready`, natively, with `prepare` run on the state folder first.
fn ready_plan(label: &str, prepare: impl FnOnce(&Path)) -> Value {
    let case = Case::named("init-plan-ready");
    let run = run_case_on_dossier(label, &case, |state| {
        prepare(state);
        native_env(state)
    });
    assert_eq!(run.exit, Some(0), "{}", run.stderr);
    let plan = native_json(&run).unwrap();
    let _ = fs::remove_dir_all(&run.state);
    plan
}

fn item<'a>(plan: &'a Value, name: &str) -> &'a Value {
    plan["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["item"] == name)
        .unwrap_or_else(|| panic!("no item {name}: {plan}"))
}

/// The agents' copy of the skill in the home of a run, the state folder.
fn copy_of(state: &Path, agent: &str) -> PathBuf {
    state
        .join(format!(".{agent}"))
        .join("skills")
        .join(PROTOTYPE_NAME)
}

/// Every file under `folder`, by its path relative to it with `/`, and its bytes; the installation's record too.
fn tree(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let relative: Vec<String> = path
                    .strip_prefix(root)
                    .unwrap()
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect();
                out.insert(relative.join("/"), fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    if folder.is_dir() {
        walk(folder, folder, &mut out);
    }
    out
}

/// The workspace's skill, the source the binary carries, as the core reads a skill.
fn source_skill() -> Skill {
    let folder = regia_conformance::workspace_root()
        .join("skills")
        .join(PROTOTYPE_NAME);
    Skill {
        name: PROTOTYPE_NAME.to_owned(),
        files: tree(&folder),
    }
}

/// `init plan` on the recorded tracker, with `extra` after its arguments, in `state`; the plan's item of the skill.
fn skill_item_in(state: &Path, extra: &[&str]) -> Value {
    let args: Vec<&str> = [
        "init",
        "plan",
        "--owner",
        "example",
        "--repo",
        "tracker",
        "--project-title",
        "Fixture",
        "--json",
    ]
    .into_iter()
    .chain(extra.iter().copied())
    .collect();
    let output = run_in(state, &args, &responses_of("init-apply-complete"), |_| {
        Vec::new()
    });
    assert_eq!(output.status.code(), Some(0));
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    item(&plan, &format!("skill:{PROTOTYPE_NAME}")).clone()
}

/// `init apply` for this machine on the recorded complete tracker, in `state`: no `--destination`, the state folder's
/// configuration replaced, and `extra`. Its exit, its JSON and its stderr.
fn install_in(state: &Path, extra: &[&str]) -> (Option<i32>, Value, String) {
    let args = apply_args(&[&["--overwrite", "--json"][..], extra].concat());
    let output = run_in(state, &args, &responses_of("init-apply-complete"), |_| {
        Vec::new()
    });
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let printed: Value =
        serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {stderr}"));
    (output.status.code(), printed, stderr)
}

/// `test_skill_non_installata`: no copy anywhere is missing, to install, now with `init apply`, and no desk project is
/// needed to say so.
#[test]
fn a_skill_with_no_copy_is_missing_and_to_install() {
    let plan = ready_plan("native-skill-missing", |_| {});
    let skill = item(&plan, &format!("skill:{PROTOTYPE_NAME}"));
    assert_eq!(
        (&skill["outcome"], &skill["action"]),
        (&json!("missing"), &json!("install"))
    );
    assert!(
        skill["detail"]
            .as_str()
            .unwrap()
            .ends_with(&format!("Esegui `{BIN_NAME} init apply`.")),
        "{skill}"
    );
}

/// #885, Acceptance 1: in an empty home, `apply` for this machine installs the skill in both agents' folders, the same
/// files, no placeholder left, the record last; a second run writes nothing; and the plan, with no desk project, finds
/// both copies the same, from the record, Python's cache in a copy not counted. A dry run lists the files.
#[test]
fn apply_installs_the_skill_in_an_empty_home_and_a_second_run_writes_nothing() {
    let state = prepare_state_dir("native-skill-install");
    let (exit, dry, _) = install_in(&state, &["--desk-project", "desk", "--dry-run"]);
    assert_eq!(
        (exit, &dry["skills"][0]["outcome"]),
        (Some(0), &json!("would_write"))
    );
    let listed = dry["skills"][0]["copies"][0]["write"].as_array().unwrap();
    assert_eq!(listed.len(), source_skill().files.len());
    assert!(
        !copy_of(&state, "claude").exists(),
        "a dry run writes nothing"
    );
    let (exit, printed, stderr) = install_in(&state, &["--desk-project", "desk"]);
    assert_eq!(exit, Some(0), "{stderr}");
    assert_eq!(printed["skills"][0]["outcome"], "written");
    assert_eq!(printed["writes"], json!([]), "a complete tracker");
    let installed = tree(&copy_of(&state, "claude"));
    assert_eq!(installed, tree(&copy_of(&state, "agents")));
    let mut expected: Vec<String> = source_skill().files.into_keys().collect();
    expected.push(SKILL_RECORD.to_owned());
    expected.sort();
    assert_eq!(installed.keys().cloned().collect::<Vec<_>>(), expected);
    for (path, bytes) in &installed {
        assert!(
            !bytes.windows(2).any(|pair| pair == b"{{" || pair == b"}}"),
            "{path}"
        );
    }
    let text = String::from_utf8(installed["SKILL.md"].clone()).unwrap();
    assert!(text.contains("example/tracker"), "the tracker's repo");
    let (exit, again, _) = install_in(&state, &["--desk-project", "desk"]);
    assert_eq!(
        (exit, &again["skills"][0]["outcome"]),
        (Some(0), &json!("same"))
    );
    assert_eq!(
        tree(&copy_of(&state, "claude")),
        installed,
        "nothing written"
    );
    let cache = copy_of(&state, "claude").join("__pycache__");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("x.pyc"), b"\0").unwrap();
    let skill = skill_item_in(&state, &[]);
    assert_eq!(
        (&skill["outcome"], &skill["detail"]),
        (
            &json!("present"),
            &json!("copie uguali in ~/.claude/skills e ~/.agents/skills")
        )
    );
    let _ = fs::remove_dir_all(&state);
}

/// #885, Acceptance 1: without a desk project, with no copy to take it from, the skill cannot be rendered, and `apply`
/// for this machine writes nothing at all, the tracker's writes included: 4, with the option that gives the value.
#[test]
fn without_a_desk_project_apply_writes_nothing_at_all() {
    let args = apply_args(&["--overwrite", "--json"]);
    let (output, state) = run_with(
        "native-skill-no-desk",
        &args,
        &responses_of("init-apply-dry-run"),
        |_| Vec::new(),
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("nessun valore per {{DESK_PROJECT}}") && stderr.contains("--desk-project"),
        "{stderr}"
    );
    assert!(writes_of_run(&state).is_empty(), "no write to the tracker");
    assert!(!state.join(".claude").exists() && !state.join(".agents").exists());
    assert_eq!(
        fs::read(state.join("tracker.json")).unwrap(),
        fs::read(fixtures_dir().join("tracker.json")).unwrap(),
        "nor the configuration"
    );
    let _ = fs::remove_dir_all(&state);
}

/// #885, Acceptance 3: a copy changed by hand and a file the installation did not write stay byte for byte without
/// `--overwrite-skills`, and so does the other copy: 3, the refusal on stderr, and the plan says why. With the option
/// both copies become the render, the file more removed.
#[test]
fn a_copy_changed_by_hand_or_a_file_more_stays_without_the_option() {
    let state = prepare_state_dir("native-skill-kept");
    assert_eq!(install_in(&state, &["--desk-project", "desk"]).0, Some(0));
    let (claude, agents) = (copy_of(&state, "claude"), copy_of(&state, "agents"));
    let render = tree(&claude);
    fs::write(agents.join("SKILL.md"), "mine\n").unwrap();
    fs::write(claude.join("notes.md"), "keep\n").unwrap();
    let before = (tree(&claude), tree(&agents));
    let (exit, printed, stderr) = install_in(&state, &[]);
    assert_eq!(exit, Some(3), "{stderr}");
    assert!(stderr.contains("--overwrite-skills"), "{stderr}");
    assert_eq!(printed["skills"][0]["outcome"], "different");
    assert_eq!(
        printed["skills"][0]["copies"][0]["remove"],
        json!(["notes.md"])
    );
    assert_eq!((tree(&claude), tree(&agents)), before, "nothing written");
    let skill = skill_item_in(&state, &[]);
    let detail = skill["detail"].as_str().unwrap();
    assert_eq!(
        (&skill["outcome"], &skill["action"]),
        (&json!("different"), &json!("manual"))
    );
    assert!(
        detail.contains("cambiata dopo l'installazione") && detail.contains("--overwrite-skills"),
        "{detail}"
    );
    let (exit, _, stderr) = install_in(&state, &["--overwrite-skills"]);
    assert_eq!(exit, Some(0), "{stderr}");
    assert_eq!((tree(&claude), tree(&agents)), (render.clone(), render));
    let _ = fs::remove_dir_all(&state);
}

/// #885, Acceptance 4: a skill an older binary installed, its own and untouched, with a file the new skill no longer
/// has: the plan says the copies are of another version and to install, and `apply` replaces them without the option,
/// the desk project taken from their record.
#[test]
fn an_older_skill_is_signalled_by_the_plan_and_replaced() {
    let state = prepare_state_dir("native-skill-older");
    let mut older = source_skill();
    older
        .files
        .insert("references/retired.md".into(), b"retired\n".to_vec());
    older
        .files
        .insert("SKILL.md".into(), b"an older skill\n".to_vec());
    let values = SkillValues {
        regia_home: Some(state.join("system").display().to_string()),
        home: Some(state.display().to_string()),
        tracker_repo: Some("example/tracker".into()),
        desk_project: Some("desk".into()),
    };
    let destinations = [copy_of(&state, "claude"), copy_of(&state, "agents")];
    let check = check_skill(&older, &values, &destinations, std::path::MAIN_SEPARATOR).unwrap();
    for change in check.changes(false) {
        install_copy(&check, &change).unwrap();
    }
    let skill = skill_item_in(&state, &[]);
    assert_eq!(
        (&skill["outcome"], &skill["action"]),
        (&json!("different"), &json!("install"))
    );
    assert!(
        skill["detail"]
            .as_str()
            .unwrap()
            .contains("di un'altra versione"),
        "{skill}"
    );
    let (exit, printed, stderr) = install_in(&state, &[]);
    assert_eq!(exit, Some(0), "{stderr}");
    assert_eq!(printed["skills"][0]["outcome"], "written");
    assert_eq!(
        printed["skills"][0]["copies"][1]["remove"],
        json!(["references/retired.md"])
    );
    assert!(
        !destinations[0]
            .join("references")
            .join("retired.md")
            .exists()
    );
    assert_eq!(skill_item_in(&state, &[])["outcome"], "present");
    let _ = fs::remove_dir_all(&state);
}

/// #885, Acceptance 5, the cause of #814/V7: the plan compares a copy with the skill rendered with this machine's
/// values, as the prototype does (`_resa` of `tools/inizializza.py`), not with the source's bytes, as the port did. A
/// copy of the raw source in both homes, its placeholders unfilled, is not the installed skill, and the copy `apply`
/// writes is.
#[test]
fn a_raw_copy_of_the_source_is_not_the_installed_skill() {
    let state = prepare_state_dir("native-skill-raw");
    let source = regia_conformance::workspace_root()
        .join("skills")
        .join(PROTOTYPE_NAME);
    for agent in ["claude", "agents"] {
        copy_folder(&source, &copy_of(&state, agent));
    }
    let skill = skill_item_in(&state, &["--desk-project", "desk"]);
    assert_eq!(skill["outcome"], "different", "{skill}");
    assert!(
        skill["detail"]
            .as_str()
            .unwrap()
            .contains("non installata da"),
        "{skill}"
    );
    let (exit, _, stderr) = install_in(&state, &["--desk-project", "desk", "--overwrite-skills"]);
    assert_eq!(exit, Some(0), "{stderr}");
    assert_eq!(skill_item_in(&state, &[])["outcome"], "present");
    let _ = fs::remove_dir_all(&state);
}

/// `test_gh_assente`, of the plan and of `applica`: without `gh` there is no plan: exit 1, nothing on stdout, for
/// `plan`, `derive` and `apply`.
#[test]
fn without_gh_there_is_no_plan() {
    for args in [
        &["init", "plan", "--json"][..],
        &["init", "derive", "--destination", "out.json"],
        &["init"],
        &["init", "apply", "--destination", "out.json"],
        &["init", "apply", "--dry-run", "--json"],
    ] {
        let (output, state) = run_with("native-no-gh", args, &json!({}), |state| {
            vec![(Program::Gh.env_name(), state.join("no-such-gh").into())]
        });
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {stderr}");
        assert!(
            output.stdout.is_empty() && stderr.contains("cannot be computed"),
            "{args:?}: {stderr}"
        );
        assert!(!state.join("out.json").exists());
    }
}

/// A wrong argument exits 2, as argparse exits in the prototype's `init`, before any call to `gh`; so does a value
/// that is no owner or repo of GitHub, which the prototype would pass to `gh` (a declared divergence).
#[test]
fn a_wrong_argument_exits_2_before_any_call() {
    let cases: [&[&str]; 8] = [
        &["init", "plan", "--bogus"],
        &["init", "--owner", "x"],
        &["init", "derive", "--overwrite=yes"],
        &["init", "plan", "--owner=-x"],
        &["init", "plan", "--repo", "a b"],
        &["init", "derive", "--destination"],
        &["init", "apply", "--dry-run=yes"],
        &["init", "apply", "--repo", "a b"],
    ];
    for args in cases {
        let (output, state) = run_with("native-wrong-argument", args, &json!({}), |_| Vec::new());
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(gh_calls(&state, "fake-gh/calls.log").is_empty(), "{args:?}");
    }
    let (output, _) = run_with(
        "native-help",
        &["init", "plan", "--help"],
        &json!({}),
        |_| Vec::new(),
    );
    assert_eq!(output.status.code(), Some(0));
}

/// The responses of a case, for a run of other arguments.
fn responses_of(name: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(Case::named(name).responses_path()).unwrap()).unwrap()
}

/// `test_destinazione_default_nella_cartella_di_runtime`: without `--destination` the file is the state folder's
/// local configuration. The folder already holds the synthetic one, which says otherwise: exit 3 and the file stays;
/// with `--overwrite` it becomes the derived one, byte for byte.
#[test]
fn without_a_destination_the_file_is_the_state_folder_s() {
    let responses = responses_of("init-derive-written");
    let args = [
        "init",
        "derive",
        "--owner",
        "example",
        "--repo",
        "tracker",
        "--project-title",
        "Fixture",
        "--json",
    ];
    let (output, state) = run_with("native-default-destination", &args, &responses, |_| {
        Vec::new()
    });
    let local = state.join("tracker.json");
    let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        (
            output.status.code(),
            &printed["outcome"],
            &printed["exit_code"]
        ),
        (Some(3), &json!("different"), &json!(3))
    );
    assert_eq!(printed["destination"], json!(local.display().to_string()));
    assert_eq!(
        fs::read(&local).unwrap(),
        fs::read(fixtures_dir().join("tracker.json")).unwrap(),
        "the file stays"
    );

    let overwrite: Vec<&str> = args.iter().copied().chain(["--overwrite"]).collect();
    let (output, state) = run_with(
        "native-default-destination-overwrite",
        &overwrite,
        &responses,
        |_| Vec::new(),
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let golden = Case::named("init-derive-written").written().unwrap();
    assert_eq!(
        fs::read_to_string(state.join("tracker.json")).unwrap(),
        golden["tracker.json"].as_str().unwrap()
    );
}

/// `test_init_senza_argomenti_e_piano` and `test_json_senza_argomenti_e_piano_json`: `init` alone is the plan with
/// the prototype's defaults, in text and in JSON; `test_json_va_in_coda_agli_argomenti`: `--json` goes anywhere.
#[test]
fn init_alone_is_the_plan() {
    let responses = responses_of("init-unauthenticated");
    let run = |label: &str, args: &[&str]| {
        let (output, state) = run_with(label, args, &responses, |_| Vec::new());
        let _ = fs::remove_dir_all(state);
        output
    };
    let alone = run("native-alone-json", &["init", "--json"]);
    let plan = run("native-alone-plan-json", &["init", "plan", "--json"]);
    assert_eq!(
        (alone.status.code(), &alone.stdout),
        (Some(0), &plan.stdout)
    );
    let repo = default_repo();
    let first = run(
        "native-alone-json-first",
        &["init", "plan", "--json", "--repo", &repo],
    );
    assert_eq!(first.stdout, plan.stdout);
    let text = run("native-alone-text", &["init"]);
    let plan_text = run("native-alone-plan-text", &["init", "plan"]);
    assert_eq!(
        (text.status.code(), &text.stdout),
        (Some(0), &plan_text.stdout)
    );
    let header = format!(
        "piano di init: ?/{repo}, Project «{}»\n",
        default_project_title()
    );
    assert!(
        String::from_utf8_lossy(&text.stdout).starts_with(&header),
        "{}",
        String::from_utf8_lossy(&text.stdout)
    );
}

/// `test_init_parte_senza_configurazione`: the plan needs no configuration, local or of a dossier, and writes none.
#[test]
fn the_plan_runs_without_any_configuration() {
    let responses = responses_of("init-plan-ready");
    let args = [
        "init",
        "plan",
        "--owner",
        "example",
        "--repo",
        "tracker",
        "--project-title",
        "Fixture",
        "--json",
    ];
    let (output, state) = run_with("native-no-config", &args, &responses, |state| {
        fs::remove_file(state.join("tracker.json")).unwrap();
        Vec::new()
    });
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !state.join("tracker.json").exists(),
        "the plan writes nothing"
    );
}

/// An answer about the user that does not read is an error of the item `gh`, and the tracker is not checked. The
/// prototype's detail ends with the text of its Python exception, the product's with its own (a declared divergence).
#[test]
fn an_unreadable_user_is_an_error_of_gh() {
    let mut responses = responses_of("init-plan-ready");
    responses["rest"]["GET user"] =
        json!({"headers": {"X-Oauth-Scopes": "project, repo"}, "body": {"name": "no login"}});
    let args = [
        "init",
        "plan",
        "--owner",
        "example",
        "--repo",
        "tracker",
        "--project-title",
        "Fixture",
        "--json",
    ];
    let (output, _) = run_with("native-unreadable-user", &args, &responses, |_| Vec::new());
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    let gh = item(&plan, "gh");
    assert_eq!(
        (&gh["outcome"], &gh["action"], &plan["ready"]),
        (&json!("error"), &json!("manual"), &json!(false))
    );
    assert!(
        gh["detail"]
            .as_str()
            .unwrap()
            .starts_with("risposta di `gh api user` illeggibile: "),
        "{gh}"
    );
    assert_eq!(
        item(&plan, "repo")["detail"],
        "non verificabile: gh non è autenticato"
    );
}

/// The copy of the prototype in `REGIA_HOME`.
fn prototype() -> PathBuf {
    let home = std::env::var_os(prototype_env_var("HOME"))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let home = home.unwrap_or_else(|| {
        panic!(
            "set {} to a copy of the prototype",
            prototype_env_var("HOME")
        )
    });
    assert!(
        home.join("tools").join("regia.py").is_file(),
        "no tools/regia.py in {}",
        home.display()
    );
    assert!(
        home.join("skills").is_dir(),
        "no skills/ in {}: the plan compares them",
        home.display()
    );
    home
}

/// `regia.py` of the copy at the fixtures' instant on `argv`, as `record` starts it, in `dir` with `responses`; the
/// fake `gh` logs its calls in `python-calls.log`. The variables of `extra` go last.
fn prototype_run(
    home: &Path,
    argv: &[String],
    responses: &Path,
    dir: &Path,
    extra: &[(String, OsString)],
) -> (Option<i32>, String, String) {
    let interpreter = Pin::resolve(Program::Python).expect("a Python interpreter");
    let mut full: Vec<String> = python::FLAGS.map(str::to_owned).to_vec();
    let script = home.join("tools").join("regia.py").display().to_string();
    full.extend([
        fixed_now_driver().display().to_string(),
        script,
        FIXTURE_NOW.to_owned(),
    ]);
    full.extend(argv.iter().cloned());
    let launch = regia_exec::harness::program(&interpreter, &full, home).limits(PROTOTYPE_LIMITS);
    let mut launch =
        fixture_for_python(launch, responses, dir).env(&log_var(), dir.join("python-calls.log"));
    for (name, value) in extra {
        launch = launch.env(name, value);
    }
    let output = launch.run().expect("run the prototype");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The native engine on the copy's own skills: the facade would find the prototype there, so the engine is forced.
fn on_the_copy(home: &Path) -> Vec<(String, OsString)> {
    vec![
        (env_var("LANG"), "it".into()),
        (prototype_env_var("HOME"), home.into()),
        (env_var("ENGINE"), "rust".into()),
    ]
}

/// The calls: the prototype, run on each case, calls `gh` as the product does, reads all, in the same order; both
/// print the same, on the copy's skills; and both leave the same files.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_prototype_calls_gh_and_writes_as_the_product_does_on_each_case() {
    let home = prototype();
    for case in cases() {
        let dir = prepare_case_state(&format!("python-calls-{}", case.name), &case);
        let argv = case.spec.python.clone().expect("a case of the facade");
        let dossier = case
            .spec
            .dossier
            .as_ref()
            .map(|spec| prepare_dossier(&dir, spec));
        let argv = dossier
            .as_ref()
            .map_or_else(|| argv.clone(), |dossier| place_args(&argv, dossier));
        let (exit, stdout, stderr) = prototype_run(&home, &argv, &case.responses_path(), &dir, &[]);
        assert_eq!(
            exit,
            Some(i32::from(case.spec.exit)),
            "{}: {stderr}",
            case.name
        );
        let rust = run_case_on_dossier(&format!("native-calls-{}", case.name), &case, |_| {
            on_the_copy(&home)
        });
        assert_eq!(
            gh_calls(&rust.state, "fake-gh/calls.log"),
            gh_calls(&dir, "python-calls.log"),
            "{}: the calls",
            case.name
        );
        match case.recorded() {
            Recorded::Json(_) => {
                let python: Value = serde_json::from_str(&stdout)
                    .unwrap_or_else(|error| panic!("{}: {error}", case.name));
                let python = dossier
                    .as_ref()
                    .map_or_else(|| python.clone(), |dossier| unplace_json(&python, dossier));
                let diff = json_diff(
                    &without_declared(native_json(&rust).unwrap()),
                    &declared_json(&translate_python(&case.command_name(), &python).unwrap()),
                );
                assert_eq!(diff, Vec::<String>::new(), "{}: the output", case.name);
            }
            Recorded::Text(_) => assert_eq!(
                lf(&String::from_utf8_lossy(&rust.stdout)),
                declared(&lf(&stdout)),
                "{}: the text",
                case.name
            ),
        }
        if !case.spec.written.is_empty() {
            let python = written_files(dossier.as_ref().unwrap(), &case.spec.written);
            let native = written_files(rust.dossier.as_ref().unwrap(), &case.spec.written);
            assert_eq!(native, python, "{}: the written files", case.name);
        }
    }
}

/// The prototype's installer, `tools/install_skills.py` of `repo`, on `args`, in `dir`, the home and the state moved
/// there too. It always gets `--home` or `--destinazione`: without them it would remove and write the user's own
/// folders.
fn prototype_installer(repo: &Path, args: &[&str], dir: &Path) {
    assert!(
        args.iter()
            .any(|arg| *arg == "--home" || *arg == "--destinazione"),
        "the installer needs a home or a destination of the test's: {args:?}"
    );
    let interpreter = Pin::resolve(Program::Python).expect("a Python interpreter");
    let mut full: Vec<String> = python::FLAGS.map(str::to_owned).to_vec();
    full.push(
        repo.join("tools")
            .join("install_skills.py")
            .display()
            .to_string(),
    );
    full.extend(args.iter().map(|arg| (*arg).to_owned()));
    let launch = regia_exec::harness::program(&interpreter, &full, dir).limits(PROTOTYPE_LIMITS);
    let output = regia_conformance::own_folders(launch, dir)
        .without(&prototype_env_var("HOME"))
        .run()
        .expect("run the installer");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A scratch repo for the prototype's installer: its `tools/install_skills.py`, from `prototype`, and the skill
/// `files` under `skills/<name>`.
fn installer_repo(prototype: &Path, root: &Path, name: &str, files: &BTreeMap<String, Vec<u8>>) {
    fs::create_dir_all(root.join("tools")).unwrap();
    fs::copy(
        prototype.join("tools").join("install_skills.py"),
        root.join("tools").join("install_skills.py"),
    )
    .unwrap();
    for (path, bytes) in files {
        let file = root.join("skills").join(name).join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
}

fn without_record(mut files: BTreeMap<String, Vec<u8>>) -> BTreeMap<String, Vec<u8>> {
    files.remove(SKILL_RECORD);
    files
}

/// #885, Acceptance 2, the outside judge: on the same source and the same values, the files `init apply` installs are
/// the prototype installer's, byte for byte, for the two placeholders both have. Its CLI runs on a scratch repo with
/// the product's skill, the tracker's repo and the desk project written in, the two placeholders it does not know.
/// Then a skill of the test's with what the product's skill has not (`{{HOME}}`, CRLF, a file that is not markdown, a
/// part of a path that stops at `<`) goes through its CLI and through the core's render, the binary's code.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_installed_skill_is_the_prototype_installer_s_byte_for_byte() {
    let home = prototype();
    let state = prepare_state_dir("judge-skill");
    let regia_home = state.join("system").display().to_string();
    let (exit, _, stderr) = install_in(&state, &["--desk-project", "desk"]);
    assert_eq!(exit, Some(0), "{stderr}");
    let filled: BTreeMap<String, Vec<u8>> = source_skill()
        .files
        .into_iter()
        .map(|(path, bytes)| {
            let text = String::from_utf8(bytes).unwrap();
            let text = text
                .replace("{{TRACKER_REPO}}", "example/tracker")
                .replace("{{DESK_PROJECT}}", "desk");
            (path, text.into_bytes())
        })
        .collect();
    let scratch = state.join("judge-repo");
    installer_repo(&home, &scratch, PROTOTYPE_NAME, &filled);
    let python_home = state.join("python-home").display().to_string();
    prototype_installer(
        &scratch,
        &["--home", &python_home, "--regia-home", &regia_home],
        &state,
    );
    for agent in ["claude", "agents"] {
        let product = without_record(tree(&copy_of(&state, agent)));
        let python = tree(&copy_of(Path::new(&python_home), agent));
        assert_eq!(product.len(), source_skill().files.len());
        assert!(product == python, "{agent}: the files differ");
    }
    let probe: BTreeMap<String, Vec<u8>> = [
        (
            "SKILL.md",
            &b"home {{HOME}}/notes/<X>-<y>`\r\nsystem `{{REGIA_HOME}}\\tools/a.py`\r\n"[..],
        ),
        ("refs/b.md", b"({{REGIA_HOME}}) and \"{{HOME}}/q r\"\n"),
        ("data.bin", b"\0{{HOME}}\xff"),
    ]
    .into_iter()
    .map(|(path, bytes)| (path.to_owned(), bytes.to_vec()))
    .collect();
    let probe_repo = state.join("probe-repo");
    installer_repo(&home, &probe_repo, "probe", &probe);
    let destination = state.join("probe-out");
    let probe_home = state.join("probe-home").display().to_string();
    prototype_installer(
        &probe_repo,
        &[
            "--destinazione",
            &destination.display().to_string(),
            "--regia-home",
            "R:\\sys",
            "--home",
            &probe_home,
        ],
        &state,
    );
    let skill = Skill {
        name: "probe".into(),
        files: probe,
    };
    let values = SkillValues {
        regia_home: Some("R:\\sys".into()),
        home: Some(probe_home),
        ..SkillValues::default()
    };
    let rendered = render(&skill, &values, std::path::MAIN_SEPARATOR).unwrap();
    assert_eq!(rendered, tree(&destination.join("probe")));
    let _ = fs::remove_dir_all(&state);
}

/// #885, Acceptance 3: the way back to the Italian skill. After `init apply`, the prototype's installer, with the test's
/// home, puts the copy's Italian skill in place of the English one, its record gone with the rest; the product then
/// finds copies it did not install, keeps them without the option, with 3, and puts its own back with it.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_italian_skill_comes_back_with_the_prototype_s_installer() {
    let home = prototype();
    let state = prepare_state_dir("return-italian");
    let regia_home = home.display().to_string();
    let state_text = state.display().to_string();
    assert_eq!(install_in(&state, &["--desk-project", "desk"]).0, Some(0));
    prototype_installer(
        &home,
        &["--home", &state_text, "--regia-home", &regia_home],
        &state,
    );
    let italian = tree(&copy_of(&state, "claude"));
    let reference = state.join("italian-reference");
    prototype_installer(
        &home,
        &[
            "--destinazione",
            &reference.display().to_string(),
            "--regia-home",
            &regia_home,
            "--home",
            &state_text,
        ],
        &state,
    );
    assert!(
        italian == tree(&reference.join(PROTOTYPE_NAME)),
        "the prototype's own render"
    );
    assert!(!italian.contains_key(SKILL_RECORD));
    assert_eq!(tree(&copy_of(&state, "agents")), italian);
    let skill = skill_item_in(&state, &["--desk-project", "desk"]);
    assert_eq!(
        (&skill["outcome"], &skill["action"]),
        (&json!("different"), &json!("manual"))
    );
    assert!(
        skill["detail"]
            .as_str()
            .unwrap()
            .contains("non installata da"),
        "{skill}"
    );
    let (exit, _, stderr) = install_in(&state, &["--desk-project", "desk"]);
    assert_eq!(exit, Some(3), "{stderr}");
    assert!(tree(&copy_of(&state, "claude")) == italian, "kept");
    let (exit, _, stderr) = install_in(&state, &["--desk-project", "desk", "--overwrite-skills"]);
    assert_eq!(exit, Some(0), "{stderr}");
    let english = tree(&copy_of(&state, "claude"));
    assert!(english.contains_key(SKILL_RECORD) && english != italian);
    let _ = fs::remove_dir_all(&state);
}

/// The skills (#814/V7, #885): each side compares the agents' copies with its own skill rendered, the prototype the
/// copy's Italian skill with its installer's rules, the product its own: the copies each side's installer writes are
/// present, raw copies of the source and a copy in one home only are not, on both sides alike.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn both_sides_compare_the_skills_alike() {
    let home = prototype();
    let regia_home = home.display().to_string();
    let case = Case::named("init-plan-ready");
    let outcome = |plan: &Value| item(plan, &format!("skill:{PROTOTYPE_NAME}"))["outcome"].clone();
    for (label, raw, one, expected) in [
        ("installed", false, false, "present"),
        ("raw", true, false, "different"),
        ("one", false, true, "different"),
    ] {
        let dir = prepare_case_state(&format!("python-skills-{label}"), &case);
        if raw {
            for agent in ["claude", "agents"] {
                copy_folder(
                    &home.join("skills").join(PROTOTYPE_NAME),
                    &copy_of(&dir, agent),
                );
            }
        } else {
            let dir_text = dir.display().to_string();
            prototype_installer(
                &home,
                &["--home", &dir_text, "--regia-home", &regia_home],
                &dir,
            );
        }
        if one {
            fs::remove_dir_all(copy_of(&dir, "agents")).unwrap();
        }
        let (exit, stdout, stderr) = prototype_run(
            &home,
            case.spec.python.as_ref().unwrap(),
            &case.responses_path(),
            &dir,
            &[(prototype_env_var("HOME"), home.clone().into())],
        );
        assert_eq!(exit, Some(0), "{label}: {stderr}");
        let python = translate_python(
            &case.command_name(),
            &serde_json::from_str(&stdout).unwrap(),
        )
        .unwrap();
        let rust = run_case_on_dossier(&format!("native-skills-{label}"), &case, |state| {
            let source = regia_conformance::workspace_root()
                .join("skills")
                .join(PROTOTYPE_NAME);
            if raw {
                for agent in ["claude", "agents"] {
                    copy_folder(&source, &copy_of(state, agent));
                }
            } else {
                // The product's installer, the code `init apply` runs, with the values the plan will have.
                let values = SkillValues {
                    regia_home: Some(state.join("system").display().to_string()),
                    home: Some(
                        state
                            .components()
                            .collect::<PathBuf>()
                            .display()
                            .to_string(),
                    ),
                    tracker_repo: Some("example/tracker".into()),
                    desk_project: Some("desk".into()),
                };
                let destinations = [copy_of(state, "claude"), copy_of(state, "agents")];
                let check = check_skill(
                    &source_skill(),
                    &values,
                    &destinations,
                    std::path::MAIN_SEPARATOR,
                )
                .unwrap();
                for change in check.changes(false) {
                    install_copy(&check, &change).unwrap();
                }
            }
            if one {
                fs::remove_dir_all(copy_of(state, "agents")).unwrap();
            }
            native_env(state)
        });
        let rust = native_json(&rust).unwrap();
        assert_eq!(
            (outcome(&python), outcome(&rust)),
            (json!(expected), json!(expected)),
            "{label}"
        );
    }
}

fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_folder(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

/// The exits without a case: without `gh` on its path the prototype exits 1, as the product does without its `gh`;
/// on a wrong argument both exit 2.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn both_sides_exit_1_without_gh_and_2_on_a_wrong_argument() {
    let home = prototype();
    let case = Case::named("init-plan-ready");
    let dir = prepare_case_state("python-no-gh", &case);
    let empty = dir.join("no-gh-here");
    fs::create_dir_all(&empty).unwrap();
    let argv = case.spec.python.clone().unwrap();
    let (exit, stdout, stderr) = prototype_run(
        &home,
        &argv,
        &case.responses_path(),
        &dir,
        &[("PATH".to_owned(), empty.into())],
    );
    assert_eq!((exit, stdout.as_str()), (Some(1), ""), "{stderr}");
    for wrong in [
        &["init", "piano", "--bogus"][..],
        &["init", "ricava", "--sovrascrivi=x"],
    ] {
        let argv: Vec<String> = wrong.iter().map(|arg| (*arg).to_owned()).collect();
        let (exit, _, stderr) = prototype_run(&home, &argv, &case.responses_path(), &dir, &[]);
        assert_eq!(exit, Some(2), "{wrong:?}: {stderr}");
    }
}

/// [`run_in`] on a machine with no prototype: no `REGIA_HOME` at all. Its exit, its JSON and its stderr.
fn apply_without_prototype(
    state: &Path,
    extra: &[&str],
    case: &str,
) -> (Option<i32>, Value, String) {
    let file = state.join("responses.json");
    fs::write(&file, responses_of(case).to_string()).unwrap();
    let args: Vec<String> = apply_args(&[&["--overwrite", "--json"][..], extra].concat())
        .into_iter()
        .map(str::to_owned)
        .collect();
    let (launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&regia_binary(), &args, state),
        &file,
        state,
    );
    let output = launch
        .env(&env_var("LANG"), "it")
        .without(&prototype_env_var("HOME"))
        .run()
        .expect("run regia");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let printed: Value =
        serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {stderr}"));
    (output.status.code(), printed, stderr)
}

/// Without `REGIA_HOME`, `apply` for this machine no longer stops. A dry run on a tracker that
/// lacks things lists its writes and the skill's, with 0. On the complete fake tracker, in an empty home, it writes the
/// configuration and the skill, whose line of the prototype reads `none`, with 0; a second run changes nothing.
#[test]
fn without_regia_home_apply_writes_the_tracker_and_the_skill_and_a_second_run_changes_nothing() {
    let state = prepare_state_dir("native-skill-no-prototype");
    let (exit, dry, stderr) = apply_without_prototype(
        &state,
        &["--desk-project", "desk", "--dry-run"],
        "init-apply-dry-run",
    );
    assert_eq!(exit, Some(0), "{stderr}");
    assert!(!dry["writes"].as_array().unwrap().is_empty(), "{dry}");
    assert_eq!(dry["skills"][0]["outcome"], "would_write", "{dry}");
    assert!(writes_of_run(&state).is_empty(), "a dry run writes nothing");

    let state = prepare_state_dir("native-skill-no-prototype-apply");
    let (exit, printed, stderr) =
        apply_without_prototype(&state, &["--desk-project", "desk"], "init-apply-complete");
    assert_eq!(exit, Some(0), "{stderr}");
    assert_eq!(printed["skills"][0]["outcome"], "written", "{printed}");
    assert_eq!(printed["config"]["outcome"], "written", "{printed}");
    let installed = tree(&copy_of(&state, "claude"));
    assert_eq!(installed, tree(&copy_of(&state, "agents")));
    let text = String::from_utf8(installed["SKILL.md"].clone()).unwrap();
    assert!(text.contains("on this machine: none."), "no prototype");
    assert!(!text.contains("{{") && !text.contains("}}"));
    let config = fs::read(state.join("tracker.json")).unwrap();

    let (exit, again, stderr) =
        apply_without_prototype(&state, &["--desk-project", "desk"], "init-apply-complete");
    assert_eq!(exit, Some(0), "{stderr}");
    assert_eq!(
        (&again["skills"][0]["outcome"], &again["config"]["outcome"]),
        (&json!("same"), &json!("same")),
        "{again}"
    );
    assert_eq!(
        tree(&copy_of(&state, "claude")),
        installed,
        "nothing written"
    );
    assert_eq!(fs::read(state.join("tracker.json")).unwrap(), config);
    let _ = fs::remove_dir_all(&state);
}

/// A copy installed with the prototype keeps its folder when `apply` runs again without `REGIA_HOME`: the value
/// comes from the record, the copy is the same and nothing is written. The owner's machine, where the variable is often
/// not set in a shell, does not lose the prototype's folder that way.
#[test]
fn a_copy_installed_with_the_prototype_stays_the_same_without_regia_home() {
    let state = prepare_state_dir("native-skill-prototype-then-none");
    let (exit, printed, stderr) = install_in(&state, &["--desk-project", "desk"]);
    assert_eq!(exit, Some(0), "{stderr}");
    assert_eq!(printed["skills"][0]["outcome"], "written");
    let installed = tree(&copy_of(&state, "claude"));
    let system = state.join("system").display().to_string();
    let text = String::from_utf8(installed["SKILL.md"].clone()).unwrap();
    assert!(
        text.contains(&format!("on this machine: {system}.")),
        "the folder"
    );
    let (exit, again, stderr) =
        apply_without_prototype(&state, &["--desk-project", "desk"], "init-apply-complete");
    assert_eq!(exit, Some(0), "{stderr}");
    assert_eq!(again["skills"][0]["outcome"], "same", "{again}");
    assert_eq!(tree(&copy_of(&state, "claude")), installed);
    let _ = fs::remove_dir_all(&state);
}

/// `init derive` takes `--desk-project`, with the meaning it has for `init apply`: the value the plan renders the skill
/// with. On the complete fake tracker, without the prototype, it derives the configuration and says nothing against the
/// option; the skill's item is the plan's.
#[test]
fn derive_takes_the_desk_project_as_apply_does() {
    let state = prepare_state_dir("native-derive-desk");
    let file = state.join("responses.json");
    fs::write(&file, responses_of("init-apply-complete").to_string()).unwrap();
    let args: Vec<String> = [
        "init",
        "derive",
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
    let (launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&regia_binary(), &args, &state),
        &file,
        &state,
    );
    let output = launch
        .env(&env_var("LANG"), "it")
        .without(&prototype_env_var("HOME"))
        .run()
        .expect("run regia");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(printed["outcome"], "written", "{printed}");
    let skill = printed["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["item"] == format!("skill:{PROTOTYPE_NAME}"))
        .expect("the skill's item");
    assert_eq!(skill["action"], "install", "{skill}");
    let _ = fs::remove_dir_all(&state);
}
