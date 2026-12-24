//! The text of `budget` (#463/V6): a line per provider as the prototype's `usage.formatta` writes it, in
//! the catalog's words, and from the cache the notes its `cmd_budget` adds. The JSON is the contract; this
//! is the user's.
//!
//! A reading of Claude that has its accounts (#804 of the dossier) prints a line per account and one for the worst of
//! them, as the prototype's `_formatta_claude` does (#878). The product's own reading has no accounts yet (#898), so it
//! prints the single line, as the prototype does for a reading without them.

use std::fmt::Display;

use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use regia_i18n::Catalog;
// The warning on Codex's token and the prototype's spans of time, which the brief says too (#450).
use regia_runtime::brief::{span, token_warning};
use regia_store::{ProviderUsage, Reading, UsageStatus, Window};
use serde_json::Value;

use crate::python_g;

/// The windows a line shows, in this order: the prototype's `FINESTRE`.
const WINDOWS: [&str; 2] = ["5h", "7d"];
/// From this many seconds away a reset shows its day as well as its hour.
const SAME_DAY_S: i64 = 20 * 3600;
/// What the text prints for a value it does not know: the prototype's `?`.
const UNKNOWN: &str = "?";

/// The text of `reading`, a line per provider in its order: local times in `zone`, and the token's
/// expiry against `now`.
pub(crate) fn lines<Tz: TimeZone>(
    reading: &Reading,
    now: DateTime<Utc>,
    zone: &Tz,
    catalog: &Catalog,
) -> Vec<String>
where
    Tz::Offset: Display,
{
    lines_with_accounts(reading, None, now, zone, catalog)
}

/// [`lines`] for a reading whose Claude has `accounts`: Claude's line becomes a line per account and the line of the
/// worst, and the notes of the cache follow the last of them.
pub(crate) fn lines_with_accounts<Tz: TimeZone>(
    reading: &Reading,
    accounts: Option<&ClaudeAccounts>,
    now: DateTime<Utc>,
    zone: &Tz,
    catalog: &Catalog,
) -> Vec<String>
where
    Tz::Offset: Display,
{
    reading
        .providers
        .iter()
        .flat_map(|(_, usage)| {
            let accounts = accounts
                .filter(|accounts| usage.provider == "claude" && !accounts.accounts.is_empty());
            let mut lines = match accounts {
                Some(accounts) => claude_lines(usage, accounts, catalog),
                None => vec![line(usage, now, zone, catalog)],
            };
            if let Some(last) = lines.last_mut() {
                last.push_str(&served_notes(usage, catalog));
            }
            lines
        })
        .collect()
}

/// Claude's accounts, in a reading that has them: the account each worst window comes from, and the note on the
/// accounts left out of the worst. Read from Claude's reading in the names of the contract, the facade table's
/// (`accounts`, `worst`, `worst_7d`, `note`); a value of the prototype's that the text prints (an origin, a note, a
/// reason) stays as it is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ClaudeAccounts {
    accounts: Vec<Account>,
    worst: Option<Who>,
    worst_7d: Option<Who>,
    note: Option<String>,
}

/// An account: who it is, its status, its windows when they are read, why not otherwise, and whether extra usage is
/// on as the endpoint and as the local file say.
#[derive(Debug, Clone, PartialEq)]
struct Account {
    who: Who,
    status: AccountStatus,
    windows: Vec<(String, Window)>,
    reason: Option<String>,
    extra_usage: Option<bool>,
    extra_usage_local: Option<bool>,
}

/// The organization, shortened, the plan and the origin of the credentials: never a token or a path.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Who {
    organization: Option<String>,
    plan: Option<String>,
    origin: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AccountStatus {
    Ok,
    Unknown,
    NotInUse,
}

// The product reads no account yet (#898): only a reading of the prototype's, in the tests, carries them.
#[cfg_attr(not(test), allow(dead_code))]
impl ClaudeAccounts {
    /// Claude's accounts from its reading in the names of the contract; `None` when it has none.
    pub(crate) fn from_contract(claude: &Value) -> Option<ClaudeAccounts> {
        let text =
            |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        let who = |value: &Value| Who {
            organization: text(value, "organization"),
            plan: text(value, "plan"),
            origin: text(value, "origin"),
        };
        let accounts: Vec<Account> = claude
            .get("accounts")?
            .as_array()?
            .iter()
            .map(|account| Account {
                who: who(account),
                status: match account.get("status").and_then(Value::as_str) {
                    Some("ok") => AccountStatus::Ok,
                    Some("not_in_use") => AccountStatus::NotInUse,
                    _ => AccountStatus::Unknown,
                },
                windows: account
                    .get("windows")
                    .and_then(Value::as_object)
                    .map(|windows| {
                        windows
                            .iter()
                            .map(|(key, window)| (key.clone(), contract_window(window)))
                            .collect()
                    })
                    .unwrap_or_default(),
                reason: text(account, "reason"),
                extra_usage: account.get("extra_usage").and_then(Value::as_bool),
                extra_usage_local: account.get("extra_usage_local").and_then(Value::as_bool),
            })
            .collect();
        Some(ClaudeAccounts {
            accounts,
            worst: claude
                .get("worst")
                .filter(|value| value.is_object())
                .map(who),
            worst_7d: claude
                .get("worst_7d")
                .filter(|value| value.is_object())
                .map(who),
            note: text(claude, "note"),
        })
    }
}

/// A window in the names of the contract.
#[cfg_attr(not(test), allow(dead_code))]
fn contract_window(window: &Value) -> Window {
    let used = window.get("used_pct").and_then(Value::as_f64);
    match (window.get("status").and_then(Value::as_str), used) {
        (Some("ok"), Some(used)) => Window::read(
            used,
            window
                .get("reset")
                .and_then(Value::as_str)
                .filter(|reset| !reset.is_empty())
                .map(|reset| {
                    (
                        reset.to_owned(),
                        window
                            .get("reset_in_s")
                            .and_then(Value::as_i64)
                            .unwrap_or(0),
                    )
                }),
        ),
        _ => Window::unknown(
            window
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or(UNKNOWN),
        ),
    }
}

/// `_formatta_claude`: a line per account, then the worst: its 5h window, and its 7d window with the account it comes
/// from when that is another; unknown when the 5h window is. The note on the accounts left out closes it.
fn claude_lines(
    usage: &ProviderUsage,
    accounts: &ClaudeAccounts,
    catalog: &Catalog,
) -> Vec<String> {
    let mut lines: Vec<String> = accounts
        .accounts
        .iter()
        .map(|account| account_line(account, catalog))
        .collect();
    let used = |key: &str| {
        usage
            .window(key)
            .and_then(Window::used_pct)
            .filter(|_| usage.status == UsageStatus::Ok)
    };
    let mut worst = match (&accounts.worst, used("5h")) {
        (Some(worst), Some(used_5h)) => {
            let mut line = format!(
                "{} · {}",
                catalog.message_with("budget-worst", "who", &who(worst, catalog)),
                window_use("5h", used_5h, catalog)
            );
            if let (Some(worst_7d), Some(used_7d)) = (&accounts.worst_7d, used("7d")) {
                line.push_str("  |  ");
                line.push_str(&window_use("7d", used_7d, catalog));
                if worst_7d != worst {
                    line.push_str(&format!(" ({})", who(worst_7d, catalog)));
                }
            }
            line
        }
        _ => catalog.message_with(
            "budget-worst-unknown",
            "reason",
            usage.reason.as_deref().unwrap_or(UNKNOWN),
        ),
    };
    if let Some(note) = &accounts.note {
        worst.push_str(&format!("  [{note}]"));
    }
    lines.push(worst);
    lines
}

/// `_riga_account`: plan, organization and origin, then the windows and extra usage, or why there are none.
fn account_line(account: &Account, catalog: &Catalog) -> String {
    let head = format!(
        "{} · {} · {}",
        catalog.message_with(
            "budget-account",
            "plan",
            account.who.plan.as_deref().unwrap_or(UNKNOWN)
        ),
        catalog.message_with(
            "budget-org",
            "org",
            account.who.organization.as_deref().unwrap_or(UNKNOWN)
        ),
        origin(account.who.origin.as_deref(), catalog)
    );
    let body = match account.status {
        AccountStatus::NotInUse => account
            .reason
            .clone()
            .unwrap_or_else(|| catalog.message("budget-not-in-use")),
        AccountStatus::Unknown => catalog.message_with(
            "budget-unknown",
            "reason",
            account.reason.as_deref().unwrap_or(UNKNOWN),
        ),
        AccountStatus::Ok => {
            let mut parts: Vec<String> = WINDOWS
                .iter()
                .filter_map(|key| {
                    account
                        .windows
                        .iter()
                        .find(|(name, _)| name == key)
                        .map(|(_, window)| window_part(key, window, catalog))
                })
                .collect();
            parts.extend(extra_usage(account, catalog));
            parts.join("  |  ")
        }
    };
    format!("{head}: {body}")
}

/// Whether extra usage is on: the endpoint's word, else the local file's, said to be from it; when both are known and
/// differ, what the local file says too.
fn extra_usage(account: &Account, catalog: &Catalog) -> Option<String> {
    let said = |on: bool| {
        catalog.message(if on {
            "budget-extra-usage-on"
        } else {
            "budget-extra-usage-off"
        })
    };
    let on = account.extra_usage.or(account.extra_usage_local)?;
    let mut text = said(on);
    match (account.extra_usage, account.extra_usage_local) {
        (None, Some(_)) => {
            text.push(' ');
            text.push_str(&catalog.message("budget-extra-usage-local"));
        }
        (Some(endpoint), Some(local)) if endpoint != local => {
            text.push(' ');
            text.push_str(&catalog.message(if local {
                "budget-extra-usage-local-on"
            } else {
                "budget-extra-usage-local-off"
            }));
        }
        _ => {}
    }
    Some(text)
}

/// Where an account's credentials come from, in the catalog's words; the prototype's `?` for an origin it does not
/// name.
fn origin(origin: Option<&str>, catalog: &Catalog) -> String {
    let id = format!("budget-origin-{}", origin.unwrap_or_default());
    if catalog.ids().contains(&id) {
        catalog.message(&id)
    } else {
        UNKNOWN.to_owned()
    }
}

/// `chi`: the plan, then the organization.
fn who(who: &Who, catalog: &Catalog) -> String {
    format!(
        "{} {}",
        who.plan.as_deref().unwrap_or(UNKNOWN),
        catalog.message_with(
            "budget-org",
            "org",
            who.organization.as_deref().unwrap_or(UNKNOWN)
        )
    )
}

/// A window's label and its use, as the line of the worst gives it.
fn window_use(key: &str, used: f64, catalog: &Catalog) -> String {
    format!(
        "{} {}",
        catalog.message(&format!("budget-window-{key}")),
        catalog.message_with("budget-used", "pct", &python_g(used))
    )
}

/// The notes `cmd_budget` adds to a provider's text from the cache: the age of its reading, and the failure of the
/// last attempt.
fn served_notes(usage: &ProviderUsage, catalog: &Catalog) -> String {
    let mut notes = String::new();
    if let Some(served) = &usage.served {
        if let Some(age) = served.age_s.filter(|age| *age != 0) {
            notes.push_str("  ");
            notes.push_str(&catalog.message_with("budget-age", "span", &span(age, catalog)));
        }
        if let Some(failed) = served
            .update_failed
            .as_deref()
            .filter(|failed| !failed.is_empty())
        {
            notes.push_str("  ");
            notes.push_str(&catalog.message_with("budget-update-failed", "reason", failed));
        }
    }
    notes
}

fn line<Tz: TimeZone>(
    usage: &ProviderUsage,
    now: DateTime<Utc>,
    zone: &Tz,
    catalog: &Catalog,
) -> String
where
    Tz::Offset: Display,
{
    let name = match usage.provider.as_str() {
        "claude" => "Claude",
        "codex" => "Codex",
        other => other,
    };
    let plan = usage
        .plan
        .as_deref()
        .filter(|plan| !plan.is_empty())
        .map(|plan| format!(" [{plan}]"))
        .unwrap_or_default();
    let body = match usage.status {
        UsageStatus::Unknown => catalog.message_with(
            "budget-unknown",
            "reason",
            usage.reason.as_deref().unwrap_or_default(),
        ),
        UsageStatus::ProbeOff => catalog.message("budget-probe-off"),
        UsageStatus::Ok => {
            let mut parts: Vec<String> = WINDOWS
                .iter()
                .filter_map(|key| {
                    usage
                        .window(key)
                        .map(|window| window_part(key, window, catalog))
                })
                .collect();
            parts.extend(
                usage
                    .token
                    .as_ref()
                    .and_then(|token| token_warning(token, now, zone, catalog)),
            );
            parts.join("  |  ")
        }
    };
    format!("{name}{plan}: {body}")
}

/// A window: its use, and its reset or that it is not open yet; or why it is unknown.
fn window_part(key: &str, window: &Window, catalog: &Catalog) -> String {
    let label = catalog.message(&format!("budget-window-{key}"));
    match window {
        Window::Unknown { reason } => format!(
            "{label} {}",
            catalog.message_with("budget-unknown", "reason", reason)
        ),
        Window::NotOpen { used_pct, .. } => {
            format!(
                "{label} {} · {}",
                catalog.message_with("budget-used", "pct", &python_g(*used_pct)),
                catalog.message("budget-not-open")
            )
        }
        Window::Open {
            used_pct,
            reset,
            reset_in_s,
            ..
        } => format!(
            "{label} {} · {} {}",
            catalog.message_with("budget-used", "pct", &python_g(*used_pct)),
            catalog.message_with("budget-reset", "when", &reset_time(reset, *reset_in_s)),
            catalog.message_with("budget-reset-in", "span", &span(*reset_in_s, catalog)),
        ),
    }
}

/// The reset as the reading wrote it, local time to the minute: its hour, and its day too from 20 hours
/// away.
fn reset_time(reset: &str, reset_in_s: i64) -> String {
    let Ok(at) = NaiveDateTime::parse_from_str(reset.get(..16).unwrap_or(reset), "%Y-%m-%dT%H:%M")
    else {
        return reset.to_owned();
    };
    at.format(if reset_in_s < SAME_DAY_S {
        "%H:%M"
    } else {
        "%d/%m %H:%M"
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use chrono::FixedOffset;
    use regia_i18n::Language;
    use regia_store::{Served, TokenState, TokenStatus};
    use serde_json::Value;

    use super::*;

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-11-12T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn utc() -> FixedOffset {
        FixedOffset::east_opt(0).unwrap()
    }

    fn cases() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("fixtures")
            .join("budget")
            .join("cases")
    }

    /// What the prototype printed for `case` in text, with LF line breaks.
    fn python_text_of(case: &str) -> String {
        std::fs::read_to_string(cases().join(case).join("python.it.txt"))
            .unwrap()
            .replace("\r\n", "\n")
    }

    /// What the prototype printed for `budget-text`, both providers unknown.
    fn python_text() -> String {
        python_text_of("budget-text")
    }

    fn text(reading: &Reading, catalog: &Catalog) -> String {
        text_with(reading, None, catalog)
    }

    fn text_with(
        reading: &Reading,
        accounts: Option<&ClaudeAccounts>,
        catalog: &Catalog,
    ) -> String {
        lines_with_accounts(reading, accounts, now(), &utc(), catalog)
            .iter()
            .map(|line| format!("{line}\n"))
            .collect()
    }

    /// The reading the prototype recorded for `case`, read as the cache reads it, with how the cache served each
    /// provider and Claude's accounts, both from the output in the names of the contract, through the facade's table.
    fn recorded(case: &str) -> (Reading, Option<ClaudeAccounts>) {
        let python: Value = serde_json::from_str(
            &std::fs::read_to_string(cases().join(case).join("python.it.json")).unwrap(),
        )
        .unwrap();
        let english = regia_facade::Table::embedded()
            .translate_output("budget", &python)
            .unwrap();
        let providers: Vec<(String, ProviderUsage)> = python["provider"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| {
                let mut usage = ProviderUsage::from_v1(key, value).unwrap();
                let served = &english["provider"][key];
                if served["from_cache"] == true {
                    usage.served = Some(Served {
                        age_s: served["age_s"].as_i64(),
                        from_cache: true,
                        update_failed: served["update_failed"].as_str().map(str::to_owned),
                    });
                }
                (key.clone(), usage)
            })
            .collect();
        let reading = Reading {
            generated: None,
            providers,
            cache: None,
        };
        (
            reading,
            ClaudeAccounts::from_contract(&english["provider"]["claude"]),
        )
    }

    /// #463/V6 and #878: the reading the prototype recorded for `budget-unknown`, its one account of Claude unknown,
    /// prints in Italian what the prototype printed for `budget-text`, the same case in text: the account's line and the
    /// worst's, reasons included.
    #[test]
    fn the_text_is_the_prototype_s() {
        let (reading, accounts) = recorded("budget-unknown");
        assert!(
            accounts.is_some(),
            "the prototype's reading has Claude's accounts"
        );
        assert_eq!(
            text_with(&reading, accounts.as_ref(), &Catalog::new(Language::It)),
            python_text()
        );
    }

    /// #878: a cached reading of three accounts, the worst 5h window from the first, the worst 7d window from the
    /// second, the third not in use with its note, extra usage from the endpoint and from the local file: what the
    /// prototype printed for it, the cache's note after the line of the worst.
    #[test]
    fn the_accounts_of_a_cached_reading_print_as_the_prototype_s() {
        let (reading, accounts) = recorded("budget-cache-accounts");
        assert_eq!(
            text_with(&reading, accounts.as_ref(), &Catalog::new(Language::It)),
            python_text_of("budget-cache-accounts-text")
        );
    }

    /// A cached reading without accounts, as the cache held it before #804 of the dossier: the single line of Claude,
    /// with the cache's note, as the prototype printed it.
    #[test]
    fn a_reading_without_accounts_keeps_the_single_line() {
        let (reading, accounts) = recorded("budget-cache");
        assert_eq!(accounts, None);
        assert_eq!(
            text(&reading, &Catalog::new(Language::It)),
            python_text_of("budget-cache-text")
        );
    }

    /// The prototype's line of the worst when the 5h window is unknown and the 7d one is read: unknown, and the reason
    /// of a reading that is ok, which has none (`?`).
    #[test]
    fn the_worst_is_unknown_without_its_5h_window() {
        let windows = vec![
            ("5h".to_owned(), Window::unknown("utilization missing")),
            ("7d".to_owned(), Window::read(30.0, None)),
        ];
        let reading = Reading {
            generated: None,
            providers: vec![(
                "claude".to_owned(),
                ProviderUsage::new("claude", Some("pro".to_owned()), windows, None, None),
            )],
            cache: None,
        };
        let accounts = ClaudeAccounts::from_contract(&serde_json::json!({
            "accounts": [{"organization": "00000001", "plan": "pro", "origin": "default", "status": "ok",
                "windows": {"5h": {"status": "unknown", "reason": "utilization missing"},
                    "7d": {"status": "ok", "used_pct": 30.0, "remaining_pct": 70.0, "open": false,
                        "reset": null, "reset_in_s": null}}}],
            "worst_7d": {"organization": "00000001", "plan": "pro", "origin": "default"}
        }));
        let en = Catalog::new(Language::En);
        assert_eq!(
            lines_with_accounts(&reading, accounts.as_ref(), now(), &utc(), &en),
            [
                "Claude account pro · org 00000001 · default: 5h unknown (utilization missing)  |  7d 30% used · window not open (it opens at the first message)",
                "Claude worst: unknown (?)",
            ]
        );
    }

    /// The product's own reading of that case has its reasons in English (#463) and no accounts (#898): each line keeps
    /// the frame of the prototype's line for a provider without accounts, which `budget-text` still prints for Codex.
    #[test]
    fn the_product_s_reasons_keep_the_prototype_s_frame() {
        let unknown = |provider: &str| {
            (
                provider.to_owned(),
                ProviderUsage::unknown(provider, None, "credentials not found", None),
            )
        };
        let reading = Reading {
            generated: None,
            providers: vec![unknown("claude"), unknown("codex")],
            cache: None,
        };
        let frame = |line: &str| line.split_once(" (").map(|(head, _)| head.to_owned());
        let ours = text(&reading, &Catalog::new(Language::It));
        let codex = python_text()
            .lines()
            .last()
            .and_then(frame)
            .expect("the line of Codex");
        let claude = codex.replacen("Codex", "Claude", 1);
        assert_eq!(
            ours.lines().map(frame).collect::<Vec<_>>(),
            [Some(claude), Some(codex)]
        );
        assert!(
            ours.lines()
                .all(|line| line.ends_with("(credentials not found)")),
            "{ours}"
        );
    }

    /// `TestFinestraNonAperta.test_il_testo_di_regia_budget_dice_non_aperta`: the text says the window is
    /// not open.
    #[test]
    fn the_text_says_a_window_is_not_open() {
        let windows = vec![
            ("5h".to_owned(), Window::read(0.0, None)),
            (
                "7d".to_owned(),
                Window::read(30.0, Some(("2099-01-01T00:00+00:00".to_owned(), 60))),
            ),
        ];
        let reading = Reading {
            generated: None,
            providers: vec![(
                "claude".to_owned(),
                ProviderUsage::new("claude", Some("max".to_owned()), windows, None, None),
            )],
            cache: None,
        };
        let text = text(&reading, &Catalog::new(Language::It));
        assert!(text.contains("5h 0% usato · finestra non aperta"), "{text}");
        assert!(text.contains("7g 30% usato"), "{text}");
    }

    /// Open windows with their resets, the token's warning, the probes refused, and the cache's notes.
    #[test]
    fn resets_the_token_and_the_cache_s_notes() {
        let windows = vec![
            (
                "5h".to_owned(),
                Window::read(10.0, Some(("2026-11-12T15:50+01:00".to_owned(), 17_580))),
            ),
            (
                "7d".to_owned(),
                Window::read(
                    19.0,
                    Some(("2026-11-18T23:00+01:00".to_owned(), 6 * 86_400 + 11 * 3600)),
                ),
            ),
        ];
        let claude = ProviderUsage::new("claude", Some("max".to_owned()), windows, None, None);
        let token = |expires_at: &str| TokenState {
            status: TokenStatus::Expiring,
            expires_at: Some(expires_at.to_owned()),
            expires_in_s: None,
            reason: None,
            http_status: None,
        };
        let not_open = vec![("5h".to_owned(), Window::read(0.0, None))];
        let mut codex = ProviderUsage::new(
            "codex",
            Some("plus".to_owned()),
            not_open.clone(),
            Some(token("2026-11-12T22:00:00+00:00")),
            None,
        );
        codex.served = Some(Served {
            age_s: Some(120),
            from_cache: true,
            update_failed: Some("timeout".to_owned()),
        });
        let en = Catalog::new(Language::En);
        let reading = Reading {
            generated: None,
            providers: vec![("claude".to_owned(), claude), ("codex".to_owned(), codex)],
            cache: None,
        };
        assert_eq!(
            lines(&reading, now(), &utc(), &en),
            [
                "Claude [max]: 5h 10% used · resets 15:50 (in 4 h 53 min)  |  7d 19% used · resets 18/11 23:00 (in 6 d 11 h)",
                "Codex [plus]: 5h 0% used · window not open (it opens at the first message)  |  token expires in 12 h 00 min (on 12/11 22:00): run Codex to renew it  [data from 2 min ago]  [update failed: timeout]",
            ]
        );
        let expired = ProviderUsage::new(
            "codex",
            None,
            not_open.clone(),
            Some(token("2026-11-12T09:00:00+00:00")),
            None,
        );
        let far = ProviderUsage::new(
            "codex",
            None,
            not_open,
            Some(token("2026-11-14T10:00:00+00:00")),
            None,
        );
        let off = ProviderUsage::probe_off("claude", "off");
        let reading = Reading {
            generated: None,
            providers: vec![
                ("codex".to_owned(), expired),
                ("codex".to_owned(), far),
                ("claude".to_owned(), off),
            ],
            cache: None,
        };
        let lines = lines(&reading, now(), &utc(), &en);
        assert!(
            lines[0].ends_with("token expired on 12/11 09:00: run Codex to renew it"),
            "{}",
            lines[0]
        );
        assert!(
            !lines[1].contains("token"),
            "a day or more before its expiry, no warning: {}",
            lines[1]
        );
        assert_eq!(
            lines[2],
            "Claude: usage probes off: you did not consent to them"
        );
    }
}
