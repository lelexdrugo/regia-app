//! `moviola export` against the prototype's `esporta`: the cases of `fixtures/moviola-export/`,
//! recorded on the prototype by `oracle/moviola_export_oracle.py`, replayed on the product step by step. A document
//! must be the prototype's, byte for byte, in the Italian catalog; an error must be its sentence; a run of the command
//! line must give its exit, its stdout and stderr, and the file it wrote. Every case is a test of its own, named as the
//! case with `_` for `-`. The ignored test runs the oracle again on a copy of the prototype:
//!
//! ```text
//! REGIA_HOME=<copy> cargo test -p regia-conformance --test moviola_export -- --ignored
//! REGIA_HOME=<copy> RECORD_MOVIOLA_EXPORT=1 cargo test -p regia-conformance --test moviola_export -- --ignored
//! ```
//!
//! The case's dossier is a git repository made with the same commands and no configuration of the machine on both
//! sides, so its commit has the recorded hash. Its folder is `<root>` in every recorded text, written with `/`; an
//! error that names a folder the prototype joined with the system's separator is compared with `/` on both sides.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{lf, own_folders, regia_binary, workspace_root};
use regia_core::moviola::{self, ExportRequest, LinkSettings, ProjectGit};
use regia_exec::{Output, Pin, Program, python};
use regia_facade::PROTOTYPE_LIMITS;
use regia_i18n::{Catalog, Language};
use regia_identity::{env_var, prototype_env_var};
use regia_runtime::{export_error, export_words};
use serde_json::Value;

mod common;
use common::Bin;

const BINARIES: [Bin; 1] = [Bin {
    package: "regia-cli",
    name: regia_identity::BIN_NAME,
}];

/// Git with no configuration of the machine, as the oracle runs it: the same commit, and hash, on both sides.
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
const FIRST_COMMIT: &str = "2026-10-14T09:00:00Z";
const REMOTE: &str = "https://user:segreto@github.com/acme/prova.git";
const HEAD: &str = "<head>";
const ROOT: &str = "<root>";

/// The prototype's arguments, in the product's ratified names (`--from`, `--to`, `--direction`, `--output`).
const ARGUMENTS: [(&str, &[&str]); 8] = [
    ("esporta", &["moviola", "export"]),
    ("--progetto", &["--project"]),
    ("--registro", &["--registry"]),
    ("--cartella", &["--folder"]),
    ("--dal", &["--from"]),
    ("--al", &["--to"]),
    ("--direzione", &["--direction"]),
    ("--uscita", &["--output"]),
];

/// The keys of the summary of `--output`: the prototype's, then the product's provisional ones.
const SUMMARY: [(&str, &str); 4] = [
    ("uscita", "output"),
    ("sha256", "sha256"),
    ("milestone", "milestones"),
    ("byte", "bytes"),
];

fn fixtures() -> PathBuf {
    workspace_root().join("fixtures").join("moviola-export")
}

fn recording() -> Value {
    serde_json::from_str(&fs::read_to_string(fixtures().join("oracle.json")).unwrap()).unwrap()
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` of a step"))
}

fn case_folder(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("moviola-export")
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

// ---------------------------------------------------------------- git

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
        .then(|| String::from_utf8(output.stdout).unwrap().trim().to_owned())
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
    }
}

// ---------------------------------------------------------------- the product

/// A case being replayed: its folder, and the hash of its first commit.
struct Replay {
    root: PathBuf,
    head: Option<String>,
}

impl Replay {
    fn project(&self) -> PathBuf {
        self.root.join("project")
    }

    fn root_text(&self) -> String {
        self.root.display().to_string().replace('\\', "/")
    }

    /// A step's text with the case's folder and the first commit's hash.
    fn text(&self, text: &str) -> String {
        let text = text.replace(ROOT, &self.root_text());
        match &self.head {
            Some(head) => text.replace(HEAD, head),
            None => text,
        }
    }

    /// A text of the product, the case's folder as `<root>`, both ways it is written.
    fn said(&self, text: &str) -> String {
        text.replace(&self.root.display().to_string(), ROOT)
            .replace(&self.root_text(), ROOT)
    }

    /// The bytes of the moviola's files, which no export changes.
    fn moviola(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let dir = self.project().join(".regia").join("moviola");
        if !dir.is_dir() {
            return BTreeMap::new();
        }
        walk(&dir)
            .into_iter()
            .filter(|path| path.is_file())
            .map(|path| {
                let bytes = fs::read(&path).unwrap();
                (path, bytes)
            })
            .collect()
    }

    fn step(&mut self, step: &Value, what: &str) {
        let project = self.project();
        match text(step, "op") {
            "git_init" => {
                for sub in [["report", ""], ["journal", ""], ["moviola", "snapshot"]] {
                    fs::create_dir_all(project.join(".regia").join(sub[0]).join(sub[1])).unwrap();
                }
                assert!(git(&project, &["init", "-q"], None).status.success());
                assert!(
                    git(&project, &["remote", "add", "origin", REMOTE], None)
                        .status
                        .success()
                );
                fs::write(project.join("a.txt"), "a").unwrap();
                assert!(git(&project, &["add", "-A"], None).status.success());
                assert!(
                    git(&project, &["commit", "-q", "-m", "c"], Some(FIRST_COMMIT))
                        .status
                        .success()
                );
                let head = stdout_of(git(&project, &["rev-parse", "HEAD"], None)).unwrap();
                assert_eq!(head, text(step, "expected"), "{what}: the first commit");
                self.head = Some(head);
            }
            "write" => {
                let path = self.root.join(text(step, "path"));
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, self.text(text(step, "text"))).unwrap();
            }
            "remove" => fs::remove_file(self.root.join(text(step, "path"))).unwrap(),
            "export" => self.export(step, what),
            "command" => self.command(step, what),
            other => panic!("{what}: unknown step {other}"),
        }
    }

    fn export(&self, step: &Value, what: &str) {
        let project = self.project();
        let links = &step["links"];
        let given = |key: &str| links[key].as_str().map(str::to_owned);
        let remote = match links["remote"].as_str() {
            Some("<git>") => stdout_of(git(&project, &["remote", "get-url", "origin"], None))
                .and_then(|url| moviola::normalize_remote(&url)),
            other => other.map(str::to_owned),
        };
        let settings = LinkSettings {
            owner: given("owner"),
            repo: given("repo"),
            project_url: None,
            remote,
        };
        let args = &step["args"];
        let request = ExportRequest {
            project: "prova",
            folder: &project,
            from: args["dal"].as_str(),
            to: args["al"].as_str(),
            direction: args["direzione"].as_str(),
        };
        let catalog = Catalog::new(Language::It);
        let before = self.moviola();
        let got = moviola::export(&request, &settings, &TestGit, &export_words(&catalog));
        assert_eq!(
            self.moviola(),
            before,
            "{what}: the export wrote in the moviola"
        );
        let expected = &step["expected"];
        match (got, expected["text"].as_str()) {
            (Ok(document), Some(text)) => {
                assert_eq!(self.said(&document), text, "{what}: the document");
            }
            (Err(error), None) => assert_eq!(
                self.said(&export_error(&error, &catalog))
                    .replace('\\', "/"),
                text(expected, "error").replace('\\', "/"),
                "{what}: the error"
            ),
            (got, _) => panic!("{what}: {got:?} where the prototype gave {expected}"),
        }
    }

    fn command(&self, step: &Value, what: &str) {
        common::built(&BINARIES);
        let mut args = Vec::new();
        for arg in step["argv"].as_array().unwrap() {
            let arg = arg.as_str().unwrap();
            match ARGUMENTS.iter().find(|(prototype, _)| *prototype == arg) {
                Some((_, product)) => args.extend(product.iter().map(|word| (*word).to_owned())),
                None => args.push(self.text(arg)),
            }
        }
        let launch = own_folders(
            regia_exec::harness::launch(&regia_binary(), &args, &self.root),
            &self.root.join("rt"),
        )
        .env(&env_var("LANG"), "it")
        .env(&prototype_env_var("HOME"), self.root.join("home"))
        .without(moviola::registry_variable());
        let launch = GIT_ENV
            .iter()
            .fold(launch, |launch, (name, value)| launch.env(name, value));
        let output = launch.run().expect("run the product's binary");
        let stdout = self.said(&lf(&String::from_utf8(output.stdout).unwrap()));
        let stderr = self.said(&lf(&String::from_utf8(output.stderr).unwrap()));
        let expected = &step["expected"];
        assert_eq!(
            output.status.code(),
            expected["exit"].as_i64().map(|code| code as i32),
            "{what}: the exit; stderr {stderr}"
        );
        let recorded = text(expected, "stdout");
        match serde_json::from_str::<Value>(recorded) {
            Ok(Value::Object(summary)) => {
                let product: Value = serde_json::from_str(&stdout)
                    .unwrap_or_else(|_| panic!("{what}: not JSON: {stdout}"));
                let mapped: serde_json::Map<String, Value> = summary
                    .into_iter()
                    .map(|(key, value)| {
                        let name = SUMMARY
                            .iter()
                            .find(|(prototype, _)| *prototype == key)
                            .unwrap_or_else(|| panic!("{what}: the key {key}"))
                            .1;
                        (name.to_owned(), value)
                    })
                    .collect();
                assert_eq!(product, Value::Object(mapped), "{what}: the summary");
            }
            _ => assert_eq!(stdout, recorded, "{what}: stdout"),
        }
        assert_eq!(
            stderr.replace('\\', "/"),
            text(expected, "stderr").replace('\\', "/"),
            "{what}: stderr"
        );
        for (path, text) in expected["files"].as_object().unwrap() {
            let written = fs::read_to_string(self.root.join(path)).unwrap();
            assert_eq!(written, text.as_str().unwrap(), "{what}: {path}");
        }
    }
}

/// The recorded case `name`, replayed on the product.
fn replay(name: &str) {
    let recording = recording();
    let case = recording["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let mut replay = Replay {
        root: case_folder(name),
        head: None,
    };
    for (index, step) in case["steps"].as_array().unwrap().iter().enumerate() {
        replay.step(step, &format!("{name}, step {}", index + 1));
    }
    remove(&replay.root);
}

macro_rules! cases {
    ($($test:ident => $name:literal,)*) => {
        const NAMES: &[&str] = &[$($name),*];
        $(
            #[test]
            fn $test() {
                replay($name);
            }
        )*
    };
}

cases! {
    content_every_milestone_once_in_order => "content-every-milestone-once-in-order",
    content_the_parent_before_the_child_at_the_same_instant => "content-the-parent-before-the-child-at-the-same-instant",
    content_parents_branches_and_rejoins => "content-parents-branches-and-rejoins",
    content_a_section_for_each_direction => "content-a-section-for-each-direction",
    content_references => "content-references",
    content_a_removed_report_is_not_on_this_machine => "content-a-removed-report-is-not-on-this-machine",
    content_an_absent_commit_and_snapshot => "content-an-absent-commit-and-snapshot",
    content_in_brief_from_the_sidecar => "content-in-brief-from-the-sidecar",
    content_a_path_outside_the_dossier => "content-a-path-outside-the-dossier",
    content_an_absolute_path_with_a_drive => "content-an-absolute-path-with-a-drive",
    content_a_direction_without_a_record_can_be_filtered => "content-a-direction-without-a-record-can-be-filtered",
    content_without_a_remote_no_commit_link => "content-without-a-remote-no-commit-link",
    content_no_credential_of_the_remote => "content-no-credential-of-the-remote",
    decisions_pointers_by_day_on_the_day_s_last_milestone => "decisions-pointers-by-day-on-the-day-s-last-milestone",
    decisions_not_copied => "decisions-not-copied",
    decisions_after_the_last_milestone => "decisions-after-the-last-milestone",
    decisions_an_entry_moved_to_the_archive => "decisions-an-entry-moved-to-the-archive",
    decisions_without_files_no_pointer => "decisions-without-files-no-pointer",
    filters_a_period_with_an_inclusive_date => "filters-a-period-with-an-inclusive-date",
    filters_a_direction => "filters-a-direction",
    filters_the_main_direction_and_an_unknown_one => "filters-the-main-direction-and-an-unknown-one",
    filters_a_date_not_valid => "filters-a-date-not-valid",
    filters_an_empty_filter_says_so => "filters-an-empty-filter-says-so",
    filters_an_empty_store_is_an_error => "filters-an-empty-store-is-an-error",
    determinism_two_exports_are_the_same_bytes => "determinism-two-exports-are-the-same-bytes",
    determinism_the_order_of_the_file_s_lines_does_not_count => "determinism-the-order-of-the-file-s-lines-does-not-count",
    determinism_read_only => "determinism-read-only",
    cli_on_stdout => "cli-on-stdout",
    cli_output_to_a_file_and_its_summary => "cli-output-to-a-file-and-its-summary",
    cli_a_folder_without_the_registry => "cli-a-folder-without-the-registry",
    cli_an_expected_error_exits_1 => "cli-an-expected-error-exits-1",
    own_references_that_are_not_paths => "own-references-that-are-not-paths",
    own_process_snapshot_and_parents_outside_the_store => "own-process-snapshot-and-parents-outside-the-store",
    own_indented_entries_and_a_file_with_crlf => "own-indented-entries-and-a-file-with-crlf",
    own_titles_and_checks_past_two_hundred_characters => "own-titles-and-checks-past-two-hundred-characters",
    cli_own_no_milestone_exits_1 => "cli-own-no-milestone-exits-1",
    cli_own_an_unknown_project => "cli-own-an-unknown-project",
    cli_own_a_folder_that_is_not_there => "cli-own-a-folder-that-is-not-there",
}

/// Every recorded case has its test, and every test its case.
#[test]
fn every_case_is_replayed() {
    let recording = recording();
    let recorded: Vec<&str> = recording["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| case["name"].as_str().unwrap())
        .collect();
    assert_eq!(recorded, NAMES);
}

/// The English document has the same structure in the other catalog: the same lines but the words, no Italian word of
/// the prototype's, and the same bytes on a second export.
#[test]
fn the_english_document_is_the_same_story_in_other_words() {
    let mut replay = Replay {
        root: case_folder("english"),
        head: None,
    };
    let recording = recording();
    let case = recording["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "decisions-not-copied")
        .unwrap();
    let steps = case["steps"].as_array().unwrap();
    for step in steps.iter().filter(|step| step["op"] != "export") {
        replay.step(step, "english");
    }
    let project = replay.project();
    let request = ExportRequest {
        project: "prova",
        folder: &project,
        from: None,
        to: None,
        direction: None,
    };
    let settings = LinkSettings::default();
    let catalog = Catalog::new(Language::En);
    let english = moviola::export(&request, &settings, &TestGit, &export_words(&catalog)).unwrap();
    let again = moviola::export(&request, &settings, &TestGit, &export_words(&catalog)).unwrap();
    let italian = moviola::export(
        &request,
        &settings,
        &TestGit,
        &export_words(&Catalog::new(Language::It)),
    )
    .unwrap();
    remove(&replay.root);
    assert_eq!(english, again);
    assert_eq!(english.lines().count(), italian.lines().count());
    assert!(
        english.starts_with("# Story of the project prova\n"),
        "{english}"
    );
    for word in [
        "Storia",
        "Quando",
        "Genitori",
        "Decisioni di quel periodo",
        "non presente",
    ] {
        assert!(!english.contains(word), "{word} in {english}");
    }
    assert!(english.contains("- **Decisions of that period** (pointers, not copied):"));
}

#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_prototype_gives_the_recorded_answers() {
    let home = PathBuf::from(
        std::env::var_os(prototype_env_var("HOME"))
            .expect("REGIA_HOME names a copy of the prototype"),
    );
    assert!(
        home.join("tools")
            .join("moviola")
            .join("esporta.py")
            .is_file(),
        "no tools/moviola/esporta.py in {}",
        home.display()
    );
    let script = workspace_root()
        .join("crates")
        .join("regia-conformance")
        .join("oracle")
        .join("moviola_export_oracle.py");
    let work = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("moviola-export-oracle");
    if work.exists() {
        remove(&work);
    }
    fs::create_dir_all(&work).unwrap();
    let interpreter = Pin::resolve(Program::Python).expect("a Python interpreter");
    let mut argv: Vec<String> = python::FLAGS.map(str::to_owned).to_vec();
    argv.extend([script.display().to_string(), work.display().to_string()]);
    let output = regia_exec::harness::program(&interpreter, &argv, &home)
        .limits(PROTOTYPE_LIMITS)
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
    if std::env::var_os("RECORD_MOVIOLA_EXPORT").is_some() {
        fs::write(&recorded, &stdout).unwrap();
    }
    let answers: Value = serde_json::from_str(&stdout).unwrap();
    let kept: Value = serde_json::from_str(&fs::read_to_string(&recorded).unwrap()).unwrap();
    assert_eq!(
        answers, kept,
        "the prototype's answers changed: record them again"
    );
}

/// «Copy for chat»: the core's `pack` against the prototype's `pacchetto`, on the packages the webview's proof replays
/// (`app/ui/harness/moviola.json`, recorded on the prototype's viewer). The references are the prototype's order:
/// issues, commits, reports (the path where the file is here, the text where not), then the page of the snapshot,
/// which the product replaces with the sidecar's path in the dossier: the contract changed, declared in
/// `fixtures/moviola-export/CASES.md`. Every package must be the prototype's, byte for byte, the long one whose
/// summary is shortened and whose references are counted included.
#[test]
fn the_core_s_pack_is_the_prototype_s() {
    use regia_core::pack::{PACK_LIMIT, PackWords, pack};
    let harness: Value = serde_json::from_str(
        &fs::read_to_string(workspace_root().join("app/ui/harness/moviola.json")).unwrap(),
    )
    .unwrap();
    let w = &harness["packWords"];
    let word = |key: &str| w[key].as_str().unwrap().to_owned();
    let looking = |what: &str| format!("{}{what}", word("looking"));
    let references = |list: &str| format!("{}{list}", word("references"));
    let more = |n: usize| format!("{}{n}", word("more"));
    let first_text = |value: &Value, keys: &[&str]| {
        keys.iter()
            .find_map(|key| value[*key].as_str().filter(|text| !text.is_empty()))
            .unwrap_or_default()
            .to_owned()
    };
    let (mut packs, mut longest) = (0, 0);
    for case in harness["cases"].as_array().unwrap() {
        let project = case["timeline"]["project"].as_str().unwrap();
        let milestones = case["timeline"]["milestones"].as_array().unwrap();
        for (frame, milestone) in case["frames"].as_array().unwrap().iter().zip(milestones) {
            let links = &milestone["links"];
            let mut refs: Vec<String> = Vec::new();
            for kind in ["issue", "commit"] {
                for link in links[kind].as_array().unwrap() {
                    refs.push(first_text(link, &["url", "text"]));
                }
            }
            for report in links["report"].as_array().unwrap() {
                refs.push(if report["exists"] == Value::Bool(false) {
                    first_text(report, &["text"])
                } else {
                    first_text(report, &["path", "text"])
                });
            }
            if let Some(page) = frame["said"]["page"].as_str() {
                refs.push(page.to_owned());
            }
            let id = milestone["id"].as_str().unwrap();
            let snapshot = &case["snapshots"][id];
            let summary = match first_text(snapshot, &["in_brief", "direction"]) {
                text if text.is_empty() => snapshot["changed"][0].as_str().unwrap_or("").to_owned(),
                text => text,
            };
            let words = PackWords {
                head: format!(
                    "regia · {project} · {} {id} ({}, {})",
                    word("node"),
                    frame["said"]["kind"].as_str().unwrap(),
                    frame["said"]["day"].as_str().unwrap()
                ),
                looking: &looking,
                references: &references,
                none: word("none"),
                more: &more,
                question: word("question"),
                skill: word("skill"),
            };
            let text = pack(
                milestone["title"].as_str().unwrap(),
                &summary,
                &refs,
                &words,
            );
            assert_eq!(text, frame["pack"].as_str().unwrap(), "{project}/{id}");
            packs += 1;
            longest = longest.max(text.chars().count());
        }
    }
    assert!(packs >= 17, "{packs} packages");
    assert!(
        longest <= PACK_LIMIT && longest > 1000,
        "the longest is {longest} characters"
    );
}

/// No commit is on this machine: the harness's stories do not depend on the repository the fixtures sit in.
struct NoGit;

impl ProjectGit for NoGit {
    fn log(&self, _: &Path) -> Option<String> {
        None
    }

    fn has_commit(&self, _: &Path, _: &str) -> bool {
        false
    }

    fn full_hash(&self, _: &Path, _: &str) -> Option<String> {
        None
    }
}

/// The story as text of the app's harness (`app/ui/harness/stories.json`) is the core's export of the moviola's
/// synthetic dossiers (`fixtures/moviola/projects/`), with their links of `fixtures/moviola/settings.json` and no commit
/// on the machine, in both catalogs: decisions and references included. The webview's proof shows it in the view and
/// compares it byte for byte (`app/ui/prove/access.js`), so the view shows the core's document. To write it again:
///
/// ```text
/// RECORD_STORIES=1 cargo test -p regia-conformance --test moviola_export the_harness_s_stories
/// ```
#[test]
fn the_harness_s_stories_are_the_core_s() {
    let fixtures = workspace_root().join("fixtures").join("moviola");
    let settings: Value =
        serde_json::from_str(&fs::read_to_string(fixtures.join("settings.json")).unwrap()).unwrap();
    let mut stories = serde_json::Map::new();
    for project in ["alpha", "beta"] {
        let links = &settings["links"][project];
        let given = |key: &str| links[key].as_str().map(str::to_owned);
        let settings = LinkSettings {
            owner: given("owner"),
            repo: given("repo"),
            project_url: given("project_url"),
            remote: given("remote"),
        };
        let folder = fixtures.join("projects").join(project);
        let request = ExportRequest {
            project,
            folder: &folder,
            from: None,
            to: None,
            direction: None,
        };
        let mut languages = serde_json::Map::new();
        for (tag, language) in [("it", Language::It), ("en", Language::En)] {
            let catalog = Catalog::new(language);
            let text = moviola::export(&request, &settings, &NoGit, &export_words(&catalog))
                .unwrap_or_else(|error| panic!("{project}: {error}"));
            languages.insert(tag.to_owned(), Value::String(text));
        }
        stories.insert(project.to_owned(), Value::Object(languages));
    }
    let alpha = stories["alpha"]["it"].as_str().unwrap();
    assert!(
        alpha.contains("- **Decisioni di quel periodo** (puntatori, non copiate):")
            && alpha.contains("## Decisioni dopo l'ultima milestone")
            && alpha.contains("- **Report:**")
            && alpha.contains("[#12](https://github.com/acme/tasks/issues/12)"),
        "alpha's story has its decisions and references: {alpha}"
    );
    let file = workspace_root().join("app/ui/harness/stories.json");
    let wanted = format!(
        "{}\n",
        serde_json::to_string_pretty(&Value::Object(stories)).unwrap()
    );
    if std::env::var_os("RECORD_STORIES").is_some() {
        fs::write(&file, &wanted).unwrap();
    }
    let kept = fs::read_to_string(&file)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert_eq!(
        kept, wanted,
        "the harness's stories are not the core's: write them again"
    );
}
