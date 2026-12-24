//! #446: the writes of the plan in the binary, against the prototype.
//!
//! - **The cases** (Acceptance 1): the binary with no prototype, so the native engine answers, on each case
//!   of a ported write of the `task` family, gives the prototype's exit code, its JSON through the table or
//!   its Italian text, its writes to the tracker in order, and the rows of the state database a case
//!   records. stderr is each side's own words: both are empty or both are not. Where a case lists them
//!   below, its calls to `gh`, reads included, are checked too.
//! - **T11**: a closing status writes the status a second time, three seconds after the first.
//! - **The control** (Acceptance 2): a recording with two writes swapped does not compare equal.
//!
//! Against a copy of the prototype, named by `REGIA_HOME` (`git archive` of the dossier's `tools/` and
//! `policies/`), locally:
//!
//!     REGIA_HOME=<copy> cargo test -p regia-conformance --test task_writes -- --ignored
//!
//! - **The calls.** The prototype, run on each case, calls `gh` as the product does: the same calls, reads
//!   included, in the same order, and the same writes. The walk of the cursors before a read of the list is
//!   the product's own (#572) and is left out, as in `project_writes` and `project_field`; so is the product's read of
//!   the repo's labels before a write that names a base label.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use regia_conformance::in_threads::in_threads;
use regia_conformance::{
    Case, CliRun, FIXTURE_NOW, Recorded, fixed_now_driver, fixture_for_python, fixture_for_rust,
    fixtures_root, json_diff, lf, log_var, place_args, prepare_case_state, prepare_dossier,
    prepare_state_dir, read_json, regia_binary, run_case_on_dossier, state_rows, translate_python,
    writes_of_run,
};
use regia_exec::{Pin, Program, python};
use regia_facade::PROTOTYPE_LIMITS;
use regia_identity::{env_var, prototype_env_var};
use serde_json::{Value, json};

/// The writes of the `task` family this binary runs natively.
const PORTED: [&str; 7] = [
    "task status",
    "task unblock",
    "task new",
    "task maturity",
    "task block",
    "task parent",
    "task move",
];

/// The calls to `gh` of some cases, reads included, which the tests check without the prototype: by kind
/// as the fake logs them. The cross test checks every case against the prototype's own.
const CALLS: [(&str, &[&str]); 7] = [
    (
        "status-done",
        &[
            "issue 3",
            "mutation closeIssue",
            "node ISSUE_3",
            "mutation updateProjectV2ItemFieldValue",
            "node ISSUE_3",
            "mutation updateProjectV2ItemFieldValue",
        ],
    ),
    (
        "status-approved-text",
        &[
            "issue 8",
            "node ISSUE_8",
            "mutation updateProjectV2ItemFieldValue",
        ],
    ),
    (
        "status-not-in-project",
        &[
            "issue 8",
            "node ISSUE_8",
            "mutation addProjectV2ItemById",
            "mutation updateProjectV2ItemFieldValue",
        ],
    ),
    (
        "status-comment-owner",
        &[
            "issue 5",
            "node ISSUE_5",
            "mutation updateProjectV2ItemFieldValue",
            "issue view",
            "issue comment",
        ],
    ),
    ("status-missing", &["issue 77"]),
    (
        "unblock-one-text",
        &[
            "blockers 5 0",
            "issue 5",
            "issue 3",
            "mutation removeBlockedBy",
            "issue view",
            "issue comment",
        ],
    ),
    (
        "unblock-paged",
        &[
            "blockers 5 0",
            "blockers 5 1",
            "blockers 5 2",
            "issue 5",
            "issue 7",
            "mutation removeBlockedBy",
            "issue view",
            "issue comment",
        ],
    ),
];

/// The cases of the ported writes.
fn cases() -> Vec<Case> {
    Case::of_family("task")
        .into_iter()
        .filter(|case| PORTED.contains(&case.command_name().as_str()))
        .collect()
}

/// The real binary on `case`, natively: no prototype is named, so the table's group falls back on it. Its
/// text is Italian, the prototype's language.
fn native(label: &str, case: &Case) -> CliRun {
    run_case_on_dossier(label, case, |_| vec![(env_var("LANG"), "it".into())])
}

/// The calls the fake `gh` answered in a run, reads included, by kind.
fn gh_calls(state: &Path, file: &str) -> Vec<String> {
    let log = fs::read_to_string(state.join(file)).unwrap_or_default();
    log.lines().map(str::to_owned).collect()
}

/// Every way the native run differs from what the prototype did on `case`, whose writes are `writes`.
fn differences(case: &Case, run: &CliRun, writes: &[Value]) -> Vec<String> {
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
                out.push(format!("stdout: rust printed no JSON ({error}): {stdout}"))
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
            &Value::Array(writes.to_vec()),
        )
        .into_iter()
        .map(|line| format!("writes {line}")),
    );
    if let Some((_, calls)) = CALLS.iter().find(|(name, _)| *name == case.name) {
        let rust = gh_calls(&run.state, "fake-gh/calls.log");
        if rust != *calls {
            out.push(format!("gh calls: rust {rust:?}, expected {calls:?}"));
        }
    }
    if case.spec.state_after {
        let python = case.state_after().unwrap_or(Value::Null);
        out.extend(
            json_diff(&state_rows(&run.state), &python)
                .into_iter()
                .map(|line| format!("state {line}")),
        );
    }
    out
}

/// Acceptance 1: each case of a ported write, natively, is what the prototype did. Each case is on folders of its
/// own (`native-<case>`; the other tests of the file take other labels), so the cases share a few threads; every
/// case that differs is named, in the cases' order.
#[test]
fn every_write_case_natively_gives_the_prototype_s_outcome() {
    let cases = cases();
    assert!(
        cases.len() >= 30,
        "the cases of the writes are missing: {}",
        cases.len()
    );
    let ran = AtomicUsize::new(0);
    let outcomes = in_threads(&cases, |case| {
        ran.fetch_add(1, Ordering::SeqCst);
        let run = native(&format!("native-{}", case.name), case);
        differences(case, &run, &case.writes())
    });
    assert_eq!(
        ran.load(Ordering::SeqCst),
        ported_cases_on_disk(),
        "every case on disk of a ported write, once"
    );
    let failures: Vec<String> = cases
        .iter()
        .zip(outcomes)
        .filter_map(|(case, outcome)| match outcome {
            Ok(diff) if diff.is_empty() => None,
            Ok(diff) => Some(format!("case {}:\n{}", case.name, diff.join("\n"))),
            Err(panic) => Some(format!("case {}: panicked: {panic}", case.name)),
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// The cases of the `task` family on disk that run a ported write, counted from the files as JSON, apart from
/// [`Case::of_family`] and the table's command names; the others, the declared exclusion, are the family's reads.
fn ported_cases_on_disk() -> usize {
    let dir = fixtures_root().join("task").join("cases");
    let (mut ported, mut reads) = (0, 0);
    for entry in fs::read_dir(&dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display())) {
        let path = entry.expect("a case").path();
        if !path.is_dir() {
            continue;
        }
        let file: Value = read_json(&path.join("case.json"));
        let word = |index: usize| file["args"][index].as_str().unwrap_or_default().to_owned();
        if PORTED.contains(&format!("{} {}", word(0), word(1)).as_str()) {
            ported += 1;
        } else {
            assert!(
                ["list", "show"].contains(&word(1).as_str()),
                "{}: neither a ported write nor a read",
                path.display()
            );
            reads += 1;
        }
    }
    assert!(reads > 0, "the family's reads are missing");
    ported
}

/// The pause of T11 between the two writes of a closing status.
const PAUSE: Duration = Duration::from_secs(3);

/// How a write of the status is in the fake `gh`'s calls log.
const STATUS_WRITE: &str = "mutation updateProjectV2ItemFieldValue";

/// The calls a run made to the fake `gh`, each with the instant it came, as the fake stamps them (#657).
fn stamps(run: &CliRun) -> Vec<(String, SystemTime)> {
    let text = fs::read_to_string(run.state.join("fake-gh").join("stamps.jsonl"))
        .expect("the fake's stamps");
    text.lines()
        .map(|line| {
            let stamp: Value = serde_json::from_str(line).expect("a stamp is JSON");
            let at = stamp["at_us"].as_u64().expect("its instant");
            let call = stamp["call"].as_str().expect("its call").to_owned();
            (call, UNIX_EPOCH + Duration::from_micros(at))
        })
        .collect()
}

fn updates(run: &CliRun) -> usize {
    run.writes
        .iter()
        .filter(|write| write["mutation"] == "updateProjectV2ItemFieldValue")
        .count()
}

/// T11: done writes the status, waits three seconds, and writes it again; a status that does not close
/// writes it once, without the pause.
///
/// Both halves read when each call to `gh` came, as the fake stamps it, and not how long the command took with
/// its fixture: on a busy machine a command without any pause took more than three seconds (#657).
/// - The pause sits between the two writes of the status, so the second came three seconds or more after the
///   first. A busy machine only makes that gap longer.
/// - Without closing, no place in the run has a gap of three seconds: between two calls, or between the last call
///   and the end of the run, where a pause after the only write would be. A busy machine can stretch a gap past
///   three seconds without a pause, so each place is judged on its shortest gap in up to five attempts, which
///   make the same calls. A pause sits at one place and stretches it in every attempt, so the test fails after
///   the fifth. It still reads a clock: on a machine starved to a ninth of a CPU the gaps between two calls
///   passed three seconds without any pause (#657).
#[test]
fn a_closing_status_is_written_again_after_three_seconds() {
    let done = native("native-t11-done", &Case::named("status-done"));
    assert_eq!(done.exit, Some(0), "{}", done.stderr);
    assert_eq!(updates(&done), 2);
    let writes: Vec<SystemTime> = stamps(&done)
        .into_iter()
        .filter(|(call, _)| call == STATUS_WRITE)
        .map(|(_, at)| at)
        .collect();
    let [first, second] = writes[..] else {
        panic!("two writes of the status in the stamps: {writes:?}");
    };
    let gap = second.duration_since(first).unwrap_or_default();
    assert!(
        gap >= PAUSE,
        "the second write came {gap:?} after the first"
    );
    // For each place in the run (between two calls, or after the last), the shortest gap seen there.
    let mut shortest: Vec<Duration> = Vec::new();
    let mut calls: Option<Vec<String>> = None;
    for attempt in 1..=5 {
        let approved = native(
            &format!("native-t11-approved-{attempt}"),
            &Case::named("status-approved-text"),
        );
        let ended = SystemTime::now();
        assert_eq!(
            (approved.exit, updates(&approved)),
            (Some(0), 1),
            "{}",
            approved.stderr
        );
        let (names, mut instants): (Vec<String>, Vec<SystemTime>) =
            stamps(&approved).into_iter().unzip();
        assert!(!instants.is_empty(), "the run called gh");
        assert_eq!(
            calls.get_or_insert_with(|| names.clone()),
            &names,
            "every attempt makes the same calls"
        );
        instants.push(ended);
        let gaps = instants
            .windows(2)
            .map(|pair| pair[1].duration_since(pair[0]).unwrap_or_default());
        if shortest.is_empty() {
            shortest = gaps.collect();
        } else {
            for (seen, gap) in shortest.iter_mut().zip(gaps) {
                *seen = (*seen).min(gap);
            }
        }
        if shortest.iter().all(|gap| *gap < PAUSE) {
            return;
        }
    }
    panic!(
        "no pause without closing: a place in the run had a gap of three seconds or more in every attempt, the shortest at each place {shortest:?}"
    );
}

/// Acceptance 2: the comparison sees the order of the writes. With the close and the first write of the
/// status swapped in the recording, the same native run no longer compares equal.
#[test]
fn a_write_out_of_order_fails_the_comparison() {
    let case = Case::named("status-done");
    let mut swapped = case.writes();
    swapped.swap(0, 1);
    let run = native("native-control-swapped", &case);
    assert!(
        differences(&case, &run, &case.writes()).is_empty(),
        "the run itself compares equal"
    );
    let diff = differences(&case, &run, &swapped);
    println!("the control's differences:\n{}", diff.join("\n"));
    assert!(
        diff.iter().any(|line| line.starts_with("writes ")),
        "a swap must show: {diff:?}"
    );
}

/// #445/V5: each of the seven writes records its line in the sessions' log, with the prototype's words for
/// the command, its project and its issue, after the parser's checks and before the command's own refusals.
#[test]
fn each_write_records_its_line_in_the_sessions_log() {
    let dir = prepare_state_dir("native-task-activity");
    let runs: [(&str, Value); 8] = [
        ("status-approved-text", json!(["task stato", null, 8])),
        ("unblock-one-text", json!(["task sblocca", null, 5])),
        ("unblock-by-not-a-number", json!(["task sblocca", null, 4])),
        ("new-blocked", json!(["task new", "alpha", null])),
        ("maturity-ready", json!(["task maturita", null, 3])),
        ("block-two-text", json!(["task blocca", null, 4])),
        ("parent-orphan-text", json!(["task padre", null, 2])),
        ("move-beta", json!(["task sposta", "beta", 4])),
    ];
    for (name, _) in &runs {
        let case = Case::named(name);
        let responses = if case.responses_path().is_file() {
            case.responses_path()
        } else {
            Case::named("status-done").responses_path()
        };
        let (launch, _) = fixture_for_rust(
            regia_exec::harness::launch(&regia_binary(), &case.spec.args, &dir),
            &responses,
            &dir,
        );
        let output = launch
            .env("CLAUDE_CODE_SESSION_ID", "claude-1")
            .run()
            .expect("run regia");
        assert_eq!(
            output.status.code(),
            Some(i32::from(case.spec.exit)),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let folder = dir.join("dichiarazioni");
    let mut lines: Vec<Value> = Vec::new();
    for entry in fs::read_dir(&folder).expect("the log's folder") {
        let text = fs::read_to_string(entry.expect("an entry").path()).expect("a log file");
        lines.extend(
            text.lines()
                .map(|line| serde_json::from_str::<Value>(line).expect("a JSON line")),
        );
    }
    let field = |event: &Value, key: &str| event.get(key).cloned().unwrap_or(Value::Null);
    let mut summary: Vec<Value> = lines
        .iter()
        .map(|event| {
            json!([
                event["comando"],
                field(event, "progetto"),
                field(event, "task")
            ])
        })
        .collect();
    let mut expected: Vec<Value> = runs.iter().map(|(_, line)| line.clone()).collect();
    summary.sort_by_key(Value::to_string);
    expected.sort_by_key(Value::to_string);
    assert_eq!(summary, expected);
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

/// `regia.py` of the copy at the fixtures' instant, as `record` starts it, on the case's state and
/// responses, with its session; the fake `gh` logs its calls in `python-calls.log`.
fn prototype_run(home: &Path, case: &Case, dir: &Path) -> (Option<i32>, String) {
    let argv = case.spec.python.clone().expect("a case of the facade");
    let argv = case.spec.dossier.as_ref().map_or_else(
        || argv.clone(),
        |spec| place_args(&argv, &prepare_dossier(dir, spec)),
    );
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

/// The calls: the prototype, run on each case of a ported write, calls `gh` as the product does, reads
/// included, in the same order, and writes the same. Every case runs, and the test lists all those that differ,
/// as the live test of the facade does: a difference in one case hides none of the others (#454/V5 of the dossier).
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_prototype_calls_gh_as_the_product_does_on_each_write_case() {
    let home = prototype();
    let cases = cases();
    let mut differ = Vec::new();
    for case in &cases {
        let dir = prepare_case_state(&format!("python-calls-{}", case.name), case);
        let (exit, stderr) = prototype_run(&home, case, &dir);
        let mut diff = Vec::new();
        if exit != Some(i32::from(case.spec.exit)) {
            diff.push(format!(
                "exit: python {exit:?}, recorded {}; stderr: {}",
                case.spec.exit,
                stderr.trim()
            ));
        }
        let rust = native(&format!("native-calls-{}", case.name), case);
        let python = gh_calls(&dir, "python-calls.log");
        let rust_calls: Vec<String> = gh_calls(&rust.state, "fake-gh/calls.log")
            .into_iter()
            .filter(|call| {
                !call.contains("-walk ")
                    && !(call.starts_with("api GET repos/") && call.contains("/labels?"))
            })
            .collect();
        if rust_calls != python {
            diff.push(format!("calls: rust {rust_calls:?}, python {python:?}"));
        }
        diff.extend(
            json_diff(
                &Value::Array(rust.writes.clone()),
                &Value::Array(writes_of_run(&dir)),
            )
            .into_iter()
            .map(|line| format!("writes {line}")),
        );
        if diff.is_empty() {
            println!(
                "{}: exit {exit:?}, {} calls, {} writes, as the product",
                case.name,
                python.len(),
                rust.writes.len()
            );
        } else {
            differ.push(format!("case {}:\n{}", case.name, diff.join("\n")));
        }
    }
    assert!(
        differ.is_empty(),
        "{} of {} cases differ from the prototype:\n{}",
        differ.len(),
        cases.len(),
        differ.join("\n\n")
    );
    println!("{} cases, as the product", cases.len());
}
