//! The chronicler's ports on this machine (#493): the registry's active projects from the tracker, as the
//! prototype's chronicler reads them, and the budget's gate of the precheck, as its `budget_cronista` asks it.
//! The moviola's reads are composed where its links are, in `regia-runtime`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use regia_agents::{Platform, ProbeConsent, Settings};
use regia_core::{Registry, Status, Tracker, TrackerBinding, TrackerConfigV1, project_entry};
use regia_github::GhTracker;
use regia_identity::{config_dir, prototype_env_var, state_dir};
use regia_store::WallTime;
use serde_json::{Value, json};

use super::chronicler::{ActiveProjects, BudgetGate};
use super::words::format as words;
use crate::precheck::v1::format as precheck_words;
use crate::precheck::{Sources, automatic_gate, live_sources_in};

/// The seconds the budget's reads may take: the precheck's own deadline for a tick.
const BUDGET_DEADLINE_S: f64 = 120.0;

/// The prototype's dossier, while it exists: a second place for `tracker.json`.
fn dossier_dir() -> Option<PathBuf> {
    std::env::var_os(prototype_env_var("HOME"))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// The active projects among the open issues of `tracker`: the Objectives whose status, their own or the one their
/// registry names, is neither done nor discarded, by id, with their folder. An option the configuration does not
/// bind is no status, so such an Objective is active.
///
/// # Errors
///
/// When the tracker does not answer, or an issue or a registry does not read.
pub fn active_projects(
    tracker: &impl Tracker,
    binding: &TrackerBinding,
    owner: &str,
) -> Result<BTreeMap<String, Option<String>>, String> {
    let mut projects = BTreeMap::new();
    for mut issue in tracker.open_issues().map_err(|error| error.to_string())? {
        let body = std::mem::take(&mut issue.body);
        let option = issue.status_option_id.take();
        let number = issue.number;
        let mut task = binding.resolve(issue).map_err(|error| error.to_string())?;
        if !task.objective {
            continue;
        }
        task.status = binding.status(number, option.as_deref()).ok().flatten();
        let entry = project_entry(&task, &Registry::parse(&body), owner)
            .map_err(|error| error.to_string())?;
        let text = |key: &str| entry.get(key).and_then(Value::as_str).map(str::to_owned);
        let closed = text("status")
            .and_then(|status| Status::parse(&status))
            .is_some_and(|status| matches!(status, Status::Done | Status::Discarded));
        if let (false, Some(id)) = (closed, text("id")) {
            projects.insert(id, text("folder"));
        }
    }
    Ok(projects)
}

/// The active projects of the registry in the tracker the configuration names ([`active_projects`]).
#[derive(Debug, Clone, Default)]
pub struct TrackerProjects {
    /// The state folder whose `tracker.json` is read, when a run names one: a shadow run's copy.
    pub folder: Option<PathBuf>,
}

impl ActiveProjects for TrackerProjects {
    fn active(&self) -> Result<BTreeMap<String, Option<String>>, String> {
        let state = self.folder.clone().or_else(state_dir);
        let config = TrackerConfigV1::load(
            state.as_deref(),
            dossier_dir().as_deref(),
            config_dir().as_deref(),
        )
        .map_err(|error| crate::detected(&error))?;
        let binding = TrackerBinding::new(&config).map_err(|error| crate::detected(&error))?;
        active_projects(&GhTracker::new(&config), &binding, &config.owner)
    }
}

/// The precheck's gate on Claude's budget, with the policy's threshold of automatic work ([`automatic_gate`]):
/// open with the probes refused or never reading Claude, and then nothing else is read; else the cache of the probes
/// decides. A read that fails closes it, with the reason in the detail, as the prototype's `budget_cronista` gives
/// for an exception.
#[derive(Debug, Clone, Default)]
pub struct PrecheckBudget {
    /// The state folder, when a run names one: a shadow run's copy.
    pub folder: Option<PathBuf>,
    /// The clock of the reads, when a run fixes it.
    pub fixed: Option<WallTime>,
}

/// The consent in the user's settings, as the precheck reads it: none without a configuration folder.
fn probe_consent() -> Result<ProbeConsent, String> {
    let Some(dir) = config_dir() else {
        return Ok(ProbeConsent::Refused);
    };
    Settings::load(&dir)
        .map(|settings| settings.probe_consent())
        .map_err(|error| error.to_string())
}

impl BudgetGate for PrecheckBudget {
    fn check(&self, now: WallTime) -> (bool, Value) {
        let reading = || {
            let sources = live_sources_in(self.folder.as_deref(), BUDGET_DEADLINE_S, self.fixed)?;
            Ok((sources.policy().automatic_max_pct, sources.claude_usage()?))
        };
        probe_consent()
            .and_then(|consent| automatic_gate(consent, Platform::current(), reading, now))
            .unwrap_or_else(|reason| closed(&reason))
    }
}

/// A gate that could not read: closed, with no share of the window and the reason, cut as the precheck cuts it.
#[must_use]
pub fn closed(reason: &str) -> (bool, Value) {
    let budget = &precheck_words().budget;
    let reason: String = words()
        .reasons
        .budget_unreadable
        .replace("{reason}", reason)
        .chars()
        .take(budget.reason_length)
        .collect();
    (
        false,
        json!({budget.pct.as_str(): null, budget.reason.as_str(): reason}),
    )
}
