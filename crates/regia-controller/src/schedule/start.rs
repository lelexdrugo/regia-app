//! The start of the dailies' chat by hand: the prototype's start by hand of the dailies, which the CLI's
//! `dailies start` and the app's button both call, so the two cannot differ.
//!
//! - **The same chat as the schedule's**: the prompt, the folder, the model and the effort of the configuration's
//!   dailies entry, with the step's agent where it names none, on the chat's surface. It starts even when the entry is
//!   off; an entry that is missing is a wrong use, and nothing is written.
//! - **One chat waiting**: while the last chat of the dailies (scheduled, or started by hand) has no closing file,
//!   nothing opens, unless the start is forced.
//! - **Its own cursor only**, written before the effect as the schedule writes its own, and never the operations'
//!   cursor: a start by hand of today makes the schedule of today stand down at its next tick. It is written without
//!   the controller's lock, as the prototype writes it, so it works while a controller runs.
//! - **Nothing before any effect leaves no trace**: the cursor goes back to what it was. A failure after the effect
//!   leaves it in progress: the chat may exist, so it counts as open and is not repeated.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use chrono::NaiveDateTime;
use regia_store::{CursorName, ProjectId, Store};
use serde_json::{Map, Value, json};

use super::words::format as words;
use super::{
    ChatAgent, ChatError, ChatSurface, Source, chat_open, chat_request, dailies_chat, last_launch,
    launch_chat, stamp_utc,
};
use crate::engine::iso;
use crate::engine::words::format as engine_words;

/// What a start by hand did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Started {
    /// The chat is there: today counts as started, and the schedule of today does not start again.
    Launched {
        /// The surface the chat opened on, as its receipt names it.
        surface: String,
        session: Option<String>,
        /// The local day it counts for.
        day: String,
    },
    /// The last chat has no closing file yet, and the start was not forced: nothing opened.
    HeldByPrevious {
        /// When that chat started.
        launched_at: String,
        /// The closing file it does not have yet.
        closing_file: PathBuf,
    },
    /// The chat's surface was not there before any effect: nothing opened, and the cursor is as it was.
    Unavailable { reason: String },
    /// The launch fell after its effect: the chat may exist, so it counts as open and is not repeated.
    LaunchFailed { reason: String },
}

/// Why a start by hand did nothing at all: nothing was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartError {
    /// The configuration has no chat entry of the dailies: a wrong use. The configuration's errors say why an entry
    /// was left out, when one was.
    NoEntry { name: String, errors: Vec<String> },
    /// The request of the chat does not hold: a model or an effort the agents refuse, or no folder.
    Request(String),
    /// The state could not be read or written.
    State(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::NoEntry { name, errors } => {
                write!(f, "the scheduled operations have no chat entry `{name}`")?;
                if !errors.is_empty() {
                    write!(f, " ({})", errors.join("; "))?;
                }
                Ok(())
            }
            StartError::Request(reason) | StartError::State(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for StartError {}

/// What a start by hand works on: the configuration, the state, the chat's surface and the agent, the regia's home as
/// the chat's folder when the entry names none, the closing files there (or in `closings`), the local time of an
/// instant, and the instant.
pub struct Start<'a> {
    pub source: &'a Source,
    pub store: &'a Store,
    pub chat: &'a ChatSurface,
    pub agent: &'a ChatAgent,
    pub home: Option<&'a Path>,
    /// The closing files, in place of the chat's folder's.
    pub closings: Option<&'a Path>,
    pub local: &'a dyn Fn(f64) -> Option<NaiveDateTime>,
    pub now: f64,
}

/// The last chat of the dailies, as the state and the closing files say it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastChat {
    /// When it started.
    pub launched_at: String,
    /// It has no closing file yet.
    pub open: bool,
    /// The closing file that closes it.
    pub closing_file: PathBuf,
}

fn reserved() -> Result<ProjectId, StartError> {
    ProjectId::new(engine_words().reserved_project.clone())
        .map_err(|error| StartError::State(error.to_string()))
}

fn cursor(name: &str) -> Result<CursorName, StartError> {
    CursorName::new(name).map_err(|error| StartError::State(error.to_string()))
}

/// The objects of the two cursors the rule reads: the dailies' entry of the operations, and the last start by hand.
type Cursors = (Map<String, Value>, Map<String, Value>);

fn cursors(store: &Store) -> Result<Cursors, StartError> {
    let c = &words().cursor;
    let state = |error: regia_store::StoreError| StartError::State(error.to_string());
    let lock = reserved()?;
    let operations = store
        .cursor(&lock, &cursor(&c.operations)?)
        .map_err(state)?;
    let entry = operations
        .get(&c.ops)
        .and_then(|ops| ops.get(&words().dailies))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let started = store
        .cursor(&lock, &cursor(&c.started)?)
        .map_err(state)?
        .as_object()
        .cloned()
        .unwrap_or_default();
    Ok((entry, started))
}

/// The closing file of the chat started at `launched_at`, in `closings`.
fn closing_file(closings: &Path, launched_at: &str) -> PathBuf {
    let stamp = stamp_utc(launched_at).unwrap_or_default();
    closings.join(format!("{stamp}{}", words().closing.extension))
}

/// The folder of the closing files of `folder`'s chat, unless `closings` names one: the format's folder, a part at a
/// time, so the path has the system's separators.
fn closings_of(folder: &str, closings: Option<&Path>) -> PathBuf {
    closings.map_or_else(
        || {
            words()
                .closing
                .folder
                .split('/')
                .fold(PathBuf::from(folder), |path, part| path.join(part))
        },
        Path::to_path_buf,
    )
}

/// The last chat of the dailies on `store`, with its closing files in the entry's folder, `home` without one, or in
/// `closings`: none when no chat started, or when the configuration has no dailies entry.
///
/// # Errors
///
/// The state does not read.
pub fn last_chat(
    source: &Source,
    store: &Store,
    home: Option<&Path>,
    closings: Option<&Path>,
) -> Result<Option<LastChat>, StartError> {
    let (operations, _) = source.operations();
    let Some(operation) = dailies_chat(&operations) else {
        return Ok(None);
    };
    let folder = operation
        .folder
        .clone()
        .or_else(|| home.map(|home| home.display().to_string()));
    let (entry, started) = cursors(store)?;
    let Some(launched_at) = last_launch(&entry, &started) else {
        return Ok(None);
    };
    let Some(folder) = folder else {
        return Ok(None);
    };
    let closings = closings_of(&folder, closings);
    Ok(Some(LastChat {
        open: chat_open(&closings, &launched_at),
        closing_file: closing_file(&closings, &launched_at),
        launched_at,
    }))
}

/// Opens now the chat of the dailies, with the rule of one chat waiting; `force` passes over it.
///
/// # Errors
///
/// No dailies entry, a request that does not hold, or a state that does not read or write: nothing was written, and
/// no chat opened.
pub fn start_dailies(start: &Start<'_>, force: bool) -> Result<Started, StartError> {
    // One start at a time in a process: a second click while the chat opens waits, then finds it open.
    static STARTING: Mutex<()> = Mutex::new(());
    let _one = STARTING.lock().unwrap_or_else(PoisonError::into_inner);
    let (w, c, e, o) = (words(), &words().cursor, &words().entry, &words().outcomes);
    let (operations, errors) = start.source.operations();
    let operation = dailies_chat(&operations).ok_or_else(|| StartError::NoEntry {
        name: w.dailies.clone(),
        errors,
    })?;
    let folder = operation
        .folder
        .clone()
        .or_else(|| start.home.map(|home| home.display().to_string()));
    // The request is checked before anything is written: one that does not hold opens nothing and leaves no trace.
    let request =
        chat_request(start.agent, operation, folder.as_deref()).map_err(StartError::Request)?;
    let closings = closings_of(folder.as_deref().unwrap_or_default(), start.closings);
    let (entry, before) = cursors(start.store)?;
    if !force
        && let Some(last) = last_launch(&entry, &before).filter(|last| chat_open(&closings, last))
    {
        return Ok(Started::HeldByPrevious {
            closing_file: closing_file(&closings, &last),
            launched_at: last,
        });
    }
    let ChatSurface::Open(surface) = start.chat else {
        return Ok(Started::Unavailable {
            reason: w.reasons.no_chat.clone(),
        });
    };
    let now = start.now;
    let day = (start.local)(now)
        .ok_or_else(|| StartError::State(format!("no local time for the instant {now}")))?
        .date()
        .format("%Y-%m-%d")
        .to_string();
    let t = iso(now);
    let lock = reserved()?;
    let name = cursor(&c.started)?;
    let write = |value: Value| {
        start
            .store
            .write_cursor(&lock, &name, value)
            .map_err(|error| StartError::State(error.to_string()))
    };
    let mark = |outcome: &str| {
        let mut value = Map::new();
        value.insert(c.v.clone(), json!(w.version));
        value.insert(e.day.clone(), json!(day));
        value.insert(e.t.clone(), json!(t));
        value.insert(e.outcome.clone(), json!(outcome));
        value.insert(e.origin.clone(), json!(e.by_hand));
        value
    };
    // Before the effect, as the schedule does: a start that falls halfway does not open the chat a second time.
    write(Value::Object(mark(&o.in_progress)))?;
    match launch_chat(surface.as_ref(), &request) {
        Err(ChatError::NotAvailable(reason)) => {
            let back = if before.is_empty() {
                json!({c.v.as_str(): w.version})
            } else {
                Value::Object(before)
            };
            write(back)?;
            Ok(Started::Unavailable {
                reason: cut(&reason),
            })
        }
        Err(ChatError::Failed(reason)) => Ok(Started::LaunchFailed {
            reason: cut(&reason),
        }),
        Ok(receipt) => {
            let mut done = mark(&o.launched);
            done.insert(e.session.clone(), json!(receipt.session));
            write(Value::Object(done))?;
            Ok(Started::Launched {
                surface: receipt.adapter,
                session: receipt.session,
                day,
            })
        }
    }
}

fn cut(text: &str) -> String {
    text.chars().take(words().reason_chars).collect()
}
