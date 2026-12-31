#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(all(feature = "smoke", not(debug_assertions)))]
compile_error!(
    "the smoke feature lets the webview write a file and quit the app: never in a release build"
);

#[cfg(all(feature = "smoke", feature = "measure"))]
compile_error!("smoke and measure are two builds: a smoke run is not the app as it ships");

mod console;
mod controller;
mod dailies;
mod daily;
mod decide;
mod github;
mod ipc;
mod levers;
mod links;
#[cfg(feature = "measure")]
mod measure;
mod moviola;
mod navigation;
mod programs;
mod session;
mod settings;
mod setup;
#[cfg(feature = "smoke")]
mod smoke;
#[cfg_attr(
    feature = "smoke",
    expect(
        dead_code,
        reason = "a smoke run has no icon: only `refresh` runs, and finds none"
    )
)]
mod tray;
mod update;

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use regia_core::{Brief, BriefOptions};
use regia_i18n::Catalog;
use regia_runtime::console::Wiring;
use regia_runtime::{BriefError, MachineReader, config_message, load_queue};
use tauri::webview::NewWindowResponse;
use tauri::{
    AppHandle, Manager, RunEvent, Runtime, State, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

use crate::console::ConsoleReads;
use crate::controller::{Confirm as _, ControllerHost, Machine, Native};
use crate::daily::Dailies;
use crate::decide::Decisions;
use crate::ipc::{AppInfo, BriefView, MachineSectionsView, UpdateCheck};
use crate::levers::Levers;
use crate::links::Links;
use crate::moviola::Moviola;
use crate::navigation::AppOrigin;
use crate::programs::Programs;
use crate::session::Sessions;
use crate::settings::{Login, Settings, SettingsChange, Store};

/// Where gh is downloaded: the page the setup's step of the programs opens when it is missing (#820).
const GH_URL: &str = "https://cli.github.com/";

/// Product, version, language and system. The webview renders the catalog itself, with Fluent: this
/// tells it which language.
#[tauri::command]
fn get_app_info(
    store: State<'_, Store>,
    sessions: State<'_, Sessions>,
    setup: State<'_, setup::Setup>,
) -> AppInfo {
    #[cfg(feature = "measure")]
    measure::slow_page();
    AppInfo {
        product_name: regia_identity::PRODUCT_NAME.to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        language: store.load().speaks().tag().to_owned(),
        os: std::env::consts::OS.to_owned(),
        smoke: cfg!(feature = "smoke"),
        host: sessions.host_installed(),
        configured: setup.configured(),
        gh_url: GH_URL.to_owned(),
    }
}

/// The check for updates (#812, #834): the webview runs it at start and from Settings. A newer release is
/// downloaded in the background and waits for `install_update`.
#[tauri::command]
async fn check_for_update<R: Runtime>(app: AppHandle<R>) -> UpdateCheck {
    update::check(app).await
}

/// «Restart to update» (#834): installs the release `check_for_update` downloaded, after the plugin has verified
/// it, and starts the app again. Takes nothing: what is installed is the core's choice, never the webview's.
#[tauri::command]
async fn install_update<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    update::install(app).await
}

/// The brief's first phase (#450, round 2): the queue, from the tracker's open issues, and what the controller left.
/// Runs off the main thread: reading the tracker takes seconds. The sections of this machine come after, from
/// `get_machine_sections`, which reads them from what this read kept. «Done today» comes from the decisions' journal, and so
/// does what leaves the queue: a task whose answer this read was too early to know (#968).
#[tauri::command(async)]
fn get_brief(
    store: State<'_, Store>,
    decisions: State<'_, Decisions>,
    machine: State<'_, MachineRead>,
    programs: State<'_, Programs>,
) -> Result<BriefView, String> {
    // The first brief waits for the owner's answer about the programs it starts (threat model T06), at most ten
    // minutes: after a no, it hears why its read was refused.
    programs.wait_settled(std::time::Duration::from_secs(600));
    let began = jiff::Timestamp::now();
    let mut done = Vec::new();
    let read = load_queue(&BriefOptions::default()).map(|(mut brief, reader)| {
        machine.keep(reader);
        decisions.settle(&mut brief, began);
        done = decisions.today(&brief);
        brief
    });
    let mut view = brief_view(read, &store)?;
    view.done_today = done;
    #[cfg(feature = "measure")]
    measure::slow_brief();
    Ok(view)
}

/// The brief's second phase (#450, round 2): the dossiers' warnings and the commitments outside the tracker, read
/// from the issues the last `get_brief` read, never listed again. They take the git of every dossier and the checks'
/// reads, so the queue is on screen first. Without a `get_brief` before it, the error says so and nothing is read. What
/// the checks could not look at comes with the sections, by its cause (#932); the notes beside them are the CLI's words.
#[tauri::command(async)]
fn get_machine_sections(machine: State<'_, MachineRead>) -> Result<MachineSectionsView, String> {
    let reader = machine.last().ok_or_else(|| {
        "the brief's queue was not read: nothing to read the rest from".to_owned()
    })?;
    let (sections, _) = reader.read();
    Ok(MachineSectionsView::from(&sections))
}

/// What the last `get_brief` read, for `get_machine_sections`: a new queue takes the place of the old one, and a read
/// of the rest may run as often as the webview asks, each from the queue it follows.
#[derive(Default)]
struct MachineRead(Mutex<Option<Arc<MachineReader>>>);

impl MachineRead {
    fn keep(&self, reader: MachineReader) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(reader));
    }

    fn last(&self) -> Option<Arc<MachineReader>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The brief for the webview, or what it hears of a read that failed: an error of the tracker's configuration, such
/// as a `tracker.json` that does not match the anchor, in the catalog's words and in the language the app speaks
/// (`Settings::speaks`), read only then; any other as it is. The pattern of the moviola's `said`, for the brief's own
/// error (#767, #750/V3); the CLI says it in the system's language.
fn brief_view(read: Result<Brief, BriefError>, store: &Store) -> Result<BriefView, String> {
    read.map(|brief| BriefView::from(&brief))
        .map_err(|error| match error {
            BriefError::Format(error) => {
                config_message(&error, &Catalog::new(store.load().speaks()))
            }
            other => other.to_string(),
        })
}

/// The direction, the density and the language chosen in the app (`settings.rs`).
#[tauri::command]
fn get_settings(store: State<'_, Store>) -> Settings {
    store.load()
}

/// Saves the fields of `settings` and answers what is saved. The window's own colour and title bar follow the
/// direction. «Open at login» changes the system's list of programs too, after the file is saved: when the system
/// refuses, the file goes back to what it said, and the webview hears why. Opening the app never turns the controller
/// on (`ControllerHost::boot`). The principal is the one sensitive field (threat model §3.4, §3.8): the core
/// asks the system's confirmation with its own summary first, and without a «yes» nothing at all is written. Off the
/// main thread, since the confirmation waits for the owner; two changes never interleave.
#[tauri::command(async)]
fn set_settings<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    store: State<'_, Store>,
    login: State<'_, Login>,
    host: State<'_, ControllerHost>,
    levers: State<'_, Levers>,
    settings: SettingsChange,
) -> Result<Settings, String> {
    let _writing = store.writing();
    if let Some(service) = settings.principal {
        let confirm: Arc<dyn controller::Confirm> = host
            .confirm_override()
            .unwrap_or_else(|| Arc::new(Native { app: app.clone() }));
        levers::change_principal(
            store.dir(),
            service,
            confirm.as_ref(),
            &Catalog::new(store.load().speaks()),
            &levers,
        )?;
    }
    let (asked, before) = (settings.open_at_login, store.load().open_at_login);
    let saved = store.change(settings)?;
    if let Some(on) = asked
        && let Err(error) = login.set(&app, on)
    {
        let _ = store.change(SettingsChange {
            open_at_login: Some(before),
            ..SettingsChange::default()
        });
        return Err(error);
    }
    // Cosmetic: the page has its colours already, and a system that cannot change these keeps the old ones.
    let _ = window.set_background_color(Some(saved.direction.ground()));
    let _ = window.set_theme(Some(saved.direction.theme()));
    Ok(saved)
}

/// The folder of the settings file: the user's configuration folder, or in a smoke run the folder of its
/// report, which `app-smoke` makes for each run, so a test never reads or writes the user's settings.
fn settings_dir() -> Option<PathBuf> {
    #[cfg(feature = "smoke")]
    let dir = std::env::var_os(regia_identity::env_var("SMOKE_OUT"))
        .and_then(|out| PathBuf::from(out).parent().map(PathBuf::from));
    #[cfg(not(feature = "smoke"))]
    let dir = regia_identity::config_dir();
    dir
}

/// How long the app goes on trying to open its window on Windows, and the pause between two attempts (#895): the
/// folder where WebView2 keeps its data can still be held for a moment by the app that was there before.
const OPENING_LIMIT: Duration = Duration::from_secs(10);
const OPENING_PAUSE: Duration = Duration::from_millis(250);

/// How the process ends when the app did not open. A smoke run has its own 1 and 2 (`smoke.rs`).
const NOT_OPENED: i32 = 3;

/// Tries `open` until it works, `pause` apart, while `again` says of its error that another attempt can end otherwise;
/// none starts after `limit`. The last attempt's error, when none works.
fn persist<T, E>(
    limit: Duration,
    pause: Duration,
    again: impl Fn(&E) -> bool,
    mut open: impl FnMut() -> Result<T, E>,
) -> Result<T, E> {
    let start = Instant::now();
    loop {
        match open() {
            Err(error) if start.elapsed() + pause < limit && again(&error) => {
                std::thread::sleep(pause);
            }
            outcome => return outcome,
        }
    }
}

/// Opens the main window; on Windows, more than once if it has to ([`OPENING_LIMIT`]). Without WebView2 there is one
/// attempt: no other would end otherwise, and Tauri shows its own message at each. Every attempt makes a window and,
/// when it fails, takes it away: from the second on it is a hidden one, shown once it is whole, so nothing flashes on
/// the screen meanwhile.
fn open_main_window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let limit = if cfg!(windows) {
        OPENING_LIMIT
    } else {
        Duration::ZERO
    };
    let mut attempts = 0;
    let window = persist(
        limit,
        OPENING_PAUSE,
        |error| !without_webview2(error),
        || {
            attempts += 1;
            let made = main_window(app, attempts == 1);
            if let (1, Err(error)) = (attempts, &made) {
                say(&format!(
                    "the window did not open at the first attempt: {error}"
                ));
            }
            made
        },
    )?;
    if attempts > 1 {
        window.show()?;
    }
    Ok(())
}

/// The main window keeps its size and title in `tauri.conf.json`, where `create: false` leaves it to this
/// function: the two handlers that keep the webview inside the app exist only on the builder (V09). Its
/// colour is the saved direction's ground from the start, so the frame before the page is not white.
fn main_window<R: Runtime>(app: &AppHandle<R>, shown: bool) -> tauri::Result<WebviewWindow<R>> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "main")
        .cloned();
    let config = config.expect("tauri.conf.json declares the main window");
    let direction = app.state::<Store>().load().direction;
    let origin = AppOrigin::current();
    let window = WebviewWindowBuilder::from_config(app, &config)?
        .visible(shown && config.visible)
        .background_color(direction.ground())
        .theme(Some(direction.theme()))
        .on_navigation(move |url| origin.allows(url))
        .on_new_window(|_, _| NewWindowResponse::Deny);
    #[cfg(feature = "measure")]
    let window = window.initialization_script(measure::SCRIPT);
    window.build()
}

/// What the app manages besides its settings and the moviola: the controller, the console's slow reads, and the
/// app's entry among the programs opened at login (#481).
struct Console {
    host: ControllerHost,
    reads: ConsoleReads,
    login: Login,
}

impl Console {
    /// The machine's: the resident of `controller run` and its reads. Its folder is the settings', so a smoke run's
    /// is the run's own.
    #[cfg(not(feature = "smoke"))]
    fn of_this_machine() -> Console {
        Console {
            host: ControllerHost::new(
                Arc::new(Machine {
                    wiring: Wiring::Live,
                }),
                settings_dir(),
            ),
            reads: ConsoleReads::new(Arc::new(console::MachineReads), true),
            login: Login::system(),
        }
    }

    /// A smoke run's: a resident that starts nothing, a confirmation that always says no, so the controller never
    /// turns on there, no slow read, and a login list the system never hears of.
    #[cfg(feature = "smoke")]
    fn of_this_machine() -> Console {
        let host = ControllerHost::new(
            Arc::new(Machine {
                wiring: Wiring::Dry,
            }),
            settings_dir(),
        );
        Console {
            host: host.with_confirm(Arc::new(controller::Refuse)),
            reads: ConsoleReads::new(Arc::new(console::QuietReads), true),
            login: Login::answered(|_| {
                Err("a smoke run does not change the programs opened at login".to_owned())
            }),
        }
    }
}

/// The decisions of this machine (#477): its tracker, its clipboard, and the journal in the settings' folder. A smoke
/// run's read no tracker, never touch the clipboard, and their confirmation says no.
#[cfg(not(feature = "smoke"))]
fn decisions_of_this_machine() -> Decisions {
    Decisions::new(
        Arc::new(decide::MachineDesk),
        Arc::new(decide::SystemClipboard::default()),
        settings_dir(),
    )
}

#[cfg(feature = "smoke")]
fn decisions_of_this_machine() -> Decisions {
    Decisions::new(
        Arc::new(decide::UnwiredDesk),
        Arc::new(decide::NoClipboard),
        settings_dir(),
    )
    .with_confirm(Arc::new(controller::Refuse))
}

/// The dailies of this machine (#479): its tracker, its dossiers and the regia's home. A smoke run's read nothing and
/// write no note.
#[cfg(not(feature = "smoke"))]
fn dailies_of_this_machine() -> Dailies {
    Dailies::new(Arc::new(daily::MachineSource))
}

#[cfg(feature = "smoke")]
fn dailies_of_this_machine() -> Dailies {
    Dailies::new(Arc::new(daily::UnwiredSource))
}

/// The sessions and the ideas of this machine (#478): its tracker, its agents, its terminal, its clipboard, and the
/// records in the settings' folder. A smoke run's start nothing and write nothing: their confirmation says no, and their
/// folder picker chooses none.
#[cfg(not(feature = "smoke"))]
fn sessions_of_this_machine() -> Sessions {
    Sessions::new(
        Arc::new(session::MachineSessions),
        Arc::new(decide::SystemClipboard::default()),
        settings_dir(),
    )
}

#[cfg(feature = "smoke")]
fn sessions_of_this_machine() -> Sessions {
    Sessions::new(
        Arc::new(session::UnwiredSessions),
        Arc::new(decide::NoClipboard),
        settings_dir(),
    )
    .with_confirm(Arc::new(controller::Refuse))
    .with_picker(Arc::new(session::first::NoPicker))
}

/// The levers of this machine: its dossier's policy, its state folder, its usage probes and its tracker. A smoke
/// run's keep the policy in the run's own folder and read no probe and no tracker; a test's have no folder.
#[cfg(not(any(test, feature = "smoke")))]
fn levers_of_this_machine() -> Levers {
    Levers::new(Arc::new(levers::MachineLevers))
}

#[cfg(feature = "smoke")]
fn levers_of_this_machine() -> Levers {
    Levers::new(Arc::new(levers::UnwiredLevers {
        folder: settings_dir(),
    }))
}

#[cfg(all(test, not(feature = "smoke")))]
fn levers_of_this_machine() -> Levers {
    Levers::new(Arc::new(levers::UnwiredLevers { folder: None }))
}

/// The GitHub area of this machine: its gh and its tracker's configuration. A smoke run's reads neither; a test's
/// account is gh not found, and its tracker none.
#[cfg(not(any(test, feature = "smoke")))]
fn github_of_this_machine() -> github::Github {
    github::Github::new(Arc::new(github::MachineGithub), github::WAIT)
}

#[cfg(feature = "smoke")]
fn github_of_this_machine() -> github::Github {
    github::Github::new(Arc::new(github::UnwiredGithub), github::WAIT)
}

#[cfg(all(test, not(feature = "smoke")))]
fn github_of_this_machine() -> github::Github {
    struct Nothing;
    impl github::GithubSource for Nothing {
        fn account(&self) -> regia_runtime::github::Account {
            regia_runtime::github::Account::Missing
        }
        fn tracker(&self, _catalog: &Catalog) -> regia_runtime::github::Tracker {
            regia_runtime::github::Tracker::NotConfigured
        }
    }
    github::Github::new(Arc::new(Nothing), github::WAIT)
}

/// The links of this machine (#820): its browser, and the system's window before a page outside github.com. A smoke run's
/// opens no browser, and its window says no.
#[cfg(not(any(test, feature = "smoke")))]
fn links_of_this_machine() -> Links {
    Links::new(Arc::new(links::SystemBrowser))
}

#[cfg(all(feature = "smoke", not(test)))]
fn links_of_this_machine() -> Links {
    Links::new(Arc::new(links::NoBrowser)).with_confirm(Arc::new(controller::Refuse))
}

#[cfg(test)]
fn links_of_this_machine() -> Links {
    Links::new(Arc::new(links::NoBrowser))
}

/// The guided setup of this machine (#483): its folders, its gh and the system's window. A smoke run's are the run's
/// own folders and its fake gh, and its window says yes, so `app-smoke` sees the writes; a test's read a machine of
/// their own under `target/`, with no gh.
#[cfg(not(any(test, feature = "smoke")))]
fn setup_of_this_machine() -> setup::Setup {
    setup::Setup::new(Arc::new(setup::MachineSetup))
}

#[cfg(all(feature = "smoke", not(test)))]
fn setup_of_this_machine() -> setup::Setup {
    setup::Setup::new(Arc::new(setup::MachineSetup)).with_confirm(Arc::new(controller::Agree))
}

#[cfg(test)]
fn setup_of_this_machine() -> setup::Setup {
    setup::tests::quiet()
}

/// The dailies' chat of this machine: its regia's home, its state folder and the chats' host. A smoke run's and a
/// test's read no home and start nothing.
#[cfg(not(any(test, feature = "smoke")))]
fn dailies_chat_of_this_machine() -> dailies::DailiesChat {
    dailies::DailiesChat::new(Arc::new(dailies::MachineDailies))
}

#[cfg(any(test, feature = "smoke"))]
fn dailies_chat_of_this_machine() -> dailies::DailiesChat {
    dailies::DailiesChat::new(Arc::new(dailies::UnwiredDailies))
}

#[cfg(test)]
impl Console {
    /// A test's: the host on a stand of its own under `target/`, never the machine's state, whose confirmation says
    /// no; no slow read; no list of programs opened at login.
    fn quiet() -> Console {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let stand = Arc::new(controller::tests::Stand::new(&format!(
            "app-{}",
            NEXT.fetch_add(1, Ordering::SeqCst)
        )));
        let login =
            Login::answered(|_| Err("a test has no list of programs opened at login".to_owned()));
        Console::of(&stand, controller::tests::Answer::new(false), login)
    }

    /// The host on `stand`, whose native confirmation `answer` stands in for; no slow read; `login` in place of the
    /// system's list of programs opened at login.
    fn of(
        stand: &Arc<controller::tests::Stand>,
        answer: Arc<controller::tests::Answer>,
        login: Login,
    ) -> Console {
        Console {
            host: stand.host().with_confirm(answer),
            reads: ConsoleReads::new(Arc::new(console::QuietReads), false),
            login,
        }
    }
}

/// The state the app manages, the host's and the commands': what `builder` hands to Tauri.
struct Managed {
    store: Store,
    moviola: Moviola,
    console: Console,
    decisions: Decisions,
    dailies: Dailies,
    sessions: Sessions,
    programs: Programs,
    links: Links,
}

/// The updater plugin is registered for the core alone: no capability grants `updater:*`, so the ACL refuses
/// its four commands to the webview (threat model §3.9), and `update.rs` calls it from Rust. Its default
/// version comparator stays: none is set, so a lower or equal version is never offered (§3.10 point 5). The
/// autostart plugin likewise: no capability grants `autostart:*` (V03), and `set_settings` calls it from Rust.
fn builder<R: Runtime>(builder: tauri::Builder<R>, state: Managed) -> tauri::Builder<R> {
    let Managed {
        store,
        moviola,
        console,
        decisions,
        dailies,
        sessions,
        programs,
        links,
    } = state;
    let builder = builder
        .manage(store)
        .manage(programs)
        .manage(moviola)
        .manage(console.host)
        .manage(console.reads)
        .manage(console.login)
        .manage(decisions)
        .manage(dailies)
        .manage(MachineRead::default())
        .manage(sessions)
        .manage(links)
        .manage(levers_of_this_machine())
        .manage(dailies_chat_of_this_machine())
        .manage(github_of_this_machine())
        .manage(setup_of_this_machine())
        .manage(update::Pending::default())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ));
    #[cfg(feature = "smoke")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        get_app_info,
        check_for_update,
        install_update,
        get_brief,
        moviola::list_projects,
        moviola::get_timeline,
        moviola::get_snapshot,
        moviola::get_story,
        get_settings,
        set_settings,
        console::get_controller_status,
        console::set_controller_state,
        console::release_session,
        console::get_console_feed,
        decide::get_task,
        decide::decide_gate,
        decide::defer_gate,
        decide::copy_context_pack,
        links::open_external_link,
        daily::get_daily,
        daily::close_daily,
        get_machine_sections,
        session::leave_idea,
        session::first::run_first_project_step,
        session::get_session,
        session::open_session,
        session::get_session_transcript,
        session::stop_session,
        session::list_sessions,
        levers::get_levers,
        levers::get_project_levers,
        levers::set_project_levers,
        levers::set_budget_levers,
        dailies::get_dailies_schedule,
        dailies::set_dailies_schedule,
        dailies::start_dailies,
        dailies::get_dailies_file,
        programs::get_programs,
        programs::confirm_programs,
        github::get_github,
        setup::get_setup_status,
        setup::run_setup_step,
        smoke::smoke_report,
        smoke::smoke_corpus,
        smoke::smoke_capture
    ]);
    #[cfg(feature = "measure")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        get_app_info,
        check_for_update,
        install_update,
        get_brief,
        moviola::list_projects,
        moviola::get_timeline,
        moviola::get_snapshot,
        moviola::get_story,
        get_settings,
        set_settings,
        console::get_controller_status,
        console::set_controller_state,
        console::release_session,
        console::get_console_feed,
        decide::get_task,
        decide::decide_gate,
        decide::defer_gate,
        decide::copy_context_pack,
        links::open_external_link,
        daily::get_daily,
        daily::close_daily,
        get_machine_sections,
        session::leave_idea,
        session::first::run_first_project_step,
        session::get_session,
        session::open_session,
        session::get_session_transcript,
        session::stop_session,
        session::list_sessions,
        levers::get_levers,
        levers::get_project_levers,
        levers::set_project_levers,
        levers::set_budget_levers,
        dailies::get_dailies_schedule,
        dailies::set_dailies_schedule,
        dailies::start_dailies,
        dailies::get_dailies_file,
        programs::get_programs,
        programs::confirm_programs,
        github::get_github,
        setup::get_setup_status,
        setup::run_setup_step,
        measure::measure_mark
    ]);
    #[cfg(not(any(feature = "smoke", feature = "measure")))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        get_app_info,
        check_for_update,
        install_update,
        get_brief,
        moviola::list_projects,
        moviola::get_timeline,
        moviola::get_snapshot,
        moviola::get_story,
        get_settings,
        set_settings,
        console::get_controller_status,
        console::set_controller_state,
        console::release_session,
        console::get_console_feed,
        decide::get_task,
        decide::decide_gate,
        decide::defer_gate,
        decide::copy_context_pack,
        links::open_external_link,
        daily::get_daily,
        daily::close_daily,
        get_machine_sections,
        session::leave_idea,
        session::first::run_first_project_step,
        session::get_session,
        session::open_session,
        session::get_session_transcript,
        session::stop_session,
        session::list_sessions,
        levers::get_levers,
        levers::get_project_levers,
        levers::set_project_levers,
        levers::set_budget_levers,
        dailies::get_dailies_schedule,
        dailies::set_dailies_schedule,
        dailies::start_dailies,
        dailies::get_dailies_file,
        programs::get_programs,
        programs::confirm_programs,
        github::get_github,
        setup::get_setup_status,
        setup::run_setup_step
    ]);
    builder
}

/// Closing the main window while the controller is on or paused hides it, and the controller goes on in the
/// notification area (ADR 0002); the first time, a native message says so. Off, or without an icon (a smoke run, a
/// system without a notification area), the window closes and the app exits.
fn close_to_tray<R: Runtime>(window: &tauri::Window<R>, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let app = window.app_handle();
    if !hides_on_close(
        window.label(),
        app.tray_by_id(tray::ID).is_some(),
        app.state::<ControllerHost>().keeps_running(),
    ) {
        return;
    }
    api.prevent_close();
    let _ = window.hide();
    if app.state::<ControllerHost>().first_close() {
        // Off the main thread: the message waits for its answer, and the main thread shows it.
        let app = app.clone();
        std::thread::spawn(move || {
            let words = Catalog::new(app.state::<Store>().load().speaks());
            Native { app: app.clone() }.tell(
                &words.message("console-confirm-title"),
                &words.message("console-close-told"),
            );
        });
    }
}

/// Whether closing the window `label` hides it: the main window, while the controller is on or paused and its icon
/// is in the notification area. Hiding tells the host nothing, so its rounds go on.
fn hides_on_close(label: &str, icon: bool, keeps_running: bool) -> bool {
    label == "main" && icon && keeps_running
}

/// The programs of this machine, with the check of `regia-exec` on from here: a smoke run's keep their
/// confirmations in the run's own folder, and its question says yes, so its fixture's programs start.
#[cfg(not(feature = "smoke"))]
fn programs_of_this_machine() -> Programs {
    Programs::of_this_machine(settings_dir())
}

#[cfg(feature = "smoke")]
fn programs_of_this_machine() -> Programs {
    Programs::of_this_machine(settings_dir()).with_confirm(Arc::new(controller::Agree))
}

/// What the app opens once its loop runs: the window, the question about the programs, the icon and the controller.
fn start<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    open_main_window(app)?;
    // A smoke run shows no icon in the tray: it proves the webview, alone.
    #[cfg(not(feature = "smoke"))]
    tray::build(app)?;
    // The question about the programs to confirm, modal on the window; the controller below does not wait for it. After
    // all that can fail: an app that says it did not open asks nothing else.
    programs::ask_at_start(app);
    // A controller left on starts again only with the owner's consent to the current permission mode.
    if let Err(error) = app.state::<ControllerHost>().boot() {
        eprintln!("console: {error}");
    }
    tray::refresh(app);
    // The end of work of the regia's workers in the host app (R06), a reading a minute; never in a smoke run, nor
    // in a measured one: it can change what the host app shows, and a measure only reads.
    #[cfg(not(feature = "smoke"))]
    if !cfg!(feature = "measure") {
        session::watch_end_of_work(app.clone());
    }
    Ok(())
}

/// Whether `error` says that WebView2 is not installed. By the name of the variant, whose type Tauri does not export;
/// `app-smoke` fails if the name changes. Asking the system again would not do: Tauri asks once, at its start.
fn without_webview2(error: &tauri::Error) -> bool {
    matches!(error, tauri::Error::Runtime(error) if format!("{error:?}") == "WebviewRuntimeNotInstalled")
}

/// A line on stderr, for who started the app from a terminal. Unlike `eprintln!`, it goes on when nobody can read it
/// any more: the attempts and the message still have to come.
fn say(line: &str) {
    let _ = writeln!(std::io::stderr(), "{line}");
}

/// The app did not open (#895): the system's own message says so, in the language of the settings and with the error
/// under it, and then the process ends with [`NOT_OPENED`]. The error alone, on stderr, in a smoke run, where nobody
/// would close a message, and without WebView2 on Windows, where Tauri's release build has shown its own already.
///
/// On Linux this function comes back, and the caller goes on to the event loop: the message is drawn by GTK's, which
/// belongs to the main thread, so a main thread that waited here would never let it appear.
fn not_opened(store: &Store, error: &tauri::Error) {
    say(&format!("the app did not open: {error}"));
    let told = cfg!(all(windows, not(debug_assertions))) && without_webview2(error);
    let text = (!cfg!(feature = "smoke") && !told).then(|| {
        Catalog::new(store.load().speaks()).message_with("not-opened", "error", &error.to_string())
    });
    let end = move || {
        if let Some(text) = text {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title(regia_identity::PRODUCT_NAME)
                .set_description(text)
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
        }
        std::process::exit(NOT_OPENED)
    };
    if cfg!(any(windows, target_os = "macos")) {
        end();
    } else {
        std::thread::spawn(end);
    }
}

/// `tauri.conf.json` and the files of the page, embedded once.
fn app_context() -> tauri::Context {
    tauri::generate_context!()
}

fn main() {
    // First of all: from here on only a program the owner confirmed starts in this process (threat model T06).
    let programs = programs_of_this_machine();
    #[cfg(feature = "smoke")]
    smoke::start_watchdog();
    #[cfg(feature = "measure")]
    measure::start();
    let store = Store::new(settings_dir());
    let settings = store.clone();
    let mut context = app_context();
    settings::draw_first_paint(&mut context, store.clone());
    let app = builder(
        tauri::Builder::default(),
        Managed {
            store,
            moviola: Moviola::default(),
            console: Console::of_this_machine(),
            decisions: decisions_of_this_machine(),
            dailies: dailies_of_this_machine(),
            sessions: sessions_of_this_machine(),
            programs,
            links: links_of_this_machine(),
        },
    )
    .setup(|app| {
        #[cfg(feature = "smoke")]
        smoke::start_pings(app.handle().clone());
        // The error ends here: Tauri panics on one that `setup` returns, and a release build's panic says nothing.
        if let Err(error) = start(app.handle()) {
            // A window already up, when what failed came after it, would say the opposite of the message.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
            not_opened(&app.state::<Store>(), &error);
        }
        Ok(())
    })
    .on_window_event(close_to_tray)
    .build(context)
    .unwrap_or_else(|error| {
        not_opened(&settings, &error);
        // Only Linux gets here: the message needs an event loop, and the app that would have run it was not built. A bare
        // one, with no plugin and no window, runs it.
        if let Ok(bare) = tauri::Builder::default().build(app_context()) {
            bare.run(|_, _| {});
        }
        std::process::exit(NOT_OPENED)
    });
    app.run(|app, event| {
        // However the app ends, the resident stops at its round's end and releases the lock.
        if let RunEvent::Exit = event {
            app.state::<ControllerHost>().quit();
        }
    });
}

/// #895: the attempts to open the window, and what the message says when none worked.
#[cfg(test)]
mod opening {
    use std::cell::Cell;

    use regia_i18n::Language;

    use super::*;

    /// How many attempts `persist` makes on a window that opens at the attempt `opens`, and how it ended.
    fn attempts(limit: Duration, again: bool, opens: Option<u32>) -> (u32, Result<u32, u32>) {
        let made = Cell::new(0);
        let outcome = persist(
            limit,
            Duration::from_millis(1),
            |_| again,
            || {
                made.set(made.get() + 1);
                if opens == Some(made.get()) {
                    Ok(made.get())
                } else {
                    Err(made.get())
                }
            },
        );
        (made.get(), outcome)
    }

    #[test]
    fn a_window_that_opens_later_is_waited_for() {
        assert_eq!(attempts(OPENING_LIMIT, true, Some(1)), (1, Ok(1)));
        assert_eq!(attempts(OPENING_LIMIT, true, Some(4)), (4, Ok(4)));
    }

    #[test]
    fn a_window_that_never_opens_ends_with_the_last_error() {
        let (made, outcome) = attempts(Duration::from_millis(40), true, None);
        assert!(made > 1, "{made} attempts in 40 ms");
        assert_eq!(outcome, Err(made));
        // No limit is the other systems': one attempt.
        assert_eq!(attempts(Duration::ZERO, true, None), (1, Err(1)));
    }

    /// Without WebView2 ([`without_webview2`]): Tauri shows its message at each attempt, so a second one would show it
    /// twice.
    #[test]
    fn no_attempt_follows_one_that_no_other_can_better() {
        assert_eq!(attempts(OPENING_LIMIT, false, None), (1, Err(1)));
    }

    #[test]
    fn the_message_says_what_to_do_and_then_the_error() {
        for language in Language::ALL {
            let text = Catalog::new(language).message_with("not-opened", "error", "0x800700AA");
            let (said, detail) = text.split_once("\n\n").expect("two paragraphs");
            assert!(
                said.starts_with(regia_identity::PRODUCT_NAME),
                "{language}: {said}"
            );
            assert!(!said.contains("0x800700AA"), "{language}: {said}");
            assert!(detail.ends_with(": 0x800700AA"), "{language}: {detail}");
        }
    }
}

/// #767, #750/V3: the brief says an error of the tracker's configuration in the language of the app's settings.
#[cfg(test)]
mod brief_language {
    use std::path::Path;

    use regia_core::{TrackerNames, V1Error, anchor_file, local_config_file};
    use regia_i18n::Language;

    use super::*;
    use crate::settings::{LanguageTag, SettingsChange};

    /// The error of a `tracker.json` that names another tracker than the app's anchor, as the brief's read gives it.
    fn anchor_error() -> V1Error {
        let tracker = |owner: &str| {
            Box::new(TrackerNames {
                owner: owner.into(),
                repo: "tracker".into(),
                project_number: "1".into(),
                project_id: "PROJECT_FIXTURE".into(),
            })
        };
        let (file, anchor) = (
            local_config_file(Path::new("state")),
            anchor_file(Path::new("config")),
        );
        V1Error::AnchorMismatch {
            file,
            anchor,
            found: tracker("example"),
            anchored: tracker("example-other"),
        }
    }

    /// With the app's settings in one language and the system's in the other, the brief says an error of the
    /// tracker's configuration in the settings' language, while the error's own `Display`, the CLI's, stays in the
    /// system's; any other error as it is. A `<PRODUCT>_LANG` in the environment wins over the settings
    /// (`Settings::speaks`), and then the two languages are one.
    #[test]
    fn the_brief_says_the_anchor_s_error_in_the_language_of_the_settings() {
        let detected = Language::detect();
        let chosen = if detected == Language::It {
            LanguageTag::En
        } else {
            LanguageTag::It
        };
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-settings/brief-language");
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(Some(dir));
        let spoken = store
            .change(SettingsChange {
                language: Some(chosen),
                ..SettingsChange::default()
            })
            .unwrap()
            .speaks();
        let asked =
            std::env::var(regia_identity::env_var("LANG")).is_ok_and(|value| !value.is_empty());
        assert_eq!(
            spoken == chosen.language(),
            !asked,
            "the settings' language, unless the variable asks for one"
        );
        let expected = config_message(&anchor_error(), &Catalog::new(spoken));
        if !asked {
            assert_ne!(
                expected,
                BriefError::Format(anchor_error()).to_string(),
                "the system's language is the other one"
            );
        }

        let said = brief_view(Err(BriefError::Format(anchor_error())), &store).err();
        assert_eq!(
            said.as_deref(),
            Some(expected.as_str()),
            "the anchor's error"
        );
        let today = BriefError::Today {
            name: regia_identity::env_var("TODAY"),
            value: "yesterday".to_owned(),
        };
        let as_it_is = today.to_string();
        assert_eq!(
            brief_view(Err(today), &store).err(),
            Some(as_it_is),
            "any other error as it is"
        );
    }
}

/// V10, on Tauri's mock runtime with this build's real ACL: what the webview may not call, it cannot.
/// `app-smoke` asks the same of the real webview on each system.
#[cfg(test)]
mod acl {
    use serde_json::{Value, json};
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
    use tauri::webview::InvokeRequest;
    use tauri::{WebviewUrl, WebviewWindow};

    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;
    use crate::controller::tests::{Answer, Stand};

    /// A stand of the test's own: a state folder under `target/`, never the machine's state.
    fn stand() -> Arc<Stand> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        Arc::new(Stand::new(&format!(
            "acl-{}",
            NEXT.fetch_add(1, Ordering::SeqCst)
        )))
    }

    /// The settings stay in a folder of the test's own, never the user's configuration.
    fn window_with(dir: Option<PathBuf>) -> WebviewWindow<MockRuntime> {
        window_of(Store::new(dir), Moviola::default())
    }

    fn window_of(store: Store, moviola: Moviola) -> WebviewWindow<MockRuntime> {
        window_of_console(store, moviola, Console::quiet())
    }

    fn window_of_console(
        store: Store,
        moviola: Moviola,
        console: Console,
    ) -> WebviewWindow<MockRuntime> {
        window_of_all(store, moviola, console, crate::decide::tests::quiet())
    }

    fn window_of_all(
        store: Store,
        moviola: Moviola,
        console: Console,
        decisions: Decisions,
    ) -> WebviewWindow<MockRuntime> {
        window_of_dailies(store, moviola, console, decisions, quiet_dailies())
    }

    /// Dailies that read nothing: a test about something else.
    fn quiet_dailies() -> Dailies {
        Dailies::new(Arc::new(crate::daily::tests::Notes::default()))
    }

    fn window_of_dailies(
        store: Store,
        moviola: Moviola,
        console: Console,
        decisions: Decisions,
        dailies: Dailies,
    ) -> WebviewWindow<MockRuntime> {
        window_of_sessions(
            store,
            moviola,
            console,
            decisions,
            dailies,
            crate::session::tests::quiet(),
        )
    }

    fn window_of_sessions(
        store: Store,
        moviola: Moviola,
        console: Console,
        decisions: Decisions,
        dailies: Dailies,
        sessions: Sessions,
    ) -> WebviewWindow<MockRuntime> {
        window_of_links(
            store,
            moviola,
            console,
            decisions,
            dailies,
            sessions,
            links_of_this_machine(),
        )
    }

    fn window_of_links(
        store: Store,
        moviola: Moviola,
        console: Console,
        decisions: Decisions,
        dailies: Dailies,
        sessions: Sessions,
        links: Links,
    ) -> WebviewWindow<MockRuntime> {
        let app = builder(
            mock_builder(),
            Managed {
                store,
                moviola,
                console,
                decisions,
                dailies,
                sessions,
                programs: crate::programs::tests::quiet(),
                links,
            },
        )
        .build(tauri::generate_context!())
        .expect("the mock app");
        WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
            .build()
            .expect("the main window")
    }

    fn window() -> WebviewWindow<MockRuntime> {
        window_with(None)
    }

    fn origin() -> &'static str {
        match AppOrigin::current() {
            AppOrigin::CustomScheme => "tauri://localhost",
            AppOrigin::Localhost => "http://tauri.localhost",
        }
    }

    fn invoke(
        window: &WebviewWindow<MockRuntime>,
        command: &str,
        args: Value,
        from: &str,
    ) -> Result<Value, Value> {
        let request = InvokeRequest {
            cmd: command.to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: from.parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        };
        get_ipc_response(window, request).map(|body| body.deserialize::<Value>().unwrap())
    }

    /// Refused by the ACL itself, not failed in the command: a call the ACL let through could fail too.
    fn assert_refused(outcome: Result<Value, Value>, call: &str) {
        match outcome {
            Ok(value) => panic!("{call} was allowed: {value}"),
            Err(error) => assert!(
                error.to_string().contains("not allowed"),
                "{call} failed after the ACL: {error}"
            ),
        }
    }

    #[test]
    fn the_webview_reaches_its_own_commands() {
        let window = window();
        let info =
            invoke(&window, "get_app_info", json!({}), origin()).expect("get_app_info is allowed");
        assert_eq!(info["product_name"], regia_identity::PRODUCT_NAME);
        // A command without arguments ignores extra fields, and none of this build's commands panics.
        invoke(
            &window,
            "get_app_info",
            json!({ "extra": [1, 2, 3] }),
            origin(),
        )
        .expect("extra fields are ignored");
        let settings =
            invoke(&window, "get_settings", json!({}), origin()).expect("get_settings is allowed");
        assert_eq!(
            settings,
            json!({ "direction": "montaggio", "density": "compact", "language": null, "open_at_login": false, "host_tabs": "keep_open" })
        );
        let status = invoke(&window, "get_controller_status", json!({}), origin())
            .expect("get_controller_status is allowed");
        assert_eq!(
            status["state"], "off",
            "a fresh install: the controller is off"
        );
        let feed = invoke(
            &window,
            "get_console_feed",
            json!({ "cursor": 5 }),
            origin(),
        )
        .expect("get_console_feed is allowed");
        assert_eq!(
            (feed["status"]["state"].clone(), feed["rounds"].clone()),
            (json!("off"), json!([]))
        );
    }

    /// V26 through the IPC (D1, V25): the webview asks for a start, the native confirmation says no, and nothing runs,
    /// not in an hour either; the journal keeps the refusal. A call of another shape is refused before the host.
    #[test]
    fn the_controller_starts_only_after_the_native_yes() {
        let stand = stand();
        let answer = Answer::new(false);
        let console = Console::of(&stand, Arc::clone(&answer), Login::answered(|_| Ok(())));
        let window = window_of_console(Store::new(None), Moviola::default(), console);
        let refused = invoke(
            &window,
            "set_controller_state",
            json!({ "action": "start" }),
            origin(),
        )
        .expect("set_controller_state is allowed");
        assert_eq!(refused["state"], "off");
        let asked = answer.asked.lock().unwrap().clone();
        assert_eq!(asked.len(), 1, "the native confirmation asked once");
        assert!(
            asked[0].contains("--dangerously-skip-permissions"),
            "the question names the permission mode: {}",
            asked[0]
        );
        stand.clock.advance(3600.0);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(stand.rounds(), 0, "no round without the owner's yes");
        let feed = invoke(&window, "get_console_feed", json!({}), origin()).unwrap();
        assert_eq!(
            (
                feed["journal"][0]["action"].clone(),
                feed["journal"][0]["outcome"].clone()
            ),
            (json!("start"), json!("not_confirmed"))
        );
        for wrong in [
            json!({ "action": "launch" }),
            json!({ "action": "Start" }),
            json!({ "enabled": true }),
            json!({}),
        ] {
            let outcome = invoke(&window, "set_controller_state", wrong.clone(), origin());
            assert!(outcome.is_err(), "{wrong} was accepted: {outcome:?}");
        }
        for wrong in [json!({ "cursor": -1 }), json!({ "cursor": "all" })] {
            let outcome = invoke(&window, "get_console_feed", wrong.clone(), origin());
            assert!(outcome.is_err(), "{wrong} was accepted");
        }
        assert_eq!(answer.asked.lock().unwrap().len(), 1, "no other question");
    }

    /// «Open at login» is off on a fresh install and asks nothing of the system until the owner turns it on; then the
    /// system's list hears it after the file is saved. When the system refuses, the file says what it said and the
    /// webview hears why; a change of another field leaves the list alone.
    #[test]
    fn open_at_login_is_off_by_default_and_goes_to_the_system() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-settings/open-at-login");
        let _ = std::fs::remove_dir_all(&dir);
        let (told, refuse) = (
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(AtomicBool::new(false)),
        );
        let (kept, refuses) = (Arc::clone(&told), Arc::clone(&refuse));
        let login = Login::answered(move |on| {
            if refuses.load(Ordering::SeqCst) {
                return Err("the system refused".to_owned());
            }
            kept.lock().unwrap().push(on);
            Ok(())
        });
        let window = window_of_console(
            Store::new(Some(dir.clone())),
            Moviola::default(),
            Console::of(&stand(), Answer::new(false), login),
        );
        assert_eq!(
            invoke(&window, "get_settings", json!({}), origin()).unwrap()["open_at_login"],
            false
        );
        assert!(
            told.lock().unwrap().is_empty(),
            "nothing asked of the system before the owner"
        );
        let saved = invoke(
            &window,
            "set_settings",
            json!({ "settings": { "open_at_login": true } }),
            origin(),
        );
        assert_eq!(saved.expect("saved")["open_at_login"], true);
        assert_eq!(*told.lock().unwrap(), [true]);
        assert!(
            std::fs::read_to_string(dir.join(settings::FILE))
                .unwrap()
                .contains("open_at_login = true")
        );

        refuse.store(true, Ordering::SeqCst);
        let outcome = invoke(
            &window,
            "set_settings",
            json!({ "settings": { "open_at_login": false } }),
            origin(),
        );
        assert!(outcome.is_err_and(|error| error.to_string().contains("the system refused")));
        assert_eq!(
            invoke(&window, "get_settings", json!({}), origin()).unwrap()["open_at_login"],
            true,
            "the file says what the system does"
        );

        refuse.store(false, Ordering::SeqCst);
        invoke(
            &window,
            "set_settings",
            json!({ "settings": { "density": "comfortable" } }),
            origin(),
        )
        .unwrap();
        assert_eq!(
            *told.lock().unwrap(),
            [true],
            "another field leaves the list alone"
        );
        assert!(
            invoke(
                &window,
                "set_settings",
                json!({ "settings": { "open_at_login": "yes" } }),
                origin()
            )
            .is_err()
        );
    }

    #[test]
    fn set_settings_saves_known_fields_and_refuses_the_rest() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-settings/acl");
        let _ = std::fs::remove_dir_all(&dir);
        let window = window_with(Some(dir.clone()));
        let saved = invoke(
            &window,
            "set_settings",
            json!({ "settings": { "direction": "nero" } }),
            origin(),
        );
        assert_eq!(saved.expect("a known field is saved")["direction"], "nero");
        assert_eq!(
            invoke(&window, "get_settings", json!({}), origin()).unwrap()["direction"],
            "nero"
        );
        assert!(
            std::fs::read_to_string(dir.join(settings::FILE))
                .unwrap()
                .contains("direction = \"nero\"")
        );
        for refused in [
            json!({ "theme": "nero" }),
            json!({ "direction": "purple" }),
            json!({ "path": "/etc" }),
        ] {
            let outcome = invoke(
                &window,
                "set_settings",
                json!({ "settings": refused }),
                origin(),
            );
            assert!(outcome.is_err(), "{refused} was accepted");
        }
        assert_eq!(
            invoke(&window, "get_settings", json!({}), origin()).unwrap()["direction"],
            "nero"
        );
        // Without a configuration folder, nothing is written, and the webview hears why.
        assert!(
            invoke(
                &self::window(),
                "set_settings",
                json!({ "settings": { "density": "comfortable" } }),
                origin()
            )
            .is_err()
        );
    }

    #[test]
    fn everything_else_is_refused() {
        let window = window();
        let mut refused = vec![
            (
                "plugin:shell|execute",
                json!({ "program": "probe", "args": ["--version"] }),
            ),
            (
                "plugin:shell|spawn",
                json!({ "program": "probe", "args": [] }),
            ),
            ("plugin:fs|read_file", json!({ "path": "/etc/passwd" })),
            (
                "plugin:opener|open_url",
                json!({ "url": "https://example.invalid" }),
            ),
            (
                "plugin:window|set_title",
                json!({ "label": "main", "value": "x" }),
            ),
            (
                "plugin:webview|create_webview_window",
                json!({ "options": { "label": "x", "url": "https://example.invalid" } }),
            ),
            ("plugin:webview|internal_toggle_devtools", json!({})),
            ("plugin:event|emit", json!({ "event": "x", "payload": 1 })),
            (
                "plugin:event|listen",
                json!({ "event": "x", "target": { "kind": "Any" }, "handler": 3 }),
            ),
            ("plugin:app|version", json!({})),
            ("plugin:path|resolve_directory", json!({ "directory": 1 })),
            // Registered for the core, never granted to the webview (threat model §3.9).
            ("plugin:updater|check", json!({})),
            ("plugin:updater|download", json!({ "rid": 1 })),
            ("plugin:updater|install", json!({ "rid": 1 })),
            ("plugin:updater|download_and_install", json!({ "rid": 1 })),
            // The same for «open at login» (V03, #481): the core changes the system's list, from `set_settings`.
            ("plugin:autostart|enable", json!({})),
            ("plugin:autostart|disable", json!({})),
            ("plugin:autostart|is_enabled", json!({})),
            // The icon and its menu are the core's (#481, ADR 0002): the webview makes neither.
            ("plugin:tray|new", json!({ "options": {} })),
            ("plugin:menu|new", json!({ "kind": "Menu", "options": {} })),
            ("bootstrap", json!({})),
            ("read_file", json!({ "path": "/etc/passwd" })),
        ];
        if !cfg!(feature = "smoke") {
            refused.push(("smoke_report", json!({ "report": {} })));
            refused.push(("smoke_capture", json!({ "view": "brief" })));
        }
        if !cfg!(feature = "measure") {
            refused.push(("measure_mark", json!({ "mark": "page" })));
        }
        for (command, args) in refused {
            assert_refused(invoke(&window, command, args, origin()), command);
        }
    }

    /// The build for measuring: its mark is one word of a closed list, and nothing the page could make up.
    #[cfg(feature = "measure")]
    #[test]
    fn the_mark_is_one_word_of_a_closed_list() {
        let window = window();
        for word in ["page", "setup", "brief-ready", "machine-failed"] {
            invoke(&window, "measure_mark", json!({ "mark": word }), origin())
                .unwrap_or_else(|error| panic!("{word}: {error}"));
        }
        for wrong in [
            json!({ "mark": "a title" }),
            json!({ "mark": "page 1" }),
            json!({ "mark": ["page"] }),
            json!({}),
        ] {
            let outcome = invoke(&window, "measure_mark", wrong.clone(), origin());
            assert!(outcome.is_err(), "{wrong} was accepted");
        }
    }

    #[test]
    fn a_remote_page_reaches_nothing() {
        let window = window();
        for from in [
            "https://example.invalid",
            "http://tauri.localhost.attacker.com",
            "tauri://localhost.attacker.com",
        ] {
            assert_refused(
                invoke(&window, "get_app_info", json!({}), from),
                &format!("get_app_info from {from}"),
            );
        }
    }

    /// #820, called as the page calls it, on a browser of paper: github.com opens once and asks nothing; another host is
    /// asked about with its whole address, and with a no nothing opens; an address longer than a title opens whole; what is
    /// no https address, hides its host or is too long is refused with its reason; a page of another origin opens nothing.
    #[test]
    fn a_link_opens_through_the_ipc_and_only_after_the_core_s_checks() {
        use crate::links::tests::{Asked, Paper};
        let page = |confirm: Arc<Asked>| {
            let paper = Arc::new(Paper::default());
            let window = window_of_links(
                Store::new(None),
                Moviola::default(),
                Console::quiet(),
                crate::decide::tests::quiet(),
                quiet_dailies(),
                crate::session::tests::quiet(),
                Links::new(paper.clone()).with_confirm(confirm),
            );
            (window, paper)
        };
        let press = |window: &WebviewWindow<MockRuntime>, url: &str| {
            invoke(
                window,
                "open_external_link",
                json!({ "url": url }),
                origin(),
            )
            .unwrap()
        };
        let no = Asked::new(false);
        let (window, paper) = page(no.clone());
        let issue = "https://github.com/example/garden/issues/7";
        assert_eq!(press(&window, issue), json!({ "kind": "opened" }));
        assert_eq!(paper.opened(), [issue], "once");
        assert!(no.texts().is_empty(), "github.com is not asked about");

        let elsewhere = "https://example.invalid/a?b=c";
        assert_eq!(press(&window, elsewhere), json!({ "kind": "declined" }));
        assert_eq!(paper.opened(), [issue], "a no opens nothing");
        assert!(no.texts().len() == 1 && no.texts()[0].contains(elsewhere));

        for (written, reason) in [
            ("http://github.com/", "scheme"),
            ("file:///etc/passwd", "scheme"),
            ("javascript:alert(1)", "scheme"),
            ("https://github.com:secret@example.invalid/", "credentials"),
            (
                &format!("https://github.com/{}", "a".repeat(2_048)),
                "too_long",
            ),
            ("garden", "invalid"),
            ("", "invalid"),
        ] {
            assert_eq!(
                press(&window, written),
                json!({ "kind": "refused", "reason": reason }),
                "{written}"
            );
        }
        assert_eq!(paper.opened(), [issue]);
        assert_eq!(no.texts().len(), 1, "what is refused is not asked about");
        for wrong in [json!({}), json!({ "url": 7 }), json!({ "url": [issue] })] {
            assert!(invoke(&window, "open_external_link", wrong, origin()).is_err());
        }
        assert_refused(
            invoke(
                &window,
                "open_external_link",
                json!({ "url": issue }),
                "https://example.invalid",
            ),
            "open_external_link from another page",
        );
        assert_eq!(paper.opened(), [issue]);

        let yes = Asked::new(true);
        let (window, paper) = page(yes.clone());
        let long = format!("https://example.invalid/{}", "path/".repeat(80));
        assert_eq!(press(&window, &long), json!({ "kind": "opened" }));
        assert_eq!(paper.opened(), [long.as_str()], "whole");
        assert!(yes.texts()[0].contains(&long));
    }

    /// The decisions through the IPC (#477, V10): the memo's pane, a decision written after the core's checks, and «Copy
    /// for chat» on a clipboard of paper with the core's pack and the configuration's address. Arguments of another
    /// shape are refused before the core and write nothing; extra fields are ignored, never a panic; a remote page
    /// reaches none of the three.
    #[test]
    fn the_decisions_answer_through_the_ipc() {
        use crate::decide::tests::{MEMO, Paper, Recorded, detail, folder};
        use regia_core::Status;
        let gate = detail(5, Status::Decision, Some(MEMO));
        let paper = Paper::with([gate.clone(), detail(4, Status::Proposal, None)]);
        let clipboard = Arc::new(Recorded::default());
        let dir = folder("ipc");
        let decisions = Decisions::new(
            Arc::clone(&paper) as Arc<dyn decide::Desk>,
            Arc::clone(&clipboard) as Arc<dyn decide::Clipboard>,
            Some(dir.clone()),
        )
        .with_confirm(Answer::new(false));
        let window = window_of_all(
            Store::new(None),
            Moviola::default(),
            Console::quiet(),
            decisions,
        );
        let view = invoke(&window, "get_task", json!({ "task_ref": 5 }), origin())
            .expect("get_task is allowed");
        let options = &view["memo"]["questions"][0]["options"];
        assert_eq!(
            (
                options[0]["recommended"].clone(),
                options[1]["recommended"].clone()
            ),
            (json!(false), json!(true))
        );
        let hash = view["spec_hash"].as_str().unwrap().to_owned();
        let long = "x".repeat(8 * 1024 + 1);
        for wrong in [
            json!({ "task_ref": 5, "decision": "answer", "option": "AA", "spec_hash": hash }),
            json!({ "task_ref": 5, "decision": "answer", "option": "a", "spec_hash": hash }),
            json!({ "task_ref": 5, "decision": "answer_all", "option": "A", "spec_hash": hash }),
            json!({ "task_ref": 0, "decision": "answer", "option": "A", "spec_hash": hash }),
            json!({ "task_ref": -5, "decision": "answer", "option": "A", "spec_hash": hash }),
            json!({ "task_ref": "5", "decision": "answer", "option": "A", "spec_hash": hash }),
            json!({ "taskRef": 5, "decision": "answer", "option": "A", "spec_hash": hash }),
            json!({ "task_ref": 5, "decision": "answer", "option": "A", "spec_hash": "abc" }),
            json!({ "task_ref": 5, "decision": "answer", "answer_text": long, "spec_hash": hash }),
            json!({ "task_ref": 5, "decision": "answer", "option": "A" }),
            json!({}),
        ] {
            let outcome = invoke(&window, "decide_gate", wrong.clone(), origin());
            assert!(outcome.is_err(), "{wrong} was accepted: {outcome:?}");
        }
        for wrong in [
            json!({}),
            json!({ "task_ref": "5" }),
            json!({ "task_ref": 0 }),
        ] {
            for command in ["get_task", "copy_context_pack"] {
                let outcome = invoke(&window, command, wrong.clone(), origin());
                assert!(outcome.is_err(), "{command} {wrong} was accepted");
            }
        }
        assert!(
            paper.written().is_empty(),
            "nothing written by a call of another shape"
        );
        assert!(clipboard.copied.lock().unwrap().is_empty());

        let answer = json!({
            "task_ref": 5, "decision": "answer", "option": "B", "answer_text": "a week is enough",
            "spec_hash": hash, "extra": [1, 2, 3]
        });
        let done = invoke(&window, "decide_gate", answer.clone(), origin())
            .expect("decide_gate is allowed");
        assert_eq!(
            (
                done["outcome"].clone(),
                done["status"].clone(),
                done["option"].clone()
            ),
            (json!("written"), json!("approved"), json!("B"))
        );
        assert_eq!(paper.written().len(), 1);
        let journal = std::fs::read_to_string(dir.join(decide::JOURNAL)).unwrap();
        assert_eq!(journal.lines().count(), 1, "the write left its line");

        invoke(
            &window,
            "copy_context_pack",
            json!({ "task_ref": 5 }),
            origin(),
        )
        .expect("copy_context_pack is allowed");
        let copied = clipboard.copied.lock().unwrap().clone();
        let catalog = Catalog::new(Store::new(None).load().speaks());
        assert_eq!(copied, [regia_runtime::pack_of(&gate, &catalog)]);
        assert!(
            copied[0].contains(
                "https://github.com/example/tracker/issues/5, https://github.com/example/tracker/issues/7"
            ),
            "the configuration's address, then the memo's evidence: {}",
            copied[0]
        );

        for (command, args) in [
            ("get_task", json!({ "task_ref": 5 })),
            ("decide_gate", answer),
            ("copy_context_pack", json!({ "task_ref": 5 })),
        ] {
            for from in [
                "https://example.invalid",
                "http://tauri.localhost.attacker.com",
            ] {
                assert_refused(
                    invoke(&window, command, args.clone(), from),
                    &format!("{command} from {from}"),
                );
            }
        }
        assert_eq!(paper.written().len(), 1, "nothing more written");
        assert_eq!(
            clipboard.copied.lock().unwrap().len(),
            1,
            "nothing more copied"
        );
    }

    /// #478 through the IPC: an idea, a session's screen, a session in the terminal, the list and a page of its log;
    /// arguments of another shape (a mode the core does not know, a number below 1, a path for a reference or a
    /// project, words past the cap) are refused before the machine, and a remote page reaches none of the commands.
    #[test]
    fn the_sessions_and_the_ideas_answer_through_the_ipc() {
        use crate::controller::tests::Answer;
        use crate::session::tests::{Copied, Fake};
        let fake = Arc::new(Fake::default());
        let copied = Arc::new(Copied::default());
        let sessions = Sessions::new(
            Arc::clone(&fake) as Arc<dyn crate::session::Machine>,
            Arc::clone(&copied) as Arc<dyn crate::decide::Clipboard>,
            None,
        )
        .with_confirm(Answer::new(true));
        let window = window_of_sessions(
            Store::new(None),
            Moviola::default(),
            Console::quiet(),
            crate::decide::tests::quiet(),
            quiet_dailies(),
            sessions,
        );
        let left = invoke(
            &window,
            "leave_idea",
            json!({ "project_id": "alpha", "text": "An idea\nwith words", "discuss": false }),
            origin(),
        )
        .expect("leave_idea is allowed");
        assert_eq!(
            (left["number"].clone(), left["session"].clone()),
            (json!(9), json!(null))
        );
        let view = invoke(&window, "get_session", json!({ "task_ref": 4 }), origin())
            .expect("get_session is allowed");
        // Longer than a title, and whole in both (#820).
        assert_eq!(left["url"], json!(crate::session::tests::issue_url(9)));
        assert_eq!(view["url"], json!(crate::session::tests::issue_url(4)));
        assert!(view["prompt"].as_str().unwrap().contains("#4"), "{view}");
        assert_eq!(
            (view["busy"].clone(), view["host"].clone()),
            (json!(false), json!(false))
        );
        let opened = invoke(
            &window,
            "open_session",
            json!({ "task_ref": 4, "mode": "terminal" }),
            origin(),
        )
        .expect("open_session is allowed");
        assert_eq!(
            (opened["mode"].clone(), opened["state"].clone()),
            (json!("terminal"), json!("opened"))
        );
        let reference = opened["reference"].as_str().unwrap().to_owned();
        assert!(
            !reference.contains('/') && !reference.contains('\\'),
            "no path: {reference}"
        );
        let listed = invoke(&window, "list_sessions", json!({}), origin())
            .expect("list_sessions is allowed");
        assert_eq!(listed.as_array().unwrap().len(), 1);
        let page = invoke(
            &window,
            "get_session_transcript",
            json!({ "session_ref": reference, "source": "log", "cursor": 0 }),
            origin(),
        )
        .expect("get_session_transcript is allowed");
        assert_eq!(page["entries"], json!([]));
        let before = fake.calls().len();
        for (command, wrong) in [
            ("open_session", json!({ "task_ref": 4, "mode": "readonly" })),
            ("open_session", json!({ "task_ref": 4, "mode": "Host" })),
            ("open_session", json!({ "task_ref": 0, "mode": "host" })),
            ("open_session", json!({ "task_ref": "4", "mode": "host" })),
            ("open_session", json!({ "task_ref": 4 })),
            (
                "leave_idea",
                json!({ "project_id": "../alpha", "text": "x", "discuss": false }),
            ),
            (
                "leave_idea",
                json!({ "project_id": "alpha", "text": "x".repeat(20_000), "discuss": false }),
            ),
            ("leave_idea", json!({ "project_id": "alpha", "text": "x" })),
            (
                "get_session_transcript",
                json!({ "session_ref": "../x", "source": "log", "cursor": 0 }),
            ),
            (
                "get_session_transcript",
                json!({ "session_ref": reference, "source": "file", "cursor": 0 }),
            ),
            (
                "get_session_transcript",
                json!({ "session_ref": "9-1", "source": "log", "cursor": 0 }),
            ),
            ("stop_session", json!({ "session_ref": reference })),
            ("get_session", json!({ "task_ref": -4 })),
        ] {
            let outcome = invoke(&window, command, wrong.clone(), origin());
            assert!(
                outcome.is_err(),
                "{command} {wrong} was accepted: {outcome:?}"
            );
        }
        assert_eq!(
            fake.calls().len(),
            before,
            "nothing reached the machine: {:?}",
            fake.calls()
        );
        for from in [
            "https://example.invalid",
            "http://tauri.localhost.attacker.com",
        ] {
            for (command, args) in [
                (
                    "leave_idea",
                    json!({ "project_id": "alpha", "text": "y", "discuss": false }),
                ),
                ("open_session", json!({ "task_ref": 4, "mode": "terminal" })),
                ("list_sessions", json!({})),
            ] {
                assert_refused(
                    invoke(&window, command, args, from),
                    &format!("{command} from {from}"),
                );
            }
        }
        assert_eq!(
            copied.0.lock().unwrap().len(),
            1,
            "the terminal's prompt only"
        );
    }

    /// The dailies through the IPC (#479, V10): `get_daily` opens them, and `close_daily` writes their note once, from
    /// the decisions' journal and the queue. Lists of another shape, or naming a task out of the queue, are refused
    /// before the core and write nothing; extra fields are ignored; a remote page reaches neither command.
    #[test]
    fn the_dailies_answer_through_the_ipc() {
        use crate::daily::tests::{Notes, dailies, decisions, line, opened};
        use crate::ipc::{DecidedOutcome, GateDecision, StatusView};
        let notes = Arc::new(Notes::default());
        let clock = Arc::new(Mutex::new(opened()));
        let journal = decisions(
            "ipc-daily",
            &[line(
                3,
                60,
                GateDecision::Answer,
                Some("B"),
                DecidedOutcome::Written,
                Some(StatusView::Approved),
                None,
            )],
        );
        let window = window_of_dailies(
            Store::new(None),
            Moviola::default(),
            Console::quiet(),
            journal,
            dailies(&notes, &clock),
        );
        let view = invoke(&window, "get_daily", json!({}), origin()).expect("get_daily is allowed");
        assert_eq!(view["note"], "2026-03-04-0930.md");
        let queue: Vec<u64> = view["brief"]["waiting_on_owner"]
            .as_array()
            .unwrap()
            .iter()
            .map(|task| task["number"].as_u64().unwrap())
            .collect();
        assert_eq!(queue, [60, 50, 21, 53, 18], "the brief's order");
        assert_eq!(
            (
                view["about"][0]["number"].clone(),
                view["about"][0]["goal"].clone()
            ),
            (json!(60), json!("Ship the probe."))
        );
        for wrong in [
            json!({}),
            json!({ "deferred": [18] }),
            json!({ "deferred": ["18"], "discussed": [] }),
            json!({ "deferred": [-18], "discussed": [] }),
            json!({ "deferred": 18, "discussed": [] }),
            json!({ "deferred": [999], "discussed": [] }),
            json!({ "deferred": [], "discussed": [70] }),
            json!({ "deferredTasks": [18], "discussed": [] }),
        ] {
            let outcome = invoke(&window, "close_daily", wrong.clone(), origin());
            assert!(outcome.is_err(), "{wrong} was accepted: {outcome:?}");
        }
        assert!(
            notes.written.lock().unwrap().is_empty(),
            "nothing written by a call of another shape"
        );
        for from in [
            "https://example.invalid",
            "http://tauri.localhost.attacker.com",
        ] {
            assert_refused(
                invoke(&window, "get_daily", json!({}), from),
                &format!("get_daily from {from}"),
            );
            assert_refused(
                invoke(
                    &window,
                    "close_daily",
                    json!({ "deferred": [], "discussed": [] }),
                    from,
                ),
                &format!("close_daily from {from}"),
            );
        }
        let closed = invoke(
            &window,
            "close_daily",
            json!({ "deferred": [18], "discussed": [21], "extra": true }),
            origin(),
        )
        .expect("close_daily is allowed");
        assert_eq!(
            (
                closed["note"].clone(),
                closed["sync"].clone(),
                closed["applied"].clone(),
                closed["left"].clone()
            ),
            (
                json!("2026-03-04-0930.md"),
                json!("pushed"),
                json!(1),
                json!(4)
            )
        );
        assert_eq!(notes.written.lock().unwrap().len(), 1, "one note");
        let again = invoke(
            &window,
            "close_daily",
            json!({ "deferred": [], "discussed": [] }),
            origin(),
        );
        assert!(again.is_err(), "closed once: {again:?}");
        assert_eq!(
            notes.written.lock().unwrap().len(),
            1,
            "nothing more written"
        );
    }

    /// A deferral through the IPC and a restart (#968, acceptance 4): `defer_gate` keeps a line and writes nothing on the
    /// tracker; the app opened again the same day has it in the dailies, whose note says it is deferred; the day after the
    /// task just waits. A version not shown, arguments of another shape and a remote page keep nothing.
    #[test]
    fn a_deferral_answers_through_the_ipc_and_outlives_a_restart() {
        use crate::daily::tests::{Notes, dailies, opened};
        use crate::decide::tests::{MEMO, Paper, app, detail, folder};
        use regia_core::Status;
        let mut gate = detail(60, Status::Decision, Some(MEMO));
        // As the queue of these dailies has it.
        gate.task.updated_at = String::new();
        let paper = Paper::with([gate]);
        let notes = Arc::new(Notes::default());
        let clock = Arc::new(Mutex::new(opened()));
        let dir = folder("ipc-defer");
        let start = || {
            window_of_dailies(
                Store::new(None),
                Moviola::default(),
                Console::quiet(),
                app(&paper, &dir, &clock),
                dailies(&notes, &clock),
            )
        };
        // Deferred in dailies already open: a line of the journal after they opened, as an answer's is.
        let window = start();
        invoke(&window, "get_daily", json!({}), origin()).unwrap();
        *clock.lock().unwrap() += jiff::SignedDuration::from_mins(1);
        let view = invoke(&window, "get_task", json!({ "task_ref": 60 }), origin()).unwrap();
        let hash = view["spec_hash"].as_str().unwrap().to_owned();
        for wrong in [
            json!({ "task_ref": 60 }),
            json!({ "task_ref": 0, "spec_hash": hash }),
            json!({ "task_ref": "60", "spec_hash": hash }),
            json!({ "task_ref": 60, "spec_hash": "abc" }),
            json!({ "task_ref": 60, "spec_hash": "0".repeat(64) }),
            json!({ "task_ref": 21, "spec_hash": hash }),
        ] {
            let outcome = invoke(&window, "defer_gate", wrong.clone(), origin());
            assert!(outcome.is_err(), "{wrong} was accepted: {outcome:?}");
        }
        let args = json!({ "task_ref": 60, "spec_hash": hash, "title": "ignored" });
        assert_refused(
            invoke(
                &window,
                "defer_gate",
                args.clone(),
                "https://example.invalid",
            ),
            "defer_gate from a remote page",
        );
        assert!(!dir.join(decide::JOURNAL).exists(), "nothing kept yet");
        let kept = invoke(&window, "defer_gate", args, origin()).expect("defer_gate is allowed");
        assert_eq!(
            (kept["decision"].clone(), kept["title"].clone()),
            (json!("defer"), json!("Synthetic task 60"))
        );
        assert!(paper.written().is_empty(), "nothing goes to the tracker");

        let deferred = |view: &Value| -> Vec<u64> {
            let rows = view["brief"]["done_today"].as_array().unwrap().iter();
            rows.filter(|row| row["outcome"] == "deferred")
                .map(|row| row["number"].as_u64().unwrap())
                .collect()
        };
        // Closes the dailies of `window`, and checks that their note has 60 deferred, and no answer.
        let close = |window: &WebviewWindow<MockRuntime>| {
            let answers = json!({ "deferred": [60], "discussed": [] });
            let closed = invoke(window, "close_daily", answers, origin()).unwrap();
            assert_eq!(
                (closed["applied"].clone(), closed["left"].clone()),
                (json!(0), json!(5))
            );
            let words = &regia_core::daily::words().answer;
            let text = closed["text"].as_str().unwrap();
            let sixty: Vec<&str> = text
                .lines()
                .filter(|line| line.starts_with("- #60 "))
                .collect();
            assert!(
                sixty.len() == 2 && sixty[1].ends_with(&words.deferred),
                "deferred, and still in the queue: {text}"
            );
        };
        close(&window);
        let window = start();
        let view = invoke(&window, "get_daily", json!({}), origin()).unwrap();
        assert_eq!(deferred(&view), [60], "restarted the same day");
        close(&window);

        *clock.lock().unwrap() += jiff::SignedDuration::from_hours(24);
        for (when, window) in [("the app still on", window), ("restarted", start())] {
            let view = invoke(&window, "get_daily", json!({}), origin()).unwrap();
            assert_eq!(deferred(&view), Vec::<u64>::new(), "the day after, {when}");
            assert_eq!(view["brief"]["waiting_on_owner"][0]["number"], 60, "{when}");
        }
    }

    /// The moviola's fixtures, known as the registry would give them, so the commands never read the tracker.
    fn moviola_window() -> WebviewWindow<MockRuntime> {
        use regia_core::moviola::{LinkSettings, Project};
        let projects =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/moviola/projects");
        let project = |id: &str| Project {
            id: id.to_owned(),
            folder: projects.join(id),
            title: None,
        };
        let links = LinkSettings {
            owner: Some("acme".to_owned()),
            repo: Some("tasks".to_owned()),
            ..LinkSettings::default()
        };
        window_of(
            Store::new(None),
            Moviola::with(vec![project("alpha"), project("beta")], links),
        )
    }

    #[test]
    fn the_moviola_answers_by_its_ids_with_snake_case_arguments() {
        let window = moviola_window();
        let timeline = invoke(
            &window,
            "get_timeline",
            json!({ "project_id": "alpha" }),
            origin(),
        )
        .expect("get_timeline is allowed");
        assert_eq!(timeline["project"], "alpha");
        assert_eq!(timeline["milestones"].as_array().map(Vec::len), Some(7));
        let first = &timeline["milestones"][0];
        assert_eq!(
            first["links"]["issue"][0],
            json!({ "text": "#12", "url": "https://github.com/acme/tasks/issues/12" })
        );
        assert_eq!(first["kind"], "milestone");
        assert!(
            timeline.get("snapshot").is_none() && first.get("snapshot").is_none(),
            "the sidecars come one at a time"
        );
        let range = json!({ "project_id": "alpha", "from": "2026-10-21", "to": null });
        let late = invoke(&window, "get_timeline", range, origin()).expect("a range");
        assert_eq!(late["milestones"].as_array().map(Vec::len), Some(1));
        let snapshot =
            json!({ "project_id": "alpha", "milestone_id": "01JCM100000000000000000000" });
        let sidecar =
            invoke(&window, "get_snapshot", snapshot, origin()).expect("get_snapshot is allowed");
        assert_eq!(sidecar["in_brief"], "The project starts. Nothing is late.");
        let elsewhere =
            json!({ "project_id": "beta", "milestone_id": "01JCM100000000000000000000" });
        assert_eq!(
            invoke(&window, "get_snapshot", elsewhere, origin()).unwrap(),
            Value::Null,
            "another project's milestone"
        );
    }

    #[test]
    fn the_moviola_refuses_what_is_not_one_of_its_ids() {
        let window = moviola_window();
        let long = "a".repeat(65);
        let refused = [
            ("get_timeline", json!({ "projectId": "alpha" })),
            ("get_timeline", json!({ "project_id": "gamma" })),
            ("get_timeline", json!({ "project_id": "../alpha" })),
            ("get_timeline", json!({ "project_id": "ALPHA" })),
            ("get_timeline", json!({ "project_id": long })),
            ("get_timeline", json!({ "project_id": 7 })),
            (
                "get_timeline",
                json!({ "project_id": "alpha", "from": "yesterday" }),
            ),
            (
                "get_timeline",
                json!({ "project_id": "alpha", "to": "2026-10-21".repeat(8) }),
            ),
            ("get_snapshot", json!({ "project_id": "alpha" })),
            (
                "get_snapshot",
                json!({ "project_id": "alpha", "milestone_id": "../01JCM100000000000000000000" }),
            ),
            (
                "get_snapshot",
                json!({ "project_id": "alpha", "milestone_id": "01JCM100000000000000000000.json" }),
            ),
            (
                "get_snapshot",
                json!({ "project_id": "alpha", "milestone_id": "" }),
            ),
        ];
        for (command, args) in refused {
            let outcome = invoke(&window, command, args.clone(), origin());
            assert!(
                outcome.is_err(),
                "{command} {args} was answered: {outcome:?}"
            );
        }
        let unknown =
            json!({ "project_id": "alpha", "milestone_id": "01JCZZZZZZZZZZZZZZZZZZZZZZ" });
        assert_eq!(
            invoke(&window, "get_snapshot", unknown, origin()).unwrap(),
            Value::Null
        );
        for from in [
            "https://example.invalid",
            "http://tauri.localhost.attacker.com",
        ] {
            let args = json!({ "project_id": "alpha" });
            assert_refused(
                invoke(&window, "get_timeline", args, from),
                &format!("get_timeline from {from}"),
            );
        }
    }

    /// The story as text: the document of `moviola export` for the whole project, in the language the app speaks,
    /// byte for byte the one `regia-runtime` composes for the CLI, decisions and references included. Refused for what
    /// is not one of the moviola's ids, and from another origin.
    #[test]
    fn the_story_is_the_export_of_the_project() {
        use regia_core::moviola::{ExportRequest, LinkSettings};
        let window = moviola_window();
        let story = invoke(
            &window,
            "get_story",
            json!({ "project_id": "alpha" }),
            origin(),
        )
        .expect("get_story is allowed");
        let folder =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/moviola/projects/alpha");
        let request = ExportRequest {
            project: "alpha",
            folder: &folder,
            from: None,
            to: None,
            direction: None,
        };
        let links = LinkSettings {
            owner: Some("acme".to_owned()),
            repo: Some("tasks".to_owned()),
            ..LinkSettings::default()
        };
        let catalog = regia_i18n::Catalog::new(Store::new(None).load().speaks());
        let expected =
            regia_runtime::export_story(&request, &links, &catalog).expect("alpha's story");
        assert_eq!(story, Value::String(expected.clone()));
        assert!(
            [
                "**Decisioni di quel periodo**",
                "**Decisions of that period**"
            ]
            .iter()
            .any(|decisions| expected.contains(decisions))
                && expected.contains("https://github.com/acme/tasks/issues/12")
                && expected.contains("`.regia/report/2026-10-19-12-present.md`"),
            "alpha's story has its decisions and references: {expected}"
        );
        for args in [
            json!({ "project_id": "gamma" }),
            json!({ "project_id": "../alpha" }),
            json!({ "projectId": "alpha" }),
            json!({ "project_id": 7 }),
            json!({ "project_id": "a".repeat(65) }),
        ] {
            let outcome = invoke(&window, "get_story", args.clone(), origin());
            assert!(outcome.is_err(), "get_story {args} was answered");
        }
        assert_refused(
            invoke(
                &window,
                "get_story",
                json!({ "project_id": "alpha" }),
                "https://example.invalid",
            ),
            "get_story from another origin",
        );
    }

    /// V26 (threat model §3.8): the principal is the sensitive field of `set_settings`. Without the system's
    /// «yes» nothing is written, `agents.toml` stays byte for byte and the other fields of the same change are not
    /// saved either; with it the principal is written, and the question was the core's own summary. The levers of
    /// projects and budget ask nothing.
    #[test]
    fn the_principal_changes_only_after_the_native_yes() {
        let dir =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-settings/principal");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mine = "# mine\nprobes = \"refused\"\n";
        std::fs::write(dir.join("agents.toml"), mine).unwrap();
        let answer = Answer::new(false);
        let console = Console::of(&stand(), Arc::clone(&answer), Login::answered(|_| Ok(())));
        let window = window_of_console(Store::new(Some(dir.clone())), Moviola::default(), console);
        let change = json!({ "settings": { "principal": "codex", "density": "comfortable" } });
        let refused = invoke(&window, "set_settings", change.clone(), origin());
        assert!(refused.is_err(), "{refused:?}");
        assert_eq!(
            std::fs::read_to_string(dir.join("agents.toml")).unwrap(),
            mine
        );
        let settings = invoke(&window, "get_settings", json!({}), origin()).unwrap();
        assert_eq!(
            settings["density"], "compact",
            "nothing of the change is saved"
        );
        let asked = answer.asked.lock().unwrap().clone();
        assert_eq!(asked.len(), 1, "one question");
        // The new principal and the old one, the review's deadline, the product's threshold (a test has no policy).
        for said in ["codex", "claude", "20", "75"] {
            assert!(asked[0].contains(said), "{said}: {}", asked[0]);
        }
        answer.yes.store(true, Ordering::SeqCst);
        let saved = invoke(&window, "set_settings", change, origin()).expect("confirmed");
        assert_eq!(saved["density"], "comfortable");
        assert_eq!(
            std::fs::read_to_string(dir.join("agents.toml")).unwrap(),
            format!("principal = \"codex\"\n{mine}")
        );
        let view =
            invoke(&window, "get_levers", json!({}), origin()).expect("get_levers is allowed");
        assert_eq!(view["services"]["principal"], "codex");
        assert_eq!(view["services"]["jobs"]["review"], "claude");
        assert_eq!(view["consent"], false);
        // The principal it is already asks nothing; an unknown service is refused before the core reads anything.
        invoke(
            &window,
            "set_settings",
            json!({ "settings": { "principal": "codex" } }),
            origin(),
        )
        .expect("the same principal");
        assert_eq!(answer.asked.lock().unwrap().len(), 2);
        assert!(
            invoke(
                &window,
                "set_settings",
                json!({ "settings": { "principal": "gemini" } }),
                origin()
            )
            .is_err()
        );
        assert_eq!(answer.asked.lock().unwrap().len(), 2);
        // The levers are reversible: a test's have no folder and no tracker, and they ask nothing.
        let budget = invoke(
            &window,
            "set_budget_levers",
            json!({ "change": { "automatic_max_pct": 50 } }),
            origin(),
        );
        assert!(budget.is_err(), "no folder in a test: {budget:?}");
        let projects = invoke(
            &window,
            "set_project_levers",
            json!({ "project_id": "alpha", "wip": 3 }),
            origin(),
        );
        assert!(projects.is_err(), "no tracker in a test: {projects:?}");
        assert!(
            invoke(
                &window,
                "set_project_levers",
                json!({ "project_id": "../x", "wip": 3 }),
                origin()
            )
            .is_err()
        );
        assert_eq!(
            invoke(&window, "get_project_levers", json!({}), origin()).unwrap(),
            json!([])
        );
        assert_eq!(answer.asked.lock().unwrap().len(), 2, "no lever asked");
    }
}
