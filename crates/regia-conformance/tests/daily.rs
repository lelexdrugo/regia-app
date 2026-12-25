//! The dailies (#479, F36) against the skill's reference `giornalieri.md` in the dossier (§1.1, §2, §7): the closing
//! note's format on fixed answers, as a golden file whose deterministic fields are the item, the choice and the minute;
//! each project's start from the notes that cover it; the story of a dossier, which cites every new report and no issue
//! the tracker lacks; and the commit of the note alone, on a temporary repo with a bare remote, never written twice.
//! Nothing here reads the real tracker or a real dossier: the fixtures are synthetic (ADR 0001 §12).

use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use regia_core::daily::{
    self, Applied, Choice, InBrief, Left, NoteFile, NoteInput, ProjectSince, ProjectStory,
    QueueItem, Reply, ReportLine, SinceFrom, StoryIssue,
};
use regia_core::moviola::{self, LinkSettings, ProjectGit};
use regia_core::{IssueState, Status, Task};
use regia_exec::{Pin, Program};
use regia_runtime::daily::{CloseError, Outcome, commit_message, write_note_in};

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

/// §7 on fixed answers: every kind of answer the app can give, each with what was written, and every kind of task left
/// in the queue, a decision that reached nothing among them (§5), compared with the golden note line by line.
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
        closed: vec![StoryIssue {
            number: 13,
            url: Some(format!("{URL}/13")),
        }],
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
                choice: Choice::Discard,
                applied: written(18, 3, Status::Discarded),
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
    let orphaned = vec![(item(22, "Aspetta gli importatori"), 18)];
    let unread = vec![("gamma".to_owned(), daily::words().story.no_folder.clone())];
    let input = NoteInput {
        opened,
        since: &since,
        perimeter: None,
        stories: &stories,
        idle: &["beta".to_owned()],
        unread: &unread,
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
    let records: Vec<_> = issues.iter().map(moviola::issue_record).collect();
    let since = note_since("alpha");
    let now = at(2026, 11, 20, 8, 11, 0);
    let links = LinkSettings {
        owner: Some("example".to_owned()),
        repo: Some("tracker".to_owned()),
        ..LinkSettings::default()
    };
    let facts = moviola::collect(
        "alpha",
        &folder,
        Some(&since.text()),
        &records,
        now,
        &links,
        &NoGit,
    )
    .unwrap();
    let known = |number: u64| issues.iter().any(|issue| issue.number == number);
    let story = daily::story_of(&facts, since.clone(), &folder, &known, None);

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

    let stories = [story];
    let input = NoteInput {
        opened: now,
        since: &[since],
        perimeter: None,
        stories: &stories,
        idle: &[],
        unread: &[],
        answered: &[],
        left: &[],
        orphaned: &[],
    };
    let note = daily::render_note(&input);
    for path in &paths {
        assert!(note.contains(path.as_str()), "{path} is not cited: {note}");
    }
    let numbers = cited(&note);
    assert!(!numbers.is_empty());
    for number in numbers {
        assert!(known(number), "#{number} is not in the tracker: {note}");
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

/// §7: the note goes in its folder of the regia's home and its commit takes it alone, while a step's state, its
/// decisions (staged) and a draft are changed in the same repo; the commit is pushed to the remote, and leaves the
/// step's files as they were. A note of the same minute is never written over.
#[test]
fn the_commit_takes_the_note_alone_and_a_note_is_never_written_twice() {
    let root = scratch("commit");
    let (origin, home) = (root.join("origin.git"), root.join("home"));
    fs::create_dir_all(&origin).unwrap();
    fs::create_dir_all(home.join(".regia")).unwrap();
    git(&origin, &["init", "-q", "--bare", "-b", "main"]);
    git(&home, &["init", "-q", "-b", "main"]);
    for (key, value) in [
        ("user.name", "Fixture"),
        ("user.email", "fixture@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        git(&home, &["config", key, value]);
    }
    fs::write(home.join(".regia/stato.md"), "prima\n").unwrap();
    fs::write(home.join(".regia/decisioni.md"), "prima\n").unwrap();
    git(&home, &["add", "."]);
    git(&home, &["commit", "-q", "-m", "init"]);
    git(
        &home,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    git(&home, &["push", "-q", "-u", "origin", "main"]);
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
