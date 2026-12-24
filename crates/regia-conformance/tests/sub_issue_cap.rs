//! #920: the cap of sub-issues in the three writes that give an issue a parent (`task new`, `task parent`, `task move`),
//! against the prototype's recordings.
//!
//! - **The cases** (Acceptance 1): a parent with 89, 90, 99 and 100 sub-issues before the write, and a parent the issue
//!   has already, which is not counted. Natively, each gives the prototype's exit code, its text, its writes and its
//!   calls to `gh`, reads included; and stderr warns, stays silent or refuses where the prototype's does, with the same
//!   parent and the same count. The words that follow the count are the binary's: they name the command that frees
//!   room only when it runs on the machine, which these runs, without the prototype, do not.
//! - **The way out** (Acceptance 2): with the dossier's variable naming a dossier with the prototype's entry point and
//!   an interpreter for it, the warning and the refusal name `task archive-children`; without the variable, with a
//!   dossier that has no entry point, or with an interpreter that does not exist, they say that the closed sub-issues
//!   count too, and name no command. The engine is forced on the binary, since the routing table sends the writes to
//!   the prototype when there is one: the variable is for checks, and plays no part in the words.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{Case, CliRun, Recorded, bin_dir, lf, run_case_on_dossier};
use regia_identity::{BIN_NAME, env_var, prototype_env_var};

/// The cases of the cap, with the parent each counts and its count; `None` for the parent the issue has already.
const CASES: [(&str, u64, Option<u64>); 14] = [
    ("new-parent-89", 1, Some(89)),
    ("new-parent-90", 1, Some(90)),
    ("new-parent-99", 1, Some(99)),
    ("new-parent-full", 5, Some(100)),
    ("parent-cap-89", 5, Some(89)),
    ("parent-cap-90", 5, Some(90)),
    ("parent-cap-99", 5, Some(99)),
    ("parent-cap-100", 5, Some(100)),
    ("parent-already-near-cap", 5, None),
    ("move-cap-89", 2, Some(89)),
    ("move-cap-90", 2, Some(90)),
    ("move-cap-99", 2, Some(99)),
    ("move-cap-100", 2, Some(100)),
    ("move-same-parent-near-cap", 5, None),
];

/// The binary on `case`, natively, in the prototype's language, with `extra` in its environment.
fn native(
    label: &str,
    case: &Case,
    extra: impl FnOnce(&Path) -> Vec<(String, OsString)>,
) -> CliRun {
    run_case_on_dossier(label, case, |state| {
        let mut env = vec![(env_var("LANG"), "it".into())];
        env.extend(extra(state));
        env
    })
}

/// The calls the fake `gh` answered in a run, reads included, without the product's own: the walk of the cursors
/// before a read of the list (#572), and the read of the repo's labels before a write that names a base label.
fn product_calls(run: &CliRun) -> Vec<String> {
    let log = fs::read_to_string(run.state.join("fake-gh").join("calls.log")).unwrap_or_default();
    log.lines()
        .filter(|call| {
            !call.contains("-walk ")
                && !(call.starts_with("api GET repos/") && call.contains("/labels?"))
        })
        .map(str::to_owned)
        .collect()
}

/// The start of the prototype's warning, up to the words on the way out: `avviso: #5 ha 90 sotto-issue su 100 (il
/// tetto di GitHub): `.
fn warning_head(parent: u64, count: u64) -> String {
    format!("avviso: #{parent} ha {count} sotto-issue su 100 (il tetto di GitHub): ")
}

/// The start of the binary's refusal at the cap, which is not in the catalog.
fn refusal_head(parent: u64, count: u64) -> String {
    format!("#{parent} has {count} sub-issues already, GitHub's cap (100): ")
}

/// Every way the native run on `case` differs from what the prototype did.
fn differences(case: &Case, parent: u64, count: Option<u64>, run: &CliRun) -> Vec<String> {
    let mut out = Vec::new();
    if run.exit != Some(i32::from(case.spec.exit)) {
        out.push(format!(
            "exit: rust {:?}, python {}",
            run.exit, case.spec.exit
        ));
    }
    let stdout = lf(&String::from_utf8_lossy(&run.stdout));
    match case.recorded() {
        Recorded::Text(python) if stdout != python => {
            out.push(format!("stdout: rust {stdout:?}, python {python:?}"));
        }
        Recorded::Text(_) => {}
        Recorded::Json(_) => out.push("stdout: a case of the cap prints text".into()),
    }
    if run.writes != case.writes() {
        out.push(format!(
            "writes: rust {:?}, python {:?}",
            run.writes,
            case.writes()
        ));
    }
    if let Some(python) = case.gh_calls() {
        let rust = product_calls(run);
        if rust != python {
            out.push(format!("gh calls: rust {rust:?}, python {python:?}"));
        }
    }
    let python_stderr = case.recorded_stderr();
    let warned = |stderr: &str, head: &str| stderr.lines().any(|line| line.starts_with(head));
    match count {
        // Not counted: no warning on either side.
        None => {
            if python_stderr.contains("sotto-issue") || run.stderr.contains("sub-issue") {
                out.push(format!(
                    "stderr: a parent not counted, rust {:?}, python {python_stderr:?}",
                    run.stderr
                ));
            }
        }
        Some(count) => {
            let head = warning_head(parent, count);
            let python_warns = warned(&python_stderr, &head);
            if warned(&run.stderr, &head) != python_warns {
                out.push(format!(
                    "stderr: the warning, rust {:?}, python {python_stderr:?}",
                    run.stderr
                ));
            }
            let python_refuses = python_stderr.contains(&format!("#{parent} ha già {count}"));
            if run.stderr.contains(&refusal_head(parent, count)) != python_refuses {
                out.push(format!(
                    "stderr: the refusal, rust {:?}, python {python_stderr:?}",
                    run.stderr
                ));
            }
            if (python_warns || python_refuses) && run.stderr.contains("archive-children") {
                out.push(format!(
                    "stderr: names a command that does not run here: {:?}",
                    run.stderr
                ));
            }
        }
    }
    out
}

/// Acceptance 1: each case of the cap, natively, warns, stays silent or refuses as the prototype does, with its exit
/// code, its text, its writes and its calls.
#[test]
fn each_write_warns_stays_silent_or_refuses_as_the_prototype_does() {
    let mut warned = 0;
    for (name, parent, count) in CASES {
        let case = Case::named(name);
        let run = native(&format!("cap-{name}"), &case, |_| Vec::new());
        let diff = differences(&case, parent, count, &run);
        assert!(diff.is_empty(), "case {name}:\n{}", diff.join("\n"));
        warned += usize::from(
            run.stderr
                .contains(&warning_head(parent, count.unwrap_or(0))),
        );
    }
    // 90 and 99 for each of the three commands.
    assert_eq!(warned, 6, "the warnings");
}

/// A dossier under `state`, with the prototype's entry point if `entry_point`, which nothing reads.
fn dossier_in(state: &Path, entry_point: bool) -> PathBuf {
    let dossier = state.join("dossier");
    fs::create_dir_all(dossier.join("tools")).expect("the dossier");
    if entry_point {
        fs::write(
            dossier.join("tools").join("regia.py"),
            "# Never started: the command runs on the binary.\n",
        )
        .expect("the entry point");
    }
    dossier
}

/// An interpreter that exists: the probe, which nothing starts.
fn some_interpreter() -> OsString {
    bin_dir()
        .join(format!("probe{}", std::env::consts::EXE_SUFFIX))
        .into_os_string()
}

/// The machine, as the four runs of Acceptance 2 shape it.
#[derive(Debug, Clone, Copy)]
enum Machine {
    NoDossier,
    Prototype,
    DossierWithoutEntryPoint,
    NoInterpreter,
}

impl Machine {
    fn env(self, state: &Path) -> Vec<(String, OsString)> {
        let forced = (env_var("ENGINE"), OsString::from("rust"));
        let home = |entry_point| {
            (
                prototype_env_var("HOME"),
                dossier_in(state, entry_point).into_os_string(),
            )
        };
        match self {
            Machine::NoDossier => Vec::new(),
            Machine::Prototype => vec![forced, home(true), (env_var("PYTHON"), some_interpreter())],
            Machine::DossierWithoutEntryPoint => {
                vec![forced, home(false), (env_var("PYTHON"), some_interpreter())]
            }
            Machine::NoInterpreter => vec![
                forced,
                home(true),
                (
                    env_var("PYTHON"),
                    state.join("no-such-python").into_os_string(),
                ),
            ],
        }
    }
}

/// Acceptance 2: the warning and the refusal name `task archive-children` only on a machine where it runs, and else
/// say that the closed sub-issues count too. The words around the count, and the writes, stay the same.
#[test]
fn the_way_out_is_named_only_where_it_runs() {
    let command = format!("`{BIN_NAME} task archive-children --parent 5`");
    for machine in [
        Machine::NoDossier,
        Machine::Prototype,
        Machine::DossierWithoutEntryPoint,
        Machine::NoInterpreter,
    ] {
        let runs = matches!(machine, Machine::Prototype);
        for (name, count) in [("parent-cap-90", 90), ("parent-cap-100", 100)] {
            let case = Case::named(name);
            let run = native(&format!("cap-way-out-{name}-{machine:?}"), &case, |state| {
                machine.env(state)
            });
            let diff = differences(&case, 5, Some(count), &run)
                .into_iter()
                .filter(|line| !line.contains("does not run here"))
                .collect::<Vec<_>>();
            assert!(
                diff.is_empty(),
                "{name} on {machine:?}:\n{}",
                diff.join("\n")
            );
            let line = run
                .stderr
                .lines()
                .find(|line| line.contains("#5 ha 90") || line.contains("#5 has 100"))
                .unwrap_or_else(|| panic!("{name} on {machine:?}: {:?}", run.stderr));
            if runs {
                assert!(line.ends_with(&command), "{name} on {machine:?}: {line}");
            } else {
                assert!(
                    !line.contains("archive-children"),
                    "{name} on {machine:?}: {line}"
                );
                let closed = if count == 100 {
                    "the closed ones count too, so choose another parent"
                } else {
                    "contano anche le chiuse: scegli presto un altro padre"
                };
                assert!(line.contains(closed), "{name} on {machine:?}: {line}");
            }
        }
    }
}
