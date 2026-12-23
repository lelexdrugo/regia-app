//! #454: the Project's field that mirrors the project label (ADR 0021 of the dossier), in the binary, against the
//! prototype: the value `task new`, `task move` and `project new` write after their own work, and `project mirror`.
//!
//! - **The cases** (Acceptance 1): the binary with no prototype, so the native engine answers, on each case of the
//!   `project-field` family and on the two of `project mirror` recorded before it (`mirror-dry-run`, `mirror-writes`),
//!   gives the prototype's exit code; its JSON through the table, or its Italian text; its writes to the tracker, in
//!   order; its calls to `gh`, reads included, in order, where the case recorded them; and the text of the state
//!   folder's `tracker.json` after the run, byte for byte, where the case recorded it. stderr is each side's own
//!   words: both empty or both not. The same commands without the field configured are the cases of `task_writes.rs`
//!   and `project_writes.rs`.
//! - **What differs, and why**: the walk of the cursors before a read of the list is the product's own (#572), left out
//!   of the calls; nothing else.
//! - **Acceptance 2**: a dry run writes nothing, not even the field's option, nor `tracker.json`; a fill on a Project
//!   already brought to its labels writes nothing. A second fill in the same run, on a tracker that keeps what it is
//!   given, is the core's test (`a_second_fill_writes_nothing`): the fake `gh` keeps nothing.
//! - **Acceptance 3**: a stale id is read again from the tracker and written into `tracker.json`
//!   (`field-task-new-stale`); a new option that changes the others' ids makes the fill run again
//!   (`field-project-new-ids-changed`).
//! - **The control**: one byte of `tracker.json`, one call more or two writes swapped is a difference.
//!
//! Against a copy of the prototype, named by `REGIA_HOME` (`git archive` of the dossier's `tools/`, `policies/`,
//! `config/tracker.json` and `templates/`), locally:
//!
//!     REGIA_HOME=<copy> cargo test -p regia-conformance --test project_field -- --ignored

use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{
    Case, CliRun, FIXTURE_NOW, Recorded, fixed_now_driver, fixture_for_python, json_diff, lf,
    log_var, prepare_case_state, run_case_on_dossier, translate_python, writes_of_run,
};
use regia_exec::{Pin, Program, python};
use regia_facade::PROTOTYPE_LIMITS;
use regia_identity::{env_var, prototype_env_var};
use serde_json::Value;

/// The cases of `project mirror` recorded before #454, by #338: through the facade then, natively now.
const RECORDED_BEFORE: [&str; 2] = ["mirror-dry-run", "mirror-writes"];

/// The family's cases, and those recorded before it.
fn cases() -> Vec<Case> {
    let mut cases = Case::of_family("project-field");
    cases.extend(RECORDED_BEFORE.iter().map(|name| Case::named(name)));
    cases
}

/// The real binary on `case`, natively, in Italian, the prototype's language.
fn native(label: &str, case: &Case) -> CliRun {
    run_case_on_dossier(label, case, |_| vec![(env_var("LANG"), "it".into())])
}

/// The calls the fake `gh` answered in a run, reads included, by kind, without the product's walk of the cursors and its
/// read of the repo's labels before a write that names a base label.
fn gh_calls(state: &Path, file: &str) -> Vec<String> {
    fs::read_to_string(state.join(file))
        .unwrap_or_default()
        .lines()
        .filter(|call| !call.contains("-walk ") && !is_label_read(call))
        .map(str::to_owned)
        .collect()
}

/// The product's own read of the repo's labels, which the prototype never made.
fn is_label_read(call: &str) -> bool {
    call.starts_with("api GET repos/") && call.contains("/labels?")
}

/// The text of the state folder's `tracker.json`.
fn tracker_text(state: &Path) -> String {
    fs::read_to_string(state.join("tracker.json")).expect("the state folder's tracker.json")
}

/// Every way the native run differs from what the prototype did on `case`.
fn differences(case: &Case, run: &CliRun) -> Vec<String> {
    let mut out = Vec::new();
    if run.exit != Some(i32::from(case.spec.exit)) {
        out.push(format!(
            "exit: rust {:?}, python {}; stderr: {}",
            run.exit,
            case.spec.exit,
            run.stderr.trim()
        ));
    }
    let stdout = lf(&String::from_utf8_lossy(&run.stdout));
    match case.recorded() {
        Recorded::Json(python) => match (
            serde_json::from_str::<Value>(&stdout),
            translate_python(&case.command_name(), &python),
        ) {
            (Ok(rust), Ok(python)) => out.extend(
                json_diff(&rust, &python)
                    .into_iter()
                    .map(|line| format!("stdout {line}")),
            ),
            (Err(error), _) => {
                out.push(format!("stdout: rust printed no JSON ({error}): {stdout}"));
            }
            (_, Err(error)) => out.push(format!(
                "stdout: the table does not cover the prototype's output: {error}"
            )),
        },
        Recorded::Text(python) => {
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
    out.extend(
        json_diff(
            &Value::Array(run.writes.clone()),
            &Value::Array(case.writes()),
        )
        .into_iter()
        .map(|line| format!("writes {line}")),
    );
    if let Some(python) = case.gh_calls() {
        let rust = gh_calls(&run.state, "fake-gh/calls.log");
        if rust != python {
            out.push(format!("gh calls: rust {rust:?}, python {python:?}"));
        }
    }
    if let Some(python) = case.tracker_after() {
        let rust = tracker_text(&run.state);
        if rust != python {
            out.push(format!("tracker.json: rust {rust:?}, python {python:?}"));
        }
    }
    out
}

/// Acceptance 1: each case, natively, is what the prototype did, its calls and `tracker.json` included.
#[test]
fn every_case_natively_gives_the_prototype_s_outcome() {
    let cases = cases();
    assert!(cases.len() >= 17, "the cases are missing: {}", cases.len());
    let recorded = cases
        .iter()
        .filter(|case| case.gh_calls().is_some() && case.tracker_after().is_some())
        .count();
    assert!(
        recorded >= 15,
        "the family's cases record their calls and tracker.json: {recorded}"
    );
    for case in &cases {
        let run = native(&format!("native-{}", case.name), case);
        let diff = differences(case, &run);
        assert!(diff.is_empty(), "case {}:\n{}", case.name, diff.join("\n"));
    }
}

/// Acceptance 2: a dry run writes nothing, not even the option of the project the field lacks, and leaves
/// `tracker.json` as it was; a fill on a Project already brought to its labels writes nothing either.
#[test]
fn a_dry_run_and_a_fill_with_nothing_to_do_write_nothing() {
    for name in [
        "field-mirror-dry-run-text",
        "mirror-dry-run",
        "field-mirror-aligned-json",
    ] {
        let case = Case::named(name);
        let before = tracker_text(&prepare_case_state(&format!("before-{name}"), &case));
        let run = native(&format!("native-nothing-{name}"), &case);
        assert_eq!(run.exit, Some(0), "{name}: {}", run.stderr);
        assert_eq!(run.writes, Vec::<Value>::new(), "{name}: no write");
        let calls = gh_calls(&run.state, "fake-gh/calls.log");
        assert!(
            calls.iter().all(|call| !call.starts_with("mutation")),
            "{name}: no mutation: {calls:?}"
        );
        assert_eq!(tracker_text(&run.state), before, "{name}: tracker.json");
    }
    let dry = native(
        "native-dry-option",
        &Case::named("field-mirror-dry-run-text"),
    );
    assert!(
        String::from_utf8_lossy(&dry.stdout).contains(": delta\n"),
        "the option it would add is listed: {}",
        String::from_utf8_lossy(&dry.stdout)
    );
}

/// Acceptance 3: the ids the tracker changed are written back into `tracker.json`, and the fill runs again; the
/// recordings say what the prototype did, and the native run does the same.
#[test]
fn ids_the_tracker_changed_are_written_back_and_the_fill_runs_again() {
    let stale = Case::named("field-task-new-stale");
    let run = native("native-stale", &stale);
    let config: Value = serde_json::from_str(&tracker_text(&run.state)).unwrap();
    assert_eq!(
        config["progetto_options"]["alpha"], "opt-project-alpha",
        "the tracker's id replaces the stale one"
    );
    let values: Vec<&Value> = run
        .writes
        .iter()
        .filter(|write| write["variables"]["f"] == "FIELD_PROJECT_FIXTURE")
        .map(|write| &write["variables"]["o"])
        .collect();
    assert_eq!(values, ["opt-stale-alpha", "opt-project-alpha"]);

    let changed = Case::named("field-project-new-ids-changed");
    let run = native("native-ids-changed", &changed);
    assert!(differences(&changed, &run).is_empty());
    let items: Vec<&Value> = run
        .writes
        .iter()
        .filter(|write| write["variables"]["f"] == "FIELD_PROJECT_FIXTURE")
        .map(|write| &write["variables"]["i"])
        .collect();
    assert_eq!(
        items,
        ["ITEM_4", "ITEM_5", "ITEM_8"],
        "the fill writes the items again"
    );
    assert!(
        run.stderr.lines().count() >= 2,
        "two warnings: {}",
        run.stderr
    );
}

/// The control: the run compares equal, and one byte of `tracker.json`, one call more or two writes swapped is a
/// difference.
#[test]
fn a_byte_a_call_or_a_swap_fails_the_comparison() {
    let case = Case::named("field-project-new-ids-changed");
    let mut run = native("native-control", &case);
    assert!(differences(&case, &run).is_empty(), "the run itself");
    let path = run.state.join("tracker.json");
    let text = tracker_text(&run.state);
    fs::write(
        &path,
        text.replacen("opt-project-beta", "opt-project-betA", 1),
    )
    .unwrap();
    assert!(
        differences(&case, &run)
            .iter()
            .any(|line| line.starts_with("tracker.json")),
        "one byte must show"
    );
    fs::write(&path, &text).unwrap();
    let log = run.state.join("fake-gh/calls.log");
    let calls = fs::read_to_string(&log).unwrap();
    fs::write(&log, format!("{calls}node PROJECT_FIXTURE\n")).unwrap();
    assert!(
        differences(&case, &run)
            .iter()
            .any(|line| line.starts_with("gh calls")),
        "one call more must show"
    );
    fs::write(&log, &calls).unwrap();
    run.writes.swap(0, 1);
    assert!(
        differences(&case, &run)
            .iter()
            .any(|line| line.starts_with("writes")),
        "a swap must show"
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
    home
}

/// `regia.py` of the copy at the fixtures' instant, as `record` starts it, on the case's state and responses; the fake
/// `gh` logs its calls in `python-calls.log`.
fn prototype_run(home: &Path, case: &Case, dir: &Path) -> (Option<i32>, String) {
    let argv = case.spec.python.clone().expect("a case of the facade");
    let interpreter = Pin::resolve(Program::Python).expect("a Python interpreter");
    let mut full: Vec<String> = python::FLAGS.map(str::to_owned).to_vec();
    let script = home.join("tools").join("regia.py").display().to_string();
    full.extend([
        fixed_now_driver().display().to_string(),
        script,
        FIXTURE_NOW.to_owned(),
    ]);
    full.extend(argv);
    let launch = regia_exec::harness::program(&interpreter, &full, home).limits(PROTOTYPE_LIMITS);
    let mut launch = fixture_for_python(launch, &case.responses_path(), dir)
        .env(&log_var(), dir.join("python-calls.log"));
    for (name, value) in case.spec.session_env() {
        launch = launch.env(&name, value);
    }
    let output = launch.run().expect("run the prototype");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The prototype of the copy, run again on each case, still does what the recordings say, and what the product does:
/// the same calls, reads included, the same writes and the same `tracker.json`.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_prototype_calls_gh_as_the_product_does_on_each_case() {
    let home = prototype();
    let mut report = Vec::new();
    for case in cases() {
        let dir = prepare_case_state(&format!("python-calls-{}", case.name), &case);
        let (exit, stderr) = prototype_run(&home, &case, &dir);
        assert_eq!(
            exit,
            Some(i32::from(case.spec.exit)),
            "{}: {stderr}",
            case.name
        );
        let rust = native(&format!("native-calls-{}", case.name), &case);
        let python_calls = gh_calls(&dir, "python-calls.log");
        assert_eq!(
            gh_calls(&rust.state, "fake-gh/calls.log"),
            python_calls,
            "{}: the calls",
            case.name
        );
        assert_eq!(
            json_diff(
                &Value::Array(rust.writes.clone()),
                &Value::Array(writes_of_run(&dir))
            ),
            Vec::<String>::new(),
            "{}: the writes",
            case.name
        );
        assert_eq!(
            tracker_text(&rust.state),
            tracker_text(&dir),
            "{}: tracker.json",
            case.name
        );
        report.push(format!(
            "{}: exit {exit:?}, {} calls, {} writes",
            case.name,
            python_calls.len(),
            rust.writes.len()
        ));
    }
    println!("{}", report.join("\n"));
}
