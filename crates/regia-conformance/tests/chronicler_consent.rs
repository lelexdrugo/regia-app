//! The user's consent before the chronicler's session (#880, #493/V8): [`PrecheckBudget`], the gate the controller
//! composes for the chronicler, on a configuration folder of the test. The rule of the gate has its own tests
//! (`precheck/budget.rs`); here is what feeds it, the consent read from the settings on the disk, on one usage in the
//! cache of the probes: without the consent the gate is open and the usage says nothing, with it the usage decides,
//! and settings that do not read close the gate.
//!
//! **Nothing here reaches the network.** With the consent and an old cache the gate would ask the providers with the
//! machine's credentials. The clock is fixed and the cache's last attempt is 5 seconds before it, under the 300 of the
//! probes' interval, so the probes are not asked; and were they asked, the two variables of the credentials name
//! files that do not exist, so there is no token to send. The state's rows are the same after the gate: a probe that
//! ran would have written its reading there.
//!
//! One test: it sets the process's environment, as `user_thresholds.rs` does.

use std::fs;
use std::path::Path;

use regia_agents::Platform;
use regia_conformance::{
    FIXTURE_NOW, SESSION_VARIABLES, StateRow, app_config_dir, prepare_state_dir, state_rows,
    workspace_root, write_state,
};
use regia_controller::schedule::{BudgetGate, PrecheckBudget};
use regia_identity::{config_dir_var, env_var, prototype_env_var};
use regia_store::WallTime;
use serde_json::{Value, json};

/// What the configuration folder holds as the user's settings.
#[derive(Debug, Clone, Copy)]
enum Consent {
    /// No file: the user was never asked.
    Absent,
    Refused,
    Granted,
    /// A file that is not the settings' format.
    Malformed,
    /// A folder named as the file: the system does not let it be read.
    Folder,
}

fn place(state: &Path, consent: Consent) {
    let config = app_config_dir(state);
    fs::create_dir_all(&config).expect("the configuration folder");
    let file = config.join(regia_agents::SETTINGS_FILE);
    match consent {
        Consent::Absent => Ok(()),
        Consent::Refused => fs::write(&file, "probes = \"refused\"\n"),
        Consent::Granted => fs::write(&file, "probes = \"granted\"\n"),
        Consent::Malformed => fs::write(&file, "probes = \n"),
        Consent::Folder => fs::create_dir(&file),
    }
    .expect("the settings");
}

/// This process in `state`: its home, state and configuration folders, no prototype, and no credentials. With the
/// variable of Claude's credentials set, neither `CLAUDE_CONFIG_DIR` nor the profiles of Orca are looked for.
fn in_the_test_s_folders(state: &Path) {
    // SAFETY: the only test of this binary sets the environment here, between its cases.
    unsafe {
        std::env::set_var("HOME", state);
        std::env::set_var("USERPROFILE", state);
        std::env::set_var(prototype_env_var("RUNTIME"), state);
        std::env::set_var(config_dir_var(), app_config_dir(state));
        for (name, file) in [
            ("CLAUDE_CREDENTIALS", "no-claude-credentials.json"),
            ("CODEX_AUTH", "no-codex-auth.json"),
        ] {
            std::env::set_var(prototype_env_var(name), state.join(file));
        }
        for name in [
            prototype_env_var("HOME"),
            prototype_env_var("CLAUDE_CARTELLE"),
            env_var("NOW"),
        ] {
            std::env::remove_var(name);
        }
        for name in SESSION_VARIABLES {
            std::env::remove_var(name);
        }
    }
}

fn now() -> WallTime {
    WallTime::parse_iso(FIXTURE_NOW).expect("the fixtures' instant")
}

/// The cache of the probes: Claude's 5-hour window at `pct`, read at the fixed instant, the last attempt 5 seconds
/// before it.
fn cache_row(pct: f64) -> StateRow {
    let path = workspace_root()
        .join("crates")
        .join("regia-store")
        .join("formats")
        .join("store_v1.toml");
    let format: toml::Table =
        toml::from_str(&fs::read_to_string(path).expect("the v1 state format")).expect("TOML");
    let word = |section: &str, key: &str| {
        format[section][key]
            .as_str()
            .unwrap_or_else(|| panic!("{section}.{key}"))
            .to_owned()
    };
    let at = |seconds: f64| {
        now()
            .checked_add_secs(seconds)
            .expect("an instant in range")
            .to_iso()
    };
    let ok = word("usage_statuses", "ok");
    let window = json!({word("usage_window", "status"): ok, word("usage_window", "used_pct"): pct,
        word("usage_window", "remaining_pct"): 100.0 - pct, word("usage_window", "reset"): at(7200.0),
        word("usage_window", "reset_in_s"): 7200});
    let reading = json!({word("usage", "provider"): "claude", word("usage", "status"): ok, word("usage", "plan"): null,
        word("usage", "windows"): {"5h": window}});
    let claude = json!({word("budget", "valid"): reading, word("budget", "valid_at"): at(0.0),
        word("budget", "last"): reading});
    StateRow {
        kind: word("kinds", "cache"),
        key: word("budget", "key"),
        doc: json!({word("budget", "providers"): {"claude": claude}, word("budget", "attempted_at"): at(-5.0)}),
    }
}

/// The gate's answer with these settings and this usage in the cache, which it must leave as it was.
fn gate(label: &str, consent: Consent, pct: f64) -> (bool, Value) {
    let state = prepare_state_dir(&format!("chronicler-consent-{label}"));
    place(&state, consent);
    write_state(&state, &[cache_row(pct)]);
    in_the_test_s_folders(&state);
    let rows = || state_rows(&state);
    let before = rows();
    let answer = PrecheckBudget {
        folder: Some(state.clone()),
        fixed: Some(now()),
    }
    .check(now());
    assert_eq!(rows(), before, "{label}: a probe wrote its reading");
    answer
}

#[test]
fn the_chronicler_s_gate_follows_the_consent_in_the_user_s_settings() {
    let off = || (true, json!({"sonda": "spenta"}));
    // On macOS the probes never read Claude, so with the consent too the cache does not decide.
    let known = |open: bool, pct: f64| {
        if Platform::current().probes_read_claude() {
            (open, json!({"claude_5h_pct": pct}))
        } else {
            (true, json!({"sonda": "non-letta"}))
        }
    };
    // Every case is asked before the verdict, so a failure names all the cases that changed.
    let changed: Vec<String> = [
        ("absent", Consent::Absent, 90.0, off()),
        ("refused", Consent::Refused, 90.0, off()),
        ("granted-10", Consent::Granted, 10.0, known(true, 10.0)),
        ("granted-90", Consent::Granted, 90.0, known(false, 90.0)),
    ]
    .into_iter()
    .filter_map(|(label, consent, pct, expected)| {
        let answer = gate(label, consent, pct);
        (answer != expected).then(|| format!("{label}: {answer:?}, expected {expected:?}"))
    })
    .collect();
    assert!(changed.is_empty(), "{}", changed.join("\n"));

    for (label, consent, why) in [
        (
            "malformed",
            Consent::Malformed,
            "the settings do not parse: ",
        ),
        ("folder", Consent::Folder, "cannot read the settings at "),
    ] {
        let (open, detail) = gate(label, consent, 90.0);
        let reason = detail["motivo"].as_str().unwrap_or_default();
        assert!(
            !open
                && detail["claude_5h_pct"].is_null()
                && reason.starts_with(&format!("the budget does not read: {why}")),
            "{label}: {open} {detail}"
        );
    }
}
