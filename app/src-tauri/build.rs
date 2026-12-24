use std::path::Path;

use tauri_build::{AppManifest, Attributes};

/// The commands of a release build. Declaring them turns on Tauri's ACL for them: a command no capability
/// allows cannot be called from the webview. `tests/security.rs` (V02) keeps this list, the handlers in
/// `main.rs` and `capabilities/main.json` equal.
// Kept as written: that test cuts one name out of the text of this list to prove it notices a drift, and rustfmt
// would put each name on its own line (#649).
#[rustfmt::skip]
const COMMANDS: &[&str] = &[
    "get_app_info", "check_for_update", "install_update", "get_brief", "list_projects", "get_timeline", "get_snapshot", "get_story", "get_settings",
    "set_settings", "get_controller_status", "set_controller_state", "get_console_feed", "get_task", "decide_gate",
    "copy_context_pack", "get_daily", "close_daily", "get_machine_sections", "leave_idea", "get_session", "open_session",
    "get_session_transcript", "stop_session", "list_sessions", "get_levers", "get_project_levers", "set_project_levers",
    "set_budget_levers", "get_dailies_schedule", "set_dailies_schedule", "start_dailies",
    "get_programs", "confirm_programs", "get_dailies_file", "get_github", "get_setup_status", "run_setup_step",
    "run_first_project_step",
];

/// Test only: compiled in with the `smoke` feature, never in a release build (see `main.rs`).
const SMOKE_COMMANDS: &[&str] = &["smoke_report", "smoke_corpus", "smoke_capture"];

/// The frontend is built by Vite into `app/ui/dist`, and `tauri::generate_context!` embeds it.
const FRONTEND: &str = "../ui/dist";

fn main() {
    // The proc macro embeds the files without telling Cargo: a rebuilt frontend must rebuild the app.
    println!("cargo:rerun-if-changed={FRONTEND}");
    // With a path pattern, tauri-build leaves the watch to us: without it, an edited capability would
    // not reach the compiled ACL until something else rebuilt the app.
    println!("cargo:rerun-if-changed=capabilities");
    if !Path::new(FRONTEND).join("index.html").is_file() {
        panic!(
            "the frontend is not built: run `npm ci --ignore-scripts` and then `npm run build` in app/ui \
             (see app/ui/README.md)"
        );
    }

    let smoke = std::env::var_os("CARGO_FEATURE_SMOKE").is_some();
    let commands: &'static [&'static str] = if smoke {
        Vec::leak([COMMANDS, SMOKE_COMMANDS].concat())
    } else {
        COMMANDS
    };
    let capabilities = if smoke {
        "./capabilities/**/*.json"
    } else {
        "./capabilities/*.json"
    };
    let attributes = Attributes::new()
        .app_manifest(AppManifest::new().commands(commands))
        .capabilities_path_pattern(capabilities);
    tauri_build::try_build(attributes).expect("tauri build");
}
