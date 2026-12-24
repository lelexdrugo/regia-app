//! #846: the first project the app makes is `project new` for the desk, then `task new` for the idea, call for call.
//!
//! The same synthetic tracker answers two fake `gh`s: a new one, with no issue and a Project without the field that
//! mirrors the project label. On one the CLI runs the two commands; on the other the app's path runs, the functions of
//! `regia-runtime` its command calls after the owner's yes (`project::ready_desk`, then `leave_idea_in`), in a process
//! of its own (`first-probe`). The calls compare equal, reads included and in order, and so do the writes, the files of
//! the scaffold and the configuration with the field's ids. The app's look at the tracker before the question is a read
//! of its own, checked apart: it writes nothing. The app records no line in the sessions' log (the module of
//! `regia-runtime` declares it).
//!
//! The tracker's list may be late: with no `issue_pages_after`, the fake never lists the Objective just made. The idea
//! then goes where the creation said the project is, with the same calls, and a run that stopped after the Objective
//! goes on from it: one Objective, one idea. The app makes the project's folder before anything on the tracker, the one
//! step that is not the CLI's: a folder that cannot be made leaves nothing there.
//!
//! Each case has a state folder of its own, and they share a few threads: a call of the fake is a process, and a run
//! makes some thirty.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::in_threads::in_threads;
use regia_conformance::{
    Case, bin_dir, fixture_for_rust, prepare_state_dir, read_json, regia_binary, unplace_json,
    writes_of_run,
};
use regia_core::{registry_key, registry_marker};
use regia_i18n::{Catalog, Language};
use regia_identity::env_var;
use regia_runtime::idea::title_of;
use serde_json::{Value, json};

const DESK: &str = "desk";

/// The Objective's number and the idea's, as the fixture's `gh issue create` prints them.
const OBJECTIVE: u64 = 20;
const IDEA: u64 = 21;

const WORDS: &str = "A newsletter for the neighbourhood\n\nOne page a month, with what happens nearby. Accents stay: è, à.\n";

/// A new tracker: no issue, no field for the project, and two issues to come. With `listed`, the list shows the desk's
/// Objective, whose registry names that folder, once it is made; without, the list is late. `refused` is the option of
/// a status whose write the tracker refuses.
fn responses(state: &Path, listed: Option<&Path>, refused: Option<&str>) -> PathBuf {
    let mut answers: Value = read_json(&Case::named("field-project-new-creates").responses_path());
    let page = |nodes: Value| {
        json!([{"repository": {"issues": {
            "nodes": nodes, "pageInfo": {"endCursor": null, "hasNextPage": false}
        }}}])
    };
    answers["issue_pages"] = page(json!([]));
    if let Some(folder) = listed {
        answers["issue_pages_after"] =
            json!({"1": page(json!([objective(OBJECTIVE, DESK, folder)]))});
    }
    let url = |number: u64| format!("https://tracker.invalid/issues/{number}\n");
    answers["cli"]["issue create"] = json!([url(OBJECTIVE), url(IDEA)]);
    let number = IDEA.to_string();
    answers["issues"][&number] =
        json!({"id": "ISSUE_21", "state": "OPEN", "subIssues": {"totalCount": 0}});
    answers["nodes"]["ISSUE_21"] = json!({"projectItems": {"nodes": [
        {"id": "ITEM_21", "project": {"id": "PROJECT_FIXTURE"}}
    ]}});
    answers["mutations"]["createProjectV2Field"]["createProjectV2Field"]["projectV2Field"]["options"] =
        json!([{"id": "opt-project-desk", "name": DESK, "color": "BLUE", "description": ""}]);
    if let Some(option) = refused {
        answers["mutation_errors"] = json!({"updateProjectV2ItemFieldValue": [
            {"when": {"o": option}, "message": "the status field refused the write"}
        ]});
    }
    let path = state.join("first-responses.json");
    fs::write(&path, answers.to_string()).expect("the responses");
    path
}

/// An open Objective of `project`, as the list gives it.
fn objective(number: u64, project: &str, folder: &Path) -> Value {
    let body = format!(
        "<!-- {}\n{}: {project}\n{}: {}\n-->\n",
        registry_marker(),
        registry_key("id"),
        registry_key("folder"),
        folder.display()
    );
    let labels = [
        format!("{}{project}", regia_core::project_label_prefix()),
        regia_core::base_labels()[0].name.clone(),
    ];
    let named: Vec<Value> = labels.iter().map(|name| json!({"name": name})).collect();
    json!({
        "number": number, "title": format!("[{project}] synthetic"), "body": body, "state": "OPEN",
        "stateReason": null, "url": format!("https://tracker.invalid/issues/{number}"),
        "createdAt": "2026-01-01T00:00:00Z", "updatedAt": "2026-01-02T03:04:05Z", "closedAt": null,
        "labels": {"nodes": named}, "parent": null,
        "subIssues": {"nodes": [], "totalCount": 0}, "blockedBy": {"nodes": [], "totalCount": 0},
        "projectItems": {"nodes": [{
            "project": {"id": "PROJECT_FIXTURE"},
            "fieldValueByName": {"Status": {"name": "Approvato", "optionId": "opt-c3"}},
            "fieldValues": {"nodes": [
                {"field": {"id": "FIELD_FIXTURE", "name": "Status"}, "name": "Approvato", "optionId": "opt-c3"}
            ]}
        }]}
    })
}

fn calls(state: &Path) -> Vec<String> {
    fs::read_to_string(state.join("fake-gh").join("calls.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The calls with each run of reads of the open issues in one order: the product reads their pages and the walk of their
/// cursors at once (#572), so the log has them in the order the threads ended.
fn ordered(calls: &[String]) -> Vec<String> {
    let list = |call: &String| call.starts_with("issues");
    calls
        .chunk_by(|a, b| list(a) == list(b))
        .flat_map(|run| {
            let mut run = run.to_vec();
            if run.first().is_some_and(list) {
                run.sort();
            }
            run
        })
        .collect()
}

/// `args` of `program`, in `state`, on the fake `gh` of `responses`: what it printed.
fn run(program: &Path, state: &Path, responses: &Path, args: &[&str]) -> String {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let launch = regia_exec::harness::launch(program, &args, state);
    let output = fixture_for_rust(launch, responses, state)
        .0
        .env(&env_var("LANG"), "en")
        .run()
        .expect("the program runs");
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("UTF-8")
}

/// The app's path, `args` of `first-probe`.
fn app(state: &Path, responses: &Path, args: &[&str]) -> Value {
    let probe = bin_dir().join(format!("first-probe{}", std::env::consts::EXE_SUFFIX));
    serde_json::from_str(&run(&probe, state, responses, args)).expect("JSON")
}

/// Every file under `folder`, by its path there.
fn files(folder: &Path) -> BTreeMap<String, String> {
    fn walk(at: &Path, root: &Path, out: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(at).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, root, out);
            } else {
                let name = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(name, fs::read_to_string(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(folder, folder, &mut out);
    out
}

/// How many issues a run created with the Objective's label, and how many without.
fn created(state: &Path) -> (usize, usize) {
    let objective = regia_core::base_labels()[0].name.clone();
    let creates: Vec<String> = writes_of_run(state)
        .iter()
        .filter(|write| write["argv"][0] == "issue" && write["argv"][1] == "create")
        .map(|write| write["argv"].to_string())
        .collect();
    let objectives = creates
        .iter()
        .filter(|argv| argv.contains(&objective))
        .count();
    (objectives, creates.len() - objectives)
}

/// What a whole run left: its calls after the look, its writes with the placeholder for the folder, the scaffold's files,
/// and the configuration.
#[derive(Debug, PartialEq)]
struct Outcome {
    calls: Vec<String>,
    writes: Value,
    scaffold: BTreeMap<String, String>,
    config: String,
}

fn outcome(state: &Path, folder: &Path, before: usize) -> Outcome {
    Outcome {
        calls: ordered(&calls(state)[before..]),
        writes: unplace_json(&Value::Array(writes_of_run(state)), folder),
        scaffold: files(folder),
        config: fs::read_to_string(state.join("tracker.json")).expect("the configuration"),
    }
}

/// The CLI: `project new`, then `task new`, its defaults (Inbox, draft, the levers) left to it.
fn by_the_cli() -> Outcome {
    let words = Catalog::new(Language::En);
    let state = prepare_state_dir("first-cross-cli");
    let folder = state.join("desk");
    let answers = responses(&state, Some(&folder), None);
    let shown = folder.display().to_string();
    let (title, objective, done) = (
        words.message("first-desk-title"),
        words.message("first-desk-objective"),
        words.message("first-desk-done"),
    );
    let new = [
        "project",
        "new",
        "--id",
        DESK,
        "--title",
        &title,
        "--folder",
        &shown,
        "--objective",
        &objective,
        "--definition-of-done",
        &done,
    ];
    run(&regia_binary(), &state, &answers, &new);
    let idea = title_of(WORDS).expect("a title");
    let task = [
        "task",
        "new",
        "--project",
        DESK,
        "--title",
        &idea,
        "--body",
        WORDS,
    ];
    run(&regia_binary(), &state, &answers, &task);
    outcome(&state, &folder, 0)
}

/// The app: its look, which writes nothing, then what follows the owner's yes, on a list that shows the Objective once
/// it is made or on one that is late.
fn by_the_app(late: bool) -> Outcome {
    let state = prepare_state_dir(if late {
        "first-cross-late"
    } else {
        "first-cross-app"
    });
    let folder = state.join("desk");
    let answers = responses(&state, (!late).then_some(folder.as_path()), None);
    let shown = folder.display().to_string();
    let look = app(&state, &answers, &["look", &shown]);
    let expected =
        json!({"standing": "desk", "number": null, "folder": shown, "repo": "example/tracker"});
    assert_eq!(look, expected);
    assert!(
        writes_of_run(&state).is_empty() && !folder.exists(),
        "the look writes nothing"
    );
    let before = calls(&state).len();
    let made = app(&state, &answers, &["make", &shown, WORDS]);
    // The assumption the first project stands on: the session opens on a project made a moment ago, in the folder the
    // idea brings, whatever the list says.
    let expected = json!({
        "desk": OBJECTIVE, "idea": IDEA, "parent": OBJECTIVE, "folder": shown, "warning": null, "warnings": [],
    });
    assert_eq!(made, expected, "late: {late}");
    let outcome = outcome(&state, &folder, before);
    if late {
        // The control: by the late list alone there is no such project, and the idea would go nowhere.
        let alone = app(&state, &answers, &["idea", WORDS]);
        assert_eq!(alone, json!({"unknown": DESK}));
        assert_eq!(created(&state), (1, 1));
    }
    outcome
}

/// Stopped after the Objective: its status is refused. Run again, the project is not made a second time, whether the
/// app remembers it on a late list or, started again, finds it there; the idea is one, and the scaffold whole.
fn stopped(remembers: bool) -> Outcome {
    let state = prepare_state_dir(&format!("first-stopped-{remembers}"));
    let folder = state.join("desk");
    let shown = folder.display().to_string();
    let refused = responses(&state, None, Some("opt-c3"));
    let first = app(&state, &refused, &["make", &shown, WORDS]);
    assert_eq!(first["stopped"], OBJECTIVE, "{first}");
    assert!(first["reason"].to_string().contains("refused"), "{first}");
    assert_eq!(created(&state), (1, 0));
    assert!(
        folder.is_dir() && files(&folder).is_empty(),
        "no scaffold yet"
    );
    let answers = responses(&state, (!remembers).then_some(folder.as_path()), None);
    let number = OBJECTIVE.to_string();
    // Without the memory, the folder a new desk would have is another: the registry's is the one that counts.
    let look = if remembers {
        app(&state, &answers, &["look", &shown, &number])
    } else {
        app(&state, &answers, &["look", "another"])
    };
    assert_eq!(
        (&look["number"], &look["folder"]),
        (&json!(OBJECTIVE), &json!(shown)),
        "{look}"
    );
    let again = app(&state, &answers, &["make", &shown, WORDS, &number]);
    assert_eq!(
        (&again["desk"], &again["idea"]),
        (&json!(OBJECTIVE), &json!(IDEA)),
        "{again}"
    );
    assert_eq!(created(&state), (1, 1), "one Objective, one idea");
    if !remembers {
        // The desk is whole now: a new run makes nothing.
        let look = app(&state, &answers, &["look", "another"]);
        assert_eq!(look["standing"], "exists", "{look}");
    }
    outcome(&state, &folder, 0)
}

/// Nothing is written on the tracker when it got the desk after the owner saw there was none, nor when the folder cannot
/// be made: a file is where one of its parents would be.
fn stopped_before_the_tracker() {
    let state = prepare_state_dir("first-changed");
    let folder = state.join("desk");
    let path = responses(&state, None, None);
    let blocked = state.join("a-file").join("desk");
    fs::write(state.join("a-file"), "not a folder").expect("the file");
    let made = app(
        &state,
        &path,
        &["make", &blocked.display().to_string(), WORDS],
    );
    assert!(made["error"].to_string().contains("a-file"), "{made}");
    let mut answers: Value = read_json(&path);
    answers["issue_pages"][0]["repository"]["issues"]["nodes"] =
        json!([objective(3, DESK, &folder)]);
    fs::write(&path, answers.to_string()).expect("the responses");
    let shown = folder.display().to_string();
    let made = app(&state, &path, &["make", &shown, WORDS]);
    assert_eq!(made, json!({"changed": true}));
    assert!(writes_of_run(&state).is_empty() && !folder.exists());
}

#[test]
fn the_first_project_makes_the_cli_s_calls_and_goes_on_from_where_it_stopped() {
    let cases = [
        "stopped",
        "stopped, started again",
        "cli",
        "app",
        "app, late list",
        "stopped before the tracker",
    ];
    let mut outcomes = in_threads(&cases, |case| match *case {
        "cli" => Some(by_the_cli()),
        "app" => Some(by_the_app(false)),
        "app, late list" => Some(by_the_app(true)),
        "stopped" => Some(stopped(true)),
        "stopped, started again" => Some(stopped(false)),
        _ => {
            stopped_before_the_tracker();
            None
        }
    })
    .into_iter()
    .zip(cases)
    .map(|(outcome, case)| {
        (
            case,
            outcome.unwrap_or_else(|panic| panic!("{case}: {panic}")),
        )
    })
    .collect::<BTreeMap<_, _>>();
    let mut of = |case: &str| outcomes.remove(case).flatten().expect("an outcome");
    let cli = of("cli");
    assert!(cli.calls.len() > 20 && cli.scaffold.len() > 5, "{cli:?}");
    let title = &cli.writes[0]["argv"].to_string();
    assert!(
        title.contains("\"Desk\""),
        "the desk's words are the catalog's, in English: {title}"
    );
    assert!(
        cli.config.contains("opt-project-desk"),
        "the field's ids are kept"
    );
    for case in ["app", "app, late list"] {
        assert_eq!(of(case), cli, "{case}");
    }
    for case in ["stopped", "stopped, started again"] {
        let run = of(case);
        assert_eq!(
            (run.scaffold, run.config),
            (cli.scaffold.clone(), cli.config.clone()),
            "{case}"
        );
    }
}
