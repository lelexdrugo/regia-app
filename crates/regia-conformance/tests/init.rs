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
use regia_core::init::{default_project_title, default_repo};
use regia_core::v1::StatusAnchor;
use regia_core::{TrackerAnchor, TrackerConfigV1, anchor_file};
use regia_exec::{Output, Pin, Program, python};
use regia_facade::PROTOTYPE_LIMITS;
use regia_identity::{PROTOTYPE_NAME, env_var, prototype_env_var};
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

/// A folder in place of the prototype's dossier, with one skill named as the prototype's and no prototype: the facade
/// finds none, so the native engine answers, and the plan has the item of that skill, as the recording has it.
fn skills_source(state: &Path) -> PathBuf {
    let root = state.join("skills-source");
    let skill = root.join("skills").join(PROTOTYPE_NAME);
    fs::create_dir_all(skill.join("references")).unwrap();
    fs::write(skill.join("SKILL.md"), "# The skill\n").unwrap();
    fs::write(skill.join("references").join("a.md"), "a\n").unwrap();
    root
}

/// The variables of a native run: Italian, the prototype's language, and the folder of [`skills_source`].
fn native_env(state: &Path) -> Vec<(String, OsString)> {
    vec![
        (env_var("LANG"), "it".into()),
        (prototype_env_var("HOME"), skills_source(state).into()),
    ]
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
    let file = state.join("responses.json");
    fs::write(&file, responses.to_string()).unwrap();
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let (mut launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&regia_binary(), &args, &state),
        &file,
        &state,
    );
    for (name, value) in native_env(&state).into_iter().chain(extra(&state)) {
        launch = launch.env(&name, value);
    }
    (launch.run().expect("run regia"), state)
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
                        json_diff(&rust, &translated)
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
    let args = apply_args(&["--overwrite", "--json"]);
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

    let args = apply_args(&["--overwrite", "--dry-run", "--json"]);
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
        for label in labels {
            assert_eq!(
                (&label["outcome"], &label["action"]),
                (&json!("present"), &json!("none")),
                "{label}"
            );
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

/// The skill of [`skills_source`] copied into the agents' folders of the home, the state folder, by `which`.
fn copy_skill(state: &Path, which: &[&str]) {
    let source = skills_source(state).join("skills").join(PROTOTYPE_NAME);
    for agent in which {
        let target = state
            .join(format!(".{agent}"))
            .join("skills")
            .join(PROTOTYPE_NAME);
        fs::create_dir_all(target.join("references")).unwrap();
        for file in ["SKILL.md", "references/a.md"] {
            fs::copy(source.join(file), target.join(file)).unwrap();
        }
    }
}

/// `test_tutto_presente` and `test_cache_python_non_conta`: copies equal to the skill are present, and Python's cache
/// in a copy does not count.
#[test]
fn a_skill_copied_the_same_in_both_homes_is_present() {
    let plan = ready_plan("native-skill-same", |state| {
        copy_skill(state, &["claude", "agents"]);
        let cache = state
            .join(".claude")
            .join("skills")
            .join(PROTOTYPE_NAME)
            .join("__pycache__");
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("x.pyc"), b"\0").unwrap();
    });
    let skill = item(&plan, &format!("skill:{PROTOTYPE_NAME}"));
    assert_eq!(
        (&skill["outcome"], &skill["action"]),
        (&json!("present"), &json!("none"))
    );
    assert_eq!(
        skill["detail"],
        "copie uguali in ~/.claude/skills e ~/.agents/skills"
    );
}

/// `test_skill_non_installata`: no copy anywhere is missing, to install with the prototype's command.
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
            .contains("python tools/install_skills.py"),
        "{skill}"
    );
}

/// `test_skill_diversa` and `test_skill_installata_solo_in_una_cartella_e_diversa`: a copy that differs, or a copy in
/// one home only, is different.
#[test]
fn a_skill_whose_copies_differ_is_different() {
    let plan = ready_plan("native-skill-different", |state| {
        copy_skill(state, &["claude", "agents"]);
        fs::write(
            state
                .join(".agents")
                .join("skills")
                .join(PROTOTYPE_NAME)
                .join("references")
                .join("a.md"),
            "old\n",
        )
        .unwrap();
    });
    let skill = item(&plan, &format!("skill:{PROTOTYPE_NAME}"));
    assert_eq!(
        (&skill["outcome"], &skill["action"]),
        (&json!("different"), &json!("install"))
    );
    let detail = skill["detail"].as_str().unwrap();
    assert!(
        detail.contains(&format!("~/.agents/skills/{PROTOTYPE_NAME}: diversa"))
            && detail.contains("~/.claude/skills"),
        "{detail}"
    );

    let plan = ready_plan("native-skill-one-home", |state| {
        copy_skill(state, &["claude"])
    });
    assert_eq!(
        item(&plan, &format!("skill:{PROTOTYPE_NAME}"))["outcome"],
        "different"
    );
}

/// Without a dossier there is no skill to compare: one item says so, as an error of this machine, and the tracker is
/// still ready.
#[test]
fn without_a_folder_of_skills_one_item_says_so() {
    let case = Case::named("init-plan-ready");
    let run = run_case_on_dossier("native-skill-no-folder", &case, |_| {
        vec![(env_var("LANG"), "it".into())]
    });
    let plan = native_json(&run).unwrap();
    let skill = item(&plan, "skill");
    assert_eq!(
        (&skill["scope"], &skill["outcome"], &skill["action"]),
        (&json!("local"), &json!("error"), &json!("manual"))
    );
    assert_eq!(plan["ready"], true);
}

/// The prototype's `nessuna skill in <folder>`: a dossier whose `skills/` holds no folder with a `SKILL.md` gives one
/// item that names the folder.
#[test]
fn a_folder_without_a_skill_is_named_in_its_item() {
    let case = Case::named("init-plan-ready");
    let run = run_case_on_dossier("native-skill-empty-folder", &case, |state| {
        let root = state.join("dossier-without-skills");
        fs::create_dir_all(root.join("skills").join("not-a-skill")).unwrap();
        vec![
            (env_var("LANG"), "it".into()),
            (prototype_env_var("HOME"), root.into()),
        ]
    });
    let plan = native_json(&run).unwrap();
    let skill = item(&plan, "skill");
    let folder = run.state.join("dossier-without-skills").join("skills");
    assert_eq!(
        skill["detail"],
        json!(format!("nessuna skill in {}", folder.display()))
    );
    assert_eq!(
        (&skill["outcome"], &skill["action"]),
        (&json!("error"), &json!("manual"))
    );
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
                    &native_json(&rust).unwrap(),
                    &translate_python(&case.command_name(), &python).unwrap(),
                );
                assert_eq!(diff, Vec::<String>::new(), "{}: the output", case.name);
            }
            Recorded::Text(_) => assert_eq!(
                lf(&String::from_utf8_lossy(&rust.stdout)),
                lf(&stdout),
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

/// The skills: with the agents' copies the same, different, or in one home only, both sides print the same plan of
/// the copy's own skills.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn both_sides_compare_the_skills_alike() {
    let home = prototype();
    let case = Case::named("init-plan-ready");
    let skills: Vec<PathBuf> = fs::read_dir(home.join("skills"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("SKILL.md").is_file())
        .collect();
    let copy = |state: &Path, agents: &[&str], change: bool| {
        for skill in &skills {
            for agent in agents {
                let target = state
                    .join(format!(".{agent}"))
                    .join("skills")
                    .join(skill.file_name().unwrap());
                copy_folder(skill, &target);
                if change && *agent == "agents" {
                    fs::write(target.join("SKILL.md"), "changed\n").unwrap();
                }
            }
        }
    };
    for (label, agents, change) in [
        ("same", &["claude", "agents"][..], false),
        ("different", &["claude", "agents"], true),
        ("one", &["claude"], false),
    ] {
        let dir = prepare_case_state(&format!("python-skills-{label}"), &case);
        copy(&dir, agents, change);
        let (exit, stdout, stderr) = prototype_run(
            &home,
            case.spec.python.as_ref().unwrap(),
            &case.responses_path(),
            &dir,
            &[],
        );
        assert_eq!(exit, Some(0), "{label}: {stderr}");
        let rust = run_case_on_dossier(&format!("native-skills-{label}"), &case, |state| {
            copy(state, agents, change);
            on_the_copy(&home)
        });
        let python = translate_python(
            &case.command_name(),
            &serde_json::from_str(&stdout).unwrap(),
        )
        .unwrap();
        assert_eq!(
            json_diff(&native_json(&rust).unwrap(), &python),
            Vec::<String>::new(),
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
