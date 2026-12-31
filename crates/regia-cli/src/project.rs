//! `setup`, `project new` and `project set`, natively (the prototype's commands of the base labels, of a new project
//! and of a project's levers), with the arguments of the facade table (`table/setup.toml`, `table/project.toml`). Not subcommands of
//! the CLI's parser: while their group runs on the prototype, the facade takes their argv as it is.
//!
//! Each calls the tracker as the prototype does, reads included and in the same order, and checks its arguments where
//! the prototype checks them, some only after the read of the open issues. `project new` records its line in the sessions'
//! log after the parser's checks and before its own, with the id as given (#445/V5); the other two record none, as in
//! the prototype. What `project new` writes once its arguments are checked is `regia_runtime::project::create`, which the app
//! calls too (#846): the label, the Objective with its registry, its status, the Project's field that mirrors the project
//! label, whose failure is a warning (#454), and the scaffold. The dossier's repo (`--repo`) is made here.
//!
//! The Objective's label is written with the name the tracker has: `project new` reads the names of the repo's labels
//! once, right before it creates the issue, a read of the product's own that the comparisons with the prototype leave
//! out. `setup` reads nothing: it creates the labels in the user's language.

use std::fs;
use std::path::Path;

use clap::Parser;
use regia_core::{
    NotRealigned, ProductsLine, ProjectLever, Realigned, Registry, SignatureRole, Tracker,
    TrackerBinding, TrackerConfigV1, base_labels, comment_id, locations_list, no_locations_word,
    no_products_word, products_list, project_of_labels, pystr, realign_products, registry_key,
    registry_key_count, registry_marker, registry_with, repo_argument, scaffold_root_files, sign,
};
use regia_exec::{DossierPath, Text};
use regia_facade::{Table, TextFileError};
use regia_git::{FirstPush, Git, LinkError, Linked, PushStep};
use regia_github::{GhTracker, repo_url};
use regia_i18n::{Arg, Catalog};
use regia_identity::PROTOTYPE_NAME;
use regia_runtime::project::{
    self, DEFAULT_AUTO, DEFAULT_COLOR, DEFAULT_PRIORITY, DEFAULT_WIP, NewProject, On, OpenIssue,
    ProjectError, pathlib, truncated, valid_id,
};
use regia_runtime::setup::label_words_of;
use serde_json::json;

use crate::clock::Clock;
use crate::comment::{is_this_session_s_step, record_own, session};
use crate::declare::record_activity;
use crate::field::ConfigOnDisk;
use crate::print_json;
use crate::reads::{parse, python_int};
use crate::task::tracker_error;

/// What stands for a value the registry does not give, in the text, as the prototype prints it.
const NONE: &str = "—";

/// The longest description GitHub takes for a repo, as the prototype cuts it: in characters.
const REPO_DESCRIPTION: usize = 350;

#[derive(Parser)]
#[command(name = "setup", args_override_self = true)]
struct SetupArgs {
    /// Accepted and ignored: the command prints a line of text, as the prototype does.
    #[arg(long)]
    json: bool,
}

#[derive(Parser)]
#[command(name = "project new", args_override_self = true)]
struct NewArgs {
    /// Lowercase letters, digits and dashes.
    #[arg(long)]
    id: String,
    #[arg(long)]
    title: String,
    /// The dossier's folder, where the scaffold goes. Without it there is none.
    #[arg(long, default_value = "")]
    folder: String,
    /// Without it: the prototype's general playbook.
    #[arg(long)]
    playbook: Option<String>,
    #[arg(long)]
    objective: String,
    #[arg(long)]
    definition_of_done: String,
    #[arg(long, default_value = "")]
    mandate: String,
    /// An integer of 1 or more, 1 the first.
    #[arg(long, default_value = DEFAULT_PRIORITY)]
    priority: String,
    /// The tasks run at once: an integer from 1 to 10.
    #[arg(long, default_value = DEFAULT_WIP)]
    wip: String,
    /// `no`, or the hours after which a reversible choice is taken alone.
    #[arg(long, default_value = DEFAULT_AUTO)]
    auto_defaults: String,
    #[arg(long, default_value = DEFAULT_COLOR)]
    color: String,
    /// The dossier's private repo to create, `<name>` or `<owner>/<name>`: it needs `--folder`.
    #[arg(long)]
    repo: Option<String>,
    /// The products' repos, separated by commas, or `none`.
    #[arg(long)]
    products: Option<String>,
    /// Machine-readable output: this is the contract the agents use.
    #[arg(long)]
    json: bool,
}

#[derive(Parser)]
#[command(name = "project set", args_override_self = true)]
struct SetArgs {
    #[arg(long)]
    project: String,
    /// The dossier's repo, which exists already: `<name>` or `<owner>/<name>`.
    #[arg(long)]
    repo: Option<String>,
    /// The products' repos, separated by commas, or `none`.
    #[arg(long)]
    products: Option<String>,
    /// Where the products' clones are, `<owner>/<name>=<alias>/<path>` separated by commas, or `none`.
    #[arg(long)]
    locations: Option<String>,
    #[arg(long)]
    wip: Option<String>,
    #[arg(long)]
    priority: Option<String>,
    /// What would be written, and nothing written.
    #[arg(long)]
    dry_run: bool,
    /// Machine-readable output: this is the contract the agents use.
    #[arg(long)]
    json: bool,
}

/// `command` natively, if this module has it: its exit code, or the error to print.
pub(crate) fn run(command: &str, args: &[String], catalog: &Catalog) -> Option<Result<u8, String>> {
    let outcome = match command {
        "setup" => parse::<SetupArgs>(command, args).map(|_| setup(catalog)),
        "project new" => parse::<NewArgs>(command, args).map(|args| new(&args, catalog)),
        "project set" => parse::<SetArgs>(command, args).map(|args| set(&args, catalog)),
        "project mirror" => parse::<crate::field::MirrorArgs>(command, args)
            .map(|args| crate::field::mirror(&args, catalog)),
        _ => return None,
    };
    Some(outcome.unwrap_or_else(Ok))
}

/// `setup`: the base labels, in their order, each created or updated in place with its color, and with the name and the
/// description of the user's language (#452): in Italian the prototype's, byte for byte; in English the name is the
/// label's id. Nothing is read.
fn setup(catalog: &Catalog) -> Result<u8, String> {
    let config = crate::tracker_config()?;
    let tracker = GhTracker::new(&config);
    for label in base_labels() {
        let (name, description) = label_words_of(catalog, &label);
        tracker
            .create_label(&name, &label.color, &description)
            .map_err(tracker_error)?;
    }
    println!("{}", catalog.message("setup-labels-ready"));
    Ok(0)
}

/// The tracker's configuration, its binding, and the tracker it names.
fn tracker() -> Result<(TrackerConfigV1, TrackerBinding, GhTracker), String> {
    let config = crate::tracker_config()?;
    let binding = TrackerBinding::new(&config).map_err(|error| error.to_string())?;
    let tracker = GhTracker::new(&config);
    Ok((config, binding, tracker))
}

/// The open issues, every page of them, in the tracker's order, as the prototype reads them for these writes
/// (`all_issues()`, with no closed one).
fn open_issues(tracker: &GhTracker, binding: &TrackerBinding) -> Result<Vec<OpenIssue>, String> {
    project::open_issues::<ProjectError>(tracker, binding).map_err(|error| error.to_string())
}

/// The value of `--products` in format v1: the contract's word for none becomes the prototype's, as the facade
/// translates it; any other passes as it is.
fn products_value(command: &str, value: &str) -> Result<String, String> {
    table_value(command, "--products", value)
}

/// The value of `option` of `command` in format v1, as the facade translates it: its keywords become the prototype's,
/// and any other value passes as it is.
fn table_value(command: &str, option: &str, value: &str) -> Result<String, String> {
    let argv = Table::embedded()
        .python_argv(command, &[format!("{option}={value}")])
        .map_err(|error| error.to_string())?;
    argv.last()
        .and_then(|arg| arg.split_once('='))
        .map(|(_, value)| value.to_owned())
        .ok_or_else(|| format!("{option} '{value}'"))
}

/// `project new`: the repo of the dossier when `--repo` asks for one, the label, the Objective with its registry
/// and its status, the scaffold of the dossier, and its folder linked to the repo, in the prototype's order.
fn new(args: &NewArgs, catalog: &Catalog) -> Result<u8, String> {
    let (config, binding, tracker) = tracker()?;
    record_activity("project new", Some(&args.id), None, catalog);
    let id = pystr::strip(&args.id).to_lowercase();
    if !valid_id(&id) {
        return Err("project id: lowercase letters, digits and dashes only".to_owned());
    }
    let wip = ProjectLever::Wip
        .parse(&args.wip)
        .map_err(|error| error.to_string())?;
    let priority = ProjectLever::Priority
        .parse(&args.priority)
        .map_err(|error| error.to_string())?;
    let issues = open_issues(&tracker, &binding)?;
    if project::objective_of(&issues, &id).is_some() {
        return Err(ProjectError::Exists(id).to_string());
    }
    let git = Git::resolve();
    // The registry keeps the folder as it is written, and the commands that read it run elsewhere: a relative folder is
    // made absolute against the caller's, by the rule the facade applies for the prototype (#908/V4 of the dossier).
    let folder = if args.folder.is_empty() {
        String::new()
    } else {
        let here =
            std::env::current_dir().map_err(|error| format!("the current folder: {error}"))?;
        regia_facade::absolute_folder(&args.folder, &here)
    };
    let repo = match args.repo.as_deref().filter(|repo| !repo.is_empty()) {
        None => None,
        Some(value) => {
            if folder.is_empty() {
                return Err("--repo needs --folder: the dossier is the project's folder".to_owned());
            }
            let full = repo_argument(value, &config.owner)?;
            let url = repo_url(&full);
            if let Ok(git) = &git
                && let Some(origin) = regia_git::other_origin(git, Path::new(&folder), &url)
            {
                return Err(format!(
                    "the folder has an origin already ({origin}), other than {url}: no repo created"
                ));
            }
            Some(full)
        }
    };
    let products = args.products.as_deref().map(|value| {
        products_value("project new", value).and_then(|value| products_list(&value, &config.owner))
    });
    let products = products.transpose()?;
    // Before the label and the issue: when the repo cannot be made, no Objective is left without its dossier.
    if let Some(full) = &repo {
        let description = truncated(
            &format!("[{PROTOTYPE_NAME}] {}", args.title),
            REPO_DESCRIPTION,
        );
        tracker
            .create_private_repo(full, &description)
            .map_err(tracker_error)?;
        if let Err(error) = tracker.add_repo_topic(full, PROTOTYPE_NAME) {
            eprintln!(
                "{} ({error})",
                catalog.message_with("project-new-topic-not-added", "repo", full)
            );
        }
    }
    let made = project::create(
        On {
            tracker: &tracker,
            binding: &binding,
            config: &config,
        },
        &mut ConfigOnDisk::of_the_command(),
        &NewProject {
            id: &id,
            title: &args.title,
            folder: &folder,
            playbook: args.playbook.as_deref(),
            objective: &args.objective,
            definition_of_done: &args.definition_of_done,
            mandate: &args.mandate,
            priority,
            wip,
            auto_defaults: &args.auto_defaults,
            color: &args.color,
            repo: repo.as_deref(),
            products: products.as_deref(),
        },
        catalog,
        &mut |line| eprintln!("{line}"),
    )
    .map_err(|error| error.to_string())?;
    let (number, created) = (made.number, made.scaffold);
    let clock = Clock::read()?;
    let mut linked = None;
    if let Some(full) = &repo {
        let folder = Path::new(&folder);
        let git = git.map_err(|error| {
            link_error(full, &LinkError::Init(format!("git cannot run: {error}")))
        })?;
        let link = regia_git::link(&git, folder, &repo_url(full))
            .map_err(|error| link_error(full, &error))?;
        let first = (link == Linked::Init).then(|| {
            let files: Vec<DossierPath> = created.iter().map(|(_, path)| path.clone()).collect();
            let message =
                Text::parse(&catalog.message_with("project-first-commit", "project", &id))
                    .map_err(|error| error.to_string());
            match message {
                Ok(message) => first_push_sentence(
                    &regia_git::first_push(&git, folder, &files, &message, clock.commit_date()),
                    catalog,
                ),
                Err(error) => first_push_sentence(
                    &FirstPush::Failed {
                        step: PushStep::Commit,
                        reason: error,
                    },
                    catalog,
                ),
            }
        });
        linked = Some((full.clone(), link, first));
    }
    let shown: Vec<String> = created.iter().map(|(shown, _)| shown.clone()).collect();
    if args.json {
        let mut out = json!({"project": id, "objective": number, "scaffold": shown});
        if let Some((full, link, first)) = &linked {
            out["repo"] = json!(full);
            out["git"] = json!(match link {
                Linked::Init => "init",
                Linked::Existing => "existing",
            });
            out["first_push"] = json!(first);
        }
        print_json(&out)?;
        return Ok(0);
    }
    println!(
        "{} {}",
        catalog.message_with("project-new-project", "project", &id),
        catalog.message_with("project-new-objective", "number", &number.to_string())
    );
    for path in &shown {
        println!(
            "  {}",
            catalog.message_with("project-new-created", "path", path)
        );
    }
    if let Some((full, link, first)) = &linked {
        let folder = match link {
            Linked::Init => catalog.message("project-new-folder-init"),
            Linked::Existing => catalog.message("project-new-folder-existing"),
        };
        let origin = catalog.message_with("project-new-origin", "url", &repo_url(full));
        println!(
            "  {} {folder} {origin}",
            catalog.message_with("project-new-repo", "repo", full)
        );
        if let Some(first) = first {
            println!(
                "  {}",
                catalog.message_with("project-new-first-push", "outcome", first)
            );
        }
    }
    Ok(0)
}

/// The error of a link that failed: the repo exists by then, and the message says so.
fn link_error(full: &str, error: &LinkError) -> String {
    match error {
        LinkError::Init(reason) => {
            format!("repo {full} created, but git init in the folder failed: {reason}")
        }
        LinkError::Remote(reason) => {
            format!("repo {full} created, but git remote add failed: {reason}")
        }
    }
}

/// The outcome of the first push as the sentence the prototype gives it, in the user's language.
fn first_push_sentence(outcome: &FirstPush, catalog: &Catalog) -> String {
    match outcome {
        FirstPush::Pushed(sha) => catalog.message_with("project-first-push-pushed", "sha", sha),
        FirstPush::Nothing => catalog.message("project-first-push-nothing"),
        FirstPush::NoBranch(reason) => {
            catalog.message_with("project-first-push-no-branch", "reason", reason)
        }
        FirstPush::Failed { step, reason } => {
            let id = match step {
                PushStep::Add => "project-first-push-add-failed",
                PushStep::Commit => "project-first-push-commit-failed",
                PushStep::Push => "project-first-push-push-failed",
            };
            catalog.message_with(id, "reason", reason)
        }
    }
}

/// The integer of a lever in the registry, as Python's `int()` reads it; none when it is missing or not a number.
fn lever_value(registry: &Registry, lever: ProjectLever) -> Option<i64> {
    registry.get(lever.key()).and_then(python_int)
}

/// `project set`: the keys of the registry in the Objective's body, the rest of the body as it was, and when a
/// lever changes a signed comment with the before and the after (#156 of the dossier).
fn set(args: &SetArgs, catalog: &Catalog) -> Result<u8, String> {
    let (config, binding, tracker) = tracker()?;
    let mut keys: Vec<(&str, String)> = Vec::new();
    if let Some(value) = &args.repo {
        keys.push((registry_key("repo"), repo_argument(value, &config.owner)?));
    }
    if let Some(value) = &args.products {
        let products = products_list(&products_value("project set", value)?, &config.owner)?;
        keys.push((
            registry_key("products"),
            if products.is_empty() {
                no_products_word().to_owned()
            } else {
                products.join(", ")
            },
        ));
    }
    if let Some(value) = &args.locations {
        let locations = locations_list(
            &table_value("project set", "--locations", value)?,
            &config.owner,
        )?;
        let joined: Vec<String> = locations
            .iter()
            .map(|(repo, place)| format!("{repo}={place}"))
            .collect();
        keys.push((
            registry_key("locations"),
            if joined.is_empty() {
                no_locations_word().to_owned()
            } else {
                joined.join(", ")
            },
        ));
    }
    let mut levers: Vec<(ProjectLever, u64)> = Vec::new();
    for (lever, value) in [
        (ProjectLever::Wip, &args.wip),
        (ProjectLever::Priority, &args.priority),
    ] {
        if let Some(value) = value {
            levers.push((
                lever,
                lever.parse(value).map_err(|error| error.to_string())?,
            ));
        }
    }
    if keys.is_empty() && levers.is_empty() {
        return Err(
            "nothing to set: pass --repo, --products, --locations, --wip and/or --priority"
                .to_owned(),
        );
    }
    let id = pystr::strip(&args.project).to_lowercase();
    // The first open Objective of the project, in the tracker's order.
    let (number, body) = open_issues(&tracker, &binding)?
        .into_iter()
        .find(|issue| issue.task.objective && issue.task.project.as_deref() == Some(id.as_str()))
        .map(|issue| (issue.task.number, issue.body))
        .ok_or_else(|| format!("unknown project '{id}'"))?;
    // A lever written twice would be rewritten where it is first and read where it is last.
    for (lever, _) in &levers {
        if registry_key_count(&body, lever.key()) > 1 {
            return Err(format!(
                "the registry of '{id}' has the key '{}' more than once: fix it by hand in the Objective",
                lever.key()
            ));
        }
    }
    let before = Registry::parse(&body);
    // A lever already at its value is not written again.
    let changes: Vec<(ProjectLever, Option<String>, u64)> = levers
        .iter()
        .filter(|(lever, value)| lever_value(&before, *lever) != i64::try_from(*value).ok())
        .map(|(lever, value)| (*lever, before.get(lever.key()).map(str::to_owned), *value))
        .collect();
    keys.extend(
        changes
            .iter()
            .map(|(lever, _, value)| (lever.key(), value.to_string())),
    );
    let pairs: Vec<(&str, &str)> = keys
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    let new_body = registry_with(&body, &pairs)
        .ok_or_else(|| format!("the issue has no block <!-- {} -->", registry_marker()))?;
    let written = !args.dry_run && new_body != body;
    if written {
        tracker
            .edit_body(number, &new_body)
            .map_err(tracker_error)?;
    }
    let changed: Vec<String> = changes
        .iter()
        .map(|(lever, before, after)| {
            format!(
                "{} {} → {after}",
                lever.key(),
                before
                    .as_deref()
                    .filter(|before| !before.is_empty())
                    .unwrap_or(NONE)
            )
        })
        .collect();
    let changed = changed.join(", ");
    let comment = if written && !changes.is_empty() {
        levers_comment(&tracker, number, &changed, catalog)
    } else {
        None
    };
    let after = Registry::parse(&new_body);
    let (repo, products) = (after.repo(), after.products(&config.owner));
    let locations: serde_json::Map<String, serde_json::Value> = after
        .locations()
        .into_iter()
        .map(|(repo, place)| (repo, json!(place)))
        .collect();
    let (wip, priority) = (
        lever_value(&after, ProjectLever::Wip),
        lever_value(&after, ProjectLever::Priority),
    );
    // The products' line of the dossier's `AGENTS.md` follows the registry: the registry is written by then, so a
    // line not realigned is a warning.
    let agents = match &args.products {
        Some(_) => Some(realign_agents(after.folder(), &products, args.dry_run)?),
        None => None,
    };
    if let Some(agents) = &agents {
        agents_warning(agents, catalog);
    }
    if args.json {
        let mut out = json!({
            "project": id, "objective": number, "repo": repo, "products": products, "locations": locations,
            "wip": wip, "priority": priority, "written": written, "comment": comment,
        });
        if let Some(agents) = &agents {
            out["agents_md"] = agents_json(agents);
        }
        print_json(&out)?;
        return Ok(0);
    }
    let shown = |value: Option<String>| value.unwrap_or_else(|| NONE.to_owned());
    let products = if products.is_empty() {
        NONE.to_owned()
    } else {
        products.join(", ")
    };
    let mut line = format!(
        "{} (#{number}): {} {} {} {}",
        catalog.message_with("project-set-project", "project", &id),
        catalog.message_with("project-set-repo", "value", &shown(repo)),
        catalog.message_with("project-set-products", "value", &products),
        catalog.message_with(
            "project-set-wip",
            "value",
            &shown(wip.map(|wip| wip.to_string()))
        ),
        catalog.message_with(
            "project-set-priority",
            "value",
            &shown(priority.map(|priority| priority.to_string()))
        ),
    );
    if args.dry_run {
        line.push(' ');
        line.push_str(&catalog.message("project-set-dry-run"));
    }
    println!("{line}");
    if written && !changes.is_empty() {
        println!(
            "  {}",
            catalog.message_with("project-set-levers-changed", "changes", &changed)
        );
    }
    if let Some(line) = agents
        .as_ref()
        .and_then(|agents| agents_line(agents, &id, catalog))
    {
        println!("{line}");
    }
    Ok(0)
}

/// On stderr, that the products' line of `AGENTS.md` was not realigned, and why.
pub(crate) fn agents_warning(agents: &Result<AgentsDone, AgentsNotDone>, catalog: &Catalog) {
    if let Err(not_done) = agents {
        eprintln!(
            "{}",
            catalog.message_with("project-agents-not-realigned", "reason", &not_done.reason)
        );
    }
}

/// The text's line on what was done to the products' line of `AGENTS.md`, if anything was.
pub(crate) fn agents_line(
    agents: &Result<AgentsDone, AgentsNotDone>,
    project: &str,
    catalog: &Catalog,
) -> Option<String> {
    let done = agents.as_ref().ok()?;
    let action = catalog.message(match done.action? {
        ProductsLine::Replaced => "project-agents-replaced",
        ProductsLine::Added => "project-agents-added",
        ProductsLine::Removed => "project-agents-removed",
    });
    let tail = if done.dry_run {
        format!(" {}", catalog.message("project-set-dry-run"))
    } else {
        format!(
            "; {}",
            catalog.message_with("project-agents-not-committed", "project", project)
        )
    };
    Some(format!(
        "  {}{tail}",
        catalog.message_with("project-agents-line", "action", &action)
    ))
}

/// The sentence of a text that could not be taken from its file.
pub(crate) fn text_file_message(error: &TextFileError, catalog: &Catalog) -> String {
    let say = |id: &str, args: &[(&str, &str)]| {
        let args: Vec<(&str, Arg<'_>)> = args
            .iter()
            .map(|(name, value)| (*name, Arg::Text(value)))
            .collect();
        catalog.message_args(id, &args)
    };
    match error {
        TextFileError::Unreadable {
            option,
            file,
            reason,
        } => say(
            "project-text-file-unreadable",
            &[("option", option), ("file", file), ("reason", reason)],
        ),
        TextFileError::Empty { option, file } => say(
            "project-text-file-empty",
            &[("option", option), ("file", file)],
        ),
        TextFileError::NoFile { option } => say("project-text-no-file", &[("option", option)]),
        TextFileError::Twice {
            option,
            file_option,
        } => say(
            "project-text-twice",
            &[("option", option), ("file-option", file_option)],
        ),
    }
}

/// The products' line of the dossier's `AGENTS.md`, realigned: the file, and what was done to its line, none when it
/// says the products already.
pub(crate) struct AgentsDone {
    file: String,
    action: Option<ProductsLine>,
    dry_run: bool,
}

/// Why the line was not realigned, and the file when the folder is there.
pub(crate) struct AgentsNotDone {
    file: Option<String>,
    reason: String,
}

/// `riallinea_prodotti`: the products' line of the `AGENTS.md` in the project's folder realigned with `products`,
/// written unless `dry_run`; the reason when the folder, the file or its field is missing. Only a failure to read or
/// write the file is an error.
pub(crate) fn realign_agents(
    folder: Option<&str>,
    products: &[String],
    dry_run: bool,
) -> Result<Result<AgentsDone, AgentsNotDone>, String> {
    let Some(folder) = folder.filter(|folder| Path::new(folder).is_dir()) else {
        return Ok(Err(AgentsNotDone {
            file: None,
            reason: NotRealigned::NoFolder.reason(),
        }));
    };
    let [agents, _] = scaffold_root_files();
    let path = pathlib(folder).join(agents);
    let file = path.display().to_string();
    if !path.is_file() {
        return Ok(Err(AgentsNotDone {
            file: Some(file),
            reason: NotRealigned::NoAgents.reason(),
        }));
    }
    let text = fs::read(&path).map_err(|error| format!("{file}: {error}"))?;
    let action = match realign_products(&text, products) {
        Realigned::NoField => {
            return Ok(Err(AgentsNotDone {
                file: Some(file),
                reason: NotRealigned::NoField.reason(),
            }));
        }
        Realigned::Unchanged => None,
        Realigned::Changed(action, bytes) => {
            if !dry_run {
                fs::write(&path, bytes).map_err(|error| format!("{file}: {error}"))?;
            }
            Some(action)
        }
    };
    Ok(Ok(AgentsDone {
        file,
        action,
        dry_run,
    }))
}

/// The output's account of the products' line: the file, the outcome, the action and the reason.
pub(crate) fn agents_json(agents: &Result<AgentsDone, AgentsNotDone>) -> serde_json::Value {
    match agents {
        Ok(done) => json!({
            "file": done.file,
            "outcome": match (done.action, done.dry_run) {
                (None, _) => "unchanged",
                (Some(_), true) => "dry_run",
                (Some(_), false) => "realigned",
            },
            "action": done.action.map(|action| match action {
                ProductsLine::Replaced => "replaced",
                ProductsLine::Added => "added",
                ProductsLine::Removed => "removed",
            }),
            "reason": null,
        }),
        Err(not_done) => json!({
            "file": not_done.file, "outcome": "not_written", "action": null, "reason": not_done.reason,
        }),
    }
}

/// The comment that records the levers on the Objective, signed as every comment of the CLI, and its id. The body is
/// written by then: a failure here is a warning, and no comment.
fn levers_comment(
    tracker: &GhTracker,
    number: u64,
    changed: &str,
    catalog: &Catalog,
) -> Option<u64> {
    let body = catalog.message_with("project-levers-comment", "changes", changed);
    let session = session();
    // Read once, before signing; a failure leaves no project, and is told after the write.
    let project = tracker
        .labels(number)
        .map(|labels| project_of_labels(&labels));
    let clock = Clock::read().ok();
    let step_of_this_session = match (&project, &clock) {
        (Ok(Some(project)), Some(clock)) => {
            is_this_session_s_step(clock, project, session.as_deref())
        }
        _ => false,
    };
    let role = SignatureRole::of_comment(false, step_of_this_session, None);
    let printed = match tracker.add_comment(number, &sign(&body, role, session.as_deref())) {
        Ok(printed) => printed,
        Err(error) => {
            eprintln!(
                "{} ({error})",
                catalog.message("project-levers-comment-failed")
            );
            return None;
        }
    };
    let id = comment_id(pystr::strip(&printed));
    if let (Some(id), Some(clock)) = (id, &clock)
        && let Err(error) = record_own(clock, id, &project, session.as_deref())
    {
        eprintln!(
            "{} ({error})",
            catalog.message_with("comment-id-not-recorded", "id", &id.to_string())
        );
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The contract's word for no products becomes the prototype's, and any other value passes as it is.
    #[test]
    fn none_is_the_contract_s_word_for_no_products() {
        assert_eq!(
            products_value("project set", "none").unwrap(),
            no_products_word()
        );
        assert_eq!(products_value("project new", "a/b, c").unwrap(), "a/b, c");
        assert_eq!(products_value("project set", "None").unwrap(), "None");
        assert_eq!(products_value("project set", "a=b").unwrap(), "a=b");
    }

    /// The contract's word for no locations becomes the prototype's, and a location passes as it is, its alias too.
    #[test]
    fn none_is_the_contract_s_word_for_no_locations() {
        assert_eq!(
            table_value("project set", "--locations", "none").unwrap(),
            no_locations_word()
        );
        assert_eq!(
            table_value("project set", "--locations", "o/a=x/y").unwrap(),
            "o/a=x/y"
        );
    }

    /// #452, T3: the labels `setup` writes in Italian are format v1's, name and description byte for byte, the
    /// prototype's; in English the name is the id, which the binding recognizes, and the description is English. Every
    /// word is in the catalog: none is its key, empty, or longer than GitHub takes.
    #[test]
    fn the_labels_are_the_catalog_s_italian_the_prototype_s_and_english_their_ids() {
        use regia_i18n::Language;
        let (it, en) = (Catalog::new(Language::It), Catalog::new(Language::En));
        let binding = TrackerBinding::new(&TrackerConfigV1 {
            owner: "o".into(),
            repo: "r".into(),
            project_id: "p".into(),
            status_field_id: "f".into(),
            status_options: regia_core::status_option_names()
                .into_iter()
                .map(|name| (name.clone(), format!("opt-{name}")))
                .collect(),
            project_url: None,
            project_field_configured: false,
            project_field: Default::default(),
        })
        .unwrap();
        for label in base_labels() {
            assert_eq!(
                label_words_of(&it, &label),
                (label.name.clone(), label.description.clone()),
                "{}",
                label.id
            );
            let (name, description) = label_words_of(&en, &label);
            assert_eq!(name, label.id, "the English name is the id");
            assert_ne!(
                description, label.description,
                "{}: the English description is English",
                label.id
            );
            for word in [&name, &description] {
                assert!(
                    !word.is_empty()
                        && !word.starts_with("label-")
                        && word.chars().count() <= project::LABEL_DESCRIPTION,
                    "{}: {word:?}",
                    label.id
                );
                assert_eq!(word.trim(), word.as_str());
            }
        }
        let session = &base_labels()[4];
        assert!(
            binding.is_session_label(&label_words_of(&en, session).0)
                && binding.is_session_label(&label_words_of(&it, session).0)
        );
    }
}
