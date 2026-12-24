//! #445: the signature of a comment, `comment` and `declare` in the binary, against the prototype.
//!
//! - **The signature** (M1, M2 of the conformance study): the vectors of the prototype's
//!   `test_firma_commenti.py`, byte for byte, on the product's one signer and one reader.
//! - **The cases** (Acceptance 2): the binary with no prototype, so the native engine answers, on each case
//!   of `comment` and `declare`, gives the prototype's exit code, its JSON through the table or its Italian
//!   text, its writes to the tracker in order, its calls to `gh`, reads included, and the rows of the state
//!   database a case records. The normalizations, declared: stderr is each side's own words, so both are
//!   empty or both are not; a body on stdin has its line breaks as LF, as in every case of the harness.
//!
//! Against a copy of the prototype, named by `REGIA_HOME` (`git archive` of the dossier's `tools/` and
//! `policies/`), locally:
//!
//!     REGIA_HOME=<copy> cargo test -p regia-conformance --test comment_cross -- --ignored
//!
//! - **Acceptance 1.** The comments the product writes, one per role, are read by the prototype's own
//!   `ruolo_firma`, and its real `precheck.py`, reading them from the tracker, counts only the owner's as an
//!   answer. A marker broken by hand makes a comment the owner's again: the control.
//! - **X.** The step the prototype opens takes the id of the comment the product writes in that session,
//!   and the prototype's step end copies it into the events cursor, where the precheck reads it: a comment
//!   with that id is not new, even unsigned. The same with the product's step around it.
//! - **The calls.** The prototype, run on each case of `comment`, makes the calls to `gh` the product makes.

use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{
    Case, CliRun, FIXTURE_NOW, Recorded, StateRow, fixed_now_driver, fixture_for_python,
    fixture_for_rust, json_diff, lf, log_var, place_args, prepare_case_state, prepare_dossier,
    prepare_state_dir, regia_binary, run_case_on_dossier, state_rows, translate_python,
    workspace_root, write_state, writes_of_run,
};
use regia_core::{SignatureRole, sign, signature_role};
use regia_exec::{Pin, Program, python};
use regia_facade::PROTOTYPE_LIMITS;
use regia_identity::{env_var, prototype_env_var};
use serde_json::{Value, json};

/// The session of the prototype's `TestFirma`.
const SESSION: &str = "sess-orchestratore";

fn marker(role: &str, session: &str) -> String {
    format!("<!-- regia:autore ruolo={role} sessione={session} -->")
}

/// The vectors of `TestRuoloFirma`, through the product's one reader of the marker (M2). The prototype's
/// twelfth, a body that is `None`, has no counterpart in a `&str`.
#[test]
fn the_marker_reads_as_the_prototype_reads_it() {
    let cases: [(&str, Option<&str>); 11] = [
        (
            "x\n<!-- regia:autore ruolo=worker sessione=a -->",
            Some("worker"),
        ),
        (
            "x\n<!-- regia:autore ruolo=titolare sessione=- -->\n\n  \n",
            Some("titolare"),
        ),
        ("x\n<!--regia:autore  ruolo=chat-->", Some("chat")),
        (
            "x\n<!-- regia:autore ruolo=orchestratore -->",
            Some("orchestratore"),
        ),
        ("x", None),
        ("", None),
        (
            "<!-- regia:autore ruolo=worker sessione=a -->\nsegue testo",
            None,
        ),
        ("x\n<!-- regia:autore ruolo= sessione=a -->", None),
        ("x\n<!-- regia:autore sessione=a -->", None),
        ("x\n<!-- regia:autore ruolo=worker sessione=a", None),
        ("x <!-- regia:autore ruolo=worker -->", None),
    ];
    for (body, role) in cases {
        assert_eq!(signature_role(body).as_deref(), role, "{body:?}");
    }
}

/// The bodies of `TestFirma`, from the product's signer: each role's visible line and marker, the session
/// as `-` without one, a body already signed left as it is, a marker quoted in the middle signed after it.
#[test]
fn the_signature_is_the_prototype_s_byte_for_byte() {
    use SignatureRole::{Chat, Orchestrator, Owner, Worker};
    assert_eq!(
        sign("ciao", Chat, Some(SESSION)),
        format!("ciao\n\n— regia · chat\n{}", marker("chat", SESSION))
    );
    assert_eq!(
        sign("ciao", Worker, Some(SESSION)),
        format!("ciao\n\n— regia · worker\n{}", marker("worker", SESSION))
    );
    assert_eq!(
        sign("per #7 scelgo A", Owner, Some(SESSION)),
        format!(
            "per #7 scelgo A\n\n— il titolare, via chat\n{}",
            marker("titolare", SESSION)
        )
    );
    assert_eq!(
        sign("ciao", Orchestrator, Some(SESSION)),
        format!(
            "ciao\n\n— regia · orchestratore\n{}",
            marker("orchestratore", SESSION)
        )
    );
    assert_eq!(
        sign("x", Chat, None).lines().last(),
        Some(marker("chat", "-").as_str())
    );
    let already = "ciao\n\n— regia · worker\n<!-- regia:autore ruolo=worker sessione=abc -->\n";
    assert_eq!(sign(already, Chat, Some(SESSION)), already);
    let quoted = sign(
        "il marcatore è `<!-- regia:autore ruolo=x -->`\naltro testo",
        Chat,
        Some(SESSION),
    );
    assert_eq!(
        (
            quoted.matches("regia:autore").count(),
            signature_role(&quoted).as_deref()
        ),
        (2, Some("chat"))
    );
    assert!(
        sign("dal file\n", Worker, Some(SESSION))
            .starts_with("dal file\n\n— regia · worker\n<!-- regia:autore ruolo=worker")
    );
    for role in SignatureRole::ALL {
        let word = role.word();
        assert_eq!(
            signature_role(&sign("x", role, Some(SESSION))).as_deref(),
            Some(word)
        );
    }
}

/// The real binary on `case`, natively: no prototype is named, so the table's group falls back on it. Its
/// text is Italian, the prototype's language.
fn native(label: &str, case: &Case) -> CliRun {
    run_case_on_dossier(label, case, |_| vec![(env_var("LANG"), "it".into())])
}

/// The calls the fake `gh` answered in a run, reads included, by their two words.
fn gh_calls(run: &CliRun) -> Vec<String> {
    let log = fs::read_to_string(run.state.join("fake-gh").join("calls.log")).unwrap_or_default();
    log.lines().map(str::to_owned).collect()
}

/// Every way the native run differs from what the prototype did on `case`, and from the calls it makes.
fn native_differences(case: &Case, run: &CliRun, calls: &[&str]) -> Vec<String> {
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
            &Value::Array(case.writes()),
        )
        .into_iter()
        .map(|line| format!("writes {line}")),
    );
    if gh_calls(run) != calls {
        out.push(format!(
            "gh calls: rust {:?}, expected {calls:?}",
            gh_calls(run)
        ));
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

/// The calls the prototype makes for a case of `comment`: the labels, then the comment, unless it stops
/// before them.
fn comment_calls(case: &Case) -> Vec<&'static str> {
    if case.spec.exit == 0 {
        vec!["issue view", "issue comment"]
    } else {
        Vec::new()
    }
}

/// Acceptance 2 on `comment`: each case, natively, is what the prototype did, its calls to `gh` included.
#[test]
fn every_comment_case_natively_gives_the_prototype_s_outcome() {
    let cases = Case::of_family("comment");
    assert!(
        cases.len() >= 5,
        "the cases of `comment` are missing: {}",
        cases.len()
    );
    for case in &cases {
        let run = native(&format!("native-{}", case.name), case);
        let diff = native_differences(case, &run, &comment_calls(case));
        assert!(diff.is_empty(), "case {}:\n{}", case.name, diff.join("\n"));
    }
}

/// The session that holds the step in the proofs across the languages.
const STEP_SESSION: &str = "session-of-the-step";
/// Any other session.
const OTHER_SESSION: &str = "session-of-a-worker";

/// A run's exit code, stdout and stderr.
type Ran = (Option<i32>, String, String);

fn ran(output: regia_exec::Output) -> Ran {
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn v1() -> toml::Table {
    let path = workspace_root()
        .join("crates")
        .join("regia-store")
        .join("formats")
        .join("store_v1.toml");
    toml::from_str(&fs::read_to_string(path).expect("the v1 state format")).expect("TOML")
}

fn name(section: &str, key: &str) -> String {
    v1()[section][key]
        .as_str()
        .unwrap_or_else(|| panic!("{section}.{key} in the v1 format"))
        .to_owned()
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

/// The variables of a run in `session`, Claude's.
fn in_session(session: Option<&str>) -> Vec<(&'static str, &str)> {
    session
        .map(|session| ("CLAUDE_CODE_SESSION_ID", session))
        .into_iter()
        .collect()
}

/// The product with no prototype, on the state folder `dir` and the tracker of `responses`, in `session`.
fn product(dir: &Path, responses: &Path, session: Option<&str>, args: &[&str]) -> Ran {
    product_with(dir, responses, &in_session(session), args)
}

/// [`product`] with the variables `env`.
fn product_with(dir: &Path, responses: &Path, env: &[(&str, &str)], args: &[&str]) -> Ran {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let (launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&regia_binary(), &args, dir),
        responses,
        dir,
    );
    ran(env
        .iter()
        .fold(launch, |launch, (name, value)| launch.env(name, value))
        .run()
        .expect("run regia"))
}

/// A Python script of the prototype's copy, `regia.py` at the fixtures' instant as `record` starts it, on
/// `dir` and `responses`, in `session`; the fake `gh` logs its calls in `log`.
fn python_run(
    home: &Path,
    dir: &Path,
    responses: &Path,
    session: Option<&str>,
    script: &Path,
    args: &[&str],
    log: &Path,
) -> Ran {
    python_with(
        home,
        dir,
        responses,
        &in_session(session),
        script,
        args,
        log,
    )
}

/// [`python_run`] with the variables `env`.
fn python_with(
    home: &Path,
    dir: &Path,
    responses: &Path,
    env: &[(&str, &str)],
    script: &Path,
    args: &[&str],
    log: &Path,
) -> Ran {
    let interpreter = Pin::resolve(Program::Python).expect("a Python interpreter");
    let mut argv: Vec<String> = python::FLAGS.map(str::to_owned).to_vec();
    let text = script.display().to_string();
    if script.file_name().is_some_and(|file| file == "regia.py") {
        argv.extend([
            fixed_now_driver().display().to_string(),
            text,
            FIXTURE_NOW.to_owned(),
        ]);
    } else {
        argv.push(text);
    }
    argv.extend(args.iter().map(|arg| (*arg).to_owned()));
    let launch = regia_exec::harness::program(&interpreter, &argv, home).limits(PROTOTYPE_LIMITS);
    let launch = fixture_for_python(launch, responses, dir).env(&log_var(), log);
    ran(env
        .iter()
        .fold(launch, |launch, (name, value)| launch.env(name, value))
        .run()
        .expect("run the prototype"))
}

/// `regia.py <args>` of the copy.
fn prototype_regia(
    home: &Path,
    dir: &Path,
    responses: &Path,
    session: Option<&str>,
    args: &[&str],
) -> Ran {
    python_run(
        home,
        dir,
        responses,
        session,
        &home.join("tools").join("regia.py"),
        args,
        &dir.join("python-calls.log"),
    )
}

/// The prototype's own reader of the signature, `ruolo_firma`, on each body.
fn prototype_roles(home: &Path, dir: &Path, bodies: &[String]) -> Vec<Option<String>> {
    let script = dir.join("roles.py");
    let text = [
        "# Written by the conformance test of #445: the prototype's reader of the signature, on the product's bodies.",
        "import json, sys",
        "sys.path.insert(0, sys.argv[1])",
        "import regia",
        "bodies = json.load(open(sys.argv[2], encoding=\"utf-8\"))",
        "print(json.dumps([regia.ruolo_firma(body) for body in bodies]))",
    ];
    fs::write(&script, text.join("\n") + "\n").expect("the script");
    let input = dir.join("bodies.json");
    fs::write(&input, serde_json::to_string(bodies).expect("JSON")).expect("the bodies");
    let tools = home.join("tools").display().to_string();
    let empty = dir.join("no-responses.json");
    fs::write(&empty, "{}").expect("empty responses");
    let args = [tools.as_str(), &input.display().to_string()];
    let (exit, stdout, stderr) = python_run(
        home,
        dir,
        &empty,
        None,
        &script,
        &args,
        &dir.join("roles.log"),
    );
    assert_eq!(
        exit,
        Some(0),
        "the prototype's reader\nstdout: {stdout}\nstderr: {stderr}"
    );
    serde_json::from_str(stdout.trim()).expect("JSON")
}

/// The responses of the comment's scenario, with #5's comments as `comments` (id, body), each created after
/// the events cursor's instant; written in `dir`.
fn responses_with_comments(dir: &Path, comments: &[(u64, &str)]) -> PathBuf {
    let text =
        fs::read_to_string(Case::named("comment-owner").responses_path()).expect("responses");
    let mut responses: Value = serde_json::from_str(&text).expect("JSON");
    let nodes: Vec<Value> = comments
        .iter()
        .enumerate()
        .map(|(i, (id, body))| {
            let url = format!("https://tracker.invalid/issues/5#issuecomment-{id}");
            json!({"databaseId": id, "createdAt": format!("2026-01-10T09:00:{:02}Z", i + 10), "body": body, "url": url})
        })
        .collect();
    responses["issues"]["5"]["comments"]["nodes"] = Value::Array(nodes);
    // A comment moves its issue's `updatedAt`, as on GitHub: the prototype's precheck does not read the comments of an
    // issue in Decision left as it was since the cursor.
    let mut touched = false;
    for page in responses["issue_pages"].as_array_mut().expect("the pages") {
        let issues = page["repository"]["issues"]["nodes"].as_array_mut();
        for issue in issues.expect("the issues of a page") {
            if issue["number"] == 5 {
                issue["updatedAt"] = json!("2026-01-10T09:01:00Z");
                touched = true;
            }
        }
    }
    assert!(touched, "the list holds #5");
    let path = dir.join("responses-with-comments.json");
    fs::write(&path, serde_json::to_string(&responses).expect("JSON")).expect("the responses");
    path
}

/// The events cursor of alpha: begun before the comments, with `own` as the step's own comments.
fn events_cursor(dir: &Path, own: &[u64]) {
    let cursor = json!({
        name("cursor", "value"): {
            name("events", "version"): 1,
            name("events", "t"): "2026-01-10T09:00:00Z",
            name("events", "own"): {name("events", "comments"): own},
        },
        name("cursor", "updated"): "2026-01-10T09:00:00.000+00:00",
    });
    write_state(
        dir,
        &[StateRow {
            kind: name("kinds", "cursor"),
            key: "alpha".to_owned(),
            doc: cursor,
        }],
    );
}

/// The answers the prototype's real precheck counts on alpha, reading `responses`.
fn precheck_answers(home: &Path, dir: &Path, responses: &Path) -> i64 {
    let script = home.join("tools").join("precheck.py");
    let (exit, stdout, stderr) = python_run(
        home,
        dir,
        responses,
        None,
        &script,
        &["--progetto", "alpha"],
        &dir.join("precheck.log"),
    );
    assert!(
        matches!(exit, Some(0 | 3)),
        "the precheck ended with {exit:?}\nstdout: {stdout}\nstderr: {stderr}"
    );
    let last = stdout
        .lines()
        .rev()
        .find(|line| line.starts_with('{'))
        .unwrap_or_else(|| panic!("no outcome line: {stdout}"));
    let outcome: Value = serde_json::from_str(last).expect("the outcome line is JSON");
    let alpha = outcome["payload"]["progetti"]
        .as_array()
        .and_then(|projects| projects.iter().find(|project| project["id"] == "alpha"));
    alpha
        .and_then(|alpha| alpha["gate"].as_i64())
        .unwrap_or_else(|| panic!("no count of answers for alpha: {last}"))
}

/// The open step of alpha, `session`'s, as the prototype writes it.
fn open_step(session: &str) -> StateRow {
    let doc = json!({
        name("cursor", "value"): {
            name("step", "version"): 1,
            name("step", "holder"): session,
            name("step", "session"): session,
            name("step", "t"): "2026-01-10T08:30:00Z",
            name("step", "comments"): [],
        },
        name("cursor", "updated"): "2026-01-10T08:30:00.000+00:00",
    });
    StateRow {
        kind: name("kinds", "cursor"),
        key: format!("alpha:{}", name("cursor", "step")),
        doc,
    }
}

/// Acceptance 1: one comment per role, written by the product on #5, read by the prototype. Its reader of
/// the signature reads each role, and its precheck counts only the owner's as an answer; with a marker
/// broken by hand, that comment is the owner's again.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_precheck_tells_the_owner_s_comment_from_the_regia_s() {
    let home = prototype();
    let dir = prepare_state_dir("precheck-reads-the-product-s-signature");
    write_state(&dir, &[open_step(STEP_SESSION)]);
    let responses = Case::named("comment-owner").responses_path();
    let writes: [(&[&str], &str); 4] = [
        (
            &[
                "comment",
                "5",
                "--body",
                "Decisione: B.",
                "--on-behalf-of-owner",
            ],
            OTHER_SESSION,
        ),
        (
            &["comment", "5", "--body", "A report.", "--role", "worker"],
            OTHER_SESSION,
        ),
        (&["comment", "5", "--body", "A note."], OTHER_SESSION),
        (
            &[
                "comment",
                "5",
                "--body",
                "A step's note.",
                "--role",
                "worker",
            ],
            STEP_SESSION,
        ),
    ];
    for (args, session) in writes {
        let (exit, stdout, stderr) = product(&dir, &responses, Some(session), args);
        assert_eq!(
            exit,
            Some(0),
            "{args:?}\nstdout: {stdout}\nstderr: {stderr}"
        );
    }
    let bodies: Vec<String> = writes_of_run(&dir)
        .iter()
        .map(|write| write["stdin"].as_str().expect("a body on stdin").to_owned())
        .collect();
    assert_eq!(bodies.len(), 4, "one write per comment");
    let roles = prototype_roles(&home, &dir, &bodies);
    let expected =
        ["titolare", "worker", "chat", "orchestratore"].map(|role| Some(role.to_owned()));
    assert_eq!(
        roles, expected,
        "the prototype reads the role the product signed"
    );
    events_cursor(&dir, &[]);
    let numbered: Vec<(u64, &str)> = bodies
        .iter()
        .enumerate()
        .map(|(i, body)| (9301 + i as u64, body.as_str()))
        .collect();
    assert_eq!(
        precheck_answers(&home, &dir, &responses_with_comments(&dir, &numbered)),
        1,
        "only the owner's is an answer"
    );
    assert_eq!(
        precheck_answers(&home, &dir, &responses_with_comments(&dir, &numbered[1..])),
        0,
        "the regia's are not"
    );
    // The control: a worker's marker that does not read, and the comment is the owner's.
    let broken = bodies[1].replace("regia:autore", "regia:autor");
    let mut altered = numbered.clone();
    altered[1].1 = &broken;
    assert_eq!(
        precheck_answers(&home, &dir, &responses_with_comments(&dir, &altered)),
        2,
        "a broken marker is the owner's"
    );
}

/// X: the prototype opens the step of a session; the product comments in that session, reads the
/// prototype's step, signs as its orchestrator and records the id; the prototype's end copies the id into
/// the events cursor, and its precheck does not count a comment with that id, even unsigned. The same with
/// the product's own step around the comment.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_prototype_reads_the_comment_the_product_records_in_the_step() {
    let home = prototype();
    let responses = Case::named("comment-orchestrator").responses_path();
    for (label, prototype_s_step) in [("x-prototype-step", true), ("x-product-step", false)] {
        let dir = prepare_state_dir(label);
        let (exit, stdout, stderr) = if prototype_s_step {
            prototype_regia(
                &home,
                &dir,
                &responses,
                Some(STEP_SESSION),
                &["--json", "passo", "inizio", "--progetto", "alpha"],
            )
        } else {
            product(
                &dir,
                &responses,
                Some(STEP_SESSION),
                &["step", "start", "--project", "alpha", "--json"],
            )
        };
        assert_eq!(
            exit,
            Some(0),
            "{label}: the step opens\nstdout: {stdout}\nstderr: {stderr}"
        );
        let (exit, stdout, stderr) = product(
            &dir,
            &responses,
            Some(STEP_SESSION),
            &["comment", "5", "--body", "A step's note.", "--json"],
        );
        assert_eq!((exit, stderr.as_str()), (Some(0), ""), "{label}: {stdout}");
        let printed: Value = serde_json::from_str(&stdout).expect("JSON");
        assert_eq!(printed["id"], json!(9204), "{label}");
        let body = writes_of_run(&dir)[0]["stdin"]
            .as_str()
            .expect("the body")
            .to_owned();
        assert_eq!(
            prototype_roles(&home, &dir, &[body]),
            [Some("orchestratore".to_owned())],
            "{label}: the orchestrator's"
        );
        let (exit, stdout, stderr) = if prototype_s_step {
            prototype_regia(
                &home,
                &dir,
                &responses,
                Some(STEP_SESSION),
                &[
                    "--json",
                    "passo",
                    "fine",
                    "--progetto",
                    "alpha",
                    "--no-push",
                ],
            )
        } else {
            product(
                &dir,
                &responses,
                Some(STEP_SESSION),
                &[
                    "step",
                    "finish",
                    "--project",
                    "alpha",
                    "--no-push",
                    "--json",
                ],
            )
        };
        assert_eq!(
            exit,
            Some(0),
            "{label}: the step closes\nstdout: {stdout}\nstderr: {stderr}"
        );
        let closed: Value = serde_json::from_str(&stdout).expect("JSON");
        let own = if prototype_s_step {
            &closed["cursore"]["propri"]["commenti"]
        } else {
            &closed["cursor"]["own"]["comments"]
        };
        assert_eq!(
            own,
            &json!([9204]),
            "{label}: the end copies the product's id"
        );
        let unsigned = [(9204, "Unsigned, and the step's own.")];
        assert_eq!(
            precheck_answers(&home, &dir, &responses_with_comments(&dir, &unsigned)),
            0,
            "{label}: not new, by its id"
        );
        let another = [(9205, "Unsigned, and not the step's.")];
        assert_eq!(
            precheck_answers(&home, &dir, &responses_with_comments(&dir, &another)),
            1,
            "{label}: the control"
        );
    }
}

/// Acceptance 2, the calls: the prototype, on each case of `comment`, calls `gh` as the product does, reads
/// included, in the same order.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_prototype_calls_gh_as_the_product_does_on_each_comment_case() {
    let home = prototype();
    for case in Case::of_family("comment") {
        let dir = prepare_case_state(&format!("python-calls-{}", case.name), &case);
        let argv = case.spec.python.clone().expect("a case of the facade");
        let argv = case.spec.dossier.as_ref().map_or_else(
            || argv.clone(),
            |spec| place_args(&argv, &prepare_dossier(&dir, spec)),
        );
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let session = case
            .spec
            .env
            .get("CLAUDE_CODE_SESSION_ID")
            .map(String::as_str);
        let (exit, _, stderr) =
            prototype_regia(&home, &dir, &case.responses_path(), session, &argv);
        assert_eq!(
            exit,
            Some(i32::from(case.spec.exit)),
            "{}: {stderr}",
            case.name
        );
        let python: Vec<String> = fs::read_to_string(dir.join("python-calls.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect();
        let rust = native(&format!("native-calls-{}", case.name), &case);
        assert_eq!(gh_calls(&rust), python, "{}: the calls", case.name);
        let writes = json_diff(
            &Value::Array(rust.writes.clone()),
            &Value::Array(writes_of_run(&dir)),
        );
        assert_eq!(writes, Vec::<String>::new(), "{}: the writes", case.name);
    }
}

/// The lines of the sessions' log of a state folder, file by file in name order, as each holds them. Each
/// run is a process, with a file of its own named by its pid: compare them as sorted lines.
fn log_lines(dir: &Path) -> Vec<String> {
    let folder = dir.join("dichiarazioni");
    let mut files: Vec<PathBuf> = fs::read_dir(&folder)
        .map(|entries| {
            entries
                .map(|entry| entry.expect("an entry").path())
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
        .iter()
        .flat_map(|file| {
            fs::read_to_string(file)
                .expect("a log file")
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A Claude session that has an Orca id too.
const TWO_IDS: [(&str, &str); 2] = [
    ("CLAUDE_CODE_SESSION_ID", "claude-1"),
    ("ORCA_AGENT_SESSION_ID", "orca-1"),
];

/// Acceptance 2 on `declare`: each case natively is what the prototype did, and leaves the line the
/// prototype writes, byte for byte; with no session nothing is written. Neither opens the state database.
#[test]
fn every_declare_case_natively_gives_the_prototype_s_outcome_and_line() {
    let cases = Case::of_family("declare");
    assert!(
        cases.len() >= 2,
        "the cases of `declare` are missing: {}",
        cases.len()
    );
    for case in &cases {
        let run = native(&format!("native-{}", case.name), case);
        let diff = native_differences(case, &run, &[]);
        assert!(diff.is_empty(), "case {}:\n{}", case.name, diff.join("\n"));
        assert!(
            !run.state.join(regia_store::database_name()).exists(),
            "{}: the state database is not opened",
            case.name
        );
        if case.spec.exit == 0 {
            let line = match case.name.as_str() {
                "declare-session" => {
                    r#"{"v":1,"ts":"2026-01-10T09:00:00Z","sessione":"session-fixture-1","agente":"claude","claude":"session-fixture-1","progetto":"alpha","task":7,"comando":"dichiara","ruolo":"worker"}"#
                }
                "declare-text" => {
                    r#"{"v":1,"ts":"2026-01-10T09:00:00Z","sessione":"session-fixture-1","agente":"claude","claude":"session-fixture-1","progetto":"alpha","task":7,"comando":"dichiara"}"#
                }
                "declare-orca-session" => {
                    r#"{"v":1,"ts":"2026-01-10T09:00:00Z","sessione":"orca-fixture-1","agente":"orca","orca":"orca-fixture-1","progetto":"alpha","comando":"dichiara"}"#
                }
                other => panic!("{other}: a case of `declare` with no line written here"),
            };
            assert_eq!(log_lines(&run.state), [line], "{}", case.name);
        } else {
            assert!(
                !run.state.join("dichiarazioni").exists(),
                "{}: nothing without a session",
                case.name
            );
        }
    }
}

/// The commands that write each record a line in the sessions' log, before they run and also when they
/// refuse, with the prototype's words for the command, the project and the task as given, and a step's
/// role; never a comment's body. A read records nothing, and neither does an argument the prototype's
/// parser refuses (`TestRegistrazione` of the prototype).
#[test]
fn the_commands_that_write_record_a_line_each() {
    let dir = prepare_state_dir("native-activity");
    let responses = Case::named("comment-owner").responses_path();
    let commands: [(&[&str], i32); 16] = [
        (&["comment", "5", "--body", "BODY-OF-THE-COMMENT"], 0),
        (&["step", "start", "--project", "alpha"], 0),
        (
            &[
                "lease",
                "acquire",
                "146",
                "--project",
                "alpha",
                "--holder",
                "x",
                "--ttl",
                "60",
            ],
            0,
        ),
        (
            &[
                "lease",
                "acquire",
                "146",
                "--project",
                "alpha",
                "--holder",
                "y",
                "--ttl",
                "60",
            ],
            3,
        ),
        (
            &[
                "lease",
                "acquire",
                "147",
                "--project",
                "alpha",
                "--holder",
                "x",
                "--ttl",
                "soon",
            ],
            1,
        ),
        // A negative ttl is the value of `--ttl`: the line is recorded, then the command refuses it (#647/D3).
        (
            &[
                "lease",
                "acquire",
                "148",
                "--project",
                "alpha",
                "--holder",
                "x",
                "--ttl",
                "-5",
            ],
            1,
        ),
        (
            &["lease", "heartbeat", "146", "--holder", "x", "--ttl", "-5"],
            1,
        ),
        (&["step", "renew", "--project", "alpha", "--ttl", "-5"], 1),
        // An empty project is no project in the line (#647/D4).
        (
            &[
                "lease",
                "acquire",
                "149",
                "--project",
                "",
                "--holder",
                "x",
                "--ttl",
                "60",
            ],
            1,
        ),
        (&["step", "start", "--project", ""], 1),
        (&["lease", "heartbeat", "146", "--holder", "x"], 0),
        (&["lease", "list"], 0),
        (&["lease", "release", "146", "--holder", "x"], 0),
        (&["step", "renew", "--project", "alpha"], 0),
        (&["step", "finish", "--project", "alpha", "--no-push"], 0),
        (&["declare", "--project", "alpha", "--task", "7"], 0),
    ];
    for (args, exit) in commands {
        let (code, stdout, stderr) = product_with(&dir, &responses, &TWO_IDS, args);
        assert_eq!(
            code,
            Some(exit),
            "{args:?}\nstdout: {stdout}\nstderr: {stderr}"
        );
    }
    let lines = log_lines(&dir);
    assert!(
        lines
            .iter()
            .all(|line| !line.contains("BODY-OF-THE-COMMENT")),
        "never a body"
    );
    let events: Vec<Value> = lines
        .iter()
        .map(|line| serde_json::from_str(line).expect("a JSON line"))
        .collect();
    let field = |event: &Value, key: &str| event.get(key).cloned().unwrap_or(Value::Null);
    let mut summary: Vec<Value> = events
        .iter()
        .map(|event| {
            json!([
                event["comando"],
                field(event, "progetto"),
                field(event, "task"),
                field(event, "ruolo")
            ])
        })
        .collect();
    let step = "orchestratore";
    let mut expected = [
        json!(["commento", null, 5, null]),
        json!(["passo inizio", "alpha", null, step]),
        json!(["lease prendi", "alpha", 146, null]),
        json!(["lease prendi", "alpha", 146, null]),
        json!(["lease prendi", "alpha", 148, null]),
        json!(["lease prendi", null, 149, null]),
        json!(["lease battito", null, 146, null]),
        json!(["lease battito", null, 146, null]),
        json!(["lease rilascia", null, 146, null]),
        json!(["passo inizio", null, null, step]),
        json!(["passo rinnova", "alpha", null, step]),
        json!(["passo rinnova", "alpha", null, step]),
        json!(["passo fine", "alpha", null, step]),
        json!(["dichiara", "alpha", 7, null]),
    ];
    summary.sort_by_key(Value::to_string);
    expected.sort_by_key(Value::to_string);
    assert_eq!(summary, expected);
    // Absent, not an empty text.
    let without_project: Vec<&str> = events
        .iter()
        .filter(|event| event.get("progetto").is_none())
        .map(|event| event["comando"].as_str().expect("a command"))
        .collect();
    assert_eq!(
        without_project
            .iter()
            .filter(|c| **c == "passo inizio")
            .count(),
        1,
        "an empty project in a step: {without_project:?}"
    );
    assert!(
        events.iter().any(|event| event["comando"] == "lease prendi"
            && event["task"] == 149
            && event.get("progetto").is_none()),
        "an empty project in a lease"
    );
    for event in &events {
        assert_eq!(
            (
                &event["sessione"],
                &event["agente"],
                &event["claude"],
                &event["orca"]
            ),
            (
                &json!("claude-1"),
                &json!("claude"),
                &json!("claude-1"),
                &json!("orca-1")
            )
        );
    }
}

/// `test_scrittura_del_log_che_fallisce_…` and `test_errore_di_scrittura_solo_con_regia_debug`: with a file
/// where the log's folder should be, a command answers as it does with the log, and says nothing; with the
/// prototype's debug variable it says so in one line on stderr. `declare`, whose only effect is the line,
/// exits 1 and says why.
#[test]
fn a_log_that_cannot_be_written_changes_no_command() {
    let responses = Case::named("comment-owner").responses_path();
    let (writable, unwritable) = (
        prepare_state_dir("native-log-writable"),
        prepare_state_dir("native-log-unwritable"),
    );
    fs::write(unwritable.join("dichiarazioni"), "a file, not a folder").expect("the file");
    let debug = prototype_env_var("DEBUG");
    for args in [
        &[
            "lease",
            "acquire",
            "146",
            "--project",
            "alpha",
            "--holder",
            "x",
            "--ttl",
            "60",
            "--json",
        ][..],
        &["comment", "5", "--body", "x", "--json"],
        &["step", "start", "--project", "alpha", "--json"],
    ] {
        let with_log = product_with(&writable, &responses, &TWO_IDS, args);
        let without = product_with(&unwritable, &responses, &TWO_IDS, args);
        assert_eq!(
            without, with_log,
            "{args:?}: the same answer, and nothing on stderr"
        );
        assert_eq!(without.2, "", "{args:?}");
    }
    let env = [TWO_IDS[0], TWO_IDS[1], (debug.as_str(), "1")];
    let (exit, _, stderr) = product_with(
        &unwritable,
        &responses,
        &env,
        &["lease", "release", "146", "--holder", "x", "--json"],
    );
    assert_eq!(
        (exit, stderr.lines().count()),
        (Some(0), 1),
        "one line with the debug variable: {stderr}"
    );
    assert!(stderr.starts_with("debug: "), "{stderr}");
    let (exit, stdout, stderr) = product_with(
        &unwritable,
        &responses,
        &TWO_IDS,
        &["declare", "--project", "alpha"],
    );
    assert_eq!((exit, stdout.as_str()), (Some(1), ""), "{stderr}");
    assert!(stderr.contains("declaration not recorded"), "{stderr}");
}

/// X for the log: the same commands, on the product and on the prototype at the fixtures' instant, write
/// the same lines, byte for byte, and the prototype's reader reads the product's as its own: the same
/// events, the same ids, the same ones attributed.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_prototype_reads_the_product_s_log_as_its_own() {
    let home = prototype();
    let responses = Case::named("comment-owner").responses_path();
    let pairs: [(&[&str], &[&str]); 11] = [
        (
            &["comment", "5", "--body", "x"],
            &["commento", "5", "--corpo", "x"],
        ),
        (
            &["step", "start", "--project", "alpha"],
            &["passo", "inizio", "--progetto", "alpha"],
        ),
        (
            &[
                "lease",
                "acquire",
                "146",
                "--project",
                "alpha",
                "--holder",
                "x",
                "--ttl",
                "60",
            ],
            &[
                "lease",
                "prendi",
                "146",
                "--progetto",
                "alpha",
                "--proprietario",
                "x",
                "--ttl",
                "60",
            ],
        ),
        (
            &["lease", "heartbeat", "146", "--holder", "x"],
            &["lease", "battito", "146", "--proprietario", "x"],
        ),
        (
            &["lease", "release", "146", "--holder", "x"],
            &["lease", "rilascia", "146", "--proprietario", "x"],
        ),
        (
            &["step", "renew", "--project", "alpha"],
            &["passo", "rinnova", "--progetto", "alpha"],
        ),
        (
            &["step", "finish", "--project", "alpha", "--no-push"],
            &["passo", "fine", "--progetto", "alpha", "--no-push"],
        ),
        (
            &["lock", "acquire", "beta", "--holder", "x", "--ttl", "60"],
            &[
                "lock",
                "prendi",
                "beta",
                "--proprietario",
                "x",
                "--ttl",
                "60",
            ],
        ),
        (
            &["lock", "renew", "beta", "--holder", "x", "--ttl", "60"],
            &[
                "lock",
                "rinnova",
                "beta",
                "--proprietario",
                "x",
                "--ttl",
                "60",
            ],
        ),
        (
            &["lock", "release", "beta", "--holder", "x"],
            &["lock", "rilascia", "beta", "--proprietario", "x"],
        ),
        (
            &[
                "declare",
                "--project",
                "alpha",
                "--task",
                "7",
                "--role",
                "worker",
            ],
            &[
                "dichiara",
                "--progetto",
                "alpha",
                "--task",
                "7",
                "--ruolo",
                "worker",
            ],
        ),
    ];
    let (rust_dir, python_dir) = (
        prepare_state_dir("log-of-the-product"),
        prepare_state_dir("log-of-the-prototype"),
    );
    let script = home.join("tools").join("regia.py");
    for (rust, python) in pairs {
        let (exit, stdout, stderr) = product_with(&rust_dir, &responses, &TWO_IDS, rust);
        assert_eq!(
            exit,
            Some(0),
            "{rust:?}\nstdout: {stdout}\nstderr: {stderr}"
        );
        let (exit, stdout, stderr) = python_with(
            &home,
            &python_dir,
            &responses,
            &TWO_IDS,
            &script,
            python,
            &python_dir.join("calls.log"),
        );
        assert_eq!(
            exit,
            Some(0),
            "{python:?}\nstdout: {stdout}\nstderr: {stderr}"
        );
    }
    let (mut lines, mut python_lines) = (log_lines(&rust_dir), log_lines(&python_dir));
    assert_eq!(lines.len(), 11, "a line per command");
    lines.sort();
    python_lines.sort();
    assert_eq!(lines, python_lines, "the same lines, byte for byte");
    let reader = rust_dir.join("read_logs.py");
    let text = [
        "# Written by the conformance test of #445: the prototype's reader of the log, on each folder.",
        "import json, sys",
        "sys.path.insert(0, sys.argv[1])",
        "import dichiarazioni",
        "out = []",
        "for folder in sys.argv[2:]:",
        "    events = sorted(dichiarazioni.leggi(folder), key=lambda e: json.dumps({k: v for k, v in e.items() if k not in (\"t\", \"ids\")}, sort_keys=True))",
        "    out.append({\"events\": [{k: v for k, v in e.items() if k not in (\"t\", \"ids\")} for e in events],",
        "                \"ids\": [sorted(e[\"ids\"]) for e in events],",
        "                \"attributed\": sorted([e[\"comando\"], dichiarazioni.attribuisce(e)] for e in events)})",
        "print(json.dumps(out))",
    ];
    fs::write(&reader, text.join("\n") + "\n").expect("the reader");
    let folders = [
        rust_dir.join("dichiarazioni").display().to_string(),
        python_dir.join("dichiarazioni").display().to_string(),
    ];
    let tools = home.join("tools").display().to_string();
    let empty = rust_dir.join("no-responses.json");
    fs::write(&empty, "{}").expect("empty responses");
    let args = [tools.as_str(), folders[0].as_str(), folders[1].as_str()];
    let (exit, stdout, stderr) = python_with(
        &home,
        &rust_dir,
        &empty,
        &[],
        &reader,
        &args,
        &rust_dir.join("reader.log"),
    );
    assert_eq!(
        exit,
        Some(0),
        "the reader\nstdout: {stdout}\nstderr: {stderr}"
    );
    let read: Value = serde_json::from_str(stdout.trim()).expect("JSON");
    assert_eq!(
        read[0], read[1],
        "the product's log reads as the prototype's"
    );
    let attributed = json!([
        ["commento", false],
        ["dichiara", true],
        ["lease battito", true],
        ["lease prendi", true],
        ["lease rilascia", true],
        ["lock prendi", true],
        ["lock rilascia", true],
        ["lock rinnova", true],
        ["passo fine", true],
        ["passo inizio", true],
        ["passo rinnova", true],
    ]);
    assert_eq!(
        read[0]["attributed"], attributed,
        "a comment does not attribute"
    );
    assert_eq!(read[0]["ids"][0], json!(["claude-1", "orca-1"]));
}

/// X for the log, on the arguments at the edge of what the prototype's parser reads (#647/D1–D4): the same
/// commands, on the product and on the prototype, leave the same exit and the same lines, byte for byte, the
/// refused ones and those that fail after the line included; an argument the parser refuses leaves none.
///
///     REGIA_HOME=<a copy of the prototype> cargo test -p regia-conformance --test comment_cross -- --ignored
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_prototype_and_the_product_leave_the_same_lines_on_the_arguments_at_the_edge() {
    let home = prototype();
    let responses = Case::named("comment-owner").responses_path();
    let script = home.join("tools").join("regia.py");
    let (rust_dir, python_dir) = (
        prepare_state_dir("edge-log-of-the-product"),
        prepare_state_dir("edge-log-of-the-prototype"),
    );
    // Each pair: the product's arguments, the prototype's, the exit.
    let lock = |sub: &'static str, holder: &'static str, ttl: &'static str| {
        let python_sub = match sub {
            "acquire" => "prendi",
            "renew" => "rinnova",
            _ => "rilascia",
        };
        let mut rust = vec!["lock", sub, "alpha", "--holder", holder];
        let mut python = vec!["lock", python_sub, "alpha", "--proprietario", holder];
        if sub != "release" {
            rust.extend(["--ttl", ttl]);
            python.extend(["--ttl", ttl]);
        }
        (rust, python)
    };
    let mut pairs: Vec<(Vec<&str>, Vec<&str>)> = vec![
        lock("acquire", "x", "1_800"),
        lock("renew", "y", "nan"),
        lock("renew", "x", "inf"),
        lock("acquire", "x", "-5"),
        lock("renew", "x", "-5"),
        lock("renew", "x", " 60 "),
        lock("acquire", "x", "soon"),
        lock("acquire", "x", "0"),
        lock("release", "y", ""),
        lock("release", "x", ""),
        lock("renew", "x", "inf"),
        lock("renew", "x", "1e999"),
    ];
    pairs.extend([
        (
            vec!["lock", "acquire", "", "--holder", "x", "--ttl", "60"],
            vec!["lock", "prendi", "", "--proprietario", "x", "--ttl", "60"],
        ),
        (
            vec!["lock", "acquire", "BAD", "--holder", "x", "--ttl", "60"],
            vec![
                "lock",
                "prendi",
                "BAD",
                "--proprietario",
                "x",
                "--ttl",
                "60",
            ],
        ),
        (
            vec![
                "lease",
                "acquire",
                "7",
                "--project",
                "",
                "--holder",
                "x",
                "--ttl",
                "60",
            ],
            vec![
                "lease",
                "prendi",
                "7",
                "--progetto",
                "",
                "--proprietario",
                "x",
                "--ttl",
                "60",
            ],
        ),
        (
            vec![
                "lease",
                "acquire",
                "7",
                "--project",
                "alpha",
                "--holder",
                "x",
                "--ttl",
                "1_800",
            ],
            vec![
                "lease",
                "prendi",
                "7",
                "--progetto",
                "alpha",
                "--proprietario",
                "x",
                "--ttl",
                "1_800",
            ],
        ),
        (
            vec!["lease", "heartbeat", "7", "--holder", "x", "--ttl", "inf"],
            vec![
                "lease",
                "battito",
                "7",
                "--proprietario",
                "x",
                "--ttl",
                "inf",
            ],
        ),
        (
            vec!["lease", "heartbeat", "7", "--holder", "y", "--ttl", "nan"],
            vec![
                "lease",
                "battito",
                "7",
                "--proprietario",
                "y",
                "--ttl",
                "nan",
            ],
        ),
        (
            vec!["lease", "heartbeat", "7", "--holder", "x", "--ttl", "-5"],
            vec![
                "lease",
                "battito",
                "7",
                "--proprietario",
                "x",
                "--ttl",
                "-5",
            ],
        ),
        (
            vec!["step", "start", "--project", ""],
            vec!["passo", "inizio", "--progetto", ""],
        ),
        (
            vec![
                "step",
                "renew",
                "--project",
                "alpha",
                "--holder",
                "x",
                "--ttl",
                "-5",
            ],
            vec![
                "passo",
                "rinnova",
                "--progetto",
                "alpha",
                "--proprietario",
                "x",
                "--ttl",
                "-5",
            ],
        ),
        (
            vec![
                "step",
                "renew",
                "--project",
                "alpha",
                "--holder",
                "x",
                "--ttl",
                "inf",
            ],
            vec![
                "passo",
                "rinnova",
                "--progetto",
                "alpha",
                "--proprietario",
                "x",
                "--ttl",
                "inf",
            ],
        ),
        (
            vec![
                "step",
                "renew",
                "--project",
                "alpha",
                "--holder",
                "y",
                "--ttl",
                "nan",
            ],
            vec![
                "passo",
                "rinnova",
                "--progetto",
                "alpha",
                "--proprietario",
                "y",
                "--ttl",
                "nan",
            ],
        ),
    ]);
    // The line a command left, as `comando progetto task`, or `-`; and the table of what each side did.
    let new_line = |dir: &Path, before: &[String]| -> String {
        // Each run has its own file: the line is the one that is not among those from before.
        let mut left = before.to_vec();
        let added: Vec<String> = log_lines(dir)
            .into_iter()
            .filter(|line| match left.iter().position(|old| old == line) {
                Some(at) => {
                    left.swap_remove(at);
                    false
                }
                None => true,
            })
            .collect();
        added.first().map_or_else(
            || "-".to_owned(),
            |line| {
                let event: Value = serde_json::from_str(line).expect("a JSON line");
                format!(
                    "{} {} {}",
                    event["comando"].as_str().unwrap_or("?"),
                    event
                        .get("progetto")
                        .map_or("(no project)".to_owned(), |project| project.to_string()),
                    event.get("task").map_or("-".to_owned(), Value::to_string)
                )
            },
        )
    };
    let short = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut mismatches = Vec::new();
    println!(
        "TABLE | arguments | exit product/prototype | line product/prototype | stdout product || prototype"
    );
    for (rust, python) in &pairs {
        let (rust_before, python_before) = (log_lines(&rust_dir), log_lines(&python_dir));
        let (rust_exit, rust_stdout, rust_stderr) =
            product_with(&rust_dir, &responses, &TWO_IDS, rust);
        let (python_exit, python_stdout, python_stderr) = python_with(
            &home,
            &python_dir,
            &responses,
            &TWO_IDS,
            &script,
            python,
            &python_dir.join("calls.log"),
        );
        let (rust_line, python_line) = (
            new_line(&rust_dir, &rust_before),
            new_line(&python_dir, &python_before),
        );
        println!(
            "TABLE | {} | {:?}/{:?} | {rust_line} / {python_line} | {} || {}",
            rust.join(" "),
            rust_exit,
            python_exit,
            short(&rust_stdout),
            short(&python_stdout)
        );
        if rust_exit != python_exit {
            mismatches.push(format!(
                "{rust:?}: the exit, product {rust_exit:?} and prototype {python_exit:?}\nproduct: {rust_stderr}\nprototype: {python_stderr}"
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    let (mut lines, mut python_lines) = (log_lines(&rust_dir), log_lines(&python_dir));
    lines.sort();
    python_lines.sort();
    assert_eq!(lines, python_lines, "the same lines, byte for byte");
    assert!(
        lines.len() >= pairs.len() - 2,
        "a line each, but for the arguments the parser refuses: {} lines for {} commands",
        lines.len(),
        pairs.len()
    );
}
