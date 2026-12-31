//! The console's commands (#481, threat model §3.4): `get_controller_status`, `set_controller_state`,
//! `get_console_feed` and `release_session` (#992), and the feed they read. The fast reads (the log, the state file, the registry, the locks)
//! run at each call; the slow ones (the budget, which may ask an endpoint, and the dossiers, which read the tracker
//! and run git) run off the call, at most every few minutes, and the feed shows the last ones.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use regia_i18n::Catalog;
use regia_runtime::console::{
    self as rt, Reading, Uncommitted, UsageStatus, WORKER_PERMISSIONS, Warning, Window,
};
use tauri::{AppHandle, Runtime, State};

use crate::controller::{
    self, Action, Confirm, ControllerHost, Ended, Native, Outcome, Status, Word,
};
use crate::ipc::{
    AgentView, BudgetView, ConsoleFeedView, ControllerAction, ControllerBudgetView,
    ControllerHeldView, ControllerStateView, ControllerStatusView, ControllerToOpenView,
    ControllerToResumeView, ControllerView, DossierProblem, DossierView, JournalAction,
    JournalOutcome, JournalView, LaunchView, LockRowView, LockState, PermissionView, PrecheckView,
    ProjectCardView, ProjectRowView, ProjectsView, ProviderBudgetView, RefusedView, RoundKind,
    RoundView, StepView, UsageState, WaitingView, WindowState, WindowView, WordView,
};
use crate::programs::ProgramChange;
use crate::settings::Store;

/// The rounds a feed shows when the console asks for no more.
const ROUNDS: u32 = 60;
/// The most a cursor can ask for: the log keeps about a megabyte, in three copies.
const ROUNDS_MAX: u32 = 2000;
/// The budget's cache is the store's, which a probe refreshes past five minutes (`MIN_INTERVAL_S`).
const BUDGET_AGE: Duration = Duration::from_secs(300);
const DOSSIER_AGE: Duration = Duration::from_secs(600);
/// A deadline for the git calls of the dossiers' read; a smoke run reads none.
#[cfg(not(feature = "smoke"))]
const DOSSIER_DEADLINE: Duration = Duration::from_secs(20);

/// The slow reads of the feed.
pub trait Reads: Send + Sync {
    fn budget(&self, folder: &Path) -> Result<Reading, String>;
    /// The registry's projects, their dossiers' warnings and the files not committed.
    fn dossier(&self) -> Result<rt::Dossiers, String>;
    fn project_url(&self) -> Option<String>;
}

/// This machine's: the budget with the consent of the agents' settings, which a settings file that does not read
/// refuses; the dossiers of the registry; the Project of the tracker's configuration.
#[cfg(not(feature = "smoke"))]
pub struct MachineReads;

#[cfg(not(feature = "smoke"))]
impl Reads for MachineReads {
    fn budget(&self, folder: &Path) -> Result<Reading, String> {
        let consent = rt::agent_settings().map_or(rt::ProbeConsent::Refused, |settings| {
            settings.probe_consent()
        });
        let store = rt::Store::at(folder).map_err(|error| error.to_string())?;
        rt::budget(&store, consent)
    }

    fn dossier(&self) -> Result<rt::Dossiers, String> {
        rt::dossier(DOSSIER_DEADLINE)
    }

    fn project_url(&self) -> Option<String> {
        regia_runtime::tracker_links()
            .ok()
            .and_then(|links| links.project_url)
    }
}

/// Reads nothing: the probes refused, no project, no Project. A smoke run's, and the tests'.
#[cfg(any(test, feature = "smoke"))]
pub struct QuietReads;

#[cfg(any(test, feature = "smoke"))]
impl Reads for QuietReads {
    fn budget(&self, _folder: &Path) -> Result<Reading, String> {
        Ok(rt::budget_refused())
    }

    fn dossier(&self) -> Result<rt::Dossiers, String> {
        Ok(rt::Dossiers::default())
    }

    fn project_url(&self) -> Option<String> {
        None
    }
}

type Dossiers = Result<rt::Dossiers, String>;

#[derive(Default)]
struct Cache {
    budget: Option<(Instant, Result<Reading, String>)>,
    dossier: Option<(Instant, Dossiers)>,
    url: Option<Option<String>>,
    busy: bool,
}

impl Cache {
    fn stale(&self) -> bool {
        let old = |at: &Instant, age: Duration| at.elapsed() > age;
        self.budget
            .as_ref()
            .is_none_or(|(at, _)| old(at, BUDGET_AGE))
            || self
                .dossier
                .as_ref()
                .is_none_or(|(at, _)| old(at, DOSSIER_AGE))
            || self.url.is_none()
    }
}

/// The slow reads and their last results, managed by Tauri.
pub struct ConsoleReads {
    reads: Arc<dyn Reads>,
    /// Off the caller's thread: the app's. A test reads in place, to see the result at once.
    background: bool,
    cache: Arc<Mutex<Cache>>,
}

impl ConsoleReads {
    pub fn new(reads: Arc<dyn Reads>, background: bool) -> ConsoleReads {
        ConsoleReads {
            reads,
            background,
            cache: Arc::default(),
        }
    }

    fn refresh(reads: &dyn Reads, cache: &Mutex<Cache>, folder: &Path) {
        let (budget_due, dossier_due, url_due) = {
            let cache = cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let old = |at: &Instant, age: Duration| at.elapsed() > age;
            (
                cache
                    .budget
                    .as_ref()
                    .is_none_or(|(at, _)| old(at, BUDGET_AGE)),
                cache
                    .dossier
                    .as_ref()
                    .is_none_or(|(at, _)| old(at, DOSSIER_AGE)),
                cache.url.is_none(),
            )
        };
        let budget = budget_due.then(|| reads.budget(folder));
        let dossier = dossier_due.then(|| reads.dossier());
        let url = url_due.then(|| reads.project_url());
        let mut cache = cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(budget) = budget {
            cache.budget = Some((Instant::now(), budget));
        }
        if let Some(dossier) = dossier {
            cache.dossier = Some((Instant::now(), dossier));
        }
        if let Some(url) = url {
            cache.url = Some(url);
        }
        cache.busy = false;
    }

    /// The last results, after starting a read of what is stale.
    fn latest(
        &self,
        folder: &Path,
    ) -> (
        Option<Result<Reading, String>>,
        Option<Dossiers>,
        Option<String>,
    ) {
        let start = {
            let mut cache = self
                .cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let start = cache.stale() && !cache.busy;
            cache.busy |= start;
            start
        };
        if start {
            let (reads, cache, folder) = (
                Arc::clone(&self.reads),
                Arc::clone(&self.cache),
                folder.to_path_buf(),
            );
            if self.background {
                std::thread::spawn(move || Self::refresh(reads.as_ref(), &cache, &folder));
            } else {
                Self::refresh(reads.as_ref(), &cache, &folder);
            }
        }
        let cache = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            cache.budget.as_ref().map(|(_, read)| read.clone()),
            cache.dossier.as_ref().map(|(_, read)| read.clone()),
            cache.url.clone().flatten(),
        )
    }
}

/// The controller as the console shows it.
pub fn status_view(host: &ControllerHost, status: &Status) -> ControllerStatusView {
    let state = match status.state {
        controller::State::Off => ControllerStateView::Off,
        controller::State::On => ControllerStateView::On,
        controller::State::Paused => ControllerStateView::Paused,
        controller::State::Blocked => ControllerStateView::Blocked,
        controller::State::Failed => ControllerStateView::Failed,
    };
    let (blocked_by, ended) = match &status.ended {
        Some(Ended::Another(holder)) => (holder.clone(), None),
        Some(Ended::LockLost(error) | Ended::Failed(error)) => (None, Some(error.clone())),
        None => (None, None),
    };
    // What the settings give now is the next start's, never the one's at work, which read them at its own (#954); a start
    // that waits takes them when the round under way ends (#958). On with none at work, its resident is being made: it
    // takes this one, and no other was chosen since.
    let next_agent = host
        .settings()
        .and_then(rt::step_agent)
        .ok()
        .filter(|chosen| {
            status.state != controller::State::On
                || status.waiting.is_some()
                || status
                    .agent
                    .as_ref()
                    .is_some_and(|at_work| at_work != chosen)
        });
    ControllerStatusView {
        state,
        round: status.round,
        stopping: status.stopping,
        waiting: status.waiting.map(|waiting| match waiting {
            controller::Waiting::Controller => WaitingView::Controller,
            controller::Waiting::Round => WaitingView::Round,
        }),
        consent_at: status.consent.as_ref().map(|consent| consent.at.clone()),
        permissions: WORKER_PERMISSIONS
            .iter()
            .map(|(service, flag)| PermissionView {
                service: (*service).to_owned(),
                flag: (*flag).to_owned(),
            })
            .collect(),
        blocked_by,
        error: ended.or_else(|| status.problem.clone()),
        minutes: controller::minutes(),
        agent: status.agent.as_ref().map(agent_view),
        next_agent: next_agent.as_ref().map(agent_view),
        released: host
            .folder()
            .ok()
            .map(|folder| rt::released(&folder))
            .filter(|sessions| !sessions.is_empty()),
    }
}

fn agent_view(agent: &rt::StepAgent) -> AgentView {
    AgentView {
        service: agent.service.clone(),
        model: agent.model.clone(),
        effort: agent.effort.clone(),
    }
}

fn word(word: &rt::Word) -> WordView {
    WordView {
        name: word.name.clone(),
        word: word.word.clone(),
    }
}

fn row(seen: &rt::ProjectSeen) -> ProjectRowView {
    ProjectRowView {
        project: seen.project.clone(),
        outcome: seen.outcome.as_ref().map(word),
        reason: seen.reason.as_ref().map(word),
        action: seen.action.as_ref().map(word),
        error: seen.error.clone(),
    }
}

/// The decisions of a round that are failures: the precheck that broke or answered what the tick cannot use, and
/// a resume that failed. A round that waits, launches or has nothing to do is none.
const FAILED_DECISIONS: [&str; 6] = [
    "precheck_broken",
    "error",
    "unexpected_exit",
    "incoherent",
    "truncated",
    "resume_error",
];

fn named(word: Option<&rt::Word>, names: &[&str]) -> bool {
    word.and_then(|word| word.name.as_deref())
        .is_some_and(|name| names.contains(&name))
}

fn round_view(round: &rt::Round) -> RoundView {
    let failure = round.kind == rt::RoundKind::Failed
        || named(round.decision.as_ref(), &FAILED_DECISIONS)
        || round
            .precheck
            .as_ref()
            .is_some_and(|precheck| precheck.error.is_some())
        || round
            .projects
            .iter()
            .any(|project| named(project.action.as_ref(), &["launch_error"]));
    RoundView {
        kind: match round.kind {
            rt::RoundKind::Tick => RoundKind::Tick,
            rt::RoundKind::Failed => RoundKind::Failed,
            rt::RoundKind::Wakeup => RoundKind::Wakeup,
        },
        t: round.t.clone(),
        round: round.round,
        decision: round.decision.as_ref().map(word),
        precheck: round.precheck.as_ref().map(|precheck| PrecheckView {
            exit: precheck.exit,
            outcome: precheck.outcome.as_ref().map(word),
            reason: precheck.reason.as_ref().map(word),
            error: precheck.error.clone(),
        }),
        projects: round.projects.iter().map(row).collect(),
        launched: round
            .launched
            .iter()
            .map(|launch| LaunchView {
                project: launch.project.clone(),
                surface: launch.adapter.clone(),
                service: launch.agent.clone(),
                model: launch.model.clone(),
                effort: launch.effort.clone(),
            })
            .collect(),
        error: round.error.clone(),
        budget_alarm: round.budget_alarm,
        failure,
    }
}

fn journal_view(entry: &controller::Entry) -> JournalView {
    let (action, action_word) = match &entry.action {
        Word::Known(action) => (
            match action {
                Action::Start => JournalAction::Start,
                Action::Pause => JournalAction::Pause,
                Action::Resume => JournalAction::Resume,
                Action::Stop => JournalAction::Stop,
                Action::Round => JournalAction::Round,
                Action::CancelRound => JournalAction::CancelRound,
                Action::Quit => JournalAction::Quit,
                Action::ReleaseSession => JournalAction::ReleaseSession,
            },
            None,
        ),
        Word::Other(word) => (JournalAction::Other, Some(word.clone())),
    };
    let (outcome, outcome_word) = match &entry.outcome {
        Word::Known(outcome) => (
            match outcome {
                Outcome::Done => JournalOutcome::Done,
                Outcome::NotConfirmed => JournalOutcome::NotConfirmed,
                Outcome::Blocked => JournalOutcome::Blocked,
                Outcome::NotNow => JournalOutcome::NotNow,
                Outcome::Cancelled => JournalOutcome::Cancelled,
                Outcome::Failed => JournalOutcome::Failed,
            },
            None,
        ),
        Word::Other(word) => (JournalOutcome::Other, Some(word.clone())),
    };
    JournalView {
        t: entry.t.clone(),
        action,
        action_word,
        outcome,
        outcome_word,
        detail: entry.detail.clone(),
        consent: entry.consent,
    }
}

fn step_view(step: &rt::Step) -> StepView {
    StepView {
        project: step.project.clone(),
        service: step.agent.clone(),
        model: step.model.clone(),
        effort: step.effort.clone(),
        surface: step.adapter.clone(),
        state: step.state.as_ref().map(word),
        finished: step.finished,
        started: step.started.clone(),
        updated: step.updated.clone(),
    }
}

fn lock_view(lock: &rt::LockRow) -> LockRowView {
    LockRowView {
        project: lock.project.clone(),
        controller: lock.controller,
        state: match lock.state {
            rt::LockState::Free => LockState::Free,
            rt::LockState::Held => LockState::Held,
            rt::LockState::Expired => LockState::Expired,
            rt::LockState::Busy => LockState::Busy,
            rt::LockState::Unreadable => LockState::Unreadable,
        },
        holder: lock.holder.clone(),
        expires_in_s: lock.expires_in_s,
    }
}

fn window_view(name: &str, window: &Window) -> WindowView {
    let base = WindowView {
        name: name.to_owned(),
        state: WindowState::Unknown,
        used_pct: None,
        remaining_pct: None,
        reset: None,
        reset_in_s: None,
        reason: None,
    };
    match window {
        Window::Open {
            used_pct,
            remaining_pct,
            reset,
            reset_in_s,
        } => WindowView {
            state: WindowState::Open,
            used_pct: Some(*used_pct),
            remaining_pct: Some(*remaining_pct),
            reset: Some(reset.clone()),
            reset_in_s: Some(*reset_in_s),
            ..base
        },
        Window::NotOpen {
            used_pct,
            remaining_pct,
        } => WindowView {
            state: WindowState::NotOpen,
            used_pct: Some(*used_pct),
            remaining_pct: Some(*remaining_pct),
            ..base
        },
        Window::Unknown { reason } => WindowView {
            reason: Some(reason.clone()),
            ..base
        },
    }
}

/// The quota as the console shows it: `probe_off` with no window when the owner refused the probes, so the
/// console says «not measured» and never a missing number.
pub fn budget_view(read: Option<Result<Reading, String>>) -> BudgetView {
    match read {
        None => BudgetView {
            read: false,
            generated: None,
            providers: Vec::new(),
            error: None,
        },
        Some(Err(error)) => BudgetView {
            read: true,
            generated: None,
            providers: Vec::new(),
            error: Some(error),
        },
        Some(Ok(reading)) => BudgetView {
            read: true,
            generated: reading.generated.clone(),
            providers: reading
                .providers
                .iter()
                .map(|(id, usage)| ProviderBudgetView {
                    provider: id.clone(),
                    status: match usage.status {
                        UsageStatus::Ok => UsageState::Ok,
                        UsageStatus::Unknown => UsageState::Unknown,
                        UsageStatus::ProbeOff => UsageState::ProbeOff,
                    },
                    plan: usage.plan.clone(),
                    reason: usage.reason.clone(),
                    windows: usage
                        .windows
                        .iter()
                        .map(|(name, window)| window_view(name, window))
                        .collect(),
                })
                .collect(),
            error: None,
        },
    }
}

fn problem(problem: rt::Problem) -> DossierProblem {
    match problem {
        rt::Problem::FolderMissing => DossierProblem::FolderMissing,
        rt::Problem::NotARepo => DossierProblem::NotARepo,
        rt::Problem::DetachedHead => DossierProblem::DetachedHead,
        rt::Problem::NoRemote => DossierProblem::NoRemote,
        rt::Problem::NoUpstream => DossierProblem::NoUpstream,
        rt::Problem::NotPushed => DossierProblem::NotPushed,
        rt::Problem::GitFailed => DossierProblem::GitFailed,
        rt::Problem::BranchNotPushed => DossierProblem::BranchNotPushed,
        rt::Problem::ProductWithoutClone => DossierProblem::ProductWithoutClone,
    }
}

/// A warning of `regia-git` in the brief's shape; a warning without a project is filed under its folder.
fn dossier_view(warning: &Warning) -> DossierView {
    DossierView {
        project: warning
            .project
            .clone()
            .unwrap_or_else(|| warning.folder.clone()),
        folder: warning.folder.clone(),
        problem: problem(warning.problem),
        branch: warning.branch.clone(),
        ahead: warning.ahead,
        detail: warning.detail.clone(),
    }
}

/// One card a project, by name (N19): the registry's projects and the ones the rounds looked at, each with its
/// dossier's warnings, how many files it has not committed, and what the newest round did with it. A count git did not
/// give is said as git's failure, once a card; a dossier nobody looked at has neither count nor failure.
fn projects_view(dossier: Option<Dossiers>, rounds: &[rt::Round]) -> ProjectsView {
    let (read, error, found) = match dossier {
        None => (false, None, rt::Dossiers::default()),
        Some(Err(error)) => (true, Some(error), rt::Dossiers::default()),
        Some(Ok(found)) => (true, None, found),
    };
    let blank = |project: &str| ProjectCardView {
        project: project.to_owned(),
        dossier: Vec::new(),
        uncommitted: None,
        last: None,
        last_t: None,
    };
    let mut cards: BTreeMap<String, ProjectCardView> = BTreeMap::new();
    for id in &found.projects {
        cards.entry(id.clone()).or_insert_with(|| blank(id));
    }
    for warning in &found.warnings {
        let view = dossier_view(warning);
        cards
            .entry(view.project.clone())
            .or_insert_with(|| blank(&view.project))
            .dossier
            .push(view);
    }
    for (id, uncommitted) in &found.uncommitted {
        let card = cards.entry(id.clone()).or_insert_with(|| blank(id));
        match uncommitted {
            Uncommitted::Files(count) => card.uncommitted = Some(*count),
            Uncommitted::NotRead => {
                if !card
                    .dossier
                    .iter()
                    .any(|shown| shown.problem == DossierProblem::GitFailed)
                {
                    card.dossier.push(DossierView {
                        project: id.clone(),
                        folder: String::new(),
                        problem: DossierProblem::GitFailed,
                        branch: None,
                        ahead: None,
                        detail: None,
                    });
                }
            }
        }
    }
    for round in rounds.iter().rev() {
        for seen in round
            .projects
            .iter()
            .filter(|seen| !seen.project.is_empty())
        {
            let card = cards
                .entry(seen.project.clone())
                .or_insert_with(|| blank(&seen.project));
            if card.last.is_none() {
                card.last = Some(row(seen));
                card.last_t.clone_from(&round.t);
            }
        }
    }
    ProjectsView {
        read,
        error,
        cards: cards.into_values().collect(),
    }
}

fn warnings_view(warnings: rt::ControllerWarnings) -> ControllerView {
    ControllerView {
        last_round: warnings.last_round,
        stale: warnings.stale,
        budget: warnings.budget.map(|budget| ControllerBudgetView {
            rounds: budget.rounds,
            since: budget.since,
            reason: budget.reason,
        }),
        to_open: warnings
            .to_open
            .into_iter()
            .map(|open| ControllerToOpenView {
                name: open.name,
                folder: open.folder,
                prompt: open.prompt,
                reason: open.reason,
            })
            .collect(),
        held_by_previous: warnings
            .held_by_previous
            .into_iter()
            .map(|held| ControllerHeldView {
                name: held.name,
                open_since: held.open_since,
            })
            .collect(),
        to_resume: warnings
            .to_resume
            .into_iter()
            .map(|resume| ControllerToResumeView {
                project: resume.project,
                session: resume.session,
                resumes: resume.resumes,
                how: resume.how,
                reason: resume.reason,
            })
            .collect(),
    }
}

/// A refused start as the console shows it: the program, what changed since the owner's yes, when, and where.
fn refused_view(refused: &regia_runtime::programs::Refused) -> RefusedView {
    RefusedView {
        program: refused.program.name().to_owned(),
        change: ProgramChange::of(&refused.change),
        path: refused.path.clone(),
        from: refused.from.clone(),
        at: refused.at.clone(),
    }
}

/// The feed at `now`, with the newest `cursor` rounds of the log and the starts the check of the confirmed programs
/// refused since the app started, `refused`.
pub fn feed(
    host: &ControllerHost,
    reads: &ConsoleReads,
    cursor: Option<u32>,
    now: &jiff::Zoned,
    refused: &[regia_runtime::programs::Refused],
) -> Result<ConsoleFeedView, String> {
    let folder: PathBuf = host.folder()?;
    let limit = cursor.unwrap_or(ROUNDS).clamp(1, ROUNDS_MAX) as usize;
    let mut rounds = rt::rounds(&folder, limit + 1);
    let more = rounds.len() > limit;
    if more {
        rounds.remove(0);
    }
    let store = host.store(&folder)?;
    let steps = rt::steps(&store)?;
    let locks = rt::locks(&store, &rt::known_projects(&steps, &rounds))?;
    let (budget, dossier, project_url) = reads.latest(&folder);
    let status = host.status();
    Ok(ConsoleFeedView {
        status: status_view(host, &status),
        rounds: rounds.iter().map(round_view).collect(),
        more,
        journal: host.journal().iter().map(journal_view).collect(),
        steps: steps.iter().map(step_view).collect(),
        locks: locks.iter().map(lock_view).collect(),
        budget: budget_view(budget),
        warnings: rt::controller_warnings(&folder, now).map(warnings_view),
        projects: projects_view(dossier, &rounds),
        project_url,
        refused: refused.iter().map(refused_view).collect(),
    })
}

/// Off the main thread: it waits for the controller's lock and reads the agents' settings.
#[tauri::command(async)]
pub fn get_controller_status(host: State<'_, ControllerHost>) -> ControllerStatusView {
    status_view(&host, &host.status())
}

/// Starting, resuming and a round ask the native confirmation first, with the workers' permission mode (§3.8, D1);
/// pausing and stopping only lessen what runs, and ask nothing. Off the main thread: the dialog runs there.
#[tauri::command(async)]
pub fn set_controller_state<R: Runtime>(
    app: AppHandle<R>,
    host: State<'_, ControllerHost>,
    store: State<'_, Store>,
    programs: State<'_, crate::programs::Programs>,
    action: ControllerAction,
) -> Result<ControllerStatusView, String> {
    let catalog = Catalog::new(store.load().speaks());
    if matches!(
        action,
        ControllerAction::Start | ControllerAction::Resume | ControllerAction::Round
    ) {
        // A program replaced since the last question is asked about before the controller starts (threat model T06).
        programs.before_gesture(programs.confirm_of(&app).as_ref(), &catalog);
    }
    let confirm: Arc<dyn Confirm> = host
        .confirm_override()
        .unwrap_or_else(|| Arc::new(Native { app: app.clone() }));
    let status = match action {
        ControllerAction::Start => host.start(confirm.as_ref(), &catalog),
        ControllerAction::Pause => host.pause(),
        ControllerAction::Resume => host.resume(Some(confirm.as_ref()), &catalog),
        ControllerAction::Stop => host.stop(),
        ControllerAction::Round => host.round(confirm.as_ref(), &catalog),
    }?;
    crate::tray::refresh(&app);
    Ok(status_view(&host, &status))
}

/// `session` let go for the window: the status after it, or why nothing changed, in the app's language.
fn let_go(
    host: &ControllerHost,
    session: &str,
    catalog: &Catalog,
) -> Result<ControllerStatusView, String> {
    let status = host
        .release_session(session)
        .map_err(|refused| match refused {
            rt::NotReleased::NotListed => catalog.message("console-release-not-listed"),
            rt::NotReleased::NotWritten(error) => error,
        })?;
    Ok(status_view(host, &status))
}

/// «I won't resume it» (#992), for a session the controller left to resume by hand and for nothing else: from its next
/// round the controller stops waiting for it, and starts agents again. No native question: it turns nothing on, ends no
/// chat and deletes nothing, and the window says what it does before the owner confirms. Off the main thread: it reads
/// and writes the disk.
#[tauri::command(async)]
pub fn release_session(
    host: State<'_, ControllerHost>,
    store: State<'_, Store>,
    session: String,
) -> Result<ControllerStatusView, String> {
    let_go(&host, &session, &Catalog::new(store.load().speaks()))
}

/// Off the main thread: the first read of the log and the registry takes a moment.
#[tauri::command(async)]
pub fn get_console_feed(
    host: State<'_, ControllerHost>,
    reads: State<'_, ConsoleReads>,
    programs: State<'_, crate::programs::Programs>,
    cursor: Option<u32>,
) -> Result<ConsoleFeedView, String> {
    feed(
        &host,
        &reads,
        cursor,
        &regia_core::time::Zone::System.now(),
        &programs.refused(),
    )
}

#[cfg(test)]
mod tests;
