//! The moviola's commands that write, natively: `moviola consolidate`, the prototype's `python -m tools.moviola
//! consolida`, with the names the owner decided on #491 of the dossier; and `moviola due`, `moviola collect` and
//! `moviola record`, its `due`, `raccogli` and `registra`, and `moviola commit`, the chronicler's commit of the moviola
//! alone, with provisional names (#492, `writers.rs`). It is a subcommand of the CLI's parser, as
//! `policy` and `workers` are, with no row in the facade table: the facade starts only the prototype's
//! `tools/regia.py`, and the moviola is a module of its own there. The JSON on stdout is the contract, printed always,
//! as the prototype prints it; an error is the catalog's sentence on stderr with exit 1; a wrong argument exits 2, as
//! the prototype's parser exits.
//!
//! In the prototype's order:
//! - **the project's folder**: `--registry`, else the prototype's variable, a file read without the network; an empty
//!   one counts as not given. Without either, the tracker's registry, as `checkpoint` reads it (`regia-runtime`).
//! - **the store's folder**: the prototype's variable, else its subfolder of the state folder; never inside the
//!   temporary folder, which Storage Sense empties. Nothing is created to name it.
//! - **the clock**: `REGIA_NOW`'s, else the machine's. `consolidate` prunes the store at it and dates what it marks.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use chrono::Utc;
use clap::Subcommand;
use regia_core::moviola::{self, ActivityStore, Consolidated, RegistryError};
use regia_i18n::Catalog;
use regia_identity::state_dir;
use regia_runtime::{FolderError, project_folder};
use regia_store::{is_within, temporary_folder};
use serde_json::{Number, Value, json};

use crate::clock::Clock;

mod export;
mod writers;

/// The exit of an error, as the prototype's.
const ERROR: u8 = 1;

#[derive(Subcommand)]
pub(crate) enum MoviolaCommand {
    /// Writes the project's aggregates by task, from the raw activity store and the reports, then applies the store's
    /// retention. Its JSON is printed always.
    #[command(args_override_self = true)]
    Consolidate {
        /// The project, by its id in the registry.
        #[arg(long)]
        project: String,
        /// The projects' JSON in place of the tracker's registry: a file, read without the network.
        #[arg(long)]
        registry: Option<PathBuf>,
    },
    /// Whether a snapshot of the project is due, and why: asked by hand, an exception, the end of a phase, the period,
    /// in this order, and one a day but for the first two.
    #[command(args_override_self = true)]
    Due {
        /// The project, by its id in the registry.
        #[arg(long)]
        project: String,
        /// The projects' JSON in place of the tracker's registry: a file, read without the network.
        #[arg(long)]
        registry: Option<PathBuf>,
        /// The owner asks for one: it is due, whatever the cap.
        #[arg(long)]
        manual: bool,
        /// The issues' JSON in place of the tracker's: a file, read without the network.
        #[arg(long)]
        tracker: Option<PathBuf>,
    },
    /// The facts since the last milestone, as pointers, for the chronicler: issues, reports, commits, decisions and the
    /// tasks' aggregates.
    #[command(args_override_self = true)]
    Collect {
        /// The project, by its id in the registry.
        #[arg(long)]
        project: String,
        /// The projects' JSON in place of the tracker's registry: a file, read without the network.
        #[arg(long)]
        registry: Option<PathBuf>,
        /// Where the facts start: a milestone's id, or a date (YYYY-MM-DD or ISO 8601). The last milestone by default.
        #[arg(long)]
        since: Option<String>,
        /// The issues' JSON in place of the tracker's: a file, read without the network.
        #[arg(long)]
        tracker: Option<PathBuf>,
    },
    /// Writes milestones, directions and their notes, checked against the moviola's schema `/v0`.
    Record {
        #[command(subcommand)]
        what: RecordCommand,
    },
    /// Commits and pushes the moviola's files alone, as `checkpoint` commits the dossier's: the chronicler's last step.
    /// The dossier's other files stay as they are, whoever is writing them.
    #[command(args_override_self = true)]
    Commit {
        /// The project, by its id in the registry.
        #[arg(long)]
        project: String,
        /// The projects' JSON in place of the tracker's registry: a file, read without the network.
        #[arg(long)]
        registry: Option<PathBuf>,
        /// The commit's message; by default it names the project and its last milestone.
        #[arg(long)]
        message: Option<String>,
    },
    /// The project's story as a Markdown document, the same bytes for the same store and words: on stdout, or in the
    /// file `--output` names, with its summary in JSON. It reads the moviola and the decisions, and writes nothing else.
    #[command(args_override_self = true)]
    Export {
        /// The project, by its id in the registry.
        #[arg(long)]
        project: String,
        /// The projects' JSON in place of the tracker's registry: a file, read without the network.
        #[arg(long)]
        registry: Option<PathBuf>,
        /// The project's folder, in place of the registry.
        #[arg(long)]
        folder: Option<PathBuf>,
        /// Only the milestones from this date (YYYY-MM-DD) or ISO 8601 instant.
        #[arg(long)]
        from: Option<String>,
        /// Only the milestones up to this date, included, or ISO 8601 instant.
        #[arg(long)]
        to: Option<String>,
        /// Only the milestones of this direction, the main one included.
        #[arg(long)]
        direction: Option<String>,
        /// The file to write the document in, its folders made; stdout by default.
        #[arg(long)]
        output: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
pub(crate) enum RecordCommand {
    /// Records a milestone and its notes, and the direction it opens.
    #[command(args_override_self = true)]
    Milestone {
        /// The project, by its id in the registry.
        #[arg(long)]
        project: String,
        /// The projects' JSON in place of the tracker's registry: a file, read without the network.
        #[arg(long)]
        registry: Option<PathBuf>,
        /// The record's JSON: a file, or `-` for stdin.
        #[arg(long)]
        file: PathBuf,
        /// The milestone's instant, ISO 8601; now by default. It rebuilds a story after the fact.
        #[arg(long)]
        ts: Option<String>,
    },
    /// Records a direction, or changes the status and the reason of one.
    #[command(args_override_self = true)]
    Direction {
        /// The project, by its id in the registry.
        #[arg(long)]
        project: String,
        /// The projects' JSON in place of the tracker's registry: a file, read without the network.
        #[arg(long)]
        registry: Option<PathBuf>,
        /// The record's JSON: a file, or `-` for stdin.
        #[arg(long)]
        file: PathBuf,
    },
    /// Removes a milestone and the files it made; refused while another milestone has it as a parent, or uses the
    /// direction it opened.
    #[command(args_override_self = true)]
    Undo {
        /// The project, by its id in the registry.
        #[arg(long)]
        project: String,
        /// The projects' JSON in place of the tracker's registry: a file, read without the network.
        #[arg(long)]
        registry: Option<PathBuf>,
        /// The milestone's id.
        id: String,
    },
}

/// `moviola`: the command's JSON on stdout and exit 0, or the catalog's sentence on stderr and exit 1.
pub(crate) fn run(command: MoviolaCommand, catalog: &Catalog) -> Result<ExitCode, String> {
    let outcome = match command {
        MoviolaCommand::Consolidate { project, registry } => {
            consolidate(&project, registry.as_deref(), catalog).and_then(|outcome| {
                serde_json::to_string_pretty(&contract(&outcome)).map_err(|error| error.to_string())
            })
        }
        MoviolaCommand::Due {
            project,
            registry,
            manual,
            tracker,
        } => writers::due(
            &project,
            registry.as_deref(),
            manual,
            tracker.as_deref(),
            catalog,
        ),
        MoviolaCommand::Collect {
            project,
            registry,
            since,
            tracker,
        } => writers::collect(
            &project,
            registry.as_deref(),
            since.as_deref(),
            tracker.as_deref(),
            catalog,
        ),
        MoviolaCommand::Record {
            what:
                RecordCommand::Milestone {
                    project,
                    registry,
                    file,
                    ts,
                },
        } => {
            writers::record_milestone(&project, registry.as_deref(), &file, ts.as_deref(), catalog)
        }
        MoviolaCommand::Record {
            what:
                RecordCommand::Direction {
                    project,
                    registry,
                    file,
                },
        } => writers::record_direction(&project, registry.as_deref(), &file, catalog),
        MoviolaCommand::Record {
            what:
                RecordCommand::Undo {
                    project,
                    registry,
                    id,
                },
        } => writers::undo(&project, registry.as_deref(), &id, catalog),
        MoviolaCommand::Commit {
            project,
            registry,
            message,
        } => writers::commit(&project, registry.as_deref(), message.as_deref(), catalog),
        MoviolaCommand::Export {
            project,
            registry,
            folder,
            from,
            to,
            direction,
            output,
        } => export::export(
            &export::Asked {
                project: &project,
                registry: registry.as_deref(),
                folder: folder.as_deref(),
                from: from.as_deref(),
                to: to.as_deref(),
                direction: direction.as_deref(),
                output: output.as_deref(),
            },
            catalog,
        ),
    };
    match outcome {
        Ok(text) => {
            println!("{text}");
            Ok(ExitCode::SUCCESS)
        }
        Err(reason) => {
            eprintln!(
                "{}",
                catalog.message_with("moviola-error", "reason", &reason)
            );
            Ok(ExitCode::from(ERROR))
        }
    }
}

/// `moviola consolidate`: the project's folder, then the store's, then the aggregates, as the prototype goes.
fn consolidate(
    project: &str,
    registry: Option<&Path>,
    catalog: &Catalog,
) -> Result<Consolidated, String> {
    let file = registry_file(registry, std::env::var_os(moviola::registry_variable()));
    let folder = project_folder_of(project, file.as_deref(), catalog)?;
    let store = store_folder(
        std::env::var_os(moviola::folder_variable()),
        state_dir(),
        catalog,
    )?;
    let now = Clock::read()?.now.with_timezone(&Utc);
    moviola::consolidate(project, &folder, &ActivityStore::new(store), now)
        .map_err(|error| error.to_string())
}

/// The registry's file: `--registry`, else the prototype's variable. An empty one is none, as in the prototype, where
/// an empty string is false.
fn registry_file(given: Option<&Path>, variable: Option<OsString>) -> Option<PathBuf> {
    given
        .filter(|file| !file.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .or_else(|| {
            variable
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        })
}

/// The folder of `project`'s dossier: from the registry's `file` when there is one, else from the tracker's registry.
fn project_folder_of(
    project: &str,
    file: Option<&Path>,
    catalog: &Catalog,
) -> Result<PathBuf, String> {
    let unknown = || catalog.message_with("moviola-unknown-project", "project", project);
    let Some(file) = file else {
        return match project_folder(project) {
            Ok(folder) if !folder.is_empty() => Ok(PathBuf::from(folder)),
            Ok(_) | Err(FolderError::Unknown(_) | FolderError::NoFolder(_)) => Err(unknown()),
            Err(error) => {
                Err(catalog.message_with("moviola-registry-tracker", "reason", &error.to_string()))
            }
        };
    };
    let unreadable = |reason: &dyn std::fmt::Display| {
        format!(
            "{}: {reason}",
            catalog.message_with(
                "moviola-registry-unreadable",
                "file",
                &file.display().to_string()
            )
        )
    };
    let text = std::fs::read_to_string(file).map_err(|error| unreadable(&error))?;
    match moviola::registry_folder(&text, project) {
        Ok(Some(folder)) => Ok(folder),
        Ok(None) => Err(unknown()),
        Err(RegistryError::NotAList) => Err(catalog.message("moviola-registry-not-a-list")),
        Err(RegistryError::NotJson(reason)) => Err(unreadable(&reason)),
        Err(error @ (RegistryError::NotAnEntry(_) | RegistryError::NotText)) => {
            Err(unreadable(&error))
        }
    }
}

/// The store's folder by the prototype's rule, from its `variable` and the `state` folder: refused inside the
/// temporary folder, and an error where the rule names none (Windows without `LOCALAPPDATA`: P4 of
/// `crates/regia-identity/PROTOTYPE_CASES.md`, where the prototype falls back to the profile's folder).
fn store_folder(
    variable: Option<OsString>,
    state: Option<PathBuf>,
    catalog: &Catalog,
) -> Result<PathBuf, String> {
    let Some(folder) = moviola::folder_rule(variable.as_deref(), state.as_deref()) else {
        return Err(catalog.message_with(
            "moviola-store-no-folder",
            "variable",
            moviola::folder_variable(),
        ));
    };
    let temporary = temporary_folder();
    if is_within(&folder, &temporary) {
        return Err(catalog.message_with(
            "moviola-store-temporary",
            "folder",
            &temporary.display().to_string(),
        ));
    }
    Ok(folder)
}

/// A task's number as a JSON number. One past what `serde_json` holds, which no writer of the regia gives, becomes the
/// nearest float rather than a failure after the aggregates are written.
fn task(number: i128) -> Value {
    Number::from_i128(number).map_or_else(|| json!(number as f64), Value::Number)
}

fn tasks(numbers: &[i128]) -> Value {
    Value::Array(numbers.iter().copied().map(task).collect())
}

/// What `consolidate` did, with the contract's keys: the prototype's, in the names the owner decided.
fn contract(outcome: &Consolidated) -> Value {
    json!({
        "project": outcome.project,
        "aggregates": outcome.aggregates,
        "recomputed": tasks(&outcome.recomputed),
        "deferred_in_progress": tasks(&outcome.deferred_in_progress),
        "report_only": tasks(&outcome.report_only),
        "without_process_fields": tasks(&outcome.without_process_fields),
        "file": outcome.file.display().to_string(),
        "pruning": {
            "removed": outcome.pruning.removed,
            "kept_unconsolidated": outcome.pruning.kept_unconsolidated,
        },
    })
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use regia_core::moviola::Pruned;
    use regia_i18n::Language;

    use super::*;
    use crate::{Cli, Commands};

    fn parse(argv: &[&str]) -> Result<MoviolaCommand, clap::Error> {
        let argv = std::iter::once(regia_identity::BIN_NAME)
            .chain(["moviola"])
            .chain(argv.iter().copied());
        Cli::try_parse_from(argv).map(|cli| match cli.command {
            Commands::Moviola { command } => command,
            _ => panic!("not the moviola"),
        })
    }

    /// The Decision's names (#491): `moviola consolidate --project <id> [--registry <file>]`. A wrong argument is the
    /// parser's error, which exits 2 as argparse's; an option given twice keeps its last value, as argparse keeps it.
    #[test]
    fn the_command_takes_the_decided_names() {
        let Ok(MoviolaCommand::Consolidate { project, registry }) =
            parse(&["consolidate", "--project", "alpha", "--registry", "r.json"])
        else {
            panic!("not consolidate");
        };
        assert_eq!(
            (project.as_str(), registry),
            ("alpha", Some(PathBuf::from("r.json")))
        );
        let Ok(MoviolaCommand::Consolidate { project, registry }) =
            parse(&["consolidate", "--project", "a", "--project", "b"])
        else {
            panic!("not consolidate");
        };
        assert_eq!((project.as_str(), registry), ("b", None));
        for wrong in [
            &["consolidate"][..],
            &["consolidate", "--project"],
            &["consolidate", "--project", "a", "--json"],
            &["consolida"],
        ] {
            let error = parse(wrong)
                .err()
                .unwrap_or_else(|| panic!("{wrong:?} parsed"));
            assert_eq!(error.exit_code(), 2, "{wrong:?}");
        }
    }

    /// The writers' provisional names (#492): `due`, `collect` and `record milestone|direction|undo`, each option given
    /// twice keeping its last value; a missing `--project` or `--file`, or an undo without its id, is the parser's exit 2.
    #[test]
    fn the_writers_take_their_provisional_names() {
        let Ok(MoviolaCommand::Due {
            project,
            manual,
            tracker,
            ..
        }) = parse(&[
            "due",
            "--project",
            "a",
            "--manual",
            "--tracker",
            "i.json",
            "--tracker",
            "j.json",
        ])
        else {
            panic!("not due");
        };
        assert_eq!(
            (project.as_str(), manual, tracker),
            ("a", true, Some(PathBuf::from("j.json")))
        );
        let Ok(MoviolaCommand::Collect { since, .. }) =
            parse(&["collect", "--project", "a", "--since", "2026-10-01"])
        else {
            panic!("not collect");
        };
        assert_eq!(since.as_deref(), Some("2026-10-01"));
        let Ok(MoviolaCommand::Record {
            what: RecordCommand::Milestone { file, ts, .. },
        }) = parse(&[
            "record",
            "milestone",
            "--project",
            "a",
            "--file",
            "-",
            "--ts",
            "2026-10-19T18:00:00Z",
        ])
        else {
            panic!("not record milestone");
        };
        assert_eq!(
            (file, ts.as_deref()),
            (PathBuf::from("-"), Some("2026-10-19T18:00:00Z"))
        );
        let Ok(MoviolaCommand::Record {
            what: RecordCommand::Undo { id, .. },
        }) = parse(&["record", "undo", "--project", "a", "01J"])
        else {
            panic!("not record undo");
        };
        assert_eq!(id, "01J");
        for wrong in [
            &["due"][..],
            &["collect", "--project"],
            &["record", "milestone", "--project", "a"],
            &["record", "direction", "--file", "d.json"],
            &["record", "undo", "--project", "a"],
            &["record"],
        ] {
            let error = parse(wrong)
                .err()
                .unwrap_or_else(|| panic!("{wrong:?} parsed"));
            assert_eq!(error.exit_code(), 2, "{wrong:?}");
        }
    }

    /// The names ratified on #223 for the prototype's `esporta`: `moviola export --project <id> [--registry <file>]
    /// [--folder <dir>] [--from <date>] [--to <date>] [--direction <id>] [--output <file>]`, each option given twice
    /// keeping its last value; without `--project`, or with the prototype's names, the parser's exit 2.
    #[test]
    fn export_takes_the_ratified_names() {
        let Ok(MoviolaCommand::Export {
            project,
            registry,
            folder,
            from,
            to,
            direction,
            output,
        }) = parse(&[
            "export",
            "--project",
            "a",
            "--folder",
            "d",
            "--from",
            "2026-10-15",
            "--to",
            "2026-10-16",
            "--to",
            "2026-10-17",
            "--direction",
            "esplo",
            "--output",
            "story.md",
        ])
        else {
            panic!("not export");
        };
        assert_eq!(
            (
                project.as_str(),
                registry,
                folder,
                from.as_deref(),
                to.as_deref(),
                direction.as_deref(),
                output
            ),
            (
                "a",
                None,
                Some(PathBuf::from("d")),
                Some("2026-10-15"),
                Some("2026-10-17"),
                Some("esplo"),
                Some(PathBuf::from("story.md"))
            )
        );
        for wrong in [
            &["export"][..],
            &["export", "--project", "a", "--dal", "2026-10-15"],
            &["export", "--project", "a", "--uscita", "x.md"],
            &["esporta", "--project", "a"],
        ] {
            let error = parse(wrong)
                .err()
                .unwrap_or_else(|| panic!("{wrong:?} parsed"));
            assert_eq!(error.exit_code(), 2, "{wrong:?}");
        }
    }

    /// `--registry`, else the variable; an empty one counts as not given, as in the prototype.
    #[test]
    fn the_registry_s_file_is_the_option_then_the_variable() {
        let variable = || Some(OsString::from("v.json"));
        assert_eq!(
            registry_file(Some(Path::new("o.json")), variable()),
            Some(PathBuf::from("o.json"))
        );
        assert_eq!(
            registry_file(Some(Path::new("")), variable()),
            Some(PathBuf::from("v.json"))
        );
        assert_eq!(
            registry_file(None, variable()),
            Some(PathBuf::from("v.json"))
        );
        assert_eq!(registry_file(None, Some(OsString::new())), None);
        assert_eq!(registry_file(Some(Path::new("")), None), None);
    }

    /// The store's folder: the variable, else the state folder's subfolder; none without either, and the temporary
    /// folder refused whichever names it. Nothing is created.
    #[test]
    fn the_store_s_folder_is_refused_in_the_temporary_folder() {
        let catalog = Catalog::new(Language::En);
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target-of-no-test")
            .join("store");
        assert_eq!(
            store_folder(Some(base.clone().into_os_string()), None, &catalog),
            Ok(base.clone())
        );
        let under = store_folder(None, Some(base.clone()), &catalog).unwrap();
        assert!(
            under.starts_with(&base) && under != base,
            "{}",
            under.display()
        );
        let none = store_folder(Some(OsString::new()), None, &catalog).unwrap_err();
        assert!(none.contains(moviola::folder_variable()), "{none}");
        let temporary = temporary_folder().join("regia-cli-moviola-store");
        for (variable, state) in [
            (Some(temporary.clone().into_os_string()), None),
            (None, Some(temporary.clone())),
        ] {
            assert!(
                store_folder(variable, state, &catalog)
                    .unwrap_err()
                    .contains("Storage Sense")
            );
        }
        assert!(!temporary.exists() && !base.exists());
    }

    /// From a registry's file: the folder of the first entry of the project, and the prototype's sentences where it has
    /// none; the tracker is never read.
    #[test]
    fn the_project_s_folder_comes_from_the_registry_s_file() {
        let catalog = Catalog::new(Language::En);
        // Files to read, thrown away at the end: the temporary folder holds no store here.
        let dir =
            std::env::temp_dir().join(format!("regia-cli-moviola-registry-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, text: &str| {
            let file = dir.join(name);
            std::fs::write(&file, text).unwrap();
            file
        };
        let entries = format!(
            "[{}]",
            serde_json::to_string(&json!({"id": "alpha", "x": 1})).unwrap()
        );
        let unknown = write("unknown.json", &entries);
        assert_eq!(
            project_folder_of("alpha", Some(&unknown), &catalog),
            Err("unknown project or with no folder: alpha".to_owned())
        );
        assert_eq!(
            project_folder_of("beta", Some(&write("empty.json", "[]")), &catalog),
            Err("unknown project or with no folder: beta".to_owned())
        );
        assert_eq!(
            project_folder_of("a", Some(&write("map.json", "{}")), &catalog),
            Err("the projects' registry must be a list".to_owned())
        );
        let broken = write("broken.json", "[");
        assert!(
            project_folder_of("a", Some(&broken), &catalog)
                .unwrap_err()
                .starts_with("the projects' registry does not read (")
        );
        let missing = dir.join("missing.json");
        let error = project_folder_of("a", Some(&missing), &catalog).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(error.contains("missing.json"), "{error}");
    }

    /// The contract's keys, with the task lists as numbers: the Decision's names, and none of the prototype's.
    #[test]
    fn the_json_has_the_decided_keys() {
        let outcome = Consolidated {
            project: "alpha".to_owned(),
            aggregates: 2,
            recomputed: vec![3],
            deferred_in_progress: vec![4],
            report_only: vec![5, 6],
            without_process_fields: vec![],
            file: PathBuf::from("dossier").join("aggregates.jsonl"),
            pruning: Pruned {
                removed: 1,
                kept_unconsolidated: 2,
            },
        };
        let value = contract(&outcome);
        let keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let mut expected = [
            "project",
            "aggregates",
            "recomputed",
            "deferred_in_progress",
            "report_only",
            "without_process_fields",
            "file",
            "pruning",
        ];
        expected.sort_unstable();
        assert_eq!(keys, expected);
        assert_eq!(
            value["pruning"],
            json!({"removed": 1, "kept_unconsolidated": 2})
        );
        assert_eq!(
            (
                &value["report_only"],
                &value["without_process_fields"],
                &value["aggregates"]
            ),
            (&json!([5, 6]), &json!([]), &json!(2))
        );
        assert_eq!(
            task(i128::from(u64::MAX) + 1),
            json!(18_446_744_073_709_551_616_f64)
        );
    }
}
