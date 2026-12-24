//! `check` and `path`, natively (#448), with the arguments of the facade table (`table/check.toml`,
//! `table/path.toml`), and the checks `step finish` runs before the dossier's block. They are not subcommands of
//! the CLI's parser: while their group runs on the prototype, the facade takes their argv as it is.
//!
//! The rules are `regia-core`'s and their wiring `regia-runtime`'s (`checks.rs`), which the brief shares (#450): the
//! tracker, the leases and each project's folder, read only. The JSON is the contract; the findings' texts and
//! reasons and the warnings are the prototype's sentences, data that pass as they are. The text is the catalog's.
//! `check` reads the dispatches of the app of agents that no task claims; `step finish` does not, as it must not
//! depend on that app.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use clap::Parser;
use regia_core::checks::{self, CheckId, Finding};
use regia_core::{ReferenceKind, resolve};
use regia_i18n::Catalog;
use regia_runtime::checks::{
    DispatchReader, Mode, Outcome, Project, Tracked, compute, read_comments, thresholds,
};
use regia_runtime::project_folder;
use serde_json::{Value, json};

use crate::clock::Clock;
use crate::print_json;
use crate::reads::parse;

#[derive(Parser)]
#[command(name = "check", args_override_self = true)]
struct CheckArgs {
    /// Only this project; without it, every project of the registry.
    #[arg(long)]
    project: Option<String>,
    /// The state file of HEAD against the one on disk, as `step finish` compares them; without it, the last commit
    /// that touched it against the one before.
    #[arg(long)]
    against_disk: bool,
    /// Machine-readable output: this is the contract the agents use.
    #[arg(long)]
    json: bool,
}

#[derive(Parser)]
#[command(name = "path", args_override_self = true)]
struct PathArgs {
    /// Relative to the dossier, the data's placeholder, or anything else: the kind says what it is. Quote it: a
    /// shell expands `~` and `$VAR`.
    reference: String,
    /// The dossier of this project, from its registry; without it, the working folder, if it is a dossier.
    #[arg(long)]
    project: Option<String>,
    /// Machine-readable output: this is the contract the agents use.
    #[arg(long)]
    json: bool,
}

/// The exit of `path` with no dossier to resolve against: the prototype's.
const NO_DOSSIER: u8 = 2;
/// What `step finish` keeps of why its checks could not run, in characters, as the prototype cuts it.
const REASON_CHARS: usize = 200;

/// `command` natively, if this module has it: its exit code, or the error to print.
pub(crate) fn run(command: &str, args: &[String], catalog: &Catalog) -> Option<Result<u8, String>> {
    let outcome = match command {
        "check" => parse::<CheckArgs>(command, args).map(|args| check(&args, catalog)),
        "path" => parse::<PathArgs>(command, args).map(|args| path(&args, catalog)),
        _ => return None,
    };
    Some(outcome.unwrap_or_else(Ok))
}

/// The open issues and the registry's projects, with the tracker's configuration as the CLI reads it.
fn read_tracker() -> Result<Tracked, String> {
    regia_runtime::checks::read_tracker(crate::tracker_config()?)
}

/// The checks of `projects` at the CLI's clock, with the comments read for them and the dispatches of `dispatches`.
fn run_checks(
    tracked: &Tracked,
    projects: &[Project],
    mode: Mode,
    thresholds: &regia_core::Thresholds,
    dispatches: Option<DispatchReader<'_>>,
) -> Result<Outcome, String> {
    let now = now()?;
    compute(
        tracked,
        projects,
        mode,
        now,
        thresholds,
        || read_comments(&tracked.tracker, now, thresholds),
        dispatches,
    )
}

fn now() -> Result<DateTime<Utc>, String> {
    Ok(Clock::read()?.now.with_timezone(&Utc))
}

fn unknown(project: &str) -> String {
    format!("project '{project}' is unknown")
}

/// `check`: the findings of every project of the registry, or of one. Exit 0, findings included; 1 for a project the
/// registry does not have, or a tracker that does not answer.
fn check(args: &CheckArgs, catalog: &Catalog) -> Result<u8, String> {
    let (thresholds, reason) = thresholds();
    if let Some(reason) = reason {
        eprintln!(
            "{}",
            catalog.message_with("check-thresholds", "reason", &reason)
        );
    }
    let tracked = read_tracker()?;
    let projects: Vec<Project> = tracked
        .projects
        .iter()
        .filter(|project| args.project.as_ref().is_none_or(|only| &project.id == only))
        .cloned()
        .collect();
    if let Some(project) = &args.project
        && projects.is_empty()
    {
        return Err(unknown(project));
    }
    let mode = if args.against_disk {
        Mode::Step
    } else {
        Mode::Commit
    };
    let outcome = run_checks(
        &tracked,
        &projects,
        mode,
        &thresholds,
        Some(&regia_agents::unclaimed_dispatches),
    )?;
    if args.json {
        print_json(
            &json!({"findings": outcome.findings, "per_check": checks::per_check(&outcome.findings), "warnings": outcome.warnings}),
        )?;
        return Ok(0);
    }
    println!("{}", summary(&outcome.findings, catalog));
    for finding in &outcome.findings {
        println!("  {}", line(finding));
    }
    for warning in &outcome.warnings {
        eprintln!(
            "  {}",
            catalog.message_with("check-warning", "warning", warning)
        );
    }
    Ok(0)
}

/// The summary line: how many findings, and of which checks, in their order.
fn summary(findings: &[Finding], catalog: &Catalog) -> String {
    let count = catalog.message_with("check-summary", "count", &findings.len().to_string());
    if findings.is_empty() {
        return count;
    }
    let counts: Vec<String> = CheckId::ALL
        .iter()
        .filter_map(|check| {
            let n = findings
                .iter()
                .filter(|finding| finding.check == *check)
                .count();
            (n > 0).then(|| format!("{} {n}", check.id()))
        })
        .collect();
    format!("{count} ({})", counts.join(", "))
}

/// A finding on one line: the project, the check, where, the text and why, as the prototype's `riga_voce`.
pub(crate) fn line(finding: &Finding) -> String {
    format!(
        "{}: [{}] {} · {} · {}",
        finding.project,
        finding.check.id(),
        finding.location,
        finding.text,
        finding.why
    )
}

/// How many findings `step finish` lists in its text line before it says how many more there are: the prototype's.
const STEP_LINES: usize = 3;

/// The checks of `step finish`: on `folder` when it is given, else on the folder of the project's registry, HEAD
/// against the disk. `unavailable`, with why, when they could not run: they never change the step's exit code.
/// With the JSON, the text of the step's line: `checks: N findings (…)` and the first of them, or the line that
/// says they are unavailable (#701).
pub(crate) fn step_checks(
    project: &str,
    folder: Option<&str>,
    catalog: &Catalog,
) -> (Value, Vec<String>) {
    let run = || -> Result<Outcome, String> {
        let (thresholds, reason) = thresholds();
        if let Some(reason) = reason {
            eprintln!(
                "{}",
                catalog.message_with("check-thresholds", "reason", &reason)
            );
        }
        let tracked = read_tracker()?;
        // A folder given alone has no registry, so no products, as the prototype's.
        let projects = match folder {
            Some(folder) => vec![Project {
                id: project.to_owned(),
                folder: Some(folder.to_owned()),
                products: None,
                sites: None,
            }],
            None => tracked
                .projects
                .iter()
                .filter(|entry| entry.id == project)
                .cloned()
                .collect(),
        };
        if projects.is_empty() {
            return Err(unknown(project));
        }
        // No reader of the dispatches: the step must not depend on the app of agents.
        run_checks(&tracked, &projects, Mode::Step, &thresholds, None)
    };
    match run() {
        Ok(outcome) => {
            let value = json!({
                "total": outcome.findings.len(),
                "per_check": checks::per_check(&outcome.findings),
                "findings": outcome.findings,
                "warnings": outcome.warnings,
            });
            (value, step_lines(&outcome.findings, catalog))
        }
        Err(reason) => {
            let reason: String = reason.chars().take(REASON_CHARS).collect();
            let lines = vec![catalog.message_with("check-unavailable", "reason", &reason)];
            (json!({"unavailable": reason}), lines)
        }
    }
}

/// The summary line of `step finish`, then the first three findings, each on a line of its own, then how many more
/// there are: as the prototype's `controlli_riga` prints them.
fn step_lines(findings: &[Finding], catalog: &Catalog) -> Vec<String> {
    let mut lines = vec![summary(findings, catalog)];
    lines.extend(
        findings
            .iter()
            .take(STEP_LINES)
            .map(|finding| format!("  {}", line(finding))),
    );
    if findings.len() > STEP_LINES {
        lines.push(format!(
            "  {}",
            catalog.message_with(
                "check-more",
                "count",
                &(findings.len() - STEP_LINES).to_string()
            )
        ));
    }
    lines
}

/// The contract's name of a reference's kind.
fn kind(kind: ReferenceKind) -> &'static str {
    match kind {
        ReferenceKind::Relative => "relative",
        ReferenceKind::Data => "data",
        ReferenceKind::Absolute => "absolute",
        ReferenceKind::Outside => "outside",
        ReferenceKind::NotAPath(_) => "not_a_path",
    }
}

/// `path`: where a reference of the dossier is, for an agent that must not join paths by hand. Read only. Exit 0;
/// 2 with no `--project` outside a dossier; 1 for a project the registry does not have.
fn path(args: &PathArgs, catalog: &Catalog) -> Result<u8, String> {
    let folder = match &args.project {
        Some(project) => PathBuf::from(project_folder(project).map_err(|error| error.to_string())?),
        None => {
            let here = std::env::current_dir().map_err(|error| error.to_string())?;
            if !here.join(&checks::files().regia).is_dir() {
                eprintln!("{}", catalog.message("path-no-dossier"));
                return Ok(NO_DOSSIER);
            }
            here
        }
    };
    let reference = resolve(&args.reference, &folder);
    let value = json!({
        "reference": reference.original(),
        "kind": kind(reference.kind()),
        "path": reference.path().map(|path| path.display().to_string()),
        "exists": reference.exists(),
        "is_folder": reference.is_folder(),
        "reason": reference.reason_sentence(),
    });
    if args.json {
        print_json(&value)?;
        return Ok(0);
    }
    let shown = reference.path().map_or_else(
        || catalog.message("path-unresolved"),
        |path| path.display().to_string(),
    );
    let exists = match (reference.exists(), reference.is_folder()) {
        (true, true) => catalog.message("path-exists-folder"),
        (true, false) => catalog.message("path-exists-file"),
        _ => catalog.message("path-exists-no"),
    };
    println!(
        "{}",
        catalog.message_with("path-reference", "value", reference.original())
    );
    println!(
        "{}",
        catalog.message_with("path-kind", "value", kind(reference.kind()))
    );
    println!("{}", catalog.message_with("path-path", "value", &shown));
    println!("{}", catalog.message_with("path-exists", "value", &exists));
    if let Some(reason) = reference.reason_sentence() {
        println!("{}", catalog.message_with("path-reason", "value", reason));
    }
    // How a document cites it, with the catalog's sentence for one that is not here (#443/V9).
    println!(
        "{}",
        catalog.message_with(
            "path-cite",
            "value",
            &reference.render(&catalog.message("reference-absent"))
        )
    );
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args<T: Parser>(name: &str, argv: &[&str]) -> Result<T, u8> {
        parse::<T>(
            name,
            &argv.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>(),
        )
    }

    /// The prototype's parser: `check` takes a project and the flag; `path` a reference and a project; a wrong
    /// argument exits 1, help 0.
    #[test]
    fn the_arguments_are_the_prototype_s() {
        let check: CheckArgs =
            args("check", &["--project", "alpha", "--against-disk", "--json"]).unwrap();
        assert_eq!(
            (check.project.as_deref(), check.against_disk, check.json),
            (Some("alpha"), true, true)
        );
        assert!(
            args::<CheckArgs>("check", &[])
                .is_ok_and(|check| check.project.is_none() && !check.against_disk)
        );
        assert_eq!(
            args::<CheckArgs>("check", &["--folder", "x"]).err(),
            Some(1)
        );
        let path: PathArgs = args("path", &["a/b.md", "--project", "alpha"]).unwrap();
        assert_eq!(
            (path.reference.as_str(), path.project.as_deref()),
            ("a/b.md", Some("alpha"))
        );
        assert_eq!(
            args::<PathArgs>("path", &[]).err(),
            Some(1),
            "the reference is required"
        );
        assert_eq!(args::<PathArgs>("path", &["--help"]).err(), Some(0));
    }

    #[test]
    fn the_summary_counts_the_checks_in_their_order() {
        let catalog = Catalog::new(regia_i18n::Language::En);
        let finding = |check| Finding {
            check,
            project: "p".into(),
            location: "#1".into(),
            text: "t".into(),
            why: "w".into(),
            url: None,
        };
        let findings = [
            finding(CheckId::InboxStale),
            finding(CheckId::StateWithoutIssue),
            finding(CheckId::InboxStale),
        ];
        let mut sorted = findings.to_vec();
        sorted.sort_by_key(|finding| finding.check);
        assert_eq!(
            summary(&sorted, &catalog),
            "checks: 3 findings (state-without-issue 1, inbox-stale 2)"
        );
        assert_eq!(summary(&[], &catalog), "checks: 0 findings");
        assert_eq!(line(&sorted[0]), "p: [state-without-issue] #1 · t · w");
    }
}
