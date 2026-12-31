//! The repo of a project's code, in two commands (#697 of the dossier): [`propose`] opens an issue of the project with a
//! memo for the owner, in Decision, and makes no repo; [`create`] makes it, private, once the owner has answered, and
//! adds it to the project's products.
//!
//! What a proposal and an answer are is `regia_core::product`'s to say. Here is the order: [`create`] reads and checks
//! everything before its first write, so that a refusal has written nothing, and both can be run again after a failure
//! half way: [`propose`] finishes the proposal it finds, and [`create`] registers a repo that is there already, if it is
//! private and the configured owner's.

use regia_core::product::{
    self, NUMBER_TO_COME, NoName, NotRegistrable, OwnerAnswer, ProposalWords, SpecWords,
};
use regia_core::{
    ConfigFile, IssueState, Maturity, Mirror, ParentFull, ParentRoom, RawIssue, Registry, Status,
    TrackerError, TrackerLabels, V1Error, created_issue_number, last_memo,
};
use regia_exec::RepoSlug;
use regia_github::{GhInit, GhTracker, NamedRepo};
use regia_i18n::{Arg, Catalog};

use crate::project::{On, OpenIssue, mirror_value, open_issues, truncated};

/// Why GitHub says a discarded issue is closed.
const NOT_PLANNED: &str = "NOT_PLANNED";

/// The longest description GitHub takes for a repo, in characters.
const REPO_DESCRIPTION: usize = 350;

/// Why there is no proposal, or no repo. Each has its sentence in the catalog ([`ProductError::message`]).
#[derive(Debug, thiserror::Error)]
pub enum ProductError {
    #[error("{}", crate::detected(.0))]
    Format(#[from] V1Error),
    #[error(transparent)]
    Tracker(#[from] TrackerError),
    #[error(transparent)]
    ParentFull(#[from] ParentFull),
    #[error("{0}")]
    Refused(String),
    #[error("not a repo of {owner}: {value}")]
    NotOwn { value: String, owner: String },
    #[error("unknown project {0}")]
    UnknownProject(String),
    #[error("the repo {0} exists")]
    RepoExists(String),
    #[error("the name of {0} does not fit the memo")]
    NameTooLong(String),
    /// The issue of the proposal exists: what failed came after it.
    #[error("#{number}: {reason}")]
    Unfinished { number: u64, reason: String },
    #[error("no issue #{0}")]
    NoIssue(u64),
    #[error("#{0} has no proposal")]
    NoProposal(u64),
    /// Its project or its repo is not the one the memo asked for: it was moved, or edited.
    #[error("the proposal of #{0} changed")]
    Changed(u64),
    /// It has no status in the Project: `propose` did not finish it, or its status cannot be read.
    #[error("#{0} has no status")]
    NoStatus(u64),
    #[error("#{number}: {why:?}")]
    NoName { number: u64, why: NoName },
    #[error("#{0} is closed")]
    Closed(u64),
    #[error("the registry of {project}: {why:?}")]
    Registry {
        project: String,
        why: NotRegistrable,
    },
    #[error("the repo {0} is public")]
    Public(String),
    #[error("{asked} is {found} now")]
    Moved { asked: String, found: String },
    /// The repo exists: what failed came after it.
    #[error("{repo}: {reason}")]
    NotRegistered { repo: String, reason: String },
}

impl ProductError {
    /// The sentence the user reads, with what to do.
    #[must_use]
    pub fn message(&self, catalog: &Catalog) -> String {
        let number_of = |number: &u64| number.to_string();
        let say = |id: &str, args: &[(&str, &str)]| {
            let args: Vec<(&str, Arg<'_>)> = args
                .iter()
                .map(|(name, value)| (*name, Arg::Text(value)))
                .collect();
            catalog.message_args(id, &args)
        };
        match self {
            ProductError::Format(error) => regia_i18n::config_message(error, catalog),
            ProductError::Tracker(error) => error.to_string(),
            ProductError::ParentFull(error) => error.to_string(),
            ProductError::Refused(reason) => reason.clone(),
            ProductError::NotOwn { value, owner } => {
                say("product-not-own", &[("value", value), ("owner", owner)])
            }
            ProductError::UnknownProject(project) => {
                say("product-unknown-project", &[("project", project)])
            }
            ProductError::RepoExists(repo) => say("product-repo-exists", &[("repo", repo)]),
            ProductError::NameTooLong(repo) => say("product-name-too-long", &[("repo", repo)]),
            ProductError::Unfinished { number, reason } => say(
                "product-unfinished",
                &[("number", &number_of(number)), ("reason", reason)],
            ),
            ProductError::NoIssue(number) => {
                say("product-no-issue", &[("number", &number_of(number))])
            }
            ProductError::NoProposal(number) => {
                say("product-no-proposal", &[("number", &number_of(number))])
            }
            ProductError::Changed(number) => {
                say("product-changed", &[("number", &number_of(number))])
            }
            ProductError::NoStatus(number) => {
                say("product-no-status", &[("number", &number_of(number))])
            }
            ProductError::Closed(number) => {
                say("product-closed", &[("number", &number_of(number))])
            }
            ProductError::NoName { number, why } => {
                let number = number_of(number);
                let with = |id: &str, name: &str, value: &str| {
                    say(id, &[("number", &number), (name, value)])
                };
                match why {
                    NoName::NoAnswer => say("product-no-answer", &[("number", &number)]),
                    NoName::Discarded => say("product-discarded", &[("number", &number)]),
                    NoName::Declined => say("product-declined", &[("number", &number)]),
                    NoName::Unreadable(line) => with("product-answer-unreadable", "answer", line),
                    NoName::Needed(words) => {
                        with("product-name-needed", "answer", &on_one_line(words))
                    }
                    NoName::NotInTheAnswer(name) => {
                        with("product-name-not-in-the-answer", "name", name)
                    }
                }
            }
            ProductError::Registry { project, why } => match why {
                NotRegistrable::NoRegistry => say("product-no-registry", &[("project", project)]),
                NotRegistrable::Twice => say("product-products-twice", &[("project", project)]),
                NotRegistrable::Unreadable(value) => say(
                    "product-products-unreadable",
                    &[("project", project), ("value", value)],
                ),
            },
            ProductError::Public(repo) => say("product-repo-public", &[("repo", repo)]),
            ProductError::Moved { asked, found } => {
                say("product-repo-moved", &[("repo", asked), ("found", found)])
            }
            ProductError::NotRegistered { repo, reason } => say(
                "product-not-registered",
                &[("repo", repo), ("reason", reason)],
            ),
        }
    }
}

fn on_one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What the two commands read besides the tracker's port.
pub trait ProductReads {
    /// Issue `number`, open or closed.
    fn issue(&self, number: u64) -> Result<Option<RawIssue>, String>;
    /// The repo that answers to `owner/name` now.
    fn repo(&self, owner: &str, name: &str) -> Result<Option<NamedRepo>, String>;
}

impl ProductReads for GhTracker {
    fn issue(&self, number: u64) -> Result<Option<RawIssue>, String> {
        self.issue_alone(number).map_err(|error| error.to_string())
    }

    fn repo(&self, owner: &str, name: &str) -> Result<Option<NamedRepo>, String> {
        GhInit::new()
            .repo_named(owner, name)
            .map_err(|error| error.to_string())
    }
}

/// A proposal on the tracker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposed {
    pub number: u64,
    pub repo: String,
    /// This run opened the issue; otherwise it was open already.
    pub opened: bool,
    /// This run wrote what a run before it had left out.
    pub finished: bool,
}

/// The repo `value` asks for, `<owner>/<name>`: the configured owner's, by a name GitHub allows.
fn own(value: &str, owner: &str) -> Result<String, ProductError> {
    product::own_repo(value, owner)
        .filter(|full| RepoSlug::parse(full).is_ok())
        .ok_or_else(|| ProductError::NotOwn {
            value: value.to_owned(),
            owner: owner.to_owned(),
        })
}

fn name_of(full: &str) -> &str {
    full.split_once('/').map_or(full, |(_, name)| name)
}

/// The project's Objective among the open issues: the first, as `project set` finds it.
fn objective<'a>(issues: &'a [OpenIssue], project: &str) -> Result<&'a OpenIssue, ProductError> {
    issues
        .iter()
        .find(|issue| issue.task.objective && issue.task.project.as_deref() == Some(project))
        .ok_or_else(|| ProductError::UnknownProject(project.to_owned()))
}

/// The memo that asks for `repo`, the code of `project`, whose Objective is at `objective`.
fn memo_of(catalog: &Catalog, project: &str, repo: &str, objective: &str) -> String {
    let say = |id: &str| {
        catalog.message_args(
            id,
            &[
                ("project", Arg::Text(project)),
                ("repo", Arg::Text(repo)),
                ("objective", Arg::Text(objective)),
            ],
        )
    };
    product::memo(
        project,
        repo,
        &ProposalWords {
            question: &say("product-memo-question"),
            context: &say("product-memo-context"),
            fact: &say("product-memo-fact"),
            proofs: objective,
            create: &say("product-memo-create"),
            other_name: &say("product-memo-other-name"),
            none: &say("product-memo-none"),
            advice: &say("product-memo-advice"),
            silence: &say("product-memo-silence"),
        },
    )
}

/// The body of the issue: a whole spec, with the command to run once the owner has answered.
fn body_of(catalog: &Catalog, project: &str, repo: &str, objective: u64) -> String {
    let objective = objective.to_string();
    let say = |id: &str| {
        catalog.message_args(
            id,
            &[
                ("project", Arg::Text(project)),
                ("repo", Arg::Text(repo)),
                ("objective", Arg::Text(&objective)),
                ("number", Arg::Text(NUMBER_TO_COME)),
            ],
        )
    };
    product::issue_body(
        project,
        repo,
        &SpecWords {
            goal: &say("product-issue-goal"),
            target: &say("product-issue-target"),
            change: &say("product-issue-change"),
            constraints: &say("product-issue-constraints"),
            ownership: &say("product-issue-ownership"),
            acceptance: &say("product-issue-acceptance"),
        },
    )
}

/// Proposes to the owner the repo `name` for the code of `project`, its id when there is none: an issue under the
/// project's Objective, with the memo, in Decision. One proposal a project is open at a time: with one there, nothing is
/// opened, and what an interrupted run left out of it is written. `comment` signs and writes a comment on an issue, and
/// `warn` hears each warning.
///
/// # Errors
///
/// Before the issue, with nothing written: a project that is not there, a name that is not the owner's to use or that a
/// repo has. After it, [`ProductError::Unfinished`].
#[allow(clippy::too_many_arguments)]
pub fn propose(
    on: On<'_>,
    reads: &dyn ProductReads,
    file: &mut dyn ConfigFile,
    project: &str,
    name: Option<&str>,
    comment: &dyn Fn(u64, &str) -> Result<(), String>,
    catalog: &Catalog,
    warn: &mut dyn FnMut(&str),
) -> Result<Proposed, ProductError> {
    let owner = &on.config.owner;
    let repo = own(name.unwrap_or(project), owner)?;
    let issues = open_issues::<ProductError>(on.tracker, on.binding)?;
    let objective = objective(&issues, project)?;
    let parent = objective.task.number;
    let objective_url = on
        .tracker
        .issue_url(parent)
        .unwrap_or_else(|| format!("#{parent}"));
    let open = issues.iter().find_map(|issue| {
        let of_the_project =
            !issue.task.objective && issue.task.project.as_deref() == Some(project);
        let marked = product::marked(&issue.body).filter(|_| of_the_project)?;
        (marked.project == project).then_some((issue, marked.repo))
    });
    if let Some((issue, repo)) = open {
        let number = issue.task.number;
        let after = |reason: String| ProductError::Unfinished { number, reason };
        let comments = on
            .tracker
            .comments(number)?
            .ok_or(ProductError::NoIssue(number))?;
        let asked = last_memo(comments.iter().map(|comment| comment.body.as_str())).is_some();
        // Once it has its memo, any status but the first is the owner's doing, or the answer's. The first can be the
        // Project's own, which gives it to an issue that enters it.
        let raw = reads
            .issue(number)
            .map_err(ProductError::Refused)?
            .ok_or(ProductError::NoIssue(number))?;
        let status = on.binding.resolve(raw)?.status;
        if asked && !matches!(status, None | Some(Status::Inbox)) {
            return Ok(Proposed {
                number,
                repo,
                opened: false,
                finished: false,
            });
        }
        let memo = memo_of(catalog, project, &repo, &objective_url);
        let missing = Missing {
            number,
            body: &issue.body,
            linked: issue.task.parent.is_some(),
            memo: (!asked).then_some(memo.as_str()),
        };
        finish(on, file, project, parent, &missing, comment, catalog, warn).map_err(after)?;
        return Ok(Proposed {
            number,
            repo,
            opened: false,
            finished: true,
        });
    }
    let found = reads
        .repo(owner, name_of(&repo))
        .map_err(ProductError::Refused)?;
    if found.is_some() {
        return Err(ProductError::RepoExists(repo));
    }
    let count = on
        .tracker
        .sub_issue_count(parent)?
        .ok_or(ProductError::NoIssue(parent))?;
    if ParentRoom::of(count) == ParentRoom::Full {
        return Err(ParentFull {
            parent,
            count,
            archive: None,
        }
        .into());
    }
    // The memo as its reader will have it, before anything is written: a name the app would cut is refused.
    let memo = memo_of(catalog, project, &repo, &objective_url);
    if product::proposal(&memo).is_none_or(|read| read.repo != repo) {
        return Err(ProductError::NameTooLong(repo));
    }
    let body = body_of(catalog, project, &repo, parent);
    let names = TrackerLabels::new(on.tracker);
    let labels = [
        on.binding.project_label(project),
        on.binding
            .maturity_label_on(Maturity::Ready, names.names())
            .to_owned(),
    ];
    let title = catalog.message_with("product-issue-title", "repo", &repo);
    let printed = on.tracker.create_issue(&title, &body, &labels)?;
    let number = created_issue_number(&printed).ok_or_else(|| {
        ProductError::Refused(format!("gh issue create printed no issue's URL: {printed}"))
    })?;
    let missing = Missing {
        number,
        body: &body,
        linked: false,
        memo: Some(&memo),
    };
    finish(on, file, project, parent, &missing, comment, catalog, warn)
        .map_err(|reason| ProductError::Unfinished { number, reason })?;
    Ok(Proposed {
        number,
        repo,
        opened: true,
        finished: true,
    })
}

/// What a proposal's issue may still lack.
struct Missing<'a> {
    number: u64,
    body: &'a str,
    linked: bool,
    memo: Option<&'a str>,
}

/// What comes after the issue of a proposal: its number in the command of its body, its place under the Objective, its
/// value in the Project's field, the memo, and last its status, so that it waits for the owner only once it can be
/// answered.
#[allow(clippy::too_many_arguments)]
fn finish(
    on: On<'_>,
    file: &mut dyn ConfigFile,
    project: &str,
    parent: u64,
    missing: &Missing<'_>,
    comment: &dyn Fn(u64, &str) -> Result<(), String>,
    catalog: &Catalog,
    warn: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let number = missing.number;
    if missing.body.contains(NUMBER_TO_COME) {
        let body = missing.body.replace(NUMBER_TO_COME, &number.to_string());
        on.tracker
            .edit_body(number, &body)
            .map_err(|error| error.to_string())?;
    }
    if !missing.linked {
        let node = |number: u64| {
            on.tracker
                .issue_node(number)
                .map_err(|error| error.to_string())?
                .ok_or_else(|| format!("issue #{number} not found"))
        };
        let (parent, child) = (node(parent)?, node(number)?);
        on.tracker
            .add_sub_issue(&parent.id, &child.id, false)
            .map_err(|error| error.to_string())?;
    }
    let mut mirror = Mirror::new(
        on.tracker,
        on.binding,
        file,
        on.config.project_field.clone(),
    );
    mirror_value(&mut mirror, on.binding, number, project, catalog, warn);
    if let Some(memo) = missing.memo {
        comment(number, memo)?;
    }
    regia_core::decision::set_status(
        on.tracker,
        on.binding,
        number,
        Status::Decision,
        &std::thread::sleep,
    )
}

/// A repo among a project's products.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Created {
    pub project: String,
    pub objective: u64,
    pub repo: String,
    /// This run made the repo; otherwise it was there.
    pub created: bool,
    /// This run wrote it in the registry; otherwise it was there.
    pub registered: bool,
    pub products: Vec<String>,
    /// The dossier's folder, whose `AGENTS.md` lists the products.
    pub folder: Option<String>,
}

/// Makes the private repo the owner's answer on issue `number` asks for, and adds it to the project's products. `name`
/// is the repo's name for an answer that is more than the option A. With the repo there, and private, and the owner's,
/// only the registry is written, and with both there nothing is.
///
/// # Errors
///
/// Before the first write: no clear answer, a repo of that name that is public or someone else's, a registry that would
/// lose something. After it, [`ProductError::NotRegistered`].
pub fn create(
    on: On<'_>,
    reads: &dyn ProductReads,
    number: u64,
    name: Option<&str>,
    catalog: &Catalog,
) -> Result<Created, ProductError> {
    let owner = &on.config.owner;
    let given = name.map(|name| own(name, owner)).transpose()?;
    // Alone, open or closed: the list of the open ones does not carry the status, which can say it is discarded.
    let raw = reads
        .issue(number)
        .map_err(ProductError::Refused)?
        .ok_or(ProductError::NoIssue(number))?;
    let asked = product::marked(&raw.body);
    let task = on.binding.resolve(raw)?;
    let project = task
        .project
        .clone()
        .filter(|_| !task.objective)
        .ok_or(ProductError::NoProposal(number))?;
    let comments = on
        .tracker
        .comments(number)?
        .ok_or(ProductError::NoIssue(number))?;
    let (proposal, answer) = product::answer(&comments).ok_or(ProductError::NoProposal(number))?;
    // The issue and its memo say the same repo and the same project, and the issue is still of that project: the owner's
    // letter is an answer to what they read, not to what it became.
    let same = asked.is_some_and(|asked| {
        asked.repo == proposal.repo && asked.project == proposal.project && asked.project == project
    });
    if !same {
        return Err(ProductError::Changed(number));
    }
    // The proposal names the owner it was made for: with another configuration it is not this tracker's to carry out.
    if product::own_repo(&proposal.repo, owner).as_deref() != Some(proposal.repo.as_str()) {
        return Err(ProductError::NotOwn {
            value: proposal.repo,
            owner: owner.clone(),
        });
    }
    let discarded = task.status == Some(Status::Discarded)
        || (task.state == IssueState::Closed && task.state_reason.as_deref() == Some(NOT_PLANNED));
    let answer = if discarded {
        OwnerAnswer::Discarded
    } else {
        answer
    };
    if task.status.is_none() && !discarded {
        return Err(ProductError::NoStatus(number));
    }
    let chosen = product::chosen_name(&proposal, &answer, given.as_deref().map(name_of))
        .map_err(|why| ProductError::NoName { number, why })?;
    let repo = own(&chosen, owner)?;
    let issues = open_issues::<ProductError>(on.tracker, on.binding)?;
    let objective = objective(&issues, &project)?;
    let registered =
        product::register(&objective.body, owner, &repo).map_err(|why| ProductError::Registry {
            project: project.clone(),
            why,
        })?;
    let found = reads.repo(owner, &chosen).map_err(ProductError::Refused)?;
    if let Some(found) = &found {
        if !found.full_name.eq_ignore_ascii_case(&repo) {
            return Err(ProductError::Moved {
                asked: repo,
                found: found.full_name.clone(),
            });
        }
        if !found.private {
            return Err(ProductError::Public(repo));
        }
    }
    let done = found.is_some() && registered.body.is_none();
    if task.state == IssueState::Closed && !done {
        return Err(ProductError::Closed(number));
    }
    if found.is_none() {
        let label = format!("[{project}] ");
        let title = &objective.task.title;
        let title = title.strip_prefix(&label).unwrap_or(title);
        let description = catalog.message_with("product-repo-description", "title", title);
        on.tracker
            .create_private_repo(&repo, &truncated(&description, REPO_DESCRIPTION))?;
    }
    let write = registered.body.is_some();
    let registered = if write {
        add_to_the_registry(on, reads, objective.task.number, &repo).map_err(|reason| {
            ProductError::NotRegistered {
                repo: repo.clone(),
                reason,
            }
        })?
    } else {
        registered
    };
    Ok(Created {
        objective: objective.task.number,
        created: found.is_none(),
        registered: write,
        products: registered.products,
        folder: Registry::parse(&objective.body).folder().map(str::to_owned),
        project,
        repo,
    })
}

/// `repo` written among the products in the body of the Objective `number` as it is now: the tracker took a while to make
/// the repo, and whoever wrote in the body in the meantime loses nothing.
fn add_to_the_registry(
    on: On<'_>,
    reads: &dyn ProductReads,
    number: u64,
    repo: &str,
) -> Result<product::Registered, String> {
    let now = reads
        .issue(number)?
        .ok_or_else(|| format!("issue #{number} not found"))?;
    let registered = product::register(&now.body, &on.config.owner, repo)
        .map_err(|why| format!("the registry changed: {why:?}"))?;
    if let Some(body) = &registered.body {
        on.tracker
            .edit_body(number, body)
            .map_err(|error| error.to_string())?;
    }
    Ok(registered)
}
