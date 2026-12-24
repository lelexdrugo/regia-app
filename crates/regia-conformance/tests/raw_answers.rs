//! A fixture's answer given as it is (#655; #559/V8, #671/V2, #674/V1 of the dossier): the fake `gh` prints the
//! stdout that a fixture's `raw` names for a call, by the call's kind in the calls log, with no envelope
//! `{"data": …}` around it. With it the exit code of the binary is measured end to end on what no recorded case
//! holds: a read whose answer is not JSON, and a write whose answer is not an object or is an object without
//! `data`. The prototype exits 1 on each (`json.loads`, then `data["data"]`, in `graphql` of its `regia.py`), and so
//! must the product.
//!
//! An exit 1 alone would prove nothing: the fake refusing a call makes the binary exit 1 too. So each run also shows
//! that the fake answered (the call is in its log, and stderr has no word of the fake), that the run stopped at that
//! call, and that the same run without `raw` exits 0.
//!
//! Against a copy of the prototype, named by `REGIA_HOME`, locally:
//!
//!     REGIA_HOME=<copy> cargo test -p regia-conformance --test raw_answers -- --ignored

use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{
    Case, CliRun, FIXTURE_NOW, bin_dir, fixed_now_driver, fixture_for_python, log_var,
    prepare_case_state, read_json, run_case,
};
use regia_exec::{Pin, Program, python};
use regia_facade::PROTOTYPE_LIMITS;
use regia_identity::prototype_env_var;
use serde_json::{Value, json};

/// The recorded case the runs start from: `task status 3 done`, which reads issue 3, then closes it, then writes its
/// status (`tests/task_writes.rs`, `CALLS`).
const CASE: &str = "status-done";
const READ: &str = "issue 3";
const WRITE: &str = "mutation closeIssue";
/// The call after the close, which a run that stopped at the close never makes.
const AFTER_THE_WRITE: &str = "mutation updateProjectV2ItemFieldValue";

/// The answers of a write that the product must not take: not an object, or an object without `data`.
const BAD_WRITE_ANSWERS: [&str; 5] = [
    "[]",
    "3",
    "{}",
    r#"{"errors": []}"#,
    r#"{"extensions": {}}"#,
];
/// An answer of a read that is not JSON, as a proxy's page of HTML would be.
const NOT_JSON: &str = "<html>this is not JSON</html>\n";

/// The recorded case with its responses, plus `raw` when given, in a folder of its own under `target/`: the
/// recorded fixture is not touched.
fn case_with_raw(label: &str, raw: Option<(&str, &str)>) -> Case {
    let case = Case::named(CASE);
    let dir = bin_dir()
        .join("conformance-state")
        .join(format!("raw-case-{label}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("the case's folder");
    let mut responses: Value = read_json(&case.responses_path());
    if let Some((kind, text)) = raw {
        responses["raw"] = json!({ kind: text });
    }
    fs::write(dir.join("responses.json"), responses.to_string()).expect("the responses");
    Case { dir, ..case }
}

/// The calls the fake logged in a run of the binary.
fn calls(run: &CliRun) -> Vec<String> {
    fs::read_to_string(run.state.join("fake-gh").join("calls.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The binary on the case with `raw` answering `kind`: it exits 1 after the fake answered that call, and makes no call
/// after it.
fn assert_refused(label: &str, kind: &str, text: &str, later: &str) {
    let case = case_with_raw(label, Some((kind, text)));
    let run = run_case(&format!("raw-{label}"), &case, |_| Vec::new());
    let calls = calls(&run);
    assert!(
        calls.iter().any(|call| call == kind),
        "{label}: the fake was not called for {kind}: {calls:?}\n{}",
        run.stderr
    );
    assert!(
        !run.stderr.contains("fake gh:"),
        "{label}: the fake refused the call, not the product: {}",
        run.stderr
    );
    assert_eq!(
        run.exit,
        Some(1),
        "{label}: the binary took {text:?} as the answer of {kind}; stdout {}, stderr {}",
        String::from_utf8_lossy(&run.stdout),
        run.stderr
    );
    assert!(
        !calls.iter().any(|call| call == later),
        "{label}: the run went on after {kind}: {calls:?}"
    );
}

/// The same case without `raw`, and with a `raw` that is the envelope the fake would give: both exit 0, so the exit 1
/// above is the answer's doing.
#[test]
fn the_case_without_a_raw_answer_or_with_a_good_one_goes_through() {
    let run = run_case("raw-none", &case_with_raw("none", None), |_| Vec::new());
    assert_eq!(run.exit, Some(0), "{}", run.stderr);
    assert!(calls(&run).iter().any(|call| call == AFTER_THE_WRITE));
    let good = r#"{"data":{"closeIssue":{"issue":{"id":"ISSUE_WRITTEN"}}}}"#;
    let case = case_with_raw("good", Some((WRITE, good)));
    let run = run_case("raw-good", &case, |_| Vec::new());
    assert_eq!(run.exit, Some(0), "{}", run.stderr);
    assert!(calls(&run).iter().any(|call| call == AFTER_THE_WRITE));
}

/// A read whose answer is not JSON: the binary exits 1, and writes nothing.
#[test]
fn a_read_that_is_not_json_ends_the_run_with_exit_1() {
    assert_refused("read-not-json", READ, NOT_JSON, WRITE);
}

/// A write whose answer is not an object, or is an object without `data`: the binary exits 1, as the prototype does.
#[test]
fn a_write_whose_answer_is_not_an_object_with_data_ends_the_run_with_exit_1() {
    for (n, text) in BAD_WRITE_ANSWERS.iter().enumerate() {
        assert_refused(&format!("write-{n}"), WRITE, text, AFTER_THE_WRITE);
    }
}

/// The copy of the prototype in `REGIA_HOME`.
fn prototype() -> PathBuf {
    let home = std::env::var_os(prototype_env_var("HOME"))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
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

/// `regia.py` of the copy at the fixtures' instant on the case, as `tests/task_writes.rs` starts it: its exit code and
/// the calls its fake logged.
fn prototype_run(home: &Path, label: &str, case: &Case) -> (Option<i32>, Vec<String>) {
    let dir = prepare_case_state(&format!("raw-python-{label}"), case);
    let interpreter = Pin::resolve(Program::Python).expect("a Python interpreter");
    let mut argv: Vec<String> = python::FLAGS.map(str::to_owned).to_vec();
    argv.extend([
        fixed_now_driver().display().to_string(),
        home.join("tools").join("regia.py").display().to_string(),
        FIXTURE_NOW.to_owned(),
    ]);
    argv.extend(case.spec.python.clone().expect("a case of the facade"));
    let log = dir.join("python-calls.log");
    let launch = regia_exec::harness::program(&interpreter, &argv, home).limits(PROTOTYPE_LIMITS);
    let mut launch = fixture_for_python(launch, &case.responses_path(), &dir).env(&log_var(), &log);
    for (name, value) in case.spec.session_env() {
        launch = launch.env(&name, value);
    }
    let output = launch.run().expect("run the prototype");
    let calls = fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    (output.status.code(), calls)
}

/// The prototype on the same answers: exit 1 on each, after the fake answered the call, and 0 without `raw`. It is
/// what the tests above hold the product to.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_prototype_exits_1_on_the_same_answers() {
    let home = prototype();
    let (exit, calls) = prototype_run(&home, "none", &case_with_raw("python-none", None));
    assert_eq!(exit, Some(0), "{calls:?}");
    let mut answers = vec![("read-not-json".to_owned(), READ, NOT_JSON)];
    for (n, text) in BAD_WRITE_ANSWERS.iter().enumerate() {
        answers.push((format!("write-{n}"), WRITE, text));
    }
    for (label, kind, text) in answers {
        let case = case_with_raw(&format!("python-{label}"), Some((kind, text)));
        let (exit, calls) = prototype_run(&home, &label, &case);
        assert!(calls.iter().any(|call| call == kind), "{label}: {calls:?}");
        assert_eq!(exit, Some(1), "{label}: {text:?}");
    }
}
