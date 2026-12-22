//! The catalogs speak like a public app (docs/design/writing.md): no string promises a future version or says
//! what "this version" doesn't do yet. A section that isn't built doesn't appear, so nothing needs to apologise
//! for it. The check reads every message of every language, multi-line values included.

use std::fs;
use std::path::{Path, PathBuf};

/// Phrases that announce a missing feature or a later release, in each language, lowercase.
const PROMISES: &[(&str, &[&str])] = &[
    (
        "en",
        &[
            "this version",
            "next version",
            "later version",
            "a later release",
            "coming soon",
            "not ported",
            "is not built",
        ],
    ),
    (
        "it",
        &[
            "questa versione",
            "prossima versione",
            "prossime versioni",
            "una prossima",
            "non ancora portat",
            "in arrivo",
        ],
    ),
];

fn locales() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("locales")
}

/// Each message of a catalog file as (id, value): a `key = value` line and the indented lines that continue it.
fn messages(source: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in source.lines() {
        if line.starts_with(char::is_whitespace) {
            if let Some((_, value)) = out.last_mut() {
                value.push('\n');
                value.push_str(line.trim());
            }
        } else if let Some((id, value)) = line.split_once(" = ") {
            if !id.starts_with('#') && !id.contains(' ') {
                out.push((id.to_owned(), value.to_owned()));
            }
        }
    }
    out
}

/// Every message of a language whose value carries one of `phrases`, as "file: id: phrase".
fn promises(language: &str, phrases: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    let folder = locales().join(language);
    let mut files: Vec<PathBuf> = fs::read_dir(&folder)
        .expect("the language's folder")
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    for file in files
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "ftl"))
    {
        let source = fs::read_to_string(&file).unwrap();
        for (id, value) in messages(&source) {
            let lower = value.to_lowercase();
            for phrase in phrases.iter().filter(|phrase| lower.contains(*phrase)) {
                found.push(format!(
                    "{}: {id}: «{phrase}»",
                    file.file_name().unwrap().to_string_lossy()
                ));
            }
        }
    }
    found
}

#[test]
fn no_string_promises_a_later_version() {
    for (language, phrases) in PROMISES {
        assert_eq!(
            promises(language, phrases),
            Vec::<String>::new(),
            "{language}: see docs/design/writing.md, «Never promise the future»"
        );
    }
}

#[test]
fn the_check_finds_a_promise_and_reads_continued_lines() {
    let source = "plain = Saved.\n\
                  late = { $n ->\n    [one] One thing\n   *[other] Not in this version yet\n}\n";
    let found: Vec<String> = messages(source)
        .into_iter()
        .filter(|(_, value)| value.to_lowercase().contains("this version"))
        .map(|(id, _)| id)
        .collect();
    assert_eq!(found, ["late"]);
}

#[test]
fn every_language_has_its_phrases() {
    let mut folders: Vec<String> = fs::read_dir(locales())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    let mut covered: Vec<String> = PROMISES
        .iter()
        .map(|(language, _)| (*language).to_owned())
        .collect();
    covered.sort();
    assert_eq!(
        folders, covered,
        "a new language needs its phrases in PROMISES"
    );
}
