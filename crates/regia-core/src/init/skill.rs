//! The agents' skill as `init` installs it (#224): the binary's skill, its placeholders filled with this machine's
//! values, written into the agents' folders of the home, with the record of what was written.
//!
//! The rules of the placeholders are the prototype's (`tools/install_skills.py` of the dossier): a placeholder is
//! `{{NAME}}`; an unknown one, one without a value, or double braces left after the filling are an error, and nothing
//! is written. A part of a path right after the folder of the regia system or the home, the two placeholders the
//! prototype has, takes the machine's separators; after the tracker's repo or the desk project, which are no paths,
//! it stays as it is (`https://github.com/{{TRACKER_REPO}}/issues/N`). Only `.md` files are filled: the others are
//! copied as they are, and Python's caches are left out, of the skill and of a copy.
//!
//! One rule is this installer's own: the folder of the regia system, the prototype's, is optional. Without a
//! value, `{{REGIA_HOME}}` alone is filled with [`NO_PROTOTYPE`], so the skill installs on a machine that has only the
//! product; followed by a part of a path it is still an error, which no empty path can pass. The prototype's
//! installer always has a value, its own folder, so the two installers still write the same bytes.
//!
//! A copy is the installer's own when each of its files is what this binary would write there, or what the record
//! says the installer wrote there: such a copy is replaced without asking. A file changed after the installation, or
//! one the installer never wrote, makes the copy someone else's, kept unless the command is told to replace it. The
//! record is the last file written in a copy, so a copy cut half way is still the installer's own; the prototype's
//! installer removes the folder before it writes, record included.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::bytes::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The record of an installation, in the copy it describes.
pub const SKILL_RECORD: &str = ".installed.json";

/// What `{{REGIA_HOME}}` alone becomes on a machine without the prototype: the skill's sentence reads with it.
pub const NO_PROTOTYPE: &str = "none";

/// `{{NAME}}`, and the part of a path that may follow it, as the prototype reads them.
static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?-u)\{\{([A-Za-z_]+)\}\}([\\/][^\s"'`|)<>*]*)?"#)
        .expect("the placeholder's pattern")
});

/// A skill: its folder's name and its files, by path relative to the folder with `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Skill {
    /// The skill's version: a digest of each path and its bytes, in order.
    #[must_use]
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        for (path, bytes) in &self.files {
            hasher.update(path.as_bytes());
            hasher.update([0]);
            hasher.update((bytes.len() as u64).to_le_bytes());
            hasher.update(bytes);
        }
        format!("{:x}", hasher.finalize())
    }
}

/// The values of the four placeholders; any may be missing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillValues {
    /// The folder of the regia system: the prototype's tools, policies and docs.
    #[serde(
        rename = "REGIA_HOME",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub regia_home: Option<String>,
    /// The user's home.
    #[serde(rename = "HOME", default, skip_serializing_if = "Option::is_none")]
    pub home: Option<String>,
    /// The tracker's repo, `owner/name`.
    #[serde(
        rename = "TRACKER_REPO",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub tracker_repo: Option<String>,
    /// The id of the desk project, where general chats start and ideas with no project go.
    #[serde(
        rename = "DESK_PROJECT",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub desk_project: Option<String>,
}

impl SkillValues {
    /// Each value of these, else `other`'s.
    #[must_use]
    pub fn or(&self, other: &SkillValues) -> SkillValues {
        let pick = |mine: &Option<String>, theirs: &Option<String>| {
            mine.clone().or_else(|| theirs.clone())
        };
        SkillValues {
            regia_home: pick(&self.regia_home, &other.regia_home),
            home: pick(&self.home, &other.home),
            tracker_repo: pick(&self.tracker_repo, &other.tracker_repo),
            desk_project: pick(&self.desk_project, &other.desk_project),
        }
    }

    /// The placeholder `name`: its value, if it has one, whether a part of a path after it takes the machine's
    /// separators, and what it becomes alone without a value, if it may have none; `None` for a name that is no
    /// placeholder.
    fn lookup(&self, name: &str) -> Option<(Option<&str>, bool, Option<&'static str>)> {
        match name {
            "REGIA_HOME" => Some((self.regia_home.as_deref(), true, Some(NO_PROTOTYPE))),
            "HOME" => Some((self.home.as_deref(), true, None)),
            "TRACKER_REPO" => Some((self.tracker_repo.as_deref(), false, None)),
            "DESK_PROJECT" => Some((self.desk_project.as_deref(), false, None)),
            _ => None,
        }
    }
}

/// Why a skill cannot be rendered; `file` is `<skill>/<path>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    /// A placeholder the installer does not know.
    Unknown { file: String, name: String },
    /// A placeholder with no value on this machine.
    NoValue { file: String, name: String },
    /// Double braces left after the filling: a placeholder written wrong.
    Malformed { file: String },
}

/// The skill with its placeholders filled, file by file, the parts of paths with `separator`.
pub fn render(
    skill: &Skill,
    values: &SkillValues,
    separator: char,
) -> Result<BTreeMap<String, Vec<u8>>, RenderError> {
    let mut out = BTreeMap::new();
    for (path, bytes) in &skill.files {
        let filled = if markdown(path) {
            fill(bytes, values, separator, &format!("{}/{path}", skill.name))?
        } else {
            bytes.clone()
        };
        out.insert(path.clone(), filled);
    }
    Ok(out)
}

/// Whether the file's suffix is `.md`, as Python's `PurePath.suffix` reads it: a name that is only `.md` has none.
fn markdown(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rfind('.')
        .is_some_and(|at| at > 0 && &name[at..] == ".md")
}

fn fill(
    bytes: &[u8],
    values: &SkillValues,
    separator: char,
    file: &str,
) -> Result<Vec<u8>, RenderError> {
    let mut buffer = [0; 4];
    let separator = separator.encode_utf8(&mut buffer).as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut last = 0;
    for found in PLACEHOLDER.captures_iter(bytes) {
        let whole = found.get(0).expect("a match has its whole");
        out.extend_from_slice(&bytes[last..whole.start()]);
        let name = String::from_utf8_lossy(&found[1]).into_owned();
        let Some((value, path, alone)) = values.lookup(&name) else {
            return Err(RenderError::Unknown {
                file: file.to_owned(),
                name,
            });
        };
        // Without a value an optional placeholder stands alone, never before a part of a path.
        let Some(value) = value.or(alone.filter(|_| found.get(2).is_none())) else {
            return Err(RenderError::NoValue {
                file: file.to_owned(),
                name,
            });
        };
        out.extend_from_slice(value.as_bytes());
        for byte in found.get(2).map_or(&[][..], |tail| tail.as_bytes()) {
            if path && (*byte == b'/' || *byte == b'\\') {
                out.extend_from_slice(separator);
            } else {
                out.push(*byte);
            }
        }
        last = whole.end();
    }
    out.extend_from_slice(&bytes[last..]);
    if out.windows(2).any(|pair| pair == b"{{" || pair == b"}}") {
        return Err(RenderError::Malformed {
            file: file.to_owned(),
        });
    }
    Ok(out)
}

/// What a copy holds against what this binary would write there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillCopy {
    /// No folder, or one with no file.
    Missing,
    /// The render, file for file.
    Same,
    /// The installer's own, from another version of the skill, or not complete: replaced without asking.
    Older,
    /// The installer's own, from this version with other values: replaced without asking.
    OtherValues,
    /// Changed since the installer wrote it, or with files it did not write: kept without the option.
    Changed,
    /// With no record: nothing says the installer wrote it, and it is not the render. Kept without the option.
    Foreign,
}

impl SkillCopy {
    /// The installer replaces it without being told to.
    #[must_use]
    pub fn replaceable(self) -> bool {
        !matches!(self, SkillCopy::Changed | SkillCopy::Foreign)
    }
}

/// A copy, read: its state, the files that would make it the render, the files the installer wrote that the render
/// no longer has, and the files that are not the installer's (changed, or never written by it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyCheck {
    pub destination: PathBuf,
    pub state: SkillCopy,
    pub write: Vec<String>,
    pub remove: Vec<String>,
    pub foreign: Vec<String>,
}

/// A skill of the binary against its copies: the values it is rendered with, its render or why there is none, and
/// each copy, in the order of the destinations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillCheck {
    pub name: String,
    pub source: String,
    pub values: SkillValues,
    pub rendered: Result<BTreeMap<String, Vec<u8>>, RenderError>,
    pub copies: Vec<CopyCheck>,
}

/// What installing changes in a copy: the files written, the files removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyChange {
    pub destination: PathBuf,
    pub write: Vec<String>,
    pub remove: Vec<String>,
}

/// The record of a copy, as the installer writes it last.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    skill: String,
    source: String,
    values: SkillValues,
    /// The sha256 of each file written, by path.
    files: BTreeMap<String, String>,
}

/// `skill` against its copies at `destinations`, rendered with `given`, each value missing there taken from the
/// record of a copy (the first that has it), so a plan without options compares with what was installed.
pub fn check(
    skill: &Skill,
    given: &SkillValues,
    destinations: &[PathBuf],
    separator: char,
) -> io::Result<SkillCheck> {
    let mut read = Vec::new();
    for destination in destinations {
        read.push(if destination.is_dir() {
            Some((copy_files(destination)?, read_record(destination)))
        } else {
            None
        });
    }
    let recorded = read
        .iter()
        .flatten()
        .filter_map(|(_, record)| record.as_ref())
        .fold(SkillValues::default(), |values, record| {
            values.or(&record.values)
        });
    let values = given.or(&recorded);
    let source = skill.digest();
    let rendered = render(skill, &values, separator);
    let copies = destinations
        .iter()
        .zip(read)
        .map(|(destination, facts)| {
            copy_check(destination, facts, rendered.as_ref().ok(), &source, &values)
        })
        .collect();
    Ok(SkillCheck {
        name: skill.name.clone(),
        source,
        values,
        rendered,
        copies,
    })
}

/// What is known of an installed copy of a skill: its files by path, and the record of its installation, if any.
type CopyFacts = (BTreeMap<String, Vec<u8>>, Option<Record>);

fn copy_check(
    destination: &Path,
    facts: Option<CopyFacts>,
    rendered: Option<&BTreeMap<String, Vec<u8>>>,
    source: &str,
    values: &SkillValues,
) -> CopyCheck {
    let none = BTreeMap::new();
    let render = rendered.unwrap_or(&none);
    let (files, record) = facts.unwrap_or_default();
    let write: Vec<String> = render
        .iter()
        .filter(|(path, bytes)| files.get(*path) != Some(*bytes))
        .map(|(path, _)| path.clone())
        .collect();
    let ours = |path: &str, bytes: &[u8]| {
        render.get(path).is_some_and(|wanted| wanted == bytes)
            || record
                .as_ref()
                .and_then(|record| record.files.get(path))
                .is_some_and(|hash| *hash == sha256(bytes))
    };
    let (mut remove, mut foreign) = (Vec::new(), Vec::new());
    for (path, bytes) in &files {
        if !ours(path, bytes) {
            foreign.push(path.clone());
        } else if !render.contains_key(path) {
            remove.push(path.clone());
        }
    }
    let state = if files.is_empty() {
        SkillCopy::Missing
    } else if rendered.is_some() && write.is_empty() && remove.is_empty() && foreign.is_empty() {
        SkillCopy::Same
    } else if !foreign.is_empty() {
        if record.is_some() {
            SkillCopy::Changed
        } else {
            SkillCopy::Foreign
        }
    } else if record
        .as_ref()
        .is_some_and(|record| record.source == source && record.values != *values)
    {
        SkillCopy::OtherValues
    } else {
        SkillCopy::Older
    };
    CopyCheck {
        destination: destination.to_path_buf(),
        state,
        write,
        remove,
        foreign,
    }
}

impl SkillCheck {
    /// A copy the installer did not write as it is stands in the way, and `overwrite` does not replace it.
    #[must_use]
    pub fn refused(&self, overwrite: bool) -> bool {
        !overwrite && self.copies.iter().any(|copy| !copy.state.replaceable())
    }

    /// What installing changes in each copy: the files it writes, and those it removes, the files the installer no
    /// longer writes and, with `overwrite`, every file of the copy that the render does not have.
    #[must_use]
    pub fn changes(&self, overwrite: bool) -> Vec<CopyChange> {
        let render = self.rendered.as_ref().ok();
        self.copies
            .iter()
            .map(|copy| {
                let mut remove = copy.remove.clone();
                if overwrite {
                    remove.extend(
                        copy.foreign
                            .iter()
                            .filter(|path| render.is_none_or(|render| !render.contains_key(*path)))
                            .cloned(),
                    );
                    remove.sort();
                }
                CopyChange {
                    destination: copy.destination.clone(),
                    write: copy.write.clone(),
                    remove,
                }
            })
            .collect()
    }
}

/// Makes `change` in its copy: the files of the render it names, each written whole, then the removals, the folders
/// they leave empty, and last the record. Nothing when the change is empty or there is no render.
pub fn install_copy(check: &SkillCheck, change: &CopyChange) -> io::Result<()> {
    let Ok(rendered) = &check.rendered else {
        return Ok(());
    };
    if change.write.is_empty() && change.remove.is_empty() {
        return Ok(());
    }
    let folder = &change.destination;
    for path in &change.write {
        if let Some(bytes) = rendered.get(path) {
            write_whole(&folder.join(path), bytes)?;
        }
    }
    for path in &change.remove {
        let file = folder.join(path);
        match fs::remove_file(&file) {
            Ok(()) => prune(folder, file.parent()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    let record = Record {
        skill: check.name.clone(),
        source: check.source.clone(),
        values: check.values.clone(),
        files: rendered
            .iter()
            .map(|(path, bytes)| (path.clone(), sha256(bytes)))
            .collect(),
    };
    let mut text = serde_json::to_vec_pretty(&record).map_err(io::Error::other)?;
    text.push(b'\n');
    write_whole(&folder.join(SKILL_RECORD), &text)
}

/// The folders between `dir` and `folder`, `folder` left out, removed while they are empty.
fn prune(folder: &Path, mut dir: Option<&Path>) {
    while let Some(current) = dir {
        if current == folder || !current.starts_with(folder) || fs::remove_dir(current).is_err() {
            break;
        }
        dir = current.parent();
    }
}

/// Writes `bytes` at `path` through a temporary file beside it, moved into place: a reader finds the old file or
/// the new one. The folders are created.
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporary = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    fs::write(&temporary, bytes)?;
    fs::rename(&temporary, path).inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// A path of Python's caches, which neither a skill nor a copy counts.
fn is_cache(path: &str) -> bool {
    path.split('/').any(|part| part == "__pycache__")
        || Path::new(path)
            .extension()
            .is_some_and(|extension| extension == "pyc")
}

/// The files of a copy, by path relative to it with `/`: neither its record nor Python's caches.
fn copy_files(folder: &Path) -> io::Result<BTreeMap<String, Vec<u8>>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                walk(root, &path, out)?;
                continue;
            }
            let relative: Vec<String> = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect();
            let relative = relative.join("/");
            if relative != SKILL_RECORD && !is_cache(&relative) {
                out.insert(relative, fs::read(&path)?);
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    walk(folder, folder, &mut out)?;
    Ok(out)
}

/// The record of a copy; none when there is none or it does not read.
fn read_record(folder: &Path) -> Option<Record> {
    serde_json::from_slice(&fs::read(folder.join(SKILL_RECORD)).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values() -> SkillValues {
        SkillValues {
            regia_home: Some("Q:\\sys\\core".into()),
            home: Some("Q:\\people\\ann".into()),
            tracker_repo: Some("acme/board".into()),
            desk_project: Some("inbox-desk".into()),
        }
    }

    fn filled(text: &str, separator: char) -> Result<String, RenderError> {
        fill(text.as_bytes(), &values(), separator, "s/x.md")
            .map(|bytes| String::from_utf8(bytes).unwrap())
    }

    #[test]
    fn a_path_after_the_two_folders_takes_the_machine_s_separators_and_nothing_else_does() {
        assert_eq!(
            filled("run `{{REGIA_HOME}}/bin/tool.py` now", '\\').unwrap(),
            "run `Q:\\sys\\core\\bin\\tool.py` now"
        );
        assert_eq!(
            filled("{{HOME}}\\data/out/<Y>-<z>`", '/').unwrap(),
            "Q:\\people\\ann/data/out/<Y>-<z>`",
            "the part of the path stops before `<`, and only the part takes the separator"
        );
        assert_eq!(
            filled(
                "https://example.invalid/{{TRACKER_REPO}}/issues/7 and `{{DESK_PROJECT}}/x`",
                '\\'
            )
            .unwrap(),
            "https://example.invalid/acme/board/issues/7 and `inbox-desk/x`"
        );
        assert_eq!(
            filled("(`{{REGIA_HOME}}`)", '\\').unwrap(),
            "(`Q:\\sys\\core`)"
        );
    }

    #[test]
    fn the_bytes_around_the_placeholders_stay_as_they_are() {
        assert_eq!(
            filled("one\r\ntwo {{HOME}}\r\nthree\n", '/').unwrap(),
            "one\r\ntwo Q:\\people\\ann\r\nthree\n"
        );
    }

    #[test]
    fn an_unknown_a_valueless_or_a_malformed_placeholder_is_an_error() {
        assert_eq!(
            filled("a {{OTHER}}/b", '/'),
            Err(RenderError::Unknown {
                file: "s/x.md".into(),
                name: "OTHER".into()
            })
        );
        let mut without = values();
        without.desk_project = None;
        assert_eq!(
            fill(b"{{HOME}} {{DESK_PROJECT}}", &without, '/', "s/x.md"),
            Err(RenderError::NoValue {
                file: "s/x.md".into(),
                name: "DESK_PROJECT".into()
            })
        );
        for bad in ["{{ HOME }}", "{{HOME}", "{{HOME}}}}", "{{HOME2}}"] {
            assert_eq!(
                filled(bad, '/'),
                Err(RenderError::Malformed {
                    file: "s/x.md".into()
                }),
                "{bad}"
            );
        }
    }

    /// Without the prototype's folder the placeholder alone reads `none`; before a part of a path, which would
    /// become an empty path, it is still an error. The other placeholders stay required.
    #[test]
    fn without_the_prototype_its_folder_alone_reads_none_and_a_path_after_it_is_an_error() {
        let mut without = values();
        without.regia_home = None;
        let fill_without = |text: &str| {
            fill(text.as_bytes(), &without, '\\', "s/x.md")
                .map(|bytes| String::from_utf8(bytes).unwrap())
        };
        assert_eq!(
            fill_without("on this machine: {{REGIA_HOME}}. Home {{HOME}}").unwrap(),
            "on this machine: none. Home Q:\\people\\ann"
        );
        for path in ["`{{REGIA_HOME}}/policies/x.yaml`", "{{REGIA_HOME}}\\tools"] {
            assert_eq!(
                fill_without(path),
                Err(RenderError::NoValue {
                    file: "s/x.md".into(),
                    name: "REGIA_HOME".into()
                }),
                "{path}"
            );
        }
        let mut no_home = values();
        no_home.home = None;
        assert!(matches!(
            fill(b"{{HOME}}", &no_home, '/', "s/x.md"),
            Err(RenderError::NoValue { .. })
        ));
    }

    #[test]
    fn only_markdown_is_filled() {
        let skill = Skill {
            name: "s".into(),
            files: [
                ("A.md".to_owned(), b"{{HOME}}".to_vec()),
                ("data.bin".to_owned(), b"\0{{HOME}}\xff".to_vec()),
                ("dir/.md".to_owned(), b"{{HOME}}".to_vec()),
            ]
            .into(),
        };
        let out = render(&skill, &values(), '/').unwrap();
        assert_eq!(out["A.md"], b"Q:\\people\\ann");
        assert_eq!(out["data.bin"], b"\0{{HOME}}\xff");
        assert_eq!(
            out["dir/.md"], b"{{HOME}}",
            "a name that is only `.md` has no suffix"
        );
    }

    /// A folder of its own under `target/`, beside the test's executable: never the home.
    fn scratch(label: &str) -> PathBuf {
        let exe = std::env::current_exe().unwrap();
        let dir = exe
            .parent()
            .unwrap()
            .join(format!("skill-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn skill() -> Skill {
        Skill {
            name: "s".into(),
            files: [
                (
                    "SKILL.md".to_owned(),
                    b"at {{REGIA_HOME}}/x for {{TRACKER_REPO}}\r\n".to_vec(),
                ),
                ("refs/a.md".to_owned(), b"desk {{DESK_PROJECT}}\n".to_vec()),
            ]
            .into(),
        }
    }

    fn install(check: &SkillCheck, overwrite: bool) {
        for change in check.changes(overwrite) {
            install_copy(check, &change).unwrap();
        }
    }

    fn tree(folder: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut files = copy_files(folder).unwrap();
        if let Ok(record) = fs::read(folder.join(SKILL_RECORD)) {
            files.insert(SKILL_RECORD.to_owned(), record);
        }
        files
    }

    #[test]
    fn an_empty_home_gets_the_render_and_a_second_check_finds_it_the_same() {
        let dir = scratch("empty");
        let destinations = [dir.join("one").join("s"), dir.join("two").join("s")];
        let check = check(&skill(), &values(), &destinations, '\\').unwrap();
        assert!(
            check
                .copies
                .iter()
                .all(|copy| copy.state == SkillCopy::Missing)
        );
        install(&check, false);
        let again = super::check(&skill(), &values(), &destinations, '\\').unwrap();
        assert!(
            again
                .copies
                .iter()
                .all(|copy| copy.state == SkillCopy::Same),
            "{again:?}"
        );
        assert_eq!(
            fs::read(destinations[0].join("SKILL.md")).unwrap(),
            b"at Q:\\sys\\core\\x for acme/board\r\n"
        );
        assert!(destinations[1].join(SKILL_RECORD).is_file());
        // Without the desk project: the record gives it.
        let mut given = values();
        given.desk_project = None;
        let plain = super::check(&skill(), &given, &destinations, '\\').unwrap();
        assert!(
            plain
                .copies
                .iter()
                .all(|copy| copy.state == SkillCopy::Same)
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn without_a_value_or_with_an_unknown_placeholder_nothing_is_written() {
        let dir = scratch("no-value");
        let destinations = [dir.join("one").join("s")];
        let mut given = values();
        given.desk_project = None;
        let check = check(&skill(), &given, &destinations, '/').unwrap();
        assert!(matches!(check.rendered, Err(RenderError::NoValue { .. })));
        install(&check, true);
        let mut broken = skill();
        broken.files.insert("b.md".into(), b"{{NOPE}}".to_vec());
        let check = super::check(&broken, &values(), &destinations, '/').unwrap();
        assert!(matches!(check.rendered, Err(RenderError::Unknown { .. })));
        install(&check, true);
        assert!(!destinations[0].exists(), "zero writes");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_changed_file_or_a_file_more_is_kept_and_the_option_makes_the_copy_the_render() {
        let dir = scratch("changed");
        let destinations = [dir.join("one").join("s"), dir.join("two").join("s")];
        install(
            &check(&skill(), &values(), &destinations, '/').unwrap(),
            false,
        );
        fs::write(destinations[0].join("refs").join("a.md"), b"mine\n").unwrap();
        fs::create_dir_all(destinations[1].join("notes")).unwrap();
        fs::write(destinations[1].join("notes").join("n.txt"), b"keep\n").unwrap();
        let before = (tree(&destinations[0]), tree(&destinations[1]));
        let check = super::check(&skill(), &values(), &destinations, '/').unwrap();
        assert_eq!(
            (check.copies[0].state, check.copies[1].state),
            (SkillCopy::Changed, SkillCopy::Changed)
        );
        assert!(check.refused(false) && !check.refused(true));
        assert_eq!(check.copies[1].foreign, ["notes/n.txt"]);
        assert_eq!(check.changes(true)[1].remove, ["notes/n.txt"]);
        assert_eq!((tree(&destinations[0]), tree(&destinations[1])), before);
        install(&check, true);
        let after = super::check(&skill(), &values(), &destinations, '/').unwrap();
        assert!(
            after
                .copies
                .iter()
                .all(|copy| copy.state == SkillCopy::Same),
            "{after:?}"
        );
        assert!(
            !destinations[1].join("notes").exists(),
            "the folder left empty goes too"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_copy_with_no_record_is_foreign_and_one_from_another_version_is_older() {
        let dir = scratch("versions");
        let destinations = [dir.join("one").join("s")];
        fs::create_dir_all(&destinations[0]).unwrap();
        fs::write(destinations[0].join("SKILL.md"), b"someone else's\n").unwrap();
        let check = check(&skill(), &values(), &destinations, '/').unwrap();
        assert_eq!(check.copies[0].state, SkillCopy::Foreign);
        fs::remove_dir_all(&destinations[0]).unwrap();
        // An older binary wrote a file the new skill no longer has, and another text.
        let mut old = skill();
        old.files.insert("refs/gone.md".into(), b"old\n".to_vec());
        old.files.insert("SKILL.md".into(), b"old text\n".to_vec());
        install(
            &super::check(&old, &values(), &destinations, '/').unwrap(),
            false,
        );
        let check = super::check(&skill(), &values(), &destinations, '/').unwrap();
        assert_eq!(check.copies[0].state, SkillCopy::Older);
        assert_eq!(check.copies[0].remove, ["refs/gone.md"]);
        assert!(!check.refused(false));
        install(&check, false);
        assert!(!destinations[0].join("refs").join("gone.md").exists());
        // Other values for the same skill.
        let mut other = values();
        other.desk_project = Some("other-desk".into());
        let check = super::check(&skill(), &other, &destinations, '/').unwrap();
        assert_eq!(check.copies[0].state, SkillCopy::OtherValues);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_raw_copy_of_the_source_is_not_the_render_and_caches_do_not_count() {
        let dir = scratch("raw");
        let destinations = [dir.join("one").join("s")];
        for (path, bytes) in &skill().files {
            write_whole(&destinations[0].join(path), bytes).unwrap();
        }
        let check = check(&skill(), &values(), &destinations, '/').unwrap();
        assert_eq!(
            check.copies[0].state,
            SkillCopy::Foreign,
            "the placeholders are not filled"
        );
        fs::remove_dir_all(&destinations[0]).unwrap();
        install(&check, false);
        write_whole(&destinations[0].join("__pycache__").join("x.pyc"), b"\0").unwrap();
        let check = super::check(&skill(), &values(), &destinations, '/').unwrap();
        assert_eq!(check.copies[0].state, SkillCopy::Same);
        fs::remove_dir_all(&dir).unwrap();
    }
}
