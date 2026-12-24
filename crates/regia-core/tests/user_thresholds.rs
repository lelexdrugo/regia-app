//! The user's thresholds on the core (ADR 0003): the table of the file's states, each with no override, with one in
//! time and with one expired; then what the file refuses, and the prototype's case, where the dossier's file applies.
//!
//! The overrides are written by `set_local`, as `policy set` writes them, and the dossier's file is the compiled
//! copy: their names are the prototype's, which stay out of the Rust sources.

use std::io;

use chrono::{DateTime, Duration, FixedOffset, Utc};
use regia_core::checks::{ThresholdValues, Thresholds};
use regia_core::policy::{self, BudgetValues, UserFile, UserStatus, read_local, set_local};
use regia_core::{Local, LocalStatus, Policy, PolicyError, Values};
use serde_json::json;

/// The compiled copy of the dossier's policy file, at the product's defaults.
const DOSSIER: &str = include_str!("../formats/budget.yaml");

const NAME: &str = "thresholds.toml";

const VALID: &str = "\
[budget]
automatic_max_pct = 70
backfill_max_pct = 40.5
open_per_project = 2
new_per_week = 4
drain = false

[checks]
inbox_days = 3
approved_days = 10
in_progress_stalled_days = 2
comment_window_days = 5
brief_max_findings = 4
decisions_cap_chars = 20
";

fn t0() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-01-10T09:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}

fn utc() -> FixedOffset {
    FixedOffset::east_opt(0).unwrap()
}

fn text(text: &str) -> io::Result<Option<Vec<u8>>> {
    Ok(Some(text.as_bytes().to_vec()))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Override {
    None,
    Active,
    Expired,
}

/// The override `policy set automatic_max_pct=60 --until 12h` writes at t0: read an hour later, or thirteen.
fn local(state: Override) -> (Values, Option<Local>) {
    let none = || read_local(Ok(None), t0(), &utc());
    let written = set_local(
        &Policy::defaults(),
        &none(),
        &["automatic_max_pct=60".to_owned()],
        Some("12h"),
        None,
        t0(),
        &utc(),
    )
    .unwrap();
    let hours = match state {
        Override::None => return none(),
        Override::Active => 1,
        Override::Expired => 13,
    };
    read_local(
        Ok(Some(policy::file_bytes(&written))),
        t0() + Duration::hours(hours),
        &utc(),
    )
}

/// A state of the user's file, and what the policy and the checks make of it without an override.
struct Case {
    name: &'static str,
    read: io::Result<Option<Vec<u8>>>,
    automatic: f64,
    source: &'static str,
    user: Option<UserStatus>,
    inbox_days: u64,
    /// The start of the reason, when the file does not read.
    reason: Option<&'static str>,
}

fn cases() -> Vec<Case> {
    let defaults = Thresholds::defaults().inbox_days;
    let unreadable = |name, read, reason| Case {
        name,
        read,
        automatic: 75.0,
        source: "default",
        user: Some(UserStatus::Unreadable),
        inbox_days: defaults,
        reason: Some(reason),
    };
    vec![
        Case {
            name: "absent",
            read: Ok(None),
            automatic: 75.0,
            source: "default",
            user: None,
            inbox_days: defaults,
            reason: None,
        },
        Case {
            name: "valid",
            read: text(VALID),
            automatic: 70.0,
            source: "file",
            user: Some(UserStatus::Active),
            inbox_days: 3,
            reason: None,
        },
        // No value of the budget: the policy's origin stays the defaults', and the checks take the file's.
        Case {
            name: "one section",
            read: text("[checks]\ninbox_days = 3\n"),
            automatic: 75.0,
            source: "default",
            user: Some(UserStatus::Active),
            inbox_days: 3,
            reason: None,
        },
        unreadable(
            "unknown key",
            text("[budget]\nautomatic_max_pct = 60\nautomatc_max_pct = 50\n"),
            "unknown key: `budget.automatc_max_pct` (allowed: automatic_max_pct, backfill_max_pct,",
        ),
        // The checks' section is valid, and dropped with the budget's: never half.
        unreadable(
            "out of range",
            text("[budget]\nautomatic_max_pct = 101\n\n[checks]\ninbox_days = 3\n"),
            "`budget.automatic_max_pct` is out of range: 101",
        ),
        unreadable(
            "not UTF-8",
            Ok(Some(b"[checks]\ninbox_days = 3 # \xff\n".to_vec())),
            "the file is not UTF-8",
        ),
        unreadable(
            "unreadable",
            Err(io::Error::from(io::ErrorKind::PermissionDenied)),
            "the file does not read: permission denied",
        ),
    ]
}

/// Twenty-one cases: seven states of the file, each with no override, with one in time and with one expired.
#[test]
fn every_state_of_the_file_with_and_without_an_override() {
    let mut seen = 0;
    for case in cases() {
        for state in [Override::None, Override::Active, Override::Expired] {
            let at = format!("{}, override {state:?}", case.name);
            let policy = Policy::of_files(None, &case.read).with_local(local(state));
            let (automatic, source) = match state {
                Override::Active => (60.0, format!("{}+local", case.source)),
                Override::None | Override::Expired => (case.automatic, case.source.to_owned()),
            };
            assert_eq!(
                (policy.automatic_max_pct, policy.source()),
                (automatic, source.as_str()),
                "{at}"
            );
            assert_eq!(policy.user.map(|user| user.status), case.user, "{at}");
            match case.reason {
                Some(start) => assert!(
                    policy
                        .reason
                        .as_deref()
                        .is_some_and(|reason| reason.starts_with(start)),
                    "{at}: {:?}",
                    policy.reason
                ),
                None => assert_eq!(policy.reason, None, "{at}"),
            }
            let shown = policy.to_json();
            assert_eq!(shown.get("user").is_some(), case.user.is_some(), "{at}");
            assert_eq!(shown.get("origins").is_some(), case.user.is_some(), "{at}");
            if case.user.is_some() {
                let automatic_from = match (state, case.automatic) {
                    (Override::Active, _) => "local",
                    (_, 70.0) => "user",
                    _ => "default",
                };
                assert_eq!(
                    shown["origins"]["automatic_max_pct"], automatic_from,
                    "{at}"
                );
            }
            let local_status = policy.local.as_ref().map(|local| local.status);
            assert_eq!(
                local_status,
                match state {
                    Override::None => None,
                    Override::Active => Some(LocalStatus::Active),
                    Override::Expired => Some(LocalStatus::Expired),
                },
                "{at}"
            );
            // The checks read the same file the same way, whatever the override, which is the budget's alone.
            let (thresholds, why) = Thresholds::of_user(NAME, &case.read);
            assert_eq!(thresholds.inbox_days, case.inbox_days, "{at}");
            assert_eq!(why.is_some(), case.reason.is_some(), "{at}: {why:?}");
            if let (Some(why), Some(start)) = (&why, case.reason) {
                // An error of the system is said by its kind alone: the sentence already says the file does not read.
                let start = start
                    .strip_prefix("the file does not read: ")
                    .unwrap_or(start);
                assert!(
                    why.starts_with(&format!("{NAME} does not read ({start}"))
                        && why.ends_with("): the defaults apply"),
                    "{at}: {why}"
                );
            }
            seen += 1;
        }
    }
    assert_eq!(seen, 21);
}

/// A valid file sets each value it names, and `origins` says where each value of the policy comes from.
#[test]
fn a_valid_file_sets_each_value_and_says_where_it_comes_from() {
    let policy = Policy::of_files(None, &text(VALID));
    assert_eq!(
        (
            policy.automatic_max_pct,
            policy.backfill_max_pct,
            policy.open_per_project,
            policy.new_per_week,
            policy.drain,
            policy.proposal_caps,
            policy.backfill,
        ),
        (70.0, 40.5, 2, 4, false, true, true)
    );
    let shown = policy.to_json();
    assert_eq!(
        shown["user"],
        json!({"status": "active", "values": {
            "automatic_max_pct": 70.0, "backfill_max_pct": 40.5, "open_per_project": 2, "new_per_week": 4,
            "drain": false
        }})
    );
    assert_eq!(
        shown["origins"],
        json!({
            "automatic_max_pct": "user", "backfill_max_pct": "user", "open_per_project": "user",
            "new_per_week": "user", "proposal_caps": "default", "backfill": "default", "drain": "user"
        })
    );
    let (thresholds, why) = Thresholds::of_user(NAME, &text(VALID));
    assert_eq!(why, None);
    assert_eq!(
        (
            thresholds.inbox_days,
            thresholds.approved_days,
            thresholds.in_progress_days,
            thresholds.comment_window_days,
            thresholds.brief_max,
            thresholds.decisions_cap,
        ),
        (3, 10, 2, 5, 4, 20)
    );
    // The override goes over the file, key by key; turned off, backfill takes the automatic threshold.
    let none = read_local(Ok(None), t0(), &utc());
    let written = set_local(
        &policy,
        &none,
        &["new_per_week=9".to_owned(), "backfill=off".to_owned()],
        None,
        None,
        t0(),
        &utc(),
    )
    .unwrap();
    let over = policy.with_local(read_local(
        Ok(Some(policy::file_bytes(&written))),
        t0(),
        &utc(),
    ));
    assert_eq!(
        (over.source(), over.new_per_week, over.backfill_max_pct),
        ("file+local", 9, 70.0)
    );
    let origins = &over.to_json()["origins"];
    assert_eq!(
        (
            &origins["automatic_max_pct"],
            &origins["backfill_max_pct"],
            &origins["new_per_week"],
            &origins["backfill"],
            &origins["open_per_project"],
        ),
        (
            &json!("user"),
            &json!("local"),
            &json!("local"),
            &json!("local"),
            &json!("user")
        )
    );
    // The values the file sets stay the file's, even where the override covers them.
    assert_eq!(over.to_json()["user"]["values"]["new_per_week"], 4);
}

/// `automatic_max_pct = 40` alone is refused: the default backfill is 50. With a backfill at most 40 it reads.
#[test]
fn an_automatic_threshold_below_the_default_backfill_is_refused_alone() {
    assert_eq!(
        UserFile::parse(b"[budget]\nautomatic_max_pct = 40\n"),
        Err(PolicyError::BackfillAboveAutomatic)
    );
    let refused = Policy::of_files(None, &text("[budget]\nautomatic_max_pct = 40\n"));
    assert_eq!(
        (refused.automatic_max_pct, refused.reason.as_deref()),
        (
            75.0,
            Some("the backfill threshold is above the automatic work's")
        )
    );
    let read =
        UserFile::parse(b"[budget]\nautomatic_max_pct = 40\nbackfill_max_pct = 30\n").unwrap();
    assert_eq!(
        read.budget,
        BudgetValues {
            automatic_max_pct: Some(40.0),
            backfill_max_pct: Some(30.0),
            ..BudgetValues::default()
        }
    );
}

/// What the file refuses, whole, and what it reads.
#[test]
fn what_the_file_refuses_and_what_it_reads() {
    let refused = |bytes: &str| UserFile::parse(bytes.as_bytes()).unwrap_err().to_string();
    assert!(
        refused("[budget]\nautomatic_max_pct 60\n").starts_with("line 2: "),
        "{}",
        refused("[budget]\nautomatic_max_pct 60\n")
    );
    assert_eq!(refused("budget = 3\n"), "`budget` is not a section");
    assert_eq!(
        refused("[workers]\n"),
        "unknown key: `workers` (allowed: budget, checks)"
    );
    assert_eq!(
        refused("[budget]\nproposal_caps = false\n"),
        "unknown key: `budget.proposal_caps` (allowed: automatic_max_pct, backfill_max_pct, open_per_project, \
         new_per_week, drain)"
    );
    assert_eq!(
        refused("[budget]\nopen_per_project = 2.0\n"),
        "`budget.open_per_project` is not a whole number: '2.0'"
    );
    assert_eq!(
        refused("[budget]\nautomatic_max_pct = \"60\"\n"),
        "`budget.automatic_max_pct` is not a number: '\"60\"'"
    );
    assert_eq!(
        refused("[budget]\nautomatic_max_pct = 0\n"),
        "`budget.automatic_max_pct` is out of range: 0"
    );
    assert_eq!(
        refused("[budget]\ndrain = \"on\"\n"),
        "`budget.drain` is true or false: \"on\""
    );
    // A broken section of the checks drops the budget's too: the file never applies in half.
    let half = Policy::of_files(
        None,
        &text("[budget]\nautomatic_max_pct = 60\n\n[checks]\ninbox_days = 0\n"),
    );
    assert_eq!(
        (half.automatic_max_pct, half.user.map(|user| user.status)),
        (75.0, Some(UserStatus::Unreadable))
    );
    assert_eq!(
        refused("[checks]\ninbox_days = 0\n"),
        "`checks.inbox_days` is out of range: 0"
    );
    assert_eq!(
        refused("[checks]\ninbox_days_ = 3\n"),
        format!(
            "unknown key: `checks.inbox_days_` (allowed: {})",
            ThresholdValues::KEYS.join(", ")
        )
    );
    // An empty file reads and sets nothing; a decimal percentage reads.
    let empty = Policy::of_files(None, &text(""));
    assert_eq!(
        (
            empty.source(),
            empty.user.map(|user| user.status),
            empty.reason.clone()
        ),
        ("default", Some(UserStatus::Active), None)
    );
    assert_eq!(
        empty.to_json()["user"],
        json!({"status": "active", "values": {}})
    );
    assert_eq!(
        UserFile::parse(b"[budget]\nautomatic_max_pct = 62.5\n")
            .unwrap()
            .budget
            .automatic_max_pct,
        Some(62.5)
    );
    // A reason is cut at 120 characters, and names no folder.
    let long = format!("[budget]\n{} = 1\n", "x".repeat(200));
    let cut = Policy::of_files(None, &text(&long)).reason.unwrap();
    assert_eq!(cut.chars().count(), 120);
}

/// With the prototype here, its dossier's file is the only source: the user's file, there or not, readable or not,
/// changes no value, and only `user` says it is not applied.
#[test]
fn with_the_prototype_the_dossier_s_file_applies_and_the_user_s_is_only_said() {
    let dossier = || Some(Ok(DOSSIER.as_bytes().to_vec()));
    let alone = Policy::of_files(dossier(), &Ok(None));
    assert_eq!(alone, Policy::from_file(Ok(DOSSIER.as_bytes().to_vec())));
    for read in [
        text(VALID),
        text("[budget]\nautomatic_max_pct = 40\n"),
        Err(io::Error::from(io::ErrorKind::PermissionDenied)),
    ] {
        let policy = Policy::of_files(dossier(), &read);
        assert_eq!(
            (
                policy.automatic_max_pct,
                policy.source(),
                policy.reason.as_deref()
            ),
            (75.0, "file", None)
        );
        let mut shown = policy.to_json();
        assert_eq!(shown["user"], json!({"status": "ignored"}));
        assert!(shown.get("origins").is_none());
        shown.as_object_mut().unwrap().remove("user");
        assert_eq!(shown, alone.to_json());
    }
    // A dossier's file that does not read keeps today's reason, the user's file still not applied.
    let missing = Policy::of_files(
        Some(Err(io::Error::from(io::ErrorKind::NotFound))),
        &text(VALID),
    );
    assert_eq!(
        (missing.source(), missing.automatic_max_pct),
        ("default", 75.0)
    );
    assert!(missing.reason.is_some());
    assert_eq!(
        missing.user.map(|user| user.status),
        Some(UserStatus::Ignored)
    );
}
