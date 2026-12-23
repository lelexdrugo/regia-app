//! The dailies' chat outside the tick: its schedule changed in the controller's configuration, as the app's settings
//! change it, and its start by hand through the composition the CLI and the app share (`regia_runtime::dailies`), and
//! through the binary's `dailies start`.
//!
//! - **The schedule** changes in the dailies entry's hour, days and switch only: every other byte of the file stays,
//!   and a file that does not read is refused and never written over.
//! - **The start** writes the cursor `avvia-giornalieri` as the prototype writes it, says the last chat open until its
//!   closing file is there, and through the binary exits 3 over an open chat and 1 without the chat's surface, with
//!   the facade table's keys, starting no session with nobody in front of it.
//!
//! The configurations are synthetic, of the dossier's shape. 2026-10-22 is a Thursday.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, NaiveDateTime};
use regia_agents::{
    Dry, LaunchError, LaunchRequest, LaunchSurface, Receipt, ServiceId, SurfaceKind, WakeOutcome,
};
use regia_conformance::{bin_dir, prepare_state_dir, regia_binary};
use regia_controller::schedule::{
    ChatAgent, ChatSurface, DailiesSchedule, SettingError, Started, dailies_schedule,
    with_dailies_schedule,
};
use regia_exec::Program;
use regia_exec::harness::launch;
use regia_identity::{config_dir_var, env_var, prototype_env_var};
use regia_runtime::dailies::{
    Configured, ScheduleError, Spec, configured_in, schedule_with, set_schedule_in, start_with,
};
use regia_store::{CursorName, ProjectId, Store, WallTime};
use serde_json::{Value, json};

/// The dossier's shape: Windows line ends, a note with accents that names the dailies' words as text, an operation
/// before the dailies and one after, the dailies entry on lines of its own.
const CONFIG: &str = "{\r\n  \"_nota\": \"Operazioni a orario: «giornalieri» alle 9; \\\"nome\\\": \\\"giornalieri\\\", \\\"ora\\\": \\\"09:00\\\" è solo testo.\",\r\n  \"operazioni\": [\r\n    {\"nome\": \"sera\", \"ora\": \"18:00\", \"giorni\": \"tutti\", \"azione\": \"chat\", \"prompt\": \"regia: brief\", \"attiva\": false},\r\n    {\r\n      \"nome\": \"giornalieri\",\r\n      \"ora\": \"09:00\",\r\n      \"giorni\": \"lun-ven\",\r\n      \"azione\": \"chat\",\r\n      \"prompt\": \"regia: giornalieri\",\r\n      \"attiva\": true\r\n    },\r\n    {\"nome\": \"cronista\", \"ora\": \"19:00\", \"giorni\": \"tutti\", \"azione\": \"cronista\"}\r\n  ]\r\n}\r\n";

fn schedule(hour: (u32, u32), days: &[u32], active: bool) -> DailiesSchedule {
    DailiesSchedule {
        hour,
        days: days.iter().copied().collect(),
        active,
    }
}

const WEEKDAYS: [u32; 5] = [0, 1, 2, 3, 4];

// ---------- the schedule ----------

#[test]
fn the_schedule_reads_the_dailies_entry() {
    assert_eq!(
        dailies_schedule(CONFIG),
        Ok(schedule((9, 0), &WEEKDAYS, true))
    );
}

/// The three values change where they stand, and every other byte stays: the note, the other operations, the
/// spacing, the line ends.
#[test]
fn only_the_dailies_values_change_and_every_other_byte_stays() {
    let edited = with_dailies_schedule(CONFIG, &schedule((7, 15), &[0, 2, 4], false))
        .unwrap()
        .unwrap();
    let expected = CONFIG
        .replacen(
            "      \"ora\": \"09:00\",\r\n",
            "      \"ora\": \"07:15\",\r\n",
            1,
        )
        .replacen(
            "      \"giorni\": \"lun-ven\",\r\n",
            "      \"giorni\": \"lun,mer,ven\",\r\n",
            1,
        )
        .replacen(
            "      \"attiva\": true\r\n",
            "      \"attiva\": false\r\n",
            1,
        );
    assert_eq!(edited, expected);
    assert_eq!(
        dailies_schedule(&edited),
        Ok(schedule((7, 15), &[0, 2, 4], false))
    );
    assert_eq!(
        with_dailies_schedule(&edited, &schedule((7, 15), &[0, 2, 4], false)),
        Ok(None),
        "the file says it already: nothing to write"
    );
    let every_day = with_dailies_schedule(CONFIG, &schedule((9, 0), &[0, 1, 2, 3, 4, 5, 6], true))
        .unwrap()
        .unwrap();
    assert_eq!(
        every_day,
        CONFIG.replacen(
            "      \"giorni\": \"lun-ven\",\r\n",
            "      \"giorni\": \"tutti\",\r\n",
            1
        )
    );
}

/// A key the entry does not have is added after its last key, spaced as the entry spaces its keys; a key whose absence
/// already says the value asked is not added.
#[test]
fn a_key_the_entry_lacks_is_added_after_its_last_key_spaced_as_its_keys() {
    let inline = "{\"operazioni\": [{\"nome\": \"giornalieri\", \"ora\": \"09:00\", \"azione\": \"chat\", \"prompt\": \"regia: giornalieri\"}]}\n";
    assert_eq!(
        dailies_schedule(inline),
        Ok(schedule((9, 0), &[0, 1, 2, 3, 4, 5, 6], true)),
        "no days: every day; no switch: on"
    );
    assert_eq!(
        with_dailies_schedule(inline, &schedule((9, 0), &WEEKDAYS, false)).unwrap(),
        Some("{\"operazioni\": [{\"nome\": \"giornalieri\", \"ora\": \"09:00\", \"azione\": \"chat\", \"prompt\": \"regia: giornalieri\", \"giorni\": \"lun-ven\", \"attiva\": false}]}\n".to_owned())
    );
    assert_eq!(
        with_dailies_schedule(inline, &schedule((9, 0), &[0, 1, 2, 3, 4, 5, 6], true)),
        Ok(None)
    );
    let lines = CONFIG.replacen(",\r\n      \"attiva\": true", "", 1);
    assert_eq!(
        with_dailies_schedule(&lines, &schedule((9, 0), &WEEKDAYS, false)).unwrap(),
        Some(CONFIG.replacen("\"attiva\": true\r\n", "\"attiva\": false\r\n", 1))
    );
}

/// A file that does not read, with no dailies entry, with an entry that does not hold or repeats a key, and a schedule
/// that does not hold: refused, and nothing to write.
#[test]
fn what_does_not_read_or_hold_is_refused() {
    let unreadable = |text: &str| {
        matches!(
            with_dailies_schedule(text, &schedule((8, 0), &WEEKDAYS, true)),
            Err(SettingError::Unreadable(_))
        )
    };
    for text in [
        "not json",
        "[]",
        "{\"operazioni\": 3}",
        "{\"altro\": []}",
        "{\"operazioni\": [ }",
    ] {
        assert!(unreadable(text), "{text}");
    }
    assert_eq!(
        with_dailies_schedule("{\"operazioni\": []}", &schedule((8, 0), &WEEKDAYS, true)),
        Err(SettingError::NoEntry("giornalieri".to_owned()))
    );
    let bad_hour = CONFIG.replacen("\"ora\": \"09:00\"", "\"ora\": \"9.00\"", 1);
    assert!(matches!(
        with_dailies_schedule(&bad_hour, &schedule((8, 0), &WEEKDAYS, true)),
        Err(SettingError::Invalid { .. })
    ));
    let repeated = CONFIG.replacen(
        "      \"ora\": \"09:00\",\r\n",
        "      \"ora\": \"09:00\",\r\n      \"ora\": \"09:00\",\r\n",
        1,
    );
    assert!(matches!(
        with_dailies_schedule(&repeated, &schedule((8, 0), &WEEKDAYS, true)),
        Err(SettingError::Invalid { .. })
    ));
    for asked in [
        schedule((8, 0), &[], true),
        schedule((24, 0), &WEEKDAYS, true),
        schedule((8, 60), &WEEKDAYS, true),
    ] {
        assert!(
            matches!(
                with_dailies_schedule(CONFIG, &asked),
                Err(SettingError::Refused(_))
            ),
            "{asked:?}"
        );
    }
}

fn home_with(label: &str, text: Option<&str>) -> (PathBuf, PathBuf) {
    let home = prepare_state_dir(&format!("dailies-home-{label}"));
    let file = home.join("config").join("controller.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    if let Some(text) = text {
        fs::write(&file, text).unwrap();
    }
    (home, file)
}

/// The settings' writer: a file that does not read stays as it is, a missing one is said, and what the home holds is
/// read back as the settings show it.
#[test]
fn the_settings_never_write_over_a_file_that_does_not_read() {
    let broken = "{\"operazioni\": [ {\"nome\": \"giornalieri\", ";
    let (home, file) = home_with("broken", Some(broken));
    assert!(matches!(
        set_schedule_in(&home, &schedule((8, 0), &WEEKDAYS, true)),
        Err(ScheduleError::Setting(SettingError::Unreadable(_)))
    ));
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        broken,
        "never written over"
    );
    assert!(matches!(
        configured_in(Some(&home)),
        Configured::Unreadable(_)
    ));
    let (missing, _) = home_with("missing", None);
    assert_eq!(
        set_schedule_in(&missing, &schedule((8, 0), &WEEKDAYS, true)),
        Err(ScheduleError::Missing)
    );
    assert_eq!(configured_in(Some(&missing)), Configured::Missing);
    assert_eq!(configured_in(None), Configured::NoHome);
    let (empty, _) = home_with("no-entry", Some("{\"operazioni\": []}"));
    assert_eq!(configured_in(Some(&empty)), Configured::NoEntry);
    let (good, _) = home_with("good", Some(CONFIG));
    assert_eq!(
        configured_in(Some(&good)),
        Configured::Schedule(schedule((9, 0), &WEEKDAYS, true))
    );
}

// ---------- the start, through the composition of the CLI and the app ----------

/// A chat that opens, or a host that is not there before any effect.
struct Host {
    there: bool,
}

impl LaunchSurface for Host {
    fn kind(&self) -> SurfaceKind {
        SurfaceKind::Orca
    }

    fn launch(&self, request: &LaunchRequest) -> Result<Receipt, LaunchError> {
        if !self.there {
            return Err(LaunchError::before("the chats' host is not reachable"));
        }
        let mut receipt = Dry::new().launch(request)?;
        receipt.surface = SurfaceKind::Orca;
        receipt.session = Some("chat-1".to_owned());
        receipt.log = None;
        Ok(receipt)
    }

    fn wake(&self) -> WakeOutcome {
        WakeOutcome::fake()
    }
}

fn instant(hour: u32, minute: u32) -> f64 {
    WallTime::parse_iso(&format!("2026-10-22T{hour:02}:{minute:02}:00Z"))
        .unwrap()
        .unix_secs_f64()
}

fn utc_local(secs: f64) -> Option<NaiveDateTime> {
    let at = WallTime::from_unix_secs_f64(secs)?;
    DateTime::from_timestamp_micros(at.unix_micros()).map(|utc| utc.naive_utc())
}

fn spec(label: &str, there: bool, now: f64) -> Spec {
    let (home, _) = home_with(label, Some(CONFIG));
    Spec {
        state: prepare_state_dir(&format!("dailies-state-{label}")),
        home: Some(home),
        chat: ChatSurface::Open(Arc::new(Host { there })),
        agent: ChatAgent {
            service: ServiceId::Claude,
            model: None,
            effort: None,
        },
        closings: None,
        local: Arc::new(utc_local),
        now,
    }
}

fn started_cursor(state: &Path) -> Value {
    Store::at(state)
        .unwrap()
        .cursor(
            &ProjectId::new("controller").unwrap(),
            &CursorName::new("avvia-giornalieri").unwrap(),
        )
        .unwrap()
}

/// The start through the shared composition, on a home's configuration: the prototype's cursor, the chat in the
/// home with its closing files there, and the last chat open until its closing file is written.
#[test]
fn the_shared_start_writes_the_prototype_s_cursor_and_the_last_chat_stays_open_until_closed() {
    let mut spec = spec("start", true, instant(9, 0));
    let started = start_with(&spec, false).unwrap();
    assert!(
        matches!(&started, Started::Launched { session, day, .. } if session.as_deref() == Some("chat-1") && day == "2026-10-22"),
        "{started:?}"
    );
    assert_eq!(
        started_cursor(&spec.state),
        json!({"v": 1, "giorno": "2026-10-22", "t": "2026-10-22T09:00:00Z", "esito": "lanciata", "origine": "avvia", "sessione": "chat-1"})
    );
    let home = spec.home.clone().unwrap();
    let closings = home.join(".regia").join("giornalieri");
    let read = schedule_with(&spec);
    assert_eq!(
        read.configured,
        Configured::Schedule(schedule((9, 0), &WEEKDAYS, true))
    );
    let last = read.last.expect("the last chat");
    assert_eq!(
        (last.launched_at.as_str(), last.open),
        ("2026-10-22T09:00:00Z", true)
    );
    assert_eq!(last.closing_file, closings.join("2026-10-22-0900.md"));
    spec.now = instant(10, 0);
    assert!(matches!(
        start_with(&spec, false),
        Ok(Started::HeldByPrevious { .. })
    ));
    fs::create_dir_all(&closings).unwrap();
    fs::write(closings.join("2026-10-22-0900.md"), "# Giornalieri\n").unwrap();
    assert!(
        !schedule_with(&spec).last.unwrap().open,
        "closed by its file"
    );
    assert!(matches!(
        start_with(&spec, false),
        Ok(Started::Launched { .. })
    ));
}

/// Without the chat's host the shared start opens nothing and leaves the cursor as it was.
#[test]
fn the_shared_start_without_the_host_opens_nothing() {
    let spec = spec("no-host", false, instant(9, 0));
    assert!(matches!(
        start_with(&spec, false),
        Ok(Started::Unavailable { .. })
    ));
    assert_eq!(started_cursor(&spec.state), json!({"v": 1}));
    assert!(schedule_with(&spec).last.is_none(), "no chat started");
}

// ---------- `dailies start` through the binary ----------

/// What a run of the binary left.
struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// `dailies start` natively, on a state folder and a home of its own: the agents' settings in an empty folder, the
/// chats' host a program that is not there, and a session without a front, if any started, a beating probe.
fn dailies_start(label: &str, args: &[&str], cursor: Option<Value>) -> (Ran, PathBuf, PathBuf) {
    let (home, _) = home_with(&format!("bin-{label}"), Some(CONFIG));
    let state = prepare_state_dir(&format!("dailies-bin-state-{label}"));
    let settings = prepare_state_dir(&format!("dailies-bin-settings-{label}"));
    if let Some(cursor) = cursor {
        Store::at(&state)
            .unwrap()
            .write_cursor(
                &ProjectId::new("controller").unwrap(),
                &CursorName::new("avvia-giornalieri").unwrap(),
                cursor,
            )
            .unwrap();
    }
    let beat = state.join("a-session-started.txt");
    let probe = bin_dir().join(format!("probe{}", std::env::consts::EXE_SUFFIX));
    let argv: Vec<String> = ["dailies", "start"]
        .iter()
        .chain(args)
        .map(|arg| (*arg).to_owned())
        .collect();
    let mut run = launch(&regia_binary(), &argv, &state)
        .env(&prototype_env_var("RUNTIME"), &state)
        .env(&prototype_env_var("HOME"), &home)
        .env(&config_dir_var(), &settings)
        .env(&env_var("ENGINE"), "rust")
        .env(&env_var("LANG"), "en")
        .env(&env_var("NOW"), "2026-10-22T09:00:00Z")
        .env(&Program::Orca.env_name(), state.join("no-such-host"))
        .env("REGIA_PROBE_MODE", "beat")
        .env("REGIA_PROBE_BEAT", &beat);
    for program in [Program::Claude, Program::Codex] {
        run = run.env(&program.env_name(), &probe);
    }
    let output = run.run().expect("the command runs");
    assert!(
        !beat.exists(),
        "no session started with nobody in front of it"
    );
    (
        Ran {
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        },
        state,
        home,
    )
}

/// Over a chat without its closing file the binary exits 3 and opens nothing; with `--json` it says so with the
/// facade table's keys.
#[test]
fn the_binary_exits_3_over_an_open_chat() {
    let open = json!({"v": 1, "giorno": "2026-10-22", "t": "2026-10-22T08:00:00Z", "esito": "lanciata", "origine": "avvia", "sessione": "chat-0"});
    let (ran, state, _) = dailies_start("held", &[], Some(open.clone()));
    assert_eq!(ran.code, Some(3), "{}", ran.stderr);
    assert!(ran.stdout.is_empty(), "{}", ran.stdout);
    assert!(
        ran.stderr.contains("2026-10-22T08:00:00Z") && ran.stderr.contains("dailies start --force"),
        "{}",
        ran.stderr
    );
    assert_eq!(started_cursor(&state), open, "nothing written");
    let (ran, _, home) = dailies_start("held-json", &["--json"], Some(open));
    assert_eq!(ran.code, Some(3), "{}", ran.stderr);
    let said: Value = serde_json::from_str(&ran.stdout).expect("one object");
    let closing = home
        .join(".regia")
        .join("giornalieri")
        .join("2026-10-22-0800.md");
    assert_eq!(
        said,
        json!({"ok": false, "outcome": "held_by_previous", "launched_at": "2026-10-22T08:00:00Z",
               "closing_file": closing.display().to_string()})
    );
}

/// Without the chats' host the binary exits 1, opens nothing, starts no session with nobody in front of it, and
/// leaves the cursor as it was.
#[test]
fn the_binary_exits_1_without_the_chats_host() {
    let (ran, state, _) = dailies_start("no-host", &["--json"], None);
    assert_eq!(ran.code, Some(1), "{}", ran.stderr);
    let said: Value = serde_json::from_str(&ran.stdout).expect("one object");
    assert_eq!(
        (said["ok"].clone(), said["outcome"].clone()),
        (json!(false), json!("unavailable"))
    );
    assert!(
        said["reason"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty())
    );
    assert_eq!(started_cursor(&state), json!({"v": 1}));
    let (ran, _, _) = dailies_start("no-host-text", &[], None);
    assert_eq!(ran.code, Some(1));
    assert!(ran.stderr.contains("Dailies not started"), "{}", ran.stderr);
}

#[test]
fn every_set_of_days_is_written_as_the_controller_reads_it() {
    for mask in 1u32..128 {
        let days: BTreeSet<u32> = (0..7).filter(|day| mask & (1 << day) != 0).collect();
        let asked = DailiesSchedule {
            hour: (9, 0),
            days: days.clone(),
            active: true,
        };
        let edited = with_dailies_schedule(CONFIG, &asked).unwrap();
        let read = edited
            .as_deref()
            .map_or_else(|| dailies_schedule(CONFIG), dailies_schedule);
        assert_eq!(read, Ok(asked), "{days:?}");
    }
}
