//! The checks' wiring (#448): what `check`, `step finish` and the brief's section of the commitments outside the
//! tracker read, here so that the CLI and the brief run the checks alike (#450).
//!
//! The rules are `regia-core`'s; here only what they read, read only: the tracker (the open issues, the recent
//! comments, and the closed issues when a report needs them), the leases of the state database, and the files of
//! each project's folder, with the previous version of its state from git (`show` and `log`, never a write). The
//! findings' texts and reasons and the warnings are the prototype's sentences, data that pass as they are.
//!
//! The dispatches of the app of agents that no task claims come from a reader the caller gives: `check` and the brief
//! give the adapter's, `step finish` none, as it must not depend on that app.
//!
//! What could not be looked at comes twice (#932): in the prototype's sentences, which the commands print, and typed by
//! its cause ([`Unchecked`]), which the app's brief says in its own words. The second leaves out what is no check that
//! did not run: the history of the states, which no run reads; the tracker's field for the project, when the tracker
//! has none to compare; the app of agents, on a computer without it; and what the dossiers' warnings say already, a
//! folder that is not there and a product without its clone.
//!
//! Where git was the cause it also says why, when a person can do something about it (#954, [`UncheckedWhy`]): the
//! program missing or not confirmed, a folder that is no repo, a remote that did not give an older version. The
//! dossiers' warnings say that a folder is no repo too; here is what it cost, and the view says what to do.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use regia_core::checks::{
    self, AbsoluteInputs, CommentedIssue, Dispatch, DispatchesUnread, DossierHarness, Evidence,
    Finding, HarnessInputs, IssueFacts, ProductHarness, ProjectInputs, RemainingInputs, Thresholds,
    Unchecked, UncheckedCause, UncheckedWhy,
};
use regia_core::{
    IssueState, RawIssue, Registry, Status, Task, Tracker, TrackerBinding, TrackerConfigV1,
    V1Error, project_field_name, project_of_labels,
};
use regia_exec::{Args, DossierPath, ExecError, GitRef, Limits, Pin, Program, Text, confirmed};
use regia_git::{Git, Unlisted};
use regia_github::GhTracker;
use regia_store::{LeaseEntry, USER_THRESHOLDS_FILE, ViewField, user_thresholds};
use serde_json::Value;

use crate::clock::Now;
use crate::dossier_dir;

/// Which version of the state file the current one is compared with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The last commit that touched it against the one before: `check`, and the brief.
    Commit,
    /// HEAD against the file on disk, before the dossier is committed: `step finish`, `check --against-disk`.
    Step,
}

/// A project of the registry, and the folder it names.
#[derive(Debug, Clone)]
pub struct Project {
    pub id: String,
    pub folder: Option<String>,
    /// The products of its registry and the sites of their clones, as the registry writes them: `None` for a project
    /// given by its folder alone, which has none.
    pub products: Option<String>,
    pub sites: Option<String>,
}

impl Project {
    /// The project `id` of the registry `registry`: its folder, its products and their sites.
    #[must_use]
    pub fn of_registry(id: String, registry: &Registry) -> Project {
        let dossier = crate::console::dossier_project(None, registry);
        Project {
            id,
            folder: registry.folder().map(str::to_owned),
            products: dossier.products,
            sites: dossier.sites,
        }
    }
}

/// What the tracker gave: every open issue, of any project, and the projects of the open Objectives, in its order.
pub struct Tracked {
    pub tasks: Vec<Task>,
    pub projects: Vec<Project>,
    pub tracker: GhTracker,
    pub config: TrackerConfigV1,
}

/// The open issues `raw`, resolved, and the projects of the Objectives among them, in their order, with the folder
/// their registry names.
///
/// # Errors
///
/// An issue the binding does not resolve.
pub fn resolve_open(
    raw: Vec<RawIssue>,
    binding: &TrackerBinding,
) -> Result<(Vec<Task>, Vec<Project>), V1Error> {
    let mut tasks = Vec::new();
    let mut projects = Vec::new();
    for mut issue in raw {
        let body = std::mem::take(&mut issue.body);
        let task = binding.resolve(issue)?;
        if task.objective
            && let Some(id) = task.project.clone().filter(|id| !id.is_empty())
        {
            projects.push(Project::of_registry(id, &Registry::parse(&body)));
        }
        tasks.push(task);
    }
    Ok((tasks, projects))
}

/// The open issues of `config`'s tracker, and the projects of its Objectives.
///
/// # Errors
///
/// A tracker that does not answer, or an issue the binding does not resolve.
pub fn read_tracker(config: TrackerConfigV1) -> Result<Tracked, String> {
    let binding = TrackerBinding::new(&config).map_err(|error| error.to_string())?;
    let tracker = GhTracker::new(&config);
    let raw = tracker.open_issues().map_err(|error| error.to_string())?;
    let (tasks, projects) = resolve_open(raw, &binding).map_err(|error| error.to_string())?;
    Ok(Tracked {
        tasks,
        projects,
        tracker,
        config,
    })
}

/// The thresholds: the prototype's file of its dossier while the prototype is there, else the user's file of the
/// configuration folder over the product's defaults (ADR 0003); with why the defaults apply, when a file did not read.
#[must_use]
pub fn thresholds() -> (Thresholds, Option<String>) {
    let Some(dossier) = dossier_dir() else {
        return match user_thresholds() {
            Some(file) => Thresholds::of_user(USER_THRESHOLDS_FILE, &file.read),
            None => (Thresholds::defaults(), None),
        };
    };
    let file = &checks::files().thresholds;
    let name = Path::new(file)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(file);
    match std::fs::read(dossier.join(file)) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Thresholds::parse(&universal(&text), name),
            Err(_) => Thresholds::undecodable(name),
        },
        // Python's names of the errors, and its messages of the two a user meets.
        Err(error) => match error.kind() {
            std::io::ErrorKind::NotFound => {
                Thresholds::unreadable(name, "FileNotFoundError", Some("No such file or directory"))
            }
            std::io::ErrorKind::PermissionDenied => {
                Thresholds::unreadable(name, "PermissionError", Some("Permission denied"))
            }
            _ => Thresholds::unreadable(name, "OSError", None),
        },
    }
}

/// Python's text mode: `\r\n` and a lone `\r` read as `\n`.
fn universal(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// A file of a project's folder as the prototype reads it: UTF-8 or nothing, a BOM kept, its line breaks as `\n`
/// unless `exact` (the decisions' files, whose cap counts the `\r` too).
fn read_text(folder: &Path, relative: &str, exact: bool) -> Option<String> {
    let text = String::from_utf8(std::fs::read(folder.join(relative)).ok()?).ok()?;
    Some(if exact { text } else { universal(&text) })
}

/// The names in `folder` that start with `prefix` and end with `suffix`, as the prototype's glob finds them: in any
/// case on Windows, in this one elsewhere.
fn names(folder: &Path, prefix: &str, suffix: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let fold = |text: &str| {
        if cfg!(windows) {
            text.to_lowercase()
        } else {
            text.to_owned()
        }
    };
    let (prefix, suffix) = (fold(prefix), fold(suffix));
    let mut out: Vec<String> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| {
            let name = fold(name);
            name.starts_with(&prefix)
                && name.ends_with(&suffix)
                && name.len() >= prefix.len() + suffix.len()
        })
        .collect();
    out.sort();
    out
}

/// Files by name or path, with their text.
type Texts = Vec<(String, String)>;

/// The reports of a folder dated from `from`, `(name, text)`, and its decisions' files `(path, text)`: the archives by
/// name, then the decisions themselves; a file that does not read is left out.
fn dossier_files(folder: &Path, from: &str) -> (Texts, Texts) {
    let files = checks::files();
    let reports_folder = folder.join(&files.reports);
    let reports = names(&reports_folder, "", &files.report_suffix)
        .into_iter()
        .filter(|name| name.chars().take(10).collect::<String>().as_str() >= from)
        .filter_map(|name| read_text(&reports_folder, &name, false).map(|text| (name, text)))
        .collect();
    let regia = folder.join(&files.regia);
    let mut decisions = names(&regia, &files.archive_prefix, &files.archive_suffix);
    decisions.extend(
        Path::new(&files.decisions)
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned),
    );
    let decisions = decisions
        .into_iter()
        .filter_map(|name| {
            read_text(&regia, &name, true).map(|text| (format!("{}/{name}", files.regia), text))
        })
        .collect();
    (reports, decisions)
}

/// The user's git, when it can start: the one of this computer, confirmed where the app asks for it, as every start of a
/// program is checked. Otherwise why not, when a person can do something about it, and the error in its own words.
fn startable_git() -> Result<Git, (Option<UncheckedWhy>, String)> {
    Pin::resolve(Program::Git)
        .and_then(|pin| confirmed::check(&pin).map(|()| Git::at(pin)))
        .map_err(|error| {
            let why = match error {
                ExecError::NotFound { .. } | ExecError::NotAFile { .. } => {
                    Some(UncheckedWhy::ProgramMissing)
                }
                ExecError::Unconfirmed { .. } => Some(UncheckedWhy::ProgramUnconfirmed),
                _ => None,
            };
            (why, error.to_string())
        })
}

/// The deadline of a question asked only to say why another call of git failed.
const WHY_TIMEOUT: Duration = Duration::from_secs(5);

/// Git's exit code and answer to `args` in `folder`, asked only to say why another call failed: from this computer
/// alone, never from a remote. `None` when git did not run or did not end.
fn asked_why(folder: &Path, args: Args) -> Option<(i32, String)> {
    let run = Pin::resolve(Program::Git)
        .ok()?
        .launch(args, folder)
        .env("GIT_NO_LAZY_FETCH", "1")
        .limits(Limits {
            timeout: WHY_TIMEOUT,
            ..Limits::default()
        });
    let output = run.run().ok()?;
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    Some((output.status.code()?, said))
}

/// Whether git gave nothing of `folder` because it is no repo, as far as that is certain: the folder has no `.git`, or
/// one without what git looks for in it; no folder above has one, which git may have refused; and git itself, which ran
/// and ended, says no. A `.git` that links to a repo elsewhere, or that cannot be looked at, is for git alone to judge.
fn no_repo(folder: &Path) -> bool {
    let absent = |path: &Path| {
        path.symlink_metadata()
            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
    };
    let Ok(folder) = std::fs::canonicalize(folder) else {
        return false;
    };
    let git = folder.join(".git");
    let lost = |entry: &&str| absent(&git.join(entry));
    let none = absent(&git) || (git.is_dir() && ["HEAD", "objects", "refs"].iter().any(lost));
    none && folder
        .ancestors()
        .skip(1)
        .all(|above| absent(&above.join(".git")))
        && asked_why(&folder, Args::new().word("rev-parse").word("--git-dir"))
            .is_some_and(|(code, _)| code == 128)
}

/// Whether the version of `path` in the commit `rev`, which git just did not give, is on the repo's remote alone: a
/// partial clone leaves the older versions there, and git asks for each one when it is read. By exit codes, without
/// asking the remote again: a remote of this repo promises what is missing, the commit has the file, and its content is
/// not on this computer.
fn only_on_the_remote(folder: &Path, rev: &GitRef, path: &DossierPath) -> bool {
    let Ok(version) = Text::parse(&format!("{}:{}", rev.as_str(), path.as_str())) else {
        return false;
    };
    let promised = Args::new()
        .word("config")
        .word("--type=bool")
        .word("--get-regexp")
        .word(r"^remote\..*\.promisor$");
    let known = Args::new()
        .word("rev-parse")
        .word("--verify")
        .word("--quiet")
        .value(&version);
    let here = Args::new().word("cat-file").word("-e").value(&version);
    asked_why(folder, promised)
        .is_some_and(|(_, said)| said.lines().any(|line| line.ends_with(" true")))
        && asked_why(folder, known).is_some_and(|(code, _)| code == 0)
        // 1 is git's answer for a content it does not have; any other failure is not that.
        && asked_why(folder, here).is_some_and(|(code, _)| code == 1)
}

/// What git said when it did not give the state file before, and why, when it is known.
#[derive(Debug)]
struct PreviousUnread {
    said: String,
    why: Option<UncheckedWhy>,
}

/// The state file before, and what git said when there was a version to read and it did not read.
fn previous_state(
    folder: &Path,
    mode: Mode,
    git: Option<&Git>,
) -> (Option<String>, Option<PreviousUnread>) {
    let (Some(git), Ok(state)) = (git, DossierPath::parse(&checks::files().state)) else {
        return (None, None);
    };
    if mode == Mode::Step {
        let run = git.file_at(folder, &GitRef::head(), &state);
        return (run.ok().then_some(run.stdout), None);
    }
    let log = git.last_two_commits_of(folder, &state);
    let hashes: Vec<&str> = if log.ok() {
        log.stdout.split_whitespace().collect()
    } else {
        Vec::new()
    };
    let Some(before) = hashes.get(1) else {
        return (None, None);
    };
    let rev = GitRef::parse(before);
    let run = match &rev {
        Ok(rev) => git.file_at(folder, rev, &state),
        Err(error) => regia_git::Run {
            code: 1,
            stdout: String::new(),
            stderr: error.to_string(),
        },
    };
    if run.ok() {
        return (Some(run.stdout), None);
    }
    let remote = rev.is_ok_and(|rev| only_on_the_remote(folder, &rev, &state));
    let unread = PreviousUnread {
        said: run.stderr.chars().take(80).collect(),
        why: remote.then_some(UncheckedWhy::RemoteSilent),
    };
    (None, Some(unread))
}

/// The live leases' tasks; why not, when the state database does not read.
fn live_leases() -> Result<BTreeSet<u64>, String> {
    let entries = Now::read()?
        .store()?
        .leases(false)
        .map_err(|error| error.to_string())?;
    Ok(entries
        .iter()
        .filter_map(|entry| match entry {
            LeaseEntry::Lease(lease) if !lease.is_expired() => {
                lease.field(ViewField::Task).and_then(Value::as_u64)
            }
            _ => None,
        })
        .collect())
}

/// The recent comments the checks read: those of the window of `thresholds` before `now`, in one read for every
/// project.
///
/// # Errors
///
/// A tracker that does not answer.
pub fn read_comments(
    tracker: &GhTracker,
    now: Timestamp,
    thresholds: &Thresholds,
) -> Result<Vec<CommentedIssue>, String> {
    let days = i64::try_from(thresholds.comment_window_days)
        .unwrap_or(i64::MAX)
        .min(36_500_000);
    // A window longer than the calendar starts with it.
    let since = now
        .checked_sub(SignedDuration::from_hours(24 * days))
        .unwrap_or(Timestamp::MIN);
    let read = tracker
        .recent_comments(since)
        .map_err(|error| error.to_string())?;
    Ok(read
        .into_iter()
        .map(|issue| CommentedIssue {
            number: issue.number,
            state: issue.state,
            closed_at: issue.closed_at,
            project: project_of_labels(&issue.labels),
            comments: issue.comments,
        })
        .collect())
}

/// The findings and the warnings of the checks.
#[derive(Debug, Clone, Default)]
pub struct Outcome {
    pub findings: Vec<Finding>,
    pub warnings: Vec<String>,
    /// The warning of the check of the dispatches out of scope, also among `warnings`, when the reader failed and the
    /// check was skipped: the brief says this one, and none of the others.
    pub dispatches_unread: Option<String>,
    /// What the checks could not look at, by its cause, for the app: the module says what is left out of it.
    pub unchecked: Vec<Unchecked>,
}

/// What reads the dispatches in progress that no task claims, for the check of the dispatches out of scope: the
/// adapter's reader, or a test's.
pub type DispatchReader<'a> = &'a (dyn Fn() -> Result<Vec<Dispatch>, DispatchesUnread> + Sync);

/// What a project's folder holds for the checks: its reports and decisions, read before anything else, because
/// they say whether the closed issues are needed.
struct Folder<'a> {
    project: &'a Project,
    path: Option<&'a Path>,
    /// The reports `remaining-unreconciled` reads, and the decisions' files.
    reports: Texts,
    decisions: Texts,
    /// The reports `absolute-path` reads.
    absolute_reports: Texts,
    with_report: BTreeSet<u64>,
}

impl<'a> Folder<'a> {
    fn read(project: &'a Project) -> Folder<'a> {
        let path = project
            .folder
            .as_deref()
            .map(Path::new)
            .filter(|folder| folder.is_dir());
        let mut folder = Folder {
            project,
            path,
            reports: Vec::new(),
            decisions: Vec::new(),
            absolute_reports: Vec::new(),
            with_report: BTreeSet::new(),
        };
        if let Some(path) = path {
            let files = checks::files();
            folder.with_report = checks::numbers_with_report(
                names(&path.join(&files.reports), "", &files.report_suffix)
                    .iter()
                    .map(String::as_str),
            );
            (folder.reports, folder.decisions) = dossier_files(path, checks::remaining_from());
            folder.absolute_reports = dossier_files(path, checks::absolute_from()).0;
        }
        folder
    }

    /// The harness files, the state file, the open questions, and the state file before with why git did not give it;
    /// a product written without its owner is `owner`'s.
    fn state(&self, mode: Mode, git: Option<&Git>, owner: &str) -> StateFiles {
        let Some(path) = self.path else {
            return StateFiles::default();
        };
        let files = checks::files();
        std::thread::scope(|scope| {
            // The harness files and the evidence are read in threads of their own, beside the state file and its
            // history: each asks git in series, and none needs another's answer (#894/V8).
            let harness =
                scope.spawn(|| read_harness(path, self.project, &self.decisions, git, owner));
            let evidence = scope.spawn(|| read_evidence(path, git));
            let state = read_text(path, &files.state, false);
            let questions = read_text(path, &files.questions, false);
            let (previous, previous_error) = if state.is_some() {
                previous_state(path, mode, git)
            } else {
                (None, None)
            };
            let evidence = evidence.join().expect("the evidence's read does not panic");
            StateFiles {
                harness: Some(
                    harness
                        .join()
                        .expect("the harness files' read does not panic"),
                ),
                state,
                questions,
                previous,
                previous_error,
                evidence: Some(evidence),
            }
        })
    }
}

#[derive(Debug, Default)]
struct StateFiles {
    /// The harness files, read before anything else, as the prototype's wiring reads them.
    harness: Option<HarnessRead>,
    state: Option<String>,
    questions: Option<String>,
    previous: Option<String>,
    /// What git said of the state file before, when it did not give it.
    previous_error: Option<PreviousUnread>,
    /// The files of the evidence to look at, or why they could not be listed.
    evidence: Option<Result<Vec<Evidence>, EvidenceUnread>>,
}

/// Why the evidence of a dossier was not listed. The prototype has one sentence for the first three.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EvidenceUnread {
    /// There is no git: it holds for every dossier.
    NoGit,
    /// The folder has no repo of its own, or only what is left of one.
    NotARepo,
    /// Git did not answer for the folder, which may have a repo.
    NoAnswer,
    /// Git did not list the files.
    NotListed,
}

impl EvidenceUnread {
    /// The format's sentence, in the prototype's words.
    fn warning(self, project: &str) -> String {
        let key = match self {
            EvidenceUnread::NoGit | EvidenceUnread::NotARepo | EvidenceUnread::NoAnswer => {
                "evidence_no_repo"
            }
            EvidenceUnread::NotListed => "evidence_unlisted",
        };
        checks::warning(key, &[("project", project)])
    }
}

/// The harness files of a dossier and of the clones of its products, read: the texts, `None` for one that is missing
/// or does not read, and of each the paths it cites that do not exist; with the warnings of the products whose clone
/// was not looked at.
#[derive(Debug, Default)]
struct HarnessRead {
    agents: Option<String>,
    claude: Option<String>,
    missing: BTreeSet<String>,
    products: Vec<ProductRead>,
    warnings: Vec<String>,
}

/// A product's harness file in its clone, read: its repo, its text, the paths it cites that do not exist there, the
/// day in Rome of the last commit that touched it, and whether the clone is the dossier's own folder.
#[derive(Debug)]
struct ProductRead {
    repo: String,
    agents: Option<String>,
    missing: BTreeSet<String>,
    last_commit: Option<String>,
    same_folder: bool,
}

/// The prototype's `harness_di`: the dossier's `AGENTS.md` and `CLAUDE.md` and, for each product of the registry whose
/// clone's folder is there (the rule of the dossiers' warnings, without their checks of the repo), its `AGENTS.md` and
/// the day of the last commit that touched it, local git only. A product whose clone is not there is a warning, not a
/// finding. Without git, no day: the check of staleness is skipped. Nor is there a day, and git is not asked, for a
/// product that no entry of `decisions` can make stale (#948).
fn read_harness(
    folder: &Path,
    project: &Project,
    decisions: &Texts,
    git: Option<&Git>,
    owner: &str,
) -> HarnessRead {
    let (agents_file, claude_file) = (checks::agents_file(), checks::claude_file());
    let agents = read_text(folder, agents_file, false);
    let mut read = HarnessRead {
        missing: missing_cited(folder, agents.as_deref()),
        agents,
        claude: read_text(folder, claude_file, false),
        ..HarnessRead::default()
    };
    let dossier = regia_git::DossierProject {
        folder: project.folder.clone(),
        products: project.products.clone(),
        sites: project.sites.clone(),
        ..regia_git::DossierProject::default()
    };
    let canonical = |path: &Path| std::fs::canonicalize(path).ok();
    let clones: Vec<_> = regia_git::product_clones(&dossier, Some(owner))
        .into_iter()
        .map(|(repo, place)| {
            let place = place.and_then(|clone| {
                if clone.is_dir() {
                    Ok(clone)
                } else {
                    Err(checks::warning("harness_clone_missing", &[]))
                }
            });
            (repo, place)
        })
        .collect();
    let found = clones.iter().filter(|(_, place)| place.is_ok()).count();
    let decisions: Vec<(String, Option<String>)> = decisions
        .iter()
        .map(|(path, text)| (path.clone(), Some(text.clone())))
        .collect();
    for (repo, place) in clones {
        let clone = match place {
            Ok(clone) => clone,
            Err(reason) => {
                read.warnings.push(checks::warning(
                    "harness_unchecked",
                    &[
                        ("project", &project.id),
                        ("repo", &repo),
                        ("reason", &reason),
                    ],
                ));
                continue;
            }
        };
        let same_folder = canonical(&clone).is_some_and(|clone| Some(clone) == canonical(folder));
        let agents = read_text(&clone, agents_file, false);
        let last_commit = match (git, DossierPath::parse(agents_file)) {
            (Some(git), Ok(file))
                if agents.is_some()
                    && !same_folder
                    && checks::harness_can_be_stale(&repo, &decisions, found) =>
            {
                git.last_commit_instant(&clone, &file)
                    .and_then(|instant| checks::rome_date(Some(&instant)))
                    .map(|day| day.strftime("%Y-%m-%d").to_string())
            }
            _ => None,
        };
        read.products.push(ProductRead {
            missing: missing_cited(&clone, agents.as_deref()),
            repo,
            agents,
            last_commit,
            same_folder,
        });
    }
    read
}

/// The paths `text` cites (a harness file of the folder `base`) that do not exist under `base`. A bare name, with no
/// `/`, exists too as the name of a file in a folder under it, as the prototype's walk finds one: one walk for all of
/// them, which stops when the last is found.
fn missing_cited(base: &Path, text: Option<&str>) -> BTreeSet<String> {
    let Some(text) = text else {
        return BTreeSet::new();
    };
    let mut missing: BTreeSet<String> = checks::cited_paths(text)
        .into_iter()
        .map(|(_, path)| path)
        .filter(|path| !base.join(path).exists())
        .collect();
    let mut bare: BTreeSet<String> = missing
        .iter()
        .filter(|path| !path.contains('/'))
        .cloned()
        .collect();
    take_found(base, &mut bare);
    missing.retain(|path| path.contains('/') || bare.contains(path));
    missing
}

/// Takes from `names` each one that is the name of a file, or of anything that is not a folder, in `base` or in a
/// folder under it, as Python's `os.walk` lists them: the format's skipped folders and a link to a folder are not
/// entered; stops when none is left.
///
/// **Declared difference from the prototype:** on Windows, Python's walk enters a junction, which here is a link.
fn take_found(base: &Path, names: &mut BTreeSet<String>) {
    let skipped = checks::harness_skipped_folders();
    let mut folders = vec![base.to_path_buf()];
    while let Some(folder) = folders.pop() {
        if names.is_empty() {
            return;
        }
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            if kind.is_dir() {
                if !skipped.iter().any(|skip| name == skip.as_str()) {
                    folders.push(entry.path());
                }
            } else if !(kind.is_symlink() && entry.path().is_dir())
                && let Some(name) = name.to_str()
            {
                names.remove(name);
            }
        }
    }
}

/// The files under the evidence of the dossier in `folder` new or changed since the last push, each with its bytes up
/// to the format's limit, as the prototype's `prove_da_controllare` reads them: a symbolic link or what is not a file is
/// left out, a file that does not read has no bytes. With no git, or when git does not list them, why, which skips the
/// check.
fn read_evidence(folder: &Path, git: Option<&Git>) -> Result<Vec<Evidence>, EvidenceUnread> {
    let (Some(git), Ok(under)) = (git, DossierPath::parse(checks::evidence_folder())) else {
        return Err(EvidenceUnread::NoGit);
    };
    let names = git
        .changed_since_pushed(folder, &under)
        .map_err(|unlisted| match unlisted {
            Unlisted::NotListed => EvidenceUnread::NotListed,
            Unlisted::NoRepo if no_repo(folder) => EvidenceUnread::NotARepo,
            Unlisted::NoRepo => EvidenceUnread::NoAnswer,
        })?;
    let limit = u64::try_from(checks::evidence_read_limit()).unwrap_or(u64::MAX);
    let files = names
        .into_iter()
        .filter_map(|name| {
            let path = folder.join(&name);
            let meta = std::fs::symlink_metadata(&path).ok()?;
            if meta.file_type().is_symlink() || !meta.is_file() {
                return None;
            }
            let bytes = std::fs::File::open(&path).ok().and_then(|file| {
                let mut bytes = Vec::new();
                std::io::Read::read_to_end(&mut std::io::Read::take(file, limit), &mut bytes)
                    .ok()
                    .map(|_| bytes)
            });
            Some(Evidence { path: name, bytes })
        })
        .collect();
    Ok(files)
}

/// Whether a path cited by a harness file exists, from those found missing.
fn exists_unless(missing: &BTreeSet<String>) -> impl Fn(&str) -> bool + '_ {
    move |path| !missing.contains(path)
}

/// Every issue, open and closed, for the destinations of `resta`.
fn issue_facts(closed: Vec<regia_core::ClosedIssue>, tasks: &[Task]) -> BTreeMap<u64, IssueFacts> {
    let mut map: BTreeMap<u64, IssueFacts> = closed
        .into_iter()
        .map(|issue| {
            (
                issue.number,
                IssueFacts {
                    state: issue.state,
                    state_reason: issue.state_reason,
                    closed_at: issue.closed_at,
                    url: issue.url,
                },
            )
        })
        .collect();
    for task in tasks.iter().filter(|task| task.state == IssueState::Open) {
        let url = Some(task.url.clone()).filter(|url| !url.is_empty());
        map.insert(
            task.number,
            IssueFacts {
                state: task.state,
                state_reason: task.state_reason.clone(),
                closed_at: task.closed_at.clone(),
                url,
            },
        );
    }
    map
}

/// The checks of `projects`, as the prototype's wiring runs them: one read of the comments for all, given by
/// `comments`, which is not called without a project; the leases; the closed issues once, only when a report needs
/// them (`closed_issues_needed`, #230/V12). The comments and the closed issues are read while the folders' state
/// files and git are read, each folder in a thread of its own. The findings and the warnings come in the projects'
/// order.
///
/// `dispatches`, when there is one, is called once, and only when the project of the check of the dispatches out of
/// scope is among `projects`; its findings go to that project alone. It is read from the start, while everything else
/// is: the slowest read sets the time. When it fails the check is skipped with the prototype's warning, never an error.
///
/// **Declared difference from the prototype:** it reads the closed issues for any report, and says it could not where
/// the first report was; here they are read, and their failure said, only where a report needs them. The findings are
/// the same.
///
/// # Errors
///
/// The comments did not read.
pub fn compute(
    tracked: &Tracked,
    projects: &[Project],
    mode: Mode,
    now: Timestamp,
    thresholds: &Thresholds,
    comments: impl FnOnce() -> Result<Vec<CommentedIssue>, String>,
    dispatches: Option<DispatchReader<'_>>,
) -> Result<Outcome, String> {
    let of_dispatches = checks::out_of_scope_project();
    let dispatches =
        dispatches.filter(|_| projects.iter().any(|project| project.id == of_dispatches));
    std::thread::scope(|scope| {
        let read = dispatches.map(|reader| scope.spawn(reader));
        compute_with(tracked, projects, mode, now, thresholds, comments, || {
            read.map(|handle| {
                handle.join().unwrap_or_else(|_| {
                    Err(DispatchesUnread::NoAnswer("the read stopped".to_owned()))
                })
            })
        })
    })
}

/// [`compute`], with the dispatches' read already started: `dispatches` waits for it, `None` without one.
fn compute_with(
    tracked: &Tracked,
    projects: &[Project],
    mode: Mode,
    now: Timestamp,
    thresholds: &Thresholds,
    comments: impl FnOnce() -> Result<Vec<CommentedIssue>, String>,
    dispatches: impl FnOnce() -> Option<Result<Vec<Dispatch>, DispatchesUnread>>,
) -> Result<Outcome, String> {
    let open: BTreeMap<u64, Option<Status>> = tracked
        .tasks
        .iter()
        .map(|task| (task.number, task.status))
        .collect();
    let mut warnings = vec![checks::warning("approved_history", &[])];
    let mut unchecked = Vec::new();
    let leases = match live_leases() {
        Ok(leases) => Some(leases),
        Err(error) => {
            warnings.push(checks::warning("leases_unread", &[("error", &error)]));
            Unchecked::add(
                &mut unchecked,
                UncheckedCause::Reservations,
                None,
                Some(&error),
            );
            None
        }
    };
    let project_field = tracked.config.project_field_configured;
    if !project_field {
        warnings.push(checks::warning(
            "project_field_unset",
            &[("field", &project_field_name())],
        ));
    }
    let folders: Vec<Folder> = projects.iter().map(Folder::read).collect();
    let git = startable_git()
        .map_err(|(why, reason)| {
            // Said once for every dossier, and only when there is one to look at with it.
            if folders.iter().any(|folder| folder.path.is_some()) {
                let cause = UncheckedCause::Git;
                Unchecked::add_because(&mut unchecked, cause, None, why, Some(&reason));
            }
        })
        .ok();
    let open_now: BTreeSet<u64> = tracked
        .tasks
        .iter()
        .filter(|task| task.state == IssueState::Open)
        .map(|task| task.number)
        .collect();
    let needed_at = folders.iter().position(|folder| {
        checks::closed_issues_needed(&folder.reports, |n| open_now.contains(&n), None)
    });
    let (states, closed, comments) = std::thread::scope(|scope| {
        let closed = needed_at.map(|_| {
            scope.spawn(|| {
                tracked
                    .tracker
                    .closed_issues()
                    .map_err(|error| error.to_string())
            })
        });
        let owner = tracked.config.owner.as_str();
        let states: Vec<_> = folders
            .iter()
            .map(|folder| scope.spawn(|| folder.state(mode, git.as_ref(), owner)))
            .collect();
        // The comments read here, while the folders and the closed issues read in their threads.
        let comments = if projects.is_empty() {
            Ok(Vec::new())
        } else {
            comments()
        };
        let states: Vec<StateFiles> = states
            .into_iter()
            .map(|state| state.join().expect("a folder's read does not panic"))
            .collect();
        let closed =
            closed.map(|read| read.join().expect("the closed issues' read does not panic"));
        (states, closed, comments)
    });
    let comments = comments?;
    // After the warnings of the whole run and before those of each project, as the prototype's.
    let mut dispatches_unread = None;
    let dispatches = match dispatches() {
        Some(Ok(found)) => Some(found),
        Some(Err(unread)) => {
            let warning = checks::warning("dispatches_unread", &[("error", &unread.to_string())]);
            warnings.push(warning.clone());
            dispatches_unread = Some(warning);
            // On a computer without the app the check does not apply: there is nothing it did not look at.
            if let DispatchesUnread::NoAnswer(reason) = &unread {
                Unchecked::add(&mut unchecked, UncheckedCause::Host, None, Some(reason));
            }
            None
        }
        None => None,
    };
    let of_dispatches = checks::out_of_scope_project();
    let mut closed_warning = None;
    let facts = match closed {
        Some(Ok(closed)) => Some(issue_facts(closed, &tracked.tasks)),
        Some(Err(error)) => {
            closed_warning = Some(checks::warning("closed_unread", &[("error", &error)]));
            Unchecked::add(
                &mut unchecked,
                UncheckedCause::ClosedTasks,
                None,
                Some(&error),
            );
            None
        }
        None => None,
    };
    let mut findings = Vec::new();
    for (index, (folder, state)) in folders.iter().zip(&states).enumerate() {
        // Whether a cited path exists was seen in the folder's thread: here only the answer.
        let harness = state.harness.as_ref();
        let dossier_exists = harness.map(|read| exists_unless(&read.missing));
        let product_exists: Vec<_> = harness.map_or_else(Vec::new, |read| {
            read.products
                .iter()
                .map(|product| exists_unless(&product.missing))
                .collect()
        });
        let products: Vec<ProductHarness> = harness
            .map(|read| read.products.as_slice())
            .unwrap_or_default()
            .iter()
            .zip(&product_exists)
            .map(|(product, exists)| ProductHarness {
                repo: product.repo.clone(),
                agents: product.agents.clone(),
                exists,
                last_commit: product.last_commit.clone(),
                same_folder: product.same_folder,
            })
            .collect();
        let mut inputs = ProjectInputs {
            project: &folder.project.id,
            open: open.clone(),
            issues: Some(&tracked.tasks),
            comments: Some(&comments),
            live_leases: leases.as_ref(),
            project_field,
            dispatches: dispatches
                .as_deref()
                .filter(|_| folder.project.id == of_dispatches),
            ..ProjectInputs::default()
        };
        if folder.path.is_none() {
            warnings.push(checks::warning(
                "folder_missing",
                &[("project", &folder.project.id)],
            ));
            findings.extend(checks::check_project(&inputs, now, thresholds));
            continue;
        }
        warnings.extend(
            harness
                .map(|read| read.warnings.clone())
                .unwrap_or_default(),
        );
        let project = folder.project.id.as_str();
        if let Some(PreviousUnread { said, why }) = &state.previous_error {
            warnings.push(checks::warning(
                "previous_state_unread",
                &[("project", project), ("error", said)],
            ));
            let cause = UncheckedCause::Git;
            Unchecked::add_because(&mut unchecked, cause, Some(project), *why, Some(said));
        }
        if let Some(Err(unread)) = state.evidence {
            warnings.push(unread.warning(project));
            // Without git every dossier was said above, once.
            if unread != EvidenceUnread::NoGit {
                let why = (unread == EvidenceUnread::NotARepo).then_some(UncheckedWhy::NotARepo);
                let cause = UncheckedCause::Git;
                Unchecked::add_because(&mut unchecked, cause, Some(project), why, None);
            }
        }
        if needed_at == Some(index) {
            warnings.extend(closed_warning.take());
        }
        let known = facts
            .as_ref()
            .filter(|map| !map.is_empty() && !folder.reports.is_empty());
        let all_decisions: Vec<(String, Option<String>)> = folder
            .decisions
            .iter()
            .map(|(path, text)| (path.clone(), Some(text.clone())))
            .collect();
        inputs.state = state.state.as_deref();
        inputs.previous_state = state.previous.as_deref();
        inputs.questions = state.questions.as_deref();
        inputs.with_report = Some(&folder.with_report);
        inputs.evidence = state
            .evidence
            .as_ref()
            .and_then(|read| read.as_deref().ok());
        inputs.remaining = known.map(|issues| RemainingInputs {
            reports: &folder.reports,
            decisions: &folder.decisions,
            issues,
        });
        inputs.absolute = Some(AbsoluteInputs {
            reports: &folder.absolute_reports,
            decisions: Some(&all_decisions),
        });
        inputs.harness = harness
            .zip(dossier_exists.as_ref())
            .map(|(read, exists)| HarnessInputs {
                dossier: Some(DossierHarness {
                    agents: read.agents.as_deref(),
                    claude: read.claude.as_deref(),
                    exists,
                }),
                products: &products,
            });
        findings.extend(checks::check_project(&inputs, now, thresholds));
    }
    Ok(Outcome {
        findings,
        warnings,
        dispatches_unread,
        unchecked,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_read_as_python_s_text_mode_and_the_globs_match_as_its() {
        assert_eq!(universal("a\r\nb\rc\n"), "a\nb\nc\n");
        let dir = std::env::temp_dir().join(format!("regia-runtime-checks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["b.md", "a.md", "c.txt", "x-1.md", "x-.md"] {
            std::fs::write(dir.join(name), "t\r\n").unwrap();
        }
        assert_eq!(names(&dir, "", ".md"), ["a.md", "b.md", "x-.md", "x-1.md"]);
        assert_eq!(names(&dir, "x-", ".md"), ["x-.md", "x-1.md"]);
        assert_eq!(read_text(&dir, "a.md", false).as_deref(), Some("t\n"));
        assert_eq!(read_text(&dir, "a.md", true).as_deref(), Some("t\r\n"));
        assert_eq!(read_text(&dir, "none.md", false), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
