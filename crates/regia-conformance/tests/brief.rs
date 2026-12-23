//! The acceptance test of the slice: an empty diff between the Rust brief and the Python one passed
//! through the facade table, on recorded fixtures. The negative controls prove the test can fail.

use std::fs;
use std::path::PathBuf;

use regia_conformance::{
    Case, SYNTHETIC_URLS, bin_dir, fake_gh_for_run, fixture_for_rust, foreign_urls,
    foreign_urls_in_tree, json_diff, prepare_state_dir, project_query, read_json, regia_binary,
    run_case_on_dossier, run_rust, take_not_ported, translate_python, unplace_json, without_checks,
};
use regia_identity::env_var;
use serde_json::{Value, json};

/// What the Rust brief declares it does not produce on a fixture: the prototype's checks it does not run, and the
/// warning on Codex's token, whose probes a fixture's configuration does not consent to (#450).
fn not_ported_on_a_fixture() -> Vec<String> {
    let mut expected = regia_core::brief::not_ported();
    expected.push("codex_token".to_owned());
    expected
}

/// The Rust brief, with its declaration of what is not ported checked and removed.
fn rust_brief(label: &str, case: &Case, responses: &std::path::Path) -> Value {
    let mut rust = run_rust(label, &case.spec.args, responses).expect("the Rust brief runs");
    let not_ported = take_not_ported(&mut rust).expect("the marker");
    assert_eq!(not_ported, not_ported_on_a_fixture());
    rust
}

/// The Rust brief on a case with its state folder's files and its dossier, the dossier's folder as the recording
/// writes it, with its declaration of what is not ported checked and removed.
fn rust_brief_on_dossier(case: &Case) -> Value {
    let run = run_case_on_dossier(&format!("test-{}", case.name), case, |_| Vec::new());
    assert_eq!(run.exit, Some(0), "{}: {}", case.name, run.stderr);
    let rust: Value = serde_json::from_slice(&run.stdout).expect("the Rust brief is JSON");
    let mut rust = match &run.dossier {
        Some(dossier) => unplace_json(&rust, dossier),
        None => rust,
    };
    let not_ported = take_not_ported(&mut rust).expect("the marker");
    assert_eq!(not_ported, not_ported_on_a_fixture());
    rust
}

fn diff_of(case: &Case) -> Vec<String> {
    let rust = if case.spec.dossier.is_some() || !case.spec.files.is_empty() {
        rust_brief_on_dossier(case)
    } else {
        rust_brief(&format!("test-{}", case.name), case, &case.responses_path())
    };
    let python = translate_python(&case.command_name(), &case.python_output())
        .expect("the table covers the output");
    json_diff(&rust, &python)
}

fn write_responses(name: &str, responses: &Value) -> std::path::PathBuf {
    let path = bin_dir().join("conformance-state").join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, serde_json::to_string(responses).unwrap()).unwrap();
    path
}

#[test]
fn rust_and_python_agree_on_every_recorded_case() {
    for case in Case::of_family("brief") {
        // The case the product declares a difference on: `tests/brief_rules.rs` asserts both sides.
        if case.name == "nostatus" {
            continue;
        }
        let diff = diff_of(&case);
        assert!(diff.is_empty(), "case {}:\n{}", case.name, diff.join("\n"));
    }
}

/// Every key of `value`, at any depth, but the keys of the maps whose keys are data.
fn keys_of(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            for (key, inner) in object {
                out.push(key.clone());
                if key != "by_project" && key != "outside_tracker" {
                    keys_of(inner, out);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| keys_of(item, out)),
        _ => {}
    }
}

/// The prototype's names of the four keys that the ratification renamed.
const RENAMED: [(&str, &str); 4] = [
    ("token_codex", "codex_token"),
    ("precedente_aperta", "held_by_previous"),
    ("aperta_dal", "open_since"),
    ("sede", "location_declared"),
];

/// The four keys the ratification renamed: the native brief and the facade's translation of the prototype's give them
/// the same English names on the same case, with none of the prototype's names left. The recorded cases carry two of
/// them (no fixture has Codex's token, nor a product whose clone's location the registry declares), so this case is
/// written in both languages, the prototype's in its shape; the recorded ones are checked for the names below.
#[test]
fn the_renamed_keys_read_the_same_natively_and_through_the_facade() {
    use regia_core::{
        Brief, ControllerWarnings, DossierProblem, DossierWarning, HeldChat, OutsideTracker,
    };
    let native = Brief {
        waiting_on_owner: Vec::new(),
        ready: Vec::new(),
        in_progress: Vec::new(),
        by_project: std::collections::BTreeMap::new(),
        session: Vec::new(),
        graph: None,
        due_ignored: Vec::new(),
        controller: Some(ControllerWarnings {
            last_round: json!("2026-01-10T08:55:00+00:00"),
            stale: false,
            budget: None,
            to_open: Vec::new(),
            held_by_previous: vec![HeldChat {
                name: "dailies".to_owned(),
                day: json!("2026-01-10"),
                open_since: json!("2026-01-09"),
            }],
            to_resume: Vec::new(),
        }),
        codex_token: Some("token scade tra 2 giorni".to_owned()),
        dossier: vec![DossierWarning {
            project: Some("alpha".to_owned()),
            folder: "/fake/alpha".to_owned(),
            problem: DossierProblem::ProductWithoutClone,
            branch: None,
            ahead: None,
            detail: Some("d".to_owned()),
            repo: Some("example/alpha-app".to_owned()),
            task: None,
            never_pushed: None,
            expected: false,
            site_declared: true,
        }],
        outside_tracker: OutsideTracker::default(),
        standup: None,
        not_ported: Vec::new(),
    };
    let mut native = serde_json::to_value(&native).unwrap();
    native.as_object_mut().unwrap().remove("not_ported");
    let python = json!({
        "aspetta_me": [], "pronti": [], "in_corso": [], "per_progetto": {},
        "controller": {
            "ultimo_giro": "2026-01-10T08:55:00+00:00", "vecchio": false, "budget": null, "da_aprire": [],
            "precedente_aperta": [{"nome": "dailies", "giorno": "2026-01-10", "aperta_dal": "2026-01-09"}],
            "da_riprendere": [],
        },
        "token_codex": "token scade tra 2 giorni",
        "dossier": [{
            "progetto": "alpha", "cartella": "/fake/alpha", "problema": "prodotto-senza-clone", "branch": null,
            "avanti": null, "dettaglio": "d", "repo": "example/alpha-app", "sede": true,
        }],
    });
    let through = translate_python("brief", &python).unwrap();
    assert_eq!(json_diff(&native, &through), Vec::<String>::new());
    for (pointer, value) in [
        ("/codex_token", json!("token scade tra 2 giorni")),
        (
            "/controller/held_by_previous/0/open_since",
            json!("2026-01-09"),
        ),
        ("/dossier/0/location_declared", json!(true)),
    ] {
        assert_eq!(native.pointer(pointer), Some(&value), "{pointer}");
    }
    let mut keys = Vec::new();
    keys_of(&native, &mut keys);
    for (italian, english) in RENAMED {
        assert!(!keys.iter().any(|key| key == italian), "{italian}");
        assert!(keys.iter().any(|key| key == english), "{english}");
    }
    // The recorded cases, through the facade: none of the four names of the prototype is left.
    for case in Case::of_family("brief") {
        let mut keys = Vec::new();
        keys_of(
            &translate_python("brief", &case.python_output()).unwrap(),
            &mut keys,
        );
        for (italian, _) in RENAMED {
            assert!(
                !keys.iter().any(|key| key == italian),
                "{}: {italian}",
                case.name
            );
        }
    }
}

#[test]
fn the_cases_exercise_what_they_claim() {
    let core = translate_python("brief", &Case::named("core").python_output()).unwrap();
    for key in ["waiting_on_owner", "ready", "in_progress", "session"] {
        assert!(
            !core[key].as_array().unwrap().is_empty(),
            "core has no {key}"
        );
    }
    assert!(
        !core["graph"]["cycles"].as_array().unwrap().is_empty(),
        "core has no cycle"
    );
    assert!(
        core["by_project"].as_object().unwrap().len() >= 2,
        "core has one project"
    );
    let counts: Vec<&Value> = core["by_project"].as_object().unwrap().values().collect();
    assert!(
        counts.iter().any(|c| c.get("unset").is_some()),
        "core has no task without a status"
    );
    assert!(
        counts.iter().any(|c| c.as_object().unwrap().is_empty()),
        "core has no objective-only project"
    );
    let pages: Value = read_json(&Case::named("core").responses_path());
    assert!(
        pages["issue_pages"].as_array().unwrap().len() >= 2,
        "core is not paginated"
    );
    assert!(
        !pages["blocker_pages"].as_object().unwrap().is_empty(),
        "core does not page blockers"
    );

    let truncated = translate_python("brief", &Case::named("truncated").python_output()).unwrap();
    assert!(
        !truncated["graph"]["truncated"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let filtered = translate_python("brief", &Case::named("filtered").python_output()).unwrap();
    assert_eq!(filtered["by_project"].as_object().unwrap().len(), 1);
    // The scope filters the sections, not the graph: #21 of alpha still counts #29 of beta, an Inbox, in
    // its total. Without this the case could not tell a graph computed after the filter.
    let of_21 = |brief: &Value, key: &str| {
        brief["waiting_on_owner"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["number"] == 21)
            .unwrap()[key]
            .clone()
    };
    assert_eq!(
        of_21(&filtered, "unblocks_total"),
        of_21(&core, "unblocks_total")
    );
    assert_eq!(of_21(&filtered, "unblocks_total"), json!(2));
    assert_eq!(
        of_21(&filtered, "unblocks"),
        json!(0),
        "#22 and #29 are in Inbox: no approved work"
    );
}

/// The full case fills every section of this machine the recording can hold (#450, #476/V4), and only with the
/// checks this engine runs: the prototype's brief needs no normalization to compare.
#[test]
fn the_full_case_fills_the_sections_of_this_machine() {
    let full = translate_python("brief", &Case::named("full").python_output()).unwrap();
    let controller = &full["controller"];
    assert_eq!(
        controller["stale"], true,
        "a last run older than three intervals"
    );
    assert_eq!(controller["budget"]["rounds"], 3);
    let names = |key: &str| -> Vec<Value> {
        controller[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["name"].clone())
            .collect()
    };
    assert_eq!(names("to_open"), [json!("dailies")], "today's only");
    assert_eq!(names("held_by_previous"), [json!("morning")]);
    assert_eq!(
        controller["to_resume"][0]["host_command"],
        "host resume s-fixture-1"
    );
    let problems: Vec<&Value> = full["dossier"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| &warning["problem"])
        .collect();
    assert_eq!(
        problems,
        [&json!("not_pushed"), &json!("branch_not_pushed")]
    );
    let branch = &full["dossier"][1];
    assert_eq!(
        (&branch["task"], &branch["never_pushed"], &branch["ahead"]),
        (&json!(5), &json!(true), &json!(1))
    );
    let alpha = &full["outside_tracker"]["alpha"];
    assert_eq!((&alpha["total"], &alpha["more"]), (&json!(11), &json!(1)));
    let not_run: Vec<String> = regia_core::brief::CHECKS_NOT_PORTED
        .iter()
        .map(|check| (*check).to_owned())
        .collect();
    let checks: Vec<&str> = alpha["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["check"].as_str().unwrap())
        .collect();
    assert!(
        checks
            .iter()
            .all(|check| !not_run.iter().any(|id| id == check)),
        "a check this engine does not run found something: {checks:?}"
    );
    // The product asks `gh` what the prototype asked when it was recorded (`record` prints two calls): a page of
    // the list and the recent comments the checks read; no closed issue, since no report needs one (#230/V12). The
    // walk of the cursors is #572's declared difference, counted apart.
    let run = run_case_on_dossier("test-full-calls", &Case::named("full"), |_| Vec::new());
    assert_eq!(run.exit, Some(0), "{}", run.stderr);
    let log = std::fs::read_to_string(run.state.join("fake-gh").join("calls.log")).unwrap();
    let mut calls: Vec<&str> = log
        .lines()
        .filter(|call| !call.contains("-walk "))
        .collect();
    calls.sort_unstable();
    assert_eq!(calls, ["comments 0", "issues 0"], "{log}");
}

/// `live-check`'s one normalization of the brief (#450): only the findings of the checks the Rust brief does not run
/// go, a project is cut again as the brief cuts it, and what is left untouched stays as the prototype wrote it.
#[test]
fn live_check_takes_away_only_the_checks_not_ported_and_cuts_as_the_brief() {
    let finding = |project: &str, check: &str, n: u64| json!({"check": check, "project": project, "where": format!("#{n}"), "text": "t", "why": "w", "url": null});
    let findings = vec![
        finding("alpha", "report-fields", 1),
        finding("alpha", "inbox-stale", 2),
        finding("alpha", "inbox-stale", 3),
        finding("alpha", "harness-path", 4),
        finding("alpha", "inbox-stale", 5),
        finding("beta", "harness-path", 6),
        finding("gamma", "inbox-stale", 7),
        finding("delta", "harness-missing", 8),
    ];
    let mut brief = json!({
        "ready": [],
        "outside_tracker": {
            "alpha": {"total": 5, "items": [findings[0].clone(), findings[1].clone()], "more": 3},
            "beta": {"total": 1, "items": [findings[5].clone()], "more": 0},
            "gamma": {"total": 1, "items": [{"written": "by the brief"}], "more": 0}
        }
    });
    let checks: Vec<String> = ["report-fields", "harness-path", "harness-missing"]
        .iter()
        .map(|check| (*check).to_owned())
        .collect();
    let removed = without_checks(&mut brief, &findings, &checks);
    assert_eq!(
        removed.into_iter().collect::<Vec<_>>(),
        [
            ("harness-missing".to_owned(), 0),
            ("harness-path".to_owned(), 2),
            ("report-fields".to_owned(), 1)
        ],
        "every check named, and a project outside the section does not count"
    );
    assert_eq!(
        brief["outside_tracker"]["alpha"],
        json!({"total": 3, "items": [findings[1], findings[2]], "more": 1})
    );
    assert!(
        brief["outside_tracker"].get("beta").is_none(),
        "a project left empty goes"
    );
    assert_eq!(
        brief["outside_tracker"]["gamma"]["items"][0]["written"], "by the brief",
        "a project without those checks stays as the brief wrote it"
    );
    let mut alone = json!({"outside_tracker": {"beta": {"total": 1, "items": [findings[5].clone()], "more": 0}}});
    without_checks(&mut alone, &findings, &checks);
    assert!(
        alone.get("outside_tracker").is_none(),
        "an empty section goes"
    );
}

/// The rules of #244, #407 and #338 of the dossier, and of its #505, each have a case that shows them.
#[test]
fn the_cases_exercise_the_graph_due_dates_and_project_field() {
    let core = translate_python("brief", &Case::named("core").python_output()).unwrap();
    let entries: Vec<&Value> = ["waiting_on_owner", "ready", "in_progress"]
        .iter()
        .flat_map(|key| core[key].as_array().unwrap())
        .collect();
    let has = |test: &dyn Fn(&Value) -> bool| entries.iter().any(|entry| test(entry));
    assert!(
        has(&|e| e["unblocks"] != e["unblocks_total"]),
        "no entry with work in Inbox downstream"
    );
    assert!(has(&|e| e["project_field"].is_string()) && has(&|e| e["project_field"].is_null()));
    assert!(
        has(&|e| e["project_field"].is_string() && e["project_field"] != e["project"]),
        "no drift from the label"
    );
    assert!(has(&|e| e.get("overdue").is_some()), "no overdue entry");
    assert!(has(&|e| e.get("due").is_some()
        && e.get("due_soon").is_none()
        && e.get("overdue").is_none()));
    for key in ["waiting_on_owner", "ready", "in_progress", "session"] {
        let first = &core[key][0];
        assert_eq!(
            first["due_soon"],
            json!(true),
            "the first of {key} is not due soon"
        );
    }
    let soon: Vec<&Value> = core["waiting_on_owner"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e.get("due_soon").is_some())
        .collect();
    assert!(
        soon.windows(2).any(|pair| pair[0]["due"] == pair[1]["due"]),
        "no two due the same day"
    );

    let in_sections: Vec<&Value> = entries.iter().map(|entry| &entry["number"]).collect();
    let ignored = core["due_ignored"].as_array().unwrap();
    assert!(
        ignored.iter().any(|i| in_sections.contains(&&i["number"])),
        "no malformed date in a section"
    );
    assert!(
        ignored.iter().any(|i| !in_sections.contains(&&i["number"])),
        "no malformed date outside them"
    );
    let filtered = translate_python("brief", &Case::named("filtered").python_output()).unwrap();
    assert!(
        filtered["due_ignored"].as_array().unwrap().len() < ignored.len(),
        "the scope does not filter them"
    );

    let waiting = core["graph"]["children_waiting"].as_array().unwrap();
    assert!(
        waiting.len() >= 4,
        "the single arc and the three that close a cycle only together"
    );

    let pages: Value = read_json(&Case::named("core").responses_path());
    assert!(
        !pages["sub_issue_pages"].as_object().unwrap().is_empty(),
        "core does not page sub-issues"
    );
    let longest = |brief: &Value| {
        ["waiting_on_owner", "ready"]
            .iter()
            .flat_map(|key| brief[key].as_array().unwrap())
            .map(|entry| entry["sub_issues"].as_array().unwrap().len())
            .max()
            .unwrap()
    };
    assert!(
        longest(&core) > 50,
        "the rest of the sub-issues is not read"
    );
    let truncated = translate_python("brief", &Case::named("truncated").python_output()).unwrap();
    assert!(
        longest(&truncated) > 50,
        "the open child is not added when the rest cannot be read"
    );
}

/// The fake answers like a server: a field the query does not select is not in the answer.
#[test]
fn the_fake_gh_returns_only_what_the_query_selects() {
    let page =
        json!({"repository": {"a": 1, "b": {"c": 2, "d": 3}, "e": [{"f": 4, "g": 5}], "h": null}});
    let query = r#"query($o:String!){repository(owner:$o,name:"x{"){ a b(first:1){c} e{g ... on T{f z}} h{i} }}"#;
    let projected = project_query(query, &page).unwrap();
    assert_eq!(
        projected,
        json!({"repository": {"a": 1, "b": {"c": 2}, "e": [{"g": 5, "f": 4}], "h": null}})
    );
    assert!(
        project_query("{repository{nope}}", &page).is_err(),
        "an unknown field is an error"
    );

    // A value by field name answers under its alias, and a field with no value answers null.
    let item = json!({"fieldValueByName": {"Status": {"name": "Inbox", "optionId": "x"}, "Other": {"name": "y"}}});
    let query = r#"{fieldValueByName(name:"Status"){name} other:fieldValueByName(name: "Other"){name} none:fieldValueByName(name:"Nope"){name}}"#;
    let projected = project_query(query, &item).unwrap();
    assert_eq!(
        projected,
        json!({"fieldValueByName": {"name": "Inbox"}, "other": {"name": "y"}, "none": null})
    );
}

/// A state folder gets the build's fake `gh` whole, even when a run puts it there a second time, and the
/// build's stays whole too. On Linux it is the build's own file, by a hard link, not a copy (#610).
#[test]
fn a_state_folder_has_the_whole_fake_gh_even_placed_twice_and_on_linux_the_builds_own_file() {
    let state = prepare_state_dir("fake-gh-placed-twice");
    let built = bin_dir().join(format!("fake-gh{}", std::env::consts::EXE_SUFFIX));
    let bytes = fs::read(&built).unwrap();
    for _ in 0..2 {
        let (gh, _) = fake_gh_for_run(&state, &state.join("responses.json"));
        assert_eq!(
            fs::read(&gh).unwrap(),
            bytes,
            "the fake in the state folder is whole"
        );
        assert_eq!(
            fs::read(&built).unwrap(),
            bytes,
            "the build's fake is whole"
        );
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::MetadataExt;
            let (placed, built) = (fs::metadata(&gh).unwrap(), fs::metadata(&built).unwrap());
            assert_eq!(
                (placed.dev(), placed.ino()),
                (built.dev(), built.ino()),
                "a link to the build's file, not a copy"
            );
        }
    }
    fs::remove_dir_all(&state).unwrap();
}

/// The status field is found by id, so a field with another name works, and a wrong id is an error
/// instead of an empty plan.
#[test]
fn a_status_field_nobody_can_find_is_an_error_not_an_empty_brief() {
    let case = Case::named("core");
    let mut responses: Value = read_json(&case.responses_path());
    for page in responses["issue_pages"].as_array_mut().unwrap() {
        for issue in page["repository"]["issues"]["nodes"]
            .as_array_mut()
            .unwrap()
        {
            for item in issue["projectItems"]["nodes"].as_array_mut().unwrap() {
                for value in item["fieldValues"]["nodes"].as_array_mut().unwrap() {
                    if value.get("field").is_some() {
                        value["field"]["id"] = json!("SOME_OTHER_FIELD");
                    }
                }
            }
        }
    }
    let path = write_responses("negative-field.json", &responses);
    let outcome = run_rust("negative-field", &case.spec.args, &path);
    assert!(outcome.is_err_and(|error| error.contains("status field")));
}

/// Negative control: every alteration of the expected output must surface as a difference.
#[test]
fn an_altered_expectation_produces_a_diff() {
    let case = Case::named("core");
    let rust = rust_brief("negative-rust", &case, &case.responses_path());
    let original = case.python_output();

    let mut changed_number = original.clone();
    changed_number["aspetta_me"][0]["number"] = json!(999_999);
    let mut swapped_order = original.clone();
    swapped_order["aspetta_me"]
        .as_array_mut()
        .unwrap()
        .swap(0, 1);
    let mut dropped_key = original.clone();
    dropped_key["pronti"][0]
        .as_object_mut()
        .unwrap()
        .remove("catena");
    let mut changed_status = original.clone();
    changed_status["in_corso"][0]["stato"] = json!("Fatto");
    let mut changed_total = original.clone();
    let total = changed_total["aspetta_me"][0]["sblocca_totale"]
        .as_u64()
        .expect("a measure");
    changed_total["aspetta_me"][0]["sblocca_totale"] = json!(total + 1);
    let mut dropped_due = original.clone();
    dropped_due["pronti"][0]
        .as_object_mut()
        .unwrap()
        .remove("entro_vicino")
        .expect("the first ready is due soon");

    for (name, altered) in [
        ("changed number", changed_number),
        ("swapped order", swapped_order),
        ("dropped key", dropped_key),
        ("changed status", changed_status),
        ("changed unblocks_total", changed_total),
        ("dropped due_soon", dropped_due),
    ] {
        let python = translate_python("brief", &altered).unwrap();
        assert!(
            !json_diff(&rust, &python).is_empty(),
            "the harness did not notice: {name}"
        );
    }

    let mut unknown_key = original.clone();
    unknown_key["chiave_nuova"] = json!(1);
    assert!(
        translate_python("brief", &unknown_key).is_err(),
        "an unknown key must fail closed"
    );
}

/// Negative control on the other side: changing what the tracker answers changes the Rust brief.
#[test]
fn an_altered_tracker_response_produces_a_diff() {
    let case = Case::named("core");
    let mut responses: Value = read_json(&case.responses_path());
    let node = &mut responses["issue_pages"][0]["repository"]["issues"]["nodes"];
    // Issue 3 is a task in a section; an Objective would be excluded and change nothing.
    let waiting = node
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|issue| issue["number"] == 3)
        .unwrap();
    waiting["title"] = json!("altered by the negative control");
    let path = write_responses("negative-responses.json", &responses);

    let rust = rust_brief("negative-tracker", &case, &path);
    let python = translate_python("brief", &case.python_output()).unwrap();
    assert!(!json_diff(&rust, &python).is_empty());
}

/// Negative control on the day: the fixed day reaches the binary, and another day changes the brief. A
/// value that is not a date stops the brief instead of falling back to the clock.
#[test]
fn another_day_produces_a_diff_and_a_bad_day_is_an_error() {
    let case = Case::named("core");
    let run = |label: &str, day: &str| {
        let state = prepare_state_dir(label);
        let launch = regia_exec::harness::launch(&regia_binary(), &case.spec.args, &state);
        let (launch, _) = fixture_for_rust(launch, &case.responses_path(), &state);
        launch.env(&env_var("TODAY"), day).run().expect("run regia")
    };
    let later = run("negative-day", "2026-01-12");
    assert!(later.status.success());
    let mut rust: Value = serde_json::from_slice(&later.stdout).unwrap();
    take_not_ported(&mut rust).unwrap();
    let python = translate_python("brief", &case.python_output()).unwrap();
    assert!(
        !json_diff(&rust, &python).is_empty(),
        "two days later, nothing changed"
    );

    let bad = run("negative-bad-day", "12/01/2026");
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("12/01/2026"));
}

/// The fixtures go wherever the repo goes: only synthetic hosts and names, in every file of every case
/// of every family. Two exceptions, both the prototype's own words: the URLs it builds on GitHub from the
/// fixture's owner (`task new`, the origin of `project new`), as `record` counts them, the default
/// name of the tracker's repo, which `init` alone prints, and the lines of the scaffold's models that a written
/// file holds as the prototype wrote them (#452), which name its playbook for papers.
#[test]
fn fixtures_are_synthetic() {
    let values = regia_core::ScaffoldValues {
        id: "x",
        title: "x",
        objective: 1,
        repo: "x/x",
        date: "x",
    };
    let models: Vec<String> = regia_core::scaffold_files(&values)
        .into_iter()
        .flat_map(|file| file.text.lines().map(str::to_owned).collect::<Vec<_>>())
        .collect();
    for case in Case::all() {
        for entry in fs::read_dir(&case.dir).unwrap() {
            let path = entry.unwrap().path();
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = fs::read_to_string(&path).unwrap();
            let mut text = text.replace("https://github.com/example/", "");
            if case.command_name() == "init" && file == "python.it.json" {
                text = text.replace("\"repo\": \"regia-tasks\"", "");
            }
            if file == "written.json" {
                for line in models.iter().filter(|line| line.contains("paper")) {
                    text = text.replace(line.as_str(), "");
                }
            }
            for forbidden in [
                "github.com",
                "lelexdrugo",
                "regia-tasks",
                "paper",
                "orca\\\\projects",
            ] {
                assert!(
                    !text.contains(forbidden),
                    "{}/{file} contains {forbidden}",
                    case.name
                );
            }
        }
    }
}

/// Every URL of every string, whatever its key (a title or a body can hold one as well, #439/D6), in every
/// file the repo keeps of a family: its cases, the scenarios the fake `gh` answers from, `RECORDED.json` (D7).
#[test]
fn every_file_of_every_family_names_synthetic_hosts_only() {
    let families: std::collections::BTreeSet<PathBuf> =
        Case::all().iter().map(Case::family_dir).collect();
    for family in families {
        let foreign = foreign_urls_in_tree(&family, &SYNTHETIC_URLS)
            .unwrap_or_else(|error| panic!("{error}"));
        assert!(
            foreign.is_empty(),
            "{} names a host that is not synthetic: {foreign:?}",
            family.display()
        );
    }
}

/// The scan of the whole family reaches what the one of the cases did not, and a file it cannot read is an
/// error, not an empty text (#559, D7).
#[test]
fn the_tree_scan_reaches_scenarios_and_recorded_and_refuses_what_it_cannot_read() {
    let allowed = ["https://tracker.invalid/"];
    let dir = bin_dir().join("conformance-state").join("url-tree");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("cases/one")).unwrap();
    fs::create_dir_all(dir.join("scenarios")).unwrap();
    fs::write(
        dir.join("cases/one/out.json"),
        r#"{"url": "https://tracker.invalid/issues/1"}"#,
    )
    .unwrap();
    assert!(foreign_urls_in_tree(&dir, &allowed).unwrap().is_empty());
    fs::write(
        dir.join("scenarios/s.json"),
        r#"{"title": "https://private.example/s"}"#,
    )
    .unwrap();
    fs::write(
        dir.join("RECORDED.json"),
        r#"{"oracle_repository": "https://private.example/r"}"#,
    )
    .unwrap();
    let found: Vec<String> = foreign_urls_in_tree(&dir, &allowed)
        .unwrap()
        .into_iter()
        .map(|(path, urls)| format!("{}: {urls:?}", path.file_name().unwrap().to_string_lossy()))
        .collect();
    assert_eq!(
        found,
        [
            "RECORDED.json: [\"https://private.example/r\"]",
            "s.json: [\"https://private.example/s\"]"
        ]
    );
    // A URL written in JSON escapes is not in the text as such, and is in the decoded string (D18).
    fs::write(
        dir.join("escaped.json"),
        r#"{"note": "https:\/\/private.example/esc"}"#,
    )
    .unwrap();
    let escaped = foreign_urls_in_tree(&dir, &allowed).unwrap();
    let escaped: Vec<&String> = escaped
        .iter()
        .filter(|(path, _)| path.ends_with("escaped.json"))
        .flat_map(|(_, urls)| urls)
        .collect();
    assert_eq!(escaped, ["https://private.example/esc"]);
    fs::remove_file(dir.join("escaped.json")).unwrap();
    fs::write(dir.join("cases/one/binary.bin"), [0xff_u8, 0xfe, 0x00]).unwrap();
    let error =
        foreign_urls_in_tree(&dir, &allowed).expect_err("a file that is not text is an error");
    assert!(error.contains("binary.bin"), "{error}");
}

/// The scan of the URLs sees one in a title, in a key and with any scheme, as `record` and the test above use
/// it; the check it replaced looked at the values of the key `url` only (#439/D6).
#[test]
fn the_url_scan_sees_a_foreign_host_wherever_it_is() {
    let allowed = ["https://tracker.invalid/"];
    let title = r#"{"title": "see https://private.example/document now", "url": "https://tracker.invalid/issues/1"}"#;
    assert_eq!(
        foreign_urls(title, &allowed),
        ["https://private.example/document"]
    );
    assert_eq!(
        foreign_urls(r#"{"https://private.example/k": 1}"#, &allowed),
        ["https://private.example/k"]
    );
    assert_eq!(
        foreign_urls(
            "ssh://host.example/repo.git and (ftp://a.example/x)",
            &allowed
        ),
        ["ssh://host.example/repo.git", "ftp://a.example/x"]
    );
    assert!(
        foreign_urls(
            r#"{"url": "https://tracker.invalid/issues/1#issuecomment-2", "body": "no link"}"#,
            &allowed
        )
        .is_empty()
    );
    // A multibyte character right before the scheme is text, and the scan does not stop on it (D19).
    assert_eq!(
        foreign_urls("see →https://private.example/x", &allowed),
        ["https://private.example/x"]
    );
    // A second URL inside an allowed one is a URL of its own (D6).
    assert_eq!(
        foreign_urls(
            "https://tracker.invalid/redirect?to=https://private.example/inner",
            &allowed
        ),
        ["https://private.example/inner"]
    );
}
