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

use jiff::{SignedDuration, Timestamp};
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

/// V7 of #894 and #942: the time of `check` and of the brief on one synthetic dossier, that of `check-dossier-harness`,
/// by the binary of the base, which `REGIA_BASE_BINARY` names, and by this one, one after the other,
/// `REGIA_TIMING_ROUNDS` times (15 without it), after a run of each to warm up; `REGIA_TIMING_CASE` names another case.
/// For each command and binary: the median and the fastest of the time on the clock and, on Windows, the mean of the CPU
/// time of the process and of every process it starts, with how many processes a run starts and how many of them are the
/// fake `gh`. The fake `gh` answers at once, so the time is the product's and git's. With `REGIA_BASE_TEST_BINARY`, the
/// base's build of this test file with [`timing`] in it, the brief's two parts are timed apart too, each in a process of
/// its own test file. Ignored: it needs the base's binary, built apart, and says what it measured, never whether it is
/// enough.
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
    let name =
        std::env::var("REGIA_TIMING_CASE").unwrap_or_else(|_| "check-dossier-harness".to_owned());
    let case = Case::named(&name);
    println!("case {name}, {rounds} rounds");
    let state = prepare_case_state("timing", &case);
    let dossier = prepare_dossier(&state, case.spec.dossier.as_ref().expect("a dossier"));
    let responses = placed_responses(&case.responses_path(), &state, &dossier);
    // Every process this one starts, and what they start, counts in the job from here on.
    timing::enter_a_job();
    let commands = [
        place_args(&case.spec.args, &dossier),
        vec!["brief".to_owned(), "--json".to_owned()],
    ];
    let binaries = [base, regia_binary()];
    let run = |binary: &Path, args: &[String], parts: bool| {
        let launch = regia_exec::harness::launch(binary, args, &state);
        let (mut launch, log) = fixture_for_rust(launch, &responses, &state);
        for (name, value) in case.spec.session_env() {
            launch = launch.env(&name, value);
        }
        if parts {
            launch = launch.env(timing::PARTS, "1");
        }
        let calls = |log: &Path| fs::read_to_string(log).map_or(0, |text| text.lines().count());
        let before_calls = calls(&log);
        let before = timing::Cost::of_children();
        let start = std::time::Instant::now();
        let output = launch.run().expect("the binary runs");
        let wall = start.elapsed();
        let cost = timing::Cost::of_children().since(&before);
        assert!(
            output.status.success(),
            "{} {args:?}: {}",
            binary.display(),
            String::from_utf8_lossy(&output.stderr)
        );
        let sample = timing::Sample {
            wall,
            cpu: cost.cpu,
            processes: cost.processes,
            gh: calls(&log) - before_calls,
        };
        (sample, String::from_utf8_lossy(&output.stdout).into_owned())
    };
    for args in &commands {
        for binary in &binaries {
            run(binary, args, false);
        }
        let mut times = [Vec::new(), Vec::new()];
        for _ in 0..rounds {
            for (samples, binary) in times.iter_mut().zip(&binaries) {
                samples.push(run(binary, args, false).0);
            }
        }
        for (name, samples) in ["base", "this"].iter().zip(&mut times) {
            println!("{} {name}: {}", args[0], timing::summary(samples));
        }
        let [base_cpu, this_cpu] = [&times[0], &times[1]].map(|samples| timing::mean_cpu(samples));
        let [base, this] = times.map(|mut samples| timing::median_wall(&mut samples));
        println!(
            "{}: ratio of the clock's medians {:.3}; of the CPU's means {:.3}",
            args[0],
            this / base,
            this_cpu / base_cpu
        );
    }
    let Some(base_test) = std::env::var_os("REGIA_BASE_TEST_BINARY").map(std::path::PathBuf::from)
    else {
        return;
    };
    let tests = [base_test, std::env::current_exe().expect("this test file")];
    let args: Vec<String> = [
        "--exact",
        "timing::brief_parts_in_this_process",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ]
    .map(str::to_owned)
    .to_vec();
    let parts = |test: &Path| {
        let (_, stdout) = run(test, &args, true);
        timing::Parts::read(&stdout).expect("the parts' line")
    };
    for test in &tests {
        parts(test);
    }
    let mut times = [Vec::new(), Vec::new()];
    for _ in 0..rounds {
        for (samples, test) in times.iter_mut().zip(&tests) {
            samples.push(parts(test));
        }
    }
    for (name, samples) in ["base", "this"].iter().zip(&mut times) {
        println!("brief parts {name}: {}", timing::Parts::summary(samples));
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
    let started = (FIXTURE_NOW.parse::<Timestamp>().unwrap() - SignedDuration::from_hours(24 * 20))
        .strftime("%Y-%m-%d %H:%M:%S")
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

// ---------- timing (#942): the CPU time of a tree of processes, and the brief's two parts apart ----------
//
// Self-contained, so that the same module goes into the base's copy of this file, built apart, for the brief's parts.

mod timing {
    use std::time::{Duration, Instant};

    /// The variable that makes [`brief_parts_in_this_process`] run: without it, it does nothing.
    pub const PARTS: &str = "REGIA_TIMING_PARTS";

    /// What the processes of a job cost: the CPU time, user and kernel, in units of 100 ns, and how many processes the job
    /// has had. `None` where it is not measured: off Windows, or a query that failed.
    pub struct Cost {
        pub cpu: Option<u64>,
        pub processes: Option<u32>,
    }

    impl Cost {
        /// The job of this process, less this process's own CPU time: what the processes it started cost.
        pub fn of_children() -> Cost {
            let tree = tree();
            let own = own();
            Cost {
                cpu: tree.zip(own).map(|((cpu, _), own)| cpu.saturating_sub(own)),
                processes: tree.map(|(_, processes)| processes),
            }
        }

        /// The job of this process, this process included.
        pub fn of_tree() -> Cost {
            let tree = tree();
            Cost {
                cpu: tree.map(|(cpu, _)| cpu),
                processes: tree.map(|(_, processes)| processes),
            }
        }

        pub fn since(&self, before: &Cost) -> Cost {
            Cost {
                cpu: self.cpu.zip(before.cpu).map(|(a, b)| a.saturating_sub(b)),
                processes: self
                    .processes
                    .zip(before.processes)
                    .map(|(a, b)| a.saturating_sub(b)),
            }
        }
    }

    /// One run of a binary: its time on the clock, the CPU time of its tree in units of 100 ns, the processes it started,
    /// itself included, and how many calls the fake `gh` logged.
    pub struct Sample {
        pub wall: Duration,
        pub cpu: Option<u64>,
        pub processes: Option<u32>,
        pub gh: usize,
    }

    fn ms(duration: Duration) -> f64 {
        duration.as_secs_f64() * 1000.0
    }

    /// Units of 100 ns in milliseconds.
    fn ms_of(units: u64) -> f64 {
        units as f64 / 10_000.0
    }

    /// The median and the fastest of `values`, sorted in place, or `None` for no value.
    fn median_fastest<T: Copy + PartialOrd>(values: &mut [T]) -> Option<(T, T)> {
        values.sort_by(|a, b| a.partial_cmp(b).expect("comparable"));
        Some((*values.get(values.len() / 2)?, *values.first()?))
    }

    pub fn median_wall(samples: &mut [Sample]) -> f64 {
        let mut walls: Vec<f64> = samples.iter().map(|sample| ms(sample.wall)).collect();
        median_fastest(&mut walls).map_or(f64::NAN, |(median, _)| median)
    }

    fn range<T: Copy + Ord + std::fmt::Display>(values: impl Iterator<Item = T>) -> String {
        let values: Vec<T> = values.collect();
        match (values.iter().min(), values.iter().max()) {
            (Some(min), Some(max)) if min == max => min.to_string(),
            (Some(min), Some(max)) => format!("{min}-{max}"),
            _ => "-".to_owned(),
        }
    }

    /// The mean and the standard deviation of `values`, or `None` for no value.
    fn mean_sd(values: &[f64]) -> Option<(f64, f64)> {
        if values.is_empty() {
            return None;
        }
        let n = values.len() as f64;
        let mean = values.iter().sum::<f64>() / n;
        let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
        Some((mean, variance.sqrt()))
    }

    /// The CPU time: Windows charges it in ticks of the clock, about 15.6 ms, so its mean says more than its fastest.
    fn cpu_text(values: &mut [f64]) -> String {
        let Some((mean, sd)) = mean_sd(values) else {
            return "cpu not measured".to_owned();
        };
        let (median, _) = median_fastest(values).expect("some values");
        format!("cpu mean {mean:.1} ms (sd {sd:.1}, median {median:.1})")
    }

    pub fn mean_cpu(samples: &[Sample]) -> f64 {
        let cpus: Vec<f64> = samples
            .iter()
            .filter_map(|sample| sample.cpu.map(ms_of))
            .collect();
        mean_sd(&cpus).map_or(f64::NAN, |(mean, _)| mean)
    }

    /// One line for the samples of a binary: clock and CPU, median and fastest, then processes and calls of `gh` a run.
    pub fn summary(samples: &mut [Sample]) -> String {
        let mut walls: Vec<f64> = samples.iter().map(|sample| ms(sample.wall)).collect();
        let mut cpus: Vec<f64> = samples
            .iter()
            .filter_map(|sample| sample.cpu.map(ms_of))
            .collect();
        let (median, fastest) = median_fastest(&mut walls).expect("at least one round");
        format!(
            "{} rounds; clock median {median:.1} ms (fastest {fastest:.1}); {}; processes a run {}, of which gh {}",
            samples.len(),
            cpu_text(&mut cpus),
            range(samples.iter().filter_map(|sample| sample.processes)),
            range(samples.iter().map(|sample| sample.gh)),
        )
    }

    /// The brief's two parts in one process, as [`brief_parts_in_this_process`] prints them: the queue's time, the
    /// time of the sections of this machine, their CPU time with that of the processes they start, in units of 100 ns,
    /// and how many processes they start.
    pub struct Parts {
        queue: Duration,
        machine: Duration,
        cpu: Option<u64>,
        processes: Option<u32>,
    }

    impl Parts {
        const PREFIX: &str = "brief parts:";

        fn line(&self) -> String {
            format!(
                "{} {} {} {} {}",
                Self::PREFIX,
                self.queue.as_micros(),
                self.machine.as_micros(),
                self.cpu.map_or(-1, |cpu| i64::try_from(cpu).unwrap_or(-1)),
                self.processes.map_or(-1, i64::from),
            )
        }

        pub fn read(stdout: &str) -> Option<Parts> {
            let line = stdout
                .lines()
                .find_map(|line| line.split_once(Self::PREFIX).map(|(_, rest)| rest))?;
            let numbers: Vec<i64> = line
                .split_whitespace()
                .map(|n| n.parse().ok())
                .collect::<Option<_>>()?;
            let micros = |n: i64| Duration::from_micros(u64::try_from(n).unwrap_or(0));
            match numbers[..] {
                [queue, machine, cpu, processes] => Some(Parts {
                    queue: micros(queue),
                    machine: micros(machine),
                    cpu: u64::try_from(cpu).ok(),
                    processes: u32::try_from(processes).ok(),
                }),
                _ => None,
            }
        }

        pub fn summary(parts: &mut [Parts]) -> String {
            let mut queues: Vec<f64> = parts.iter().map(|part| ms(part.queue)).collect();
            let mut machines: Vec<f64> = parts.iter().map(|part| ms(part.machine)).collect();
            let mut cpus: Vec<f64> = parts
                .iter()
                .filter_map(|part| part.cpu.map(ms_of))
                .collect();
            let (queue, _) = median_fastest(&mut queues).expect("at least one round");
            let (median, fastest) = median_fastest(&mut machines).expect("at least one round");
            format!(
                "{} rounds; queue median {queue:.1} ms; second part clock median {median:.1} ms (fastest {fastest:.1}); \
                 {}; processes it starts {}",
                parts.len(),
                cpu_text(&mut cpus),
                range(parts.iter().filter_map(|part| part.processes)),
            )
        }
    }

    /// The brief's queue, then the sections of this machine, in this process, with what the test that starts it gave
    /// it: the second part's time on the clock and, on Windows, the CPU time of the job the harness put this process
    /// in, which holds the processes the second part starts. Without [`PARTS`] it does nothing: it is run by the
    /// timing test, in a process of its own, never by hand.
    #[test]
    #[ignore = "run by the timing test against the base, in a process of its own"]
    fn brief_parts_in_this_process() {
        if std::env::var_os(PARTS).is_none() {
            return;
        }
        let start = Instant::now();
        let (_, reader) = regia_runtime::load_queue(&regia_core::BriefOptions::default())
            .expect("the queue reads");
        let queue = start.elapsed();
        let before = Cost::of_tree();
        let start = Instant::now();
        let sections = reader.read();
        let machine = start.elapsed();
        let cost = Cost::of_tree().since(&before);
        std::hint::black_box(sections);
        let parts = Parts {
            queue,
            machine,
            cpu: cost.cpu,
            processes: cost.processes,
        };
        println!("{}", parts.line());
    }

    pub use os::enter_a_job;
    use os::{own, tree};

    #[cfg(windows)]
    mod os {
        use std::ffi::c_void;

        /// `JOBOBJECT_BASIC_ACCOUNTING_INFORMATION`.
        #[repr(C)]
        #[derive(Default)]
        struct Accounting {
            total_user: i64,
            total_kernel: i64,
            this_period_user: i64,
            this_period_kernel: i64,
            page_faults: u32,
            total_processes: u32,
            active_processes: u32,
            terminated_processes: u32,
        }

        #[repr(C)]
        #[derive(Default, Clone, Copy)]
        struct FileTime {
            low: u32,
            high: u32,
        }

        impl FileTime {
            fn units(self) -> u64 {
                (u64::from(self.high) << 32) | u64::from(self.low)
            }
        }

        /// `JobObjectBasicAccountingInformation`.
        const BASIC_ACCOUNTING: i32 = 1;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> *mut c_void;
            fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
            fn QueryInformationJobObject(
                job: *mut c_void,
                class: i32,
                info: *mut c_void,
                length: u32,
                returned: *mut u32,
            ) -> i32;
            fn GetCurrentProcess() -> *mut c_void;
            fn GetProcessTimes(
                process: *mut c_void,
                creation: *mut FileTime,
                exit: *mut FileTime,
                kernel: *mut FileTime,
                user: *mut FileTime,
            ) -> i32;
        }

        /// Puts this process in a job of its own, nested in the one it is in, if any. The handle is left open for the
        /// life of the process.
        pub fn enter_a_job() {
            // SAFETY: a job created here, and the pseudo handle of this process, which needs no closing.
            unsafe {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                assert!(!job.is_null(), "{}", std::io::Error::last_os_error());
                assert!(
                    AssignProcessToJobObject(job, GetCurrentProcess()) != 0,
                    "{}",
                    std::io::Error::last_os_error()
                );
            }
        }

        /// The CPU time of every process the job of this process has had, the ended ones too, and how many: with no
        /// handle the query is on the job this process is in, the innermost one.
        pub fn tree() -> Option<(u64, u32)> {
            let mut info = Accounting::default();
            let size = u32::try_from(size_of::<Accounting>()).expect("a small struct");
            // SAFETY: a struct of the size given, written by the call.
            let done = unsafe {
                QueryInformationJobObject(
                    std::ptr::null_mut(),
                    BASIC_ACCOUNTING,
                    (&raw mut info).cast(),
                    size,
                    std::ptr::null_mut(),
                )
            };
            let cpu = u64::try_from(info.total_user.checked_add(info.total_kernel)?).ok()?;
            (done != 0).then_some((cpu, info.total_processes))
        }

        /// This process's own CPU time, user and kernel.
        pub fn own() -> Option<u64> {
            let mut times = [FileTime::default(); 4];
            let [creation, exit, kernel, user] = &mut times;
            // SAFETY: the pseudo handle of this process and four structs written by the call.
            let done =
                unsafe { GetProcessTimes(GetCurrentProcess(), creation, exit, kernel, user) };
            (done != 0).then(|| times[2].units() + times[3].units())
        }
    }

    #[cfg(not(windows))]
    mod os {
        pub fn enter_a_job() {}

        pub fn tree() -> Option<(u64, u32)> {
            None
        }

        pub fn own() -> Option<u64> {
            None
        }
    }
}
