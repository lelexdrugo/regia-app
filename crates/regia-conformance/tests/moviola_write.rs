//! The moviola's writers (#492 of the dossier): `due`, `collect` and `record` against the prototype's `due.py`,
//! `raccogli.py` and `registra.py`. Each case of `fixtures/moviola-write/oracle.json` is a list of steps with what the
//! prototype gave and every file of the case's folder after it, recorded by `oracle/moviola_write_oracle.py`, which the
//! ignored test below runs again on a copy of the prototype:
//!
//! ```text
//! REGIA_HOME=<copy> cargo test -p regia-conformance --test moviola_write -- --ignored
//! REGIA_HOME=<copy> RECORD_MOVIOLA_WRITE=1 cargo test -p regia-conformance --test moviola_write -- --ignored
//! ```
//!
//! Here each case runs on the product in a folder of the build's own, twice: through the library's functions, and
//! through the product's command line, `moviola due`, `moviola collect` and `moviola record`. Every step must give what
//! the prototype gave: the same result in the prototype's shape, an error where the prototype raised, and the same
//! bytes in every file but git's own. The case's dossier is a git repo of its own, made with the same commands on both
//! sides, so its commits have the same hashes (`head` of the recording). Through the library a step that records a
//! milestone fixes the random part of its id as the oracle did; through the command line the id is random, so the
//! test maps the product's id to the recorded one, after checking that they share their instant (the first ten
//! characters). Through the command line `due` says why in the catalog's Italian, which must be the prototype's sentence
//! word for word, and so must every error, but those that quote what the reader's parser or the system said, which
//! match as far as the step's `same_up_to`. The cases are listed in `fixtures/moviola-write/CASES.md`.
//!
//! A command step with `gh` has no issues' list (#826): neither `--tracker` nor the variable, so each side reads the
//! tracker by itself, through the harness's fake `gh`, which answers from the file of `fixtures/moviola-write/` that
//! `gh` names. The answers are compared as in any other step. The calls are not: the prototype reads one page after the
//! other, the product several at once with a walk to find them. Each side's log only has to show that the read went
//! through the fake. When `gh` fails, the two sentences differ by choice, and both must end with the reason `gh` gave.

use regia_exec::Output;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use regia_conformance::{
    fake_gh_for_run, fixture_for_python, lf, own_folders, read_json, regia_binary, workspace_root,
};
use regia_core::moviola::pyjson::{self, Json, Object};
use regia_core::moviola::{
    self, DueKind, DueSettings, LinkSettings, MilestoneRequest, ProjectGit, RecordError,
};
use regia_exec::{Pin, Program, python};
use regia_facade::PROTOTYPE_LIMITS;
use regia_identity::{env_var, prototype_env_var};
use serde_json::{Value, json};

mod common;
use common::Bin;

/// The product's binary, of another package: built (or found fresh) first.
const BINARIES: [Bin; 1] = [Bin {
    package: "regia-cli",
    name: regia_identity::BIN_NAME,
}];

/// How the writers run on the product.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Via {
    /// `regia_core::moviola`'s functions.
    Library,
    /// `moviola due`, `moviola collect` and `moviola record` of the product's binary.
    Command,
}

const PROJECT: &str = "prova";

/// The prototype's command line in the product's names, provisional until the gate of the names (#223): the
/// arguments, the prototype's first. `--adesso` is not among them: the product's clock is its variable.
const ARGUMENTS: [(&str, &[&str]); 9] = [
    ("due", &["moviola", "due"]),
    ("raccogli", &["moviola", "collect"]),
    ("registra", &["moviola", "record"]),
    ("direzione", &["direction"]),
    ("annulla", &["undo"]),
    ("--progetto", &["--project"]),
    ("--registro", &["--registry"]),
    ("--manuale", &["--manual"]),
    ("--dal", &["--since"]),
];

/// The keys of the answers, the prototype's first. A key missing here fails the test that meets it.
const KEYS: [(&str, &str); 41] = [
    ("dovuto", "due"),
    ("motivo", "reason"),
    ("tipo", "kind"),
    ("id", "id"),
    ("ts", "ts"),
    ("file", "file"),
    ("snapshot", "snapshot"),
    ("processo", "process"),
    ("direzione_aperta", "opened_direction"),
    ("esito", "outcome"),
    ("annullata", "undone"),
    ("rimossi", "removed"),
    ("direzioni_tolte", "directions_removed"),
    ("schema", "schema"),
    ("progetto", "project"),
    ("dal", "since"),
    ("da", "from"),
    ("valore", "value"),
    ("fino_a", "until"),
    ("ultima_milestone", "last_milestone"),
    ("issue", "issues"),
    ("chiuse", "closed"),
    ("cambiate", "changed"),
    ("numero", "number"),
    ("url", "url"),
    ("stato", "status"),
    ("aggiornata", "updated"),
    ("obiettivo", "objective"),
    ("padre", "parent"),
    ("report", "reports"),
    ("percorso", "path"),
    ("task", "task"),
    ("data", "date"),
    ("controlli_esito", "check_outcomes"),
    ("commit", "commits"),
    ("elenco", "list"),
    ("hash", "hash"),
    ("troncati", "truncated"),
    ("decisioni", "decisions"),
    ("riga", "line"),
    ("aggregati", "aggregates"),
];

/// Keys whose value is a record of the moviola's files, in the format's keys on both sides.
const OPAQUE: [&str; 2] = ["processo", "aggregati"];

/// The words of the answers, by the prototype's key: the prototype's, then the product's.
const VALUES: [(&str, &str, &str); 10] = [
    ("tipo", "manuale", "manual"),
    ("tipo", "eccezione", "exception"),
    ("tipo", "fine-fase", "end_of_phase"),
    ("tipo", "periodico", "periodic"),
    ("da", "ultima-milestone", "last_milestone"),
    ("da", "data", "date"),
    ("da", "inizio", "start"),
    ("da", "milestone", "milestone"),
    ("esito", "creata", "created"),
    ("esito", "aggiornata", "updated"),
];

/// Where the prototype's sentences name its arguments, the product's names.
const SAID: [(&str, &str); 1] = [("--dal «", "--since «")];

/// How the prototype's `main` starts an error on stderr, and so does the product's Italian catalog (`moviola-error`).
const ERROR: &str = "errore: ";

/// Git with no configuration of the machine, as the oracle runs it: the same commits, and hashes, on both sides.
#[cfg(windows)]
const NULL_DEVICE: &str = "nul";
#[cfg(not(windows))]
const NULL_DEVICE: &str = "/dev/null";
const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", NULL_DEVICE),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "t"),
    ("GIT_AUTHOR_EMAIL", "t@example.invalid"),
    ("GIT_COMMITTER_NAME", "t"),
    ("GIT_COMMITTER_EMAIL", "t@example.invalid"),
];
const FIRST_COMMIT: &str = "2026-10-18T09:00:00Z";

fn fixtures() -> PathBuf {
    workspace_root().join("fixtures").join("moviola-write")
}

/// The recording, read with the keys in their order: a record goes to the writer as written.
fn recording() -> Json {
    pyjson::loads(&fs::read_to_string(fixtures().join("oracle.json")).unwrap()).unwrap()
}

fn cases(recording: &Json) -> &[Json] {
    recording
        .as_object()
        .unwrap()
        .value("cases")
        .as_list()
        .unwrap()
}

fn text<'a>(step: &'a Object, key: &str) -> &'a str {
    step.value(key)
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` of a step"))
}

fn instant(text: &str) -> Timestamp {
    text.parse::<Timestamp>().unwrap()
}

/// A value as `serde_json` reads it, for a comparison that does not depend on the keys' order.
fn value(json: &Json) -> Value {
    serde_json::from_str(&pyjson::dumps(json)).unwrap()
}

// ---------------------------------------------------------------- git

/// `git <args>` in `folder`, with no configuration of the machine and, when given, the instant of the commit.
fn git(folder: &Path, args: &[&str], date: Option<&str>) -> Output {
    let pin = Pin::resolve(Program::Git).expect("git");
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let launch = GIT_ENV.iter().fold(
        regia_exec::harness::program(&pin, &args, folder),
        |launch, (name, value)| launch.env(name, value),
    );
    let launch = match date {
        Some(date) => launch
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_DATE", date),
        None => launch
            .without("GIT_AUTHOR_DATE")
            .without("GIT_COMMITTER_DATE"),
    };
    launch.run().expect("git runs")
}

fn stdout_of(output: Output) -> Option<String> {
    output
        .status
        .success()
        .then(|| String::from_utf8(output.stdout).unwrap())
}

/// The library's git: the commands the product's adapter runs, through the harness.
struct TestGit;

impl ProjectGit for TestGit {
    fn log(&self, folder: &Path) -> Option<String> {
        stdout_of(git(folder, &["log", "--format=%H%x09%cI"], None))
    }

    fn has_commit(&self, folder: &Path, hash: &str) -> bool {
        git(
            folder,
            &["cat-file", "-e", &format!("{hash}^{{commit}}")],
            None,
        )
        .status
        .success()
    }

    fn full_hash(&self, folder: &Path, hash: &str) -> Option<String> {
        stdout_of(git(
            folder,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{hash}^{{commit}}"),
            ],
            None,
        ))
        .map(|out| out.trim().to_owned())
    }
}

fn commit_all(project: &Path, message: &str, date: &str) -> Json {
    for args in [&["add", "-A"][..], &["commit", "-q", "-m", message]] {
        let output = git(project, args, Some(date));
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Json::Str(
        stdout_of(git(project, &["rev-parse", "HEAD"], None))
            .unwrap()
            .trim()
            .to_owned(),
    )
}

// ---------------------------------------------------------------- the case's folder and its files

/// A file beside the case's folder, named after it: out of the case's files.
fn beside(root: &Path, suffix: &str) -> PathBuf {
    let mut name = root.file_name().unwrap().to_os_string();
    name.push(suffix);
    root.with_file_name(name)
}

fn registry_file(root: &Path) -> PathBuf {
    beside(root, ".registry.json")
}

/// The issues of the case's `issues` steps, which the command steps read in the prototype's variable.
fn issues_file(root: &Path) -> PathBuf {
    beside(root, ".issues.json")
}

/// Every file under `root` but git's own, as text, by its path relative to it.
fn snapshot(root: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if name == "project/.git" {
                continue;
            }
            if path.is_dir() {
                walk(&path, root, out);
            } else {
                out.insert(name, String::from_utf8(fs::read(&path).unwrap()).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// A path under the case's folder as the oracle writes it, `<root>` and `/`; any other text as it is.
fn relative(text: &str, root: &Path) -> String {
    match text.strip_prefix(root.display().to_string().as_str()) {
        Some(rest) => format!("<root>{}", rest.replace('\\', "/")),
        None => text.to_owned(),
    }
}

/// What the product said, with the registry's file and the case's folder by name, as the oracle writes them.
fn scrubbed(text: &str, root: &Path) -> String {
    text.replace(&registry_file(root).display().to_string(), "<registry>")
        .replace(&root.display().to_string(), "<root>")
}

/// The product's answer in the prototype's names (`KEYS`, `VALUES`), with every path under the case's folder as the
/// oracle writes it; a record of the moviola's files (`OPAQUE`) as it is.
fn in_the_prototype_s_names(value: Value, root: &Path) -> Value {
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| {
                    let (prototype, _) = KEYS
                        .iter()
                        .find(|(_, product)| *product == key)
                        .unwrap_or_else(|| panic!("`{key}`: a key with no name of the prototype"));
                    let value = if OPAQUE.contains(prototype) {
                        value
                    } else {
                        in_the_prototype_s_names(value, root)
                    };
                    let value = match value {
                        Value::String(word) => Value::String(
                            VALUES
                                .iter()
                                .find(|(at, _, product)| at == prototype && *product == word)
                                .map_or(word, |(_, theirs, _)| (*theirs).to_owned()),
                        ),
                        other => other,
                    };
                    ((*prototype).to_owned(), value)
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| in_the_prototype_s_names(item, root))
                .collect(),
        ),
        Value::String(text) => Value::String(relative(&text, root)),
        other => other,
    }
}

/// The ids of the milestones the product's command line made, by the recorded id: its random part is its own.
#[derive(Default)]
struct Ids(Vec<(String, String)>);

impl Ids {
    /// The recorded `ours` is the product's `theirs`: the same instant, the first ten characters.
    fn learn(&mut self, recorded: &str, product: &str, what: &str) {
        assert_eq!(recorded.len(), 26, "{what}: the recorded id {recorded}");
        assert_eq!(product.len(), 26, "{what}: the product's id {product}");
        assert_eq!(
            &product[..10],
            &recorded[..10],
            "{what}: the instant of the id"
        );
        if recorded != product {
            self.0.push((recorded.to_owned(), product.to_owned()));
        }
    }

    /// A text of the recording with the product's ids.
    fn product(&self, text: &str) -> String {
        self.0
            .iter()
            .fold(text.to_owned(), |text, (recorded, product)| {
                text.replace(recorded, product)
            })
    }

    /// A text of the product with the recorded ids.
    fn recorded(&self, text: &str) -> String {
        self.0
            .iter()
            .fold(text.to_owned(), |text, (recorded, product)| {
                text.replace(product, recorded)
            })
    }
}

// ---------------------------------------------------------------- the product's command line

/// What the product's binary did: its exit, and its stdout and stderr with LF line ends.
struct Ran {
    exit: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Where a run of the product finds the project's issues.
#[derive(Clone, Copy)]
enum Issues<'a> {
    /// In the file of the case's `issues` steps, which the prototype's variable names.
    File,
    /// On the tracker, for which the fake `gh` at this path answers: no file, and no variable.
    Tracker(&'a Path),
}

/// The product's binary on `args`, with the issues in the case's file.
fn launch(
    args: &[String],
    root: &Path,
    now: &str,
    stdin: Option<&str>,
    env: &[(String, String)],
) -> Ran {
    launch_with(Issues::File, args, root, now, stdin, env)
}

/// The product's binary on `args`, as the oracle runs the prototype's `cli.main`: the registry in the prototype's
/// variable and the issues where `issues` says, the state folder (and the home and the configuration's folder,
/// `own_folders`) in the case's `rt/`, the clock at `now`, the catalog in Italian, `due`'s caps at their defaults but
/// where `env` sets them, git with no configuration of the machine; nothing of the machine's dossier or engine.
fn launch_with(
    issues: Issues<'_>,
    args: &[String],
    root: &Path,
    now: &str,
    stdin: Option<&str>,
    env: &[(String, String)],
) -> Ran {
    common::built(&BINARIES);
    let (stall, rounds) = moviola::due_variables();
    let launch = own_folders(
        regia_exec::harness::launch(&regia_binary(), args, root),
        &root.join("rt"),
    )
    .env(&env_var("NOW"), now)
    .env(&env_var("LANG"), "it")
    .env(moviola::registry_variable(), registry_file(root))
    .without(stall)
    .without(rounds)
    .without(&env_var("ENGINE"))
    .without(&prototype_env_var("HOME"));
    // Without the variable the product reads the tracker: it goes only where the machine's `gh` goes too.
    let launch = match issues {
        Issues::File => launch.env(moviola::issues_variable(), issues_file(root)),
        Issues::Tracker(gh) => launch
            .without(moviola::issues_variable())
            .env(&Program::Gh.env_name(), gh),
    };
    let launch = GIT_ENV
        .iter()
        .fold(launch, |launch, (name, value)| launch.env(name, value));
    let launch = env
        .iter()
        .fold(launch, |launch, (name, value)| launch.env(name, value));
    let launch = match stdin {
        Some(input) => launch.stdin(input.as_bytes().to_vec()),
        None => launch,
    };
    let output = launch.run().expect("run the product's binary");
    let text = |bytes: Vec<u8>| lf(&String::from_utf8(bytes).expect("the product writes UTF-8"));
    Ran {
        exit: output.status.code(),
        stdout: text(output.stdout),
        stderr: text(output.stderr),
    }
}

/// The prototype's arguments in the product's names; `--adesso` and its value out, as the clock they give.
fn translated(args: &[String]) -> (Vec<String>, Option<String>) {
    let mut out = Vec::new();
    let mut now = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--adesso" {
            now = args.next().cloned();
            continue;
        }
        match ARGUMENTS.iter().find(|(prototype, _)| prototype == arg) {
            Some((_, product)) => out.extend(product.iter().map(|word| (*word).to_owned())),
            None => out.push(arg.clone()),
        }
    }
    (out, now)
}

/// What the product's command printed, in the prototype's shape and with the recorded ids.
fn printed(ran: &Ran, root: &Path, ids: &Ids, what: &str) -> Value {
    let printed: Value = serde_json::from_str(&ids.recorded(&ran.stdout))
        .unwrap_or_else(|error| panic!("{what}: not JSON ({error}): {}", ran.stdout));
    in_the_prototype_s_names(printed, root)
}

/// How much of the prototype's sentence the product says when a command fails.
#[derive(Clone, Copy)]
enum Sentence<'a> {
    /// All of it, word for word.
    Whole,
    /// As far as these words: the rest quotes the reader's parser or the system.
    UpTo(&'a str),
    /// Its end alone, the reason `gh` gave: what leads to it is each side's own.
    Reason(&'a str),
}

/// The product's command did what the prototype's did: the same exit, the same JSON, and on stderr nothing when it
/// succeeded, the parser's refusal when it exited 2, and otherwise as much of the prototype's sentence as `sentence`
/// says. `exit`, `stdout` and `stderr` are the prototype's.
#[allow(clippy::too_many_arguments)]
fn as_the_prototype(
    ran: &Ran,
    exit: i32,
    stdout: &Json,
    stderr: &str,
    sentence: Sentence<'_>,
    root: &Path,
    ids: &Ids,
    what: &str,
) {
    assert_eq!(
        ran.exit,
        Some(exit),
        "{what}: the exit; stdout {:?}, stderr {:?}",
        ran.stdout,
        ran.stderr
    );
    match stdout {
        Json::Null => assert_eq!(ran.stdout, "", "{what}: stdout"),
        json => assert_eq!(
            printed(ran, root, ids, what),
            value(json),
            "{what}: the JSON"
        ),
    }
    let said = ids.recorded(&scrubbed(&ran.stderr, root));
    let prototype = SAID.iter().fold(stderr.to_owned(), |text, (theirs, ours)| {
        text.replace(theirs, ours)
    });
    match (exit, sentence) {
        (0, _) => assert_eq!(said, prototype, "{what}: stderr"),
        (2, _) => assert!(
            !said.trim().is_empty(),
            "{what}: the parser refused in silence"
        ),
        (_, Sentence::Whole) => assert_eq!(said, prototype, "{what}: the sentence"),
        (_, Sentence::Reason(reason)) => {
            for side in [&prototype, &said] {
                assert!(
                    side.starts_with(ERROR) && side.trim_end().ends_with(reason),
                    "{what}: {side:?} does not end with {reason:?}"
                );
            }
        }
        (_, Sentence::UpTo(marker)) => {
            let at = prototype.find(marker).unwrap_or_else(|| {
                panic!("{what}: no {marker:?} in the prototype's {prototype:?}")
            });
            let words = &prototype[..at + marker.len()];
            assert!(
                said.starts_with(ERROR) && said.starts_with(words),
                "{what}: the product said {said:?}, the prototype {prototype:?}"
            );
        }
    }
}

/// A writer's step through the product's command line: `args` after `moviola`, with the step's clock.
#[allow(clippy::too_many_arguments)]
fn writer_command(
    args: Vec<String>,
    expected: &Object,
    root: &Path,
    now: &str,
    ids: &mut Ids,
    learns: bool,
    what: &str,
) {
    let ran = launch(&args, root, now, None, &[]);
    match expected.get("error") {
        Some(_) => {
            let message = format!("{ERROR}{}\n", text(expected, "message"));
            let whole = Sentence::Whole;
            as_the_prototype(&ran, 1, &Json::Null, &message, whole, root, ids, what);
        }
        None => {
            let result = expected.value("result");
            if learns && ran.exit == Some(0) {
                let product: Value = serde_json::from_str(&ran.stdout)
                    .unwrap_or_else(|error| panic!("{what}: not JSON ({error}): {}", ran.stdout));
                ids.learn(
                    result.as_object().unwrap().value("id").as_str().unwrap(),
                    product["id"].as_str().unwrap(),
                    what,
                );
            }
            as_the_prototype(&ran, 0, result, "", Sentence::Whole, root, ids, what);
        }
    }
}

/// The fake `gh` of a step on the tracker.
struct FakeGh {
    path: PathBuf,
    /// The calls of this step alone.
    log: PathBuf,
    /// What every call says when the fixture is a tracker that does not answer.
    reason: Option<String>,
}

impl FakeGh {
    /// The fake that answers from the file `answers` of the fixtures, in a folder beside the case's: the case's files
    /// are compared, and it is not one of them.
    fn answering(answers: &str, root: &Path) -> FakeGh {
        common::built(&BINARIES);
        let answers = fixtures().join(answers);
        let (path, log) = fake_gh_for_run(&beside(root, ".gh"), &answers);
        let _ = fs::remove_file(&log);
        let reason = read_json::<Value>(&answers)["fail"]["error"]
            .as_str()
            .map(|error| error.trim().to_owned());
        FakeGh { path, log, reason }
    }

    /// The product read the tracker, and through this fake: its log has the prototype's first call, which is the first
    /// page of the list of every issue, or the failure of a tracker that does not answer. The calls after it are each
    /// side's own.
    fn was_called_for(&self, recorded: &Json, what: &str) {
        let calls = fs::read_to_string(&self.log).unwrap_or_default();
        let first = recorded.as_list().and_then(<[Json]>::first);
        let first = first.and_then(Json::as_str).unwrap_or_else(|| {
            panic!("{what}: the recording has no call of the prototype to the fake `gh`")
        });
        assert!(
            calls.lines().any(|call| call == first),
            "{what}: no {first:?} among the product's calls to the fake `gh`: {calls:?}"
        );
    }
}

/// A `command` step: the product's binary on the step's arguments in the product's names, with the issues of the case's
/// file or, for a step with `gh`, of the tracker.
fn command_step(step: &Object, recorded: &Object, root: &Path, ids: &mut Ids, what: &str) {
    let args: Vec<String> = step
        .value("args")
        .as_list()
        .unwrap()
        .iter()
        .map(|arg| {
            ids.product(
                &arg.as_str()
                    .unwrap()
                    .replace("<root>", &root.display().to_string()),
            )
        })
        .collect();
    let (args, now) = translated(&args);
    let env: Vec<(String, String)> = step
        .value("env")
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, value)| (name.to_owned(), value.as_str().unwrap().to_owned()))
        .collect();
    let stdin = step.value("stdin").as_str().map(|input| ids.product(input));
    let gh = step
        .get("gh")
        .map(|answers| FakeGh::answering(answers.as_str().unwrap(), root));
    let ran = launch_with(
        gh.as_ref()
            .map_or(Issues::File, |gh| Issues::Tracker(&gh.path)),
        &args,
        root,
        now.as_deref().unwrap_or(text(step, "now")),
        stdin.as_deref(),
        &env,
    );
    let exit = match recorded.value("exit") {
        Json::Int(code) => i32::try_from(*code).unwrap(),
        other => panic!("{what}: an exit {other:?}"),
    };
    let stdout = recorded.value("stdout");
    let makes = args.get(1).is_some_and(|word| word == "record")
        && args.get(2).is_some_and(|word| word == "milestone");
    if makes && exit == 0 && ran.exit == Some(0) {
        let product: Value = serde_json::from_str(&ran.stdout)
            .unwrap_or_else(|error| panic!("{what}: not JSON ({error}): {}", ran.stdout));
        ids.learn(
            stdout.as_object().unwrap().value("id").as_str().unwrap(),
            product["id"].as_str().unwrap(),
            what,
        );
    }
    let same_up_to = step.get("same_up_to").and_then(Json::as_str);
    let reason = gh.as_ref().and_then(|gh| gh.reason.as_deref());
    as_the_prototype(
        &ran,
        exit,
        stdout,
        recorded.value("stderr").as_str().unwrap(),
        match (same_up_to, reason) {
            (Some(words), _) => Sentence::UpTo(words),
            (None, Some(reason)) => Sentence::Reason(reason),
            (None, None) => Sentence::Whole,
        },
        root,
        ids,
        what,
    );
    if let Some(gh) = gh {
        gh.was_called_for(recorded.value("calls"), what);
    }
}

// ---------------------------------------------------------------- the steps

fn links() -> LinkSettings {
    LinkSettings {
        owner: Some("acme".to_owned()),
        repo: Some("tasks".to_owned()),
        project_url: Some("https://github.com/users/acme/projects/7".to_owned()),
        remote: None,
    }
}

fn objects(json: &Json) -> Vec<Object> {
    json.as_list()
        .unwrap()
        .iter()
        .map(|item| item.as_object().unwrap().clone())
        .collect()
}

fn random(step: &Object) -> u128 {
    match step.value("random") {
        Json::Int(value) => u128::try_from(*value).unwrap(),
        other => panic!("a random part {other:?}"),
    }
}

fn kind_word(kind: Option<DueKind>) -> Value {
    kind.map_or(Value::Null, |kind| serde_json::to_value(kind).unwrap())
}

/// A refused record: the same problems as the prototype's, by their place, in the same order. Their sentences are the
/// catalog's, which the command line shows.
fn same_problems(error: &RecordError, message: &str, what: &str) {
    let RecordError::Invalid(problems) = error else {
        panic!("{what}: the prototype refused the record, the product said {error}")
    };
    let lines: Vec<&str> = message
        .lines()
        .skip(1)
        .map(|line| line.trim_start_matches("  - "))
        .collect();
    assert_eq!(
        problems.len(),
        lines.len(),
        "{what}: the problems, the prototype's {lines:?}, the product's {problems:?}"
    );
    for (problem, line) in problems.iter().zip(&lines) {
        assert!(
            line.starts_with(&format!("{}:", problem.path))
                || line.starts_with(&format!("{} ", problem.path)),
            "{what}: the product's problem at {:?}, the prototype's {line:?}",
            problem.path
        );
    }
}

/// One step on the product, `via` the library or the command line. A step that writes the case's files, or runs the
/// prototype's command line, runs the same way in both.
fn step(step: &Object, expected: &Object, root: &Path, via: Via, ids: &mut Ids, what: &str) {
    let project = root.join("project");
    let now = || instant(text(step, "now"));
    let result =
        |json: Value| assert_eq!(json, value(expected.value("result")), "{what}: the result");
    let raised = |what_raised: &str| expected.get("error").map(|_| what_raised.to_owned());
    match (text(step, "op"), via) {
        ("git_init", _) => {
            fs::create_dir_all(project.join(".regia").join("report")).unwrap();
            assert!(git(&project, &["init", "-q"], None).status.success());
            fs::write(project.join("a.txt"), "a").unwrap();
            result(value(&commit_all(
                &project,
                "SOGGETTO-RISERVATO",
                FIRST_COMMIT,
            )));
        }
        ("commit", _) => {
            fs::write(project.join(text(step, "path")), text(step, "text")).unwrap();
            result(value(&commit_all(
                &project,
                text(step, "message"),
                text(step, "date"),
            )));
        }
        ("write", _) => {
            let path = root.join(ids.product(text(step, "path")));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, ids.product(text(step, "text"))).unwrap();
        }
        ("issues", _) => fs::write(issues_file(root), pyjson::dumps(step.value("issues"))).unwrap(),
        ("command", _) => command_step(
            step,
            expected.value("result").as_object().unwrap(),
            root,
            ids,
            what,
        ),
        ("registra", Via::Library) => {
            let request = MilestoneRequest {
                project: PROJECT,
                folder: &project,
                record: step.value("record"),
                ts: step.value("ts").as_str(),
                now: now(),
                random: random(step),
                git: &TestGit,
            };
            match (
                moviola::record_milestone(&request),
                raised("ErroreValidazione"),
            ) {
                (Ok(done), None) => result(in_the_prototype_s_names(
                    serde_json::to_value(done).unwrap(),
                    root,
                )),
                (Err(error), Some(_)) => same_problems(&error, text(expected, "message"), what),
                (Ok(done), Some(_)) => panic!(
                    "{what}: the prototype refused, the product wrote {}",
                    done.id
                ),
                (Err(error), None) => {
                    panic!("{what}: the product refused where the prototype wrote: {error}")
                }
            }
        }
        ("direzione", Via::Library) => match (
            moviola::record_direction(&project, step.value("record")),
            expected.get("error"),
        ) {
            (Ok(done), None) => result(in_the_prototype_s_names(
                serde_json::to_value(done).unwrap(),
                root,
            )),
            (Err(error), Some(_)) => same_problems(&error, text(expected, "message"), what),
            (Ok(done), Some(_)) => panic!(
                "{what}: the prototype refused, the product wrote {}",
                done.id
            ),
            (Err(error), None) => {
                panic!("{what}: the product refused where the prototype wrote: {error}")
            }
        },
        ("annulla", Via::Library) => match (
            moviola::undo(PROJECT, &project, text(step, "id")),
            expected.get("error"),
        ) {
            (Ok(done), None) => result(in_the_prototype_s_names(
                serde_json::to_value(done).unwrap(),
                root,
            )),
            (Err(RecordError::Invalid(_)), Some(_)) => {
                panic!("{what}: a refusal of a record, where the prototype refused the undo")
            }
            (Err(_), Some(_)) => {}
            (Ok(done), Some(_)) => panic!(
                "{what}: the prototype refused, the product undid {}",
                done.undone
            ),
            (Err(error), None) => {
                panic!("{what}: the product refused where the prototype undid: {error}")
            }
        },
        ("due", Via::Library) => {
            let issues = objects(step.value("issues"));
            let manual = matches!(step.value("manual"), Json::Bool(true));
            let due = moviola::due(
                PROJECT,
                &project,
                &issues,
                manual,
                now(),
                DueSettings::default(),
                &links(),
                &TestGit,
            )
            .unwrap_or_else(|error| panic!("{what}: {error}"));
            let recorded = value(expected.value("result"));
            let product = in_the_prototype_s_names(
                json!({"due": due.due, "kind": kind_word(due.kind)}),
                root,
            );
            assert_eq!(
                product,
                json!({"dovuto": recorded["dovuto"], "tipo": recorded["tipo"]}),
                "{what}"
            );
        }
        ("raccogli", Via::Library) => {
            let issues = objects(step.value("issues"));
            let facts = moviola::collect(
                PROJECT,
                &project,
                step.value("since").as_str(),
                &issues,
                now(),
                &links(),
                &TestGit,
            )
            .unwrap_or_else(|error| panic!("{what}: {error}"));
            result(in_the_prototype_s_names(
                serde_json::to_value(facts).unwrap(),
                root,
            ));
        }
        ("registra", Via::Command) => {
            let file = beside(root, ".record.json");
            fs::write(&file, ids.product(&pyjson::dumps(step.value("record")))).unwrap();
            let mut args = words(&[
                "moviola",
                "record",
                "milestone",
                "--project",
                PROJECT,
                "--file",
            ]);
            args.push(file.display().to_string());
            if let Some(ts) = step.value("ts").as_str() {
                args.extend(words(&["--ts", ts]));
            }
            writer_command(args, expected, root, text(step, "now"), ids, true, what);
        }
        ("direzione", Via::Command) => {
            let file = beside(root, ".record.json");
            fs::write(&file, ids.product(&pyjson::dumps(step.value("record")))).unwrap();
            let mut args = words(&[
                "moviola",
                "record",
                "direction",
                "--project",
                PROJECT,
                "--file",
            ]);
            args.push(file.display().to_string());
            writer_command(
                args,
                expected,
                root,
                "2026-10-20T12:00:00Z",
                ids,
                false,
                what,
            );
        }
        ("annulla", Via::Command) => {
            let mut args = words(&["moviola", "record", "undo", "--project", PROJECT]);
            args.push(ids.product(text(step, "id")));
            writer_command(
                args,
                expected,
                root,
                "2026-10-20T12:00:00Z",
                ids,
                false,
                what,
            );
        }
        (op @ ("due" | "raccogli"), Via::Command) => {
            let file = beside(root, ".step-issues.json");
            fs::write(&file, pyjson::dumps(step.value("issues"))).unwrap();
            let mut args = words(&[
                "moviola",
                if op == "due" { "due" } else { "collect" },
                "--project",
                PROJECT,
                "--tracker",
            ]);
            args.push(file.display().to_string());
            if matches!(step.value("manual"), Json::Bool(true)) {
                args.push("--manual".to_owned());
            }
            if let Some(since) = step.value("since").as_str() {
                args.extend(["--since".to_owned(), ids.product(since)]);
            }
            writer_command(args, expected, root, text(step, "now"), ids, false, what);
        }
        (other, _) => panic!("a step the oracle does not know: {other}"),
    }
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

/// The folder of a case for the product, emptied.
fn case_folder(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("moviola-write")
        .join(name);
    if root.exists() {
        remove(&root);
    }
    fs::create_dir_all(&root).unwrap();
    root
}

/// `remove_dir_all` that also removes the read-only files of `.git`, which Windows refuses to remove as they are.
fn remove(dir: &Path) {
    for entry in walk(dir) {
        let mut permissions = fs::metadata(&entry).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        let _ = fs::set_permissions(&entry, permissions);
    }
    fs::remove_dir_all(dir).unwrap();
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(walk(&path));
        }
        out.push(path);
    }
    out
}

/// Runs the recorded case `name` on the product, step by step, `via` the library or the command line, each way in a
/// folder of its own, and says where it first differs.
fn run(name: &str, via: Via) {
    let recording = recording();
    let case = cases(&recording)
        .iter()
        .find(|case| case.as_object().unwrap().value("name").as_str() == Some(name))
        .unwrap_or_else(|| panic!("no case {name} in the recording"))
        .as_object()
        .unwrap();
    let root = case_folder(&match via {
        Via::Library => name.to_owned(),
        Via::Command => format!("{name}.command"),
    });
    let registry = json!([{"id": PROJECT, "cartella": root.join("project").display().to_string()}]);
    fs::write(registry_file(&root), registry.to_string()).unwrap();
    let mut ids = Ids::default();
    for (at, recorded) in case.value("steps").as_list().unwrap().iter().enumerate() {
        let recorded = recorded.as_object().unwrap();
        let expected = recorded.value("expected").as_object().unwrap();
        let what = format!("{name}, step {at} ({}, {via:?})", text(recorded, "op"));
        step(recorded, expected, &root, via, &mut ids, &what);
        let files: BTreeMap<String, String> = expected
            .value("files")
            .as_object()
            .unwrap()
            .iter()
            .map(|(path, text)| (path.to_owned(), text.as_str().unwrap().to_owned()))
            .collect();
        let actual: BTreeMap<String, String> = snapshot(&root)
            .into_iter()
            .map(|(path, text)| (ids.recorded(&path), ids.recorded(&text)))
            .collect();
        let names = |files: &BTreeMap<String, String>| files.keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&actual), names(&files), "{what}: the files");
        for (path, text) in &files {
            assert_eq!(&actual[path], text, "{what}: the bytes of {path}");
        }
    }
}

macro_rules! cases {
    ($($test:ident => $name:literal,)*) => {
        $(
            #[test]
            fn $test() {
                run($name, Via::Library);
            }
        )*

        /// Every case once more through the product's command line.
        mod through_the_command {
            use super::{Via, run};
            $(
                #[test]
                fn $test() {
                    run($name, Via::Command);
                }
            )*
        }

        /// Every case of the recording has its test here, and every test its case.
        #[test]
        fn every_recorded_case_has_a_test() {
            let recording = recording();
            let mut recorded: Vec<&str> = cases(&recording).iter().map(|case| case.as_object().unwrap().value("name").as_str().unwrap()).collect();
            let mut listed = vec![$($name),*];
            recorded.sort_unstable();
            listed.sort_unstable();
            assert_eq!(recorded, listed);
        }
    };
}

cases! {
    due_first_snapshot_periodic_with_changes => "due-first-snapshot-periodic-with-changes",
    due_no_change_is_not_due => "due-no-change-is-not-due",
    due_daily_cap_and_the_next_day => "due-daily-cap-and-the-next-day",
    due_an_exception_passes_the_cap => "due-an-exception-passes-the-cap",
    due_a_failed_report_once_cited_does_not_return => "due-a-failed-report-once-cited-does-not-return",
    due_a_stall_once => "due-a-stall-once",
    due_the_cap_of_rounds_from_the_aggregates => "due-the-cap-of-rounds-from-the-aggregates",
    due_end_of_phase_when_a_parent_closes => "due-end-of-phase-when-a-parent-closes",
    due_manual_does_not_stop_at_the_cap => "due-manual-does-not-stop-at-the-cap",
    cli_due_from_the_command_line => "cli-due-from-the-command-line",
    collect_pointers_since_the_last_milestone => "collect-pointers-since-the-last-milestone",
    collect_since_a_date_and_without_a_milestone => "collect-since-a-date-and-without-a-milestone",
    collect_a_decision_moved_to_the_archive => "collect-a-decision-moved-to-the-archive",
    cli_collect_since_not_valid => "cli-collect-since-not-valid",
    cli_collect_from_the_command_line => "cli-collect-from-the-command-line",
    record_writes_milestone_sidecar_and_process => "record-writes-milestone-sidecar-and-process",
    record_process_null_without_aggregates => "record-process-null-without-aggregates",
    record_refuses_numeric_fields => "record-refuses-numeric-fields",
    record_refuses_urls_in_text => "record-refuses-urls-in-text",
    record_in_brief_optional_in_the_sidecar => "record-in-brief-optional-in-the-sidecar",
    record_without_in_brief_the_sidecar_has_none => "record-without-in-brief-the-sidecar-has-none",
    record_in_brief_of_the_wrong_type => "record-in-brief-of-the-wrong-type",
    record_refuses_what_the_schema_does_not_allow => "record-refuses-what-the-schema-does-not-allow",
    record_refuses_missing_references => "record-refuses-missing-references",
    record_parents_required_after_the_first => "record-parents-required-after-the-first",
    cli_record_a_clear_message_and_exit_1 => "cli-record-a-clear-message-and-exit-1",
    record_opens_a_direction_and_records_a_direction => "record-opens-a-direction-and-records-a-direction",
    undo_removes_everything_and_refuses_parents => "undo-removes-everything-and-refuses-parents",
    own_a_direction_created_then_its_opener_undone => "own-a-direction-created-then-its-opener-undone",
    cli_own_errors_of_the_writers => "cli-own-errors-of-the-writers",
    cli_own_due_caps_from_the_environment => "cli-own-due-caps-from-the-environment",
    cli_own_due_from_the_tracker => "cli-own-due-from-the-tracker",
    cli_own_collect_from_the_tracker => "cli-own-collect-from-the-tracker",
    cli_own_a_tracker_that_does_not_answer => "cli-own-a-tracker-that-does-not-answer",
}

/// The recording's dossier has the same first commit as the one the product's side makes.
#[test]
fn the_fixture_s_first_commit_is_the_recorded_one() {
    let root = case_folder("head");
    let project = root.join("project");
    fs::create_dir_all(&project).unwrap();
    assert!(git(&project, &["init", "-q"], None).status.success());
    fs::write(project.join("a.txt"), "a").unwrap();
    assert_eq!(
        value(&commit_all(&project, "SOGGETTO-RISERVATO", FIRST_COMMIT)),
        value(recording().as_object().unwrap().value("head"))
    );
}

/// The copy of the prototype in `REGIA_HOME`.
fn prototype() -> PathBuf {
    let home = std::env::var_os(prototype_env_var("HOME"))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let home = home.unwrap_or_else(|| {
        panic!(
            "set {} to a copy of the prototype's tools/",
            prototype_env_var("HOME")
        )
    });
    assert!(
        home.join("tools")
            .join("moviola")
            .join("registra.py")
            .is_file(),
        "no tools/moviola/registra.py in {}",
        home.display()
    );
    home
}

#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_prototype_gives_the_recorded_answers() {
    let home = prototype();
    let script = workspace_root()
        .join("crates")
        .join("regia-conformance")
        .join("oracle")
        .join("moviola_write_oracle.py");
    let work = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("moviola-write-oracle");
    if work.exists() {
        remove(&work);
    }
    // The oracle's steps on the tracker look `gh` up on PATH, where the harness's fake comes first. Until a step names its
    // answers, that `gh` is one of a tracker that does not answer.
    common::built(&BINARIES);
    let state = work.join("state");
    fs::create_dir_all(&state).unwrap();
    let interpreter = Pin::resolve(Program::Python).expect("a Python interpreter");
    let mut argv: Vec<String> = python::FLAGS.map(str::to_owned).to_vec();
    argv.extend([script.display().to_string(), work.display().to_string()]);
    let launch = regia_exec::harness::program(&interpreter, &argv, &home).limits(PROTOTYPE_LIMITS);
    let output = fixture_for_python(launch, &fixtures().join("responses-down.json"), &state)
        .env(&prototype_env_var("HOME"), &home)
        .run()
        .expect("run the oracle");
    let stdout = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let recorded = fixtures().join("oracle.json");
    if std::env::var_os("RECORD_MOVIOLA_WRITE").is_some() {
        fs::write(&recorded, &stdout).unwrap();
    }
    let answers: Value = serde_json::from_str(&stdout).unwrap();
    let kept: Value = serde_json::from_str(&fs::read_to_string(&recorded).unwrap()).unwrap();
    assert_eq!(
        answers, kept,
        "the prototype's answers changed: record them again"
    );
}

/// #492, Acceptance 2, through the product's command line: a milestone recorded with `moviola record milestone`, the
/// state file modified meanwhile by a step of the orchestrator that is not over, then the chronicler's commit,
/// `moviola commit`. After it the moviola's folder is clean, its files are on the dossier's remote, the commit names
/// the milestone and holds nothing else, and the state file is still modified, out of the commit.
#[test]
fn after_the_chronicler_s_commit_the_moviola_s_folder_is_clean() {
    let root = case_folder("chronicler-s-commit");
    let (project, remote) = (root.join("project"), root.join("remote.git"));
    fs::create_dir_all(&remote).unwrap();
    fs::create_dir_all(project.join(".regia")).unwrap();
    let remote_path = remote.display().to_string();
    for (folder, args) in [
        (&remote, &["init", "-q", "--bare", "-b", "main"][..]),
        (&project, &["init", "-q", "-b", "main"]),
    ] {
        assert!(git(folder, args, None).status.success(), "git {args:?}");
    }
    // The product's git passes on no identity of the environment: the dossier's own configuration gives it, with no
    // signing, no hooks and no line-break conversion, as in regia-git's tests.
    for (key, value) in [
        ("user.name", "t"),
        ("user.email", "t@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
        ("core.hooksPath", ".git/no-hooks"),
    ] {
        assert!(
            git(&project, &["config", key, value], None)
                .status
                .success(),
            "git config {key}"
        );
    }
    fs::write(project.join(".regia").join("stato.md"), "v0\n").unwrap();
    commit_all(&project, "first", FIRST_COMMIT);
    for args in [
        &["remote", "add", "origin", remote_path.as_str()][..],
        &["push", "-q", "-u", "origin", "main"],
    ] {
        let output = git(&project, args, None);
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::write(
        registry_file(&root),
        json!([{"id": PROJECT, "cartella": project.display().to_string()}]).to_string(),
    )
    .unwrap();
    let recording = recording();
    let case = cases(&recording)
        .iter()
        .map(|case| case.as_object().unwrap())
        .find(|case| case.value("name").as_str() == Some("record-process-null-without-aggregates"))
        .unwrap();
    let step = case
        .value("steps")
        .as_list()
        .unwrap()
        .iter()
        .map(|step| step.as_object().unwrap())
        .find(|step| text(step, "op") == "registra")
        .unwrap();
    let record = root.join("m.json");
    fs::write(&record, value(step.value("record")).to_string()).unwrap();
    let now = "2026-10-20T12:00:00Z";

    let recorded = launch(
        &words(&[
            "moviola",
            "record",
            "milestone",
            "--project",
            PROJECT,
            "--file",
            &record.display().to_string(),
        ]),
        &root,
        now,
        None,
        &[],
    );
    assert_eq!(recorded.exit, Some(0), "{}", recorded.stderr);
    let id = serde_json::from_str::<Value>(&recorded.stdout).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    fs::write(
        project.join(".regia").join("stato.md"),
        "v1: a step is writing it\n",
    )
    .unwrap();
    let committed = launch(
        &words(&["moviola", "commit", "--project", PROJECT]),
        &root,
        now,
        None,
        &[],
    );
    assert_eq!(committed.exit, Some(0), "{}", committed.stderr);
    let out: Value = serde_json::from_str(&committed.stdout).unwrap();
    assert_eq!(
        (
            &out["ok"],
            &out["project"],
            &out["dossier"]["outcome"],
            &out["dossier"]["ahead"]
        ),
        (&json!(true), &json!(PROJECT), &json!("pushed"), &json!(0)),
        "{out}"
    );

    let read = |args: &[&str]| stdout_of(git(&project, args, None)).unwrap();
    assert_eq!(
        read(&[
            "status",
            "--porcelain",
            "--untracked-files=all",
            "--",
            ".regia/moviola"
        ]),
        "",
        "the moviola's folder is clean"
    );
    assert_eq!(
        read(&["status", "--porcelain", "--untracked-files=all"]),
        " M .regia/stato.md\n",
        "the state file stays as the step left it"
    );
    let mut files: Vec<String> = read(&["show", "--name-only", "--format=", "HEAD"])
        .lines()
        .map(str::to_owned)
        .collect();
    files.sort();
    assert_eq!(
        files,
        [
            ".regia/moviola/milestones.jsonl".to_owned(),
            format!(".regia/moviola/snapshot/{id}.json")
        ]
    );
    assert_eq!(
        out["dossier"]["files"],
        json!([
            ".regia/moviola/milestones.jsonl",
            format!(".regia/moviola/snapshot/{id}.json")
        ])
    );
    assert_eq!(
        read(&["log", "-1", "--format=%s"]).trim_end(),
        format!("{PROJECT}: moviola {id}")
    );
    assert_eq!(
        read(&["rev-parse", "HEAD"]),
        stdout_of(git(&remote, &["rev-parse", "main"], None)).unwrap(),
        "on the remote"
    );
    assert_eq!(
        out["dossier"]["sha"],
        json!(read(&["rev-parse", "HEAD"]).trim_end())
    );

    let again = launch(
        &words(&["moviola", "commit", "--project", PROJECT]),
        &root,
        now,
        None,
        &[],
    );
    let again: Value = serde_json::from_str(&again.stdout).unwrap();
    assert_eq!(
        again["dossier"]["outcome"],
        json!("nothing"),
        "nothing left to commit: {again}"
    );
}

// ---------------------------------------------------------------- V15: writers at the same time

/// How many processes of the product write the moviola at once.
const WRITERS: u32 = 6;

/// One record of the raw store for `task`, in the prototype's keys (`fixtures/moviola-consolidate`).
fn activity(task: u32) -> Value {
    json!({
        "schema": "moviola.attivita/v0", "ts_inizio": "2026-10-14T17:43:17Z", "ts_fine": "2026-10-14T17:46:53Z",
        "progetto": PROJECT, "attribuzione": "dispatch", "task": task, "ruolo": "worker", "agente": "claude",
        "modello": "sonnet", "effort": "high", "sessione": format!("orca-ctx_{task}"), "lanciata_da": "orch-1",
        "fonte": "orca-dispatch", "dispatch": format!("ctx_{task}"), "transcript": format!("t{task}.jsonl"),
        "token": {"in": 10, "out": 100}, "esito": "done", "retry_of": null
    })
}

/// Each line of `file`, which must be a whole JSON object: none split, none half written.
fn whole_lines(file: &Path) -> Vec<Value> {
    let text = fs::read_to_string(file).unwrap();
    text.lines()
        .map(|line| {
            serde_json::from_str::<Value>(line)
                .unwrap_or_else(|error| panic!("a broken line {line:?}: {error}"))
        })
        .collect()
}

/// Nothing of a writer is left in the moviola's folder: no lock, no file half written.
fn no_writer_left(moviola: &Path) {
    for path in walk(moviola) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            !moviola::is_transient(&name),
            "left behind: {}",
            path.display()
        );
    }
}

/// V15 (b) of the threat model, T12: processes of the product write `aggregati.jsonl` at the same time, each from a
/// raw store of its own with one task, and each the store's own state file. With the moviola's lock each reads,
/// changes and writes the rows in turn: no row is lost, none is split, and no lock or temporary file is left.
#[test]
fn v15_writers_of_the_aggregates_at_the_same_time_lose_no_row() {
    let root = case_folder("v15-aggregates");
    fs::create_dir_all(root.join("project").join(".regia")).unwrap();
    fs::write(
        registry_file(&root),
        json!([{"id": PROJECT, "cartella": root.join("project").display().to_string()}])
            .to_string(),
    )
    .unwrap();
    for task in 1..=WRITERS {
        let store = root.join(format!("store-{task}"));
        fs::create_dir_all(&store).unwrap();
        fs::write(store.join("2026-10.jsonl"), format!("{}\n", activity(task))).unwrap();
    }
    common::built(&BINARIES);
    let args = words(&["moviola", "consolidate", "--project", PROJECT]);
    let runs: Vec<Ran> = std::thread::scope(|scope| {
        let writers: Vec<_> = (1..=WRITERS)
            .map(|task| {
                let env = vec![(
                    moviola::folder_variable().to_owned(),
                    root.join(format!("store-{task}")).display().to_string(),
                )];
                let (args, root) = (&args, &root);
                scope.spawn(move || launch(args, root, "2026-10-19T00:00:00Z", None, &env))
            })
            .collect();
        writers
            .into_iter()
            .map(|writer| writer.join().unwrap())
            .collect()
    });
    for ran in &runs {
        assert_eq!(ran.exit, Some(0), "{}", ran.stderr);
    }
    let moviola = root.join("project").join(".regia").join("moviola");
    let mut tasks: Vec<u64> = whole_lines(&moviola.join("aggregati.jsonl"))
        .iter()
        .map(|row| row["task"].as_u64().unwrap())
        .collect();
    tasks.sort_unstable();
    assert_eq!(
        tasks,
        (1..=u64::from(WRITERS)).collect::<Vec<_>>(),
        "a row of each writer"
    );
    no_writer_left(&moviola);
}

/// V15 on the milestones: processes of the product record a milestone each at the same time, after the first. Each
/// line is there and whole, each milestone has its notes, and no lock or temporary file is left.
#[test]
fn v15_writers_of_the_milestones_at_the_same_time_lose_no_line() {
    let root = case_folder("v15-milestones");
    fs::create_dir_all(root.join("project").join(".regia")).unwrap();
    fs::write(
        registry_file(&root),
        json!([{"id": PROJECT, "cartella": root.join("project").display().to_string()}])
            .to_string(),
    )
    .unwrap();
    let recording = recording();
    let case = cases(&recording)
        .iter()
        .map(|case| case.as_object().unwrap())
        .find(|case| case.value("name").as_str() == Some("record-process-null-without-aggregates"))
        .unwrap();
    let step = case
        .value("steps")
        .as_list()
        .unwrap()
        .iter()
        .map(|step| step.as_object().unwrap())
        .find(|step| text(step, "op") == "registra")
        .unwrap();
    let mut record = value(step.value("record"));
    let now = "2026-10-20T12:00:00Z";
    let file = root.join("first.json");
    fs::write(&file, record.to_string()).unwrap();
    let first = launch(
        &words(&[
            "moviola",
            "record",
            "milestone",
            "--project",
            PROJECT,
            "--file",
            &file.display().to_string(),
        ]),
        &root,
        now,
        None,
        &[],
    );
    assert_eq!(first.exit, Some(0), "{}", first.stderr);
    let first = serde_json::from_str::<Value>(&first.stdout).unwrap()["id"].clone();
    record["genitori"] = json!([first]);
    let file = root.join("next.json");
    fs::write(&file, record.to_string()).unwrap();
    let args = words(&[
        "moviola",
        "record",
        "milestone",
        "--project",
        PROJECT,
        "--file",
        &file.display().to_string(),
    ]);
    let runs: Vec<Ran> = std::thread::scope(|scope| {
        let writers: Vec<_> = (1..=WRITERS)
            .map(|_| scope.spawn(|| launch(&args, &root, now, None, &[])))
            .collect();
        writers
            .into_iter()
            .map(|writer| writer.join().unwrap())
            .collect()
    });
    let mut ids = vec![first.as_str().unwrap().to_owned()];
    for ran in &runs {
        assert_eq!(ran.exit, Some(0), "{}", ran.stderr);
        ids.push(
            serde_json::from_str::<Value>(&ran.stdout).unwrap()["id"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    let moviola = root.join("project").join(".regia").join("moviola");
    let mut written: Vec<String> = whole_lines(&moviola.join("milestones.jsonl"))
        .iter()
        .map(|line| line["id"].as_str().unwrap().to_owned())
        .collect();
    written.sort();
    ids.sort();
    assert_eq!(written, ids, "a line of each writer");
    for id in &ids {
        assert!(
            moviola
                .join("snapshot")
                .join(format!("{id}.json"))
                .is_file(),
            "the notes of {id}"
        );
    }
    no_writer_left(&moviola);
}
