//! What a recording may not keep of the machine that made it: the frames of a Python traceback, which
//! name its folders, and any other absolute path. The repo is public.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{json_strings, lf};

const TRACEBACK: &str = "Traceback (most recent call last):";
/// The line that stands for the frames, their paths, line numbers and source.
const NO_FRAMES: &str = "  (the frames are left out)";

/// `stderr` with a Python traceback in the one form that is the same on every machine: the header, the
/// line that stands for the frames and the class of the exception, the last one of a chain. The message
/// of the exception goes with the frames: it can name a path, and its words vary with the interpreter.
/// Text with no traceback is given back as it is. A traceback whose exception cannot be read is an error.
pub fn without_traceback(stderr: &str) -> Result<String, String> {
    let text = lf(stderr);
    let Some(at) = text.rfind(TRACEBACK) else {
        return Ok(stderr.to_owned());
    };
    let class = text[at + TRACEBACK.len()..]
        .lines()
        .find(|line| !line.is_empty() && !line.starts_with(char::is_whitespace))
        .map(|line| line.split(':').next().unwrap_or_default().trim_end())
        .filter(|class| {
            !class.is_empty()
                && class
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
        })
        .ok_or_else(|| "a traceback without the class of its exception".to_owned())?;
    Ok(format!("{TRACEBACK}\n{NO_FRAMES}\n{class}\n"))
}

/// The invented absolute paths the fixtures name, none of which is a folder of a recording machine.
const SYNTHETIC_PATHS: [&str; 6] = [
    "C:/Users/someone",
    "C:/altro",
    "C:/u",
    "C:/x",
    "/home/someone",
    "/srv",
];

/// The first folder of an absolute path of a Unix machine.
const UNIX_ROOTS: [&str; 16] = [
    "Users",
    "__w",
    "etc",
    "github",
    "home",
    "mnt",
    "opt",
    "private",
    "root",
    "runner",
    "srv",
    "tmp",
    "usr",
    "var",
    "Volumes",
    "workspace",
];

/// Every run of backslashes as one `/`: a path reads the same raw and written as an escaped string.
fn with_slashes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_run = false;
    for c in text.chars() {
        if c != '\\' {
            out.push(c);
        } else if !in_run {
            out.push('/');
        }
        in_run = c == '\\';
    }
    out
}

/// Every absolute path in `text`: a drive (`X:/…`) or a Unix root ([`UNIX_ROOTS`]) that is not one of
/// [`SYNTHETIC_PATHS`], and every mention of a folder of `machine`, which no list allows.
pub fn machine_paths(text: &str, machine: &[PathBuf]) -> Vec<String> {
    let text = with_slashes(text);
    let bytes = text.as_bytes();
    let path_from = |at: usize| {
        let rest = &text[at..];
        let end = rest
            .find(|c: char| c.is_whitespace() || "\"'<>|)]`,".contains(c))
            .unwrap_or(rest.len());
        &rest[..end]
    };
    let synthetic = |path: &str| {
        SYNTHETIC_PATHS.iter().any(|allowed| {
            path.strip_prefix(allowed)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    };
    let mut out = Vec::new();
    for (at, byte) in bytes.iter().enumerate() {
        let before = at.checked_sub(1).map(|i| bytes[i]);
        let drive = byte.is_ascii_alphabetic()
            && !before.is_some_and(|b| b.is_ascii_alphanumeric())
            && bytes[at + 1..].starts_with(b":/");
        // After a `:` it is the rest of a drive or of a URL, and after a word a relative path.
        let unix = *byte == b'/'
            && !before.is_some_and(|b| b.is_ascii_alphanumeric() || b"._-/:}".contains(&b))
            && UNIX_ROOTS.iter().any(|root| {
                bytes[at + 1..].starts_with(root.as_bytes())
                    && bytes.get(at + 1 + root.len()) == Some(&b'/')
            });
        if (drive || unix) && !synthetic(path_from(at)) {
            out.push(path_from(at).to_owned());
        }
    }
    let lower = text.to_lowercase();
    for folder in machine {
        let folder = with_slashes(&folder.display().to_string()).to_lowercase();
        // `canonicalize` gives Windows' `\\?\` form, which no text of a program holds.
        let folder = folder.trim_start_matches("/?/").trim_end_matches('/');
        // A folder of one part, like `/root`, would be found inside any word that has it.
        if folder.matches('/').count() >= 2 && lower.contains(folder) {
            out.push(folder.to_owned());
        }
    }
    out
}

/// [`machine_paths`] of the content of a file: of the decoded keys and strings of a JSON document, whose
/// escapes would otherwise hide or invent a path, and of the text of any other.
pub fn machine_paths_in_content(content: &str, machine: &[PathBuf]) -> Vec<String> {
    match serde_json::from_str::<Value>(content) {
        Ok(json) => {
            let mut decoded = String::new();
            json_strings(&json, &mut decoded);
            machine_paths(&decoded, machine)
        }
        Err(_) => machine_paths(content, machine),
    }
}

/// Every file under `dir`, at any depth, with a path of the machine, with those paths. A file that
/// cannot be read is an error, never an empty text.
pub fn machine_paths_in_tree(
    dir: &Path,
    machine: &[PathBuf],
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
            found.extend(machine_paths_in_tree(&path, machine)?);
        } else {
            let content = fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let paths = machine_paths_in_content(&content, machine);
            if !paths.is_empty() {
                found.push((path, paths));
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::Case;

    /// A traceback as Python prints it, with the carets of 3.11 on, of a machine invented here.
    const RAW: &str = "Traceback (most recent call last):\r\n  File \"D:\\work\\tool.py\", line 7, in <module>\r\n    main()\r\n    ^^^^^^\r\nOverflowError: cannot convert float infinity to integer\r\n";

    #[test]
    fn a_traceback_keeps_only_the_class_of_its_exception() {
        let fixed = without_traceback(RAW).unwrap();
        assert_eq!(
            fixed,
            "Traceback (most recent call last):\n  (the frames are left out)\nOverflowError\n"
        );
        assert_eq!(without_traceback(&fixed).unwrap(), fixed, "once is enough");
        let chained = format!(
            "{RAW}\nDuring handling of the above exception, another exception occurred:\n\n{}",
            "Traceback (most recent call last):\n  File \"/opt/x.py\", line 1\nsqlite3.OperationalError: unable to open /opt/x\n"
        );
        let fixed = without_traceback(&chained).unwrap();
        assert!(
            fixed.ends_with("\nsqlite3.OperationalError\n") && !fixed.contains("opt"),
            "{fixed}"
        );
        assert_eq!(
            without_traceback("error: no such lock\r\n").unwrap(),
            "error: no such lock\r\n"
        );
        assert!(without_traceback("Traceback (most recent call last):\n  File \"x\"\n").is_err());
    }

    #[test]
    fn an_absolute_path_is_found_raw_and_escaped_and_an_invented_one_is_not() {
        for text in [
            "see D:\\work\\a.md",
            "see D:/work/a.md",
            "{\"at\":\"D:\\\\work\\\\a.md\"}",
            "File \"/home/runner/x.py\"",
            "--dir=/tmp/x",
            "(/var/lib/x)",
        ] {
            assert_eq!(machine_paths(text, &[]).len(), 1, "{text}");
        }
        for text in [
            "https://tracker.invalid/home/x",
            "http://x/tmp/",
            "{dossier}/tmp/a.md",
            "a relative/var/x",
            "C:\\Users\\someone\\notes\\a.md",
            "/home/someone/x.md",
            "/srv/p.git",
            "10:30/11:00",
        ] {
            assert_eq!(machine_paths(text, &[]), Vec::<String>::new(), "{text}");
        }
        // A JSON document is read decoded: a line break before a drive does not hide it.
        assert_eq!(
            machine_paths_in_content("{\"at\":\"see\\nD:\\\\work\"}", &[]),
            ["D:/work"]
        );
        // A folder of the machine is found whatever its root, and no invented name covers it.
        let machine = [PathBuf::from("/home/someone/repo")];
        assert_eq!(
            machine_paths("see /home/someone/repo/a", &machine),
            ["/home/someone/repo"]
        );
        let machine = [PathBuf::from("/data/build/repo")];
        assert_eq!(machine_paths("see /data/build/repo/a", &machine).len(), 1);
    }

    /// What the repo holds passes the guard `record` applies, so a family recorded again is not refused
    /// for what was in it already.
    #[test]
    fn no_recorded_family_names_a_path_of_a_machine() {
        let families: BTreeSet<PathBuf> = Case::all().iter().map(Case::family_dir).collect();
        assert!(families.len() > 3, "{families:?}");
        for family in families {
            let found = machine_paths_in_tree(&family, &[]).unwrap();
            assert!(found.is_empty(), "{}: {found:?}", family.display());
        }
    }
}
