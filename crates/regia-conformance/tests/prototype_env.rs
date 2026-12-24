//! What the facade gives the prototype's process, wherever it starts it (#908/V5 and V6 of the dossier).
//!
//! - **The dossier's variable, absolute.** The binary resolves a relative `REGIA_HOME` against the caller's folder; the
//!   prototype resolves the variable it receives against the folder it starts in, the dossier's root or the caller's.
//!   The facade hands it on absolute, so both read the same folder.
//! - **No program looked up in the working folder.** On Windows the prototype's `subprocess` starts `gh` and `git` by
//!   their bare names, and Windows looks for such a name in the working folder before `PATH`, unless the process has
//!   `NoDefaultCurrentDirectoryInExePath` in its environment. The facade sets it, so a `gh.exe` in the caller's folder
//!   never runs in place of the one on `PATH`.
//!
//! The first two tests run everywhere, with the probe in place of the interpreter: it prints the folder it starts in
//! and the environment it receives. The last needs a copy of the prototype in `REGIA_HOME`, locally:
//!
//!     REGIA_HOME=<copy> cargo test -p regia-conformance --test prototype_env -- --ignored

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{
    Case, Writes, bin_dir, differences, dossier_dir, own_folders, path_with_fake_gh, place_fake,
    placed_responses, prepare_state_dir, prototype_at_fixture_now, regia_binary, responses_var,
    run_case_on_dossier, writes_log, writes_var,
};
use regia_facade::NO_WORKING_FOLDER_IN_EXE_SEARCH;
use regia_identity::{env_var, prototype_env_var};
use serde_json::Value;

/// A dossier with the prototype's entry point, which the probe never reads, under `state`.
fn dossier_in(state: &Path) -> PathBuf {
    let dossier = state.join("dossier");
    fs::create_dir_all(dossier.join("tools")).expect("the dossier");
    fs::write(
        dossier.join("tools").join("regia.py"),
        "# The probe stands in for the interpreter and never reads this file.\n",
    )
    .expect("the entry point");
    dossier
}

/// The probe, copied as the interpreter the binary is told to start.
fn probe_as_python(state: &Path) -> PathBuf {
    let suffix = std::env::consts::EXE_SUFFIX;
    let dir = state.join("probe-python");
    fs::create_dir_all(&dir).expect("the probe's folder");
    let copy = dir.join(format!("python{suffix}"));
    place_fake(&bin_dir().join(format!("probe{suffix}")), &copy);
    copy
}

/// The binary, started in `state` with the prototype forced and the probe for its interpreter, on `args`, with the
/// dossier's variable set to `home`: what the probe saw, its folder and its environment.
fn seen_by_the_prototype(state: &Path, home: &str, args: &[&str]) -> (PathBuf, Value) {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let output = own_folders(
        regia_exec::harness::launch(&regia_binary(), &args, state),
        state,
    )
    .env(&prototype_env_var("HOME"), home)
    .env(&env_var("PYTHON"), probe_as_python(state))
    .env(&env_var("ENGINE"), "python")
    .env(&env_var("LANG"), "en")
    .run()
    .expect("run regia");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{args:?}: {}{stdout}",
        String::from_utf8_lossy(&output.stderr)
    );
    let seen: Value = serde_json::from_str(&stdout).expect("the probe's JSON");
    let cwd = PathBuf::from(seen["cwd"].as_str().expect("the probe's folder"));
    (cwd, seen["env"].clone())
}

/// A variable of the probe's environment, by its name compared as Windows compares names.
fn variable<'a>(env: &'a Value, name: &str) -> Option<&'a str> {
    let wanted = |key: &str| {
        if cfg!(windows) {
            key.eq_ignore_ascii_case(name)
        } else {
            key == name
        }
    };
    env.as_object()?
        .iter()
        .find(|(key, _)| wanted(key))
        .and_then(|(_, value)| value.as_str())
}

fn same_folder(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).ok() == fs::canonicalize(b).ok()
}

/// #908/V5: a relative `REGIA_HOME` reaches the prototype absolute, resolved against the caller's folder, for a command
/// started in the dossier's root as for one started in the caller's folder; the root is the dossier the variable named.
/// Before #878 the prototype received `dossier` as it was written.
#[test]
fn a_relative_dossier_reaches_the_prototype_absolute() {
    let state = prepare_state_dir("prototype-env-relative-home");
    let dossier = dossier_in(&state);
    let absolute = std::path::absolute(&dossier).expect("the dossier in full");
    for (args, start) in [
        (&["lock", "status", "alpha"][..], &dossier),
        (&["compact-decisions", "--dry-run"][..], &state),
    ] {
        let (cwd, env) = seen_by_the_prototype(&state, "dossier", args);
        assert!(same_folder(&cwd, start), "{args:?} started in {cwd:?}");
        let home = variable(&env, &prototype_env_var("HOME")).expect("the dossier's variable");
        assert!(
            Path::new(home).is_absolute() && same_folder(Path::new(home), &absolute),
            "{args:?}: the prototype got {home:?}, not {absolute:?}"
        );
    }
}

/// #908/V6: on Windows the prototype's process has `NoDefaultCurrentDirectoryInExePath`, wherever it starts; the
/// environment of the binary does not pass it on by itself (the allow-list of `regia-exec` drops it), so before #878 the
/// prototype did not have it. Elsewhere the variable means nothing and is not set.
#[test]
fn the_prototype_never_looks_for_a_program_in_its_working_folder() {
    let state = prepare_state_dir("prototype-env-no-working-folder");
    let dossier = dossier_in(&state);
    for args in [
        &["lock", "status", "alpha"][..],
        &["compact-decisions", "--dry-run"][..],
    ] {
        let (_, env) = seen_by_the_prototype(&state, &dossier.display().to_string(), args);
        let set = variable(&env, NO_WORKING_FOLDER_IN_EXE_SEARCH);
        if cfg!(windows) {
            assert_eq!(set, Some("1"), "{args:?}");
        } else {
            assert_eq!(set, None, "{args:?}");
        }
    }
}

/// #908/V6 on the real prototype: a `gh.exe` in the caller's folder, a copy of the stand-in for `git` that answers
/// nothing (exit 124, `fake git: no answer`), does not run in place of the fake `gh` on `PATH`. The case starts the
/// prototype in the caller's folder and calls `gh` twice; the run is the recorded one, writes included. Before #878, on
/// Windows, the planted program answered both calls and the comment was never written.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn a_gh_in_the_caller_s_folder_never_runs_in_place_of_the_one_on_path() {
    let dossier = PathBuf::from(
        std::env::var_os(prototype_env_var("HOME")).expect("REGIA_HOME names the dossier"),
    );
    let case = Case::named("comment-body-file-relative");
    let suffix = std::env::consts::EXE_SUFFIX;
    let run = run_case_on_dossier("planted-gh-comment-body-file-relative", &case, |state| {
        // The planted program, in the folder the binary starts in, the caller's.
        place_fake(
            &bin_dir().join(format!("fake-git{suffix}")),
            &state.join(format!("gh{suffix}")),
        );
        let responses = match &case.spec.dossier {
            Some(_) => placed_responses(&case.responses_path(), state, &dossier_dir(state)),
            None => case.responses_path(),
        };
        vec![
            (
                prototype_env_var("HOME"),
                prototype_at_fixture_now(state, &dossier).into_os_string(),
            ),
            ("PATH".to_owned(), path_with_fake_gh()),
            (responses_var(), responses.into_os_string()),
            (writes_var(), OsString::from(writes_log(state))),
        ]
    });
    assert!(
        run.state.join(format!("gh{suffix}")).is_file(),
        "the planted gh is in the caller's folder"
    );
    assert!(
        !run.stderr.contains("fake git"),
        "the planted gh ran: {}",
        run.stderr
    );
    let diff = differences(&case, &run, Writes::Compare);
    assert!(diff.is_empty(), "{}", diff.join("\n"));
}
