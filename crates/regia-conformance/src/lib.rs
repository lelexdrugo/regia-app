//! The conformance harness (ADR 0001, "Conformance").
//!
//! A fixture case holds what the tracker answered (`responses.json`) and what the Python prototype
//! printed for it (`python.it.json`, or `python.it.txt` for a command that prints text), recorded
//! locally because CI cannot read the private dossier. It also holds the exit code both sides must
//! end with, the rows of the state database before the run, and the writes the prototype made to the
//! tracker, in order (`calls.json`). A case can also name a dossier, a repo the run commits to, and
//! hold what the repo looked like after (`dossier.json`). Every case is recorded and checked at one
//! instant, [`FIXTURE_NOW`]. Cases live in families, one folder of `fixtures/` per group of commands,
//! so slices that add cases do not edit the same folder.
//!
//! A case of a ported command runs the real `regia` binary against the same responses through a fake
//! `gh`, passes the recorded Python output through the facade table, and diffs the two. A case of a
//! command that goes through the facade runs the binary too, on a stand-in interpreter that checks
//! the argv the table built and replays what the prototype printed: that proves the translation, the
//! exit code and the text in CI, with no Python. Its writes are proven where the prototype is, by a
//! local test that runs the binary on the real prototype (`tests/facade.rs`).
//!
//! The two sides reach the fake `gh` differently. The prototype looks `gh` up on `PATH`, so for it the
//! fake goes first there. The product starts only an absolute path (threat model T06), so it gets a
//! copy of the fake named by `REGIA_GH`, which reads its fixture from a file beside it: the product
//! does not pass the fixture's variables to `gh`, and should not.

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use regia_exec::harness::Running;
use regia_exec::{Launch, Program};
use regia_facade::{FacadeError, SCRIPT, Table, reads_the_callers_folder};
use regia_identity::{config_dir_var, env_var, prototype_env_var};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub mod in_threads;
pub mod recording;
pub mod schema;

/// Read by the fake `gh`: the responses file to answer from.
pub fn responses_var() -> String {
    env_var("FAKE_GH_RESPONSES")
}

/// Read by the fake `gh`: where to log each call, to prove it was the one that answered.
pub fn log_var() -> String {
    env_var("FAKE_GH_LOG")
}

/// Read by the fake `gh`: where to append each write to the tracker, one JSON line per call.
pub fn writes_var() -> String {
    env_var("FAKE_GH_WRITES")
}

/// Beside a copy of the fake `gh`: `{"responses": …, "log": …, "writes": …}`, read when the variables
/// are unset.
pub const FAKE_GH_SIDECAR: &str = "fixture.json";

/// Beside a copy of the fake interpreter: the argv it expects and what it replays.
pub const FAKE_PYTHON_SIDECAR: &str = "replay.json";

/// The fake interpreter's exit code when it is started with an argv the case does not expect.
pub const FAKE_PYTHON_WRONG_ARGV: u8 = 99;
/// What it exits with when it was started in another folder than the one the case expects (#701).
pub const FAKE_PYTHON_WRONG_CWD: u8 = 98;

/// The day every fixture is recorded and checked on, so due dates mean the same on both sides: the
/// prototype gets it through `oracle/fixed_now.py`, the product through `REGIA_TODAY`.
pub const FIXTURE_TODAY: &str = "2026-01-10";

/// The instant every fixture is recorded and checked at, on [`FIXTURE_TODAY`], so a lock taken now
/// expires at the same time on both sides: the prototype gets it through `oracle/fixed_now.py`, the
/// product through `REGIA_NOW`. Local time is UTC on both.
pub const FIXTURE_NOW: &str = "2026-01-10T09:00:00Z";

/// What the prototype reads to sign and attribute a session (`CLAUDE_CODE_SESSION_ID` and the others
/// the allow-list of the Python passes), and the role of `REGIA_RUOLO`: a fixture run sees none of the
/// machine's, unless its case names one in `env`.
pub const SESSION_VARIABLES: [&str; 3] = [
    "CLAUDE_CODE_SESSION_ID",
    "ORCA_AGENT_SESSION_ID",
    "CODEX_THREAD_ID",
];

/// Folders of `fixtures/` whose cases drive something other than the CLI: the controller's oracle, and
/// the precheck's, whose cases are in `fixtures/precheck/events/` and run the `precheck` binary.
const NOT_CLI: [&str; 2] = ["controller", "precheck"];

/// The prototype's driver that runs it at [`FIXTURE_NOW`].
pub fn fixed_now_driver() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("oracle")
        .join("fixed_now.py")
}

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("workspace root")
}

pub fn fixtures_root() -> PathBuf {
    workspace_root().join("fixtures")
}

/// The family of the brief, which holds the synthetic `tracker.json` every run gets.
pub fn fixtures_dir() -> PathBuf {
    fixtures_root().join("brief")
}

/// The folder with the workspace's binaries, found from the running test or tool.
pub fn bin_dir() -> PathBuf {
    let exe = env::current_exe().expect("current executable");
    let wanted = format!("{}{}", regia_identity::BIN_NAME, env::consts::EXE_SUFFIX);
    exe.ancestors()
        .skip(1)
        // Cargo can leave a copy in `deps`, where the other binaries are not.
        .find(|dir| {
            dir.file_name().is_some_and(|name| name != "deps") && dir.join(&wanted).is_file()
        })
        .unwrap_or_else(|| {
            panic!(
                "{wanted} not found above {}: run `cargo build -p regia-cli` first",
                exe.display()
            )
        })
        .to_path_buf()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseSpec {
    #[serde(default, rename = "_note")]
    pub note: Option<String>,
    /// The name of a file in the family's `scenarios/`: the tracker the fake `gh` answers from.
    #[serde(default)]
    pub scenario: Option<String>,
    /// The English command line, without the binary.
    pub args: Vec<String>,
    /// The exit code both sides end with.
    #[serde(default)]
    pub exit: u8,
    /// For a command that goes through the facade, the prototype's argv, written by hand: the table
    /// must build exactly this, and the stand-in interpreter refuses anything else.
    #[serde(default)]
    pub python: Option<Vec<String>>,
    /// Rows of the state database before the run.
    #[serde(default)]
    pub state: Vec<StateRow>,
    /// The rows of the state database after the run are part of the case: `record` stores them in
    /// `state.json`, and a native run must leave the same.
    #[serde(default)]
    pub state_after: bool,
    /// Another process holds a write transaction on the state database while the command runs, on both
    /// sides: the command meets a database in use ([`hold_database`]).
    #[serde(default)]
    pub database_held: bool,
    /// Session variables the run sees, on both sides: only those of [`SESSION_VARIABLES`].
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// The project's dossier before the run, which the arguments name as [`DOSSIER_PLACEHOLDER`].
    #[serde(default)]
    pub dossier: Option<DossierSpec>,
    /// The two sides fail in their own words: only the class is compared, the exit code and, where the
    /// output holds one, the outcome of the dossier, not the text of an error (#571/V8).
    #[serde(default)]
    pub same_class_only: bool,
    /// Answers of the fake `gh` the scenario does not give, by key of its responses (`cli`,
    /// `mutations`), merged over those `record` builds: the URL a comment gets, for one.
    #[serde(default)]
    pub gh: serde_json::Map<String, Value>,
    /// Files of the case's dossier, by their path in it, whose bytes after the run are part of the case: `record`
    /// stores them in `written.json`, and a native run must leave the same (the `tracker.json` of `init derive`).
    #[serde(default)]
    pub written: Vec<String>,
    /// Keys of the synthetic `tracker.json` the case's state folder gets, over those of the brief's family: the
    /// configured project field of the checks (#448).
    #[serde(default)]
    pub tracker: serde_json::Map<String, Value>,
    /// Files of the case's state folder, by their path in it, written before the run: what the controller left
    /// there, which the brief reads (#450).
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// The text of the state folder's `tracker.json` after the run is part of the case: `record` stores it in
    /// `tracker_after.json`, as a JSON string, and a native run must leave the same bytes (the ids that the mirror of
    /// the project label writes back, #454).
    #[serde(default)]
    pub tracker_after: bool,
    /// The calls to `gh` of the run, reads included, in order, are part of the case: `record` stores the fake's log of
    /// them in `gh_calls.json`, and a native run must make the same, its own walk of the cursors aside (#454).
    #[serde(default)]
    pub gh_calls: bool,
}

/// A case's dossier: a folder of files, by default a git repo whose `files` are committed and pushed to
/// a bare remote, its upstream, and whose `changes` are written after, not committed. The other fields
/// shape the repo in between, in the order they are listed here, each commit with its own files: the
/// paths of the dossier that one checkpoint cannot reach from a clean repo (#442/V4).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DossierSpec {
    #[serde(default = "yes")]
    pub git: bool,
    #[serde(default = "yes")]
    pub remote: bool,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// Commits another clone pushed to the remote, which the dossier has not fetched.
    #[serde(default)]
    pub remote_commits: Vec<BTreeMap<String, String>>,
    /// Branches besides `main`, each with a commit of its files, never pushed.
    #[serde(default)]
    pub branches: BTreeMap<String, BTreeMap<String, String>>,
    /// Commits made here and never pushed: a push that failed, or another session's work.
    #[serde(default)]
    pub local_commits: Vec<BTreeMap<String, String>>,
    /// `false`: `main` keeps its remote and loses its upstream.
    #[serde(default = "yes")]
    pub upstream: bool,
    /// The URL `origin` gets: a relative one that leads nowhere breaks every fetch and push, and names
    /// no path of the machine in what git says.
    #[serde(default)]
    pub origin_url: Option<String>,
    /// Hooks, by name, in the folder the harness gives the repo for them.
    #[serde(default)]
    pub hooks: BTreeMap<String, String>,
    /// Files someone else staged and did not commit.
    #[serde(default)]
    pub staged: BTreeMap<String, String>,
    /// HEAD detached at the commit of `main`.
    #[serde(default)]
    pub detached: bool,
    /// A stand-in where git should be, on both sides (#571/V8).
    #[serde(default)]
    pub git_double: Option<GitDouble>,
    #[serde(default)]
    pub changes: BTreeMap<String, String>,
}

fn yes() -> bool {
    true
}

/// What stands where git should be, for the paths a real git cannot be made to take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GitDouble {
    /// A git that answers every call with the exit code 124, as the prototype's deadline gives.
    Timeout,
    /// No git where the run looks for it.
    Missing,
}

/// The variables that put `double` in place of git for a run: `REGIA_GIT` for the product, which starts
/// only an absolute path, and `PATH` for the prototype, which looks git up there. For [`GitDouble::Missing`]
/// `REGIA_GIT` names a file that is not there and `PATH` keeps the fake `gh` and the interpreter, and no git.
pub fn git_double_env(state: &Path, double: GitDouble) -> Vec<(String, OsString)> {
    let dir = state.join("fake-git");
    let git = dir.join(format!("git{}", env::consts::EXE_SUFFIX));
    let mut paths = vec![fake_gh_dir()];
    match double {
        GitDouble::Timeout => {
            fs::create_dir_all(&dir).expect("fake git folder");
            let source = bin_dir().join(format!("fake-git{}", env::consts::EXE_SUFFIX));
            place_fake(&source, &git);
            paths.insert(0, dir);
            paths.extend(env::var_os("PATH").iter().flat_map(env::split_paths));
        }
        GitDouble::Missing => {
            let interpreter = regia_exec::Pin::resolve(Program::Python).ok();
            paths.extend(interpreter.and_then(|pin| pin.path().parent().map(Path::to_path_buf)));
        }
    }
    vec![
        (Program::Git.env_name(), git.into()),
        ("PATH".to_owned(), env::join_paths(paths).expect("PATH")),
    ]
}

/// Where a case's arguments, the prototype's argv and what it printed name the dossier's folder,
/// which differs from run to run and from machine to machine. The one normalization of output besides
/// line breaks, declared: a recorded file never holds a path of the machine.
pub const DOSSIER_PLACEHOLDER: &str = "{dossier}";

/// When a case's dossier was committed, a day before [`FIXTURE_NOW`], in seconds since the epoch: its
/// commit has the same id on every run.
const DOSSIER_COMMIT_EPOCH: u64 = 1_767_949_200;

/// The modification time of the files of a case's dossier, an hour before [`FIXTURE_NOW`]: the
/// prototype stores a report's in the `events` cursor.
const DOSSIER_FILE_EPOCH: u64 = 1_768_032_000;

/// The modification time of its changes, half an hour later: with the time of the commit, a change of
/// the same size would look unchanged to `git status`.
const DOSSIER_CHANGE_EPOCH: u64 = 1_768_033_800;

/// The folder of the dossier of a case run in `state`.
pub fn dossier_dir(state: &Path) -> PathBuf {
    state.join("project-dossier")
}

fn remote_dir(state: &Path) -> PathBuf {
    state.join("dossier-remote.git")
}

fn git(dir: &Path, args: &[&str]) -> String {
    let pin = regia_exec::Pin::resolve(Program::Git).expect("git");
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let date = format!("@{DOSSIER_COMMIT_EPOCH} +0000");
    let output = regia_exec::harness::program(&pin, &args, dir)
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .run()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn write_files(dir: &Path, files: &BTreeMap<String, String>, epoch: u64) {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(epoch);
    for (name, text) in files {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().expect("a file's folder")).expect("the file's folder");
        fs::write(&path, text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let file = fs::File::options()
            .write(true)
            .open(&path)
            .expect("the file, to date it");
        file.set_modified(time)
            .expect("the file's modification time");
    }
}

/// The identity, signing, hooks and line breaks of a repo of the harness: its own, never the machine's.
fn configure_repo(dir: &Path, name: &str) {
    let email = format!("{}@example.invalid", name.to_lowercase());
    for (key, value) in [
        ("user.name", name),
        ("user.email", email.as_str()),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
        ("core.hooksPath", ".git/no-hooks"),
    ] {
        git(dir, &["config", key, value]);
    }
}

/// `files` written and committed in `dir` with `message`, and nothing else.
fn commit_files(dir: &Path, files: &BTreeMap<String, String>, message: &str) {
    write_files(dir, files, DOSSIER_FILE_EPOCH);
    let mut args = vec!["add", "--"];
    args.extend(files.keys().map(String::as_str));
    git(dir, &args);
    git(dir, &["commit", "-q", "-m", message]);
}

/// The dossier of `spec` in `state`: its files, and with `git` a repo with the harness's own identity
/// and no signing, hooks or line-break conversion of the machine, its upstream a bare repo beside it,
/// then shaped as `spec` says. Every commit has the same date, so it has the same id on every run.
pub fn prepare_dossier(state: &Path, spec: &DossierSpec) -> PathBuf {
    let dir = dossier_dir(state);
    fs::create_dir_all(&dir).expect("the dossier");
    write_files(&dir, &spec.files, DOSSIER_FILE_EPOCH);
    if spec.git {
        git(&dir, &["init", "-q", "-b", "main"]);
        configure_repo(&dir, "Fixture");
        git(&dir, &["add", "--all"]);
        git(
            &dir,
            &["commit", "-q", "-m", "fixture: the dossier before the run"],
        );
        let remote = remote_dir(state).display().to_string();
        if spec.remote {
            git(state, &["init", "-q", "--bare", "-b", "main", &remote]);
            git(&dir, &["remote", "add", "origin", &remote]);
            git(&dir, &["push", "-q", "-u", "origin", "main"]);
        }
        if !spec.remote_commits.is_empty() {
            let other = state.join("dossier-other-clone");
            // Checked out with no line-break conversion of the machine, or its files would look changed.
            git(
                state,
                &[
                    "clone",
                    "-q",
                    "--config=core.autocrlf=false",
                    &remote,
                    &other.display().to_string(),
                ],
            );
            configure_repo(&other, "Other");
            for files in &spec.remote_commits {
                commit_files(&other, files, "fixture: another clone's commit");
            }
            git(&other, &["push", "-q", "origin", "main"]);
        }
        for (branch, files) in &spec.branches {
            git(&dir, &["checkout", "-q", "-b", branch]);
            commit_files(&dir, files, "fixture: a commit on another branch");
            git(&dir, &["checkout", "-q", "main"]);
        }
        for files in &spec.local_commits {
            commit_files(&dir, files, "fixture: a commit not pushed");
        }
        if !spec.upstream {
            git(&dir, &["branch", "--unset-upstream"]);
        }
        if let Some(url) = &spec.origin_url {
            git(&dir, &["remote", "set-url", "origin", url]);
        }
        for (name, text) in &spec.hooks {
            let hook = dir.join(".git").join("no-hooks").join(name);
            write_files(
                &dir,
                &BTreeMap::from([(format!(".git/no-hooks/{name}"), text.clone())]),
                DOSSIER_FILE_EPOCH,
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))
                    .expect("the hook runs");
            }
            assert!(hook.is_file(), "the hook {name}");
        }
        if !spec.staged.is_empty() {
            write_files(&dir, &spec.staged, DOSSIER_FILE_EPOCH);
            let mut args = vec!["add", "--"];
            args.extend(spec.staged.keys().map(String::as_str));
            git(&dir, &args);
        }
        if spec.detached {
            git(&dir, &["checkout", "-q", "--detach"]);
        }
    }
    write_files(&dir, &spec.changes, DOSSIER_CHANGE_EPOCH);
    dir
}

/// The dossier's repo after a run: the commits of `main` and of its remote, newest first, and what is
/// left uncommitted; for a repo with no remote before the run, the `origin` the run gave it, if any;
/// for a repo with other branches, the refs of the remote, which a push must leave alone. `None` for a
/// dossier that is not a repo.
pub fn dossier_after(state: &Path, spec: &DossierSpec) -> Option<Value> {
    let lines = |dir: &Path, args: &[&str]| -> Vec<String> {
        git(dir, args).lines().map(str::to_owned).collect()
    };
    spec.git.then(|| {
        let dir = dossier_dir(state);
        let mut after = json!({
            "log": lines(&dir, &["log", "--format=%H %s", "main"]),
            "remote": spec.remote.then(|| lines(&remote_dir(state), &["log", "--format=%H %s", "main"])),
            "status": lines(&dir, &["status", "--porcelain=v1", "--untracked-files=all"]),
        });
        if !spec.remote && lines(&dir, &["remote"]).iter().any(|name| name == "origin") {
            after["origin"] = json!(git(&dir, &["remote", "get-url", "origin"]).trim());
        }
        if spec.remote && !spec.branches.is_empty() {
            after["remote_refs"] = json!(lines(&remote_dir(state), &["for-each-ref", "--format=%(refname)"]));
        }
        after
    })
}

/// The files `paths` of `dossier` after a run: each one's text, kept whole inside a JSON string so that no checkout
/// changes its line breaks, or null for one that is not there.
pub fn written_files(dossier: &Path, paths: &[String]) -> Value {
    let text = |path: &String| match fs::read(dossier.join(path)) {
        Ok(bytes) => Value::String(
            String::from_utf8(bytes).unwrap_or_else(|_| panic!("{path} is not UTF-8")),
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Value::Null,
        Err(error) => panic!("{path}: {error}"),
    };
    Value::Object(
        paths
            .iter()
            .map(|path| (path.clone(), text(path)))
            .collect(),
    )
}

/// `args` with the dossier's folder in place of [`DOSSIER_PLACEHOLDER`].
pub fn place_args(args: &[String], dossier: &Path) -> Vec<String> {
    args.iter()
        .map(|arg| arg.replace(DOSSIER_PLACEHOLDER, &dossier.display().to_string()))
        .collect()
}

/// `text` with the placeholder in place of the dossier's folder.
pub fn unplace_text(text: &str, dossier: &Path) -> String {
    text.replace(&dossier.display().to_string(), DOSSIER_PLACEHOLDER)
}

/// Every string of `value` with the placeholder in place of the dossier's folder.
pub fn unplace_json(value: &Value, dossier: &Path) -> Value {
    match value {
        Value::String(text) => Value::String(unplace_text(text, dossier)),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| unplace_json(item, dossier))
                .collect(),
        ),
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, inner)| (key.clone(), unplace_json(inner, dossier)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Every string of `value` with the dossier's folder in place of the placeholder.
fn place_json(value: &Value, dossier: &Path) -> Value {
    let folder = dossier.display().to_string();
    match value {
        Value::String(text) => Value::String(text.replace(DOSSIER_PLACEHOLDER, &folder)),
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| place_json(item, dossier)).collect())
        }
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, inner)| (key.clone(), place_json(inner, dossier)))
                .collect(),
        ),
        other => other.clone(),
    }
}

impl CaseSpec {
    /// The variables of `env`, checked: a case never passes anything of the machine's but a session id.
    pub fn session_env(&self) -> Vec<(String, String)> {
        for name in self.env.keys() {
            assert!(
                SESSION_VARIABLES.contains(&name.as_str()),
                "case variable {name} is not a session variable"
            );
        }
        self.env
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }
}

/// A row of the documents table, as the prototype and `regia-store` write it: the document is data.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StateRow {
    pub kind: String,
    pub key: String,
    pub doc: Value,
}

#[derive(Debug, Clone)]
pub struct Case {
    pub family: String,
    pub name: String,
    pub dir: PathBuf,
    pub spec: CaseSpec,
}

/// What the prototype printed for a case.
#[derive(Debug, Clone, PartialEq)]
pub enum Recorded {
    Json(Value),
    Text(String),
}

impl Case {
    /// Every case of every family of the CLI, sorted by family and name.
    pub fn all() -> Vec<Case> {
        let mut families: Vec<String> = fs::read_dir(fixtures_root())
            .expect("the fixtures folder")
            .map(|entry| entry.expect("a fixtures entry").path())
            .filter(|path| path.join("cases").is_dir())
            .map(|path| {
                path.file_name()
                    .expect("a family name")
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|family| !NOT_CLI.contains(&family.as_str()))
            .collect();
        families.sort();
        let out: Vec<Case> = families
            .iter()
            .flat_map(|family| Case::of_family(family))
            .collect();
        assert!(
            !out.is_empty(),
            "no fixture cases in {}",
            fixtures_root().display()
        );
        out
    }

    pub fn of_family(family: &str) -> Vec<Case> {
        let cases = fixtures_root().join(family).join("cases");
        let mut out: Vec<Case> = fs::read_dir(&cases)
            .unwrap_or_else(|error| panic!("{}: {error}", cases.display()))
            .map(|entry| entry.expect("case entry").path())
            .filter(|path| path.is_dir())
            .map(|dir| Case {
                family: family.to_owned(),
                name: dir
                    .file_name()
                    .expect("case name")
                    .to_string_lossy()
                    .into_owned(),
                spec: read_json(&dir.join("case.json")),
                dir,
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// The case of that name, in whichever family: names are unique across families.
    pub fn named(name: &str) -> Case {
        let mut found: Vec<Case> = Case::all()
            .into_iter()
            .filter(|case| case.name == name)
            .collect();
        assert_eq!(found.len(), 1, "case {name} must exist exactly once");
        found.remove(0)
    }

    pub fn family_dir(&self) -> PathBuf {
        fixtures_root().join(&self.family)
    }

    pub fn responses_path(&self) -> PathBuf {
        self.dir.join("responses.json")
    }

    pub fn python_output(&self) -> Value {
        read_json(&self.dir.join("python.it.json"))
    }

    /// The prototype's stdout: JSON if it printed JSON, text otherwise.
    pub fn recorded(&self) -> Recorded {
        let text = self.dir.join("python.it.txt");
        if text.is_file() {
            Recorded::Text(
                fs::read_to_string(&text)
                    .unwrap_or_else(|error| panic!("{}: {error}", text.display())),
            )
        } else {
            Recorded::Json(self.python_output())
        }
    }

    /// What the prototype wrote on stderr, empty if nothing.
    pub fn recorded_stderr(&self) -> String {
        fs::read_to_string(self.dir.join("python.it.stderr.txt")).unwrap_or_default()
    }

    /// The writes the prototype made to the tracker, in order; none without `calls.json`.
    pub fn writes(&self) -> Vec<Value> {
        let path = self.dir.join("calls.json");
        if path.is_file() {
            read_json(&path)
        } else {
            Vec::new()
        }
    }

    /// The dossier's repo after the prototype's run, from `dossier.json`; `None` without a repo.
    pub fn dossier_after(&self) -> Option<Value> {
        let path = self.dir.join("dossier.json");
        path.is_file().then(|| read_json(&path))
    }

    /// The rows of the state database after the prototype's run, from `state.json`, as [`state_rows`]
    /// reads them; `None` for a case without [`CaseSpec::state_after`].
    pub fn state_after(&self) -> Option<Value> {
        let path = self.dir.join("state.json");
        path.is_file().then(|| read_json(&path))
    }

    /// The files of [`CaseSpec::written`] as the prototype's run left them, from `written.json`, as
    /// [`written_files`] reads them; `None` for a case without such files.
    pub fn written(&self) -> Option<Value> {
        let path = self.dir.join("written.json");
        path.is_file().then(|| read_json(&path))
    }

    /// The text of the state folder's `tracker.json` after the prototype's run, from `tracker_after.json`; `None` for a
    /// case without [`CaseSpec::tracker_after`].
    pub fn tracker_after(&self) -> Option<String> {
        let path = self.dir.join("tracker_after.json");
        path.is_file().then(|| read_json(&path))
    }

    /// The prototype's calls to `gh`, reads included, in order, as the fake logged them, from `gh_calls.json`; `None`
    /// for a case without [`CaseSpec::gh_calls`].
    pub fn gh_calls(&self) -> Option<Vec<String>> {
        let path = self.dir.join("gh_calls.json");
        path.is_file().then(|| read_json(&path))
    }

    /// The command the case runs, by the facade table's longest name.
    pub fn command_name(&self) -> String {
        Table::embedded()
            .split_command(&self.spec.args)
            .expect("the table knows the case's command")
            .0
    }
}

pub fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> T {
    let text =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Where the state folder of `label` is. A test file has its own, under the name of its binary, so that two files
/// with one label never share a folder, not even when they run at once. The tools of `src/bin` have no such name.
pub fn state_dir(label: &str) -> PathBuf {
    let root = bin_dir().join("conformance-state");
    let exe = env::current_exe().expect("current executable");
    match test_file(&exe) {
        Some(file) => root.join(file).join(label),
        None => root.join(label),
    }
}

/// The test file `exe` was built from: Cargo names a test's binary `<file>-<16 hex digits>`, whether it puts it in
/// `deps` or, as its newer layout of `target/` does, in a folder of `build`, so the folder says nothing. A tool of
/// `src/bin` has no such ending.
fn test_file(exe: &Path) -> Option<&str> {
    let (file, hash) = exe.file_stem()?.to_str()?.rsplit_once('-')?;
    (hash.len() == 16 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(file)
}

/// A state folder with only the synthetic `tracker.json`, outside the temp folder (the prototype
/// refuses it) and under `target/`, so nothing from the machine leaks in and nothing dirties the repo. It is
/// [`state_dir`]'s, emptied.
pub fn prepare_state_dir(label: &str) -> PathBuf {
    let dir = state_dir(label);
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("clean state folder");
    }
    fs::create_dir_all(&dir).expect("state folder");
    fs::copy(
        fixtures_dir().join("tracker.json"),
        dir.join("tracker.json"),
    )
    .expect("copy tracker.json");
    dir
}

/// The state folder of a case: `tracker.json`, and the case's rows in the state database, which both
/// implementations read.
pub fn prepare_case_state(label: &str, case: &Case) -> PathBuf {
    let dir = prepare_state_dir(label);
    write_state(&dir, &case.spec.state);
    if !case.spec.tracker.is_empty() {
        let path = dir.join("tracker.json");
        let mut config: Value = read_json(&path);
        let object = config.as_object_mut().expect("tracker.json is an object");
        object.extend(case.spec.tracker.clone());
        fs::write(&path, serde_json::to_string_pretty(&config).expect("JSON"))
            .expect("the case's tracker.json");
    }
    for (name, content) in &case.spec.files {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("the folder of a state file");
        }
        fs::write(&path, content).expect("a state file of the case");
    }
    dir
}

/// The responses at `responses` with the folder of the run's dossier in place of the placeholder, written in `state`:
/// a registry that names the dossier is answered with the run's own folder (#448). Without a placeholder, the file as
/// it is.
pub fn placed_responses(responses: &Path, state: &Path, dossier: &Path) -> PathBuf {
    let text = fs::read_to_string(responses)
        .unwrap_or_else(|error| panic!("{}: {error}", responses.display()));
    if !text.contains(DOSSIER_PLACEHOLDER) {
        return responses.to_path_buf();
    }
    let placed = place_json(
        &serde_json::from_str(&text).expect("the responses are JSON"),
        dossier,
    );
    let path = state.join("responses-placed.json");
    fs::write(&path, serde_json::to_string(&placed).expect("JSON")).expect("the placed responses");
    path
}

/// `rows` in the state database of `dir`, in format v1: the table and its columns come from
/// `regia-store`'s description of the format, each row with generation 1.
pub fn write_state(dir: &Path, rows: &[StateRow]) {
    if rows.is_empty() {
        return;
    }
    let format = workspace_root()
        .join("crates")
        .join("regia-store")
        .join("formats")
        .join("store_v1.toml");
    let format: toml::Table =
        toml::from_str(&fs::read_to_string(&format).expect("the v1 state format")).expect("TOML");
    let column = |name: &str| {
        format["table"][name]
            .as_str()
            .expect("a column of the v1 table")
            .to_owned()
    };
    let [table, kind, key, generation, document] =
        ["name", "kind", "key", "generation", "document"].map(column);
    let connection = rusqlite::Connection::open(dir.join(regia_store::database_name()))
        .expect("the state database");
    connection
        .execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS {table} ({kind} TEXT NOT NULL, {key} TEXT NOT NULL, {generation} INTEGER NOT NULL, \
             {document} TEXT NOT NULL, PRIMARY KEY ({kind}, {key}))"
        ))
        .expect("the documents table");
    for row in rows {
        connection
            .execute(
                &format!("INSERT INTO {table} ({kind}, {key}, {generation}, {document}) VALUES (?1, ?2, 1, ?3)"),
                (&row.kind, &row.key, row.doc.to_string()),
            )
            .expect("a state row");
    }
}

/// The rows of the state database of `dir`, in kind and key order: `{kind, key, generation, doc, stamped}`,
/// the document parsed when it is JSON and as its text otherwise. The monotonic stamp is taken out of the
/// document, because its clock and values are each implementation's own; `stamped` says it was there.
pub fn state_rows(dir: &Path) -> Value {
    let rows = regia_store::Store::at(dir)
        .and_then(|store| store.rows())
        .unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    let format = workspace_root()
        .join("crates")
        .join("regia-store")
        .join("formats")
        .join("store_v1.toml");
    let format: toml::Table =
        toml::from_str(&fs::read_to_string(&format).expect("the v1 state format")).expect("TOML");
    let stamp = format["monotonic"]["key"]
        .as_str()
        .expect("the key of the monotonic stamp")
        .to_owned();
    let rows: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            let mut doc = serde_json::from_str::<Value>(&row.document).unwrap_or(Value::String(row.document));
            let stamped = doc.as_object_mut().is_some_and(|doc| doc.remove(&stamp).is_some());
            json!({"kind": row.kind, "key": row.key, "generation": row.generation, "doc": doc, "stamped": stamped})
        })
        .collect();
    Value::Array(rows)
}

/// What a generated holder reads as in a comparison: its 12 random hex digits are each run's own.
pub const GENERATED_HOLDER: &str = "<generated>";

/// `text` with every generated holder's digits as [`GENERATED_HOLDER`], so two runs that each generated
/// one compare equal, and a holder given by hand stays as it is.
pub fn generated_holders_as_one(text: &str) -> String {
    let prefix = regia_store::generated_holder_prefix();
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(prefix) {
        let after = &rest[at + prefix.len()..];
        out.push_str(&rest[..at + prefix.len()]);
        let digits = after
            .bytes()
            .take_while(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
            .count();
        if digits == 12 {
            out.push_str(GENERATED_HOLDER);
            rest = &after[12..];
        } else {
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// [`generated_holders_as_one`] in every string of `value`.
pub fn generated_holders_as_one_in(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(generated_holders_as_one(text)),
        Value::Array(items) => {
            Value::Array(items.iter().map(generated_holders_as_one_in).collect())
        }
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), generated_holders_as_one_in(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// A folder holding the fake as `gh`. It must not sit next to `regia`: Windows looks in the folder of
/// the running executable before PATH, and a `gh` there would shadow the real one in `live-check`.
fn fake_gh_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let suffix = env::consts::EXE_SUFFIX;
        let dir = bin_dir().join("conformance-state").join("fake-gh-bin");
        fs::create_dir_all(&dir).expect("fake gh folder");
        let source = bin_dir().join(format!("fake-gh{suffix}"));
        let scratch = dir.join(format!("gh-{}{suffix}", std::process::id()));
        place_fake(&source, &scratch);
        // Another process may be running the current fake: on Windows the rename then fails, and that fake is just as
        // good. On Linux a rename over another link to the same file succeeds and does nothing, so the scratch name
        // stays; it goes either way.
        let _ = fs::rename(&scratch, dir.join(format!("gh{suffix}")));
        let _ = fs::remove_file(&scratch);
        dir
    })
    .clone()
}

/// PATH with the fake `gh` first.
pub fn path_with_fake_gh() -> OsString {
    let mut paths = vec![fake_gh_dir()];
    if let Some(current) = env::var_os("PATH") {
        paths.extend(env::split_paths(&current));
    }
    env::join_paths(paths).expect("PATH")
}

/// Where the fake `gh` of a run in `state` appends the writes, on either side.
pub fn writes_log(state: &Path) -> PathBuf {
    state.join("gh-writes.jsonl")
}

/// The writes the fake `gh` saw in a run in `state`, in order. The body a write read on stdin has its
/// line breaks as LF, the declared normalization of [`lf`]: the prototype writes CRLF there on Windows.
pub fn writes_of_run(state: &Path) -> Vec<Value> {
    let text = fs::read_to_string(writes_log(state)).unwrap_or_default();
    text.lines()
        .map(|line| {
            let mut write: Value =
                serde_json::from_str(line).expect("a JSON line of the writes log");
            if let Some(Value::String(body)) = write.get_mut("stdin") {
                *body = lf(body);
            }
            write
        })
        .collect()
}

/// The app's configuration folder of a run in `state`, where the variable moves it: no run of a test reads or writes
/// the machine's own, which on Windows no other variable moves (#456, round 2).
pub fn app_config_dir(state: &Path) -> PathBuf {
    state.join("app-config")
}

/// The folders of the machine that a run of the product must not touch, moved into `state`: the home, the state
/// folder and the app's configuration folder. Every run of the product goes through here, with [`fixture_for_rust`]
/// or by itself, and a guard of `tests/config.rs` checks it.
pub fn own_folders(launch: Launch, state: &Path) -> Launch {
    launch
        .env("HOME", state)
        .env("USERPROFILE", state)
        .env(&prototype_env_var("RUNTIME"), state)
        .env(&config_dir_var(), app_config_dir(state))
}

/// What every run against a fixture needs, on either side: its state folder, the fixed day and
/// instant, and no engine, dossier or session of the machine. The credentials of Claude and Codex
/// point at files that do not exist: the prototype's brief reads Codex's for a warning, its budget
/// reads both and would ask the providers with them, and the machine's own must not leak in. The home
/// is the state folder too: `init` looks for the skills there, and git for its global configuration; and so is the
/// app's configuration folder, where `init derive` writes the anchor and every command reads it. The standups are
/// looked for under that home, never in a folder the machine's variable names (#450).
fn fixture_env(launch: Launch, state: &Path) -> Launch {
    let launch = SESSION_VARIABLES
        .iter()
        .fold(launch, |launch, name| launch.without(name));
    own_folders(launch, state)
        .env(
            &prototype_env_var("CODEX_AUTH"),
            state.join("no-codex-auth.json"),
        )
        .env(
            &prototype_env_var("CLAUDE_CREDENTIALS"),
            state.join("no-claude-credentials.json"),
        )
        .env(&env_var("TODAY"), FIXTURE_TODAY)
        .env(&env_var("NOW"), FIXTURE_NOW)
        .without(&env_var("ENGINE"))
        .without(&prototype_env_var("HOME"))
        .without(&prototype_env_var("RUOLO"))
        .without(&prototype_env_var("STANDUP_DIR"))
}

/// The prototype against a fixture: the fake first on PATH, the fixture in its variables.
pub fn fixture_for_python(launch: Launch, responses: &Path, state: &Path) -> Launch {
    fixture_env(launch, state)
        .env("PATH", path_with_fake_gh())
        .env(&responses_var(), responses)
        .env(&writes_var(), writes_log(state))
}

/// The fake `source` at `target`, the path a run starts it by: the fake reads its fixture from the file
/// beside that path. On Linux it is a hard link, so the state folders of a test run, some four hundred,
/// share one file on disk: a copy in each filled the Linux runner's disk (#610). Elsewhere it is a copy,
/// as before.
pub fn place_fake(source: &Path, target: &Path) {
    // A link left by an earlier run in the same folder: a copy over it would empty the file it shares.
    let _ = fs::remove_file(target);
    #[cfg(target_os = "linux")]
    match fs::hard_link(source, target) {
        Ok(()) => return,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            panic!("{}: {error}", target.display())
        }
        // A file system without hard links gets a copy.
        Err(_) => {}
    }
    fs::copy(source, target).unwrap_or_else(|error| panic!("{}: {error}", source.display()));
}

/// The fake `gh` in `state/fake-gh/`, with its fixture beside it. Returns its path and the log of its
/// calls.
pub fn fake_gh_for_run(state: &Path, responses: &Path) -> (PathBuf, PathBuf) {
    let suffix = env::consts::EXE_SUFFIX;
    let dir = state.join("fake-gh");
    fs::create_dir_all(&dir).expect("fake gh folder");
    let source = bin_dir().join(format!("fake-gh{suffix}"));
    let copy = dir.join(format!("gh{suffix}"));
    place_fake(&source, &copy);
    let log = dir.join("calls.log");
    let sidecar = json!({"responses": responses, "log": log, "writes": writes_log(state)});
    fs::write(dir.join(FAKE_GH_SIDECAR), sidecar.to_string()).expect("fake gh fixture");
    (copy, log)
}

/// The product, or the app, against a fixture: its `gh` is the copy at an absolute path, and the
/// fake is nowhere on PATH.
pub fn fixture_for_rust(launch: Launch, responses: &Path, state: &Path) -> (Launch, PathBuf) {
    let (gh, log) = fake_gh_for_run(state, responses);
    (
        fixture_env(launch, state).env(&Program::Gh.env_name(), gh),
        log,
    )
}

pub fn regia_binary() -> PathBuf {
    bin_dir().join(format!(
        "{}{}",
        regia_identity::BIN_NAME,
        env::consts::EXE_SUFFIX
    ))
}

/// How `live-check` starts the Rust side, against the real tracker and the real clock. The prototype side
/// has no way to be told the day, so this one must not be told it either: a `REGIA_TODAY` left in the
/// environment would make the two sides count the due dates from different days and the diff would show
/// the clock, not the code (#559, #435/V6); so would a `REGIA_NOW`, which the CLI reads for the instant (D10).
/// The engine is forced to the native one: with the dossier named the reads would go to the prototype, and
/// this side has to be the Rust one.
pub fn live_rust_launch(binary: &Path, args: &[String], dossier: &Path) -> Launch {
    // The programs are the ones on PATH, as the prototype's: a `REGIA_GH` left in the shell (a fixture's fake)
    // would make this side read another tracker than the prototype's (D20).
    let launch = Program::ALL.iter().fold(
        regia_exec::harness::launch(binary, args, dossier),
        |launch, program| launch.without(&program.env_name()),
    );
    launch
        .env(&prototype_env_var("HOME"), dossier)
        .env(&env_var("ENGINE"), "rust")
        .without(&env_var("TODAY"))
        .without(&env_var("NOW"))
}

/// The prototype side of `live-check`: the dossier is the one named, whatever `REGIA_HOME` holds in the
/// shell, so both sides read the same tracker (D21).
pub fn live_python_launch(launch: Launch, dossier: &Path) -> Launch {
    launch.env(&prototype_env_var("HOME"), dossier)
}

/// Every `scheme://…` in `text` that does not start with one of the `allowed` prefixes. `text` is a whole
/// file: the scan does not know keys or values, so a URL in a title, a body or a key counts like one in
/// a field called `url` (#559, #439/D6). A URL ends at a blank, a quote, a bracket or a backslash.
pub fn foreign_urls(text: &str, allowed: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut consumed = 0;
    while let Some(at) = rest.find("://") {
        // The scheme starts after the last character that cannot be in one: past that character's whole
        // encoding, since a multibyte one (an arrow, an accent) before the URL is text like any other (D19).
        let scheme_start = text[..consumed + at]
            .char_indices()
            .rev()
            .find(|(_, c)| !(c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
            .map_or(0, |(i, c)| i + c.len_utf8());
        let after = consumed + at + 3;
        let end = text[after..]
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(
                        c,
                        '"' | '\'' | '<' | '>' | ')' | ']' | '}' | '\\' | ',' | '`'
                    )
            })
            .map_or(text.len(), |i| after + i);
        let url = &text[scheme_start..end];
        if !allowed.iter().any(|prefix| url.starts_with(prefix)) {
            out.push(url.to_owned());
        }
        // From the end of the scheme, not of the URL: a second URL inside the first (`https://a/?u=https://b`)
        // is a URL of its own, and the allowed prefix of the first must not hide it (#559, D6).
        consumed = after;
        rest = &text[consumed..];
    }
    out
}

/// Every foreign URL of every file under `dir`, at any depth: the cases, the scenarios the fake `gh` answers
/// from and `RECORDED.json` alike, since what the repo keeps is all of it. A file that cannot be read is
/// an error, never an empty text: a scan that skips what it cannot open proves nothing (#559, D7).
pub fn foreign_urls_in_tree(
    dir: &Path,
    allowed: &[&str],
) -> Result<Vec<(PathBuf, Vec<String>)>, String> {
    let mut found = Vec::new();
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .map_err(|error| format!("{}: {error}", dir.display()))
        })
        .collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        if path.is_dir() {
            found.extend(foreign_urls_in_tree(&path, allowed)?);
        } else {
            let text = fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let mut foreign = foreign_urls(&text, allowed);
            // A JSON file can write a URL in escapes (`https:\/\/host`, `\u003a`): the text above does not
            // show it, the decoded keys and strings do (D18).
            if let Ok(json) = serde_json::from_str::<Value>(&text) {
                let mut decoded = String::new();
                json_strings(&json, &mut decoded);
                for url in foreign_urls(&decoded, allowed) {
                    if !foreign.contains(&url) {
                        foreign.push(url);
                    }
                }
            }
            if !foreign.is_empty() {
                found.push((path, foreign));
            }
        }
    }
    Ok(found)
}

const NEWLINE: char = '\n';

/// Every key and every string of `value`, decoded, one per line.
fn json_strings(value: &Value, out: &mut String) {
    match value {
        Value::String(text) => {
            out.push_str(text);
            out.push(NEWLINE);
        }
        Value::Array(items) => items.iter().for_each(|item| json_strings(item, out)),
        Value::Object(object) => {
            for (key, inner) in object {
                out.push_str(key);
                out.push(NEWLINE);
                json_strings(inner, out);
            }
        }
        _ => {}
    }
}

/// The synthetic hosts a fixture may name: the invented tracker, and the URLs the prototype builds on
/// GitHub from the fixture's owner (`task new`, the origin of `project new`).
pub const SYNTHETIC_URLS: [&str; 2] = ["https://tracker.invalid/", "https://github.com/example/"];

/// Runs the real binary on `responses` and returns its parsed stdout. The fake's log proves that the
/// copy named by its absolute path answered.
pub fn run_rust(label: &str, args: &[String], responses: &Path) -> Result<Value, String> {
    let state = prepare_state_dir(label);
    let launch = regia_exec::harness::launch(&regia_binary(), args, &state);
    let (launch, log) = fixture_for_rust(launch, responses, &state);
    let output = launch.run().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "regia failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    if fs::read_to_string(&log).unwrap_or_default().is_empty() {
        return Err("the fake gh at its absolute path was not called".to_owned());
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("regia printed invalid JSON: {error}"))
}

/// A run of the binary on a case.
pub struct CliRun {
    /// `None` if it ended without an exit code.
    pub exit: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
    /// The writes the fake `gh` saw, in order, with the placeholder in place of the dossier's folder.
    pub writes: Vec<Value>,
    /// The folder of the case's dossier, if it has one: its arguments named it.
    pub dossier: Option<PathBuf>,
    /// The dossier's repo after the run, when the run had a repo to work on.
    pub dossier_after: Option<Value>,
    /// The run's state folder, with its state database.
    pub state: PathBuf,
    /// From the launch of the binary to its end: what a wait for the state database takes.
    pub took: Duration,
}

/// A write transaction on the state database of `state`, held by another process, `store-probe
/// hold-tx`, until [`Running::finish`] closes its stdin, like a holder stopped halfway through a
/// mutation. Dropping the handle ends that process too, so a failed test leaves none.
pub fn hold_database(state: &Path) -> Running {
    let probe = bin_dir().join(format!("store-probe{}", env::consts::EXE_SUFFIX));
    let args = [
        "--dir".to_owned(),
        state.display().to_string(),
        "hold-tx".to_owned(),
    ];
    let mut running = regia_exec::harness::start(regia_exec::harness::launch(&probe, &args, state))
        .expect("store-probe starts: `cargo build -p regia-conformance --bins` builds it");
    assert_eq!(
        running.read_line().expect("a line").trim(),
        "\"ready\"",
        "the transaction is held"
    );
    running
}

/// Ends a holder of [`hold_database`], which must have lasted the whole run.
pub fn release_database(holder: Running) {
    let ended = holder.finish().expect("the holder ends");
    assert!(ended.success(), "the holder ended with {ended:?}");
}

/// What the stand-in interpreter replays.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Replay {
    pub argv: Vec<String>,
    pub stdout: String,
    pub stderr: String,
    pub exit: u8,
    /// The stdout is JSON, with the dossier's placeholder inside its strings.
    #[serde(default)]
    pub json: bool,
    /// The folder the stand-in must be started in; not checked when absent (#701).
    #[serde(default)]
    pub cwd: Option<String>,
}

/// The script of a replay whose command the facade starts in the caller's folder (`reads_the_callers_folder`): the
/// facade names the script in full there, and [`replay_prototype`] puts the stand-in's own in its place.
pub const SCRIPT_IN_FULL: &str = "{script}";

impl Replay {
    /// What the prototype did for `case`, started as the facade starts it: the interpreter's flags,
    /// the script, and the argv the case expects. A command the facade starts in the caller's folder
    /// has the script in full, as [`SCRIPT_IN_FULL`].
    pub fn of(case: &Case) -> Replay {
        let python = case
            .spec
            .python
            .clone()
            .unwrap_or_else(|| panic!("case {} does not go through the facade", case.name));
        let command = case.command_name();
        let words = command.split(' ').count();
        let script = if reads_the_callers_folder(&command, &case.spec.args[words..]) {
            SCRIPT_IN_FULL
        } else {
            SCRIPT
        };
        let (stdout, json) = match case.recorded() {
            Recorded::Json(value) => (
                format!("{}\n", serde_json::to_string_pretty(&value).expect("JSON")),
                true,
            ),
            Recorded::Text(text) => (text, false),
        };
        let argv = regia_exec::python::FLAGS
            .iter()
            .map(|flag| (*flag).to_owned())
            .chain([script.to_owned()])
            .chain(python)
            .collect();
        Replay {
            argv,
            stdout,
            stderr: case.recorded_stderr(),
            exit: case.spec.exit,
            json,
            cwd: None,
        }
    }

    /// The replay of a run whose dossier is `dossier`: its folder where the recording has the placeholder.
    fn placed(&self, dossier: &Path) -> Replay {
        let folder = dossier.display().to_string();
        let stdout = if self.json {
            let value: Value = serde_json::from_str(&self.stdout).expect("the replayed JSON");
            format!(
                "{}\n",
                serde_json::to_string_pretty(&place_json(&value, dossier)).expect("JSON")
            )
        } else {
            self.stdout.replace(DOSSIER_PLACEHOLDER, &folder)
        };
        Replay {
            argv: place_args(&self.argv, dossier),
            stdout,
            stderr: self.stderr.replace(DOSSIER_PLACEHOLDER, &folder),
            ..self.clone()
        }
    }
}

/// A dossier with only the prototype's entry point in it, and a copy of the stand-in interpreter that
/// replays `replay`, with the folder of the run's own case dossier in place of the placeholder.
/// A replay with [`SCRIPT_IN_FULL`] gets the stand-in's script in full, as the facade names it, and
/// unless it says otherwise the stand-in checks that it starts in `state`: the folder [`run_case`]
/// starts the binary in, the caller's. Returns the variables that point the binary at them.
pub fn replay_prototype(state: &Path, replay: &Replay) -> Vec<(String, PathBuf)> {
    let mut replay = replay.placed(&dossier_dir(state));
    let dossier = state.join("dossier");
    let script = dossier.join(SCRIPT);
    if replay.argv.iter().any(|arg| arg == SCRIPT_IN_FULL) {
        // As `regia_exec::AbsolutePath` writes it: forward slashes, on Windows too.
        let in_full = std::path::absolute(&script)
            .expect("the stand-in's script in full")
            .display()
            .to_string()
            .replace('\\', "/");
        for arg in &mut replay.argv {
            if arg == SCRIPT_IN_FULL {
                arg.clone_from(&in_full);
            }
        }
        if replay.cwd.is_none() {
            replay.cwd = Some(state.display().to_string());
        }
    }
    let replay = &replay;
    fs::create_dir_all(script.parent().expect("the script's folder")).expect("the dossier");
    fs::write(
        &script,
        "# The stand-in interpreter replays a recording and never reads this file.\n",
    )
    .expect("the script");
    let dir = state.join("fake-python");
    fs::create_dir_all(&dir).expect("fake interpreter folder");
    let suffix = env::consts::EXE_SUFFIX;
    let source = bin_dir().join(format!("fake-python{suffix}"));
    let copy = dir.join(format!("python{suffix}"));
    place_fake(&source, &copy);
    fs::write(
        dir.join(FAKE_PYTHON_SIDECAR),
        serde_json::to_string(replay).expect("JSON"),
    )
    .expect("the replay");
    vec![
        (prototype_env_var("HOME"), dossier),
        (env_var("PYTHON"), copy),
    ]
}

/// A dossier whose entry point is the real prototype of `dossier` at [`FIXTURE_NOW`], for the binary to
/// start through the facade as it starts the prototype: the clock is the one place the two runs could
/// differ, and the facade passes no driver. Its `tools/regia.py` points `REGIA_HOME` back at `dossier`
/// and hands its arguments to `oracle/fixed_now.py`. Returns the folder to name in `REGIA_HOME`.
pub fn prototype_at_fixture_now(state: &Path, dossier: &Path) -> PathBuf {
    let shim = state.join("dossier-at-fixture-now");
    let script = shim.join(SCRIPT);
    fs::create_dir_all(script.parent().expect("the script's folder")).expect("the shim dossier");
    // JSON string literals are Python string literals too, backslashes of Windows paths included.
    let literal = |path: &Path| serde_json::to_string(&path.display().to_string()).expect("JSON");
    let text = format!(
        "# Written by the conformance harness: the prototype of the dossier at the fixtures' instant.\n\
         import os, runpy, sys\n\
         os.environ[{home}] = {dossier}\n\
         sys.argv = [{driver}, {script}, {now}, *sys.argv[1:]]\n\
         runpy.run_path({driver}, run_name=\"__main__\")\n",
        home = serde_json::to_string(&prototype_env_var("HOME")).expect("JSON"),
        dossier = literal(dossier),
        driver = literal(&fixed_now_driver()),
        script = literal(&dossier.join(SCRIPT)),
        now = serde_json::to_string(FIXTURE_NOW).expect("JSON"),
    );
    fs::write(&script, text).expect("the shim's entry point");
    shim
}

/// The real binary on `case`, with the fake `gh` and the case's state, plus the variables in `extra`.
/// Its arguments name the folder of the case's dossier, which stays empty: a run on the stand-in
/// interpreter never reads it.
pub fn run_case(
    label: &str,
    case: &Case,
    extra: impl FnOnce(&Path) -> Vec<(String, OsString)>,
) -> CliRun {
    run_case_in(label, case, false, extra)
}

/// [`run_case`] on the case's dossier, built as the recording built it, for a run that reaches the
/// prototype; the run carries the dossier's repo after it.
pub fn run_case_on_dossier(
    label: &str,
    case: &Case,
    extra: impl FnOnce(&Path) -> Vec<(String, OsString)>,
) -> CliRun {
    run_case_in(label, case, true, extra)
}

/// The variables a run of `case` in `state` is given, in the order they are set: the last one of a name wins.
/// The case's session variables, then `extra`, then the stand-in for git. The stand-in comes after `extra`,
/// which may set `PATH` itself (a live run puts the fake `gh` first on the machine's `PATH`, git included):
/// it must have the last word, or the prototype finds the machine's git where the case says there is none (#666).
fn case_env(case: &Case, state: &Path, extra: Vec<(String, OsString)>) -> Vec<(String, OsString)> {
    let mut env: Vec<(String, OsString)> = case
        .spec
        .session_env()
        .into_iter()
        .map(|(name, value)| (name, value.into()))
        .collect();
    env.extend(extra);
    if let Some(double) = case.spec.dossier.as_ref().and_then(|spec| spec.git_double) {
        env.extend(git_double_env(state, double));
    }
    env
}

fn run_case_in(
    label: &str,
    case: &Case,
    build: bool,
    extra: impl FnOnce(&Path) -> Vec<(String, OsString)>,
) -> CliRun {
    let state = prepare_case_state(label, case);
    let responses = if case.responses_path().is_file() {
        case.responses_path()
    } else {
        let empty = state.join("no-responses.json");
        fs::write(&empty, "{}").expect("empty responses");
        empty
    };
    let dossier = case.spec.dossier.as_ref().map(|spec| {
        if build {
            prepare_dossier(&state, spec)
        } else {
            dossier_dir(&state)
        }
    });
    let responses = dossier.as_ref().map_or(responses.clone(), |dossier| {
        placed_responses(&responses, &state, dossier)
    });
    let args = dossier.as_ref().map_or_else(
        || case.spec.args.clone(),
        |dossier| place_args(&case.spec.args, dossier),
    );
    let launch = regia_exec::harness::launch(&regia_binary(), &args, &state);
    let (mut launch, _) = fixture_for_rust(launch, &responses, &state);
    let holder = case.spec.database_held.then(|| hold_database(&state));
    for (name, value) in case_env(case, &state, extra(&state)) {
        launch = launch.env(&name, value);
    }
    let started = Instant::now();
    let output = launch.run().expect("run regia");
    let took = started.elapsed();
    if let Some(holder) = holder {
        release_database(holder);
    }
    let dossier_after = case
        .spec
        .dossier
        .as_ref()
        .filter(|_| build)
        .and_then(|spec| dossier_after(&state, spec));
    let writes = writes_of_run(&state);
    CliRun {
        exit: output.status.code(),
        stdout: output.stdout,
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        writes: dossier.as_ref().map_or(writes.clone(), |dossier| {
            writes
                .iter()
                .map(|write| unplace_json(write, dossier))
                .collect()
        }),
        dossier,
        dossier_after,
        state,
        took,
    }
}

/// Whether a comparison counts the writes. Only a run that reaches a real implementation makes them:
/// the stand-in interpreter does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writes {
    Compare,
    Skip,
}

/// Text with its line breaks as LF. The one normalization of text, declared: the prototype writes
/// CRLF on Windows, the repo stores LF, and the Rust side writes LF (ADR 0001 §11).
pub fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// Every way `run` differs from what the prototype did for `case`: exit code, stdout through the
/// table or as text, stderr, and with [`Writes::Compare`] the writes in order and the dossier's repo
/// after the run. The run's dossier reads as the placeholder, as in the recording, and a generated
/// holder as [`GENERATED_HOLDER`]. Empty when they agree.
pub fn differences(case: &Case, run: &CliRun, writes: Writes) -> Vec<String> {
    let mut out = Vec::new();
    if run.exit != Some(i32::from(case.spec.exit)) {
        out.push(format!(
            "exit: rust {:?}, python {}; stderr: {}",
            run.exit,
            case.spec.exit,
            run.stderr.trim()
        ));
    }
    let text = |text: &str| {
        run.dossier
            .as_ref()
            .map_or_else(|| text.to_owned(), |dossier| unplace_text(text, dossier))
    };
    if case.spec.same_class_only {
        out.extend(class_differences(case, run));
    } else {
        out.extend(output_differences(case, run, &text));
    }
    if writes == Writes::Compare {
        let diff = json_diff(
            &Value::Array(run.writes.clone()),
            &Value::Array(case.writes()),
        );
        out.extend(diff.into_iter().map(|line| format!("writes {line}")));
        let after = |value: Option<Value>| value.unwrap_or(Value::Null);
        let diff = json_diff(
            &after(run.dossier_after.clone()),
            &after(case.dossier_after()),
        );
        out.extend(diff.into_iter().map(|line| format!("dossier {line}")));
    }
    out
}

/// A case of [`CaseSpec::same_class_only`]: the outcome of the dossier, where the output holds one. The
/// exit code is compared by the caller; what an error says is each side's own.
pub fn class_differences(case: &Case, run: &CliRun) -> Vec<String> {
    let outcome = |value: &Value| value["dossier"]["outcome"].as_str().map(str::to_owned);
    let rust = serde_json::from_slice::<Value>(&run.stdout)
        .ok()
        .and_then(|value| outcome(&value));
    let python = match case.recorded() {
        Recorded::Json(python) => translate_python(&case.command_name(), &python)
            .ok()
            .and_then(|value| outcome(&value)),
        Recorded::Text(_) => None,
    };
    if rust == python {
        Vec::new()
    } else {
        vec![format!("outcome: rust {rust:?}, python {python:?}")]
    }
}

fn output_differences(case: &Case, run: &CliRun, text: &dyn Fn(&str) -> String) -> Vec<String> {
    let mut out = Vec::new();
    match case.recorded() {
        Recorded::Json(python) => match (
            serde_json::from_slice::<Value>(&run.stdout),
            translate_python(&case.command_name(), &python),
        ) {
            (Ok(rust), Ok(python)) => {
                let rust = run
                    .dossier
                    .as_ref()
                    .map_or_else(|| rust.clone(), |dossier| unplace_json(&rust, dossier));
                let (rust, python) = (
                    generated_holders_as_one_in(&rust),
                    generated_holders_as_one_in(&python),
                );
                out.extend(
                    json_diff(&rust, &python)
                        .into_iter()
                        .map(|line| format!("stdout {line}")),
                );
            }
            (Err(error), _) => out.push(format!(
                "stdout: rust printed no JSON ({error}): {}",
                String::from_utf8_lossy(&run.stdout)
            )),
            (_, Err(error)) => out.push(format!(
                "stdout: the table does not cover the prototype's output: {error}"
            )),
        },
        Recorded::Text(python) => {
            let rust = generated_holders_as_one(&text(&lf(&String::from_utf8_lossy(&run.stdout))));
            let python = generated_holders_as_one(&python);
            if rust != python {
                out.push(format!("stdout: rust {rust:?}, python {python:?}"));
            }
        }
    }
    let stderr = case.recorded_stderr();
    // A traceback is recorded in its one form, so the real prototype's is put in it before it is compared.
    let seen = text(&lf(&run.stderr));
    let seen = recording::without_traceback(&seen).unwrap_or(seen);
    if case.spec.python.is_some() && seen != stderr {
        out.push(format!("stderr: rust {:?}, python {stderr:?}", run.stderr));
    }
    out
}

/// The Python output in English, through the table the CLI's passthrough uses.
pub fn translate_python(command: &str, python: &Value) -> Result<Value, FacadeError> {
    Table::embedded().translate_output(command, python)
}

/// The Rust brief marks the sections it does not produce; the prototype has no such key. The harness
/// checks the marker and removes it, so an unported section is declared, never silently absent.
pub fn take_not_ported(rust: &mut Value) -> Result<Vec<String>, String> {
    let marker = rust
        .as_object_mut()
        .and_then(|object| object.remove("not_ported"))
        .ok_or("the Rust brief has no not_ported marker")?;
    serde_json::from_value(marker).map_err(|error| error.to_string())
}

/// The first field of a mutation, which names it, and the text of its arguments with no blank outside
/// a string: `closeIssue` and `input:{issueId:$i,stateReason:$r}` in
/// `mutation($i:ID!,$r:…){closeIssue(input:{issueId:$i, stateReason:$r}){…}}`. The arguments carry what
/// the variables do not: a value written in the query, such as `replaceParent:true`. `None` for a query.
pub fn mutation_call(query: &str) -> Option<(String, String)> {
    let text: Vec<char> = query.chars().collect();
    let mut at = 0;
    skip_blank(&text, &mut at);
    if !text[at..].starts_with(&['m', 'u', 't', 'a', 't', 'i', 'o', 'n']) {
        return None;
    }
    at += 8;
    skip_blank(&text, &mut at);
    if text.get(at) == Some(&'(') {
        skip_arguments(&text, &mut at).ok()?;
        skip_blank(&text, &mut at);
    }
    if text.get(at) != Some(&'{') {
        return None;
    }
    at += 1;
    skip_blank(&text, &mut at);
    let name = Some(read_name(&text, &mut at)).filter(|name| !name.is_empty())?;
    skip_blank(&text, &mut at);
    let arguments = if text.get(at) == Some(&'(') {
        skip_arguments(&text, &mut at).ok()?
    } else {
        String::new()
    };
    Some((name, compact(&arguments)))
}

/// `text` without the blanks outside its string literals: two queries that differ only in layout read the
/// same. Commas stay, so no two tokens run together.
fn compact(text: &str) -> String {
    let mut out = String::new();
    let (mut quoted, mut escaped) = (false, false);
    for c in text.chars() {
        if quoted {
            out.push(c);
            (escaped, quoted) = (!escaped && c == '\\', escaped || c != '"');
        } else if c == '"' {
            out.push(c);
            quoted = true;
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}

#[derive(Debug)]
struct Selection {
    name: String,
    /// The key of the answer, when it is not the field's name.
    alias: Option<String>,
    /// A `name: "…"` argument written in the query, for the fields that pick a value by name.
    by_name: Option<String>,
    /// The field's arguments, without blanks outside strings: `first:100,after:$after`.
    arguments: String,
    fragment: bool,
    children: Vec<Selection>,
}

/// The one field the fake evaluates with its argument: the fixture holds its values in a map keyed by
/// field name, and a name with no value answers null, as on the real API.
const BY_NAME_FIELD: &str = "fieldValueByName";

/// The value of the field `name` of a Project's item: the one the item's list of values has for it, which says its field
/// too (#978), else the one of the map by name; null with neither. `None` for an item that holds no value in any form.
fn value_by_name(item: &serde_json::Map<String, Value>, name: &str) -> Option<Value> {
    let listed = item
        .get("fieldValues")
        .and_then(|list| list["nodes"].as_array());
    let named = item.get(BY_NAME_FIELD);
    if listed.is_none() && named.is_none() {
        return None;
    }
    let value = listed
        .into_iter()
        .flatten()
        .find(|value| value["field"]["name"] == name)
        .or_else(|| named.and_then(|values| values.get(name)));
    Some(value.cloned().unwrap_or(Value::Null))
}

fn skip_blank(text: &[char], at: &mut usize) {
    while text
        .get(*at)
        .is_some_and(|c| c.is_whitespace() || *c == ',')
    {
        *at += 1;
    }
}

fn read_name(text: &[char], at: &mut usize) -> String {
    let start = *at;
    while text
        .get(*at)
        .is_some_and(|c| c.is_alphanumeric() || *c == '_')
    {
        *at += 1;
    }
    text[start..*at].iter().collect()
}

/// Skips `( … )`, which can hold braces and quoted strings, and returns what was inside.
fn skip_arguments(text: &[char], at: &mut usize) -> Result<String, String> {
    let start = *at + 1;
    let mut depth = 0;
    let mut quoted = false;
    while let Some(&c) = text.get(*at) {
        *at += 1;
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    return Ok(text[start..*at - 1].iter().collect());
                }
            }
            _ => {}
        }
    }
    Err("unbalanced parentheses in the query".to_owned())
}

/// The value of a `name: "…"` argument, if the arguments have one written as a string.
fn name_argument(arguments: &str) -> Option<String> {
    arguments.split(',').find_map(|argument| {
        let value = argument
            .trim()
            .strip_prefix("name")?
            .trim_start()
            .strip_prefix(':')?;
        let value = value.trim().strip_prefix('"')?.strip_suffix('"')?;
        Some(value.to_owned())
    })
}

/// Reads a selection set; `at` is just after its `{`.
fn parse_selection(text: &[char], at: &mut usize) -> Result<Vec<Selection>, String> {
    let mut out = Vec::new();
    loop {
        skip_blank(text, at);
        match text.get(*at) {
            None => return Err("unbalanced braces in the query".to_owned()),
            Some('}') => {
                *at += 1;
                return Ok(out);
            }
            Some('.') => {
                *at += 3;
                skip_blank(text, at);
                if read_name(text, at) != "on" {
                    return Err("expected an inline fragment".to_owned());
                }
                skip_blank(text, at);
                let name = read_name(text, at);
                skip_blank(text, at);
                if text.get(*at) != Some(&'{') {
                    return Err(format!("fragment on {name} has no selection"));
                }
                *at += 1;
                let children = parse_selection(text, at)?;
                out.push(Selection {
                    name,
                    alias: None,
                    by_name: None,
                    arguments: String::new(),
                    fragment: true,
                    children,
                });
            }
            Some(_) => {
                let mut name = read_name(text, at);
                if name.is_empty() {
                    return Err(format!("unexpected text in the query at {at}"));
                }
                skip_blank(text, at);
                let mut alias = None;
                if text.get(*at) == Some(&':') {
                    *at += 1;
                    skip_blank(text, at);
                    alias = Some(std::mem::replace(&mut name, read_name(text, at)));
                    if name.is_empty() {
                        return Err(format!("alias {alias:?} names no field"));
                    }
                    skip_blank(text, at);
                }
                let mut by_name = None;
                let mut arguments = String::new();
                if text.get(*at) == Some(&'(') {
                    let written = skip_arguments(text, at)?;
                    by_name = name_argument(&written);
                    arguments = compact(&written);
                    skip_blank(text, at);
                }
                let mut children = Vec::new();
                if text.get(*at) == Some(&'{') {
                    *at += 1;
                    children = parse_selection(text, at)?;
                }
                out.push(Selection {
                    name,
                    alias,
                    by_name,
                    arguments,
                    fragment: false,
                    children,
                });
            }
        }
    }
}

/// The selections of a field projected on the fixture's value. `typed` is the type of that value when the fake knows
/// it (a root `node`, [`node_type`]): a fragment on that type selects its fields, each one the fixture must hold, and a
/// fragment on another type selects nothing, as on GitHub. Where the type is not known, a fragment's fields are
/// optional: those the fixture does not hold are left out.
fn project(
    selections: &[Selection],
    value: &Value,
    optional: bool,
    typed: Option<&str>,
) -> Result<Value, String> {
    match value {
        Value::Array(items) => items
            .iter()
            .map(|item| project(selections, item, optional, typed))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Value::Object(object) => {
            let mut out = serde_json::Map::new();
            for selection in selections {
                if selection.fragment {
                    let part = match typed {
                        Some(on) if on != selection.name => continue,
                        Some(_) => project(&selection.children, value, false, None)?,
                        None => project(&selection.children, value, true, None)?,
                    };
                    if let Value::Object(part) = part {
                        out.extend(part);
                    }
                    continue;
                }
                let key = selection
                    .alias
                    .clone()
                    .unwrap_or_else(|| selection.name.clone());
                let found = match &selection.by_name {
                    Some(field) if selection.name == BY_NAME_FIELD => value_by_name(object, field),
                    _ => object.get(&selection.name).cloned(),
                };
                match found {
                    // An object or a list of objects with no selection set: the real API refuses the query, and
                    // copying the whole fixture value would let it through (D14).
                    Some(inner) if selection.children.is_empty() => {
                        if inner.is_object()
                            || inner
                                .as_array()
                                .is_some_and(|items| items.iter().any(Value::is_object))
                        {
                            return Err(format!(
                                "`{}` is an object and the query selects nothing in it",
                                selection.name
                            ));
                        }
                        out.insert(key, inner);
                    }
                    Some(inner) => {
                        let inner_type = if typed == Some(ROOT) && selection.name == "node" {
                            node_type(&inner)?
                        } else {
                            None
                        };
                        out.insert(
                            key,
                            project(&selection.children, &inner, false, inner_type)?,
                        );
                    }
                    None if optional => {}
                    None => {
                        return Err(format!(
                            "the query selects `{}`, unknown to the fixture",
                            selection.name
                        ));
                    }
                }
            }
            Ok(Value::Object(out))
        }
        other => Ok(other.clone()),
    }
}

/// The selection set of a query's root, after its keyword and its variables.
fn parse_root(query: &str) -> Result<Vec<Selection>, String> {
    let text: Vec<char> = query.chars().collect();
    let mut at = 0;
    skip_blank(&text, &mut at);
    for keyword in ["query", "mutation"] {
        let word: Vec<char> = keyword.chars().collect();
        if text[at..].starts_with(&word) {
            at += word.len();
            skip_blank(&text, &mut at);
            if text.get(at) == Some(&'(') {
                skip_arguments(&text, &mut at)?;
                skip_blank(&text, &mut at);
            }
            break;
        }
    }
    if text.get(at) != Some(&'{') {
        return Err("the query has no selection set".to_owned());
    }
    at += 1;
    parse_selection(&text, &mut at)
}

/// What a GraphQL server would return for `query` on `value`: only the selected fields, and an error
/// on a field that does not exist.
pub fn project_query(query: &str, value: &Value) -> Result<Value, String> {
    project(&parse_root(query)?, value, false, Some(ROOT))
}

/// The type of a read's root, where [`check_types`] starts and where [`project`] knows the `node` it reads.
const ROOT: &str = "Query";

/// The type of a `node` of the fixture (#655): the one of the types a fragment under `node` may be on ([`FRAGMENTS`])
/// that has every field the fixture's node holds. A node fits one of them, the fixture's fields tell an issue
/// (`projectItems`) from a Project (`fields`, `items`), so no fixture names its type; a node that fits none or more
/// than one is an error. `None` for a node that is not there (`null`).
pub fn node_type(node: &Value) -> Result<Option<&'static str>, String> {
    let Some(fields) = node.as_object() else {
        return Ok(None);
    };
    let candidates = FRAGMENTS
        .iter()
        .find(|(at, _)| *at == "node")
        .map(|(_, types)| *types)
        .unwrap_or_default();
    let types = schema::types();
    let fits: Vec<&'static str> = candidates
        .iter()
        .copied()
        .filter(|name| {
            types
                .get(*name)
                .is_some_and(|known| fields.keys().all(|field| known.fields.contains_key(field)))
        })
        .collect();
    let keys: Vec<&String> = fields.keys().collect();
    match fits.as_slice() {
        [one] => Ok(Some(one)),
        [] => Err(format!(
            "a node of the fixture with the fields {keys:?}, which none of {candidates:?} has all of"
        )),
        _ => Err(format!(
            "a node of the fixture with the fields {keys:?}, which fits {fits:?}: its type is not known"
        )),
    }
}

/// The pagination the prototype's queries ask for, by the path of the connection from the root of the
/// query (the names of the fields, with fragments and aliases left out), and what each path may carry: the
/// arguments `first`, `last` and `after`, written as the query writes them. A connection with one of those
/// arguments that is not here is refused, and so is one with other values: a query that reads one
/// `projectItems` where the prototype reads five would pass a fixture of one item, and so would one that
/// drops its cursor (#559, #435/V4, #439/D2). Where the prototype and the product ask differently, each
/// form is here with its reason.
const CONNECTIONS: &[(&str, &[&str])] = &[
    // The list of the issues, as the brief reads it, and the history of a label's Status.
    ("repository.issues", &["first:100,after:$after"]),
    ("repository.issues.nodes.labels", &["first:20"]),
    // The prototype reads the first fifty and the first twenty. The product's page asks for a hundred of each, for the same
    // points and with no call for the rest (#978); its page whole asks as the prototype does.
    (
        "repository.issues.nodes.subIssues",
        &["first:50", "first:100"],
    ),
    (
        "repository.issues.nodes.blockedBy",
        &["first:20", "first:100"],
    ),
    // Both sides read the first five items of an issue: an issue in more Projects than that does not show
    // its status. The limit is the prototype's, and shared (#439/D2).
    ("repository.issues.nodes.projectItems", &["first:5"]),
    // Only the product reads the fields of an item as a list, to find the status by its id, in the page whole; the
    // prototype asks `fieldValueByName`, and so does the product's page (#978).
    (
        "repository.issues.nodes.projectItems.nodes.fieldValues",
        &["first:50"],
    ),
    ("repository.issues.nodes.timelineItems", &["first:50"]),
    ("repository.issues.nodes.comments", &["last:20"]),
    // One issue's connections, read a page at a time. The comments' cursor is `$c` in the prototype's
    // `commenti_issue`, `$after` in the product's; `subIssues(first:1)` only counts. The prototype's precheck reads
    // an issue's last hundred comments in one go (`TrackerGh.commenti`).
    (
        "repository.issue.blockedBy",
        &["first:100,after:$after", "first:100"],
    ),
    (
        "repository.issue.subIssues",
        &["first:100,after:$after", "first:1", "first:100"],
    ),
    // One issue alone, as the list has it, which only the product reads (`task show`, #978): the prototype finds it in the
    // list. Its sub-issues and blockers are the two `first:100` with no cursor above.
    ("repository.issue.labels", &["first:20"]),
    ("repository.issue.projectItems", &["first:5"]),
    (
        "repository.issue.projectItems.nodes.fieldValues",
        &["first:50"],
    ),
    // The labels of each sub-issue, which the prototype's `task archive-children` reads to know an archive issue.
    ("repository.issue.subIssues.nodes.labels", &["first:20"]),
    (
        "repository.issue.comments",
        &["first:100,after:$after", "first:100,after:$c", "last:100"],
    ),
    // `init`: the Projects of an owner, with their fields.
    ("repositoryOwner.projectsV2", &["first:50,after:$after"]),
    ("repositoryOwner.projectsV2.nodes.fields", &["first:50"]),
    // A node by its id: an issue's items, or a Project's fields and items.
    ("node.projectItems", &["first:10"]),
    ("node.fields", &["first:50"]),
    ("node.items", &["first:100,after:$after"]),
    ("node.items.nodes.content.labels", &["first:30"]),
];

/// The connections the prototype reads as one page with no cursor, each with the filter that marks that read: the
/// precheck's recent comments of a project, the hundred issues updated last (#393 of the dossier). Any other read
/// of the same path still needs its cursor.
const ONE_PAGE: &[(&str, &str, &str)] = &[(
    "repository.issues",
    "first:100",
    "filterBy:{since:$s,labels:[$e],states:[OPEN,CLOSED]}",
)];

/// The types a fragment may be on, by the path of the field it is inside: those of the prototype's reads. A
/// fragment on another type selects nothing on the real API, and where the fake does not know the type of the
/// value it answers its fields anyway, so without this a wrong type would pass. Where two types are allowed, the
/// fields of each are checked on it ([`check_types`]), and the type of a root `node` comes from the fixture
/// ([`node_type`]), so a fragment on the other one selects nothing there (#655).
const FRAGMENTS: &[(&str, &[&str])] = &[
    ("node", &["Issue", "ProjectV2"]),
    ("repositoryOwner", &["User", "Organization"]),
    (
        "repositoryOwner.projectsV2.nodes.fields.nodes",
        &["ProjectV2FieldCommon", "ProjectV2SingleSelectField"],
    ),
    (
        "node.fields.nodes",
        &["ProjectV2FieldCommon", "ProjectV2SingleSelectField"],
    ),
    (
        "repositoryOwner.projectsV2.nodes.field",
        &["ProjectV2SingleSelectField"],
    ),
    (
        "repository.issues.nodes.projectItems.nodes.fieldValues.nodes",
        &["ProjectV2ItemFieldSingleSelectValue"],
    ),
    (
        "repository.issues.nodes.projectItems.nodes.fieldValues.nodes.field",
        &["ProjectV2SingleSelectField"],
    ),
    (
        "repository.issues.nodes.projectItems.nodes.fieldValueByName",
        &["ProjectV2ItemFieldSingleSelectValue"],
    ),
    (
        "repository.issues.nodes.projectItems.nodes.fieldValueByName.field",
        &["ProjectV2SingleSelectField"],
    ),
    (
        "repository.issue.projectItems.nodes.fieldValues.nodes",
        &["ProjectV2ItemFieldSingleSelectValue"],
    ),
    (
        "repository.issue.projectItems.nodes.fieldValues.nodes.field",
        &["ProjectV2SingleSelectField"],
    ),
    (
        "repository.issues.nodes.timelineItems.nodes",
        &["ProjectV2ItemStatusChangedEvent"],
    ),
    ("node.items.nodes.content", &["Issue"]),
    (
        "node.items.nodes.fieldValueByName",
        &["ProjectV2ItemFieldSingleSelectValue"],
    ),
];

/// `first`, `last` and `after` of `arguments`, in the order written, as `first:100,after:$after`. The rest
/// (`states`, `orderBy`, `filterBy`) is checked where it matters.
fn pagination_of(arguments: &str) -> String {
    arguments_of(arguments)
        .into_iter()
        .filter(|(name, _)| matches!(*name, "first" | "last" | "after" | "before"))
        .map(|(name, value)| format!("{name}:{value}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// The arguments of a field as the query writes them, without blanks, split at their top level into name and value:
/// `first:100,states:[OPEN],orderBy:{field:CREATED_AT,direction:ASC}` is `first` `100`, `states` `[OPEN]`, `orderBy`
/// `{field:CREATED_AT,direction:ASC}`.
fn arguments_of(arguments: &str) -> Vec<(&str, &str)> {
    let (mut parts, mut depth, mut quoted, mut start) = (Vec::new(), 0, false, 0);
    for (at, c) in arguments.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '{' | '[' | '(' if !quoted => depth += 1,
            '}' | ']' | ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                parts.push(&arguments[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&arguments[start..]);
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .map(|part| part.split_once(':').unwrap_or((part, "")))
        .collect()
}

fn check_selections(selections: &[Selection], path: &str) -> Result<(), String> {
    let join = |name: &str| {
        if path.is_empty() {
            name.to_owned()
        } else {
            format!("{path}.{name}")
        }
    };
    for selection in selections {
        if selection.fragment {
            let allowed = FRAGMENTS
                .iter()
                .find(|(at, _)| *at == path)
                .map(|(_, types)| *types);
            if !allowed.is_some_and(|types| types.contains(&selection.name.as_str())) {
                return Err(format!(
                    "a fragment on {} inside `{path}`, which the prototype never has",
                    selection.name
                ));
            }
            check_selections(&selection.children, path)?;
            continue;
        }
        let here = join(&selection.name);
        // The repository and the owner a query reads are the ones its variables name, in that order: with
        // `owner:$r,name:$o` the fixture would answer for a repo that is not the tracker (D16).
        let root_arguments = match (path.is_empty(), selection.name.as_str()) {
            (true, "repository") => Some("owner:$o,name:$r"),
            (true, "repositoryOwner") => Some("login:$o"),
            _ => None,
        };
        if let Some(wanted) = root_arguments
            && selection.arguments != wanted
        {
            return Err(format!(
                "`{here}` is read with `{}`, the prototype reads it with `{wanted}`",
                selection.arguments
            ));
        }
        let pagination = pagination_of(&selection.arguments);
        let allowed = CONNECTIONS
            .iter()
            .find(|(at, _)| *at == here)
            .map(|(_, forms)| *forms);
        // A path of the table is a connection, and the prototype never reads one whole: `labels{...}` with no
        // `first` would pass as a connection the prototype reads, and the real API refuses it (#559, D1).
        if pagination.is_empty() && allowed.is_some() {
            return Err(format!(
                "`{here}` is a connection read with no pagination, the prototype reads it with {:?}",
                allowed.unwrap_or_default()
            ));
        }
        let one_page = ONE_PAGE.iter().any(|(at, form, filter)| {
            *at == here && pagination == *form && selection.arguments.contains(filter)
        });
        if !pagination.is_empty() && !one_page {
            let Some(forms) = allowed else {
                return Err(format!(
                    "`{here}({pagination})` is a connection the prototype does not read"
                ));
            };
            if !forms.contains(&pagination.as_str()) {
                return Err(format!(
                    "`{here}` is read with `{pagination}`, the prototype reads it with {forms:?}"
                ));
            }
            // A page read needs to say whether there is another: without them the loop would stop at the first.
            if pagination.contains("after:") {
                let selected = |name: &str| {
                    selection.children.iter().any(|child| {
                        child.name == "pageInfo"
                            && child.children.iter().any(|field| field.name == name)
                    })
                };
                if !selected("hasNextPage") || !selected("endCursor") {
                    return Err(format!(
                        "`{here}` has a cursor and does not select pageInfo{{hasNextPage endCursor}}"
                    ));
                }
            }
        }
        check_selections(&selection.children, &here)?;
    }
    Ok(())
}

/// Walks a read with the types of GitHub's schema ([`schema`], #655), from `on`, the type of the field whose
/// selections these are; `path` is that field's path, as in [`check_selections`]. It refuses what GitHub refuses
/// before it reads anything: a field the type does not have, an argument the field does not take, a connection that
/// reads its `nodes` or `edges` with neither `first` nor `last`, fields selected in a scalar and none in an object.
/// A fragment's fields are checked on the fragment's type, so a fragment on the wrong one of the types allowed there
/// is refused when the other type lacks its fields. A connection read only for its `totalCount` needs no
/// `first`: GitHub answers it (the external judge of #655).
fn check_types(selections: &[Selection], on: &str, path: &str) -> Result<(), String> {
    let types = schema::types();
    let Some(known) = types.get(on) else {
        return Err(format!(
            "`{path}` is of type {on}, which the schema extract does not hold (src/schema.rs says how to add it)"
        ));
    };
    for selection in selections {
        if selection.fragment {
            if !types.contains_key(&selection.name) {
                return Err(format!(
                    "a fragment on {} inside `{path}`, a type the schema extract does not hold",
                    selection.name
                ));
            }
            check_types(&selection.children, &selection.name, path)?;
            continue;
        }
        let here = join_path(path, &selection.name);
        // Every type that is not a scalar has `__typename`, and introspection does not list it.
        if selection.name == "__typename" {
            if !selection.children.is_empty() || !selection.arguments.is_empty() {
                return Err(format!("`{here}` is read with arguments or fields"));
            }
            continue;
        }
        let Some(field) = known.fields.get(&selection.name) else {
            return Err(format!("`{here}`: {on} has no field `{}`", selection.name));
        };
        let arguments = arguments_of(&selection.arguments);
        if let Some((name, _)) = arguments
            .iter()
            .find(|(name, _)| !field.arguments.iter().any(|known| known == name))
        {
            return Err(format!(
                "`{here}` is read with the argument `{name}`, which {on}.{} does not take",
                selection.name
            ));
        }
        let bounded = arguments
            .iter()
            .any(|(name, _)| matches!(*name, "first" | "last"));
        let listed = selection
            .children
            .iter()
            .any(|child| matches!(child.name.as_str(), "nodes" | "edges"));
        if field.connection && listed && !bounded {
            return Err(format!(
                "`{here}` is a connection that reads its nodes with neither `first` nor `last`, which GitHub refuses"
            ));
        }
        if field.leaf {
            if !selection.children.is_empty() {
                return Err(format!(
                    "`{here}` is a {} and the query selects fields in it",
                    field.type_name
                ));
            }
        } else if selection.children.is_empty() {
            return Err(format!(
                "`{here}` is an object, {}, and the query selects nothing in it",
                field.type_name
            ));
        } else {
            check_types(&selection.children, &field.type_name, &here)?;
        }
    }
    Ok(())
}

/// `path` and then `name`, as [`CONNECTIONS`] writes a path.
fn join_path(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}.{name}")
    }
}

/// Refuses a query that does not read the connections as the prototype does: another `first`, a cursor
/// dropped, a connection the prototype never reads, a fragment on another type, a page that does not say
/// whether it has a next one; and one that GitHub refuses, by the types of its schema ([`check_types`]). For the
/// fake `gh`, on every query that is not a mutation.
pub fn check_connections(query: &str) -> Result<(), String> {
    let root = parse_root(query)?;
    check_selections(&root, "")?;
    check_types(&root, ROOT, "")?;
    issues_list(query).map(|_| ())
}

/// Which list of the issues a read is, by the arguments of its `repository.issues` (#655): each list the
/// prototype reads has its own `states`, `filterBy` and `orderBy`, and the fake answers it from its own pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesList {
    /// The open issues, oldest first: `states:[OPEN]`.
    Open,
    /// Every issue, closed ones too, oldest first: no `states`.
    All,
    /// The closed issues, for the checks: `states:[CLOSED]`, no order.
    Closed,
    /// The issues updated since an instant, for the checks: `filterBy:{since:$since}`, latest first.
    Recent,
    /// A project's issues updated since an instant, open and closed, one page, for the precheck.
    RecentOfLabel,
    /// The issues with a label, with the history of their Status, for the budget (`filterBy:{labels:[…]}`).
    History,
}

/// The order of the lists by creation, and of those by update.
const BY_CREATION: &str = "{field:CREATED_AT,direction:ASC}";
const BY_UPDATE: &str = "{field:UPDATED_AT,direction:DESC}";

/// The list of the issues a read is, from the value of each argument of its `repository.issues`, not from a text
/// anywhere in the query, and whether the read is the walk of the cursors (#572): the list with `pageInfo{hasNextPage
/// endCursor}` and the number, the last update and the labels of its issues (#978), and nothing else. `None` for a read
/// with no list of the issues. A list whose arguments are those of no list of the prototype is refused, and so is a list
/// that reads no more of its issues than the walk does and is not the walk exactly (#559/V20): with a page's fields, or
/// its `nodes`, dropped by mistake it would pass for the walk.
pub fn issues_list(query: &str) -> Result<Option<(IssuesList, bool)>, String> {
    let root = parse_root(query)?;
    let Some(issues) = root
        .iter()
        .filter(|selection| !selection.fragment && selection.name == "repository")
        .flat_map(|repository| &repository.children)
        .find(|selection| !selection.fragment && selection.name == "issues")
    else {
        return Ok(None);
    };
    let mut states = None;
    let mut filter = None;
    let mut order = None;
    for (name, value) in arguments_of(&issues.arguments) {
        match name {
            "first" | "last" | "after" | "before" => {}
            "states" => states = Some(value),
            "filterBy" => filter = Some(value),
            "orderBy" => order = Some(value),
            other => {
                return Err(format!(
                    "the list of the issues is read with `{other}`, which no list of the prototype has"
                ));
            }
        }
    }
    let history = filter.is_some_and(|filter| {
        filter
            .strip_prefix("{labels:[")
            .and_then(|rest| rest.strip_suffix("]}"))
            .is_some_and(|label| !label.is_empty() && !label.contains(','))
    });
    let list = match (states, filter, order) {
        (Some("[OPEN]"), None, Some(BY_CREATION)) => IssuesList::Open,
        (None, None, Some(BY_CREATION)) => IssuesList::All,
        (Some("[CLOSED]"), None, None) => IssuesList::Closed,
        (None, Some("{since:$since}"), Some(BY_UPDATE)) => IssuesList::Recent,
        (None, Some("{since:$s,labels:[$e],states:[OPEN,CLOSED]}"), Some(BY_UPDATE)) => {
            IssuesList::RecentOfLabel
        }
        (None, Some(_), None) if history => IssuesList::History,
        _ => {
            let shown = |value: Option<&str>| value.map_or("none".to_owned(), |v| format!("`{v}`"));
            return Err(format!(
                "the list of the issues is read with states {}, filterBy {} and orderBy {}: no list of the prototype \
                 has them (the open issues `states:[OPEN]` and the closed `states:[CLOSED]`)",
                shown(states),
                shown(filter),
                shown(order)
            ));
        }
    };
    // The names of the fields of a selection, in one order; an alias is not the field.
    let fields = |selection: &Selection| {
        let mut names: Vec<String> = selection
            .children
            .iter()
            .map(|field| match &field.alias {
                Some(alias) => format!("{alias}:{}", field.name),
                None => field.name.clone(),
            })
            .collect();
        names.sort_unstable();
        names
    };
    const OF_THE_WALK: [&str; 3] = ["labels", "number", "updatedAt"];
    let nodes = issues.children.iter().find(|child| child.name == "nodes");
    let walk = nodes.is_none_or(|nodes| {
        fields(nodes)
            .iter()
            .all(|name| OF_THE_WALK.contains(&name.as_str()))
    });
    if walk {
        let page_info = issues
            .children
            .iter()
            .find(|child| child.name == "pageInfo");
        let exact = fields(issues) == ["nodes", "pageInfo"]
            && nodes.is_some_and(|nodes| fields(nodes) == OF_THE_WALK)
            && page_info.is_some_and(|info| fields(info) == ["endCursor", "hasNextPage"]);
        if !exact {
            return Err(
                "the list of the issues reads no field of a page and is not the walk of the cursors, which reads \
                 `pageInfo{hasNextPage endCursor} nodes{number updatedAt labels}` and nothing else"
                    .to_owned(),
            );
        }
    }
    Ok(Some((list, walk)))
}

/// Differences as JSON paths. Object key order does not count; array order does, because the order
/// of the sections is the logic under test.
pub fn json_diff(left: &Value, right: &Value) -> Vec<String> {
    let mut out = Vec::new();
    diff_at("$", left, right, &mut out);
    out
}

fn diff_at(path: &str, left: &Value, right: &Value, out: &mut Vec<String>) {
    match (left, right) {
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in a {
                match b.get(key) {
                    Some(other) => diff_at(&format!("{path}.{key}"), value, other, out),
                    None => out.push(format!("{path}.{key}: only in rust")),
                }
            }
            for key in b.keys().filter(|key| !a.contains_key(*key)) {
                out.push(format!("{path}.{key}: only in python"));
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                out.push(format!(
                    "{path}: rust has {} items, python {}",
                    a.len(),
                    b.len()
                ));
            }
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                diff_at(&format!("{path}[{i}]"), x, y, out);
            }
        }
        (a, b) if a != b => out.push(format!("{path}: rust {a}, python {b}")),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case_with(git_double: &str) -> Case {
        let spec = json!({"args": ["checkpoint"], "dossier": {"git_double": git_double}});
        Case {
            family: "checkpoint".to_owned(),
            name: format!("git-double-{git_double}"),
            dir: PathBuf::new(),
            spec: serde_json::from_value(spec).expect("a case with a stand-in for git"),
        }
    }

    /// The value the run ends up with: the last entry of `name` wins, as in `Launch::env`.
    fn last(env: &[(String, OsString)], name: &str) -> OsString {
        env.iter()
            .rev()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| panic!("{name} is not set"))
    }

    /// The name of a test file is read off its binary in both layouts of Cargo's `target/`; a tool of `src/bin` is
    /// none. The toolchain of one machine builds only one of the two layouts.
    #[test]
    fn a_test_binary_says_its_file_in_both_layouts() {
        let hash = "0123456789abcdef";
        for (exe, file) in [
            (format!("target/debug/deps/state-{hash}.exe"), Some("state")),
            (
                format!("target/debug/build/some-crate/{hash}/out/project_field-{hash}"),
                Some("project_field"),
            ),
            ("target/debug/app-smoke.exe".to_owned(), None),
            ("target/debug/store-probe".to_owned(), None),
        ] {
            assert_eq!(test_file(Path::new(&exe)), file, "{exe}");
        }
    }

    /// `extra` setting `PATH`, as the live run of `tests/facade.rs` does, must not take the stand-in for git
    /// away (#666/V2): the last `PATH` of the run is the one of the stand-in, whichever the double.
    #[test]
    fn the_stand_in_for_git_has_the_last_word_over_a_path_set_by_extra() {
        let marker = PathBuf::from("a-folder-of-extra-only");
        for (double, label) in [
            (GitDouble::Missing, "missing"),
            (GitDouble::Timeout, "timeout"),
        ] {
            let case = case_with(label);
            let state = prepare_case_state(&format!("env-{label}"), &case);
            let extra = vec![(
                "PATH".to_owned(),
                env::join_paths([marker.clone()]).expect("PATH"),
            )];
            let env = case_env(&case, &state, extra);

            let path = last(&env, "PATH");
            let folders: Vec<PathBuf> = env::split_paths(&path).collect();
            assert!(
                !folders.contains(&marker),
                "{label}: the PATH of extra won: {path:?}"
            );
            assert!(
                folders.contains(&fake_gh_dir()),
                "{label}: the fake gh is not on PATH: {path:?}"
            );
            let fake_git_dir = state.join("fake-git");
            match double {
                GitDouble::Timeout => assert_eq!(
                    folders.first(),
                    Some(&fake_git_dir),
                    "{label}: the fake git is not first: {path:?}"
                ),
                GitDouble::Missing => assert!(
                    !folders.contains(&fake_git_dir),
                    "{label}: a git folder where there is none: {path:?}"
                ),
            }
            let git = fake_git_dir.join(format!("git{}", env::consts::EXE_SUFFIX));
            assert_eq!(
                last(&env, &Program::Git.env_name()),
                OsString::from(git),
                "{label}: REGIA_GIT"
            );
        }
    }

    /// Without a stand-in, `extra` keeps its `PATH`: the order only matters for a case with a double.
    #[test]
    fn a_case_without_a_double_keeps_the_path_of_extra() {
        let case = Case {
            family: "checkpoint".to_owned(),
            name: "no-double".to_owned(),
            dir: PathBuf::new(),
            spec: serde_json::from_value(json!({"args": ["checkpoint"]})).expect("a case"),
        };
        let state = prepare_case_state("env-no-double", &case);
        let extra = vec![("PATH".to_owned(), OsString::from("only-extra"))];
        let env = case_env(&case, &state, extra);
        assert_eq!(last(&env, "PATH"), OsString::from("only-extra"));
    }
}
