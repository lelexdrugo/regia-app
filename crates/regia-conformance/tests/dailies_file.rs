//! Whether the dailies' configuration file is committed in the regia's home (`regia_runtime::dailies::file_state_in`),
//! as the settings' area of the dailies says it: real repos made by the test's own git, under `target/`.
//!
//! - A repo whose `config/controller.json` changed after its commit: uncommitted, the one case the area has a line for.
//! - The same repo with the file committed: clean.
//! - A file never committed: uncommitted too.
//! - A folder with no repo of its own, though it sits inside this worktree's repo: no repo, no error, git not started.
//! - A git the check would refuse is not started: nothing is said.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use regia_conformance::bin_dir;
use regia_exec::{Pin, Program};
use regia_runtime::dailies::{FileState, config_name, file_state_in};

#[cfg(windows)]
const NULL_DEVICE: &str = "NUL";
#[cfg(not(windows))]
const NULL_DEVICE: &str = "/dev/null";

const LIMIT: Duration = Duration::from_secs(30);

/// The test's own git, through regia-exec's harness, with no configuration but the repo's.
fn git(dir: &Path, args: &[&str]) {
    let pin = Pin::resolve(Program::Git).expect("git");
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let out = regia_exec::harness::program(&pin, &args, dir)
        .env("GIT_CONFIG_GLOBAL", NULL_DEVICE)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .run()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A home with the configuration's file, emptied first; a repo of its own when `repo`, with the file committed.
fn home(label: &str, repo: bool) -> PathBuf {
    let dir = bin_dir().join("dailies-file").join(label);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("config")).unwrap();
    fs::write(dir.join("config").join("controller.json"), "{\"v\": 1}\n").unwrap();
    if repo {
        git(&dir, &["init", "-q"]);
        git(&dir, &["add", "--", "config/controller.json"]);
        git(
            &dir,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-q",
                "-m",
                "the configuration",
            ],
        );
    }
    dir
}

fn state(home: &Path) -> FileState {
    file_state_in(home, Pin::resolve(Program::Git), None, LIMIT)
}

#[test]
fn only_a_changed_file_is_uncommitted_and_no_repo_is_no_error() {
    let changed = home("changed", true);
    assert_eq!(
        config_name(&changed).as_deref(),
        Some("config/controller.json")
    );
    assert_eq!(state(&changed), FileState::Clean, "committed as it is");
    fs::write(
        changed.join("config").join("controller.json"),
        "{\"v\": 1, \"saved\": \"by the app\"}\n",
    )
    .unwrap();
    assert_eq!(state(&changed), FileState::Uncommitted);

    let clean = home("clean", true);
    assert_eq!(state(&clean), FileState::Clean);

    let plain = home("plain", false);
    assert!(
        plain
            .ancestors()
            .skip(1)
            .any(|dir| dir.join(".git").exists()),
        "the folder sits inside a repo, which is not its own"
    );
    assert_eq!(state(&plain), FileState::NoRepo);
    // No repo is decided before any git: one that does not exist changes nothing.
    assert_eq!(
        file_state_in(
            &plain,
            Pin::at(Program::Git, &plain.join("no-git.exe")),
            None,
            LIMIT
        ),
        FileState::NoRepo
    );
}

#[test]
fn a_file_never_committed_is_uncommitted() {
    let dir = home("never", true);
    fs::write(dir.join("config").join("other.json"), "{}\n").unwrap();
    git(
        &dir,
        &["rm", "-q", "--cached", "--", "config/controller.json"],
    );
    assert_eq!(state(&dir), FileState::Uncommitted);
}

#[test]
fn a_git_the_check_would_refuse_is_not_started() {
    let dir = home("refused", true);
    fs::write(dir.join("config").join("controller.json"), "{}\n").unwrap();
    let git = Pin::resolve(Program::Git).expect("git");
    assert_eq!(
        file_state_in(&dir, Ok(git), Some(&[]), LIMIT),
        FileState::Unknown
    );
    assert_eq!(
        file_state_in(
            &dir,
            Pin::at(Program::Git, &dir.join("no-git.exe")),
            None,
            LIMIT
        ),
        FileState::Unknown,
        "a git that does not start says nothing"
    );
}
