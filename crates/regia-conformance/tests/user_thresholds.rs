//! The user's thresholds across the programs (ADR 0003, #902): one `thresholds.toml` in the configuration folder, and
//! `policy show`, the app's levers and the precheck's sources read the same policy from it, while `check` and the
//! brief take the same thresholds of the checks. With the prototype here (`REGIA_HOME`, a home with only its
//! `policies/`) every output stays as it was, but for the entry that says the file is not applied; a file that does
//! not read, here a folder of that name, gives the defaults everywhere and says why; and the precheck's decision
//! follows the file: below the fake usage it stops, at the default it starts.
//!
//! One test: it sets the process's environment for the app's and the precheck's sources, as `levers_cross` does.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{
    Case, FIXTURE_NOW, FIXTURE_TODAY, SESSION_VARIABLES, StateRow, app_config_dir, bin_dir,
    fake_gh_for_run, fixture_for_rust, fixtures_root, own_folders, place_fake, prepare_state_dir,
    read_json, regia_binary, run_case_on_dossier, unplace_json, workspace_root, write_state,
};
use regia_controller::precheck::{Sources, live_sources_in};
use regia_core::{checks, policy};
use regia_exec::{Program, harness};
use regia_identity::{config_dir_var, env_var, prototype_env_var};
use regia_runtime::levers::PolicySources;
use regia_store::USER_THRESHOLDS_FILE;
use serde_json::{Value, json};

mod common;
use common::Bin;

const BINARIES: [Bin; 2] = [
    Bin {
        package: "regia-controller",
        name: "precheck",
    },
    Bin {
        package: "regia-cli",
        name: regia_identity::BIN_NAME,
    },
];

/// The user's file of the cases: a lower automatic threshold, a decimal backfill, and two thresholds of the checks
/// that change the brief's full case: a cap of 20 characters, which its decisions pass, and 3 findings a project.
const FILE: &str = "\
[budget]
automatic_max_pct = 60
backfill_max_pct = 40.5
new_per_week = 4

[checks]
decisions_cap_chars = 20
brief_max_findings = 3
";

/// The fake usage of Claude's 5-hour window in the precheck's decision: above the file's threshold, below the default.
const USAGE_PCT: f64 = 65.0;

/// What the configuration folder holds in place of the user's file.
#[derive(Debug, Clone, Copy, PartialEq)]
enum User {
    Absent,
    File,
    /// A folder named as the file: the system does not let it be read.
    Folder,
}

fn place(state: &Path, user: User) {
    let config = app_config_dir(state);
    fs::create_dir_all(&config).expect("the configuration folder");
    let path = config.join(USER_THRESHOLDS_FILE);
    match user {
        User::Absent => {}
        User::File => fs::write(&path, FILE).expect("the user's file"),
        User::Folder => fs::create_dir_all(&path).expect("a folder in the file's place"),
    }
}

/// A home of the prototype with only its `policies/`: the compiled copies of its two files, at the defaults.
fn home(state: &Path) -> PathBuf {
    let home = state.join("home");
    let formats = workspace_root()
        .join("crates")
        .join("regia-core")
        .join("formats");
    for relative in [policy::file_path(), checks::files().thresholds.as_str()] {
        let target = home.join(relative);
        fs::create_dir_all(target.parent().expect("the policies folder")).expect("policies");
        let name = Path::new(relative).file_name().expect("a file name");
        fs::copy(formats.join(name), &target).expect("a policy file");
    }
    home
}

/// `policy show` in `state` on the fixtures' clock, in English, with the prototype's home when one is given: stdout.
fn policy_show(state: &Path, home: Option<&Path>, json: bool) -> String {
    let mut args = vec!["policy".to_owned(), "show".to_owned()];
    if json {
        args.push("--json".to_owned());
    }
    let launch = own_folders(harness::launch(&regia_binary(), &args, state), state)
        .env(&env_var("NOW"), FIXTURE_NOW)
        .env(&env_var("LANG"), "en");
    let launch = match home {
        Some(home) => launch.env(&prototype_env_var("HOME"), home),
        None => launch.without(&prototype_env_var("HOME")),
    };
    let output = launch.run().expect("regia runs");
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

fn policy_json(state: &Path, home: Option<&Path>) -> Value {
    let stdout = policy_show(state, home, true);
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

/// The environment of the app and of the precheck's sources in this process, in `state`: its folders, the fixtures'
/// clock, a fake `gh`, and the prototype's home as given.
fn as_the_app(state: &Path, home: Option<&Path>) {
    let responses = state.join("no-responses.json");
    fs::write(&responses, "{}").expect("empty responses");
    let (gh, _) = fake_gh_for_run(state, &responses);
    // SAFETY: the only test of this binary sets the environment here, between its cases.
    unsafe {
        std::env::set_var(Program::Gh.env_name(), &gh);
        std::env::set_var("HOME", state);
        std::env::set_var("USERPROFILE", state);
        std::env::set_var(prototype_env_var("RUNTIME"), state);
        std::env::set_var(config_dir_var(), app_config_dir(state));
        std::env::set_var(env_var("NOW"), FIXTURE_NOW);
        std::env::set_var(env_var("TODAY"), FIXTURE_TODAY);
        match home {
            Some(home) => std::env::set_var(prototype_env_var("HOME"), home),
            None => std::env::remove_var(prototype_env_var("HOME")),
        }
        for name in SESSION_VARIABLES {
            std::env::remove_var(name);
        }
    }
}

/// The policy of the app's levers and of the precheck's sources, read in this process from `state`.
fn in_process(state: &Path, home: Option<&Path>) -> (Value, Value) {
    as_the_app(state, home);
    let app = PolicySources::of_this_machine()
        .expect("the app's sources")
        .policy()
        .to_json();
    let precheck = live_sources_in(Some(state), 60.0, None)
        .expect("the precheck's sources")
        .policy()
        .to_json();
    (app, precheck)
}

/// `command` on the brief's full case, natively, with the user's file as given and the prototype's home if `with_home`:
/// the JSON with the dossier's folder put back as a placeholder, and stderr.
fn on_full_case(label: &str, command: &[&str], user: User, with_home: bool) -> (Value, String) {
    let mut case = Case::named("full");
    case.spec.args = command.iter().map(|arg| (*arg).to_owned()).collect();
    let run = run_case_on_dossier(label, &case, |state| {
        place(state, user);
        let home = if with_home {
            home(state).into_os_string()
        } else {
            OsString::new()
        };
        vec![
            (prototype_env_var("HOME"), home),
            (env_var("ENGINE"), OsString::from("rust")),
        ]
    });
    assert_eq!(run.exit, Some(0), "{label}: {}", run.stderr);
    let value: Value = serde_json::from_slice(&run.stdout).expect("JSON");
    let dossier = run.dossier.as_ref().expect("the case's dossier");
    (unplace_json(&value, dossier), run.stderr.to_string())
}

fn checks_found(check: &Value) -> Vec<String> {
    check["findings"]
        .as_array()
        .expect("the findings")
        .iter()
        .map(|finding| finding["check"].as_str().unwrap_or_default().to_owned())
        .collect()
}

// ---------- the precheck's decision, on a synthetic project with one ready task ----------

fn store_word(section: &str, key: &str) -> String {
    let path = workspace_root()
        .join("crates")
        .join("regia-store")
        .join("formats")
        .join("store_v1.toml");
    let format: toml::Table =
        toml::from_str(&fs::read_to_string(path).expect("the v1 state format")).expect("TOML");
    format[section][key]
        .as_str()
        .unwrap_or_else(|| panic!("{section}.{key}"))
        .to_owned()
}

/// An instant `ago_s` seconds before the fixtures' instant, as the state writes one.
fn before_now(ago_s: f64) -> String {
    regia_store::WallTime::parse_iso(FIXTURE_NOW)
        .expect("the fixtures' instant")
        .checked_add_secs(-ago_s)
        .expect("an instant in range")
        .to_iso()
}

/// The cache of the usage probes, fresh: Claude's 5-hour window at `pct`, read now.
fn cache_row(pct: f64) -> StateRow {
    let word = store_word;
    let ok = word("usage_statuses", "ok");
    let window = json!({word("usage_window", "status"): ok, word("usage_window", "used_pct"): pct,
        word("usage_window", "remaining_pct"): 100.0 - pct, word("usage_window", "reset"): before_now(-7200.0),
        word("usage_window", "reset_in_s"): 0});
    let reading = json!({word("usage", "provider"): "claude", word("usage", "status"): ok, word("usage", "plan"): null,
        word("usage", "windows"): {"5h": window}});
    let claude = json!({word("budget", "valid"): reading, word("budget", "valid_at"): before_now(0.0),
        word("budget", "last"): reading});
    StateRow {
        kind: word("kinds", "cache"),
        key: word("budget", "key"),
        doc: json!({word("budget", "providers"): {"claude": claude}, word("budget", "attempted_at"): before_now(5.0)}),
    }
}

/// The open issues of the project `p`: its Objective, whose registry names `folder`, and one task approved and ready.
fn decision_responses(folder: &Path) -> Value {
    let config: Value = read_json(&fixtures_root().join("brief").join("tracker.json"));
    let option = config["status_options"]["Approvato"].clone();
    let field = json!({"id": config["status_field_id"], "name": "Status"});
    let node = |number: u64, labels: &[&str], body: String| {
        json!({
            "number": number, "title": format!("t{number}"), "state": "OPEN", "stateReason": null, "body": body,
            "url": format!("https://tracker.invalid/issues/{number}"), "updatedAt": FIXTURE_NOW,
            "createdAt": null, "closedAt": null,
            "labels": {"nodes": labels.iter().map(|name| json!({"name": name})).collect::<Vec<_>>()},
            "parent": null, "subIssues": {"totalCount": 0, "nodes": []}, "blockedBy": {"totalCount": 0, "nodes": []},
            "projectItems": {"nodes": [{"project": {"id": config["project_id"]},
                "fieldValueByName": {"Status": {"name": "Approvato", "optionId": option}},
                "fieldValues": {"nodes": [{"optionId": option, "name": "Approvato", "field": field}]}}]},
        })
    };
    let folder = folder.display().to_string().replace('\\', "/");
    let registry = format!(
        "Synthetic objective.\n\n<!-- regia:progetto\nid: p\ncartella: {folder}\nwip: 2\npriorita: 3\n-->\n"
    );
    let empty =
        json!({"comments": {"pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": []}});
    let page = |nodes: Vec<Value>| json!([{"repository": {"issues": {"pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": nodes}}}]);
    json!({
        "expect": {"o": config["owner"], "r": config["repo"]},
        "issue_pages": page(vec![
            node(1, &["progetto:p", "tipo:obiettivo"], registry),
            node(2, &["progetto:p", "maturità:pronto"], String::new()),
        ]),
        "blocker_pages": {}, "sub_issue_pages": {}, "issues": {"1": empty, "2": empty},
        "comment_pages": page(Vec::new()),
        "recent_by_label": {"progetto:p": {"repository": {"issues": {"nodes": []}}}},
        "orca": {"worker_list": [{"scope": {"source": "all"}, "workers": [], "page": {"hasMore": false, "nextCursor": null}}],
            "task_lists": {"run_fake": {"tasks": []}}, "transcripts": {}, "shows": {}},
    })
}

/// The fake `orca` of the run's folder, so the precheck never asks the machine's.
fn fake_orca(state: &Path, responses: &Path) -> PathBuf {
    let dir = state.join("fake-orca");
    fs::create_dir_all(&dir).expect("the fake orca's folder");
    let target = dir.join(format!("orca{}", std::env::consts::EXE_SUFFIX));
    place_fake(
        &bin_dir().join(format!("fake-orca{}", std::env::consts::EXE_SUFFIX)),
        &target,
    );
    let sidecar = json!({"responses": responses, "log": dir.join("calls.log")});
    fs::write(dir.join("fixture.json"), sidecar.to_string()).expect("the fake orca's fixture");
    target
}

/// The precheck binary's line on one ready task, with the consent to the probes given, the usage at [`USAGE_PCT`], no
/// prototype, and the user's file as given.
fn decision(label: &str, user: User) -> Value {
    let state = prepare_state_dir(label);
    place(&state, user);
    fs::write(
        app_config_dir(&state).join("agents.toml"),
        "probes = \"granted\"\n",
    )
    .expect("the consent");
    write_state(&state, &[cache_row(USAGE_PCT)]);
    let folder = state.join("dossier").join("p");
    fs::create_dir_all(&folder).expect("the project's folder");
    let responses = state.join("responses.json");
    fs::write(&responses, decision_responses(&folder).to_string()).expect("the responses");
    let precheck = bin_dir().join(format!("precheck{}", std::env::consts::EXE_SUFFIX));
    let (launch, _) = fixture_for_rust(harness::launch(&precheck, &[], &state), &responses, &state);
    let output = launch
        .env(&Program::Orca.env_name(), fake_orca(&state, &responses))
        .env(&env_var("NOW"), FIXTURE_NOW)
        .without(&prototype_env_var("HOME"))
        .run()
        .expect("the precheck runs");
    let stdout = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
    let last = stdout
        .lines()
        .rfind(|line| !line.trim().is_empty())
        .unwrap_or_else(|| {
            panic!(
                "{label}: no line; {}",
                String::from_utf8_lossy(&output.stderr)
            )
        });
    let line: Value = serde_json::from_str(last).unwrap_or_else(|error| panic!("{error}: {last}"));
    assert_eq!(
        line["exit"]
            .as_i64()
            .and_then(|exit| i32::try_from(exit).ok()),
        output.status.code(),
        "{label}: {last}"
    );
    line
}

#[test]
fn the_user_s_thresholds_are_read_alike_by_every_program() {
    common::built(&BINARIES);

    // The same file, the same policy: `policy show --json`, the app's levers and the precheck's sources.
    let state = prepare_state_dir("user-thresholds-same");
    place(&state, User::File);
    let cli = policy_json(&state, None);
    let (app, precheck) = in_process(&state, None);
    assert_eq!(app, cli, "the app's levers read what policy show reads");
    assert_eq!(precheck, cli, "the precheck reads what policy show reads");
    assert_eq!(
        (
            &cli["automatic_max_pct"],
            &cli["backfill_max_pct"],
            &cli["new_per_week"],
            &cli["source"],
            &cli["user"]["status"],
            &cli["origins"]["automatic_max_pct"],
            &cli["origins"]["open_per_project"],
        ),
        (
            &json!(60.0),
            &json!(40.5),
            &json!(4),
            &json!("file"),
            &json!("active"),
            &json!("user"),
            &json!("default")
        ),
        "{cli}"
    );
    let text = policy_show(&state, None, false);
    let path = app_config_dir(&state).join(USER_THRESHOLDS_FILE);
    assert!(
        text.contains(&format!(
            "- user's thresholds: {} (automatic_max_pct=60, backfill_max_pct=40.5, new_per_week=4)",
            path.display()
        )),
        "{text}"
    );

    // An absent file changes nothing: the three read the defaults, with no key of the user's file.
    let bare = prepare_state_dir("user-thresholds-absent");
    place(&bare, User::Absent);
    let defaults = policy_json(&bare, None);
    assert_eq!(
        in_process(&bare, None),
        (defaults.clone(), defaults.clone())
    );
    assert_eq!(defaults["source"], "default");
    assert!(defaults.get("user").is_none() && defaults.get("origins").is_none());

    // The checks' thresholds: a cap of 20 characters finds the decisions over it, in `check` and in the brief, and the
    // brief lists 3 findings a project.
    let check = ["check", "--project", "alpha", "--json"];
    let brief = ["brief", "--json"];
    let (check_default, check_default_err) =
        on_full_case("user-thresholds-check-absent", &check, User::Absent, false);
    let (check_user, _) = on_full_case("user-thresholds-check-file", &check, User::File, false);
    assert!(!checks_found(&check_default).contains(&"decisions-over-cap".to_owned()));
    assert!(
        checks_found(&check_user).contains(&"decisions-over-cap".to_owned()),
        "{check_user}"
    );
    let (brief_default, _) =
        on_full_case("user-thresholds-brief-absent", &brief, User::Absent, false);
    let (brief_user, _) = on_full_case("user-thresholds-brief-file", &brief, User::File, false);
    let alpha = |brief: &Value| {
        let alpha = &brief["outside_tracker"]["alpha"];
        (alpha["total"].clone(), alpha["more"].clone())
    };
    assert_eq!(
        alpha(&brief_default),
        (json!(11), json!(1)),
        "{brief_default}"
    );
    assert_eq!(alpha(&brief_user), (json!(12), json!(9)), "{brief_user}");
    let items = brief_user["outside_tracker"]["alpha"]["items"]
        .as_array()
        .expect("the items")
        .len();
    assert_eq!(items, 3);

    // With the prototype here nothing changes, the file there or not, but the entry that says it is not applied.
    let with_home = prepare_state_dir("user-thresholds-home");
    let prototype = home(&with_home);
    place(&with_home, User::Absent);
    let before = policy_json(&with_home, Some(&prototype));
    let text_before = policy_show(&with_home, Some(&prototype), false);
    let (app_before, precheck_before) = in_process(&with_home, Some(&prototype));
    place(&with_home, User::File);
    let mut after = policy_json(&with_home, Some(&prototype));
    let text_after = policy_show(&with_home, Some(&prototype), false);
    let (mut app_after, mut precheck_after) = in_process(&with_home, Some(&prototype));
    for value in [&mut after, &mut app_after, &mut precheck_after] {
        assert_eq!(value["user"], json!({"status": "ignored"}), "{value}");
        assert!(value.get("origins").is_none(), "{value}");
        value.as_object_mut().expect("an object").remove("user");
    }
    assert_eq!(
        (after, app_after, precheck_after),
        (before.clone(), app_before, precheck_before)
    );
    assert_eq!(
        (&before["source"], &before["automatic_max_pct"]),
        (&json!("file"), &json!(75.0))
    );
    let added: Vec<&str> = text_after
        .lines()
        .filter(|line| !text_before.lines().any(|old| old == *line))
        .collect();
    assert_eq!(
        added,
        [format!(
            "- user's thresholds: {}, not applied while the prototype's dossier is here",
            app_config_dir(&with_home)
                .join(USER_THRESHOLDS_FILE)
                .display()
        )],
        "{text_after}"
    );
    for (label, command) in [("check", &check[..]), ("brief", &brief[..])] {
        let absent = on_full_case(
            &format!("user-thresholds-home-{label}-absent"),
            command,
            User::Absent,
            true,
        );
        let there = on_full_case(
            &format!("user-thresholds-home-{label}-file"),
            command,
            User::File,
            true,
        );
        assert_eq!(there, absent, "{label} with the prototype here");
    }

    // A file that does not read, from start to end: the defaults everywhere, and why.
    let broken = prepare_state_dir("user-thresholds-unreadable");
    place(&broken, User::Folder);
    let unreadable = policy_json(&broken, None);
    assert_eq!(
        in_process(&broken, None),
        (unreadable.clone(), unreadable.clone())
    );
    assert_eq!(
        (
            &unreadable["automatic_max_pct"],
            &unreadable["source"],
            &unreadable["user"],
            &unreadable["origins"]["automatic_max_pct"],
        ),
        (
            &json!(75.0),
            &json!("default"),
            &json!({"status": "unreadable"}),
            &json!("default")
        ),
        "{unreadable}"
    );
    let reason = unreadable["reason"].as_str().unwrap_or_default();
    assert!(
        reason.starts_with("the file does not read: ") && !reason.contains(['/', '\\']),
        "{reason}"
    );
    let text = policy_show(&broken, None, false);
    assert_eq!(
        text.lines().last(),
        Some(
            format!(
                "Warning: {} does not read, the code's defaults apply.",
                app_config_dir(&broken).join(USER_THRESHOLDS_FILE).display()
            )
            .as_str()
        ),
        "{text}"
    );
    let (check_broken, check_broken_err) =
        on_full_case("user-thresholds-check-folder", &check, User::Folder, false);
    assert_eq!(check_broken["findings"], check_default["findings"]);
    assert!(
        check_broken_err.contains(&format!("{USER_THRESHOLDS_FILE} does not read ("))
            && check_broken_err.contains("): the defaults apply")
            && !check_default_err.contains(USER_THRESHOLDS_FILE),
        "{check_broken_err}"
    );
    let (brief_broken, brief_broken_err) =
        on_full_case("user-thresholds-brief-folder", &brief, User::Folder, false);
    assert_eq!(alpha(&brief_broken), (json!(11), json!(1)));
    assert!(
        brief_broken_err.contains(&format!("{USER_THRESHOLDS_FILE} does not read (")),
        "{brief_broken_err}"
    );

    // The decision follows the file: at 65 % of the window the file's 60 stops the ready task, the default 75 lets it
    // start. On macOS the probes do not read Claude's window, and the brake is open whatever the threshold.
    let stopped = decision("user-thresholds-decision-file", User::File);
    let started = decision("user-thresholds-decision-default", User::Absent);
    assert_eq!(
        (
            &stopped["payload"]["politica"],
            &started["payload"]["politica"]
        ),
        (&json!("file"), &json!("default"))
    );
    assert_eq!(started["motivo"], "pronti", "{started}");
    // A file that does not read gives the precheck the defaults, and its line says why.
    let unread = decision("user-thresholds-decision-folder", User::Folder);
    let why = unread["payload"]["politica_motivo"]
        .as_str()
        .unwrap_or_default();
    assert!(
        unread["payload"]["politica"] == "default"
            && unread["motivo"] == "pronti"
            && why.starts_with("the file does not read: "),
        "{unread}"
    );
    if cfg!(target_os = "macos") {
        assert_eq!(stopped["motivo"], "pronti", "{stopped}");
    } else {
        assert_eq!(
            (stopped["motivo"].as_str(), stopped["exit"].as_i64()),
            (Some("budget"), Some(3)),
            "{stopped}"
        );
        assert_eq!(
            started["payload"]["budget"]["claude_5h_pct"],
            json!(USAGE_PCT)
        );
    }
}
