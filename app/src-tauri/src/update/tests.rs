//! V21 on the plugin itself (threat model §6): the real `tauri-plugin-updater`, registered as the app registers
//! it, on Tauri's mock runtime, with keys made in the test. No install ever succeeds here: on Windows a
//! successful one starts an installer and ends the process.

use std::cell::RefCell;
use std::io::Cursor;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign::KeyPair;
use regia_update::{Answer, MANIFEST, OWNER, REPO, UpdateError};
use serde_json::json;
use tauri::test::{MockRuntime, mock_builder};
use tauri::{App, Resource};

use super::*;
use crate::controller::tests::{Answer as Gesture, Stand, actions, quitting_within};
use crate::controller::{Action, Ended, Outcome, State};
use crate::moviola::Moviola;
use crate::settings::{Login, Store};

/// A key made for one test, as `tauri signer generate` writes its public half.
struct TestKey(KeyPair);

impl TestKey {
    fn new() -> TestKey {
        TestKey(KeyPair::generate_unencrypted_keypair().unwrap())
    }

    fn public(&self) -> String {
        STANDARD.encode(self.0.pk.to_box().unwrap().to_string())
    }

    /// As `tauri signer sign --app-version <version>` signs, or without the version when none is given.
    fn sign(&self, bytes: &[u8], version: Option<&str>) -> String {
        let mut trusted = format!("timestamp:1700000000\tfile:{PACKAGE}");
        if let Some(version) = version {
            trusted.push_str("\tversion:");
            trusted.push_str(version);
        }
        let signature = minisign::sign(
            None,
            &self.0.sk,
            Cursor::new(bytes),
            Some(&trusted),
            Some("signature from tauri secret key"),
        )
        .unwrap();
        STANDARD.encode(signature.to_string())
    }
}

const PACKAGE: &str = "app_9.9.9_x64-setup.exe";
const BASE: &str = "https://api.github.test";

fn app() -> App<MockRuntime> {
    app_with(crate::Console::quiet())
}

fn app_with(console: crate::Console) -> App<MockRuntime> {
    crate::builder(
        mock_builder(),
        crate::Managed {
            store: Store::new(None),
            moviola: Moviola::default(),
            console,
            decisions: crate::decide::tests::quiet(),
            dailies: crate::daily::Dailies::new(std::sync::Arc::new(
                crate::daily::tests::Notes::default(),
            )),
            sessions: crate::session::tests::quiet(),
            programs: crate::programs::tests::quiet(),
        },
    )
    .build(tauri::generate_context!())
    .expect("the mock app")
}

fn url() -> String {
    format!("https://github.com/owner/repo/releases/download/v9.9.9/{PACKAGE}")
}

/// A manifest as `release.yml` writes it, with this system's key of the plugin (`<os>-<arch>`).
fn manifest(version: &str, url: &str, signature: &str) -> Value {
    let target = tauri_plugin_updater::target().expect("a system the plugin updates");
    json!({ "version": version, "notes": "n", "platforms": { target: { "url": url, "signature": signature } } })
}

fn asset(id: u64, name: &str) -> Asset {
    Asset {
        id,
        name: name.to_owned(),
        size: 9,
        state: "uploaded".to_owned(),
    }
}

fn release() -> Release {
    Release {
        tag_name: "v9.9.9".to_owned(),
        draft: true,
        prerelease: false,
        assets: vec![asset(11, MANIFEST), asset(12, PACKAGE)],
    }
}

#[test]
fn v21_the_plugin_takes_a_package_signed_for_the_version_it_announces() {
    let app = app();
    let key = TestKey::new();
    let bytes = b"a package".to_vec();
    let signed = manifest("9.9.9", &url(), &key.sign(&bytes, Some("9.9.9")));
    let (update, asset) = offered(app.handle(), &key.public(), signed, &release())
        .unwrap()
        .expect("a newer release");
    assert_eq!((update.version.as_str(), asset.id), ("9.9.9", 12));
    assert_eq!(update.current_version, env!("CARGO_PKG_VERSION"));
    update.verify(&bytes).expect("the package verifies");
}

#[test]
fn v21_the_plugin_refuses_an_altered_package() {
    let app = app();
    let key = TestKey::new();
    let bytes = b"a package".to_vec();
    let signed = manifest("9.9.9", &url(), &key.sign(&bytes, Some("9.9.9")));
    let (update, _) = offered(app.handle(), &key.public(), signed, &release())
        .unwrap()
        .unwrap();
    let mut altered = bytes.clone();
    altered[0] ^= 1;
    assert!(update.verify(&altered).is_err(), "an altered byte verified");
    assert!(
        update.install(&altered).is_err(),
        "install did not check first"
    );
}

#[test]
fn v21_the_plugin_refuses_a_signature_of_another_key() {
    let app = app();
    let (ours, theirs) = (TestKey::new(), TestKey::new());
    let bytes = b"a package".to_vec();
    let signed = manifest("9.9.9", &url(), &theirs.sign(&bytes, Some("9.9.9")));
    let (update, _) = offered(app.handle(), &ours.public(), signed, &release())
        .unwrap()
        .unwrap();
    assert!(
        update.verify(&bytes).is_err(),
        "another key's signature verified"
    );
}

/// The manifest is not signed: restored from it, the update demands the version inside the signature, so a
/// valid package of another release cannot be offered under a newer number.
#[test]
fn v21_the_plugin_refuses_a_signature_for_another_version_or_for_none() {
    let app = app();
    let key = TestKey::new();
    let bytes = b"a package".to_vec();
    for signed_for in [Some("9.9.8"), None] {
        let lying = manifest("9.9.9", &url(), &key.sign(&bytes, signed_for));
        let (update, _) = offered(app.handle(), &key.public(), lying, &release())
            .unwrap()
            .unwrap();
        assert!(
            update.verify(&bytes).is_err(),
            "a package signed for {signed_for:?} passed as 9.9.9"
        );
    }
}

#[test]
fn v21_a_lower_or_equal_version_is_no_update() {
    let app = app();
    let key = TestKey::new();
    for older in ["0.0.0", env!("CARGO_PKG_VERSION")] {
        let signed = manifest(older, &url(), &key.sign(b"x", Some(older)));
        assert!(
            offered(app.handle(), &key.public(), signed, &release())
                .unwrap()
                .is_none(),
            "{older} was offered"
        );
    }
}

#[test]
fn v21_an_http_url_is_refused() {
    let app = app();
    let key = TestKey::new();
    let http = url().replacen("https://", "http://", 1);
    let signed = manifest("9.9.9", &http, &key.sign(b"x", Some("9.9.9")));
    let refused = offered(app.handle(), &key.public(), signed, &release());
    assert!(
        refused.is_err_and(|reason| reason.contains("https")),
        "an http URL was taken"
    );
}

// A whole round, on recorded answers ---------------------------------------------------------------------

/// GitHub as the channel reads it: the release, its manifest and its package, by URL. It keeps what was asked.
struct Served {
    answers: Vec<(String, Vec<u8>)>,
    asked: RefCell<Vec<String>>,
}

impl Transport for Served {
    fn get(
        &self,
        url: &str,
        _: Option<&Token>,
        _: &'static str,
        _: u64,
    ) -> Result<Answer, UpdateError> {
        self.asked.borrow_mut().push(url.to_owned());
        let (_, body) = self
            .answers
            .iter()
            .find(|(known, _)| known == url)
            .ok_or(UpdateError::Unreachable)?;
        Ok(Answer {
            status: 200,
            location: None,
            body: body.clone(),
        })
    }
}

fn served(manifest: &Value, package: &[u8]) -> Channel<Served> {
    let repo = format!("{BASE}/repos/{OWNER}/{REPO}");
    let release = json!({
        "tag_name": "v9.9.9", "draft": false,
        "assets": [
            { "id": 11, "name": MANIFEST, "state": "uploaded" },
            { "id": 12, "name": PACKAGE, "state": "uploaded" }
        ]
    });
    let answers = vec![
        (
            format!("{repo}/releases/latest"),
            serde_json::to_vec(&release).unwrap(),
        ),
        (
            format!("{repo}/releases/assets/11"),
            serde_json::to_vec(manifest).unwrap(),
        ),
        (format!("{repo}/releases/assets/12"), package.to_vec()),
    ];
    Channel::at(
        BASE,
        Served {
            answers,
            asked: RefCell::new(Vec::new()),
        },
    )
}

fn token() -> Token {
    Token::parse(b"canary-bearer-7f3a-not-a-real-token\n").unwrap()
}

#[test]
fn a_newer_release_is_downloaded_and_waits_for_the_click() {
    let app = app();
    let key = TestKey::new();
    let bytes = b"a package".to_vec();
    let channel = served(
        &manifest("9.9.9", &url(), &key.sign(&bytes, Some("9.9.9"))),
        &bytes,
    );
    let Found::Ready(ready) = fetch(
        app.handle(),
        &channel,
        None,
        &Selector::Latest,
        &key.public(),
    )
    .unwrap() else {
        panic!("a newer release was not found");
    };
    assert_eq!(ready.version(), "9.9.9");
    assert!(
        channel_asked(&channel)
            .iter()
            .any(|url| url.ends_with("/assets/12")),
        "the package was not downloaded"
    );
    // It waits, uninstalled, until «Restart to update» takes it, once.
    let pending = Pending::default();
    pending.put(ready);
    assert_eq!(pending.version().as_deref(), Some("9.9.9"));
    assert!(pending.take().is_some());
    assert!(
        pending.take().is_none(),
        "the same package could be installed twice"
    );
}

#[test]
fn a_package_that_does_not_verify_is_not_installed() {
    let app = app();
    let (ours, theirs) = (TestKey::new(), TestKey::new());
    let bytes = b"a package".to_vec();
    let channel = served(
        &manifest("9.9.9", &url(), &theirs.sign(&bytes, Some("9.9.9"))),
        &bytes,
    );
    // A draft named by its tag reads with the token: the same round, the same check at install.
    let Found::Ready(ready) = fetch(
        app.handle(),
        &channel,
        Some(&token()),
        &Selector::Latest,
        &ours.public(),
    )
    .unwrap() else {
        panic!("a newer release was not found");
    };
    assert!(
        ready.install().is_err(),
        "a package signed by another key was installed"
    );
}

#[test]
fn an_older_release_downloads_nothing() {
    let app = app();
    let key = TestKey::new();
    let channel = served(
        &manifest("0.0.0", &url(), &key.sign(b"x", Some("0.0.0"))),
        b"x",
    );
    let found = fetch(
        app.handle(),
        &channel,
        None,
        &Selector::Latest,
        &key.public(),
    )
    .unwrap();
    assert!(matches!(found, Found::UpToDate));
    assert!(
        !channel_asked(&channel)
            .iter()
            .any(|url| url.ends_with("/assets/12")),
        "a package was downloaded"
    );
}

fn channel_asked(channel: &Channel<Served>) -> Vec<String> {
    channel.transport().asked.borrow().clone()
}

#[test]
fn one_round_runs_at_a_time() {
    let first = Turn::take().expect("no round runs");
    assert!(
        Turn::take().is_none(),
        "a second round started beside the first"
    );
    drop(first);
    assert!(Turn::take().is_some(), "the turn was not given back");
}

// The controller at the exit for an update (#996) -------------------------------------------------------

/// What [`Tripwire`] stops an exit with.
const TRIPPED: &str = "the exit reached the app's cleanup";

/// Stops an exit for an update at the app's cleanup, the last thing the app does before the plugin starts the
/// installer: the cleanup drops it, and its panic unwinds out of `install`. So a test goes through the plugin's own
/// `install`, and no installer starts.
struct Tripwire;

impl Resource for Tripwire {}

impl Drop for Tripwire {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            std::panic::panic_any(TRIPPED);
        }
    }
}

/// The app on `stand`, its controller on and at its first round.
fn app_at_work(stand: &Arc<Stand>) -> App<MockRuntime> {
    at_work(stand, console_of(stand))
}

fn console_of(stand: &Arc<Stand>) -> crate::Console {
    let login = Login::answered(|_| Err("no list of programs opened at login".to_owned()));
    crate::Console::of(stand, Gesture::new(true), login)
}

fn at_work(stand: &Stand, console: crate::Console) -> App<MockRuntime> {
    let app = app_with(console);
    let host = app.state::<ControllerHost>();
    let words = regia_i18n::Catalog::new(regia_i18n::Language::En);
    host.start(Gesture::new(true).as_ref(), &words).unwrap();
    assert_eq!(stand.residents(1), 1, "the controller is at work");
    app
}

/// `bytes` offered to `app` as a newer release that waits for the click, signed by `signer` for an app that trusts
/// `trusted`.
fn waiting(app: &App<MockRuntime>, trusted: &TestKey, signer: &TestKey, bytes: &[u8]) -> Ready {
    let signed = manifest("9.9.9", &url(), &signer.sign(bytes, Some("9.9.9")));
    let (update, _) = offered(app.handle(), &trusted.public(), signed, &release())
        .unwrap()
        .expect("a newer release");
    let bytes = bytes.to_vec();
    Ready { update, bytes }
}

/// The app leaves for an update that verifies, until its [`Tripwire`]: on a thread of its own, as `install` has. Only on
/// Windows does the plugin call `before_exit`, so elsewhere the test does.
fn leave(app: &App<MockRuntime>) -> JoinHandle<Result<(), String>> {
    let key = TestKey::new();
    // The two letters every Windows program starts with: enough for the plugin to take it as an installer.
    let ready = waiting(app, &key, &key, b"MZ, and no program");
    app.resources_table().add(Tripwire);
    let app = app.handle().clone();
    std::thread::spawn(move || {
        if cfg!(windows) {
            return ready.install();
        }
        before_exit(&app);
        Ok(())
    })
}

fn left(leaving: JoinHandle<Result<(), String>>) {
    let stopped = leaving.join().expect_err("the exit went past the cleanup");
    assert_eq!(stopped.downcast_ref::<&str>(), Some(&TRIPPED));
}

/// #996: the app that leaves for an update stops its controller and gives its lock back, so the one the installer
/// opens finds the controller as the owner left it: on, and at work again with no gesture.
#[test]
fn an_update_leaves_the_controller_to_the_next_app() {
    let stand = Arc::new(Stand::new("update-exit"));
    let app = app_at_work(&stand);
    left(leave(&app));
    let next = stand.host();
    let status = next.boot().unwrap();
    assert_eq!(
        (status.state, status.ended),
        (State::On, None),
        "the next app's controller"
    );
    assert_eq!(stand.residents(2), 2, "at work again");
    assert_eq!(
        actions(&next),
        [
            (Action::Start, Outcome::Done),
            (Action::Quit, Outcome::Done),
            (Action::Start, Outcome::Done),
        ]
    );
    next.quit();
}

/// #996: a round under way ends before the app leaves, and only then is the lock released.
#[test]
fn an_update_waits_for_the_round_under_way() {
    let stand = Arc::new(Stand::new("update-round"));
    let app = app_at_work(&stand);
    let held = stand.hold_a_round();
    let before = stand.rounds();
    let leaving = leave(&app);
    let host = app.state::<ControllerHost>();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !host.status().stopping {
        assert!(
            Instant::now() < deadline,
            "the controller was not asked to stop"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        !leaving.is_finished(),
        "the app left in the middle of a round"
    );
    assert!(stand.holder().is_some(), "held while the round goes on");
    held.open();
    left(leaving);
    assert_eq!(stand.rounds(), before + 1, "the round ended");
    assert_eq!(stand.holder(), None, "released at the exit");
}

/// #996: a round longer than the limit does not keep the app: it leaves, and the next one finds the lock still held, as
/// after a «Quit» in such a round. Its controller says who holds it, and waits for the owner.
#[test]
fn an_update_does_not_wait_past_the_limit() {
    let stand = Arc::new(Stand::new("update-long-round"));
    let limit = Duration::from_millis(500);
    let mut console = console_of(&stand);
    console.host = quitting_within(console.host, limit);
    let app = at_work(&stand, console);
    let held = stand.hold_a_round();
    let before = Instant::now();
    left(leave(&app));
    let took = before.elapsed();
    assert!(
        took >= limit && took < Duration::from_secs(5),
        "it left after {took:?}"
    );
    let holder = stand.holder();
    assert!(holder.is_some(), "the round still holds the lock");
    let next = stand.host();
    let status = next.boot().unwrap();
    assert_eq!(
        (status.state, status.ended),
        (State::Blocked, Some(Ended::Another(holder)))
    );
    assert_eq!(
        actions(&next),
        [
            (Action::Start, Outcome::Done),
            (Action::Quit, Outcome::Done),
            (Action::Start, Outcome::Blocked),
        ]
    );
    held.open();
}

/// #996: a package the plugin refuses, for its signature or for what is in it, ends nothing: the controller stays on.
#[test]
fn a_refused_package_leaves_the_controller_on() {
    let stand = Arc::new(Stand::new("update-refused"));
    let app = app_at_work(&stand);
    let (ours, theirs) = (TestKey::new(), TestKey::new());
    let mut refused = vec![waiting(&app, &ours, &theirs, b"a package")];
    // Elsewhere the plugin would unpack it over the program that runs.
    if cfg!(windows) {
        let no_installer = waiting(&app, &ours, &ours, b"a package");
        no_installer
            .update
            .verify(&no_installer.bytes)
            .expect("it verifies: what is in it is wrong");
        refused.push(no_installer);
    }
    for ready in refused {
        assert!(ready.install().is_err());
        let status = app.state::<ControllerHost>().status();
        assert_eq!((status.state, status.stopping), (State::On, false));
        assert!(stand.holder().is_some(), "it holds its lock");
        stand.hold_a_round().open();
    }
    let host = app.state::<ControllerHost>();
    assert_eq!(actions(&host), [(Action::Start, Outcome::Done)]);
    host.quit();
}

/// #996: a paused controller is paused in the next app too.
#[test]
fn an_update_leaves_a_paused_controller_paused() {
    let stand = Arc::new(Stand::new("update-paused"));
    let app = app_at_work(&stand);
    let host = app.state::<ControllerHost>();
    host.pause().unwrap();
    assert!(host.idle(Duration::from_secs(5)));
    left(leave(&app));
    let next = stand.host();
    assert_eq!(next.boot().unwrap().state, State::Paused);
    assert_eq!(stand.holder(), None);
    assert_eq!(
        actions(&next),
        [
            (Action::Start, Outcome::Done),
            (Action::Pause, Outcome::Done),
        ]
    );
}
