//! The chronicler's trace across the two languages (#877): the shadow's scenario of the chronicler
//! (`fixtures/controller/chronicler/`) as golden, on the Rust tick with `Dry`.
//!
//! The harness builds the state folder as `controller.rs` builds a case's: the rows of `state.json` with the shadow's
//! cleanup, the tracker's answers for the fake `gh`, the projects' folders. Then the case's ticks run on one injected
//! clock, which moves only between ticks, with the product's `precheck` command, a `Dry` surface for the steps, and the
//! scheduled operations' hook with the chronicler (#493) on ports of the case:
//!
//! - **its own surface**, a second traced `Dry`: the chronicler's sessions start on an instance of their own, as in
//!   `controller run`, and its launches come before the steps' of the same tick, since the hook runs before the
//!   precheck;
//! - **the moviola** answers `case.json`'s `moviola` as the product's `moviola due` and `moviola collect` would on the
//!   same facts: the same decision and facts, the product's word for the kind, the catalog's sentence for the reason;
//! - **the active projects** are the product's `active_projects`, on a tracker that answers the case's issues;
//! - **the budget's gate** is the precheck's (`automatic_gate`), with the probes granted on a platform whose probes
//!   read Claude, on the tick's reading (`case.json`'s `usage`, one per tick), which the harness writes in the probes'
//!   cache before the tick, where the precheck reads it too;
//! - **the local time** is UTC, as the prototype's driver pins it, and **the regia's home** holds `case.json`'s spec.
//!
//! The comparison is `controller.rs`'s: values, key order aside, after the same normalizations, on the ticks and on the
//! moviola's calls. These divergences are the product's by design (#493), and each is applied where it occurs and
//! asserted to occur:
//!
//! 1. **`tipo`**: a project's kind is the product's word (`periodic`), not the prototype's (`periodico`).
//! 2. **the reason of `due`** is the catalog's sentence, in its language. The replay answers in English, and on each
//!    side the reason of a project's `due` becomes a placeholder where it stands as that reason: in the project's row,
//!    in its entry of the cursor and in the prompt's JSON. The prototype's sentences are the Italian catalog's
//!    (checked), so the two differ by the language alone.
//! 3. **no `sync`**: the product has no `moviola sync` before the v0.1 (DD3 of the dossier's plan), so its voice has no
//!    `sync` key and its moviola no such call.
//! 4. **the prompt** is English, with the product's commands: compared through its parts, which are the project, the
//!    folder, the tick's instant, the model and effort, the whole specification, `due`'s JSON with the product's keys,
//!    and `collect`'s JSON byte for byte.
//!
//! Any other difference fails. Not in the scenario, by choice: a project's folder that is missing, a specification
//! that does not read and a `collect` too large for the prompt, whose sentences are English on the Rust side (#493's
//! provisional names), so they would be one more divergence of language each.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, NaiveDateTime, Utc};
use regia_agents::{
    Dry, LaunchError, LaunchRequest, LaunchSurface, Platform, Policy, ProbeConsent, Receipt, Role,
    Settings, SurfaceKind, WakeOutcome, WakeUp,
};
use regia_conformance::{
    StateRow, fixture_for_rust, fixtures_root, read_json, state_rows, workspace_root, write_state,
};
use regia_controller::engine::native::{Processes, StoreLock, StoreSignals, StoreSteps, random_id};
use regia_controller::engine::{Controller, Folders, Host, Options, Ports, Precheck, PrecheckRun};
use regia_controller::precheck::{Json, automatic_gate};
use regia_controller::schedule::{
    ActiveProjects, BudgetGate, ChatSurface, Chronicler, Due, Moviola, Operations, Source,
    StoreSchedule, active_projects, budget_closed,
};
use regia_core::moviola::{DueKind, DueReason};
use regia_core::{IssueState, RawIssue, Tracker, TrackerBinding, TrackerConfigV1, TrackerError};
use regia_i18n::{Catalog, Language};
use regia_identity::{BIN_NAME, env_var, prototype_env_var};
use regia_runtime::chronicler_agent;
use regia_store::{Clock as _, Holder, ManualClock, ProjectId, Reading, Store, Ttl, WallTime};
use serde_json::{Map, Value, json};

mod common;
use common::Bin;

const BINARIES: [Bin; 2] = [
    Bin {
        package: "regia-controller",
        name: "precheck",
    },
    Bin {
        package: "regia-cli",
        name: BIN_NAME,
    },
];
const DOSSIER: &str = "{dossier}";
/// The holder of the controller's lock in a run: the trace names it `{controller}`.
const HOLDER: &str = "controller-rust-shadow";
/// Where a reason of `due` stood, on both sides.
const DUE_REASON: &str = "{due-reason}";

// ---------- the words ----------

fn toml_of(path: &[&str]) -> toml::Table {
    let file = path
        .iter()
        .fold(workspace_root(), |dir, part| dir.join(part));
    toml::from_str(
        &fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display())),
    )
    .expect("TOML")
}

/// The word at `path` of a format of `regia-controller`.
fn format_word(format: &str, path: &[&str]) -> String {
    let mut value = toml::Value::Table(toml_of(&["crates", "regia-controller", "formats", format]));
    for part in path {
        value = value
            .get(part)
            .unwrap_or_else(|| panic!("{format} {path:?}"))
            .clone();
    }
    value
        .as_str()
        .unwrap_or_else(|| panic!("{format} {path:?}"))
        .to_owned()
}

fn store_word(section: &str, key: &str) -> String {
    let format = toml_of(&["crates", "regia-store", "formats", "store_v1.toml"]);
    format[section][key]
        .as_str()
        .unwrap_or_else(|| panic!("store {section}.{key}"))
        .to_owned()
}

fn precheck_word(section: &str, key: &str) -> String {
    format_word("precheck_v1.toml", &[section, key])
}

fn controller_word(path: &[&str]) -> String {
    format_word("controller_v1.toml", path)
}

fn operations_word(path: &[&str]) -> String {
    format_word("operations_v1.toml", path)
}

// ---------- the case ----------

struct CaseFiles {
    case: Value,
    state: Value,
    responses: Value,
    trace: Value,
}

fn the_case() -> CaseFiles {
    let dir = fixtures_root().join("controller").join("chronicler");
    CaseFiles {
        case: read_json(&dir.join("case.json")),
        state: read_json(&dir.join("state.json")),
        responses: read_json(&dir.join("responses.json")),
        trace: read_json(&dir.join("python.it.json")),
    }
}

/// `{dossier}` replaced by `dossier` in every string of `value`.
fn placed(value: &Value, dossier: &str) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace(DOSSIER, dossier)),
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| placed(item, dossier)).collect())
        }
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, item)| (key.clone(), placed(item, dossier)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The case's arguments as the prototype's parser reads them: the ticks and the interval.
fn ticks_and_interval(args: &[Value]) -> (usize, f64) {
    let args: Vec<&str> = args
        .iter()
        .map(|arg| arg.as_str().expect("an argument"))
        .collect();
    let value = |name: &str| {
        args.iter()
            .position(|arg| *arg == name)
            .map(|at| args[at + 1])
    };
    let ticks = if args.contains(&"--una-volta") {
        1
    } else {
        value("--giri").map_or(0, |n| n.parse().expect("ticks"))
    };
    (
        ticks,
        value("--intervallo").map_or(900.0, |s| s.parse().expect("interval")),
    )
}

/// The issue nodes of the answers' pages.
fn issue_nodes(responses: &Value) -> Vec<&Value> {
    responses["issue_pages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|page| {
            page["repository"]["issues"]["nodes"]
                .as_array()
                .into_iter()
                .flatten()
        })
        .collect()
}

fn label_names(node: &Value) -> Vec<String> {
    node["labels"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|label| label["name"].as_str())
        .map(str::to_owned)
        .collect()
}

/// The answers of the fake `gh`, as `controller.rs` gives them: an issue's comments become that issue's. This case
/// has none.
fn fake_gh_responses(responses: &Value) -> Value {
    let mut out = responses.clone();
    let mut issues = Map::new();
    for (number, data) in responses["comments"].as_object().into_iter().flatten() {
        issues.insert(number.clone(), data["repository"]["issue"].clone());
    }
    out.as_object_mut().expect("the answers").remove("comments");
    out["issues"] = Value::Object(issues);
    out
}

/// The registry's folders, from every Objective of the answers: the steps' port.
fn registry_folders(responses: &Value) -> BTreeMap<String, Option<String>> {
    let mut folders = BTreeMap::new();
    for node in issue_nodes(responses) {
        let labels = label_names(node);
        if !labels.iter().any(|label| label == "tipo:obiettivo") {
            continue;
        }
        let Some(id) = labels
            .iter()
            .find_map(|label| label.strip_prefix("progetto:"))
        else {
            continue;
        };
        let registry = regia_core::Registry::parse(node["body"].as_str().unwrap_or_default());
        folders.insert(id.to_owned(), registry.folder().map(str::to_owned));
    }
    folders
}

/// The rows of `state.json`, with the shadow's cleanup: the lock the live controller holds, and the steps registry's
/// records that are suspended or resuming. What it removed, as the trace says it.
fn cleaned_rows(state: &Value, dossier: &str) -> (Vec<StateRow>, Value) {
    let (lock, cursor) = (store_word("kinds", "lock"), store_word("kinds", "cursor"));
    let reserved = controller_word(&["reserved_project"]);
    let registry_key = format!("{reserved}:{}", controller_word(&["registry", "cursor"]));
    let (value, steps, state_key) = (
        store_word("cursor", "value"),
        controller_word(&["registry", "steps"]),
        controller_word(&["registry", "record", "state"]),
    );
    let dropped_states = [
        controller_word(&["registry", "states", "suspended"]),
        controller_word(&["registry", "states", "resuming"]),
    ];
    let mut dropped_lock = false;
    let mut dropped: BTreeMap<String, i64> = BTreeMap::new();
    let mut rows = Vec::new();
    for document in state["documents"].as_array().expect("documents") {
        let (kind, key) = (
            document["tipo"].as_str().expect("a kind"),
            document["chiave"].as_str().expect("a key"),
        );
        if kind == lock && key == reserved {
            dropped_lock = true;
            continue;
        }
        let mut doc = placed(&document["doc"], dossier);
        let records = doc
            .get_mut(&value)
            .and_then(|value| value.get_mut(&steps))
            .and_then(Value::as_object_mut);
        if let (true, Some(records)) = (kind == cursor && key == registry_key, records) {
            records.retain(|_, record| {
                let state = record[&state_key].as_str().unwrap_or_default().to_owned();
                let keep = !dropped_states.contains(&state);
                if !keep {
                    *dropped.entry(state).or_default() += 1;
                }
                keep
            });
        }
        rows.push(StateRow {
            kind: kind.to_owned(),
            key: key.to_owned(),
            doc,
        });
    }
    (
        rows,
        json!({"controller_lock_dropped": dropped_lock, "records_dropped": dropped}),
    )
}

/// The row of the usage probes' cache that answers `usage` (the prototype's `sonda_cache` of the tick) at `now`, as
/// `controller.rs` writes it.
fn cache_row(usage: &Value, now: f64) -> StateRow {
    let at = |ago: f64| {
        WallTime::from_unix_secs_f64(now - ago)
            .expect("an instant")
            .to_iso()
    };
    let mut providers = Map::new();
    for (provider, reading) in usage["provider"].as_object().into_iter().flatten() {
        let mut stored = reading.clone();
        let fields = stored.as_object_mut().expect("a reading");
        let age = fields.remove("eta_s").and_then(|age| age.as_f64());
        fields.remove("da_cache");
        let valid =
            reading[store_word("usage", "status")] == json!(store_word("usage_statuses", "ok"));
        providers.insert(
            provider.clone(),
            json!({
                store_word("budget", "valid"): if valid { stored.clone() } else { Value::Null },
                store_word("budget", "valid_at"): if valid { json!(at(age.unwrap_or(0.0))) } else { Value::Null },
                store_word("budget", "last"): stored,
            }),
        );
    }
    let attempted = usage["cache"]["eta_tentativo_s"].as_f64().unwrap_or(5.0);
    let doc = json!({store_word("budget", "providers"): providers, store_word("budget", "attempted_at"): at(attempted)});
    StateRow {
        kind: store_word("kinds", "cache"),
        key: store_word("budget", "key"),
        doc,
    }
}

/// A row written over the one there, as the probes' cache rewrites its own.
fn put_row(state: &Path, row: &StateRow) {
    let table = |name: &str| store_word("table", name);
    let connection = rusqlite::Connection::open(state.join(regia_store::database_name()))
        .expect("the state database");
    connection
        .execute(
            &format!(
                "INSERT OR REPLACE INTO {} ({}, {}, {}, {}) VALUES (?1, ?2, 1, ?3)",
                table("name"),
                table("kind"),
                table("key"),
                table("generation"),
                table("document")
            ),
            (&row.kind, &row.key, row.doc.to_string()),
        )
        .expect("the row");
}

/// The rows of the state, by kind and key, without the monotonic stamp.
fn documents(state: &Path) -> BTreeMap<(String, String), Value> {
    state_rows(state)
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| {
            (
                (
                    row["kind"].as_str().unwrap_or_default().to_owned(),
                    row["key"].as_str().unwrap_or_default().to_owned(),
                ),
                row["doc"].clone(),
            )
        })
        .collect()
}

/// What a tick changed, as the shadow's driver takes it: the cursors by key with their new value (`null` when
/// removed), the other documents by `kind:key`; never the controller's lock, nor the probes' cache this harness
/// rewrites before each tick.
fn changes(
    before: &BTreeMap<(String, String), Value>,
    after: &BTreeMap<(String, String), Value>,
) -> (Map<String, Value>, Map<String, Value>) {
    let (lock, cursor, cache) = (
        store_word("kinds", "lock"),
        store_word("kinds", "cursor"),
        store_word("kinds", "cache"),
    );
    let value = store_word("cursor", "value");
    let reserved = controller_word(&["reserved_project"]);
    let (mut cursors, mut others) = (Map::new(), Map::new());
    let keys: std::collections::BTreeSet<&(String, String)> =
        before.keys().chain(after.keys()).collect();
    for key in keys {
        let (kind, name) = key;
        if (*kind == lock && *name == reserved) || *kind == cache {
            continue;
        }
        let (a, b) = (before.get(key), after.get(key));
        if *kind == cursor {
            let (va, vb) = (
                a.map(|doc| doc[&value].clone()),
                b.map(|doc| doc[&value].clone()),
            );
            if a.is_none() != b.is_none() || va != vb {
                cursors.insert(name.clone(), vb.unwrap_or(Value::Null));
            }
        } else {
            let strip = |doc: Option<&Value>| {
                doc.map(|doc| {
                    let mut doc = doc.clone();
                    if let Some(fields) = doc.as_object_mut() {
                        fields.remove("_m");
                    }
                    doc
                })
            };
            if strip(a) != strip(b) {
                others.insert(format!("{kind}:{name}"), strip(b).unwrap_or(Value::Null));
            }
        }
    }
    (cursors, others)
}

// ---------- the ports of the harness ----------

/// The product's `precheck` command on the run's folder, at the clock's instant; the probes' cache holds the tick's
/// reading, which the harness wrote before the tick.
struct CommandPrecheck {
    state: PathBuf,
    responses: PathBuf,
    settings: PathBuf,
    home: PathBuf,
    clock: ManualClock,
    lines: Mutex<Vec<Value>>,
}

impl Precheck for CommandPrecheck {
    fn run(&self, projects: &[String], _timeout_s: f64) -> PrecheckRun {
        let now = self.clock.now();
        let args: Vec<String> = projects
            .iter()
            .flat_map(|project| [precheck_word("options", "project"), project.clone()])
            .collect();
        let binary =
            regia_conformance::bin_dir().join(format!("precheck{}", std::env::consts::EXE_SUFFIX));
        let (launch, _) = fixture_for_rust(
            regia_exec::harness::launch(&binary, &args, &self.state),
            &self.responses,
            &self.state,
        );
        let launch = launch
            .env(&env_var("CONFIG_DIR"), &self.settings)
            .env(&prototype_env_var("HOME"), &self.home)
            .env(&env_var("NOW"), now.to_iso_seconds());
        // The precheck reads the workers of the tasks in progress from the agents' app (#599): a program that is not
        // there, so that the case reads none of the machine's.
        let launch = launch.env(
            &regia_exec::Program::Orca.env_name(),
            self.state.join("no-agents-app"),
        );
        let output = launch.run().expect("run the precheck");
        let run = PrecheckRun::from_output(
            output.status.code(),
            &String::from_utf8_lossy(&output.stdout),
        );
        self.lines
            .lock()
            .expect("lines")
            .push(run.line.as_ref().map_or(Value::Null, Json::to_value));
        run
    }
}

struct MapFolders(BTreeMap<String, Option<String>>);

impl Folders for MapFolders {
    fn folders(&self) -> Result<BTreeMap<String, Option<String>>, String> {
        Ok(self.0.clone())
    }
}

/// A `Dry` surface that also keeps each launch as the trace lists it: the label, the folder the registry names for
/// the project of the label, the agent's options, and the prompt. The labels of the chronicler's sessions carry a
/// prefix before the project (`prefix`); the steps' are the project.
struct TracedDry {
    dry: Dry,
    folders: BTreeMap<String, Option<String>>,
    prefix: String,
    launches: Mutex<Vec<Value>>,
}

impl TracedDry {
    fn new(folders: &BTreeMap<String, Option<String>>, prefix: &str) -> Arc<TracedDry> {
        Arc::new(TracedDry {
            dry: Dry::new(),
            folders: folders.clone(),
            prefix: prefix.to_owned(),
            launches: Mutex::new(Vec::new()),
        })
    }

    fn drain(&self) -> Vec<Value> {
        self.launches.lock().expect("launches").drain(..).collect()
    }
}

impl LaunchSurface for TracedDry {
    fn kind(&self) -> SurfaceKind {
        SurfaceKind::Dry
    }

    fn launch(&self, request: &LaunchRequest) -> Result<Receipt, LaunchError> {
        let label = request.label.as_str().to_owned();
        let project = label.strip_prefix(self.prefix.as_str()).unwrap_or(&label);
        let options = json!({
            "agente": request.service.id(),
            "modello": request.model.as_ref().map(|model| model.as_str().to_owned()),
            "effort": request.effort.map(|effort| effort.as_str()),
        });
        let folder = self.folders.get(project).cloned().flatten();
        self.launches.lock().expect("launches").push(
            json!({"project": label, "folder": folder, "options": options, "prompt": request.prompt}),
        );
        self.dry.launch(request)
    }

    fn wake(&self) -> WakeOutcome {
        self.dry.wake()
    }
}

/// The product's word for a kind of the prototype's `due`.
fn product_kind(word: &str) -> String {
    let kind = match word {
        "periodico" => DueKind::Periodic,
        "manuale" => DueKind::Manual,
        "eccezione" => DueKind::Exception,
        "fine-fase" => DueKind::EndOfPhase,
        other => panic!("a kind of `due` the prototype does not give: {other}"),
    };
    serde_json::to_value(kind)
        .ok()
        .and_then(|kind| kind.as_str().map(str::to_owned))
        .expect("the product's word")
}

/// The reason behind a sentence of the prototype's `due` in the case: the facts `tools/moviola/due.py` read to write
/// it. A sentence of the case this table does not know fails, so a new one is given its reason here.
fn reason_of(sentence: &str) -> DueReason {
    let changes = |since_start, issues, reports, commits| DueReason::Changes {
        since_start,
        issues,
        reports,
        commits,
    };
    match sentence {
        "delta dall'ultima milestone: 2 issue, 1 report, 3 commit" => changes(false, 2, 1, 3),
        "delta dall'ultima milestone: 1 issue, 0 report, 0 commit" => changes(false, 1, 0, 0),
        "delta dall'inizio (nessuna milestone): 1 issue, 0 report, 2 commit" => {
            changes(true, 1, 0, 2)
        }
        "tetto giornaliero: uno snapshot è già stato registrato oggi (01ABC)" => {
            DueReason::DailyCap("01ABC".to_owned())
        }
        other => panic!("a reason of `due` the harness does not know: {other}"),
    }
}

/// `due`'s reason in `catalog`'s words, as the product's `moviola due` prints it, for the kinds of the case.
fn sentence(reason: &DueReason, catalog: &Catalog) -> String {
    match reason {
        DueReason::DailyCap(id) => catalog.message_with("moviola-due-daily-cap", "id", id),
        DueReason::Changes {
            since_start,
            issues,
            reports,
            commits,
        } => {
            let since = catalog.message(if *since_start {
                "moviola-due-changes-since-start"
            } else {
                "moviola-due-changes-since-last"
            });
            let counts = [
                ("moviola-due-issues", issues),
                ("moviola-due-reports", reports),
                ("moviola-due-commits", commits),
            ]
            .map(|(id, count)| catalog.message_with(id, "n", &count.to_string()));
            format!("{since}: {}", counts.join(", "))
        }
        other => panic!("a reason the case does not have: {other:?}"),
    }
}

/// The product's moviola on the case's answers: what `due` and `collect` say on the same facts, `due`'s reason in
/// `language`. The calls in order, as the prototype's driver lists them: the command, in the prototype's word, and the
/// project.
struct CaseMoviola {
    answers: Value,
    language: Language,
    calls: Mutex<Vec<Value>>,
}

impl CaseMoviola {
    /// The answer of `command` for `project`: its JSON, or the error it said.
    fn answer(&self, command: &str, project: &str) -> Result<Value, String> {
        self.calls
            .lock()
            .expect("calls")
            .push(json!([command, project]));
        let answer = &self.answers[project][command];
        if answer.is_null() {
            return Err(format!("shadow: no answer of `{command}` for {project}"));
        }
        match answer["errore"].as_str() {
            Some(error) => Err(error.to_owned()),
            None => Ok(answer["json"].clone()),
        }
    }
}

impl Moviola for CaseMoviola {
    fn due(
        &self,
        project: &str,
        _folder: Option<&Path>,
        _now: DateTime<Utc>,
    ) -> Result<Due, String> {
        let answer = self.answer("due", project)?;
        let reason = reason_of(answer["motivo"].as_str().expect("a reason"));
        Ok(Due {
            due: answer["dovuto"].as_bool().expect("whether it is due"),
            reason: sentence(&reason, &Catalog::new(self.language)),
            kind: answer["tipo"].as_str().map(product_kind),
        })
    }

    fn collect(&self, project: &str, _folder: &Path, _now: DateTime<Utc>) -> Result<Value, String> {
        self.answer("raccogli", project)
    }
}

/// A tracker that answers with the case's open issues.
struct CaseTracker(Vec<RawIssue>);

impl Tracker for CaseTracker {
    fn open_issues(&self) -> Result<Vec<RawIssue>, TrackerError> {
        Ok(self.0.clone())
    }
}

/// The case's issue nodes as the tracker's adapter reads them: the Status option is the one the Project's item names.
fn raw_issues(responses: &Value) -> Vec<RawIssue> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    issue_nodes(responses)
        .into_iter()
        .map(|node| RawIssue {
            number: node["number"].as_u64().expect("a number"),
            title: text(&node["title"]),
            state: IssueState::Open,
            state_reason: None,
            body: text(&node["body"]),
            url: text(&node["url"]),
            updated_at: text(&node["updatedAt"]),
            created_at: node["createdAt"].as_str().map(str::to_owned),
            closed_at: None,
            labels: label_names(node),
            parent: node["parent"]["number"].as_u64(),
            sub_issues: Vec::new(),
            blocked_by: Vec::new(),
            blocked_by_total: 0,
            status_option_id: node["projectItems"]["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .find_map(|item| item["fieldValueByName"]["Status"]["optionId"].as_str())
                .map(str::to_owned),
            field_values: Vec::new(),
        })
        .collect()
}

/// The registry's active projects as the product reads them: [`active_projects`] on the case's tracker.
struct CaseProjects {
    tracker: CaseTracker,
    binding: TrackerBinding,
    owner: String,
}

impl ActiveProjects for CaseProjects {
    fn active(&self) -> Result<BTreeMap<String, Option<String>>, String> {
        active_projects(&self.tracker, &self.binding, &self.owner)
    }
}

/// The precheck's gate of automatic work, with the probes granted on a platform whose probes read Claude: the reading
/// of the probes' cache in the run's state, and the policy's threshold.
struct CacheGate {
    state: PathBuf,
}

impl BudgetGate for CacheGate {
    fn check(&self, now: WallTime) -> (bool, Value) {
        let reading = || {
            let store = Store::at(&self.state)
                .map_err(|error| error.to_string())?
                .with_clock(ManualClock::fixed(now));
            let reading = store
                .budget(regia_store::MIN_INTERVAL_S, false, || {
                    Err::<Reading, std::io::Error>(std::io::Error::other("a replay probes nothing"))
                })
                .map_err(|error| error.to_string())?;
            let claude = reading
                .provider(&precheck_word("budget", "provider"))
                .cloned();
            Ok((
                regia_core::policy::Policy::defaults().automatic_max_pct,
                claude,
            ))
        };
        automatic_gate(ProbeConsent::Granted, Platform::Other, reading, now)
            .unwrap_or_else(|reason| budget_closed(&reason))
    }
}

/// The local time of an instant, as UTC: the prototype's driver pins it so.
fn utc_local(secs: f64) -> Option<NaiveDateTime> {
    let at = WallTime::from_unix_secs_f64(secs)?;
    DateTime::from_timestamp_micros(at.unix_micros()).map(|utc| utc.naive_utc())
}

/// The policy with no settings of the user: the compiled defaults.
fn policy() -> Policy {
    Policy::new(Settings::parse("").expect("settings")).expect("a policy")
}

// ---------- a run ----------

struct Run {
    trace: Value,
    /// The strings of the machine a trace must not hold, by their placeholder.
    places: Vec<(String, &'static str)>,
}

fn slashed(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// The case on the Rust tick, with `alter` applied to the moviola's answers first; its trace with the run's own values
/// as the trace's placeholders.
#[allow(clippy::too_many_lines)]
fn run_case(case: &CaseFiles, label: &str, alter: impl FnOnce(&mut Value)) -> Run {
    common::built(&BINARIES);
    let state = regia_conformance::prepare_state_dir(label);
    for (name, content) in case.state["files"].as_object().expect("files") {
        fs::write(
            state.join(name),
            serde_json::to_string_pretty(content).expect("JSON"),
        )
        .expect("a state file");
    }
    let dossier = state.join("dossier");
    let posix = slashed(&dossier);
    let responses = placed(&case.responses, &posix);
    let folders = registry_folders(&responses);
    for folder in folders.values().flatten() {
        fs::create_dir_all(folder).expect("a project's folder");
    }
    assert!(
        case.case["reports"].as_object().is_none_or(Map::is_empty),
        "reports are not placed"
    );
    let responses_path = state.join("responses.json");
    fs::write(
        &responses_path,
        serde_json::to_string_pretty(&fake_gh_responses(&responses)).expect("JSON"),
    )
    .expect("the answers");
    let (rows, cleanup) = cleaned_rows(&case.state, &posix);
    write_state(&state, &rows);
    let settings = state.join("settings");
    fs::create_dir_all(&settings).expect("the settings");
    fs::write(settings.join("agents.toml"), "probes = \"granted\"\n").expect("the consent");
    // The regia's home: the budget's policy the precheck reads, and the chronicler's specification of the case.
    let home = state.join("home");
    let policy_file = home.join(regia_core::policy::file_path());
    fs::create_dir_all(policy_file.parent().expect("policies")).expect("policies");
    fs::copy(
        workspace_root()
            .join("crates")
            .join("regia-core")
            .join("formats")
            .join("budget.yaml"),
        &policy_file,
    )
    .expect("the policy");
    let spec = home.join(operations_word(&["chronicler", "spec"]));
    fs::create_dir_all(spec.parent().expect("the spec's folder")).expect("the spec's folder");
    fs::write(&spec, case.case["spec"].as_str().expect("the spec")).expect("the spec");

    let start =
        WallTime::parse_iso(case.case["start"].as_str().expect("start")).expect("an instant");
    let clock = ManualClock::fixed(start);
    let store = Store::at(&state)
        .expect("the store")
        .with_clock(clock.clone());
    let reserved =
        ProjectId::new(controller_word(&["reserved_project"])).expect("the reserved project");
    let holder = Holder::new(HOLDER).expect("a holder");
    let lock_kind = store_word("kinds", "lock");
    let lock_key = (lock_kind, reserved.as_str().to_owned());
    let after_cleanup = documents(&state).contains_key(&lock_key);
    assert!(
        store
            .acquire_lock(&reserved, &holder, Ttl::from_secs(600).expect("ttl"))
            .expect("the lock")
            .is_ok(),
        "the lock is free after the cleanup"
    );

    let precheck = Arc::new(CommandPrecheck {
        state: state.clone(),
        responses: responses_path,
        settings,
        home: home.clone(),
        clock: clock.clone(),
        lines: Mutex::new(Vec::new()),
    });
    let steps_surface = TracedDry::new(&folders, "");
    let chronicler_surface = TracedDry::new(&folders, &operations_word(&["chronicler", "label"]));
    let ports = Ports {
        clock: Arc::new(clock.clone()),
        precheck: precheck.clone(),
        folders: Arc::new(MapFolders(folders)),
        liveness: Arc::new(Processes::new()),
        surface: steps_surface.clone(),
        lock: Arc::new(StoreLock::new(store.clone(), holder.clone())),
        signals: Arc::new(StoreSignals::new(store.clone(), holder.clone())),
        steps: Arc::new({
            let steps = StoreSteps::new(store.clone(), holder.clone());
            steps.load().expect("the registry, read after the lock");
            steps
        }),
        ids: Arc::new(random_id),
    };
    let options = Options::default().assigned(&policy().assign(Role::Replanning, None));

    let mut answers = case.case["moviola"].clone();
    alter(&mut answers);
    let moviola = Arc::new(CaseMoviola {
        answers,
        language: Language::En,
        calls: Mutex::new(Vec::new()),
    });
    let config: TrackerConfigV1 =
        serde_json::from_value(case.state["files"]["tracker.json"].clone()).expect("tracker.json");
    let projects = CaseProjects {
        tracker: CaseTracker(raw_issues(&responses)),
        binding: TrackerBinding::new(&config).expect("a binding"),
        owner: config.owner.clone(),
    };
    let chronicler = Chronicler::new(
        moviola.clone(),
        Arc::new(projects),
        Arc::new(CacheGate {
            state: state.clone(),
        }),
        chronicler_surface.clone(),
    )
    .with_agent(chronicler_agent(&policy()));
    let operations = Operations::new(
        Source::Document(case.case["operations"].clone()),
        Arc::new(StoreSchedule::new(store.clone(), holder.clone())),
        ChatSurface::None,
    )
    .with_local(utc_local)
    .with_home(Some(home))
    .with_chronicler(chronicler);
    let mut controller = Controller::new(options, ports, WakeUp::new(ProbeConsent::Granted))
        .with_before_precheck(Box::new(operations));

    let (ticks, interval) = ticks_and_interval(case.case["args"].as_array().expect("args"));
    let usage = case.case["usage"].as_array().expect("one reading a tick");
    let host = Host {
        pid: std::process::id(),
        holder: HOLDER.to_owned(),
        started: start.unix_secs_f64(),
        interval_s: interval,
    };
    let mut out = Vec::new();
    let mut held = false;
    for tick in 0..ticks {
        if tick > 0 {
            clock.advance(interval);
        }
        // The hook's gate reads the cache before the precheck does: the tick's reading is there before the tick.
        let reading = &usage[tick.min(usage.len() - 1)];
        put_row(&state, &cache_row(reading, clock.now().unix_secs_f64()));
        let before = documents(&state);
        let record = controller
            .tick(false)
            .unwrap_or_else(|error| panic!("tick {}: {error}", tick + 1));
        held = held || documents(&state).contains_key(&lock_key);
        let (cursors, others) = changes(&before, &documents(&state));
        let line = precheck
            .lines
            .lock()
            .expect("lines")
            .get(tick)
            .cloned()
            .unwrap_or(Value::Null);
        // The hook runs before the precheck: the chronicler's launches come first.
        let mut launches = chronicler_surface.drain();
        launches.extend(steps_surface.drain());
        let mut entry = json!({"precheck": line, "log": record, "launches": launches, "cursors": cursors, "status": controller.status(&record, &host)});
        if !others.is_empty() {
            entry["documents"] = Value::Object(others);
        }
        out.push(entry);
    }
    store.release_lock(&reserved, &holder).expect("the release");
    let after_exit = documents(&state).contains_key(&lock_key);
    let calls = moviola.calls.lock().expect("calls").clone();
    let trace = json!({
        "exit": 0,
        "cleanup": cleanup,
        "controller_lock": {"after_cleanup": after_cleanup, "held_during_run": held, "after_exit": after_exit},
        "ticks": out,
        "moviola": calls,
    });
    let canonical = dossier
        .canonicalize()
        .map(|path| {
            path.display()
                .to_string()
                .trim_start_matches(r"\\?\")
                .to_owned()
        })
        .unwrap_or_default();
    let places = vec![
        (canonical.clone(), "{dossier}"),
        (slashed(Path::new(&canonical)), "{dossier}"),
        (dossier.display().to_string(), "{dossier}"),
        (posix, "{dossier}"),
        (state.display().to_string(), "{runtime}"),
        (slashed(&state), "{runtime}"),
    ];
    Run { trace, places }
}

// ---------- the normalizations of `controller.rs` ----------

fn replace_strings(value: &mut Value, places: &[(String, &str)], exact: &BTreeMap<String, String>) {
    match value {
        Value::String(text) => {
            if let Some(placeholder) = exact.get(text.as_str()) {
                *text = placeholder.clone();
                return;
            }
            for (place, placeholder) in places {
                if !place.is_empty() {
                    *text = text.replace(place.as_str(), placeholder);
                }
            }
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| replace_strings(item, places, exact)),
        Value::Object(fields) => fields
            .values_mut()
            .for_each(|item| replace_strings(item, places, exact)),
        _ => {}
    }
}

/// The sentence of the precheck's error, each harness's own: as a placeholder on both.
fn error_detail(trace: &mut Value) {
    let payload = format_word("precheck_v1.toml", &["line", "keys", "payload"]);
    let detail = precheck_word("payload", "detail");
    for tick in trace["ticks"].as_array_mut().into_iter().flatten() {
        if let Some(value) = tick
            .pointer_mut(&format!("/precheck/{payload}/{detail}"))
            .filter(|value| value.is_string())
        {
            *value = json!("{detail}");
        }
    }
}

/// The product's alarm of a failing reading (#466), which the prototype does not have: its keys in the payload's
/// budget and its count in the global detector's row, from the Rust side only.
fn without_the_product_s_alarm(trace: &mut Value) {
    let budget = precheck_word("payload", "budget");
    let keys = [
        precheck_word("budget", "rounds"),
        precheck_word("budget", "since"),
        precheck_word("budget", "alarm"),
    ];
    let global = format!(
        "{}:{}",
        precheck_word("detector", "global_project"),
        precheck_word("detector", "cursor")
    );
    for tick in trace["ticks"].as_array_mut().into_iter().flatten() {
        if let Some(fields) = tick
            .pointer_mut(&format!("/precheck/payload/{budget}"))
            .and_then(Value::as_object_mut)
        {
            for key in &keys {
                fields.remove(key);
            }
        }
        if let Some(cursors) = tick["cursors"].as_object_mut() {
            cursors.remove(&global);
        }
    }
}

/// The dossier's warnings of each project (#743), which the traces were recorded without: from the precheck's line.
fn without_the_dossier_s_warnings(trace: &mut Value) {
    let (key, projects) = (
        precheck_word("dossier", "key"),
        precheck_word("payload", "projects"),
    );
    for tick in trace["ticks"].as_array_mut().into_iter().flatten() {
        for project in tick
            .pointer_mut(&format!("/precheck/payload/{projects}"))
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if let Some(fields) = project.as_object_mut() {
                fields.remove(&key);
            }
        }
    }
}

/// The Rust trace with the placeholders of the prototype's.
fn normalized_rust(run: &Run) -> Value {
    let mut trace = run.trace.clone();
    let exact = BTreeMap::from([(HOLDER.to_owned(), "{controller}".to_owned())]);
    replace_strings(&mut trace, &run.places, &exact);
    let t_key = format_word("precheck_v1.toml", &["line", "keys", "t"]);
    let (record_precheck, record_t) = (
        controller_word(&["record", "precheck"]),
        controller_word(&["record", "precheck_keys", "t"]),
    );
    for tick in trace["ticks"].as_array_mut().into_iter().flatten() {
        tick["status"][controller_word(&["status", "pid"])] = json!("{pid}");
        // The precheck's `t` is the tick's own instant here, so only where the prototype's trace has it.
        for at in [
            format!("/precheck/{t_key}"),
            format!("/log/{record_precheck}/{record_t}"),
            format!("/status/{record_precheck}/{record_t}"),
        ] {
            if let Some(value) = tick.pointer_mut(&at).filter(|value| value.is_string()) {
                *value = json!("{precheck-t}");
            }
        }
    }
    without_the_product_s_alarm(&mut trace);
    without_the_dossier_s_warnings(&mut trace);
    error_detail(&mut trace);
    trace
}

/// The recorded trace, with the parts the Rust side compares.
fn normalized_python(case: &CaseFiles) -> Value {
    let mut trace = json!({
        "exit": case.trace["exit"],
        "cleanup": case.trace["cleanup"],
        "controller_lock": case.trace["controller_lock"],
        "ticks": case.trace["ticks"],
        "moviola": case.trace["moviola"],
    });
    error_detail(&mut trace);
    trace
}

// ---------- the declared divergences ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Python,
    Rust,
}

/// How many times each divergence was applied on one side.
#[derive(Debug, Default)]
struct Applied {
    kinds: usize,
    reasons: usize,
    sync_keys: usize,
    sync_calls: usize,
    prompts: usize,
}

/// The reasons of `due` of each project as one side's moviola gave them: the prototype's sentences from the case, or
/// the English catalog's for the same reasons.
fn due_reasons(case: &CaseFiles, side: Side) -> BTreeMap<String, String> {
    let catalog = Catalog::new(Language::En);
    case.case["moviola"]
        .as_object()
        .expect("the moviola's answers")
        .iter()
        .filter_map(|(project, answers)| {
            let python = answers["due"]["json"]["motivo"].as_str()?;
            let text = match side {
                Side::Python => python.to_owned(),
                Side::Rust => sentence(&reason_of(python), &catalog),
            };
            Some((project.clone(), text))
        })
        .collect()
}

/// The words of the chronicler's prompt of one side, by part.
struct PromptWords {
    opening: &'static str,
    project: (&'static str, &'static str),
    folder: (&'static str, &'static str),
    t: (&'static str, &'static str),
    agent: (&'static str, &'static str),
    spec: (&'static str, &'static str),
    due: &'static str,
}

fn prompt_words(side: Side) -> PromptWords {
    match side {
        Side::Python => PromptWords {
            opening: "Sei il CRONISTA",
            project: ("sul progetto \"", "\" (cartella "),
            folder: ("\" (cartella ", ")"),
            t: ("controller residente (", ")"),
            agent: ("lanciato: ", " (il modello"),
            spec: (
                "# La spec del cronista\n\n",
                "\n\n# Ciò che ha visto il controller",
            ),
            due: "come prima fase):\n",
        },
        Side::Rust => PromptWords {
            opening: "You are the CHRONICLER",
            project: ("on the project \"", "\" (folder "),
            folder: ("\" (folder ", ")"),
            t: ("resident controller (", ")"),
            agent: ("launched with: ", " (the model"),
            spec: (
                "# The chronicler's specification\n\n",
                "\n\n# What the controller saw",
            ),
            due: "as the first phase):\n",
        },
    }
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    let to = text[from..].find(end)? + from;
    Some(&text[from..to])
}

/// What a chronicler's prompt says, in parts both languages share: `due`'s JSON with the product's keys and words,
/// the reason as [`DUE_REASON`] where it is the project's; `collect`'s JSON as the text it is.
fn digest(prompt: &str, side: Side, reasons: &BTreeMap<String, String>) -> Value {
    let w = prompt_words(side);
    let project = between(prompt, w.project.0, w.project.1);
    let due: Value = prompt
        .split_once(w.due)
        .and_then(|(_, rest)| rest.lines().next())
        .and_then(|line| serde_json::from_str(line).ok())
        .unwrap_or(Value::Null);
    let (due_key, reason_key, kind_key) = match side {
        Side::Python => ("dovuto", "motivo", "tipo"),
        Side::Rust => ("due", "reason", "kind"),
    };
    let kind = match (side, due[kind_key].as_str()) {
        (Side::Python, Some(word)) => json!(product_kind(word)),
        (_, kind) => json!(kind),
    };
    let reason = match (
        due[reason_key].as_str(),
        project.and_then(|p| reasons.get(p)),
    ) {
        (Some(reason), Some(expected)) if reason == expected => json!(DUE_REASON),
        (reason, _) => json!(reason),
    };
    // `collect`'s JSON is the prompt's last line: after the last `):` and its newline.
    let facts = prompt
        .rfind("):\n")
        .map(|at| prompt[at + 3..].trim_end_matches('\n'));
    json!({
        "kind": if prompt.starts_with(w.opening) { "chronicler" } else { "other" },
        "project": project,
        "folder": between(prompt, w.folder.0, w.folder.1),
        "t": between(prompt, w.t.0, w.t.1),
        "agent": between(prompt, w.agent.0, w.agent.1),
        "spec": between(prompt, w.spec.0, w.spec.1),
        "due": {"due": due[due_key], "kind": kind, "reason": reason},
        "facts": facts,
    })
}

/// The declared divergences, on one side's trace: each where it occurs. Says how many times each was applied.
fn divergences(trace: &mut Value, side: Side, reasons: &BTreeMap<String, String>) -> Applied {
    let mut applied = Applied::default();
    let name = operations_word(&["actions", "chronicler"]);
    let (row_project, row_due, row_kind, row_reason) = (
        operations_word(&["chronicler", "row", "project"]),
        operations_word(&["chronicler", "row", "due"]),
        operations_word(&["chronicler", "row", "kind"]),
        operations_word(&["chronicler", "row", "reason"]),
    );
    let is_reason = |project: &str, value: &Value| {
        reasons
            .get(project)
            .is_some_and(|reason| value.as_str() == Some(reason.as_str()))
    };
    for tick in trace["ticks"].as_array_mut().into_iter().flatten() {
        // The tick's line: the chronicler's voice and its rows. Every lookup here reads, never adds a key: a key added
        // on both sides would compare equal and hide a difference.
        for voice in tick
            .pointer_mut("/log/operazioni")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            let Some(fields) = voice.as_object_mut() else {
                continue;
            };
            if fields.get("nome").and_then(Value::as_str) != Some(name.as_str()) {
                continue;
            }
            if side == Side::Python && fields.remove("sync").is_some() {
                applied.sync_keys += 1;
            }
            for row in fields
                .get_mut("progetti")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                let project = row[&row_project].as_str().unwrap_or_default().to_owned();
                if let (Side::Python, Some(word)) = (side, row[&row_kind].as_str()) {
                    row[&row_kind] = json!(product_kind(word));
                    applied.kinds += 1;
                }
                if row.get(&row_due).is_some() && is_reason(&project, &row[&row_reason]) {
                    row[&row_reason] = json!(DUE_REASON);
                    applied.reasons += 1;
                }
            }
        }
        // The cursor of the operations: each project's entry keeps the reason of a `due` that said no.
        let cursor = format!(
            "{}:{}",
            controller_word(&["reserved_project"]),
            operations_word(&["cursor", "operations"])
        );
        let projects = format!(
            "/cursors/{cursor}/{}/{name}/{}",
            operations_word(&["cursor", "ops"]),
            operations_word(&["entry", "projects"])
        );
        for (project, entry) in tick
            .pointer_mut(&projects)
            .and_then(Value::as_object_mut)
            .into_iter()
            .flatten()
        {
            let reason = operations_word(&["entry", "reason"]);
            if is_reason(project, &entry[&reason]) {
                entry[&reason] = json!(DUE_REASON);
                applied.reasons += 1;
            }
        }
        // The prompts, by part.
        for launch in tick
            .get_mut("launches")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            let prompt = launch["prompt"].as_str().unwrap_or_default().to_owned();
            launch["prompt"] = digest(&prompt, side, reasons);
            applied.prompts += 1;
            if launch["prompt"]["due"]["reason"] == json!(DUE_REASON) {
                applied.reasons += 1;
            }
        }
    }
    if side == Side::Python
        && let Some(calls) = trace.get_mut("moviola").and_then(Value::as_array_mut)
    {
        let before = calls.len();
        calls.retain(|call| call[0] != "sync");
        applied.sync_calls = before - calls.len();
    }
    applied
}

// ---------- the comparison ----------

fn differences(a: &Value, b: &Value, path: &str, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for key in x.keys().chain(y.keys().filter(|key| !x.contains_key(*key))) {
                differences(
                    x.get(key).unwrap_or(&Value::Null),
                    y.get(key).unwrap_or(&Value::Null),
                    &format!("{path}/{key}"),
                    out,
                );
                if x.contains_key(key) != y.contains_key(key) {
                    out.push(format!(
                        "{path}/{key}: only on the {} side",
                        if x.contains_key(key) {
                            "Rust"
                        } else {
                            "Python"
                        }
                    ));
                }
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (a, b)) in x.iter().zip(y).enumerate() {
                differences(a, b, &format!("{path}/{i}"), out);
            }
        }
        _ if a != b => out.push(format!("{path}: Rust {a} | Python {b}")),
        _ => {}
    }
}

/// The two traces after the normalizations and the divergences, with what each side applied, and what differs.
fn compare(case: &CaseFiles, run: &Run) -> (Applied, Applied, Vec<String>) {
    let mut rust = normalized_rust(run);
    let mut python = normalized_python(case);
    let rust_applied = divergences(&mut rust, Side::Rust, &due_reasons(case, Side::Rust));
    let python_applied = divergences(&mut python, Side::Python, &due_reasons(case, Side::Python));
    let mut out = Vec::new();
    differences(&rust, &python, "", &mut out);
    (rust_applied, python_applied, out)
}

#[test]
fn the_chronicler_s_trace_comes_out_of_the_rust_tick_with_dry() {
    let case = the_case();
    let run = run_case(&case, "controller-chronicler-shadow", |_| {});
    let text = serde_json::to_string(&normalized_rust(&run)).expect("JSON");
    for (place, _) in &run.places {
        assert!(
            place.is_empty() || !text.contains(place.as_str()),
            "the trace still holds a path of the machine"
        );
    }
    let (rust, python, found) = compare(&case, &run);
    assert!(
        found.is_empty(),
        "the traces differ:\n  {}",
        found
            .iter()
            .take(40)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n  ")
    );
    // Each declared divergence occurred: none is a waiver of something that is not there.
    assert!(python.kinds > 0, "no kind of `due` to map: {python:?}");
    assert!(
        python.reasons > 0 && python.reasons == rust.reasons,
        "the reasons of `due` stood in other places: Python {python:?}, Rust {rust:?}"
    );
    assert!(
        python.sync_keys > 0 && python.sync_calls > 0,
        "the prototype's `sync` is not there: {python:?}"
    );
    assert!(
        python.prompts > 0 && python.prompts == rust.prompts,
        "the prompts: Python {python:?}, Rust {rust:?}"
    );
    assert_eq!(
        rust.sync_keys + rust.sync_calls,
        0,
        "the product has no `sync`"
    );
}

/// The negative control: a changed answer of the moviola (beta's `due` says a snapshot is due) changes the trace.
#[test]
fn the_comparison_notices_a_changed_answer_of_the_moviola() {
    let case = the_case();
    let run = run_case(&case, "controller-chronicler-shadow-altered", |answers| {
        answers["beta"]["due"]["json"]["dovuto"] = json!(true);
        answers["beta"]["due"]["json"]["tipo"] = json!("periodico");
    });
    let (_, _, found) = compare(&case, &run);
    assert!(
        !found.is_empty(),
        "the comparison does not see a changed answer"
    );
}

/// The prototype's sentences of `due` in the case are the Italian catalog's for the same reasons: the reason of `due`
/// differs between the two only by the catalog's language.
#[test]
fn the_prototype_s_reasons_of_due_are_the_italian_catalog_s() {
    let case = the_case();
    let (italian, english) = (Catalog::new(Language::It), Catalog::new(Language::En));
    let reasons = due_reasons(&case, Side::Python);
    assert!(!reasons.is_empty(), "the case has reasons of `due`");
    for (project, python) in &reasons {
        let reason = reason_of(python);
        assert_eq!(&sentence(&reason, &italian), python, "{project}");
        assert_ne!(
            &sentence(&reason, &english),
            python,
            "{project}: English is another language"
        );
    }
    let altered = case.case["negative_control"].as_str().unwrap_or_default();
    assert!(altered.contains("beta"), "the negative control: {altered}");
}

/// The recorded trace has what the scenario is for: the chronicler's launch in the tick that evaluated the projects,
/// none outside the ticks, the voices of the four ticks, and the agent of the product's `chronicler` role as the
/// prototype read its own.
#[test]
fn the_recorded_trace_is_the_scenario_s() {
    let case = the_case();
    let trace = &case.trace;
    assert_eq!(trace["launches_outside_ticks"], json!([]));
    let ticks = trace["ticks"].as_array().expect("ticks");
    let actions: Vec<Vec<String>> = ticks
        .iter()
        .map(|tick| {
            tick["log"]["operazioni"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|voice| voice["azione"].as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .collect();
    assert_eq!(
        actions,
        [
            vec![],
            vec!["rinviata-budget".to_owned()],
            vec!["valutata".to_owned()],
            vec!["gia-eseguita-oggi".to_owned()],
        ]
    );
    let launches: Vec<usize> = ticks
        .iter()
        .map(|tick| tick["launches"].as_array().map_or(0, Vec::len))
        .collect();
    assert_eq!(
        launches,
        [0, 0, 1, 0],
        "the session is in the tick that evaluated"
    );
    let agent = chronicler_agent(&policy());
    let recorded = &trace["config"]["politica_cronista"];
    assert_eq!(
        (
            recorded["agente"].as_str(),
            recorded["modello"].as_str(),
            recorded["effort"].as_str()
        ),
        (
            Some(agent.service.id()),
            agent.model.as_ref().map(regia_exec::ModelId::as_str),
            agent.effort.as_ref().map(regia_exec::Effort::as_str)
        ),
        "the prototype's `cronista` voice and the product's `chronicler` role"
    );
}
