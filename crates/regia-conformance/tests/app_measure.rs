//! `app-measure` on what needs no window: the sizes of the packages in a folder (T4) and the start of a command line
//! (T7). T7's stand-in lives for a time this test chooses, so the tool is checked against a known answer, as its
//! `--sanity` checks the app's. The launches of the app are checked by that option, by hand and in the CI's `measure`
//! job: they need the app built in release.

use std::fs;
use std::path::{Path, PathBuf};

use regia_exec::Output;

const TOOL: &str = env!("CARGO_BIN_EXE_app-measure");
const PROBE: &str = env!("CARGO_BIN_EXE_probe");

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("app-measure")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a folder under target/");
    dir
}

fn tool(args: &[&str], folder: &Path, env: &[(&str, &str)]) -> Output {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    env.iter()
        .fold(
            regia_exec::harness::launch(Path::new(TOOL), &args, folder),
            |launch, (name, value)| launch.env(name, value),
        )
        .run()
        .expect("the tool runs")
}

/// The cells of the table's rows, without the header's two.
fn rows(output: &Output) -> Vec<Vec<String>> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| line.starts_with("| T"))
        .filter(|line| !line.starts_with("| Target"))
        .map(|line| {
            line.trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().to_owned())
                .collect()
        })
        .collect()
}

/// A package of `bytes`, in a folder of its own, as `gh run download` leaves each artifact.
fn package(folder: &Path, name: &str, bytes: u64) {
    let dir = folder.join(name.rsplit('.').next().expect("an extension"));
    fs::create_dir_all(&dir).expect("the artifact's folder");
    fs::File::create(dir.join(name))
        .and_then(|file| file.set_len(bytes))
        .expect("a package");
}

/// Each package against its own threshold, to the byte, on any machine and under any load; one that is not there is
/// said, and a file with no threshold is left out. A missed one is the tool's exit code. No path of the machine is
/// printed.
#[test]
fn the_packages_are_judged_by_their_size_alone() {
    let dir = folder("packages");
    package(&dir, "app_1.0.0_x64-setup.exe", 10_000_000);
    package(&dir, "app_1.0.0_amd64.deb", 4_000_000);
    package(&dir, "app_1.0.0_amd64.AppImage", 90_000_000);
    package(&dir, "app-1.0.0-1.x86_64.rpm", 900_000_000);
    let shown = dir.display().to_string();
    let args = ["--only", "T4", "--packages", &shown];

    let output = tool(&args, &dir, &[]);
    assert!(output.status.success(), "{:?}", output.status);
    let verdicts: Vec<(String, String, String)> = rows(&output)
        .into_iter()
        .map(|row| (row[1].clone(), row[3].clone(), row[4].clone()))
        .collect();
    let row = |what: &str, value: &str, verdict: &str| {
        (what.to_owned(), value.to_owned(), verdict.to_owned())
    };
    assert_eq!(
        verdicts,
        [
            row("app_1.0.0_x64-setup.exe", "10.00 MB", "met"),
            row("app_1.0.0_amd64.AppImage", "90.00 MB", "met"),
            row("app_1.0.0_amd64.deb", "4.00 MB", "met"),
            row(
                "a package's size, *.dmg",
                "none",
                "not measured: not in the folder"
            ),
        ]
    );
    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(
        !printed.contains(&shown),
        "a path of the machine: {printed}"
    );

    // One byte more is over.
    package(&dir, "app_1.0.0_x64-setup.exe", 10_000_001);
    let output = tool(&args, &dir, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(rows(&output)[0][4], "MISSED");
}

/// A command line that lives 400 ms measures 400 ms and little more: the time is the process's, from its start to its
/// end. With other counts than the method's it is no reference, whatever the machine is doing.
#[test]
fn a_command_line_of_a_known_length_measures_that_length() {
    let dir = folder("command-line");
    let (beat, ready) = (dir.join("beat"), dir.join("ready"));
    let output = tool(
        &["--only", "T7", "--runs", "3", "--cli", PROBE],
        &dir,
        &[
            ("REGIA_PROBE_MODE", "tree"),
            ("REGIA_PROBE_LIFE_MS", "400"),
            ("REGIA_PROBE_BEAT", &beat.display().to_string()),
            ("REGIA_PROBE_READY", &ready.display().to_string()),
        ],
    );
    assert!(output.status.success(), "{:?}", output.status);
    let rows = rows(&output);
    let value = &rows[0][3];
    let ms: f64 = value
        .split(' ')
        .next()
        .and_then(|number| number.parse().ok())
        .expect("a number of milliseconds");
    // The upper bound is wide: the suite's other tests load the machine.
    assert!((400.0..2400.0).contains(&ms), "{value}");
    assert!(
        rows[0][4].starts_with("not a reference (") && rows[0][4].contains("3 launches, not 10"),
        "{}",
        rows[0][4]
    );
}

/// What cannot be measured is an error of its own, never a number.
#[test]
fn a_command_line_that_fails_is_no_number() {
    let dir = folder("failing");
    // The probe reads its mode's variables, and without them it ends with an error.
    let output = tool(
        &["--only", "T7", "--cli", PROBE],
        &dir,
        &[("REGIA_PROBE_MODE", "tree")],
    );
    assert_eq!(output.status.code(), Some(2));
    let rows = rows(&output);
    assert_eq!(rows[0][3], "none");
    assert!(rows[0][4].starts_with("FAILED: "), "{}", rows[0][4]);
}
