//! The budget policy, natively (#464): `policy show`, `set`, `reset` and `proposals`, as the prototype's
//! `tools/politica_budget.py` has them. They are subcommands of the CLI's parser, as `budget` is, with no
//! row in the facade table: the facade starts only the prototype's `tools/regia.py`, which has no such
//! command. The policy file is the dossier's while the prototype is here, else the user's `thresholds.toml`
//! over the compiled defaults (ADR 0003); the local override is the state folder's, where the prototype's
//! precheck reads it; the clock is `REGIA_NOW`'s, in the machine's time zone. The files are read by the
//! app's sources (`regia-runtime`'s `levers.rs`), so the CLI and the app read them alike. The JSON is the
//! contract; the text is the catalog's, a line for each of the prototype's.

use std::fmt::Display;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use chrono::{DateTime, Local, TimeZone, Utc};
use clap::Subcommand;
use regia_core::policy::{self, UserStatus};
use regia_core::{LocalStatus, Origin, Policy, Room, Tracker, TrackerBinding, TrackerConfigV1};
use regia_github::GhTracker;
use regia_i18n::Catalog;
use regia_runtime::levers::{BudgetError, PolicyFiles, PolicySources, pair};
use regia_store::default_folder;
use serde_json::Value;

use crate::clock::Clock;
use crate::{numbers, python_g};

/// The exit of what the command refuses: an override it does not write, a project it does not know.
const REFUSED: u8 = 2;

#[derive(Subcommand)]
pub(crate) enum PolicyCommand {
    /// The policy in use: its values, their source, and the local override with its expiry.
    Show {
        /// Machine-readable output: this is the contract the agents use.
        #[arg(long)]
        json: bool,
    },
    /// For the orchestrator, read only: the project's open Proposals, those of the last 7 days, the caps,
    /// and whether there is room for a new one.
    Proposals {
        #[arg(long)]
        project: String,
        /// Machine-readable output: this is the contract the agents use.
        #[arg(long)]
        json: bool,
    },
    /// Changes values of the policy on this machine, over those in use, then prints the policy.
    Set {
        /// `key=value`, with the keys of the JSON: `automatic_max_pct=80`, `proposal_caps=off`, `backfill=off`.
        #[arg(required = true)]
        pairs: Vec<String>,
        /// `12h`, `3d`, `YYYY-MM-DD` (to the end of that day, local time) or an ISO 8601 instant. Without
        /// it: the expiry of the values in use.
        #[arg(long)]
        until: Option<String>,
        #[arg(long)]
        note: Option<String>,
    },
    /// Removes the local override, then prints the policy.
    Reset,
}

/// `policy`, with the clock, the dossier and the state folder of this process.
pub(crate) fn run(command: PolicyCommand, catalog: &Catalog) -> Result<ExitCode, String> {
    let sources = PolicySources {
        file: Some(PolicyFiles::of_this_machine()),
        folder: default_folder().map_err(|error| error.to_string())?,
        now: Clock::read()?.now.with_timezone(&Utc),
        zone: Local,
    };
    let printed = match command {
        PolicyCommand::Show { json } => show(&sources, json, catalog)?,
        PolicyCommand::Set { pairs, until, note } => {
            set(&sources, &pairs, until.as_deref(), note.as_deref(), catalog)?
        }
        PolicyCommand::Reset => reset(&sources, catalog)?,
        PolicyCommand::Proposals { project, json } => {
            let config: TrackerConfigV1 = crate::tracker_config()?;
            let binding = TrackerBinding::new(&config).map_err(|error| error.to_string())?;
            let tracker = GhTracker::new(&config);
            proposals(
                &tracker,
                &binding,
                &project,
                (&sources.policy(), sources.user_file().as_deref()),
                sources.now,
                json,
                catalog,
            )?
        }
    };
    printed.emit()
}

/// What a command prints, and its exit code.
#[derive(Debug)]
struct Printed {
    stdout: String,
    stderr: String,
    exit: u8,
}

impl Printed {
    fn lines(lines: &[String]) -> Printed {
        Printed {
            stdout: lines.iter().map(|line| format!("{line}\n")).collect(),
            stderr: String::new(),
            exit: 0,
        }
    }

    fn json(value: &Value) -> Result<Printed, String> {
        let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
        Ok(Printed {
            stdout: format!("{text}\n"),
            stderr: String::new(),
            exit: 0,
        })
    }

    /// A refusal: one line on stderr and nothing on stdout, exit 2.
    fn refused(line: &str) -> Printed {
        Printed {
            stdout: String::new(),
            stderr: format!("{line}\n"),
            exit: REFUSED,
        }
    }

    fn emit(&self) -> Result<ExitCode, String> {
        std::io::stderr()
            .write_all(self.stderr.as_bytes())
            .map_err(|error| error.to_string())?;
        std::io::stdout()
            .write_all(self.stdout.as_bytes())
            .map_err(|error| error.to_string())?;
        Ok(ExitCode::from(self.exit))
    }
}

/// `policy show`: the policy in use, the override over the files: the prototype's `carica`.
fn show<Tz: TimeZone>(
    sources: &PolicySources<Tz>,
    json: bool,
    catalog: &Catalog,
) -> Result<Printed, String>
where
    Tz::Offset: Display,
{
    let policy = sources.policy();
    if json {
        Printed::json(&policy.to_json())
    } else {
        Ok(Printed::lines(&policy_lines(
            &policy,
            sources.user_file().as_deref(),
            &sources.zone,
            catalog,
        )))
    }
}

/// `policy set`: the override written whole, then the policy in use. Values that do not fit, alone or with
/// the files, write nothing and exit with 2; a file that cannot be written is an error.
fn set<Tz: TimeZone>(
    sources: &PolicySources<Tz>,
    pairs: &[String],
    until: Option<&str>,
    note: Option<&str>,
    catalog: &Catalog,
) -> Result<Printed, String>
where
    Tz::Offset: Display,
{
    match sources.set(pairs, until, note) {
        Ok(policy) => Ok(Printed::lines(&policy_lines(
            &policy,
            sources.user_file().as_deref(),
            &sources.zone,
            catalog,
        ))),
        Err(BudgetError::Refused(error)) => Ok(Printed::refused(&catalog.message_with(
            "policy-not-written",
            "reason",
            &error.to_string(),
        ))),
        Err(BudgetError::Io(error)) => Err(error),
    }
}

/// `policy reset`: whether there was an override to remove, then the policy in use.
fn reset<Tz: TimeZone>(sources: &PolicySources<Tz>, catalog: &Catalog) -> Result<Printed, String>
where
    Tz::Offset: Display,
{
    let (removed, policy) = sources.reset().map_err(|error| error.to_string())?;
    let mut lines = vec![catalog.message(if removed {
        "policy-removed"
    } else {
        "policy-nothing-to-remove"
    })];
    lines.extend(policy_lines(
        &policy,
        sources.user_file().as_deref(),
        &sources.zone,
        catalog,
    ));
    Ok(Printed::lines(&lines))
}

/// The policy file the text names: the user's, at `user_file`, when it is there and the prototype is not;
/// else the dossier's.
fn file_named(policy: &Policy, user_file: Option<&Path>) -> String {
    match (&policy.user, user_file) {
        (Some(user), Some(path)) if user.status != UserStatus::Ignored => {
            path.display().to_string()
        }
        _ => policy::file_path().to_owned(),
    }
}

/// The line of the user's file, at `user_file`, when it is there: the budget's values it sets, or that it is
/// not applied while the prototype is here. One that does not read has the warning instead.
fn user_line(policy: &Policy, user_file: Option<&Path>, catalog: &Catalog) -> Option<String> {
    let (user, path) = (policy.user.as_ref()?, user_file?);
    let file = path.display().to_string();
    match user.status {
        UserStatus::Active => {
            let mut line = catalog.message_with("policy-user-file", "file", &file);
            let values = user.values.unwrap_or_default();
            let mut set: Vec<String> = values
                .levers()
                .iter()
                .map(|(lever, value)| pair(lever, value))
                .collect();
            if let Some(drain) = values.drain {
                // The file's own word: `drain` is no key of `policy set`.
                set.push(format!("drain={drain}"));
            }
            if !set.is_empty() {
                line.push_str(&format!(" ({})", set.join(", ")));
            }
            Some(line)
        }
        UserStatus::Ignored => Some(catalog.message_with("policy-user-ignored", "file", &file)),
        UserStatus::Unreadable => None,
    }
}

/// The policy as the prototype's `_stampa_politica` prints it, in the catalog's words, an expiry in `zone`,
/// with the line of the user's file at `user_file` when it is there. The warning on the file shows only when
/// the file did not read: without a file the defaults are the product's own.
fn policy_lines<Tz: TimeZone>(
    policy: &Policy,
    user_file: Option<&Path>,
    zone: &Tz,
    catalog: &Catalog,
) -> Vec<String>
where
    Tz::Offset: Display,
{
    let named = file_named(policy, user_file);
    let source = match (policy.origin, policy.with_local) {
        (Origin::File, false) => "policy-source-file",
        (Origin::File, true) => "policy-source-file-local",
        (Origin::Default, false) => "policy-source-default",
        (Origin::Default, true) => "policy-source-default-local",
    };
    let backfill = if policy.backfill {
        catalog.message_with("policy-backfill", "pct", &python_g(policy.backfill_max_pct))
    } else {
        catalog.message("policy-backfill-off")
    };
    let drain = if policy.drain {
        catalog.message("policy-drain-on")
    } else {
        catalog.message_with("policy-drain-off", "file", &named)
    };
    let caps = if policy.proposal_caps {
        let parts = [
            catalog.message_with(
                "policy-caps-open",
                "n",
                &policy.open_per_project.to_string(),
            ),
            catalog.message_with("policy-caps-new", "n", &policy.new_per_week.to_string()),
        ];
        catalog.message_with("policy-caps", "caps", &parts.join(", "))
    } else {
        catalog.message("policy-caps-off")
    };
    let items = [
        catalog.message_with(
            "policy-automatic",
            "pct",
            &python_g(policy.automatic_max_pct),
        ),
        backfill,
        drain,
        caps,
        local_line(policy.local.as_ref(), zone, catalog),
    ];
    let mut lines = vec![catalog.message_with("policy-title", "source", &catalog.message(source))];
    lines.extend(
        items
            .into_iter()
            .chain(user_line(policy, user_file, catalog))
            .map(|item| format!("- {item}")),
    );
    if policy.reason.is_some() {
        lines.push(catalog.message_with("policy-defaults", "file", &named));
    }
    lines
}

/// The local override's line: active until a local minute, or until it is reset, with its note; otherwise
/// its status, with the reason or the expiry.
fn local_line<Tz: TimeZone>(
    local: Option<&regia_core::Local>,
    zone: &Tz,
    catalog: &Catalog,
) -> String
where
    Tz::Offset: Display,
{
    let Some(local) = local else {
        return catalog.message("policy-local-none");
    };
    let until = local
        .until
        .as_ref()
        .and_then(Value::as_str)
        .filter(|until| !until.is_empty());
    let id = match local.status {
        LocalStatus::Active => None,
        LocalStatus::Expired => Some("policy-local-expired"),
        LocalStatus::Unreadable => Some("policy-local-unreadable"),
        LocalStatus::Ignored => Some("policy-local-ignored"),
    };
    if let Some(id) = id {
        let detail = local
            .reason
            .as_deref()
            .filter(|reason| !reason.is_empty())
            .or(until)
            .unwrap_or_default();
        return catalog.message_with(id, "detail", detail);
    }
    let mut line = match until.and_then(|text| policy::instant(text, zone)) {
        Some(at) => catalog.message_with(
            "policy-local-until",
            "when",
            &at.with_timezone(zone).format("%Y-%m-%d %H:%M").to_string(),
        ),
        None => catalog.message("policy-local-unbounded"),
    };
    if let Some(note) = local
        .note
        .as_ref()
        .and_then(Value::as_str)
        .filter(|note| !note.is_empty())
    {
        line.push_str(" · ");
        line.push_str(note);
    }
    line
}

/// `policy proposals`: the room for a new Proposal in `project`, from its open issues and the changes of
/// Status of the last 7 days, under `policy` with the user's file at the path beside it. A project with no
/// open Objective is refused with 2; changes that do not read leave only the cap on the open ones, and stderr
/// says why, as the prototype's fallback does.
fn proposals(
    tracker: &dyn Tracker,
    binding: &TrackerBinding,
    project: &str,
    (policy, user_file): (&Policy, Option<&Path>),
    now: DateTime<Utc>,
    json: bool,
    catalog: &Catalog,
) -> Result<Printed, String> {
    let mut tasks = Vec::new();
    for mut issue in tracker.open_issues().map_err(|error| error.to_string())? {
        // The prototype compares the options' names: one the config does not bind is no Proposal, not an error.
        let option = issue.status_option_id.take();
        let mut task = binding.resolve(issue).map_err(|error| error.to_string())?;
        task.status = binding
            .status(task.number, option.as_deref())
            .ok()
            .flatten();
        tasks.push(task);
    }
    if !tasks
        .iter()
        .any(|task| task.objective && task.project.as_deref() == Some(project))
    {
        return Ok(Printed::refused(&catalog.message_with(
            "policy-unknown-project",
            "project",
            project,
        )));
    }
    let open = policy::open_proposals(&tasks, project);
    let since = now - policy::week();
    let weekly = tracker
        .status_histories(&binding.project_label(project), since)
        .and_then(|histories| policy::new_proposals(&histories, binding, since));
    let (new, warning) = match weekly {
        Ok(numbers) => (Some(numbers), String::new()),
        Err(error) => (
            None,
            format!(
                "{}\n",
                catalog.message_with("policy-weekly-unavailable", "reason", &error.to_string())
            ),
        ),
    };
    let room = Room::new(policy, open, new);
    let mut printed = if json {
        Printed::json(&room.to_json(project, policy))?
    } else {
        Printed::lines(&room_lines(&room, project, (policy, user_file), catalog))
    };
    printed.stderr = warning;
    Ok(printed)
}

/// The room as the prototype's `_stampa_proposte` prints it, in the catalog's words.
fn room_lines(
    room: &Room,
    project: &str,
    (policy, user_file): (&Policy, Option<&Path>),
    catalog: &Catalog,
) -> Vec<String> {
    let count = |n: usize, cap: u64| {
        format!(
            "{n} {}",
            catalog.message_with("policy-out-of", "cap", &cap.to_string())
        )
    };
    let list = if room.open.is_empty() {
        String::new()
    } else {
        format!(" ({})", numbers(&room.open))
    };
    let open = catalog.message_with(
        "policy-proposals-open",
        "count",
        &format!("{}{list}", count(room.open.len(), room.open_cap)),
    );
    let new = room.new.as_ref().map_or_else(
        || catalog.message("policy-new-unknown"),
        |new| count(new.len(), room.new_cap),
    );
    let mut lines = vec![format!(
        "{project}: {open}; {}.",
        catalog.message_with("policy-proposals-new", "count", &new)
    )];
    let verdict = if !room.caps {
        "policy-room-caps-off"
    } else if room.room_left {
        "policy-room-left"
    } else {
        "policy-room-none"
    };
    lines.push(catalog.message(verdict));
    if policy.reason.is_some() {
        lines.push(catalog.message_with("policy-defaults", "file", &file_named(policy, user_file)));
    }
    lines
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use chrono::{Duration, FixedOffset};
    use regia_core::policy::{read_local, set_local};
    use regia_core::{IssueState, RawIssue, Status, StatusHistory, TrackerError, Values};
    use regia_i18n::Language;

    use super::*;

    fn t0() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-01-10T09:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn binding() -> TrackerBinding {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/brief/tracker.json"
        );
        TrackerBinding::new(&TrackerConfigV1::read(std::path::Path::new(path)).unwrap()).unwrap()
    }

    /// The tracker of `TestComando`'s `RegiaFinta`: the open issues, and the changes of Status or the error
    /// they give. It records what it was asked.
    struct Double {
        issues: Vec<RawIssue>,
        histories: Result<Vec<StatusHistory>, String>,
        asked: RefCell<Vec<(String, DateTime<Utc>)>>,
    }

    impl Tracker for Double {
        fn open_issues(&self) -> Result<Vec<RawIssue>, TrackerError> {
            Ok(self.issues.clone())
        }

        fn status_histories(
            &self,
            label: &str,
            since: DateTime<Utc>,
        ) -> Result<Vec<StatusHistory>, TrackerError> {
            self.asked.borrow_mut().push((label.to_owned(), since));
            self.histories.clone().map_err(TrackerError::Unavailable)
        }
    }

    /// An open issue of `p` with `status`; the Objective, approved, with `objective`.
    fn issue(binding: &TrackerBinding, number: u64, status: Status, objective: bool) -> RawIssue {
        let mut labels = vec![binding.project_label("p")];
        if objective {
            labels.push(binding.objective_label().to_owned());
        }
        RawIssue {
            number,
            title: format!("t{number}"),
            state: IssueState::Open,
            state_reason: None,
            body: String::new(),
            url: String::new(),
            updated_at: String::new(),
            created_at: None,
            closed_at: None,
            labels,
            parent: None,
            sub_issues: vec![],
            blocked_by: vec![],
            blocked_by_total: 0,
            status_option_id: binding.option_id(status).map(str::to_owned),
            field_values: vec![],
        }
    }

    /// `base(*proposte(…))` of the prototype's tests: the Objective of `p` and Proposals.
    fn double(
        binding: &TrackerBinding,
        proposals: &[u64],
        histories: Result<Vec<StatusHistory>, String>,
    ) -> Double {
        let mut issues = vec![issue(binding, 1, Status::Approved, true)];
        issues.extend(
            proposals
                .iter()
                .map(|number| issue(binding, *number, Status::Proposal, false)),
        );
        Double {
            issues,
            histories,
            asked: RefCell::new(Vec::new()),
        }
    }

    fn run(tracker: &Double, project: &str, json: bool, language: Language) -> Printed {
        proposals(
            tracker,
            &binding(),
            project,
            (&Policy::defaults(), None),
            t0(),
            json,
            &Catalog::new(language),
        )
        .unwrap()
    }

    /// `test_comando_json`, with the label and the window the tracker was asked for.
    #[test]
    fn the_command_in_json() {
        let binding = binding();
        let two_days_ago = (t0() - Duration::days(2))
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string();
        let proposal = binding.status_name(Status::Proposal).map(str::to_owned);
        let history = StatusHistory {
            number: 1,
            labels: vec![binding.project_label("p")],
            changes: vec![(proposal, two_days_ago)],
        };
        let tracker = double(&binding, &[10, 11], Ok(vec![history]));
        let printed = run(&tracker, "p", true, Language::En);
        let json: Value = serde_json::from_str(&printed.stdout).unwrap();
        assert_eq!((printed.exit, printed.stderr.as_str()), (0, ""));
        assert_eq!(
            (
                &json["project"],
                &json["open"],
                &json["open_numbers"],
                &json["new_7_days"],
                &json["room_left"]
            ),
            (
                &Value::from("p"),
                &Value::from(2),
                &serde_json::json!([10, 11]),
                &Value::from(1),
                &Value::Bool(true)
            )
        );
        assert_eq!(
            tracker.asked.borrow().as_slice(),
            [(binding.project_label("p"), t0() - Duration::days(7))]
        );
    }

    /// `test_comando_testo_senza_posto`, in the prototype's words.
    #[test]
    fn the_command_in_text_with_no_room() {
        let tracker = double(&binding(), &[10, 11, 12], Ok(vec![]));
        let printed = run(&tracker, "p", false, Language::It);
        assert_eq!(printed.exit, 0);
        assert!(
            printed
                .stdout
                .contains("Proposte aperte 3 su 3 (#10, #11, #12)"),
            "{}",
            printed.stdout
        );
        assert!(
            printed.stdout.contains("Non resta posto"),
            "{}",
            printed.stdout
        );
        let english = run(&tracker, "p", false, Language::En).stdout;
        assert_eq!(
            english,
            "p: open Proposals 3 of 3 (#10, #11, #12); new in the last 7 days 0 of 5.\nNo room left: the idea stays in Inbox (protocol §1.2 point 6).\n"
        );
    }

    /// `test_fonte_settimanale_guasta_non_blocca_il_conteggio_delle_aperte`: the cap on the open ones holds,
    /// and stderr says why the weekly count is missing.
    #[test]
    fn a_weekly_source_that_fails_does_not_stop_the_open_count() {
        let tracker = double(&binding(), &[10], Err("gh is down".to_owned()));
        let printed = run(&tracker, "p", true, Language::En);
        let json: Value = serde_json::from_str(&printed.stdout).unwrap();
        assert_eq!(
            (
                printed.exit,
                &json["open"],
                &json["new_7_days"],
                &json["room_left"]
            ),
            (0, &Value::from(1), &Value::Null, &Value::Bool(true))
        );
        assert!(
            printed.stderr.starts_with("weekly count not available: ")
                && printed.stderr.contains("gh is down"),
            "{}",
            printed.stderr
        );
        let text = run(&tracker, "p", false, Language::En).stdout;
        assert!(
            text.contains("new in the last 7 days not available."),
            "{text}"
        );
    }

    /// The prototype's test of an unknown project (the last of `TestComando`): exit 2, and the weekly
    /// source is not asked.
    #[test]
    fn an_unknown_project_is_refused_with_2() {
        let tracker = double(&binding(), &[10], Ok(vec![]));
        let printed = run(&tracker, "zzz", false, Language::En);
        assert_eq!(
            (
                printed.exit,
                printed.stdout.as_str(),
                printed.stderr.as_str()
            ),
            (2, "", "unknown project: zzz\n")
        );
        assert!(tracker.asked.borrow().is_empty());
        // Only an open Objective makes a project known.
        let without = Double {
            issues: vec![issue(&binding(), 10, Status::Proposal, false)],
            histories: Ok(vec![]),
            asked: RefCell::new(Vec::new()),
        };
        assert_eq!(run(&without, "p", true, Language::En).exit, 2);
    }

    /// A status option the config does not bind is no Proposal, and not an error: the prototype compares
    /// the options' names.
    #[test]
    fn an_option_the_config_does_not_bind_is_no_proposal() {
        let binding = binding();
        let mut tracker = double(&binding, &[10, 11], Ok(vec![]));
        tracker.issues[2].status_option_id = Some("opt-unknown".to_owned());
        let json: Value =
            serde_json::from_str(&run(&tracker, "p", true, Language::En).stdout).unwrap();
        assert_eq!(json["open_numbers"], serde_json::json!([10]));
    }

    /// The policy's text, line by line the prototype's, here in English: the Italian one is compared with
    /// the prototype's own in `regia-conformance`.
    #[test]
    fn the_text_of_the_policy() {
        let en = Catalog::new(Language::En);
        let utc = FixedOffset::east_opt(0).unwrap();
        assert_eq!(
            policy_lines(&Policy::defaults(), None, &utc, &en),
            [
                "Budget policy in use (source: default):",
                "- automatic work: below 75% of Claude's 5-hour window",
                "- backfill (steps started only by new ideas in Inbox): below 50%",
                "- backlog to drain (Inbox and drafts): on",
                "- Proposal caps: 3 open per project, 5 new in 7 days",
                "- local override: none",
            ]
        );
        // An override of 3 days with a note, read an hour east of UTC: its expiry is local time.
        let east = FixedOffset::east_opt(3600).unwrap();
        let pairs = ["proposal_caps=off".to_owned(), "backfill=off".to_owned()];
        let written = |until: &str| {
            set_local(
                &Policy::defaults(),
                &(Values::default(), None),
                &pairs,
                Some(until),
                Some("only here"),
                t0(),
                &east,
            )
            .unwrap()
        };
        let active = Policy::defaults().with_local(read_local(
            Ok(Some(written("3d").into_bytes())),
            t0(),
            &east,
        ));
        let lines = policy_lines(&active, None, &east, &en);
        assert_eq!(lines[0], "Budget policy in use (source: default+local):");
        assert_eq!(
            lines[2],
            "- backfill: no threshold of its own, the automatic work's applies"
        );
        assert_eq!(lines[4], "- Proposal caps: off");
        assert_eq!(
            lines[5],
            "- local override: active until 2026-01-13 10:00 · only here"
        );
        let far = Policy::defaults().with_local(read_local(
            Ok(Some(written("9999-12-31").into_bytes())),
            t0(),
            &east,
        ));
        assert_eq!(
            policy_lines(&far, None, &east, &en)[5],
            "- local override: active until 9999-12-31 23:59 · only here"
        );
        // Expired, it shows its expiry as the file has it; unreadable, its reason.
        let expired = Policy::defaults().with_local(read_local(
            Ok(Some(written("12h").into_bytes())),
            t0() + Duration::hours(13),
            &east,
        ));
        assert_eq!(
            policy_lines(&expired, None, &east, &en)[5],
            "- local override: expired (2026-01-10T21:00:00+00:00)"
        );
        let unreadable =
            Policy::defaults().with_local(read_local(Ok(Some(b"{".to_vec())), t0(), &east));
        assert!(
            policy_lines(&unreadable, None, &east, &en)[5]
                .starts_with("- local override: unreadable (not JSON: ")
        );
        let broken = Policy::from_file(Err(std::io::Error::from(std::io::ErrorKind::NotFound)));
        assert_eq!(
            policy_lines(&broken, None, &utc, &en).last().unwrap(),
            "Warning: policies/budget.yaml does not read, the code's defaults apply."
        );
    }
}
