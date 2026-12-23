//! The dailies (#479; F220–F227, F271 and F272 of the inventory), wired as `load_brief` is: the configuration, its
//! binding, the tracker read once with its closed issues, the brief of the open ones, the registry's projects, each
//! project's facts since its start (`moviola::collect` of #492, through the dossier's git) and the core's story
//! (`regia_core::daily`); then the closing note, written once in the regia's home and committed alone
//! (`regia_git::sync_only`). Nothing here takes a lock, opens a step or starts a worker (the reference's §6).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use regia_core::daily::{
    self, Applied, Choice, GOAL_ROOM, InBrief, Left, NoteInput, ProjectSince, ProjectStory,
    QueueItem, Reply, ReportLine, since_of,
};
use regia_core::moviola::{self, LinkSettings, ProjectGit};
use regia_core::{
    Brief, BriefOptions, IssueState, RawIssue, Registry, Status, Task, Tracker, TrackerBinding,
    TrackerConfigV1, build_brief, parse_date, project_entry,
};
use regia_git::{Checkpoint, Git, sync_only};
pub use regia_git::{DossierSync, Outcome};
use regia_github::GhTracker;
use regia_identity::{PRODUCT_NAME, config_dir, env_var, prototype_env_var, state_dir};

use crate::{BriefError, dossier_dir};

/// «What it is about» of a task of the queue (§3): what its spec wants, and what came of its newest report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    pub goal: Option<String>,
    pub report: Option<ReportLine>,
}

/// Why a project's story was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// The registry names a folder that is not on this machine.
    NoFolder,
    /// Its facts did not read, as the moviola says why.
    Failed(String),
}

/// The dailies as they open: read once, and kept by the app until they close, so the note says what was shown.
#[derive(Debug, Clone)]
pub struct DailyRead {
    pub brief: Brief,
    /// The instant the dailies opened: its UTC minute names the note (§1.1, §7).
    pub opened: DateTime<Utc>,
    /// The regia's home, where the notes are: none when it is not known.
    pub home: Option<PathBuf>,
    /// The newest note, by name: the start of the projects it covers.
    pub last_note: Option<String>,
    /// Each project's start, in the registry's order.
    pub since: Vec<ProjectSince>,
    /// The stories of the projects with news, in the registry's order.
    pub stories: Vec<ProjectStory>,
    pub idle: Vec<String>,
    pub unread: Vec<(String, Unread)>,
    /// «What it is about» of each task of the queue, by number.
    pub about: BTreeMap<u64, About>,
    /// The tasks of the queue as the note names them, by number.
    pub items: BTreeMap<u64, QueueItem>,
    /// The open tasks each task of the queue blocks, by its number (§5, «Non farlo»).
    pub blocking: BTreeMap<u64, Vec<QueueItem>>,
}

/// The notes' folder in the regia's home.
pub fn notes_folder(home: &Path) -> PathBuf {
    home.join(&daily::words().note.folder)
}

/// The dossier's git, through `regia-git`: what a project's facts need.
struct DossierGit(Option<Git>);

impl ProjectGit for DossierGit {
    fn log(&self, folder: &Path) -> Option<String> {
        self.0.as_ref()?.commit_log(folder)
    }

    fn has_commit(&self, folder: &Path, hash: &str) -> bool {
        self.0
            .as_ref()
            .is_some_and(|git| git.has_commit(folder, hash))
    }

    fn full_hash(&self, folder: &Path, hash: &str) -> Option<String> {
        self.0.as_ref()?.commit_hash(folder, hash)
    }
}

/// A project of the registry: its id, and its folder as the registry writes it.
struct Entry {
    id: String,
    folder: String,
}

/// The registry's projects, from the Objectives among `issues`, in the tracker's order: the first of two entries with
/// one id is kept, as `registry_projects` keeps it.
fn registry(issues: &[(Task, String)], owner: &str) -> Result<Vec<Entry>, regia_core::EntryError> {
    let mut out: Vec<Entry> = Vec::new();
    for (task, body) in issues {
        if !task.objective || task.state != IssueState::Open {
            continue;
        }
        let entry = project_entry(task, &Registry::parse(body), owner)?;
        let text = |key: &str| {
            entry
                .get(key)
                .and_then(|value| value.as_str())
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        if let Some(id) = text("id")
            && !out.iter().any(|known| known.id == id)
        {
            out.push(Entry {
                id,
                folder: text("folder").unwrap_or_default(),
            });
        }
    }
    Ok(out)
}

/// The last milestone's «in brief», when the project's moviola has one.
fn in_brief(folder: &Path) -> Option<InBrief> {
    let last = moviola::read_milestones(folder).ok()?.pop()?;
    let text = moviola::snapshot(folder, &last.id).ok()??.in_brief?;
    Some(InBrief { text, at: last.ts })
}

fn item(task: &Task) -> QueueItem {
    QueueItem {
        number: task.number,
        title: task.title.clone(),
        url: (!task.url.is_empty()).then(|| task.url.clone()),
    }
}

/// What the dailies need from `issues`, the tracker's, open and closed: the brief of the open ones, each project's
/// story since its start (`notes` give the starts), «what it is about» of the queue. `git` reads each dossier's
/// commits; `links` give an issue its address when the tracker gave none.
#[allow(
    clippy::too_many_arguments,
    reason = "the parts the composition takes from the environment, one by one, so a test gives its own"
)]
pub fn compose(
    raw: Vec<RawIssue>,
    binding: &TrackerBinding,
    owner: &str,
    links: &LinkSettings,
    git: &dyn ProjectGit,
    home: Option<&Path>,
    options: &BriefOptions,
    now: DateTime<Utc>,
) -> Result<DailyRead, BriefError> {
    let mut issues: Vec<(Task, String)> = Vec::with_capacity(raw.len());
    for mut issue in raw {
        let body = std::mem::take(&mut issue.body);
        issues.push((binding.resolve(issue)?, body));
    }
    let open: Vec<Task> = issues
        .iter()
        .filter(|(task, _)| task.state == IssueState::Open)
        .map(|(task, _)| task.clone())
        .collect();
    let brief = build_brief(open.clone(), binding, options);
    let entries = registry(&issues, owner).map_err(|error| {
        BriefError::Tracker(regia_core::TrackerError::Unavailable(error.to_string()))
    })?;
    let ids: Vec<String> = entries.iter().map(|entry| entry.id.clone()).collect();
    let notes = match home {
        Some(home) => daily::read_notes(&notes_folder(home)).unwrap_or_default(),
        None => Vec::new(),
    };
    let since = since_of(&ids, &notes, now);
    let known = |number: u64| issues.iter().any(|(task, _)| task.number == number);
    let (mut stories, mut idle, mut unread) = (Vec::new(), Vec::new(), Vec::new());
    for (entry, start) in entries.iter().zip(&since) {
        let folder = Path::new(&entry.folder);
        if entry.folder.is_empty() || !folder.is_dir() {
            unread.push((entry.id.clone(), Unread::NoFolder));
            continue;
        }
        let records: Vec<_> = issues
            .iter()
            .filter(|(task, _)| task.project.as_deref() == Some(entry.id.as_str()))
            .map(|(task, _)| moviola::issue_record(task))
            .collect();
        match moviola::collect(
            &entry.id,
            folder,
            Some(&start.text()),
            &records,
            now,
            links,
            git,
        ) {
            Ok(facts) => {
                let story =
                    daily::story_of(&facts, start.clone(), folder, &known, in_brief(folder));
                if story.has_news() {
                    stories.push(story);
                } else {
                    idle.push(entry.id.clone());
                }
            }
            Err(error) => unread.push((entry.id.clone(), Unread::Failed(error.to_string()))),
        }
    }
    let folder_of = |project: Option<&str>| {
        let entry = entries
            .iter()
            .find(|entry| Some(entry.id.as_str()) == project)?;
        let folder = PathBuf::from(&entry.folder);
        folder.is_dir().then_some(folder)
    };
    let mut about = BTreeMap::new();
    let mut items = BTreeMap::new();
    let mut blocking = BTreeMap::new();
    for waiting in brief.waiting_on_owner.iter().chain(&brief.session) {
        let number = waiting.task.number;
        let body = issues
            .iter()
            .find(|(task, _)| task.number == number)
            .map_or("", |(_, body)| body.as_str());
        let report = folder_of(waiting.task.project.as_deref())
            .and_then(|folder| daily::latest_report(&folder, number).ok().flatten());
        about.insert(
            number,
            About {
                goal: daily::goal_of(body, GOAL_ROOM),
                report,
            },
        );
        items.insert(number, item(&waiting.task));
        let blocked: Vec<QueueItem> = open
            .iter()
            .filter(|task| task.blocked_by.iter().any(|(by, _)| *by == number))
            .map(item)
            .collect();
        if !blocked.is_empty() {
            blocking.insert(number, blocked);
        }
    }
    Ok(DailyRead {
        brief,
        opened: now,
        home: home.map(Path::to_path_buf),
        last_note: notes.last().map(|note| note.name.clone()),
        since,
        stories,
        idle,
        unread,
        about,
        items,
        blocking,
    })
}

/// The dailies of this machine, read now: the configuration, `gh`, the regia's home and the dossiers' git. The brief's
/// day follows `REGIA_TODAY`, as `load_brief`'s.
pub fn read_dailies(now: DateTime<Utc>) -> Result<DailyRead, BriefError> {
    let mut options = BriefOptions::default();
    let name = env_var("TODAY");
    if let Ok(value) = std::env::var(&name) {
        options.today = Some(parse_date(&value).ok_or(BriefError::Today { name, value })?);
    }
    let config = TrackerConfigV1::load(
        state_dir().as_deref(),
        dossier_dir().as_deref(),
        config_dir().as_deref(),
    )?;
    let binding = TrackerBinding::new(&config)?;
    let raw = GhTracker::new(&config).all_issues()?;
    let links = LinkSettings {
        owner: Some(config.owner.clone()),
        repo: Some(config.repo.clone()),
        project_url: config.project_url.clone(),
        remote: None,
    };
    compose(
        raw,
        &binding,
        &config.owner,
        &links,
        &DossierGit(Git::resolve().ok()),
        dossier_dir().as_deref(),
        &options,
        now,
    )
}

/// A decision of the decisions' journal, as the note needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub number: u64,
    pub choice: Choice,
    pub applied: Applied,
}

/// The queue of the dailies, in the order the brief shows it (§3): the waiting tasks that need no session, then those
/// that need one, each group in the core's order.
pub fn queue(brief: &Brief) -> Vec<u64> {
    let session: BTreeSet<u64> = brief
        .session
        .iter()
        .map(|entry| entry.task.number)
        .collect();
    let (short, long): (Vec<u64>, Vec<u64>) = brief
        .waiting_on_owner
        .iter()
        .map(|entry| entry.task.number)
        .partition(|number| !session.contains(number));
    short.into_iter().chain(long).collect()
}

/// The closing note of the dailies, and what it counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closing {
    /// The note's name: the UTC minute the dailies opened.
    pub name: String,
    pub text: String,
    /// The decisions that reached the tracker, all of them or their comment alone.
    pub applied: usize,
    /// The tasks still in the queue.
    pub left: usize,
}

/// Whether a decision reached the tracker: all of it, or its comment alone.
fn reached(applied: &Applied) -> bool {
    matches!(applied, Applied::Written { .. } | Applied::Partial { .. })
}

/// The closing note of `read`, the dailies as they opened (§7). `answers` are the journal's decisions since then,
/// oldest first; `deferred` and `discussed` are the tasks the owner deferred or took to a chat. A task's answer is, in
/// this order: the newest decision that reached the tracker, so an attempt the core refused after it (changed
/// meanwhile, or no longer waiting: a task is never decided twice) does not hide it, and neither does a deferral
/// (#439/D10); the chat; the deferral; the newest decision that reached nothing, declined, changed or failed. Every
/// task but the first kind stays in the queue (§5), as the webview counts it (#439/D22). A number that is not in the
/// queue is not the dailies': the note leaves it out.
pub fn closing(
    read: &DailyRead,
    answers: &[Answer],
    deferred: &[u64],
    discussed: &[u64],
) -> Closing {
    let (mut answered, mut left, mut orphaned, mut applied) =
        (Vec::new(), Vec::new(), Vec::new(), 0);
    for number in queue(&read.brief) {
        let Some(item) = read.items.get(&number) else {
            continue;
        };
        let mut of_task = answers
            .iter()
            .rev()
            .filter(|answer| answer.number == number);
        let attempt = of_task.clone().next();
        let decided = |answer: &Answer| Reply::Decided {
            choice: answer.choice.clone(),
            applied: answer.applied.clone(),
        };
        if let Some(answer) = of_task.find(|answer| reached(&answer.applied)) {
            applied += 1;
            if let Applied::Written {
                status: Some(Status::Discarded),
                ..
            } = answer.applied
            {
                for blocked in read.blocking.get(&number).into_iter().flatten() {
                    orphaned.push((blocked.clone(), number));
                }
            }
            answered.push((item.clone(), decided(answer)));
        } else if discussed.contains(&number) {
            answered.push((item.clone(), Reply::Discussed));
            left.push((item.clone(), Left::Discussed));
        } else if deferred.contains(&number) {
            answered.push((item.clone(), Reply::Deferred));
            left.push((item.clone(), Left::Deferred));
        } else if let Some(answer) = attempt {
            answered.push((item.clone(), decided(answer)));
            left.push((item.clone(), Left::NotApplied));
        } else {
            left.push((item.clone(), Left::NotReached));
        }
    }
    let unread: Vec<(String, String)> = read
        .unread
        .iter()
        .map(|(project, why)| {
            let why = match why {
                Unread::NoFolder => daily::words().story.no_folder.clone(),
                Unread::Failed(reason) => reason.clone(),
            };
            (project.clone(), why)
        })
        .collect();
    let input = NoteInput {
        opened: read.opened,
        since: &read.since,
        perimeter: None,
        stories: &read.stories,
        idle: &read.idle,
        unread: &unread,
        answered: &answered,
        left: &left,
        orphaned: &orphaned,
    };
    Closing {
        name: daily::note_name(read.opened),
        text: daily::render_note(&input),
        applied,
        left: left.len(),
    }
}

/// Why the note was not written.
#[derive(Debug, thiserror::Error)]
pub enum CloseError {
    /// No home is known for the notes.
    #[error("the regia's home is not known: set {0} to the folder of its dossier")]
    NoHome(String),
    /// A note of that minute is there already: those dailies are closed, and a note is never written twice.
    #[error("the note {0} is there already: these dailies are closed")]
    Exists(String),
    #[error("the note {name} was not written: {source}")]
    Write {
        name: String,
        source: std::io::Error,
    },
}

/// The message of the note's commit: the product, the format's word and the note's minute.
pub fn commit_message(name: &str) -> String {
    let stamp = name
        .strip_suffix(&daily::words().note.extension)
        .unwrap_or(name);
    format!("{PRODUCT_NAME}: {} {stamp}", daily::words().note.commit)
}

/// Writes the note `text`, named `name`, in the notes' folder of `home`, only if no note has that name, then commits
/// and pushes it alone with the user's git (§7: never `checkpoint`, which would take the dossier's state and decisions
/// along). The outcome of the commit is git's, as `checkpoint` reports it; a commit that does not go leaves the note
/// written.
pub fn write_note_in(home: &Path, name: &str, text: &str) -> Result<DossierSync, CloseError> {
    let folder = notes_folder(home);
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(&folder)?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(folder.join(name))?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    };
    match write() {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(CloseError::Exists(name.to_owned()));
        }
        Err(source) => {
            return Err(CloseError::Write {
                name: name.to_owned(),
                source,
            });
        }
    }
    let file = format!("{}/{name}", daily::words().note.folder);
    let message = commit_message(name);
    let folder_text = home.to_string_lossy().into_owned();
    let request = Checkpoint {
        folder: &folder_text,
        message: &message,
        files: &[file],
        date: None,
    };
    Ok(sync_only(&request, &|_| false))
}

/// [`write_note_in`] in the regia's home of this machine.
pub fn write_note(name: &str, text: &str) -> Result<DossierSync, CloseError> {
    let home = dossier_dir().ok_or_else(|| CloseError::NoHome(prototype_env_var("HOME")))?;
    write_note_in(&home, name, text)
}
