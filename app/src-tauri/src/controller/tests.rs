//! The host on a `Dry` engine, in state folders of the tests' own under `target/` (the store refuses the temporary
//! folder): an idle precheck at every round, and a clock that moves only when told, which the wait moves itself. An
//! hour of the controller's time passes in milliseconds, so a round that should not run would show in its log.

use std::path::Path;
use std::sync::atomic::AtomicUsize;

use regia_i18n::Language;
use regia_runtime::console::{Folders, ManualClock, Precheck, PrecheckRun, Sleep, WallTime};

use super::*;

/// The agents' settings, in the stand's configuration folder.
const AGENTS: &str = "agents.toml";

/// The resident's wait, on the test's clock: each slice moves the clock instead of the time.
struct ClockSleep {
    clock: ManualClock,
    stop: Arc<AtomicBool>,
}

impl Sleep for ClockSleep {
    fn sleep(&self, secs: f64) {
        if self.stop.load(Ordering::SeqCst) || !(secs.is_finite() && secs > 0.0) {
            return;
        }
        self.clock.advance(secs);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A precheck that finds nothing to do until `work` is set, and then a project with a task ready at every round.
struct Queue {
    work: Arc<AtomicBool>,
}

/// The project of [`Queue`], in the stand's folder.
const PROJECT: &str = "alpha";

impl Precheck for Queue {
    fn run(&self, projects: &[String], timeout_s: f64) -> PrecheckRun {
        if !self.work.load(Ordering::SeqCst) {
            return rt::IdlePrecheck.run(projects, timeout_s);
        }
        let p = |path: &str| {
            rt::format_word("precheck", path)
                .unwrap_or_else(|| panic!("the precheck's format has no {path}"))
        };
        let ready = |keys: [&str; 2]| {
            serde_json::json!({
                p(keys[0]): p("outcomes.new_activity.word"),
                p(keys[1]): p("outcomes.new_activity.reasons.ready"),
            })
        };
        let mut entry = ready(["project.outcome", "project.reason"]);
        entry[p("project.id")] = PROJECT.into();
        let mut line = ready(["line.keys.outcome", "line.keys.reason"]);
        line[p("line.keys.exit")] = 0.into();
        line[p("line.keys.payload")] = serde_json::json!({ p("payload.projects"): [entry] });
        PrecheckRun::from_output(Some(0), &line.to_string())
    }
}

/// The registry of [`Queue`]'s project.
struct OneFolder(PathBuf);

impl Folders for OneFolder {
    fn folders(&self) -> Result<std::collections::BTreeMap<String, Option<String>>, String> {
        let folder = self.0.display().to_string();
        Ok([(PROJECT.to_owned(), Some(folder))].into())
    }
}

/// The engine of these tests: `Dry`, a precheck with nothing to do until told otherwise, the test's clock, and the
/// agents' settings of the stand's own file, the defaults without one.
pub struct Stand {
    pub folder: PathBuf,
    pub clock: ManualClock,
    work: Arc<AtomicBool>,
}

impl Stand {
    pub fn new(name: &str) -> Stand {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-state")
            .join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("state")).unwrap();
        Stand {
            folder,
            clock: ManualClock::new(WallTime::now(), 1000.0, "rust/test"),
            work: Arc::default(),
        }
    }

    /// Writes `text` as the agents' settings, as the settings' screen or the owner's editor does.
    pub fn choose(&self, text: &str) {
        fs::create_dir_all(self.prefs()).unwrap();
        fs::write(self.prefs().join(AGENTS), text).unwrap();
    }

    /// The project has work from now on: the next round starts an agent on it. The service, the model and the effort
    /// the log says it started with, once it did, for at most five seconds of the test's time.
    pub fn first_launch(&self) -> Option<rt::LaunchSeen> {
        self.work.store(true, Ordering::SeqCst);
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            let launched = rt::rounds(&self.state(), 10_000)
                .into_iter()
                .find_map(|round| round.launched.into_iter().next());
            if launched.is_some() {
                return launched;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    pub fn state(&self) -> PathBuf {
        self.folder.join("state")
    }

    pub fn prefs(&self) -> PathBuf {
        self.folder.join("config")
    }

    pub fn host(self: &Arc<Self>) -> ControllerHost {
        ControllerHost::new(Arc::clone(self) as Arc<dyn Engine>, Some(self.prefs()))
    }

    pub fn rounds(&self) -> usize {
        rt::rounds(&self.state(), 10_000).len()
    }

    pub fn store(&self) -> rt::Store {
        rt::Store::at(self.state())
            .unwrap()
            .with_clock(self.clock.clone())
    }

    /// The controller's lock, taken by another controller of this machine.
    pub fn take_lock(&self) -> String {
        let holder = format!(
            "{}-424242-0badc0de",
            rt::format_word("controller", "reserved_project").unwrap()
        );
        assert!(rt::hold_controller_lock(&self.store(), &holder, true).unwrap());
        holder
    }

    pub fn release_lock(&self, holder: &str) {
        rt::hold_controller_lock(&self.store(), holder, false).unwrap();
    }
}

impl Engine for Stand {
    fn folder(&self) -> Result<PathBuf, String> {
        Ok(self.state())
    }

    fn spec(
        &self,
        folder: PathBuf,
        rounds: u64,
        stop: Arc<AtomicBool>,
        console: Arc<dyn Console>,
    ) -> ResidentSpec {
        let mut spec = ResidentSpec::new(folder, Wiring::Dry, Arc::clone(&stop), console);
        spec.rounds = rounds;
        spec.home = None;
        spec.precheck = Some(Arc::new(Queue {
            work: Arc::clone(&self.work),
        }));
        spec.folders = Some(Arc::new(OneFolder(self.folder.clone())));
        spec.clock = Some(self.clock.clone());
        spec.sleep = Some(Arc::new(ClockSleep {
            clock: self.clock.clone(),
            stop,
        }));
        spec
    }

    fn settings(&self) -> Result<AgentSettings, String> {
        AgentSettings::load(&self.prefs()).map_err(|error| error.to_string())
    }

    fn store(&self, folder: &Path) -> Result<rt::Store, String> {
        rt::Store::at(folder)
            .map(|store| store.with_clock(self.clock.clone()))
            .map_err(|error| error.to_string())
    }
}

/// The native confirmation, answered by the test: it keeps each question it was asked.
pub struct Answer {
    pub yes: AtomicBool,
    pub asked: Mutex<Vec<String>>,
    pub told: AtomicUsize,
}

impl Answer {
    pub fn new(yes: bool) -> Arc<Answer> {
        Arc::new(Answer {
            yes: AtomicBool::new(yes),
            asked: Mutex::default(),
            told: AtomicUsize::new(0),
        })
    }
}

impl Confirm for Answer {
    fn confirm(&self, _title: &str, text: &str) -> bool {
        self.asked.lock().unwrap().push(text.to_owned());
        self.yes.load(Ordering::SeqCst)
    }

    fn tell(&self, _title: &str, _text: &str) {
        self.told.fetch_add(1, Ordering::SeqCst);
    }
}

fn english() -> Catalog {
    Catalog::new(Language::En)
}

/// Until `rounds` rounds are in the log, for at most five seconds of the test's time.
fn wait_rounds(stand: &Stand, rounds: usize) -> usize {
    let deadline = Instant::now() + Duration::from_secs(5);
    while stand.rounds() < rounds && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    stand.rounds()
}

/// An hour of the controller's time, and a little of the test's, for a resident that should not exist to show.
fn an_hour_passes(stand: &Stand) {
    stand.clock.advance(3600.0);
    std::thread::sleep(Duration::from_millis(150));
}

fn consented(stand: &Stand) {
    let prefs = Prefs {
        desired: Desired::Off,
        consent: Some(Consent {
            at: "2026-12-16T10:00:00Z".into(),
            mode: mode(),
        }),
        close_told: false,
    };
    fs::create_dir_all(stand.prefs()).unwrap();
    fs::write(stand.prefs().join(FILE), toml::to_string(&prefs).unwrap()).unwrap();
}

/// #481 acceptance 1: a fresh install is off, and an hour later nothing ran and nothing holds the lock.
#[test]
fn a_fresh_install_is_off_and_launches_nothing_in_an_hour() {
    let stand = Arc::new(Stand::new("app-fresh"));
    let host = stand.host();
    let status = host.boot().unwrap();
    assert_eq!(
        (status.state, status.consent.clone(), status.desired),
        (State::Off, None, Desired::Off)
    );
    an_hour_passes(&stand);
    assert_eq!(stand.rounds(), 0, "no round");
    assert_eq!(rt::controller_holder(&stand.store()), None, "no lock");
    assert!(rt::steps(&stand.store()).unwrap().is_empty(), "no step");
    assert!(
        !host.keeps_running(),
        "closing the window quits an app whose controller is off"
    );
    assert!(host.journal().is_empty());
}

/// D1, V25 and V26: the first start shows the permission mode with its flags and asks for the consent; a no starts
/// nothing and keeps no consent; a yes keeps it with the mode, and the controller runs. Every start asks.
#[test]
fn the_first_start_asks_the_consent_and_a_no_starts_nothing() {
    let stand = Arc::new(Stand::new("app-consent"));
    let host = stand.host();
    let answer = Answer::new(false);
    let status = host.start(answer.as_ref(), &english()).unwrap();
    assert_eq!((status.state, status.consent.clone()), (State::Off, None));
    let question = answer.asked.lock().unwrap()[0].clone();
    for (_, flag) in WORKER_PERMISSIONS {
        assert!(
            question.contains(flag),
            "the question shows {flag}: {question}"
        );
    }
    assert!(question.contains(&english().message("console-permission-mode")));
    assert!(
        question.contains(&english().message("console-consent-first")),
        "the first time, the yes is the consent"
    );
    an_hour_passes(&stand);
    assert_eq!(stand.rounds(), 0, "a no starts nothing");
    assert_eq!(
        host.journal().last().map(|entry| entry.outcome),
        Some(Outcome::NotConfirmed)
    );
    assert!(
        !stand.prefs().join(FILE).exists() || read_prefs(Some(&stand.prefs())).consent.is_none()
    );

    answer.yes.store(true, Ordering::SeqCst);
    let status = host.start(answer.as_ref(), &english()).unwrap();
    assert_eq!(status.state, State::On);
    assert_eq!(
        status.consent.as_ref().map(|consent| consent.mode.clone()),
        Some(mode())
    );
    assert!(
        host.journal()
            .last()
            .is_some_and(|entry| entry.action == Action::Start
                && entry.outcome == Outcome::Done
                && entry.consent)
    );
    assert!(wait_rounds(&stand, 1) >= 1, "the controller runs");
    assert_eq!(read_prefs(Some(&stand.prefs())).desired, Desired::On);

    host.stop().unwrap();
    assert!(host.idle(Duration::from_secs(5)));
    assert_eq!(host.status().state, State::Off);
    assert_eq!(rt::controller_holder(&stand.store()), None, "released");
    let again = host.round(answer.as_ref(), &english()).unwrap();
    assert!(again.round || host.idle(Duration::from_secs(5)));
    let last = answer.asked.lock().unwrap().last().cloned().unwrap();
    assert!(
        !last.contains(&english().message("console-consent-first")),
        "the consent is asked once: {last}"
    );
    assert!(
        last.contains(WORKER_PERMISSIONS[0].1),
        "but every start shows the mode"
    );
}

/// #481 acceptance 6: while paused no round runs, an hour long; resume starts the next round, and under another
/// controller's lock it says so and starts nothing. The tray resumes without a question.
#[test]
fn pause_runs_no_round_and_resume_starts_one_under_the_lock_rule() {
    let stand = Arc::new(Stand::new("app-pause"));
    consented(&stand);
    let host = stand.host();
    let yes = Answer::new(true);
    assert_eq!(
        host.start(yes.as_ref(), &english()).unwrap().state,
        State::On
    );
    assert!(wait_rounds(&stand, 2) >= 2, "rounds run while on");
    let status = host.pause().unwrap();
    assert_eq!(status.state, State::Paused);
    assert!(
        host.idle(Duration::from_secs(5)),
        "the resident ends at its round's end"
    );
    assert_eq!(
        rt::controller_holder(&stand.store()),
        None,
        "the lock is released"
    );
    let paused = stand.rounds();
    an_hour_passes(&stand);
    an_hour_passes(&stand);
    assert_eq!(stand.rounds(), paused, "no round while paused");
    assert_eq!(host.status().state, State::Paused);

    assert_eq!(
        host.resume(Some(yes.as_ref()), &english()).unwrap().state,
        State::On
    );
    assert!(
        wait_rounds(&stand, paused + 1) > paused,
        "the next round starts"
    );
    host.pause().unwrap();
    assert!(host.idle(Duration::from_secs(5)));

    let holder = stand.take_lock();
    let before = stand.rounds();
    let status = host.resume(None, &english()).unwrap();
    assert_eq!(
        status.state,
        State::Blocked,
        "another controller holds the lock"
    );
    assert_eq!(status.ended, Some(Ended::Another(Some(holder.clone()))));
    assert!(
        host.journal()
            .last()
            .is_some_and(|entry| entry.outcome == Outcome::Blocked
                && entry.detail.as_deref() == Some(holder.as_str()))
    );
    assert_eq!(
        rt::controller_holder(&stand.store()).as_deref(),
        Some(holder.as_str()),
        "another's lock is left alone"
    );
    an_hour_passes(&stand);
    assert_eq!(
        stand.rounds(),
        before,
        "and starts nothing, not even once that lock expired: the app does not retry"
    );

    stand.release_lock(&holder);
    assert_eq!(
        host.resume(None, &english()).unwrap().state,
        State::On,
        "the tray's resume, once the lock is free"
    );
    assert_eq!(yes.asked.lock().unwrap().len(), 2, "the tray asked nothing");
    host.quit();
    assert_eq!(rt::controller_holder(&stand.store()), None);
}

/// #481 acceptance 8: off, closing the window closes it, and the app exits; on, it hides the window and the rounds go
/// on, since hiding tells the host nothing; paused, it hides it too; with no icon in the notification area it closes.
/// «Quit» then stops the resident and releases the lock.
#[test]
fn closing_the_window_leaves_a_running_controller_running() {
    let stand = Arc::new(Stand::new("app-close"));
    consented(&stand);
    let host = stand.host();
    assert!(
        !crate::hides_on_close("main", true, host.keeps_running()),
        "off: the window closes"
    );
    let yes = Answer::new(true);
    assert_eq!(
        host.start(yes.as_ref(), &english()).unwrap().state,
        State::On
    );
    assert!(wait_rounds(&stand, 1) >= 1);
    assert!(
        crate::hides_on_close("main", true, host.keeps_running()),
        "on: the window hides"
    );
    assert!(
        !crate::hides_on_close("main", false, host.keeps_running()),
        "with no icon the window closes"
    );
    assert!(
        !crate::hides_on_close("another", true, host.keeps_running()),
        "another window closes"
    );
    let hidden = stand.rounds();
    assert!(
        wait_rounds(&stand, hidden + 2) >= hidden + 2,
        "the rounds go on with the window hidden"
    );
    assert_eq!(host.status().state, State::On);
    host.pause().unwrap();
    assert!(
        crate::hides_on_close("main", true, host.keeps_running()),
        "paused: the window hides too"
    );
    host.resume(None, &english()).unwrap();
    host.quit();
    assert!(
        host.idle(Duration::from_secs(5)),
        "«Quit» stops the resident"
    );
    assert_eq!(
        rt::controller_holder(&stand.store()),
        None,
        "and the lock is released"
    );
}

/// #481 acceptance 2 and R07: one round is one tick under the lock, and another controller's lock stops a start
/// and a round before any of it.
#[test]
fn one_round_is_one_tick_and_another_holder_blocks_it() {
    let stand = Arc::new(Stand::new("app-round"));
    consented(&stand);
    let host = stand.host();
    let yes = Answer::new(true);
    host.round(yes.as_ref(), &english()).unwrap();
    assert!(host.idle(Duration::from_secs(5)));
    assert_eq!(stand.rounds(), 1, "one round");
    assert_eq!(
        host.status().state,
        State::Off,
        "a round does not turn the controller on"
    );
    assert_eq!(rt::controller_holder(&stand.store()), None);

    let holder = stand.take_lock();
    let status = host.round(yes.as_ref(), &english()).unwrap();
    assert_eq!(status.ended, Some(Ended::Another(Some(holder.clone()))));
    let status = host.start(yes.as_ref(), &english()).unwrap();
    assert_eq!(status.state, State::Blocked);
    an_hour_passes(&stand);
    assert_eq!(stand.rounds(), 1, "nothing ran under another's lock");
    let outcomes: Vec<Outcome> = host.journal().iter().map(|entry| entry.outcome).collect();
    assert_eq!(
        outcomes,
        [Outcome::Done, Outcome::Blocked, Outcome::Blocked]
    );
}

/// #481 acceptance 7: the app's start, at login as at any other time, never turns the controller on without a
/// consent to the current permission mode; with one, a controller left on starts again.
#[test]
fn the_app_s_start_needs_the_consent() {
    let stand = Arc::new(Stand::new("app-boot"));
    fs::create_dir_all(stand.prefs()).unwrap();
    let left_on = |consent: Option<Consent>| {
        let prefs = Prefs {
            desired: Desired::On,
            consent,
            close_told: true,
        };
        fs::write(stand.prefs().join(FILE), toml::to_string(&prefs).unwrap()).unwrap();
    };
    left_on(None);
    assert_eq!(stand.host().boot().unwrap().state, State::Off, "no consent");
    an_hour_passes(&stand);
    assert_eq!(stand.rounds(), 0);
    assert_eq!(
        read_prefs(Some(&stand.prefs())).desired,
        Desired::Off,
        "and it stays off"
    );

    left_on(Some(Consent {
        at: "2026-12-01T10:00:00Z".into(),
        mode: "claude --a-milder-mode".into(),
    }));
    assert_eq!(
        stand.host().boot().unwrap().state,
        State::Off,
        "a consent to another mode is none"
    );
    assert_eq!(stand.rounds(), 0);

    left_on(Some(Consent {
        at: "2026-12-01T10:00:00Z".into(),
        mode: mode(),
    }));
    let host = stand.host();
    assert_eq!(
        host.boot().unwrap().state,
        State::On,
        "consented, it starts again"
    );
    assert!(wait_rounds(&stand, 1) >= 1);
    host.quit();
}

/// #481 acceptance 8: closing the window keeps an app whose controller is on, and says so the first time only;
/// «Quit» stops the resident and releases the lock, and the owner's choice stays for the next start.
#[test]
fn quit_stops_the_resident_and_releases_the_lock() {
    let stand = Arc::new(Stand::new("app-quit"));
    consented(&stand);
    let host = stand.host();
    host.start(Answer::new(true).as_ref(), &english()).unwrap();
    assert!(
        host.keeps_running(),
        "closing the window keeps the controller"
    );
    assert!(host.first_close(), "the first close is explained");
    assert!(!host.first_close(), "once");
    assert!(read_prefs(Some(&stand.prefs())).close_told);
    assert!(wait_rounds(&stand, 1) >= 1);
    assert!(
        rt::controller_holder(&stand.store()).is_some(),
        "held while on"
    );
    host.quit();
    assert_eq!(
        rt::controller_holder(&stand.store()),
        None,
        "released at the exit"
    );
    assert!(host.idle(Duration::from_secs(1)));
    let after = stand.rounds();
    an_hour_passes(&stand);
    assert_eq!(stand.rounds(), after);
    assert_eq!(
        read_prefs(Some(&stand.prefs())).desired,
        Desired::On,
        "the next start finds it on"
    );
    assert_eq!(
        host.journal().last().map(|entry| entry.action),
        Some(Action::Quit)
    );
}

/// The journal keeps every action, in the order done, across a restart (#439/D14): never only the last state.
#[test]
fn the_journal_keeps_every_action_in_order() {
    let stand = Arc::new(Stand::new("app-journal"));
    consented(&stand);
    let host = stand.host();
    let yes = Answer::new(true);
    host.start(yes.as_ref(), &english()).unwrap();
    host.pause().unwrap();
    host.pause().unwrap();
    host.resume(Some(yes.as_ref()), &english()).unwrap();
    host.stop().unwrap();
    assert!(host.idle(Duration::from_secs(5)));
    let actions = |host: &ControllerHost| {
        host.journal()
            .iter()
            .map(|entry| (entry.action, entry.outcome))
            .collect::<Vec<_>>()
    };
    let expected = [
        (Action::Start, Outcome::Done),
        (Action::Pause, Outcome::Done),
        (Action::Pause, Outcome::NotNow),
        (Action::Resume, Outcome::Done),
        (Action::Stop, Outcome::Done),
    ];
    assert_eq!(actions(&host), expected);
    assert_eq!(
        actions(&stand.host()),
        expected,
        "read back after a restart"
    );
}
