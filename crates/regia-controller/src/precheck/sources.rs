//! The precheck's sources on the machine: the user's `gh` for the tracker, the state database, the
//! reports on disk, the budget policy, the user's consent to the usage probes and their cache, and the
//! user's git for the dossiers' warnings. The tick has a deadline, checked before each read of the tracker
//! and of a dossier.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeSet;
use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use chrono::{DateTime, Utc};
use regia_agents::{
    Env, Https, Platform, ProbeConsent, Settings, UsageProbes, WorkerBeat, WorkerThresholds,
    running_workers,
};
use regia_core::policy::{file_path, local_file_name, read_local};
use regia_core::{
    Policy, RawComment, Registry, Tracker, TrackerBinding, TrackerConfigV1, project_label_prefix,
};
use regia_git::{DossierProject, Warning, WarningsRequest, dossier_warnings};
use regia_github::GhTracker;
use regia_identity::{config_dir, prototype_env_var, state_dir};
use regia_store::{
    CursorName, LeaseEntry, LockStatus, ManualClock, ProjectId, ProviderUsage, Store, ViewField,
    WallTime, read_state_file, reports_folder,
};
use serde_json::{Map, Value, json};

use super::times::{self, Times};
use super::v1::format;
use super::{
    DossierRequest, DossierWarning, ExpiredLease, HeldLock, Issue, ObjectiveRegistry,
    RecentComment, Report, Sources,
};

/// How often the cache asks the probes, at most: the prototype's `BUDGET_MIN_INTERVALLO_S`.
const PROBE_INTERVAL_S: u64 = regia_store::MIN_INTERVAL_S;

/// How many of an issue's comments the precheck reads: its last ones, as the prototype's query asks.
const LAST_COMMENTS: usize = 100;

/// Below this many seconds before the tick's deadline the tracker is not read: the read fails instead.
const DEADLINE_MARGIN_S: f64 = 1.0;

pub struct LiveSources {
    /// Shared with the thread of a read that has a deadline of its own: the recent comments (#393).
    tracker: Arc<GhTracker>,
    binding: TrackerBinding,
    /// The tracker's owner, which a product the registry writes without one takes (the dossier's warnings).
    owner: String,
    /// The seconds the reads of the recent comments took in this tick, which share one cap.
    recent_spent: Cell<f64>,
    /// The thresholds of the workers, read once; and the read of the workers of this tick.
    thresholds: OnceCell<WorkerThresholds>,
    workers: RefCell<WorkersRead>,
    /// Opened before the tick, failing at its first read, where the prototype's state fails.
    store: Result<Store, String>,
    /// The state folder, where the budget policy's local override is read.
    state: Option<PathBuf>,
    started: Instant,
    deadline_s: f64,
    /// The clock, when the run fixes it.
    fixed: Option<WallTime>,
    /// What each read of the tick took, written when the tick's sources are dropped, if `REGIA_PRECHECK_TIMES` asks
    /// for it (#912).
    times: Times,
}

/// The dossier of the prototype, while the prototype exists: a second place for `tracker.json`, and the
/// home of the budget policy's file.
fn dossier_dir() -> Option<PathBuf> {
    std::env::var_os(prototype_env_var("HOME"))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// The sources of a tick that may take `deadline_s` seconds, with the state's clock fixed at `fixed` when
/// one is given.
///
/// # Errors
///
/// When the tracker's configuration cannot be read.
pub fn live_sources(deadline_s: f64, fixed: Option<WallTime>) -> Result<LiveSources, String> {
    live_sources_in(None, deadline_s, fixed)
}

/// As [`live_sources`], on the state folder `folder` when one is given, in place of the one the environment names:
/// a shadow run's copy, whose precheck writes its detector and its budget's cache there and never in the live
/// folder (ADR 0001 §7).
///
/// # Errors
///
/// When the tracker's configuration cannot be read.
pub fn live_sources_in(
    folder: Option<&Path>,
    deadline_s: f64,
    fixed: Option<WallTime>,
) -> Result<LiveSources, String> {
    let state = folder.map(Path::to_path_buf).or_else(state_dir);
    // An anchor that stops the file is said in the catalog's words (#750): the detail of the precheck's error.
    let config = TrackerConfigV1::load(
        state.as_deref(),
        dossier_dir().as_deref(),
        config_dir().as_deref(),
    )
    .map_err(|error| crate::detected(&error))?;
    let binding = TrackerBinding::new(&config).map_err(|error| crate::detected(&error))?;
    let store = match folder {
        Some(folder) => Store::at(folder),
        None => Store::open(),
    };
    let store = store
        .map_err(|error| error.to_string())
        .map(|store| match fixed {
            Some(at) => store.with_clock(ManualClock::fixed(at)),
            None => store,
        });
    let started = Instant::now();
    Ok(LiveSources {
        tracker: Arc::new(GhTracker::new(&config)),
        binding,
        owner: config.owner.clone(),
        recent_spent: Cell::new(0.0),
        thresholds: OnceCell::new(),
        workers: RefCell::new(WorkersRead::NotStarted),
        store,
        state,
        started,
        deadline_s,
        fixed,
        times: Times::new(started),
    })
}

/// The tick's times go where `REGIA_PRECHECK_TIMES` says, once its reads are over (#912).
impl Drop for LiveSources {
    fn drop(&mut self) {
        if let Some(target) = times::target() {
            let line = self.times.line(self.deadline_s, &self.tracker.calls_made());
            times::write(&target, &line);
        }
    }
}

/// The detail of a read: its pairs, as they go into the times' line.
fn detail<const N: usize>(pairs: [(&str, Value); N]) -> Map<String, Value> {
    pairs
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

/// The outcome of a read that answers or fails, in the times' word.
fn outcome_of<T, E>(result: &Result<T, E>) -> &'static str {
    if result.is_ok() { "ok" } else { "failed" }
}

/// The read of the workers of a tick (#210): not asked yet, going on in its thread until a moment, or ended.
enum WorkersRead {
    NotStarted,
    Running {
        answer: mpsc::Receiver<Result<Vec<WorkerBeat>, String>>,
        until: Instant,
    },
    Ended(Option<Vec<WorkerBeat>>),
}

/// The seconds a read of the recent comments may take (#393): its own cap, what is left of the tick's cap for all
/// of them, and what the tick's deadline leaves past its margin. Zero or less: no read.
fn recent_budget(left_s: f64, spent_s: f64) -> f64 {
    let words = &format().answers;
    words
        .recent_s
        .min(words.recent_total_s - spent_s)
        .min(left_s - words.recent_margin_s)
}

impl LiveSources {
    fn within_deadline(&self) -> Result<(), String> {
        let left = self.deadline_s - self.started.elapsed().as_secs_f64();
        if left <= DEADLINE_MARGIN_S {
            Err("the tick's deadline ran out".to_owned())
        } else {
            Ok(())
        }
    }

    fn store(&self) -> Result<&Store, String> {
        self.store.as_ref().map_err(Clone::clone)
    }

    fn now(&self) -> WallTime {
        self.fixed.unwrap_or_else(WallTime::now)
    }

    fn detector_cursor(project: &str) -> Result<(ProjectId, CursorName), String> {
        let id = ProjectId::new(project).map_err(|error| error.to_string())?;
        let name =
            CursorName::new(format().detector.cursor.clone()).map_err(|error| error.to_string())?;
        Ok((id, name))
    }
}

/// Whether the dossier is read with `left_s` seconds before the tick's deadline: not under the format's margin.
fn dossier_is_read(left_s: f64) -> bool {
    left_s >= format().dossier.left_min_s
}

/// What the line keeps of a warning of `regia-git`: its problem in the prototype's word, its branch and how far ahead
/// it is, its task, its repo, and whether a gate holds it.
fn compact_warning(warning: Warning) -> DossierWarning {
    let number = |value: Option<u64>| value.map(|value| i64::try_from(value).unwrap_or(i64::MAX));
    DossierWarning {
        problem: warning.problem.word().to_owned(),
        branch: warning.branch,
        ahead: number(warning.ahead),
        task: number(warning.task),
        repo: warning.repo,
        expected: warning.expected,
    }
}

/// An instant of the store's clock for the policy's override, which reads its expiry in chrono.
fn utc(at: WallTime) -> DateTime<Utc> {
    DateTime::from_timestamp_micros(at.unix_micros()).unwrap_or_default()
}

/// A lease's task as a number, when it is one: `3.0` is `3`, as Python's `in` finds it.
fn task_number(value: Option<&Value>) -> Option<u64> {
    let value = value?;
    value.as_u64().or_else(|| {
        value
            .as_f64()
            .filter(|number| number.fract() == 0.0 && *number >= 0.0)
            .map(|number| number as u64)
    })
}

/// Whether `name` is a report's: it ends in `.md`, without regard to case where the system's names have
/// none, as the prototype's pattern matches.
fn is_report(name: &str) -> bool {
    if cfg!(windows) {
        name.to_lowercase().ends_with(".md")
    } else {
        name.ends_with(".md")
    }
}

/// When a file was last written: the float of seconds Python makes of it, rounded to the microsecond as
/// `datetime.fromtimestamp` rounds it, so a date a step recorded reads back equal.
fn modified(path: &Path) -> Result<WallTime, String> {
    let at = std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let secs = match at.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs() as f64 + f64::from(after.subsec_nanos()) * 1e-9,
        Err(before) => -before.duration().as_secs_f64(),
    };
    WallTime::from_unix_secs_f64(secs)
        .ok_or_else(|| format!("{}: a date out of range", path.display()))
}

/// Each read, timed (#912): what the sources below read, and what it took.
impl Sources for LiveSources {
    fn issues(&self) -> Result<Vec<Issue>, String> {
        let begun = Instant::now();
        let read = self.read_issues();
        let issues = read.as_ref().map_or(0, Vec::len);
        let detail = detail([("issues", json!(issues))]);
        self.times
            .read("list", None, begun, outcome_of(&read), detail);
        read
    }

    fn comments(&self, number: u64) -> Result<Vec<RawComment>, String> {
        let begun = Instant::now();
        let read = self.read_comments(number);
        let comments = read.as_ref().map_or(0, Vec::len);
        let detail = detail([("issue", json!(number)), ("comments", json!(comments))]);
        self.times
            .read("comments", None, begun, outcome_of(&read), detail);
        read
    }

    fn recent_comments(&self, project: &str, since: WallTime) -> Option<Vec<RecentComment>> {
        let begun = Instant::now();
        let (read, outcome, detail) = self.read_recent_comments(project, since);
        self.times
            .read("recent", Some(project), begun, outcome, detail);
        read
    }

    fn worker_thresholds(&self) -> WorkerThresholds {
        self.read_worker_thresholds()
    }

    fn start_workers(&self, wanted: &BTreeSet<u64>, now: WallTime) {
        let begun = Instant::now();
        if let Some((outcome, detail)) = self.read_start_workers(wanted, now) {
            self.times
                .read("workers-start", None, begun, outcome, detail);
        }
    }

    fn workers(&self) -> Option<Vec<WorkerBeat>> {
        let begun = Instant::now();
        let (found, outcome) = self.read_workers();
        let detail = detail([("workers", json!(found.as_ref().map(Vec::len)))]);
        self.times
            .read("workers-wait", None, begun, outcome, detail);
        found
    }

    fn dossier_warnings(&self, request: &DossierRequest) -> Option<Vec<DossierWarning>> {
        let begun = Instant::now();
        let read = self.read_dossier_warnings(request);
        let outcome = if read.is_some() { "ok" } else { "skipped" };
        let detail = detail([("warnings", json!(read.as_ref().map(Vec::len)))]);
        self.times.read("dossier", None, begun, outcome, detail);
        read
    }

    fn events_cursor(&self, project: &str) -> Result<Value, String> {
        let begun = Instant::now();
        let read = self.read_events_cursor(project);
        let detail = detail([("read", json!("cursor"))]);
        self.times
            .read("state", Some(project), begun, outcome_of(&read), detail);
        read
    }

    fn lock(&self, project: &str) -> Result<Option<HeldLock>, String> {
        let begun = Instant::now();
        let read = self.read_lock(project);
        let detail = detail([("read", json!("lock"))]);
        self.times
            .read("state", Some(project), begun, outcome_of(&read), detail);
        read
    }

    fn signal(&self, project: &str, name: &str) -> Result<Value, String> {
        let begun = Instant::now();
        let read = self.read_signal(project, name);
        let detail = detail([("read", json!("signal"))]);
        self.times
            .read("state", Some(project), begun, outcome_of(&read), detail);
        read
    }

    fn expired_leases(&self) -> Result<Vec<ExpiredLease>, String> {
        let begun = Instant::now();
        let read = self.read_expired_leases();
        let detail = detail([("read", json!("leases"))]);
        self.times
            .read("state", None, begun, outcome_of(&read), detail);
        read
    }

    fn reports(&self, folder: &str) -> Result<Vec<Report>, String> {
        let begun = Instant::now();
        let read = self.read_reports(folder);
        let detail = detail([("reports", json!(read.as_ref().map_or(0, Vec::len)))]);
        self.times
            .read("reports", None, begun, outcome_of(&read), detail);
        read
    }

    fn policy(&self) -> Policy {
        let begun = Instant::now();
        let policy = self.read_policy();
        self.times.read("policy", None, begun, "ok", Map::new());
        policy
    }

    fn probe_consent(&self) -> Result<ProbeConsent, String> {
        let begun = Instant::now();
        let read = self.read_probe_consent();
        let detail = detail([("read", json!("consent"))]);
        self.times
            .read("budget", None, begun, outcome_of(&read), detail);
        read
    }

    fn platform(&self) -> Platform {
        Platform::current()
    }

    fn claude_usage(&self) -> Result<Option<ProviderUsage>, String> {
        let begun = Instant::now();
        let read = self.read_claude_usage();
        let detail = detail([("read", json!("usage"))]);
        self.times
            .read("budget", None, begun, outcome_of(&read), detail);
        read
    }

    fn detector(&self, project: &str) -> Result<Value, String> {
        let begun = Instant::now();
        let read = self.read_detector(project);
        let detail = detail([("read", json!("detector"))]);
        self.times
            .read("state", Some(project), begun, outcome_of(&read), detail);
        read
    }

    fn write_detector(&self, project: &str, value: Value) -> Result<(), String> {
        let begun = Instant::now();
        let written = self.write_detector_row(project, value);
        let detail = detail([("read", json!("detector-write"))]);
        self.times
            .read("state", Some(project), begun, outcome_of(&written), detail);
        written
    }
}

/// The reads themselves.
impl LiveSources {
    fn read_issues(&self) -> Result<Vec<Issue>, String> {
        self.within_deadline()?;
        let raw = self
            .tracker
            .open_issues()
            .map_err(|error| error.to_string())?;
        let mut issues = Vec::with_capacity(raw.len());
        for mut issue in raw {
            let body = std::mem::take(&mut issue.body);
            // An option the configuration does not bind is no status the precheck knows: such an issue is
            // neither active nor an event, as a name the prototype does not know.
            let option = issue.status_option_id.take();
            let number = issue.number;
            let mut task = self
                .binding
                .resolve(issue)
                .map_err(|error| error.to_string())?;
            task.status = self
                .binding
                .status(number, option.as_deref())
                .ok()
                .flatten();
            let registry = task.objective.then(|| {
                let registry = Registry::parse(&body);
                let raw = |key: &str| registry.get(key).map(str::to_owned);
                let words = &format().dossier;
                ObjectiveRegistry {
                    wip: registry.wip().map(str::to_owned),
                    priority: registry.priority().map(str::to_owned),
                    folder: registry.folder().map(str::to_owned),
                    repo: raw(&words.repo_key),
                    products: raw(&words.products_key),
                    sites: raw(&words.sites_key),
                }
            });
            issues.push(Issue { task, registry });
        }
        Ok(issues)
    }

    fn read_comments(&self, number: u64) -> Result<Vec<RawComment>, String> {
        self.within_deadline()?;
        match self
            .tracker
            .comments(number)
            .map_err(|error| error.to_string())?
        {
            Some(mut comments) => {
                let skip = comments.len().saturating_sub(LAST_COMMENTS);
                comments.drain(..skip);
                Ok(comments)
            }
            None => Err(format!("the tracker has no issue #{number}")),
        }
    }

    /// The prototype's `commenti_recenti` through the read of the checks, which takes every issue updated in the
    /// window and pages through them, kept to those with the project's label: what the prototype asks for, without
    /// its cap of the hundred issues updated last. The read runs in a thread with its deadline; past it, or when it
    /// fails, there is no answer, and the thread is left to end with the process. With the answer, the times' word for
    /// how it went and what it read.
    fn read_recent_comments(
        &self,
        project: &str,
        since: WallTime,
    ) -> (Option<Vec<RecentComment>>, &'static str, Map<String, Value>) {
        let spent = self.recent_spent.get();
        let budget = recent_budget(
            self.deadline_s - self.started.elapsed().as_secs_f64(),
            spent,
        );
        if budget <= 0.0 {
            return (None, "skipped", detail([("budget_s", json!(budget))]));
        }
        let Some(since) = DateTime::<Utc>::from_timestamp_micros(since.unix_micros()) else {
            return (None, "failed", detail([("budget_s", json!(budget))]));
        };
        let (tracker, (sender, receiver)) = (Arc::clone(&self.tracker), mpsc::channel());
        let begun = Instant::now();
        thread::spawn(move || {
            let _ = sender.send(tracker.recent_comments(since));
        });
        let answer = receiver.recv_timeout(Duration::from_secs_f64(budget));
        self.recent_spent.set(spent + begun.elapsed().as_secs_f64());
        let issues = match answer {
            Err(_) => return (None, "cut", detail([("budget_s", json!(budget))])),
            Ok(Err(_)) => return (None, "failed", detail([("budget_s", json!(budget))])),
            Ok(Ok(issues)) => issues,
        };
        let read = issues.len();
        let label = format!("{}{project}", project_label_prefix());
        let mine: Vec<_> = issues
            .into_iter()
            .filter(|issue| issue.labels.contains(&label))
            .collect();
        let kept = mine.len();
        let comments = mine
            .into_iter()
            .flat_map(|issue| {
                let number = issue.number;
                issue.comments.into_iter().filter_map(move |comment| {
                    Some(RecentComment {
                        number,
                        id: comment.id?,
                        created_at: comment.created_at,
                        body: comment.body,
                    })
                })
            })
            .collect();
        let detail = detail([
            ("budget_s", json!(budget)),
            ("issues", json!(read)),
            ("kept", json!(kept)),
        ]);
        (Some(comments), "ok", detail)
    }

    /// The prototype's `carica_soglia_s` and `carica_blocco_s`, on its file while the prototype exists.
    fn read_worker_thresholds(&self) -> WorkerThresholds {
        *self.thresholds.get_or_init(|| {
            let text = dossier_dir().and_then(|dossier| {
                std::fs::read_to_string(dossier.join(WorkerThresholds::FILE)).ok()
            });
            WorkerThresholds::from_policy(text.as_deref())
        })
    }

    /// The prototype's `_avvia_battiti`: the agents' app's adapter in a thread, with what the tick's deadline leaves it past its
    /// margin, at most its own cap. Once a tick: a read that did not start does not start later. The times' word for what
    /// it did, when it was asked for the first time.
    fn read_start_workers(
        &self,
        wanted: &BTreeSet<u64>,
        now: WallTime,
    ) -> Option<(&'static str, Map<String, Value>)> {
        let mut read = self.workers.borrow_mut();
        if !matches!(*read, WorkersRead::NotStarted) {
            return None;
        }
        let words = &format().workers;
        let budget = words
            .read_s
            .min(self.deadline_s - self.started.elapsed().as_secs_f64() - words.margin_s);
        let asked = detail([("tasks", json!(wanted.len())), ("budget_s", json!(budget))]);
        if wanted.is_empty() || budget <= 0.0 {
            *read = WorkersRead::Ended(None);
            return Some(("skipped", asked));
        }
        let deadline = Instant::now() + Duration::from_secs_f64(budget);
        let (sender, answer) = mpsc::channel();
        let (wanted, thresholds) = (wanted.clone(), self.read_worker_thresholds());
        thread::spawn(move || {
            let _ = sender.send(running_workers(&wanted, thresholds, now, deadline));
        });
        *read = WorkersRead::Running {
            answer,
            until: deadline + Duration::from_secs_f64(words.grace_s),
        };
        Some(("started", asked))
    }

    /// The prototype's `_battiti`, the collection: waited for until the read's deadline and its grace, once. With the
    /// times' word for how the wait ended.
    fn read_workers(&self) -> (Option<Vec<WorkerBeat>>, &'static str) {
        let mut read = self.workers.borrow_mut();
        let (found, outcome) = match std::mem::replace(&mut *read, WorkersRead::Ended(None)) {
            WorkersRead::NotStarted => (None, "not-started"),
            WorkersRead::Running { answer, until } => {
                match answer.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(Ok(found)) => (Some(found), "ok"),
                    Ok(Err(_)) => (None, "failed"),
                    Err(_) => (None, "cut"),
                }
            }
            WorkersRead::Ended(found) => (found, "again"),
        };
        *read = WorkersRead::Ended(found.clone());
        (found, outcome)
    }

    /// The prototype's `_dossier_da_regia`: the warnings of `regia-git`, local git only, for the project's folder, its repo,
    /// its products with their sites and the tasks in progress, with no id, as the prototype asks them. Too close to the
    /// tick's deadline they are not read; past it no call of git starts, and each call that would is a warning.
    fn read_dossier_warnings(&self, request: &DossierRequest) -> Option<Vec<DossierWarning>> {
        let left = self.deadline_s - self.started.elapsed().as_secs_f64();
        if !dossier_is_read(left) {
            return None;
        }
        let project = DossierProject {
            id: None,
            folder: Some(request.folder.clone()),
            repo: request.repo.clone(),
            products: request.products.clone(),
            sites: request.sites.clone(),
        };
        let deadline = Duration::try_from_secs_f64(self.deadline_s.max(0.0))
            .ok()
            .and_then(|after| self.started.checked_add(after));
        let asked = WarningsRequest {
            projects: vec![project],
            deadline,
            in_progress: request.in_progress.clone(),
            owner: Some(self.owner.clone()),
        };
        Some(
            dossier_warnings(&asked)
                .into_iter()
                .map(compact_warning)
                .collect(),
        )
    }

    fn read_events_cursor(&self, project: &str) -> Result<Value, String> {
        let id = ProjectId::new(project).map_err(|error| error.to_string())?;
        self.store()?
            .cursor(&id, &CursorName::events())
            .map_err(|error| error.to_string())
    }

    fn read_lock(&self, project: &str) -> Result<Option<HeldLock>, String> {
        let id = ProjectId::new(project).map_err(|error| error.to_string())?;
        let field =
            |view: &regia_store::LockView, field| view.field(field).cloned().unwrap_or(Value::Null);
        Ok(
            match self
                .store()?
                .lock_status(&id)
                .map_err(|error| error.to_string())?
            {
                LockStatus::Held(view) => Some(HeldLock {
                    contended: false,
                    holder: field(&view, ViewField::Holder),
                    taken_at: field(&view, ViewField::TakenAt),
                    renewed_at: field(&view, ViewField::RenewedAt),
                    expires_at: field(&view, ViewField::ExpiresAt),
                }),
                LockStatus::Contended => Some(HeldLock {
                    contended: true,
                    ..HeldLock::default()
                }),
                LockStatus::Free | LockStatus::Expired(_) | LockStatus::Unreadable => None,
            },
        )
    }

    fn read_signal(&self, project: &str, name: &str) -> Result<Value, String> {
        let id = ProjectId::new(project).map_err(|error| error.to_string())?;
        let name = CursorName::new(name).map_err(|error| error.to_string())?;
        self.store()?
            .cursor(&id, &name)
            .map_err(|error| error.to_string())
    }

    fn read_expired_leases(&self) -> Result<Vec<ExpiredLease>, String> {
        let leases = self
            .store()?
            .leases(true)
            .map_err(|error| error.to_string())?;
        Ok(leases
            .into_iter()
            .map(|entry| match entry {
                LeaseEntry::Lease(view) => ExpiredLease {
                    task: task_number(view.task()),
                    project: view.project().map(str::to_owned),
                },
                LeaseEntry::Unreadable { task } => ExpiredLease {
                    task: task_number(Some(&task)),
                    project: None,
                },
            })
            .collect())
    }

    fn read_reports(&self, folder: &str) -> Result<Vec<Report>, String> {
        let dir = reports_folder(Path::new(folder));
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let entries = std::fs::read_dir(&dir)
            .map_err(|error| format!("reports not readable in {}: {error}", dir.display()))?;
        let mut reports = Vec::new();
        for entry in entries {
            let entry = entry
                .map_err(|error| format!("reports not readable in {}: {error}", dir.display()))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_report(&name) {
                reports.push(Report {
                    modified: modified(&entry.path())?,
                    name,
                });
            }
        }
        reports.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(reports)
    }

    /// The prototype's `carica`: the dossier's file, else the defaults, and the override of the state
    /// folder, in the machine's time zone. A state folder that does not resolve has no override.
    fn read_policy(&self) -> Policy {
        let file = match dossier_dir() {
            Some(dossier) => Policy::from_file(std::fs::read(dossier.join(file_path()))),
            None => Policy::defaults(),
        };
        let Some(folder) = &self.state else {
            return file;
        };
        file.with_local(read_local(
            read_state_file(folder, local_file_name()),
            utc(self.now()),
            &chrono::Local,
        ))
    }

    /// The consent in the user's settings, in the configuration folder of every command: `config_dir`, which
    /// `REGIA_CONFIG_DIR` moves (#466/V10).
    fn read_probe_consent(&self) -> Result<ProbeConsent, String> {
        let Some(dir) = config_dir() else {
            return Ok(ProbeConsent::Refused);
        };
        Settings::load(&dir)
            .map(|settings| settings.probe_consent())
            .map_err(|error| error.to_string())
    }

    fn read_claude_usage(&self) -> Result<Option<ProviderUsage>, String> {
        let store = self.store()?;
        let probes = UsageProbes::new(
            self.read_probe_consent()?,
            Env::of_this_process(),
            Https::new(),
        );
        let probes = match self.fixed {
            Some(at) => probes.with_clock(ManualClock::fixed(at)),
            None => probes,
        };
        let reading = store
            .budget(PROBE_INTERVAL_S, false, || {
                Ok::<_, Infallible>(probes.read())
            })
            .map_err(|error| error.to_string())?;
        Ok(reading.provider(&format().budget.provider).cloned())
    }

    fn read_detector(&self, project: &str) -> Result<Value, String> {
        let (id, name) = Self::detector_cursor(project)?;
        self.store()?
            .cursor(&id, &name)
            .map_err(|error| error.to_string())
    }

    fn write_detector_row(&self, project: &str, value: Value) -> Result<(), String> {
        let (id, name) = Self::detector_cursor(project)?;
        self.store()?
            .write_cursor(&id, &name, value)
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lease_s_task_is_a_whole_number() {
        assert_eq!(task_number(Some(&Value::from(3))), Some(3));
        assert_eq!(task_number(Some(&Value::from(3.0))), Some(3));
        assert_eq!(task_number(Some(&Value::from(3.5))), None);
        assert_eq!(task_number(Some(&Value::from("3"))), None);
        assert_eq!(task_number(None), None);
    }

    /// The prototype's tests of a slow tracker and of several slow projects (`test_precheck_risposte.py`), in their
    /// sums: a read's own cap, the tick's cap shared by every project, the deadline's margin.
    #[test]
    fn the_recent_comments_share_one_cap_and_keep_off_the_deadline() {
        assert!(
            (recent_budget(100.0, 0.0) - 12.0).abs() < 1e-9,
            "a read's own cap"
        );
        assert!(
            (recent_budget(100.0, 10.0) - 5.0).abs() < 1e-9,
            "what the tick's cap leaves"
        );
        assert!(recent_budget(100.0, 15.0) <= 0.0, "the tick's cap spent");
        assert!(
            (recent_budget(25.0, 0.0) - 5.0).abs() < 1e-9,
            "the deadline's margin"
        );
        assert!(recent_budget(20.0, 0.0) <= 0.0, "too close to the deadline");
    }

    /// The prototype's tests of the deadline's margin (`test_dossier_avvisi.py`): with less than 5 s left the dossier is
    /// not read, with more it is.
    #[test]
    fn the_dossier_is_not_read_too_close_to_the_deadline() {
        assert!(
            !dossier_is_read(1.0)
                && !dossier_is_read(4.999)
                && !dossier_is_read(0.0)
                && !dossier_is_read(-3.0)
        );
        assert!(dossier_is_read(5.0) && dossier_is_read(90.0));
    }

    /// A warning of `regia-git` keeps in the line what `_dossier_compatto` keeps, with the word of the precheck's format
    /// for a worker's branch.
    #[test]
    fn a_warning_of_the_dossier_kept_for_the_line() {
        assert_eq!(
            regia_git::Problem::BranchNotPushed.word(),
            format().dossier.branch_not_pushed,
            "the two formats agree"
        );
        let warning = Warning {
            project: None,
            folder: "f".to_owned(),
            problem: regia_git::Problem::BranchNotPushed,
            branch: Some("b".to_owned()),
            ahead: Some(2),
            detail: Some("d".to_owned()),
            repo: Some("o/r".to_owned()),
            task: Some(7),
            never_pushed: Some(true),
            expected: true,
            site: false,
        };
        let kept = compact_warning(warning);
        let wanted = DossierWarning {
            problem: format().dossier.branch_not_pushed.clone(),
            branch: Some("b".to_owned()),
            ahead: Some(2),
            task: Some(7),
            repo: Some("o/r".to_owned()),
            expected: true,
        };
        assert_eq!(kept, wanted);
    }

    #[test]
    fn a_report_is_a_markdown_file() {
        assert!(is_report("2026-01-10-3-x.md"));
        assert!(!is_report("2026-01-10-3-x.txt"));
        assert_eq!(is_report("X.MD"), cfg!(windows), "the system's case rule");
    }
}
