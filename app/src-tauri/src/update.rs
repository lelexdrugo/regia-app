//! Updates from the public releases (threat model §3.9 and §3.10, T07, V21; the dossier's `rilascio.md` §4.4), the
//! way desktop apps do them (docs/design/patterns.md, «Updates»): check quietly, download in the background, and
//! install only when the person clicks «Restart to update».
//!
//! `check_for_update` reads the newest release and its `latest.json` (`regia-update`) without any token: a
//! published release is public, and updating needs neither `gh` nor an account (#812). Only a draft named by
//! `REGIA_UPDATE_TAG` reads with gh's. `tauri-plugin-updater` restores the update from that manifest, which keeps
//! the target for this system and binds the signature to the announced version. When it is newer, the package is
//! the release's asset the manifest's URL names, downloaded through the API and kept in memory (`Pending`).
//! `install_update` hands it to the plugin, which checks it with the key of `tauri.conf.json` before it installs.
//!
//! Neither command takes an argument: the webview chooses nothing, the core reads the release itself. Installing
//! is not among the native confirmations of §3.8 (decision of 17/12/2026, #834): the core installs only an
//! official, signed release newer than this one, so a click the webview forged could only restart the app early
//! into it. The webview has no `updater:*` permission. One round runs at a time (`Turn`).
//!
//! The spec of #495 names `download_and_install`. That call would download with the plugin's own client, which
//! sends the token to wherever the API redirects and leaves its removal to reqwest. `Update::install` on bytes
//! downloaded by the channel runs the same check first, and a draft's token never leaves `api.github.com`.

// A smoke build answers without the network, so the round is not called there.
#![cfg_attr(feature = "smoke", allow(dead_code))]

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use regia_update::{Asset, Channel, PACKAGE_LIMIT, Release, Selector, Token, Transport, asset_for};
use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime, Url};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::controller::ControllerHost;
use crate::tray;

#[cfg(not(feature = "smoke"))]
pub use native::{check, install};

/// A smoke build answers the check without the network: it proves the webview alone.
#[cfg(feature = "smoke")]
pub async fn check<R: Runtime>(_app: AppHandle<R>) -> crate::ipc::UpdateCheck {
    crate::ipc::UpdateCheck::Unavailable
}

/// A smoke build has nothing to install.
#[cfg(feature = "smoke")]
pub async fn install<R: Runtime>(_app: AppHandle<R>) -> Result<(), String> {
    Err("no update in a smoke build".to_owned())
}

/// True while a round runs: a check, a download or an install.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// The right to run a round, until dropped: two at once would download the same package twice.
pub struct Turn(());

impl Turn {
    pub fn take() -> Option<Turn> {
        RUNNING
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| Turn(()))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::Release);
    }
}

/// A newer release, downloaded and waiting for the person's click. The package is not verified yet: the plugin
/// verifies it when it installs, with this build's key.
pub struct Ready {
    update: Update,
    bytes: Vec<u8>,
}

impl Ready {
    pub fn version(&self) -> &str {
        &self.update.version
    }

    /// Verifies the package (the key of this build, the version its signature carries), then installs it. On
    /// Windows the plugin calls [`before_exit`], starts the installer and ends this process.
    pub fn install(self) -> Result<(), String> {
        self.update
            .install(&self.bytes)
            .map_err(|error| error.to_string())
    }
}

/// The update that waits for the click, in the app's state.
#[derive(Default)]
pub struct Pending {
    ready: Mutex<Option<Ready>>,
    /// The app has left for an update ([`before_exit`]): an install that fails from then on has to bring it back.
    left: AtomicBool,
}

impl Pending {
    /// The version waiting, if any.
    pub fn version(&self) -> Option<String> {
        self.ready
            .lock()
            .ok()?
            .as_ref()
            .map(|ready| ready.version().to_owned())
    }

    pub fn put(&self, ready: Box<Ready>) {
        if let Ok(mut slot) = self.ready.lock() {
            *slot = Some(*ready);
        }
    }

    pub fn take(&self) -> Option<Ready> {
        self.ready.lock().ok()?.take()
    }
}

/// What one round found.
pub enum Found {
    UpToDate,
    /// Boxed: the package is megabytes, the other variant nothing.
    Ready(Box<Ready>),
}

/// The endpoint the plugin's builder asks for. It is never requested: the update is restored from the
/// manifest the channel read.
fn endpoint() -> Url {
    let url = format!(
        "{}/repos/{}/{}/releases/latest",
        regia_update::API,
        regia_update::OWNER,
        regia_update::REPO
    );
    Url::parse(&url).expect("a constant URL")
}

/// What the app does before the plugin ends it for an update, once the package is verified and unpacked: the controller
/// stops at its round's end and releases its lock, waited for as «Quit» waits (ADR 0002, §2), or the app the installer
/// opens would find it held (#996). Then Tauri's own cleanup, which is all the plugin's default does. Only Windows needs
/// it: there the plugin ends the process itself, and elsewhere the restart passes through `RunEvent::Exit`.
fn before_exit<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Pending>().left.store(true, Ordering::Release);
    app.state::<ControllerHost>().quit();
    tray::remove(app);
    app.cleanup_before_exit();
}

/// Installs the release that waits, with `install`, the plugin's, then `restart`s the app. The plugin starts the installer
/// after [`before_exit`], and when Windows refuses to, it answers with an error instead of ending the process: the app
/// comes back (#999). A package refused before that has taken nothing away, and nothing is done.
fn install_waiting<R: Runtime>(
    app: &AppHandle<R>,
    install: impl FnOnce(Ready) -> Result<(), String>,
    restart: impl FnOnce(),
) -> Result<(), String> {
    let pending = app.state::<Pending>();
    let ready = pending
        .take()
        .ok_or_else(|| "no update is ready".to_owned())?;
    let installed = install(ready);
    if installed.is_ok() {
        restart();
    } else if pending.left.swap(false, Ordering::AcqRel) {
        come_back(app);
    }
    installed
}

/// Undoes [`before_exit`] in the same process: the icon, the window and the controller, as the owner left it. The page
/// behind the window never went away, so it says by itself that the install failed. A restart would do less: after a
/// round longer than the quit's limit, the new process would find the lock held by the one that ended.
fn come_back<R: Runtime>(app: &AppHandle<R>) {
    tray::restore(app);
    tray::show(app);
    if let Err(error) = app.state::<ControllerHost>().stay() {
        eprintln!("console: {error}");
    }
    tray::refresh(app);
}

/// The update the manifest offers this system, with the release's asset its URL names: `None` when the
/// release is not newer (no downgrade, V21). A URL that is not https is refused (V21).
pub fn offered<R: Runtime>(
    app: &AppHandle<R>,
    pubkey: &str,
    manifest: Value,
    release: &Release,
) -> Result<Option<(Update, Asset)>, String> {
    let leaving = app.clone();
    let updater = app
        .updater_builder()
        .on_before_exit(move || before_exit(&leaving))
        .pubkey(pubkey)
        .endpoints(vec![endpoint()])
        .and_then(|builder| builder.build())
        .map_err(|error| error.to_string())?;
    let Some(update) = updater
        .restore_update(manifest)
        .map_err(|error| error.to_string())?
    else {
        return Ok(None);
    };
    let asset = asset_for(release, update.download_url.as_str())
        .map_err(|error| error.to_string())?
        .clone();
    Ok(Some((update, asset)))
}

/// One round: the release, its manifest, the offer and, when it is newer, its package. Nothing is installed.
/// `token` is `None` for a published release.
pub fn fetch<R: Runtime, T: Transport>(
    app: &AppHandle<R>,
    channel: &Channel<T>,
    token: Option<&Token>,
    selector: &Selector,
    pubkey: &str,
) -> Result<Found, String> {
    let release = channel
        .release(token, selector)
        .map_err(|error| error.to_string())?;
    let manifest = channel
        .manifest(token, &release)
        .map_err(|error| error.to_string())?;
    let Some((update, asset)) = offered(app, pubkey, manifest, &release)? else {
        return Ok(Found::UpToDate);
    };
    let bytes = channel
        .download(token, &asset, PACKAGE_LIMIT)
        .map_err(|error| error.to_string())?;
    Ok(Found::Ready(Box::new(Ready { update, bytes })))
}

#[cfg(not(feature = "smoke"))]
mod native {
    use regia_update::{Channel, Selector, Token};
    use tauri::{AppHandle, Manager, Runtime};

    use super::{Found, Pending, Ready, Turn, fetch, install_waiting};
    use crate::ipc::UpdateCheck;

    /// The check, at start and from Settings: a release already downloaded answers at once; otherwise one round,
    /// off the main thread. The webview hears the outcome only; a failure's reason goes to the log.
    pub async fn check<R: Runtime>(app: AppHandle<R>) -> UpdateCheck {
        let Some(pubkey) = regia_update::pubkey() else {
            return UpdateCheck::Unavailable;
        };
        if let Some(version) = app.state::<Pending>().version() {
            return UpdateCheck::Ready { version };
        }
        let Some(turn) = Turn::take() else {
            return UpdateCheck::Busy;
        };
        let ran = tauri::async_runtime::spawn_blocking(move || {
            let _turn = turn;
            let found = Selector::from_env()
                .and_then(|selector| Token::for_selector(&selector).map(|token| (selector, token)))
                .map_err(|error| error.to_string())
                .and_then(|(selector, token)| {
                    fetch(&app, &Channel::github(), token.as_ref(), &selector, pubkey)
                });
            match found {
                Ok(Found::UpToDate) => UpdateCheck::UpToDate,
                Ok(Found::Ready(ready)) => {
                    let version = ready.version().to_owned();
                    app.state::<Pending>().put(ready);
                    UpdateCheck::Ready { version }
                }
                Err(reason) => failed(reason),
            }
        })
        .await;
        ran.unwrap_or_else(|error| failed(error.to_string()))
    }

    /// «Restart to update»: the package waiting is verified and installed, then the app starts again (on Windows
    /// the installer starts it). Nothing waiting, a package that does not verify, or an installer that does not
    /// start, is an error; the next check downloads again.
    pub async fn install<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
        let Some(turn) = Turn::take() else {
            return Err("a round of updates is running".to_owned());
        };
        let installed = tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
            let _turn = turn;
            install_waiting(&app, Ready::install, || app.restart())
        })
        .await;
        let reason = match installed {
            Ok(Ok(())) => return Ok(()),
            Ok(Err(reason)) => reason,
            Err(error) => error.to_string(),
        };
        eprintln!("update: {reason}");
        Err(reason)
    }

    /// The reason goes to the log: the app says that the check failed, in the person's language, not why.
    fn failed(reason: String) -> UpdateCheck {
        eprintln!("update: {reason}");
        UpdateCheck::Failed { reason }
    }
}

#[cfg(test)]
mod tests;
