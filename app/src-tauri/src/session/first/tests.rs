//! The first project on a machine that makes nothing: what is asked of it, in order, says that the yes comes before any
//! write, that a run that stopped goes on from where it was, and that the session opens whatever the host does (#846,
//! Acceptance 3, 4 and 5). The calls and the writes on the tracker are `first_project_cross`'s, against the CLI.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use regia_i18n::{Catalog, Language};
use regia_runtime::project::{ProjectError, Standing};

use super::*;
use crate::controller::tests::Answer;
use crate::session::tests::{Copied, Fake};
use crate::session::{SessionMode, Sessions};

/// A picker that answers one folder, and keeps where it was opened.
struct Picks(Option<PathBuf>, Mutex<Vec<PathBuf>>);

impl PickFolder for Picks {
    fn pick(&self, _: &str, start: &Path) -> Option<PathBuf> {
        self.1.lock().unwrap().push(start.to_path_buf());
        self.0.clone()
    }
}

fn en() -> Catalog {
    Catalog::new(Language::En)
}

/// A machine whose home is an empty folder of the test's own.
fn stand(name: &str) -> (Arc<Fake>, Sessions, PathBuf) {
    let home = crate::decide::tests::folder(&format!("first-{name}"));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let fake = Arc::new(Fake::default());
    *fake.home.lock().unwrap() = Some(home.clone());
    let sessions = Sessions::new(Arc::clone(&fake) as _, Arc::new(Copied::default()), None);
    (fake, sessions, home)
}

/// The same machine with the host app on it.
fn hosted(name: &str) -> (Arc<Fake>, Sessions) {
    let (fake, _, _) = stand(name);
    fake.host.store(true, Ordering::SeqCst);
    let sessions = Sessions::new(Arc::clone(&fake) as _, Arc::new(Copied::default()), None);
    (fake, sessions)
}

fn step(sessions: &Sessions, step: &FirstProjectStep, answer: &Answer) -> FirstProjectAnswer {
    let none = Picks(None, Mutex::default());
    let asks = Asks {
        confirm: answer,
        picker: &none,
    };
    sessions
        .first_step(step, Some("desk"), &asks, &en())
        .unwrap()
}

fn start() -> FirstProjectStep {
    FirstProjectStep::Start(FirstAnswers {
        work: "One page a month, with what happens nearby.".to_owned(),
        delegate: "The calls to the shops".to_owned(),
        name: "A newsletter for the neighbourhood".to_owned(),
    })
}

/// Acceptance 3: the look and the no make nothing, on the tracker or on the disk; the window names the tracker, the
/// project, the folder and the idea before any of them. The control: the same step with a yes makes the desk, and the
/// question came before it, so a path that wrote first would show here.
#[test]
fn nothing_is_made_before_the_yes() {
    let (fake, sessions, home) = stand("no");
    let view = step(&sessions, &FirstProjectStep::Look, &Answer::new(false)).view;
    let folder = PathBuf::from(view.folder.clone().unwrap());
    assert!(folder.starts_with(&home) && !folder.exists());
    assert_eq!(
        (view.standing, view.project, view.tracker.as_deref()),
        (FirstStanding::Ready, None, Some("example/tracker"))
    );
    let no = Answer::new(false);
    let answer = step(&sessions, &start(), &no);
    assert_eq!(
        (answer.outcome, &answer.view),
        (FirstOutcome::Declined, &view)
    );
    assert_eq!(fake.calls(), ["look"], "nothing is asked of the machine");
    assert!(
        std::fs::read_dir(&home).unwrap().next().is_none(),
        "nothing on the disk"
    );
    let asked = no.asked.lock().unwrap().join("\n");
    for named in [
        "example/tracker",
        "«desk»",
        &folder.display().to_string(),
        "«A newsletter for the neighbourhood»",
    ] {
        assert!(asked.contains(named), "{named}: {asked}");
    }
    let host = en().message("first-confirm-host");
    assert!(!asked.contains(&host), "no host on this machine: {asked}");

    let yes = Answer::new(true);
    let answer = step(&sessions, &start(), &yes);
    assert_eq!(answer.outcome, FirstOutcome::Done);
    assert_eq!(yes.asked.lock().unwrap().len(), 1);
    assert_eq!(fake.calls()[1..3], ["make desk", "idea desk"]);
    assert_eq!(answer.warnings, ["a synthetic warning"]);
    let idea = answer.idea.expect("the idea");
    assert_eq!(
        idea.session.expect("its session").mode,
        SessionMode::Terminal
    );
    // The owner's words, as they are: the name first, then the two answers.
    assert_eq!(
        *fake.words.lock().unwrap(),
        "A newsletter for the neighbourhood\n\nOne page a month, with what happens nearby.\n\n\
         What I'd like to hand over:\nThe calls to the shops\n"
    );
}

/// A yes that looks, when it is asked, at what the machine was asked for before it.
struct Watching(Arc<Fake>, Mutex<Vec<String>>);

impl Confirm for Watching {
    fn confirm(&self, _: &str, _: &str) -> bool {
        *self.1.lock().unwrap() = self.0.calls();
        true
    }

    fn tell(&self, _: &str, _: &str) {}
}

/// Acceptance 3, the control: what was asked of the machine before the question is the look alone; a path that makes the
/// desk and then asks, as the altered one here, is caught by the same watch.
#[test]
fn a_path_that_writes_before_the_question_is_caught() {
    let before = |name: &str, early: bool| {
        let (fake, sessions, _) = stand(name);
        let none = Picks(None, Mutex::default());
        let watching = Watching(Arc::clone(&fake), Mutex::default());
        let asks = Asks {
            confirm: &watching,
            picker: &none,
        };
        let run = |step| {
            sessions
                .first_step(step, Some("desk"), &asks, &en())
                .unwrap()
        };
        let folder = run(&FirstProjectStep::Look).view.folder.unwrap();
        if early {
            let desk = DeskProject::parse("desk").unwrap();
            let plan = DeskPlan::Create { folder };
            sessions
                .machine
                .ready(&desk, &plan, &en(), &mut |_| {})
                .unwrap();
        }
        assert_eq!(run(&start()).outcome, FirstOutcome::Done);
        let calls = watching.1.lock().unwrap().clone();
        calls
            .into_iter()
            .filter(|call| call != "look")
            .collect::<Vec<_>>()
    };
    assert_eq!(before("watched", false), Vec::<String>::new());
    assert_eq!(before("watched-early", true), ["make desk"], "NOT CAUGHT");
}

/// The webview sends the three answers and nothing else: a folder with them is refused, and so is a step not on the list.
#[test]
fn the_webview_sends_no_path() {
    let read = |value: serde_json::Value| serde_json::from_value::<FirstProjectStep>(value);
    let answers = |extra: Option<&str>| {
        let mut step =
            serde_json::json!({"kind": "start", "work": "a", "delegate": "", "name": ""});
        if let Some(key) = extra {
            step[key] = "C:/elsewhere".into();
        }
        step
    };
    assert!(read(answers(None)).is_ok());
    for key in ["folder", "path", "desk"] {
        assert!(read(answers(Some(key))).is_err(), "{key}");
    }
    assert!(read(serde_json::json!({"kind": "open_folder"})).is_err());
}

/// Only the first answer must have words; without a name its first line is the title.
#[test]
fn the_first_answer_alone_is_enough_and_the_first_one_is_needed() {
    let (fake, sessions, _) = stand("words");
    step(&sessions, &FirstProjectStep::Look, &Answer::new(true));
    let only = |work: &str| {
        FirstProjectStep::Start(FirstAnswers {
            work: work.to_owned(),
            delegate: String::new(),
            name: "  ".to_owned(),
        })
    };
    let none = Picks(None, Mutex::default());
    let yes = Answer::new(true);
    let asks = Asks {
        confirm: yes.as_ref(),
        picker: &none,
    };
    let refused = sessions.first_step(&only(" \n"), Some("desk"), &asks, &en());
    assert_eq!(refused.unwrap_err(), en().message("first-work-missing"));
    assert_eq!(fake.calls(), ["look"]);
    let idea = step(&sessions, &only("A garden\nand its open day"), &yes).idea;
    assert_eq!(idea.unwrap().title, "A garden");
    assert_eq!(*fake.words.lock().unwrap(), "A garden\nand its open day\n");
}

/// Acceptance 4: stopped after the Objective, then before the idea: each time the screen says what is there, and the
/// step run again finishes the same project. One project, one idea, and then a new look starts from the tracker.
#[test]
fn a_run_that_stopped_goes_on_from_what_it_made() {
    let (fake, sessions, _) = stand("stopped");
    let yes = Answer::new(true);
    let folder = step(&sessions, &FirstProjectStep::Look, &yes).view.folder;
    *fake.desk_fails.lock().unwrap() = Some(ProjectError::After {
        number: 20,
        reason: "the status field refused the write".to_owned(),
    });
    let answer = step(&sessions, &start(), &yes);
    assert_eq!(answer.outcome, FirstOutcome::Stopped);
    assert_eq!(
        answer.reason.as_deref(),
        Some("the status field refused the write")
    );
    assert_eq!(
        (answer.view.project, answer.view.folder_ready),
        (Some(20), false)
    );

    // The setup left and opened again: the look goes on from the project this app made.
    let view = step(&sessions, &FirstProjectStep::Look, &yes).view;
    assert_eq!(
        (view.standing, view.project, &view.folder),
        (FirstStanding::Ready, Some(20), &folder)
    );

    fake.idea_fails.store(true, Ordering::SeqCst);
    let answer = step(&sessions, &start(), &yes);
    assert_eq!(
        (answer.outcome, answer.view.folder_ready),
        (FirstOutcome::Stopped, true)
    );
    let answer = step(&sessions, &start(), &yes);
    assert_eq!(answer.outcome, FirstOutcome::Done);
    let made: Vec<String> = fake
        .calls()
        .into_iter()
        .filter(|call| !call.starts_with("terminal") && call != "look")
        .collect();
    assert_eq!(
        made,
        [
            "make desk",
            "finish #20",
            "idea desk",
            "finish #20",
            "idea desk"
        ],
        "the project once, the idea once it was taken"
    );
    assert!(
        yes.asked.lock().unwrap()[1].contains("#20"),
        "the window says it is there"
    );

    // Back on the screen, with a list that is late: this app made the project, so nothing is made again, and the start
    // is refused. The same words, left again a moment later, answer the same idea.
    let view = step(&sessions, &FirstProjectStep::Look, &yes).view;
    let desks = fake
        .calls()
        .iter()
        .filter(|call| *call == "make desk")
        .count();
    assert_eq!((view.standing, desks), (FirstStanding::Exists, 1));
    let none = Picks(None, Mutex::default());
    let asks = Asks {
        confirm: yes.as_ref(),
        picker: &none,
    };
    let refused = sessions.first_step(&start(), Some("desk"), &asks, &en());
    assert_eq!(refused.unwrap_err(), en().message("first-unread"));
    let words = fake.words.lock().unwrap().clone();
    let again = sessions
        .leave("desk", &words, true, yes.as_ref(), &en())
        .unwrap();
    assert!(again.again);
    assert_eq!(fake.ideas.load(Ordering::SeqCst), 1);
}

/// A tracker with a project, or one that got it after the look: nothing is made.
#[test]
fn a_project_there_already_makes_nothing() {
    let (fake, sessions, _) = stand("exists");
    let yes = Answer::new(true);
    step(&sessions, &FirstProjectStep::Look, &yes);
    *fake.standing.lock().unwrap() = Some(Standing::Exists);
    *fake.desk_fails.lock().unwrap() = Some(ProjectError::Changed);
    let answer = step(&sessions, &start(), &yes);
    assert_eq!(
        (answer.outcome, answer.view.standing),
        (FirstOutcome::Changed, FirstStanding::Exists)
    );
    let none = Picks(None, Mutex::default());
    let asks = Asks {
        confirm: yes.as_ref(),
        picker: &none,
    };
    let again = sessions.first_step(&start(), Some("desk"), &asks, &en());
    assert_eq!(again.unwrap_err(), en().message("first-unread"));
    assert_eq!(fake.ideas.load(Ordering::SeqCst), 0);
}

/// The desk no project can have, and none at all: the screen says so, and the tracker is not read.
#[test]
fn a_desk_no_project_can_have_is_said_and_never_changed() {
    let (fake, sessions, _) = stand("desk");
    let none = Picks(None, Mutex::default());
    let yes = Answer::new(true);
    let asks = Asks {
        confirm: yes.as_ref(),
        picker: &none,
    };
    let look = |desk| {
        let answer = sessions.first_step(&FirstProjectStep::Look, desk, &asks, &en());
        let view = answer.unwrap().view;
        (view.standing, view.desk)
    };
    assert_eq!(
        look(Some("Desk_1")),
        (FirstStanding::DeskUnusable, Some("Desk_1".to_owned()))
    );
    assert_eq!(look(None), (FirstStanding::NoDesk, None));
    assert!(
        sessions
            .first_step(&start(), Some("Desk_1"), &asks, &en())
            .is_err()
    );
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
}

/// The folder comes from the core: the system's picker opens near the one proposed; an empty folder is taken as it is,
/// one that holds something gets a new one inside, and no choice changes nothing. A project on the tracker keeps its own.
#[test]
fn the_folder_is_the_picker_s_and_never_one_that_holds_something() {
    let (fake, sessions, home) = stand("folder");
    let proposed = step(&sessions, &FirstProjectStep::Look, &Answer::new(true))
        .view
        .folder;
    let choose = |picked: Option<&Path>| {
        let picks = Picks(picked.map(Path::to_path_buf), Mutex::default());
        let yes = Answer::new(true);
        let asks = Asks {
            confirm: yes.as_ref(),
            picker: &picks,
        };
        let answer =
            sessions.first_step(&FirstProjectStep::ChooseFolder, Some("desk"), &asks, &en());
        let opened = picks.1.lock().unwrap().clone();
        (answer.unwrap().view.folder.unwrap(), opened)
    };
    assert_eq!(choose(None), (proposed.unwrap(), vec![home.clone()]));
    let (empty, full) = (home.join("empty"), home.join("full"));
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(full.join("photos")).unwrap();
    assert_eq!(choose(Some(&empty)).0, empty.display().to_string());
    let inside = full.join("desk").display().to_string();
    assert_eq!(choose(Some(&full)).0, inside);
    // The next look keeps the choice, and the project is made there.
    let yes = Answer::new(true);
    assert_eq!(
        step(&sessions, &FirstProjectStep::Look, &yes)
            .view
            .folder
            .as_deref(),
        Some(inside.as_str())
    );
    fake.idea_fails.store(true, Ordering::SeqCst);
    assert_eq!(
        step(&sessions, &start(), &yes).outcome,
        FirstOutcome::Stopped
    );
    assert!(Path::new(&inside).is_dir());
    let kept = choose(Some(&empty));
    assert_eq!(
        (kept.0, kept.1.len()),
        (inside, 0),
        "its folder is made: no window opens"
    );
}

/// Acceptance 5: the host is told the new folder after the project is made, and the conversation opens there. A host
/// that does not take the folder, or the session, before anything started gives it to the terminal, with the reason.
#[test]
fn a_host_that_does_not_know_the_folder_leaves_the_session_to_the_terminal() {
    let (fake, sessions) = hosted("host");
    let yes = Answer::new(true);
    let folder = step(&sessions, &FirstProjectStep::Look, &yes)
        .view
        .folder
        .unwrap();
    let idea = step(&sessions, &start(), &yes).idea.unwrap();
    assert_eq!(idea.session.unwrap().mode, SessionMode::Host);
    let calls = fake.calls();
    assert_eq!(
        calls[1..4],
        [
            "make desk".to_owned(),
            "idea desk".to_owned(),
            format!("add to the host {folder}")
        ]
    );
    assert!(calls[4].starts_with("host claude: "), "{calls:?}");
    assert!(
        yes.asked.lock().unwrap()[0].contains(&en().message("first-confirm-host")),
        "the window says it"
    );

    for (name, down) in [("host-refuses", false), ("host-down", true)] {
        let (fake, sessions) = hosted(name);
        fake.host_refuses_folder.store(!down, Ordering::SeqCst);
        fake.host_down.store(down, Ordering::SeqCst);
        step(&sessions, &FirstProjectStep::Look, &yes);
        let session = step(&sessions, &start(), &yes)
            .idea
            .unwrap()
            .session
            .unwrap();
        assert_eq!(session.mode, SessionMode::Terminal, "{name}");
        let reason = session.reason.expect("why it is not in the host");
        let said = if down {
            "not reachable"
        } else {
            "adds no folder"
        };
        assert!(reason.contains(said), "{name}: {reason}");
    }
}

/// The session's screen after it: the tracker's list may not show the idea yet, and the screen opens all the same, with
/// the folder of the project just made; and it says why no session opened, until one does.
#[test]
fn the_session_s_screen_knows_an_idea_the_list_does_not_show_yet() {
    let (fake, sessions, _) = stand("unlisted");
    let yes = Answer::new(true);
    let folder = step(&sessions, &FirstProjectStep::Look, &yes)
        .view
        .folder
        .unwrap();
    fake.unlisted.store(true, Ordering::SeqCst);
    let number = step(&sessions, &start(), &yes).idea.unwrap().number;
    let view = sessions.view(number, &en()).unwrap();
    assert_eq!(
        (view.project.as_deref(), view.folder, view.deepen),
        (Some("desk"), true, true)
    );
    assert!(view.record.is_some() && view.refused.is_none());
    sessions
        .open_task(number, SessionMode::Terminal, yes.as_ref(), &en())
        .unwrap();
    assert!(
        fake.calls().last().unwrap().ends_with(&folder),
        "{:?}",
        fake.calls()
    );
    assert!(
        sessions.view(number + 1, &en()).is_err(),
        "another number is the tracker's to know"
    );
}
