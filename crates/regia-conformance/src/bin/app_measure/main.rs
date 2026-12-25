//! Measures the whole app against its targets (T1 to T4 and T7 of the dossier's plan), and says by itself how far its
//! numbers can be trusted. How to run it, for whoever has the machine: `docs/measure.md`.
//!
//! - **T1** from the launch to the first page, warm: the median of 10.
//! - **T2** from the launch to the first brief, on a real tracker that it only reads: the median of 5. The brief's
//!   second phase is reported beside it.
//! - **T3** the memory of the app and its webview's processes, a minute after the brief and, with `--rest`, later.
//! - **T4** the size of the packages in a folder.
//! - **T7** `regia --version`: the median of 10.
//!
//! The app is the release build with its `measure` feature (`app/src-tauri/src/measure.rs`), whose page says when it is
//! there. Each run has a state, a configuration and a webview's folder of its own under `target/`, so the machine's own
//! are never read nor written, the controller stays off, and nothing is written to the tracker.
//!
//! **What a number is worth.** The load of the processor and the builds under way are written before and after each
//! series. On a busy machine, a CI runner, WSL, a virtual machine, a fixture, or with other counts than the method's, a
//! number is «not a reference»: it is shown, and gets no verdict. `--sanity` slows the app down and makes it heavier by
//! a known amount, and fails if that is not what the tool sees. `--against` compares the build with a release build
//! without the feature. Only times and numbers are printed: no path, no title, nothing the app said.
//!
//!     cargo run -p regia-conformance --bin app-measure -- --home <dossier> --packages <folder>

mod app;
mod load;
mod numbers;
mod system;
mod table;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use serde::Deserialize;

use app::{Bench, CALL, Tracker, check_cli, time_cli};
use load::Load;
use numbers::{mb, median, spread};
use table::{Row, Verdict, judge};

const USAGE: &str = "\
usage: app-measure [--home <dossier> | --fixture] [--packages <folder>] [--rest <seconds>]
                   [--only T1,T2,T3,T4,T7] [--runs <n>] [--app <file>] [--cli <file>]
       app-measure --sanity [--home <dossier>] [--runs <n>] [--app <file>]
       app-measure --against <file> [--runs <n>] [--app <file>]

  --home      the folder of the dossier whose tracker T2 reads; it is only read
  --fixture   a synthetic tracker in its place: never a reference
  --packages  the folder with the packages of a release: T4
  --rest      one more reading of the memory, after this many seconds (3600 for the reference)
  --only      these targets alone
  --runs      this many launches in each series, in place of the method's: never a reference
  --app       the app, built in release with its measure feature; target/release by default
  --cli       the command line, built in release; target/release by default
  --sanity    slows the app down and makes it heavier by a known amount, and checks that it shows
  --against   an app built in release without the feature: what the feature itself costs";

/// The thresholds, in one file that release.yml reads too.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
struct Targets {
    t1: Timed,
    t2: Timed,
    t3: Memory,
    t4: Packages,
    t7: Timed,
}

#[derive(Debug, Deserialize)]
struct Timed {
    max_ms: f64,
    runs: usize,
}

#[derive(Debug, Deserialize)]
struct Memory {
    max_mb: f64,
    after_s: u64,
    max_growth_percent: f64,
    growth_after_s: u64,
}

#[derive(Debug, Deserialize)]
struct Packages {
    /// By the end of the package's name.
    max_mb: BTreeMap<String, f64>,
}

fn targets() -> Targets {
    serde_json::from_str(include_str!("../../../targets.json")).expect("targets.json")
}

#[derive(Debug, PartialEq)]
enum Mode {
    Targets,
    Sanity,
    Against(PathBuf),
}

#[derive(Debug)]
struct Options {
    mode: Mode,
    home: Option<PathBuf>,
    fixture: bool,
    packages: Option<PathBuf>,
    rest: Option<u64>,
    only: Vec<String>,
    runs: Option<usize>,
    app: Option<PathBuf>,
    cli: Option<PathBuf>,
}

const ALL: [&str; 5] = ["T1", "T2", "T3", "T4", "T7"];

impl Options {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
        let mut options = Options {
            mode: Mode::Targets,
            home: None,
            fixture: false,
            packages: None,
            rest: None,
            only: ALL.map(str::to_owned).to_vec(),
            runs: None,
            app: None,
            cli: None,
        };
        while let Some(flag) = args.next() {
            let mut value = || args.next().ok_or(format!("{flag} takes a value"));
            match flag.as_str() {
                "--home" => options.home = Some(folder(&flag, &value()?)?),
                "--fixture" => options.fixture = true,
                "--packages" => options.packages = Some(folder(&flag, &value()?)?),
                "--rest" => options.rest = Some(number(&flag, &value()?)?),
                "--runs" => options.runs = Some(number(&flag, &value()?)? as usize),
                "--app" => options.app = Some(file(&flag, &value()?)?),
                "--cli" => options.cli = Some(file(&flag, &value()?)?),
                "--sanity" => options.mode = Mode::Sanity,
                "--against" => options.mode = Mode::Against(file(&flag, &value()?)?),
                "--only" => {
                    options.only = value()?.split(',').map(str::to_uppercase).collect();
                    if let Some(other) = options
                        .only
                        .iter()
                        .find(|name| !ALL.contains(&name.as_str()))
                    {
                        return Err(format!("{other} is not one of {}", ALL.join(", ")));
                    }
                }
                other => return Err(format!("{other} is not an option")),
            }
        }
        if options.fixture && options.home.is_some() {
            return Err("--home and --fixture name two trackers".to_owned());
        }
        Ok(options)
    }

    fn asks(&self, target: &str) -> bool {
        self.only.iter().any(|name| name == target)
    }

    /// The command as the table shows it, with no path of this machine.
    fn command(&self) -> String {
        let mut words = vec!["app-measure".to_owned()];
        match &self.mode {
            Mode::Targets => {}
            Mode::Sanity => words.push("--sanity".to_owned()),
            Mode::Against(_) => words.push("--against <app without measure>".to_owned()),
        }
        if self.home.is_some() {
            words.push("--home <dossier>".to_owned());
        }
        if self.fixture {
            words.push("--fixture".to_owned());
        }
        if self.packages.is_some() {
            words.push("--packages <folder>".to_owned());
        }
        if let Some(rest) = self.rest {
            words.push(format!("--rest {rest}"));
        }
        if self.only.len() < ALL.len() {
            words.push(format!("--only {}", self.only.join(",")));
        }
        if let Some(runs) = self.runs {
            words.push(format!("--runs {runs}"));
        }
        words.join(" ")
    }
}

fn number(flag: &str, text: &str) -> Result<u64, String> {
    match text.parse() {
        Ok(number) if number > 0 => Ok(number),
        _ => Err(format!("{flag} takes a number above zero")),
    }
}

fn folder(flag: &str, text: &str) -> Result<PathBuf, String> {
    let path = std::path::absolute(text).map_err(|error| format!("{flag}: {error}"))?;
    path.is_dir()
        .then_some(path)
        .ok_or(format!("{flag} takes a folder that is there"))
}

fn file(flag: &str, text: &str) -> Result<PathBuf, String> {
    let path = std::path::absolute(text).map_err(|error| format!("{flag}: {error}"))?;
    path.is_file()
        .then_some(path)
        .ok_or(format!("{flag} takes a file that is there"))
}

/// Whether a machine's model is a virtual one's.
fn is_virtual(model: &str) -> bool {
    let model = model.to_lowercase();
    [
        "virtual",
        "vmware",
        "kvm",
        "hvm",
        "qemu",
        "xen",
        "parallels",
        "bochs",
    ]
    .iter()
    .any(|name| model.contains(name))
}

/// Everything a mode needs.
struct Session {
    options: Options,
    targets: Targets,
    machine: String,
    /// Why no number of this machine is a reference, whatever its load.
    reasons: Vec<String>,
    /// Why no number of the app is one: its build, or its tracker.
    of_the_app: Vec<String>,
}

impl Session {
    fn new(options: Options) -> Session {
        let machine = system::machine();
        let mut reasons = machine.not_a_reference;
        if std::env::var_os("CI").is_some() {
            reasons.push("a CI runner".to_owned());
        }
        let mut of_the_app = Vec::new();
        if options.fixture {
            of_the_app.push("a synthetic tracker".to_owned());
        }
        Session {
            machine: format!(
                "{}, {}, {:.0} GB",
                machine.system, machine.processor, machine.memory_gb
            ),
            reasons,
            of_the_app,
            targets: targets(),
            options,
        }
    }

    fn app(&self) -> Result<PathBuf, String> {
        let app = match &self.options.app {
            Some(app) => app.clone(),
            None => app::built("-app").ok_or(
                "no app in target/release: build it with `cargo build --release --locked -p regia-app --features measure`",
            )?,
        };
        if !app::holds_the_call(&app)? {
            return Err(format!(
                "the app is not the build for measuring (no {CALL} in it): build it with `--features measure`"
            ));
        }
        Ok(app)
    }

    fn cli(&self) -> Result<PathBuf, String> {
        match &self.options.cli {
            Some(cli) => Ok(cli.clone()),
            None => app::built("").ok_or_else(|| {
                "no command line in target/release: build it with `cargo build --release --locked -p regia-cli`".to_owned()
            }),
        }
    }

    fn bench(&self) -> Result<Bench, String> {
        let tracker = match &self.options.home {
            Some(home) => Tracker::Real(home.clone()),
            None if self.options.fixture => Tracker::Fixture,
            None => Tracker::None,
        };
        Bench::new(self.app()?, tracker)
    }

    /// The launches of a series: the method's, or the ones asked for, and then the reason it is no reference.
    fn runs(&self, method: usize, reasons: &mut Vec<String>) -> usize {
        match self.options.runs {
            Some(runs) if runs != method => {
                reasons.push(format!("{runs} launches, not {method}"));
                runs
            }
            _ => method,
        }
    }

    /// T1, T2 or T7: `runs` times of `one`, against `target`; `others` are the reasons of what is measured.
    fn timed(
        &self,
        name: &'static str,
        what: &str,
        target: &Timed,
        others: &[String],
        one: &mut dyn FnMut() -> Result<f64, String>,
    ) -> Row {
        let mut reasons = [&self.reasons[..], others].concat();
        let runs = self.runs(target.runs, &mut reasons);
        let threshold = format!("median of {} ≤ {} ms", target.runs, target.max_ms);
        let mut load = Load::start();
        let mut times = Vec::new();
        for _ in 0..runs {
            match one() {
                Ok(ms) => times.push(ms),
                Err(why) => return Row::missing(name, what, threshold, why, true),
            }
            load.look();
        }
        let load = load.end();
        reasons.extend(load.reasons());
        let digits = usize::from(target.max_ms < 100.0);
        println!(
            "{name} raw, ms: {}",
            times
                .iter()
                .map(|ms| format!("{ms:.digits$}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        let middle = median(&times);
        Row {
            target: name,
            what: what.to_owned(),
            threshold,
            value: format!("{middle:.digits$} ms ({})", spread(&times, digits)),
            verdict: judge(middle <= target.max_ms, reasons),
            load: load.to_string(),
        }
    }

    fn measure(&mut self) -> Result<Vec<Row>, String> {
        let mut rows = Vec::new();
        let options = &self.options;
        if ["T1", "T2", "T3"].iter().any(|name| options.asks(name)) {
            let bench = self.bench()?;
            eprintln!(
                "app-measure: windows of the app open and close by themselves; leave the machine alone"
            );
            let first = bench.start(&[]).and_then(|mut run| {
                let ms = run.wait("page")?;
                if run.is_debug() {
                    self.of_the_app.push("a debug build".to_owned());
                }
                run.stop().map(|()| ms)
            })?;
            println!("first launch, not counted: {first:.0} ms");
            self.launches(&bench, &mut rows);
        }
        if self.options.asks("T4") {
            rows.extend(self.packages());
        }
        if self.options.asks("T7") {
            let what = "`regia --version`, start to end";
            rows.push(
                match self.cli().and_then(|cli| check_cli(&cli).map(|()| cli)) {
                    Ok(cli) => {
                        self.timed("T7", what, &self.targets.t7, &[], &mut || time_cli(&cli))
                    }
                    Err(why) => Row::missing(
                        "T7",
                        what,
                        format!("≤ {} ms", self.targets.t7.max_ms),
                        why,
                        true,
                    ),
                },
            );
        }
        Ok(rows)
    }

    /// T1, T2 and T3, on the app itself.
    fn launches(&self, bench: &Bench, rows: &mut Vec<Row>) {
        if self.options.asks("T1") {
            let page = if bench.has_a_tracker() {
                "launch to the first page, warm"
            } else {
                "launch to the first page, warm (the guided setup: no tracker)"
            };
            rows.push(
                self.timed("T1", page, &self.targets.t1, &self.of_the_app, &mut || {
                    let mut run = bench.start(&[])?;
                    let ms = run.wait("page")?;
                    run.stop().map(|()| ms)
                }),
            );
        }
        if self.options.asks("T2") {
            let what = "launch to the first brief";
            if bench.has_a_tracker() {
                let mut whole = Vec::new();
                rows.push(
                    self.timed("T2", what, &self.targets.t2, &self.of_the_app, &mut || {
                        let mut run = bench.start(&[])?;
                        let ms = run.wait("brief-ready")?;
                        whole.push(run.wait("machine-ready")?);
                        run.stop().map(|()| ms)
                    }),
                );
                if !whole.is_empty() {
                    println!(
                        "T2, the brief's second phase, no threshold: {:.0} ms ({})",
                        median(&whole),
                        spread(&whole, 0)
                    );
                }
            } else {
                let threshold = format!(
                    "median of {} ≤ {} ms",
                    self.targets.t2.runs, self.targets.t2.max_ms
                );
                let why = "no tracker: --home <dossier>".to_owned();
                rows.push(Row::missing("T2", what, threshold, why, false));
            }
        }
        if self.options.asks("T3") {
            let target = &self.targets.t3;
            match self.rest(bench) {
                Ok(read) => rows.extend(read),
                Err(why) => rows.push(Row::missing(
                    "T3",
                    "memory at rest",
                    format!("≤ {} MB", target.max_mb),
                    why,
                    true,
                )),
            }
        }
    }

    /// T3: one launch, left alone. A minute counts from the brief on screen, whole, or from the page without a tracker.
    fn rest(&self, bench: &Bench) -> Result<Vec<Row>, String> {
        let target = &self.targets.t3;
        let load = Load::start();
        let mut run = bench.start(&[])?;
        run.wait(if bench.has_a_tracker() {
            "machine-ready"
        } else {
            "page"
        })?;
        // A shorter rest takes the place of the minute; a longer one comes after it.
        let first = self
            .options
            .rest
            .map_or(target.after_s, |rest| rest.min(target.after_s));
        std::thread::sleep(Duration::from_secs(first));
        let early = run.memory()?;
        let mut late = None;
        if let Some(rest) = self.options.rest.filter(|rest| *rest > first) {
            eprintln!("app-measure: {rest} s at rest");
            std::thread::sleep(Duration::from_secs(rest - first));
            late = Some((rest, run.memory()?));
        }
        run.stop()?;
        let load = load.end();
        let mut reasons = [&self.reasons[..], &self.of_the_app].concat();
        reasons.extend(load.reasons());
        if first != target.after_s {
            reasons.push(format!("after {first} s, not {}", target.after_s));
        }
        if !bench.has_a_tracker() {
            reasons.push("no brief on screen".to_owned());
        }
        let bytes = mb(early.bytes);
        let mut rows = vec![Row {
            target: "T3",
            what: format!("{} after {first} s at rest", system::MEMORY),
            threshold: format!("≤ {} MB", target.max_mb),
            value: format!("{bytes:.1} MB in {} processes", early.processes),
            verdict: judge(bytes <= target.max_mb, reasons.clone()),
            load: load.to_string(),
        }];
        if let Some((rest, late)) = late {
            let growth = (mb(late.bytes) / bytes - 1.0) * 100.0;
            if rest != target.growth_after_s {
                reasons.push(format!("after {rest} s, not {}", target.growth_after_s));
            }
            rows.push(Row {
                target: "T3",
                what: format!("the same, after {rest} s"),
                threshold: format!("at most {} % more", target.max_growth_percent),
                value: format!(
                    "{:.1} MB in {} processes, {growth:+.1} %",
                    mb(late.bytes),
                    late.processes
                ),
                verdict: judge(growth <= target.max_growth_percent, reasons),
                load: load.to_string(),
            });
        }
        Ok(rows)
    }

    /// T4: every package in the folder that has a threshold, by the end of its name. Neither the load nor the machine
    /// changes a size, so it always has a verdict.
    fn packages(&self) -> Vec<Row> {
        let what = "a package's size";
        let missing = |name: &str, max: f64, why: &str| {
            Row::missing(
                "T4",
                &format!("{what}, *{name}"),
                format!("≤ {max} MB"),
                why.to_owned(),
                false,
            )
        };
        let Some(folder) = &self.options.packages else {
            return vec![Row::missing(
                "T4",
                what,
                "by package".to_owned(),
                "no folder: --packages <folder>".to_owned(),
                false,
            )];
        };
        let mut files = Vec::new();
        files_in(folder, &mut files);
        self.targets
            .t4
            .max_mb
            .iter()
            .flat_map(|(end, max)| {
                let rows: Vec<Row> = files
                    .iter()
                    .filter(|(name, _)| name.ends_with(end.as_str()))
                    .map(|(name, bytes)| Row {
                        target: "T4",
                        what: name.clone(),
                        threshold: format!("≤ {max} MB"),
                        value: format!("{:.2} MB", mb(*bytes)),
                        verdict: judge(mb(*bytes) <= *max, Vec::new()),
                        load: "no matter".to_owned(),
                    })
                    .collect();
                if rows.is_empty() {
                    vec![missing(end, *max, "not in the folder")]
                } else {
                    rows
                }
            })
            .collect()
    }
}

fn files_in(folder: &Path, out: &mut Vec<(String, u64)>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_in(&path, out);
        } else if let Ok(data) = path.metadata() {
            out.push((entry.file_name().to_string_lossy().into_owned(), data.len()));
        }
    }
    out.sort();
}

fn run(options: Options) -> Result<ExitCode, String> {
    let mut session = Session::new(options);
    println!("machine: {}", session.machine);
    println!("command: {}", session.options.command());
    match &session.options.mode {
        Mode::Sanity => return app::sanity(&session),
        Mode::Against(other) => return app::against(&session, &other.clone()),
        Mode::Targets => {}
    }
    let rows = session.measure()?;
    println!();
    print!(
        "{}",
        table::markdown(&rows, &session.machine, &session.options.command())
    );
    if rows
        .iter()
        .any(|row| matches!(row.verdict, Verdict::Failed(_)))
    {
        return Ok(ExitCode::from(2));
    }
    Ok(if rows.iter().any(|row| row.verdict == Verdict::Missed) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// In this tool's own test of T7 it is also the command line that is timed: asked for its version with this variable
/// set, it lives that many milliseconds and ends.
fn stand_in() -> Option<u64> {
    let asked = std::env::args().skip(1).eq(["--version".to_owned()]);
    let ms = std::env::var(regia_identity::env_var("MEASURE_STAND_IN_MS")).ok()?;
    ms.parse().ok().filter(|_| asked)
}

/// 0 when everything asked for was measured; 1 when a reference missed its threshold or the sanity check failed; 2
/// when something could not be measured, or on an option that does not read.
fn main() -> ExitCode {
    if let Some(ms) = stand_in() {
        std::thread::sleep(Duration::from_millis(ms));
        return ExitCode::SUCCESS;
    }
    let args = std::env::args().skip(1);
    if args.len() == 0 || std::env::args().any(|arg| arg == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match Options::parse(args).and_then(run) {
        Ok(code) => code,
        Err(why) => {
            eprintln!("app-measure: {why}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(words: &[&str]) -> Result<Options, String> {
        Options::parse(words.iter().map(|word| (*word).to_owned()))
    }

    /// The command of the table names no folder and no file of the machine, which the options do.
    #[test]
    fn the_command_shown_holds_no_path() {
        let here = env!("CARGO_MANIFEST_DIR");
        let options = parse(&[
            "--home",
            here,
            "--packages",
            here,
            "--rest",
            "3600",
            "--only",
            "t2,T4",
            "--runs",
            "3",
        ])
        .unwrap();
        assert!(options.asks("T2") && options.asks("T4") && !options.asks("T1"));
        assert_eq!(
            options.command(),
            "app-measure --home <dossier> --packages <folder> --rest 3600 --only T2,T4 --runs 3"
        );
    }

    #[test]
    fn an_option_that_does_not_read_is_an_error() {
        let here = env!("CARGO_MANIFEST_DIR");
        for words in [
            vec!["--homes"],
            vec!["--home"],
            vec!["--home", "no-such-folder"],
            vec!["--app", here],
            vec!["--only", "T1,T5"],
            vec!["--rest", "soon"],
            vec!["--runs", "0"],
            vec!["--fixture", "--home", here],
        ] {
            assert!(parse(&words).is_err(), "{words:?} was read");
        }
    }

    /// The thresholds of the plan, as the one file has them: this is the second place on purpose, so that a change of
    /// that file is a change of a test too.
    #[test]
    fn the_thresholds_are_the_plan_s() {
        let targets = targets();
        assert_eq!((targets.t1.max_ms, targets.t1.runs), (900.0, 10));
        assert_eq!((targets.t2.max_ms, targets.t2.runs), (8000.0, 5));
        assert_eq!((targets.t7.max_ms, targets.t7.runs), (50.0, 10));
        assert_eq!((targets.t3.max_mb, targets.t3.after_s), (300.0, 60));
        assert_eq!(
            (targets.t3.max_growth_percent, targets.t3.growth_after_s),
            (10.0, 3600)
        );
        let packages: Vec<(&str, f64)> = targets
            .t4
            .max_mb
            .iter()
            .map(|(end, max)| (end.as_str(), *max))
            .collect();
        assert_eq!(
            packages,
            [
                ("-setup.exe", 10.0),
                (".AppImage", 120.0),
                (".deb", 15.0),
                (".dmg", 30.0)
            ]
        );
    }

    #[test]
    fn a_virtual_machine_is_told_by_its_model() {
        for model in [
            "Microsoft Corporation Virtual Machine",
            "VMware7,1",
            "QEMU Standard PC",
            "Xen HVM domU",
        ] {
            assert!(is_virtual(model), "{model}");
        }
        for model in [
            "ASUSTeK Zenbook UX5406",
            "Microsoft Corporation Surface Laptop 7",
            "",
        ] {
            assert!(!is_virtual(model), "{model}");
        }
    }
}
