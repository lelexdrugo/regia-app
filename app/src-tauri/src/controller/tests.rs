//! The host on a `Dry` engine, in state folders of the tests' own under `target/` (the store refuses the temporary
//! folder): an idle precheck at every round, and a clock that moves only when told, which the wait moves itself. An
//! hour of the controller's time passes in milliseconds, so a round that should not run would show in its log.

use std::path::Path;
use std::sync::atomic::AtomicUsize;
use std::sync::{Condvar, mpsc};

use regia_i18n::Language;
use regia_runtime::console::{Folders, ManualClock, Precheck, PrecheckRun, Sleep, WallTime};

use super::*;

/// The agents' settings, in the stand's configuration folder.
const AGENTS: &str = "agents.toml";

/// Seconds between two rounds of a stand. The resident renews its lock, a write the disk must confirm, after every half
/// minute of the wait: the format's quarter of an hour is thirty of them a round, which no test here looks at, and on a
/// slow disk two rounds took more than the five seconds a test gives them (#980).
const INTERVAL_S: f64 = 60.0;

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

/// Where every round of a stand passes, in its precheck: shut, the round stays there until the test opens it, as one
/// that takes minutes to start an agent.
#[derive(Default)]
struct Door {
    seen: Mutex<Seen>,
    moved: Condvar,
}

#[derive(Default)]
struct Seen {
    shut: bool,
    /// The rounds at the door now, and the most there were at once.
    held: usize,
    most: usize,
    /// The residents that came to a round.
    residents: usize,
}

impl Door {
    /// Longer than any test holds it, so a host that waits where it should not fails its test and hangs none.
    const AT_MOST: Duration = Duration::from_secs(10);

    fn pass(&self, first: bool) {
        let mut seen = self.seen.lock().unwrap();
        seen.held += 1;
        seen.most = seen.most.max(seen.held);
        seen.residents += usize::from(first);
        self.moved.notify_all();
        let (mut seen, _) = self
            .moved
            .wait_timeout_while(seen, Self::AT_MOST, |seen| seen.shut)
            .unwrap();
        seen.held -= 1;
    }

    /// Until one is at the door, for at most five seconds.
    fn wait_for_one(&self) {
        let seen = self.seen.lock().unwrap();
        let (seen, late) = self
            .moved
            .wait_timeout_while(seen, Duration::from_secs(5), |seen| seen.held == 0)
            .unwrap();
        drop(seen);
        assert!(!late.timed_out(), "none came to the door");
    }
}

/// A round held at the door, until this is dropped or opened: a test that fails lets it go too.
pub struct Held(Arc<Door>);

impl Held {
    fn shut(door: &Arc<Door>) -> Held {
        door.seen.lock().unwrap().shut = true;
        Held(Arc::clone(door))
    }

    pub fn open(self) {}
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Ok(mut seen) = self.0.seen.lock() {
            seen.shut = false;
        }
        self.0.moved.notify_all();
    }
}

/// A precheck that finds nothing to do until `work` is set, and then a project with a task ready at every round.
struct Queue {
    work: Arc<AtomicBool>,
    door: Arc<Door>,
    /// Its resident has not come to a round yet.
    new: AtomicBool,
}

/// The project of [`Queue`], in the stand's folder.
const PROJECT: &str = "alpha";

impl Precheck for Queue {
    fn run(&self, projects: &[String], timeout_s: f64) -> PrecheckRun {
        self.door.pass(self.new.swap(false, Ordering::SeqCst));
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
    door: Arc<Door>,
    /// Where a start passes when it opens the state.
    opening: Arc<Door>,
    /// Another controller takes the lock of the next resident once the host has found it free (#961).
    beaten: AtomicBool,
    /// The host waits a moment for a state another program holds, instead of three seconds.
    hasty: AtomicBool,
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
            door: Arc::default(),
            opening: Arc::default(),
            beaten: AtomicBool::new(false),
            hasty: AtomicBool::new(false),
        }
    }

    /// Shuts the door, and waits until a round is held at it.
    pub fn hold_a_round(&self) -> Held {
        let held = Held::shut(&self.door);
        self.door.wait_for_one();
        held
    }

    /// The residents that came to a round so far: at once when there are `wanted`, within five seconds otherwise.
    pub fn residents(&self, wanted: usize) -> usize {
        let seen = self.door.seen.lock().unwrap();
        let few = |seen: &mut Seen| seen.residents < wanted;
        let (seen, _) = self
            .door
            .moved
            .wait_timeout_while(seen, Duration::from_secs(5), few)
            .unwrap();
        seen.residents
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

    /// Who holds the controller's lock: asked again while the state does not say, for at most five seconds.
    pub fn holder(&self) -> Option<String> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match rt::controller_holder(&self.store()) {
                rt::ControllerHolder::Held(holder) => {
                    return Some(holder.expect("a controller's lock names its holder"));
                }
                rt::ControllerHolder::Free => return None,
                rt::ControllerHolder::Unknown => {
                    assert!(Instant::now() < deadline, "the state never says");
                }
            }
        }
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
        if self.beaten.swap(false, Ordering::SeqCst) {
            self.take_lock();
        }
        let mut spec = ResidentSpec::new(folder, Wiring::Dry, Arc::clone(&stop), console);
        spec.rounds = rounds;
        spec.interval_s = Some(INTERVAL_S);
        spec.home = None;
        spec.precheck = Some(Arc::new(Queue {
            work: Arc::clone(&self.work),
            door: Arc::clone(&self.door),
            new: AtomicBool::new(true),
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
        self.opening.pass(false);
        let store = rt::Store::at(folder)
            .map(|store| store.with_clock(self.clock.clone()))
            .map_err(|error| error.to_string())?;
        Ok(if self.hasty.load(Ordering::SeqCst) {
            store.with_busy_wait(Duration::from_millis(5))
        } else {
            store
        })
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

/// `host`, whose «Quit» waits at most `limit` for a round.
pub fn quitting_within(mut host: ControllerHost, limit: Duration) -> ControllerHost {
    Arc::get_mut(&mut host.shared).unwrap().quit_wait = limit;
    host
}

fn english() -> Catalog {
    Catalog::new(Language::En)
}

/// The journal's actions, with how each ended.
pub fn actions(host: &ControllerHost) -> Vec<(Action, Outcome)> {
    host.journal()
        .iter()
        .map(|entry| match (&entry.action, &entry.outcome) {
            (Word::Known(action), Word::Known(outcome)) => (*action, *outcome),
            _ => panic!("not this version's: {entry:?}"),
        })
        .collect()
}

/// Until it is known how every start so far ended, for at most five seconds.
fn settled(host: &ControllerHost) {
    let unknown = |inner: &mut Inner| inner.on_its_way().is_some();
    let shared = &host.shared;
    let (inner, late) = shared
        .changed
        .wait_timeout_while(shared.lock(), Duration::from_secs(5), unknown)
        .unwrap();
    drop(inner);
    assert!(!late.timed_out(), "a start that never ends");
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
    assert_eq!(stand.holder(), None, "no lock");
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
    assert_eq!(actions(&host), [(Action::Start, Outcome::NotConfirmed)]);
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
    assert!(wait_rounds(&stand, 1) >= 1, "the controller runs");
    assert_eq!(actions(&host)[1..], [(Action::Start, Outcome::Done)]);
    assert!(host.journal()[1].consent);
    assert_eq!(read_prefs(Some(&stand.prefs())).desired, Desired::On);

    host.stop().unwrap();
    assert!(host.idle(Duration::from_secs(5)));
    assert_eq!(host.status().state, State::Off);
    assert_eq!(stand.holder(), None, "released");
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
    assert_eq!(stand.holder(), None, "the lock is released");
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
    assert_eq!(
        actions(&host).last(),
        Some(&(Action::Resume, Outcome::Blocked))
    );
    let detail = host.journal().pop().and_then(|entry| entry.detail);
    assert_eq!(detail.as_deref(), Some(holder.as_str()));
    assert_eq!(
        stand.holder().as_deref(),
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
    assert_eq!(stand.holder(), None);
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
    assert_eq!(stand.holder(), None, "and the lock is released");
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
    assert_eq!(stand.holder(), None);

    let holder = stand.take_lock();
    let status = host.round(yes.as_ref(), &english()).unwrap();
    assert_eq!(status.ended, Some(Ended::Another(Some(holder.clone()))));
    let status = host.start(yes.as_ref(), &english()).unwrap();
    assert_eq!(status.state, State::Blocked);
    an_hour_passes(&stand);
    assert_eq!(stand.rounds(), 1, "nothing ran under another's lock");
    let outcomes: Vec<Outcome> = actions(&host).iter().map(|entry| entry.1).collect();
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
    assert!(stand.holder().is_some(), "held while on");
    host.quit();
    assert_eq!(stand.holder(), None, "released at the exit");
    assert!(host.idle(Duration::from_secs(1)));
    let after = stand.rounds();
    an_hour_passes(&stand);
    assert_eq!(stand.rounds(), after);
    assert_eq!(
        read_prefs(Some(&stand.prefs())).desired,
        Desired::On,
        "the next start finds it on"
    );
    assert_eq!(actions(&host).last(), Some(&(Action::Quit, Outcome::Done)));
}

/// The journal keeps every action, in the order done, across a restart (#439/D14): never only the last state.
#[test]
fn the_journal_keeps_every_action_in_order() {
    let stand = Arc::new(Stand::new("app-journal"));
    consented(&stand);
    let host = stand.host();
    let yes = Answer::new(true);
    host.start(yes.as_ref(), &english()).unwrap();
    settled(&host);
    host.pause().unwrap();
    host.pause().unwrap();
    assert!(host.idle(Duration::from_secs(5)));
    host.resume(Some(yes.as_ref()), &english()).unwrap();
    settled(&host);
    host.stop().unwrap();
    assert!(host.idle(Duration::from_secs(5)));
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

/// What `call` answers, when it does within `limit`: it runs on a thread of its own, so a call that waits fails its test
/// instead of hanging it.
fn within<T: Send + 'static>(
    limit: Duration,
    host: &Arc<ControllerHost>,
    call: impl FnOnce(&ControllerHost) -> T + Send + 'static,
) -> T {
    let (sent, received) = mpsc::channel();
    let host = Arc::clone(host);
    std::thread::spawn(move || {
        let _ = sent.send(call(&host));
    });
    received
        .recv_timeout(limit)
        .unwrap_or_else(|_| panic!("no answer within {limit:?}"))
}

/// Within a second, as a person expects of a button and the main thread needs of a read (#958).
fn soon<T: Send + 'static>(
    host: &Arc<ControllerHost>,
    call: impl FnOnce(&ControllerHost) -> T + Send + 'static,
) -> T {
    within(Duration::from_secs(1), host, call)
}

fn turn_on(host: &ControllerHost) -> Result<Status, String> {
    host.start(Answer::new(true).as_ref(), &english())
}

/// A host whose controller was turned on, came to a round that is held, and was stopped: the round is still finishing.
fn finishing(stand: &Arc<Stand>) -> (Arc<ControllerHost>, Held) {
    consented(stand);
    let host = Arc::new(stand.host());
    turn_on(&host).unwrap();
    let held = stand.hold_a_round();
    assert!(
        host.stop().unwrap().stopping,
        "the round is still finishing"
    );
    (host, held)
}

const FIRST: &str = "principal = \"claude\"\n";
const SECOND: &str = "principal = \"codex\"\n";

/// #958 acceptance 1: turned on again while the round from before a stop is held, the controller waits for it, and
/// everything answers within a second, the start itself and what the main thread asks included. Once the round ends one
/// resident starts, on the settings of that moment.
#[test]
fn a_start_waits_for_the_round_under_way_while_everything_answers() {
    let stand = Arc::new(Stand::new("app-wait"));
    stand.choose(FIRST);
    let (host, held) = finishing(&stand);
    let started = soon(&host, turn_on).unwrap();
    assert_eq!(
        (started.state, started.stopping, started.waiting),
        (State::On, true, Some(Waiting::Controller)),
        "on again, once the round under way ends"
    );
    assert_eq!(soon(&host, ControllerHost::status), started);
    assert!(soon(&host, ControllerHost::keeps_running));
    assert!(soon(&host, ControllerHost::first_close));
    let journal = soon(&host, actions);
    let done = [Action::Start, Action::Stop].map(|action| (action, Outcome::Done));
    assert_eq!(journal, done, "how the start ended is not known yet");
    stand.choose(SECOND);
    assert_eq!(stand.residents(1), 1, "no other resident meanwhile");

    held.open();
    assert_eq!(
        stand.residents(2),
        2,
        "the round ended, the next resident is at work"
    );
    let status = host.status();
    assert_eq!(
        (status.state, status.stopping, status.waiting),
        (State::On, false, None)
    );
    assert_eq!(
        status.agent.map(|agent| agent.service).as_deref(),
        Some("codex"),
        "on the settings of when it was made, not of when it was asked for"
    );
    assert_eq!(actions(&host)[2..], [(Action::Start, Outcome::Done)]);
    host.stop().unwrap();
    assert!(host.idle(Duration::from_secs(5)));
    assert_eq!(stand.residents(2), 2, "one start, one resident");
    assert_eq!(stand.door.seen.lock().unwrap().most, 1, "one at a time");
    assert_eq!(stand.holder(), None);
}

/// #958: a stop or a pause while a start waits answers within a second and calls it off. Nothing starts by itself at the
/// round's end, the journal has the start once, as called off (#961), and the next start is as any other.
#[test]
fn a_stop_or_a_pause_calls_off_the_start_that_waits() {
    type Act = fn(&ControllerHost) -> Result<Status, String>;
    let acts: [(&str, Act, Action, State, Desired); 2] = [
        (
            "stop",
            ControllerHost::stop,
            Action::Stop,
            State::Off,
            Desired::Off,
        ),
        (
            "pause",
            ControllerHost::pause,
            Action::Pause,
            State::Paused,
            Desired::Paused,
        ),
    ];
    for (name, act, action, state, desired) in acts {
        let stand = Arc::new(Stand::new(&format!("app-called-off-{name}")));
        let (host, held) = finishing(&stand);
        soon(&host, turn_on).unwrap();
        let status = soon(&host, act).unwrap();
        assert_eq!(
            (status.state, status.stopping, status.waiting),
            (state, true, None),
            "{name}: only the round under way is left"
        );
        held.open();
        assert!(host.idle(Duration::from_secs(5)), "{name}");
        assert_eq!(stand.residents(1), 1, "{name}: nothing started by itself");
        assert_eq!(host.status().state, state, "{name}");
        assert_eq!(read_prefs(Some(&stand.prefs())).desired, desired, "{name}");
        assert_eq!(stand.holder(), None, "{name}");
        assert_eq!(
            actions(&host)[2..],
            [(Action::Start, Outcome::Cancelled), (action, Outcome::Done)],
            "{name}: each action once, the start first"
        );
        assert_eq!(turn_on(&host).unwrap().state, State::On, "{name}: on again");
        assert_eq!(stand.residents(2), 2, "{name}");
        host.stop().unwrap();
        assert!(host.idle(Duration::from_secs(5)), "{name}");
        assert_eq!(stand.residents(2), 2, "{name}: and no start left over");
    }
}

/// #958, #960: a round asked for meanwhile waits too, with the controller off or paused. A pause, the console's button that
/// calls off the round alone, leaves the controller as it was, and the journal has that, not a pause (#961); a stop leaves it
/// off. The round under way ends, and no other follows by itself.
#[test]
fn a_round_that_waits_is_called_off_too() {
    type Act = fn(&ControllerHost) -> Result<Status, String>;
    const PAUSE: (Act, Action) = (ControllerHost::pause, Action::Pause);
    const STOP: (Act, Action) = (ControllerHost::stop, Action::Stop);
    const OFF: (State, Desired) = (State::Off, Desired::Off);
    const PAUSED: (State, Desired) = (State::Paused, Desired::Paused);
    // How the controller was left, how the round is called off, and what the controller is then.
    let cases = [
        ("off-pause", STOP, OFF, PAUSE, OFF),
        ("off-stop", STOP, OFF, STOP, OFF),
        ("paused-pause", PAUSE, PAUSED, PAUSE, PAUSED),
        ("paused-stop", PAUSE, PAUSED, STOP, OFF),
    ];
    for (name, (leave, left), (mut state, _), (call_off, by), after) in cases {
        let stand = Arc::new(Stand::new(&format!("app-round-waits-{name}")));
        consented(&stand);
        let host = Arc::new(stand.host());
        turn_on(&host).unwrap();
        let held = stand.hold_a_round();
        leave(&host).unwrap();
        // Twice: once called off, a round can be asked for again.
        for _ in 0..2 {
            let ask = |host: &ControllerHost| host.round(Answer::new(true).as_ref(), &english());
            let status = soon(&host, ask).unwrap();
            assert_eq!(
                (status.state, status.round, status.waiting),
                (state, false, Some(Waiting::Round)),
                "{name}"
            );
            let status = soon(&host, call_off).unwrap();
            state = after.0;
            assert_eq!(
                (status.state, status.desired, status.waiting),
                (state, after.1, None),
                "{name}"
            );
            assert!(status.stopping, "{name}: only the round under way is left");
        }
        held.open();
        assert!(host.idle(Duration::from_secs(5)), "{name}");
        let rounds = stand.rounds();
        an_hour_passes(&stand);
        assert_eq!(
            (stand.residents(1), stand.rounds()),
            (1, rounds),
            "{name}: nothing started by itself"
        );
        assert_eq!(host.status().state, state, "{name}");
        assert_eq!(read_prefs(Some(&stand.prefs())).desired, after.1, "{name}");
        let by = match by {
            Action::Pause => Action::CancelRound,
            by => by,
        };
        let called_off = [(Action::Round, Outcome::Cancelled), (by, Outcome::Done)];
        assert_eq!(actions(&host)[1], (left, Outcome::Done), "{name}");
        assert_eq!(actions(&host)[2..], called_off.repeat(2), "{name}");
    }
}

/// Whether `question` is true of a start that `waits` for the round under way, or of one that does not. The first is never
/// said to be `now` and no more, and it is said when it comes; the second is said to be `now`.
fn says_when(question: &str, waits: bool, now: &str, after: &str) -> bool {
    let mut at_once = question.split(['.', '?']).filter(|sentence| {
        sentence
            .split(|letter: char| !letter.is_alphabetic())
            .any(|word| word == now)
    });
    if waits {
        question.contains(after) && at_once.all(|sentence| sentence.contains(after))
    } else {
        at_once.next().is_some()
    }
}

/// #960: what the native question of a resume and of a round says of when the run starts is what a yes does, with the last
/// round still finishing and with none, in both languages.
#[test]
fn the_question_says_when_the_run_starts() {
    type Ask = fn(&ControllerHost, &dyn Confirm, &Catalog) -> Result<Status, String>;
    let asks: [(&str, Ask); 2] = [
        ("resume", |host, confirm, words| {
            host.resume(Some(confirm), words)
        }),
        ("round", ControllerHost::round),
    ];
    let languages = [
        (Language::En, "now", "as soon as"),
        (Language::It, "adesso", "appena"),
    ];
    let mut wrong = Vec::new();
    for (name, ask) in asks {
        for finishing in [true, false] {
            for (language, now, after) in languages {
                let stand = Arc::new(Stand::new("app-true-question"));
                consented(&stand);
                let host = Arc::new(stand.host());
                turn_on(&host).unwrap();
                let held = stand.hold_a_round();
                host.pause().unwrap();
                let held = finishing.then_some(held);
                assert!(finishing || host.idle(Duration::from_secs(5)));
                let yes = Answer::new(true);
                let asked = Arc::clone(&yes);
                let status = soon(&host, move |host| {
                    ask(host, asked.as_ref(), &Catalog::new(language))
                })
                .unwrap();
                let waits = status.waiting.is_some();
                assert_eq!(waits, finishing, "{name}: a start waits only for a round");
                let question = yes.asked.lock().unwrap().remove(0);
                if !says_when(&question, waits, now, after) {
                    wrong.push(format!("{name}, waits: {waits}, {language:?}: {question}"));
                }
                drop(held);
                host.stop().unwrap();
                assert!(host.idle(Duration::from_secs(5)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// #958: «Quit» with a start waiting calls it off and keeps to its limit, though the app calls it twice, from the icon's
/// menu and at its end; after it nothing starts, not even by a gesture. The owner's choice stays for the next start.
#[test]
fn quit_keeps_to_its_limit_with_a_start_waiting() {
    assert_eq!(QUIT_WAIT, Duration::from_secs(15));
    let stand = Arc::new(Stand::new("app-quit-waits"));
    consented(&stand);
    let host = stand.host();
    assert_eq!(host.shared.quit_wait, QUIT_WAIT);
    let limit = Duration::from_secs(1);
    let host = Arc::new(quitting_within(host, limit));
    turn_on(&host).unwrap();
    let held = stand.hold_a_round();
    host.stop().unwrap();
    soon(&host, turn_on).unwrap();

    let before = Instant::now();
    within(Duration::from_millis(1900), &host, |host| {
        host.quit();
        host.quit();
    });
    assert!(before.elapsed() >= limit, "it gave the round its time");
    let status = soon(&host, turn_on).unwrap();
    assert_eq!((status.waiting, status.desired), (None, Desired::On));
    held.open();
    assert!(host.idle(Duration::from_secs(5)));
    assert_eq!(stand.residents(1), 1, "nothing starts after «Quit»");
    assert_eq!(
        actions(&host)[2..],
        [
            (Action::Start, Outcome::Cancelled),
            (Action::Quit, Outcome::Done),
            (Action::Start, Outcome::NotNow),
        ]
    );
    assert_eq!(read_prefs(Some(&stand.prefs())).desired, Desired::On);
}

/// #958: while a start waits, any other is not possible, asks nothing, and leaves one resident to come.
#[test]
fn a_second_start_does_not_wait_beside_the_first() {
    let stand = Arc::new(Stand::new("app-twice"));
    let (host, held) = finishing(&stand);
    let yes = Answer::new(true);
    let asked = Arc::clone(&yes);
    soon(&host, move |host| host.start(asked.as_ref(), &english())).unwrap();
    for again in 0..3 {
        let asked = Arc::clone(&yes);
        let status = soon(&host, move |host| match again {
            0 => host.start(asked.as_ref(), &english()),
            1 => host.resume(Some(asked.as_ref()), &english()),
            _ => host.round(asked.as_ref(), &english()),
        });
        assert_eq!(status.unwrap().waiting, Some(Waiting::Controller));
    }
    assert_eq!(yes.asked.lock().unwrap().len(), 1, "one question");
    held.open();
    assert_eq!(stand.residents(2), 2);
    host.stop().unwrap();
    assert!(host.idle(Duration::from_secs(5)));
    assert_eq!(stand.residents(2), 2, "one resident for four starts");
    let journal = actions(&host);
    assert_eq!(
        journal[2..5],
        [Action::Start, Action::Resume, Action::Round].map(|action| (action, Outcome::NotNow))
    );
    assert_eq!(journal[5], (Action::Start, Outcome::Done));
}

/// #958: every way a controller starts has the same rule, the icon's own, which asks nothing, and the app's start
/// included.
#[test]
fn every_way_to_start_waits_for_the_round_under_way() {
    type Way = fn(&ControllerHost) -> Result<Status, String>;
    let ways: [(&str, Way, Action); 5] = [
        ("start", turn_on, Action::Start),
        (
            "resume",
            |host| host.resume(Some(Answer::new(true).as_ref()), &english()),
            Action::Resume,
        ),
        ("icon", |host| host.resume(None, &english()), Action::Resume),
        (
            "round",
            |host| host.round(Answer::new(true).as_ref(), &english()),
            Action::Round,
        ),
        (
            "boot",
            |host| {
                host.shared.lock().prefs.desired = Desired::On;
                host.boot()
            },
            Action::Start,
        ),
    ];
    for (name, way, action) in ways {
        let stand = Arc::new(Stand::new(&format!("app-way-{name}")));
        consented(&stand);
        let host = Arc::new(stand.host());
        turn_on(&host).unwrap();
        let held = stand.hold_a_round();
        host.pause().unwrap();
        let status = soon(&host, way).unwrap();
        let (state, waiting) = match action {
            Action::Round => (State::Paused, Waiting::Round),
            _ => (State::On, Waiting::Controller),
        };
        assert_eq!(
            (status.state, status.waiting),
            (state, Some(waiting)),
            "{name}"
        );
        held.open();
        assert_eq!(stand.residents(2), 2, "{name}: its turn came");
        host.stop().unwrap();
        assert!(host.idle(Duration::from_secs(5)), "{name}");
        assert_eq!(
            (stand.residents(2), stand.door.seen.lock().unwrap().most),
            (2, 1),
            "{name}: one more, never two at once"
        );
        assert_eq!(actions(&host)[2], (action, Outcome::Done), "{name}");
    }
}

/// #958: another controller that takes the lock during the wait, once the held round let it expire, blocks the start as
/// it blocks any other: the holder is named, its lock is left alone, and nothing runs here.
#[test]
fn another_controller_during_the_wait_blocks_the_start() {
    let stand = Arc::new(Stand::new("app-wait-lock"));
    let (host, held) = finishing(&stand);
    soon(&host, turn_on).unwrap();
    stand.clock.advance(700.0);
    let holder = stand.take_lock();
    held.open();
    assert!(host.idle(Duration::from_secs(5)));
    let status = host.status();
    assert_eq!(
        (status.state, status.waiting, status.ended),
        (
            State::Blocked,
            None,
            Some(Ended::Another(Some(holder.clone())))
        )
    );
    assert_eq!(stand.residents(1), 1);
    let last = host.journal().pop().unwrap();
    assert_eq!(
        actions(&host).last(),
        Some(&(Action::Start, Outcome::Blocked))
    );
    assert_eq!(last.detail.as_deref(), Some(holder.as_str()));
    let holds = stand.holder();
    assert_eq!(holds.as_deref(), Some(holder.as_str()), "left alone");
}

/// #958: a start that fails once its turn comes has no command left to answer: the state and the journal say why, as
/// they do for one that fails at once.
#[test]
fn a_start_that_fails_after_the_wait_says_why() {
    let stand = Arc::new(Stand::new("app-wait-fails"));
    let (host, held) = finishing(&stand);
    soon(&host, turn_on).unwrap();
    stand.choose("principal = 3\n");
    held.open();
    assert!(host.idle(Duration::from_secs(5)));
    let fails = |status: &Status| {
        let last = host.journal().pop().unwrap();
        assert_eq!(
            actions(&host).last(),
            Some(&(Action::Start, Outcome::Failed))
        );
        assert_eq!((status.state, status.waiting), (State::Failed, None));
        assert_eq!(status.ended, last.detail.map(Ended::Failed));
    };
    fails(&host.status());
    fails(&turn_on(&host).unwrap());
    assert_eq!(stand.residents(1), 1);
    stand.choose(FIRST);
    assert_eq!(
        turn_on(&host).unwrap().state,
        State::On,
        "read again at each start"
    );
    host.quit();
}

/// A question that stays open until the test answers it.
struct Open {
    asked: Mutex<mpsc::Sender<()>>,
    answer: Mutex<mpsc::Receiver<bool>>,
}

impl Confirm for Open {
    fn confirm(&self, _title: &str, _text: &str) -> bool {
        self.asked.lock().unwrap().send(()).unwrap();
        let answer = self.answer.lock().unwrap();
        answer.recv_timeout(Door::AT_MOST).unwrap_or(false)
    }

    fn tell(&self, _title: &str, _text: &str) {}
}

/// A start of `host`'s whose question is open: what answers it, and what the start gives then.
fn asking(
    host: &Arc<ControllerHost>,
) -> (mpsc::Sender<bool>, mpsc::Receiver<Result<Status, String>>) {
    let (asked, opened) = mpsc::channel();
    let (answer, answers) = mpsc::channel();
    let (sent, received) = mpsc::channel();
    let question = Open {
        asked: Mutex::new(asked),
        answer: Mutex::new(answers),
    };
    let host = Arc::clone(host);
    std::thread::spawn(move || {
        let _ = sent.send(host.start(&question, &english()));
    });
    opened
        .recv_timeout(Duration::from_secs(5))
        .expect("the question is asked");
    (answer, received)
}

/// #958 acceptance 2: with the native question open the host answers. The main thread shows the dialog, and may be
/// asking for the status when the dialog's turn comes: here too the answer comes only after the status. A second start
/// meanwhile asks nothing.
#[test]
fn the_host_answers_while_its_question_is_open() {
    let stand = Arc::new(Stand::new("app-question"));
    let host = Arc::new(stand.host());
    let (answer, started) = asking(&host);
    let status = soon(&host, ControllerHost::status);
    assert_eq!((status.state, status.waiting), (State::Off, None));
    assert!(!soon(&host, ControllerHost::keeps_running));
    let second = Answer::new(true);
    let asked = Arc::clone(&second);
    soon(&host, move |host| host.start(asked.as_ref(), &english())).unwrap();
    assert!(
        second.asked.lock().unwrap().is_empty(),
        "one question at a time"
    );
    answer.send(true).unwrap();
    let status = started
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    assert_eq!(status.state, State::On);
    settled(&host);
    assert_eq!(
        actions(&host),
        [
            (Action::Start, Outcome::NotNow),
            (Action::Start, Outcome::Done)
        ]
    );
    assert_eq!(stand.residents(1), 1);
    host.stop().unwrap();
    assert!(host.idle(Duration::from_secs(5)));
}

/// #958: a stop or a quit while the question is open calls the start off, and the journal says so then: the answer may
/// never come, and a yes after that starts nothing, gives no consent and adds no line.
#[test]
fn a_yes_after_a_stop_or_a_quit_starts_nothing() {
    for (name, action) in [("stop", Action::Stop), ("quit", Action::Quit)] {
        let stand = Arc::new(Stand::new(&format!("app-late-yes-{name}")));
        let host = Arc::new(stand.host());
        let (answer, started) = asking(&host);
        match action {
            Action::Stop => drop(soon(&host, ControllerHost::stop).unwrap()),
            _ => soon(&host, ControllerHost::quit),
        }
        let written = [(Action::Start, Outcome::Cancelled), (action, Outcome::Done)];
        assert_eq!(actions(&host), written, "{name}: before any answer");
        answer.send(true).unwrap();
        let status = started
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        assert_eq!(
            (status.state, status.desired, status.consent),
            (State::Off, Desired::Off, None),
            "{name}"
        );
        assert_eq!(actions(&host), written, "{name}: once");
        assert!(host.idle(Duration::from_secs(5)), "{name}");
        assert_eq!(stand.residents(0), 0, "{name}");
    }
}

/// #958: a start reads the state and the settings with nothing held, since another program can keep the state busy for
/// seconds: meanwhile the host answers, the console names no agent as chosen since, and a stop still calls the start off.
#[test]
fn a_start_is_called_off_while_it_is_made() {
    let stand = Arc::new(Stand::new("app-making"));
    consented(&stand);
    let host = Arc::new(stand.host());
    let opening = Held::shut(&stand.opening);
    let (sent, started) = mpsc::channel();
    let starting = Arc::clone(&host);
    std::thread::spawn(move || {
        let _ = sent.send(turn_on(&starting));
    });
    stand.opening.wait_for_one();
    let status = soon(&host, ControllerHost::status);
    assert_eq!(
        (status.state, status.waiting, &status.agent),
        (State::On, None, &None),
        "on from the yes, and no round to wait for"
    );
    assert_eq!(crate::console::status_view(&host, &status).next_agent, None);
    assert_eq!(soon(&host, ControllerHost::stop).unwrap().state, State::Off);
    opening.open();
    let status = started
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    assert_eq!(status.state, State::Off);
    assert_eq!(
        actions(&host),
        [
            (Action::Start, Outcome::Cancelled),
            (Action::Stop, Outcome::Done)
        ]
    );
    assert!(host.idle(Duration::from_secs(5)));
    assert_eq!(stand.residents(0), 0);
}

/// #958: a resident looks at its flag only after a round, so one asked to stop before its thread began runs none.
#[test]
fn a_resident_stopped_before_it_begins_runs_no_round() {
    let host = Arc::new(Stand::new("app-stopped-first")).host();
    let (told, hears) = mpsc::channel();
    host.on_change(move || {
        let _ = told.send(());
    });
    let ran = Arc::new(AtomicBool::new(false));
    let runs = Arc::clone(&ran);
    let made = Made {
        agent: rt::step_agent(host.settings().unwrap()).unwrap(),
        stop: Arc::new(AtomicBool::new(true)),
        run: Box::new(move |_| {
            runs.store(true, Ordering::SeqCst);
            Exit::Done
        }),
    };
    let start = host.shared.lock().book(Action::Start, 0);
    assert!(host.shared.put_to_work(made, start).is_ok());
    assert_eq!(hears.recv_timeout(Duration::from_secs(5)), Ok(()));
    assert!(!ran.load(Ordering::SeqCst));
}

/// The ways a person's start comes, each asking the question or not, and the state it leaves blocked.
type Way = fn(&ControllerHost) -> Result<Status, String>;

/// #961: another controller can take the lock between the host's look at it and the resident's own try. The journal then has
/// the start as blocked, with the holder, as the state says it, and never as done: whichever way it came, at once or after
/// the round under way.
#[test]
fn a_start_beaten_to_the_lock_is_not_written_as_done() {
    let ways: [(&str, Way, Action); 5] = [
        ("start", turn_on, Action::Start),
        (
            "resume",
            |host| host.resume(Some(Answer::new(true).as_ref()), &english()),
            Action::Resume,
        ),
        ("icon", |host| host.resume(None, &english()), Action::Resume),
        (
            "round",
            |host| host.round(Answer::new(true).as_ref(), &english()),
            Action::Round,
        ),
        (
            "boot",
            |host| {
                host.shared.lock().prefs.desired = Desired::On;
                host.boot()
            },
            Action::Start,
        ),
    ];
    for (name, way, action) in ways {
        for waits in [false, true] {
            let name = format!("{name}, waits: {waits}");
            let stand = Arc::new(Stand::new("app-beaten"));
            consented(&stand);
            let host = Arc::new(stand.host());
            turn_on(&host).unwrap();
            let held = stand.hold_a_round();
            host.pause().unwrap();
            let held = waits.then_some(held);
            assert!(waits || host.idle(Duration::from_secs(5)));
            stand.beaten.store(true, Ordering::SeqCst);
            way(&host).unwrap();
            drop(held);
            assert!(host.idle(Duration::from_secs(5)), "{name}");
            let holder = stand.holder();
            assert!(holder.is_some(), "{name}: the other one has the lock");
            // What happened: nothing ran here, and the state says who was at work.
            assert_eq!(stand.residents(1), 1, "{name}");
            let status = host.status();
            assert_eq!(status.ended, Some(Ended::Another(holder.clone())), "{name}");
            let state = match action {
                Action::Round => State::Paused,
                _ => State::Blocked,
            };
            assert_eq!(status.state, state, "{name}");
            // What the journal says of it.
            assert_eq!(actions(&host)[2..], [(action, Outcome::Blocked)], "{name}");
            assert_eq!(host.journal()[2].detail, holder, "{name}");
        }
    }
}

/// #980: a state another program holds does not say that another controller is at work, so it refuses no start: the resident
/// is made, and asks for the lock itself. A lock that can be read in it refuses one, as it does on a free state.
#[test]
fn a_busy_state_refuses_a_start_only_with_another_s_lock_in_it() {
    let stand = Arc::new(Stand::new("app-busy"));
    stand.hasty.store(true, Ordering::SeqCst);
    let host = stand.host();
    let made = || host.shared.resident(1).map(|_| ());
    rt::hold_state(&stand.store(), || assert_eq!(made(), Ok(()))).unwrap();
    let holder = stand.take_lock();
    let another = Err(Ended::Another(Some(holder)));
    rt::hold_state(&stand.store(), || assert_eq!(made(), another)).unwrap();
}

/// #961: until a resident holds the lock nobody knows how its start ends, and the journal says nothing of it. Everything
/// answers meanwhile, the window's command too, which waits for that a moment and no more. A stop or a quit then calls the
/// start off, and the console's button a single round: the journal says so, and no round runs though the resident gets the
/// lock after.
#[test]
fn a_start_is_called_off_until_its_resident_is_at_work() {
    for (name, asked, action) in [
        ("stop", Action::Start, Action::Stop),
        ("quit", Action::Start, Action::Quit),
        ("cancel", Action::Round, Action::CancelRound),
    ] {
        let stand = Arc::new(Stand::new(&format!("app-not-at-work-{name}")));
        let host = Arc::new(stand.host());
        let taking = Held::shut(&stand.opening);
        let (door, went_on) = (Arc::clone(&stand.opening), Arc::new(AtomicBool::new(false)));
        let ran = Arc::clone(&went_on);
        let made = Made {
            agent: rt::step_agent(host.settings().unwrap()).unwrap(),
            stop: Arc::default(),
            run: Box::new(move |on_lock| {
                door.pass(false);
                ran.store(on_lock(), Ordering::SeqCst);
                Exit::Stopped
            }),
        };
        {
            let mut inner = host.shared.lock();
            let start = inner.book(asked, u64::from(asked == Action::Round));
            inner.coming = None;
            inner.resident = Some(host.shared.put_to_work(made, start).unwrap());
        }
        stand.opening.wait_for_one();
        soon(&host, |host| host.shared.settle());
        assert!(soon(&host, ControllerHost::status).agent.is_some());
        assert_eq!(soon(&host, actions), [], "{name}: not known yet");
        match action {
            Action::Stop => drop(soon(&host, ControllerHost::stop).unwrap()),
            Action::CancelRound => drop(soon(&host, ControllerHost::pause).unwrap()),
            // It waits for the resident, which gets the lock only later.
            _ => drop(std::thread::spawn({
                let host = Arc::clone(&host);
                move || host.quit()
            })),
        }
        let written = [(asked, Outcome::Cancelled), (action, Outcome::Done)];
        let deadline = Instant::now() + Duration::from_secs(5);
        while actions(&host).len() < written.len() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(actions(&host), written, "{name}");
        taking.open();
        assert!(host.idle(Duration::from_secs(5)), "{name}");
        assert!(!went_on.load(Ordering::SeqCst), "{name}: no round");
        assert_eq!(actions(&host), written, "{name}: once");
        assert_eq!(host.status().ended, None, "{name}");
    }
}

/// #961: the console offers to call off the round that waits until its next read, a few seconds after the round began. The
/// journal then says that it could not be called off, and not that a controller that is off or paused was paused.
#[test]
fn a_round_that_began_cannot_be_called_off() {
    for (name, leave) in [
        ("off", ControllerHost::stop as Way),
        ("paused", ControllerHost::pause),
    ] {
        let stand = Arc::new(Stand::new(&format!("app-too-late-{name}")));
        consented(&stand);
        let host = Arc::new(stand.host());
        turn_on(&host).unwrap();
        let held = stand.hold_a_round();
        leave(&host).unwrap();
        host.round(Answer::new(true).as_ref(), &english()).unwrap();
        held.open();
        assert_eq!(stand.residents(2), 2, "{name}: the round began");
        let before = host.status().desired;
        assert_eq!(host.pause().unwrap().desired, before, "{name}");
        assert!(host.idle(Duration::from_secs(5)), "{name}");
        assert_eq!(
            actions(&host)[2..],
            [
                (Action::Round, Outcome::Done),
                (Action::CancelRound, Outcome::NotNow)
            ],
            "{name}"
        );
    }
}

/// #961: a round the owner said no to was never asked for: a pause after it is a pause, not possible on a controller that is
/// off, and calls off no round.
#[test]
fn a_round_declined_is_not_one_to_call_off() {
    let stand = Arc::new(Stand::new("app-declined-round"));
    let host = stand.host();
    host.round(Answer::new(false).as_ref(), &english()).unwrap();
    host.pause().unwrap();
    let written = [
        (Action::Round, Outcome::NotConfirmed),
        (Action::Pause, Outcome::NotNow),
    ];
    assert_eq!(actions(&host), written);
}

/// The journal as the version before #961 wrote it, every action and every outcome it had: a start and a round called off
/// were «not now», and the round's end a pause.
const BEFORE: &str = r#"{"t":"2026-12-25T08:00:00Z","action":"start","outcome":"not_confirmed","detail":null,"consent":false}
{"t":"2026-12-25T08:01:00Z","action":"start","outcome":"done","detail":null,"consent":true}
{"t":"2026-12-25T08:02:00Z","action":"pause","outcome":"done","detail":null,"consent":false}
{"t":"2026-12-25T08:03:00Z","action":"resume","outcome":"blocked","detail":"controller-424242-0badc0de","consent":false}
{"t":"2026-12-25T08:04:00Z","action":"stop","outcome":"done","detail":null,"consent":false}
{"t":"2026-12-25T08:05:00Z","action":"round","outcome":"not_now","detail":null,"consent":false}
{"t":"2026-12-25T08:05:00Z","action":"pause","outcome":"done","detail":null,"consent":false}
{"t":"2026-12-25T08:06:00Z","action":"start","outcome":"failed","detail":"the settings do not parse","consent":false}
{"t":"2026-12-25T08:07:00Z","action":"quit","outcome":"done","detail":null,"consent":false}
"#;

/// #961: a journal of the version before reads as it was written, and stays so when this version adds its own lines. A word
/// this version does not know, an action or an outcome, keeps its line, and reaches the console as it is.
#[test]
fn a_journal_of_another_version_is_read_and_kept() {
    let stand = Arc::new(Stand::new("app-journal-before"));
    consented(&stand);
    let file = stand.prefs().join(JOURNAL);
    let later =
        r#"{"t":"2026-12-26T09:00:00Z","action":"restart","outcome":"postponed","detail":null}"#;
    let text = format!("{BEFORE}{later}\n");
    fs::write(&file, &text).unwrap();
    let host = stand.host();
    host.stop().unwrap();
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.starts_with(&text), "what was there is as it was");
    let quiet = crate::console::ConsoleReads::new(Arc::new(crate::console::QuietReads), false);
    let now = regia_core::time::Zone::System.now();
    let shown = crate::console::feed(&host, &quiet, None, &now, &[]).unwrap();
    let shown = serde_json::to_value(shown.journal).unwrap();
    let mut wanted: Vec<serde_json::Value> = BEFORE
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    wanted.push(serde_json::json!({
        "t": "2026-12-26T09:00:00Z", "action": "other", "action_word": "restart",
        "outcome": "other", "outcome_word": "postponed", "detail": null, "consent": false,
    }));
    let last = after.lines().last().unwrap();
    wanted.push(serde_json::from_str(last).unwrap());
    assert_eq!(shown, serde_json::Value::Array(wanted));
}

/// #958: a change no action answers for reaches the listener, the icon's: the end of a round asked for, and the start
/// that waited, once its resident is at work.
#[test]
fn the_listener_hears_what_no_action_answers_for() {
    let stand = Arc::new(Stand::new("app-listener"));
    consented(&stand);
    let host = Arc::new(stand.host());
    let (told, hears) = mpsc::channel();
    host.on_change(move || {
        let _ = told.send(());
    });
    host.round(Answer::new(true).as_ref(), &english()).unwrap();
    let heard = || hears.recv_timeout(Duration::from_secs(5));
    assert_eq!(heard(), Ok(()), "a round that ended by itself");
    assert!(!host.status().round);
    turn_on(&host).unwrap();
    let held = stand.hold_a_round();
    host.stop().unwrap();
    soon(&host, turn_on).unwrap();
    held.open();
    assert_eq!(heard(), Ok(()), "the start that waited");
    let status = host.status();
    assert_eq!((status.state, status.waiting), (State::On, None));
    host.quit();
}

/// #958: starts, stops, pauses, resumes and rounds from four threads at once. No two residents are ever at work together,
/// none finds the app's own lock, each action is in the journal once, and a resident came to a round for each start that
/// says it was done, no more and no less (#961). One is at its round before the hands begin, whatever their turns are.
#[test]
fn actions_at_the_same_moment_keep_one_resident_and_one_line_each() {
    const HANDS: u32 = 4;
    const EACH: usize = 45;
    let stand = Arc::new(Stand::new("app-at-once"));
    consented(&stand);
    let host = Arc::new(stand.host());
    turn_on(&host).unwrap();
    assert_eq!(stand.residents(1), 1, "one at work before the hands begin");
    let (done, hands) = mpsc::channel();
    for hand in 1..=HANDS {
        let (host, done) = (Arc::clone(&host), done.clone());
        std::thread::spawn(move || {
            let mut dice = 0x9e37_79b9_u32.wrapping_mul(hand);
            for _ in 0..EACH {
                dice ^= dice << 13;
                dice ^= dice >> 17;
                dice ^= dice << 5;
                match dice % 6 {
                    0 | 1 => turn_on(&host),
                    2 => host.stop(),
                    3 => host.pause(),
                    4 => host.resume(None, &english()),
                    _ => host.round(Answer::new(true).as_ref(), &english()),
                }
                .unwrap();
            }
            done.send(()).unwrap();
        });
    }
    for _ in 0..HANDS {
        hands
            .recv_timeout(Duration::from_secs(60))
            .expect("the hands finish");
    }
    host.stop().unwrap();
    assert!(host.idle(Duration::from_secs(10)));
    let journal = actions(&host);
    assert_eq!(journal.len(), HANDS as usize * EACH + 2, "each action once");
    let odd: Vec<_> = journal
        .iter()
        .filter(|(_, outcome)| matches!(outcome, Outcome::Blocked | Outcome::Failed))
        .collect();
    assert!(odd.is_empty(), "none failed or found a lock: {odd:?}");
    let starts = |ended: Outcome| {
        journal
            .iter()
            .filter(|(action, _)| [Action::Start, Action::Resume, Action::Round].contains(action))
            .filter(|(_, outcome)| *outcome == ended)
            .count()
    };
    // Of the hands' own some went on their way: a stop comes before a start in each hand's turns.
    let (done, called_off) = (starts(Outcome::Done), starts(Outcome::Cancelled));
    assert!(done + called_off > 1, "the hands started something");
    assert_eq!(stand.residents(done), done, "{called_off} called off");
    assert_eq!(stand.door.seen.lock().unwrap().most, 1, "one at a time");
    assert_eq!(stand.holder(), None);
    assert_eq!(host.status().state, State::Off);
}

/// #992: the whole gesture on the app's own controller. A step that a usage limit stopped, and that the controller does
/// not resume by itself, holds every round though a task is ready; once the owner lets it go, an agent starts on that
/// task. The journal has the gesture once, with the session and its project, and nothing of a session that is not there.
#[test]
fn a_session_let_go_starts_the_work_that_waited() {
    let stand = Arc::new(Stand::new("let-go"));
    let an_hour_ago = jiff::Timestamp::now().as_second() as f64 - 3600.0;
    rt::stop_a_step(&stand.store(), &stand.state(), "beta", "s-one", an_hour_ago).unwrap();
    stand.work.store(true, Ordering::SeqCst);
    let host = stand.host();
    turn_on(&host).unwrap();
    assert!(wait_rounds(&stand, 4) >= 4);
    let started = rt::rounds(&stand.state(), 10_000)
        .iter()
        .any(|round| !round.launched.is_empty());
    assert!(!started, "a task is ready, and nobody let the session go");

    assert_eq!(
        host.release_session("s-two"),
        Err(rt::NotReleased::NotListed)
    );
    host.release_session("s-one").unwrap();
    let launch = stand
        .first_launch()
        .expect("the next round starts an agent");
    assert_eq!(launch.project.as_deref(), Some(PROJECT));

    host.stop().unwrap();
    assert!(host.idle(Duration::from_secs(5)));
    let told: Vec<_> = host
        .journal()
        .into_iter()
        .filter(|entry| entry.action == Word::Known(Action::ReleaseSession))
        .map(|entry| (entry.outcome, entry.detail))
        .collect();
    assert_eq!(
        told,
        [(Word::Known(Outcome::Done), Some("beta · s-one".to_owned()))]
    );
}
