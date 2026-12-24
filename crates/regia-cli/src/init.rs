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
//! The reads and the writes are `regia-runtime`'s (`setup`, #928), which the app's guided setup calls too, and so are
//! the words of each item of the plan (#483): here stay the arguments, the text, the JSON and the exit codes.
//!
//! The binary carries the agents' skill (`skills/` of the workspace, compiled in by `regia-runtime`'s `build.rs`, #224,
//! #928). The plan compares the agents' copies with it, rendered with this machine's values; `apply` installs it when
//! it writes this machine's configuration, as for the anchor: with no `--destination`. A skill it cannot render (no
//! desk project given) stops every write, with 4; without `REGIA_HOME` it renders with no prototype; a copy the
//! installer did not write as it is stays, with the whole skill, and `apply` exits with 3, unless `--overwrite-skills`;
//! a copy it cannot write exits with 5.

use clap::Parser;
use regia_core::init::{
    Action, Applying, InstallOutcome, Item, Outcome, Plan, PlanOptions, Scope, SkillInstall,
    WriteFailure,
};
use regia_exec::RepoSlug;
use regia_github::GhInit;
use regia_i18n::Catalog;
// The words of the plan (an item's detail, a write that failed) are `regia-runtime`'s, the app's too (#483).
use regia_runtime::setup::{self, Derived, Planned, python_path};
// `field` writes its file as `init` writes the configuration (#928: the write moved to `regia-runtime`).
pub(crate) use regia_runtime::setup::write_atomically;
use serde_json::{Value, json};

use crate::print_json;

// What the unit tests below read, as they read it when the functions were here (#928).
#[cfg(test)]
use regia_core::init::SkillValues;
#[cfg(test)]
use regia_runtime::setup::embedded_skills;
#[cfg(test)]
use std::fs;
#[cfg(test)]
use std::path::Path;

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

/// A project's id, as the skill names the desk: letters, digits, `-`, `_` and `.`, not starting with `-`; the rule is
/// the setup's ([`setup::DeskProject`]).
fn desk_project(text: &str) -> Result<String, String> {
    setup::DeskProject::parse(text).map(|desk| desk.as_str().to_owned())
}

/// `init plan`, and `init` alone: the plan, in JSON or in text; exit 0 whatever its items say.
fn plan_command(
    tracker: &TrackerArgs,
    desk: Option<&str>,
    json: bool,
    catalog: &Catalog,
) -> Result<u8, String> {
    let Planned { plan, calls } = compute(&plan_options(tracker, desk, catalog))?;
    if json {
        print_json(&plan_json(&plan, &calls, catalog))?;
    } else {
        let items: Vec<&Item> = plan.items.iter().collect();
        print!("{}", plan_text(&plan, &items, catalog));
    }
    Ok(0)
}

/// `init derive`: the plan, then the local configuration if the tracker is ready.
fn derive_command(args: &DeriveArgs, catalog: &Catalog) -> Result<u8, String> {
    let Planned { plan, calls } = compute(&plan_options(
        &args.tracker,
        args.desk_project.as_deref(),
        catalog,
    ))?;
    // An empty destination is none, as for the prototype.
    let given = args
        .destination
        .as_deref()
        .filter(|destination| !destination.is_empty());
    let (code, outcome) = derive(&plan, given, args.overwrite, false, args.json, catalog)?;
    if args.json {
        let mut value = plan_json(&plan, &calls, catalog);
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
    let (applied, calls) = setup::apply(&options, args.dry_run, &setup::placeholders(catalog))
        .map_err(|error| format!("the plan cannot be computed: {error}"))?;
    let plan = &applied.plan;
    let mut error = None;
    let (code, config) = match &applied.outcome {
        Applying::Blocked(blockers) => {
            let each: Vec<String> = blockers
                .iter()
                .map(|item| {
                    format!(
                        "{}: {}",
                        item.name,
                        setup::item_detail(&item.detail, catalog)
                    )
                })
                .collect();
            eprintln!(
                "{}",
                catalog.message_with("init-apply-blocked", "items", &each.join("; "))
            );
            (4, None)
        }
        Applying::Failed(failure) => {
            let said = setup::write_failure(failure, catalog);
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
            "gh_calls": calls,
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
                setup::item_detail(&item.detail, catalog)
            );
        }
    }
    Ok(code)
}

/// The destination as the JSON names it: the one given, as given, else the local configuration of the state folder.
fn destination_named(given: Option<&str>) -> Result<String, String> {
    Ok(match given {
        Some(given) => given.to_owned(),
        None => setup::default_destination()?.display().to_string(),
    })
}

/// The plan `options` describe, against the tracker and the copies of the skills in the home.
fn compute(options: &PlanOptions) -> Result<Planned, String> {
    setup::plan(options).map_err(|error| format!("the plan cannot be computed: {error}"))
}

/// What the plan of the tracker the arguments name looks at, for a command that only reads: the skills of this binary,
/// rendered with the folder of the regia system that `REGIA_HOME` names and with the desk project `desk`.
fn plan_options(tracker: &TrackerArgs, desk: Option<&str>, catalog: &Catalog) -> PlanOptions {
    setup::plan_options(
        tracker.owner.clone(),
        tracker.repo.clone(),
        tracker.project_title.clone(),
        desk,
        catalog,
    )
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

/// What `derive` did: its exit code and its outcome in the table's words. The configuration is written only from a
/// ready tracker, and over a file that says something else only with `overwrite`; a file that says the same is left
/// as it is. Both anchor the app to that tracker, after the configuration is in place, when it is this machine's: a
/// file at a `--destination` is another machine's and anchors nothing. A dry run writes neither, and says what it
/// would do. What it says goes on stdout, or on stderr with `--json`; the refusals always on stderr. The writes are
/// `regia-runtime`'s ([`setup::derive`]).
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
    Ok(match setup::derive(plan, given, overwrite, dry_run)? {
        Derived::NotReady => {
            eprintln!("{}", catalog.message("init-derive-not-ready"));
            eprint!("{}", plan_text(plan, &open_items(plan), catalog));
            (4, "not_ready")
        }
        Derived::Same(shown) => {
            say(catalog.message_with("init-derive-same", "path", &shown));
            (0, "same")
        }
        Derived::Different(shown) => {
            eprintln!(
                "{}",
                catalog.message_with("init-derive-different", "path", &shown)
            );
            (3, "different")
        }
        Derived::WouldWrite(shown) => {
            say(catalog.message_with("init-derive-would-write", "path", &shown));
            (0, "would_write")
        }
        Derived::Written(shown) => {
            say(catalog.message_with("init-derive-written", "path", &shown));
            (0, "written")
        }
    })
}

/// The plan in the table's JSON: the tracker it names, whether it is ready, its items, and the calls made to `gh`.
fn plan_json(plan: &Plan, calls: &[String], catalog: &Catalog) -> Value {
    json!({
        "owner": plan.owner,
        "repo": plan.repo,
        "project_title": plan.project_title,
        "ready": plan.ready(),
        "items": items_json(plan, catalog),
        "gh_calls": calls,
    })
}

/// The items of the plan in the table's JSON.
fn items_json(plan: &Plan, catalog: &Catalog) -> Vec<Value> {
    plan.items
        .iter()
        .map(|item| json!({"item": item.name, "scope": item.scope, "outcome": item.outcome, "action": item.action, "detail": setup::item_detail(&item.detail, catalog)}))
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
            setup::item_detail(&item.detail, catalog)
        ));
    }
    out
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
