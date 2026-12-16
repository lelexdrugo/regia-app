//! #764 (#576/V14): the steps registry saves a change only where the stored record is still the version the change
//! started from. That version is held in memory, the stored one is read back from the state's JSON: a number that does
//! not come back equal from that JSON made the check fail, and the change was dropped while the save said `Ok`.
//!
//! The numbers are the awkward ones: 17 significant digits, `0.1 + 0.2`, and the date of a file as the code reads it
//! (`suspension::modified`, the `started_t` of a worker the resume discovers). The state is the registry's own database
//! under `target/`, with synthetic records only.

use std::fs::{self, File};
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use regia_controller::engine::native::{StoreSteps, new_record};
use regia_controller::engine::{LaunchedStep, StepReceipt, Steps};
use regia_store::{Holder, ProjectId, Store, Ttl};
use serde_json::{Map, Value, json};

/// The tick's instant of the second change: whole seconds, as the tests of the resume use.
const T0: f64 = 1_792_000_000.0;
/// A field of a record the tests change: no word of the registry's format.
const CHANGED: &str = "change_764";

fn reserved() -> ProjectId {
    ProjectId::new("controller").unwrap()
}

/// A state folder of its own, the controller's lock taken by its holder.
struct Case {
    store: Store,
    holder: Holder,
    folder: PathBuf,
}

impl Case {
    fn new(name: &str) -> Case {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("registry-numbers")
            .join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let store = Store::at(&folder).unwrap();
        let holder = Holder::new("controller-764-test").unwrap();
        assert!(
            store
                .acquire_lock(&reserved(), &holder, Ttl::from_secs(600).unwrap())
                .unwrap()
                .is_ok()
        );
        Case {
            store,
            holder,
            folder,
        }
    }

    /// The registry of a controller that just took the lock: loaded from the state.
    fn steps(&self) -> StoreSteps {
        let steps = StoreSteps::new(self.store.clone(), self.holder.clone());
        steps.load().unwrap();
        steps
    }

    /// The registry as the state holds it, read by another load.
    fn stored(&self) -> Map<String, Value> {
        self.steps().records()
    }
}

fn receipt() -> StepReceipt {
    StepReceipt {
        adapter: "cli".to_owned(),
        agent: "claude".to_owned(),
        model: None,
        effort: None,
        session: Some("764-synthetic".to_owned()),
        transcript: None,
        pid: None,
        log: None,
        started: true,
        surface_session: None,
        marker: None,
    }
}

fn step(receipt: &StepReceipt) -> LaunchedStep<'_> {
    LaunchedStep {
        project: "alpha",
        folder: "synthetic/alpha",
        prompt: "",
        receipt,
    }
}

/// The date of a file set to `secs` and `nanos` past the epoch, read back as the resume reads a worker's transcript. A
/// hundred nanoseconds is the grain of NTFS; ext4 and APFS keep it as it is.
fn date_of_a_file(case: &Case, secs: u64, nanos: u32) -> f64 {
    let path = case.folder.join("transcript.jsonl");
    fs::write(&path, "{}\n").unwrap();
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::new(secs, nanos))
        .unwrap();
    regia_agents::suspension::modified(&path).unwrap()
}

/// Whether `value` comes back equal from the state's JSON, as `regia-store` writes and reads it.
fn comes_back_equal(value: f64) -> bool {
    let text = serde_json::to_string(&json!({ "n": value })).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["n"].as_f64() == Some(value)
}

/// The awkward numbers, by name: the spec's examples, a date of a file, and the tick's clock, which has the microsecond.
fn awkward(case: &Case) -> Vec<(&'static str, f64)> {
    vec![
        ("17 digits, 1764620000.1234567", 1_764_620_000.123_456_7),
        ("0.1 + 0.2", 0.1 + 0.2),
        ("17 digits, 1796158125.9961987", 1_796_158_125.996_198_7),
        (
            "a file's date, 1796158125 s + 996198700 ns",
            date_of_a_file(case, 1_796_158_125, 996_198_700),
        ),
        (
            "a file's date, 1764620000 s + 123458100 ns",
            date_of_a_file(case, 1_764_620_000, 123_458_100),
        ),
        ("the tick's clock, 1792000000.123456", 1_792_000_000.123_456),
    ]
}

/// Change 1, the resume's way: a record holding `value` is saved, a second change of it is saved, and another load
/// of the state reads the second change.
fn second_change_is_saved(case: &Case, value: f64) -> bool {
    let steps = case.steps();
    let receipt = receipt();
    let (key, record) = new_record(&step(&receipt), value);
    steps
        .save_records(Map::from_iter([(key.clone(), record)]), T0 - 60.0)
        .unwrap();
    let mut changed = steps.records()[&key].clone();
    changed
        .as_object_mut()
        .unwrap()
        .insert(CHANGED.to_owned(), json!(2));
    steps
        .save_records(Map::from_iter([(key.clone(), changed)]), T0)
        .unwrap();
    case.stored()
        .get(&key)
        .and_then(|record| record.get(CHANGED))
        == Some(&json!(2))
}

/// Change 1, the engine's way: a step launched at `value`, then finished; another load of the state no longer has it
/// launched.
fn finished_step_is_saved(case: &Case, value: f64) -> bool {
    let steps = case.steps();
    let receipt = receipt();
    let key = steps.launched(&step(&receipt), value).unwrap();
    steps.finished(&key, T0).unwrap();
    let again = case.steps();
    !again
        .launched_steps(T0)
        .iter()
        .any(|alive| alive.key == key)
}

#[test]
fn a_second_change_of_a_record_with_awkward_numbers_is_saved() {
    let probe = Case::new("probe");
    let mut lost = Vec::new();
    let mut report = Vec::new();
    for (index, (name, value)) in awkward(&probe).into_iter().enumerate() {
        let saved = second_change_is_saved(&Case::new(&format!("resume-{index}")), value);
        let finished = finished_step_is_saved(&Case::new(&format!("engine-{index}")), value);
        report.push(format!("{name}: {value:?}, back from the JSON equal: {}, second change saved: {saved}, finished saved: {finished}", comes_back_equal(value)));
        if !saved || !finished {
            lost.push(name);
        }
    }
    eprintln!("{}", report.join("\n"));
    assert!(
        lost.is_empty(),
        "changes dropped after these numbers: {lost:?}\n{}",
        report.join("\n")
    );
}

/// The keys of each line of `controller.log` beside the database, with the saves in a row that dropped each: the line's
/// one value that is an object (#764). The words of the line are the format's, checked by the conformance's tests.
fn drop_counts(case: &Case) -> Vec<Value> {
    let log = fs::read_to_string(case.folder.join("controller.log")).unwrap_or_default();
    log.lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter_map(|line| {
            line.as_object()
                .and_then(|line| line.values().find(|value| value.is_object()).cloned())
        })
        .collect()
}

/// The version check still protects a record another writer changed: its copy stays, this controller's change is
/// dropped, and the drop is counted by key, saves in a row, until a save keeps the change (#764, Change 3). Each drop
/// is a line of `controller.log` from the first, with that count; a kept change adds none.
#[test]
fn a_record_another_writer_changed_stays_and_the_dropped_change_is_counted() {
    let case = Case::new("other-writer");
    let steps = case.steps();
    let receipt = receipt();
    let key = steps
        .launched(
            &step(&receipt),
            date_of_a_file(&case, 1_796_158_125, 996_198_700),
        )
        .unwrap();
    for round in 1..=2_u32 {
        let other = case.steps();
        let mut theirs = other.records()[&key].clone();
        theirs[CHANGED] = json!(format!("theirs {round}"));
        other
            .save_records(Map::from_iter([(key.clone(), theirs)]), T0)
            .unwrap();
        let mut ours = steps.records()[&key].clone();
        ours[CHANGED] = json!(format!("ours {round}"));
        steps
            .save_records(Map::from_iter([(key.clone(), ours)]), T0)
            .unwrap();
        assert_eq!(
            case.stored()[&key][CHANGED],
            json!(format!("theirs {round}")),
            "the other writer's copy stays"
        );
        assert_eq!(
            steps.records()[&key][CHANGED],
            json!(format!("theirs {round}")),
            "the memory is the registry as saved"
        );
        assert_eq!(
            steps.dropped(),
            [(key.clone(), round)].into(),
            "the drop is counted, saves in a row"
        );
        assert_eq!(
            drop_counts(&case),
            (1..=round)
                .map(|n| json!({ key.as_str(): n }))
                .collect::<Vec<_>>(),
            "each drop is a line of the log, with the count"
        );
    }
    let mut ours = steps.records()[&key].clone();
    ours[CHANGED] = json!("ours, kept");
    steps
        .save_records(Map::from_iter([(key.clone(), ours)]), T0)
        .unwrap();
    assert_eq!(case.stored()[&key][CHANGED], json!("ours, kept"));
    assert!(steps.dropped().is_empty(), "a kept change ends the count");
    assert_eq!(drop_counts(&case).len(), 2, "a kept change adds no line");
}
