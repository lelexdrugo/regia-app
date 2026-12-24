//! The build `app-measure` measures (`regia-conformance`), with the `measure` feature: the app as it ships, plus a page
//! that says when it is there. Never in a package: `build.rs` refuses the feature under the Tauri CLI, and
//! `tests/security.rs` reads what builds the packages.
//!
//! - **The marks.** [`SCRIPT`] runs in the webview before the page's own scripts and watches the DOM: the frontend is
//!   the same files in every build. Each mark is one [`Mark`] of a closed list, written with its instant to the file
//!   `<PRODUCT>_MEASURE_OUT` names. A page is «there» when it is in the DOM, not when it is painted: a window that
//!   another covers paints nothing.
//! - **The handicaps.** Three variables slow the app down or make it heavier by a known amount, so that `app-measure`
//!   can prove that it sees a slowdown before anyone trusts its numbers. Without them nothing here waits.

use std::io::Write as _;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

/// Says the marks: see the module.
pub const SCRIPT: &str = include_str!("measure.js");

/// What the page may say.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mark {
    /// The app's first screen is in the page.
    Page,
    /// That screen is the guided setup: there is no tracker, and no brief will come.
    Setup,
    /// The brief's queue is in the page (`data-brief`), or its read failed.
    BriefReady,
    BriefFailed,
    /// The brief's second phase has answered (`data-machine`), or failed.
    MachineReady,
    MachineFailed,
}

impl Mark {
    fn word(self) -> &'static str {
        match self {
            Mark::Page => "page",
            Mark::Setup => "setup",
            Mark::BriefReady => "brief-ready",
            Mark::BriefFailed => "brief-failed",
            Mark::MachineReady => "machine-ready",
            Mark::MachineFailed => "machine-failed",
        }
    }
}

/// On the main thread, where the webview's call arrives: the instant is read there, with no other queue before it.
#[tauri::command]
pub fn measure_mark(mark: Mark) {
    write(mark.word());
}

/// First of all in `main`: the build's profile, which says whether the numbers are those of the app as it ships.
pub fn start() {
    write(if cfg!(debug_assertions) {
        "started-debug"
    } else {
        "started"
    });
}

/// In the first answer the page waits for: the ballast and the delay a sanity check asked for. The delay holds the time
/// the ballast takes to be written, so the page is late by what was asked and no more. It is not at the start of
/// `main`: on Windows a process that sleeps before it has a window then starts slower too, by some hundred
/// milliseconds, and the amount would not be a known one.
pub fn slow_page() {
    let late = Instant::now() + Duration::from_millis(handicap("MEASURE_SLOW_PAGE_MS"));
    let bytes = handicap("MEASURE_BALLAST_MB") * 1_000_000;
    if bytes > 0 {
        let size = usize::try_from(bytes).expect("a ballast that fits in memory");
        // Written, so the system gives the pages, and never freed.
        std::hint::black_box(Box::leak(vec![0x5a_u8; size].into_boxed_slice()));
    }
    std::thread::sleep(late.saturating_duration_since(Instant::now()));
}

/// Once the brief is read, before the page has it: the delay a sanity check asked for. Before the read it would slow the
/// read too, for the same reason.
pub fn slow_brief() {
    std::thread::sleep(Duration::from_millis(handicap("MEASURE_SLOW_BRIEF_MS")));
}

fn handicap(name: &str) -> u64 {
    std::env::var(regia_identity::env_var(name))
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

/// One line, `<word> <microseconds since the epoch>`, at the end of the file `app-measure` reads. Without the variable
/// the app was started by hand, and nobody reads the marks.
fn write(word: &str) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_micros());
    let Some(path) = std::env::var_os(regia_identity::env_var("MEASURE_OUT")) else {
        return;
    };
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(format!("{word} {now}\n").as_bytes()));
    if let Err(error) = written {
        eprintln!("measure: {word} not written: {error}");
    }
}
