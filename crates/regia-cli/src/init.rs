//! `init`, `init plan`, `init derive` and `init apply`, natively: the plan of the tracker and of this machine, the
//! writes that complete the tracker, and the local configuration derived from a tracker that has everything, with the
//! arguments of the facade table (`table/setup.toml`). `init` alone is the plan with the prototype's defaults. Not
//! subcommands of the CLI's parser: while their group runs on the prototype, the facade takes their argv as it is.
//!
//! The JSON is the table's; an item's detail and the text are the catalog's, in Italian the prototype's words. The
//! exit codes are the prototype's (`conformita.md` §7.2 of the dossier): 0 when the plan was computed, and for `derive`
//! and `apply` when the file was written, was the same already, or would be; 1 when the plan cannot be computed; 2 for
//! a wrong argument, as argparse exits; 3 when the destination exists and differs, without `--overwrite`; 4 when the
//! tracker is not ready, and for `apply` when an item only the user can settle stops every write; 5 when a write
//! failed.
//!
//! `apply` writes what the plan calls for, in the prototype's order and with its command lines, then derives the
//! configuration from the plan computed again; `--dry-run` writes nothing, neither to the tracker nor to a file, and
//! lists the writes it would make.
//!
//! `derive`, and `apply` when it derives, also anchor the app to the tracker they derive, in the app's configuration
//! folder (threat model T08, V17), when they write this machine's configuration, with no `--destination` and not in a
//! dry run: from then on every command stops on a `tracker.json` that names another repo or Project, or binds the
//! statuses otherwise. The prototype has no anchor; nothing it prints changes.
//!
//! The binary carries the agents' skill (`skills/` of the workspace, compiled in by `build.rs`, #224). The plan compares
//! the agents' copies with it, rendered with this machine's values; `apply` installs it when it writes this machine's
//! configuration, as for the anchor: with no `--destination`. A skill it cannot render (no desk project given)
//! stops every write, with 4; without `REGIA_HOME` it renders with no prototype; a copy the installer did not write as
//! it is stays, with the whole skill, and `apply` exits with 3, unless `--overwrite-skills`; a copy it cannot write
//! exits with 5.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use clap::Parser;
use regia_core::init::{
    Action, Applying, Detail, GhSaid, InitReads, InstallOutcome, Item, LabelWords, LocalConfig,
    Outcome, Placeholders, Plan, PlanOptions, RenderError, Scope, Skill, SkillCopy, SkillHint,
    SkillInstall, SkillValues, WriteFailure, apply, default_project_title, default_repo,
    new_project_statuses, plan, skill_homes,
};
use regia_core::{anchor_file, base_labels, local_config_file, pystr};
use regia_exec::RepoSlug;
use regia_github::GhInit;
use regia_i18n::{Catalog, Language};
use regia_identity::{BIN_NAME, config_dir, config_dir_var, prototype_env_var, state_dir};

include!(concat!(env!("OUT_DIR"), "/skills.rs"));
use regia_runtime::dossier_dir;
use serde_json::{Value, json};

use crate::print_json;

#[derive(Parser)]
#[command(name = "init", args_override_self = true)]
struct AloneArgs {
    /// Machine-readable output: this is the contract the agents use.
    #[arg(long)]
    json: bool,
}

#[derive(clap::Args, Default)]
struct TrackerArgs {
    /// Without it: the user `gh` is signed in as.
    #[arg(long, value_parser = owner)]
    owner: Option<String>,
    /// Without it: the prototype's tracker.
    #[arg(long, value_parser = repo)]
    repo: Option<String>,
    /// The Project's title. Without it: the prototype's.
    #[arg(long)]
    project_title: Option<String>,
}

#[derive(Parser)]
#[command(name = "init plan", args_override_self = true)]
struct PlanArgs {
    #[command(flatten)]
    tracker: TrackerArgs,
    /// The id of the desk project, for the agents' skill. Without it: the one the installed copies were made with.
    #[arg(long, value_parser = desk_project)]
    desk_project: Option<String>,
    /// Machine-readable output: this is the contract the agents use.
    #[arg(long)]
    json: bool,
}

#[derive(Parser)]
#[command(name = "init derive", args_override_self = true)]
struct DeriveArgs {
    #[command(flatten)]
    tracker: TrackerArgs,
    /// The file to write. Without it: the local configuration of the state folder.
    #[arg(long)]
    destination: Option<String>,
    /// Replaces a destination that says something else.
    #[arg(long)]
    overwrite: bool,
    /// The id of the desk project, for the agents' skill. Without it: the one the installed copies were made with.
    #[arg(long, value_parser = desk_project)]
    desk_project: Option<String>,
    /// Machine-readable output: this is the contract the agents use.
    #[arg(long)]
    json: bool,
}

#[derive(Parser)]
#[command(name = "init apply", args_override_self = true)]
struct ApplyArgs {
    #[command(flatten)]
    tracker: TrackerArgs,
    /// The file to write. Without it: the local configuration of the state folder.
    #[arg(long)]
    destination: Option<String>,
    /// Replaces a destination that says something else.
    #[arg(long)]
    overwrite: bool,
    /// Writes nothing, to the tracker or to a file: lists the writes it would make.
    #[arg(long)]
    dry_run: bool,
    /// The id of the desk project, for the agents' skill. Without it: the one the installed copies were made with.
    #[arg(long, value_parser = desk_project)]
    desk_project: Option<String>,
    /// Replaces the agents' copies of the skill that the installation did not write as they are: changed by hand, or
    /// with files it does not know, which it removes.
    #[arg(long)]
    overwrite_skills: bool,
    /// Machine-readable output: this is the contract the agents use.
    #[arg(long)]
    json: bool,
}

/// `command` natively, if this module has it: its exit code, or the error to print.
pub(crate) fn run(command: &str, args: &[String], catalog: &Catalog) -> Option<Result<u8, String>> {
    let outcome = match command {
        "init" => parse::<AloneArgs>(command, args)
            .map(|args| plan_command(&TrackerArgs::default(), None, args.json, catalog)),
        "init plan" => parse::<PlanArgs>(command, args).map(|args| {
            plan_command(
                &args.tracker,
                args.desk_project.as_deref(),
                args.json,
                catalog,
            )
        }),
        "init derive" => {
            parse::<DeriveArgs>(command, args).map(|args| derive_command(&args, catalog))
        }
        "init apply" => parse::<ApplyArgs>(command, args).map(|args| apply_command(&args, catalog)),
        _ => return None,
    };
    Some(outcome.unwrap_or_else(Ok))
}

/// The arguments, or the exit of a wrong one: 2, as the prototype's argparse exits, and 0 for help.
fn parse<T: Parser>(name: &str, args: &[String]) -> Result<T, u8> {
    T::try_parse_from(std::iter::once(name).chain(args.iter().map(String::as_str))).map_err(
        |error| {
            let _ = error.print();
            u8::try_from(error.exit_code()).unwrap_or(2)
        },
    )
}

/// An owner GitHub allows, the only kind that reaches argv.
fn owner(text: &str) -> Result<String, String> {
    RepoSlug::parse(&format!("{text}/x"))
        .map(|_| text.to_owned())
        .map_err(|error| error.to_string())
}

/// A repo's name GitHub allows, the only kind that reaches argv.
fn repo(text: &str) -> Result<String, String> {
    RepoSlug::parse(&format!("x/{text}"))
        .map(|_| text.to_owned())
        .map_err(|error| error.to_string())
}

/// A project's id, as the skill names the desk: letters, digits, `-`, `_` and `.`, not starting with `-`.
fn desk_project(text: &str) -> Result<String, String> {
    let fits = text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if fits && !text.is_empty() && !text.starts_with('-') {
        Ok(text.to_owned())
    } else {
        Err(format!("`{text}` is not a project id"))
    }
}

/// `init plan`, and `init` alone: the plan, in JSON or in text; exit 0 whatever its items say.
fn plan_command(
    tracker: &TrackerArgs,
    desk: Option<&str>,
    json: bool,
    catalog: &Catalog,
) -> Result<u8, String> {
    let mut gh = GhInit::new();
    let plan = compute(&plan_options(tracker, desk, catalog), &mut gh)?;
    if json {
        print_json(&plan_json(&plan, &gh, catalog))?;
    } else {
        let items: Vec<&Item> = plan.items.iter().collect();
        print!("{}", plan_text(&plan, &items, catalog));
    }
    Ok(0)
}

/// `init derive`: the plan, then the local configuration if the tracker is ready.
fn derive_command(args: &DeriveArgs, catalog: &Catalog) -> Result<u8, String> {
    let mut gh = GhInit::new();
    let plan = compute(
        &plan_options(&args.tracker, args.desk_project.as_deref(), catalog),
        &mut gh,
    )?;
    // An empty destination is none, as for the prototype.
    let given = args
        .destination
        .as_deref()
        .filter(|destination| !destination.is_empty());
    let (code, outcome) = derive(&plan, given, args.overwrite, false, args.json, catalog)?;
    if args.json {
        let mut value = plan_json(&plan, &gh, catalog);
        value["outcome"] = json!(outcome);
        value["exit_code"] = json!(code);
        value["destination"] = json!(destination_named(given)?);
        print_json(&value)?;
    }
    Ok(code)
}

/// `init apply`: the plan with the scope that writes, the writes it calls for, then the local configuration from the
/// plan computed again. What stopped it goes on stderr; with `--json` the JSON alone goes on stdout, else the writes,
/// what the configuration became and the steps left to the user.
fn apply_command(args: &ApplyArgs, catalog: &Catalog) -> Result<u8, String> {
    let mut gh = GhInit::new();
    // An empty destination is none, as for the prototype.
    let given = args
        .destination
        .as_deref()
        .filter(|destination| !destination.is_empty());
    let options = PlanOptions {
        // The skills are this machine's, as the anchor: a file at a `--destination` is another machine's.
        installs: given.is_none(),
        overwrite_skills: args.overwrite_skills,
        ..plan_options(&args.tracker, args.desk_project.as_deref(), catalog)
    };
    let applied = apply(&options, args.dry_run, &placeholders(catalog), &mut gh)
        .map_err(|error| format!("the plan cannot be computed: {error}"))?;
    let plan = &applied.plan;
    let mut error = None;
    let (code, config) = match &applied.outcome {
        Applying::Blocked(blockers) => {
            let each: Vec<String> = blockers
                .iter()
                .map(|item| format!("{}: {}", item.name, detail(&item.detail, catalog)))
                .collect();
            eprintln!(
                "{}",
                catalog.message_with("init-apply-blocked", "items", &each.join("; "))
            );
            (4, None)
        }
        Applying::Failed(failure) => {
            let said = failure_text(failure, catalog);
            let item = match failure {
                WriteFailure::Skill { destination, .. } => destination.as_str(),
                _ => applied.writes.last().map_or("?", |(item, _)| item.as_str()),
            };
            eprintln!(
                "{}: {said}",
                catalog.message_with("init-apply-failed", "item", item)
            );
            eprintln!("{}", catalog.message("init-apply-replanned"));
            eprint!("{}", plan_text(plan, &open_items(plan), catalog));
            error = Some(said);
            (5, None)
        }
        Applying::Done => {
            if !args.json {
                let done = if args.dry_run {
                    "init-apply-would-write"
                } else {
                    "init-apply-written"
                };
                for (item, write) in &applied.writes {
                    println!(
                        "{}\n    {}",
                        catalog.message_with(done, "item", item),
                        GhInit::describe(write)
                    );
                }
                if applied.writes.is_empty() {
                    println!("{}", catalog.message("init-apply-nothing"));
                }
                for skill in &applied.skills {
                    print!("{}", skill_text(skill, catalog));
                }
            }
            for skill in &applied.skills {
                if skill.outcome == InstallOutcome::Different {
                    eprintln!(
                        "{}",
                        catalog.message_with("init-apply-skill-refused", "item", &skill.item)
                    );
                }
            }
            if args.dry_run && !applied.writes.is_empty() {
                // The tracker is not complete yet: the configuration would come after the writes.
                (0, Some("after_the_writes"))
            } else {
                let (code, outcome) = derive(
                    plan,
                    given,
                    args.overwrite,
                    args.dry_run,
                    args.json,
                    catalog,
                )?;
                (code, Some(outcome))
            }
        }
    };
    // A copy of a skill that stayed, as a destination that differs: 3, unless something worse already.
    let refused = applied
        .skills
        .iter()
        .any(|skill| skill.outcome == InstallOutcome::Different);
    let code = if code == 0 && refused { 3 } else { code };
    if args.json {
        let config = match config {
            Some(outcome) => {
                json!({"destination": destination_named(given)?, "outcome": outcome})
            }
            None => Value::Null,
        };
        let writes: Vec<Value> = applied
            .writes
            .iter()
            .map(|(item, write)| json!({"item": item, "command": GhInit::describe(write)}))
            .collect();
        let mut value = json!({
            "owner": plan.owner,
            "repo": plan.repo,
            "project_title": plan.project_title,
            "dry_run": args.dry_run,
            "writes": writes,
            "skills": applied.skills.iter().map(skill_json).collect::<Vec<Value>>(),
            "config": config,
            "ready": plan.ready(),
            "items": items_json(plan, catalog),
            "gh_calls": gh.calls(),
            "exit_code": code,
        });
        if let Some(error) = error {
            value["error"] = json!(error);
        }
        print_json(&value)?;
    } else {
        // A skill to install is this run's own work when it installs the skills, not a step by hand.
        for item in plan.items.iter().filter(|item| {
            let by_hand = item.action == Action::Manual
                || (item.action == Action::Install && !options.installs);
            by_hand && item.outcome != Outcome::Present
        }) {
            println!(
                "{}: {}",
                catalog.message_with("init-apply-by-hand", "item", &item.name),
                detail(&item.detail, catalog)
            );
        }
    }
    Ok(code)
}

/// The words a dry run answers its writes with: the ids a write would give.
/// The words `apply` creates a missing base label with when the tracker has none by its v1 name: the English ones, for
/// a tracker whose labels are English, and those of `catalog`, the user's language, for a tracker with none, as `setup`
/// writes them.
fn label_words(catalog: &Catalog) -> LabelWords {
    let words = |catalog: &Catalog| {
        base_labels()
            .iter()
            .map(|label| {
                (
                    label.id.clone(),
                    crate::project::label_words(catalog, label),
                )
            })
            .collect()
    };
    LabelWords {
        english: words(&Catalog::new(Language::En)),
        user: words(catalog),
    }
}

fn placeholders(catalog: &Catalog) -> Placeholders {
    Placeholders {
        repo_id: catalog.message("init-apply-placeholder-repo"),
        owner_id: catalog.message("init-apply-placeholder-owner"),
        project_id: catalog.message("init-apply-placeholder-project"),
        status_field_id: catalog.message("init-apply-placeholder-status-field"),
        option_ids: new_project_statuses()
            .iter()
            .map(|name| catalog.message_with("init-apply-placeholder-option", "name", name))
            .collect(),
    }
}

/// Why the writes stopped, in the catalog's words; what `gh` or GitHub said as it said it.
fn failure_text(failure: &WriteFailure, catalog: &Catalog) -> String {
    match failure {
        WriteFailure::Gh(GhSaid::Text(text)) => text.clone(),
        WriteFailure::Gh(GhSaid::Exit(code)) => {
            catalog.message_with("init-gh-exit", "code", &code.to_string())
        }
        WriteFailure::Unavailable(cause) | WriteFailure::Unreadable(cause) => cause.clone(),
        WriteFailure::NoNodeId { repo } => {
            catalog.message_with("init-apply-no-node-id", "repo", repo)
        }
        WriteFailure::NoProject => catalog.message("init-apply-no-project"),
        WriteFailure::StatusFieldKind { kind } => {
            catalog.message_with("init-status-field-kind", "kind", kind)
        }
        WriteFailure::Skill { error, .. } => error.clone(),
    }
}

/// Why the skill cannot be rendered, in the catalog's words, with what gives the missing value.
fn render_text(error: &RenderError, catalog: &Catalog) -> String {
    let braces = |name: &str| format!("{{{{{name}}}}}");
    let why = match error {
        RenderError::Unknown { file, name } => format!(
            "{file}: {}",
            catalog.message_with("init-skill-unknown", "name", &braces(name))
        ),
        RenderError::NoValue { file, name } => {
            let give = match name.as_str() {
                "DESK_PROJECT" => catalog.message("init-skill-give-desk"),
                "TRACKER_REPO" => catalog.message("init-skill-give-owner"),
                "REGIA_HOME" => {
                    catalog.message_with("init-skill-give-var", "var", &prototype_env_var("HOME"))
                }
                _ => String::new(),
            };
            format!(
                "{file}: {}{give}",
                catalog.message_with("init-skill-no-value", "name", &braces(name))
            )
        }
        RenderError::Malformed { file } => {
            format!("{file}: {}", catalog.message("init-skill-malformed"))
        }
    };
    catalog.message_with("init-skill-unrenderable", "error", &why)
}

/// The destination as the JSON names it: the one given, as given, else the local configuration of the state folder.
fn destination_named(given: Option<&str>) -> Result<String, String> {
    Ok(match given {
        Some(given) => given.to_owned(),
        None => default_destination()?.display().to_string(),
    })
}

/// The plan `options` describe, against the tracker and the copies of the skills in the home.
fn compute(options: &PlanOptions, reads: &mut dyn InitReads) -> Result<Plan, String> {
    plan(options, reads).map_err(|error| format!("the plan cannot be computed: {error}"))
}

/// What the plan of the tracker the arguments name looks at, for a command that only reads: the skills of this binary,
/// rendered with the folder of the regia system that `REGIA_HOME` names and with the desk project `desk`.
fn plan_options(tracker: &TrackerArgs, desk: Option<&str>, catalog: &Catalog) -> PlanOptions {
    PlanOptions {
        owner: tracker.owner.clone(),
        repo: tracker.repo.clone().unwrap_or_else(default_repo),
        project_title: tracker
            .project_title
            .clone()
            .unwrap_or_else(default_project_title),
        writes: false,
        skills: embedded_skills(),
        home: home(),
        values: SkillValues {
            regia_home: dossier_dir().map(|dossier| dossier.to_string_lossy().into_owned()),
            desk_project: desk.map(str::to_owned),
            ..SkillValues::default()
        },
        installs: false,
        overwrite_skills: false,
        label_words: label_words(catalog),
    }
}

/// The skills this binary carries.
fn embedded_skills() -> Vec<Skill> {
    EMBEDDED_SKILLS
        .iter()
        .map(|(name, files)| Skill {
            name: (*name).to_owned(),
            files: files
                .iter()
                .map(|(path, bytes)| ((*path).to_owned(), bytes.to_vec()))
                .collect(),
        })
        .collect()
}

/// The home that holds the agents' copies of the skills, found as Python's `Path.home()` finds it: `USERPROFILE` on
/// Windows, else `HOMEDRIVE` and `HOMEPATH`; `HOME` elsewhere. Not the system's known folder, which ignores the
/// environment a run is given; none when the environment names none, and then nothing is installed.
fn home() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    if cfg!(windows) {
        var("USERPROFILE").map(PathBuf::from).or_else(|| {
            Some(PathBuf::from(var("HOMEDRIVE").unwrap_or_default()).join(var("HOMEPATH")?))
        })
    } else {
        var("HOME").map(PathBuf::from)
    }
}

/// A skill's installation in text: what was written, or a dry run would write, in each copy; nothing when both were
/// the render already or a copy stayed (that goes on stderr).
fn skill_text(skill: &SkillInstall, catalog: &Catalog) -> String {
    let id = match skill.outcome {
        InstallOutcome::Written => "init-apply-skill-written",
        InstallOutcome::WouldWrite => "init-apply-skill-would-write",
        InstallOutcome::Same | InstallOutcome::Different => return String::new(),
    };
    let mut out = format!("{}\n", catalog.message_with(id, "item", &skill.item));
    for copy in skill
        .copies
        .iter()
        .filter(|copy| !copy.write.is_empty() || !copy.remove.is_empty())
    {
        let removed = if copy.remove.is_empty() {
            String::new()
        } else {
            catalog.message_with(
                "init-apply-skill-removed",
                "count",
                &copy.remove.len().to_string(),
            )
        };
        out.push_str(&format!(
            "    {}: {}{removed}\n",
            python_path(&copy.destination),
            catalog.message_with(
                "init-apply-skill-files",
                "count",
                &copy.write.len().to_string()
            )
        ));
    }
    out
}

/// A skill's installation in the JSON of `apply`: its item, its outcome, and for each copy its folder, the files
/// written (or that would be) and those removed.
fn skill_json(skill: &SkillInstall) -> Value {
    let outcome = match skill.outcome {
        InstallOutcome::Written => "written",
        InstallOutcome::WouldWrite => "would_write",
        InstallOutcome::Same => "same",
        InstallOutcome::Different => "different",
    };
    let copies: Vec<Value> = skill
        .copies
        .iter()
        .map(|copy| {
            json!({
                "destination": python_path(&copy.destination),
                "write": copy.write,
                "remove": copy.remove,
            })
        })
        .collect();
    json!({"item": skill.item, "outcome": outcome, "copies": copies})
}

/// The local configuration of the state folder, where every command looks for it first.
fn default_destination() -> Result<PathBuf, String> {
    let dir = state_dir()
        .ok_or_else(|| format!("no state folder: set {}", prototype_env_var("RUNTIME")))?;
    Ok(local_config_file(&dir))
}

/// What `derive` did: its exit code and its outcome in the table's words. The configuration is written only from a
/// ready tracker, and over a file that says something else only with `overwrite`; a file that says the same is left
/// as it is. Both anchor the app to that tracker, after the configuration is in place, when it is this machine's: a
/// file at a `--destination` is another machine's and anchors nothing. A dry run writes neither, and says what it
/// would do. What it says goes on stdout, or on stderr with `--json`; the refusals always on stderr.
fn derive(
    plan: &Plan,
    given: Option<&str>,
    overwrite: bool,
    dry_run: bool,
    json: bool,
    catalog: &Catalog,
) -> Result<(u8, &'static str), String> {
    let say = |line: String| {
        if json {
            eprintln!("{line}")
        } else {
            println!("{line}")
        }
    };
    let Some(config) = plan.local_config() else {
        eprintln!("{}", catalog.message("init-derive-not-ready"));
        eprint!("{}", plan_text(plan, &open_items(plan), catalog));
        return Ok((4, "not_ready"));
    };
    let destination = match given {
        Some(given) => PathBuf::from(given),
        None => default_destination()?,
    };
    // The anchor is this machine's: only the configuration of its state folder moves it. A `--destination` is a file
    // for another machine, and leaves the anchor as it is (#456/V21); a dry run writes nothing.
    let anchor = if given.is_none() && !dry_run {
        Some(anchor_destination()?)
    } else {
        None
    };
    let shown = python_path(&destination);
    if destination.exists() {
        let existing = fs::read_to_string(&destination)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        if existing.is_some_and(|existing| config.same_as(&existing)) {
            if let Some(anchor) = &anchor {
                write_anchor(anchor, &config)?;
            }
            say(catalog.message_with("init-derive-same", "path", &shown));
            return Ok((0, "same"));
        }
        if !overwrite {
            eprintln!(
                "{}",
                catalog.message_with("init-derive-different", "path", &shown)
            );
            return Ok((3, "different"));
        }
    }
    if dry_run {
        say(catalog.message_with("init-derive-would-write", "path", &shown));
        return Ok((0, "would_write"));
    }
    write_atomically(&destination, &config.file_text())
        .map_err(|error| format!("{shown}: {error}"))?;
    if let Some(anchor) = &anchor {
        write_anchor(anchor, &config)?;
    }
    say(catalog.message_with("init-derive-written", "path", &shown));
    Ok((0, "written"))
}

/// The anchor of the app's configuration folder, where `derive` anchors the app to the tracker it derives.
fn anchor_destination() -> Result<PathBuf, String> {
    let dir =
        config_dir().ok_or_else(|| format!("no configuration folder: set {}", config_dir_var()))?;
    Ok(anchor_file(&dir))
}

/// The anchor of `config` at `path`, written as the configuration is: whole or not at all.
fn write_anchor(path: &Path, config: &LocalConfig) -> Result<(), String> {
    write_atomically(path, &config.anchor().file_text())
        .map_err(|error| format!("{}: {error}", python_path(path)))
}

/// A path as Python's `pathlib` prints it: its parts joined with the system's separator.
fn python_path(path: &Path) -> String {
    path.components().collect::<PathBuf>().display().to_string()
}

/// Writes `text` at `path` as the prototype does: into a new temporary file beside it, flushed to the disk, then
/// moved into its place, so a reader finds the old file or the new one, never half of one. The folder is created if
/// it is missing; a temporary file that could not be moved is removed.
pub(crate) fn write_atomically(path: &Path, text: &str) -> io::Result<()> {
    let folder = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    fs::create_dir_all(&folder)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (temporary, mut file) = new_temporary(&folder, &name)?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    let moved = written.and_then(|()| fs::rename(&temporary, path));
    if moved.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    moved
}

/// A file of `folder` no one else has, named after `name`.
fn new_temporary(folder: &Path, name: &str) -> io::Result<(PathBuf, fs::File)> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.subsec_nanos());
    for attempt in 0..100_u32 {
        let path = folder.join(format!(
            "{name}.{}-{stamp:x}-{attempt}.tmp",
            std::process::id()
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no temporary name is free",
    ))
}

/// The plan in the table's JSON: the tracker it names, whether it is ready, its items, and the calls made to `gh`.
fn plan_json(plan: &Plan, reads: &dyn InitReads, catalog: &Catalog) -> Value {
    json!({
        "owner": plan.owner,
        "repo": plan.repo,
        "project_title": plan.project_title,
        "ready": plan.ready(),
        "items": items_json(plan, catalog),
        "gh_calls": reads.calls(),
    })
}

/// The items of the plan in the table's JSON.
fn items_json(plan: &Plan, catalog: &Catalog) -> Vec<Value> {
    plan.items
        .iter()
        .map(|item| json!({"item": item.name, "scope": item.scope, "outcome": item.outcome, "action": item.action, "detail": detail(&item.detail, catalog)}))
        .collect()
}

/// The items of the environment and of the tracker that are not present: what a ready tracker would still need.
fn open_items(plan: &Plan) -> Vec<&Item> {
    plan.items
        .iter()
        .filter(|item| {
            matches!(item.scope, Scope::Environment | Scope::Tracker)
                && item.outcome != Outcome::Present
        })
        .collect()
}

/// The plan in text, for `items`: a line for the tracker, then each item with its detail on the next line.
fn plan_text(plan: &Plan, items: &[&Item], catalog: &Catalog) -> String {
    let owner = plan
        .owner
        .as_deref()
        .filter(|owner| !owner.is_empty())
        .unwrap_or("?");
    let header = catalog.message_with(
        "init-plan-header",
        "tracker",
        &format!("{owner}/{}", plan.repo),
    );
    let mut out = format!(
        "{header}{}\n",
        catalog.message_with("init-plan-project", "title", &plan.project_title)
    );
    for item in items {
        let outcome = catalog.message(&format!("init-outcome-{}", item.outcome.id()));
        let action = catalog.message_with(
            "init-plan-action",
            "action",
            &catalog.message(&format!("init-action-{}", item.action.id())),
        );
        out.push_str(&format!(
            "  [{outcome:<8}] {}  {action}\n             {}\n",
            item.name,
            detail(&item.detail, catalog)
        ));
    }
    out
}

/// An item's detail in the catalog's words.
fn detail(detail: &Detail, catalog: &Catalog) -> String {
    let message = |id: &str| catalog.message(id);
    let with = |id: &str, name: &str, value: &str| catalog.message_with(id, name, value);
    let said = |said: &GhSaid| match said {
        GhSaid::Text(text) => text.clone(),
        GhSaid::Exit(code) => with("init-gh-exit", "code", &code.to_string()),
    };
    let options = |count: usize| with("init-field-options", "count", &count.to_string());
    let extra = |names: &[String]| {
        if names.is_empty() {
            String::new()
        } else {
            with("init-status-options-extra", "names", &names.join(", "))
        }
    };
    let signed_in = |login: &str| with("init-gh-signed-in-as", "login", login);
    match detail {
        Detail::GhSignedOut { said: told, scopes } => {
            // On one line: what gh said may have line breaks.
            let told: Vec<String> = said(told)
                .split(pystr::is_space)
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect();
            format!(
                "{}{}",
                with("init-gh-signed-out", "said", &told.join(" ")),
                with("init-gh-sign-in", "scopes", &scopes.join(","))
            )
        }
        Detail::GhUnreadable { error } => with("init-gh-unreadable", "error", error),
        Detail::GhScopesHidden { login } => {
            format!("{}{}", signed_in(login), message("init-gh-scopes-hidden"))
        }
        Detail::GhScopesMissing {
            login,
            missing,
            scopes,
            add,
        } => {
            let or = format!(" {} ", message("init-gh-scope-or"));
            let missing: Vec<String> = missing
                .iter()
                .map(|alternatives| alternatives.join(&or))
                .collect();
            format!(
                "{}{}{}{}",
                signed_in(login),
                with("init-gh-scope-missing", "scopes", &missing.join(", ")),
                with("init-gh-scopes-seen", "scopes", &scopes.join(", ")),
                with("init-gh-refresh", "scopes", &add.join(","))
            )
        }
        Detail::GhSignedIn { login, scopes } => format!(
            "{}{}",
            signed_in(login),
            with("init-gh-scopes", "scopes", &scopes.join(", "))
        ),
        Detail::UncheckedSignedOut => message("init-unchecked-signed-out"),
        Detail::RepoMissing { repo } => with("init-repo-missing", "repo", repo),
        Detail::RepoFailed { repo, said: told } => format!("{repo}: {}", said(told)),
        Detail::RepoPublic { repo } => with("init-repo-public", "repo", repo),
        Detail::RepoPrivate { repo } => with("init-repo-private", "repo", repo),
        Detail::ProjectFailed {
            title,
            owner,
            said: told,
        } => {
            format!(
                "{}{}: {}",
                with("init-project-named", "title", title),
                with("init-of-owner", "owner", owner),
                said(told)
            )
        }
        Detail::UncheckedProjectUnread => message("init-unchecked-project-unread"),
        Detail::ProjectMissing { title, owner } => {
            format!(
                "{}{}{}",
                with("init-project-none", "title", title),
                with("init-of-owner", "owner", owner),
                message("init-would-create")
            )
        }
        Detail::OwnerUnknown { owner } => format!(
            "{}{}",
            with("init-owner-unknown", "owner", owner),
            message("init-would-create")
        ),
        Detail::StatusNeedsProject => message("init-status-needs-project"),
        Detail::ProjectFieldWithFirstProject { field } => {
            with("init-project-field-born", "field", field)
        }
        Detail::ProjectsAmbiguous { title, numbers } => {
            let numbers: Vec<String> = numbers.iter().map(|number| format!("#{number}")).collect();
            format!(
                "{} ({}){}",
                with("init-projects-titled", "title", title),
                numbers.join(", "),
                message("init-projects-rename")
            )
        }
        Detail::UncheckedAmbiguous => message("init-unchecked-ambiguous"),
        Detail::ProjectFound { number, id, url } => format!("#{number} {id} {url}"),
        Detail::StatusFieldMissing => message("init-status-field-missing"),
        Detail::StatusFieldKind { kind } => with("init-status-field-kind", "kind", kind),
        Detail::StatusOptionsMissing {
            missing,
            found,
            extra: beyond,
        } => format!(
            "{}{}{}",
            with("init-status-options-missing", "names", &missing.join(", ")),
            with("init-status-options-found", "names", &found.join(", ")),
            extra(beyond)
        ),
        Detail::StatusPresent {
            field_id,
            options: count,
            extra: beyond,
        } => format!("{field_id}, {}{}", options(*count), extra(beyond)),
        Detail::ProjectFieldKind { field, kind } => format!(
            "{}{}",
            with("init-field-named", "field", field),
            with("init-field-kind", "kind", kind)
        ),
        Detail::ProjectFieldPresent {
            field_id,
            options: count,
        } => format!("{field_id}, {}", options(*count)),
        Detail::ProjectFieldToCreate { field, projects } => format!(
            "{}{}: {}",
            with("init-project-field-missing", "field", field),
            with(
                "init-would-create-with",
                "options",
                &options(projects.len())
            ),
            projects.join(", ")
        ),
        Detail::UncheckedRepoUnread => message("init-unchecked-repo-unread"),
        Detail::LabelNeedsRepo => message("init-label-needs-repo"),
        Detail::LabelsFailed { repo, said: told } => {
            format!("{}: {}", with("init-labels-of", "repo", repo), said(told))
        }
        Detail::LabelPresent { description } => description.clone(),
        Detail::LabelMissing { description, color } => {
            format!("{description}{}", with("init-label-color", "color", color))
        }
        Detail::NoHome => message("init-no-home"),
        Detail::SkillCopiesSame => message("init-skill-copies-same"),
        Detail::SkillCopies {
            name,
            claude,
            agents,
            hint,
        } => {
            let copies: Vec<String> = skill_homes()
                .into_iter()
                .zip([claude, agents])
                .map(|(agent, copy)| {
                    format!("~/.{agent}/skills/{name}: {}", message(copy_id(*copy)))
                })
                .collect();
            let hint = match hint {
                SkillHint::Install => with(
                    "init-skill-install",
                    "command",
                    &format!("{BIN_NAME} init apply"),
                ),
                SkillHint::Keep => message("init-skill-keep"),
                SkillHint::Unrenderable(error) => format!(". {}", render_text(error, catalog)),
            };
            format!("{}{hint}", copies.join(", "))
        }
        Detail::SkillUnrenderable { error } => render_text(error, catalog),
        Detail::ProjectViews => message("init-project-views"),
    }
}

fn copy_id(copy: SkillCopy) -> &'static str {
    match copy {
        SkillCopy::Missing => "init-copy-missing",
        SkillCopy::Same => "init-copy-same",
        SkillCopy::Older => "init-copy-older",
        SkillCopy::OtherValues => "init-copy-other-values",
        SkillCopy::Changed => "init-copy-changed",
        SkillCopy::Foreign => "init-copy-foreign",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_prints_as_pathlib_prints_it() {
        let separator = std::path::MAIN_SEPARATOR;
        assert_eq!(
            python_path(Path::new("a/b//c/")),
            format!("a{separator}b{separator}c")
        );
    }

    #[test]
    fn the_file_is_moved_into_its_place_and_no_temporary_is_left() {
        // Beside the test's own executable, under `target/`.
        let exe = std::env::current_exe().unwrap();
        let dir = exe
            .parent()
            .unwrap()
            .join(format!("init-write-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("deeper").join("config.json");
        write_atomically(&path, "one\n").unwrap();
        write_atomically(&path, "two\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "two\n");
        let left: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["config.json"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The binary carries the workspace's skill, file for file, and with all four values it renders whole.
    #[test]
    fn the_binary_carries_the_skill_of_its_sources_and_it_renders_whole() {
        let skills = embedded_skills();
        assert_eq!(skills.len(), 1);
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("skills")
            .join(&skills[0].name);
        let mut on_disk = Vec::new();
        fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(root, &path, out);
                } else {
                    let relative: Vec<String> = path
                        .strip_prefix(root)
                        .unwrap()
                        .components()
                        .map(|part| part.as_os_str().to_string_lossy().into_owned())
                        .collect();
                    out.push(relative.join("/"));
                }
            }
        }
        walk(&folder, &folder, &mut on_disk);
        on_disk.sort();
        assert_eq!(skills[0].files.keys().cloned().collect::<Vec<_>>(), on_disk);
        for (path, bytes) in &skills[0].files {
            assert_eq!(&fs::read(folder.join(path)).unwrap(), bytes, "{path}");
        }
        let values = SkillValues {
            regia_home: Some("sys".into()),
            home: Some("home".into()),
            tracker_repo: Some("acme/board".into()),
            desk_project: Some("desk".into()),
        };
        let rendered = regia_core::init::render(&skills[0], &values, '/').unwrap();
        assert!(
            rendered
                .values()
                .all(|bytes| !bytes.windows(2).any(|pair| pair == b"{{" || pair == b"}}"))
        );
    }

    #[test]
    fn a_desk_project_is_an_id() {
        assert!(desk_project("desk-1.b_c").is_ok());
        for bad in ["", "-x", "a b", "a/b", "{{x}}"] {
            assert!(desk_project(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn an_owner_or_a_repo_that_github_refuses_is_a_wrong_argument() {
        assert!(owner("example").is_ok() && repo("tracker.v2").is_ok());
        for bad in ["-x", "", "a b", "a/b"] {
            assert!(owner(bad).is_err(), "{bad:?}");
        }
        for bad in ["-x", "", "..", "a/b"] {
            assert!(repo(bad).is_err(), "{bad:?}");
        }
    }
}
