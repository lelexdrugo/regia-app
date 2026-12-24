//! Acceptance 1 of #448: `check` in the binary, natively, gives on each case of its families what the prototype gave:
//! on the tracker alone (`fixtures/check/`), and on a synthetic dossier with a finding for each of the twelve checks,
//! the state file of the last commit against the one before and of HEAD against the disk, `remaining-unreconciled`
//! through the closed issues (#442/V6) and the project field configured (`fixtures/check-dossier/`). The six checks
//! that came last (#894) have three cases there of their own, on a dossier with products: one where each of the six
//! finds something, one with the same inputs where none does, and one with no upstream, whose evidence git lists
//! whole. The run is the real binary with no prototype, so the native engine answers, on the case's dossier, at the
//! fixtures' instant.
//!
//! The normalizations, declared:
//! - **The JSON** is compared whole with the prototype's through the facade table: the findings' texts and reasons
//!   and the warnings are the prototype's sentences on both sides.
//! - **The text** is the catalog's: for a case recorded in text, each finding line of the prototype, its check's id
//!   in the contract's words, must be a line of the product's, and there must be as many.
//! - **stderr** is each side's own words: both are empty, or both are not.

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use chrono::{DateTime, Duration};
use regia_conformance::{
    Case, CliRun, FIXTURE_NOW, Recorded, bin_dir, fixture_for_rust, json_diff, lf, place_args,
    place_fake, placed_responses, prepare_case_state, prepare_dossier, read_json, regia_binary,
    run_case_on_dossier, translate_python, unplace_json, unplace_text,
};
use regia_core::checks;
use regia_exec::Program;
use serde_json::{Value, json};

fn cases() -> Vec<Case> {
    [Case::of_family("check"), Case::of_family("check-dossier")].concat()
}

/// The real binary on `case`, natively, in a state folder of its own: two tests of one case run at once.
fn native(label: &str, case: &Case) -> CliRun {
    run_case_on_dossier(&format!("{label}-{}", case.name), case, |_| Vec::new())
}

/// The contract's id of a check the prototype names.
fn english_id(id: &str) -> String {
    let report = json!({"voci": [{"controllo": id, "progetto": "p", "dove": "d", "testo": "t", "perche": "w"}], "per_controllo": {}, "avvisi": []});
    let translated = translate_python("check", &report)
        .unwrap_or_else(|error| panic!("the table does not know {id}: {error}"));
    translated["findings"][0]["check"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The finding lines of a text, `  <project>: [<id>] …`.
fn finding_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| line.starts_with("  ") && line.contains(": ["))
        .collect()
}

/// The prototype's finding lines, with the contract's ids.
fn prototype_lines(text: &str) -> Vec<String> {
    finding_lines(text)
        .into_iter()
        .map(|line| {
            let (head, rest) = line.split_once(": [").unwrap();
            let (id, tail) = rest.split_once(']').unwrap();
            format!("{head}: [{}]{tail}", english_id(id))
        })
        .collect()
}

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
    let stdout = run
        .dossier
        .as_ref()
        .map_or_else(|| stdout.clone(), |dossier| unplace_text(&stdout, dossier));
    match case.recorded() {
        Recorded::Json(python) => match (
            serde_json::from_str::<Value>(&stdout),
            translate_python("check", &python),
        ) {
            (Ok(rust), Ok(python)) => {
                let rust = run
                    .dossier
                    .as_ref()
                    .map_or_else(|| rust.clone(), |dossier| unplace_json(&rust, dossier));
                out.extend(
                    json_diff(&rust, &python)
                        .into_iter()
                        .map(|line| format!("stdout {line}")),
                );
            }
            (Err(error), _) => {
                out.push(format!("stdout: rust printed no JSON ({error}): {stdout}"))
            }
            (_, Err(error)) => out.push(format!(
                "stdout: the table does not cover the prototype's output: {error}"
            )),
        },
        Recorded::Text(python) if python.trim().is_empty() => {
            if !stdout.trim().is_empty() {
                out.push(format!("stdout: rust {stdout:?}, python nothing"));
            }
        }
        Recorded::Text(python) => {
            let (lines, wanted) = (finding_lines(&stdout), prototype_lines(&python));
            if lines.len() != wanted.len() {
                out.push(format!(
                    "stdout: rust has {} finding lines, python {}:\n{stdout}",
                    lines.len(),
                    wanted.len()
                ));
            }
            for line in wanted
                .iter()
                .filter(|line| !stdout.lines().any(|rust| rust == line.as_str()))
            {
                out.push(format!("stdout: rust has no line {line:?}:\n{stdout}"));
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
    out
}

#[test]
fn every_check_case_natively_gives_the_prototype_s_findings() {
    let cases = cases();
    assert!(
        cases.len() >= 7,
        "the cases of check are missing: {}",
        cases.len()
    );
    for case in &cases {
        let run = native("native", case);
        let diff = differences(case, &run);
        assert!(diff.is_empty(), "case {}:\n{}", case.name, diff.join("\n"));
    }
}

/// The case of Acceptance 1 is what its note says: at least one finding for each of the twelve checks, through the
/// table; a finding altered by hand is a difference.
#[test]
fn the_dossier_case_has_a_finding_for_each_check_and_a_difference_shows() {
    let case = Case::named("check-dossier-commit");
    let Recorded::Json(python) = case.recorded() else {
        panic!("the case is recorded in JSON")
    };
    let translated = translate_python("check", &python).unwrap();
    let checks: std::collections::BTreeSet<&str> = translated["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["check"].as_str().unwrap())
        .collect();
    assert_eq!(checks.len(), 12, "{checks:?}");
    let run = native("native-control", &case);
    let mut rust: Value = serde_json::from_slice(&run.stdout).expect("JSON");
    assert!(json_diff(&rust, &translated).is_empty());
    rust["findings"][0]["why"] = json!("altro");
    assert!(
        !json_diff(&rust, &translated).is_empty(),
        "an altered finding is a difference"
    );
}

/// The six checks that came last (#894), each with a case where it finds something and one where it does not.
const SIX: [&str; 6] = [
    "report-fields",
    "credential-in-evidence",
    "harness-missing",
    "harness-claude-md",
    "harness-path",
    "harness-stale",
];

/// The checks of a recorded case's findings, through the table.
fn recorded_checks(case: &Case) -> std::collections::BTreeSet<String> {
    let Recorded::Json(python) = case.recorded() else {
        panic!("{} is recorded in JSON", case.name)
    };
    translate_python("check", &python).unwrap()["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["check"].as_str().unwrap().to_owned())
        .collect()
}

/// Acceptance 3 of #894, the negative control. On `check-dossier-harness` each of the six finds something, and the
/// native output agrees with the prototype's as a whole; without the findings of any one of them, and its count, as an
/// engine that did not run it would print, the comparison fails. On `check-dossier-harness-quiet`, the same inputs in
/// order, none of them finds anything.
#[test]
fn without_any_of_the_six_checks_the_comparison_fails() {
    let case = Case::named("check-dossier-harness");
    let found = recorded_checks(&case);
    let quiet = recorded_checks(&Case::named("check-dossier-harness-quiet"));
    for check in SIX {
        assert!(found.contains(check), "{check} finds something: {found:?}");
        assert!(!quiet.contains(check), "{check} finds nothing: {quiet:?}");
    }
    let Recorded::Json(python) = case.recorded() else {
        panic!("the case is recorded in JSON")
    };
    let translated = translate_python("check", &python).unwrap();
    let run = native("native-six", &case);
    let rust: Value = serde_json::from_slice(&run.stdout).expect("JSON");
    assert!(json_diff(&rust, &translated).is_empty(), "{}", run.stderr);
    for check in SIX {
        let mut without = rust.clone();
        without["findings"]
            .as_array_mut()
            .unwrap()
            .retain(|finding| finding["check"] != check);
        without["per_check"].as_object_mut().unwrap().remove(check);
        assert!(
            !json_diff(&without, &translated).is_empty(),
            "without {check} the comparison fails"
        );
    }
}

/// V7 of #894: the time of `check` and of the brief on one synthetic dossier, that of `check-dossier-harness`, by the
/// binary of the base, which `REGIA_BASE_BINARY` names, and by this one, one after the other, `REGIA_TIMING_ROUNDS`
/// times (15 without it), after a run of each to warm up: the median and the fastest of each, and the ratio of the
/// medians. The fake `gh` answers at once, so the time is the product's and git's. Ignored: it needs the base's binary,
/// built apart, and says what it measured, never whether it is enough.
#[test]
#[ignore = "needs REGIA_BASE_BINARY, the binary of the base"]
fn timing_of_check_and_the_brief_against_the_base() {
    let base = std::path::PathBuf::from(
        std::env::var_os("REGIA_BASE_BINARY").expect("REGIA_BASE_BINARY names the base's binary"),
    );
    let rounds: usize = std::env::var("REGIA_TIMING_ROUNDS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(15);
    let case = Case::named("check-dossier-harness");
    let state = prepare_case_state("timing", &case);
    let dossier = prepare_dossier(&state, case.spec.dossier.as_ref().expect("a dossier"));
    let responses = placed_responses(&case.responses_path(), &state, &dossier);
    let commands = [
        place_args(&case.spec.args, &dossier),
        vec!["brief".to_owned(), "--json".to_owned()],
    ];
    let binaries = [base, regia_binary()];
    let run = |binary: &Path, args: &[String]| {
        let launch = regia_exec::harness::launch(binary, args, &state);
        let (mut launch, _) = fixture_for_rust(launch, &responses, &state);
        for (name, value) in case.spec.session_env() {
            launch = launch.env(&name, value);
        }
        let start = std::time::Instant::now();
        let output = launch.run().expect("the binary runs");
        let elapsed = start.elapsed();
        assert!(
            output.status.success(),
            "{} {args:?}: {}",
            binary.display(),
            String::from_utf8_lossy(&output.stderr)
        );
        elapsed
    };
    for args in &commands {
        for binary in &binaries {
            run(binary, args);
        }
        let mut times = [Vec::new(), Vec::new()];
        for _ in 0..rounds {
            for (samples, binary) in times.iter_mut().zip(&binaries) {
                samples.push(run(binary, args));
            }
        }
        let [base, this] = times.map(|mut samples| {
            samples.sort();
            let ms = |at: usize| samples[at].as_secs_f64() * 1000.0;
            (ms(samples.len() / 2), ms(0))
        });
        println!(
            "{}: base median {:.0} ms (fastest {:.0}); this median {:.0} ms (fastest {:.0}); ratio of the medians {:.3}",
            args[0],
            base.0,
            base.1,
            this.0,
            this.1,
            this.0 / base.0
        );
    }
}

// ---------- the dispatches out of scope, end to end: `check`, `step finish` and the brief ----------
//
// The prototype's recordings have no case of the project the check gives its findings to, and none can be recorded:
// its reader would find this machine's Orca. So a recorded case is renamed here, in a folder of the build's that no
// other test reads: every `alpha` of its spec, its answers and its recording becomes that project. The product runs on
// it with the fake `orca` at an absolute path, whose answers are invented, or with no `orca` where it is named.

const FAKE_ORCA: &str = env!("CARGO_BIN_EXE_fake-orca");

/// The case `name` with its project renamed the one the check of the dispatches gives its findings to. With `beta` its
/// tracker has the objective of a second project, with no folder.
fn renamed(name: &str, label: &str, beta: bool) -> Case {
    let case = Case::named(name);
    let project = checks::out_of_scope_project();
    let dir = bin_dir()
        .join("conformance-state")
        .join(format!("{label}-case"));
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    for entry in fs::read_dir(&case.dir).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap().replace("alpha", project);
        fs::write(dir.join(path.file_name().unwrap()), text).unwrap();
    }
    if beta {
        let path = dir.join("responses.json");
        let mut responses: Value = read_json(&path);
        let nodes = responses["issue_pages"][0]["repository"]["issues"]["nodes"]
            .as_array_mut()
            .unwrap();
        let mut objective = nodes[0].clone();
        objective["number"] = json!(99);
        objective["body"] = json!("registry without a folder");
        objective["labels"]["nodes"] =
            json!([{"name": "progetto:beta"}, {"name": "tipo:obiettivo"}]);
        nodes.push(objective);
        fs::write(&path, responses.to_string()).unwrap();
    }
    Case {
        family: case.family,
        name: format!("{}-renamed", case.name),
        spec: read_json(&dir.join("case.json")),
        dir,
    }
}

/// The invented answers of Orca: two pages of the list, a dispatch in progress of a worker's task on the first, on the
/// second one that no task claims, started twenty days before the fixtures' instant, and one concluded.
fn orca_answers() -> Value {
    let record = |dispatch: &str, task: &str, outcome: &str| json!({"dispatchId": dispatch, "taskId": task, "runId": "run_1", "projection": {"outcome": outcome}});
    let started = (DateTime::parse_from_rfc3339(FIXTURE_NOW).unwrap() - Duration::days(20))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    json!({
        "worker_list": [
            {"scope": {"source": "all"}, "workers": [record("ctx_a", "task_a", "in_progress")], "page": {"hasMore": true, "nextCursor": "page-1"}},
            {"scope": {"source": "all"}, "workers": [record("ctx_b", "task_b", "in_progress"), record("ctx_c", "task_c", "succeeded")], "page": {"hasMore": false}},
        ],
        "task_lists": {"run_1": {"tasks": [
            {"id": "task_a", "title": format!("{} #5 work", regia_identity::PRODUCT_NAME)},
            {"id": "task_b", "title": "Weekly  digest draft"},
            {"id": "task_c", "title": "Old notes"},
        ]}},
        "shows": {"ctx_b": {"dispatch": {"dispatchedAt": started}}},
    })
}

/// The reads the product makes of Orca for those answers, as the fake logs them.
const READS: [&str; 4] = [
    "orchestration worker-list --full --limit 100 --json",
    "orchestration worker-list --full --limit 100 --cursor page-1 --json",
    "orchestration task-list --run run_1 --json",
    "orchestration worker-show --dispatch ctx_b --full --json",
];

/// The variable that names `orca` for a run in `state`: the fake, answering `answers`, or a file that is not there.
fn orca_env(state: &Path, answers: Option<Value>) -> Vec<(String, OsString)> {
    let dir = state.join("fake-orca");
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(format!("orca{}", std::env::consts::EXE_SUFFIX));
    if let Some(answers) = answers {
        place_fake(Path::new(FAKE_ORCA), &exe);
        let responses = dir.join("answers.json");
        fs::write(&responses, json!({ "orca": answers }).to_string()).unwrap();
        let sidecar = json!({"responses": responses, "log": dir.join("calls.log")});
        fs::write(dir.join("fixture.json"), sidecar.to_string()).unwrap();
    }
    vec![(Program::Orca.env_name(), exe.into_os_string())]
}

/// What the fake `orca` of a run was asked, a call a line.
fn orca_calls(run: &CliRun) -> Vec<String> {
    fs::read_to_string(run.state.join("fake-orca").join("calls.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn output(run: &CliRun) -> Value {
    assert_eq!(run.exit, Some(0), "{}", run.stderr);
    let value: Value = serde_json::from_slice(&run.stdout).expect("JSON");
    unplace_json(&value, run.dossier.as_ref().unwrap())
}

/// The prototype's recording of a renamed case, through the table.
fn recorded(case: &Case) -> Value {
    let Recorded::Json(python) = case.recorded() else {
        panic!("the case is recorded in JSON")
    };
    translate_python("check", &python).unwrap()
}

fn is_dispatch(finding: &Value) -> bool {
    finding["check"] == "dispatch-out-of-scope"
}

/// `check` of the project gives the prototype's findings and then, last, the dispatch no task claims, with its age, after
/// the reads of the prototype's reader; and so does the brief, in the project's total.
#[test]
fn the_project_s_check_and_brief_give_the_unclaimed_dispatch_last() {
    let project = checks::out_of_scope_project();
    let case = renamed("check-dossier-commit", "dispatches-check", false);
    let run = run_case_on_dossier("dispatches-check", &case, |state| {
        orca_env(state, Some(orca_answers()))
    });
    let rust = output(&run);
    let python = recorded(&case);
    let (last, before) = rust["findings"].as_array().unwrap().split_last().unwrap();
    assert_eq!(before, python["findings"].as_array().unwrap().as_slice());
    assert_eq!(rust["warnings"], python["warnings"]);
    assert_eq!(
        (
            &last["check"],
            &last["project"],
            &last["where"],
            &last["text"]
        ),
        (
            &json!("dispatch-out-of-scope"),
            &json!(project),
            &json!("orca"),
            &json!("Weekly digest draft")
        )
    );
    let why = last["why"].as_str().unwrap();
    assert!(
        why.starts_with("Dispatch di Orca in_progress da 20 giorni (soglia 7), senza"),
        "{why}"
    );
    assert_eq!(rust["per_check"]["dispatch-out-of-scope"], json!(1));
    assert_eq!(orca_calls(&run), READS);
    let mut brief = renamed("check-dossier-commit", "dispatches-brief", false);
    brief.spec.args = ["brief", "--project", project, "--json"]
        .map(str::to_owned)
        .to_vec();
    let run = run_case_on_dossier("dispatches-brief", &brief, |state| {
        orca_env(state, Some(orca_answers()))
    });
    let rust = output(&run);
    let total = python["findings"].as_array().unwrap().len() + 1;
    assert_eq!(
        rust["outside_tracker"][project]["total"],
        json!(total),
        "{rust}"
    );
    assert!(
        !rust["not_ported"]
            .as_array()
            .unwrap()
            .contains(&json!("outside_tracker:dispatch-out-of-scope"))
    );
    assert_eq!(orca_calls(&run), READS);
}

/// The dispatches are read once, with two projects too, and only when their project is checked: its findings go to it
/// alone, and `check` of another project asks Orca nothing.
#[test]
fn the_dispatches_are_read_once_and_only_for_their_project() {
    let project = checks::out_of_scope_project();
    let mut case = renamed("check-dossier-commit", "dispatches-two", true);
    case.spec.args = ["check", "--json"].map(str::to_owned).to_vec();
    let run = run_case_on_dossier("dispatches-two", &case, |state| {
        orca_env(state, Some(orca_answers()))
    });
    let rust = output(&run);
    let found: Vec<&Value> = rust["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| is_dispatch(finding))
        .collect();
    assert_eq!(found.len(), 1, "{rust}");
    assert_eq!(found[0]["project"], json!(project));
    assert!(
        rust["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| finding["project"] == "beta"),
        "the second project is checked: {rust}"
    );
    assert_eq!(orca_calls(&run), READS);
    let other = Case::named("check-dossier-commit");
    let run = run_case_on_dossier("dispatches-other", &other, |state| {
        orca_env(state, Some(orca_answers()))
    });
    assert!(differences(&other, &run).is_empty());
    assert!(orca_calls(&run).is_empty(), "{:?}", orca_calls(&run));
}

/// With no `orca` where it is named, `check` ends as usual with the prototype's findings and the warning that the
/// check was skipped, after the warnings of the whole run; the brief ends too, and says it on stderr.
#[test]
fn without_orca_check_and_the_brief_end_with_the_warning() {
    let project = checks::out_of_scope_project();
    let case = renamed("check-dossier-commit", "dispatches-missing", false);
    let run = run_case_on_dossier("dispatches-missing", &case, |state| orca_env(state, None));
    let rust = output(&run);
    let python = recorded(&case);
    assert_eq!(rust["findings"], python["findings"]);
    let mut warnings = rust["warnings"].as_array().unwrap().clone();
    let warning = warnings.remove(1);
    assert_eq!(Value::Array(warnings), python["warnings"]);
    let warning = warning.as_str().unwrap();
    assert!(
        warning.starts_with("dispatch-fuori-perimetro: Orca non letta (")
            && warning.ends_with("), controllo saltato"),
        "{warning}"
    );
    let mut brief = renamed("check-dossier-commit", "dispatches-missing-brief", false);
    brief.spec.args = ["brief", "--project", project, "--json"]
        .map(str::to_owned)
        .to_vec();
    let run = run_case_on_dossier("dispatches-missing-brief", &brief, |state| {
        orca_env(state, None)
    });
    let rust = output(&run);
    let total = python["findings"].as_array().unwrap().len();
    assert_eq!(
        rust["outside_tracker"][project]["total"],
        json!(total),
        "{rust}"
    );
    assert!(
        run.stderr
            .contains("(dispatch-fuori-perimetro: Orca non letta ("),
        "{}",
        run.stderr
    );
}

/// `step finish` runs its checks with no reader of the dispatches: the fake `orca`, named, is never asked, and the checks
/// are there, not unavailable.
#[test]
fn step_finish_never_asks_orca() {
    let case = renamed("step-finish-dossier", "dispatches-step", false);
    let run = run_case_on_dossier("dispatches-step", &case, |state| {
        orca_env(state, Some(orca_answers()))
    });
    let rust = output(&run);
    let checks = &rust["checks"];
    assert!(checks.get("unavailable").is_none(), "{rust}");
    assert_eq!(checks["total"], json!(3), "{rust}");
    assert!(
        !checks["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(is_dispatch)
    );
    assert!(orca_calls(&run).is_empty(), "{:?}", orca_calls(&run));
}
