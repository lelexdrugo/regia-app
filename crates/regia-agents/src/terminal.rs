//! The system's terminal on a task's folder (#478, R10 of the dossier's inventory): the agent's program as setup finds
//! it, started in a window of the system's terminal, interactive and with its own permissions, for a session the owner
//! leads. The caller puts the prompt on the clipboard: it never reaches the terminal's arguments.
//!
//! The terminal outlives the app: it starts as the sessions with no interface do, detached and out of the app's job
//! where the job allows it, with nothing on its input and its output in a log of the state folder.

use std::path::Path;

use regia_exec::terminal::{self, System};
use regia_exec::{AbsolutePath, Pin, Program};

use crate::cli::{Files, steps_folder};
use crate::launch::{Label, resolved_folder};
use crate::{AgentService, Env, ServiceId};

/// The label of the terminals' logs in the state folder.
const LABEL: &str = "terminal";

/// What the terminal did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalOpened {
    /// The agent started in it. On macOS it did not: [`TerminalOpened::command`] is what the owner types.
    pub starts_the_agent: bool,
    /// The agent's program, by its name: what starts it by hand.
    pub command: String,
}

/// The terminal of this system on `folder`, with `service`'s agent started in it where the system allows it. `state`
/// is the state folder of the logs, this process's when `None`.
///
/// # Errors
///
/// The agent or the terminal not found, a folder that is not one, a path the terminal would misread, or a start that
/// failed: nothing runs then.
pub fn open_terminal(
    service: ServiceId,
    folder: &Path,
    env: &Env,
    state: Option<&Path>,
) -> Result<TerminalOpened, String> {
    open_with(
        System::this(),
        service,
        folder,
        state,
        &AgentService::known(service)
            .detect()
            .map_err(|error| error.to_string())?,
        &Pin::resolve(Program::Terminal).map_err(|error| error.to_string())?,
        env,
    )
}

/// [`open_terminal`] with the agent's pin, the terminal's and the system given: a test's fakes.
pub fn open_with(
    system: System,
    service: ServiceId,
    folder: &Path,
    state: Option<&Path>,
    agent: &Pin,
    terminal: &Pin,
    _env: &Env,
) -> Result<TerminalOpened, String> {
    // The terminal is not a guarded program, and the agent is only its argument: in the app, an agent the owner has
    // not confirmed does not start through it either (threat model T06).
    regia_exec::confirmed::check(agent).map_err(|error| error.to_string())?;
    let folder = resolved_folder(folder).map_err(|error| error.to_string())?;
    let absolute = |path: &Path| AbsolutePath::new(path).map_err(|error| error.to_string());
    let opening = terminal::open(
        system,
        &absolute(agent.path())?,
        agent.through_batch(),
        &absolute(&folder)?,
    )
    .map_err(|error| error.to_string())?;
    let state = state
        .map(Path::to_path_buf)
        .or_else(regia_identity::state_dir);
    let label = Label::parse(LABEL).map_err(|error| error.to_string())?;
    let files = Files::reserve(
        &steps_folder(state.as_deref(), &label).map_err(|error| error.to_string())?,
        "",
    )
    .map_err(|error| error.to_string())?;
    // Dropped at once: nothing kills the terminal when its handle goes, and the app does not follow it.
    terminal
        .launch(opening.args, &folder)
        .detach(&files.prompt, &files.log)
        .map_err(|error| error.to_string())?;
    let command = agent.path().file_stem().map_or_else(
        || service.id().to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    Ok(TerminalOpened {
        starts_the_agent: opening.starts_the_agent,
        command,
    })
}
