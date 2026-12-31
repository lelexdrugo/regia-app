//! The types the webview receives, and only those. They are the app's own view of the core, not the CLI's
//! JSON: every key is always present, with `null` for "none", so the TypeScript that `ts-rs` generates
//! from them says exactly what arrives. Their names repeat the CLI contract's where one exists.

use std::collections::BTreeMap;

use regia_core::checks::Unchecked;
use regia_core::{
    Brief, BriefTask, Finding, LinkTarget, Status, check_link, normalize, normalize_title,
};
use regia_runtime::MachineSections;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What the webview needs before it draws anything: the threat model's `get_app_info` (§3.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AppInfo {
    pub product_name: String,
    pub version: String,
    /// A language tag of the catalog, such as `en` or `it`.
    pub language: String,
    /// The operating system, as Rust names it: `windows`, `macos`, `linux`.
    pub os: String,
    /// True only in a test build that reports what it rendered (`smoke` feature).
    pub smoke: bool,
    /// The host app of the sessions is on this machine (#478): its sessions and its setting are offered.
    pub host: bool,
    /// This machine has a tracker's configuration, readable or not (#483): without one the app opens the guided setup.
    pub configured: bool,
    /// Where gh is downloaded, for the setup of a machine without it (#820).
    pub gh_url: String,
}

/// What a check for updates found (`check_for_update`, #812, #834). The webview hears no URL, no manifest and no
/// package: only whether a newer version is ready, and which.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
// A smoke build answers `Unavailable` only: it proves the webview without the network.
#[cfg_attr(feature = "smoke", allow(dead_code))]
pub enum UpdateCheck {
    /// No release newer than this build.
    UpToDate,
    /// A newer release is downloaded and waits for «Restart to update» (`install_update`).
    Ready { version: String },
    /// A round was running already: the check at start, or an earlier click.
    Busy,
    /// This build has no update key, as a development or smoke build.
    Unavailable,
    /// The check or the install did not happen, in the core's words.
    Failed { reason: String },
}

/// The contract's status ids, as the core names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum StatusView {
    Inbox,
    Proposal,
    Approved,
    InProgress,
    Decision,
    Done,
    Discarded,
}

impl From<Status> for StatusView {
    fn from(status: Status) -> Self {
        match status {
            Status::Inbox => StatusView::Inbox,
            Status::Proposal => StatusView::Proposal,
            Status::Approved => StatusView::Approved,
            Status::InProgress => StatusView::InProgress,
            Status::Decision => StatusView::Decision,
            Status::Done => StatusView::Done,
            Status::Discarded => StatusView::Discarded,
        }
    }
}

/// A task as the queue shows it, with the measures and the due date the core computed: the view orders nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TaskView {
    pub number: u64,
    pub title: String,
    pub status: Option<StatusView>,
    /// The project's id, from its label: `null` without one, or with an empty one.
    pub project: Option<String>,
    /// The graph's measures, on the sections it orders; `null` in a cycle and in `in_progress`.
    pub unblocks: Option<u64>,
    pub unblocks_total: Option<u64>,
    pub chain: Option<u64>,
    pub cycle: bool,
    /// The due date the spec declares, `YYYY-MM-DD`, when the core could read one.
    pub due: Option<String>,
    pub due_soon: bool,
    pub overdue: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct GraphView {
    pub cycles: Vec<Vec<u64>>,
    pub truncated: Vec<u64>,
}

/// A due date the core could not read, as it was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct IgnoredDueView {
    pub number: u64,
    pub value: String,
}

/// The brief's sections in the core's order, its warnings, and the sections this build does not read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BriefView {
    pub waiting_on_owner: Vec<TaskView>,
    /// The tasks of `waiting_on_owner` that need a working session with the owner, in the same order.
    pub session: Vec<TaskView>,
    pub ready: Vec<TaskView>,
    pub in_progress: Vec<TaskView>,
    pub graph: Option<GraphView>,
    pub due_ignored: Vec<IgnoredDueView>,
    pub controller: Option<ControllerView>,
    /// Empty from `get_brief`, which reads the queue only: `get_machine_sections` brings it (#450).
    pub dossier: Vec<DossierView>,
    /// Keyed by project. Empty from `get_brief`, as `dossier`.
    pub outside_tracker: BTreeMap<String, OutsideTrackerView>,
    /// The sections of the contract this build does not produce: the view says so, instead of an all-clear.
    pub not_ported: Vec<String>,
    /// The decisions taken in the app today, from the decisions' journal (#477): what was chosen, and what was written;
    /// and the deferrals that still hold their tasks (#968).
    pub done_today: Vec<DoneView>,
}

/// The brief's second phase (#450, round 2), `get_machine_sections`: the sections of this machine that take the long
/// reads, the dossiers' git and the checks, read after the queue that `get_brief` gave, and what the checks could not
/// look at (#932), in the core's own type: with every check run it is empty, and the view says nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct MachineSectionsView {
    pub dossier: Vec<DossierView>,
    /// Keyed by project.
    pub outside_tracker: BTreeMap<String, OutsideTrackerView>,
    /// By cause, one entry each: `outside_tracker` may lack what the checks would have found there.
    pub unchecked: Vec<Unchecked>,
}

pub use sections::*;

/// The three sections the brief reads from this machine, in the contract's shape (`brief.toml` of the facade): the
/// core reads them (#450, F15), and the view keeps only the fields it shows. The console builds the controller's and
/// the dossiers' too, from the same sources (#481).
mod sections {
    use serde::Serialize;

    /// What the controller left for the owner. `last_round` says how old it is: a warning of a controller
    /// stopped for days does not read as current.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ControllerView {
        pub last_round: Option<String>,
        pub stale: bool,
        pub budget: Option<ControllerBudgetView>,
        pub to_open: Vec<ControllerToOpenView>,
        pub held_by_previous: Vec<ControllerHeldView>,
        pub to_resume: Vec<ControllerToResumeView>,
    }

    /// The budget nobody could read for `rounds` rounds: nothing starts by itself until it is read.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ControllerBudgetView {
        pub rounds: u64,
        pub since: Option<String>,
        pub reason: Option<String>,
    }

    /// An operation of today the controller could not open by itself.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ControllerToOpenView {
        pub name: String,
        pub folder: Option<String>,
        pub prompt: Option<String>,
        pub reason: Option<String>,
    }

    /// A scheduled chat of today, the dailies', that did not open because the one before is still open (#932). The day is
    /// spent: closing that one does not open today's.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ControllerHeldView {
        pub name: String,
        /// When the one before opened, as the controller wrote it.
        pub open_since: Option<String>,
    }

    /// A stopped session the controller will not resume by itself. The contract's command for a worker's tab is
    /// left out: the app's sources do not name that tool (regia-agents keeps it), and `how` says what to do.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ControllerToResumeView {
        pub project: Option<String>,
        pub session: Option<String>,
        pub resumes: Option<String>,
        pub how: Option<String>,
        pub reason: Option<String>,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct DossierView {
        pub project: String,
        pub folder: String,
        pub problem: DossierProblem,
        pub branch: Option<String>,
        pub ahead: Option<u64>,
        pub detail: Option<String>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum DossierProblem {
        FolderMissing,
        NotARepo,
        NoRemote,
        NoUpstream,
        DetachedHead,
        GitFailed,
        NotPushed,
        /// A worker's branch with commits neither the remote nor the main branch has.
        BranchNotPushed,
        /// A product the registry names with no clone on this machine.
        ProductWithoutClone,
    }

    /// A project's commitments that seem to be outside the tracker: the first `items`, of `total`.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct OutsideTrackerView {
        pub total: u64,
        pub items: Vec<OutsideTrackerItemView>,
        pub more: u64,
    }

    /// A finding of `check`: `text` and `why` are prose of whoever wrote the check, not the catalog's.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct OutsideTrackerItemView {
        pub check: String,
        pub project: String,
        #[serde(rename = "where")]
        pub place: Option<String>,
        pub text: String,
        pub why: Option<String>,
    }
}

/// The console (#481, F38): the controller's state, what it did, and what it left for the owner.
mod console_views {
    use serde::{Deserialize, Serialize};

    use super::{ControllerView, DossierView};

    /// The controller as the console shows it: `get_controller_status`, and the head of every `get_console_feed`.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ControllerStatusView {
        pub state: ControllerStateView,
        /// A single round is running.
        pub round: bool,
        /// The controller was asked to stop and finishes its round: then it releases the lock.
        pub stopping: bool,
        /// What starts as soon as that round ends, asked for meanwhile: a stop or a pause calls it off (#958). `null`
        /// when nothing waits.
        pub waiting: Option<WaitingView>,
        /// When the owner consented to the workers' permission mode; `null` without a consent to the current one.
        pub consent_at: Option<String>,
        /// The workers' permission mode: each service and the flag it starts with.
        pub permissions: Vec<PermissionView>,
        /// The other controller whose lock stopped the last start.
        pub blocked_by: Option<String>,
        /// Why the controller stopped by itself, or what it could not write.
        pub error: Option<String>,
        /// Minutes between two rounds.
        pub minutes: u64,
        /// The agent of the controller at work, the one it started with: the settings may name another by now (#954).
        /// `null` when none is at work; a round asked for, or one that ends before a stop, is at work.
        pub agent: Option<AgentView>,
        /// The agent the settings give now, which the next start takes, one that waits included: `null` when the
        /// controller is on with it already, and when the settings do not read.
        pub next_agent: Option<AgentView>,
        /// The sessions to resume by hand that the owner let go (`release_session`, #992), by their ids: they stay in the
        /// list until the controller's next round, which stops waiting for them. Absent when there is none.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        pub released: Option<Vec<String>>,
    }

    /// A start that waits for the round under way: the controller's, turned on or resumed, or one round's.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum WaitingView {
        Controller,
        Round,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum ControllerStateView {
        Off,
        On,
        Paused,
        /// On, but another controller holds the lock: nothing runs here.
        Blocked,
        /// On, but it stopped with an error.
        Failed,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct PermissionView {
        pub service: String,
        pub flag: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct AgentView {
        pub service: String,
        pub model: Option<String>,
        pub effort: Option<String>,
    }

    /// What `set_controller_state` asks. Starting, resuming and a round ask the native confirmation first.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum ControllerAction {
        Start,
        Pause,
        Resume,
        Stop,
        Round,
    }

    /// A word of the controller's files: the format's English name of it, which the console says through its
    /// catalog, and the word as written, for the details. A word the format does not know has no name.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct WordView {
        pub name: Option<String>,
        pub word: String,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum RoundKind {
        Tick,
        Failed,
        Wakeup,
    }

    /// A line of the controller's log.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct RoundView {
        pub kind: RoundKind,
        pub t: Option<String>,
        pub round: Option<i64>,
        pub decision: Option<WordView>,
        pub precheck: Option<PrecheckView>,
        pub projects: Vec<ProjectRowView>,
        pub launched: Vec<LaunchView>,
        pub error: Option<String>,
        pub budget_alarm: bool,
        /// A round that failed, or whose precheck or launch did: the failures' badge counts it (N20).
        pub failure: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct PrecheckView {
        pub exit: Option<i64>,
        pub outcome: Option<WordView>,
        pub reason: Option<WordView>,
        pub error: Option<String>,
    }

    /// A project a round looked at, and what it did with it.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ProjectRowView {
        pub project: String,
        pub outcome: Option<WordView>,
        pub reason: Option<WordView>,
        pub action: Option<WordView>,
        pub error: Option<String>,
    }

    /// A step a round launched. The controller's log keeps the surface and the service under older names: the view
    /// says them as the rest of the contract does (D12, D13), the files stay as they are.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct LaunchView {
        pub project: Option<String>,
        /// How the step was started.
        pub surface: Option<String>,
        /// Who runs it.
        pub service: Option<String>,
        pub model: Option<String>,
        pub effort: Option<String>,
    }

    /// What the owner did to the controller, as the journal keeps it (#439/D14).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct JournalView {
        pub t: String,
        pub action: JournalAction,
        /// The action as the journal has it, when it is `other`: a word this version does not know (#961).
        #[serde(skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        pub action_word: Option<String>,
        pub outcome: JournalOutcome,
        /// The outcome as the journal has it, when it is `other`.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        pub outcome_word: Option<String>,
        pub detail: Option<String>,
        /// The consent was given with this action.
        pub consent: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum JournalAction {
        Start,
        Pause,
        Resume,
        Stop,
        Round,
        CancelRound,
        Quit,
        /// A stopped session the owner won't resume was let go (#992).
        ReleaseSession,
        /// Another version's, whose word goes with it.
        Other,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum JournalOutcome {
        Done,
        NotConfirmed,
        Blocked,
        NotNow,
        Cancelled,
        Failed,
        /// Another version's, whose word goes with it.
        Other,
    }

    /// A step of the controller's registry, with its service and its surface, named as in [`LaunchView`].
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct StepView {
        pub project: Option<String>,
        /// Who runs it.
        pub service: Option<String>,
        pub model: Option<String>,
        pub effort: Option<String>,
        /// How the step was started.
        pub surface: Option<String>,
        pub state: Option<WordView>,
        /// It ended: the registry keeps the steps of the last seven days too, and they are not at work (#932).
        pub finished: bool,
        pub started: Option<String>,
        pub updated: Option<String>,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct LockRowView {
        pub project: String,
        /// The controller's own lock.
        pub controller: bool,
        pub state: LockState,
        pub holder: Option<String>,
        pub expires_in_s: Option<i64>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum LockState {
        Free,
        Held,
        Expired,
        Busy,
        Unreadable,
    }

    /// The quota of each service: what is left and when it resets (N11). A probe the owner refused reads
    /// `probe_off`, and the console says «not measured».
    #[derive(Debug, Clone, PartialEq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct BudgetView {
        /// `false` until the first read ends.
        pub read: bool,
        pub generated: Option<String>,
        pub providers: Vec<ProviderBudgetView>,
        pub error: Option<String>,
    }

    #[derive(Debug, Clone, PartialEq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ProviderBudgetView {
        pub provider: String,
        pub status: UsageState,
        pub plan: Option<String>,
        pub reason: Option<String>,
        pub windows: Vec<WindowView>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum UsageState {
        Ok,
        Unknown,
        ProbeOff,
    }

    /// A window of a quota: the five-hour one or the seven-day one.
    #[derive(Debug, Clone, PartialEq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct WindowView {
        pub name: String,
        pub state: WindowState,
        pub used_pct: Option<f64>,
        pub remaining_pct: Option<f64>,
        /// When it resets, local time to the minute, and in how many seconds from the reading.
        pub reset: Option<String>,
        pub reset_in_s: Option<i64>,
        pub reason: Option<String>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum WindowState {
        Open,
        /// After its reset, until the first message: no reset yet.
        NotOpen,
        Unknown,
    }

    /// A project's card (N1): its dossier's state, from the same source as the brief's «Dossier da sistemare»,
    /// and what the last round did with it.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ProjectCardView {
        pub project: String,
        pub dossier: Vec<DossierView>,
        /// How many files the dossier has not committed; `null` when nobody counted them, so a dossier is in order only
        /// with a zero here and no warning.
        pub uncommitted: Option<u64>,
        pub last: Option<ProjectRowView>,
        pub last_t: Option<String>,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ProjectsView {
        /// `false` until the first read of the dossiers ends.
        pub read: bool,
        pub error: Option<String>,
        /// By project, in the order of their names: never by activity (N19).
        pub cards: Vec<ProjectCardView>,
    }

    /// `get_console_feed`: everything the console shows, read again at each call.
    #[derive(Debug, Clone, PartialEq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ConsoleFeedView {
        pub status: ControllerStatusView,
        /// The log's last rounds, oldest first: the order they ran in (N19).
        pub rounds: Vec<RoundView>,
        /// Older rounds exist: a larger cursor shows them.
        pub more: bool,
        /// The owner's actions, oldest first.
        pub journal: Vec<JournalView>,
        pub steps: Vec<StepView>,
        pub locks: Vec<LockRowView>,
        pub budget: BudgetView,
        /// What the controller left for the owner, in the brief's shape: the same warning, the same cause (#476/V11).
        pub warnings: Option<ControllerView>,
        pub projects: ProjectsView,
        /// The tracker's Project, when the configuration names one.
        pub project_url: Option<String>,
        /// The starts the check of the confirmed programs refused since the app started, the last of each program,
        /// in the programs' order: a caller that turned one into an absence (no remote, a fallback to another way
        /// of working) does not hide it.
        pub refused: Vec<RefusedView>,
    }

    /// A start the check refused: the program, what changed since the owner's yes, when (UTC), the path it would
    /// have started, and the confirmed one when that was another.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct RefusedView {
        pub program: String,
        pub change: crate::programs::ProgramChange,
        pub at: String,
        pub path: String,
        pub from: Option<String>,
    }
}

pub use console_views::*;

/// One line, capped, nothing hidden: titles and labels are written by people and by agents (threat model T19).
pub(crate) fn line(text: &str) -> String {
    normalize_title(text).text
}

/// An address, whole (#820): [`line`] would cut it at 200 characters, and a cut address passes the check and opens another
/// page. It is the one the check writes, which has nothing hidden; one that the core would not open is shown as it is, its
/// hidden characters made visible, and pressing it says why it does not open.
pub(crate) fn address(url: &str) -> String {
    match check_link(url) {
        LinkTarget::External { url, .. } => url,
        LinkTarget::Refused { .. } => normalize(url),
    }
}

fn task(entry: &BriefTask) -> TaskView {
    let metrics = entry.metrics;
    TaskView {
        number: entry.task.number,
        title: line(&entry.task.title),
        status: entry.task.status.map(StatusView::from),
        project: entry
            .task
            .project
            .as_deref()
            .filter(|project| !project.is_empty())
            .map(line),
        unblocks: metrics.and_then(|metrics| metrics.unblocks),
        unblocks_total: metrics.and_then(|metrics| metrics.unblocks_total),
        chain: metrics.and_then(|metrics| metrics.chain),
        cycle: metrics.is_some_and(|metrics| metrics.cycle),
        due: entry.due.due.map(|date| date.to_string()),
        due_soon: entry.due.due_soon,
        overdue: entry.due.overdue,
    }
}

fn tasks(section: &[BriefTask]) -> Vec<TaskView> {
    section.iter().map(task).collect()
}

impl From<&Brief> for BriefView {
    fn from(brief: &Brief) -> Self {
        BriefView {
            waiting_on_owner: tasks(&brief.waiting_on_owner),
            session: tasks(&brief.session),
            ready: tasks(&brief.ready),
            in_progress: tasks(&brief.in_progress),
            graph: brief.graph.as_ref().map(|graph| GraphView {
                cycles: graph.cycles.clone(),
                truncated: graph.truncated.clone(),
            }),
            due_ignored: brief
                .due_ignored
                .iter()
                .map(|ignored| IgnoredDueView {
                    number: ignored.number,
                    value: line(&ignored.value),
                })
                .collect(),
            controller: brief.controller.as_ref().map(controller),
            dossier: brief.dossier.iter().map(dossier).collect(),
            outside_tracker: outside(&brief.outside_tracker),
            not_ported: brief.not_ported.clone(),
            done_today: Vec::new(),
        }
    }
}

impl From<&MachineSections> for MachineSectionsView {
    fn from(sections: &MachineSections) -> Self {
        MachineSectionsView {
            dossier: sections.dossier.iter().map(dossier).collect(),
            outside_tracker: outside(&sections.outside_tracker),
            unchecked: sections.unchecked.clone(),
        }
    }
}

/// The section outside the tracker, project by project: each one's first findings, of its total.
fn outside(section: &regia_core::OutsideTracker) -> BTreeMap<String, OutsideTrackerView> {
    section
        .0
        .iter()
        .map(|(project, section)| {
            (
                project.clone(),
                OutsideTrackerView {
                    total: section.total,
                    items: section.items.iter().map(finding).collect(),
                    more: section.more,
                },
            )
        })
        .collect()
}

/// A text of the controller's files, by the contract's key: a string that says something, else none.
fn text_of(entry: &Map<String, Value>, key: &str) -> Option<String> {
    entry
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn controller(warnings: &regia_core::ControllerWarnings) -> ControllerView {
    ControllerView {
        last_round: warnings.last_round.as_str().map(str::to_owned),
        stale: warnings.stale,
        budget: warnings.budget.as_ref().map(|budget| ControllerBudgetView {
            rounds: budget.get("rounds").and_then(Value::as_u64).unwrap_or(0),
            since: text_of(budget, "since"),
            reason: text_of(budget, "reason"),
        }),
        to_open: warnings
            .to_open
            .iter()
            .map(|open| ControllerToOpenView {
                name: text_of(open, "name").unwrap_or_default(),
                folder: text_of(open, "folder"),
                prompt: text_of(open, "prompt"),
                reason: text_of(open, "reason"),
            })
            .collect(),
        held_by_previous: warnings
            .held_by_previous
            .iter()
            .map(|held| ControllerHeldView {
                name: held.name.clone(),
                open_since: held
                    .open_since
                    .as_str()
                    .filter(|since| !since.is_empty())
                    .map(str::to_owned),
            })
            .collect(),
        to_resume: warnings
            .to_resume
            .iter()
            .map(|resume| ControllerToResumeView {
                project: text_of(resume, "project"),
                session: text_of(resume, "session"),
                resumes: text_of(resume, "resumes"),
                // The controller's words, else the host's command, as the prototype prints them (#476/V6).
                how: text_of(resume, "how").or_else(|| text_of(resume, "host_command")),
                reason: text_of(resume, "reason"),
            })
            .collect(),
    }
}

/// A warning of the dossiers; one without a project is filed under its folder, as the console files it.
fn dossier(warning: &regia_core::DossierWarning) -> DossierView {
    use regia_core::DossierProblem as Core;
    DossierView {
        project: warning
            .project
            .clone()
            .unwrap_or_else(|| warning.folder.clone()),
        folder: warning.folder.clone(),
        problem: match warning.problem {
            Core::FolderMissing => DossierProblem::FolderMissing,
            Core::NotARepo => DossierProblem::NotARepo,
            Core::DetachedHead => DossierProblem::DetachedHead,
            Core::NoRemote => DossierProblem::NoRemote,
            Core::NoUpstream => DossierProblem::NoUpstream,
            Core::NotPushed => DossierProblem::NotPushed,
            Core::GitFailed => DossierProblem::GitFailed,
            Core::BranchNotPushed => DossierProblem::BranchNotPushed,
            Core::ProductWithoutClone => DossierProblem::ProductWithoutClone,
        },
        branch: warning.branch.clone(),
        ahead: warning.ahead,
        detail: warning.detail.clone(),
    }
}

/// A finding of the checks, its prose on one line.
fn finding(finding: &Finding) -> OutsideTrackerItemView {
    let some = |text: &str| Some(line(text)).filter(|text| !text.is_empty());
    OutsideTrackerItemView {
        check: finding.check.id().to_owned(),
        project: finding.project.clone(),
        place: some(&finding.location),
        text: line(&finding.text),
        why: some(&finding.why),
    }
}

pub use decisions::*;

/// The memo's pane and the decisions (#477, F033, F059): a task read now, with its memo as the core reads it, and what
/// each choice writes, as the core plans it. The webview composes no write: it shows these and sends a letter.
mod decisions {
    use regia_core::comment::without_signature;
    use regia_core::daily::data_last;
    use regia_core::decision::{self, Answer, Plan, Verdict};
    use regia_core::memo::answer_prefix;
    use regia_core::{
        Memo, MemoOption, Task, TextPart, normalize, normalize_document, split_links,
    };
    use regia_runtime::TaskDetail;
    use serde::{Deserialize, Serialize};

    use super::{StatusView, address, line};

    /// A task with its memo (`get_task`). `spec_hash` is the version the owner sees: `decide_gate` writes only while
    /// the task still has it (threat model T17).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct TaskDetailView {
        pub number: u64,
        pub title: String,
        pub status: Option<StatusView>,
        pub project: Option<String>,
        /// The issue's address, from the configuration: `null` without an owner and a repo.
        pub url: Option<String>,
        /// The issue's own text, its data block last (#972): where a Proposal has its question, and a Decision with no
        /// memo. `null` when the issue has none.
        pub body: Option<TextView>,
        pub memo: Option<MemoView>,
        /// The open tasks whose dependencies name this one (#397/D20): what a decision unblocks.
        pub blocks: Vec<TaskRefView>,
        /// The spec says the decision cannot be undone: the core asks the native confirmation first (§3.8).
        pub irreversible: bool,
        /// The memo asks for a working session with the owner.
        pub session: bool,
        pub spec_hash: String,
        /// What approving and discarding write, as the core plans them; `null` where the core refuses: a Decision is
        /// answered, not approved, and discarded only with an answer.
        pub approve: Option<PlanView>,
        pub discard: Option<PlanView>,
        /// The words that open an answer in the owner's own words: format v1's, never translated.
        pub answer_prefix: String,
        /// The line that ends the comment of a Decision discarded, after the answer (#972): format v1's, never translated.
        pub discard_line: String,
    }

    /// A task named by another, as a list shows it.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct TaskRefView {
        pub number: u64,
        pub title: String,
        pub status: Option<StatusView>,
    }

    /// A text of the tracker as it was written, which the webview shows as text and never as markup (threat model
    /// §3.7). `truncated` when the core's cap cut its end, which the screen then says.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct TextView {
        pub text: String,
        pub truncated: bool,
    }

    /// A memo as the core reads it: the request's line, the questions with their options, and the template's fields, as
    /// written.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct MemoView {
        pub question: String,
        pub questions: Vec<QuestionView>,
        /// The numbered points that are none of `questions`, by their number as written (#969): one may be a question
        /// the owner did not answer, so the pane says they are there before the confirmation.
        pub unread: Vec<String>,
        /// The whole comment, without its signature.
        pub whole: TextView,
        /// When the memo's comment was written, as the tracker says.
        pub at: Option<String>,
        /// The template's fields, as they were written, their words and their links apart (#820).
        pub context: Option<Vec<TextPart>>,
        pub fact: Option<Vec<TextPart>>,
        pub gaps: Option<Vec<TextPart>>,
        pub proofs: Option<Vec<TextPart>>,
        pub criterion: Option<Vec<TextPart>>,
        pub advice: Option<String>,
        pub silence: Option<Vec<TextPart>>,
    }

    /// A question and its options, in the memo's order. The recommended one is marked, never chosen in advance.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct QuestionView {
        /// The number an answer names it by («1: A; 2: B»), as the memo gives it; `null` when an answer by number could
        /// be taken for another point's, and a memo with several questions is then answered in words.
        pub number: Option<u32>,
        pub title: String,
        pub options: Vec<OptionView>,
        /// The recommendation's text when it names none of the options.
        pub advice: Option<String>,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct OptionView {
        pub letter: String,
        pub title: String,
        pub detail: String,
        pub recommended: bool,
        /// What choosing it writes; `null` when the core refuses it, as a session's first road, which opens a chat
        /// instead, and in a memo with several questions, whose answers go together as words.
        pub writes: Option<PlanView>,
    }

    /// The writes of a decision, in their order (D27): the comment, signed for the owner, then the status.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct PlanView {
        pub comment: Option<String>,
        pub status: Option<StatusView>,
    }

    /// The decision the webview asks for (`decide_gate`'s `decision`, threat model §3.4).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum GateDecision {
        Approve,
        Discard,
        Answer,
    }

    impl From<GateDecision> for Verdict {
        fn from(decision: GateDecision) -> Self {
            match decision {
                GateDecision::Approve => Verdict::Approve,
                GateDecision::Discard => Verdict::Discard,
                GateDecision::Answer => Verdict::Answer,
            }
        }
    }

    /// What the owner did, as «Done today» says it: one of `decide_gate`'s decisions, or a deferral (`defer_gate`,
    /// #968), which answers nothing and is no decision to ask `decide_gate` for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum DoneDecision {
        Approve,
        Discard,
        Answer,
        Defer,
    }

    impl From<GateDecision> for DoneDecision {
        fn from(decision: GateDecision) -> Self {
            match decision {
                GateDecision::Approve => DoneDecision::Approve,
                GateDecision::Discard => DoneDecision::Discard,
                GateDecision::Answer => DoneDecision::Answer,
            }
        }
    }

    /// What `decide_gate` or `defer_gate` did. Only `written` and `partial` reached the tracker.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum DecidedOutcome {
        /// The comment and the status, as planned.
        Written,
        /// The comment is written and the status is not: writing it again would make two comments.
        Partial,
        /// The owner said no to the native confirmation.
        Declined,
        /// The task changed after the owner read it: read it again.
        Changed,
        /// The core refused it, or the tracker did not take it: nothing written.
        Failed,
        /// Put off until the day ends (#968): the journal keeps it on this machine, and nothing goes to the tracker.
        Deferred,
    }

    /// A decision or a deferral, as the core answers it and as «Done today» lists it (the decisions' journal).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct DoneView {
        /// When, in UTC: a decision's outcome, or the owner's press for a deferral.
        pub at: String,
        /// When the day it was made in ends on this machine, in UTC (#968): «Done today» lists it until then, and a
        /// deferral lasts as long. The core computes it from `at`, and the journal does not keep it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        pub until: Option<String>,
        pub number: u64,
        pub title: String,
        pub decision: DoneDecision,
        pub option: Option<String>,
        pub outcome: DecidedOutcome,
        /// The status written; `null` when none was.
        pub status: Option<StatusView>,
        /// The address of the comment written.
        pub comment_url: Option<String>,
        /// Why it was not written, or not all of it, in the core's words.
        pub reason: Option<String>,
    }

    fn task_ref(task: &Task) -> TaskRefView {
        TaskRefView {
            number: task.number,
            title: line(&task.title),
            status: task.status.map(StatusView::from),
        }
    }

    fn text(field: Option<&String>) -> Option<String> {
        field.map(|text| normalize(text))
    }

    /// A field of the memo with its links apart: the page never looks for one itself (threat model §3.7).
    fn linked(field: Option<&String>) -> Option<Vec<TextPart>> {
        field.map(|text| split_links(&normalize(text)))
    }

    fn plan_view(plan: Result<Plan, decision::Refusal>) -> Option<PlanView> {
        plan.ok().map(|plan| PlanView {
            comment: plan.comment.map(|comment| normalize(&comment)),
            status: plan.status.map(StatusView::from),
        })
    }

    fn plan_of(
        detail: &TaskDetail,
        verdict: Verdict,
        option: Option<&MemoOption>,
    ) -> Option<PlanView> {
        let answer = Answer {
            option,
            ..Answer::default()
        };
        plan_view(decision::plan(
            detail.task.status,
            detail.session,
            verdict,
            &answer,
        ))
    }

    fn text_view(text: &str) -> TextView {
        let read = normalize_document(text);
        TextView {
            text: read.text,
            truncated: read.truncated,
        }
    }

    /// An option's title and what comes after it. One whose title the reader cut is whole in its title: the pane is all
    /// the owner has of it before the memo's text.
    fn option_text(option: &MemoOption) -> (String, String) {
        if !option.text.starts_with(&option.title) {
            return (normalize(&option.text), String::new());
        }
        (line(&option.title), normalize(&option.detail))
    }

    fn memo_view(detail: &TaskDetail, memo: &Memo) -> MemoView {
        let several = memo.questions.len() > 1;
        let questions = memo
            .questions
            .iter()
            .map(|question| QuestionView {
                number: question.number,
                title: normalize(&question.title),
                advice: text(question.advice.as_ref()),
                options: question
                    .options
                    .iter()
                    .map(|option| {
                        let (title, detail_text) = option_text(option);
                        OptionView {
                            letter: option.letter.clone(),
                            title,
                            detail: detail_text,
                            recommended: question.recommended.as_deref()
                                == Some(option.letter.as_str()),
                            // Only a memo with one question is answered with a letter: the others in words.
                            writes: (!several)
                                .then(|| plan_of(detail, Verdict::Answer, Some(option)))
                                .flatten(),
                        }
                    })
                    .collect(),
            })
            .collect();
        let fields = &memo.fields;
        MemoView {
            question: normalize(&memo.question),
            questions,
            unread: memo.unread.clone(),
            whole: text_view(&without_signature(
                detail.memo_text.as_deref().unwrap_or_default(),
            )),
            at: detail.memo_at.clone(),
            context: linked(fields.context.as_ref()),
            fact: linked(fields.fact.as_ref()),
            gaps: linked(fields.gaps.as_ref()),
            proofs: linked(fields.proofs.as_ref()),
            criterion: linked(fields.criterion.as_ref()),
            advice: text(fields.advice.as_ref()),
            silence: linked(fields.silence.as_ref()),
        }
    }

    impl From<&TaskDetail> for TaskDetailView {
        fn from(detail: &TaskDetail) -> Self {
            let task = &detail.task;
            TaskDetailView {
                number: task.number,
                title: line(&task.title),
                status: task.status.map(StatusView::from),
                project: task
                    .project
                    .as_deref()
                    .filter(|project| !project.is_empty())
                    .map(line),
                url: detail.url.as_deref().map(address),
                body: Some(text_view(&data_last(&detail.body)))
                    .filter(|body| !body.text.trim().is_empty()),
                memo: detail.memo.as_ref().map(|memo| memo_view(detail, memo)),
                blocks: detail.waiting_on.iter().map(task_ref).collect(),
                irreversible: detail.irreversible,
                session: detail.session,
                spec_hash: detail.spec_hash.clone(),
                approve: plan_of(detail, Verdict::Approve, None),
                discard: plan_of(detail, Verdict::Discard, None),
                answer_prefix: answer_prefix().to_owned(),
                discard_line: decision::discarded_line().to_owned(),
            }
        }
    }
}

pub use daily_views::*;

/// The dailies (#479, F36): the story since the last note, the queue with «what it is about», and what the closing
/// wrote. Text of the tracker and of the reports reaches the webview as one line, as the brief's (`line`).
mod daily_views {
    use regia_core::daily::{ProjectSince, ProjectStory, ReportLine, SinceFrom};
    use regia_runtime::daily::{About, Closing, DailyRead, DossierSync, Outcome, Unread};
    use serde::Serialize;

    use super::{BriefView, address, line};

    /// The dailies as they opened (`get_daily`).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct DailyView {
        /// The brief read when the dailies opened: their queue is its waiting tasks, in its order.
        pub brief: BriefView,
        /// When the dailies opened, in UTC (`YYYY-MM-DDTHH:MM:SSZ`).
        pub opened: String,
        /// The note the closing writes, named by the UTC minute the dailies opened: `YYYY-MM-DD-HHMM.md`.
        pub note: String,
        /// The newest note there is, by name: the story starts there for the projects it covers.
        pub last_note: Option<String>,
        /// Whether the regia's home is known: without it no note can be written.
        pub home: bool,
        /// Each project's start, in the registry's order.
        pub since: Vec<SinceView>,
        /// The projects with news, in the registry's order.
        pub stories: Vec<StoryView>,
        /// The projects without news.
        pub idle: Vec<String>,
        /// The projects whose story was not read.
        pub unread: Vec<UnreadView>,
        /// «What it is about» of each task of the queue.
        pub about: Vec<AboutView>,
    }

    /// Where a project's story starts.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct SinceView {
        pub project: String,
        /// An instant of a note (`YYYY-MM-DDTHH:MM:00Z`), or the day seven days ago (`YYYY-MM-DD`).
        pub at: String,
        /// The note it comes from; `null` when no note covers the project, and the story starts a week ago.
        pub note: Option<String>,
    }

    /// An issue the story cites: its number, its title on one line, and its address when the tracker gave one.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct IssueLinkView {
        pub number: u64,
        pub title: String,
        pub url: Option<String>,
    }

    /// A report, with the `tipo` and the `riassunto` of its front matter.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ReportView {
        /// Its path in the dossier, `.regia/report/<file>`.
        pub path: String,
        pub date: String,
        /// Its task, when the tracker has it.
        pub task: Option<u64>,
        pub kind: Option<String>,
        /// Its summary; empty when it has none.
        pub summary: String,
    }

    /// A project's story since its start.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct StoryView {
        pub project: String,
        /// Its start, as `SinceView::at`.
        pub since: String,
        pub closed: Vec<IssueLinkView>,
        /// The issues that changed and are still open.
        pub changed: u64,
        pub reports: Vec<ReportView>,
        pub commits: u64,
        pub decisions: u64,
        /// The «in brief» of the project's last milestone, when its moviola has one.
        pub in_brief: Option<String>,
    }

    /// A project whose story was not read.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct UnreadView {
        pub project: String,
        /// Why, in the core's words; `null` when its folder is not on this machine.
        pub reason: Option<String>,
    }

    /// «What it is about» of a task of the queue: what its spec wants, and the summary of its newest report.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct AboutView {
        pub number: u64,
        /// The issue's address, when the tracker gave one.
        pub url: Option<String>,
        pub goal: Option<String>,
        pub report: Option<ReportView>,
    }

    /// What the commit of the note did, as `checkpoint` says it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    #[serde(rename_all = "snake_case")]
    pub enum NoteSync {
        /// Committed alone, and pushed.
        Pushed,
        /// Committed alone; the push did not go.
        LocalCommit,
        /// Nothing to commit.
        Nothing,
        /// Committed alone, with nowhere to push.
        NoRemote,
        /// No commit: the note is written and stays out of git.
        Unavailable,
    }

    /// What closing the dailies did (`close_daily`): the note is written; its commit is said as it went.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    #[cfg_attr(test, derive(ts_rs::TS))]
    pub struct ClosedView {
        /// The note's name.
        pub note: String,
        /// The note as it was written.
        pub text: String,
        pub sync: NoteSync,
        /// The commit, pushed or left here.
        pub sha: Option<String>,
        /// Why the commit or the push did not go, in git's words.
        pub reason: Option<String>,
        /// The decisions of the dailies that reached the tracker.
        pub applied: u64,
        /// The tasks still in the queue.
        pub left: u64,
    }

    fn count(n: usize) -> u64 {
        u64::try_from(n).unwrap_or(u64::MAX)
    }

    fn since(entry: &ProjectSince) -> SinceView {
        SinceView {
            project: line(&entry.project),
            at: entry.text(),
            note: match &entry.from {
                SinceFrom::Note(name) => Some(line(name)),
                SinceFrom::Week => None,
            },
        }
    }

    fn report(report: &ReportLine) -> ReportView {
        ReportView {
            path: line(&report.path),
            date: line(&report.date),
            task: report.task,
            kind: report.kind.as_deref().map(line),
            summary: line(&report.summary),
        }
    }

    fn story(story: &ProjectStory) -> StoryView {
        StoryView {
            project: line(&story.project),
            since: story.since.text(),
            closed: story
                .closed
                .iter()
                .map(|issue| IssueLinkView {
                    number: issue.number,
                    title: line(&issue.title),
                    url: issue.url.as_deref().map(address),
                })
                .collect(),
            changed: count(story.changed),
            reports: story.reports.iter().map(report).collect(),
            commits: count(story.commits),
            decisions: count(story.decisions),
            in_brief: story.in_brief.as_ref().map(|brief| line(&brief.text)),
        }
    }

    fn about(number: u64, url: Option<&str>, about: &About) -> AboutView {
        AboutView {
            number,
            url: url.map(address),
            goal: about.goal.as_deref().map(line),
            report: about.report.as_ref().map(report),
        }
    }

    impl From<&DailyRead> for DailyView {
        fn from(read: &DailyRead) -> Self {
            DailyView {
                brief: BriefView::from(&read.brief),
                opened: read.opened.strftime("%Y-%m-%dT%H:%M:%SZ").to_string(),
                note: regia_core::daily::note_name(read.opened),
                last_note: read.last_note.as_deref().map(line),
                home: read.home.is_some(),
                since: read.since.iter().map(since).collect(),
                stories: read.stories.iter().map(story).collect(),
                idle: read.idle.iter().map(|project| line(project)).collect(),
                unread: read
                    .unread
                    .iter()
                    .map(|(project, why)| UnreadView {
                        project: line(project),
                        reason: match why {
                            Unread::NoFolder => None,
                            Unread::Failed(reason) => Some(line(reason)),
                        },
                    })
                    .collect(),
                about: read
                    .about
                    .iter()
                    .map(|(number, entry)| {
                        let url = read.items.get(number).and_then(|item| item.url.as_deref());
                        about(*number, url, entry)
                    })
                    .collect(),
            }
        }
    }

    impl From<Outcome> for NoteSync {
        fn from(outcome: Outcome) -> Self {
            match outcome {
                Outcome::Pushed => NoteSync::Pushed,
                Outcome::LocalCommit => NoteSync::LocalCommit,
                Outcome::Nothing => NoteSync::Nothing,
                Outcome::NoRemote => NoteSync::NoRemote,
                Outcome::Unavailable => NoteSync::Unavailable,
            }
        }
    }

    impl ClosedView {
        /// The note of `closing`, written, and its commit as `sync` says it.
        pub fn of(closing: &Closing, sync: &DossierSync) -> ClosedView {
            ClosedView {
                note: closing.name.clone(),
                text: closing.text.clone(),
                sync: sync.outcome.into(),
                sha: sync.sha.clone(),
                reason: sync.reason.as_deref().map(line),
                applied: count(closing.applied),
                left: count(closing.left),
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;

    use regia_core::checks::{UncheckedCause, UncheckedPlace, UncheckedWhy};
    use regia_core::markdown::{Block, Document, Inline, corpus};
    use regia_core::{LinkRefusal, TextPart, parse_document};
    use ts_rs::{Config, TS};

    use super::*;
    use crate::dailies::{
        DailiesChange, DailiesConfigured, DailiesFileView, DailiesStart, DailiesView, FileState,
    };
    use crate::github::{AccountState, GithubView, TrackerState};
    use crate::levers::{
        BudgetChange, BudgetLever, CandidateView, Expiry, JobsView, LeversView, OverrideState,
        OverrideView, PolicySource, PolicyView, ProjectLeversSetView, ProjectLeversView, Service,
        ServiceRowView, ServicesView,
    };
    use crate::links::LinkOutcome;
    use crate::programs::{
        ProgramChange, ProgramState, ProgramView, ProgramsAnswer, ProgramsOutcome, ProgramsView,
    };
    use crate::session::first::{
        FirstAnswers, FirstOutcome, FirstProjectAnswer, FirstProjectStep, FirstProjectView,
        FirstStanding,
    };
    use crate::session::{
        IdeaView, SessionEntryView, SessionMode, SessionPage, SessionRecordView, SessionState,
        SessionView, TranscriptSource,
    };
    use crate::settings::{Density, Direction, HostTabs, LanguageTag, Settings, SettingsChange};
    use crate::setup::{
        ItemAction, ItemOutcome, ItemScope, ProbesAnswer, SetupAnswer, SetupItemView, SetupMissing,
        SetupOutcome, SetupPlaceView, SetupStep, SetupStepName, SetupStepView, SetupTrackerView,
        SetupView,
    };

    const HEADER: &str = "// Generated from app/src-tauri/src/ipc.rs by its tests: do not edit by hand.\n\
                          // After changing a type: cargo test -p regia-app -- --ignored write_bindings\n";

    fn bindings_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui/src/lib/bindings.ts")
    }

    /// One file, one declaration per type. Issue numbers fit a JavaScript number, and `serde_json` sends
    /// them as numbers, so `u64` is `number` and not ts-rs's default `bigint`. The markdown tree is the
    /// core's own type (`regia-core`, feature `ts`): it was made for the view.
    fn bindings() -> String {
        let config = Config::new().with_large_int("number");
        let declarations = [
            AppInfo::decl(&config),
            UpdateCheck::decl(&config),
            BriefView::decl(&config),
            TaskView::decl(&config),
            StatusView::decl(&config),
            GraphView::decl(&config),
            IgnoredDueView::decl(&config),
            DoneView::decl(&config),
            GateDecision::decl(&config),
            DoneDecision::decl(&config),
            DecidedOutcome::decl(&config),
            TaskDetailView::decl(&config),
            TextView::decl(&config),
            TaskRefView::decl(&config),
            MemoView::decl(&config),
            QuestionView::decl(&config),
            OptionView::decl(&config),
            PlanView::decl(&config),
            ControllerView::decl(&config),
            ControllerBudgetView::decl(&config),
            ControllerToOpenView::decl(&config),
            ControllerHeldView::decl(&config),
            ControllerToResumeView::decl(&config),
            DossierView::decl(&config),
            DossierProblem::decl(&config),
            OutsideTrackerView::decl(&config),
            OutsideTrackerItemView::decl(&config),
            MachineSectionsView::decl(&config),
            UncheckedCause::decl(&config),
            UncheckedWhy::decl(&config),
            Unchecked::decl(&config),
            UncheckedPlace::decl(&config),
            ControllerStatusView::decl(&config),
            WaitingView::decl(&config),
            ControllerStateView::decl(&config),
            PermissionView::decl(&config),
            AgentView::decl(&config),
            ControllerAction::decl(&config),
            WordView::decl(&config),
            RoundKind::decl(&config),
            RoundView::decl(&config),
            PrecheckView::decl(&config),
            ProjectRowView::decl(&config),
            LaunchView::decl(&config),
            JournalView::decl(&config),
            JournalAction::decl(&config),
            JournalOutcome::decl(&config),
            StepView::decl(&config),
            LockRowView::decl(&config),
            LockState::decl(&config),
            BudgetView::decl(&config),
            ProviderBudgetView::decl(&config),
            UsageState::decl(&config),
            WindowView::decl(&config),
            WindowState::decl(&config),
            ProjectCardView::decl(&config),
            ProjectsView::decl(&config),
            ConsoleFeedView::decl(&config),
            RefusedView::decl(&config),
            Document::decl(&config),
            Block::decl(&config),
            Inline::decl(&config),
            LinkTarget::decl(&config),
            LinkRefusal::decl(&config),
            TextPart::decl(&config),
            LinkOutcome::decl(&config),
            Settings::decl(&config),
            SettingsChange::decl(&config),
            Direction::decl(&config),
            Density::decl(&config),
            LanguageTag::decl(&config),
            HostTabs::decl(&config),
            DailyView::decl(&config),
            SinceView::decl(&config),
            IssueLinkView::decl(&config),
            ReportView::decl(&config),
            StoryView::decl(&config),
            UnreadView::decl(&config),
            AboutView::decl(&config),
            NoteSync::decl(&config),
            ClosedView::decl(&config),
            SessionMode::decl(&config),
            SessionState::decl(&config),
            TranscriptSource::decl(&config),
            SessionRecordView::decl(&config),
            SessionView::decl(&config),
            SessionEntryView::decl(&config),
            SessionPage::decl(&config),
            IdeaView::decl(&config),
            FirstProjectStep::decl(&config),
            FirstAnswers::decl(&config),
            FirstStanding::decl(&config),
            FirstProjectView::decl(&config),
            FirstOutcome::decl(&config),
            FirstProjectAnswer::decl(&config),
            Service::decl(&config),
            JobsView::decl(&config),
            ServiceRowView::decl(&config),
            CandidateView::decl(&config),
            ServicesView::decl(&config),
            PolicySource::decl(&config),
            OverrideState::decl(&config),
            BudgetLever::decl(&config),
            OverrideView::decl(&config),
            PolicyView::decl(&config),
            LeversView::decl(&config),
            ProjectLeversView::decl(&config),
            ProjectLeversSetView::decl(&config),
            Expiry::decl(&config),
            BudgetChange::decl(&config),
            DailiesConfigured::decl(&config),
            DailiesView::decl(&config),
            DailiesChange::decl(&config),
            DailiesStart::decl(&config),
            FileState::decl(&config),
            DailiesFileView::decl(&config),
            ProgramState::decl(&config),
            ProgramChange::decl(&config),
            ProgramView::decl(&config),
            ProgramsView::decl(&config),
            ProgramsOutcome::decl(&config),
            ProgramsAnswer::decl(&config),
            AccountState::decl(&config),
            TrackerState::decl(&config),
            GithubView::decl(&config),
            SetupStepName::decl(&config),
            ItemScope::decl(&config),
            ItemOutcome::decl(&config),
            ItemAction::decl(&config),
            SetupItemView::decl(&config),
            SetupMissing::decl(&config),
            SetupStepView::decl(&config),
            SetupPlaceView::decl(&config),
            SetupTrackerView::decl(&config),
            ProbesAnswer::decl(&config),
            SetupView::decl(&config),
            SetupStep::decl(&config),
            SetupOutcome::decl(&config),
            SetupAnswer::decl(&config),
        ];
        let mut out = HEADER.to_owned();
        for declaration in declarations {
            out.push_str("\nexport ");
            out.push_str(&declaration);
            out.push('\n');
        }
        out
    }

    #[test]
    fn the_frontend_has_the_types_of_this_build() {
        let committed =
            std::fs::read_to_string(bindings_path()).expect("app/ui/src/lib/bindings.ts");
        assert_eq!(
            committed.replace("\r\n", "\n"),
            bindings(),
            "stale bindings: run the ignored test write_bindings"
        );
    }

    #[test]
    #[ignore = "writes app/ui/src/lib/bindings.ts"]
    fn write_bindings() {
        std::fs::write(bindings_path(), bindings()).unwrap();
    }

    fn harness_path(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ui/harness")
            .join(name)
    }

    fn read_harness(name: &str) -> String {
        std::fs::read_to_string(harness_path(name))
            .expect("a file of app/ui/harness")
            .replace("\r\n", "\n")
    }

    /// The hostile corpus as the core parses it, for the frontend's DOM proof (threat model V07), with the
    /// markdown it came from for the proof's deliberately unsafe renderer, and the text the DOM must show. The
    /// 1 MiB case stays out: the app's smoke run renders it, from the core.
    fn harness_corpus() -> String {
        let cases: Vec<serde_json::Value> = corpus::cases()
            .into_iter()
            .filter(|case| case.repeat.is_none())
            .map(|case| {
                let document = parse_document(&case.markdown);
                serde_json::json!({ "name": case.name, "markdown": case.markdown, "document": document, "shows": case.shows })
            })
            .collect();
        serde_json::to_string_pretty(&cases).unwrap() + "\n"
    }

    /// The documents the views' proofs render (`harness/documents.json`): their markdown is written by hand,
    /// their tree is the core's, so a proof sees what a view would get.
    fn harness_documents(committed: &str) -> String {
        let mut documents: Vec<serde_json::Value> =
            serde_json::from_str(committed).expect("harness/documents.json");
        for document in &mut documents {
            let markdown = document["markdown"]
                .as_str()
                .expect("each document has its markdown")
                .to_owned();
            document["document"] = serde_json::to_value(parse_document(&markdown)).unwrap();
        }
        serde_json::to_string_pretty(&documents).unwrap() + "\n"
    }

    #[test]
    fn the_harness_has_the_trees_of_this_build() {
        let stale = "stale harness: run the ignored test write_harness";
        assert_eq!(read_harness("corpus.json"), harness_corpus(), "{stale}");
        let documents = read_harness("documents.json");
        assert_eq!(documents, harness_documents(&documents), "{stale}");
    }

    #[test]
    #[ignore = "writes app/ui/harness/corpus.json and documents.json"]
    fn write_harness() {
        std::fs::write(harness_path("corpus.json"), harness_corpus()).unwrap();
        let documents = harness_documents(&read_harness("documents.json"));
        std::fs::write(harness_path("documents.json"), documents).unwrap();
    }

    /// #820, acceptance 5: an address longer than a title is whole in every view that carries one, and one the core would
    /// not open hides nothing.
    #[test]
    fn an_address_is_whole_and_hides_nothing() {
        let long = format!("https://github.com/example/{}", "a".repeat(300));
        assert_eq!(address(&long), long);
        assert_ne!(line(&long), long, "a title is cut");
        assert_eq!(
            address("https://GitHub.com/a b"),
            "https://github.com/a%20b"
        );
        assert_eq!(
            address("http://a.invalid/\u{202E}x"),
            "http://a.invalid/‹U+202E›x"
        );

        let read = crate::daily::tests::read_with_addresses(&long);
        let view = DailyView::from(&read);
        let closed = &view.stories[0].closed[0];
        assert_eq!(closed.url.as_deref(), Some(long.as_str()), "a closed issue");
        let about: Vec<_> = view
            .about
            .iter()
            .map(|about| about.url.as_deref())
            .collect();
        assert!(!about.is_empty() && about.iter().all(|url| *url == Some(long.as_str())));
    }

    /// #965: so does the title of a closed task, in the dailies' story, its marks of code and its markup left as text.
    #[test]
    fn a_closed_task_s_title_reaches_the_webview_on_one_line() {
        let read =
            crate::daily::tests::read_with_addresses("https://github.com/example/a/issues/12");
        let closed = &DailyView::from(&read).stories[0].closed[0];
        assert_eq!(closed.title, "Sow `beans` early‹U+202E› <b>not</b> late");
    }

    #[test]
    fn a_title_reaches_the_webview_on_one_line_and_without_hidden_characters() {
        let title = "Approve\u{202E} now\nand \u{1B}[31mthen";
        assert_eq!(normalize_title(title).text, "Approve‹U+202E› now and then");
    }

    #[test]
    fn numbers_and_absent_values_have_the_types_the_webview_reads() {
        let out = bindings();
        assert!(!out.contains("bigint"), "{out}");
        assert!(out.contains("graph: GraphView | null"), "{out}");
        assert!(out.contains("controller: ControllerView | null"), "{out}");
        // The contract's key, which is a keyword in Rust.
        assert!(out.contains("where: string | null"), "{out}");
    }

    fn entry(number: u64, title: &str, status: Status, project: Option<&str>) -> BriefTask {
        let task = regia_core::Task {
            number,
            title: title.to_owned(),
            state: regia_core::IssueState::Open,
            state_reason: None,
            status: Some(status),
            project: project.map(str::to_owned),
            project_field: None,
            maturity: None,
            objective: false,
            labels: vec![],
            parent: None,
            sub_issues: vec![],
            blocked_by: vec![],
            blocked_by_total: 0,
            url: String::new(),
            updated_at: String::new(),
            created_at: None,
            closed_at: None,
            due: None,
        };
        BriefTask {
            task,
            metrics: None,
            due: regia_core::DueMark::default(),
        }
    }

    fn measured(
        mut entry: BriefTask,
        unblocks: Option<u64>,
        total: Option<u64>,
        chain: Option<u64>,
    ) -> BriefTask {
        entry.metrics = Some(regia_core::Metrics {
            unblocks,
            unblocks_total: total,
            chain,
            cycle: chain.is_none(),
        });
        entry
    }

    fn due(mut entry: BriefTask, day: &str, soon: bool, overdue: bool) -> BriefTask {
        entry.due = regia_core::DueMark {
            due: regia_core::parse_date(day),
            due_soon: soon,
            overdue,
        };
        entry
    }

    /// The core's brief, with entries in an order no field of theirs gives: by number, by title, by due date.
    pub(crate) fn brief() -> Brief {
        let session = measured(
            entry(50, "needs a session", Status::Decision, Some("beta")),
            Some(0),
            Some(0),
            Some(1),
        );
        Brief {
            waiting_on_owner: vec![
                due(
                    measured(
                        entry(60, "b", Status::Decision, Some("alpha")),
                        Some(1),
                        Some(1),
                        Some(2),
                    ),
                    "2026-01-12",
                    true,
                    false,
                ),
                session.clone(),
                measured(
                    entry(21, "a", Status::Proposal, Some("")),
                    Some(0),
                    Some(2),
                    Some(2),
                ),
                due(
                    measured(
                        entry(53, "c", Status::Decision, None),
                        Some(0),
                        Some(0),
                        Some(1),
                    ),
                    "2026-01-09",
                    false,
                    true,
                ),
                measured(
                    entry(18, "cycle", Status::Proposal, Some("alpha")),
                    None,
                    None,
                    None,
                ),
            ],
            ready: vec![due(
                measured(
                    entry(52, "far", Status::Approved, Some("gamma")),
                    Some(0),
                    Some(0),
                    Some(1),
                ),
                "2026-01-14",
                false,
                false,
            )],
            in_progress: vec![entry(
                9,
                "running",
                Status::InProgress,
                Some("alpha\nnext\u{202E}"),
            )],
            by_project: BTreeMap::new(),
            session: vec![session],
            graph: None,
            due_ignored: vec![regia_core::IgnoredDue {
                number: 56,
                value: "soon\u{1B}[31m".to_owned(),
            }],
            controller: None,
            codex_token: None,
            dossier: Vec::new(),
            outside_tracker: regia_core::OutsideTracker::default(),
            standup: None,
            not_ported: regia_core::brief::not_ported(),
        }
    }

    #[test]
    fn the_view_keeps_the_cores_order_and_its_measures() {
        let core = brief();
        let view = BriefView::from(&core);
        let numbers = |tasks: &[TaskView]| tasks.iter().map(|task| task.number).collect::<Vec<_>>();
        assert_eq!(numbers(&view.waiting_on_owner), [60, 50, 21, 53, 18]);
        assert_eq!(numbers(&view.session), [50]);
        assert_eq!(numbers(&view.ready), [52]);
        assert_eq!(numbers(&view.in_progress), [9]);

        let first = &view.waiting_on_owner[0];
        assert_eq!(
            (first.status, first.project.as_deref()),
            (Some(StatusView::Decision), Some("alpha"))
        );
        assert_eq!(
            (
                first.unblocks,
                first.unblocks_total,
                first.chain,
                first.cycle
            ),
            (Some(1), Some(1), Some(2), false)
        );
        assert_eq!(
            (first.due.as_deref(), first.due_soon, first.overdue),
            (Some("2026-01-12"), true, false)
        );
        let upstream = &view.waiting_on_owner[2];
        assert_eq!(
            (upstream.unblocks, upstream.unblocks_total),
            (Some(0), Some(2)),
            "unblocks next to its total"
        );
        assert_eq!(
            upstream.project, None,
            "an empty project label is no project"
        );
        let overdue = &view.waiting_on_owner[3];
        assert_eq!(
            (overdue.due.as_deref(), overdue.due_soon, overdue.overdue),
            (Some("2026-01-09"), false, true)
        );
        let cycle = &view.waiting_on_owner[4];
        assert_eq!(
            (cycle.unblocks, cycle.chain, cycle.cycle),
            (None, None, true)
        );
        assert_eq!(
            view.ready[0].due.as_deref(),
            Some("2026-01-14"),
            "a date far away is there, not soon"
        );
        assert!(!view.ready[0].due_soon && !view.ready[0].overdue);
        let running = &view.in_progress[0];
        assert_eq!(
            (running.unblocks, running.chain, running.cycle),
            (None, None, false),
            "no graph keys in progress"
        );
        assert_eq!(
            running.project.as_deref(),
            Some("alpha next‹U+202E›"),
            "a label is one line, nothing hidden"
        );
        assert_eq!(
            view.due_ignored,
            [IgnoredDueView {
                number: 56,
                value: "soon".to_owned()
            }]
        );
    }

    #[test]
    fn what_the_core_does_not_read_is_named_and_an_empty_section_is_empty() {
        let view = BriefView::from(&brief());
        assert_eq!(view.not_ported, regia_core::brief::not_ported());
        assert_eq!(view.controller, None);
        assert!(view.dossier.is_empty() && view.outside_tracker.is_empty());
        let json = serde_json::to_value(&view).unwrap();
        for key in [
            "controller",
            "dossier",
            "outside_tracker",
            "not_ported",
            "session",
            "due_ignored",
        ] {
            assert!(json.get(key).is_some(), "every key is always there: {key}");
        }
        assert_eq!(json["waiting_on_owner"][0]["status"], "decision");
    }

    #[test]
    fn the_sections_of_this_machine_reach_the_view() {
        let object = |value: serde_json::Value| value.as_object().unwrap().clone();
        let mut core = brief();
        core.controller = Some(regia_core::ControllerWarnings {
            last_round: serde_json::json!("2026-01-10T08:00:00+00:00"),
            stale: true,
            budget: Some(object(
                serde_json::json!({"rounds": 3, "since": "2026-01-10T06:00:00+00:00", "reason": "", "alarm": true}),
            )),
            to_open: vec![object(
                serde_json::json!({"name": "dailies", "folder": "/fake/alpha", "prompt": "go", "attempts": 2}),
            )],
            held_by_previous: vec![regia_core::HeldChat {
                name: "morning".to_owned(),
                day: serde_json::json!("2026-01-10"),
                open_since: serde_json::json!("2026-01-09T07:00:00Z"),
            }],
            to_resume: vec![
                object(
                    serde_json::json!({"project": "alpha", "session": "s-1", "how": "", "host_command": "resume s-1"}),
                ),
                object(
                    serde_json::json!({"project": "beta", "how": "by hand", "host_command": "resume s-2", "reason": "quota"}),
                ),
            ],
        });
        core.dossier = vec![regia_core::DossierWarning {
            project: None,
            folder: "/fake/alpha".to_owned(),
            problem: regia_core::DossierProblem::BranchNotPushed,
            branch: Some("regia-12-a-slug".to_owned()),
            ahead: Some(1),
            detail: None,
            repo: None,
            task: Some(Some(12)),
            never_pushed: Some(true),
            expected: false,
            site_declared: false,
        }];
        let finding = |n: u64| regia_core::Finding {
            check: regia_core::CheckId::InboxStale,
            project: "alpha".to_owned(),
            location: format!("#{n}"),
            text: format!("an idea\nwaiting {n}"),
            why: String::new(),
            url: Some(None),
        };
        core.outside_tracker = regia_core::OutsideTracker::of(vec![finding(2), finding(3)], 1);
        let view = BriefView::from(&core);
        let controller = view.controller.unwrap();
        assert_eq!(
            (controller.last_round.as_deref(), controller.stale),
            (Some("2026-01-10T08:00:00+00:00"), true)
        );
        assert_eq!(
            controller.budget,
            Some(ControllerBudgetView {
                rounds: 3,
                since: Some("2026-01-10T06:00:00+00:00".to_owned()),
                reason: None
            })
        );
        assert_eq!(controller.to_open[0].name, "dailies");
        assert_eq!(
            controller.held_by_previous,
            [ControllerHeldView {
                name: "morning".to_owned(),
                open_since: Some("2026-01-09T07:00:00Z".to_owned())
            }],
            "today's chat held by the one before"
        );
        let how: Vec<Option<&str>> = controller
            .to_resume
            .iter()
            .map(|resume| resume.how.as_deref())
            .collect();
        assert_eq!(
            how,
            [Some("resume s-1"), Some("by hand")],
            "how, else the host's command"
        );
        assert_eq!(
            (view.dossier[0].project.as_str(), view.dossier[0].problem),
            ("/fake/alpha", DossierProblem::BranchNotPushed)
        );
        let alpha = &view.outside_tracker["alpha"];
        assert_eq!((alpha.total, alpha.items.len(), alpha.more), (2, 1, 1));
        assert_eq!(
            alpha.items[0],
            OutsideTrackerItemView {
                check: "inbox-stale".to_owned(),
                project: "alpha".to_owned(),
                place: Some("#2".to_owned()),
                text: "an idea waiting 2".to_owned(),
                why: None,
            }
        );
    }

    /// #450, round 2: the second phase shows the dossiers and the commitments outside the tracker as one read of the
    /// whole brief showed them, and the first phase's queue has them empty, the controller aside. What the checks could
    /// not look at comes with it as the core has it (#932), and with every check run there is none.
    #[test]
    fn the_second_phase_shows_what_one_read_showed() {
        let finding = |n: u64| regia_core::Finding {
            check: regia_core::CheckId::InboxStale,
            project: "beta".to_owned(),
            location: format!("#{n}"),
            text: format!("an idea\twaiting {n}"),
            why: "since\nlong".to_owned(),
            url: Some(None),
        };
        let sections = MachineSections {
            codex_token: Some("expires soon".to_owned()),
            dossier: vec![regia_core::DossierWarning {
                project: Some("beta".to_owned()),
                folder: "/fake/beta".to_owned(),
                problem: regia_core::DossierProblem::NotPushed,
                branch: Some("main".to_owned()),
                ahead: Some(2),
                detail: None,
                repo: None,
                task: None,
                never_pushed: None,
                expected: false,
                site_declared: false,
            }],
            outside_tracker: regia_core::OutsideTracker::of(vec![finding(4), finding(5)], 1),
            standup: None,
            not_ported: vec![regia_core::brief::CODEX_TOKEN.to_owned()],
            unchecked: {
                let mut unchecked = Vec::new();
                Unchecked::add(&mut unchecked, UncheckedCause::Git, Some("beta"), None);
                unchecked
            },
        };
        let queue = BriefView::from(&brief());
        assert!(queue.dossier.is_empty() && queue.outside_tracker.is_empty());
        let mut whole = brief();
        sections.clone().fill(&mut whole);
        let whole = BriefView::from(&whole);
        let second = MachineSectionsView::from(&sections);
        assert_eq!(
            (&second.dossier, &second.outside_tracker),
            (&whole.dossier, &whole.outside_tracker)
        );
        assert_eq!(second.dossier[0].problem, DossierProblem::NotPushed);
        assert_eq!(
            serde_json::to_value(&second).unwrap()["unchecked"],
            serde_json::json!([{"cause": "git", "places": [{"project": "beta", "why": null, "reason": null}]}])
        );
        assert!(
            MachineSectionsView::from(&MachineSections::default())
                .unchecked
                .is_empty(),
            "every check ran, and nothing says otherwise"
        );
        assert_eq!(
            second.outside_tracker["beta"].items[0].why.as_deref(),
            Some("since long")
        );
        assert_eq!(
            (queue.controller, queue.not_ported.len() + 1),
            (whole.controller, whole.not_ported.len()),
            "the controller is the queue's; the token's entry follows the brief's own"
        );
    }
}
