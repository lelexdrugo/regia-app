//! What the product reads, writes and shows of a date, where two date libraries may disagree (regia-tasks#669): which
//! texts read as an instant, the shape of the texts written, a local time the clock repeats or skips, the machine's
//! zone, the ends of the calendar, and serde's form. The expected values are the product's own, recorded before its date
//! library changed: a case that fails says that the product changed.
//!
//! [`library`] holds every type and every call of the date library, and nothing below it names one: a change of library
//! changes that module, never a value.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use regia_agents::suspension;
use regia_controller::schedule::stamp_utc;
use regia_core::{JobState, Verdict};
use regia_store::{Clock, SystemClock, WallTime};
use serde_json::{Value, json};

mod library {
    use chrono::{
        DateTime, FixedOffset, MappedLocalTime, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Utc,
    };
    use regia_agents::{WakeAttempt, WakeOutcome};
    use regia_controller::schedule::system_local;
    use regia_core::daily::{ProjectSince, SinceFrom, note_minute, note_name};
    use regia_core::moviola::{Range, parse_ts};
    use regia_core::{Deadline, DueMark, JobState, Verdict, checks, comment, due, policy};
    use regia_runtime::{clock::Now, console};

    fn at(micros: i64) -> DateTime<Utc> {
        DateTime::from_timestamp_micros(micros).expect("an instant of a test")
    }

    fn east() -> FixedOffset {
        FixedOffset::east_opt(3600).expect("an hour east")
    }

    /// Central European time in 2026: an hour east of UTC, two from 29 March to 25 October, at 01:00 UTC.
    #[derive(Clone, Debug)]
    struct Rome;

    impl Rome {
        fn change(month: u32, day: u32) -> NaiveDateTime {
            NaiveDate::from_ymd_opt(2026, month, day)
                .and_then(|date| date.and_hms_opt(1, 0, 0))
                .expect("a change of the clock")
        }
    }

    impl TimeZone for Rome {
        type Offset = FixedOffset;

        fn from_offset(_: &FixedOffset) -> Rome {
            Rome
        }

        fn offset_from_local_date(&self, local: &NaiveDate) -> MappedLocalTime<FixedOffset> {
            self.offset_from_local_datetime(&local.and_hms_opt(12, 0, 0).expect("noon"))
        }

        fn offset_from_local_datetime(
            &self,
            local: &NaiveDateTime,
        ) -> MappedLocalTime<FixedOffset> {
            let (winter, summer) = (east(), FixedOffset::east_opt(7200).expect("two hours"));
            let (spring, autumn) = (Rome::change(3, 29), Rome::change(10, 25));
            let hours = TimeDelta::hours;
            if *local <= spring + hours(1) || *local > autumn + hours(2) {
                MappedLocalTime::Single(winter)
            } else if *local < spring + hours(2) {
                MappedLocalTime::None
            } else if *local < autumn + hours(1) {
                MappedLocalTime::Single(summer)
            } else {
                MappedLocalTime::Ambiguous(summer, winter)
            }
        }

        fn offset_from_utc_date(&self, utc: &NaiveDate) -> FixedOffset {
            self.offset_from_utc_datetime(&utc.and_hms_opt(12, 0, 0).expect("noon"))
        }

        fn offset_from_utc_datetime(&self, utc: &NaiveDateTime) -> FixedOffset {
            let summer = *utc >= Rome::change(3, 29) && *utc < Rome::change(10, 25);
            FixedOffset::east_opt(if summer { 7200 } else { 3600 }).expect("its offset")
        }
    }

    /// The policy's reader, an hour east of UTC.
    pub fn policy(text: &str) -> Option<i64> {
        policy::instant(text, &east()).map(|at| at.timestamp_micros())
    }

    /// The policy's reader, in central European time.
    pub fn policy_in_rome(text: &str) -> Option<i64> {
        policy::instant(text, &Rome).map(|at| at.timestamp_micros())
    }

    /// `--until` at `now`, as its file keeps it.
    pub fn until(text: &str, now: i64) -> Option<String> {
        policy::until(text, at(now), &east())
            .ok()
            .map(policy::utc_seconds)
    }

    pub fn until_in_rome(text: &str, now: i64) -> Option<String> {
        policy::until(text, at(now), &Rome)
            .ok()
            .map(policy::utc_seconds)
    }

    /// The tracker's comments and the moviola's records, with the seconds east of UTC the text gives.
    pub fn comment(text: &str) -> Option<(i64, i32)> {
        let read = comment::parse_instant(text).ok()?;
        assert_eq!(
            parse_ts(text).map(|at| at.timestamp_micros()),
            Some(read.timestamp_micros()),
            "the moviola reads {text:?} as the comments do"
        );
        Some((read.timestamp_micros(), read.offset().local_minus_utc()))
    }

    /// The checks' reader, as the day in Rome.
    pub fn rome_day(text: &str) -> Option<String> {
        checks::rome_date(Some(text)).map(|day| day.to_string())
    }

    /// The product's clock fixed at `text`: the instant, and its day.
    pub fn clock(text: &str) -> Option<(i64, String)> {
        let now = Now::of("NOW", Some(text.to_owned())).ok()?;
        assert!(now.fixed);
        Some((now.utc().timestamp_micros(), now.today().to_string()))
    }

    /// Whether the brief and the console read the last round of `folder`: both find it stale at `now`, long after.
    pub fn last_round(folder: &std::path::Path, now: i64) -> (bool, bool) {
        let now = at(now).fixed_offset();
        (
            console::brief_controller(folder, now, now.date_naive())
                .expect("something to say")
                .stale,
            console::controller_warnings(folder, now)
                .expect("something to say")
                .stale,
        )
    }

    /// The local date and time the schedule sees at an instant.
    pub fn local(secs: f64) -> Option<String> {
        system_local(secs).map(|local| local.format("%Y-%m-%dT%H:%M:%S").to_string())
    }

    pub fn note(opened: i64) -> (String, Option<i64>) {
        let name = note_name(at(opened));
        let read = note_minute(&name).map(|at| at.timestamp_micros());
        (name, read)
    }

    pub fn note_of(name: &str) -> Option<i64> {
        note_minute(name).map(|at| at.timestamp_micros())
    }

    /// A project's start as the chat gives it, from a note and from a week ago, and as serde writes it.
    pub fn since(from: i64) -> (String, String, serde_json::Value) {
        let of = |kind| ProjectSince {
            project: "alpha".to_owned(),
            at: at(from),
            from: kind,
        };
        let (note, week) = (
            of(SinceFrom::Note("a note".to_owned())),
            of(SinceFrom::Week),
        );
        let written = serde_json::to_value(&week).expect("it serializes");
        (note.text(), week.text(), written["at"].clone())
    }

    /// A due date as the brief's JSON writes it.
    pub fn due(text: &str) -> serde_json::Value {
        serde_json::to_value(DueMark {
            due: due::parse_date(text),
            due_soon: true,
            overdue: false,
        })
        .expect("it serializes")
    }

    /// A wake-up's instant as serde writes it, and read back from `text`.
    pub fn wake(written: i64, text: &str) -> (serde_json::Value, Option<i64>) {
        let attempt = |t| WakeAttempt {
            t,
            outcome: WakeOutcome::failed("a reason"),
        };
        let mut value = serde_json::to_value(attempt(at(written))).expect("it serializes");
        let kept = value["t"].take();
        value["t"] = text.into();
        let read = serde_json::from_value::<WakeAttempt>(value).ok();
        (kept, read.map(|attempt| attempt.t.timestamp_micros()))
    }

    /// A deadline of `minutes` from `started`, judged at `now`.
    pub fn deadline(started: i64, minutes: u32, now: i64) -> Verdict {
        Deadline::minutes(at(started), minutes).judge(at(now), JobState::Running)
    }

    /// Whether the window from `from` to `to` holds an instant; none for a window that does not read.
    pub fn window(from: Option<&str>, to: Option<&str>, instant: i64) -> Option<bool> {
        Range::parse(from, to)
            .ok()
            .map(|range| range.contains(at(instant)))
    }
}

/// An instant of a test, by the store's own calendar, which no library backs.
fn micros(text: &str) -> i64 {
    WallTime::parse_iso(text)
        .unwrap_or_else(|| panic!("{text} is an instant"))
        .unix_micros()
}

/// An instant as Python writes it; its microseconds when no `datetime` holds it.
fn shown(at: Option<i64>) -> String {
    at.map_or("none".to_owned(), |at| {
        WallTime::from_unix_micros(at).map_or_else(|| format!("{at} µs"), WallTime::to_python_iso)
    })
}

/// Fails with every difference at once: one run says all that changed.
fn same(what: &str, cases: Vec<(String, String, String)>) {
    let changed: Vec<String> = cases
        .into_iter()
        .filter(|(_, expected, got)| expected != got)
        .map(|(case, expected, got)| format!("  {case}: {expected} before, {got} now"))
        .collect();
    assert!(
        changed.is_empty(),
        "{what}, {} changed:\n{}",
        changed.len(),
        changed.join("\n")
    );
}

/// `2026-11-03T01:04:05` with its offset, or none: each text, its instant, and who reads it. `P` the policy, `C` the
/// tracker's comments and the moviola, `K` the checks, `T` a transcript, `N` the product's clock, `B` the brief of the
/// controller, `W` the console.
const TEXTS: &[(&str, &str, &str)] = &[
    ("2026-11-03T01:04:05Z", "2026-11-03T01:04:05", "PCKTNBW"),
    (
        "2026-11-03T01:04:05+00:00",
        "2026-11-03T01:04:05",
        "PCKTNBW",
    ),
    (
        "2026-11-03T01:04:05-00:00",
        "2026-11-03T01:04:05",
        "PCKTNBW",
    ),
    ("2026-11-03 01:04:05Z", "2026-11-03T01:04:05", "PCKTNBW"),
    ("2026-11-03t01:04:05z", "2026-11-03T01:04:05", "TNBW"),
    ("2026-11-03_01:04:05Z", "2026-11-03T01:04:05", "PCK"),
    ("20261103T010405Z", "2026-11-03T01:04:05", "P"),
    // Fractions: the digits past the microsecond are cut, however many there are.
    (
        "2026-11-03T01:04:05.5+01:30",
        "2026-11-02T23:34:05.500000",
        "PCKTNBW",
    ),
    (
        "2026-11-03T01:04:05.123456789Z",
        "2026-11-03T01:04:05.123456",
        "PCKTNBW",
    ),
    (
        "2026-11-03T01:04:05.1234567891Z",
        "2026-11-03T01:04:05.123456",
        "PCKTNBW",
    ),
    (
        "2026-11-03T01:04:05.9999999999Z",
        "2026-11-03T01:04:05.999999",
        "CKTNBW",
    ),
    ("2026-11-03T01:04:05,5Z", "2026-11-03T01:04:05.500000", "PC"),
    ("2026-11-03T01:04:05.Z", "", ""),
    // Times with fields left out.
    ("2026-11-03T01:04Z", "2026-11-03T01:04:00", "PCKB"),
    ("2026-11-03 01:04Z", "2026-11-03T01:04:00", "PCKB"),
    ("2026-11-03T01Z", "2026-11-03T01:00:00", "PC"),
    // Offsets.
    ("2026-11-03T01:04:05+0130", "2026-11-02T23:34:05", "PCB"),
    ("2026-11-03T01:04:05+01", "2026-11-03T00:04:05", "PC"),
    ("2026-11-03T01:04:05+01 30", "2026-11-02T23:34:05", "B"),
    ("2026-11-03T01:04:05 +01:30", "2026-11-02T23:34:05", "B"),
    ("2026-11-03T01:04:05+01:30:15", "2026-11-02T23:33:50", "CK"),
    ("2026-11-03T01:04:05+01:60", "2026-11-02T23:04:05", "CK"),
    (
        "2026-11-03T01:04:05\u{2212}01:00",
        "2026-11-03T02:04:05",
        "TNBW",
    ),
    (
        "2026-11-03T01:04:05+23:59",
        "2026-11-02T01:05:05",
        "PCKTNBW",
    ),
    (
        "2026-11-03T01:04:05-23:59",
        "2026-11-04T01:03:05",
        "PCKTNBW",
    ),
    ("2026-11-03T01:04:05+24:00", "", ""),
    ("2026-11-03T01:04:05+25:00", "", ""),
    ("2026-11-03T01:04:05+1:30", "", ""),
    ("2026-11-03T01:04:05Z[Europe/Rome]", "", ""),
    ("2026-11-03T01:04:05+01:00[Europe/Rome]", "", ""),
    // Fields out of their range; a leap second is the next one.
    ("2026-11-03T01:04:60Z", "2026-11-03T01:05:00", "KTNBW"),
    ("2026-11-03T01:04:61Z", "", ""),
    ("2026-11-03T24:00:00Z", "", ""),
    ("2026-11-03T23:60:00Z", "", ""),
    ("2026-13-03T01:04:05Z", "", ""),
    ("2026-00-03T01:04:05Z", "", ""),
    ("2026-02-29T01:04:05Z", "", ""),
    ("2028-02-29T01:04:05Z", "2028-02-29T01:04:05", "PCKTNBW"),
    // Fields of one digit, blanks and signs.
    ("2026-11-3T1:4:5Z", "2026-11-03T01:04:05", "B"),
    ("2026-11- 3T01:04:05Z", "2026-11-03T01:04:05", "KB"),
    ("2026-11-03T 1:04:05Z", "2026-11-03T01:04:05", "KB"),
    ("2026-11-0301:04:05Z", "2026-11-03T01:04:05", "KB"),
    ("+2026-1-03T01:04:05Z", "2026-01-03T01:04:05", "KB"),
    ("+ 026-1-03T01:04:05Z", "", ""),
    (" 2026-11-03T01:04:05Z", "2026-11-03T01:04:05", "CB"),
    ("2026-11-03T01:04:05Z ", "2026-11-03T01:04:05", "C"),
    // The first years; the last day, in `the_last_day_still_reads`.
    ("0001-01-01T00:00:00Z", "0001-01-01T00:00:00", "PCKTNBW"),
    // Not instants.
    ("2026-W45-2T01:04:05Z", "", ""),
    ("1793667845", "", ""),
    ("è026-11-03T01:04:05Z", "", ""),
    ("Z", "", ""),
    ("tomorrow", "", ""),
];

/// An empty folder of this run's.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// A last round that reads as `text`, long before the instant the brief and the console look at it.
fn last_round(folder: &Path, text: &str) -> (bool, bool) {
    let status = json!({
        "ultimo_giro": text,
        "intervallo_s": 900,
        "budget_sconosciuto": { "giri": 5, "allarme": true },
    });
    fs::write(folder.join("controller-stato.json"), status.to_string()).unwrap();
    library::last_round(folder, micros("9000-01-01T00:00:00Z"))
}

/// Who reads `text`, and as which instant: every reader that gives one must give the same.
fn readers(folder: &Path, text: &str) -> (String, String) {
    let (mut who, mut instants) = (String::new(), Vec::new());
    let mut read = |name: char, at: Option<i64>| {
        if let Some(at) = at {
            who.push(name);
            instants.push(at);
        }
    };
    read('P', library::policy(text));
    read('C', library::comment(text).map(|(at, _)| at));
    let day = library::rome_day(text);
    if day.is_some() {
        read('K', Some(i64::MIN));
    }
    let seconds = suspension::epoch(Some(&json!(text)));
    #[allow(clippy::cast_possible_truncation)]
    read('T', seconds.map(|secs| (secs * 1e6).round() as i64));
    read('N', library::clock(text).map(|(at, _)| at));
    let (brief, console) = last_round(folder, text);
    if brief {
        read('B', Some(i64::MIN));
    }
    if console {
        read('W', Some(i64::MIN));
    }
    instants.retain(|at| *at != i64::MIN);
    instants.sort_unstable();
    instants.dedup();
    let mut shown: Vec<String> = instants.iter().map(|at| shown(Some(*at))).collect();
    // The day in Rome, which every text here has in winter, an hour east.
    if let Some(day) = day
        && let [at] = instants[..]
        && let Some(local) = WallTime::from_unix_micros(at + 3_600_000_000)
        && !local.to_iso().starts_with(&day)
    {
        shown.push(format!("{day} in Rome"));
    }
    (who, shown.join(" or "))
}

/// Which texts read as an instant, who reads them, and as which.
#[test]
fn a_text_reads_as_it_did() {
    let folder = folder("dates-texts");
    let mut cases = Vec::new();
    for (text, instant, expected) in TEXTS {
        let (who, at) = readers(&folder, text);
        cases.push((
            format!("{text:?}, who reads it"),
            (*expected).to_owned(),
            who.clone(),
        ));
        // The checks, the brief and the console give no instant of their own.
        if who.contains(['P', 'C', 'T', 'N']) {
            cases.push((
                format!("{text:?}, its instant"),
                format!("{instant}+00:00"),
                at,
            ));
        }
    }
    same("texts read as instants", cases);
}

/// A text with no offset: the policy's zone, UTC for the tracker and the moviola, the machine's for a transcript, and
/// no instant at all for the others.
#[test]
fn a_text_with_no_offset_reads_as_it_did() {
    let folder = folder("dates-naive");
    let mut cases = Vec::new();
    for (text, policy, comment, transcript) in [
        (
            "2026-11-03T01:04:05",
            "2026-11-03T00:04:05+00:00",
            "2026-11-03T01:04:05+00:00",
            true,
        ),
        (
            "2026-11-03T01:04:05.25",
            "2026-11-03T00:04:05.250000+00:00",
            "2026-11-03T01:04:05.250000+00:00",
            true,
        ),
        (
            "2026-11-03T01:04",
            "2026-11-03T00:04:00+00:00",
            "2026-11-03T01:04:00+00:00",
            false,
        ),
        (
            "2026-11-03T01",
            "2026-11-03T00:00:00+00:00",
            "2026-11-03T01:00:00+00:00",
            false,
        ),
        (
            "2026-11-03",
            "2026-11-02T23:00:00+00:00",
            "2026-11-03T00:00:00+00:00",
            false,
        ),
        (
            "2026-11-03 01:04:05",
            "2026-11-03T00:04:05+00:00",
            "2026-11-03T01:04:05+00:00",
            false,
        ),
        ("20261103", "2026-11-02T23:00:00+00:00", "none", false),
        ("20261103T0104", "2026-11-03T00:04:00+00:00", "none", false),
        ("2026-11-03T", "none", "none", false),
        ("2026-11-3T1:4:5", "none", "none", true),
        ("2026-11-03T01:04:60", "none", "none", true),
        (
            "2026-11-03T01:04:05 ",
            "none",
            "2026-11-03T01:04:05+00:00",
            false,
        ),
        ("2026-11-31", "none", "none", false),
    ] {
        let case = |who: &str| format!("{text:?}, {who}");
        let comments = library::comment(text);
        assert!(comments.is_none_or(|(_, offset)| offset == 0), "{text}");
        cases.push((
            case("the policy"),
            policy.to_owned(),
            shown(library::policy(text)),
        ));
        cases.push((
            case("the comments"),
            comment.to_owned(),
            shown(comments.map(|(at, _)| at)),
        ));
        cases.push((
            case("a transcript"),
            transcript.to_string(),
            suspension::epoch(Some(&json!(text))).is_some().to_string(),
        ));
        let others = (
            library::rome_day(text).is_some(),
            library::clock(text).is_some(),
            last_round(&folder, text),
        );
        cases.push((
            case("the others"),
            format!("{:?}", (false, false, (false, false))),
            format!("{others:?}"),
        ));
    }
    same("texts with no offset", cases);
}

/// The texts written: UTC to the second or to the minute, what is finer cut and never rounded, before 1970 too.
#[test]
fn a_date_is_written_as_it_was() {
    let mut cases = Vec::new();
    let mut case = |what: &str, expected: &str, got: String| {
        cases.push((what.to_owned(), expected.to_owned(), got));
    };
    let resets = |secs: f64| suspension::iso(secs).unwrap_or("none".to_owned());
    case(
        "a reset",
        "2026-01-10T08:00:00Z",
        resets(1_768_032_000.999_9),
    );
    case("the epoch", "1970-01-01T00:00:00Z", resets(0.0));
    case("before 1970", "1969-12-31T23:59:59Z", resets(-0.5));
    let modified = UNIX_EPOCH + Duration::from_millis(1_768_032_000_999);
    let file = |at| regia_runtime::programs::utc(at);
    case("a file's date", "2026-01-10T08:00:00Z", file(modified));
    case(
        "a file's date before 1970",
        "1969-12-31T23:59:59Z",
        file(UNIX_EPOCH - Duration::from_millis(1)),
    );
    let stamp = |text: &str| stamp_utc(text).unwrap_or("none".to_owned());
    case(
        "a stamp",
        "2026-12-22-2345",
        stamp("2026-12-23T00:45:59.999+01:00"),
    );
    case(
        "the last stamp",
        "9999-12-31-2359",
        stamp("9999-12-31T23:59:59Z"),
    );
    case("no stamp", "none", stamp("2026-12-23T00:45:59+24:00"));

    let opened = micros("2026-12-23T00:45:59.999999Z");
    let (name, minute) = library::note(opened);
    case("a note's name", "2026-12-23-0045.md", name);
    case("its minute", "2026-12-23T00:45:00+00:00", shown(minute));
    for (note, expected) in [
        ("2026-13-23-0045.md", "none"),
        ("2026-12-23-2460.md", "none"),
        ("2026-02-29-0045.md", "none"),
        ("0001-01-01-0000.md", "0001-01-01T00:00:00+00:00"),
    ] {
        case(note, expected, shown(library::note_of(note)));
    }
    let (from_a_note, from_a_week, written) = library::since(micros("2026-12-16T07:05:00Z"));
    case("since a note", "2026-12-16T07:05:00Z", from_a_note);
    case("since a week ago", "2026-12-16", from_a_week);
    case(
        "since, by serde",
        "\"2026-12-16T07:05:00Z\"",
        written.to_string(),
    );

    let now = micros("2026-01-10T09:00:00.987654Z");
    let until = |text: &str| library::until(text, now).unwrap_or("none".to_owned());
    case("in 12 hours", "2026-01-10T21:00:00+00:00", until("12h"));
    case("in 3 days", "2026-01-13T09:00:00+00:00", until("3d"));
    case("a day", "2026-01-11T22:59:59+00:00", until("2026-01-11"));
    case(
        "a fraction",
        "2026-01-11T08:00:00+00:00",
        until("2026-01-11T09:00:00.999"),
    );

    for (text, expected) in [
        ("2026-01-02", json!({"due": "2026-01-02", "due_soon": true})),
        ("0001-01-01", json!({"due": "0001-01-01", "due_soon": true})),
        ("9999-12-31", json!({"due": "9999-12-31", "due_soon": true})),
        ("0000-01-01", json!({"due_soon": true})),
    ] {
        case("a due date", &expected.to_string(), {
            let mut mark = library::due(text);
            if mark["due"].is_null() {
                mark.as_object_mut().map(|mark| mark.remove("due"));
            }
            mark.to_string()
        });
    }
    let (written, read) = library::wake(
        micros("2026-10-23T00:30:00Z"),
        "2026-10-23T02:30:00.5+02:00",
    );
    case(
        "a wake-up, by serde",
        "\"2026-10-23T00:30:00Z\"",
        written.to_string(),
    );
    case("read back", "2026-10-23T00:30:00.500000+00:00", shown(read));
    same("dates written", cases);
}

/// The day in Rome of an instant, on both sides of midnight in summer, in winter and on the days the clock changes; and
/// the day of a clock fixed at an instant is its own offset's.
#[test]
fn a_day_is_the_day_it_was() {
    let mut cases = Vec::new();
    for (instant, day) in [
        ("2026-01-10T22:59:59Z", "2026-01-10"),
        ("2026-01-10T23:00:00Z", "2026-01-11"),
        ("2026-07-10T21:59:59Z", "2026-07-10"),
        ("2026-07-10T22:00:00Z", "2026-07-11"),
        ("2026-03-28T22:59:59Z", "2026-03-28"),
        ("2026-03-28T23:00:00Z", "2026-03-29"),
        ("2026-03-29T21:59:59Z", "2026-03-29"),
        ("2026-03-29T22:00:00Z", "2026-03-30"),
        ("2026-10-24T22:00:00Z", "2026-10-25"),
        ("2026-10-25T22:59:59Z", "2026-10-25"),
        ("2026-10-25T23:00:00Z", "2026-10-26"),
        ("2026-12-31T23:00:00Z", "2027-01-01"),
    ] {
        let got = library::rome_day(instant).unwrap_or("none".to_owned());
        cases.push((format!("{instant} in Rome"), day.to_owned(), got));
    }
    for (instant, day) in [
        ("2026-01-10T23:30:00-02:00", "2026-01-10"),
        ("2026-01-11T00:30:00+02:00", "2026-01-11"),
        ("2026-01-10T23:30:00Z", "2026-01-10"),
    ] {
        let got = library::clock(instant).map_or("none".to_owned(), |(_, day)| day);
        cases.push((format!("the clock at {instant}"), day.to_owned(), got));
    }
    same("days", cases);
}

/// A local time the clock repeats is the first of the two, one it skips is none, and the two ends of either still
/// read by the offset before the change.
#[test]
fn a_local_time_the_clock_repeats_or_skips() {
    let mut cases = Vec::new();
    for (local, instant) in [
        ("2026-03-29T01:59:59", "2026-03-29T00:59:59+00:00"),
        ("2026-03-29T02:00:00", "2026-03-29T01:00:00+00:00"),
        ("2026-03-29T02:00:01", "none"),
        ("2026-03-29T02:30", "none"),
        ("2026-03-29T02:59:59", "none"),
        ("2026-03-29T03:00:00", "2026-03-29T01:00:00+00:00"),
        ("2026-07-10T12:00:00", "2026-07-10T10:00:00+00:00"),
        ("2026-10-25T01:59:59", "2026-10-24T23:59:59+00:00"),
        ("2026-10-25T02:00:00", "2026-10-25T00:00:00+00:00"),
        ("2026-10-25T02:30", "2026-10-25T00:30:00+00:00"),
        ("2026-10-25T02:59:59", "2026-10-25T00:59:59+00:00"),
        ("2026-10-25T03:00:00", "2026-10-25T01:00:00+00:00"),
        ("2026-10-25T03:00:01", "2026-10-25T02:00:01+00:00"),
        ("2026-11-10T12:00:00", "2026-11-10T11:00:00+00:00"),
        // An offset of its own settles it.
        ("2026-10-25T02:30+02:00", "2026-10-25T00:30:00+00:00"),
        ("2026-10-25T02:30+01:00", "2026-10-25T01:30:00+00:00"),
        ("2026-03-29T02:30+01:00", "2026-03-29T01:30:00+00:00"),
    ] {
        cases.push((
            local.to_owned(),
            instant.to_owned(),
            shown(library::policy_in_rome(local)),
        ));
    }
    let now = micros("2026-01-10T09:00:00Z");
    for (until, expected) in [
        ("2026-03-29", "2026-03-29T21:59:59+00:00"),
        ("2026-10-25", "2026-10-25T22:59:59+00:00"),
        ("2026-10-25 02:30", "2026-10-25T00:30:00+00:00"),
        ("2026-03-29 02:30", "none"),
    ] {
        cases.push((
            format!("--until {until:?}"),
            expected.to_owned(),
            library::until_in_rome(until, now).unwrap_or("none".to_owned()),
        ));
    }
    same("local times", cases);
}

/// The ends of the calendar, and what a damaged file may hold: nothing, never a panic.
#[test]
fn past_the_ends_nothing_comes_out() {
    let now = micros("2026-01-10T09:00:00Z");
    for text in [
        "99999999999999999999d",
        "9223372036854775807h",
        "9223372036854775807d",
        "100000000000d",
        "3000000000000h",
        "0d",
    ] {
        assert_eq!(library::until(text, now), None, "{text}");
    }
    for secs in [f64::NAN, f64::INFINITY, 1e300, -1e300, 1e18, -1e13] {
        assert_eq!(suspension::iso(secs), None, "{secs}");
        assert_eq!(suspension::system_offset(secs), None, "{secs}");
        assert_eq!(library::local(secs), None, "{secs}");
    }
    // A deadline of eight thousand years has not passed.
    assert!(matches!(
        library::deadline(now, u32::MAX, now),
        Verdict::Wait { .. }
    ));
    assert_eq!(
        library::deadline(now, 0, now),
        library::deadline(now, 20, now + 1_200_000_000)
    );
    assert_ne!(
        library::deadline(now, 20, now + 1_199_999_999),
        library::deadline(now, 20, now + 1_200_000_000)
    );
    let _ = JobState::Running;
}

/// `9999-12-31`, a date that says "never": it still reads, everywhere, and comes after every other.
#[test]
fn the_last_day_still_reads() {
    let folder = folder("dates-last");
    let late = micros("9999-12-30T22:00:00Z");
    let last = "9999-12-31T23:59:59Z";
    let (who, _) = readers(&folder, last);
    assert_eq!(who.replace(['B', 'W'], ""), "PCKTN");
    for (reader, at) in [
        ("the policy", library::policy(last)),
        ("the comments", library::comment(last).map(|(at, _)| at)),
        (
            "the comments, a day",
            library::comment("9999-12-31").map(|(at, _)| at),
        ),
        ("the clock", library::clock(last).map(|(at, _)| at)),
    ] {
        assert!(at.is_some_and(|at| at >= late), "{reader}: {}", shown(at));
    }
    let now = micros("2026-01-10T09:00:00Z");
    assert_eq!(library::window(None, Some("9999-12-31"), now), Some(true));
    assert_eq!(library::window(Some("9999-12-31"), None, now), Some(false));
    assert_eq!(library::window(None, Some("2026-01-10"), now), Some(true));
    assert_eq!(library::window(None, Some("2026-01-09"), now), Some(false));
    assert_eq!(
        library::until("9999-12-31", now).as_deref(),
        Some("9999-12-31T22:59:59+00:00")
    );
    assert_eq!(
        shown(library::policy("9999-12-31T22:59:59+00:00")),
        "9999-12-31T22:59:59+00:00"
    );
    let at_the_end = WallTime::parse_iso(last).unwrap();
    let in_winter = WallTime::parse_iso("9998-12-31T12:00:00Z").unwrap();
    assert_eq!(
        SystemClock.local_offset_s(at_the_end),
        SystemClock.local_offset_s(in_winter)
    );
}

// ---------------------------------------------------------------------------------------------------------------
// The machine's zone.

/// The instants a zone is tried at, a second before and at each change of central Europe's clock.
const PROBES: [&str; 8] = [
    "2026-01-10T12:00:00Z",
    "2026-03-29T00:59:59Z",
    "2026-03-29T01:00:00Z",
    "2026-07-10T12:00:00Z",
    "2026-10-25T00:59:59Z",
    "2026-10-25T01:00:00Z",
    "2027-03-28T00:59:59Z",
    "2027-03-28T01:00:00Z",
];

/// Local times on both sides of the two changes, and at their ends.
const LOCALS: [&str; 9] = [
    "2026-03-29T02:00:00",
    "2026-03-29T02:00:01",
    "2026-03-29T02:59:59",
    "2026-03-29T03:00:00",
    "2026-10-25T01:59:59",
    "2026-10-25T02:00:00",
    "2026-10-25T02:30:00",
    "2026-10-25T03:00:00",
    "2026-10-25T03:00:01",
];

/// What this process makes of the machine's zone: the offset at each probe, by the three ways the product asks for it,
/// which must agree; then the instant of each local time.
fn zone_seen() -> Value {
    let offsets: Vec<i64> = PROBES
        .iter()
        .map(|probe| {
            let at = WallTime::parse_iso(probe).unwrap();
            let offset = i64::from(SystemClock.local_offset_s(at));
            assert_eq!(
                suspension::system_offset(at.unix_secs_f64()).map(i64::from),
                Some(offset),
                "a transcript's zone at {probe}"
            );
            let local = WallTime::from_unix_micros(at.unix_micros() + offset * 1_000_000).unwrap();
            assert_eq!(
                library::local(at.unix_secs_f64()).as_deref(),
                Some(&local.to_iso()[..19]),
                "the schedule's zone at {probe}"
            );
            offset
        })
        .collect();
    let locals: Vec<String> = LOCALS
        .iter()
        .map(|local| {
            #[allow(clippy::cast_possible_truncation)]
            let at = suspension::epoch(Some(&json!(local))).map(|secs| (secs * 1e6).round() as i64);
            shown(at)
        })
        .collect();
    json!([offsets, locals])
}

/// Central Europe's offsets at the probes.
fn rome_offsets() -> Value {
    json!([3600, 3600, 7200, 7200, 7200, 3600, 3600, 7200])
}

/// The instants of [`LOCALS`] in central Europe. A local time the clock repeats is the first of the two on Windows; on
/// Linux and macOS the product has always taken the second.
fn rome_locals() -> Value {
    let repeated = |first: &str, second: &str| {
        let taken = if cfg!(windows) { first } else { second };
        format!("2026-10-25T{taken}+00:00")
    };
    json!([
        "2026-03-29T01:00:00+00:00",
        "none",
        "none",
        "2026-03-29T01:00:00+00:00",
        "2026-10-24T23:59:59+00:00",
        repeated("00:00:00", "01:00:00"),
        repeated("00:30:00", "01:30:00"),
        repeated("01:00:00", "02:00:00"),
        "2026-10-25T02:00:01+00:00",
    ])
}

const CHILD: &str = "zone seen by the child:";

/// Not a test of its own: what a process of its own sees of the zone, for the two below.
#[test]
#[ignore = "started by the tests of the machine's zone"]
fn a_child_says_its_zone() {
    println!("{CHILD}{}", zone_seen());
}

/// [`zone_seen`] in a process with `TZ` set to `tz`.
fn zone_seen_with(tz: &str) -> Value {
    let args = [
        "a_child_says_its_zone",
        "--exact",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ]
    .map(str::to_owned);
    let this = std::env::current_exe().expect("this test file");
    let output = regia_exec::harness::launch(&this, &args, &std::env::temp_dir())
        .env("TZ", tz)
        .run()
        .expect("the child runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let seen = stdout
        .lines()
        .find_map(|line| line.split_once(CHILD))
        .unwrap_or_else(|| {
            panic!(
                "TZ={tz}: {stdout}{}",
                String::from_utf8_lossy(&output.stderr)
            )
        });
    serde_json::from_str(seen.1).expect("the child's answer is JSON")
}

/// On a machine that keeps central Europe's time, its offsets and its local times on both sides of the two changes. On
/// another one, UTC for a runner, only that the three ways to ask for the zone agree: `zone_seen` holds them together.
#[test]
fn the_machine_s_zone_is_read_as_it_was() {
    let seen = zone_seen();
    if seen[0] == rome_offsets() {
        assert_eq!(seen[1], rome_locals());
    } else {
        eprintln!("not on central European time, so only the agreement is checked: {seen}");
    }
}

/// `TZ` names the zone on Linux and macOS: a name, a rule of its own, UTC when it is empty; one that names nothing
/// leaves the machine's.
#[test]
#[cfg(unix)]
fn the_zone_variable_names_the_zone() {
    let rome = json!([rome_offsets(), rome_locals()]);
    assert_eq!(zone_seen_with("Europe/Rome"), rome);
    assert_eq!(zone_seen_with("CET-1CEST,M3.5.0,M10.5.0/3"), rome);
    assert_eq!(zone_seen_with("Asia/Tokyo")[0], json!(vec![32400; 8]));
    assert_eq!(zone_seen_with("")[0], json!(vec![0; 8]));
    assert_eq!(zone_seen_with("No/Such_Zone"), zone_seen());
}

/// Windows has a setting for the zone, and `TZ` does not change it (`BriefOptions::today` says so).
#[test]
#[cfg(windows)]
fn the_zone_variable_does_not_change_the_zone() {
    let machine = zone_seen();
    for tz in ["Asia/Tokyo", "UTC", "", "No/Such_Zone"] {
        assert_eq!(zone_seen_with(tz), machine, "TZ={tz:?}");
    }
}
