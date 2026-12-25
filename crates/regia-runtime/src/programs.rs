//! The programs the app starts, as the owner confirmed them (threat model T06, V13).
//!
//! - **The file.** [`FILE`], in the user's configuration folder beside the agents' settings (or the folder of the
//!   configuration variable), never in the dossier: for each program of [`Program::GUARDED`] the absolute path and
//!   the fingerprint of the file the owner said yes to. Only the app writes it, whole, through a file beside it that
//!   then takes its place. A file that does not read counts as no confirmation: everything is asked again, nothing
//!   starts without a yes, and the app goes on.
//! - **What each program is now** ([`survey`]): resolved as every crate resolves it (`Pin::resolve`, so a
//!   `<PRODUCT>_<PROGRAM>` variable counts as the search does), and judged by `regia_exec::confirmed`'s one rule.
//! - **The question** ([`summary`]): one text in the catalog's words, with every program to confirm, its path and
//!   what changed, then the programs not found.
//! - **A yes** ([`ask_and_keep`]) confirms exactly the files the question showed: nothing is resolved again, so a file
//!   swapped while the question was open is not confirmed unseen. The other programs keep their confirmations. A no
//!   writes nothing.
//! - **The check** ([`arm`]): the app turns `regia_exec::confirmed` on with the file's confirmations, before anything
//!   can start a program. The CLI never calls it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use regia_exec::confirmed::{self, Change, Confirmed, Fingerprint, Refusal};
use regia_exec::{ExecError, Pin, Program};
use regia_i18n::{Arg, Catalog};
use serde::{Deserialize, Serialize};

/// The confirmations' file, in the user's configuration folder.
pub const FILE: &str = "programs.toml";

const HEADER: &str = "# The programs the owner confirmed in the app: where each one is, and the size and modification time of\n\
# its file in nanoseconds (threat model T06). The app writes this file; one that does not read counts as no\n\
# confirmation.\n\n";

/// The file, as read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Confirmations {
    pub confirmed: Vec<Confirmed>,
    /// The file is there and does not read: it counts as none.
    pub unreadable: bool,
}

/// One program in the file.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    path: String,
    size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    modified_ns: Option<i64>,
}

/// The confirmations of `dir`'s file: none without a folder or a file, and none, said unreadable, for a file that does
/// not read. A program outside the list, or a path that is not absolute, is left out.
pub fn read(dir: Option<&Path>) -> Confirmations {
    let Some(path) = dir.map(|dir| dir.join(FILE)) else {
        return Confirmations::default();
    };
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Confirmations::default();
        }
        Err(_) => {
            return Confirmations {
                confirmed: Vec::new(),
                unreadable: true,
            };
        }
    };
    match toml::from_str::<BTreeMap<String, Entry>>(&text) {
        Ok(entries) => Confirmations {
            confirmed: entries
                .into_iter()
                .filter_map(|(name, entry)| {
                    let program = Program::GUARDED
                        .into_iter()
                        .find(|program| program.name() == name)?;
                    let path = PathBuf::from(entry.path);
                    path.is_absolute().then_some(Confirmed {
                        program,
                        path,
                        fingerprint: Fingerprint {
                            size: entry.size,
                            modified_ns: entry.modified_ns,
                        },
                    })
                })
                .collect(),
            unreadable: false,
        },
        Err(_) => Confirmations {
            confirmed: Vec::new(),
            unreadable: true,
        },
    }
}

/// The file's text for `confirmed`, one table per program. A path that is not text cannot be kept, and stays out.
fn text_of(confirmed: &[Confirmed]) -> Result<String, String> {
    let entries: BTreeMap<String, Entry> = confirmed
        .iter()
        .filter_map(|confirmed| {
            Some((
                confirmed.program.name().to_owned(),
                Entry {
                    path: confirmed.path.to_str()?.to_owned(),
                    size: confirmed.fingerprint.size,
                    modified_ns: confirmed.fingerprint.modified_ns,
                },
            ))
        })
        .collect();
    let body = toml::to_string(&entries).map_err(|error| error.to_string())?;
    Ok(format!("{HEADER}{body}"))
}

/// Writes `confirmed` as `dir`'s file, whole: into a file beside it, which then takes its place, so a reader finds the
/// old file or the new one, never half of one.
///
/// # Errors
///
/// The folder or the file not written.
pub fn write(dir: &Path, confirmed: &[Confirmed]) -> Result<(), String> {
    let text = text_of(confirmed)?;
    let target = dir.join(FILE);
    let partial = dir.join(format!("{FILE}.partial"));
    fs::create_dir_all(dir)
        .and_then(|()| fs::write(&partial, text))
        .and_then(|()| fs::rename(&partial, &target))
        .map_err(|error| format!("{}: {error}", target.display()))
}

/// What a program is now, against the owner's last yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    Confirmed,
    ToConfirm(Change),
    NotFound,
}

/// One program of the list, as the question and the settings show it.
#[derive(Debug, Clone)]
pub struct Seen {
    pub program: Program,
    /// Where it resolved, and the file a yes would confirm; `None` when it was not found.
    pub pin: Option<Pin>,
    pub standing: Standing,
    /// Why it was not found, in `regia-exec`'s words.
    pub missing: Option<String>,
}

impl Seen {
    pub fn path(&self) -> Option<&Path> {
        self.pin.as_ref().map(Pin::path)
    }

    pub fn to_confirm(&self) -> bool {
        matches!(self.standing, Standing::ToConfirm(_))
    }

    /// What a question about it would be about: the program, its path and its file. Two surveys that give the same
    /// key ask the same question.
    pub fn key(&self) -> Option<(Program, PathBuf, Fingerprint)> {
        let pin = self.pin.as_ref()?;
        Some((self.program, pin.path().to_path_buf(), pin.fingerprint()))
    }
}

/// Each program of [`Program::GUARDED`], resolved as the crates resolve it, judged against `confirmed`.
pub fn survey(confirmed: &[Confirmed]) -> Vec<Seen> {
    survey_with(&Pin::resolve, confirmed)
}

/// [`survey`] with the resolution given: a test's fakes.
pub fn survey_with(
    resolve: &dyn Fn(Program) -> Result<Pin, ExecError>,
    confirmed: &[Confirmed],
) -> Vec<Seen> {
    Program::GUARDED
        .into_iter()
        .map(|program| match resolve(program) {
            Ok(pin) => {
                let standing = match confirmed::judge(confirmed, &pin) {
                    None => Standing::Confirmed,
                    Some(change) => Standing::ToConfirm(change),
                };
                Seen {
                    program,
                    pin: Some(pin),
                    standing,
                    missing: None,
                }
            }
            Err(error) => Seen {
                program,
                pin: None,
                standing: Standing::NotFound,
                missing: Some(error.to_string()),
            },
        })
        .collect()
}

/// A refused start as the console shows it: the program, the path it would have started, shown as the owner reads
/// it, what changed since the owner's yes, and when, in UTC. The check keeps the last refusal of each program since
/// the app started, and a yes after it does not take it away: a row says what happened then, not what holds now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub program: Program,
    pub path: String,
    pub change: Change,
    /// The confirmed path, shown, when the refused one was another.
    pub from: Option<String>,
    pub at: String,
}

/// An instant of the system as the app's commands give it: UTC, to the second.
#[must_use]
pub fn utc(at: std::time::SystemTime) -> String {
    // A file may carry a date past every calendar: it is shown as the last one, or as the first.
    let past = if at < std::time::UNIX_EPOCH {
        jiff::Timestamp::MIN
    } else {
        jiff::Timestamp::MAX
    };
    jiff::Timestamp::try_from(at)
        .unwrap_or(past)
        .strftime("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

/// The rows of `refusals`, in the order of the programs.
#[must_use]
pub fn refused(refusals: &[Refusal]) -> Vec<Refused> {
    refusals
        .iter()
        .map(|refusal| Refused {
            program: refusal.program,
            path: shown(&refusal.path),
            from: match &refusal.change {
                Change::Moved { from } => Some(shown(from)),
                Change::New | Change::Replaced => None,
            },
            change: refusal.change.clone(),
            at: utc(refusal.at),
        })
        .collect()
}

/// The starts the check refused since the app turned it on: what the console shows, so a refusal that its caller
/// turned into an absence (no remote, a fallback to another surface) is not silent.
#[must_use]
pub fn refusals() -> Vec<Refused> {
    refused(&confirmed::refusals())
}

/// A path as the owner reads it: controls and invisible characters made visible (threat model T19).
pub fn shown(path: &Path) -> String {
    regia_core::text::normalize(&path.display().to_string())
}

/// What changed, in the catalog's words.
pub fn change_words(change: &Change, catalog: &Catalog) -> String {
    match change {
        Change::New => catalog.message("settings-programs-change-new"),
        Change::Moved { from } => {
            catalog.message_with("settings-programs-change-moved", "from", &shown(from))
        }
        Change::Replaced => catalog.message("settings-programs-change-replaced"),
    }
}

/// The question's text, written by the core: every program to confirm with its path and what changed, the programs
/// not found, and what a no does.
pub fn summary(seen: &[Seen], catalog: &Catalog) -> String {
    let mut items = Vec::new();
    for item in seen {
        let (Standing::ToConfirm(change), Some(path)) = (&item.standing, item.path()) else {
            continue;
        };
        items.push(catalog.message_args(
            "settings-programs-question-item",
            &[
                ("program", Arg::Text(item.program.name())),
                ("path", Arg::Text(&shown(path))),
                ("change", Arg::Text(&change_words(change, catalog))),
            ],
        ));
    }
    let mut parts = vec![
        catalog.message("settings-programs-question-intro"),
        items.join("\n"),
    ];
    let missing: Vec<&str> = seen
        .iter()
        .filter(|item| item.standing == Standing::NotFound)
        .map(|item| item.program.name())
        .collect();
    if !missing.is_empty() {
        parts.push(catalog.message_with(
            "settings-programs-question-missing",
            "programs",
            &missing.join(", "),
        ));
    }
    parts.push(catalog.message("settings-programs-question-after"));
    parts.join("\n\n")
}

/// The confirmations after the owner's yes to `seen`: each program to confirm at the path, and with the file, the
/// question showed, in place of its earlier one; every other program keeps its own.
pub fn after_yes(before: &[Confirmed], seen: &[Seen]) -> Vec<Confirmed> {
    let mut out: BTreeMap<Program, Confirmed> = before
        .iter()
        .map(|confirmed| (confirmed.program, confirmed.clone()))
        .collect();
    for item in seen.iter().filter(|item| item.to_confirm()) {
        if let Some(pin) = &item.pin {
            out.insert(item.program, Confirmed::of(pin));
        }
    }
    out.into_values().collect()
}

/// What a question did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// Nothing to confirm: nothing was asked.
    Nothing,
    /// The owner said yes: the file holds these now.
    Yes(Vec<Confirmed>),
    /// The owner said no, or closed the question: nothing was written.
    No,
}

/// Asks the owner, through `ask` (a title and a text; the system's confirmation in the app, a fake in a test), to
/// confirm every program of `seen` to confirm, in one question. A yes writes `dir`'s file with [`after_yes`] and
/// returns it, for the caller to hand to the check; a no, or nothing to confirm, writes nothing.
///
/// # Errors
///
/// No configuration folder to keep the yes in, or the file not written: nothing is confirmed then.
pub fn ask_and_keep(
    dir: Option<&Path>,
    before: &[Confirmed],
    seen: &[Seen],
    catalog: &Catalog,
    ask: &dyn Fn(&str, &str) -> bool,
) -> Result<Asked, String> {
    if !seen.iter().any(Seen::to_confirm) {
        return Ok(Asked::Nothing);
    }
    if !ask(
        &catalog.message("settings-programs-question-title"),
        &summary(seen, catalog),
    ) {
        return Ok(Asked::No);
    }
    let dir = dir.ok_or_else(|| catalog.message("settings-programs-no-folder"))?;
    let after = after_yes(before, seen);
    write(dir, &after)?;
    Ok(Asked::Yes(after))
}

/// Turns the check of `regia-exec` on in this process, holding the confirmations of `dir`'s file, and returns them.
/// The app calls it first, before anything can start a program; the CLI never does.
pub fn arm(dir: Option<&Path>) -> Confirmations {
    let read = read(dir);
    confirmed::require(read.confirmed.clone());
    read
}

#[cfg(test)]
mod tests {
    use regia_i18n::Language;

    use super::*;

    fn folder(label: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-programs")
            .join(label);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// This test binary, copied to `dir` under `name`: a program with a file of its own.
    fn program_at(dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        fs::copy(std::env::current_exe().unwrap(), &path).unwrap();
        path
    }

    /// The file keeps a confirmation to the nanosecond: what is read back is what was written, and the same file read
    /// again needs no confirmation.
    #[test]
    fn a_confirmation_reads_back_as_it_was_written() {
        let dir = folder("round-trip");
        let gh = program_at(&dir, "gh");
        let pin = Pin::at(Program::Gh, &gh).unwrap();
        let kept = vec![Confirmed::of(&pin)];
        write(&dir, &kept).unwrap();
        let read = read(Some(&dir));
        assert_eq!(read.confirmed, kept);
        assert!(!read.unreadable);
        assert_eq!(confirmed::judge(&read.confirmed, &pin), None);
        let text = fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(text.starts_with("# ") && text.contains("[gh]"), "{text}");
        assert!(!dir.join(format!("{FILE}.partial")).exists());
    }

    /// A file that does not read is no confirmation, and says so; an absent one is none, and is not unreadable; a
    /// program outside the list and a relative path are left out.
    #[test]
    fn a_file_that_does_not_read_counts_as_none() {
        let dir = folder("unreadable");
        assert_eq!(read(Some(&dir)), Confirmations::default());
        assert_eq!(read(None), Confirmations::default());
        fs::write(dir.join(FILE), "[gh\npath = ").unwrap();
        assert_eq!(
            read(Some(&dir)),
            Confirmations {
                confirmed: Vec::new(),
                unreadable: true
            }
        );
        let absolute = std::env::current_exe().unwrap();
        let text = format!(
            "[terminal]\npath = {absolute:?}\nsize = 1\n\n[gh]\npath = \"relative/gh\"\nsize = 1\n\n[git]\npath = {absolute:?}\nsize = 2\n",
        );
        fs::write(dir.join(FILE), text).unwrap();
        let read = read(Some(&dir));
        assert_eq!(
            read.confirmed.iter().map(|c| c.program).collect::<Vec<_>>(),
            [Program::Git]
        );
        assert_eq!(read.confirmed[0].fingerprint.modified_ns, None);
    }

    /// The survey resolves each of the six, says what changed for each, and a yes keeps exactly what was shown: the
    /// file swapped after the survey is not what is confirmed, and a program not asked keeps its confirmation.
    #[test]
    fn a_yes_keeps_what_the_question_showed_and_nothing_else() {
        let dir = folder("survey");
        let (gh, git) = (program_at(&dir, "gh"), program_at(&dir, "git"));
        let resolve = |program: Program| match program {
            Program::Gh => Pin::at(program, &gh),
            Program::Git => Pin::at(program, &git),
            _ => Err(ExecError::NotFound {
                program,
                variable: program.env_name(),
            }),
        };
        let git_kept = Confirmed::of(&Pin::at(Program::Git, &git).unwrap());
        let seen = survey_with(&resolve, std::slice::from_ref(&git_kept));
        assert_eq!(seen.len(), 6);
        assert_eq!(seen[0].standing, Standing::ToConfirm(Change::New));
        assert_eq!(seen[1].standing, Standing::Confirmed);
        assert!(
            seen[2..]
                .iter()
                .all(|item| item.standing == Standing::NotFound)
        );

        let catalog = Catalog::new(Language::En);
        let asked = std::cell::RefCell::new(Vec::new());
        let say = |answer: bool| {
            let asked = &asked;
            move |title: &str, text: &str| {
                asked.borrow_mut().push(format!("{title}\n{text}"));
                answer
            }
        };
        let no = ask_and_keep(
            Some(&dir),
            std::slice::from_ref(&git_kept),
            &seen,
            &catalog,
            &say(false),
        );
        assert_eq!(no, Ok(Asked::No));
        assert!(!dir.join(FILE).exists(), "a no writes nothing");
        let question = asked.borrow()[0].clone();
        assert!(
            question.contains("gh") && question.contains(&shown(&gh)),
            "{question}"
        );
        assert!(
            !question.contains(&shown(&git)),
            "a confirmed program is not asked: {question}"
        );
        assert!(
            question.contains("claude"),
            "the programs not found: {question}"
        );

        // The file changes after the question was composed: the yes confirms the file the question showed.
        let shown_pin = seen[0].pin.clone().unwrap();
        fs::write(&gh, b"another file").unwrap();
        let yes = ask_and_keep(
            Some(&dir),
            std::slice::from_ref(&git_kept),
            &seen,
            &catalog,
            &say(true),
        )
        .unwrap();
        let Asked::Yes(after) = yes else {
            panic!("{yes:?}")
        };
        assert_eq!(after, vec![Confirmed::of(&shown_pin), git_kept.clone()]);
        assert_eq!(read(Some(&dir)).confirmed, after);
        let now = Pin::at(Program::Gh, &gh).unwrap();
        assert_eq!(
            confirmed::judge(&after, &now),
            Some(Change::Replaced),
            "the swapped file is not confirmed"
        );
        assert_eq!(
            ask_and_keep(None, &after, &seen, &catalog, &say(true)),
            Err(catalog.message("settings-programs-no-folder"))
        );
        let nothing = survey_with(&resolve, &[Confirmed::of(&now), git_kept]);
        assert_eq!(
            ask_and_keep(Some(&dir), &[], &nothing, &catalog, &say(true)),
            Ok(Asked::Nothing)
        );
        assert_eq!(asked.borrow().len(), 3, "nothing asked without a change");
    }

    /// The question says what changed, in each language: a new program, a new path with the old one, a new file.
    #[test]
    fn the_question_says_what_changed() {
        let dir = folder("words");
        let gh = program_at(&dir, "gh");
        let pin = Pin::at(Program::Gh, &gh).unwrap();
        let elsewhere = dir.join("elsewhere");
        for language in [Language::It, Language::En] {
            let catalog = Catalog::new(language);
            for (change, said) in [
                (Change::New, catalog.message("settings-programs-change-new")),
                (
                    Change::Moved {
                        from: elsewhere.clone(),
                    },
                    catalog.message_with(
                        "settings-programs-change-moved",
                        "from",
                        &shown(&elsewhere),
                    ),
                ),
                (
                    Change::Replaced,
                    catalog.message("settings-programs-change-replaced"),
                ),
            ] {
                let seen = [Seen {
                    program: Program::Gh,
                    pin: Some(pin.clone()),
                    standing: Standing::ToConfirm(change),
                    missing: None,
                }];
                let text = summary(&seen, &catalog);
                assert!(text.contains(&said), "{language}: {text}");
                assert!(
                    !said.starts_with("settings-"),
                    "{language}: a missing message"
                );
            }
        }
    }
}
