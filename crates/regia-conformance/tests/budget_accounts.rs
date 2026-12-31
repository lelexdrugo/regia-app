//! #898: Claude's accounts against the prototype (#804 of the dossier). Each case of `fixtures/budget/accounts/table.json`
//! lays out the same folders the prototype read, with the same answers keyed by token; `python.json` holds what the
//! prototype did on them, recorded by `oracle/budget_accounts_record.py`: its reading, the tokens it sent, and its budget
//! gate at the table's threshold. The product must read the same accounts with the same calls, give the same reading
//! (in format v1, so either side reads what the other stores, and in the contract's names through the facade's table),
//! and its gate, on that reading stored in its cache, must decide the same. The reasons are the one difference by
//! contract (English here, Italian there): of a reason, what must match is that there is one and which accounts it
//! names. No token, no full organization, no name, no address and no path of a case reaches any output or the cache.
//! No real credentials are read and no endpoint is asked.
//!
//! With `CLAUDE_CONFIG_DIR` naming another folder than the home's the two differ on purpose (#927): there the product's
//! main account is the variable's, and the prototype's stays the home's. The table has one such case, `home-folders`,
//! where every account in use reads and the outcome is the same; those where it is not are in this file, with no
//! recording.

use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use regia_agents::{
    Bearer, CLAUDE_URL, Env, Platform, ProbeConsent, Transport, TransportError, UsageProbes,
};
use regia_conformance::fixtures_root;
use regia_controller::precheck::automatic_gate;
use regia_facade::Table;
use regia_store::{ManualClock, ProviderUsage, Reading, Store, WallTime};
use serde_json::{Map, Value, json};

/// Values that a case writes and no output may hold, besides its tokens and organizations.
const NEVER_OUT: [&str; 4] = [
    "canary-refresh-never-printed",
    "canary.person@example.invalid",
    "Canary Person",
    "never-printed",
];

fn accounts_dir() -> PathBuf {
    fixtures_root().join("budget").join("accounts")
}

fn read(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(accounts_dir().join(name)).unwrap()).unwrap()
}

/// The endpoint, answering each token from the case, and keeping the tokens it was sent in order.
#[derive(Clone)]
struct Answers {
    answers: Map<String, Value>,
    calls: Arc<Mutex<Vec<String>>>,
}

impl Transport for Answers {
    fn get(
        &self,
        url: &str,
        bearer: &Bearer,
        _headers: &[(&'static str, String)],
    ) -> Result<Vec<u8>, TransportError> {
        assert_eq!(url, CLAUDE_URL, "only Claude's endpoint");
        let token = bearer.expose().to_owned();
        self.calls.lock().unwrap().push(token.clone());
        let answer = self.answers.get(&token).expect("a token the case answers");
        match answer.get("http").and_then(Value::as_u64) {
            Some(code) => Err(TransportError::Status(u16::try_from(code).unwrap())),
            None => Ok(answer.to_string().into_bytes()),
        }
    }
}

/// A folder of Claude Code's as the case says, as the oracle's `write_folder` writes it.
fn write_folder(folder: &Path, spec: &Value, now: i64, identity_in_home: Option<&Path>) {
    std::fs::create_dir_all(folder).unwrap();
    match spec["credentials"].as_str() {
        Some("absent") => return,
        Some("garbled") => {
            std::fs::write(folder.join(".credentials.json"), "{not json").unwrap();
            return;
        }
        _ => {}
    }
    let mut oauth = json!({"accessToken": spec["token"], "refreshToken": "canary-refresh-never-printed", "subscriptionType": spec["plan"]});
    if let Some(expires_in) = spec["expires_in_s"].as_i64() {
        oauth["expiresAt"] = json!((now + expires_in) * 1000);
    }
    if spec["in"] == "credentials" {
        oauth["organizationUuid"] = spec["organization"].clone();
    }
    std::fs::write(
        folder.join(".credentials.json"),
        json!({"claudeAiOauth": oauth}).to_string(),
    )
    .unwrap();
    let identity = identity_in_home.map_or_else(|| folder.join(".claude.json"), Path::to_path_buf);
    if spec["identity"] == "garbled" {
        std::fs::write(identity, "{not json").unwrap();
        return;
    }
    let mut account =
        json!({"emailAddress": "canary.person@example.invalid", "displayName": "Canary Person"});
    if spec["in"] == "identity" {
        account["organizationUuid"] = spec["organization"].clone();
    }
    if let Some(extra) = spec.get("extra_usage_local") {
        account["hasExtraUsageEnabled"] = extra.clone();
    }
    std::fs::write(identity, json!({"oauthAccount": account}).to_string()).unwrap();
}

/// The case's folders under `base`, and the environment that points the probes at them: the oracle's `lay_out`.
fn lay_out(case: &Value, base: &Path, now: i64) -> Env {
    if base.exists() {
        std::fs::remove_dir_all(base).unwrap();
    }
    let folders = case["folders"].as_array().unwrap();
    let home_variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let mut pairs: Vec<(String, PathBuf)> = Vec::new();
    if case["home"] != true {
        let mut profiles = Vec::new();
        for spec in folders {
            let default = spec["where"] == "default";
            let folder = base.join(if default {
                "default"
            } else {
                spec["name"].as_str().unwrap()
            });
            write_folder(&folder, spec, now, None);
            if default {
                pairs.push((
                    "REGIA_CLAUDE_CREDENTIALS".to_owned(),
                    folder.join(".credentials.json"),
                ));
            } else {
                profiles.push(folder);
            }
        }
        pairs.push((
            "REGIA_CLAUDE_CARTELLE".to_owned(),
            PathBuf::from(std::env::join_paths(profiles).unwrap()),
        ));
        pairs.push((home_variable.to_owned(), base.join("no-home")));
        return Env::from_pairs(pairs);
    }
    let (home, orca) = (base.join("home"), base.join("orca"));
    pairs.push((home_variable.to_owned(), home.clone()));
    let environment_is_default = case["environment_is_default"] == true;
    pairs.push((
        "REGIA_ORCA_DATI".to_owned(),
        if environment_is_default {
            PathBuf::new()
        } else {
            orca.clone()
        },
    ));
    for spec in folders {
        match spec["where"].as_str().unwrap() {
            "default" => write_folder(
                &home.join(".claude"),
                spec,
                now,
                Some(&home.join(".claude.json")),
            ),
            "environment" => {
                write_folder(&base.join("environment"), spec, now, None);
                pairs.push(("CLAUDE_CONFIG_DIR".to_owned(), base.join("environment")));
            }
            _ => write_folder(
                &orca
                    .join("claude-profiles")
                    .join(spec["name"].as_str().unwrap())
                    .join("home"),
                spec,
                now,
                None,
            ),
        }
    }
    if environment_is_default {
        pairs.push(("CLAUDE_CONFIG_DIR".to_owned(), home.join(".claude")));
    }
    if orca.is_dir() {
        std::fs::write(orca.join("claude-profiles").join("selected-host"), "x").unwrap();
    }
    Env::from_pairs(pairs)
}

/// The accounts a reason names, `<organization> (<plan>)`, in order.
fn named(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("account ") {
        let after = &rest[at + "account ".len()..];
        if let Some(open) = after.find(" (")
            && let Some(close) = after[open + 2..].find(')')
            && !after[..open].contains(' ')
        {
            out.push(format!(
                "{} ({})",
                &after[..open],
                &after[open + 2..open + 2 + close]
            ));
            rest = &after[open + 2 + close..];
            continue;
        }
        rest = after;
    }
    out
}

/// `value` with each reason and note replaced by the accounts it names: the one part of a reason both sides share.
fn normalized(value: &Value) -> Value {
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, field)| {
                    let prose = ["motivo", "nota", "reason", "note"].contains(&key.as_str());
                    let field = match (prose, field.as_str()) {
                        (true, Some(text)) => json!({"names": named(text)}),
                        _ => normalized(field),
                    };
                    (key.clone(), field)
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(normalized).collect()),
        other => other.clone(),
    }
}

fn clock(now: i64) -> ManualClock {
    ManualClock::new(
        WallTime::from_unix_micros(now * 1_000_000).unwrap(),
        0.0,
        "rust/manual",
    )
}

/// What the product does on `case`: its reading, the tokens it sent, its gate on the reading stored in a fresh cache,
/// and every byte of that cache.
struct Native {
    claude: ProviderUsage,
    calls: Vec<String>,
    gate: (bool, Value),
    stored: String,
}

/// Where `case` lays out its folders and its cache. `test` names the folder of the test that asks, so tests running at
/// once never share one.
fn base_of(test: &str, case: &Value) -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("budget-accounts")
        .join(test)
        .join(case["name"].as_str().unwrap())
}

/// `case` laid out in fresh folders, and read once.
fn native(test: &str, case: &Value, now: i64, threshold: f64) -> Native {
    let base = base_of(test, case);
    let env = lay_out(case, &base, now);
    round(&base, env, &case["answers"], now, threshold)
}

/// One reading at `now` of the folders that `env` names, through the cache in `base`, which keeps what an earlier round
/// left there.
fn round(base: &Path, env: Env, answers: &Value, now: i64, threshold: f64) -> Native {
    let answers = Answers {
        answers: answers.as_object().unwrap().clone(),
        calls: Arc::default(),
    };
    let claude = UsageProbes::new(ProbeConsent::Granted, env, answers.clone())
        .with_clock(clock(now))
        .on_platform(Platform::Other)
        .claude();
    let state = base.join("state");
    let store = Store::at(&state).unwrap().with_clock(clock(now));
    let reading = store
        .budget(300, true, || {
            Ok::<_, Infallible>(Reading {
                generated: None,
                providers: vec![("claude".to_owned(), claude.clone())],
                cache: None,
            })
        })
        .unwrap();
    let cached = reading.provider("claude").cloned();
    let at = WallTime::from_unix_micros(now * 1_000_000).unwrap();
    let gate = automatic_gate(
        ProbeConsent::Granted,
        Platform::Other,
        || Ok((threshold, cached)),
        at,
    )
    .unwrap();
    let mut stored = String::new();
    for entry in std::fs::read_dir(&state).unwrap() {
        stored.push_str(&String::from_utf8_lossy(
            &std::fs::read(entry.unwrap().path()).unwrap(),
        ));
    }
    let calls = answers.calls.lock().unwrap().clone();
    Native {
        claude,
        calls,
        gate,
        stored,
    }
}

/// Acceptance 1 and 5 of #898: every case of the table, as the prototype read it.
#[test]
fn every_case_of_the_table_gives_the_prototype_s_outcome() {
    let (table, recorded) = (read("table.json"), read("python.json"));
    let now = table["now"].as_i64().unwrap();
    let threshold = table["threshold"].as_f64().unwrap();
    let cases = table["cases"].as_array().unwrap();
    assert!(cases.len() >= 9, "the table's cases");
    let facade = Table::embedded();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let python = &recorded["cases"][name];
        let ours = native("table", case, now, threshold);
        assert_eq!(
            json!(ours.calls),
            python["calls"],
            "{name}: one call per account, the same"
        );
        assert_eq!(
            normalized(&ours.claude.to_v1().unwrap()),
            normalized(&python["reading"]),
            "{name}: the reading in format v1"
        );
        let english = facade
            .translate_output(
                "budget",
                &json!({"provider": {"claude": python["reading"]}}),
            )
            .unwrap();
        assert_eq!(
            normalized(&serde_json::to_value(&ours.claude).unwrap()),
            normalized(&english["provider"]["claude"]),
            "{name}: the reading in the contract's names"
        );
        assert_eq!(
            (json!(ours.gate.0), normalized(&ours.gate.1)),
            (
                python["gate"]["ok"].clone(),
                normalized(&python["gate"]["detail"])
            ),
            "{name}: the gate at {threshold}"
        );
        assert_nothing_leaks(case, &ours);
    }
}

/// No token, whole organization, name, address or path of `case` in any output of `ours`, the cache included.
fn assert_nothing_leaks(case: &Value, ours: &Native) {
    let name = case["name"].as_str().unwrap();
    let outputs = [
        ours.claude.to_v1().unwrap().to_string(),
        serde_json::to_string(&ours.claude).unwrap(),
        format!("{:?}", ours.claude),
        ours.gate.1.to_string(),
        ours.stored.clone(),
    ];
    let organizations = case["folders"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|folder| folder["organization"].as_str());
    let secrets: Vec<String> = case["answers"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .chain(organizations.map(str::to_owned))
        .chain(NEVER_OUT.iter().map(|text| (*text).to_owned()))
        .chain(["budget-accounts".to_owned(), ".credentials".to_owned()])
        .collect();
    for output in &outputs {
        for secret in &secrets {
            assert!(
                !output.contains(secret.as_str()),
                "{name}: `{secret}` came out"
            );
        }
    }
}

/// Acceptance 3 of #898: a default account at 10 % and a profile at 95 %. The prototype's gate at 75 stops, and so
/// must the product's, naming the profile: before #898 it read the default account alone, at 10 %, and launched.
#[test]
fn with_two_accounts_at_95_and_10_the_gate_stops_as_the_prototype_s() {
    let (table, recorded) = (read("table.json"), read("python.json"));
    let case = table["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "decision-95-10")
        .unwrap();
    let python = &recorded["cases"]["decision-95-10"]["gate"];
    assert_eq!(
        (&python["ok"], &python["detail"]["claude_5h_pct"]),
        (&json!(false), &json!(95.0))
    );
    let ours = native(
        "decision",
        case,
        table["now"].as_i64().unwrap(),
        table["threshold"].as_f64().unwrap(),
    );
    assert_eq!(
        (json!(ours.gate.0), &ours.gate.1["claude_5h_pct"]),
        (json!(false), &json!(95.0)),
        "the product launched where the prototype stops: {}",
        ours.gate.1
    );
    assert_eq!(ours.gate.1["account"], python["detail"]["account"]);
}

/// 2026-11-11T02:00:00Z, the table's, and its threshold.
const NOW: i64 = 1_794_362_400;
const THRESHOLD: f64 = 75.0;

/// A folder of a case of #927, at `place` (`environment`, the folder `CLAUDE_CONFIG_DIR` names; `default`, the home's;
/// `orca`, a profile), of the account `letter`, whose token expires in `expires_in_s`.
fn folder(place: &str, letter: char, expires_in_s: i64) -> Value {
    json!({"where": place, "name": "p-one", "token": token(place, letter), "plan": "pro", "in": "credentials",
        "organization": format!("0000000{letter}-1111-4111-8111-00000000000{letter}"), "expires_in_s": expires_in_s})
}

fn token(place: &str, letter: char) -> String {
    format!("canary-{place}-{letter}-never-printed")
}

/// An answer with `used` per cent in both windows.
fn used(used: f64) -> Value {
    json!({"five_hour": {"utilization": used, "resets_at": "2026-11-11T05:30:00+00:00"},
        "seven_day": {"utilization": used, "resets_at": "2026-11-16T09:00:00+00:00"}})
}

/// A case with the folders in the home: `answers` by the place and the letter of the token they answer.
fn moved(name: &str, folders: &[Value], answers: &[(&str, char, Value)]) -> Value {
    let answers: Map<String, Value> = answers
        .iter()
        .map(|(place, letter, answer)| (token(place, *letter), answer.clone()))
        .collect();
    json!({"name": name, "home": true, "folders": folders, "answers": answers})
}

/// Each account's origin, status and shortened organization, in the reading's order.
fn accounts(claude: &ProviderUsage) -> Vec<(String, String, Option<String>)> {
    let english = serde_json::to_value(claude).unwrap();
    let text = |value: &Value| value.as_str().map(str::to_owned);
    english["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|account| {
            (
                text(&account["origin"]).unwrap(),
                text(&account["status"]).unwrap(),
                text(&account["organization"]),
            )
        })
        .collect()
}

fn account(origin: &str, status: &str, letter: char) -> (String, String, Option<String>) {
    (
        origin.to_owned(),
        status.to_owned(),
        Some(format!("0000000{letter}")),
    )
}

/// #927, Acceptance 1: who keeps Claude only in the folder of `CLAUDE_CONFIG_DIR` has a budget that reads, and the gate
/// decides on its share.
#[test]
fn with_claude_only_in_the_variable_s_folder_the_gate_decides_on_its_share() {
    for (name, share, open) in [("alone-under", 40.0, true), ("alone-over", 90.0, false)] {
        let case = moved(
            name,
            &[folder("environment", 'b', 3600)],
            &[("environment", 'b', used(share))],
        );
        let ours = native("variable", &case, NOW, THRESHOLD);
        assert_eq!(
            (ours.gate.0, &ours.gate.1["claude_5h_pct"]),
            (open, &json!(share)),
            "{name}: {}",
            ours.gate.1
        );
        assert_eq!(
            accounts(&ours.claude),
            [account("ambiente", "ok", 'b')],
            "{name}: the home's folder is not there, and is skipped"
        );
        assert_eq!(ours.calls, [token("environment", 'b')], "{name}");
        assert_nothing_leaks(&case, &ours);
    }
}

/// #927, Acceptance 2: the sign-in left behind in the home's folder expired. It is not in use, and does not hold the
/// budget of the variable's folder.
#[test]
fn an_expired_sign_in_left_in_the_home_is_not_in_use() {
    let case = moved(
        "left-behind",
        &[
            folder("default", 'a', -86_400),
            folder("environment", 'b', 3600),
        ],
        &[("environment", 'b', used(40.0))],
    );
    let ours = native("variable", &case, NOW, THRESHOLD);
    assert_eq!(
        (ours.gate.0, &ours.gate.1["claude_5h_pct"]),
        (true, &json!(40.0)),
        "{}",
        ours.gate.1
    );
    assert_eq!(
        accounts(&ours.claude),
        [
            account("default", "not_in_use", 'a'),
            account("ambiente", "ok", 'b')
        ]
    );
    assert_eq!(ours.calls, [token("environment", 'b')]);
    assert_nothing_leaks(&case, &ours);
}

/// #927, Acceptance 4: both in use, the worst of the two decides, whichever folder it is in.
#[test]
fn with_both_folders_in_use_the_worst_decides_whichever_it_is() {
    for (name, home, variable, worst) in [
        ("worst-in-the-variable", 10.0, 95.0, "pro 0000000b"),
        ("worst-in-the-home", 95.0, 10.0, "pro 0000000a"),
    ] {
        let case = moved(
            name,
            &[
                folder("default", 'a', 3600),
                folder("environment", 'b', 3600),
            ],
            &[
                ("default", 'a', used(home)),
                ("environment", 'b', used(variable)),
            ],
        );
        let ours = native("variable", &case, NOW, THRESHOLD);
        assert_eq!(
            (ours.gate.0, &ours.gate.1),
            (false, &json!({"claude_5h_pct": 95.0, "account": worst})),
            "{name}"
        );
        assert_nothing_leaks(&case, &ours);
    }
}

/// #927, Change 1 and 2: the variable's folder is the one that must read. Expired, never signed in or garbled, the
/// budget is unknown even with the home's folder in use; the home's folder in use must read too.
#[test]
fn a_folder_in_use_that_does_not_read_leaves_the_budget_unknown() {
    let not_read =
        |place: &str, credentials: &str| json!({"where": place, "credentials": credentials});
    let home = || folder("default", 'a', 3600);
    for (name, folders, reason) in [
        (
            "variable-expired",
            [home(), folder("environment", 'b', -60)],
            "token expired: Claude Code renews it, the probe does not",
        ),
        (
            "variable-never-signed-in",
            [home(), not_read("environment", "absent")],
            "Claude's credentials were not found",
        ),
        (
            "variable-garbled",
            [home(), not_read("environment", "garbled")],
            "Claude's credentials cannot be read",
        ),
        (
            "home-garbled",
            [
                not_read("default", "garbled"),
                folder("environment", 'b', 3600),
            ],
            "account ? (?): the profile's credentials cannot be read",
        ),
    ] {
        let case = moved(
            name,
            &folders,
            &[
                ("default", 'a', used(10.0)),
                ("environment", 'b', used(10.0)),
            ],
        );
        let ours = native("variable", &case, NOW, THRESHOLD);
        assert_eq!(
            (ours.gate.0, &ours.gate.1["claude_5h_pct"]),
            (false, &Value::Null),
            "{name}: {}",
            ours.gate.1
        );
        assert_eq!(ours.claude.reason.as_deref(), Some(reason), "{name}");
        assert_nothing_leaks(&case, &ours);
    }
}

/// #927: one organization in both folders is one account, the main one. The variable's token is the one sent, so what
/// was left in the home cannot fail for it; expired, the other's serves, and the account is still the variable's.
#[test]
fn one_organization_in_both_folders_is_the_main_account() {
    for (name, variable_expires_in_s, sent) in [
        ("same-valid", 3600, "environment"),
        ("same-expired", -60, "default"),
    ] {
        let case = moved(
            name,
            &[
                folder("default", 'a', 3600),
                folder("environment", 'a', variable_expires_in_s),
            ],
            &[(sent, 'a', used(40.0))],
        );
        let ours = native("variable", &case, NOW, THRESHOLD);
        assert!(ours.gate.0, "{name}: {}", ours.gate.1);
        assert_eq!(ours.calls, [token(sent, 'a')], "{name}");
        assert_eq!(
            accounts(&ours.claude),
            [account("ambiente", "ok", 'a')],
            "{name}"
        );
    }
}

/// #927, Acceptance 5 and Change 3: what an old reading may stand for, five minutes later, when the new one is unknown.
/// The home's sign-in, expired in the old reading, is valid again: the old reading knew nothing of it, so it goes and the
/// gate closes, whether the home's reads now or not. The variable's folder failing is the main account's failure,
/// tolerated as the home's is without the variable. The role stays with the variable's folder when the token that reads
/// its account is a profile's.
#[test]
fn an_old_reading_stands_for_the_main_account_only() {
    let refused = || json!({"http": 429});
    let back = || folder("default", 'a', 3600);
    let main = || folder("environment", 'b', 3600);
    let garbled = json!({"where": "environment", "credentials": "garbled"});
    // The folders besides the home's, the one that changes, then what the home's and the main account's tokens answer.
    for (name, others, changed, home_answer, main_answer, kept) in [
        (
            "home-back-unread",
            vec![main()],
            back(),
            refused(),
            used(40.0),
            false,
        ),
        (
            "home-back-read-main-failed",
            vec![main()],
            back(),
            used(95.0),
            refused(),
            false,
        ),
        (
            "main-failed",
            vec![main()],
            main(),
            refused(),
            refused(),
            true,
        ),
        (
            "main-unreadable",
            vec![main()],
            garbled,
            refused(),
            used(40.0),
            true,
        ),
        (
            "home-back-unread-main-through-a-profile",
            vec![folder("environment", 'b', -60), folder("orca", 'b', 3600)],
            back(),
            refused(),
            used(40.0),
            false,
        ),
    ] {
        let folders: Vec<Value> = std::iter::once(folder("default", 'a', -86_400))
            .chain(others)
            .collect();
        let first = moved(
            name,
            &folders,
            &[("environment", 'b', used(40.0)), ("orca", 'b', used(40.0))],
        );
        let base = base_of("rounds", &first);
        let env = lay_out(&first, &base, NOW);
        let before = round(&base, env.clone(), &first["answers"], NOW, THRESHOLD);
        assert!(before.gate.0, "{name}: {}", before.gate.1);
        assert_eq!(
            accounts(&before.claude),
            [
                account("default", "not_in_use", 'a'),
                account("ambiente", "ok", 'b')
            ],
            "{name}"
        );

        let home = base.join("home");
        if changed["where"] == "default" {
            let identity = home.join(".claude.json");
            write_folder(&home.join(".claude"), &changed, NOW, Some(&identity));
        } else {
            write_folder(&base.join("environment"), &changed, NOW, None);
        }
        let answers = moved(
            name,
            &folders,
            &[
                ("default", 'a', home_answer),
                ("environment", 'b', main_answer.clone()),
                ("orca", 'b', main_answer),
            ],
        );
        let after = round(&base, env, &answers["answers"], NOW + 301, THRESHOLD);
        assert_eq!(
            after.claude.status,
            regia_store::UsageStatus::Unknown,
            "{name}: the new reading itself"
        );
        let expected = if kept { json!(40.0) } else { Value::Null };
        assert_eq!(
            (after.gate.0, &after.gate.1["claude_5h_pct"]),
            (kept, &expected),
            "{name}: {}",
            after.gate.1
        );
        assert_nothing_leaks(&answers, &after);
    }
}

/// Acceptance 2 of #898, the other way: the cache the product writes, read by the prototype's own `sonda_cache`, keeps
/// every account and the worst. Live only: it needs the prototype (`REGIA_HOME`) and its Python.
#[test]
#[ignore = "runs the prototype: REGIA_HOME=<the dossier>"]
fn the_cache_the_product_writes_reads_whole_in_the_prototype() {
    let dossier = std::env::var_os("REGIA_HOME").expect("REGIA_HOME, the dossier");
    let (table, recorded) = (read("table.json"), read("python.json"));
    let now = table["now"].as_i64().unwrap();
    let python_pin = regia_exec::Pin::resolve(regia_exec::Program::Python).unwrap();
    let oracle = regia_conformance::workspace_root()
        .join("crates")
        .join("regia-conformance")
        .join("oracle")
        .join("budget_accounts_record.py");
    for case in table["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let ours = native("live", case, now, table["threshold"].as_f64().unwrap());
        let state = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("budget-accounts")
            .join("live")
            .join(name)
            .join("state");
        let args = [
            "-I".to_owned(),
            oracle.display().to_string(),
            "--dossier".to_owned(),
            PathBuf::from(&dossier).display().to_string(),
            "--dir".to_owned(),
            state.display().to_string(),
            "--read-cache".to_owned(),
            state.display().to_string(),
        ];
        let output = regia_exec::harness::program(&python_pin, &args, &state)
            .run()
            .unwrap();
        assert!(output.status.success(), "{name}: the prototype failed");
        let theirs: Value = serde_json::from_slice(&output.stdout).unwrap();
        // The prototype counts each distance to a reset again on its own clock, as its `_componi` does: the reset
        // itself is what the cache keeps.
        let without_distances = |value: &Value| {
            let text = normalized(value).to_string();
            let mut value: Value = serde_json::from_str(&text).unwrap();
            strip(&mut value, "reset_tra_s");
            value
        };
        for key in ["account", "peggiore", "peggiore_7d", "nota"] {
            assert_eq!(
                without_distances(&theirs[key]),
                without_distances(&ours.claude.to_v1().unwrap()[key]),
                "{name}: `{key}` as the prototype reads it from the product's cache"
            );
            assert_eq!(
                theirs[key].is_null(),
                recorded["cases"][name]["reading"][key].is_null(),
                "{name}: `{key}`"
            );
        }
    }
}

/// `value` without any field called `key`, at any depth.
fn strip(value: &mut Value, key: &str) {
    match value {
        Value::Object(fields) => {
            fields.remove(key);
            fields.values_mut().for_each(|field| strip(field, key));
        }
        Value::Array(items) => items.iter_mut().for_each(|item| strip(item, key)),
        _ => {}
    }
}
