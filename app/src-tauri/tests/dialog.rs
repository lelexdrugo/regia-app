//! The text of a system's message window reaches `rfd` in one place (#1002): on Linux `rfd` 0.17.2 reads it as a `printf`
//! format, and `src/dialog.rs` is where it is made safe. Each check returns the problems it finds, so that every test can
//! also show its check failing on an altered copy.

use std::fs;
use std::path::{Path, PathBuf};

/// The one file that may set the text of a window, and why: it doubles the `%` of the text where `rfd` reads them.
const PROTECTED: &str = "app/src-tauri/src/dialog.rs";

/// The only way it may set it.
const GUARDED_CALL: &str = ".set_description(as_rfd_takes_it(text))";

/// The version of `rfd` whose GTK window reads the text as a format.
const RFD_THAT_READS_A_FORMAT: &str = "0.17.2";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every Rust source under `folder` of the repo, with its path from the root.
fn rust_sources(folder: &str) -> Vec<(String, String)> {
    let mut sources = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(repo().join(&folder)).expect(&folder) {
            let entry = entry.expect(&folder);
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = format!("{folder}/{name}");
            if entry.file_type().expect(&path).is_dir() {
                if !["target", "node_modules"].contains(&name.as_str()) {
                    folders.push(path);
                }
            } else if name.ends_with(".rs") {
                let source = fs::read_to_string(entry.path()).expect(&path);
                sources.push((path, source));
            }
        }
    }
    sources
}

/// The lines, comments apart, that set the text of a window anywhere but through the guarded call of [`PROTECTED`].
fn call_problems(file: &str, source: &str) -> Vec<String> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            !line.trim_start().starts_with("//")
                && line.contains("set_description")
                && !(file == PROTECTED && line.contains(GUARDED_CALL))
        })
        .map(|(index, line)| {
            format!(
                "{file}:{}: a window's text is set without the guard of {PROTECTED}: {}",
                index + 1,
                line.trim()
            )
        })
        .collect()
}

/// The versions of `rfd` in a lockfile other than the one the doubling is written for.
fn version_problems(lockfile: &str) -> Vec<String> {
    let lines: Vec<&str> = lockfile.lines().collect();
    let versions: Vec<&str> = lines
        .windows(2)
        .filter(|pair| pair[0] == "name = \"rfd\"")
        .map(|pair| pair[1])
        .collect();
    if versions == [format!("version = \"{RFD_THAT_READS_A_FORMAT}\"")] {
        return Vec::new();
    }
    vec![format!(
        "rfd is no longer {RFD_THAT_READS_A_FORMAT} alone ({versions:?}): read how its GTK message dialog passes the \
         text. From 0.18 it is shown as given, and the doubling in {PROTECTED} must go"
    )]
}

#[test]
fn the_text_of_a_window_is_set_in_the_protected_point_alone() {
    let sources: Vec<(String, String)> = ["app/src-tauri/src", "crates"]
        .into_iter()
        .flat_map(rust_sources)
        .collect();
    let problems: Vec<String> = sources
        .iter()
        .flat_map(|(file, source)| call_problems(file, source))
        .collect();
    assert!(problems.is_empty(), "{problems:#?}");
    let protected = sources
        .iter()
        .find(|(file, _)| file == PROTECTED)
        .expect(PROTECTED);
    assert_eq!(
        protected.1.matches(GUARDED_CALL).count(),
        2,
        "one window that waits and one that is awaited"
    );
}

#[test]
fn a_new_call_and_an_unguarded_one_are_both_found() {
    let elsewhere = "let window = rfd::MessageDialog::new().set_description(text);";
    assert_eq!(
        call_problems("app/src-tauri/src/tray.rs", elsewhere).len(),
        1
    );
    assert_eq!(call_problems(PROTECTED, elsewhere).len(), 1);
    let guarded = format!("rfd::MessageDialog::new(){GUARDED_CALL}");
    assert!(call_problems(PROTECTED, &guarded).is_empty());
    assert_eq!(
        call_problems("crates/regia-update/src/lib.rs", &guarded).len(),
        1
    );
}

#[test]
fn the_locked_rfd_is_the_one_the_doubling_is_written_for() {
    let lockfile = fs::read_to_string(repo().join("Cargo.lock")).expect("Cargo.lock");
    let problems = version_problems(&lockfile);
    assert!(problems.is_empty(), "{problems:#?}");
    let moved = lockfile.replace(
        &format!("version = \"{RFD_THAT_READS_A_FORMAT}\""),
        "version = \"0.18.0\"",
    );
    assert_eq!(version_problems(&moved).len(), 1);
}
