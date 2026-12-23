//! The Project's field that mirrors the project label (#454 of the dossier, ADR 0021), in the CLI: the configuration's
//! file on disk, the warnings of the commands that write an issue's value after their own work (`task new`,
//! `task move`, `project new`), and `project mirror`, which brings the field of every issue to its label. The work is
//! the core's, [`Mirror`]; here are the file, the words and the clock.
//!
//! The mirror never changes a command's outcome: the label is written, it stays the source, and a failure of the field
//! is a warning on stderr with the same exit code. `project mirror` records no line in the sessions' log, as the
//! prototype's.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use clap::Parser;
use regia_core::{
    ConfigFile, DEFAULT_PAUSE, FieldError, FieldIds, FillReport, Mirror, Tracker, TrackerBinding,
    TrackerError, config_file, project_field_keys, pystr,
};
use regia_github::GhTracker;
use regia_i18n::Catalog;
use serde_json::{Value, json};

use crate::print_json;

/// What stands for a value the field does not have, in the list of the writes, as the prototype prints it.
const NONE: &str = "—";

/// The writes a dry run lists by number; the others are counted.
const LISTED: usize = 20;

#[derive(Parser)]
#[command(name = "project mirror", args_override_self = true)]
pub(crate) struct MirrorArgs {
    /// What would be written, and nothing written, not even the field's options.
    #[arg(long)]
    dry_run: bool,
    /// Seconds between two writes, 0.4 by default: the tracker's secondary limit stops bursts of them.
    #[arg(long, value_parser = seconds)]
    pause: Option<Duration>,
    /// Machine-readable output: this is the contract the agents use.
    #[arg(long)]
    json: bool,
}

/// Seconds as the prototype's parser reads them, `float()`, and only those a pause can be: not negative, and finite.
fn seconds(text: &str) -> Result<Duration, String> {
    let number: f64 = pystr::strip(text)
        .parse()
        .map_err(|_| format!("invalid float value: '{text}'"))?;
    Duration::try_from_secs_f64(number)
        .map_err(|_| format!("a pause is a finite number of seconds, 0 or more: '{text}'"))
}

/// The configuration's file the command read the tracker from, on disk, which the mirror writes the field's ids back
/// into: the state folder's `tracker.json` when it is there, else the dossier's.
struct ConfigOnDisk {
    path: Option<PathBuf>,
}

impl ConfigOnDisk {
    /// The file of the command's configuration, by the loader's rule.
    fn of_the_command() -> ConfigOnDisk {
        ConfigOnDisk {
            path: config_file(
                regia_identity::state_dir().as_deref(),
                regia_runtime::dossier_dir().as_deref(),
            ),
        }
    }

    fn path(&self) -> Result<&PathBuf, String> {
        self.path.as_ref().ok_or_else(|| {
            "no configuration file: neither the state folder nor the dossier is known".to_owned()
        })
    }
}

impl ConfigFile for ConfigOnDisk {
    fn read(&self) -> Result<String, String> {
        let path = self.path()?;
        fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn write(&mut self, text: &str) -> Result<(), String> {
        let path = self.path()?;
        crate::init::write_atomically(path, text)
            .map_err(|error| format!("{}: {error}", path.display()))
    }
}

/// The words of a mirror's error: the user's language for the mirror's own, and the tracker's refusal in its own words,
/// as the prototype prints it.
fn reason(error: &FieldError, catalog: &Catalog) -> String {
    match error {
        FieldError::NotConfigured => {
            let (id, options) = project_field_keys();
            catalog.message_with(
                "project-field-not-configured",
                "keys",
                &format!("{id}, {options}"),
            )
        }
        FieldError::NoOption(project) => {
            catalog.message_with("project-field-no-option", "project", project)
        }
        FieldError::IssueMissing(number) => {
            catalog.message_with("project-field-issue-missing", "number", &number.to_string())
        }
        FieldError::ConfigInvalid(keys) => {
            catalog.message_with("project-field-config-invalid", "keys", keys)
        }
        FieldError::Tracker(TrackerError::Refused(text) | TrackerError::Unavailable(text))
        | FieldError::ConfigFile(text) => text.clone(),
        FieldError::Tracker(error @ TrackerError::BadResponse(_)) => error.to_string(),
    }
}

/// Issue `number`'s value, `project`, written after the command's own work (`task new`, `task move`). A failure is a
/// warning on stderr: the command's outcome is the same.
pub(crate) fn mirror_issue(
    tracker: &dyn Tracker,
    binding: &TrackerBinding,
    ids: FieldIds,
    number: u64,
    project: &str,
    catalog: &Catalog,
) {
    let mut file = ConfigOnDisk::of_the_command();
    let mut mirror = Mirror::new(tracker, binding, &mut file, ids);
    write_issue(&mut mirror, binding, number, project, catalog);
}

fn write_issue(
    mirror: &mut Mirror<'_>,
    binding: &TrackerBinding,
    number: u64,
    project: &str,
    catalog: &Catalog,
) {
    if let Err(error) = mirror.write_issue(number, project) {
        eprintln!(
            "{} ({}); {}",
            catalog.message("project-field-not-written"),
            reason(&error, catalog),
            catalog.message_with(
                "project-field-label-source",
                "label",
                &binding.project_label(project)
            )
        );
    }
}

/// The field of a new project (`project new`): its option added, the field created with it when the Project has none,
/// then the value of its Objective, `objective`. When the tracker changed the ids of the options it had, the items lost
/// their value: a warning, and a fill puts it back before the Objective's. A failure is a warning, and the project is
/// made all the same.
pub(crate) fn mirror_new_project(
    tracker: &dyn Tracker,
    binding: &TrackerBinding,
    ids: FieldIds,
    objective: u64,
    project: &str,
    catalog: &Catalog,
) {
    let mut file = ConfigOnDisk::of_the_command();
    let mut mirror = Mirror::new(tracker, binding, &mut file, ids);
    let options = mirror.add_option(project).and_then(|changed| {
        if changed {
            eprintln!("{}", catalog.message("project-field-ids-changed"));
            // The writes that fail are left to `project mirror`, as the prototype leaves them.
            mirror.fill(false, DEFAULT_PAUSE, &mut std::thread::sleep)?;
        }
        Ok(())
    });
    match options {
        Ok(()) => write_issue(&mut mirror, binding, objective, project, catalog),
        Err(error) => eprintln!(
            "{} ({}); {}",
            catalog.message_with("project-field-not-updated", "project", project),
            reason(&error, catalog),
            catalog.message("project-field-label-stays")
        ),
    }
}

/// `project mirror`: the field of every issue of the Project, closed ones included, brought to its label, each project
/// of the registry given its option first; with `--dry-run` nothing is written. Exit 1 when a write failed: a second
/// run writes it, and leaves the right ones alone.
pub(crate) fn mirror(args: &MirrorArgs, catalog: &Catalog) -> Result<u8, String> {
    let config = crate::tracker_config()?;
    let binding = TrackerBinding::new(&config).map_err(|error| error.to_string())?;
    let tracker = GhTracker::new(&config);
    let mut file = ConfigOnDisk::of_the_command();
    let mut mirror = Mirror::new(&tracker, &binding, &mut file, config.project_field.clone());
    let report = mirror
        .fill(
            args.dry_run,
            args.pause.unwrap_or(DEFAULT_PAUSE),
            &mut std::thread::sleep,
        )
        .map_err(|error| reason(&error, catalog))?;
    let failed = u8::from(!report.failed.is_empty());
    if args.json {
        print_json(&report_json(&report, catalog))?;
        return Ok(failed);
    }
    for line in summary(&report, catalog) {
        println!("{line}");
    }
    for line in failures(&report, catalog) {
        eprintln!("{line}");
    }
    Ok(failed)
}

/// The report as `--json` gives it, with the keys of the table's shape: each write to make as `[number, value, project]`,
/// each skipped label as `[number, project]`, each failure as `[number, reason]`.
fn report_json(report: &FillReport, catalog: &Catalog) -> Value {
    let to_write: Vec<Value> = report
        .to_write
        .iter()
        .map(|(number, value, project)| json!([number, value, project]))
        .collect();
    let unknown: Vec<Value> = report
        .unknown_label
        .iter()
        .map(|(number, project)| json!([number, project]))
        .collect();
    let failed: Vec<Value> = report
        .failed
        .iter()
        .map(|(number, error)| json!([number, reason(error, catalog)]))
        .collect();
    json!({
        "dry_run": report.dry_run,
        "items": report.items,
        "options_added": report.options_added,
        "already_right": report.already_right,
        "to_write": to_write,
        "written": report.written,
        "unlabeled": report.unlabeled,
        "unknown_label": unknown,
        "failed": failed,
    })
}

/// The report's lines on stdout, as the prototype prints them: the counts, then each list that is not empty, indented
/// by two spaces; in a dry run, the writes it would make, the first [`LISTED`] by number.
fn summary(report: &FillReport, catalog: &Catalog) -> Vec<String> {
    let count = |id: &str, count: usize| catalog.message_with(id, "count", &count.to_string());
    let mut head = catalog.message("project-mirror-head");
    if report.dry_run {
        head = format!("{head} {}", catalog.message("project-mirror-dry-run"));
    }
    let mut counts = vec![
        count("project-mirror-items", report.items),
        count("project-mirror-right", report.already_right),
        count("project-mirror-to-write", report.to_write.len()),
    ];
    if !report.dry_run {
        counts.push(count("project-mirror-written", report.written));
    }
    let mut lines = vec![format!("{head}: {}", counts.join(", "))];
    let mut list = |id: &str, name: &str, items: Vec<String>| {
        if !items.is_empty() {
            lines.push(format!(
                "  {}",
                catalog.message_with(id, name, &items.join(", "))
            ));
        }
    };
    let options = if report.dry_run {
        "project-mirror-options-to-add"
    } else {
        "project-mirror-options-added"
    };
    list(options, "names", report.options_added.clone());
    list(
        "project-mirror-unlabeled",
        "numbers",
        report
            .unlabeled
            .iter()
            .map(|number| format!("#{number}"))
            .collect(),
    );
    list(
        "project-mirror-unknown-label",
        "items",
        report
            .unknown_label
            .iter()
            .map(|(number, project)| format!("#{number} ({project})"))
            .collect(),
    );
    if report.dry_run && !report.to_write.is_empty() {
        let listed: Vec<String> = report
            .to_write
            .iter()
            .take(LISTED)
            .map(|(number, value, project)| {
                let value = value.as_deref().filter(|value| !value.is_empty());
                format!("#{number} ({} → {project})", value.unwrap_or(NONE))
            })
            .collect();
        let mut line = format!(
            "  {}",
            catalog.message_with("project-mirror-to-write-list", "items", &listed.join(", "))
        );
        if let Some(more) = report
            .to_write
            .len()
            .checked_sub(LISTED)
            .filter(|more| *more > 0)
        {
            line = format!(
                "{line} {}",
                catalog.message_with("project-mirror-more", "count", &more.to_string())
            );
        }
        lines.push(line);
    }
    lines
}

/// The failed writes on stderr, each with why, then how many, with the command that writes them.
fn failures(report: &FillReport, catalog: &Catalog) -> Vec<String> {
    let mut lines: Vec<String> = report
        .failed
        .iter()
        .map(|(number, error)| {
            format!(
                "  {}: {}",
                catalog.message_with("project-mirror-failed", "number", &number.to_string()),
                reason(error, catalog)
            )
        })
        .collect();
    if !report.failed.is_empty() {
        lines.push(format!(
            "  {}",
            catalog.message_with(
                "project-mirror-failures",
                "count",
                &report.failed.len().to_string()
            )
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use regia_i18n::Language;

    fn english() -> Catalog {
        Catalog::new(Language::En)
    }

    /// The field as the catalog names it: the vocabulary's name, which the messages spell as the prototype does.
    fn field() -> String {
        format!("the field «{}»", regia_core::project_field_name())
    }

    /// The prototype's test of the summary's text, in the English catalog: the counts, and the issues with no label.
    #[test]
    fn the_summary_counts_the_items_and_lists_the_unlabeled_ones() {
        let report = FillReport {
            dry_run: true,
            items: 6,
            already_right: 1,
            to_write: vec![
                (1, None, "alpha".to_owned()),
                (2, Some("beta".to_owned()), "alpha".to_owned()),
                (3, Some(String::new()), "beta".to_owned()),
            ],
            unlabeled: vec![5],
            unknown_label: vec![(6, "omega".to_owned())],
            options_added: vec!["gamma".to_owned()],
            ..FillReport::default()
        };
        assert_eq!(
            summary(&report, &english()),
            [
                format!(
                    "{} (dry run): 6 issues in the Project, 1 already right, 3 to write",
                    field()
                ),
                "  options to add: gamma".to_owned(),
                "  no project label (they stay without a value): #5".to_owned(),
                "  a label of no project in the registry (skipped): #6 (omega)".to_owned(),
                "  to write: #1 (— → alpha), #2 (beta → alpha), #3 (— → beta)".to_owned(),
            ]
        );
    }

    #[test]
    fn a_fill_that_wrote_counts_its_writes_and_lists_none() {
        let report = FillReport {
            items: 2,
            to_write: vec![(1, None, "alpha".to_owned())],
            written: 1,
            options_added: vec!["alpha".to_owned()],
            ..FillReport::default()
        };
        assert_eq!(
            summary(&report, &english()),
            [
                format!(
                    "{}: 2 issues in the Project, 0 already right, 1 to write, 1 written",
                    field()
                ),
                "  options added: alpha".to_owned(),
            ]
        );
    }

    #[test]
    fn a_dry_run_lists_twenty_writes_and_counts_the_others() {
        let report = FillReport {
            dry_run: true,
            items: 23,
            to_write: (1..=23)
                .map(|number| (number, None, "alpha".to_owned()))
                .collect(),
            ..FillReport::default()
        };
        let lines = summary(&report, &english());
        assert_eq!(lines.len(), 2);
        assert!(lines[1].contains("#20 (— → alpha)"), "{}", lines[1]);
        assert!(!lines[1].contains("#21 "), "{}", lines[1]);
        assert!(lines[1].ends_with(" … and 3 more"), "{}", lines[1]);
    }

    #[test]
    fn each_failure_says_why_and_the_last_line_how_many() {
        let report = FillReport {
            failed: vec![
                (
                    4,
                    FieldError::Tracker(TrackerError::Refused("no; nor this".to_owned())),
                ),
                (7, FieldError::NoOption("beta".to_owned())),
            ],
            ..FillReport::default()
        };
        let no_option = format!("{} has no option 'beta'", field());
        let again = format!(
            "  2 failed: run `{} project mirror` again",
            regia_identity::PRODUCT_NAME
        );
        assert_eq!(
            failures(&report, &english()),
            [
                "  failed #4: no; nor this".to_owned(),
                format!("  failed #7: {no_option}"),
                again,
            ]
        );
        let json = report_json(&report, &english());
        assert_eq!(json["failed"], json!([[4, "no; nor this"], [7, no_option]]));
    }

    #[test]
    fn the_json_has_the_keys_of_the_table_s_shape() {
        let report = FillReport {
            items: 3,
            to_write: vec![(2, None, "alpha".to_owned())],
            unknown_label: vec![(3, "omega".to_owned())],
            ..FillReport::default()
        };
        assert_eq!(
            report_json(&report, &english()),
            json!({
                "dry_run": false,
                "items": 3,
                "options_added": [],
                "already_right": 0,
                "to_write": [[2, null, "alpha"]],
                "written": 0,
                "unlabeled": [],
                "unknown_label": [[3, "omega"]],
                "failed": [],
            })
        );
    }

    #[test]
    fn a_pause_is_a_finite_number_of_seconds_zero_or_more() {
        assert_eq!(seconds("0.4"), Ok(Duration::from_millis(400)));
        assert_eq!(seconds(" 2 "), Ok(Duration::from_secs(2)));
        assert_eq!(seconds("0"), Ok(Duration::ZERO));
        for wrong in ["-1", "nan", "inf", "soon", ""] {
            assert!(seconds(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_mirror_s_own_errors_are_worded_by_the_catalog() {
        let catalog = english();
        let (id, options) = project_field_keys();
        let not_configured = reason(&FieldError::NotConfigured, &catalog);
        assert!(
            not_configured.contains(&format!("({id}, {options})")),
            "{not_configured}"
        );
        assert_eq!(
            reason(&FieldError::IssueMissing(9), &catalog),
            "issue #9 not found"
        );
        assert_eq!(
            reason(
                &FieldError::ConfigInvalid("owner, repo".to_owned()),
                &catalog
            ),
            "invalid configuration (missing owner, repo): not written"
        );
        let bad = reason(
            &FieldError::Tracker(TrackerError::BadResponse("{}".to_owned())),
            &catalog,
        );
        assert!(bad.ends_with("{}"), "{bad}");
    }
}
