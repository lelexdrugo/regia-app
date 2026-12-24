//! The GitHub area of the app's settings, read only: the account `gh` signed in with, and the tracker of this
//! machine's configuration. Of the account only its login comes out: never a token, its kind or its scopes, and
//! nothing of what gh printed, which can name them.
//!
//! - The account is `gh api user`, through `regia-exec` with the product's usual limit. Whoever waits for the answer
//!   decides how long to wait; gh itself is never stopped short, because a gh stopped while it renews its sign-in
//!   can lose it.
//! - A gh that the check of the confirmed programs would refuse is not started: the area says it is not confirmed,
//!   and the check's last refusal stays the last start the owner or the controller asked for.

use std::path::Path;

use regia_core::{TrackerConfigV1, V1Error};
use regia_exec::confirmed::{self, Change, Confirmed};
use regia_exec::{Args, ExecError, Output, Pin, Program};
use regia_i18n::Catalog;
use regia_identity::{config_dir, state_dir};

use crate::dossier_dir;

/// What gh says of its account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Account {
    /// The account gh signed in with: its login, as GitHub gives it.
    SignedIn { login: String },
    /// gh has no account on this machine: its own exit for an authentication it needs.
    SignedOut,
    /// gh has an account and GitHub refused it: an expired or revoked sign-in (HTTP 401).
    Refused,
    /// gh is not on this machine, or not where its variable says.
    Missing,
    /// gh is not confirmed: the app does not start it, and the read neither.
    Unconfirmed { change: Change },
    /// gh answered something else, or did not start: nothing of what it printed is kept.
    Failed,
}

/// `gh api user`: the account's own data, of which only the login is read.
fn user() -> Args {
    Args::new().word("api").word("user")
}

/// A login of GitHub: letters, digits and dashes, at most 39. Anything else is not one, and is not shown.
fn login_of(stdout: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(stdout).ok()?;
    let login = value.get("login")?.as_str()?;
    let fits = !login.is_empty()
        && login.len() <= 39
        && login.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    fits.then(|| login.to_owned())
}

/// The account from the run of [`user`]: its exit, and the login it printed. gh's stderr is read only for the status
/// of GitHub's answer, never kept.
#[must_use]
pub fn account_of(run: Result<Output, ExecError>) -> Account {
    match run {
        Err(ExecError::Unconfirmed { change, .. }) => Account::Unconfirmed { change },
        Err(ExecError::NotFound { .. } | ExecError::NotAFile { .. }) => Account::Missing,
        Err(_) => Account::Failed,
        Ok(output) => match output.status.code() {
            Some(0) => login_of(&output.stdout)
                .map_or(Account::Failed, |login| Account::SignedIn { login }),
            Some(4) => Account::SignedOut,
            _ if String::from_utf8_lossy(&output.stderr).contains("HTTP 401") => Account::Refused,
            _ => Account::Failed,
        },
    }
}

/// The account of `gh`, judged first against `held`, the confirmations the check holds while it is on.
#[must_use]
pub fn account_with(gh: Result<Pin, ExecError>, held: Option<&[Confirmed]>) -> Account {
    let gh = match gh {
        Ok(gh) => gh,
        Err(error) => return account_of(Err(error)),
    };
    if let Some(change) = held.and_then(|held| confirmed::judge(held, &gh)) {
        return Account::Unconfirmed { change };
    }
    account_of(gh.launch(user(), &regia_exec::neutral_folder()).run())
}

/// The account of this machine's gh, as the crates resolve it, with the check's confirmations.
#[must_use]
pub fn account() -> Account {
    let held = confirmed::held();
    account_with(Pin::resolve(Program::Gh), held.as_deref())
}

/// What the configuration says of the tracker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tracker {
    Configured {
        owner: String,
        repo: String,
        /// The Project's page, when the configuration has it. Its title is not there.
        project_url: Option<String>,
    },
    /// No configuration on this machine nor in the dossier: `init` has not run here.
    NotConfigured,
    /// A configuration that does not read, or that names another tracker than the app's anchor: why, in the
    /// catalog's language.
    Unreadable(String),
}

/// The tracker of the configuration found in `state`, `dossier` and `config`, as every command finds it.
#[must_use]
pub fn tracker_in(
    state: Option<&Path>,
    dossier: Option<&Path>,
    config: Option<&Path>,
    catalog: &Catalog,
) -> Tracker {
    match TrackerConfigV1::load(state, dossier, config) {
        Ok(config) => Tracker::Configured {
            owner: config.owner,
            repo: config.repo,
            project_url: config.project_url,
        },
        Err(V1Error::Missing(_)) => Tracker::NotConfigured,
        Err(error) => Tracker::Unreadable(crate::config_message(&error, catalog)),
    }
}

/// The tracker of this machine's configuration.
#[must_use]
pub fn tracker(catalog: &Catalog) -> Tracker {
    tracker_in(
        state_dir().as_deref(),
        dossier_dir().as_deref(),
        config_dir().as_deref(),
        catalog,
    )
}
