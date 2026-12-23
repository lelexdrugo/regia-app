//! Test only, with the `smoke` feature: the webview reports what it rendered and what its probes found, and
//! the app exits. `regia-conformance`'s `app-smoke` compares the report with the CLI's brief; the probes are
//! judged here, so a failed probe fails `app-smoke` through the exit code. Before its report the webview can
//! show the moviola's views one by one, for `app-smoke` to photograph (`smoke_capture`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, LogicalSize, Runtime, WebviewWindow};

/// Shorter than `app-smoke`'s three minutes, so a frontend that never reports costs this on each language,
/// and long enough for WebKitGTK under xvfb on a CI runner, which takes about 32 s to report, as it did
/// before this frontend, and then for the views `app-smoke` photographs in one of the runs.
const WATCHDOG: Duration = Duration::from_secs(150);

/// The window while the views are photographed: wide enough for a project's moviola to keep its frame beside the
/// stage, which `app.css` puts under it below 1180 px, as in the screenshots of the moviola's overview.
const VIEWS_SIZE: LogicalSize<f64> = LogicalSize {
    width: 1440.0,
    height: 900.0,
};

/// How long the webview waits for `app-smoke`'s screenshot of one view.
const SHOT_LIMIT: Duration = Duration::from_secs(30);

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

/// `app-smoke`'s answer for a view it photographed, which the webview gets as it is.
#[derive(Debug, Serialize, Deserialize)]
pub struct Shot {
    /// The screenshot's file in the run's folder, or none: the run asks for no screenshot.
    file: Option<String>,
    /// Why none was taken, or what `app-smoke` says of the one taken.
    detail: String,
    /// The view to show next, or none: the views end here.
    next: Option<NextView>,
}

/// A view to show: its name, the app's address that shows it, and a selector of the DOM that matches once the view
/// shows its data.
#[derive(Debug, Serialize, Deserialize)]
pub struct NextView {
    view: String,
    address: String,
    ready: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Answer {
    Shot(Shot),
    Failed { error: String },
}

/// The views `app-smoke` photographs, one at a time (#597 of the dossier): once the screen of a view has drawn, the
/// webview names the view and waits here while `app-smoke` takes the system's screenshot of the screen, the window
/// in front of it. The two talk through the run's folder of screenshots, which `app-smoke` names in a variable:
/// `<view>.want` asks, `<view>.done` answers. A run without the variable takes none, and says so, as on Windows and
/// in the second language. Off the main thread, so the window keeps drawing while it waits.
#[tauri::command(async)]
pub fn smoke_capture<R: Runtime>(window: WebviewWindow<R>, view: String) -> Result<Shot, String> {
    static SIZED: AtomicBool = AtomicBool::new(false);
    let Some(dir) = std::env::var_os(regia_identity::env_var("SMOKE_SHOTS")).map(PathBuf::from)
    else {
        return Ok(Shot {
            file: None,
            detail: "this run asks for no screenshot".to_owned(),
            next: None,
        });
    };
    let valid = (1..=32).contains(&view.len())
        && view
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'-');
    if !valid {
        return Err(format!("not a view's name: {view}"));
    }
    if !SIZED.swap(true, Ordering::SeqCst) {
        window
            .set_size(VIEWS_SIZE)
            .map_err(|error| error.to_string())?;
        // The page lays itself out again in the new width before the first screenshot.
        std::thread::sleep(Duration::from_millis(800));
    }
    // In front: an app started from a terminal is not always the frontmost window on macOS.
    let _ = window.set_focus();
    let done = dir.join(format!("{view}.done"));
    std::fs::write(dir.join(format!("{view}.want")), b"").map_err(|error| error.to_string())?;
    let asked = Instant::now();
    loop {
        if let Ok(text) = std::fs::read_to_string(&done) {
            return match serde_json::from_str::<Answer>(&text) {
                Ok(Answer::Shot(shot)) => Ok(shot),
                Ok(Answer::Failed { error }) => Err(error),
                Err(error) => Err(format!("app-smoke's answer for {view}: {error}")),
            };
        }
        if asked.elapsed() > SHOT_LIMIT {
            return Err(format!(
                "no screenshot of {view} in {} s",
                SHOT_LIMIT.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
