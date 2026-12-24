//! The levers of the settings (R01 of the dossier's inventory; F031, F025 and F026 in the app) and the agents'
//! principal service. The webview sends a project's id, numbers, switches and a closed choice of
//! expiry; never a path, a key of a file or a command.
//!
//! - `get_levers`: the agents' services and who does what under the principal, and under each other one; the budget
//!   policy in use with its local override; the quota as the usage probes read it, with the consent of the agents'
//!   settings (none without it: no network call, and the view says so). The sidebar's quota reads it too.
//! - `get_project_levers`, `set_project_levers`: each project's wip and priority, and their change with the CLI's
//!   sequence of `project set` (`regia-runtime`'s `levers`, proved equal to the CLI by `levers_cross`).
//! - `set_budget_levers`: the local override that `policy set` and `policy reset` write, in the same format.
//! - The principal is a field of `set_settings`, the one sensitive field of this version (threat model §3.8): before
//!   it changes, [`change_principal`] asks the system's confirmation with a summary the core computes from its own
//!   reading, never from the webview's arguments, and without a «yes» nothing is written. The levers of projects and
//!   budget are reversible and ask nothing.

use std::path::Path;
use std::sync::Arc;

use regia_core::{Lever, LeverValue, LocalStatus, Origin, Policy};
use regia_i18n::{Arg, Catalog};
use regia_runtime::agents::{Jobs, PrincipalError, candidates, jobs, jobs_with, set_principal_in};
use regia_runtime::console::{AgentSettings, ProbeConsent, Reading, UsageStatus};
use regia_runtime::levers::{BudgetError, LeversSet, PolicySources, ProjectLevers, pair};
use regia_runtime::session::ServiceId;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::controller::Confirm;
use crate::ipc::BudgetView;
use crate::settings::Store;

/// The most an expiry's text takes: `12h`, `3d`, a day or an instant.
const UNTIL_BYTES: usize = 40;
/// The most a note takes, in bytes.
const NOTE_BYTES: usize = 1024;

/// A service of the agents, as the webview names it: a closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Service {
    Claude,
    Codex,
}

impl Service {
    pub fn of(id: ServiceId) -> Service {
        match id {
            ServiceId::Claude => Service::Claude,
            ServiceId::Codex => Service::Codex,
        }
    }

    pub fn id(self) -> ServiceId {
        match self {
            Service::Claude => ServiceId::Claude,
            Service::Codex => ServiceId::Codex,
        }
    }
}

/// Who does what, as `agents show` answers for the roles the settings name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct JobsView {
    pub orchestrator: Service,
    pub writing: Service,
    pub code: Service,
    pub review: Service,
    /// One service enabled: the review runs on the writer's, in a clean context.
    pub review_degraded: bool,
    /// Where the review goes past its deadline: the only role with a fallback.
    pub review_fallback: Option<Service>,
    pub review_deadline_minutes: Option<u32>,
}

impl JobsView {
    fn of(jobs: &Jobs) -> JobsView {
        JobsView {
            orchestrator: Service::of(jobs.orchestrator),
            writing: Service::of(jobs.writing),
            code: Service::of(jobs.code),
            review: Service::of(jobs.review),
            review_degraded: jobs.review_degraded,
            review_fallback: jobs.review_fallback.map(Service::of),
            review_deadline_minutes: jobs.review_deadline_minutes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ServiceRowView {
    pub service: Service,
    /// Enabled in the agents' settings: only these can be the principal.
    pub enabled: bool,
}

/// What another principal would give.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CandidateView {
    pub service: Service,
    pub jobs: JobsView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ServicesView {
    pub principal: Service,
    pub services: Vec<ServiceRowView>,
    /// Who does what now; none when the settings do not read.
    pub jobs: Option<JobsView>,
    /// Each other enabled service, and what it would give as the principal.
    pub candidates: Vec<CandidateView>,
    /// The agents' settings do not read: nothing can change until the owner fixes them.
    pub error: Option<String>,
}

/// Where the policy's values come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum PolicySource {
    File,
    Default,
    FileLocal,
    DefaultLocal,
}

/// The local override, as it was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum OverrideState {
    Active,
    Expired,
    Unreadable,
    Ignored,
}

/// A value of the policy that the override changes, by the contract's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum BudgetLever {
    AutomaticMaxPct,
    BackfillMaxPct,
    OpenPerProject,
    NewPerWeek,
    ProposalCaps,
    Backfill,
}

impl BudgetLever {
    fn of(lever: Lever) -> BudgetLever {
        match lever {
            Lever::AutomaticMaxPct => BudgetLever::AutomaticMaxPct,
            Lever::BackfillMaxPct => BudgetLever::BackfillMaxPct,
            Lever::OpenPerProject => BudgetLever::OpenPerProject,
            Lever::NewPerWeek => BudgetLever::NewPerWeek,
            Lever::ProposalCaps => BudgetLever::ProposalCaps,
            Lever::Backfill => BudgetLever::Backfill,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OverrideView {
    pub state: OverrideState,
    /// When it ends, as an instant in UTC that the view shows in this computer's time; none when it does not end.
    pub until: Option<String>,
    pub note: Option<String>,
    /// The values it changes.
    pub levers: Vec<BudgetLever>,
    /// Why it does not apply, when it does not.
    pub reason: Option<String>,
}

/// The budget policy in use: `policy show`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PolicyView {
    /// Above this share of Claude's 5-hour window no automatic work starts, whatever the principal.
    pub automatic_max_pct: f64,
    pub backfill_max_pct: f64,
    pub open_per_project: u64,
    pub new_per_week: u64,
    pub proposal_caps: bool,
    pub backfill: bool,
    /// Only the dossier's file sets it.
    pub drain: bool,
    pub source: PolicySource,
    /// The policy file did not read: the product's defaults apply.
    pub reason: Option<String>,
    pub local: Option<OverrideView>,
}

impl PolicyView {
    fn of(policy: &Policy) -> PolicyView {
        let local = policy.local.as_ref().map(|local| OverrideView {
            state: match local.status {
                LocalStatus::Active => OverrideState::Active,
                LocalStatus::Expired => OverrideState::Expired,
                LocalStatus::Unreadable => OverrideState::Unreadable,
                LocalStatus::Ignored => OverrideState::Ignored,
            },
            until: local
                .until
                .as_ref()
                .and_then(serde_json::Value::as_str)
                .and_then(|until| regia_core::policy::instant(until, &chrono::Local))
                .map(|at| {
                    at.with_timezone(&chrono::Utc)
                        .format("%Y-%m-%dT%H:%M:%SZ")
                        .to_string()
                }),
            note: local
                .note
                .as_ref()
                .and_then(serde_json::Value::as_str)
                .filter(|note| !note.is_empty())
                .map(str::to_owned),
            levers: local
                .values
                .as_ref()
                .map(|values| {
                    values
                        .iter()
                        .map(|(lever, _)| BudgetLever::of(lever))
                        .collect()
                })
                .unwrap_or_default(),
            reason: local.reason.clone(),
        });
        PolicyView {
            automatic_max_pct: policy.automatic_max_pct,
            backfill_max_pct: policy.backfill_max_pct,
            open_per_project: policy.open_per_project,
            new_per_week: policy.new_per_week,
            proposal_caps: policy.proposal_caps,
            backfill: policy.backfill,
            drain: policy.drain,
            source: match (policy.origin, policy.with_local) {
                (Origin::File, false) => PolicySource::File,
                (Origin::File, true) => PolicySource::FileLocal,
                (Origin::Default, false) => PolicySource::Default,
                (Origin::Default, true) => PolicySource::DefaultLocal,
            },
            reason: policy.reason.clone(),
            local,
        }
    }
}

/// What `get_levers` answers.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LeversView {
    pub services: ServicesView,
    pub policy: Option<PolicyView>,
    pub policy_error: Option<String>,
    /// The quota, as the console has it: `probe_off` for each service without the consent.
    pub budget: BudgetView,
    /// The owner said yes to the usage probes in the agents' settings.
    pub consent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ProjectLeversView {
    pub project: String,
    pub objective: u64,
    pub wip: Option<i64>,
    pub priority: Option<i64>,
}

impl ProjectLeversView {
    fn of(levers: &ProjectLevers) -> ProjectLeversView {
        ProjectLeversView {
            project: levers.project.clone(),
            objective: levers.objective,
            wip: levers.wip,
            priority: levers.priority,
        }
    }
}

/// What `set_project_levers` did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ProjectLeversSetView {
    pub levers: ProjectLeversView,
    pub written: bool,
    /// Each lever that changed, as the Objective's comment says it.
    pub changed: Vec<String>,
    pub comment: Option<u64>,
    /// The body is written, but the comment was not: why.
    pub warning: Option<String>,
}

/// How long a change of the budget's levers lasts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Expiry {
    /// The expiry in use, as `policy set` without `--until`.
    #[default]
    Keep,
    /// No expiry: `policy reset`, then `policy set` of every value in use.
    Never,
    /// Until `until`: `12h`, `3d`, a day or an instant, as `--until` takes it.
    Until,
}

/// What `set_budget_levers` takes: the values to change, their expiry and note; or the override's removal.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BudgetChange {
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub automatic_max_pct: Option<f64>,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub backfill_max_pct: Option<f64>,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub open_per_project: Option<u32>,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub new_per_week: Option<u32>,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub proposal_caps: Option<bool>,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub backfill: Option<bool>,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub expiry: Option<Expiry>,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub until: Option<String>,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub note: Option<String>,
    /// `policy reset`: no value may come with it.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub reset: Option<bool>,
}

impl BudgetChange {
    /// The values as `policy set` takes them, in the policy's order.
    fn pairs(&self) -> Vec<String> {
        let values = [
            (
                Lever::AutomaticMaxPct,
                self.automatic_max_pct.map(LeverValue::Pct),
            ),
            (
                Lever::BackfillMaxPct,
                self.backfill_max_pct.map(LeverValue::Pct),
            ),
            (
                Lever::OpenPerProject,
                self.open_per_project
                    .map(|n| LeverValue::Count(u64::from(n))),
            ),
            (
                Lever::NewPerWeek,
                self.new_per_week.map(|n| LeverValue::Count(u64::from(n))),
            ),
            (
                Lever::ProposalCaps,
                self.proposal_caps.map(LeverValue::Switch),
            ),
            (Lever::Backfill, self.backfill.map(LeverValue::Switch)),
        ];
        values
            .into_iter()
            .filter_map(|(lever, value)| value.map(|value| pair(lever, value)))
            .collect()
    }
}

/// Where the levers are read and written: this machine's, a smoke run's, a test's.
pub trait LeversSource: Send + Sync {
    /// The policy's sources: the dossier's file, the state folder and the clock.
    fn policy(&self) -> Result<PolicySources<chrono::Local>, String>;
    /// The quota with `consent`: without it, nothing is read and nothing is asked.
    fn budget(&self, consent: ProbeConsent) -> Result<Reading, String>;
    fn projects(&self) -> Result<Vec<ProjectLevers>, String>;
    fn set_project(
        &self,
        project: &str,
        wip: Option<u32>,
        priority: Option<u32>,
        catalog: &Catalog,
    ) -> Result<LeversSet, String>;
}

/// This machine's: its dossier, its state folder and clock, its usage probes, its tracker.
#[cfg(not(any(test, feature = "smoke")))]
pub struct MachineLevers;

#[cfg(not(any(test, feature = "smoke")))]
impl LeversSource for MachineLevers {
    fn policy(&self) -> Result<PolicySources<chrono::Local>, String> {
        PolicySources::of_this_machine()
    }

    fn budget(&self, consent: ProbeConsent) -> Result<Reading, String> {
        if consent == ProbeConsent::Refused {
            return Ok(regia_runtime::console::budget_refused());
        }
        let folder = regia_runtime::console::state_folder()?;
        let store =
            regia_runtime::console::Store::at(&folder).map_err(|error| error.to_string())?;
        regia_runtime::console::budget(&store, consent)
    }

    fn projects(&self) -> Result<Vec<ProjectLevers>, String> {
        regia_runtime::levers::project_levers().map_err(|error| error.to_string())
    }

    fn set_project(
        &self,
        project: &str,
        wip: Option<u32>,
        priority: Option<u32>,
        catalog: &Catalog,
    ) -> Result<LeversSet, String> {
        regia_runtime::levers::set_levers(project, wip, priority, catalog)
            .map_err(|error| error.to_string())
    }
}

/// A smoke run's, and the tests': the policy on a folder of their own, when they have one, with the product's
/// defaults; no probe, no tracker.
#[cfg(any(test, feature = "smoke"))]
pub struct UnwiredLevers {
    pub folder: Option<std::path::PathBuf>,
}

#[cfg(any(test, feature = "smoke"))]
impl LeversSource for UnwiredLevers {
    fn policy(&self) -> Result<PolicySources<chrono::Local>, String> {
        let folder = self
            .folder
            .clone()
            .ok_or("this run has no folder for the policy")?;
        Ok(PolicySources {
            file: None,
            folder,
            now: chrono::Utc::now(),
            zone: chrono::Local,
        })
    }

    fn budget(&self, _consent: ProbeConsent) -> Result<Reading, String> {
        Ok(regia_runtime::console::budget_refused())
    }

    fn projects(&self) -> Result<Vec<ProjectLevers>, String> {
        Ok(Vec::new())
    }

    fn set_project(
        &self,
        _project: &str,
        _wip: Option<u32>,
        _priority: Option<u32>,
        _catalog: &Catalog,
    ) -> Result<LeversSet, String> {
        Err("this run reads no tracker".to_owned())
    }
}

/// The levers, managed by Tauri.
pub struct Levers {
    source: Arc<dyn LeversSource>,
}

impl Levers {
    pub fn new(source: Arc<dyn LeversSource>) -> Levers {
        Levers { source }
    }

    /// The agents' settings of the settings' folder: the folder the CLI reads them from, on this machine.
    fn agent_settings(dir: Option<&Path>) -> Result<AgentSettings, String> {
        match dir {
            Some(dir) => AgentSettings::load(dir).map_err(|error| error.to_string()),
            None => Ok(AgentSettings::default()),
        }
    }

    fn services(settings: &Result<AgentSettings, String>) -> ServicesView {
        let all = ServiceId::ALL;
        let Ok(settings) = settings else {
            return ServicesView {
                principal: Service::Claude,
                services: all
                    .iter()
                    .map(|id| ServiceRowView {
                        service: Service::of(*id),
                        enabled: false,
                    })
                    .collect(),
                jobs: None,
                candidates: Vec::new(),
                error: settings.as_ref().err().cloned(),
            };
        };
        let enabled = candidates(settings);
        let now = jobs(settings);
        let principal = now
            .as_ref()
            .map_or(ServiceId::Claude, |jobs| jobs.principal);
        ServicesView {
            principal: Service::of(principal),
            services: all
                .iter()
                .map(|id| ServiceRowView {
                    service: Service::of(*id),
                    enabled: enabled.contains(id),
                })
                .collect(),
            jobs: now.as_ref().ok().map(JobsView::of),
            candidates: enabled
                .iter()
                .filter(|id| **id != principal)
                .filter_map(|id| {
                    jobs_with(settings, *id).ok().map(|jobs| CandidateView {
                        service: Service::of(*id),
                        jobs: JobsView::of(&jobs),
                    })
                })
                .collect(),
            error: now.err(),
        }
    }

    /// `get_levers` for the agents' settings of `dir`.
    pub fn view(&self, dir: Option<&Path>) -> LeversView {
        let settings = Levers::agent_settings(dir);
        let consent = settings
            .as_ref()
            .map_or(ProbeConsent::Refused, AgentSettings::probe_consent);
        let (policy, policy_error) = match self.source.policy() {
            Ok(sources) => (Some(PolicyView::of(&sources.policy())), None),
            Err(error) => (None, Some(error)),
        };
        LeversView {
            services: Levers::services(&settings),
            policy,
            policy_error,
            budget: crate::console::budget_view(Some(self.source.budget(consent))),
            consent: consent == ProbeConsent::Granted,
        }
    }

    pub fn projects(&self) -> Result<Vec<ProjectLeversView>, String> {
        Ok(self
            .source
            .projects()?
            .iter()
            .map(ProjectLeversView::of)
            .collect())
    }

    pub fn set_project(
        &self,
        project: &str,
        wip: Option<u32>,
        priority: Option<u32>,
        catalog: &Catalog,
    ) -> Result<ProjectLeversSetView, String> {
        let set = self.source.set_project(project, wip, priority, catalog)?;
        Ok(ProjectLeversSetView {
            levers: ProjectLeversView::of(&set.levers),
            written: set.written,
            changed: set.changed,
            comment: set.comment,
            warning: set.warning,
        })
    }

    /// `set_budget_levers`: checked first, then `policy set`, the expiry dropped, or `policy reset`. A new expiry
    /// alone holds over an override in use: its values and its note stay as they are, and only the end changes, as
    /// `policy set` of a value in use with `--until` writes it.
    pub fn set_budget(&self, change: &BudgetChange) -> Result<PolicyView, String> {
        let pairs = change.pairs();
        let until = change.until.as_deref().filter(|until| !until.is_empty());
        let note = change.note.as_deref().filter(|note| !note.is_empty());
        if until.is_some_and(|until| until.len() > UNTIL_BYTES) {
            return Err(format!("an expiry is at most {UNTIL_BYTES} bytes"));
        }
        if note.is_some_and(|note| note.len() > NOTE_BYTES) {
            return Err(format!("a note is at most {NOTE_BYTES} bytes"));
        }
        let sources = self.source.policy()?;
        let refused = |error: BudgetError| error.to_string();
        if change.reset == Some(true) {
            if !pairs.is_empty() || until.is_some() || note.is_some() || change.expiry.is_some() {
                return Err("a reset takes no value".to_owned());
            }
            let (_, policy) = sources.reset().map_err(refused)?;
            return Ok(PolicyView::of(&policy));
        }
        // Only an override that holds now has values to keep: one that ended, or that does not apply, is none.
        let in_use = sources.policy().local.is_some_and(|local| {
            local.status == LocalStatus::Active
                && local
                    .values
                    .as_ref()
                    .is_some_and(|values| !values.is_empty())
        });
        let policy = match (change.expiry.unwrap_or_default(), until) {
            (Expiry::Keep, None) if !pairs.is_empty() => sources.set(&pairs, None, note),
            (Expiry::Until, Some(until)) if !pairs.is_empty() || in_use => {
                sources.set(&pairs, Some(until), note)
            }
            (Expiry::Never, None) => sources.set_without_expiry(&pairs, note),
            (Expiry::Until, None) => return Err("an expiry needs its end".to_owned()),
            (Expiry::Keep | Expiry::Never, Some(_)) => {
                return Err("an end comes only with an expiry".to_owned());
            }
            _ => return Err("nothing to set: give a value".to_owned()),
        }
        .map_err(refused)?;
        Ok(PolicyView::of(&policy))
    }
}

/// `id` of `catalog` with text arguments.
fn say(catalog: &Catalog, id: &str, values: &[(&str, &str)]) -> String {
    let args: Vec<(&str, Arg<'_>)> = values
        .iter()
        .map(|(name, value)| (*name, Arg::Text(value)))
        .collect();
    catalog.message_args(id, &args)
}

/// The lines of the native confirmation of a new principal, from the core's own reading: who does what after, the
/// review's fallback, the new principal's quota, the threshold of automatic work, and what happens to agents at work.
fn principal_summary(
    before: &Jobs,
    after: &Jobs,
    reading: &Result<Reading, String>,
    threshold: f64,
    catalog: &Catalog,
) -> String {
    let name = |id: ServiceId| id.id().to_owned();
    let new = after.principal;
    let mut lines = vec![say(
        catalog,
        "settings-principal-confirm-lead",
        &[("service", &name(new)), ("before", &name(before.principal))],
    )];
    lines.push(say(
        catalog,
        "settings-principal-confirm-jobs",
        &[
            ("orchestrator", &name(after.orchestrator)),
            ("writing", &name(after.writing)),
            ("code", &name(after.code)),
            ("review", &name(after.review)),
        ],
    ));
    if after.review_degraded {
        lines.push(catalog.message_with(
            "settings-principal-confirm-degraded",
            "service",
            &name(after.review),
        ));
    }
    if let Some(fallback) = after.review_fallback {
        let minutes = after
            .review_deadline_minutes
            .map_or_else(String::new, |minutes| minutes.to_string());
        let id = if before.review_fallback == Some(fallback) {
            "settings-principal-confirm-fallback"
        } else {
            "settings-principal-confirm-fallback-changed"
        };
        let was = before.review_fallback.map_or_else(String::new, name);
        lines.push(say(
            catalog,
            id,
            &[
                ("fallback", &name(fallback)),
                ("minutes", &minutes),
                ("before", &was),
            ],
        ));
    }
    let usage = reading
        .as_ref()
        .ok()
        .and_then(|reading| {
            reading
                .providers
                .iter()
                .find(|(id, _)| id.as_str() == new.id())
        })
        .map(|(_, usage)| usage);
    let quota = match usage {
        Some(usage) if usage.status == UsageStatus::ProbeOff => catalog.message_with(
            "settings-principal-confirm-quota-off",
            "service",
            &name(new),
        ),
        Some(usage) => match usage
            .windows
            .iter()
            .find(|(window, _)| window.as_str() == "5h")
            .and_then(|(_, window)| window.used_pct())
        {
            Some(used) => say(
                catalog,
                "settings-principal-confirm-quota",
                &[
                    ("service", &name(new)),
                    ("used", &format!("{}", used.round())),
                ],
            ),
            None => catalog.message_with(
                "settings-principal-confirm-quota-unknown",
                "service",
                &name(new),
            ),
        },
        None => catalog.message_with(
            "settings-principal-confirm-quota-unknown",
            "service",
            &name(new),
        ),
    };
    lines.push(quota);
    lines.push(catalog.message_with(
        "settings-principal-confirm-threshold",
        "pct",
        &format!("{threshold}"),
    ));
    lines.push(catalog.message_with(
        "settings-principal-confirm-agents",
        "before",
        &name(before.principal),
    ));
    lines.push(String::new());
    lines.push(catalog.message("settings-principal-confirm-question"));
    lines.join("\n")
}

/// The principal `service` in the agents' settings of `dir`, after the system's «yes» to the core's summary. Without
/// it, nothing is written. The file is read again when it is written, so a change between the question and the answer
/// is not lost.
///
/// # Errors
///
/// No folder, settings that do not read, a principal the policy refuses, the confirmation declined, a failed write.
pub fn change_principal(
    dir: Option<&Path>,
    service: Service,
    confirm: &dyn Confirm,
    catalog: &Catalog,
    levers: &Levers,
) -> Result<(), String> {
    let dir = dir.ok_or_else(|| PrincipalError::NoFolder.to_string())?;
    let settings = Levers::agent_settings(Some(dir))
        .map_err(|error| PrincipalError::Unreadable(error).to_string())?;
    let before = jobs(&settings)?;
    if before.principal == service.id() {
        return Ok(());
    }
    let after = jobs_with(&settings, service.id())?;
    let reading = levers.source.budget(settings.probe_consent());
    let threshold = levers
        .source
        .policy()
        .map_or_else(|_| Policy::defaults(), |sources| sources.policy())
        .automatic_max_pct;
    let summary = principal_summary(&before, &after, &reading, threshold, catalog);
    if !confirm.confirm(
        &catalog.message("settings-principal-confirm-title"),
        &summary,
    ) {
        return Err(catalog.message("settings-principal-declined"));
    }
    set_principal_in(dir, service.id())
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// A project's id as the webview sends it: lowercase letters, digits and dashes, at most 64.
fn checked_project(project: &str) -> Result<&str, String> {
    let fits = !project.is_empty()
        && project.len() <= 64
        && project
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    fits.then_some(project)
        .ok_or_else(|| "not a project's id".to_owned())
}

/// The services, the policy and the quota. Off the main thread: the quota may ask the providers, with the consent.
#[tauri::command(async)]
pub fn get_levers(
    levers: State<'_, Levers>,
    store: State<'_, Store>,
) -> Result<LeversView, String> {
    Ok(levers.view(store.dir()))
}

/// Each project's wip and priority, from the registries of their Objectives. Off the main thread: the tracker.
#[tauri::command(async)]
pub fn get_project_levers(levers: State<'_, Levers>) -> Result<Vec<ProjectLeversView>, String> {
    levers.projects()
}

/// The wip and the priority of `project_id`, as `project set` writes them, the Objective's comment included.
#[tauri::command(async, rename_all = "snake_case")]
pub fn set_project_levers(
    levers: State<'_, Levers>,
    store: State<'_, Store>,
    project_id: String,
    wip: Option<u32>,
    priority: Option<u32>,
) -> Result<ProjectLeversSetView, String> {
    let project = checked_project(&project_id)?;
    levers.set_project(project, wip, priority, &Catalog::new(store.load().speaks()))
}

/// The budget's levers: the local override of `policy set`, or its removal.
#[tauri::command(async)]
pub fn set_budget_levers(
    levers: State<'_, Levers>,
    change: BudgetChange,
) -> Result<PolicyView, String> {
    levers.set_budget(&change)
}

#[cfg(test)]
pub mod tests;
