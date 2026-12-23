//! The host app of the sessions (#478), under the product's neutral words: whether it is on this machine, a session
//! launched there, and the end of work of its workers. The adapter is the Orca surface of this crate; the app and the
//! composition root name only these.

use std::time::Instant;

use crate::launch::{LaunchError, LaunchRequest, LaunchSurface, Receipt};
use crate::tabs::{EndCall, EndMemory, EndOfWork};
use crate::{Env, Orca, OrcaWorkers};

/// Whether the host app is on this machine, without starting it: its program found as setup finds it.
pub fn host_installed(env: Env) -> bool {
    Orca::new(env).installed()
}

/// A session in the host app, with the arguments of the prototype's launcher, in a workspace of the host.
///
/// # Errors
///
/// As the surface's: before any effect when the host is missing, not reachable or the folder is not its workspace.
pub fn open_host(request: &LaunchRequest, env: Env) -> Result<Receipt, LaunchError> {
    Orca::new(env).launch(request)
}

/// One reading of the end of work of the regia's workers in the host app (R06), until `deadline`.
///
/// # Errors
///
/// When the host does not answer its lists, or refuses a call.
pub fn host_end_of_work(
    setting: EndOfWork,
    memory: &mut EndMemory,
    deadline: Instant,
) -> Result<Vec<EndCall>, String> {
    OrcaWorkers::new().end_of_work(setting, memory, deadline)
}
