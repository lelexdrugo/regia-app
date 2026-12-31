//! `product propose` and `product create` (#697 of the dossier): the repo of a project's code, which the owner is asked
//! for in a Decision and which is made, private, only once they have answered. Native only: the prototype has no such
//! command, so they are subcommands of the CLI's parser, with no line in the facade table. The word is `product` because
//! a `project` in the parser would hide `project new` and `project set`, which go through the table.
//!
//! What they do is `regia_runtime::product`; here are the arguments, the signature of the memo, the dossier's
//! `AGENTS.md`, which `project set --products` realigns the same way, and the output. Neither records a line in the
//! sessions' log, whose commands are the prototype's.

use std::process::ExitCode;

use clap::{Subcommand, value_parser};
use regia_core::{SignatureRole, Tracker, TrackerBinding, comment_id, pystr, sign};
use regia_github::GhTracker;
use regia_i18n::{Arg, Catalog};
use regia_runtime::product::{self, Created, Proposed};
use regia_runtime::project::On;
use serde_json::json;

use crate::clock::Clock;
use crate::comment::{is_this_session_s_step, record_own, session};
use crate::field::ConfigOnDisk;
use crate::print_json;
use crate::project::{agents_json, agents_line, agents_warning, realign_agents};

#[derive(Subcommand)]
pub(crate) enum ProductCommand {
    /// Asks the owner for the repo of a project's code: an issue of the project, in Decision, with the name proposed. It
    /// creates no repo. Exits 0 also when the project's proposal is open already, and gives its number; exits 1 when a
    /// repo has that name.
    Propose {
        /// The project's id.
        #[arg(long)]
        project: String,
        /// The repo's name. Without it: the project's id.
        #[arg(long)]
        name: Option<String>,
        /// Machine-readable output: this is the contract the agents use.
        #[arg(long)]
        json: bool,
    },
    /// Creates the private repo the owner's answer asks for and adds it to the project's products. Without a clear answer
    /// it exits with 1 and writes nothing. Run again after a failure, it completes what is missing.
    Create {
        /// The number of the issue `product propose` opened.
        #[arg(long, value_parser = value_parser!(u32).range(1..))]
        decision: u32,
        /// The repo's name, written as in the answer: needed when the answer is not the letter A alone.
        #[arg(long)]
        name: Option<String>,
        /// Machine-readable output: this is the contract the agents use.
        #[arg(long)]
        json: bool,
    },
}

pub(crate) fn run(command: &ProductCommand, catalog: &Catalog) -> Result<ExitCode, String> {
    let config = crate::tracker_config()?;
    let binding = TrackerBinding::new(&config).map_err(|error| error.to_string())?;
    let tracker = GhTracker::new(&config);
    let on = On {
        tracker: &tracker,
        binding: &binding,
        config: &config,
    };
    match command {
        ProductCommand::Propose {
            project,
            name,
            json,
        } => propose(on, &tracker, project, name.as_deref(), *json, catalog),
        ProductCommand::Create {
            decision,
            name,
            json,
        } => create(
            on,
            &tracker,
            u64::from(*decision),
            name.as_deref(),
            *json,
            catalog,
        ),
    }?;
    Ok(ExitCode::SUCCESS)
}

fn say(catalog: &Catalog, id: &str, project: &str, repo: &str) -> String {
    catalog.message_args(
        id,
        &[("project", Arg::Text(project)), ("repo", Arg::Text(repo))],
    )
}

fn propose(
    on: On<'_>,
    tracker: &GhTracker,
    project: &str,
    name: Option<&str>,
    json: bool,
    catalog: &Catalog,
) -> Result<(), String> {
    let project = pystr::strip(project).to_lowercase();
    let clock = Clock::read()?;
    let Proposed {
        number,
        repo,
        opened,
        finished,
    } = product::propose(
        on,
        tracker,
        &mut ConfigOnDisk::of_the_command(),
        &project,
        name,
        &|number, body| comment(tracker, &clock, &project, number, body, catalog),
        catalog,
        &mut |line| eprintln!("{line}"),
    )
    .map_err(|error| error.message(catalog))?;
    if json {
        return print_json(&json!({
            "project": project, "decision": number, "repo": repo, "opened": opened, "completed": finished && !opened,
            "url": tracker.issue_url(number),
        }));
    }
    let id = match (opened, finished) {
        (true, _) => "product-proposed",
        (false, true) => "product-proposed-finished",
        (false, false) => "product-proposed-already",
    };
    println!("#{number} {}", say(catalog, id, &project, &repo));
    Ok(())
}

/// The memo on issue `number`, signed as `comment` signs: the orchestrator's in the step this session has open on the
/// project, else a chat's; and its id recorded in that step.
fn comment(
    tracker: &GhTracker,
    clock: &Clock,
    project: &str,
    number: u64,
    body: &str,
    catalog: &Catalog,
) -> Result<(), String> {
    let session = session();
    let own_step = is_this_session_s_step(clock, project, session.as_deref());
    let role = SignatureRole::of_comment(false, own_step, None);
    let printed = tracker
        .add_comment(number, &sign(body, role, session.as_deref()))
        .map_err(|error| error.to_string())?;
    if let Some(id) = comment_id(pystr::strip(&printed))
        && let Err(error) = record_own(clock, id, &Ok(Some(project.to_owned())), session.as_deref())
    {
        eprintln!(
            "{} ({error})",
            catalog.message_with("comment-id-not-recorded", "id", &id.to_string())
        );
    }
    Ok(())
}

fn create(
    on: On<'_>,
    tracker: &GhTracker,
    decision: u64,
    name: Option<&str>,
    json: bool,
    catalog: &Catalog,
) -> Result<(), String> {
    let Created {
        project,
        objective,
        repo,
        created,
        registered,
        products,
        folder,
    } = product::create(on, tracker, decision, name, catalog)
        .map_err(|error| error.message(catalog))?;
    // Every time, since a run that stopped after the registry left the line as it was. The repo and the registry are
    // written by now, so a file that cannot be is a warning.
    let agents = realign_agents(folder.as_deref(), &products, false);
    match &agents {
        Ok(agents) => agents_warning(agents, catalog),
        Err(reason) => eprintln!(
            "{}",
            catalog.message_with("project-agents-not-realigned", "reason", reason)
        ),
    }
    let agents = agents.ok();
    if json {
        return print_json(&json!({
            "project": project, "decision": decision, "objective": objective, "repo": repo, "created": created,
            "registered": registered, "products": products, "agents_md": agents.as_ref().map(agents_json),
        }));
    }
    let id = match (created, registered) {
        (true, true) => "product-created",
        (true, false) => "product-created-only",
        (false, true) => "product-registered",
        (false, false) => "product-done",
    };
    println!("{}", say(catalog, id, &project, &repo));
    println!(
        "  {}",
        catalog.message_with("product-products", "products", &products.join(", "))
    );
    if let Some(line) = agents
        .as_ref()
        .and_then(|agents| agents_line(agents, &project, catalog))
    {
        println!("{line}");
    }
    Ok(())
}
