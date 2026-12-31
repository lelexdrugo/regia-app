mod brief_text;
mod budget_text;
mod check;
mod clock;
mod comment;
mod controller;
mod dailies;
mod declare;
mod dossier;
mod field;
mod init;
mod moviola;
mod plan;
mod policy;
mod product;
mod project;
mod reads;
mod self_update;
mod state;
mod task;
mod workers;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::builder::PossibleValuesParser;
use clap::{Parser, Subcommand};
use regia_agents::{
    Assignment, Diversity, Env, Https, LaunchRequest, Policy, ProbeConsent, Receipt, Role,
    ServiceId, Settings, SurfaceKind, UsageProbes,
};
use regia_core::{BriefOptions, TrackerConfigV1};
use regia_exec::{Effort, ExecError, ModelId, Program};
use regia_facade::{Engine, FacadeError, Printed, PythonPrototype, Table};
use regia_i18n::{Catalog, Language};
use regia_identity::{BIN_NAME, config_dir, env_var, state_dir};
use regia_runtime::{BriefError, BriefNote, config_message, dossier_dir, load_brief_noting};
use regia_store::{MIN_INTERVAL_S, Reading, Store};
use serde_json::Value;

#[derive(Parser)]
#[command(name = BIN_NAME, version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// What waits for you, what is ready, what is running.
    Brief {
        /// Machine-readable output: this is the contract the agents use.
        #[arg(long)]
        json: bool,
        /// Only this project. The graph still reads all of them.
        #[arg(long)]
        project: Option<String>,
    },
    /// The agent services, as the settings assign them to roles.
    Agents {
        #[command(subcommand)]
        command: AgentsCommand,
    },
    /// Starts an agent's session on a step and returns once it is open, with its receipt in JSON.
    Launch(LaunchArgs),
    /// What is left of Claude's and Codex's windows, read only, and only with the user's consent to the
    /// usage probes. Exits 0, also when a value is unknown or the probes are off.
    Budget(BudgetArgs),
    /// The budget policy: thresholds, caps of Proposals and the machine's local override. Native only:
    /// the prototype has it in a script of its own, which the facade does not start.
    Policy {
        #[command(subcommand)]
        command: policy::PolicyCommand,
    },
    /// The workers of the agents' app on the tasks given, read only: when each dispatch in progress last wrote, whether it waits for
    /// a person, whether it is blocked or stopped by its session. Exits 1 when the app does not answer. Native only: the
    /// prototype has it in a script of its own, which the facade does not start.
    #[command(args_override_self = true)]
    Workers(workers::WorkersArgs),
    /// The resident controller: `controller run`, the prototype's `tools/controller.py`. Its arguments exit 1 when
    /// they do not hold, as the prototype's.
    #[command(disable_help_flag = true)]
    Controller {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// The repo of a project's code: proposed to the owner in a Decision, then created, private, once they have answered.
    /// Native only: the prototype has no such command.
    Product {
        #[command(subcommand)]
        command: product::ProductCommand,
    },
    /// The moviola's commands that write: `moviola consolidate`. Native only: the prototype has them in a module of its
    /// own, which the facade does not start. The JSON is printed always; an error exits 1, a wrong argument 2.
    Moviola {
        #[command(subcommand)]
        command: moviola::MoviolaCommand,
    },
    /// Replaces this command line with the one of the newest release, once its signature verifies. A copy
    /// that came with the app is the app's to update. Native only: the prototype has no updater.
    SelfUpdate(self_update::SelfUpdateArgs),
    /// Commands not ported yet go to the prototype through the facade table.
    #[command(external_subcommand)]
    External(Vec<String>),
}

#[derive(Subcommand)]
enum AgentsCommand {
    /// What a role gets: service, tier, model, effort, surface, deadline, fallback and note. Without a role: every
    /// role, `default` first, and the rules that hold for all of them.
    Show {
        #[arg(long, value_parser = PossibleValuesParser::new(Role::ALL.map(Role::id)))]
        role: Option<String>,
        /// The service that wrote the work under review. Without it: the principal.
        #[arg(long, value_parser = PossibleValuesParser::new(ServiceId::ALL.map(ServiceId::id)))]
        writer: Option<String>,
        /// Machine-readable output: this is the contract the agents use.
        #[arg(long)]
        json: bool,
    },
}

#[derive(clap::Args)]
struct LaunchArgs {
    /// The project: lowercase letters, digits and dashes. It names the folder of the logs.
    #[arg(long)]
    project: String,
    /// The folder the agent works in.
    #[arg(long)]
    folder: PathBuf,
    #[command(flatten)]
    prompt: PromptSource,
    /// Where it runs. Without it: the settings' surface, else `cli`.
    #[arg(long, value_parser = PossibleValuesParser::new(SurfaceKind::ALL.map(SurfaceKind::id)))]
    surface: Option<String>,
    /// Without it: the principal.
    #[arg(long, value_parser = PossibleValuesParser::new(ServiceId::ALL.map(ServiceId::id)))]
    service: Option<String>,
    /// Without it: the service's own default.
    #[arg(long)]
    model: Option<String>,
    /// Without it: the service's own default.
    #[arg(long)]
    effort: Option<String>,
    /// Accepted and ignored: the receipt is always JSON (#223, D3 A).
    #[arg(long)]
    json: bool,
}

#[derive(clap::Args)]
struct BudgetArgs {
    /// Machine-readable output: this is the contract the agents use.
    #[arg(long)]
    json: bool,
    /// Asks the providers at most once per interval, and keeps the last valid value.
    #[arg(long)]
    cache: bool,
    /// Seconds between two real readings, with `--cache`.
    #[arg(long, default_value_t = MIN_INTERVAL_S)]
    min_interval: u64,
    /// Only the account of this session, its plan and its organization, shortened, with no network: on the
    /// prototype only, which this binary does not port yet.
    #[arg(long)]
    account: bool,
}

/// The commands of the table this binary implements besides its own subcommands.
const NATIVE_THROUGH_THE_TABLE: [&str; 36] = [
    "check",
    "checkpoint",
    "comment",
    "declare",
    "init",
    "init plan",
    "init derive",
    "init apply",
    "projects",
    "project new",
    "project set",
    "project mirror",
    "setup",
    "task show",
    "task list",
    "task status",
    "task unblock",
    "task new",
    "task maturity",
    "task block",
    "task parent",
    "task move",
    "lock acquire",
    "lock renew",
    "lock release",
    "lock status",
    "lease acquire",
    "lease heartbeat",
    "lease release",
    "lease list",
    "step start",
    "step renew",
    "step finish",
    "path",
    "plan",
    "dailies start",
];

/// The prompt: one of the two, never both.
#[derive(clap::Args)]
#[group(required = true, multiple = false)]
struct PromptSource {
    /// A UTF-8 file, read as the prototype reads it: its line ends are `\n`.
    #[arg(long)]
    prompt_file: Option<PathBuf>,
    #[arg(long)]
    prompt: Option<String>,
}

fn main() -> ExitCode {
    let catalog = Catalog::new(Language::detect());
    match run(Cli::parse(), &catalog) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("{BIN_NAME}: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli, catalog: &Catalog) -> Result<ExitCode, String> {
    let table = Table::embedded();
    match cli.command {
        Commands::Brief { json, project } => {
            if let Some(prototype) = route(&table, "brief", true, catalog)? {
                let mut args = Vec::new();
                if json {
                    args.push("--json".to_owned());
                }
                if let Some(project) = project {
                    args.extend(["--project".to_owned(), project]);
                }
                return passthrough(&table, &prototype, "brief", &args, catalog);
            }
            let (brief, notes) = load_brief_noting(&BriefOptions {
                project,
                ..BriefOptions::default()
            })
            .map_err(|error| match &error {
                BriefError::Format(error) => config_message(error, catalog),
                _ => error.to_string(),
            })?;
            // The checks' notes go to stderr with the JSON and without it, as the prototype's.
            let mut codex = None;
            for note in notes {
                match note {
                    BriefNote::Thresholds(reason) => eprintln!(
                        "{}",
                        catalog.message_with("check-thresholds", "reason", &reason)
                    ),
                    BriefNote::ChecksUnavailable(reason) => eprintln!(
                        "{}",
                        catalog.message_with("check-unavailable", "reason", &reason)
                    ),
                    BriefNote::CheckSkipped(warning) => eprintln!(
                        "{}",
                        catalog.message_with("check-warning", "warning", &warning)
                    ),
                    BriefNote::CodexToken { expires_at } => {
                        codex = regia_runtime::brief::codex_warning(&expires_at, catalog);
                    }
                }
            }
            if json {
                print_json(&serde_json::to_value(&brief).map_err(|error| error.to_string())?)?;
            } else {
                for line in brief_text::lines(&brief, codex.as_deref(), catalog) {
                    println!("{line}");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Agents {
            command: AgentsCommand::Show { role, writer, json },
        } => {
            let settings = regia_runtime::agent_settings()?;
            if let Some(role) = role {
                let assignment = agents_show(&role, writer.as_deref(), settings)?;
                if json {
                    print_json(
                        &serde_json::to_value(&assignment).map_err(|error| error.to_string())?,
                    )?;
                } else {
                    print_assignment(&assignment, catalog);
                }
            } else {
                let (roles, rules) = agents_table(writer.as_deref(), settings)?;
                if json {
                    let value = serde_json::json!({"roles": roles, "rules": rules});
                    print_json(&value)?;
                } else {
                    print_table(&roles, &rules);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Launch(args) => {
            // `--json` changes nothing: the receipt is JSON with it and without it.
            let _ = args.json;
            let (kind, request) = launch_request(&args, regia_runtime::agent_settings()?)?;
            let launched = regia_agents::surface(kind, Env::of_this_process()).launch(&request);
            let receipt: Receipt = launched.map_err(|error| error.to_string())?;
            print_json(&serde_json::to_value(&receipt).map_err(|error| error.to_string())?)?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::Budget(args) => {
            // `--account` is not ported: without the prototype the binary says so, and never gives the providers'
            // reading in its place.
            if let Some(prototype) = route(&table, "budget", !args.account, catalog)? {
                let mut argv = Vec::new();
                if args.json {
                    argv.push("--json".to_owned());
                }
                if args.cache {
                    argv.extend([
                        "--cache".to_owned(),
                        "--min-interval".to_owned(),
                        args.min_interval.to_string(),
                    ]);
                }
                if args.account {
                    argv.push("--account".to_owned());
                }
                return passthrough(&table, &prototype, "budget", &argv, catalog);
            }
            let reading = budget(&args, &regia_runtime::agent_settings()?)?;
            if args.json {
                print_json(&serde_json::to_value(&reading).map_err(|error| error.to_string())?)?;
            } else {
                let now = clock::Clock::read()?.now.timestamp();
                for line in
                    budget_text::lines(&reading, now, &regia_core::time::Zone::System, catalog)
                {
                    println!("{line}");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Policy { command } => policy::run(command, catalog),
        Commands::Workers(args) => workers::run(&args, catalog),
        Commands::Controller { args } => controller::run(&args, catalog).map(ExitCode::from),
        Commands::Product { command } => product::run(&command, catalog),
        Commands::Moviola { command } => moviola::run(command, catalog),
        Commands::SelfUpdate(args) => self_update::run(&args, catalog),
        Commands::External(argv) => {
            let Some((command, args)) = table.split_command(&argv) else {
                return Err(format!(
                    "unknown command `{}`",
                    argv.first().map_or("", String::as_str)
                ));
            };
            // Before the engine is chosen: neither knows the options that name a file.
            let args = &table
                .texts_from_files(&command, args, &|file| std::fs::read(file))
                .map_err(|error| project::text_file_message(&error, catalog))?;
            let native = NATIVE_THROUGH_THE_TABLE.contains(&command.as_str());
            match route(&table, &command, native, catalog)? {
                Some(prototype) => passthrough(&table, &prototype, &command, args, catalog),
                None => native_command(&command, args, catalog).map(ExitCode::from),
            }
        }
    }
}

/// A command of the table that this binary implements, by its name: each module answers for its own.
fn native_command(command: &str, args: &[String], catalog: &Catalog) -> Result<u8, String> {
    if let Some(outcome) = reads::run(command, args, catalog) {
        return outcome;
    }
    if let Some(outcome) = state::run(command, args, catalog) {
        return outcome;
    }
    if let Some(outcome) = check::run(command, args, catalog) {
        return outcome;
    }
    if let Some(outcome) = comment::run(command, args, catalog) {
        return outcome;
    }
    if let Some(outcome) = declare::run(command, args, catalog) {
        return outcome;
    }
    if let Some(outcome) = task::run(command, args, catalog) {
        return outcome;
    }
    if let Some(outcome) = init::run(command, args, catalog) {
        return outcome;
    }
    if let Some(outcome) = project::run(command, args, catalog) {
        return outcome;
    }
    if let Some(outcome) = plan::run(command, args, catalog) {
        return outcome;
    }
    if let Some(outcome) = dailies::run(command, args, catalog) {
        return outcome;
    }
    match command {
        "checkpoint" => dossier::checkpoint(args),
        other => Err(format!("`{other}` has no native engine")),
    }
}

/// Where `command` runs: `Some` with the prototype, `None` in this binary. `REGIA_ENGINE` forces one
/// side, for checks: `python` the prototype, `rust` this binary.
fn route(
    table: &Table,
    command: &str,
    native: bool,
    catalog: &Catalog,
) -> Result<Option<PythonPrototype>, String> {
    let name = env_var("ENGINE");
    let forced = match std::env::var(&name)
        .ok()
        .filter(|value| !value.is_empty())
        .as_deref()
    {
        None => None,
        Some("python") => Some(Engine::Prototype),
        Some("rust") => Some(Engine::Native),
        Some(other) => return Err(format!("{name} is `{other}`, not `python` or `rust`")),
    };
    let prototype = PythonPrototype::find(
        dossier_dir().as_deref(),
        std::env::var(env_var("PYTHON")).ok(),
    );
    match table.engine(command, native, prototype.is_some(), forced) {
        Ok(Engine::Native) => Ok(None),
        Ok(Engine::Prototype) => Ok(prototype),
        Err(error) => Err(explain(&error, command, catalog)),
    }
}

/// The catalog's sentence for what the user can act on: no prototype, no interpreter. The rest is the
/// error as it is.
fn explain(error: &FacadeError, command: &str, catalog: &Catalog) -> String {
    let id = match error {
        FacadeError::NotPorted(_) => "facade-not-ported",
        FacadeError::NoPrototype(_) => "facade-no-prototype",
        FacadeError::Exec(ExecError::NotFound {
            program: Program::Python,
            ..
        }) => "facade-no-python",
        _ => return error.to_string(),
    };
    let sentence = catalog.message_with(id, "command", command);
    match error {
        FacadeError::Exec(cause) => format!("{sentence}\n  ({cause})"),
        _ => sentence,
    }
}

/// The prototype's answer, as the table translates it, with its exit code: 3 stays a refusal.
fn passthrough(
    table: &Table,
    prototype: &PythonPrototype,
    command: &str,
    args: &[String],
    catalog: &Catalog,
) -> Result<ExitCode, String> {
    let run = table
        .run_prototype(prototype, command, args)
        .map_err(|error| explain(&error, command, catalog))?;
    // Its warnings are the only sign that a section was lost, and its errors say why it refused.
    std::io::stderr()
        .write_all(&run.stderr)
        .map_err(|error| error.to_string())?;
    match run.stdout {
        Printed::Json(value) => print_json(&value)?,
        Printed::Text(text) => std::io::stdout()
            .write_all(&text)
            .map_err(|error| error.to_string())?,
    }
    Ok(ExitCode::from(run.exit))
}

/// The tracker's configuration as every command reads it: the state folder's `tracker.json`, else the dossier's,
/// checked against the anchor of the configuration folder. An error says it as the app and `regia-runtime`'s other
/// callers say it ([`config_message`]), and exits 1, as an invalid local configuration does (`conformita.md` §7.1): 3
/// is a refusal, which the precheck reads as a lock held.
fn tracker_config() -> Result<TrackerConfigV1, String> {
    TrackerConfigV1::load(
        state_dir().as_deref(),
        dossier_dir().as_deref(),
        config_dir().as_deref(),
    )
    .map_err(|error| config_message(&error, &Catalog::new(Language::detect())))
}

/// `agents show`: what `role` gets under `settings`, for work `writer` wrote.
fn agents_show(role: &str, writer: Option<&str>, settings: Settings) -> Result<Assignment, String> {
    let role = Role::parse(role).ok_or_else(|| format!("unknown role `{role}`"))?;
    let writer = writer
        .map(|writer| ServiceId::parse(writer).ok_or_else(|| format!("unknown service `{writer}`")))
        .transpose()?;
    Ok(Policy::new(settings)
        .map_err(|error| error.to_string())?
        .assign(role, writer))
}

/// `agents show` without a role: what every role gets under `settings`, in the order of [`Role::ALL`], and the rules
/// that hold for every role.
fn agents_table(
    writer: Option<&str>,
    settings: Settings,
) -> Result<(Vec<Assignment>, Vec<String>), String> {
    let writer = writer
        .map(|writer| ServiceId::parse(writer).ok_or_else(|| format!("unknown service `{writer}`")))
        .transpose()?;
    let policy = Policy::new(settings).map_err(|error| error.to_string())?;
    let roles = Role::ALL
        .into_iter()
        .map(|role| policy.assign(role, writer))
        .collect();
    Ok((roles, policy.rules().to_vec()))
}

/// `launch`, before any effect: the surface the arguments or the settings name, and the request,
/// checked as the prototype checks it.
fn launch_request(
    args: &LaunchArgs,
    settings: Settings,
) -> Result<(SurfaceKind, LaunchRequest), String> {
    let policy = Policy::new(settings).map_err(|error| error.to_string())?;
    let service = match &args.service {
        Some(id) => ServiceId::parse(id).ok_or_else(|| format!("unknown service `{id}`"))?,
        None => policy.principal(),
    };
    let kind = match args.surface.as_deref() {
        Some(name) => {
            SurfaceKind::parse(name).ok_or_else(|| format!("unknown surface `{name}`"))?
        }
        None => policy.settings().surface.unwrap_or(SurfaceKind::Cli),
    };
    let prompt = match (&args.prompt.prompt, &args.prompt.prompt_file) {
        (Some(prompt), _) => prompt.clone(),
        (None, Some(file)) => regia_agents::read_prompt_file(file)
            .map_err(|error| format!("{}: {error}", file.display()))?,
        (None, None) => return Err("no prompt".to_owned()),
    };
    let model = args
        .model
        .as_deref()
        .map(ModelId::parse)
        .transpose()
        .map_err(|error| error.to_string())?;
    let effort = args
        .effort
        .as_deref()
        .map(Effort::parse)
        .transpose()
        .map_err(|error| error.to_string())?;
    let secrets = policy
        .settings()
        .service(service)
        .map(|entry| entry.secret_env.clone())
        .unwrap_or_default();
    let request = LaunchRequest::new(service, &args.project, &args.folder, &prompt)
        .map_err(|error| error.to_string())?
        .model(model)
        .effort(effort)
        .secret_env(secrets);
    Ok((kind, request))
}

/// `budget`, natively: the probes as the settings consent to them, from the cache with `--cache`. With
/// the probes refused nothing is read, not even the cache, which holds what probes read.
fn budget(args: &BudgetArgs, settings: &Settings) -> Result<Reading, String> {
    let probes = UsageProbes::new(
        settings.probe_consent(),
        Env::of_this_process(),
        Https::new(),
    );
    if !args.cache || probes.consent() == ProbeConsent::Refused {
        return Ok(probes.read());
    }
    let store = Store::open().map_err(|error| error.to_string())?;
    store
        .budget(args.min_interval, false, || {
            Ok::<_, std::convert::Infallible>(probes.read())
        })
        .map_err(|error| error.to_string())
}

/// A JSON value as `key: value` lines, one per leaf, the keys of the contract joined by dots: the text
/// form of a command whose words are not in the catalog yet.
fn flat(value: &Value) -> Vec<String> {
    fn walk(prefix: &str, value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(fields) if !fields.is_empty() => {
                for (key, value) in fields {
                    let path = if prefix.is_empty() {
                        key.clone()
                    } else {
                        format!("{prefix}.{key}")
                    };
                    walk(&path, value, out);
                }
            }
            Value::Object(_) => out.push(format!("{prefix}: -")),
            Value::Null => out.push(format!("{prefix}: -")),
            Value::String(text) => out.push(format!("{prefix}: {text}")),
            other => out.push(format!("{prefix}: {other}")),
        }
    }
    let mut out = Vec::new();
    walk("", value, &mut out);
    out
}

/// The assignment as `key: value` lines, with the contract's keys, and the one sentence a reader
/// needs: that the diversity rule fell back to the same service.
fn print_assignment(assignment: &Assignment, catalog: &Catalog) {
    let value = serde_json::to_value(assignment).unwrap_or_default();
    let text = |value: &Value| match value {
        Value::Null => "-".to_owned(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    for key in [
        "role",
        "service",
        "tier",
        "model",
        "effort",
        "surface",
        "deadline_minutes",
        "clean_context",
        "diversity",
        "note",
    ] {
        println!("{key}: {}", text(&value[key]));
    }
    if let Some(fallback) = value["fallback"].as_object() {
        let parts: Vec<String> = ["service", "tier", "model", "effort"]
            .iter()
            .map(|key| text(&fallback[*key]))
            .collect();
        println!("fallback: {}", parts.join(" "));
    }
    if assignment.diversity == Diversity::Degraded {
        println!("{}", catalog.message("agents-degraded"));
    }
}

/// `agents show` without a role, in text: a line for each role with its service, tier, model and effort, its deadline
/// and fallback and its note under it; then the rules.
fn print_table(roles: &[Assignment], rules: &[String]) {
    for assignment in roles {
        println!(
            "{}: {} {} {} {}",
            assignment.role.id(),
            assignment.service.id(),
            assignment.tier.id(),
            assignment.model.as_deref().unwrap_or("-"),
            assignment.effort
        );
        if let (Some(minutes), Some(fallback)) = (assignment.deadline_minutes, &assignment.fallback)
        {
            println!(
                "    deadline {minutes} min, then {} {} {} {}",
                fallback.service.id(),
                fallback.tier.id(),
                fallback.model.as_deref().unwrap_or("-"),
                fallback.effort
            );
        }
        if let Some(note) = &assignment.note {
            println!("    {note}");
        }
    }
    for rule in rules {
        println!("rule: {rule}");
    }
}

fn print_json(value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    println!("{text}");
    Ok(())
}

fn numbers(list: &[u64]) -> String {
    list.iter()
        .map(|number| format!("#{number}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A number as Python's `format(x, "g")` writes it, as the prototype prints a percentage: six significant
/// digits without trailing zeros, and an exponent below 1e-4 or from 1e6.
fn python_g(x: f64) -> String {
    if !x.is_finite() {
        return if x.is_nan() {
            "nan".to_owned()
        } else if x > 0.0 {
            "inf".to_owned()
        } else {
            "-inf".to_owned()
        };
    }
    if x == 0.0 {
        return if x.is_sign_negative() {
            "-0".to_owned()
        } else {
            "0".to_owned()
        };
    }
    let trim = |text: &str| {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            text.to_owned()
        }
    };
    // The exponent of the number once rounded to six digits, as Python chooses the form by it.
    let scientific = format!("{x:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if (-4..6).contains(&exponent) {
        let decimals = usize::try_from(5 - exponent).unwrap_or(0);
        trim(&format!("{x:.decimals$}"))
    } else {
        format!(
            "{}e{}{:02}",
            trim(mantissa),
            if exponent < 0 { '-' } else { '+' },
            exponent.unsigned_abs()
        )
    }
}

#[cfg(test)]
mod tests {
    use regia_agents::{Dry, LaunchSurface};

    use super::*;

    const FOLDER: &str = env!("CARGO_MANIFEST_DIR");
    const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");

    fn parse(argv: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once(BIN_NAME).chain(argv.iter().copied()))
    }

    fn launch_args(argv: &[&str]) -> LaunchArgs {
        let argv = [&["launch"][..], argv].concat();
        match parse(&argv).map(|cli| cli.command) {
            Ok(Commands::Launch(args)) => args,
            Ok(_) => panic!("not a launch"),
            Err(error) => panic!("{error}"),
        }
    }

    /// Acceptance 2 of #460, through the command: with one service, the review goes to the same
    /// service in a clean context, and says so.
    #[test]
    fn with_one_service_the_review_is_the_same_service_in_a_clean_context() {
        let one = Settings::parse("principal = \"claude\"\nservices = [\"claude\"]\n").unwrap();
        let json =
            serde_json::to_value(agents_show("adversarial_review", None, one).unwrap()).unwrap();
        assert_eq!(
            (
                json["service"].as_str(),
                json["clean_context"].as_bool(),
                json["diversity"].as_str()
            ),
            (Some("claude"), Some(true), Some("degraded"))
        );
        for key in [
            "role",
            "service",
            "tier",
            "model",
            "effort",
            "surface",
            "deadline_minutes",
            "fallback",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
        assert_eq!(json["deadline_minutes"], 20);
        // With both, another service than the writer's.
        assert_eq!(
            agents_show("adversarial_review", None, Settings::default())
                .unwrap()
                .service,
            ServiceId::Codex
        );
        assert_eq!(
            agents_show("adversarial_review", Some("codex"), Settings::default())
                .unwrap()
                .service,
            ServiceId::Claude
        );
        assert!(parse(&["agents", "show", "--role", "adversarial_review", "--json"]).is_ok());
        assert!(parse(&["agents", "show", "--role", "nobody"]).is_err());
        // Without a role it lists every role and the rules.
        assert!(parse(&["agents", "show"]).is_ok() && parse(&["agents", "show", "--json"]).is_ok());
        assert!(parse(&["agents", "show", "--role", "code", "--writer", "gemini"]).is_err());
    }

    /// V14 of #460: `--prompt-file` is read as the prototype reads it, with `\r\n` and a lone `\r` as
    /// `\n`; `--prompt` stays as written.
    #[test]
    fn a_prompt_file_has_its_line_ends_normalised_like_the_prototype_reads_it() {
        let file = std::env::temp_dir().join(format!("regia-cli-prompt-{}.md", std::process::id()));
        std::fs::write(&file, "first\r\nsecond\rthird\n").unwrap();
        let path = file.to_str().unwrap();
        let from_file = launch_request(
            &launch_args(&[
                "--project",
                "trial",
                "--folder",
                FOLDER,
                "--prompt-file",
                path,
            ]),
            Settings::default(),
        );
        let inline = launch_request(
            &launch_args(&[
                "--project",
                "trial",
                "--folder",
                FOLDER,
                "--prompt",
                "a\r\nb",
            ]),
            Settings::default(),
        );
        std::fs::remove_file(&file).unwrap();
        assert_eq!(from_file.unwrap().1.prompt, "first\nsecond\nthird\n");
        assert_eq!(inline.unwrap().1.prompt, "a\r\nb");
    }

    /// The prototype's command line, on the Dry surface: the prompt from a file, the model and the
    /// effort; the service is the principal.
    #[test]
    fn the_command_line_builds_the_request() {
        let argv = [
            "--project",
            "trial",
            "--folder",
            FOLDER,
            "--prompt-file",
            FILE,
            "--surface",
            "dry",
            "--model",
            "haiku",
            "--effort",
            "low",
        ];
        let (kind, request) = launch_request(&launch_args(&argv), Settings::default()).unwrap();
        assert_eq!(kind, SurfaceKind::Dry);
        let receipt = serde_json::to_value(Dry::new().launch(&request).unwrap()).unwrap();
        assert_eq!(
            (
                receipt["surface"].as_str(),
                receipt["service"].as_str(),
                receipt["model"].as_str(),
                receipt["effort"].as_str()
            ),
            (Some("dry"), Some("claude"), Some("haiku"), Some("low"))
        );
        assert!(
            receipt["request"]["prompt"]
                .as_str()
                .unwrap()
                .starts_with("[package]"),
            "the prompt is the file"
        );
        let codex = Settings::parse("principal = \"codex\"\nsurface = \"dry\"\n[service.codex]\nsecret_env = [\"OPENAI_API_KEY\"]\n").unwrap();
        let (kind, request) = launch_request(
            &launch_args(&["--project", "trial", "--folder", FOLDER, "--prompt", "p"]),
            codex,
        )
        .unwrap();
        assert_eq!(
            (kind, request.service, request.secret_env.as_slice()),
            (
                SurfaceKind::Dry,
                ServiceId::Codex,
                &["OPENAI_API_KEY".to_owned()][..]
            )
        );
        assert_eq!(
            launch_request(
                &launch_args(&["--project", "trial", "--folder", FOLDER, "--prompt", "p"]),
                Settings::default()
            )
            .unwrap()
            .0,
            SurfaceKind::Cli
        );
    }

    /// Acceptance 2 of #463, through the command: with no answer to the probes, or a refusal, both
    /// providers read `probe_off`, also with `--cache`, which is then not read either.
    #[test]
    fn with_the_probes_refused_the_budget_is_probe_off() {
        let args =
            |argv: &[&str]| match parse(&[&["budget"][..], argv].concat()).map(|cli| cli.command) {
                Ok(Commands::Budget(args)) => args,
                Ok(_) => panic!("not budget"),
                Err(error) => panic!("{error}"),
            };
        for settings in [
            Settings::default(),
            Settings::parse("probes = \"refused\"\n").unwrap(),
        ] {
            for argv in [
                &["--json"][..],
                &["--json", "--cache", "--min-interval", "60"],
            ] {
                let json = serde_json::to_value(budget(&args(argv), &settings).unwrap()).unwrap();
                assert_eq!(
                    json["provider"]["claude"]["status"], "probe_off",
                    "{argv:?}"
                );
                assert_eq!(json["provider"]["codex"]["status"], "probe_off", "{argv:?}");
                assert!(
                    json.get("cache").is_none(),
                    "the cache was not read: {json}"
                );
            }
        }
        assert_eq!(args(&[]).min_interval, 300);
        assert!(parse(&["budget", "--min-interval", "soon"]).is_err());
    }

    /// `workers` (#744): the help of `--dispatch` speaks of the ids, as the prototype's `test_l_help_di_dispatch_dice_degli_id`;
    /// `--task` takes one number at least, and only numbers.
    #[test]
    fn the_workers_command_takes_its_options() {
        use clap::CommandFactory;
        let mut command = Cli::command();
        let help = command
            .find_subcommand_mut("workers")
            .expect("the workers command")
            .render_long_help()
            .to_string();
        assert!(
            help.contains("--dispatch") && help.contains("ids"),
            "{help}"
        );
        assert!(parse(&["workers", "--task", "10", "11", "--json", "--dispatch"]).is_ok());
        for wrong in [
            &["workers"][..],
            &["workers", "--task"],
            &["workers", "--task", "ten"],
        ] {
            assert!(parse(wrong).is_err(), "{wrong:?}");
        }
    }

    /// Python's `format(x, "g")`, as Python 3.12 prints these values.
    #[test]
    fn numbers_print_as_python_s_g() {
        let cases = [
            (75.0, "75"),
            (40.5, "40.5"),
            (0.5, "0.5"),
            (100.0, "100"),
            (33.333_333, "33.3333"),
            (99.999_95, "99.9999"),
            (0.0001, "0.0001"),
            (0.000_01, "1e-05"),
            (1_234_567.0, "1.23457e+06"),
            (0.0, "0"),
            (74.9, "74.9"),
            (12.25, "12.25"),
            (999_999.5, "1e+06"),
            (0.000_123_456_78, "0.000123457"),
        ];
        for (x, text) in cases {
            assert_eq!(python_g(x), text, "{x}");
        }
    }

    /// D3 A of #223: `--json` is accepted, before or after the other arguments, and builds the same request as
    /// without it.
    #[test]
    fn launch_accepts_json_and_ignores_it() {
        let base = [
            "--project",
            "trial",
            "--folder",
            FOLDER,
            "--prompt",
            "p",
            "--surface",
            "dry",
        ];
        let after = launch_args(&[&base[..], &["--json"]].concat());
        let before = launch_args(&[&["--json"][..], &base].concat());
        let without = launch_args(&base);
        assert!(after.json && before.json && !without.json);
        let request = |args: &LaunchArgs| launch_request(args, Settings::default()).unwrap();
        assert_eq!(request(&after), request(&without));
        assert_eq!(request(&before), request(&without));
    }

    /// The prototype's checks: each of these fails before a surface is even chosen.
    #[test]
    fn invalid_arguments_launch_nothing() {
        let base = ["--project", "trial", "--folder", FOLDER, "--prompt", "p"];
        for extra in [["--service", "gemini"], ["--surface", "ssh"]] {
            assert!(
                parse(&[&["launch"][..], &base, &extra].concat()).is_err(),
                "{extra:?}"
            );
        }
        assert!(
            parse(&["launch", "--project", "trial", "--folder", FOLDER]).is_err(),
            "a prompt is required"
        );
        assert!(
            parse(&[
                "launch",
                "--project",
                "trial",
                "--folder",
                FOLDER,
                "--prompt",
                "p",
                "--prompt-file",
                FILE
            ])
            .is_err(),
            "one, not both"
        );
        let missing = format!("{FOLDER}/does-not-exist");
        for argv in [
            vec!["--project", "Trial X", "--folder", FOLDER, "--prompt", "p"],
            vec!["--project", "", "--folder", FOLDER, "--prompt", "p"],
            vec![
                "--project",
                "trial",
                "--folder",
                FOLDER,
                "--prompt",
                "p",
                "--effort",
                "alto; rm",
            ],
            vec![
                "--project",
                "trial",
                "--folder",
                FOLDER,
                "--prompt",
                "p",
                "--model",
                "a b",
            ],
            vec!["--project", "trial", "--folder", FOLDER, "--prompt", "  "],
            vec![
                "--project",
                "trial",
                "--folder",
                missing.as_str(),
                "--prompt",
                "p",
            ],
            vec![
                "--project",
                "trial",
                "--folder",
                FOLDER,
                "--prompt-file",
                missing.as_str(),
            ],
        ] {
            assert!(
                launch_request(&launch_args(&argv), Settings::default()).is_err(),
                "{argv:?}"
            );
        }
    }
}
