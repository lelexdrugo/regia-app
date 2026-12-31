//! The dailies (#479; F220–F227, F271 and F272 of the inventory), wired as `load_brief` is: the configuration, its
//! binding, the tracker read once with its closed issues, the brief of the open ones, the registry's projects, each
//! project's facts since its start (`moviola::collect` of #492, through the dossier's git) and the core's story
//! (`regia_core::daily`); then the closing note, written once in the folder that holds the notes, the prototype's or
//! the desk's (`notes_home`, #975), and committed alone (`regia_git::sync_only`). Nothing here takes a lock, opens a
//! step or starts a worker (the reference's §6).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use regia_core::daily::{
    self, Applied, Choice, GOAL_ROOM, InBrief, Left, NoteFile, NoteInput, ProjectSince,
    ProjectStory, QueueItem, Reply, ReportLine, Told, since_of,
};
use regia_core::decision::waiting_on;
use regia_core::moviola::{self, LinkSettings, ProjectGit};
use regia_core::{
    Brief, BriefOptions, IssueState, RawIssue, Registry, Status, Task, Tracker, TrackerBinding,
    TrackerConfigV1, build_brief, parse_date, project_entry,
};
use regia_git::{Checkpoint, Git, is_repo, sync_only};
pub use regia_git::{DossierSync, Outcome};
use regia_github::GhTracker;
use regia_identity::{PRODUCT_NAME, env_var};

use crate::BriefError;
use crate::setup::{Machine, installed_desk};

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

/// The folder that holds the notes, and whose it is (`notes_home`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotesHome {
    /// The prototype's, which `REGIA_HOME` names.
    Prototype(PathBuf),
    /// The desk's, there when it was found: a repo or not, and never made in its place.
    Desk(PathBuf),
}

impl NotesHome {
    #[must_use]
    pub fn folder(&self) -> &Path {
        match self {
            NotesHome::Prototype(folder) | NotesHome::Desk(folder) => folder,
        }
    }
}

/// The dailies as they open: read once, and kept by the app until they close, so the note says what was shown.
#[derive(Debug, Clone)]
pub struct DailyRead {
    pub brief: Brief,
    /// The instant the dailies opened: its UTC minute names the note (§1.1, §7).
    pub opened: Timestamp,
    /// The folder that holds the notes, found once, when the dailies open: the note they close with goes there. None
    /// when this computer has none.
    pub home: Option<NotesHome>,
    /// The newest note, by name: the start of the projects it covers.
    pub last_note: Option<String>,
    /// The notes of `home`, by name: where each project starts, and the answers they have already (#966).
    pub notes: Vec<NoteFile>,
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
    /// The tracker's tasks, open and closed: an answer given before may be about any of them (#966), and an open one may
    /// wait for a task the owner discards (§5, «Non farlo»).
    pub tasks: Vec<Task>,
}

/// The notes' folder in `home`, the folder that holds them.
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

/// The folder that holds the notes on `machine`, by the one rule the app and the chat follow (the skill's reference on
/// the dailies says the same), so each reads the other's notes. While `REGIA_HOME` names the prototype's folder, that
/// one. Without it, the folder `registry` gives the desk, the project the agents' skill names on this machine
/// ([`installed_desk`]), when it is a whole path and is there. None when the desk was never made or its folder is on
/// another computer: nothing is made in its place.
fn notes_home(machine: &Machine, registry: &[Entry]) -> Option<NotesHome> {
    if let Some(prototype) = &machine.regia_home {
        return Some(NotesHome::Prototype(prototype.clone()));
    }
    let desk = installed_desk(machine)?;
    let entry = registry.iter().find(|entry| entry.id == desk)?;
    let folder = PathBuf::from(&entry.folder);
    (folder.is_absolute() && folder.is_dir()).then_some(NotesHome::Desk(folder))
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
/// story since its start (the notes `machine` holds give the starts), «what it is about» of the queue. `git` reads
/// each dossier's commits; `links` give an issue its address when the tracker gave none.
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
    machine: &Machine,
    options: &BriefOptions,
    now: Timestamp,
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
    let brief = build_brief(open, binding, options);
    let entries = registry(&issues, owner).map_err(|error| {
        BriefError::Tracker(regia_core::TrackerError::Unavailable(error.to_string()))
    })?;
    let ids: Vec<String> = entries.iter().map(|entry| entry.id.clone()).collect();
    let home = notes_home(machine, &entries);
    let notes = match &home {
        Some(home) => daily::read_notes(&notes_folder(home.folder())).unwrap_or_default(),
        None => Vec::new(),
    };
    let since = since_of(&ids, &notes, now);
    let title = |number: u64| {
        let (task, _) = issues.iter().find(|(task, _)| task.number == number)?;
        Some(task.title.as_str())
    };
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
                    daily::story_of(&facts, start.clone(), folder, &title, in_brief(folder));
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
    }
    Ok(DailyRead {
        brief,
        opened: now,
        home,
        last_note: notes.last().map(|note| note.name.clone()),
        notes,
        since,
        stories,
        idle,
        unread,
        about,
        items,
        tasks: issues.into_iter().map(|(task, _)| task).collect(),
    })
}

/// The dailies of this machine, read now: the configuration, `gh`, the folder of the notes and the dossiers' git. The
/// brief's day follows `REGIA_TODAY`, as `load_brief`'s.
pub fn read_dailies(now: Timestamp) -> Result<DailyRead, BriefError> {
    let mut options = BriefOptions::default();
    let name = env_var("TODAY");
    if let Ok(value) = std::env::var(&name) {
        options.today = Some(parse_date(&value).ok_or(BriefError::Today { name, value })?);
    }
    let machine = Machine::detect();
    let config = TrackerConfigV1::load(
        machine.state_dir.as_deref(),
        machine.regia_home.as_deref(),
        machine.config_dir.as_deref(),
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
        &machine,
        &options,
        now,
    )
}

/// A decision of the decisions' journal, as the note needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub number: u64,
    /// When, to the second.
    pub at: Timestamp,
    pub choice: Choice,
    pub applied: Applied,
}

impl Answer {
    /// Whether it reached the tracker: all of it, or its comment alone.
    fn reached(&self) -> bool {
        matches!(
            self.applied,
            Applied::Written { .. } | Applied::Partial { .. }
        )
    }

    fn discards(&self) -> bool {
        matches!(
            self.applied,
            Applied::Written {
                status: Some(Status::Discarded),
                ..
            }
        )
    }

    fn reply(&self) -> Reply {
        Reply::Decided {
            choice: self.choice.clone(),
            applied: self.applied.clone(),
        }
    }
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
    /// The decisions of these dailies that reached the tracker, all of them or their comment alone: not those of before,
    /// which the note has too (#966).
    pub applied: usize,
    /// The tasks still in the queue.
    pub left: usize,
}

/// The answers given before the dailies `read` opened that no note has, oldest first, each with its task (#966): those of
/// dailies that never closed, because the app ended or another day came, and those given in the brief. `before` are the
/// journal's until then: only what reached the tracker counts, and only after the start of the task's project, the
/// newest note that covers it or a week ago, as its story does.
///
/// The journal is of this computer alone. An answer given elsewhere, in a chat or on another computer, is on the tracker,
/// and the note does not look for it. A chat's note does not look here either: it moves the start on, and an answer given
/// in the app before it stays out of every note.
fn untold<'a>(read: &'a DailyRead, mut before: Vec<&'a Answer>) -> Vec<(&'a Task, &'a Answer)> {
    before.retain(|answer| answer.reached());
    before.sort_by_key(|answer| answer.at);
    // Against every note, and from the journal's first answer. The dailies whose note has an answer may have opened
    // before a chat's, whose note is the start by then; and an answer of long ago must find its own row, not leave it to
    // the same one given again.
    let mut told = Told::of(&read.notes);
    before.retain(|answer| !told.take(answer.number, &answer.reply(), answer.at));
    let mut starts: BTreeMap<&str, Timestamp> = BTreeMap::new();
    before
        .into_iter()
        .filter_map(|answer| {
            let task = read
                .tasks
                .iter()
                .find(|task| task.number == answer.number)?;
            // A task of no project starts at the newest note that covers them all.
            let project = task.project.as_deref().unwrap_or_default();
            let start = *starts
                .entry(project)
                .or_insert_with(|| since_of(&[project.to_owned()], &read.notes, read.opened)[0].at);
            (answer.at >= start).then_some((task, answer))
        })
        .collect()
}

/// The closing note of `read`, the dailies as they opened (§7). `answers` are all the journal's decisions, oldest first:
/// those since the dailies opened are theirs, and of those before the note tells what no note has ([`untold`]).
/// `deferred` and `discussed` are the tasks the owner deferred or took to a chat. A task's answer is, in this order: the
/// newest decision that reached the tracker, so an attempt the core refused after it (changed meanwhile, or no longer
/// waiting: a task is never decided twice) does not hide it, and neither does a deferral (#439/D10); the chat; the
/// deferral; the newest decision that reached nothing, declined, changed or failed. Every task but the first kind stays
/// in the queue (§5), as the webview counts it (#439/D22). A number that is not in the queue is not the dailies': the
/// note leaves it out, and the next one has it.
pub fn closing(
    read: &DailyRead,
    answers: &[Answer],
    deferred: &[u64],
    discussed: &[u64],
) -> Closing {
    let queue = queue(&read.brief);
    // To the second, as the journal has them.
    let (since, before): (Vec<&Answer>, Vec<&Answer>) = answers
        .iter()
        .partition(|answer| answer.at.as_second() >= read.opened.as_second());
    let freed = |number: u64, before: Option<Timestamp>| {
        let blocked = waiting_on(&read.tasks, number).into_iter();
        blocked.map(move |task| (item(task), number, before))
    };
    let (mut earlier, mut freed_before) = (Vec::new(), Vec::new());
    for (task, answer) in untold(read, before) {
        // The task may have come back since: answered again, in the queue, at work or done. Then its discard freed nothing.
        // A read too early to have it discarded still has it waiting.
        let discarded = answer.discards()
            && !queue.contains(&task.number)
            && task
                .status
                .is_none_or(|status| status == Status::Discarded || status.waits_on_owner())
            && !answers.iter().any(|later| {
                later.number == task.number && later.at > answer.at && later.reached()
            });
        if discarded {
            freed_before.extend(freed(task.number, Some(answer.at)));
        }
        earlier.push((item(task), answer.reply(), answer.at));
    }
    let (mut answered, mut left, mut orphaned, mut applied) =
        (Vec::new(), Vec::new(), Vec::new(), 0);
    for number in queue {
        let Some(item) = read.items.get(&number) else {
            continue;
        };
        let mut of_task = since.iter().rev().filter(|answer| answer.number == number);
        let attempt = of_task.clone().next();
        if let Some(answer) = of_task.find(|answer| answer.reached()) {
            applied += 1;
            if answer.discards() {
                orphaned.extend(freed(number, None));
            }
            answered.push((item.clone(), answer.reply()));
        } else if discussed.contains(&number) {
            answered.push((item.clone(), Reply::Discussed));
            left.push((item.clone(), Left::Discussed));
        } else if deferred.contains(&number) {
            answered.push((item.clone(), Reply::Deferred));
            left.push((item.clone(), Left::Deferred));
        } else if let Some(answer) = attempt {
            answered.push((item.clone(), answer.reply()));
            left.push((item.clone(), Left::NotApplied));
        } else {
            left.push((item.clone(), Left::NotReached));
        }
    }
    orphaned.extend(freed_before);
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
        earlier: &earlier,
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
    /// This computer has no folder for the notes ([`DailyRead::home`]).
    #[error("this computer has no folder for the notes: the desk has none here")]
    NoHome,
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

/// Writes the note `text`, named `name`, in `folder`, only if no note has that name, all of it or nothing; `make` makes the
/// folder first.
fn put(
    folder: &Path,
    name: &str,
    text: &str,
    make: impl FnOnce() -> std::io::Result<()>,
) -> Result<(), CloseError> {
    let write = || -> std::io::Result<()> {
        make()?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(folder.join(name))?;
        let written = file.write_all(text.as_bytes());
        written.and_then(|()| file.sync_all()).inspect_err(|_| {
            // Half a note would close these dailies, and the answers it lacks would be in no other (#966).
            let _ = fs::remove_file(folder.join(name));
        })
    };
    write().map_err(|source| {
        let name = name.to_owned();
        if source.kind() == std::io::ErrorKind::AlreadyExists {
            CloseError::Exists(name)
        } else {
            CloseError::Write { name, source }
        }
    })
}

/// The note `name` of `home`, committed and pushed alone with the user's git (§7: never `checkpoint`, which would take
/// the dossier's state and decisions along).
fn commit(home: &Path, name: &str) -> DossierSync {
    let file = format!("{}/{name}", daily::words().note.folder);
    let message = commit_message(name);
    let folder_text = home.to_string_lossy().into_owned();
    let request = Checkpoint {
        folder: &folder_text,
        message: &message,
        files: &[file],
        date: None,
    };
    sync_only(&request, &|_| false)
}

/// Writes the note `text`, named `name`, in the notes' folder of `home`, only if no note has that name, then commits
/// and pushes it alone. The outcome of the commit is git's, as `checkpoint` reports it; a commit that does not go leaves
/// the note written.
pub fn write_note_in(home: &Path, name: &str, text: &str) -> Result<DossierSync, CloseError> {
    let folder = notes_folder(home);
    put(&folder, name, text, || fs::create_dir_all(&folder))?;
    Ok(commit(home, name))
}

/// [`write_note_in`] for the desk's folder `desk` (#975). It is never made: gone since the dailies opened, moved or on a
/// disk no longer there, it would come back with the note alone, so only what is missing below it is, a level at a time.
/// A desk that is no repo of its own, as the app makes it, has nothing to commit and no copy elsewhere, and that is no
/// error: `no_remote`, with no commit and no reason.
fn write_note_in_desk(desk: &Path, name: &str, text: &str) -> Result<DossierSync, CloseError> {
    put(&notes_folder(desk), name, text, || {
        let mut folder = desk.to_path_buf();
        for level in Path::new(&daily::words().note.folder) {
            folder.push(level);
            match fs::create_dir(&folder) {
                Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => {
                    return Err(error);
                }
                _ => {}
            }
        }
        Ok(())
    })?;
    if is_repo(desk) {
        return Ok(commit(desk, name));
    }
    Ok(DossierSync {
        outcome: Outcome::NoRemote,
        folder: Some(desk.to_string_lossy().into_owned()),
        branch: None,
        sha: None,
        files: Vec::new(),
        reason: None,
        ahead: None,
    })
}

/// Writes the note in `home`, the folder the dailies found when they opened ([`DailyRead::home`]): it is not looked for
/// again, so the note goes where their story started from.
pub fn write_note(
    home: Option<&NotesHome>,
    name: &str,
    text: &str,
) -> Result<DossierSync, CloseError> {
    match home.ok_or(CloseError::NoHome)? {
        NotesHome::Prototype(folder) => write_note_in(folder, name, text),
        NotesHome::Desk(folder) => write_note_in_desk(folder, name, text),
    }
}
