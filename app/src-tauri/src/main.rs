#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(all(feature = "smoke", not(debug_assertions)))]
compile_error!("the smoke feature lets the webview write a file and quit the app: never in a release build");

mod ipc;
mod moviola;
mod navigation;
mod settings;
#[cfg(feature = "smoke")]
mod smoke;
mod update;

use std::path::PathBuf;

use regia_core::{Brief, BriefOptions};
use regia_i18n::Catalog;
use regia_runtime::{BriefError, config_message, load_brief};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Runtime, State, WebviewWindow, WebviewWindowBuilder};

use crate::ipc::{AppInfo, BriefView, UpdateCheck};
use crate::moviola::Moviola;
use crate::navigation::AppOrigin;
use crate::settings::{Settings, SettingsChange, Store};

/// Product, version, language and system. The webview renders the catalog itself, with Fluent: this
/// tells it which language.
#[tauri::command]
fn get_app_info(store: State<'_, Store>) -> AppInfo {
    AppInfo {
        product_name: regia_identity::PRODUCT_NAME.to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        language: store.load().speaks().tag().to_owned(),
        os: std::env::consts::OS.to_owned(),
        smoke: cfg!(feature = "smoke"),
    }
}

/// The round of updates the start runs, now (#812): a newer release is installed only after the native question.
/// Async, so the main thread stays free to show that question.
#[tauri::command]
async fn check_for_update<R: Runtime>(app: AppHandle<R>) -> UpdateCheck {
    update::check(app).await
}

/// Runs off the main thread: reading the tracker takes seconds.
#[tauri::command(async)]
fn get_brief(store: State<'_, Store>) -> Result<BriefView, String> {
    brief_view(load_brief(&BriefOptions::default()), &store)
}

/// The brief for the webview, or what it hears of a read that failed: an error of the tracker's configuration, such
/// as a `tracker.json` that does not match the anchor, in the catalog's words and in the language the app speaks
/// (`Settings::speaks`), read only then; any other as it is. The pattern of the moviola's `said`, for the brief's own
/// error (#767, #750/V3); the CLI says it in the system's language.
fn brief_view(read: Result<Brief, BriefError>, store: &Store) -> Result<BriefView, String> {
    read.map(|brief| BriefView::from(&brief)).map_err(|error| match error {
        BriefError::Format(error) => config_message(&error, &Catalog::new(store.load().speaks())),
        other => other.to_string(),
    })
}

/// The direction, the density and the language chosen in the app (`settings.rs`).
#[tauri::command]
fn get_settings(store: State<'_, Store>) -> Settings {
    store.load()
}

/// Saves the fields of `settings`, none of them sensitive, so no native confirmation (threat model §3.4), and
/// answers what is saved. The window's own colour and title bar follow the direction.
#[tauri::command]
fn set_settings<R: Runtime>(
    window: WebviewWindow<R>,
    store: State<'_, Store>,
    settings: SettingsChange,
) -> Result<Settings, String> {
    let saved = store.change(settings)?;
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

/// The main window keeps its size and title in `tauri.conf.json`, where `create: false` leaves it to this
/// function: the two handlers that keep the webview inside the app exist only on the builder (V09). Its
/// colour is the saved direction's ground from the start, so the frame before the page is not white.
fn open_main_window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let config = app.config().app.windows.iter().find(|window| window.label == "main").cloned();
    let config = config.expect("tauri.conf.json declares the main window");
    let direction = app.state::<Store>().load().direction;
    let origin = AppOrigin::current();
    WebviewWindowBuilder::from_config(app, &config)?
        .background_color(direction.ground())
        .theme(Some(direction.theme()))
        .on_navigation(move |url| origin.allows(url))
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()?;
    Ok(())
}

/// The updater plugin is registered for the core alone: no capability grants `updater:*`, so the ACL refuses
/// its four commands to the webview (threat model §3.9), and `update.rs` calls it from Rust. Its default
/// version comparator stays: none is set, so a lower or equal version is never offered (§3.10 point 5).
fn builder<R: Runtime>(builder: tauri::Builder<R>, store: Store, moviola: Moviola) -> tauri::Builder<R> {
    let builder = builder.manage(store).manage(moviola).plugin(tauri_plugin_updater::Builder::new().build());
    #[cfg(feature = "smoke")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        get_app_info,
        check_for_update,
        get_brief,
        moviola::list_projects,
        moviola::get_timeline,
        moviola::get_snapshot,
        get_settings,
        set_settings,
        smoke::smoke_report,
        smoke::smoke_corpus
    ]);
    #[cfg(not(feature = "smoke"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        get_app_info,
        check_for_update,
        get_brief,
        moviola::list_projects,
        moviola::get_timeline,
        moviola::get_snapshot,
        get_settings,
        set_settings
    ]);
    builder
}

fn main() {
    #[cfg(feature = "smoke")]
    smoke::start_watchdog();
    let store = Store::new(settings_dir());
    let mut context = tauri::generate_context!();
    settings::draw_first_paint(&mut context, store.clone());
    builder(tauri::Builder::default(), store, Moviola::default())
        .setup(|app| {
            #[cfg(feature = "smoke")]
            smoke::start_pings(app.handle().clone());
            open_main_window(app.handle())?;
            // A smoke run neither asks gh nor opens a dialog: it proves the webview, alone.
            #[cfg(not(feature = "smoke"))]
            update::start(app.handle().clone());
            Ok(())
        })
        .run(context)
        .expect("the app runs");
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
            Box::new(TrackerNames { owner: owner.into(), repo: "tracker".into(), project_number: "1".into(), project_id: "PROJECT_FIXTURE".into() })
        };
        let (file, anchor) = (local_config_file(Path::new("state")), anchor_file(Path::new("config")));
        V1Error::AnchorMismatch { file, anchor, found: tracker("example"), anchored: tracker("example-other") }
    }

    /// With the app's settings in one language and the system's in the other, the brief says an error of the
    /// tracker's configuration in the settings' language, while the error's own `Display`, the CLI's, stays in the
    /// system's; any other error as it is. A `<PRODUCT>_LANG` in the environment wins over the settings
    /// (`Settings::speaks`), and then the two languages are one.
    #[test]
    fn the_brief_says_the_anchor_s_error_in_the_language_of_the_settings() {
        let detected = Language::detect();
        let chosen = if detected == Language::It { LanguageTag::En } else { LanguageTag::It };
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-settings/brief-language");
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(Some(dir));
        let spoken = store.change(SettingsChange { language: Some(chosen), ..SettingsChange::default() }).unwrap().speaks();
        let asked = std::env::var(regia_identity::env_var("LANG")).is_ok_and(|value| !value.is_empty());
        assert_eq!(spoken == chosen.language(), !asked, "the settings' language, unless the variable asks for one");
        let expected = config_message(&anchor_error(), &Catalog::new(spoken));
        if !asked {
            assert_ne!(expected, BriefError::Format(anchor_error()).to_string(), "the system's language is the other one");
        }

        let said = brief_view(Err(BriefError::Format(anchor_error())), &store).err();
        assert_eq!(said.as_deref(), Some(expected.as_str()), "the anchor's error");
        let today = BriefError::Today { name: regia_identity::env_var("TODAY"), value: "yesterday".to_owned() };
        let as_it_is = today.to_string();
        assert_eq!(brief_view(Err(today), &store).err(), Some(as_it_is), "any other error as it is");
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

    use super::*;

    /// The settings stay in a folder of the test's own, never the user's configuration.
    fn window_with(dir: Option<PathBuf>) -> WebviewWindow<MockRuntime> {
        window_of(Store::new(dir), Moviola::default())
    }

    fn window_of(store: Store, moviola: Moviola) -> WebviewWindow<MockRuntime> {
        let app = builder(mock_builder(), store, moviola).build(tauri::generate_context!()).expect("the mock app");
        WebviewWindowBuilder::new(&app, "main", WebviewUrl::default()).build().expect("the main window")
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

    fn invoke(window: &WebviewWindow<MockRuntime>, command: &str, args: Value, from: &str) -> Result<Value, Value> {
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
            Err(error) => assert!(error.to_string().contains("not allowed"), "{call} failed after the ACL: {error}"),
        }
    }

    #[test]
    fn the_webview_reaches_its_own_commands() {
        let window = window();
        let info = invoke(&window, "get_app_info", json!({}), origin()).expect("get_app_info is allowed");
        assert_eq!(info["product_name"], regia_identity::PRODUCT_NAME);
        // A command without arguments ignores extra fields, and none of this build's commands panics.
        invoke(&window, "get_app_info", json!({ "extra": [1, 2, 3] }), origin()).expect("extra fields are ignored");
        let settings = invoke(&window, "get_settings", json!({}), origin()).expect("get_settings is allowed");
        assert_eq!(settings, json!({ "direction": "montaggio", "density": "compact", "language": null }));
    }

    #[test]
    fn set_settings_saves_known_fields_and_refuses_the_rest() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-settings/acl");
        let _ = std::fs::remove_dir_all(&dir);
        let window = window_with(Some(dir.clone()));
        let saved = invoke(&window, "set_settings", json!({ "settings": { "direction": "nero" } }), origin());
        assert_eq!(saved.expect("a known field is saved")["direction"], "nero");
        assert_eq!(invoke(&window, "get_settings", json!({}), origin()).unwrap()["direction"], "nero");
        assert!(std::fs::read_to_string(dir.join(settings::FILE)).unwrap().contains("direction = \"nero\""));
        for refused in [json!({ "theme": "nero" }), json!({ "direction": "purple" }), json!({ "path": "/etc" })] {
            let outcome = invoke(&window, "set_settings", json!({ "settings": refused }), origin());
            assert!(outcome.is_err(), "{refused} was accepted");
        }
        assert_eq!(invoke(&window, "get_settings", json!({}), origin()).unwrap()["direction"], "nero");
        // Without a configuration folder, nothing is written, and the webview hears why.
        assert!(invoke(&self::window(), "set_settings", json!({ "settings": { "density": "comfortable" } }), origin()).is_err());
    }

    #[test]
    fn everything_else_is_refused() {
        let window = window();
        let mut refused = vec![
            ("plugin:shell|execute", json!({ "program": "probe", "args": ["--version"] })),
            ("plugin:shell|spawn", json!({ "program": "probe", "args": [] })),
            ("plugin:fs|read_file", json!({ "path": "/etc/passwd" })),
            ("plugin:opener|open_url", json!({ "url": "https://example.invalid" })),
            ("plugin:window|set_title", json!({ "label": "main", "value": "x" })),
            ("plugin:webview|create_webview_window", json!({ "options": { "label": "x", "url": "https://example.invalid" } })),
            ("plugin:webview|internal_toggle_devtools", json!({})),
            ("plugin:event|emit", json!({ "event": "x", "payload": 1 })),
            ("plugin:event|listen", json!({ "event": "x", "target": { "kind": "Any" }, "handler": 3 })),
            ("plugin:app|version", json!({})),
            ("plugin:path|resolve_directory", json!({ "directory": 1 })),
            // Registered for the core, never granted to the webview (threat model §3.9).
            ("plugin:updater|check", json!({})),
            ("plugin:updater|download", json!({ "rid": 1 })),
            ("plugin:updater|install", json!({ "rid": 1 })),
            ("plugin:updater|download_and_install", json!({ "rid": 1 })),
            ("bootstrap", json!({})),
            ("read_file", json!({ "path": "/etc/passwd" })),
        ];
        if !cfg!(feature = "smoke") {
            refused.push(("smoke_report", json!({ "report": {} })));
        }
        for (command, args) in refused {
            assert_refused(invoke(&window, command, args, origin()), command);
        }
    }

    #[test]
    fn a_remote_page_reaches_nothing() {
        let window = window();
        for from in ["https://example.invalid", "http://tauri.localhost.attacker.com", "tauri://localhost.attacker.com"] {
            assert_refused(invoke(&window, "get_app_info", json!({}), from), &format!("get_app_info from {from}"));
        }
    }

    /// The moviola's fixtures, known as the registry would give them, so the commands never read the tracker.
    fn moviola_window() -> WebviewWindow<MockRuntime> {
        use regia_core::moviola::{LinkSettings, Project};
        let projects = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/moviola/projects");
        let project = |id: &str| Project { id: id.to_owned(), folder: projects.join(id), title: None };
        let links = LinkSettings { owner: Some("acme".to_owned()), repo: Some("tasks".to_owned()), ..LinkSettings::default() };
        window_of(Store::new(None), Moviola::with(vec![project("alpha"), project("beta")], links))
    }

    #[test]
    fn the_moviola_answers_by_its_ids_with_snake_case_arguments() {
        let window = moviola_window();
        let timeline = invoke(&window, "get_timeline", json!({ "project_id": "alpha" }), origin()).expect("get_timeline is allowed");
        assert_eq!(timeline["project"], "alpha");
        assert_eq!(timeline["milestones"].as_array().map(Vec::len), Some(7));
        let first = &timeline["milestones"][0];
        assert_eq!(first["links"]["issue"][0], json!({ "text": "#12", "url": "https://github.com/acme/tasks/issues/12" }));
        assert_eq!(first["kind"], "milestone");
        assert!(timeline.get("snapshot").is_none() && first.get("snapshot").is_none(), "the sidecars come one at a time");
        let range = json!({ "project_id": "alpha", "from": "2026-10-21", "to": null });
        let late = invoke(&window, "get_timeline", range, origin()).expect("a range");
        assert_eq!(late["milestones"].as_array().map(Vec::len), Some(1));
        let snapshot = json!({ "project_id": "alpha", "milestone_id": "01JCM100000000000000000000" });
        let sidecar = invoke(&window, "get_snapshot", snapshot, origin()).expect("get_snapshot is allowed");
        assert_eq!(sidecar["in_brief"], "The project starts. Nothing is late.");
        let elsewhere = json!({ "project_id": "beta", "milestone_id": "01JCM100000000000000000000" });
        assert_eq!(invoke(&window, "get_snapshot", elsewhere, origin()).unwrap(), Value::Null, "another project's milestone");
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
            ("get_timeline", json!({ "project_id": "alpha", "from": "yesterday" })),
            ("get_timeline", json!({ "project_id": "alpha", "to": "2026-10-21".repeat(8) })),
            ("get_snapshot", json!({ "project_id": "alpha" })),
            ("get_snapshot", json!({ "project_id": "alpha", "milestone_id": "../01JCM100000000000000000000" })),
            ("get_snapshot", json!({ "project_id": "alpha", "milestone_id": "01JCM100000000000000000000.json" })),
            ("get_snapshot", json!({ "project_id": "alpha", "milestone_id": "" })),
        ];
        for (command, args) in refused {
            let outcome = invoke(&window, command, args.clone(), origin());
            assert!(outcome.is_err(), "{command} {args} was answered: {outcome:?}");
        }
        let unknown = json!({ "project_id": "alpha", "milestone_id": "01JCZZZZZZZZZZZZZZZZZZZZZZ" });
        assert_eq!(invoke(&window, "get_snapshot", unknown, origin()).unwrap(), Value::Null);
        for from in ["https://example.invalid", "http://tauri.localhost.attacker.com"] {
            let args = json!({ "project_id": "alpha" });
            assert_refused(invoke(&window, "get_timeline", args, from), &format!("get_timeline from {from}"));
        }
    }
}
