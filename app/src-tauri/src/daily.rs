//! The dailies in the app (#479; F36, and F220–F227, F271 and F272 of the inventory): `get_daily` opens them and
//! `close_daily` writes their note (threat model §3.4).
//!
//! The core reads the dailies once, when they open (`regia_runtime::read_dailies`): the brief, each project's story
//! since the last note that covers it, «what it is about» of each task of the queue. It keeps that read until they
//! close, so the note says what was shown and takes its name from the minute they opened (the reference's §7). The
//! questions are the memo's pane of #477 with its decisions, the same in the brief and here: the note takes the answers
//! from the decisions' journal, never from the webview, which sends only the numbers of the tasks it deferred or took to
//! a chat, each checked against the queue. Dailies the app's end or another day cut short leave their answers there, and
//! the next note has them (#966). The note is written once, never over another one, in the folder that read
//! found (#975: the prototype's, or the desk's without it), and committed alone; the webview knows only whether there
//! is one, and with none the dailies do not close. The
//! queue is without the tasks answered just before the dailies opened, whose answer the read was too early to know, and
//! comes with the deferrals of the day, those of before a restart too (#968).
//! Nothing here takes a lock, opens a step or starts a worker (§6).

use std::sync::{Arc, Mutex, PoisonError};

use jiff::Timestamp;
use regia_core::Status;
use regia_core::daily::{Applied, Choice};
use regia_i18n::Catalog;
use regia_runtime::daily::{Answer, CloseError, DailyRead, DossierSync, NotesHome, closing};
use regia_runtime::{BriefError, config_message};
use tauri::State;

use crate::decide::{Decisions, Entry, same_day};
use crate::ipc::{ClosedView, DailyView, DecidedOutcome, DoneDecision, StatusView};
use crate::settings::Store;

/// The most numbers a list of `close_daily` may carry: more than any queue has.
const MAX_LISTED: usize = 1_000;

/// The dailies' reads and writes: the machine's, or a test's.
pub trait Source: Send + Sync {
    /// The dailies, read at `now`.
    fn read(&self, now: Timestamp) -> Result<DailyRead, BriefError>;
    /// Writes the note `text`, named `name`, in `home`, the folder the dailies found when they opened, only if no note
    /// has that name, and commits it alone.
    fn write(
        &self,
        home: Option<&NotesHome>,
        name: &str,
        text: &str,
    ) -> Result<DossierSync, CloseError>;
}

/// The machine's: the configuration, `gh`, the dossiers' git and the folder of the notes, as the CLI reads them.
#[cfg(not(feature = "smoke"))]
pub struct MachineSource;

#[cfg(not(feature = "smoke"))]
impl Source for MachineSource {
    fn read(&self, now: Timestamp) -> Result<DailyRead, BriefError> {
        regia_runtime::read_dailies(now)
    }

    fn write(
        &self,
        home: Option<&NotesHome>,
        name: &str,
        text: &str,
    ) -> Result<DossierSync, CloseError> {
        regia_runtime::write_note(home, name, text)
    }
}

/// A smoke run's: it reads no tracker and writes no note.
#[cfg(feature = "smoke")]
pub struct UnwiredSource;

#[cfg(feature = "smoke")]
impl Source for UnwiredSource {
    fn read(&self, _now: Timestamp) -> Result<DailyRead, BriefError> {
        Err(BriefError::Tracker(regia_core::TrackerError::Unavailable(
            "a smoke run reads no tracker".to_owned(),
        )))
    }

    fn write(
        &self,
        _home: Option<&NotesHome>,
        name: &str,
        _text: &str,
    ) -> Result<DossierSync, CloseError> {
        Err(CloseError::Write {
            name: name.to_owned(),
            source: std::io::Error::other("a smoke run writes no note"),
        })
    }
}

/// The dailies, managed by Tauri: their source, the clock, and the dailies open until their note is written.
pub struct Dailies {
    source: Arc<dyn Source>,
    now: Arc<dyn Fn() -> Timestamp + Send + Sync>,
    open: Mutex<Option<DailyRead>>,
}

impl Dailies {
    pub fn new(source: Arc<dyn Source>) -> Dailies {
        Dailies {
            source,
            now: Arc::new(Timestamp::now),
            open: Mutex::new(None),
        }
    }

    /// On a clock of the test's own.
    #[cfg(test)]
    pub fn with_clock(mut self, now: Arc<dyn Fn() -> Timestamp + Send + Sync>) -> Dailies {
        self.now = now;
        self
    }

    /// The dailies open, or read now when none are: those opened on an earlier day of this machine are read again, as
    /// today's. With no folder for their note (#975) they stay as they opened, answers and minute, and only the folder is
    /// looked for again, with the notes in it and a read of the tracker: the desk may have been made since, as the screen
    /// says to do. Two calls at once read once.
    fn open(&self, decisions: &Decisions) -> Result<DailyView, BriefError> {
        let now = (self.now)();
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let view = |read: &DailyRead| {
            let mut view = DailyView::from(read);
            view.brief.done_today = decisions.today(&read.brief);
            view
        };
        if let Some(read) = open.as_mut().filter(|read| same_day(read.opened, now)) {
            if read.home.is_none()
                && let Ok(again) = self.source.read(now)
            {
                (read.home, read.notes) = (again.home, again.notes);
            }
            return Ok(view(read));
        }
        let mut read = self.source.read(now)?;
        decisions.settle(&mut read.brief, now);
        let view = view(&read);
        *open = Some(read);
        Ok(view)
    }

    /// Writes the note of the dailies open: the journal's decisions, those since they opened and those of before that no
    /// note has, `deferred` and `discussed` checked against their queue. Once the note is written, or found there
    /// already, the dailies are closed: the next `get_daily` reads new ones, which start from that note. A note not
    /// written leaves them open, to try again.
    fn close(
        &self,
        decisions: &Decisions,
        deferred: &[u32],
        discussed: &[u32],
    ) -> Result<ClosedView, String> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let read = open
            .as_ref()
            .ok_or_else(|| "the dailies are not open".to_owned())?;
        let deferred = numbers(deferred, read)?;
        let discussed = numbers(discussed, read)?;
        let answers: Vec<Answer> = decisions
            .since(Timestamp::MIN)
            .iter()
            .filter_map(answer)
            .collect();
        let note = closing(read, &answers, &deferred, &discussed);
        match self
            .source
            .write(read.home.as_ref(), &note.name, &note.text)
        {
            Ok(sync) => {
                *open = None;
                Ok(ClosedView::of(&note, &sync))
            }
            Err(error @ CloseError::Exists(_)) => {
                *open = None;
                Err(error.to_string())
            }
            Err(error) => Err(error.to_string()),
        }
    }
}

/// The tasks of `list`, each one of the queue of `read`; any other is refused, and the whole list with it.
fn numbers(list: &[u32], read: &DailyRead) -> Result<Vec<u64>, String> {
    if list.len() > MAX_LISTED {
        return Err(format!("more than {MAX_LISTED} tasks"));
    }
    list.iter()
        .map(|&number| {
            let number = u64::from(number);
            if read.items.contains_key(&number) {
                Ok(number)
            } else {
                Err(format!("#{number} is not a task of these dailies"))
            }
        })
        .collect()
}

fn status(view: StatusView) -> Status {
    match view {
        StatusView::Inbox => Status::Inbox,
        StatusView::Proposal => Status::Proposal,
        StatusView::Approved => Status::Approved,
        StatusView::InProgress => Status::InProgress,
        StatusView::Decision => Status::Decision,
        StatusView::Done => Status::Done,
        StatusView::Discarded => Status::Discarded,
    }
}

/// A line of the journal as the note says it: the choice, and what was written. A Decision is discarded with an answer
/// (#972), and the note says that too (#966). A Proposal is discarded with none, whatever its line has: with no comment,
/// the notes already written know it by the discard's word alone ([`regia_core::daily::Told::take`]). A deferral is no
/// answer (#968): the note has it from the queue.
fn answer(entry: &Entry) -> Option<Answer> {
    let done = &entry.done;
    let words = || entry.words.clone().unwrap_or_default();
    // With nothing written there is no comment to tell them apart: the question the owner saw does.
    let asked = entry.question.as_ref().and_then(|question| question.status);
    let gate = done.comment_url.is_some() || asked == Some(StatusView::Decision);
    let choice = match (done.decision, &done.option) {
        (DoneDecision::Approve, _) => Choice::Approve,
        (DoneDecision::Discard, _) if !gate => Choice::Discard,
        (DoneDecision::Discard, Some(letter)) => Choice::DiscardOption(letter.clone()),
        (DoneDecision::Discard, None) => Choice::DiscardWords(words()),
        (DoneDecision::Answer, Some(letter)) => Choice::Option(letter.clone()),
        (DoneDecision::Answer, None) => Choice::Words(words()),
        (DoneDecision::Defer, _) => return None,
    };
    let reason = || done.reason.clone().unwrap_or_default();
    let applied = match done.outcome {
        DecidedOutcome::Written => Applied::Written {
            comment_url: done.comment_url.clone(),
            status: done.status.map(status),
        },
        DecidedOutcome::Partial => Applied::Partial {
            comment_url: done.comment_url.clone(),
            reason: reason(),
        },
        DecidedOutcome::Declined => Applied::Declined,
        DecidedOutcome::Changed => Applied::Changed,
        DecidedOutcome::Failed => Applied::Failed { reason: reason() },
        DecidedOutcome::Deferred => return None,
    };
    Some(Answer {
        number: done.number,
        at: entry.at()?,
        choice,
        applied,
    })
}

/// An error of the tracker's configuration in the catalog's words and the app's language, as the brief says it; any
/// other as it is.
fn said(error: BriefError, store: &Store) -> String {
    match error {
        BriefError::Format(error) => config_message(&error, &Catalog::new(store.load().speaks())),
        other => other.to_string(),
    }
}

/// The dailies: the open ones, or read now. Off the main thread: reading the tracker and the dossiers takes seconds.
#[tauri::command(async)]
pub fn get_daily(
    dailies: State<'_, Dailies>,
    decisions: State<'_, Decisions>,
    store: State<'_, Store>,
) -> Result<DailyView, String> {
    dailies
        .open(&decisions)
        .map_err(|error| said(error, &store))
}

/// Closes the dailies open with their note (threat model §3.4): `deferred` and `discussed` are the numbers of the tasks
/// the owner deferred or took to a chat, each one of their queue. The answer says the note written and its commit as
/// it went; arguments of another shape are refused before the core.
#[tauri::command(async, rename_all = "snake_case")]
pub fn close_daily(
    dailies: State<'_, Dailies>,
    decisions: State<'_, Decisions>,
    deferred: Vec<u32>,
    discussed: Vec<u32>,
) -> Result<ClosedView, String> {
    dailies.close(&decisions, &deferred, &discussed)
}

#[cfg(test)]
pub(crate) mod tests;
