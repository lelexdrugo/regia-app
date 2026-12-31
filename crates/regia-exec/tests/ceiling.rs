//! A `git` the harness starts never writes in a repo above the folder it starts in (#1000).
//!
//! Each test makes a repo of its own in the system's temporary folder, not under the build's: a test that
//! fails here must find no repo above that one. Inside it there is a folder with no `.git`, from which
//! `git` on its own would reach the repo.

// Built with the harness on, as a workspace's tests are; `-p regia-exec` alone needs `--features harness`.
#![cfg(feature = "harness")]

use std::fs;
use std::path::{Path, PathBuf};

use regia_exec::{Pin, Program, harness};

const NULL_DEVICE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// `git <args>` in `dir`, without the machine's configuration: whether it succeeded, and its stdout.
fn git(dir: &Path, args: &[&str]) -> (bool, String) {
    let pin = Pin::resolve(Program::Git).expect("git");
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let output = harness::program(&pin, &args, dir)
        .env("GIT_CONFIG_GLOBAL", NULL_DEVICE)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .run()
        .expect("git runs");
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (output.status.success(), stdout)
}

/// [`git`], which has to succeed.
fn done(dir: &Path, args: &[&str]) -> String {
    let (succeeded, stdout) = git(dir, args);
    assert!(succeeded, "git {args:?} in {}", dir.display());
    stdout
}

/// A repo with one commit, and a folder in it that is no repo: both, the folder last.
fn repo_with_a_folder(label: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("git-ceiling-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let outer = root.join("outer");
    let inner = outer.join("inner");
    fs::create_dir_all(&inner).expect("the folders");
    done(&outer, &["init", "-q", "-b", "main"]);
    assert!(outer.join(".git").join("config").is_file(), "no outer repo");
    for (key, value) in [
        ("user.name", "Outer"),
        ("user.email", "outer@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        done(&outer, &["config", key, value]);
    }
    done(&outer, &["commit", "-q", "--allow-empty", "-m", "first"]);
    // Without the ceiling, `git` does reach the outer repo from the folder: what follows is not refused for
    // another reason. An empty value is no ceiling, and this only reads.
    let pin = Pin::resolve(Program::Git).expect("git");
    let climbing = ["rev-parse", "--git-dir"].map(str::to_owned);
    let output = harness::program(&pin, &climbing, &inner)
        .env("GIT_CEILING_DIRECTORIES", "")
        .run()
        .expect("git runs");
    assert!(output.status.success(), "git does not climb from here");
    (outer, inner)
}

fn config(repo: &Path) -> Vec<u8> {
    fs::read(repo.join(".git").join("config")).expect("the repo's configuration")
}

#[test]
fn an_identity_written_from_a_folder_with_no_repo_fails_and_changes_nothing() {
    let (outer, inner) = repo_with_a_folder("config");
    let before = config(&outer);
    for (key, value) in [
        ("user.name", "Fixture"),
        ("user.email", "fixture@example.invalid"),
    ] {
        let (succeeded, _) = git(&inner, &["config", key, value]);
        assert!(!succeeded, "git config {key} found a repo");
    }
    assert_eq!(config(&outer), before);
    let _ = fs::remove_dir_all(outer.parent().expect("the root"));
}

#[test]
fn an_add_from_a_folder_with_no_repo_fails_and_stages_nothing() {
    let (outer, inner) = repo_with_a_folder("add");
    fs::write(inner.join("note.txt"), "a note\n").expect("a file");

    let (added, _) = git(&inner, &["add", "--", "note.txt"]);
    assert!(!added, "git add found a repo");
    assert_eq!(done(&outer, &["diff", "--cached", "--name-only"]), "");
    let _ = fs::remove_dir_all(outer.parent().expect("the root"));
}

#[test]
fn a_commit_from_a_folder_with_no_repo_fails_and_makes_none() {
    let (outer, inner) = repo_with_a_folder("commit");
    let head = done(&outer, &["rev-parse", "HEAD"]);

    // `--allow-empty`, so that a commit that reaches the repo succeeds with nothing staged.
    let (committed, _) = git(&inner, &["commit", "-q", "--allow-empty", "-m", "second"]);
    assert!(!committed, "git commit found a repo");
    assert_eq!(done(&outer, &["rev-parse", "HEAD"]), head);
    let _ = fs::remove_dir_all(outer.parent().expect("the root"));
}
