//! The acceptance test of the slice: an empty diff between the Rust brief and the Python one passed
//! through the facade table, on recorded fixtures. The negative controls prove the test can fail.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{
    Case, SYNTHETIC_URLS, app_config_dir, bin_dir, fake_gh_for_run, fixture_for_rust, foreign_urls,
    foreign_urls_in_tree, json_diff, place_fake, placed_responses, prepare_case_state,
    prepare_dossier, prepare_state_dir, project_query, read_json, regia_binary, run_case,
    run_case_on_dossier, run_rust, take_not_ported, translate_python, unplace_json,
};
use regia_identity::{env_var, prototype_env_var};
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
    json_diff(&with_slashes(&rust), &with_slashes(&python))
}

/// `value` with every folder under the case's dossier written with `/`: each side writes the separator of its system, and
/// a recording is of one system.
fn with_slashes(value: &Value) -> Value {
    match value {
        Value::String(text) if text.starts_with("{dossier}") => {
            Value::String(text.replace('\\', "/"))
        }
        Value::Array(items) => items.iter().map(with_slashes).collect(),
        Value::Object(object) => object
            .iter()
            .map(|(key, inner)| (key.clone(), with_slashes(inner)))
            .collect(),
        other => other.clone(),
    }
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

/// The brief has a finding of each of the six checks that came last (#894/V16): the prototype's recording holds them, and
/// the comparison above asks them of the product, in its own ids.
#[test]
fn a_recorded_brief_has_a_finding_of_each_of_the_last_six_checks() {
    use regia_core::checks::CheckId;

    let case = Case::named("harness");
    let recorded = translate_python("brief", &case.python_output()).expect("the table covers it");
    let found: std::collections::BTreeSet<&str> = recorded["outside_tracker"]["alpha"]["items"]
        .as_array()
        .expect("the findings of alpha")
        .iter()
        .filter_map(|item| item["check"].as_str())
        .collect();
    for check in [
        CheckId::ReportFields,
        CheckId::CredentialInEvidence,
        CheckId::HarnessMissing,
        CheckId::HarnessClaudeMd,
        CheckId::HarnessPath,
        CheckId::HarnessStale,
    ] {
        assert!(found.contains(check.id()), "{}: {found:?}", check.id());
    }
}

/// The consent the guided setup writes when the probes are allowed (`app-smoke` reads it back in the real app) makes the
/// brief read Codex's file, and warn of a token close to its end; a token with days left gives no warning, and without
/// the consent the same file is not read (#483, #450).
#[test]
fn with_the_probes_granted_the_brief_warns_of_codex_s_token_close_to_its_end() {
    // The claims of a made-up token, `{"exp":1768053600}`: five hours after the fixtures' instant; then six days.
    const FIVE_HOURS: &str = "eyJleHAiOjE3NjgwNTM2MDB9";
    const SIX_DAYS: &str = "eyJleHAiOjE3Njg1NTQwMDB9";
    let case = Case::named("core");
    let run = |label: &str, claims: &str, consent: Option<&str>| {
        let run = run_case(label, &case, |state| {
            let auth = state.join("codex-auth.json");
            let token = format!("made-up.{claims}.made-up");
            fs::write(
                &auth,
                json!({"tokens": {"access_token": token}}).to_string(),
            )
            .unwrap();
            if let Some(answer) = consent {
                let settings = app_config_dir(state);
                fs::create_dir_all(&settings).unwrap();
                fs::write(
                    settings.join("agents.toml"),
                    format!("probes = \"{answer}\"\n"),
                )
                .unwrap();
            }
            vec![(prototype_env_var("CODEX_AUTH"), auth.into_os_string())]
        });
        assert_eq!(run.exit, Some(0), "{label}: {}", run.stderr);
        let mut brief: Value = serde_json::from_slice(&run.stdout).expect("the brief is JSON");
        let not_ported = take_not_ported(&mut brief).expect("the marker");
        let refused = not_ported.iter().any(|name| name == "codex_token");
        (brief["codex_token"].clone(), refused)
    };

    let (warning, refused) = run("codex-token-close", FIVE_HOURS, Some("granted"));
    let warning = warning.as_str().expect("a warning").to_owned();
    assert!(
        warning.starts_with("token scade tra 5") && warning.contains("10/01 14:00"),
        "{warning}"
    );
    assert!(!refused, "the token was read");

    let far = run("codex-token-far", SIX_DAYS, Some("granted"));
    assert_eq!(
        far,
        (Value::Null, false),
        "no warning, and the token was read"
    );

    for (label, consent) in [
        ("codex-token-refused", Some("refused")),
        ("codex-token-unasked", None),
    ] {
        let unread = run(label, FIVE_HOURS, consent);
        assert_eq!(
            unread,
            (Value::Null, true),
            "{label}: the token is not read"
        );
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

// ---------- what did not run, as the app's second phase gets it (#932) ----------
//
// The app reads the sections of this machine with `load_queue` and `MachineReader::read`, and sends its webview what did
// not run in the core's own type (`regia_core::checks::Unchecked`; the app's `ipc.rs` checks that it goes as it is). Here
// each cause is a real one, met by those two functions in a process of its own: a program that is not there or does not
// answer, a file that does not read, a tracker that does not give a list. No recorded case has them, as the prototype's
// brief keeps silent on most.

/// The variable that makes [`second_phase_in_this_process`] run, and the start of its line: without it, it does nothing.
const SECOND_PHASE: &str = "REGIA_SECOND_PHASE";

/// The variable that has the same process check the programs it starts as the app does: every one confirmed, but git.
const GIT_UNCONFIRMED: &str = "REGIA_SECOND_PHASE_GIT_UNCONFIRMED";

/// The app's two phases in this process, and on one line what the second gives of the checks: what did not run, and how
/// many findings the section outside the tracker has. Run by [`second_phase`], never by hand.
#[test]
#[ignore = "run by the test of what did not run, in a process of its own"]
fn second_phase_in_this_process() {
    if std::env::var_os(SECOND_PHASE).is_none() {
        return;
    }
    if std::env::var_os(GIT_UNCONFIRMED).is_some() {
        use regia_exec::{Pin, Program, confirmed};
        let others = Program::GUARDED
            .into_iter()
            .filter(|program| *program != Program::Git);
        let pins = others.filter_map(|program| Pin::resolve(program).ok());
        confirmed::require(pins.map(|pin| confirmed::Confirmed::of(&pin)));
    }
    let (_, reader) =
        regia_runtime::load_queue(&regia_core::BriefOptions::default()).expect("the queue reads");
    let (sections, _) = reader.read();
    let found: u64 = sections
        .outside_tracker
        .0
        .iter()
        .map(|(_, project)| project.total)
        .sum();
    println!(
        "{SECOND_PHASE} {}",
        json!({"unchecked": sections.unchecked, "found": found})
    );
}

/// The full case with its project renamed the one the dispatches out of scope are checked for, so every check has
/// something to look at, and with a report of a task that is not open, so the closed ones are read.
fn every_check(label: &str) -> Case {
    let case = Case::named("full");
    let project = regia_core::checks::out_of_scope_project();
    let dir = bin_dir()
        .join("conformance-state")
        .join(format!("{label}-case"));
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    for name in ["case.json", "responses.json"] {
        let text = fs::read_to_string(case.dir.join(name)).unwrap();
        fs::write(dir.join(name), text.replace("alpha", project)).unwrap();
    }
    let mut spec: regia_conformance::CaseSpec =
        serde_json::from_value(read_json(&dir.join("case.json"))).unwrap();
    spec.dossier.as_mut().unwrap().files.insert(
        ".regia/report/2026-12-01-99-notes.md".to_owned(),
        "---\ntipo: done\ntask: 99\nresta:\n  - \"V1: a made-up rest → #5\"\n---\n\nNotes.\n"
            .to_owned(),
    );
    Case {
        family: case.family,
        name: format!("{}-every-check", case.name),
        spec,
        dir,
    }
}

/// The variable that names `program` for a run: a name nothing on the search answers to, as on a computer without it.
fn missing(program: regia_exec::Program) -> (String, OsString) {
    (program.env_name(), "not-on-this-computer".into())
}

/// The variable that names the app of agents for a run in `state`: the fake, which answers `answers`.
fn agents_app(state: &Path, answers: &Value) -> (String, OsString) {
    let dir = state.join("fake-app");
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(format!("app{}", std::env::consts::EXE_SUFFIX));
    place_fake(Path::new(env!("CARGO_BIN_EXE_fake-orca")), &exe);
    let responses = dir.join("answers.json");
    fs::write(&responses, json!({ "orca": answers }).to_string()).unwrap();
    let sidecar = json!({"responses": responses, "log": dir.join("calls.log")});
    fs::write(dir.join("fixture.json"), sidecar.to_string()).unwrap();
    (regia_exec::Program::Orca.env_name(), exe.into_os_string())
}

/// What the second phase gives on [`every_check`]'s case, with the tracker's answers and the machine as `broken` leaves
/// them: it gets the run's state folder, its dossier and the answers, and gives the variables of the run.
fn second_phase(
    label: &str,
    broken: impl FnOnce(&Path, &Path, &mut Value) -> Vec<(String, OsString)>,
) -> Value {
    let case = every_check(label);
    let state = prepare_case_state(label, &case);
    let dossier = prepare_dossier(&state, case.spec.dossier.as_ref().unwrap());
    let placed = placed_responses(&case.responses_path(), &state, &dossier);
    let mut answers: Value = read_json(&placed);
    let variables = broken(&state, &dossier, &mut answers);
    fs::write(&placed, answers.to_string()).unwrap();
    let args: Vec<String> = [
        "second_phase_in_this_process",
        "--exact",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ]
    .map(str::to_owned)
    .to_vec();
    let this = std::env::current_exe().expect("this test file");
    let (launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&this, &args, &state),
        &placed,
        &state,
    );
    let launch = variables
        .into_iter()
        .fold(launch.env(SECOND_PHASE, "1"), |launch, (name, value)| {
            launch.env(&name, value)
        });
    let output = launch.run().expect("the second phase runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .find_map(|line| line.split_once(SECOND_PHASE))
        .unwrap_or_else(|| {
            panic!(
                "{label}: no answer: {stdout}{}",
                String::from_utf8_lossy(&output.stderr)
            )
        });
    serde_json::from_str(line.1.trim()).expect("the answer is JSON")
}

/// Where a cause was met: the project, and what the source said.
type Places<'a> = Vec<(Option<&'a str>, Option<&'a str>)>;

/// The causes of `answer`, each with its places.
fn causes(answer: &Value) -> Vec<(&str, Places<'_>)> {
    answer["unchecked"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let places = entry["places"].as_array().unwrap();
            (
                entry["cause"].as_str().unwrap(),
                places
                    .iter()
                    .map(|place| (place["project"].as_str(), place["reason"].as_str()))
                    .collect(),
            )
        })
        .collect()
}

/// A folder outside every repo, this workspace's included, as a project's is: git looks for a repo in the folders above
/// too. Removed at the end.
struct Outside(PathBuf);

impl Outside {
    fn new(label: &str) -> Outside {
        let dir = std::env::temp_dir().join(format!("{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Outside(dir)
    }

    /// [`every_check`]'s dossier, whole and with its repo, in this folder: the tracker's `answers` name it from now on.
    fn dossier(&self, label: &str, dossier: &Path, answers: &mut Value) -> PathBuf {
        let spec = every_check(&format!("{label}-outside"))
            .spec
            .dossier
            .unwrap();
        let moved = prepare_dossier(&self.0, &spec);
        name_folder(answers, dossier, &moved);
        moved
    }
}

impl Drop for Outside {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The project's folder in the tracker's `answers`, `from`, named `to`.
fn name_folder(answers: &mut Value, from: &Path, to: &Path) {
    match answers {
        Value::String(text) => {
            *text = text.replace(&from.display().to_string(), &to.display().to_string());
        }
        Value::Array(list) => list
            .iter_mut()
            .for_each(|value| name_folder(value, from, to)),
        Value::Object(map) => map
            .values_mut()
            .for_each(|value| name_folder(value, from, to)),
        _ => {}
    }
}

/// `git` as a test prepares a repo with it: a write, so none of the settings of a read reach it. A clone is one, and with
/// the download of a read forbidden (#820) a partial one could not fetch even the files it checks out.
fn git(dir: &Path, args: &[&str]) -> String {
    let pin = regia_exec::Pin::resolve(regia_exec::Program::Git).expect("git");
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let output = regia_exec::harness::program(&pin, &args, dir)
        .writing()
        .run()
        .expect("git runs");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "git {args:?}: {said}");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// A second version of the dossier's state file, committed, and the commit that has the one before.
fn state_twice(dossier: &Path) -> String {
    let file = &regia_core::checks::files().state;
    let text = fs::read_to_string(dossier.join(file)).unwrap();
    fs::write(dossier.join(file), format!("{text}\nOne more line.\n")).unwrap();
    git(dossier, &["add", "--", file]);
    git(dossier, &["commit", "-q", "-m", "fixture: the state again"]);
    let commits = git(dossier, &["log", "-2", "--format=%H", "--", file]);
    commits.lines().nth(1).expect("two versions").to_owned()
}

/// A clone of `source` that left the older versions of its files on its remote, at an address where nobody answers.
fn partial_clone(state: &Path, source: &Path) -> PathBuf {
    let clone = state.join("partial-clone");
    git(source, &["config", "uploadpack.allowFilter", "true"]);
    let path = source.display().to_string().replace('\\', "/");
    let from = format!("file:///{}", path.trim_start_matches('/'));
    let to = clone.display().to_string();
    git(
        state,
        &[
            "clone",
            "-q",
            "--filter=blob:none",
            "--config=core.autocrlf=false",
            &from,
            &to,
        ],
    );
    let nobody = std::net::TcpListener::bind("127.0.0.1:0").and_then(|port| port.local_addr());
    let url = format!("git://{}/made-up.git", nobody.unwrap());
    git(&clone, &["remote", "set-url", "origin", &url]);
    clone
}

/// Why git did not read, where it is one a person can do something about (#954): each condition is a real one, and it
/// reaches the app by its own type, for which the catalogs have a sentence of its own that says what to do; what is none
/// of them has no reason, however close it looks, and keeps the sentence of the cause alone.
#[test]
fn why_git_did_not_read_reaches_the_app_only_when_it_is_known() {
    use regia_exec::Program;

    let project = regia_core::checks::out_of_scope_project();
    let quiet = json!({"worker_list": [{"scope": {"source": "all"}, "workers": [], "page": {"hasMore": false}}]});
    let quiet = &quiet;
    let outside = ["why-never", "why-emptied", "why-above"].map(Outside::new);
    let [never, emptied, above] = &outside;
    let runs = std::thread::scope(|scope| {
        [
            scope.spawn(|| {
                second_phase("why-missing", |state, _, _| {
                    vec![agents_app(state, quiet), missing(Program::Git)]
                })
            }),
            scope.spawn(|| {
                second_phase("why-unconfirmed", |state, _, _| {
                    vec![
                        agents_app(state, quiet),
                        (GIT_UNCONFIRMED.to_owned(), "1".into()),
                    ]
                })
            }),
            // A folder with no repo, and one whose repo lost the file git starts from.
            scope.spawn(|| {
                second_phase("why-never", |state, dossier, answers| {
                    let moved = never.dossier("why-never", dossier, answers);
                    fs::remove_dir_all(moved.join(".git")).unwrap();
                    vec![agents_app(state, quiet)]
                })
            }),
            scope.spawn(|| {
                second_phase("why-emptied", |state, dossier, answers| {
                    let moved = emptied.dossier("why-emptied", dossier, answers);
                    fs::remove_file(moved.join(".git/HEAD")).unwrap();
                    vec![agents_app(state, quiet)]
                })
            }),
            scope.spawn(|| {
                second_phase("why-remote", |state, dossier, answers| {
                    state_twice(dossier);
                    let clone = partial_clone(state, dossier);
                    name_folder(answers, dossier, &clone);
                    vec![agents_app(state, quiet)]
                })
            }),
            // The same content missing where a remote says it promises nothing; a file where the repo was, in the folder and
            // in the one above it: git fails, and why is not one of those.
            scope.spawn(|| {
                second_phase("why-lost", |state, dossier, _| {
                    let before = state_twice(dossier);
                    let file = &regia_core::checks::files().state;
                    let content = git(dossier, &["rev-parse", &format!("{before}:{file}")]);
                    let (folder, name) = content.split_at(2);
                    let object = dossier.join(".git/objects").join(folder).join(name);
                    let mut writable = fs::metadata(&object).unwrap().permissions();
                    #[allow(clippy::permissions_set_readonly_false)]
                    writable.set_readonly(false);
                    fs::set_permissions(&object, writable).unwrap();
                    fs::remove_file(object).unwrap();
                    git(dossier, &["config", "remote.origin.promisor", "false"]);
                    vec![agents_app(state, quiet)]
                })
            }),
            scope.spawn(|| {
                second_phase("why-above", |state, dossier, answers| {
                    let moved = above.dossier("why-above", dossier, answers);
                    fs::remove_dir_all(moved.join(".git")).unwrap();
                    fs::write(above.0.join(".git"), "no repo here").unwrap();
                    vec![agents_app(state, quiet)]
                })
            }),
            scope.spawn(|| {
                second_phase("why-unknown", |state, dossier, _| {
                    fs::remove_dir_all(dossier.join(".git")).unwrap();
                    fs::write(dossier.join(".git"), "no repo here").unwrap();
                    vec![agents_app(state, quiet)]
                })
            }),
        ]
        .map(|run| run.join().expect("a run"))
    });
    let found: Vec<Value> = runs
        .iter()
        .map(|answer| answer["unchecked"].clone())
        .collect();
    let whys: Vec<(Option<&str>, Option<&str>)> = found
        .iter()
        .map(|unchecked| {
            let entries = unchecked.as_array().unwrap();
            assert_eq!(entries.len(), 1, "one cause: {unchecked}");
            assert_eq!(entries[0]["cause"], "git", "{unchecked}");
            let places = entries[0]["places"].as_array().unwrap();
            assert_eq!(places.len(), 1, "one place: {unchecked}");
            assert!(
                places[0]["reason"].is_string(),
                "with git's words, or the error's: {unchecked}"
            );
            (places[0]["project"].as_str(), places[0]["why"].as_str())
        })
        .collect();
    assert_eq!(
        whys,
        [
            (None, Some("program_missing")),
            (None, Some("program_unconfirmed")),
            (Some(project), Some("not_a_repo")),
            (Some(project), Some("not_a_repo")),
            (Some(project), Some("remote_silent")),
            (Some(project), None),
            (Some(project), None),
            (Some(project), None),
        ],
        "{found:?}"
    );
    for language in [regia_i18n::Language::En, regia_i18n::Language::It] {
        let catalog = regia_i18n::Catalog::new(language);
        let say = |id: &str| {
            let text = catalog.message_with(id, "n", "1");
            assert_ne!(text, id, "{language:?} has no sentence for {id}");
            text
        };
        let mut said: std::collections::BTreeSet<String> = whys
            .iter()
            .filter_map(|(_, why)| *why)
            .map(|why| say(&format!("brief-unchecked-git-{}", why.replace('_', "-"))))
            .collect();
        said.insert(say("brief-unchecked-git"));
        assert_eq!(
            said.len(),
            5,
            "{language:?}: a sentence each, and the cause's own"
        );
    }
}

/// Every cause that keeps a check from running reaches the app by its type, with what the source said, and only that
/// cause; the other checks go on and give their findings. With everything in order there is none, and none on a computer
/// without the app of agents either, where the check of its dispatches does not apply.
#[test]
fn what_did_not_run_reaches_the_app_s_second_phase_by_its_cause() {
    use regia_exec::Program;

    let project = regia_core::checks::out_of_scope_project();
    let silent = json!({"fail": "runtime_unavailable"});
    let quiet = json!({"worker_list": [{"scope": {"source": "all"}, "workers": [], "page": {"hasMore": false}}]});
    let quiet = &quiet;
    let runs = std::thread::scope(|scope| {
        [
            scope.spawn(|| {
                second_phase("unchecked-none", |state, _, _| {
                    vec![agents_app(state, quiet)]
                })
            }),
            scope
                .spawn(|| second_phase("unchecked-no-app", |_, _, _| vec![missing(Program::Orca)])),
            scope.spawn(|| {
                second_phase("unchecked-app", |state, _, _| {
                    vec![agents_app(state, &silent)]
                })
            }),
            scope.spawn(|| {
                second_phase("unchecked-git", |state, _, _| {
                    vec![agents_app(state, quiet), missing(Program::Git)]
                })
            }),
            // The dossier has a repo of its own, and git cannot read it: a file where its folder was.
            scope.spawn(|| {
                second_phase("unchecked-git-one", |state, dossier, _| {
                    fs::remove_dir_all(dossier.join(".git")).unwrap();
                    fs::write(dossier.join(".git"), "no repo here").unwrap();
                    vec![agents_app(state, quiet)]
                })
            }),
            // A folder in the place of the user's file: the system does not let it be read.
            scope.spawn(|| {
                second_phase("unchecked-thresholds", |state, _, _| {
                    let file = app_config_dir(state).join(regia_store::USER_THRESHOLDS_FILE);
                    fs::create_dir_all(file).unwrap();
                    vec![agents_app(state, quiet)]
                })
            }),
            scope.spawn(|| {
                second_phase("unchecked-checks", |state, _, answers| {
                    answers["comment_pages"] = json!([]);
                    vec![agents_app(state, quiet)]
                })
            }),
            scope.spawn(|| {
                second_phase("unchecked-closed", |state, _, answers| {
                    answers["closed_pages"] = json!([]);
                    vec![agents_app(state, quiet)]
                })
            }),
            scope.spawn(|| {
                second_phase("unchecked-reservations", |state, _, _| {
                    fs::write(state.join(regia_store::database_name()), "no database").unwrap();
                    vec![agents_app(state, quiet)]
                })
            }),
        ]
        .map(|run| run.join().expect("a run"))
    });
    let [
        none,
        no_app,
        app,
        git,
        git_one,
        thresholds,
        checks,
        closed,
        reservations,
    ] = runs;
    assert_eq!(causes(&none), [], "every check ran: {none}");
    assert_eq!(
        causes(&no_app),
        [],
        "no app of agents, nothing to say: {no_app}"
    );

    let one = |answer: &Value, cause: &str, place: Option<&str>, said: &str| {
        let found = causes(answer);
        assert_eq!(found.len(), 1, "{cause}: one cause: {answer}");
        assert_eq!(found[0].0, cause, "{answer}");
        assert_eq!(found[0].1.len(), 1, "{cause}: one place: {answer}");
        let (at, reason) = found[0].1[0];
        assert_eq!(at, place, "{answer}");
        let reason = reason.unwrap_or_else(|| panic!("{cause}: no reason: {answer}"));
        assert!(!reason.is_empty() && reason.contains(said), "{answer}");
    };
    one(&app, "host", None, "runtime_unavailable");
    one(&git, "git", None, "git not found");
    // Git's own words come from the dossier's warning, which the checks do not have.
    one(&git_one, "git", Some(project), "gitfile");
    one(
        &thresholds,
        "thresholds",
        None,
        regia_store::USER_THRESHOLDS_FILE,
    );
    one(&checks, "checks", None, "");
    one(&closed, "closed_tasks", None, "");
    one(&reservations, "reservations", None, "");

    let found = |answer: &Value| answer["found"].as_u64().unwrap();
    assert!(found(&none) > 0, "the case has findings: {none}");
    for answer in [&no_app, &app, &git, &thresholds, &closed, &reservations] {
        assert!(found(answer) > 0, "the other checks go on: {answer}");
    }
    assert_eq!(found(&checks), 0, "none of them ran: {checks}");
}
