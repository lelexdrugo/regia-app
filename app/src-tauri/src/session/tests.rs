//! The sessions and the ideas on a machine that starts nothing: it records what it was asked, in order, so the order of
//! the issue and the session is the one the calls show (#478, Acceptance 1 and 2), and the stop is a process of its own.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use regia_core::{IssueState, Status, Task};
use regia_i18n::{Catalog, Language};
use regia_runtime::session::{LaunchError, LaunchRequest, Receipt, ServiceId, SurfaceKind};
use regia_runtime::{IdeaError, Left, Target};

use super::*;
use crate::controller::tests::Answer;
use crate::decide::Clipboard;

/// A process that runs until it is stopped.
pub struct FakeProcess {
    stopped: Arc<AtomicBool>,
}

impl Process for FakeProcess {
    fn running(&mut self) -> bool {
        !self.stopped.load(Ordering::SeqCst)
    }

    fn stop(&mut self) -> Result<(), String> {
        self.stopped.store(true, Ordering::SeqCst);
        Ok(())
    }
}

/// The machine of a test.
pub struct Fake {
    pub calls: Mutex<Vec<String>>,
    pub status: Mutex<Option<Status>>,
    pub principal: Mutex<ServiceId>,
    pub host: AtomicBool,
    /// The host refuses before any effect.
    pub host_down: AtomicBool,
    /// The host refuses after something may have started.
    pub host_after: AtomicBool,
    /// The idea's issue is created, then something fails.
    pub idea_after: AtomicBool,
    pub folder: Mutex<Option<String>>,
    pub stopped: Arc<AtomicBool>,
    pub log: Mutex<Option<PathBuf>>,
    pub ideas: AtomicUsize,
    /// The first project (#846): the home, what the look finds (the desk to make, or the one made, without it), how
    /// making the desk fails the next time, the idea's refusal the next time, a host that adds no folder, the task the
    /// tracker's list does not show, and the last idea's words.
    pub home: Mutex<Option<PathBuf>>,
    pub standing: Mutex<Option<Standing>>,
    pub desk_fails: Mutex<Option<ProjectError>>,
    pub idea_fails: AtomicBool,
    pub host_refuses_folder: AtomicBool,
    pub unlisted: AtomicBool,
    pub words: Mutex<String>,
}

impl Default for Fake {
    fn default() -> Self {
        Fake {
            calls: Mutex::default(),
            status: Mutex::new(Some(Status::Approved)),
            principal: Mutex::new(ServiceId::Claude),
            host: AtomicBool::new(false),
            host_down: AtomicBool::new(false),
            host_after: AtomicBool::new(false),
            idea_after: AtomicBool::new(false),
            folder: Mutex::new(Some(std::env::current_dir().unwrap().display().to_string())),
            stopped: Arc::new(AtomicBool::new(false)),
            log: Mutex::default(),
            ideas: AtomicUsize::new(0),
            home: Mutex::default(),
            standing: Mutex::default(),
            desk_fails: Mutex::default(),
            idea_fails: AtomicBool::new(false),
            host_refuses_folder: AtomicBool::new(false),
            unlisted: AtomicBool::new(false),
            words: Mutex::default(),
        }
    }
}

impl Fake {
    fn call(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

/// The address of issue `number`, longer than a title: the views give it whole (#820).
pub fn issue_url(number: u64) -> String {
    format!(
        "https://tracker.invalid/issues/{number}?{}",
        "a".repeat(300)
    )
}

fn task(number: u64, status: Option<Status>) -> Task {
    Task {
        number,
        title: format!("synthetic task {number}"),
        state: IssueState::Open,
        state_reason: None,
        status,
        project: Some("alpha".to_owned()),
        project_field: None,
        maturity: None,
        objective: false,
        labels: Vec::new(),
        parent: Some(1),
        sub_issues: Vec::new(),
        blocked_by: Vec::new(),
        blocked_by_total: 0,
        url: issue_url(number),
        updated_at: "2026-11-02T08:00:00Z".to_owned(),
        created_at: None,
        closed_at: None,
        due: None,
    }
}

impl Machine for Fake {
    fn target(&self, number: u64) -> Result<Target, String> {
        self.call(format!("target #{number}"));
        if self.unlisted.load(Ordering::SeqCst) {
            return Err(format!("#{number} is not an open task of the tracker"));
        }
        Ok(Target {
            task: task(number, *self.status.lock().unwrap()),
            folder: self.folder.lock().unwrap().clone(),
            url: Some(issue_url(number)),
        })
    }

    fn principal(&self) -> ServiceId {
        *self.principal.lock().unwrap()
    }

    fn host_installed(&self) -> bool {
        self.host.load(Ordering::SeqCst)
    }

    fn host(&self, request: &LaunchRequest) -> Result<Receipt, LaunchError> {
        self.call(format!("host {}: {}", request.service, request.prompt));
        if self.host_down.load(Ordering::SeqCst) {
            return Err(LaunchError::before(
                "the host is not reachable (status: down)",
            ));
        }
        if self.host_after.load(Ordering::SeqCst) {
            return Err(LaunchError::AfterEffect(
                "the launch is not available any more".to_owned(),
            ));
        }
        Ok(unreachable_receipt())
    }

    fn headless(
        &self,
        request: &LaunchRequest,
    ) -> (Result<Receipt, LaunchError>, Option<Box<dyn Process>>) {
        self.call(format!("headless {}: {}", request.service, request.prompt));
        let mut receipt = unreachable_receipt();
        receipt.log = self
            .log
            .lock()
            .unwrap()
            .as_ref()
            .map(|log| log.display().to_string());
        (
            Ok(receipt),
            Some(Box::new(FakeProcess {
                stopped: Arc::clone(&self.stopped),
            })),
        )
    }

    fn terminal(&self, service: ServiceId, folder: &Path) -> Result<Opened, String> {
        self.call(format!("terminal {service} in {}", folder.display()));
        Ok(Opened {
            starts_the_agent: true,
            command: service.id().to_owned(),
        })
    }

    fn home(&self) -> Option<PathBuf> {
        self.home.lock().unwrap().clone()
    }

    fn first(
        &self,
        _: &DeskProject,
        made: Option<&Made>,
        folder: &str,
    ) -> Result<(Standing, String), String> {
        self.call("look".to_owned());
        let standing = match (&*self.standing.lock().unwrap(), made) {
            (Some(standing), _) => standing.clone(),
            (None, Some(made)) => Standing::Desk(DeskPlan::Complete {
                number: made.number,
                folder: made.folder.clone().unwrap(),
            }),
            (None, None) => Standing::Desk(DeskPlan::Create {
                folder: folder.to_owned(),
            }),
        };
        Ok((standing, "example/tracker".to_owned()))
    }

    fn ready(
        &self,
        desk: &DeskProject,
        plan: &DeskPlan,
        _: &Catalog,
        warn: &mut dyn FnMut(&str),
    ) -> Result<Made, ProjectError> {
        self.call(match plan {
            DeskPlan::Create { .. } => format!("make {}", desk.as_str()),
            DeskPlan::Complete { number, .. } => format!("finish #{number}"),
        });
        if let Some(error) = self.desk_fails.lock().unwrap().take() {
            return Err(error);
        }
        warn("a synthetic warning");
        std::fs::create_dir_all(plan.folder()).unwrap();
        *self.folder.lock().unwrap() = Some(plan.folder().to_owned());
        Ok(Made {
            number: 20,
            folder: Some(plan.folder().to_owned()),
        })
    }

    fn add_to_host(&self, folder: &Path) -> Result<(), String> {
        self.call(format!("add to the host {}", folder.display()));
        if self.host_refuses_folder.load(Ordering::SeqCst) {
            return Err("the host adds no folder".to_owned());
        }
        Ok(())
    }

    fn idea(&self, project: &str, _: Option<&Made>, text: &str) -> Result<Left, IdeaError> {
        self.call(format!("idea {project}"));
        *self.words.lock().unwrap() = text.to_owned();
        if self.idea_fails.swap(false, Ordering::SeqCst) {
            return Err(IdeaError::Refused(
                "the tracker refused the issue".to_owned(),
            ));
        }
        self.ideas.fetch_add(1, Ordering::SeqCst);
        if self.idea_after.load(Ordering::SeqCst) {
            return Err(IdeaError::After {
                number: 9,
                reason: "the status was refused".to_owned(),
                folder: self.folder.lock().unwrap().clone(),
            });
        }
        Ok(Left {
            number: 9,
            title: regia_runtime::idea::title_of(text).unwrap_or_default(),
            parent: 1,
            url: Some(issue_url(9)),
            field_warning: None,
            folder: self.folder.lock().unwrap().clone(),
        })
    }
}

/// A receipt with nothing in it: the fake's launches answer only that they started.
fn unreachable_receipt() -> Receipt {
    let mut receipt = Receipt {
        surface: SurfaceKind::Dry,
        service: ServiceId::Claude,
        model: None,
        effort: None,
        session: None,
        transcript: None,
        transcript_exists: false,
        pid: None,
        log: None,
        started: "2026-11-02T08:00:00+00:00".to_owned(),
        prompt_file: None,
        resume: None,
        warnings: Vec::new(),
        request: None,
        host_session: None,
        workspace: None,
        visible: None,
        marker: None,
    };
    receipt.session = Some("s".to_owned());
    receipt
}

/// The clipboard of a test: what was copied.
#[derive(Default)]
pub struct Copied(pub Mutex<Vec<String>>);

impl Clipboard for Copied {
    fn write(&self, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(text.to_owned());
        Ok(())
    }
}

/// Sessions that start nothing and keep no file: a test about something else.
pub fn quiet() -> Sessions {
    Sessions::new(Arc::new(Fake::default()), Arc::new(Copied::default()), None)
        .with_confirm(Answer::new(false))
}

fn make(fake: &Arc<Fake>, copied: &Arc<Copied>, dir: Option<PathBuf>) -> Sessions {
    Sessions::new(
        Arc::clone(fake) as Arc<dyn Machine>,
        Arc::clone(copied) as Arc<dyn Clipboard>,
        dir,
    )
}

fn en() -> Catalog {
    Catalog::new(Language::En)
}

const WORDS: &str = "A calendar for the meetings\n\nReaders want them in their own calendar.";

/// Acceptance 1: without the box, one issue and nothing else.
#[test]
fn an_idea_without_the_box_is_one_issue_and_no_session() {
    let fake = Arc::new(Fake::default());
    let copied = Arc::new(Copied::default());
    let sessions = make(&fake, &copied, None);
    let view = sessions
        .leave("alpha", WORDS, false, Answer::new(true).as_ref(), &en())
        .unwrap();
    assert_eq!((view.number, view.again), (9, false));
    assert_eq!(view.title, "A calendar for the meetings");
    assert!(view.session.is_none() && view.session_error.is_none());
    assert_eq!(fake.calls(), ["idea alpha"]);
    assert!(copied.0.lock().unwrap().is_empty());
}

/// Acceptance 2: with the box, the issue first, then the session, which names the issue the idea made: its prompt has
/// the number the tracker gave. In the host app when there is one, else in the terminal; never with no interface.
#[test]
fn with_the_box_the_issue_comes_first_then_the_session_on_it() {
    let fake = Arc::new(Fake::default());
    fake.host.store(true, Ordering::SeqCst);
    let copied = Arc::new(Copied::default());
    let sessions = make(&fake, &copied, None);
    let view = sessions
        .leave("alpha", WORDS, true, Answer::new(true).as_ref(), &en())
        .unwrap();
    let calls = fake.calls();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(calls[0], "idea alpha");
    assert!(
        calls[1].starts_with("host claude: ") && calls[1].contains("deep-dive #9"),
        "{calls:?}"
    );
    let session = view.session.expect("the session");
    assert_eq!((session.number, session.mode), (9, SessionMode::Host));

    // Without the host: the terminal, with the prompt on the clipboard and not in its arguments.
    let fake = Arc::new(Fake::default());
    let copied = Arc::new(Copied::default());
    let sessions = make(&fake, &copied, None);
    let view = sessions
        .leave("alpha", WORDS, true, Answer::new(true).as_ref(), &en())
        .unwrap();
    let calls = fake.calls();
    assert_eq!(calls[0], "idea alpha");
    assert!(calls[1].starts_with("terminal claude in "), "{calls:?}");
    assert!(
        !calls[1].contains("deep-dive"),
        "no prompt in the terminal: {calls:?}"
    );
    assert_eq!(view.session.unwrap().mode, SessionMode::Terminal);
    let clip = copied.0.lock().unwrap().clone();
    assert_eq!(clip.len(), 1);
    assert!(clip[0].contains("deep-dive #9"), "{clip:?}");

    // A host down before any effect gives the session to the terminal.
    let fake = Arc::new(Fake::default());
    fake.host.store(true, Ordering::SeqCst);
    fake.host_down.store(true, Ordering::SeqCst);
    let copied = Arc::new(Copied::default());
    let sessions = make(&fake, &copied, None);
    let view = sessions
        .leave("alpha", WORDS, true, Answer::new(true).as_ref(), &en())
        .unwrap();
    assert_eq!(view.session.unwrap().mode, SessionMode::Terminal);
    assert_eq!(fake.calls().len(), 3, "{:?}", fake.calls());
}

/// The same words twice in a moment make one issue; a session that did not open leaves the issue, and only the session
/// is offered again.
#[test]
fn the_same_words_twice_make_one_issue_and_a_failed_session_keeps_it() {
    let fake = Arc::new(Fake::default());
    *fake.folder.lock().unwrap() = None;
    let copied = Arc::new(Copied::default());
    let sessions = make(&fake, &copied, None);
    let first = sessions
        .leave("alpha", WORDS, true, Answer::new(true).as_ref(), &en())
        .unwrap();
    assert!(first.session.is_none());
    assert_eq!(
        first.session_error.as_deref(),
        Some(en().message("session-no-folder").as_str())
    );
    let second = sessions
        .leave("alpha", WORDS, true, Answer::new(true).as_ref(), &en())
        .unwrap();
    assert!(second.again);
    assert_eq!(second.number, 9);
    assert_eq!(fake.ideas.load(Ordering::SeqCst), 1, "one issue");
    // Words of another project are another idea.
    sessions
        .leave("beta", WORDS, false, Answer::new(true).as_ref(), &en())
        .unwrap();
    assert_eq!(fake.ideas.load(Ordering::SeqCst), 2);
}

/// #439/D24: a task a worker is at work on shows that, and the core opens no second session on it.
#[test]
fn a_task_at_work_offers_no_second_session() {
    let fake = Arc::new(Fake::default());
    *fake.status.lock().unwrap() = Some(Status::InProgress);
    let copied = Arc::new(Copied::default());
    let sessions = make(&fake, &copied, None);
    let view = sessions.view(12, &en()).unwrap();
    assert!(view.busy);
    for mode in [
        SessionMode::Host,
        SessionMode::Headless,
        SessionMode::Terminal,
    ] {
        let refused = sessions
            .open_task(12, mode, Answer::new(true).as_ref(), &en())
            .unwrap_err();
        assert_eq!(refused, en().message("session-busy"));
    }
    assert!(
        fake.calls().iter().all(|call| call.starts_with("target")),
        "nothing started: {:?}",
        fake.calls()
    );
}

/// #439/D17: a session keeps the service it started with when the principal changes; a new one takes the new principal.
#[test]
fn a_session_keeps_its_service_when_the_principal_changes() {
    let fake = Arc::new(Fake::default());
    let copied = Arc::new(Copied::default());
    let sessions = make(&fake, &copied, None);
    let record = sessions
        .open_task(5, SessionMode::Headless, Answer::new(true).as_ref(), &en())
        .unwrap();
    assert_eq!(
        (record.service.as_str(), record.state),
        ("claude", SessionState::Running)
    );
    *fake.principal.lock().unwrap() = ServiceId::Codex;
    let view = sessions.view(5, &en()).unwrap();
    assert_eq!(view.principal, "codex");
    assert_eq!(view.record.as_ref().unwrap().service, "claude");
    assert!(!view.busy, "the app's own session is shown, not refused");
    // While it runs, the core opens no second one on the task.
    assert_eq!(
        sessions
            .open_task(5, SessionMode::Terminal, Answer::new(true).as_ref(), &en())
            .unwrap_err(),
        en().message("session-busy")
    );
}

/// Acceptance 3 on the app's side: the start with no interface asks the native confirmation, its log reads normalized,
/// and the stop ends the process it holds.
#[test]
fn the_headless_start_asks_first_reads_its_log_and_stops() {
    let dir = crate::decide::tests::folder("sessions-headless");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("1.log");
    std::fs::write(
        &log,
        concat!(
            "{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"s\"}\n",
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"\\u001b[31mred\\u001b[0m and \\u202egnimaerts\"}]}}\n",
        ),
    )
    .unwrap();
    let fake = Arc::new(Fake::default());
    *fake.log.lock().unwrap() = Some(log);
    let copied = Arc::new(Copied::default());
    let sessions = make(&fake, &copied, Some(dir.clone()));

    let declined = Answer::new(false);
    let refused = sessions
        .open_task(7, SessionMode::Headless, declined.as_ref(), &en())
        .unwrap_err();
    assert_eq!(refused, en().message("session-declined"));
    assert_eq!(declined.asked.lock().unwrap().len(), 1);
    assert!(!fake.calls().iter().any(|call| call.starts_with("headless")));

    let record = sessions
        .open_task(7, SessionMode::Headless, Answer::new(true).as_ref(), &en())
        .unwrap();
    let page = sessions
        .page(&record.reference, TranscriptSource::Log, 0)
        .unwrap();
    let shown: Vec<(&str, &str)> = page
        .entries
        .iter()
        .map(|entry| (entry.kind.as_str(), entry.text.as_str()))
        .collect();
    assert_eq!(
        shown,
        [("note", "init"), ("agent", "red and ‹U+202E›gnimaerts")]
    );
    assert_eq!((page.next, page.state), (2, SessionState::Running));

    let stopped = sessions.stop(&record.reference).unwrap();
    assert_eq!(stopped.state, SessionState::Stopped);
    assert!(
        fake.stopped.load(Ordering::SeqCst),
        "the process was stopped"
    );
    assert!(
        sessions.stop(&record.reference).is_err(),
        "nothing left to stop"
    );

    // After a restart the record reads again, its process no longer held.
    let again = make(&fake, &copied, Some(dir.clone()));
    assert_eq!(again.list()[0].state, SessionState::Stopped);
    let running = sessions
        .open_task(8, SessionMode::Headless, Answer::new(true).as_ref(), &en())
        .unwrap();
    fake.stopped.store(false, Ordering::SeqCst);
    let restarted = super::Sessions::new(
        Arc::clone(&fake) as Arc<dyn Machine>,
        Arc::clone(&copied) as Arc<dyn Clipboard>,
        Some(dir),
    );
    let reread = restarted
        .list()
        .into_iter()
        .find(|record| record.reference == running.reference)
        .unwrap();
    assert_eq!(reread.state, SessionState::Unheld);
    assert!(restarted.stop(&running.reference).is_err());
}

/// R10 on the app's side: the terminal gets the service and the folder, the clipboard gets the prompt.
#[test]
fn the_terminal_gets_the_folder_and_the_clipboard_the_prompt() {
    let fake = Arc::new(Fake::default());
    let copied = Arc::new(Copied::default());
    let sessions = make(&fake, &copied, None);
    let record = sessions
        .open_task(4, SessionMode::Terminal, Answer::new(true).as_ref(), &en())
        .unwrap();
    assert_eq!(
        (record.mode, record.state),
        (SessionMode::Terminal, SessionState::Opened)
    );
    let calls = fake.calls();
    assert!(calls[1].starts_with("terminal claude in "), "{calls:?}");
    assert_eq!(
        copied.0.lock().unwrap().as_slice(),
        [en().message_with("session-prompt", "n", "4")]
    );
}

/// The arguments the webview may send: a number, a reference of the core's shape, a project's id.
#[test]
fn the_webview_s_arguments_are_checked_before_the_core() {
    assert!(number(0).is_err());
    assert_eq!(number(9).unwrap(), 9);
    assert!(reference("9-20261102T080000").is_ok());
    for wrong in ["", "../x", "9;calc", "a-b", &"1".repeat(41)] {
        assert!(reference(wrong).is_err(), "{wrong}");
    }
    assert!(checked_project("alpha").is_ok());
    for wrong in ["Alpha", "-x", "a b", "../alpha", ""] {
        assert!(checked_project(wrong).is_err(), "{wrong}");
    }
}

/// An idea in the Inbox: its session is the deep-dive, never with no interface, and a retry of it keeps the deep-dive.
#[test]
fn an_idea_in_the_inbox_gets_the_deep_dive_and_never_a_headless_agent() {
    let fake = Arc::new(Fake::default());
    *fake.status.lock().unwrap() = Some(Status::Inbox);
    let copied = Arc::new(Copied::default());
    let sessions = make(&fake, &copied, None);
    let view = sessions.view(9, &en()).unwrap();
    assert!(view.deepen);
    assert!(view.prompt.contains("deep-dive #9"), "{}", view.prompt);
    let refused = sessions
        .open_task(9, SessionMode::Headless, Answer::new(true).as_ref(), &en())
        .unwrap_err();
    assert_eq!(refused, en().message("session-deepen-headless"));
    assert!(!fake.calls().iter().any(|call| call.starts_with("headless")));
    sessions
        .open_task(9, SessionMode::Terminal, Answer::new(true).as_ref(), &en())
        .unwrap();
    assert!(copied.0.lock().unwrap()[0].contains("deep-dive #9"));
    // A task that is not an idea gets the work.
    *fake.status.lock().unwrap() = Some(Status::Approved);
    assert!(
        sessions
            .view(9, &en())
            .unwrap()
            .prompt
            .contains("work on #9")
    );
}

/// A host that refuses after something may have started gives no second session in the terminal; an issue that came
/// before a failure still gets its session, in its project's folder.
#[test]
fn a_host_refusal_after_an_effect_opens_no_terminal_and_a_late_failure_keeps_the_folder() {
    let fake = Arc::new(Fake::default());
    fake.host.store(true, Ordering::SeqCst);
    fake.host_after.store(true, Ordering::SeqCst);
    let copied = Arc::new(Copied::default());
    let sessions = make(&fake, &copied, None);
    let view = sessions
        .leave("alpha", WORDS, true, Answer::new(true).as_ref(), &en())
        .unwrap();
    assert!(view.session.is_none() && view.session_error.is_some());
    assert!(
        !fake.calls().iter().any(|call| call.starts_with("terminal")),
        "{:?}",
        fake.calls()
    );

    let fake = Arc::new(Fake::default());
    fake.idea_after.store(true, Ordering::SeqCst);
    let sessions = make(&fake, &copied, None);
    let view = sessions
        .leave("alpha", WORDS, true, Answer::new(true).as_ref(), &en())
        .unwrap();
    assert_eq!(view.warning.as_deref(), Some("the status was refused"));
    assert_eq!(
        view.session.expect("its session").mode,
        SessionMode::Terminal
    );
}
