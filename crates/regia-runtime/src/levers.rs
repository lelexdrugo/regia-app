//! The levers of the app's settings (R01 of the dossier's inventory; F031, F025 and F026 in the app): a project's wip and
//! priority, and the budget policy's local override, changed from the app's settings as the CLI changes them.
//!
//! - **A project's levers** are `project set --project <p> --wip <n> --priority <m>`, call for call: the open issues,
//!   for the project's first Objective in the tracker's order; the Objective's body with the registry's keys
//!   rewritten, when a lever changes; then the Objective's labels, the comment with the before and the after, signed as
//!   the CLI signs it without a session, and its id among the comments of a step open on the project, so the comment
//!   does not wake the controller. A lever already at its value is not written, and no comment says it. It is a copy
//!   of the CLI's sequence (`regia-cli`'s `project.rs`), restricted to the two levers: the conformance test
//!   `levers_cross` runs both on two fake `gh`s and compares the calls and the writes. Like `project set`, the app
//!   records no line in the sessions' log.
//! - **The budget's levers** are `policy set` and `policy reset`: the same functions of `regia-core` over the same two
//!   files, the dossier's policy file and the local override in the state folder, on the same clock (`REGIA_NOW`).
//!   `levers_cross` compares the override's bytes. The override has one expiry for all its values; a change without an
//!   expiry keeps the one in use, as `policy set` does. [`PolicySources::set_without_expiry`] is `policy reset`
//!   followed by `policy set` of every value in use: the CLI's way to drop an expiry and keep the values.
//! - **The policy's files** are read here once for the CLI and the app: the dossier's while the prototype is here, and
//!   the user's `thresholds.toml` of the configuration folder (ADR 0003), which `regia-core` puts over the defaults.

use std::fmt::Display;
use std::path::PathBuf;

use chrono::{DateTime, TimeZone, Utc};
use regia_core::policy::{self, Lever, LeverValue, read_local, set_local};
use regia_core::{
    Policy, PolicyError, ProjectLever, Registry, SignatureRole, Task, Tracker, TrackerBinding,
    TrackerConfigV1, TrackerError, V1Error, Values, comment_id, project_of_labels, pystr,
    registry_key_count, registry_marker, registry_with, sign,
};
use regia_github::GhTracker;
use regia_i18n::Catalog;
use regia_identity::{config_dir, state_dir};
use regia_store::{
    ProjectId, USER_THRESHOLDS_FILE, default_folder, read_state_file, read_user_thresholds,
    remove_state_file, write_state_file,
};

use crate::clock::Now;
use crate::dossier_dir;

/// What stands for a value the registry does not give, in the comment, as the CLI writes it.
const NONE: &str = "—";

/// Why a project's levers were not changed.
#[derive(Debug, thiserror::Error)]
pub enum LeversError {
    #[error("{}", crate::detected(.0))]
    Format(#[from] V1Error),
    #[error(transparent)]
    Tracker(#[from] TrackerError),
    /// A value the CLI refuses, in its words.
    #[error("{0}")]
    Lever(String),
    #[error("nothing to set: pass --repo, --products, --locations, --wip and/or --priority")]
    Nothing,
    #[error("unknown project '{0}'")]
    UnknownProject(String),
    #[error(
        "the registry of '{project}' has the key '{key}' more than once: fix it by hand in the Objective"
    )]
    Repeated { project: String, key: String },
    #[error("the issue has no block <!-- {0} -->")]
    NoRegistry(String),
}

/// A project's levers, as the registry of its Objective writes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectLevers {
    pub project: String,
    /// The Objective whose registry holds them: the project's first open one, the one `project set` writes.
    pub objective: u64,
    /// The values as Python's `int()` reads them; none when the key is missing or not a number.
    pub wip: Option<i64>,
    pub priority: Option<i64>,
}

/// What a change of levers did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeversSet {
    pub levers: ProjectLevers,
    /// The Objective's body was written.
    pub written: bool,
    /// Each lever that changed, as the comment says it: `wip 2 → 3`.
    pub changed: Vec<String>,
    /// The comment's id, when one was written.
    pub comment: Option<u64>,
    /// The body is written, but the comment, or the record of its id, was not: why.
    pub warning: Option<String>,
}

/// An argument read as Python's `int()` reads it: blanks around it, a sign, and `_` between digits. The CLI's own
/// reading of a registry's number (`regia-cli`'s `reads.rs`), which decides whether a lever is already at its value.
fn python_int(text: &str) -> Option<i64> {
    let text = pystr::strip(text);
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let well_formed = !digits.is_empty()
        && !digits.starts_with('_')
        && !digits.ends_with('_')
        && !digits.contains("__")
        && digits.chars().all(|c| c.is_ascii_digit() || c == '_');
    if !well_formed {
        return None;
    }
    let value: i64 = digits.replace('_', "").parse().ok()?;
    Some(if negative { -value } else { value })
}

fn lever_value(registry: &Registry, lever: ProjectLever) -> Option<i64> {
    registry.get(lever.key()).and_then(python_int)
}

/// The open issues, each with its body, resolved without their statuses: a write needs their labels.
fn open_issues(
    tracker: &dyn Tracker,
    binding: &TrackerBinding,
) -> Result<Vec<(Task, String)>, LeversError> {
    let mut out = Vec::new();
    for mut issue in tracker.open_issues()? {
        issue.status_option_id = None;
        let body = issue.body.clone();
        out.push((binding.resolve(issue)?, body));
    }
    Ok(out)
}

/// Each project's levers, from its first open Objective in the tracker's order, the projects in that order.
///
/// # Errors
///
/// A tracker that does not read, or an issue the binding does not resolve.
pub fn project_levers_on(
    tracker: &dyn Tracker,
    binding: &TrackerBinding,
) -> Result<Vec<ProjectLevers>, LeversError> {
    let mut out: Vec<ProjectLevers> = Vec::new();
    for (task, body) in open_issues(tracker, binding)? {
        let Some(project) = task.project.filter(|_| task.objective) else {
            continue;
        };
        if out.iter().any(|levers| levers.project == project) {
            continue;
        }
        let registry = Registry::parse(&body);
        out.push(ProjectLevers {
            project,
            objective: task.number,
            wip: lever_value(&registry, ProjectLever::Wip),
            priority: lever_value(&registry, ProjectLever::Priority),
        });
    }
    Ok(out)
}

/// The levers `wip` and `priority` of `project` on `tracker`, call for call as the CLI's `project set --project
/// <project> [--wip <wip>] [--priority <priority>]`. The comment speaks `catalog`'s language, as the CLI's speaks
/// `REGIA_LANG`'s.
///
/// # Errors
///
/// Before any write: a value the CLI refuses, no lever, a project without an open Objective, a registry with a lever's
/// key twice or without its block, a tracker that refuses. A comment that fails after the body is written is a
/// [`LeversSet::warning`], as in the CLI.
pub fn set_levers_on(
    tracker: &dyn Tracker,
    binding: &TrackerBinding,
    project: &str,
    wip: Option<&str>,
    priority: Option<&str>,
    catalog: &Catalog,
) -> Result<LeversSet, LeversError> {
    let mut levers: Vec<(ProjectLever, u64)> = Vec::new();
    for (lever, value) in [(ProjectLever::Wip, wip), (ProjectLever::Priority, priority)] {
        if let Some(value) = value {
            let parsed = lever
                .parse(value)
                .map_err(|error| LeversError::Lever(error.to_string()))?;
            levers.push((lever, parsed));
        }
    }
    if levers.is_empty() {
        return Err(LeversError::Nothing);
    }
    let id = pystr::strip(project).to_lowercase();
    let (number, body) = open_issues(tracker, binding)?
        .into_iter()
        .find(|(task, _)| task.objective && task.project.as_deref() == Some(id.as_str()))
        .map(|(task, body)| (task.number, body))
        .ok_or_else(|| LeversError::UnknownProject(id.clone()))?;
    for (lever, _) in &levers {
        if registry_key_count(&body, lever.key()) > 1 {
            return Err(LeversError::Repeated {
                project: id.clone(),
                key: lever.key().to_owned(),
            });
        }
    }
    let before = Registry::parse(&body);
    let changes: Vec<(ProjectLever, Option<String>, u64)> = levers
        .iter()
        .filter(|(lever, value)| lever_value(&before, *lever) != i64::try_from(*value).ok())
        .map(|(lever, value)| (*lever, before.get(lever.key()).map(str::to_owned), *value))
        .collect();
    let keys: Vec<(&str, String)> = changes
        .iter()
        .map(|(lever, _, value)| (lever.key(), value.to_string()))
        .collect();
    let pairs: Vec<(&str, &str)> = keys
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    let new_body = registry_with(&body, &pairs)
        .ok_or_else(|| LeversError::NoRegistry(registry_marker().to_owned()))?;
    let written = new_body != body;
    if written {
        tracker.edit_body(number, &new_body)?;
    }
    let changed: Vec<String> = changes
        .iter()
        .map(|(lever, before, after)| {
            format!(
                "{} {} → {after}",
                lever.key(),
                before
                    .as_deref()
                    .filter(|before| !before.is_empty())
                    .unwrap_or(NONE)
            )
        })
        .collect();
    let (comment, warning) = if written && !changes.is_empty() {
        levers_comment(tracker, number, &changed.join(", "), catalog)
    } else {
        (None, None)
    };
    let after = Registry::parse(&new_body);
    Ok(LeversSet {
        levers: ProjectLevers {
            project: id,
            objective: number,
            wip: lever_value(&after, ProjectLever::Wip),
            priority: lever_value(&after, ProjectLever::Priority),
        },
        written,
        changed,
        comment,
        warning,
    })
}

/// The comment that records the levers on the Objective, signed as the CLI signs it without a session, and its id
/// recorded among the comments of the step open on the project, if one is. The body is written by then: a failure here
/// is a warning.
fn levers_comment(
    tracker: &dyn Tracker,
    number: u64,
    changed: &str,
    catalog: &Catalog,
) -> (Option<u64>, Option<String>) {
    let body = catalog.message_with("project-levers-comment", "changes", changed);
    // Read once, before signing, as the CLI reads it; a failure leaves no project, and is told after the write.
    let project = tracker
        .labels(number)
        .map(|labels| project_of_labels(&labels));
    let clock = Now::read().ok();
    // No session: never the step of this session, so the CLI's signature for a comment without one.
    let role = SignatureRole::of_comment(false, false, None);
    let printed = match tracker.add_comment(number, &sign(&body, role, None)) {
        Ok(printed) => printed,
        Err(error) => {
            let said = catalog.message("project-levers-comment-failed");
            return (None, Some(format!("{said} ({error})")));
        }
    };
    let id = comment_id(pystr::strip(&printed));
    let mut warning = None;
    if let (Some(id), Some(clock)) = (id, &clock)
        && let Err(error) = record_own(clock, id, &project)
    {
        let said = catalog.message_with("comment-id-not-recorded", "id", &id.to_string());
        warning = Some(format!("{said} ({error})"));
    }
    (id, warning)
}

/// The comment's id among the comments of the step open on the issue's project: nothing without a project or a step,
/// an error when the labels or the state could not be read. The CLI's `record_own` with no session.
fn record_own(
    clock: &Now,
    id: u64,
    project: &Result<Option<String>, TrackerError>,
) -> Result<(), String> {
    let project = match project {
        Ok(Some(project)) => ProjectId::new(project.as_str()).map_err(|error| error.to_string())?,
        Ok(None) => return Ok(()),
        Err(error) => return Err(error.to_string()),
    };
    clock
        .store()?
        .record_own_comment(&project, id, None)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// The tracker of this machine: its configuration as the CLI loads it, its binding, and `gh`.
fn machine_tracker() -> Result<(TrackerBinding, GhTracker), LeversError> {
    let config = TrackerConfigV1::load(
        state_dir().as_deref(),
        dossier_dir().as_deref(),
        config_dir().as_deref(),
    )?;
    let binding = TrackerBinding::new(&config)?;
    Ok((binding, GhTracker::new(&config)))
}

/// Each project's levers on this machine's tracker.
///
/// # Errors
///
/// As [`project_levers_on`], and a configuration that does not load.
pub fn project_levers() -> Result<Vec<ProjectLevers>, LeversError> {
    let (binding, tracker) = machine_tracker()?;
    project_levers_on(&tracker, &binding)
}

/// The levers of `project` on this machine's tracker.
///
/// # Errors
///
/// As [`set_levers_on`], and a configuration that does not load.
pub fn set_levers(
    project: &str,
    wip: Option<u32>,
    priority: Option<u32>,
    catalog: &Catalog,
) -> Result<LeversSet, LeversError> {
    let (wip, priority) = (
        wip.map(|value| value.to_string()),
        priority.map(|value| value.to_string()),
    );
    // The values are checked before the configuration, so a refused value reads nothing.
    for (lever, value) in [
        (ProjectLever::Wip, wip.as_deref()),
        (ProjectLever::Priority, priority.as_deref()),
    ] {
        if let Some(value) = value {
            lever
                .parse(value)
                .map_err(|error| LeversError::Lever(error.to_string()))?;
        }
    }
    if wip.is_none() && priority.is_none() {
        return Err(LeversError::Nothing);
    }
    let (binding, tracker) = machine_tracker()?;
    set_levers_on(
        &tracker,
        &binding,
        project,
        wip.as_deref(),
        priority.as_deref(),
        catalog,
    )
}

// ---------------------------------------------------------------------------------------------------------------
// The budget's levers.

/// Why the override was not written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BudgetError {
    /// Values, or an expiry, the policy refuses: nothing was written, as `policy set` refuses with 2.
    #[error(transparent)]
    Refused(#[from] PolicyError),
    #[error("{0}")]
    Io(String),
}

/// A value of the override as `policy set` takes it: `key=value`, with the contract's names.
#[must_use]
pub fn pair(lever: Lever, value: LeverValue) -> String {
    let value = match value {
        LeverValue::Pct(pct) => format!("{pct}"),
        LeverValue::Count(count) => count.to_string(),
        LeverValue::Switch(on) => if on { "on" } else { "off" }.to_owned(),
    };
    format!("{}={value}", lever.id())
}

/// The policy's files (ADR 0003): the dossier's, while the prototype is here, and the configuration folder, whose
/// `thresholds.toml` holds the user's values.
#[derive(Debug, Clone, Default)]
pub struct PolicyFiles {
    /// The dossier's policy file, while the prototype is here: then the only source of the values.
    pub dossier: Option<PathBuf>,
    /// The configuration folder.
    pub config: Option<PathBuf>,
}

impl PolicyFiles {
    /// This machine's: the dossier's file when `REGIA_HOME` names the prototype, and the configuration folder, which
    /// `REGIA_CONFIG_DIR` moves.
    #[must_use]
    pub fn of_this_machine() -> PolicyFiles {
        PolicyFiles {
            dossier: dossier_dir().map(|dir| dir.join(policy::file_path())),
            config: config_dir(),
        }
    }

    /// Where the user's file is, or would be.
    #[must_use]
    pub fn user_file(&self) -> Option<PathBuf> {
        self.config
            .as_ref()
            .map(|config| config.join(USER_THRESHOLDS_FILE))
    }

    /// The policy of the two files, without the override.
    #[must_use]
    pub fn policy(&self) -> Policy {
        let user = self
            .config
            .as_deref()
            .map_or(Ok(None), |config| read_user_thresholds(config).read);
        Policy::of_files(self.dossier.as_ref().map(std::fs::read), &user)
    }
}

/// Where the policy is read from: its files, the state folder that holds the local override, and the instant with its
/// time zone. Without files, the product's defaults, and nothing is read but the override. The CLI's sources of
/// `policy` too (`regia-cli`'s `policy.rs`).
#[derive(Debug, Clone)]
pub struct PolicySources<Tz: TimeZone> {
    pub file: Option<PolicyFiles>,
    pub folder: PathBuf,
    pub now: DateTime<Utc>,
    pub zone: Tz,
}

impl PolicySources<chrono::Local> {
    /// This machine's: the policy's files, the state folder, `REGIA_NOW`'s clock in the machine's time zone.
    ///
    /// # Errors
    ///
    /// A state folder the store refuses, or a `REGIA_NOW` that is not an instant.
    pub fn of_this_machine() -> Result<PolicySources<chrono::Local>, String> {
        Ok(PolicySources {
            file: Some(PolicyFiles::of_this_machine()),
            folder: default_folder().map_err(|error| error.to_string())?,
            now: Now::read()?.utc(),
            zone: chrono::Local,
        })
    }
}

impl<Tz: TimeZone> PolicySources<Tz>
where
    Tz::Offset: Display,
{
    /// The policy's files alone, without the override; without files, the product's defaults.
    #[must_use]
    pub fn file_policy(&self) -> Policy {
        self.file
            .as_ref()
            .map_or_else(Policy::defaults, PolicyFiles::policy)
    }

    /// Where the user's file is, or would be.
    #[must_use]
    pub fn user_file(&self) -> Option<PathBuf> {
        self.file.as_ref().and_then(PolicyFiles::user_file)
    }

    fn local(&self) -> (Values, Option<regia_core::Local>) {
        read_local(
            read_state_file(&self.folder, policy::local_file_name()),
            self.now,
            &self.zone,
        )
    }

    /// The policy in use: the override over the file.
    #[must_use]
    pub fn policy(&self) -> Policy {
        self.file_policy().with_local(self.local())
    }

    fn write(&self, text: &str) -> Result<(), BudgetError> {
        write_state_file(
            &self.folder,
            policy::local_file_name(),
            &policy::file_bytes(text),
        )
        .map_err(|error| {
            BudgetError::Io(format!(
                "{}: {error}",
                self.folder.join(policy::local_file_name()).display()
            ))
        })
    }

    /// `policy set <pairs> [--until <until>] [--note <note>]`: the override written whole, then the policy in use.
    ///
    /// # Errors
    ///
    /// Values or an expiry the policy refuses, which write nothing, or a file that cannot be written.
    pub fn set(
        &self,
        pairs: &[String],
        until: Option<&str>,
        note: Option<&str>,
    ) -> Result<Policy, BudgetError> {
        let text = set_local(
            &self.file_policy(),
            &self.local(),
            pairs,
            until,
            note,
            self.now,
            &self.zone,
        )?;
        self.write(&text)?;
        Ok(self.policy())
    }

    /// The values in use, then `pairs` over them, with no expiry: `policy reset`, then `policy set` of them all with
    /// `note`.
    ///
    /// # Errors
    ///
    /// As [`PolicySources::set`].
    pub fn set_without_expiry(
        &self,
        pairs: &[String],
        note: Option<&str>,
    ) -> Result<Policy, BudgetError> {
        let mut all: Vec<String> = self
            .local()
            .0
            .iter()
            .map(|(lever, value)| pair(lever, value))
            .collect();
        all.extend(pairs.iter().cloned());
        let text = set_local(
            &self.file_policy(),
            &(Values::default(), None),
            &all,
            None,
            note,
            self.now,
            &self.zone,
        )?;
        self.write(&text)?;
        Ok(self.policy())
    }

    /// `policy reset`: whether there was an override to remove, then the policy in use.
    ///
    /// # Errors
    ///
    /// A file that cannot be removed.
    pub fn reset(&self) -> Result<(bool, Policy), BudgetError> {
        let removed =
            remove_state_file(&self.folder, policy::local_file_name()).map_err(|error| {
                BudgetError::Io(format!(
                    "{}: {error}",
                    self.folder.join(policy::local_file_name()).display()
                ))
            })?;
        Ok((removed, self.policy()))
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, FixedOffset};

    use super::*;

    #[test]
    fn the_registry_s_numbers_read_as_the_cli_reads_them() {
        for (text, value) in [
            ("3", Some(3)),
            (" 3 ", Some(3)),
            ("+2", Some(2)),
            ("-1", Some(-1)),
            ("1_0", Some(10)),
            ("_1", None),
            ("1__0", None),
            ("x", None),
            ("", None),
            ("3.0", None),
        ] {
            assert_eq!(python_int(text), value, "{text:?}");
        }
    }

    #[test]
    fn a_pair_is_what_policy_set_takes() {
        let values = policy::parse_pairs(&[
            pair(Lever::AutomaticMaxPct, LeverValue::Pct(92.5)),
            pair(Lever::OpenPerProject, LeverValue::Count(4)),
            pair(Lever::ProposalCaps, LeverValue::Switch(false)),
            pair(Lever::Backfill, LeverValue::Switch(true)),
        ])
        .unwrap();
        assert_eq!(
            values.get(Lever::AutomaticMaxPct),
            Some(LeverValue::Pct(92.5))
        );
        assert_eq!(
            values.get(Lever::OpenPerProject),
            Some(LeverValue::Count(4))
        );
        assert_eq!(
            values.get(Lever::ProposalCaps),
            Some(LeverValue::Switch(false))
        );
        assert_eq!(values.get(Lever::Backfill), Some(LeverValue::Switch(true)));
        assert_eq!(
            pair(Lever::AutomaticMaxPct, LeverValue::Pct(80.0)),
            "automatic_max_pct=80"
        );
    }

    /// A lever with an expiry ends by itself on the test's clock, and one without keeps the
    /// expiry in use; dropping it keeps the values.
    #[test]
    fn a_timed_lever_ends_by_itself_on_the_test_s_clock() {
        let folder =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-levers/timed");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let zone = FixedOffset::east_opt(3600).unwrap();
        let start = DateTime::parse_from_rfc3339("2026-12-23T10:00:00+01:00")
            .unwrap()
            .with_timezone(&Utc);
        let at = |now: DateTime<Utc>| PolicySources {
            file: None,
            folder: folder.clone(),
            now,
            zone,
        };
        let set = at(start)
            .set(
                &["automatic_max_pct=60".to_owned()],
                Some("12h"),
                Some("a quiet day"),
            )
            .unwrap();
        assert_eq!((set.automatic_max_pct, set.with_local), (60.0, true));
        // Without an expiry, a second value keeps the one in use.
        let kept = at(start + Duration::hours(1))
            .set(&["proposal_caps=off".to_owned()], None, None)
            .unwrap();
        assert!(!kept.proposal_caps && kept.with_local);
        let eleven = at(start + Duration::hours(11)).policy();
        assert_eq!((eleven.automatic_max_pct, eleven.with_local), (60.0, true));
        let later = at(start + Duration::hours(13)).policy();
        let defaults = Policy::defaults();
        assert_eq!(
            (
                later.automatic_max_pct,
                later.proposal_caps,
                later.with_local
            ),
            (defaults.automatic_max_pct, defaults.proposal_caps, false)
        );
        assert_eq!(
            later.local.as_ref().map(|local| local.status),
            Some(regia_core::LocalStatus::Expired)
        );
        // Set again, then the expiry dropped: the values stay, with no end.
        at(start + Duration::hours(14))
            .set(&["automatic_max_pct=70".to_owned()], Some("1h"), None)
            .unwrap();
        let open = at(start + Duration::hours(14))
            .set_without_expiry(&["new_per_week=3".to_owned()], None)
            .unwrap();
        assert_eq!((open.automatic_max_pct, open.new_per_week), (70.0, 3));
        let much_later = at(start + Duration::days(40)).policy();
        assert_eq!(
            (much_later.automatic_max_pct, much_later.with_local),
            (70.0, true)
        );
        let (removed, reset) = at(start + Duration::days(40)).reset().unwrap();
        assert!(removed && !reset.with_local);
        // Values that do not fit together write nothing.
        assert!(matches!(
            at(start).set(
                &[
                    "backfill_max_pct=95".to_owned(),
                    "automatic_max_pct=50".to_owned()
                ],
                None,
                None
            ),
            Err(BudgetError::Refused(_))
        ));
        assert!(
            read_state_file(&folder, policy::local_file_name())
                .unwrap()
                .is_none()
        );
    }
}
