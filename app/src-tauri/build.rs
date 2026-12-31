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
    "set_settings", "get_controller_status", "set_controller_state", "release_session", "get_console_feed", "get_task", "decide_gate", "defer_gate",
    "copy_context_pack", "get_daily", "close_daily", "get_machine_sections", "leave_idea", "get_session", "open_session",
    "get_session_transcript", "stop_session", "list_sessions", "get_levers", "get_project_levers", "set_project_levers",
    "set_budget_levers", "get_dailies_schedule", "set_dailies_schedule", "start_dailies",
    "get_programs", "confirm_programs", "get_dailies_file", "get_github", "get_setup_status", "run_setup_step",
    "run_first_project_step", "open_external_link",
];

/// Test only: compiled in with the `smoke` feature, never in a release build (see `main.rs`).
const SMOKE_COMMANDS: &[&str] = &["smoke_report", "smoke_corpus", "smoke_capture"];

/// The mark of the build `app-measure` measures, with the `measure` feature: never in a package (see `main`).
const MEASURE_COMMANDS: &[&str] = &["measure_mark"];

/// The frontend is built by Vite into `app/ui/dist`, and `tauri::generate_context!` embeds it.
const FRONTEND: &str = "../ui/dist";

fn main() {
    // The proc macro embeds the files without telling Cargo: a rebuilt frontend must rebuild the app.
    println!("cargo:rerun-if-changed={FRONTEND}");
    // With a path pattern, tauri-build leaves the watch to us: without it, an edited capability would
    // not reach the compiled ACL until something else rebuilt the app.
    println!("cargo:rerun-if-changed=capabilities");
    println!("cargo:rerun-if-changed=capabilities-measure");
    if !Path::new(FRONTEND).join("index.html").is_file() {
        panic!(
            "the frontend is not built: run `npm ci --ignore-scripts` and then `npm run build` in app/ui \
             (see app/ui/README.md)"
        );
    }

    let feature = |name: &str| std::env::var_os(format!("CARGO_FEATURE_{name}")).is_some();
    // Only the Tauri CLI makes packages, and it hands its `--config` files down in this variable: release.yml always
    // passes one.
    if feature("MEASURE") && std::env::var_os("TAURI_CONFIG").is_some() {
        panic!(
            "the measure feature never goes into a package: build it with cargo, not with the Tauri CLI"
        );
    }
    // One pattern a build: `measure`'s capability is in a folder beside `capabilities`, where the other two do not look.
    let (extra, capabilities): (&[&str], &'static str) = if feature("SMOKE") {
        (SMOKE_COMMANDS, "./capabilities/**/*.json")
    } else if feature("MEASURE") {
        (MEASURE_COMMANDS, "./capabilities*/*.json")
    } else {
        (&[], "./capabilities/*.json")
    };
    let commands: &'static [&'static str] = Vec::leak([COMMANDS, extra].concat());
    let attributes = Attributes::new()
        .app_manifest(AppManifest::new().commands(commands))
        .capabilities_path_pattern(capabilities);
    tauri_build::try_build(attributes).expect("tauri build");
}
