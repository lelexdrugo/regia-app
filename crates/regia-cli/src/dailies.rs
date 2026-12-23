//! `dailies start`, natively: the start by hand of the dailies' chat, through the function the app's button calls
//! (`regia_runtime::dailies`), so the two cannot differ.
//!
//! - **Exit** 0 when the chat opened; 3 when the previous chat has no closing file and `--force` is missing, a refusal;
//!   1 when the chat's surface is not there, when the launch fell after its effect, and on a wrong use.
//! - **With `--json`** one object, with the keys of the facade table's `dailies start` and the same exit codes;
//!   without it, the catalog's sentence: the chat opened on the standard output, the rest on the standard error.

use clap::Parser;
use regia_controller::schedule::Started;
use regia_i18n::Catalog;
use serde_json::{Value, json};

use crate::reads::parse;

#[derive(Parser)]
struct StartArgs {
    /// Opens the chat even if the previous one has no closing file.
    #[arg(long)]
    force: bool,
    /// Machine-readable output: one object with the outcome.
    #[arg(long)]
    json: bool,
}

/// `command` natively, if this module has it: its exit code, or the error to print.
pub(crate) fn run(command: &str, args: &[String], catalog: &Catalog) -> Option<Result<u8, String>> {
    (command == "dailies start").then(|| match parse::<StartArgs>(command, args) {
        Ok(args) => start(&args, catalog),
        Err(code) => Ok(code),
    })
}

/// The outcome's object, with the contract's keys.
fn outcome_json(started: &Started) -> Value {
    match started {
        Started::Launched {
            surface,
            session,
            day,
        } => {
            json!({"ok": true, "outcome": "launched", "surface": surface, "session": session, "day": day})
        }
        Started::HeldByPrevious {
            launched_at,
            closing_file,
        } => json!({
            "ok": false,
            "outcome": "held_by_previous",
            "launched_at": launched_at,
            "closing_file": closing_file.display().to_string(),
        }),
        Started::Unavailable { reason } => {
            json!({"ok": false, "outcome": "unavailable", "reason": reason})
        }
        Started::LaunchFailed { reason } => {
            json!({"ok": false, "outcome": "launch_failed", "reason": reason})
        }
    }
}

/// The exit code of an outcome.
fn exit_of(started: &Started) -> u8 {
    match started {
        Started::Launched { .. } => 0,
        Started::HeldByPrevious { .. } => 3,
        Started::Unavailable { .. } | Started::LaunchFailed { .. } => 1,
    }
}

/// The catalog's sentence of an outcome.
fn sentence(started: &Started, catalog: &Catalog) -> String {
    match started {
        Started::Launched { session, .. } => {
            let session = session
                .clone()
                .unwrap_or_else(|| catalog.message("dailies-start-no-session"));
            catalog.message_with("dailies-start-launched", "session", &session)
        }
        Started::HeldByPrevious {
            launched_at,
            closing_file,
        } => catalog.message_args(
            "dailies-start-held",
            &[
                ("launched", regia_i18n::Arg::Text(launched_at)),
                (
                    "file",
                    regia_i18n::Arg::Text(&closing_file.display().to_string()),
                ),
            ],
        ),
        Started::Unavailable { reason } => {
            catalog.message_with("dailies-start-unavailable", "reason", reason)
        }
        Started::LaunchFailed { reason } => {
            catalog.message_with("dailies-start-failed", "reason", reason)
        }
    }
}

fn start(args: &StartArgs, catalog: &Catalog) -> Result<u8, String> {
    let started = regia_runtime::dailies::start(args.force).map_err(|error| error.to_string())?;
    if args.json {
        crate::print_json(&outcome_json(&started))?;
    } else if matches!(started, Started::Launched { .. }) {
        println!("{}", sentence(&started, catalog));
    } else {
        eprintln!("{}", sentence(&started, catalog));
    }
    Ok(exit_of(&started))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use regia_i18n::Language;

    use super::*;

    /// The four outcomes: the facade table's keys and words, and the prototype's exit codes.
    #[test]
    fn each_outcome_has_the_table_s_keys_and_its_exit() {
        let cases = [
            (
                Started::Launched {
                    surface: "app".to_owned(),
                    session: None,
                    day: "2026-10-22".to_owned(),
                },
                json!({"ok": true, "outcome": "launched", "surface": "app", "session": null, "day": "2026-10-22"}),
                0,
            ),
            (
                Started::HeldByPrevious {
                    launched_at: "2026-10-22T08:00:00Z".to_owned(),
                    closing_file: PathBuf::from("closings").join("2026-10-22-0800.md"),
                },
                json!({"ok": false, "outcome": "held_by_previous", "launched_at": "2026-10-22T08:00:00Z",
                       "closing_file": PathBuf::from("closings").join("2026-10-22-0800.md").display().to_string()}),
                3,
            ),
            (
                Started::Unavailable {
                    reason: "not there".to_owned(),
                },
                json!({"ok": false, "outcome": "unavailable", "reason": "not there"}),
                1,
            ),
            (
                Started::LaunchFailed {
                    reason: "no session".to_owned(),
                },
                json!({"ok": false, "outcome": "launch_failed", "reason": "no session"}),
                1,
            ),
        ];
        for (started, object, exit) in cases {
            assert_eq!(outcome_json(&started), object);
            assert_eq!(exit_of(&started), exit);
            for language in Language::ALL {
                let said = sentence(&started, &Catalog::new(language));
                assert!(
                    !said.is_empty() && !said.contains("dailies-start"),
                    "{said}"
                );
            }
        }
        let parsed = StartArgs::try_parse_from(["dailies start", "--force", "--json"]).unwrap();
        assert!(parsed.force && parsed.json);
        assert!(StartArgs::try_parse_from(["dailies start", "--forza"]).is_err());
    }
}
