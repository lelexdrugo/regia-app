//! Test only, with the `smoke` feature: the webview reports what it rendered and what its probes found, and
//! the app exits. `regia-conformance`'s `app-smoke` compares the report with the CLI's brief; the probes are
//! judged here, so a failed probe fails `app-smoke` through the exit code.

use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Runtime};

/// Shorter than `app-smoke`'s two minutes, so a frontend that never reports costs this on each language,
/// and long enough for WebKitGTK under xvfb on a CI runner, which takes about 32 s to report, as it did
/// before this frontend.
const WATCHDOG: Duration = Duration::from_secs(90);

/// Ends the app if the webview never reports: a script that failed to load, or a navigation that left it.
pub fn start_watchdog() {
    std::thread::spawn(|| {
        std::thread::sleep(WATCHDOG);
        eprintln!(
            "smoke: the webview sent no report in {} s",
            WATCHDOG.as_secs()
        );
        std::process::exit(2);
    });
}

/// The core's events reach the webview: a ping every 250 ms, which the webview listens to with only
/// `core:event:allow-listen` and `core:event:allow-unlisten` (the threat model's minimal set, §3.3).
pub fn start_pings<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(250));
            // Before the window exists, or after it closed, there is nobody to tell.
            let _ = app.emit_to("main", "smoke-ping", ());
        }
    });
}

#[derive(Debug, Deserialize)]
struct Check {
    name: String,
    ok: bool,
    #[serde(default)]
    detail: String,
}

/// The threat model's hostile corpus (V07), parsed by the core as a view would get it: the webview renders
/// every case with the real renderer and checks the DOM, on each engine, under the real CSP. `shows` is the
/// text the DOM must show as text (`app/ui/src/lib/v07.ts`).
#[tauri::command]
pub fn smoke_corpus() -> Vec<Value> {
    regia_core::markdown::corpus::cases()
        .into_iter()
        .map(|case| {
            serde_json::json!({ "name": case.name, "document": regia_core::parse_document(&case.text()), "shows": case.shows })
        })
        .collect()
}

/// Stores the report where `app-smoke` reads it, then exits: 0 if the webview ran its checks and every one
/// passed, 1 otherwise, with the failures on stderr.
#[tauri::command]
pub fn smoke_report<R: Runtime>(app: AppHandle<R>, report: Value) -> Result<(), String> {
    let path =
        std::env::var(regia_identity::env_var("SMOKE_OUT")).map_err(|error| error.to_string())?;
    std::fs::write(path, report.to_string()).map_err(|error| error.to_string())?;
    let failures = match serde_json::from_value::<Vec<Check>>(report["checks"].clone()) {
        Ok(checks) if checks.is_empty() => vec!["the webview ran no check".to_owned()],
        Ok(checks) => checks
            .iter()
            .filter(|check| !check.ok)
            .map(|check| format!("{}: {}", check.name, check.detail))
            .collect(),
        Err(error) => vec![format!("the report has no list of checks: {error}")],
    };
    for failure in &failures {
        eprintln!("smoke check failed: {failure}");
    }
    app.exit(if failures.is_empty() { 0 } else { 1 });
    Ok(())
}
