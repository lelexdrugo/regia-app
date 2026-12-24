//! V21 on the plugin itself (threat model §6): the real `tauri-plugin-updater`, registered as the app registers
//! it, on Tauri's mock runtime, with keys made in the test. No install ever succeeds here: on Windows a
//! successful one starts an installer and ends the process.

use std::cell::RefCell;
use std::io::Cursor;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign::KeyPair;
use regia_update::{Answer, MANIFEST, OWNER, REPO, UpdateError};
use serde_json::json;
use tauri::App;
use tauri::test::{MockRuntime, mock_builder};

use super::*;
use crate::moviola::Moviola;
use crate::settings::Store;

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
    crate::builder(
        mock_builder(),
        crate::Managed {
            store: Store::new(None),
            moviola: Moviola::default(),
            console: crate::Console::quiet(),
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
