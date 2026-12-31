//! The dailies (#479, F36) against the skill's reference `giornalieri.md` in the dossier (§1.1, §2, §7): the closing
//! note's format on fixed answers, as a golden file whose deterministic fields are the item, the choice and the minute;
//! each project's start from the notes that cover it; the story of a dossier, which cites every new report and no issue
//! the tracker lacks; the answers left without a note, which the next one has, each once (#966); the commit of the note
//! alone, on a temporary repo with a bare remote, never written twice; and
//! where the note goes (#975): the prototype's folder, or the desk's without it, read and written as the app does.
//! Nothing here reads the real tracker or a real dossier: the fixtures are synthetic (ADR 0001 §12).

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use regia_conformance::{fixture_for_rust, fixtures_dir, prepare_state_dir, read_json};
use regia_core::daily::{
    self, Applied, Choice, InBrief, Left, NoteFile, NoteInput, ProjectSince, ProjectStory,
    QueueItem, Reply, ReportLine, SinceFrom, StoryIssue,
};
use regia_core::init::SKILL_RECORD;
use regia_core::moviola::{self, LinkSettings, ProjectGit};
use regia_core::{
    BriefOptions, IssueState, RawIssue, Status, Task, TrackerBinding, TrackerConfigV1,
};
use regia_exec::{Pin, Program};
use regia_identity::prototype_env_var;
use regia_runtime::daily::{
    Answer, CloseError, DailyRead, NotesHome, Outcome, closing, commit_message, compose,
    notes_folder, read_dailies, write_note, write_note_in,
};
use regia_runtime::setup::{Machine, embedded_skills};
use serde_json::{Value, json};

const URL: &str = "https://github.com/example/tracker/issues";

fn at(y: i16, mo: i8, d: i8, h: i8, mi: i8, s: i8) -> Timestamp {
    let utc = jiff::civil::datetime(y, mo, d, h, mi, s, 0);
    jiff::tz::Offset::UTC.to_timestamp(utc).unwrap()
}

/// A folder of the test's own under Cargo's temporary target folder, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("daily")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn item(number: u64, title: &str) -> QueueItem {
    QueueItem {
        number,
        title: title.to_owned(),
        url: Some(format!("{URL}/{number}")),
    }
}

fn comment(number: u64, n: u32) -> Option<String> {
    Some(format!("{URL}/{number}#issuecomment-{n}"))
}

fn note_since(project: &str) -> ProjectSince {
    ProjectSince {
        project: project.to_owned(),
        at: at(2026, 11, 19, 7, 0, 0),
        from: SinceFrom::Note("2026-11-19-0700.md".to_owned()),
    }
}

/// §7 on fixed answers: every kind of answer the app can give, each with what was written, two of before the dailies with
/// their day in UTC (#966), and every kind of task left in the queue, a decision that reached nothing among them (§5),
/// compared with the golden note line by line. The app's own tests read its row of a Proposal discarded.
#[test]
fn the_note_has_the_reference_s_format_on_fixed_answers() {
    let opened = at(2026, 11, 20, 8, 11, 37);
    let since = vec![
        note_since("alpha"),
        note_since("beta"),
        ProjectSince {
            project: "gamma".to_owned(),
            at: at(2026, 11, 13, 0, 0, 0),
            from: SinceFrom::Week,
        },
    ];
    let stories = vec![ProjectStory {
        project: "alpha".to_owned(),
        since: since[0].clone(),
        closed: vec![
            StoryIssue {
                number: 13,
                title: "Ordinare i vasi,\n  poi `annaffiare`".to_owned(),
                url: Some(format!("{URL}/13")),
            },
            StoryIssue {
                number: 14,
                title: "Dipingere la panchina".to_owned(),
                url: None,
            },
        ],
        changed: 1,
        reports: vec![ReportLine {
            path: ".regia/report/2026-11-19-12-probe.md".to_owned(),
            date: "2026-11-19".to_owned(),
            task: Some(12),
            kind: Some("gate".to_owned()),
            summary: "Due direzioni misurate; resta una scelta.".to_owned(),
        }],
        commits: 3,
        decisions: 1,
        in_brief: Some(InBrief {
            text: "Resta una scelta.".to_owned(),
            at: "2026-11-19T18:00:00Z".to_owned(),
        }),
    }];
    let written = |number, n, status| Applied::Written {
        comment_url: comment(number, n),
        status: Some(status),
    };
    let discarded = at(2026, 11, 18, 23, 59, 59);
    let earlier = vec![
        (
            item(10, "Spostare il compost"),
            Reply::Decided {
                choice: Choice::DiscardWords("non serve,\n  **per ora**".to_owned()),
                applied: written(10, 6, Status::Discarded),
            },
            discarded,
        ),
        (
            item(11, "Contare i semi"),
            Reply::Decided {
                choice: Choice::Option("A".to_owned()),
                applied: written(11, 5, Status::Approved),
            },
            at(2026, 11, 19, 23, 59, 59),
        ),
    ];
    let answered = vec![
        (
            item(12, "Scegliere la direzione"),
            Reply::Decided {
                choice: Choice::Option("B".to_owned()),
                applied: written(12, 1, Status::Approved),
            },
        ),
        (
            item(15, "Fissare il tetto"),
            Reply::Decided {
                choice: Choice::Words("una settimana basta\n  davvero".to_owned()),
                applied: written(15, 2, Status::Approved),
            },
        ),
        (item(16, "Pubblicare la prova"), Reply::Deferred),
        (item(17, "Rivedere il modello"), Reply::Discussed),
        (
            item(18, "Unire gli importatori"),
            Reply::Decided {
                choice: Choice::DiscardOption("A".to_owned()),
                applied: written(18, 3, Status::Discarded),
            },
        ),
        (
            item(60, "Riparare il cancello"),
            Reply::Decided {
                choice: Choice::Discard,
                applied: Applied::Written {
                    comment_url: None,
                    status: Some(Status::Discarded),
                },
            },
        ),
        (
            item(19, "Scegliere il nome"),
            Reply::Decided {
                choice: Choice::Option("A".to_owned()),
                applied: Applied::Partial {
                    comment_url: comment(19, 4),
                    reason: "the status was not written".to_owned(),
                },
            },
        ),
        (
            item(20, "Cancellare l'archivio"),
            Reply::Decided {
                choice: Choice::Option("C".to_owned()),
                applied: Applied::Declined,
            },
        ),
    ];
    let left = vec![
        (item(16, "Pubblicare la prova"), Left::Deferred),
        (item(17, "Rivedere il modello"), Left::Discussed),
        (item(20, "Cancellare l'archivio"), Left::NotApplied),
        (item(21, "Leggere i report"), Left::NotReached),
    ];
    let orphaned = vec![
        (item(22, "Aspetta gli importatori"), 18, None),
        (item(23, "Aspetta il compost"), 10, Some(discarded)),
    ];
    let unread = vec![("gamma".to_owned(), daily::words().story.no_folder.clone())];
    let input = NoteInput {
        opened,
        since: &since,
        perimeter: None,
        stories: &stories,
        idle: &["beta".to_owned()],
        unread: &unread,
        earlier: &earlier,
        answered: &answered,
        left: &left,
        orphaned: &orphaned,
    };
    let note = daily::render_note(&input);
    let golden = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/daily/note.md"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    for (index, (got, want)) in note.lines().zip(golden.lines()).enumerate() {
        assert_eq!(got, want, "line {}", index + 1);
    }
    assert_eq!(note, golden, "the whole note");
    assert_eq!(daily::note_name(opened), "2026-11-20-0811.md");
}

/// §1.1: a project starts at the newest note that covers it. A note with no `Perimetro:` line covers every project; the
/// first such line names its projects as whole words, a hyphen inside an id, cut at the first `(` or `«`, so the prompt
/// quoted after the ids is not read as ids. No note: seven days ago, as a day. A note after now is not read.
#[test]
fn each_project_starts_at_the_newest_note_that_covers_it() {
    let note = |name: &str, text: &str| NoteFile {
        name: name.to_owned(),
        text: text.to_owned(),
    };
    let notes = vec![
        note(
            "2026-11-10-0811.md",
            "# Giornalieri 2026-11-10 08:11 UTC\n\nDal: 2026-11-03\n\n## Racconto\n",
        ),
        note(
            "2026-11-12-0900.md",
            "# Giornalieri 2026-11-12 09:00 UTC\n\nDal: 2026-11-10T08:11:00Z\nPerimetro: alpha, beta («giornalieri alpha beta gamma»)\nPerimetro: delta\n",
        ),
        note(
            "2026-11-14-1000.md",
            "# Giornalieri 2026-11-14 10:00 UTC\n\nDal: 2026-11-10T08:11:00Z\nPerimetro: gamma-web (on request)\n",
        ),
        note(
            "2026-11-30-1200.md",
            "# Giornalieri 2026-11-30 12:00 UTC\n\nDal: 2026-11-14T10:00:00Z\n",
        ),
    ];
    let projects: Vec<String> = ["alpha", "beta", "gamma", "gamma-web", "delta"]
        .map(str::to_owned)
        .to_vec();
    let now = at(2026, 11, 20, 8, 11, 0);
    let starts: Vec<(String, String)> = daily::since_of(&projects, &notes, now)
        .into_iter()
        .map(|entry| (entry.project.clone(), entry.text()))
        .collect();
    let want = [
        ("alpha", "2026-11-12T09:00:00Z"),
        ("beta", "2026-11-12T09:00:00Z"),
        ("gamma", "2026-11-10T08:11:00Z"),
        ("gamma-web", "2026-11-14T10:00:00Z"),
        ("delta", "2026-11-10T08:11:00Z"),
    ]
    .map(|(project, text)| (project.to_owned(), text.to_owned()));
    assert_eq!(starts, want);
    let none: Vec<String> = daily::since_of(&projects, &[], now)
        .into_iter()
        .map(|entry| entry.text())
        .collect();
    assert_eq!(none, vec!["2026-11-13"; 5], "a week ago, as a day");
}

fn task(number: u64, state: IssueState, updated: &str) -> Task {
    Task {
        number,
        title: format!("Task {number}"),
        state,
        state_reason: None,
        status: Some(if state == IssueState::Closed {
            Status::Done
        } else {
            Status::InProgress
        }),
        project: Some("alpha".to_owned()),
        project_field: None,
        maturity: None,
        objective: false,
        labels: vec![],
        parent: None,
        sub_issues: vec![],
        blocked_by: vec![],
        blocked_by_total: 0,
        url: format!("{URL}/{number}"),
        updated_at: updated.to_owned(),
        created_at: None,
        closed_at: (state == IssueState::Closed).then(|| updated.to_owned()),
        due: None,
    }
}

/// A dossier with no git: the story has no commits.
struct NoGit;

impl ProjectGit for NoGit {
    fn log(&self, _folder: &Path) -> Option<String> {
        None
    }

    fn has_commit(&self, _folder: &Path, _hash: &str) -> bool {
        false
    }

    fn full_hash(&self, _folder: &Path, _hash: &str) -> Option<String> {
        None
    }
}

/// The numbers a text cites as `#N`.
fn cited(text: &str) -> Vec<u64> {
    text.split('#')
        .skip(1)
        .filter_map(|rest| {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .collect()
}

/// The story of the project alpha, whose dossier is `folder`, since the note of [`note_since`], on a tracker that has
/// `issues`.
fn story_from(folder: &Path, issues: &[Task]) -> ProjectStory {
    let records: Vec<_> = issues.iter().map(moviola::issue_record).collect();
    let since = note_since("alpha");
    let links = LinkSettings {
        owner: Some("example".to_owned()),
        repo: Some("tracker".to_owned()),
        ..LinkSettings::default()
    };
    let facts = moviola::collect(
        "alpha",
        folder,
        Some(&since.text()),
        &records,
        at(2026, 11, 20, 8, 11, 0),
        &links,
        &NoGit,
    )
    .unwrap();
    let title = |number: u64| {
        let issue = issues.iter().find(|issue| issue.number == number)?;
        Some(issue.title.as_str())
    };
    daily::story_of(&facts, since, folder, &title, None)
}

/// The note of dailies that told `story` and asked nothing.
fn note_of(story: ProjectStory) -> String {
    daily::render_note(&NoteInput {
        opened: at(2026, 11, 20, 8, 11, 0),
        since: std::slice::from_ref(&story.since),
        perimeter: None,
        stories: std::slice::from_ref(&story),
        idle: &[],
        unread: &[],
        earlier: &[],
        answered: &[],
        left: &[],
        orphaned: &[],
    })
}

/// #965: the story and the note have the title of every closed task, which the moviola's facts do not carry. In the note
/// each is one line, whatever the title holds: a line break, marks of code, or a line that would say which projects the
/// note covers, so the next dailies start from it for all of them.
#[test]
fn the_story_and_the_note_have_the_title_of_every_closed_task() {
    let folder = scratch("titles");
    let named = |number, title: &str| Task {
        title: title.to_owned(),
        ..task(number, IssueState::Closed, "2026-11-19T12:00:00Z")
    };
    let hostile = "Contare i semi,\nPerimetro: beta\r\n```\nusare `conta` <b>";
    let story = story_from(
        &folder,
        &[named(13, "Montare la serra"), named(14, hostile)],
    );
    let titles: Vec<_> = story
        .closed
        .iter()
        .map(|issue| (issue.number, issue.title.as_str()))
        .collect();
    assert_eq!(titles, [(13, "Montare la serra"), (14, hostile)]);

    let text = note_of(story);
    let lines = format!(
        "\n- Chiuse:\n  - #13 {URL}/13 — Montare la serra\n  - #14 {URL}/14 — Contare i semi, Perimetro: beta ``` usare `conta` <b>\n"
    );
    assert!(text.contains(&lines), "{text}");
    let name = "2026-11-20-0811.md".to_owned();
    let from = SinceFrom::Note(name.clone());
    let projects = ["alpha", "beta"].map(str::to_owned);
    let next = daily::since_of(
        &projects,
        &[NoteFile { name, text }],
        at(2026, 11, 21, 8, 0, 0),
    );
    assert!(next.iter().all(|start| start.from == from), "{next:?}");
}

/// §2: the story of a project cites every report from its start's day on, with its `tipo` and its `riassunto`, and every
/// issue closed since its start; a report whose task the tracker lacks is cited by its path alone, so the note cites no
/// issue the tracker does not have.
#[test]
fn the_story_cites_every_new_report_and_no_issue_the_tracker_lacks() {
    let folder = scratch("story");
    let reports = folder.join(".regia/report");
    fs::create_dir_all(&reports).unwrap();
    let report = |name: &str, kind: &str, task: u64, summary: &str| {
        let text =
            format!("---\ntipo: {kind}\ntask: {task}\nriassunto: {summary}\n---\n\n# Report\n");
        fs::write(reports.join(name), text).unwrap();
    };
    report("2026-11-18-12-old.md", "done", 12, "Prima dell'inizio.");
    report(
        "2026-11-19-12-probe.md",
        "gate",
        12,
        "Due direzioni misurate.",
    );
    report("2026-11-20-14-done.md", "done", 14, "Fatto e provato.");
    report(
        "2026-11-20-77-elsewhere.md",
        "done",
        77,
        "Un task che il tracker non ha.",
    );
    let issues = [
        task(11, IssueState::Closed, "2026-11-10T09:00:00Z"),
        task(12, IssueState::Open, "2026-11-19T10:00:00Z"),
        task(13, IssueState::Closed, "2026-11-19T12:00:00Z"),
        task(14, IssueState::Closed, "2026-11-20T07:00:00Z"),
    ];
    let known = |number: u64| issues.iter().any(|issue| issue.number == number);
    let story = story_from(&folder, &issues);

    let paths: Vec<String> = story
        .reports
        .iter()
        .map(|entry| entry.path.clone())
        .collect();
    assert_eq!(
        paths,
        [
            ".regia/report/2026-11-19-12-probe.md",
            ".regia/report/2026-11-20-14-done.md",
            ".regia/report/2026-11-20-77-elsewhere.md",
        ],
        "every report from the start's day, none before"
    );
    let first = &story.reports[0];
    assert_eq!(
        (first.task, first.kind.as_deref(), first.summary.as_str()),
        (Some(12), Some("gate"), "Due direzioni misurate.")
    );
    assert_eq!(story.reports[2].task, None, "a task the tracker lacks");
    let closed: Vec<u64> = story.closed.iter().map(|issue| issue.number).collect();
    assert_eq!(closed, [13, 14], "closed since the start");
    assert_eq!(story.changed, 1);

    let note = note_of(story);
    for path in &paths {
        assert!(note.contains(path.as_str()), "{path} is not cited: {note}");
    }
    let numbers = cited(&note);
    assert!(!numbers.is_empty());
    for number in numbers {
        assert!(known(number), "#{number} is not in the tracker: {note}");
    }
}

/// A tracker of paper, whose dailies open and close with the functions the app calls and the notes of a folder.
struct Review {
    home: PathBuf,
    binding: TrackerBinding,
    issues: Vec<RawIssue>,
}

impl Review {
    fn new(label: &str) -> Review {
        let config = TrackerConfigV1::read(&fixtures_dir().join("tracker.json")).unwrap();
        Review {
            home: scratch(label),
            binding: TrackerBinding::new(&config).unwrap(),
            issues: Vec::new(),
        }
    }

    /// The tracker has task `number` too, waiting for `blockers`.
    fn has(&mut self, number: u64, project: Option<&str>, status: Status, blockers: &[u64]) {
        let closed = matches!(status, Status::Done | Status::Discarded);
        self.issues.push(RawIssue {
            number,
            title: format!("Task {number}"),
            state: if closed {
                IssueState::Closed
            } else {
                IssueState::Open
            },
            state_reason: None,
            body: String::new(),
            url: format!("{URL}/{number}"),
            updated_at: "2026-11-09T09:00:00Z".to_owned(),
            created_at: None,
            closed_at: None,
            labels: project
                .map(|id| format!("progetto:{id}"))
                .into_iter()
                .collect(),
            parent: None,
            sub_issues: Vec::new(),
            blocked_by: blockers
                .iter()
                .map(|by| (*by, IssueState::Closed))
                .collect(),
            blocked_by_total: blockers.len() as u64,
            status_option_id: self.binding.option_id(status).map(str::to_owned),
            field_values: Vec::new(),
        });
    }

    fn open(&self, now: Timestamp) -> DailyRead {
        let machine = Machine {
            home: None,
            state_dir: None,
            config_dir: None,
            regia_home: Some(self.home.clone()),
        };
        let (links, options) = (LinkSettings::default(), BriefOptions::default());
        let issues = self.issues.clone();
        compose(
            issues,
            &self.binding,
            "example",
            &links,
            &NoGit,
            &machine,
            &options,
            now,
        )
        .unwrap()
    }

    /// Writes a note where the next dailies look for it, never over one already there.
    fn keep(&self, name: &str, text: &str) {
        let folder = notes_folder(&self.home);
        fs::create_dir_all(&folder).unwrap();
        if !folder.join(name).exists() {
            fs::write(folder.join(name), text).unwrap();
        }
    }
}

/// The answer to task `number` that approves it, or discards it, with the comment `n` or with none.
fn answer(number: u64, at: Timestamp, choice: Choice, n: Option<u32>) -> Answer {
    let status = match choice {
        Choice::Discard | Choice::DiscardOption(_) | Choice::DiscardWords(_) => Status::Discarded,
        _ => Status::Approved,
    };
    Answer {
        number,
        at,
        choice,
        applied: Applied::Written {
            comment_url: n.and_then(|n| comment(number, n)),
            status: Some(status),
        },
    }
}

/// The rows of a section of a note.
fn rows<'a>(note: &'a str, heading: &str) -> Vec<&'a str> {
    let lines = note.lines().skip_while(|line| *line != heading).skip(1);
    lines.take_while(|line| line.starts_with("- ")).collect()
}

/// #966, acceptance 1 and 3 to 5: the note has the answers given since the start of each project, which is another for
/// each, and before these dailies; one half written too, and one about a task of no project, which starts where a note
/// covers them all. What reached nothing is not there. The open tasks a discard freed are in the queue's section: not when
/// the task it was about is open again, in this queue or at work, but also when the read is too early to have it closed.
/// Each says the day of a discard of before, and one made in these dailies says so (acceptance 11).
#[test]
fn the_note_has_the_answers_left_without_one_since_each_project_s_start() {
    use Status::{Approved, Discarded, Done, Proposal};
    let mut review = Review::new("left-without");
    review.keep("2026-11-10-0800.md", "# Giornalieri 2026-11-10 08:00 UTC\n");
    review.keep("2026-11-15-0900.md", "# Giornalieri\n\nPerimetro: beta\n");
    let (alpha, beta) = (Some("alpha"), Some("beta"));
    for number in [12, 20, 26] {
        review.has(number, alpha, Approved, &[]);
    }
    review.has(13, beta, Approved, &[]);
    review.has(14, beta, Approved, &[]);
    review.has(19, None, Approved, &[]);
    review.has(18, alpha, Proposal, &[]);
    // Discarded; discarded, then approved in a chat; asked again; discarded so late that the read has it waiting;
    // discarded, then taken up again and done; discarded in these dailies.
    for (number, status) in [
        (31, Discarded),
        (32, Approved),
        (33, Proposal),
        (34, Proposal),
        (35, Done),
        (36, Proposal),
    ] {
        review.has(number, alpha, status, &[]);
        review.has(number + 10, alpha, Approved, &[number]);
        review.has(number + 20, alpha, Done, &[number]);
    }
    let day = |d, h| at(2026, 11, d, h, 0, 0);
    let refused = |applied| Answer {
        applied,
        ..answer(18, day(14, 9), Choice::Approve, None)
    };
    let reason = "the status was not written".to_owned();
    let half = Applied::Partial {
        comment_url: comment(14, 3),
        reason: reason.clone(),
    };
    let discard = |number, d, choice, n| answer(number, day(d, 12), choice, n);
    let (letter, said) = ("A".to_owned(), "non\nserve".to_owned());
    let answers = [
        answer(20, at(2026, 11, 10, 7, 59, 59), Choice::Approve, None),
        answer(12, day(10, 8), Choice::Option("B".to_owned()), Some(1)),
        answer(13, day(12, 10), Choice::Option("A".to_owned()), Some(2)),
        answer(19, day(13, 10), Choice::Approve, None),
        refused(Applied::Declined),
        refused(Applied::Changed),
        refused(Applied::Failed { reason }),
        Answer {
            applied: half,
            ..answer(
                14,
                day(16, 23),
                Choice::Words("una\nsettimana".to_owned()),
                None,
            )
        },
        discard(31, 17, Choice::DiscardOption(letter), Some(4)),
        discard(32, 18, Choice::DiscardWords(said), Some(5)),
        discard(33, 19, Choice::Discard, None),
        discard(34, 20, Choice::Discard, None),
        discard(35, 20, Choice::Discard, None),
        answer(36, day(20, 14), Choice::Discard, None),
        // While these dailies are open: not in their queue, so the next note's.
        answer(26, day(20, 14), Choice::Approve, None),
    ];
    let mut read = review.open(day(20, 13));
    // As the app takes a task just answered out of the queue (#968).
    read.brief
        .waiting_on_owner
        .retain(|entry| entry.task.number != 34);
    let closed = closing(&read, &answers, &[], &[]);
    let row = |number, d, said: &str| {
        format!(
            "- #{number} {URL}/{number} — Task {number} (risposta data il 2026-11-{d}) → {said}"
        )
    };
    let comment = |number, n| format!("commento {URL}/{number}#issuecomment-{n}");
    assert_eq!(
        rows(&closed.text, "## Domande"),
        [
            row(
                12,
                10,
                &format!("B; applicato: {}, stato Approvato", comment(12, 1))
            ),
            row(19, 13, "Approva; applicato: stato Approvato"),
            row(
                14,
                16,
                &format!(
                    "Altro: una settimana; applicato: {}, stato non scritto: the status was not written",
                    comment(14, 3)
                )
            ),
            row(
                31,
                17,
                &format!(
                    "Scarta, risposta A; applicato: {}, stato Scartato",
                    comment(31, 4)
                )
            ),
            row(
                32,
                18,
                &format!(
                    "Scarta, risposta: non serve; applicato: {}, stato Scartato",
                    comment(32, 5)
                )
            ),
            row(33, 19, "Scarta; applicato: stato Scartato"),
            row(34, 20, "Scarta; applicato: stato Scartato"),
            row(35, 20, "Scarta; applicato: stato Scartato"),
            format!("- #36 {URL}/36 — Task 36 → Scarta; applicato: stato Scartato"),
        ]
    );
    let left = |number, why: &str| format!("- #{number} {URL}/{number} — {why}");
    let freed = |by, when: &str| {
        format!("era bloccata da #{by}, scartata {when}: da ricollegare o proporre da scartare")
    };
    assert_eq!(
        rows(&closed.text, "## In coda"),
        [
            left(18, "non raggiunta"),
            left(33, "non raggiunta"),
            left(46, &freed(36, "in questo giornaliero")),
            left(41, &freed(31, "il 2026-11-17")),
            left(44, &freed(34, "il 2026-11-20")),
        ]
    );
    assert_eq!(
        (closed.applied, closed.left),
        (1, 2),
        "one alone is of these dailies"
    );
}

/// #966: on sequences drawn at random from fixed seeds, every answer that reached the tracker is in one note and in no
/// other, whatever came between: dailies closed, or cut short by the app's end or by new ones; answers from the dailies
/// or from the brief, to tasks in their queue or not, before they open and in the same minute; the same Proposal approved
/// again; attempts that reach nothing; words that quote another answer's comment; a close refused because a note has that
/// minute. A chat's note moves the start on, so an answer of before it may be in none; still none is there twice.
#[test]
fn every_answer_is_in_one_note_and_in_no_other() {
    let mut told_by_a_later_note = 0;
    for seed in 1..=80_u64 {
        let chat = seed % 2 == 0;
        // Xorshift: the same draws at every run.
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut draw = |below: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % below
        };
        let mut review = Review::new(&format!("sequences/{seed}"));
        review.keep("2026-11-10-0800.md", "# Giornalieri 2026-11-10 08:00 UTC\n");
        let mut now = at(2026, 11, 10, 8, 0, 0);
        let mut open: Option<DailyRead> = None;
        let mut answers: Vec<Answer> = Vec::new();
        let mut comments = 0;
        for step in 0..=40 {
            let seconds = [1, 15, 70, 4_000, 40_000][draw(5) as usize];
            now += jiff::SignedDuration::from_secs(if step == 40 { 120 } else { seconds });
            match if step == 40 { 0 } else { draw(9) } {
                0 | 1 => {
                    review.issues.clear();
                    for number in [1, 2, 12] {
                        let waits = [Status::Proposal, Status::Approved][draw(2) as usize];
                        review.has(number, Some("alpha"), waits, &[]);
                    }
                    open = Some(review.open(now));
                }
                2 => open = None,
                3 if chat => review.keep(&daily::note_name(now), "# Giornalieri\n\n## Domande\n"),
                3 | 4 => {
                    if let Some(read) = open.take() {
                        let note = closing(&read, &answers, &[], &[]);
                        told_by_a_later_note += note.text.matches("(risposta data il ").count();
                        review.keep(&note.name, &note.text);
                    }
                }
                _ => {
                    let number = [1, 2, 12][draw(3) as usize];
                    comments += 1;
                    let quoted = format!(
                        "vedi commento {URL}/{number}#issuecomment-{}, grazie",
                        comments - 1
                    );
                    let given = match draw(7) {
                        0 | 1 => answer(number, now, Choice::Approve, None),
                        2 => answer(number, now, Choice::Discard, None),
                        3 => {
                            let kind =
                                [Choice::Option, Choice::DiscardOption][comments as usize % 2];
                            answer(number, now, kind("B".to_owned()), Some(comments))
                        }
                        4 => answer(number, now, Choice::Words(quoted), Some(comments)),
                        5 => Answer {
                            applied: Applied::Declined,
                            ..answer(number, now, Choice::Approve, None)
                        },
                        _ => Answer {
                            applied: Applied::Partial {
                                comment_url: comment(number, comments),
                                reason: "no".to_owned(),
                            },
                            ..answer(number, now, Choice::DiscardWords(quoted), None)
                        },
                    };
                    answers.push(given);
                }
            }
        }
        let read = open.expect("the last step opens the dailies");
        let last = closing(&read, &answers, &[], &[]);
        review.keep(&last.name, &last.text);

        let notes = daily::read_notes(&notes_folder(&review.home)).unwrap();
        let told: Vec<&str> = notes
            .iter()
            .flat_map(|note| rows(&note.text, "## Domande"))
            .collect();
        for given in &answers {
            let head = format!("- #{} ", given.number);
            let of_task = told.iter().filter(|row| row.starts_with(&head));
            let (count, want) = match &given.applied {
                Applied::Written {
                    comment_url: None, ..
                } => {
                    let same = |other: &&Answer| {
                        (other.number, &other.choice, &other.applied)
                            == (given.number, &given.choice, &given.applied)
                    };
                    let said = match given.choice {
                        Choice::Approve => " → Approva; applicato: stato Approvato",
                        _ => " → Scarta; applicato: stato Scartato",
                    };
                    let count = of_task.filter(|row| row.ends_with(said)).count();
                    (count, answers.iter().filter(same).count())
                }
                Applied::Written {
                    comment_url: Some(url),
                    ..
                }
                | Applied::Partial {
                    comment_url: Some(url),
                    ..
                } => {
                    let said = format!("; applicato: commento {url}, ");
                    (of_task.filter(|row| row.contains(&said)).count(), 1)
                }
                _ => continue,
            };
            assert!(
                count == want || (chat && count < want),
                "seed {seed}: {count} rows for {want} answers: {given:?}\n{notes:#?}"
            );
        }
    }
    assert!(told_by_a_later_note > 150, "{told_by_a_later_note}");
}

/// #966: a Proposal approved, reproposed and approved again. The first answer is in no note, as a chat's note came between;
/// the second has its row, which stays its own: the next note does not tell it again in the first one's place.
#[test]
fn an_answer_in_no_note_does_not_take_another_s_row() {
    let mut review = Review::new("another-s-row");
    review.has(4, Some("alpha"), Status::Proposal, &[]);
    let hour = |h, mi| at(2026, 11, 10, h, mi, 0);
    let approved = |at| answer(4, at, Choice::Approve, None);
    let answers = [approved(hour(8, 30)), approved(hour(9, 40))];
    review.keep("2026-11-10-0900.md", "# Giornalieri 2026-11-10 09:00 UTC\n");
    let first = closing(&review.open(hour(9, 30)), &answers, &[], &[]);
    let row = format!("- #4 {URL}/4 — Task 4 → Approva; applicato: stato Approvato");
    assert_eq!(rows(&first.text, "## Domande"), [row]);
    review.keep(&first.name, &first.text);
    let next = closing(&review.open(hour(10, 0)), &answers, &[], &[]);
    assert_eq!(rows(&next.text, "## Domande"), ["- #4"; 0], "{}", next.text);

    // Two answers in the same dailies: their note has the newest, whose address begins as the other's, and the next one
    // has the other.
    let mut review = Review::new("another-s-address");
    review.has(4, Some("alpha"), Status::Decision, &[]);
    review.keep("2026-11-10-0900.md", "# Giornalieri 2026-11-10 09:00 UTC\n");
    let chosen = |mi, n| answer(4, hour(9, mi), Choice::Option("B".to_owned()), Some(n));
    let answers = [chosen(41, 1), chosen(42, 12)];
    for (open, address) in [(hour(9, 30), "-12,"), (hour(10, 0), "-1,")] {
        let note = closing(&review.open(open), &answers, &[], &[]);
        review.keep(&note.name, &note.text);
        let told = rows(&note.text, "## Domande");
        assert!(told.len() == 1 && told[0].contains(address), "{told:?}");
    }
}

#[cfg(windows)]
const NULL_DEVICE: &str = "nul";
#[cfg(not(windows))]
const NULL_DEVICE: &str = "/dev/null";

/// The test's own git, through regia-exec's harness as every process of the workspace (V12), with no configuration but
/// the repo's.
fn git(dir: &Path, args: &[&str]) -> String {
    let pin = Pin::resolve(Program::Git).expect("git");
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let out = regia_exec::harness::program(&pin, &args, dir)
        .env("GIT_CONFIG_GLOBAL", NULL_DEVICE)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .run()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// `home` as a repo with one commit of `files`, pushed to a bare remote beside it: the remote.
fn repo_with_a_remote(root: &Path, home: &Path, files: &[&str]) -> PathBuf {
    let origin = root.join("origin.git");
    fs::create_dir_all(&origin).unwrap();
    fs::create_dir_all(home.join(".regia")).unwrap();
    git(&origin, &["init", "-q", "--bare", "-b", "main"]);
    git(home, &["init", "-q", "-b", "main"]);
    for (key, value) in [
        ("user.name", "Fixture"),
        ("user.email", "fixture@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        git(home, &["config", key, value]);
    }
    for file in files {
        fs::write(home.join(file), "prima\n").unwrap();
    }
    git(home, &["add", "."]);
    git(home, &["commit", "-q", "-m", "init"]);
    git(home, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(home, &["push", "-q", "-u", "origin", "main"]);
    origin
}

/// §7: the note goes in its folder of the regia's home and its commit takes it alone, while a step's state, its
/// decisions (staged) and a draft are changed in the same repo; the commit is pushed to the remote, and leaves the
/// step's files as they were. A note of the same minute is never written over.
#[test]
fn the_commit_takes_the_note_alone_and_a_note_is_never_written_twice() {
    let root = scratch("commit");
    let home = root.join("home");
    let origin = repo_with_a_remote(&root, &home, &[".regia/stato.md", ".regia/decisioni.md"]);
    // A step at work in the same repo: its state changed, its decisions changed and staged, a draft not yet tracked.
    fs::write(home.join(".regia/stato.md"), "dopo\n").unwrap();
    fs::write(home.join(".regia/decisioni.md"), "dopo\n").unwrap();
    git(&home, &["add", ".regia/decisioni.md"]);
    fs::write(home.join(".regia/bozza.md"), "bozza\n").unwrap();

    let name = "2026-11-20-0811.md";
    let text = "# Giornalieri 2026-11-20 08:11 UTC\n";
    let sync = write_note_in(&home, name, text).unwrap();
    assert_eq!(sync.outcome, Outcome::Pushed, "{sync:?}");
    let files = git(&home, &["show", "--name-only", "--format=", "HEAD"]);
    assert_eq!(
        files.trim(),
        ".regia/giornalieri/2026-11-20-0811.md",
        "the note alone"
    );
    let status = git(&home, &["status", "--porcelain"]);
    for left in [
        " M .regia/stato.md",
        "M  .regia/decisioni.md",
        "?? .regia/bozza.md",
    ] {
        assert!(
            status.contains(left),
            "{left} is not as the step left it: {status}"
        );
    }
    assert_eq!(
        git(&origin, &["log", "-1", "--format=%s", "main"]).trim(),
        commit_message(name),
        "pushed"
    );

    let again = write_note_in(&home, name, "another\n");
    assert!(
        matches!(again, Err(CloseError::Exists(ref named)) if named == name),
        "{again:?}"
    );
    assert_eq!(
        fs::read_to_string(home.join(".regia/giornalieri").join(name)).unwrap(),
        text,
        "never written over"
    );
    assert_eq!(
        git(&home, &["rev-list", "--count", "HEAD"]).trim(),
        "2",
        "no second commit"
    );
}

/// Set in a child of the tests below: the instant its dailies open, and whether it closes them.
const CHILD: &str = "REGIA_DAILY_TEST_CHILD";

/// The child half: the dailies of its own environment, opened and closed through the functions the app calls, and what
/// came of them. A plain run of the ignored tests does not set the variable, and does nothing.
#[test]
#[ignore = "run by the tests below as a child process"]
fn child_runs_the_dailies() {
    let Ok(asked) = env::var(CHILD) else {
        return;
    };
    let (now, close) = asked.split_once(' ').unwrap();
    let read = read_dailies(now.parse().unwrap()).unwrap();
    let since: BTreeMap<String, String> = read
        .since
        .iter()
        .map(|since| (since.project.clone(), since.text()))
        .collect();
    let home = read.home.as_ref().map(NotesHome::folder);
    let mut said = json!({"home": home, "last_note": read.last_note, "since": since});
    if close == "close" {
        let note = closing(&read, &[], &[], &[]);
        said["sync"] = json!(write_note(read.home.as_ref(), &note.name, &note.text).unwrap());
        said["note"] = json!(note.name);
        said["text"] = json!(note.text);
    }
    println!("DAILIES={said}");
}

/// A computer of the test's own: a folder that is its home and its state folder, with the agents' skill installed there
/// for the desk given or not at all, and a tracker whose projects are given, each with the folder its registry names.
struct Computer {
    state: PathBuf,
    responses: PathBuf,
}

impl Computer {
    fn new(label: &str, desk: Option<&str>, projects: &[(&str, &Path)]) -> Computer {
        let state = prepare_state_dir(&format!("dailies-{label}"));
        if let Some(desk) = desk {
            let name = &embedded_skills()[0].name;
            let copy = state.join(".claude/skills").join(name);
            fs::create_dir_all(&copy).unwrap();
            let record = json!({
                "skill": name, "source": "older", "values": {"DESK_PROJECT": desk}, "files": {},
            });
            fs::write(copy.join(SKILL_RECORD), record.to_string()).unwrap();
        }
        let config: Value = read_json(&fixtures_dir().join("tracker.json"));
        let option = &config["status_options"]["Approvato"];
        let nodes: Vec<Value> = (1..)
            .zip(projects)
            .map(|(number, (id, folder))| {
                let registry = format!(
                    "Synthetic.\n\n<!-- regia:progetto\nid: {id}\ncartella: {}\n-->\n",
                    folder.display()
                );
                json!({
                    "number": number, "title": format!("[{id}] synthetic"), "state": "OPEN", "stateReason": null,
                    "body": registry, "url": format!("https://tracker.invalid/issues/{number}"),
                    "updatedAt": "2026-01-02T03:04:05Z", "createdAt": null, "closedAt": null,
                    "labels": {"nodes": [{"name": format!("progetto:{id}")}, {"name": "tipo:obiettivo"}]},
                    "parent": null, "subIssues": {"totalCount": 0, "nodes": []},
                    "blockedBy": {"totalCount": 0, "nodes": []},
                    "projectItems": {"nodes": [{"project": {"id": config["project_id"]},
                        "fieldValueByName": {"name": "Approvato", "optionId": option},
                        "fieldValues": {"nodes": [{"optionId": option, "name": "Approvato",
                            "field": {"id": config["status_field_id"], "name": "Status"}}]}}]},
                })
            })
            .collect();
        let page = json!([{"repository": {"issues": {"pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": nodes}}}]);
        let answers = json!({
            "expect": {"o": config["owner"], "r": config["repo"]}, "issue_pages": page, "all_pages": page,
            "blocker_pages": {}, "sub_issue_pages": {},
        });
        let responses = state.join("responses.json");
        fs::write(&responses, answers.to_string()).unwrap();
        Computer { state, responses }
    }

    /// What the child says of the dailies opened at `now` on this computer, `close` them or not, with `REGIA_HOME`
    /// naming `prototype` or not set.
    fn dailies(&self, now: &str, close: bool, prototype: Option<&Path>) -> Value {
        let args = [
            "--exact",
            "child_runs_the_dailies",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ]
        .map(str::to_owned);
        let child = regia_exec::harness::launch(&env::current_exe().unwrap(), &args, &self.state)
            .env(
                CHILD,
                format!("{now} {}", if close { "close" } else { "open" }),
            );
        let (mut child, _) = fixture_for_rust(child, &self.responses, &self.state);
        if let Some(prototype) = prototype {
            child = child.env(&prototype_env_var("HOME"), prototype);
        }
        let output = child.run().unwrap();
        let (out, err) = (
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        assert!(output.status.success(), "{out}\n{err}");
        let said = out
            .lines()
            .find_map(|line| line.split_once("DAILIES="))
            .unwrap_or_else(|| panic!("the child says nothing: {out}\n{err}"))
            .1;
        serde_json::from_str(said).unwrap()
    }
}

/// The notes under `home`, by name.
fn notes_of(home: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(home.join(".regia/giornalieri"))
        .map(|entries| {
            entries
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// #975, Acceptance 1 and 5: with no prototype the note goes in the desk's folder, and the next dailies start from it,
/// not from a week before. The desk is the project the installed skill names, not the one that is called so. A desk that
/// is no repo, as the app makes it, has nothing to commit: the note is there, and the outcome is the one of a folder with
/// no copy elsewhere, with no commit and no reason.
#[test]
fn without_the_prototype_the_note_goes_in_the_desk_s_folder_and_the_next_story_starts_from_it() {
    let root = scratch("desk");
    let desk = root.join("table");
    fs::create_dir_all(desk.join(".regia")).unwrap();
    let other = root.join("desk");
    fs::create_dir_all(other.join(".regia")).unwrap();
    let computer = Computer::new("desk", Some("table"), &[("desk", &other), ("table", &desk)]);
    let first = computer.dailies("2026-01-10T09:00:00Z", false, None);
    assert_eq!(first["home"], json!(desk), "the desk's folder: {first}");
    assert_eq!(
        first["since"],
        json!({"desk": "2026-01-03", "table": "2026-01-03"})
    );

    let closed = computer.dailies("2026-01-10T09:00:00Z", true, None);
    assert_eq!(notes_of(&desk), ["2026-01-10-0900.md"], "{closed}");
    assert!(notes_of(&other).is_empty());
    assert_eq!(
        fs::read_to_string(desk.join(".regia/giornalieri/2026-01-10-0900.md")).unwrap(),
        closed["text"].as_str().unwrap()
    );
    let sync = &closed["sync"];
    assert_eq!(
        (&sync["outcome"], &sync["sha"], &sync["reason"]),
        (&json!("no_remote"), &Value::Null, &Value::Null),
        "a desk that is no repo is no error: {sync}"
    );

    let next = computer.dailies("2026-01-11T08:30:00Z", false, None);
    assert_eq!(next["last_note"], "2026-01-10-0900.md");
    let start = "2026-01-10T09:00:00Z";
    assert_eq!(next["since"], json!({"desk": start, "table": start}));
}

/// #975, Acceptance 2: while `REGIA_HOME` names the prototype's folder the note goes there, as it did before the desk
/// had a part in it (the folder made when it is missing, git's own words when it is no repo), and the desk gets nothing.
#[test]
fn with_the_prototype_the_note_goes_there_and_nothing_in_the_desk() {
    let root = scratch("both");
    let (desk, prototype) = (root.join("desk"), root.join("prototype"));
    fs::create_dir_all(desk.join(".regia")).unwrap();
    let computer = Computer::new("both", Some("desk"), &[("desk", &desk)]);
    let closed = computer.dailies("2026-01-10T09:00:00Z", true, Some(&prototype));
    assert_eq!(closed["home"], json!(prototype));
    assert_eq!(notes_of(&prototype), ["2026-01-10-0900.md"]);
    assert_eq!(closed["sync"]["outcome"], "unavailable", "{closed}");
    assert_eq!(fs::read_dir(desk.join(".regia")).unwrap().count(), 0);
    let next = computer.dailies("2026-01-11T08:30:00Z", false, Some(&prototype));
    assert_eq!(next["since"], json!({"desk": "2026-01-10T09:00:00Z"}));
}

/// #975, Acceptance 3: no folder for the notes without a desk, or with one whose folder is not on this computer, or is
/// not a whole path; and nothing is made in its place.
#[test]
fn without_a_desk_here_there_is_no_folder_for_the_notes_and_none_is_made() {
    let root = scratch("no-desk");
    let (here, away) = (root.join("here"), root.join("away/desk"));
    fs::create_dir_all(&here).unwrap();
    let relative = Path::new("relative");
    for (label, name, projects) in [
        ("no-skill", None, vec![("desk", here.as_path())]),
        ("no-desk", Some("desk"), vec![("alpha", here.as_path())]),
        ("no-project", Some("desk"), vec![]),
        ("away", Some("desk"), vec![("desk", away.as_path())]),
        ("relative", Some("desk"), vec![("desk", relative)]),
    ] {
        let computer = Computer::new(label, name, &projects);
        fs::create_dir_all(computer.state.join(relative)).unwrap();
        let said = computer.dailies("2026-01-10T09:00:00Z", false, None);
        assert_eq!(said["home"], Value::Null, "{label}: {said}");
        for folder in [&here, &computer.state.join(relative)] {
            assert_eq!(fs::read_dir(folder).unwrap().count(), 0, "{label}");
        }
        assert!(!root.join("away").exists(), "{label}");
    }
}

/// #975: a folder that was there when the dailies opened and is gone when they close, moved or on a disk no longer
/// there, is an error: it is never made again with the note alone in it.
#[test]
fn a_folder_gone_since_the_dailies_opened_is_not_made_again() {
    let gone = scratch("gone").join("desk");
    let refused = write_note(
        Some(&NotesHome::Desk(gone.clone())),
        "2026-01-10-0900.md",
        "text\n",
    );
    assert!(
        matches!(refused, Err(CloseError::Write { .. })),
        "{refused:?}"
    );
    assert!(!gone.exists());
}

/// #975, Acceptance 4: a note a chat wrote in the desk's folder, in the reference's own words (§7), is the start of the
/// app's story, for the projects it covers.
#[test]
fn a_note_written_by_a_chat_in_the_desk_s_folder_is_the_start_of_the_app_s_story() {
    let root = scratch("chat");
    let desk = root.join("desk");
    fs::create_dir_all(desk.join(".regia/giornalieri")).unwrap();
    for (name, text) in [
        (
            "2026-01-08-0745.md",
            "# Giornalieri 2026-01-08 07:45 UTC\n\nDal: 2026-01-01\n\n## Racconto\nAlpha: le lanterne sono montate.\n\n## Domande\n\n## In coda\n",
        ),
        (
            "2026-01-09-0745.md",
            "# Giornalieri 2026-01-09 07:45 UTC\n\nDal: 2026-01-08T07:45:00Z\nPerimetro: alpha\n\n## Racconto\nAlpha: ferma.\n\n## Domande\n\n## In coda\n",
        ),
    ] {
        fs::write(desk.join(".regia/giornalieri").join(name), text).unwrap();
    }
    let computer = Computer::new("chat", Some("desk"), &[("alpha", &root), ("desk", &desk)]);
    let said = computer.dailies("2026-01-10T09:00:00Z", false, None);
    assert_eq!(said["last_note"], "2026-01-09-0745.md", "{said}");
    assert_eq!(
        said["since"],
        json!({"alpha": "2026-01-09T07:45:00Z", "desk": "2026-01-08T07:45:00Z"})
    );
}

/// #975, Acceptance 5: a desk with a repo and a remote gets the note as the only file of a commit, and the commit is
/// pushed.
#[test]
fn a_desk_with_a_remote_gets_the_note_as_the_only_file_of_a_pushed_commit() {
    let root = scratch("desk-remote");
    let desk = root.join("desk");
    let origin = repo_with_a_remote(&root, &desk, &[".regia/stato.md"]);
    fs::write(desk.join(".regia/stato.md"), "dopo\n").unwrap();
    let computer = Computer::new("desk-remote", Some("desk"), &[("desk", &desk)]);
    let closed = computer.dailies("2026-01-10T09:00:00Z", true, None);
    assert_eq!(closed["sync"]["outcome"], "pushed", "{closed}");
    let files = git(&origin, &["show", "--name-only", "--format=", "main"]);
    assert_eq!(files.trim(), ".regia/giornalieri/2026-01-10-0900.md");
    assert_eq!(
        git(&desk, &["status", "--porcelain"]).trim(),
        "M .regia/stato.md",
        "the rest as it was"
    );
}
