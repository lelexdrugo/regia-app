//! The programs the owner confirmed (threat model T06, V13): for each program of [`Program::GUARDED`], the absolute
//! path and the fingerprint of the file the owner said yes to.
//!
//! - **Off unless the process turns it on.** The app does, at its start and before its first launch ([`require`]).
//!   The CLI never does: whoever uses it has chosen their own `PATH`, and it starts what that and `REGIA_<PROGRAM>`
//!   give, as before.
//! - **One place.** Once on, every start of a guarded program, [`crate::Launch::run`], [`crate::Launch::detach`] and
//!   the harness's, passes [`check`]: only the confirmed file, at its confirmed path, starts. That holds for every
//!   crate that resolves a program and for the controller that runs in the app, whatever pin they hold. The system's
//!   terminal is not guarded, so the agent it starts is checked as it opens (`regia-agents`, `open_with`).
//! - **Never silent.** A refusal is an error with its reason, and it is kept ([`refusals`]): a caller that turns a
//!   failure into an absence does not make the refusal invisible.
//! - **One rule.** Whether to ask is [`change`], with the program, the path and the fingerprint as inputs: a
//!   relaxation for a program that updates itself in place would change that function, and nothing else.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{ExecError, Pin, Program};

/// What a file looked like: its size, and its modification time in nanoseconds since the Unix epoch. Both are plain
/// numbers, so a confirmation kept between two starts of the app compares exactly. A tripwire, not a defence against
/// a process of the same user, which can restore both (threat model §4): no hash, which would read a file of hundreds
/// of megabytes at every start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint {
    pub size: u64,
    /// `None` where the system gives no time, or one outside the range of an `i64`.
    pub modified_ns: Option<i64>,
}

impl Fingerprint {
    /// The fingerprint of the regular file at `path`; `None` for anything else, or a file that does not read.
    pub fn of(path: &Path) -> Option<Fingerprint> {
        let meta = std::fs::metadata(path).ok()?;
        meta.is_file().then(|| Fingerprint {
            size: meta.len(),
            modified_ns: meta.modified().ok().and_then(nanoseconds),
        })
    }
}

fn nanoseconds(time: SystemTime) -> Option<i64> {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_nanos()).ok(),
        Err(before) => i64::try_from(before.duration().as_nanos()).ok().map(|n| -n),
    }
}

/// A program the owner confirmed: where it was, and what its file looked like then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirmed {
    pub program: Program,
    pub path: PathBuf,
    pub fingerprint: Fingerprint,
}

impl Confirmed {
    /// The confirmation of the file `pin` resolved, as it was when it was resolved.
    pub fn of(pin: &Pin) -> Confirmed {
        Confirmed {
            program: pin.program(),
            path: pin.path().to_path_buf(),
            fingerprint: pin.fingerprint(),
        }
    }
}

/// Why a program needs the owner's confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// No confirmation of this program.
    New,
    /// A path other than the confirmed one, `from`.
    Moved { from: PathBuf },
    /// The confirmed path, with another file: an update, or a replacement.
    Replaced,
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Change::New => f.write_str("never confirmed"),
            Change::Moved { from } => {
                write!(f, "a new path; the confirmed one is {}", from.display())
            }
            Change::Replaced => f.write_str("the confirmed path, with a new file"),
        }
    }
}

/// The one rule of T06: `program` at `path`, with a file of `fingerprint`, asks for the owner's confirmation unless
/// `confirmed`, the owner's last yes for it, is that path and that file. `None` means it may start.
pub fn change(
    program: Program,
    path: &Path,
    fingerprint: Fingerprint,
    confirmed: Option<&Confirmed>,
) -> Option<Change> {
    match confirmed.filter(|confirmed| confirmed.program == program) {
        None => Some(Change::New),
        Some(confirmed) if !same_path(&confirmed.path, path) => Some(Change::Moved {
            from: confirmed.path.clone(),
        }),
        Some(confirmed) if confirmed.fingerprint != fingerprint => Some(Change::Replaced),
        Some(_) => None,
    }
}

/// Paths compare without case on Windows, as its file system does: a `PATH` written with other capitals names the
/// same file.
fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

/// A refused start: the program, the path it would have started, why, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub program: Program,
    pub path: PathBuf,
    pub change: Change,
    pub at: SystemTime,
}

/// The confirmations the check holds; `None` while it is off.
static HELD: RwLock<Option<BTreeMap<Program, Confirmed>>> = RwLock::new(None);

/// The last refusal of each program since the check went on.
static REFUSED: Mutex<BTreeMap<Program, Refusal>> = Mutex::new(BTreeMap::new());

/// Turns the check on, holding `confirmed`, the last one of each program; called again, it replaces what it holds.
/// Nothing turns it off: the process that turned it on keeps it until it exits.
pub fn require(confirmed: impl IntoIterator<Item = Confirmed>) {
    let held: BTreeMap<Program, Confirmed> = confirmed
        .into_iter()
        .filter(|confirmed| confirmed.program.guarded())
        .map(|confirmed| (confirmed.program, confirmed))
        .collect();
    *HELD.write().unwrap_or_else(PoisonError::into_inner) = Some(held);
}

/// Whether the check is on in this process.
pub fn required() -> bool {
    HELD.read()
        .unwrap_or_else(PoisonError::into_inner)
        .is_some()
}

/// What the check holds, one per program; `None` while it is off.
pub fn held() -> Option<Vec<Confirmed>> {
    HELD.read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map(|held| held.values().cloned().collect())
}

/// The last refusal of each program since the check went on, in the order of [`Program`].
pub fn refusals() -> Vec<Refusal> {
    REFUSED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .values()
        .cloned()
        .collect()
}

/// What `held` says of `pin`: `None` when it may start. A program outside [`Program::GUARDED`] always may.
pub fn judge(held: &[Confirmed], pin: &Pin) -> Option<Change> {
    if !pin.program().guarded() {
        return None;
    }
    let confirmed = held
        .iter()
        .rev()
        .find(|confirmed| confirmed.program == pin.program());
    change(pin.program(), pin.path(), pin.fingerprint(), confirmed)
}

/// Whether `pin` may start: always while the check is off; once on, a guarded program only at its confirmed path
/// with its confirmed file. A refusal is kept for [`refusals`]. Every start of a program passes here; a caller that
/// hands a program to another one (the terminal and its agent) calls it for that program too.
///
/// # Errors
///
/// [`ExecError::Unconfirmed`], with what changed since the owner's yes.
pub fn check(pin: &Pin) -> Result<(), ExecError> {
    let verdict = {
        let held = HELD.read().unwrap_or_else(PoisonError::into_inner);
        let Some(held) = held.as_ref() else {
            return Ok(());
        };
        if !pin.program().guarded() {
            return Ok(());
        }
        change(
            pin.program(),
            pin.path(),
            pin.fingerprint(),
            held.get(&pin.program()),
        )
    };
    let Some(change) = verdict else {
        return Ok(());
    };
    REFUSED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            pin.program(),
            Refusal {
                program: pin.program(),
                path: pin.path().to_path_buf(),
                change: change.clone(),
                at: SystemTime::now(),
            },
        );
    Err(ExecError::Unconfirmed {
        program: pin.program(),
        path: pin.path().to_path_buf(),
        change,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A folder of this test's own beside the test binary, emptied first.
    fn scratch(label: &str) -> PathBuf {
        let dir = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("confirmed-unit")
            .join(label);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn print(size: u64, modified_ns: i64) -> Fingerprint {
        Fingerprint {
            size,
            modified_ns: Some(modified_ns),
        }
    }

    /// The rule, case by case: nothing confirmed, another path, the same path with another file, the same file.
    #[test]
    fn the_rule_asks_unless_the_path_and_the_file_are_the_confirmed_ones() {
        let (here, there) = if cfg!(windows) {
            (Path::new(r"C:\tools\gh.exe"), Path::new(r"D:\other\gh.exe"))
        } else {
            (
                Path::new("/opt/tools/gh"),
                Path::new("/home/u/.local/bin/gh"),
            )
        };
        let confirmed = Confirmed {
            program: Program::Gh,
            path: here.to_path_buf(),
            fingerprint: print(10, 1_000),
        };
        assert_eq!(
            change(Program::Gh, here, print(10, 1_000), None),
            Some(Change::New)
        );
        assert_eq!(
            change(Program::Gh, there, print(10, 1_000), Some(&confirmed)),
            Some(Change::Moved {
                from: here.to_path_buf()
            })
        );
        assert_eq!(
            change(Program::Gh, here, print(11, 1_000), Some(&confirmed)),
            Some(Change::Replaced),
            "another size"
        );
        assert_eq!(
            change(Program::Gh, here, print(10, 2_000), Some(&confirmed)),
            Some(Change::Replaced),
            "another time"
        );
        assert_eq!(
            change(Program::Gh, here, print(10, 1_000), Some(&confirmed)),
            None
        );
        assert_eq!(
            change(Program::Git, here, print(10, 1_000), Some(&confirmed)),
            Some(Change::New),
            "another program's confirmation confirms nothing"
        );
        if cfg!(windows) {
            assert_eq!(
                change(
                    Program::Gh,
                    Path::new(r"c:\TOOLS\GH.EXE"),
                    print(10, 1_000),
                    Some(&confirmed)
                ),
                None,
                "Windows names a file without case"
            );
        }
    }

    /// The fingerprint of a file read twice is the same, to the nanosecond; another content, of another size, is not.
    #[test]
    fn a_fingerprint_is_the_same_until_the_file_changes() {
        let dir = scratch("fingerprint");
        let file = dir.join("program");
        fs::write(&file, b"first").unwrap();
        let first = Fingerprint::of(&file).unwrap();
        assert_eq!(Fingerprint::of(&file), Some(first));
        assert!(first.modified_ns.is_some(), "this system gives the time");
        fs::write(&file, b"second, longer").unwrap();
        assert_ne!(Fingerprint::of(&file), Some(first));
        assert_eq!(Fingerprint::of(&dir), None, "a folder is no program");
        assert_eq!(Fingerprint::of(&dir.join("absent")), None);
    }

    #[test]
    fn a_time_before_the_epoch_is_negative_and_one_too_far_is_none() {
        let before = UNIX_EPOCH - std::time::Duration::from_secs(1);
        assert_eq!(nanoseconds(before), Some(-1_000_000_000));
        assert_eq!(nanoseconds(UNIX_EPOCH), Some(0));
        let far = UNIX_EPOCH + std::time::Duration::from_secs(400 * 365 * 24 * 3600);
        assert_eq!(nanoseconds(far), None, "beyond an i64 of nanoseconds");
    }

    /// `judge` reads a list as the check reads its map: the terminal is never judged, the last confirmation of a
    /// program counts, and a pin at the confirmed path and file may start.
    #[test]
    fn judge_reads_the_last_confirmation_and_never_the_terminal() {
        let exe = std::env::current_exe().unwrap();
        let pin = Pin::at(Program::Claude, &exe).unwrap();
        let terminal = Pin::at(Program::Terminal, &exe).unwrap();
        assert_eq!(judge(&[], &pin), Some(Change::New));
        assert_eq!(judge(&[], &terminal), None, "the terminal is not guarded");
        let stale = Confirmed {
            fingerprint: print(1, 1),
            ..Confirmed::of(&pin)
        };
        assert_eq!(
            judge(&[Confirmed::of(&pin), stale.clone()], &pin),
            Some(Change::Replaced),
            "the last one counts"
        );
        assert_eq!(judge(&[stale, Confirmed::of(&pin)], &pin), None);
        assert_eq!(Program::GUARDED.len(), Program::ALL.len() - 2);
        for outside in [Program::Terminal, Program::Browser] {
            assert!(!Program::GUARDED.contains(&outside), "{outside}");
        }
    }

    #[test]
    fn a_refusal_says_the_program_the_path_and_what_changed() {
        let error = ExecError::Unconfirmed {
            program: Program::Claude,
            path: PathBuf::from("claude-path"),
            change: Change::Replaced,
        };
        let text = error.to_string();
        assert!(
            text.contains("claude")
                && text.contains("claude-path")
                && text.contains("new file")
                && text.contains("confirm"),
            "{text}"
        );
    }
}
