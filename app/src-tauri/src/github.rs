//! The GitHub area of the settings, read only (`get_github`): the account `gh` signed in with, and `owner/repo` of the
//! tracker the app works on. The webview sends nothing, and gets a login and names: never a token, its kind, its
//! scopes, or what gh printed.
//!
//! - **The account** starts `gh` on a thread of its own, with the product's usual limit, and the command waits for it
//!   at most [`WAIT`]: past it the area says gh is late, and gh goes on by itself. It is never stopped short, because
//!   a gh stopped while it renews its sign-in can lose it. While one read is out no other gh starts: the next ask
//!   waits on the same one, and gets its answer.
//! - **The tracker** is the configuration every command reads, with the app's anchor: a local file, read at once.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use regia_i18n::Catalog;
use regia_runtime::github::{Account, Tracker};
use serde::Serialize;
use tauri::State;

use crate::programs::ProgramChange;
use crate::settings::Store;

/// How long the command waits for gh's answer before the area says it is late.
pub const WAIT: Duration = Duration::from_secs(10);

/// What the area says of the account, a sentence of its own for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum AccountState {
    SignedIn,
    /// gh has no account on this machine.
    SignedOut,
    /// GitHub refused gh's sign-in: expired or revoked.
    Refused,
    /// gh is not on this machine.
    Missing,
    /// gh is not confirmed in the area of the programs: it was not started.
    Unconfirmed,
    /// gh did not answer within the wait; it goes on, and the next read gets its answer.
    Late,
    /// gh answered something else, or did not start.
    Failed,
}

/// What the configuration says of the tracker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum TrackerState {
    Configured,
    NotConfigured,
    Unreadable,
}

/// The GitHub area.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct GithubView {
    pub account: AccountState,
    /// The account's login, when gh is signed in.
    pub login: Option<String>,
    /// What changed since the owner confirmed gh, when it is not confirmed.
    pub change: Option<ProgramChange>,
    /// The seconds the command waited, for the late account's sentence.
    pub wait_s: u32,
    pub tracker: TrackerState,
    /// `owner/repo` of the tracker, on one line.
    pub repo: Option<String>,
    /// The Project's page as the configuration names it: its title is not known to the app.
    pub project_url: Option<String>,
    /// Why the configuration does not read, in the app's language.
    pub reason: Option<String>,
}

/// What the area reads of the machine. A test's stand-in answers what it is told, when it is told.
pub trait GithubSource: Send + Sync {
    fn account(&self) -> Account;
    fn tracker(&self, catalog: &Catalog) -> Tracker;
}

/// This machine's: its gh, as every crate resolves it, and its tracker's configuration.
#[cfg(not(any(test, feature = "smoke")))]
pub struct MachineGithub;

#[cfg(not(any(test, feature = "smoke")))]
impl GithubSource for MachineGithub {
    fn account(&self) -> Account {
        regia_runtime::github::account()
    }

    fn tracker(&self, catalog: &Catalog) -> Tracker {
        regia_runtime::github::tracker(catalog)
    }
}

/// A smoke run's: no gh read, no configuration.
#[cfg(feature = "smoke")]
pub struct UnwiredGithub;

#[cfg(feature = "smoke")]
impl GithubSource for UnwiredGithub {
    fn account(&self) -> Account {
        Account::Missing
    }

    fn tracker(&self, _catalog: &Catalog) -> Tracker {
        Tracker::NotConfigured
    }
}

/// The area's reads, managed by Tauri.
pub struct Github {
    source: Arc<dyn GithubSource>,
    /// The read of the account still out, when the last ask stopped waiting for it.
    pending: Mutex<Option<Receiver<Account>>>,
    wait: Duration,
}

impl Github {
    pub fn new(source: Arc<dyn GithubSource>, wait: Duration) -> Github {
        Github {
            source,
            pending: Mutex::new(None),
            wait,
        }
    }

    /// The account, or `None` while gh has not answered within the wait. One read at a time: the one still out, if
    /// any, or a new one.
    fn account(&self) -> Option<Account> {
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let receiver = pending.take().unwrap_or_else(|| {
            let (sender, receiver) = mpsc::channel();
            let source = Arc::clone(&self.source);
            std::thread::spawn(move || {
                let _ = sender.send(source.account());
            });
            receiver
        });
        match receiver.recv_timeout(self.wait) {
            Ok(account) => Some(account),
            Err(RecvTimeoutError::Timeout) => {
                *pending = Some(receiver);
                None
            }
            Err(RecvTimeoutError::Disconnected) => Some(Account::Failed),
        }
    }

    pub fn view(&self, catalog: &Catalog) -> GithubView {
        let tracker = self.source.tracker(catalog);
        let account = self.account();
        let (state, login, change) = match account {
            None => (AccountState::Late, None, None),
            Some(Account::SignedIn { login }) => (AccountState::SignedIn, Some(login), None),
            Some(Account::SignedOut) => (AccountState::SignedOut, None, None),
            Some(Account::Refused) => (AccountState::Refused, None, None),
            Some(Account::Missing) => (AccountState::Missing, None, None),
            Some(Account::Unconfirmed { change }) => (
                AccountState::Unconfirmed,
                None,
                Some(ProgramChange::of(&change)),
            ),
            Some(Account::Failed) => (AccountState::Failed, None, None),
        };
        let (tracker, repo, project_url, reason) = match tracker {
            Tracker::Configured {
                owner,
                repo,
                project_url,
            } => (
                TrackerState::Configured,
                Some(crate::ipc::line(&format!("{owner}/{repo}"))),
                project_url.map(|url| crate::ipc::address(&url)),
                None,
            ),
            Tracker::NotConfigured => (TrackerState::NotConfigured, None, None, None),
            Tracker::Unreadable(reason) => (
                TrackerState::Unreadable,
                None,
                None,
                Some(regia_core::text::normalize(&reason)),
            ),
        };
        GithubView {
            account: state,
            login,
            change,
            wait_s: u32::try_from(self.wait.as_secs()).unwrap_or(u32::MAX),
            tracker,
            repo,
            project_url,
            reason,
        }
    }
}

/// The account of gh and the tracker. Off the main thread: it waits for gh, at most [`WAIT`].
#[tauri::command(async)]
pub fn get_github(github: State<'_, Github>, store: State<'_, Store>) -> GithubView {
    github.view(&Catalog::new(store.load().speaks()))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use regia_exec::confirmed::Change;
    use regia_i18n::Language;

    use super::*;

    /// Answers `account` after `delay`, and counts how often gh would have started.
    struct Told {
        account: Account,
        tracker: Tracker,
        delay: Duration,
        started: AtomicUsize,
    }

    impl Told {
        fn new(account: Account, tracker: Tracker, delay: Duration) -> Arc<Told> {
            Arc::new(Told {
                account,
                tracker,
                delay,
                started: AtomicUsize::new(0),
            })
        }
    }

    impl GithubSource for Told {
        fn account(&self) -> Account {
            self.started.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(self.delay);
            self.account.clone()
        }

        fn tracker(&self, _catalog: &Catalog) -> Tracker {
            self.tracker.clone()
        }
    }

    fn catalog() -> Catalog {
        Catalog::new(Language::En)
    }

    fn configured() -> Tracker {
        Tracker::Configured {
            owner: "example-owner".to_owned(),
            repo: "example-tracker".to_owned(),
            project_url: Some("https://github.com/users/example-owner/projects/7".to_owned()),
        }
    }

    /// Each account has its own state, and only a signed-in one has a login; each tracker its own.
    #[test]
    fn each_case_of_the_area_is_its_own_state() {
        let cases = [
            (
                Account::SignedIn {
                    login: "example-owner".to_owned(),
                },
                AccountState::SignedIn,
            ),
            (Account::SignedOut, AccountState::SignedOut),
            (Account::Refused, AccountState::Refused),
            (Account::Missing, AccountState::Missing),
            (
                Account::Unconfirmed {
                    change: Change::Replaced,
                },
                AccountState::Unconfirmed,
            ),
            (Account::Failed, AccountState::Failed),
        ];
        for (account, state) in cases {
            let github = Github::new(
                Told::new(account.clone(), configured(), Duration::ZERO),
                Duration::from_secs(5),
            );
            let view = github.view(&catalog());
            assert_eq!(view.account, state, "{account:?}");
            assert_eq!(view.login.is_some(), state == AccountState::SignedIn);
            assert_eq!(
                view.change,
                (state == AccountState::Unconfirmed).then_some(ProgramChange::Replaced)
            );
            assert_eq!(view.repo.as_deref(), Some("example-owner/example-tracker"));
            assert_eq!(view.tracker, TrackerState::Configured);
        }
        let none = Github::new(
            Told::new(Account::Missing, Tracker::NotConfigured, Duration::ZERO),
            Duration::from_secs(5),
        )
        .view(&catalog());
        assert_eq!(
            (none.tracker, none.repo, none.project_url),
            (TrackerState::NotConfigured, None, None)
        );
        let broken = Github::new(
            Told::new(
                Account::Missing,
                Tracker::Unreadable("line 1\u{202e}: not JSON".to_owned()),
                Duration::ZERO,
            ),
            Duration::from_secs(5),
        )
        .view(&catalog());
        assert_eq!(broken.tracker, TrackerState::Unreadable);
        assert!(
            broken
                .reason
                .as_deref()
                .is_some_and(|reason| !reason.contains('\u{202e}')),
            "the reason is made visible: {broken:?}"
        );
    }

    /// #820: the board's address is whole, however long.
    #[test]
    fn the_board_s_address_is_whole() {
        let long = format!(
            "https://github.com/users/example-owner/projects/7?{}",
            "a".repeat(300)
        );
        let tracker = Tracker::Configured {
            owner: "example-owner".to_owned(),
            repo: "example-tracker".to_owned(),
            project_url: Some(long.clone()),
        };
        let told = Told::new(Account::Missing, tracker, Duration::ZERO);
        let view = Github::new(told, Duration::from_secs(5)).view(&catalog());
        assert_eq!(view.project_url, Some(long));
    }

    /// A gh that does not answer within the wait: the area says it is late at once, without stopping it; the next ask
    /// waits on the same read, so gh started once, and gets its answer.
    #[test]
    fn a_late_gh_is_said_late_and_never_started_twice() {
        let told = Told::new(
            Account::SignedIn {
                login: "example-owner".to_owned(),
            },
            configured(),
            Duration::from_millis(600),
        );
        let github = Github::new(told.clone(), Duration::from_millis(50));
        let started = Instant::now();
        let first = github.view(&catalog());
        assert_eq!(first.account, AccountState::Late);
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "it did not wait for gh"
        );
        assert_eq!(
            first.repo.as_deref(),
            Some("example-owner/example-tracker"),
            "the tracker is read at once"
        );
        let mut second = github.view(&catalog());
        for _ in 0..40 {
            if second.account != AccountState::Late {
                break;
            }
            second = github.view(&catalog());
        }
        assert_eq!(second.account, AccountState::SignedIn);
        assert_eq!(second.login.as_deref(), Some("example-owner"));
        assert_eq!(
            told.started.load(Ordering::SeqCst),
            1,
            "one gh for both asks"
        );
        let third = github.view(&catalog());
        assert_eq!(third.account, AccountState::Late, "a new read, late again");
        // Its gh starts on its own thread, which a loaded machine may run a moment later.
        for _ in 0..200 {
            if told.started.load(Ordering::SeqCst) == 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(told.started.load(Ordering::SeqCst), 2);
    }
}
