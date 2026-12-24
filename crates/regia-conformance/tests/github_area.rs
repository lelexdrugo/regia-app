//! The GitHub area of the app's settings (`regia_runtime::github`): the account gh signed in with, read with a real
//! start of a fake `gh` that answers `gh api user` as the real one does in each case, and the tracker of the
//! configuration. Only invented accounts and trackers: never this machine's.
//!
//! - Signed in: the login, and nothing else of what gh printed.
//! - Not signed in (gh's exit 4), refused by GitHub (HTTP 401), any other failure: each its own case, nothing of gh's
//!   words kept.
//! - gh missing, and gh not confirmed: neither starts; the second is judged before any start, so the fake's log stays
//!   empty and no refusal of the check is written.
//! - The tracker: configured, not configured, a configuration that does not read.
//!
//! The case of a gh that answers late is the app's wait (`app/src-tauri/src/github.rs`), proved there.

use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{fake_gh_for_run, prepare_state_dir};
use regia_exec::confirmed::{Change, Confirmed};
use regia_exec::{Pin, Program};
use regia_i18n::{Catalog, Language};
use regia_runtime::github::{Account, Tracker, account_with, tracker_in};
use serde_json::{Value, json};

/// A fake gh in its own folder whose `gh api user` answers `answer`, and the log of its calls.
fn gh_answering(label: &str, answer: Value) -> (Pin, PathBuf) {
    let state = prepare_state_dir(&format!("github-area-{label}"));
    let responses = state.join("responses.json");
    fs::write(
        &responses,
        json!({ "rest": { "GET user": answer } }).to_string(),
    )
    .unwrap();
    let (gh, log) = fake_gh_for_run(&state, &responses);
    (Pin::at(Program::Gh, &gh).expect("the fake gh"), log)
}

fn calls(log: &Path) -> String {
    fs::read_to_string(log).unwrap_or_default()
}

#[test]
fn a_signed_in_gh_gives_its_login_and_nothing_else() {
    let (gh, log) = gh_answering(
        "in",
        json!({ "body": { "login": "example-owner", "id": 1, "email": "owner@example.invalid", "plan": { "name": "pro" } } }),
    );
    assert_eq!(
        account_with(Ok(gh), None),
        Account::SignedIn {
            login: "example-owner".to_owned()
        }
    );
    assert_eq!(
        calls(&log).trim(),
        "api GET user",
        "one read, the account's"
    );
}

#[test]
fn a_gh_that_is_not_signed_in_is_its_own_case() {
    let (gh, _) = gh_answering(
        "out",
        json!({ "error": "To get started with GitHub CLI, please run:  gh auth login", "exit": 4 }),
    );
    assert_eq!(account_with(Ok(gh), None), Account::SignedOut);
}

#[test]
fn a_sign_in_github_refuses_is_its_own_case() {
    let (gh, _) = gh_answering(
        "refused",
        json!({ "error": "gh: Bad credentials (HTTP 401)", "exit": 1 }),
    );
    assert_eq!(account_with(Ok(gh), None), Account::Refused);
}

#[test]
fn any_other_answer_is_a_failure_and_its_words_are_not_kept() {
    let (gh, _) = gh_answering(
        "failed",
        json!({ "error": "gh: Server Error (HTTP 502) token gho_canary", "exit": 1 }),
    );
    assert_eq!(account_with(Ok(gh), None), Account::Failed);
    // A login that is not one of GitHub's is not shown.
    let (odd, _) = gh_answering("odd", json!({ "body": { "login": "<script>x</script>" } }));
    assert_eq!(account_with(Ok(odd), None), Account::Failed);
}

#[test]
fn a_missing_gh_starts_nothing() {
    let missing = prepare_state_dir("github-area-missing").join("no-gh.exe");
    assert_eq!(
        account_with(Pin::at(Program::Gh, &missing), None),
        Account::Missing
    );
}

/// With the check on and gh not confirmed, or confirmed with another file, the read does not start it: the fake's
/// log stays empty. Confirmed as it is, it starts.
#[test]
fn a_gh_not_confirmed_is_not_started() {
    let (gh, log) = gh_answering(
        "unconfirmed",
        json!({ "body": { "login": "example-owner" } }),
    );
    assert_eq!(
        account_with(Ok(gh.clone()), Some(&[])),
        Account::Unconfirmed {
            change: Change::New
        }
    );
    let stale = Confirmed {
        fingerprint: regia_exec::confirmed::Fingerprint {
            size: 1,
            modified_ns: Some(1),
        },
        ..Confirmed::of(&gh)
    };
    assert_eq!(
        account_with(Ok(gh.clone()), Some(std::slice::from_ref(&stale))),
        Account::Unconfirmed {
            change: Change::Replaced
        }
    );
    assert_eq!(calls(&log), "", "gh did not start");
    assert!(
        regia_exec::confirmed::refusals().is_empty(),
        "no refusal written by a read"
    );
    assert_eq!(
        account_with(Ok(gh.clone()), Some(&[Confirmed::of(&gh)])),
        Account::SignedIn {
            login: "example-owner".to_owned()
        }
    );
}

#[test]
fn the_tracker_is_the_configuration_s() {
    let english = Catalog::new(Language::En);
    let dossier = prepare_state_dir("github-area-tracker");
    fs::create_dir_all(dossier.join("config")).unwrap();
    assert_eq!(
        tracker_in(None, Some(&dossier), None, &english),
        Tracker::NotConfigured
    );
    fs::write(
        dossier.join("config").join("tracker.json"),
        json!({
            "owner": "example-owner",
            "repo": "example-tracker",
            "project_id": "PVT_fixture",
            "status_field_id": "FIELD_fixture",
            "status_options": {},
            "project_url": "https://github.com/users/example-owner/projects/7"
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        tracker_in(None, Some(&dossier), None, &english),
        Tracker::Configured {
            owner: "example-owner".to_owned(),
            repo: "example-tracker".to_owned(),
            project_url: Some("https://github.com/users/example-owner/projects/7".to_owned()),
        }
    );
    fs::write(dossier.join("config").join("tracker.json"), "{ not JSON").unwrap();
    let Tracker::Unreadable(reason) = tracker_in(None, Some(&dossier), None, &english) else {
        panic!("a configuration that does not read is said so")
    };
    assert!(reason.contains("tracker.json"), "{reason}");
}
