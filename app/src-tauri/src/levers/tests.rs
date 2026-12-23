//! The levers' module: the budget's change and its checks, the summary of a new principal, the closed sets.

use std::path::PathBuf;

use regia_i18n::Language;
use regia_runtime::console::budget_refused;

use super::*;

/// A folder of the test's own under the workspace's `target/`, emptied first.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-levers-app")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn levers(name: &str) -> (Levers, PathBuf) {
    let dir = folder(name);
    (
        Levers::new(Arc::new(UnwiredLevers {
            folder: Some(dir.clone()),
        })),
        dir,
    )
}

#[test]
fn the_services_are_the_agents_own() {
    for id in ServiceId::ALL {
        assert_eq!(Service::of(id).id(), id);
    }
}

#[test]
fn a_budget_change_writes_the_override_and_a_reset_removes_it() {
    let (levers, dir) = levers("budget");
    let override_file = dir.join(regia_core::policy::local_file_name());
    let policy = levers
        .set_budget(&BudgetChange {
            automatic_max_pct: Some(60.0),
            proposal_caps: Some(false),
            expiry: Some(Expiry::Until),
            until: Some("12h".to_owned()),
            note: Some("a quiet day".to_owned()),
            ..BudgetChange::default()
        })
        .expect("written");
    assert_eq!(
        (
            policy.automatic_max_pct,
            policy.proposal_caps,
            policy.source
        ),
        (60.0, false, PolicySource::DefaultLocal)
    );
    let local = policy.local.expect("the override");
    assert_eq!(local.state, OverrideState::Active);
    assert!(local.until.is_some());
    assert_eq!(local.note.as_deref(), Some("a quiet day"));
    assert_eq!(
        local.levers,
        vec![BudgetLever::AutomaticMaxPct, BudgetLever::ProposalCaps]
    );
    assert!(override_file.is_file());
    // The view reads it back, and with no consent the quota says the probes are off.
    let view = levers.view(None);
    assert_eq!(
        view.policy.as_ref().map(|p| p.automatic_max_pct),
        Some(60.0)
    );
    assert!(!view.consent);
    assert!(
        view.budget
            .providers
            .iter()
            .all(|provider| provider.status == crate::ipc::UsageState::ProbeOff),
        "{:?}",
        view.budget
    );
    // No expiry: the values stay, the end goes.
    let open = levers
        .set_budget(&BudgetChange {
            expiry: Some(Expiry::Never),
            ..BudgetChange::default()
        })
        .expect("the expiry dropped");
    assert_eq!(open.automatic_max_pct, 60.0);
    assert_eq!(open.local.and_then(|local| local.until), None);
    let reset = levers
        .set_budget(&BudgetChange {
            reset: Some(true),
            ..BudgetChange::default()
        })
        .expect("removed");
    assert_eq!(reset.source, PolicySource::Default);
    assert!(!override_file.exists());
}

#[test]
fn a_budget_change_is_checked_before_it_writes() {
    let (levers, dir) = levers("budget-refused");
    let refused = [
        BudgetChange::default(),
        BudgetChange {
            reset: Some(true),
            automatic_max_pct: Some(50.0),
            ..BudgetChange::default()
        },
        BudgetChange {
            automatic_max_pct: Some(50.0),
            expiry: Some(Expiry::Until),
            ..BudgetChange::default()
        },
        BudgetChange {
            automatic_max_pct: Some(50.0),
            until: Some("3d".to_owned()),
            ..BudgetChange::default()
        },
        BudgetChange {
            automatic_max_pct: Some(50.0),
            note: Some("x".repeat(NOTE_BYTES + 1)),
            ..BudgetChange::default()
        },
        BudgetChange {
            automatic_max_pct: Some(50.0),
            expiry: Some(Expiry::Until),
            until: Some("yesterday".to_owned()),
            ..BudgetChange::default()
        },
        // Values that do not fit together: the backfill above the automatic work's threshold.
        BudgetChange {
            automatic_max_pct: Some(40.0),
            ..BudgetChange::default()
        },
        BudgetChange {
            automatic_max_pct: Some(101.0),
            ..BudgetChange::default()
        },
    ];
    for change in refused {
        assert!(levers.set_budget(&change).is_err(), "{change:?}");
    }
    assert!(
        !dir.join(regia_core::policy::local_file_name()).exists(),
        "nothing written"
    );
    let unknown = serde_json::from_str::<BudgetChange>(r#"{"drain":true}"#);
    assert!(unknown.is_err(), "a field it does not know");
}

#[test]
fn the_summary_of_a_new_principal_says_what_changes() {
    let settings = AgentSettings::default();
    let before = jobs(&settings).unwrap();
    let after = jobs_with(&settings, ServiceId::Codex).unwrap();
    let catalog = Catalog::new(Language::En);
    let summary = principal_summary(&before, &after, &Ok(budget_refused()), 90.0, &catalog);
    for said in [
        "codex becomes the principal service, in place of claude.",
        "The orchestrator's steps go to codex, the writing to codex, the code to codex; review with another model goes to claude.",
        "Past its deadline of 20 minutes, the review now moves to codex, no longer to claude.",
        "The usage probes are off: the quota of codex is not measured.",
        "Above 90 % of Claude's 5-hour window no automatic work starts, whatever the principal.",
        "a controller already on keeps claude until you turn it off and on again.",
        "Change the principal?",
    ] {
        assert!(summary.contains(said), "{said}\n{summary}");
    }
    let italian = principal_summary(
        &before,
        &after,
        &Err("not read".to_owned()),
        75.0,
        &Catalog::new(Language::It),
    );
    assert!(
        italian.contains("75 %") && italian.contains("codex"),
        "{italian}"
    );
    assert!(
        !italian.contains("settings-principal"),
        "every id has its words: {italian}"
    );
}

/// A role with a service of its own does not move with the principal, and the summary says so.
#[test]
fn the_summary_names_the_service_of_each_job() {
    let settings = AgentSettings::parse("[roles.code]\nservice = \"claude\"\n").unwrap();
    let before = jobs(&settings).unwrap();
    let after = jobs_with(&settings, ServiceId::Codex).unwrap();
    assert_eq!(
        (after.writing, after.code),
        (ServiceId::Codex, ServiceId::Claude)
    );
    let summary = principal_summary(
        &before,
        &after,
        &Ok(budget_refused()),
        75.0,
        &Catalog::new(Language::En),
    );
    assert!(
        summary.contains("the writing to codex, the code to claude;"),
        "{summary}"
    );
}

#[test]
fn a_project_s_id_is_a_token() {
    assert_eq!(checked_project("alpha-2"), Ok("alpha-2"));
    for wrong in ["", "Alpha", "../x", "a b", &"a".repeat(65)] {
        assert!(checked_project(wrong).is_err(), "{wrong}");
    }
}
