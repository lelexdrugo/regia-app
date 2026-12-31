//! A link opens in the system's browser (`open_external_link`, #820; threat model §3.4, §3.7 point 6 and §3.8). The webview
//! cannot open one by itself: it sends the address of the link pressed, the one argument of the app's commands that is an
//! address, and the core treats it as if a hostile page had made it up.
//!
//! - **Checked here, whoever sent it** (`regia_core::check_link`): https, no name or password in it, a host in ASCII, at
//!   most 2048 characters. From there on only the address the check wrote exists: the question shows it, and the browser
//!   gets it in a type of its own (`regia_exec::WebAddress`), which no text can stand in for.
//! - **Asked first**, in the system's own window, with the host and the whole address, for every host but github.com;
//!   without a yes nothing opens. What github.com without a question leaves open is said in the threat model (§3.8).
//! - **One at a time**: while a link waits for its answer another opens nothing, so a page cannot pile up questions until
//!   one gets a yes by mistake.
//! - **The answer says what happened**, and the page shows the address to copy when the browser did not open.

use std::sync::{Arc, Mutex, TryLockError};

use regia_core::{LinkRefusal, LinkTarget, check_link, normalize_title};
use regia_exec::WebAddress;
use regia_i18n::{Arg, Catalog};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};

use crate::controller::{Confirm, Native};
use crate::settings::Store;

/// What became of the link pressed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum LinkOutcome {
    /// The system took the address: its browser opens it.
    Opened,
    /// It is no address the core opens: why.
    Refused { reason: LinkRefusal },
    /// The system's window had no yes.
    Declined,
    /// Nothing opened: why, on one line.
    Failed { reason: String },
}

/// What opens an address: the system's browser, or a stand-in that opens nothing.
pub trait Browser: Send + Sync {
    fn open(&self, address: &WebAddress) -> Result<(), String>;
}

/// The browser this system would use.
#[cfg(not(any(test, feature = "smoke")))]
pub struct SystemBrowser;

#[cfg(not(any(test, feature = "smoke")))]
impl Browser for SystemBrowser {
    fn open(&self, address: &WebAddress) -> Result<(), String> {
        regia_exec::browser::open(address).map_err(|error| error.to_string())
    }
}

/// A smoke run's and a test's: no browser ever opens there.
#[cfg(any(test, feature = "smoke"))]
pub struct NoBrowser;

#[cfg(any(test, feature = "smoke"))]
impl Browser for NoBrowser {
    fn open(&self, _address: &WebAddress) -> Result<(), String> {
        Err("a test build opens no browser".to_owned())
    }
}

/// The links, managed by Tauri.
pub struct Links {
    browser: Arc<dyn Browser>,
    /// In place of the system's window: a smoke run's, which says no, or a test's.
    confirm: Option<Arc<dyn Confirm>>,
    /// Held by the link being opened.
    opening: Mutex<()>,
}

impl Links {
    pub fn new(browser: Arc<dyn Browser>) -> Links {
        Links {
            browser,
            confirm: None,
            opening: Mutex::new(()),
        }
    }

    /// The question answered by `confirm` instead of the system's window.
    #[cfg(any(test, feature = "smoke"))]
    pub fn with_confirm(mut self, confirm: Arc<dyn Confirm>) -> Links {
        self.confirm = Some(confirm);
        self
    }

    /// Opens `written` if the check admits it and, where it must be asked, the owner says yes. The only way to the browser:
    /// nothing else in the app calls it.
    fn open(&self, written: &str, confirm: &dyn Confirm, catalog: &Catalog) -> LinkOutcome {
        let (url, host, ask) = match check_link(written) {
            LinkTarget::Refused { reason } => return LinkOutcome::Refused { reason },
            LinkTarget::External { url, host, confirm } => (url, host, confirm),
        };
        // The second lock: the type the browser takes admits an address only, whatever the check let through.
        let Ok(address) = WebAddress::parse(&url) else {
            return LinkOutcome::Refused {
                reason: LinkRefusal::Invalid,
            };
        };
        let _one = match self.opening.try_lock() {
            Ok(held) => held,
            Err(TryLockError::Poisoned(held)) => held.into_inner(),
            Err(TryLockError::WouldBlock) => {
                return LinkOutcome::Failed {
                    reason: catalog.message("content-link-busy"),
                };
            }
        };
        if ask {
            let text = catalog.message_args(
                "content-link-confirm",
                &[
                    ("host", Arg::Text(&host)),
                    ("url", Arg::Text(address.as_str())),
                ],
            );
            if !confirm.confirm(
                &catalog.message("content-link-confirm-title"),
                &as_dialog_text(&text),
            ) {
                return LinkOutcome::Declined;
            }
        }
        match self.browser.open(&address) {
            Ok(()) => LinkOutcome::Opened,
            Err(reason) => LinkOutcome::Failed {
                reason: normalize_title(&reason).text,
            },
        }
    }
}

/// The question as the system's window must get it. On Linux `rfd` 0.17 hands the text to GTK as a `printf` format, where a
/// `%` starts a directive, and an address is full of them (`%20`): doubled, each is the `%` it was. The other systems take the
/// text as it is.
fn as_dialog_text(text: &str) -> String {
    if cfg!(target_os = "linux") {
        text.replace('%', "%%")
    } else {
        text.to_owned()
    }
}

/// Opens the address of a link of the page in the system's browser (threat model §3.4). `url` is what the page sent: it is
/// checked here again, and the owner answers for every host but github.com. Off the main thread, since the system's window
/// waits for the owner.
#[tauri::command(async)]
pub fn open_external_link<R: Runtime>(
    app: AppHandle<R>,
    links: State<'_, Links>,
    store: State<'_, Store>,
    url: String,
) -> LinkOutcome {
    let confirm: Arc<dyn Confirm> = links
        .confirm
        .clone()
        .unwrap_or_else(|| Arc::new(Native { app }));
    links.open(&url, confirm.as_ref(), &Catalog::new(store.load().speaks()))
}

#[cfg(test)]
pub(crate) mod tests;
