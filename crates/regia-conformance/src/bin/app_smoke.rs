//! Starts the real app on a fixture, once per language, and checks that the webview rendered the same
//! brief the CLI prints: the same tasks in the same order, the catalog's headings, and hostile titles
//! as plain text. On `full`, whose state folder and dossier fill the sections of this machine, it checks the
//! headings of the three too: the controller's, the dossiers' and the one outside the tracker (#476/V4). The app
//! must be built with its `smoke` feature, which reports the DOM and exits.
//!
//!     cargo run -p regia-conformance --bin app-smoke

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use regia_conformance::{
    Case, bin_dir, fixture_for_rust, placed_responses, prepare_case_state, prepare_dossier,
    read_json, run_case_on_dossier,
};
use regia_exec::Limits;
use regia_i18n::{Catalog, Language};
use regia_identity::env_var;
use serde::Deserialize;
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Deserialize)]
struct Report {
    language: String,
    /// The brief's second phase when the webview took the report: `ready` once the sections of this machine are in
    /// (#450). The webview waits for it, and only then looks for their headings.
    machine: String,
    sections: std::collections::BTreeMap<String, Vec<u64>>,
    headings: Vec<String>,
    images: u64,
    scripts_inline: u64,
    text: String,
}

fn numbers(section: &Value) -> Vec<u64> {
    section
        .as_array()
        .expect("a section is a list")
        .iter()
        .map(|task| task["number"].as_u64().expect("a number"))
        .collect()
}

/// The case's state folder, with its files and its dossier, and the responses that name that dossier.
fn prepared(label: &str, case: &Case) -> (PathBuf, PathBuf) {
    let state = prepare_case_state(label, case);
    let responses = match &case.spec.dossier {
        Some(spec) => {
            let dossier = prepare_dossier(&state, spec);
            placed_responses(&case.responses_path(), &state, &dossier)
        }
        None => case.responses_path(),
    };
    (state, responses)
}

/// The headings the CLI's brief says the page must have: the queue's always, and each section of this machine the
/// brief has.
fn headings(expected: &Value) -> Vec<&'static str> {
    let mut ids = vec!["brief-waiting", "brief-ready", "brief-in-progress"];
    if !expected["controller"].is_null() {
        ids.push("brief-controller");
    }
    if expected["dossier"]
        .as_array()
        .is_some_and(|list| !list.is_empty())
    {
        ids.push("brief-dossiers");
    }
    if expected["outside_tracker"]
        .as_object()
        .is_some_and(|section| !section.is_empty())
    {
        ids.push("brief-offtracker");
    }
    ids
}

fn check(language: Language, case: &Case, expected: &Value) -> Result<(), String> {
    let (state, responses) = prepared(&format!("smoke-{}-{language}", case.name), case);
    let out = state.join("smoke.json");
    let app = bin_dir().join(format!(
        "{}-app{}",
        regia_identity::PRODUCT_NAME,
        std::env::consts::EXE_SUFFIX
    ));
    let (launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&app, &[], &state),
        &responses,
        &state,
    );
    let launch = launch
        .env(&env_var("LANG"), language.tag())
        .env(&env_var("SMOKE_OUT"), &out)
        .limits(Limits {
            timeout: TIMEOUT,
            stdout: 8 << 20,
            stderr: 8 << 20,
        });

    let start = Instant::now();
    let output = launch
        .run()
        .map_err(|error| format!("{language}: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "{language}: the app exited with {}: {}",
            output.status,
            stderr.trim()
        ));
    }
    let report: Report = read_json(&out);
    println!(
        "{}, {language}: reported after {:.1}s: {:?}",
        case.name,
        start.elapsed().as_secs_f32(),
        report.sections
    );

    let mut problems = Vec::new();
    if report.language != language.tag() {
        problems.push(format!("language is {}", report.language));
    }
    if report.machine != "ready" {
        problems.push(format!(
            "the brief's second phase is {:?}, not ready",
            report.machine
        ));
    }
    for key in ["waiting_on_owner", "ready", "in_progress"] {
        let wanted = numbers(&expected[key]);
        if report.sections.get(key) != Some(&wanted) {
            problems.push(format!(
                "{key}: rendered {:?}, CLI says {wanted:?}",
                report.sections.get(key)
            ));
        }
    }
    let catalog = Catalog::new(language);
    for id in headings(expected) {
        let heading = catalog.message(id);
        if !report.headings.contains(&heading) {
            problems.push(format!("heading missing: {heading}"));
        }
    }
    if report.images != 0 || report.scripts_inline != 0 {
        problems.push(format!(
            "a hostile title became markup: {} images, {} inline scripts",
            report.images, report.scripts_inline
        ));
    }
    if case.name == "core" && !report.text.contains("<img src=x onerror=") {
        problems.push("the hostile title is not shown as plain text".to_owned());
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{}, {language}: {}",
            case.name,
            problems.join("; ")
        ))
    }
}

/// The CLI's brief on `case`, with its state folder and its dossier.
fn cli_brief(case: &Case) -> Value {
    let run = run_case_on_dossier(&format!("smoke-cli-{}", case.name), case, |_| Vec::new());
    assert_eq!(run.exit, Some(0), "the CLI brief: {}", run.stderr);
    serde_json::from_slice(&run.stdout).expect("the CLI brief is JSON")
}

fn main() -> ExitCode {
    let mut failed = false;
    for name in ["core", "full"] {
        let case = Case::named(name);
        let expected = cli_brief(&case);
        if name == "full" {
            assert_eq!(
                headings(&expected).len(),
                6,
                "the full case fills the three sections of this machine"
            );
        }
        for language in Language::ALL {
            if let Err(message) = check(language, &case, &expected) {
                eprintln!("FAILED {message}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        println!(
            "the app shows the CLI's brief in {} languages, with the sections of this machine",
            Language::ALL.len()
        );
        ExitCode::SUCCESS
    }
}
