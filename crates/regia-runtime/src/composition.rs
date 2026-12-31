//! The resident controller wired to this machine, in one place for whoever starts it (ADR 0001, #821): `controller run`
//! ([`compose`] on its options) and the app ([`crate::console::resident`]). What holds for one holds for the other, and a
//! part added here reaches both.
//!
//! - **The surfaces** follow [`Composition::surface`]: a step, and a session of the chronicler, on the surface itself. A
//!   scheduled chat opens only where its owner sees it, the format's surface: never with `Cli`, whose chat stays to open.
//! - **`Dry`** starts nothing, so it changes nothing either: the resume is recorded and resumes nothing, no message is
//!   sent, the maintenance only counts, and nobody reads the token's expiry.
//! - **The hooks** before a round's precheck, in order: the resume of the sessions the usage limit stopped, then the
//!   scheduled operations.
//! - **The state folder** is the configuration's, for every part: a shadow run changes it there and nowhere else.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use regia_agents::{
    ChatHost, Cli, DryMessenger, Env, Https, LaunchSurface, Messenger, NoChatHost, Policy,
    ProbeConsent, SurfaceKind, UsageProbes, chat_host, messenger,
};
use regia_controller::engine::native::{NativePrecheck, Processes, TrackerFolders, random_id};
use regia_controller::engine::{Folders, Precheck};
use regia_controller::resident::{Config, Console, HostPorts, Resident, Sleep, StopSleep};
use regia_controller::resume::{
    CliResumer, DryResumer, Resume, Resumer, Settings as ResumeSettings, app_sender,
};
use regia_controller::schedule::{
    ChatAgent, ChatSurface, Maintenance, Operations, Source, StoreSchedule, chat_surface_kind,
};
use regia_store::{ManualClock, Store, SystemClock, WallTime};

use crate::{chronicler_of, dossier_dir};

/// What a resident is wired from: its configuration, and what a caller may ask of the parts around it.
pub struct Composition {
    /// The state folder, the rounds, the interval and the options of a tick. Its projects are the chronicler's too, and
    /// its agent the scheduled chats'.
    pub config: Config,
    /// Where the steps start: `Dry` starts nothing.
    pub surface: SurfaceKind,
    /// The instant a run fixes, for every part that reads the time: the state, the ticks, the precheck and the
    /// chronicler's gate. `None` is the machine's clock.
    pub fixed: Option<WallTime>,
    /// The resume of the sessions the usage limit stopped; `None` does not look at them.
    pub resume: Option<ResumeOptions>,
    /// The file of the scheduled operations, in place of the one in `home`.
    pub operations: Option<PathBuf>,
    /// The regia's home, whose configuration has the scheduled operations; `None` has none.
    pub home: Option<PathBuf>,
    /// The flag that asks the resident to stop, looked at during the wait.
    pub stop: Arc<AtomicBool>,
    /// Where its notices go.
    pub console: Arc<dyn Console>,
    pub replaced: Replaced,
}

/// Which sessions the resume looks at, and what one that it cannot resume holds.
#[derive(Debug, Clone, Default)]
pub struct ResumeOptions {
    /// The file of the sessions and folders allowed besides the regia's steps; without it, the one beside the state.
    pub opt_in: Option<PathBuf>,
    /// A session to resume by hand holds only its own project, not the whole round.
    pub only_project: bool,
}

/// The parts of the machine a test replaces: none by default.
#[derive(Default)]
pub struct Replaced {
    pub precheck: Option<Arc<dyn Precheck>>,
    pub folders: Option<Arc<dyn Folders>>,
    /// The clock of the state and the ticks alone: the machine's precheck and chronicler still read the machine's time,
    /// unless the run fixes it.
    pub clock: Option<ManualClock>,
    pub sleep: Option<Arc<dyn Sleep>>,
}

impl Composition {
    /// The machine's resident of `config` on `surface`: the regia's home of this process, its clock, and the resume with
    /// the opt-in beside the state.
    #[must_use]
    pub fn new(
        config: Config,
        surface: SurfaceKind,
        stop: Arc<AtomicBool>,
        console: Arc<dyn Console>,
    ) -> Composition {
        Composition {
            config,
            surface,
            fixed: None,
            resume: Some(ResumeOptions::default()),
            operations: None,
            home: dossier_dir(),
            stop,
            console,
            replaced: Replaced::default(),
        }
    }
}

/// A surface of `kind` on this process's environment, shared by the rounds: the agents' own, which names its surfaces
/// so this crate names none.
fn surface_of(kind: SurfaceKind, env: &Env) -> Arc<dyn LaunchSurface + Send + Sync> {
    Arc::from(regia_agents::surface(kind, env.clone()))
}

/// Where a scheduled chat opens with the steps on `kind`, as the prototype's launcher of chats: nowhere with `cli`,
/// whose session would have nobody in front of it; on nothing with `Dry`; otherwise on the format's surface.
fn chat_kind(kind: SurfaceKind) -> Option<SurfaceKind> {
    match kind {
        SurfaceKind::Dry => Some(SurfaceKind::Dry),
        SurfaceKind::Cli => None,
        _ => chat_surface_kind(),
    }
}

/// The resident of `parts`, whose chronicler takes its agent from `policy`, and whose usage probes ask with `consent`. It
/// reads and writes nothing until it runs.
///
/// # Errors
///
/// A state folder the store refuses.
pub fn compose(
    parts: Composition,
    policy: &Policy,
    consent: ProbeConsent,
) -> Result<Resident, String> {
    let Composition {
        config,
        surface: kind,
        fixed,
        resume,
        operations,
        home,
        stop,
        console,
        replaced,
    } = parts;
    let folder = config.folder.clone();
    let dry = kind == SurfaceKind::Dry;
    let env = Env::of_this_process();
    let chat = chat_kind(kind).map_or(ChatSurface::None, |chat| {
        ChatSurface::Open(surface_of(chat, &env))
    });
    let token_expiry: Option<Arc<dyn Fn() -> Option<String> + Send + Sync>> = (!dry).then(|| {
        let env = env.clone();
        Arc::new(move || UsageProbes::new(consent, env.clone(), Https::new()).claude_token_expiry())
            as Arc<dyn Fn() -> Option<String> + Send + Sync>
    });
    let store = Store::at(&folder).map_err(|error| error.to_string())?;
    let standing = replaced.clock.or_else(|| fixed.map(ManualClock::fixed));
    let (store, clock): (Store, Arc<dyn regia_store::Clock>) = match standing {
        Some(clock) => (store.with_clock(clock.clone()), Arc::new(clock)),
        None => (store, Arc::new(SystemClock)),
    };
    let agent = ChatAgent {
        service: config.options.service,
        model: config.options.model.clone(),
        effort: config.options.effort,
    };
    let ports = HostPorts {
        store: store.clone(),
        clock,
        sleep: replaced
            .sleep
            .unwrap_or_else(|| Arc::new(StopSleep::new(Arc::clone(&stop)))),
        precheck: replaced.precheck.unwrap_or_else(|| {
            Arc::new(NativePrecheck {
                fixed,
                folder: Some(folder.clone()),
            })
        }),
        folders: replaced.folders.unwrap_or_else(|| {
            Arc::new(TrackerFolders {
                folder: Some(folder.clone()),
            })
        }),
        liveness: Arc::new(Processes::new()),
        surface: surface_of(kind, &env),
        ids: Arc::new(random_id),
        consent,
        token_expiry,
        console,
        stop,
    };
    // The chronicler's sessions start where the steps' do: on nothing, for a run that starts nothing (#493).
    let chronicler = chronicler_of(
        policy,
        surface_of(kind, &env),
        &folder,
        fixed,
        config.options.projects.clone(),
    );
    let pid = config.pid;
    let mut resident = Resident::new(config, ports);
    if let Some(options) = resume {
        resident =
            resident.with_before_precheck(Box::new(resume_of(options, &folder, &env, dry, pid)));
    }
    let state = Arc::new(StoreSchedule::new(store, resident.holder().clone()));
    let source = operations.map_or_else(|| Source::of_home(home.as_deref()), Source::File);
    // A run that starts nothing changes nothing: its maintenance only counts (#471).
    let maintenance = if dry {
        Maintenance::live(&folder).always_dry()
    } else {
        Maintenance::live(&folder)
    };
    let operations = Operations::new(source, state, chat)
        .with_home(home)
        .with_agent(agent)
        .with_maintenance(maintenance)
        .with_chronicler(chronicler);
    Ok(resident.with_before_precheck(Box::new(operations)))
}

/// The resume of the sessions the usage limit stopped (#470), on the state folder `folder`. A run that starts nothing
/// resumes nothing, asks no app and sends no message: a session the regia did not start stays the owner's. A session of
/// the app is woken by a message from the app's own label (#576).
fn resume_of(options: ResumeOptions, folder: &Path, env: &Env, dry: bool, pid: u32) -> Resume {
    let (resumer, host, messenger): (Arc<dyn Resumer>, Arc<dyn ChatHost>, Arc<dyn Messenger>) =
        if dry {
            (
                Arc::new(DryResumer),
                Arc::new(NoChatHost),
                Arc::new(DryMessenger),
            )
        } else {
            (
                Arc::new(CliResumer::new(
                    Cli::new(env.clone()).with_state(folder.to_path_buf()),
                )),
                Arc::from(chat_host()),
                Arc::from(messenger()),
            )
        };
    let settings = ResumeSettings {
        opt_in: options.opt_in,
        only_project: options.only_project,
        sender: Some(app_sender()),
    };
    Resume::new(folder, env.clone(), resumer, host)
        .with_settings(settings)
        .with_messenger(messenger)
        .with_pid(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `test_il_lanciatore_di_chat_dipende_dall_adapter`: the fake launcher's chat starts nothing, the `cli` one opens no
    /// chat, and with every other launcher the chat is on the format's surface, never on `auto`, whose fallback is a
    /// session with nobody in front (which surface that is, is a case of `tests/controller_schedule.rs`).
    #[test]
    fn the_chat_s_surface_follows_the_launcher() {
        assert_eq!(chat_kind(SurfaceKind::Dry), Some(SurfaceKind::Dry));
        assert_eq!(chat_kind(SurfaceKind::Cli), None);
        let chat = chat_surface_kind().expect("the format's surface of a chat");
        assert!(!matches!(
            chat,
            SurfaceKind::Auto | SurfaceKind::Cli | SurfaceKind::Dry
        ));
        for kind in SurfaceKind::ALL
            .into_iter()
            .filter(|kind| !matches!(kind, SurfaceKind::Cli | SurfaceKind::Dry))
        {
            assert_eq!(chat_kind(kind), Some(chat), "{kind:?}");
        }
    }
}
