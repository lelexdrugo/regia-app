//! The brief, whole (#450): the queue of the tracker, which `regia-core` orders, and the sections the prototype
//! reads on this machine, in its order: what the controller left, the warning on Codex's token, the dossiers to fix,
//! the commitments outside the tracker, the last standup.
//!
//! A section that does not read is absent, never an error of the brief, as in the prototype. The checks of the
//! section outside the tracker are `check`'s ([`crate::checks`]), on the projects in scope that have a folder.
//!
//! **Time.** The reads of the tracker are the long part: the open issues, the recent comments and, for a report that
//! needs them, the closed issues. The comments and the closed issues are read while the folders and the dossiers' git
//! are read, and only when a project in scope has a folder: the prototype makes no call more, and neither does this.
//!
//! **Two parts** (#450, round 2). [`load_queue`] reads the open issues and gives the queue, with what the controller
//! left, which two small files of this machine hold; [`MachineReader::read`] reads the rest from the issues the queue
//! read, never listing them again: Codex's token, the dossiers' git, the checks and the last standup. The app shows
//! the queue first and these sections when they come; [`load_brief`] reads both parts, one after the other, as the
//! CLI prints them.

use std::collections::BTreeSet;
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use chrono::{DateTime, Local, TimeZone, Utc};
use regia_agents::{Env, Https, TOKEN_WARNING_S, UsageProbes};
use regia_core::brief::{CODEX_TOKEN, OutsideTracker};
use regia_core::checks::{Unchecked, UncheckedCause};
use regia_core::{
    Brief, BriefOptions, DossierProblem, DossierWarning, Registry, Standup, StandupOutcome, Status,
    Task, Tracker, TrackerBinding, TrackerConfigV1, build_brief, parse_date, policy,
};
use regia_git::{Problem, Warning, WarningsRequest, dossier_warnings};
use regia_github::GhTracker;
use regia_i18n::{Catalog, Language};
use regia_identity::{config_dir, env_var, prototype_env_var, state_dir};
use regia_store::TokenState;
use serde::Deserialize;
use serde_json::Value;

use crate::checks::{self, Mode, Project, Tracked};
use crate::clock::Now;
use crate::console::{self, ProbeConsent};
use crate::{BriefError, dossier_dir};

/// What the brief knows beyond its JSON: why the checks' thresholds are the defaults and why the checks did not run,
/// which the CLI says on stderr as the prototype does; when Codex's token expires, which the CLI says in its own
/// language where the JSON has the prototype's sentence. They are the CLI's: the app has what did not run by its cause
/// ([`MachineSections::unchecked`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BriefNote {
    /// The thresholds' file did not read: the defaults apply.
    Thresholds(String),
    /// The checks did not run, and the section outside the tracker is absent.
    ChecksUnavailable(String),
    /// One check was skipped, with the wiring's warning in the prototype's words: the check of the dispatches out of
    /// scope, when the app of agents did not answer. The section has the findings of the others.
    CheckSkipped(String),
    /// The instant Codex's token expires, as its file has it, when the brief warns of it.
    CodexToken { expires_at: String },
}

/// The brief, whole.
///
/// # Errors
///
/// The tracker's configuration, a tracker that does not answer, an issue the binding does not resolve, or a day or an
/// instant of the variables that does not read.
pub fn load_brief(options: &BriefOptions) -> Result<Brief, BriefError> {
    load_brief_noting(options).map(|(brief, _)| brief)
}

/// [`load_brief`], and what the brief could not say in its JSON: the queue, then the rest, from the issues the queue
/// read.
///
/// # Errors
///
/// As [`load_brief`].
pub fn load_brief_noting(options: &BriefOptions) -> Result<(Brief, Vec<BriefNote>), BriefError> {
    let (mut brief, reader) = load_queue(options)?;
    let (sections, notes) = reader.read();
    sections.fill(&mut brief);
    Ok((brief, notes))
}

/// The brief's queue, from the tracker's open issues, and what the controller left: the part the app shows first
/// (#450, round 2). The controller's two files are small and on this machine, and its block stands above the queue,
/// so it comes with the queue and never moves it. The other sections of this machine are left empty, for the
/// [`MachineReader`] that comes with the brief.
///
/// # Errors
///
/// As [`load_brief`].
pub fn load_queue(options: &BriefOptions) -> Result<(Brief, MachineReader), BriefError> {
    // `REGIA_TODAY` makes the brief count due dates from another day: the conformance fixtures are recorded
    // on a fixed one. A value that is not a date is an error, never the clock in its place. Without it the
    // day is the system's clock in the system's zone, and `TZ` does not change it on Windows (`BriefOptions::today`).
    let mut options = options.clone();
    let name = env_var("TODAY");
    if let (None, Ok(value)) = (options.today, std::env::var(&name)) {
        options.today = Some(parse_date(&value).ok_or(BriefError::Today { name, value })?);
    }
    let now = Now::read().map_err(BriefError::Clock)?;
    let config = TrackerConfigV1::load(
        state_dir().as_deref(),
        dossier_dir().as_deref(),
        config_dir().as_deref(),
    )?;
    let binding = TrackerBinding::new(&config)?;
    let tracker = GhTracker::new(&config);
    let raw = tracker.open_issues()?;
    let mut tasks = Vec::with_capacity(raw.len());
    let mut objectives = Vec::new();
    for issue in raw {
        let registry = Registry::parse(&issue.body);
        let task = binding.resolve(issue)?;
        if task.objective
            && let Some(id) = task.project.clone().filter(|id| !id.is_empty())
        {
            objectives.push((id, registry));
        }
        tasks.push(task);
    }
    // An empty name scopes nothing, as in the prototype.
    let scope_of = options
        .project
        .as_deref()
        .filter(|project| !project.is_empty());
    let in_scope: Vec<(String, Registry)> = objectives
        .into_iter()
        .filter(|(id, _)| scope_of.is_none_or(|only| id == only))
        .collect();
    let reader = MachineReader {
        tasks: tasks.clone(),
        in_scope,
        config,
        now,
    };
    let mut brief = build_brief(tasks, &binding, &options);
    brief.controller = console::state_folder()
        .ok()
        .and_then(|folder| console::brief_controller(&folder, now.instant, now.today()));
    Ok((brief, reader))
}

/// What the brief reads after its queue, from the issues the queue read: none is listed again. It reads at the
/// queue's instant, and as often as it is asked: each read looks at the dossiers and the comments anew, with a `gh`
/// of its own, found again on the path.
pub struct MachineReader {
    /// Every open issue, resolved: the checks look at them all.
    tasks: Vec<Task>,
    /// The projects of the open Objectives in the brief's scope, with their registries, in the tracker's order.
    in_scope: Vec<(String, Registry)>,
    config: TrackerConfigV1,
    now: Now,
}

/// The sections of this machine that the [`MachineReader`] reads, and what of them this implementation does not
/// produce.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MachineSections {
    pub codex_token: Option<String>,
    pub dossier: Vec<DossierWarning>,
    pub outside_tracker: OutsideTracker,
    pub standup: Option<Standup>,
    /// The warning on Codex's token, when the probes are refused: it follows the brief's own in `not_ported`.
    pub not_ported: Vec<String>,
    /// What the checks could not look at, by its cause (#932): the app says it where the section outside the tracker is,
    /// or would be. No key of the brief's JSON, which is the prototype's.
    pub unchecked: Vec<Unchecked>,
}

impl MachineSections {
    /// Puts the sections in `brief`, as one read would have.
    pub fn fill(self, brief: &mut Brief) {
        brief.codex_token = self.codex_token;
        brief.dossier = self.dossier;
        brief.outside_tracker = self.outside_tracker;
        brief.standup = self.standup;
        brief.not_ported.extend(self.not_ported);
    }
}

impl MachineReader {
    /// Codex's token, the dossiers' git, the checks of the section outside the tracker and the last standup, with
    /// what the CLI says of them on stderr, in the prototype's order, and what the checks could not look at, for the app.
    /// The dossiers' git is read while the checks run.
    /// Nothing here fails the brief: a section that does not read is absent.
    #[must_use]
    pub fn read(&self) -> (MachineSections, Vec<BriefNote>) {
        let (thresholds, reason) = checks::thresholds();
        let now = self.now;
        let in_progress: BTreeSet<u64> = self
            .tasks
            .iter()
            .filter(|task| task.status == Some(Status::InProgress) && !task.objective)
            .map(|task| task.number)
            .collect();
        let request = WarningsRequest {
            projects: self
                .in_scope
                .iter()
                .map(|(id, registry)| console::dossier_project(Some(id.clone()), registry))
                .collect(),
            deadline: None,
            in_progress,
            owner: Some(self.config.owner.clone()),
        };
        std::thread::scope(|scope| {
            let dossier = scope.spawn(move || dossier_warnings(&request));
            // A project without a folder in its registry has no dossier to look at.
            let projects: Vec<Project> = self
                .in_scope
                .iter()
                .filter_map(|(id, registry)| {
                    registry
                        .folder()
                        .map(|_| Project::of_registry(id.clone(), registry))
                })
                .collect();
            let mut notes = Vec::new();
            let mut sections = MachineSections::default();
            if !projects.is_empty() {
                if let Some(reason) = reason {
                    let cause = UncheckedCause::Thresholds;
                    Unchecked::add(&mut sections.unchecked, cause, None, Some(&reason));
                    notes.push(BriefNote::Thresholds(reason));
                }
                let tracked = Tracked {
                    tasks: self.tasks.clone(),
                    projects: Vec::new(),
                    tracker: GhTracker::new(&self.config),
                    config: self.config.clone(),
                };
                let read = || checks::read_comments(&tracked.tracker, now.utc(), &thresholds);
                match checks::compute(
                    &tracked,
                    &projects,
                    Mode::Commit,
                    now.utc(),
                    &thresholds,
                    read,
                    Some(&regia_agents::unclaimed_dispatches),
                ) {
                    Ok(outcome) => {
                        notes.extend(outcome.dispatches_unread.map(BriefNote::CheckSkipped));
                        sections.unchecked.extend(outcome.unchecked);
                        let max = usize::try_from(thresholds.brief_max).unwrap_or(usize::MAX);
                        sections.outside_tracker = OutsideTracker::of(outcome.findings, max);
                    }
                    Err(error) => {
                        // None ran, so which limits they had says nothing more.
                        sections.unchecked.clear();
                        let cause = UncheckedCause::Checks;
                        Unchecked::add(&mut sections.unchecked, cause, None, Some(&error));
                        notes.push(BriefNote::ChecksUnavailable(error));
                    }
                }
            }
            match codex_token(&now) {
                Ok(Some((warning, expires_at))) => {
                    sections.codex_token = Some(warning);
                    notes.push(BriefNote::CodexToken { expires_at });
                }
                Ok(None) => {}
                Err(Refused) => sections.not_ported.push(CODEX_TOKEN.to_owned()),
            }
            sections.dossier = dossier
                .join()
                .map(|warnings| warnings.into_iter().map(dossier_warning).collect())
                .unwrap_or_default();
            // The checks know that git did not read a dossier; what it said is in that dossier's own warning.
            for warning in &sections.dossier {
                let unread = matches!(
                    warning.problem,
                    DossierProblem::GitFailed | DossierProblem::NotARepo
                );
                if let (true, None, Some(project), Some(detail)) =
                    (unread, &warning.repo, &warning.project, &warning.detail)
                {
                    let cause = UncheckedCause::Git;
                    Unchecked::explain(&mut sections.unchecked, cause, project, detail);
                }
            }
            sections.standup = home().and_then(|home| last_standup(&home));
            (sections, notes)
        })
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The dossiers.

fn problem(problem: Problem) -> DossierProblem {
    match problem {
        Problem::FolderMissing => DossierProblem::FolderMissing,
        Problem::NotARepo => DossierProblem::NotARepo,
        Problem::DetachedHead => DossierProblem::DetachedHead,
        Problem::NoRemote => DossierProblem::NoRemote,
        Problem::NoUpstream => DossierProblem::NoUpstream,
        Problem::NotPushed => DossierProblem::NotPushed,
        Problem::GitFailed => DossierProblem::GitFailed,
        Problem::BranchNotPushed => DossierProblem::BranchNotPushed,
        Problem::ProductWithoutClone => DossierProblem::ProductWithoutClone,
    }
}

/// A warning of `regia-git` with the keys the prototype gives it: a detail only when there is one, a worker's branch's
/// task and whether it was ever pushed only on such a warning.
fn dossier_warning(warning: Warning) -> DossierWarning {
    let worker = warning.never_pushed.is_some();
    DossierWarning {
        project: warning.project,
        folder: warning.folder,
        problem: problem(warning.problem),
        branch: warning.branch,
        ahead: warning.ahead,
        detail: warning.detail.filter(|detail| !detail.is_empty()),
        repo: warning.repo,
        task: worker.then_some(warning.task),
        never_pushed: warning.never_pushed,
        expected: warning.expected,
        site_declared: warning.site,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Codex's token.

/// The probes are refused: the token is not read (ADR 0001 §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Refused;

/// The warning on Codex's token at `now`, in the prototype's language, as its brief has it, and the instant the token
/// expires: none a day or more before it, or with a token that does not read. Only its local file is read, never the
/// network; and only with the consent to the probes, which a configuration that does not read does not give.
fn codex_token(now: &Now) -> Result<Option<(String, String)>, Refused> {
    let consent = console::agent_settings()
        .map(|settings| settings.probe_consent())
        .unwrap_or(ProbeConsent::Refused);
    if consent != ProbeConsent::Granted {
        return Err(Refused);
    }
    let token = UsageProbes::new(consent, Env::of_this_process(), Https::new()).codex_token();
    Ok(token.and_then(|token| {
        let expires_at = token.expires_at?;
        expiry_warning(&expires_at, now, &Catalog::new(Language::It))
            .map(|warning| (warning, expires_at))
    }))
}

/// The warning on a token that expires at `expires_at`, at `now`, in `catalog`'s words: a fixed clock stands for the
/// zone of its instant, as the prototype's local time at the fixtures' instant; otherwise the machine's zone.
fn expiry_warning(expires_at: &str, now: &Now, catalog: &Catalog) -> Option<String> {
    if now.fixed {
        warning_at(expires_at, now.utc(), now.instant.offset(), catalog)
    } else {
        warning_at(expires_at, now.utc(), &Local, catalog)
    }
}

/// The brief's warning on Codex's token in `catalog`'s words, from the instant of [`BriefNote::CodexToken`], at the
/// product's clock.
#[must_use]
pub fn codex_warning(expires_at: &str, catalog: &Catalog) -> Option<String> {
    expiry_warning(expires_at, &Now::read().ok()?, catalog)
}

/// The prototype's `_tra`: days and hours from two days on, hours and minutes from an hour, else minutes.
#[must_use]
pub fn span(seconds: i64, catalog: &Catalog) -> String {
    let minutes = seconds.div_euclid(60);
    let count = |id: &str, n: String| catalog.message_with(id, "n", &n);
    if minutes >= 48 * 60 {
        format!(
            "{} {}",
            count("budget-days", (minutes / 1440).to_string()),
            count("budget-hours", (minutes % 1440 / 60).to_string())
        )
    } else if minutes >= 60 {
        format!(
            "{} {}",
            count("budget-hours", (minutes / 60).to_string()),
            count("budget-minutes", format!("{:02}", minutes % 60))
        )
    } else {
        count("budget-minutes", minutes.to_string())
    }
}

/// The warning on Codex's token, from its expiry against `now`, its times in `zone`: none a day or more before it, as
/// the prototype's `_avviso_token`.
#[must_use]
pub fn token_warning<Tz: TimeZone>(
    token: &TokenState,
    now: DateTime<Utc>,
    zone: &Tz,
    catalog: &Catalog,
) -> Option<String>
where
    Tz::Offset: Display,
{
    warning_at(token.expires_at.as_deref()?, now, zone, catalog)
}

fn warning_at<Tz: TimeZone>(
    expires_at: &str,
    now: DateTime<Utc>,
    zone: &Tz,
    catalog: &Catalog,
) -> Option<String>
where
    Tz::Offset: Display,
{
    let expires = policy::instant(expires_at, zone)?;
    let left = (expires - now).num_seconds();
    if left >= TOKEN_WARNING_S {
        return None;
    }
    let when = expires
        .with_timezone(zone)
        .format("%d/%m %H:%M")
        .to_string();
    Some(if left <= 0 {
        catalog.message_with("budget-token-expired", "when", &when)
    } else {
        format!(
            "{} {}",
            catalog.message_with("budget-token-expiring", "span", &span(left, catalog)),
            catalog.message_with("budget-token-renew", "when", &when)
        )
    })
}

// ---------------------------------------------------------------------------------------------------------------
// The last standup.

/// The standup's words, from `formats/brief_v1.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Format {
    version: u32,
    standup: StandupWords,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StandupWords {
    variable: String,
    home_folder: Vec<String>,
    file: String,
    outcome: String,
    audio: String,
    outcomes: Outcomes,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Outcomes {
    done: String,
    checks_failed: String,
    summary_failed: String,
    script_failed: String,
    collection_failed: String,
    skipped_for_budget: String,
}

impl Outcomes {
    fn of(&self, word: &str) -> Option<StandupOutcome> {
        [
            (&self.done, StandupOutcome::Done),
            (&self.checks_failed, StandupOutcome::ChecksFailed),
            (&self.summary_failed, StandupOutcome::SummaryFailed),
            (&self.script_failed, StandupOutcome::ScriptFailed),
            (&self.collection_failed, StandupOutcome::CollectionFailed),
            (&self.skipped_for_budget, StandupOutcome::SkippedForBudget),
        ]
        .into_iter()
        .find(|(known, _)| known.as_str() == word)
        .map(|(_, outcome)| outcome)
    }
}

fn format() -> &'static Format {
    static FORMAT: OnceLock<Format> = OnceLock::new();
    FORMAT.get_or_init(|| {
        let format: Format = toml::from_str(include_str!("../formats/brief_v1.toml"))
            .expect("formats/brief_v1.toml is valid TOML of its shape");
        assert_eq!(format.version, 1, "formats/brief_v1.toml is format v1");
        format
    })
}

/// The home, as Python's `Path.home()` finds it: `USERPROFILE` on Windows, else its drive and path; `HOME` elsewhere.
fn home() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    if cfg!(windows) {
        var("USERPROFILE").map(PathBuf::from).or_else(|| {
            let (drive, path) = (var("HOMEDRIVE")?, var("HOMEPATH")?);
            let mut home = drive;
            home.push(path);
            Some(PathBuf::from(home))
        })
    } else {
        var("HOME").map(PathBuf::from)
    }
}

/// `base` joined with `name` as Python's `pathlib` writes it: on Windows with its separator, `/` included, and no
/// separator at the end of `base` but a root's.
fn python_path(base: &str, name: &str) -> String {
    let separator = std::path::MAIN_SEPARATOR;
    let base = if cfg!(windows) {
        base.replace('/', "\\")
    } else {
        base.to_owned()
    };
    // A root's separator comes back with the join: `C:\\` and `/` end as `C:\\<name>` and `/<name>`.
    format!("{}{separator}{name}", base.trim_end_matches(separator))
}

/// Whether `name` is a day, `AAAA-MM-GG` in digits, as the prototype's pattern finds the standups' folders (ASCII
/// digits here, where Python's `\d` takes any decimal digit).
fn is_day(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, byte)| match i {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

/// The last standup the generator made, as the prototype finds it: the newest folder named by a day, under the
/// folder the prototype's variable names or under `home`, whose file reads with an outcome the prototype knows. A
/// file that does not read, or an outcome it does not know, leaves the day before to look at; an outcome that is a
/// list or an object stops the search, as Python's `in` fails on it. `None` without one: the brief never fails for it.
fn last_standup(home: &Path) -> Option<Standup> {
    let words = &format().standup;
    let base = std::env::var(prototype_env_var(&words.variable))
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| {
            words
                .home_folder
                .iter()
                .fold(home.to_path_buf(), |path, part| path.join(part))
                .display()
                .to_string()
        });
    let mut days: Vec<String> = std::fs::read_dir(&base)
        .ok()?
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| is_day(name) && Path::new(&base).join(name).is_dir())
        .collect();
    days.sort_unstable_by(|a, b| b.cmp(a));
    for day in days {
        let file = Path::new(&base).join(&day).join(&words.file);
        if !file.is_file() {
            continue;
        }
        let Some(doc) = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| value.as_object().cloned())
        else {
            continue;
        };
        let outcome = doc.get(&words.outcome);
        if matches!(outcome, Some(Value::Array(_) | Value::Object(_))) {
            return None;
        }
        let Some(outcome) = outcome
            .and_then(Value::as_str)
            .and_then(|word| words.outcomes.of(word))
        else {
            continue;
        };
        let audio = if outcome == StandupOutcome::Done {
            doc.get(&words.audio).cloned().unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        return Some(Standup {
            folder: python_path(&base, &day),
            date: day,
            outcome,
            audio,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("regia-runtime-brief-{name}-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn standup_at(home: &Path, day: &str, text: &str) {
        let words = &format().standup;
        let dir = words
            .home_folder
            .iter()
            .fold(home.to_path_buf(), |path, part| path.join(part))
            .join(day);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(&words.file), text).unwrap();
    }

    /// The newest day whose file reads with an outcome the prototype knows; `audio` only for a standup done; a file
    /// that does not read and an outcome it does not know leave the day before; a list stops the search.
    #[test]
    fn the_last_standup_is_the_prototype_s() {
        let words = &format().standup;
        let home = folder("standup");
        assert_eq!(last_standup(&home), None, "no folder, no standup");
        let done = format!(
            "{{\"{}\": \"{}\", \"{}\": \"/fake/standup.mp3\"}}",
            words.outcome, words.outcomes.done, words.audio
        );
        standup_at(&home, "2026-01-08", &done);
        standup_at(&home, "2026-01-09", "not json");
        standup_at(
            &home,
            "2026-01-10",
            &format!("{{\"{}\": \"unknown\"}}", words.outcome),
        );
        standup_at(&home, "prova-2026-01-11", &done);
        let found = last_standup(&home).unwrap();
        assert_eq!(
            (found.date.as_str(), found.outcome, &found.audio),
            (
                "2026-01-08",
                StandupOutcome::Done,
                &Value::String("/fake/standup.mp3".into())
            )
        );
        assert!(found.folder.ends_with("2026-01-08"));
        let failed = format!(
            "{{\"{}\": \"{}\", \"{}\": \"/fake/x.mp3\"}}",
            words.outcome, words.outcomes.checks_failed, words.audio
        );
        standup_at(&home, "2026-01-12", &failed);
        let found = last_standup(&home).unwrap();
        assert_eq!(
            (found.outcome, found.audio),
            (StandupOutcome::ChecksFailed, Value::Null)
        );
        standup_at(
            &home,
            "2026-01-13",
            &format!("{{\"{}\": [1]}}", words.outcome),
        );
        assert_eq!(
            last_standup(&home),
            None,
            "an outcome that is a list stops the search"
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_day_is_ten_characters_of_digits_and_dashes() {
        assert!(is_day("2026-01-09"));
        assert!(!is_day("2026-1-09x"));
        assert!(!is_day("prova-2026"));
        assert!(!is_day("2026_01_09"));
    }

    /// Python's `pathlib` on Windows writes `\` for `/` and drops the separator at the end of the base.
    #[test]
    fn the_folder_is_written_as_python_writes_it() {
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(python_path("base", "d"), format!("base{sep}d"));
        assert_eq!(
            python_path(&format!("base{sep}"), "d"),
            format!("base{sep}d")
        );
        if cfg!(windows) {
            assert_eq!(python_path("C:/x/y", "d"), "C:\\x\\y\\d");
        }
    }

    /// The warning on Codex's token, as the prototype's `avviso_token_codex`: none a day or more before the expiry, the
    /// time left and the hour to renew within the day, the hour it expired after it; at a fixed clock, in its zone.
    #[test]
    fn codex_s_token_warns_within_a_day_and_after_it() {
        let now = Now::of("REGIA_NOW", Some("2026-01-10T09:00:00+01:00".to_owned())).unwrap();
        let catalog = Catalog::new(Language::En);
        assert_eq!(
            expiry_warning("2026-01-11T09:00:00+01:00", &now, &catalog),
            None
        );
        assert_eq!(
            expiry_warning("2026-01-10T11:30:00Z", &now, &catalog).as_deref(),
            Some("token expires in 3 h 30 min (on 10/01 12:30): run Codex to renew it")
        );
        assert_eq!(
            expiry_warning("2026-01-10T07:00:00Z", &now, &catalog).as_deref(),
            Some("token expired on 10/01 08:00: run Codex to renew it")
        );
    }

    /// A dossier's warning keeps a worker branch's task, null or not, only on such a warning, and drops an empty detail.
    #[test]
    fn a_warning_of_git_has_the_prototype_s_keys() {
        let plain = Warning {
            project: Some("alpha".into()),
            folder: "/fake/alpha".into(),
            problem: Problem::NoUpstream,
            branch: Some("main".into()),
            ahead: None,
            detail: Some(String::new()),
            repo: None,
            task: Some(4),
            never_pushed: None,
            expected: false,
            site: false,
        };
        let warning = dossier_warning(plain.clone());
        assert_eq!((warning.task, warning.detail), (None, None));
        let worker = dossier_warning(Warning {
            problem: Problem::BranchNotPushed,
            task: None,
            never_pushed: Some(false),
            ..plain
        });
        assert_eq!(worker.task, Some(None));
        assert_eq!(worker.problem, DossierProblem::BranchNotPushed);
    }
}
