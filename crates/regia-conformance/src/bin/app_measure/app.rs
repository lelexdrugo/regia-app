//! The app as the tool launches it: its folders, its marks, its memory and its end; then the two checks of the tool
//! itself, `--sanity` and `--against`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use regia_conformance::{
    Case, app_config_dir, bin_dir, fixture_for_rust, own_folders, prepare_case_state,
    prepare_state_dir,
};
use regia_exec::confirmed::Confirmed;
use regia_exec::{Detached, Launch, Pin, Program};
use regia_identity::{env_var, prototype_env_var};

use crate::Session;
use crate::load::Load;
use crate::numbers::{mb, median, noise};
use crate::system::{self, Member};

/// The call only the build for measuring holds, as text in its binary (`app/src-tauri/src/measure.js`).
pub const CALL: &str = "measure_mark";

/// How long a mark may take: a first brief on a slow line, and then some.
const LIMIT: Duration = Duration::from_secs(90);

/// How often the marks' file is read. The app writes each mark's instant, so this adds nothing to the times.
const POLL: Duration = Duration::from_millis(5);

/// Between the end of a launch's processes and the next launch.
const SETTLE: Duration = Duration::from_secs(1);

/// What the build for measuring can take from the app on purpose (`app/src-tauri/src/measure.rs`).
const HANDICAPS: [&str; 3] = [
    "MEASURE_SLOW_PAGE_MS",
    "MEASURE_SLOW_BRIEF_MS",
    "MEASURE_BALLAST_MB",
];

/// The release build of the product's binary `<name><suffix>`, beside this tool's own folder in `target/`.
pub fn built(suffix: &str) -> Option<PathBuf> {
    let file = format!(
        "{}{suffix}{}",
        regia_identity::PRODUCT_NAME,
        std::env::consts::EXE_SUFFIX
    );
    let path = bin_dir().parent()?.join("release").join(file);
    path.is_file().then_some(path)
}

pub fn holds_the_call(app: &Path) -> Result<bool, String> {
    let bytes = fs::read(app).map_err(|error| format!("the app does not read: {error}"))?;
    Ok(bytes
        .windows(CALL.len())
        .any(|window| window == CALL.as_bytes()))
}

pub enum Tracker {
    /// A dossier's, through the user's own `gh`.
    Real(PathBuf),
    /// The conformance's core case, through the fake `gh`.
    Fixture,
    /// None: the app opens its guided setup.
    None,
}

pub struct Bench {
    /// The app's launch with everything but what changes from one to the next.
    launch: Launch,
    tracker: Tracker,
    state: PathBuf,
}

/// The memory of the app and its webview's processes.
pub struct Footprint {
    pub bytes: u64,
    pub processes: usize,
}

impl Bench {
    /// The folders of the run, emptied: its state, its configuration and its webview's data. They last for all its
    /// launches, so that the second launch is a warm one.
    pub fn new(app: PathBuf, tracker: Tracker) -> Result<Bench, String> {
        let state = if matches!(tracker, Tracker::Fixture) {
            prepare_case_state("app-measure", &Case::named("core"))
        } else {
            let state = prepare_state_dir("app-measure");
            // The synthetic tracker would take the place of the real one, or of none.
            fs::remove_file(state.join("tracker.json"))
                .map_err(|error| format!("the run's state folder: {error}"))?;
            state
        };
        fs::write(state.join("no-input"), b"")
            .map_err(|error| format!("the run's state folder: {error}"))?;
        let launch = launch_of(&app, &tracker, &state)?;
        Ok(Bench {
            launch,
            tracker,
            state,
        })
    }

    pub fn has_a_tracker(&self) -> bool {
        !matches!(self.tracker, Tracker::None)
    }

    pub fn start(&self, handicaps: &[(&str, u64)]) -> Result<Run, String> {
        self.start_app(&self.launch, handicaps)
    }

    fn start_app(&self, launch: &Launch, handicaps: &[(&str, u64)]) -> Result<Run, String> {
        let marks = self.state.join("marks.txt");
        let _ = fs::remove_file(&marks);
        let mut launch = launch.clone().env(&env_var("MEASURE_OUT"), &marks);
        for (name, amount) in handicaps {
            launch = launch.env(&env_var(name), amount.to_string());
        }
        let began = SystemTime::now();
        // What the app prints can name the tracker's things: it goes to a file nobody prints.
        let process = launch
            .detach(&self.state.join("no-input"), &self.state.join("app.log"))
            .map_err(|error| format!("the app did not start: {error}"))?;
        Ok(Run {
            process,
            began,
            marks,
            held: self
                .state
                .join("webview2")
                .join("EBWebView")
                .join("lockfile"),
        })
    }
}

/// `app` on `tracker`, in the run's own state and configuration. Once for all its launches: placing the fake `gh` anew
/// before each would have the system's antivirus look at a new program while the brief waits for it.
fn launch_of(app: &Path, tracker: &Tracker, state: &Path) -> Result<Launch, String> {
    let bare = regia_exec::harness::launch(app, &[], state);
    let mut fake = None;
    let launch = match tracker {
        Tracker::Fixture => {
            let responses = Case::named("core").responses_path();
            let gh = format!("gh{}", std::env::consts::EXE_SUFFIX);
            fake = Some(state.join("fake-gh").join(gh));
            fixture_for_rust(bare, &responses, state).0
        }
        Tracker::Real(home) => on_this_machine(bare, state).env(&prototype_env_var("HOME"), home),
        Tracker::None => on_this_machine(bare, state).without(&prototype_env_var("HOME")),
    };
    confirm_the_programs(state, fake.as_deref())?;
    // None of the handicaps comes from the shell.
    let launch = HANDICAPS
        .iter()
        .fold(launch, |launch, name| launch.without(&env_var(name)));
    Ok(launch.env("WEBVIEW2_USER_DATA_FOLDER", state.join("webview2")))
}

/// The run's own state and configuration, on the machine's real clock and home: `gh` keeps its sign-in there, and git
/// its configuration.
fn on_this_machine(bare: Launch, state: &Path) -> Launch {
    let home = |first: &str, second: &str| {
        std::env::var_os(first)
            .or_else(|| std::env::var_os(second))
            .unwrap_or_default()
    };
    own_folders(bare, state)
        .env("HOME", home("HOME", "USERPROFILE"))
        .env("USERPROFILE", home("USERPROFILE", "HOME"))
        .without(&env_var("TODAY"))
        .without(&env_var("NOW"))
        .without(&env_var("ENGINE"))
}

/// The owner's yes to the programs the app starts, in the run's own configuration: without it the app asks with a
/// window of the system, and the brief waits for the answer.
fn confirm_the_programs(state: &Path, gh: Option<&Path>) -> Result<(), String> {
    let confirmed: Vec<Confirmed> = Program::GUARDED
        .into_iter()
        .filter_map(|program| match gh {
            Some(fake) if program == Program::Gh => Pin::at(program, fake).ok(),
            _ => Pin::resolve(program).ok(),
        })
        .map(|pin| Confirmed::of(&pin))
        .collect();
    regia_runtime::programs::write(&app_config_dir(state), &confirmed)
}

/// The app, running. Dropped, it is killed with everything it started.
pub struct Run {
    process: Detached,
    began: SystemTime,
    marks: PathBuf,
    /// On Windows, the file WebView2 keeps while a process of it uses the folder.
    held: PathBuf,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.process.kill();
    }
}

/// The marks of a file: each word with its instant, in microseconds since the epoch. A line half written is not there
/// yet.
fn marks_of(text: &str) -> Vec<(&str, u64)> {
    text.split_inclusive('\n')
        .filter_map(|line| line.strip_suffix('\n')?.split_once(' '))
        .filter_map(|(word, at)| Some((word, at.parse().ok()?)))
        .collect()
}

impl Run {
    /// Milliseconds from the launch to the mark `word`.
    pub fn wait(&mut self, word: &str) -> Result<f64, String> {
        let limit = Instant::now() + LIMIT;
        loop {
            let text = fs::read_to_string(&self.marks).unwrap_or_default();
            let marks = marks_of(&text);
            if let Some((_, at)) = marks.iter().find(|(mark, _)| *mark == word) {
                let began = self
                    .began
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_micros());
                return Ok((f64::from(
                    u32::try_from(u128::from(*at).saturating_sub(began)).unwrap_or(u32::MAX),
                )) / 1000.0);
            }
            let said = |mark: &str| word != "page" && marks.iter().any(|(word, _)| *word == mark);
            if said("brief-failed") {
                return Err(
                    "the brief did not read: is gh signed in, and may it read this tracker?"
                        .to_owned(),
                );
            }
            if said("machine-failed") {
                return Err("the brief's second phase failed".to_owned());
            }
            if said("setup") {
                return Err("the app opened its guided setup: the folder has no tracker".to_owned());
            }
            self.still_runs()?;
            if Instant::now() > limit {
                return Err(format!("no `{word}` from the app in {} s", LIMIT.as_secs()));
            }
            std::thread::sleep(POLL);
        }
    }

    pub fn is_debug(&self) -> bool {
        fs::read_to_string(&self.marks).is_ok_and(|text| text.starts_with("started-debug "))
    }

    /// The memory of the app and its webview's processes, once nothing else it started runs: a `gh` or a `git` of the
    /// moment is not the app at rest.
    pub fn memory(&self) -> Result<Footprint, String> {
        let root = self.process.pid();
        let limit = Instant::now() + Duration::from_secs(20);
        loop {
            let family = system::family(root);
            let others: Vec<&str> = family
                .iter()
                .filter(|member| member.pid != root && !member.is_webview())
                .map(|member| member.name.as_str())
                .collect();
            if others.is_empty() {
                return sum(&family);
            }
            if Instant::now() > limit {
                return Err(format!("the app still runs {}", others.join(", ")));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Ends the app and everything it started, and waits until all of it is gone and the webview's folder is free: a
    /// webview still closing holds it, and the next launch would fail on it or wait for it.
    pub fn stop(mut self) -> Result<(), String> {
        let family = system::family(self.process.pid());
        self.process.kill().map_err(|error| error.to_string())?;
        let limit = Instant::now() + Duration::from_secs(20);
        while family.iter().any(Member::runs) || self.held.exists() {
            if Instant::now() > limit {
                return Err("the app's processes did not end".to_owned());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(SETTLE);
        Ok(())
    }

    /// The error of an app that ended before it was asked to.
    fn still_runs(&mut self) -> Result<(), String> {
        match self.process.try_wait() {
            Ok(Some(status)) => Err(format!("the app ended by itself, {status}")),
            _ => Ok(()),
        }
    }
}

/// A sum without the webview's processes would be a small number and a wrong one: it is an error.
fn sum(family: &[Member]) -> Result<Footprint, String> {
    if !family.iter().any(Member::is_webview) {
        return Err(format!(
            "none of the webview's processes was found among {}",
            family.len()
        ));
    }
    let mut footprint = Footprint {
        bytes: 0,
        processes: 0,
    };
    for member in family {
        match system::memory(member.pid) {
            Some(bytes) => {
                footprint.bytes += bytes;
                footprint.processes += 1;
            }
            None if member.runs() => {
                return Err(format!("the memory of {} was not read", member.name));
            }
            None => {}
        }
    }
    Ok(footprint)
}

/// T7's one run: from the start of the process to its end, in milliseconds, as a shell starts it.
#[cfg(not(windows))]
pub fn time_cli(cli: &Path) -> Result<f64, String> {
    let began = Instant::now();
    check_cli(cli)?;
    Ok(began.elapsed().as_secs_f64() * 1000.0)
}

/// T7's one run: from the start of the process to its end, in milliseconds, as a shell starts it. Not through
/// [`check_cli`]: on Windows a run that `regia-exec` holds together (created suspended, put in a job, its threads
/// listed) costs some forty milliseconds more than the program, nearly the whole threshold.
#[cfg(windows)]
pub fn time_cli(cli: &Path) -> Result<f64, String> {
    static CHILDREN: std::sync::OnceLock<Option<system::Children>> = std::sync::OnceLock::new();
    let children = CHILDREN
        .get_or_init(system::Children::count)
        .as_ref()
        .ok_or("the system does not count this process's children")?;
    let began = Instant::now();
    regia_exec::harness::spawn_background(cli, &["--version"], &[])
        .map_err(|error| format!("the command line did not start: {error}"))?;
    while children.running().is_some_and(|running| running > 0) {
        if began.elapsed() > LIMIT {
            return Err("the command line did not end".to_owned());
        }
        std::thread::sleep(Duration::from_micros(200));
    }
    Ok(began.elapsed().as_secs_f64() * 1000.0)
}

/// The command line answers: once, before it is timed, and warm from then on.
pub fn check_cli(cli: &Path) -> Result<(), String> {
    let folder = regia_exec::neutral_folder();
    let launch = regia_exec::harness::launch(cli, &["--version".to_owned()], &folder);
    let status = regia_exec::harness::start(launch)
        .and_then(regia_exec::harness::Running::finish)
        .map_err(|error| format!("the command line did not run: {error}"))?;
    status
        .success()
        .then_some(())
        .ok_or(format!("the command line ended with {status}"))
}

/// What `--sanity` takes from the app, each from launches of its own: two seconds and 100 MB before its page, and two
/// seconds before its brief. The delay is far above the noise of a series, which is some hundred milliseconds while
/// something else is compiled.
const SLOW_MS: u64 = 2000;
const BALLAST_MB: u64 = 100;
/// How far from the known amount the difference may fall.
const TOLERANCE: f64 = 0.25;
const SANITY_RUNS: usize = 5;

/// The known slowdown: launches of the app as it is and of the same app with a handicap, in turn, so a load that
/// changes falls on all. The medians must differ by about what was taken; if they do not, the numbers of this tool on
/// this machine do not count.
pub fn sanity(session: &Session) -> Result<ExitCode, String> {
    let tracker = match &session.options.home {
        Some(home) => Tracker::Real(home.clone()),
        None => Tracker::Fixture,
    };
    let bench = Bench::new(session.app()?, tracker)?;
    let one = |handicaps: &[(&str, u64)]| -> Result<[f64; 3], String> {
        let mut run = bench.start(handicaps)?;
        let page = run.wait("page")?;
        let brief = run.wait("brief-ready")?;
        run.wait("machine-ready")?;
        // Long enough for the page to be drawn: what is compared is two apps of the same age.
        std::thread::sleep(Duration::from_secs(2));
        let memory = mb(run.memory()?.bytes);
        run.stop()?;
        Ok([page, brief, memory])
    };
    one(&[])?;
    let runs = session.options.runs.unwrap_or(SANITY_RUNS);
    let mut load = Load::start();
    let (mut plain, mut page, mut brief) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..runs {
        plain.push(one(&[])?);
        page.push(one(&[(HANDICAPS[0], SLOW_MS), (HANDICAPS[2], BALLAST_MB)])?);
        brief.push(one(&[(HANDICAPS[1], SLOW_MS)])?);
        load.look();
    }
    println!("load: {}", load.end());
    for (name, series) in [
        ("as it is", &plain),
        ("its page late", &page),
        ("its brief late", &brief),
    ] {
        let raw: Vec<String> = series
            .iter()
            .map(|[page, brief, memory]| format!("{page:.0}/{brief:.0}/{memory:.0}"))
            .collect();
        println!(
            "raw, {name}, ms to the page / ms to the brief / MB: {}",
            raw.join(" ")
        );
    }
    println!(
        "\n| The app with | Expected | Seen | Medians, n {runs} each | |\n|---|---|---|---|---|"
    );
    let mut passed = true;
    for (at, what, unit, expected, slowed) in [
        (0, "its page late, on T1", "ms", SLOW_MS, &page),
        (1, "its brief late, on T2", "ms", SLOW_MS, &brief),
        (2, "more memory, on T3", "MB", BALLAST_MB, &page),
    ] {
        let of =
            |series: &[[f64; 3]]| median(&series.iter().map(|run| run[at]).collect::<Vec<_>>());
        let (before, after) = (of(&plain), of(slowed));
        let ok = about(after - before, expected as f64);
        passed &= ok;
        println!(
            "| {what} | {expected:+} {unit} ± {:.0} % | {:+.0} {unit} | {before:.0} → {after:.0} {unit} | {} |",
            TOLERANCE * 100.0,
            after - before,
            if ok { "PASS" } else { "FAIL" }
        );
    }
    println!(
        "\nsanity: {}",
        if passed {
            "PASS, the tool sees a known slowdown and a known weight"
        } else {
            "FAIL, the numbers taken here do not count"
        }
    );
    Ok(if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn about(seen: f64, expected: f64) -> bool {
    (seen - expected).abs() <= expected * TOLERANCE
}

const AGAINST_RUNS: usize = 10;

/// What the feature itself costs: this build and one without it, launched in turn on the synthetic tracker, timed from
/// outside by what both show. The window, where the system says it with one call, comes before the page. The first call
/// to the tracker comes after it, since the page asks for the brief once it is there: the script's own cost is before
/// that call.
pub fn against(session: &Session, other: &Path) -> Result<ExitCode, String> {
    if holds_the_call(other)? {
        return Err("--against takes an app built without the measure feature".to_owned());
    }
    let bench = Bench::new(session.app()?, Tracker::Fixture)?;
    let other = launch_of(other, &bench.tracker, &bench.state)?;
    let calls = bench.state.join("fake-gh").join("calls.log");
    let one = |launch: &Launch| -> Result<[Option<f64>; 2], String> {
        let _ = fs::remove_file(&calls);
        let began = Instant::now();
        let mut run = bench.start_app(launch, &[])?;
        let mut seen = [None, None];
        let windows = system::window_shown(run.process.pid()).is_some();
        while seen[1].is_none() || (windows && seen[0].is_none()) {
            let ms = began.elapsed().as_secs_f64() * 1000.0;
            if seen[0].is_none() && system::window_shown(run.process.pid()) == Some(true) {
                seen[0] = Some(ms);
            }
            if seen[1].is_none() && calls.is_file() {
                seen[1] = Some(ms);
            }
            run.still_runs()?;
            if began.elapsed() > LIMIT {
                return Err("an app showed no window, or never asked its tracker".to_owned());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        run.stop()?;
        Ok(seen)
    };
    one(&bench.launch)?;
    one(&other)?;
    let runs = session.options.runs.unwrap_or(AGAINST_RUNS);
    let mut load = Load::start();
    let (mut without, mut with) = (Vec::new(), Vec::new());
    for turn in 0..runs {
        // Each goes first as often as the other.
        if turn % 2 == 0 {
            without.push(one(&other)?);
            with.push(one(&bench.launch)?);
        } else {
            with.push(one(&bench.launch)?);
            without.push(one(&other)?);
        }
        load.look();
    }
    println!("load: {}", load.end());
    println!(
        "\n| From the launch to | Without the feature | With it | Difference | Noise | |\n|---|---|---|---|---|---|"
    );
    for (at, what) in [(0, "the window"), (1, "the first call to the tracker")] {
        let of = |series: &[[Option<f64>; 2]]| {
            series.iter().filter_map(|run| run[at]).collect::<Vec<_>>()
        };
        let (before, after) = (of(&without), of(&with));
        if before.is_empty() || after.is_empty() {
            println!("| {what} | not read on this system | | | | |");
            continue;
        }
        let difference = median(&after) - median(&before);
        let noise = noise(&before).max(noise(&after));
        println!(
            "| {what} | {:.0} ms | {:.0} ms | {difference:+.0} ms | {noise:.0} ms | {} |",
            median(&before),
            median(&after),
            if difference.abs() <= noise {
                "within the noise"
            } else {
                "MORE THAN THE NOISE: say it beside T1 and T2"
            }
        );
    }
    println!(
        "\nn {runs} each, medians; the noise is the width of the middle half of the wider series"
    );
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_counts_once_its_line_is_whole() {
        let text = "started 100\npage 2500\nbrief-ready 31";
        assert_eq!(marks_of(text), [("started", 100), ("page", 2500)]);
        assert!(marks_of("page soon\n").is_empty());
    }

    /// The judge of the judge: a tool that sees nothing, half, or twice of what was taken fails its sanity check.
    #[test]
    fn the_sanity_check_fails_a_tool_that_does_not_see_the_slowdown() {
        for seen in [1000.0, 1200.0, 800.0] {
            assert!(about(seen, 1000.0), "{seen}");
        }
        for seen in [0.0, 500.0, 2000.0, -1000.0] {
            assert!(!about(seen, 1000.0), "{seen}");
        }
    }
}
