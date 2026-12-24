//! Stands in for any program regia-exec starts, in `tests/exec.rs`. By default it prints, as JSON,
//! what it received: its own path, argv, stdin, folder and environment. `REGIA_PROBE_MODE`, which a
//! test sets by name, asks for something else:
//!
//! - `tree`: start a grandchild in `beat` mode, wait for its first beat, then create the file named by
//!   `REGIA_PROBE_READY`, the signal that the grandchild runs, and sleep until its life has passed: the
//!   milliseconds in `REGIA_PROBE_LIFE_MS`, or [`LIFE`] without it. The test makes the life far longer than any
//!   deadline it gives: a run that ignored its deadline then returns, and fails its test instead of hanging it
//!   (#657), and the end of the run kills the grandchild;
//! - `beat`: append a byte to the file named by `REGIA_PROBE_BEAT` every 50 ms, without end;
//! - `flood`: write to stdout without end.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

const MODE: &str = "REGIA_PROBE_MODE";
const BEAT: &str = "REGIA_PROBE_BEAT";
const READY: &str = "REGIA_PROBE_READY";
const LIFE_MS: &str = "REGIA_PROBE_LIFE_MS";

/// How long `tree` lives when `REGIA_PROBE_LIFE_MS` does not say.
const LIFE: Duration = Duration::from_secs(120);

/// The life of `tree`: `REGIA_PROBE_LIFE_MS`, or [`LIFE`].
fn life() -> Duration {
    std::env::var(LIFE_MS)
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map_or(LIFE, Duration::from_millis)
}

fn main() {
    match std::env::var(MODE).unwrap_or_default().as_str() {
        "tree" => {
            let born = Instant::now();
            let life = life();
            let exe = std::env::current_exe().expect("own path");
            let beat = std::env::var_os(BEAT).expect("REGIA_PROBE_BEAT");
            let ready = std::env::var_os(READY).expect("REGIA_PROBE_READY");
            regia_exec::harness::spawn_background(
                &exe,
                &[],
                &[(MODE, OsStr::new("beat")), (BEAT, &beat)],
            )
            .expect("the grandchild starts");
            let beaten = || Path::new(&beat).metadata().is_ok_and(|beat| beat.len() > 0);
            while !beaten() && born.elapsed() < life {
                std::thread::sleep(Duration::from_millis(10));
            }
            if beaten() {
                std::fs::write(&ready, b"").expect("the signal");
            }
            std::thread::sleep(life.saturating_sub(born.elapsed()));
        }
        "beat" => {
            let path = std::env::var_os(BEAT).expect("REGIA_PROBE_BEAT");
            loop {
                if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
                    let _ = file.write_all(b".");
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        "flood" => {
            let chunk = vec![b'x'; 64 * 1024];
            let mut out = std::io::stdout().lock();
            while out.write_all(&chunk).is_ok() {}
        }
        _ => echo(),
    }
}

fn echo() {
    let mut stdin = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut stdin);
    let lossy = |value: &OsStr| value.to_string_lossy().into_owned();
    let env: BTreeMap<String, String> = std::env::vars_os()
        .map(|(name, value)| (lossy(&name), lossy(&value)))
        .collect();
    let report = serde_json::json!({
        "exe": std::env::current_exe().map(|path| path.display().to_string()).unwrap_or_default(),
        "argv": std::env::args_os().skip(1).map(|arg| lossy(&arg)).collect::<Vec<_>>(),
        "stdin": String::from_utf8_lossy(&stdin),
        "cwd": std::env::current_dir().map(|path| path.display().to_string()).unwrap_or_default(),
        "env": env,
    });
    print!("{report}");
}
