//! The dailies' commands on a source of paper and a journal of the test's own: the read kept until the note, the note
//! from the journal and the queue, the numbers checked, a note never written twice.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use jiff::SignedDuration;
use regia_core::IssueState;
use regia_core::daily::{
    NoteFile, ProjectSince, ProjectStory, QueueItem, ReportLine, SinceFrom, StoryIssue,
};
use regia_runtime::daily::{About, Outcome, Unread};

use super::*;
use crate::decide::tests::{Paper as Desk, Recorded, folder, quiet, task};
use crate::decide::{Decisions, JOURNAL};
use crate::ipc::{DoneView, GateDecision, NoteSync};

/// The minute the dailies of these tests open.
pub(crate) fn opened() -> Timestamp {
    "2026-03-04T09:30:12Z".parse().unwrap()
}

fn item(number: u64, title: &str) -> QueueItem {
    QueueItem {
        number,
        title: title.to_owned(),
        url: Some(format!(
            "https://github.com/example/tracker/issues/{number}"
        )),
    }
}

/// The dailies read at `now`: the brief of the IPC's tests, whose queue is 60, 21, 53, 18, then 50, which needs a
/// session; 53 blocks 70; one project without news, one whose folder is not on this machine.
pub(crate) fn read(now: Timestamp) -> DailyRead {
    let brief = crate::ipc::tests::brief();
    let items: BTreeMap<u64, QueueItem> = brief
        .waiting_on_owner
        .iter()
        .map(|entry| {
            (
                entry.task.number,
                item(entry.task.number, &entry.task.title),
            )
        })
        .collect();
    let report = ReportLine {
        path: ".regia/report/2026-03-03-60-probe.md".to_owned(),
        date: "2026-03-03".to_owned(),
        task: Some(60),
        kind: Some("gate".to_owned()),
        summary: "The probe is ready; one choice is left.".to_owned(),
    };
    let about = BTreeMap::from([(
        60,
        About {
            goal: Some("Ship the probe.".to_owned()),
            report: Some(report),
        },
    )]);
    let mut blocked = task(70, Status::Approved, "waits for 53");
    blocked.blocked_by = vec![(53, IssueState::Open)];
    let waiting = brief.waiting_on_owner.iter();
    let tasks = waiting
        .map(|entry| entry.task.clone())
        .chain([blocked])
        .collect();
    DailyRead {
        brief,
        opened: now,
        home: Some(NotesHome::Prototype(PathBuf::from("home"))),
        last_note: None,
        notes: Vec::new(),
        since: Vec::new(),
        stories: Vec::new(),
        idle: vec!["beta".to_owned()],
        unread: vec![("gamma".to_owned(), Unread::NoFolder)],
        about,
        items,
        tasks,
    }
}

/// The dailies of [`read`], with a story, where the address of every issue is `url` (#820) and the task closed has a title
/// on two lines, with marks of code, markup and a character that hides (#965).
pub(crate) fn read_with_addresses(url: &str) -> DailyRead {
    let mut read = read(opened());
    for item in read.items.values_mut() {
        item.url = Some(url.to_owned());
    }
    read.stories = vec![ProjectStory {
        project: "alpha".to_owned(),
        since: ProjectSince {
            project: "alpha".to_owned(),
            at: opened(),
            from: SinceFrom::Week,
        },
        closed: vec![StoryIssue {
            number: 12,
            title: "Sow `beans` early\u{202E}\n<b>not</b> late".to_owned(),
            url: Some(url.to_owned()),
        }],
        changed: 0,
        reports: Vec::new(),
        commits: 0,
        decisions: 0,
        in_brief: None,
    }];
    read
}

/// A source of paper: the dailies of [`read`], and a home that keeps the notes it is given, which the next read finds.
pub(crate) struct Notes {
    pub(crate) reads: AtomicUsize,
    /// The folder of the notes the next read finds.
    pub(crate) home: Mutex<Option<PathBuf>>,
    pub(crate) written: Mutex<Vec<(String, String)>>,
    /// The folder each note was written in.
    pub(crate) written_in: Mutex<Vec<PathBuf>>,
    /// A note of that minute is there already.
    pub(crate) there: AtomicBool,
}

impl Default for Notes {
    fn default() -> Notes {
        Notes {
            reads: AtomicUsize::default(),
            home: Mutex::new(Some(PathBuf::from("home"))),
            written: Mutex::default(),
            written_in: Mutex::default(),
            there: AtomicBool::default(),
        }
    }
}

impl Source for Notes {
    fn read(&self, now: Timestamp) -> Result<DailyRead, BriefError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        let home = self.home.lock().unwrap().clone().map(NotesHome::Desk);
        let mut notes = Vec::new();
        if home.is_some() {
            for (name, text) in self.written.lock().unwrap().iter() {
                let (name, text) = (name.clone(), text.clone());
                notes.push(NoteFile { name, text });
            }
        }
        Ok(DailyRead {
            home,
            notes,
            ..read(now)
        })
    }

    fn write(
        &self,
        home: Option<&NotesHome>,
        name: &str,
        text: &str,
    ) -> Result<DossierSync, CloseError> {
        let home = home.ok_or(CloseError::NoHome)?;
        if self.there.load(Ordering::SeqCst) {
            return Err(CloseError::Exists(name.to_owned()));
        }
        self.written_in
            .lock()
            .unwrap()
            .push(home.folder().to_path_buf());
        self.written
            .lock()
            .unwrap()
            .push((name.to_owned(), text.to_owned()));
        Ok(DossierSync {
            outcome: Outcome::Pushed,
            folder: Some("home".to_owned()),
            branch: Some("main".to_owned()),
            sha: Some("0123456789abcdef0123456789abcdef01234567".to_owned()),
            files: vec![format!(".regia/notes/{name}")],
            reason: None,
            ahead: None,
        })
    }
}

/// The dailies on `notes`, on a clock the test moves.
pub(crate) fn dailies(notes: &Arc<Notes>, clock: &Arc<Mutex<Timestamp>>) -> Dailies {
    let clock = Arc::clone(clock);
    Dailies::new(Arc::clone(notes) as Arc<dyn Source>)
        .with_clock(Arc::new(move || *clock.lock().unwrap()))
}

/// A line of the journal, `minutes` after the dailies opened.
pub(crate) fn line(
    minutes: i64,
    number: u64,
    decision: GateDecision,
    option: Option<&str>,
    outcome: DecidedOutcome,
    status: Option<StatusView>,
    words: Option<&str>,
) -> String {
    let entry = Entry {
        done: DoneView {
            at: (opened() + SignedDuration::from_mins(minutes))
                .strftime("%Y-%m-%dT%H:%M:%SZ")
                .to_string(),
            until: None,
            number,
            title: String::new(),
            decision: decision.into(),
            option: option.map(str::to_owned),
            outcome,
            status,
            comment_url: (outcome == DecidedOutcome::Written).then(|| {
                format!("https://github.com/example/tracker/issues/{number}#issuecomment-1")
            }),
            reason: (outcome == DecidedOutcome::Failed).then(|| "the tracker said no".to_owned()),
        },
        words: words.map(str::to_owned),
        question: None,
    };
    serde_json::to_string(&entry).unwrap()
}

/// The decisions of these tests, with `lines` in their journal.
pub(crate) fn decisions(name: &str, lines: &[String]) -> Decisions {
    let dir = folder(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(JOURNAL), lines.join("\n") + "\n").unwrap();
    Decisions::new(Desk::with([]), Arc::new(Recorded::default()), Some(dir))
}

/// The lines of `text` that begin with `head`.
fn lines_of<'a>(text: &'a str, head: &str) -> Vec<&'a str> {
    text.lines().filter(|line| line.starts_with(head)).collect()
}

#[test]
fn the_dailies_stay_open_until_their_note_is_written() {
    let notes = Arc::new(Notes::default());
    let clock = Arc::new(Mutex::new(opened()));
    let dailies = dailies(&notes, &clock);
    let first = dailies.open(&quiet()).unwrap();
    *clock.lock().unwrap() = opened() + SignedDuration::from_mins(20);
    let again = dailies.open(&quiet()).unwrap();
    assert_eq!(notes.reads.load(Ordering::SeqCst), 1, "read once");
    assert_eq!(first, again, "the same dailies, at the same minute");
    assert_eq!(first.note, "2026-03-04-0930.md");
    assert_eq!(first.opened, "2026-03-04T09:30:12Z");

    let decisions = decisions(
        "daily-open",
        &[
            // Before the dailies opened, and in no note: theirs too, with its day, and not among those they count (#966).
            line(
                -60,
                60,
                GateDecision::Answer,
                Some("A"),
                DecidedOutcome::Written,
                Some(StatusView::Approved),
                None,
            ),
            line(
                2,
                60,
                GateDecision::Answer,
                Some("B"),
                DecidedOutcome::Written,
                Some(StatusView::Approved),
                None,
            ),
            line(
                4,
                21,
                GateDecision::Answer,
                None,
                DecidedOutcome::Failed,
                None,
                Some("a week\nis enough"),
            ),
            line(
                6,
                53,
                GateDecision::Discard,
                None,
                DecidedOutcome::Written,
                Some(StatusView::Discarded),
                None,
            ),
            // Not a task of the queue.
            line(
                7,
                99,
                GateDecision::Approve,
                None,
                DecidedOutcome::Written,
                Some(StatusView::Approved),
                None,
            ),
        ],
    );
    let closed = dailies.close(&decisions, &[18], &[]).unwrap();
    assert_eq!(
        (
            closed.note.as_str(),
            closed.sync,
            closed.applied,
            closed.left
        ),
        ("2026-03-04-0930.md", NoteSync::Pushed, 2, 3)
    );
    let written = notes.written.lock().unwrap().clone();
    assert_eq!(written.len(), 1, "one note");
    let (name, text) = &written[0];
    assert_eq!((name.as_str(), text), (closed.note.as_str(), &closed.text));
    let sixty = lines_of(text, "- #60 ");
    assert_eq!(sixty.len(), 2, "{text}");
    assert!(
        sixty[0].contains(&format!("{} → A; ", day("2026-03-04"))),
        "the answer of before: {text}"
    );
    assert!(sixty[1].contains("b → B; "), "the newest answer: {text}");
    let failed = lines_of(text, "- #21 ");
    assert!(
        failed.len() == 2 && failed[0].contains("a week is enough"),
        "the owner's words, on one line, and still in the queue: {text}"
    );
    assert_eq!(
        lines_of(text, "- #18 ").len(),
        2,
        "deferred: answered, and still in the queue: {text}"
    );
    assert_eq!(lines_of(text, "- #50 ").len(), 1, "not reached: {text}");
    let orphan = lines_of(text, "- #70 ");
    assert!(
        orphan.len() == 1 && orphan[0].contains("#53"),
        "the task the discarded one blocked: {text}"
    );
    assert!(lines_of(text, "- #99 ").is_empty(), "{text}");
    let order: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("- #"))
        .map(|line| line.split(' ').next().unwrap())
        .collect();
    assert_eq!(
        order,
        ["60", "60", "21", "53", "18", "21", "18", "50", "70"],
        "the answer of before, then the queue's order: {text}"
    );

    assert_eq!(
        dailies.close(&decisions, &[], &[]).unwrap_err(),
        "the dailies are not open",
        "closed once"
    );
    let next = dailies.open(&quiet()).unwrap();
    assert_eq!(
        notes.reads.load(Ordering::SeqCst),
        2,
        "the next dailies are read anew"
    );
    assert_eq!(next.note, "2026-03-04-0950.md");
}

/// A task is never decided twice (#477): the core refuses a second decision, as changed meanwhile or no longer
/// waiting, and its journal keeps the refusal. The note keeps the decision that reached the tracker, made in the brief or
/// in the dailies alike, over a later refusal and over a deferral (#439/D10); a decision declined and then written is
/// written; with nothing written the task stays in the queue, as the webview counts it (#439/D22).
#[test]
fn a_decision_written_is_the_answer_and_a_refusal_after_it_is_not() {
    let notes = Arc::new(Notes::default());
    let clock = Arc::new(Mutex::new(opened()));
    let dailies = dailies(&notes, &clock);
    dailies.open(&quiet()).unwrap();
    let answer = |minutes, number, option, outcome, status| {
        line(
            minutes,
            number,
            GateDecision::Answer,
            Some(option),
            outcome,
            status,
            None,
        )
    };
    let approved = Some(StatusView::Approved);
    let decisions = decisions(
        "daily-twice",
        &[
            // Decided in the brief, then again in the dailies: refused, as changed and as no longer waiting.
            answer(2, 60, "B", DecidedOutcome::Written, approved),
            answer(3, 60, "A", DecidedOutcome::Changed, None),
            answer(4, 60, "A", DecidedOutcome::Failed, None),
            // Declined at the native confirmation, then written.
            answer(5, 21, "A", DecidedOutcome::Declined, None),
            answer(6, 21, "C", DecidedOutcome::Written, approved),
            // Nothing written: the newest attempt, and the task stays in the queue.
            answer(7, 53, "A", DecidedOutcome::Failed, None),
            answer(8, 53, "B", DecidedOutcome::Changed, None),
            // Failed, then deferred: the deferral.
            answer(9, 18, "A", DecidedOutcome::Failed, None),
        ],
    );
    // 60 is deferred too, after its decision was written: the decision stays.
    let closed = dailies.close(&decisions, &[60, 18], &[]).unwrap();
    let text = &closed.text;
    let of = |number: u64| lines_of(text, &format!("- #{number} "));
    let sixty = of(60);
    assert!(sixty.len() == 1 && sixty[0].contains(" → B; "), "{text}");
    let twenty_one = of(21);
    assert!(
        twenty_one.len() == 1 && twenty_one[0].contains(" → C; "),
        "{text}"
    );
    let words = regia_core::daily::words();
    let fifty_three = of(53);
    assert!(
        fifty_three.len() == 2
            && fifty_three[0].contains(" → B; ")
            && fifty_three[0].contains(&words.answer.changed)
            && fifty_three[1].ends_with(&words.answer.not_applied),
        "{text}"
    );
    let eighteen = of(18);
    assert!(
        eighteen.len() == 2 && eighteen[1].ends_with(&words.answer.deferred),
        "{text}"
    );
    assert!(of(70).is_empty(), "53 was not discarded: {text}");
    assert_eq!(
        (closed.applied, closed.left),
        (2, 3),
        "60 and 21 written; 53, 18 and 50 in the queue: {text}"
    );
}

#[test]
fn a_task_out_of_the_queue_is_refused_and_nothing_is_written() {
    let notes = Arc::new(Notes::default());
    let clock = Arc::new(Mutex::new(opened()));
    let dailies = dailies(&notes, &clock);
    dailies.open(&quiet()).unwrap();
    let decisions = decisions("daily-refused", &[]);
    for (deferred, discussed) in [(vec![999], vec![]), (vec![60], vec![70]), (vec![0], vec![])] {
        let refused = dailies.close(&decisions, &deferred, &discussed);
        assert!(refused.is_err(), "{deferred:?} {discussed:?}: {refused:?}");
    }
    assert!(
        dailies
            .close(&decisions, &vec![60; MAX_LISTED + 1], &[])
            .is_err()
    );
    assert!(notes.written.lock().unwrap().is_empty());
    let closed = dailies.close(&decisions, &[60], &[21, 21]).unwrap();
    assert_eq!(
        (closed.applied, closed.left),
        (0, 5),
        "still open, then closed"
    );
}

#[test]
fn a_note_already_there_closes_the_dailies_and_is_not_written_over() {
    let notes = Arc::new(Notes::default());
    notes.there.store(true, Ordering::SeqCst);
    let clock = Arc::new(Mutex::new(opened()));
    let dailies = dailies(&notes, &clock);
    dailies.open(&quiet()).unwrap();
    let decisions = decisions("daily-there", &[]);
    let error = dailies.close(&decisions, &[], &[]).unwrap_err();
    assert!(error.contains("2026-03-04-0930.md"), "{error}");
    assert!(notes.written.lock().unwrap().is_empty());
    dailies.open(&quiet()).unwrap();
    assert_eq!(notes.reads.load(Ordering::SeqCst), 2, "read anew");
}

/// #975: the note goes in the folder the dailies found when they opened, where their story started from, whatever this
/// computer would answer when they close.
#[test]
fn the_note_goes_in_the_folder_the_dailies_found_when_they_opened() {
    let notes = Arc::new(Notes::default());
    *notes.home.lock().unwrap() = Some(PathBuf::from("desk"));
    let dailies = dailies(&notes, &Arc::new(Mutex::new(opened())));
    assert!(dailies.open(&quiet()).unwrap().home);
    *notes.home.lock().unwrap() = Some(PathBuf::from("elsewhere"));
    dailies
        .close(&decisions("daily-folder", &[]), &[], &[])
        .unwrap();
    assert_eq!(*notes.written_in.lock().unwrap(), [PathBuf::from("desk")]);
}

/// #975: with no folder for their note the dailies do not close and nothing is written; once the desk is made, as the
/// screen says to do, the same dailies opened again find its folder, and their note has the answers given before it.
#[test]
fn dailies_with_no_folder_for_their_note_find_the_desk_made_since() {
    let notes = Arc::new(Notes::default());
    *notes.home.lock().unwrap() = None;
    let clock = Arc::new(Mutex::new(opened()));
    let dailies = dailies(&notes, &clock);
    let answer = line(
        2,
        60,
        GateDecision::Answer,
        Some("B"),
        DecidedOutcome::Written,
        Some(StatusView::Approved),
        None,
    );
    let decisions = decisions("daily-no-folder", &[answer]);
    let first = dailies.open(&quiet()).unwrap();
    assert!(!first.home);
    let refused = dailies.close(&decisions, &[], &[]).unwrap_err();
    assert_eq!(refused, CloseError::NoHome.to_string());
    assert!(notes.written.lock().unwrap().is_empty());
    *clock.lock().unwrap() = opened() + SignedDuration::from_mins(20);
    *notes.home.lock().unwrap() = Some(PathBuf::from("desk"));
    let again = dailies.open(&quiet()).unwrap();
    assert!(again.home);
    assert_eq!((again.opened, again.note), (first.opened, first.note));
    let closed = dailies.close(&decisions, &[], &[]).unwrap();
    let sixty = lines_of(&closed.text, "- #60 ");
    assert!(
        sixty.len() == 1 && sixty[0].contains(" → B; "),
        "{}",
        closed.text
    );
    assert_eq!(*notes.written_in.lock().unwrap(), [PathBuf::from("desk")]);
}

#[test]
fn the_dailies_of_an_earlier_day_are_read_again() {
    let notes = Arc::new(Notes::default());
    let clock = Arc::new(Mutex::new(opened()));
    let dailies = dailies(&notes, &clock);
    dailies.open(&quiet()).unwrap();
    *clock.lock().unwrap() = opened() + SignedDuration::from_hours(24);
    let next = dailies.open(&quiet()).unwrap();
    assert_eq!(notes.reads.load(Ordering::SeqCst), 2);
    assert_eq!(next.note, "2026-03-05-0930.md");
}

/// The day of an answer given before the dailies whose note has it, as the note says it.
fn day(date: &str) -> String {
    let given = &regia_core::daily::words().answer.given;
    given.replace("{date}", date)
}

/// #966, acceptance 1, 2 and 4: the app ends with the dailies open, and the next note has the answers given in them, each
/// with its day, a Proposal approved with no comment too; what did not reach the tracker is not among them, and none
/// counts as these dailies'. The note after that has none again, and neither do dailies opened just after others closed
/// with their own answers.
#[test]
fn the_answers_of_dailies_cut_short_are_in_the_next_note_and_in_no_other() {
    let notes = Arc::new(Notes::default());
    let clock = Arc::new(Mutex::new(opened()));
    let answer = |minutes, number, outcome, status| {
        let decision = GateDecision::Answer;
        line(minutes, number, decision, Some("B"), outcome, status, None)
    };
    let approved = Some(StatusView::Approved);
    let approve = |minutes, outcome, status| {
        let line = line(
            minutes,
            21,
            GateDecision::Approve,
            None,
            outcome,
            status,
            None,
        );
        let mut line: serde_json::Value = serde_json::from_str(&line).unwrap();
        line["comment_url"] = serde_json::Value::Null;
        line.to_string()
    };
    let first = [
        answer(2, 60, DecidedOutcome::Written, approved),
        approve(3, DecidedOutcome::Declined, None),
        approve(4, DecidedOutcome::Written, approved),
        answer(5, 18, DecidedOutcome::Failed, None),
        answer(6, 50, DecidedOutcome::Changed, None),
        answer(7, 53, DecidedOutcome::Declined, None),
    ];
    let rows = |text: &str| -> Vec<String> {
        let words = &regia_core::daily::words().note;
        let questions = text.split_once(words.questions.as_str()).unwrap().1;
        let questions = questions.split_once(words.queue.as_str()).unwrap().0;
        lines_of(questions, "- #")
            .into_iter()
            .map(str::to_owned)
            .collect()
    };
    let words = &regia_core::daily::words().answer;

    dailies(&notes, &clock).open(&quiet()).unwrap();
    // The app ends: a new one, on the same journal, the day after.
    *clock.lock().unwrap() += SignedDuration::from_hours(24);
    let next = dailies(&notes, &clock);
    next.open(&quiet()).unwrap();
    let closed = next.close(&decisions("daily-cut", &first), &[], &[]);
    let closed = closed.unwrap();
    let told = rows(&closed.text);
    assert_eq!(told.len(), 2, "{}", closed.text);
    let (day, status) = (day("2026-03-04"), &words.status);
    assert!(
        told[0].starts_with("- #60 ")
            && told[0].contains(&format!(" b {day} → B; "))
            && told[0].contains("/60#issuecomment-1, "),
        "{told:?}"
    );
    assert!(
        told[1].starts_with("- #21 ")
            && told[1].contains(&format!(" a {day} → {}; ", words.approve))
            && told[1].contains(&format!("{} {status} ", words.applied)),
        "{told:?}"
    );
    assert_eq!((closed.applied, closed.left), (0, 5), "none is of these");

    // The next dailies have an answer of their own, and close with it.
    *clock.lock().unwrap() += SignedDuration::from_mins(1);
    next.open(&quiet()).unwrap();
    let mut then = first.to_vec();
    then.push(approve(24 * 60 + 2, DecidedOutcome::Written, approved));
    let closed = next.close(&decisions("daily-own", &then), &[], &[]);
    let told = rows(&closed.unwrap().text);
    assert!(
        told.len() == 1 && told[0].contains(&format!(" a → {}; ", words.approve)),
        "their own, and nothing of before: {told:?}"
    );
    *clock.lock().unwrap() += SignedDuration::from_mins(2);
    next.open(&quiet()).unwrap();
    let closed = next.close(&decisions("daily-after", &then), &[], &[]);
    assert_eq!(rows(&closed.unwrap().text), Vec::<String>::new());
}

/// A discard as the journal keeps it, `minutes` after the dailies opened, of a task that asked as `asked`: a Proposal's has
/// no comment, whatever else its line has.
fn discard(
    minutes: i64,
    number: u64,
    asked: StatusView,
    option: Option<&str>,
    words: Option<&str>,
    outcome: DecidedOutcome,
) -> String {
    let status = (outcome == DecidedOutcome::Written).then_some(StatusView::Discarded);
    let kept = line(
        minutes,
        number,
        GateDecision::Discard,
        option,
        outcome,
        status,
        words,
    );
    let mut kept: serde_json::Value = serde_json::from_str(&kept).unwrap();
    kept["question"] = serde_json::json!({ "status": asked, "spec_hash": "", "updated_at": "" });
    if asked == StatusView::Proposal {
        kept["comment_url"] = serde_json::Value::Null;
    }
    kept.to_string()
}

/// #966, acceptance 9: from the journal's line to the note, a Decision discarded has the answer that went with it (#972),
/// a letter or words, as one answered has: before these dailies or in them, and with nothing written too.
#[test]
fn a_decision_discarded_has_its_answer_in_the_note() {
    let notes = Arc::new(Notes::default());
    let dailies = dailies(&notes, &Arc::new(Mutex::new(opened())));
    dailies.open(&quiet()).unwrap();
    let (gate, written) = (StatusView::Decision, DecidedOutcome::Written);
    let own = Some("none\nof **them**");
    let journal = [
        discard(-30, 60, gate, Some("A"), None, written),
        discard(2, 21, gate, Some("B"), None, written),
        discard(3, 53, gate, None, own, written),
        discard(4, 18, gate, Some("C"), None, DecidedOutcome::Declined),
    ];
    let closed = dailies.close(&decisions("daily-discarded", &journal), &[], &[]);
    let text = closed.unwrap().text;
    let words = &regia_core::daily::words().answer;
    let (said, day) = (&words.discard_answer, day("2026-03-04"));
    let sent = format!("; {} {} ", words.applied, words.comment);
    let kept = format!("; {} {}: {}", words.applied, words.nothing, words.declined);
    for (number, row) in [
        (60, format!(" {day} → {said} A{sent}")),
        (21, format!(" a → {said} B{sent}")),
        (53, format!(" → {said}: none of them{sent}")),
        (18, format!(" → {said} C{kept}")),
    ] {
        let rows = lines_of(&text, &format!("- #{number} "));
        assert!(rows[0].contains(&row), "#{number}, {row:?}: {text}");
    }
}

/// The golden note of the conformance tests, whose row of #60 is a Proposal's discard, to the letter as the notes already
/// written have it.
const NOTE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/regia-conformance/tests/golden/daily/note.md"
));

/// #966, acceptance 10: a Proposal is discarded with no comment, so a note already written has it by its row's words alone.
/// They are the same whatever the journal's line has, a letter and words too, and the next note does not tell it again.
#[test]
fn a_proposal_discarded_that_a_note_has_is_not_in_the_next() {
    let row = NOTE.lines().find(|row| row.starts_with("- #60 ")).unwrap();
    let (_, said) = row.split_once(" → ").unwrap();
    let (letter, own) = (Some("A"), Some("not now"));
    let line = discard(
        -20,
        60,
        StatusView::Proposal,
        letter,
        own,
        DecidedOutcome::Written,
    );
    let journal = decisions("daily-proposal", &[line]);
    for (note, told) in [(NOTE.to_owned(), 0), (NOTE.replace(row, ""), 1)] {
        let notes = Arc::new(Notes::default());
        let name = "2026-03-04-0900.md".to_owned();
        notes.written.lock().unwrap().push((name, note));
        let dailies = dailies(&notes, &Arc::new(Mutex::new(opened())));
        dailies.open(&quiet()).unwrap();
        let text = dailies.close(&journal, &[], &[]).unwrap().text;
        let mut rows = lines_of(&text, "- #60 ");
        rows.retain(|row| row.contains(" → "));
        assert_eq!(rows.len(), told, "{text}");
        let same = rows.iter().all(|row| row.ends_with(&format!(" → {said}")));
        assert!(same, "{text}");
    }
}

/// #966: the desk found again on dailies already open (#975) comes with its notes, and no answer they have is told again.
#[test]
fn the_folder_found_later_comes_with_its_notes() {
    let notes = Arc::new(Notes::default());
    let clock = Arc::new(Mutex::new(opened()));
    let answer = line(
        2,
        60,
        GateDecision::Answer,
        Some("B"),
        DecidedOutcome::Written,
        Some(StatusView::Approved),
        None,
    );
    let journal = decisions("daily-found", &[answer]);
    let dailies = dailies(&notes, &clock);
    dailies.open(&quiet()).unwrap();
    dailies.close(&journal, &[], &[]).unwrap();
    let home = notes.home.lock().unwrap().take();
    *clock.lock().unwrap() += SignedDuration::from_mins(5);
    assert!(!dailies.open(&quiet()).unwrap().home);
    *notes.home.lock().unwrap() = home;
    assert!(dailies.open(&quiet()).unwrap().home);
    let text = dailies.close(&journal, &[], &[]).unwrap().text;
    assert_eq!(lines_of(&text, "- #60 ").len(), 1, "in the queue: {text}");
}

/// #968: a task answered just before the dailies opened, which their read still has waiting, is not in their queue; one
/// that asks something else is. The note has that answer either way (#966).
#[test]
fn a_task_answered_just_before_is_not_asked_in_the_dailies() {
    use crate::decide::tests::{MEMO, app, detail};
    let ago = opened() - SignedDuration::from_secs(20);
    let clock = Arc::new(Mutex::new(ago));
    let dir = folder("daily-settled");
    std::fs::create_dir_all(&dir).unwrap();
    let gate = detail(60, Status::Decision, Some(MEMO));
    let line = serde_json::json!({
        "at": ago.strftime("%Y-%m-%dT%H:%M:%SZ").to_string(), "number": 60, "title": "b", "decision": "answer",
        "option": "B", "outcome": "written", "status": "approved", "comment_url": null, "reason": null,
        "question": { "status": "decision", "spec_hash": gate.spec_hash, "updated_at": "" }
    });
    std::fs::write(dir.join(JOURNAL), format!("{line}\n")).unwrap();
    *clock.lock().unwrap() = opened();
    for (memo, waits) in [(Some(MEMO), false), (None, true)] {
        let notes = Arc::new(Notes::default());
        let decisions = app(
            &Desk::with([detail(60, Status::Decision, memo)]),
            &dir,
            &clock,
        );
        let dailies = dailies(&notes, &clock);
        let view = dailies.open(&decisions).unwrap();
        let asked = view
            .brief
            .waiting_on_owner
            .iter()
            .any(|task| task.number == 60);
        let closed = dailies.close(&decisions, &[], &[]).unwrap();
        assert_eq!(
            (asked, closed.left),
            (waits, 4 + usize::from(waits) as u64),
            "{}",
            closed.text
        );
        let sixty = lines_of(&closed.text, "- #60 ");
        assert_eq!(sixty.len(), 1 + usize::from(waits), "{}", closed.text);
        assert!(sixty[0].contains(&day("2026-03-04")), "{}", closed.text);
    }
}
