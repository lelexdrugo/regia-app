//! `record` (the prototype's `registra.py`, §3, §5.3–§5.5 and §7 of the dossier's `docs/moviola/CONTRATTO.md`): the
//! one way to write milestones, directions and sidecars. The chronicler gives the narrative fields only, as JSON in the
//! prototype's keys; `record` checks them against the schema `/v0` and makes by itself the schema, the id, the instant,
//! the process and the sidecar's path, then writes the sidecar, the milestones and the directions, in that order. A
//! record that does not pass writes nothing.
//!
//! What it refuses, one problem a field, all of them at once, in the prototype's order and words:
//! - keys the schema does not have, and keys the moviola makes (`schema`, `id`, `ts`, `processo`);
//! - any number but the issues' numbers of the references: numbers, links and graphics are the moviola's (§5.5);
//! - any URL in a text, and a text longer than [`MAX_TEXT`] characters;
//! - references that are not there: parents, direction, reports (files of the project), commits (its git);
//! - a value outside a closed list.
//!
//! The process comes from the aggregates of the tasks the references name: the highest round, the distinct kinds of
//! check, the sums of the defects (`null` when no task declares them). Milestones are added, never changed; `undo`
//! removes one, with its sidecar and its generated pages, when no other names it as a parent or walks the direction it
//! opened.
//!
//! Where it differs from the prototype:
//! - the id's 80 random bits come from the caller, where the prototype draws them from `secrets`;
//! - the writers take the moviola's lock (`lock.rs`), then read and check again what they write on;
//! - a report reference is found without following a link, as the moviola's reads find files (threat model T05): a
//!   link on its way makes it a report that is not there;
//! - `undo` finds a milestone's files by listing the folder of the sidecars, never by a path made of its id (T05);
//! - a record already written that Python cannot sort or read (a milestone without its instant, a direction without its
//!   id) is an error with its place, where Python raises its own.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use chrono::{DateTime, Utc};
use regex::Regex;
use serde::Serialize;

use super::consolidate::{Sum, moviola_dir_for_writing};
use super::files::{Place, moviola_dir, read_objects};
use super::format::format;
use super::lock::WriteLock;
use super::pyjson::{self, Json, Object};
use super::store::{INSTANT, write_atomic};
use super::{MoviolaError, ProjectGit, parse_ts};
use crate::pystr;

/// The longest text a field may hold, in characters, as `registra.py` caps it.
pub const MAX_TEXT: usize = 2000;

/// What is wrong with one field of a record the chronicler gave: the field by its path in the record
/// (`snapshot.rischi[0]`, `record` for the record itself), and the problem. The CLI says it through its catalog, in
/// the prototype's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub path: String,
    pub kind: ProblemKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemKind {
    NotAnObject,
    /// A key the moviola makes.
    Produced,
    Unknown,
    Missing,
    Numeric,
    Url,
    TooLong {
        length: usize,
        max: usize,
    },
    NotAString,
    Empty,
    NotAListOfStrings,
    NotANonEmptyString,
    NotAListOfObjects,
    IssueNumbers,
    DuplicateNumbers,
    CommitHashes,
    NoCommit(String),
    ReportPaths,
    ReportOutside(String),
    NoReport(String),
    /// Outside its closed list: the list's words, in the prototype's order, and whether they are quoted.
    OneOf {
        words: Vec<String>,
        quoted: bool,
    },
    StringOrNull,
    /// Not the slug of a direction, or the main direction's.
    Slug,
    DirectionExists(String),
    ParentIds,
    NoParent(String),
    DuplicateIds,
    NoParents,
    DirectionMismatch,
    NoDirection(String),
    NotAMilestone,
    ReasonRequired,
    Immutable,
    /// `--ts` that is not an instant: its path is the option's.
    NotAnInstant(String),
}

/// Why `record` or `undo` wrote nothing.
#[derive(Debug, thiserror::Error)]
pub enum RecordError {
    #[error("invalid record: {} problems", .0.len())]
    Invalid(Vec<Problem>),
    #[error(transparent)]
    Moviola(#[from] MoviolaError),
    #[error("milestone {id} not found in {project}")]
    NotFound { id: String, project: String },
    #[error("{id} is the parent of {}: undo those first", .children.join(", "))]
    Parent { id: String, children: Vec<String> },
    #[error("the direction «{direction}» opened by {id} is used by {}", .users.join(", "))]
    DirectionInUse {
        direction: String,
        id: String,
        users: Vec<String>,
    },
}

/// A milestone written (`registra_milestone`'s answer).
#[derive(Debug, Clone, Serialize)]
pub struct RecordedMilestone {
    pub id: String,
    pub ts: String,
    pub file: PathBuf,
    pub snapshot: PathBuf,
    pub process: Json,
    pub opened_direction: Option<String>,
}

/// What `record direction` did to the direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectionOutcome {
    Created,
    Updated,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecordedDirection {
    pub id: String,
    pub outcome: DirectionOutcome,
    pub file: PathBuf,
}

/// A milestone removed (`annulla`'s answer): what went, by its path in the moviola's folder, and the directions it had
/// opened.
#[derive(Debug, Clone, Serialize)]
pub struct Undone {
    pub undone: String,
    pub removed: Vec<String>,
    pub directions_removed: Vec<Json>,
}

const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A ULID (`nuovo_id`): 48 bits of milliseconds from `at`, as Python's `int(ts.timestamp() * 1000)` gives them, then the
/// 80 bits of `random`, in Crockford's base 32: 26 characters.
pub fn new_id(at: DateTime<Utc>, random: u128) -> String {
    let micros = at.timestamp_micros();
    let millis = ((micros as f64 / 1e6) * 1000.0).trunc();
    let millis = if millis > 0.0 { millis as u128 } else { 0 };
    let n = (millis << 80) | (random & ((1u128 << 80) - 1));
    (0..26)
        .rev()
        .map(|i| char::from(CROCKFORD[((n >> (5 * i)) & 31) as usize]))
        .collect()
}

/// 80 random bits for [`new_id`], without a crate of random numbers: each `RandomState` has keys of its own.
pub fn random_bits() -> u128 {
    use std::hash::{BuildHasher, RandomState};
    let draw = |salt: u64| {
        u128::from(RandomState::new().hash_one((
            salt,
            std::process::id(),
            std::time::SystemTime::now(),
        )))
    };
    ((draw(1) << 64) | draw(2)) & ((1u128 << 80) - 1)
}

fn url() -> &'static Regex {
    static URL: OnceLock<Regex> = OnceLock::new();
    URL.get_or_init(|| Regex::new(r"(?i)\b(?:https?|file)://").expect("the pattern of a URL"))
}

/// `_ID_DIREZIONE`, with Python's `$`, which also matches before a last line break.
fn direction_slug() -> &'static Regex {
    static SLUG: OnceLock<Regex> = OnceLock::new();
    SLUG.get_or_init(|| {
        Regex::new(r"\A[a-z0-9][a-z0-9-]{0,63}\n?\z").expect("the pattern of a direction")
    })
}

/// `_COMMIT`, with Python's `$`.
fn commit_hash() -> &'static Regex {
    static HASH: OnceLock<Regex> = OnceLock::new();
    HASH.get_or_init(|| Regex::new(r"\A[0-9a-f]{7,40}\n?\z").expect("the pattern of a hash"))
}

// ---------------------------------------------------------------- reading what is written

/// The moviola's file `name` of the project's `folder`, its records as Python's `dict`s (`leggi_jsonl`).
fn records(folder: &Path, name: &str) -> Result<Vec<(Place, Object)>, MoviolaError> {
    let dir = moviola_dir(folder)?;
    read_objects(dir.as_deref(), name)
}

/// A field that must be text in a record already written.
fn text_of<'a>(place: &Place, record: &'a Object, key: &str) -> Result<&'a str, MoviolaError> {
    match record.get(key) {
        Some(Json::Str(text)) => Ok(text),
        Some(_) => Err(place.invalid(format!("`{key}` is not a string"))),
        None => Err(place.invalid(format!("`{key}` is missing"))),
    }
}

/// The milestones, by instant and then id (`dati.milestones`).
pub(crate) fn milestones(folder: &Path) -> Result<Vec<Object>, MoviolaError> {
    let keys = &format().milestone;
    let mut keyed = Vec::new();
    for (place, record) in records(folder, &format().milestones)? {
        let key = (
            text_of(&place, &record, &keys.ts)?.to_owned(),
            text_of(&place, &record, &keys.id)?.to_owned(),
        );
        keyed.push((key, record));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(keyed.into_iter().map(|(_, record)| record).collect())
}

/// The directions, in the file's order, each with its id (`dati.direzioni`).
fn directions(folder: &Path) -> Result<Vec<(String, Object)>, MoviolaError> {
    let id = &format().direction.id;
    records(folder, &format().directions)?
        .into_iter()
        .map(|(place, record)| Ok((text_of(&place, &record, id)?.to_owned(), record)))
        .collect()
}

fn ids(milestones: &[Object]) -> Vec<&str> {
    let id = &format().milestone.id;
    milestones
        .iter()
        .filter_map(|milestone| milestone.value(id).as_str())
        .collect()
}

// ---------------------------------------------------------------- validation

struct Check {
    problems: Vec<Problem>,
}

/// A key under `path`, written as the prototype writes it.
fn under(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}

impl Check {
    fn new() -> Check {
        Check {
            problems: Vec::new(),
        }
    }

    fn push(&mut self, path: impl Into<String>, kind: ProblemKind) {
        self.problems.push(Problem {
            path: path.into(),
            kind,
        });
    }

    /// `_chiavi`: the object's keys against the required and the optional ones; `false` when it is no object.
    fn keys(
        &mut self,
        value: &Json,
        path: &str,
        required: &[&str],
        optional: &[&str],
        root: bool,
    ) -> bool {
        let Json::Object(object) = value else {
            self.push(
                if path.is_empty() { "record" } else { path },
                ProblemKind::NotAnObject,
            );
            return false;
        };
        let produced = produced();
        for (key, _) in object.iter() {
            if root && produced.contains(&key) && !required.contains(&key) {
                self.push(key, ProblemKind::Produced);
            } else if !required.contains(&key) && !optional.contains(&key) {
                self.push(under(path, key), ProblemKind::Unknown);
            }
        }
        for key in required {
            if !object.contains_key(key) {
                self.push(under(path, key), ProblemKind::Missing);
            }
        }
        true
    }

    /// `_numeri_e_url`: numbers, URLs and long texts anywhere under `value`.
    fn numbers_and_urls(&mut self, value: &Json, path: &str) {
        match value {
            Json::Bool(_) | Json::Null => {}
            Json::Int(_) | Json::Float(_) => self.push(path, ProblemKind::Numeric),
            Json::Str(text) => {
                if url().is_match(text) {
                    self.push(path, ProblemKind::Url);
                }
                let length = text.chars().count();
                if length > MAX_TEXT {
                    self.push(
                        path,
                        ProblemKind::TooLong {
                            length,
                            max: MAX_TEXT,
                        },
                    );
                }
            }
            Json::Object(object) => {
                for (key, item) in object.iter() {
                    self.numbers_and_urls(item, &under(path, key));
                }
            }
            Json::List(items) => {
                for (index, item) in items.iter().enumerate() {
                    self.numbers_and_urls(item, &format!("{path}[{index}]"));
                }
            }
        }
    }

    /// A text when the key is there; not blank unless `blank` may be.
    fn text(&mut self, object: &Object, key: &str, path: &str, blank: bool) {
        match object.get(key) {
            None => {}
            Some(Json::Str(text)) => {
                if !blank && pystr::strip(text).is_empty() {
                    self.push(under(path, key), ProblemKind::Empty);
                }
            }
            Some(_) => self.push(under(path, key), ProblemKind::NotAString),
        }
    }

    /// `_lista_testi`: a list of texts that are not blank, when the key is there.
    fn texts(&mut self, object: &Object, key: &str, path: &str) {
        match object.get(key) {
            None => {}
            Some(Json::List(items)) => {
                for (index, item) in items.iter().enumerate() {
                    if item
                        .as_str()
                        .is_none_or(|text| pystr::strip(text).is_empty())
                    {
                        self.push(
                            format!("{}[{index}]", under(path, key)),
                            ProblemKind::NotANonEmptyString,
                        );
                    }
                }
            }
            Some(_) => self.push(under(path, key), ProblemKind::NotAListOfStrings),
        }
    }
}

/// `RIPRODOTTE`: the root's keys the moviola makes.
fn produced() -> [&'static str; 4] {
    let format = format();
    [
        format.milestone.schema.as_str(),
        format.milestone.id.as_str(),
        format.milestone.ts.as_str(),
        format.milestone.process.as_str(),
    ]
}

/// The words of a closed list, in the prototype's order.
fn words(list: &std::collections::BTreeMap<String, String>, order: &[String]) -> Vec<String> {
    order
        .iter()
        .filter_map(|id| list.get(id).cloned())
        .collect()
}

fn one_of(value: Option<&Json>, words: &[String]) -> bool {
    value
        .and_then(Json::as_str)
        .is_some_and(|value| words.iter().any(|word| word == value))
}

/// Whether `value` is the main direction's id or a slug that names one, as `_ID_DIREZIONE` reads it.
fn is_slug(value: Option<&Json>) -> bool {
    value
        .and_then(Json::as_str)
        .is_some_and(|id| direction_slug().is_match(id) && id != format().main_direction)
}

fn validate_snapshot(check: &mut Check, value: &Json) {
    let keys = &format().snapshot;
    let path = keys_path(&format().milestone.snapshot);
    let lists = [
        keys.changed.as_str(),
        keys.open_decisions.as_str(),
        keys.risks.as_str(),
    ];
    let texts = [keys.direction.as_str(), keys.next.as_str()];
    let required: Vec<&str> = lists.iter().chain(&texts).copied().collect();
    let optional = [
        keys.changed_claims.as_str(),
        keys.deviations.as_str(),
        keys.in_brief.as_str(),
    ];
    if !check.keys(value, &path, &required, &optional, false) {
        return;
    }
    let Json::Object(snapshot) = value else {
        return;
    };
    check.text(snapshot, &keys.in_brief, &path, false);
    for key in lists.iter().chain([&keys.changed_claims.as_str()]) {
        check.texts(snapshot, key, &path);
    }
    for key in texts {
        check.text(snapshot, key, &path, true);
    }
    let deviations = snapshot.value(&keys.deviations);
    if deviations.is_null() {
        return;
    }
    let Json::List(items) = deviations else {
        check.push(
            under(&path, &keys.deviations),
            ProblemKind::NotAListOfObjects,
        );
        return;
    };
    let deviation = &format().deviation;
    let required = [
        deviation.plan.as_str(),
        deviation.deviation.as_str(),
        deviation.reason.as_str(),
        deviation.impact.as_str(),
    ];
    for (index, item) in items.iter().enumerate() {
        let name = format!("{}[{index}]", under(&path, &keys.deviations));
        if check.keys(item, &name, &required, &[], false) {
            let Json::Object(item) = item else { continue };
            for key in required {
                check.text(item, key, &name, false);
            }
        }
    }
}

fn keys_path(key: &str) -> String {
    key.to_owned()
}

/// Whether the report `reference` is a regular file of the project's `folder`, found without following a link.
fn report_exists(folder: &Path, reference: &str) -> bool {
    let mut path = folder.to_path_buf();
    let segments: Vec<&str> = reference
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect();
    for (index, segment) in segments.iter().enumerate() {
        path.push(segment);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => return false,
            Ok(metadata) if index + 1 == segments.len() => return metadata.is_file(),
            Ok(metadata) if metadata.is_dir() => {}
            _ => return false,
        }
    }
    false
}

fn validate_refs(check: &mut Check, value: &Json, folder: &Path, git: &dyn ProjectGit) {
    let keys = &format().refs;
    let path = format().milestone.refs.clone();
    if !check.keys(
        value,
        &path,
        &[],
        &[&keys.issue, &keys.commit, &keys.report],
        false,
    ) {
        return;
    }
    let Json::Object(refs) = value else { return };
    let empty = Json::List(Vec::new());
    let issue = refs.get(&keys.issue).unwrap_or(&empty);
    match issue {
        Json::List(numbers)
            if numbers
                .iter()
                .all(|number| matches!(number, Json::Int(n) if *n > 0)) =>
        {
            let mut seen: Vec<i128> = numbers
                .iter()
                .filter_map(|number| {
                    if let Json::Int(n) = number {
                        Some(*n)
                    } else {
                        None
                    }
                })
                .collect();
            seen.sort_unstable();
            seen.dedup();
            if seen.len() != numbers.len() {
                check.push(under(&path, &keys.issue), ProblemKind::DuplicateNumbers);
            }
        }
        _ => check.push(under(&path, &keys.issue), ProblemKind::IssueNumbers),
    }
    match refs.get(&keys.commit).unwrap_or(&empty) {
        Json::List(hashes)
            if hashes.iter().all(|hash| {
                hash.as_str()
                    .is_some_and(|hash| commit_hash().is_match(hash))
            }) =>
        {
            for hash in hashes.iter().filter_map(Json::as_str) {
                if !git.has_commit(folder, hash) {
                    check.push(
                        under(&path, &keys.commit),
                        ProblemKind::NoCommit(hash.to_owned()),
                    );
                }
            }
        }
        _ => check.push(under(&path, &keys.commit), ProblemKind::CommitHashes),
    }
    match refs.get(&keys.report).unwrap_or(&empty) {
        Json::List(reports) if reports.iter().all(|report| report.as_str().is_some()) => {
            let folder_prefix = format!("{}/", format().report.folder.join("/"));
            let extension = format!(".{}", format().report.extension);
            for report in reports.iter().filter_map(Json::as_str) {
                let normalized = report.replace('\\', "/");
                if !normalized.starts_with(&folder_prefix)
                    || normalized.split('/').any(|segment| segment == "..")
                    || !normalized.ends_with(&extension)
                {
                    check.push(
                        under(&path, &keys.report),
                        ProblemKind::ReportOutside(report.to_owned()),
                    );
                } else if !report_exists(folder, &normalized) {
                    check.push(
                        under(&path, &keys.report),
                        ProblemKind::NoReport(report.to_owned()),
                    );
                }
            }
        }
        _ => check.push(under(&path, &keys.report), ProblemKind::ReportPaths),
    }
}

fn validate_author(check: &mut Check, value: &Json) {
    let keys = &format().author;
    let path = format().milestone.author.clone();
    if !check.keys(
        value,
        &path,
        &[&keys.role],
        &[&keys.agent, &keys.model, &keys.session],
        false,
    ) {
        return;
    }
    let Json::Object(author) = value else { return };
    if !one_of(author.get(&keys.role), &format().roles) {
        check.push(
            under(&path, &keys.role),
            ProblemKind::OneOf {
                words: format().roles.clone(),
                quoted: false,
            },
        );
    }
    for key in [&keys.agent, &keys.model, &keys.session] {
        if !matches!(author.value(key), Json::Null | Json::Str(_)) {
            check.push(under(&path, key), ProblemKind::StringOrNull);
        }
    }
}

fn validate_opens(check: &mut Check, value: &Json, directions: &[(String, Object)]) {
    let keys = &format().direction;
    let path = format().milestone.opens_direction.clone();
    if !check.keys(
        value,
        &path,
        &[&keys.id, &keys.title, &keys.reason],
        &[],
        false,
    ) {
        return;
    }
    let Json::Object(opens) = value else { return };
    check.text(opens, &keys.title, &path, false);
    check.text(opens, &keys.reason, &path, true);
    match opens.get(&keys.id) {
        id if !is_slug(id) => check.push(under(&path, &keys.id), ProblemKind::Slug),
        Some(Json::Str(id)) if directions.iter().any(|(known, _)| known == id) => {
            check.push(
                under(&path, &keys.id),
                ProblemKind::DirectionExists(id.clone()),
            );
        }
        _ => {}
    }
}

/// `valida_milestone`: the problems of `record`, none when it is valid.
fn validate_milestone(
    record: &Json,
    folder: &Path,
    milestones: &[Object],
    directions: &[(String, Object)],
    git: &dyn ProjectGit,
) -> Vec<Problem> {
    let keys = &format().milestone;
    let mut check = Check::new();
    let required = [
        &keys.kind,
        &keys.direction,
        &keys.parents,
        &keys.title,
        &keys.health,
        &keys.author,
        &keys.snapshot,
    ]
    .map(String::as_str);
    if !check.keys(
        record,
        "",
        &required,
        &[&keys.refs, &keys.opens_direction],
        true,
    ) {
        return check.problems;
    }
    let Json::Object(record) = record else {
        return check.problems;
    };
    let mut numbers = Check::new();
    numbers.numbers_and_urls(&Json::Object(record.clone()), "");
    let issues = format!("{}.{}[", keys.refs, format().refs.issue);
    check
        .problems
        .extend(numbers.problems.into_iter().filter(|problem| {
            !problem.path.starts_with(&issues) && !problem.path.starts_with(&keys.process)
        }));
    let format = format();
    let kinds = words(&format.kinds, &format.order.kinds);
    if record.contains_key(&keys.kind) && !one_of(record.get(&keys.kind), &kinds) {
        check.push(
            keys.kind.as_str(),
            ProblemKind::OneOf {
                words: kinds,
                quoted: false,
            },
        );
    }
    check.text(record, &keys.title, "", false);
    let health = words(&format.health, &format.order.health);
    if record.contains_key(&keys.health) && !one_of(record.get(&keys.health), &health) {
        check.push(
            keys.health.as_str(),
            ProblemKind::OneOf {
                words: health,
                quoted: true,
            },
        );
    }
    let known = ids(milestones);
    if let Some(parents) = record.get(&keys.parents) {
        match parents {
            Json::List(items) if items.iter().all(|item| item.as_str().is_some()) => {
                let given: Vec<&str> = items.iter().filter_map(Json::as_str).collect();
                for parent in &given {
                    if !known.contains(parent) {
                        check.push(
                            keys.parents.as_str(),
                            ProblemKind::NoParent((*parent).to_owned()),
                        );
                    }
                }
                let mut distinct = given.clone();
                distinct.sort_unstable();
                distinct.dedup();
                if distinct.len() != given.len() {
                    check.push(keys.parents.as_str(), ProblemKind::DuplicateIds);
                }
                if given.is_empty() && !milestones.is_empty() {
                    check.push(keys.parents.as_str(), ProblemKind::NoParents);
                }
            }
            _ => check.push(keys.parents.as_str(), ProblemKind::ParentIds),
        }
    }
    let opens = record.value(&keys.opens_direction);
    if !opens.is_null() {
        validate_opens(&mut check, opens, directions);
    }
    if let Some(direction) = record.get(&keys.direction) {
        match (direction, opens) {
            (Json::Str(_), Json::Object(opens)) => {
                if !opens
                    .get(&format.direction.id)
                    .is_some_and(|id| id.py_eq(direction))
                {
                    check.push(keys.direction.as_str(), ProblemKind::DirectionMismatch);
                }
            }
            (Json::Str(name), _) => {
                if *name != format.main_direction
                    && !directions.iter().any(|(known, _)| known == name)
                {
                    check.push(
                        keys.direction.as_str(),
                        ProblemKind::NoDirection(name.clone()),
                    );
                }
            }
            _ => check.push(keys.direction.as_str(), ProblemKind::NotAString),
        }
    }
    if let Some(refs) = record.get(&keys.refs) {
        validate_refs(&mut check, refs, folder, git);
    }
    if let Some(author) = record.get(&keys.author) {
        validate_author(&mut check, author);
    }
    if let Some(snapshot) = record.get(&keys.snapshot) {
        validate_snapshot(&mut check, snapshot);
    }
    check.problems
}

/// `valida_direzione`.
fn validate_direction(
    record: &Json,
    milestones: &[Object],
    directions: &[(String, Object)],
) -> Vec<Problem> {
    let keys = &format().direction;
    let mut check = Check::new();
    let required = [
        &keys.id,
        &keys.title,
        &keys.opened_by,
        &keys.status,
        &keys.reason,
    ]
    .map(String::as_str);
    if !check.keys(record, "", &required, &[], true) {
        return check.problems;
    }
    let Json::Object(record) = record else {
        return check.problems;
    };
    check.numbers_and_urls(&Json::Object(record.clone()), "");
    if record.contains_key(&keys.id) && !is_slug(record.get(&keys.id)) {
        check.push(keys.id.as_str(), ProblemKind::Slug);
    }
    check.text(record, &keys.title, "", false);
    check.text(record, &keys.reason, "", true);
    if let Some(opened_by) = record.get(&keys.opened_by)
        && !opened_by
            .as_str()
            .is_some_and(|id| ids(milestones).contains(&id))
    {
        check.push(keys.opened_by.as_str(), ProblemKind::NotAMilestone);
    }
    let format = format();
    if record.contains_key(&keys.status) {
        let statuses = words(&format.direction_status, &format.order.direction_status);
        let active = &format.direction_status["active"];
        if !one_of(record.get(&keys.status), &statuses) {
            check.push(
                keys.status.as_str(),
                ProblemKind::OneOf {
                    words: statuses,
                    quoted: false,
                },
            );
        } else if record.value(&keys.status).as_str() != Some(active.as_str())
            && record
                .value(&keys.reason)
                .as_str()
                .is_some_and(|reason| pystr::strip(reason).is_empty())
        {
            check.push(keys.reason.as_str(), ProblemKind::ReasonRequired);
        }
    }
    if let Some(Json::Str(id)) = record.get(&keys.id)
        && let Some((_, existing)) = directions.iter().find(|(known, _)| known == id)
    {
        for key in [&keys.title, &keys.opened_by] {
            if !record.value(key).py_eq(existing.value(key)) {
                check.push(key.as_str(), ProblemKind::Immutable);
            }
        }
    }
    check.problems
}

// ---------------------------------------------------------------- process

/// The number of a JSON value that Python orders with others, `True` as 1.
fn number(value: &Json) -> Option<f64> {
    match value {
        Json::Bool(value) => Some(f64::from(u8::from(*value))),
        Json::Int(value) => Some(*value as f64),
        Json::Float(value) => Some(*value),
        _ => None,
    }
}

/// `calcola_processo`: from the aggregates of the `tasks`, the highest round, the distinct kinds of check by name and the
/// sums of the defects, `null` where no task declares them.
pub(crate) fn process(tasks: &[i128], rows: &[(Place, Object)]) -> Result<Json, MoviolaError> {
    let keys = &format().aggregate;
    let mut by_task: Vec<(Json, &Place, &Object)> = Vec::new();
    for (place, row) in rows {
        let task = row
            .get(&keys.task)
            .ok_or_else(|| place.invalid(format!("`{}` is missing", keys.task)))?;
        if matches!(task, Json::List(_) | Json::Object(_)) {
            return Err(place.invalid(format!("`{}` is not a key", keys.task)));
        }
        match by_task.iter_mut().find(|(known, _, _)| known.py_eq(task)) {
            Some(entry) => {
                entry.1 = place;
                entry.2 = row;
            }
            None => by_task.push((task.clone(), place, row)),
        }
    }
    let chosen: Vec<(&Place, &Object)> = tasks
        .iter()
        .filter_map(|task| {
            by_task
                .iter()
                .find(|(known, _, _)| known.py_eq(&Json::Int(*task)))
                .map(|(_, place, row)| (*place, *row))
        })
        .collect();
    let mut round: Option<&Json> = None;
    for (place, row) in &chosen {
        let value = row.value(&keys.round);
        if value.is_null() {
            continue;
        }
        let this = number(value)
            .ok_or_else(|| place.invalid(format!("`{}` is not a number", keys.round)))?;
        if round.is_none_or(|best| number(best).is_some_and(|best| this > best)) {
            round = Some(value);
        }
    }
    let defects = &format().defects;
    let sum = |key: &str| -> Result<Json, MoviolaError> {
        let mut total: Option<Sum> = None;
        for (place, row) in &chosen {
            let declared = row.value(&keys.defects);
            let value = match declared {
                Json::Object(object) => object.value(key),
                other if !other.truthy() => &Json::Null,
                _ => return Err(place.invalid(format!("`{}` is not an object", keys.defects))),
            };
            if value.is_null() {
                continue;
            }
            let added = total.unwrap_or(Sum::Int(0)).add(value).ok_or_else(|| {
                place.invalid(format!("`{}.{key}` is not a number", keys.defects))
            })?;
            total = Some(added);
        }
        Ok(total.map_or(Json::Null, Sum::json))
    };
    let check_kind = &format().check.kind;
    let mut kinds: Vec<Json> = Vec::new();
    for (place, row) in &chosen {
        let checks = row.value(&keys.checks);
        let items: &[Json] = match checks {
            Json::List(items) => items,
            other if !other.truthy() => &[],
            _ => return Err(place.invalid(format!("`{}` is not a list", keys.checks))),
        };
        for item in items {
            let Json::Object(item) = item else {
                return Err(place.invalid(format!("`{}` holds what is not an object", keys.checks)));
            };
            let kind = item.value(check_kind);
            if kind.truthy() && !kinds.iter().any(|known| known.py_eq(kind)) {
                kinds.push(kind.clone());
            }
        }
    }
    if kinds.iter().all(|kind| kind.as_str().is_some()) {
        kinds.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
    } else if kinds.iter().all(|kind| number(kind).is_some()) {
        kinds.sort_by(|a, b| {
            number(a)
                .partial_cmp(&number(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    } else {
        return Err(MoviolaError::Invalid {
            place: format().aggregates.clone(),
            problem: format!("kinds of `{}` that do not sort", keys.checks),
        });
    }
    let process = &format().process;
    let mut found = Object::new();
    found.insert(defects.found.clone(), sum(&defects.found)?);
    found.insert(defects.closed.clone(), sum(&defects.closed)?);
    let mut out = Object::new();
    out.insert(process.round.clone(), round.cloned().unwrap_or(Json::Null));
    out.insert(process.checks.clone(), Json::List(kinds));
    out.insert(process.defects.clone(), Json::Object(found));
    Ok(Json::Object(out))
}

// ---------------------------------------------------------------- writing

fn jsonl<'a>(records: impl IntoIterator<Item = &'a Object>) -> String {
    records
        .into_iter()
        .map(|record| format!("{}\n", pyjson::dumps_object(record)))
        .collect()
}

/// The moviola's folder and `rest`, as messages name a file.
fn shown(rest: &[&str]) -> String {
    let mut segments: Vec<&str> = format().folder.iter().map(String::as_str).collect();
    segments.extend_from_slice(rest);
    segments.join("/")
}

fn write(path: &Path, rest: &[&str], text: &str) -> Result<(), MoviolaError> {
    write_atomic(path, text).map_err(|source| MoviolaError::Write {
        file: shown(rest),
        source,
    })
}

/// The moviola's folder made for writing, and its lock taken.
fn locked(folder: &Path) -> Result<(PathBuf, WriteLock), MoviolaError> {
    let dir = moviola_dir_for_writing(folder)?;
    let lock = WriteLock::take(&dir, &shown(&[]))?;
    Ok((dir, lock))
}

/// What `record milestone` needs besides the record: the instant of `--ts` as written, the clock, the id's random bits
/// and the project's git.
pub struct MilestoneRequest<'a> {
    pub project: &'a str,
    pub folder: &'a Path,
    pub record: &'a Json,
    pub ts: Option<&'a str>,
    pub now: DateTime<Utc>,
    pub random: u128,
    pub git: &'a dyn ProjectGit,
}

/// `registra_milestone`: checks the record, then writes its sidecar, the milestones with it, and the direction it opens.
pub fn record_milestone(request: &MilestoneRequest) -> Result<RecordedMilestone, RecordError> {
    let folder = request.folder;
    let at = match request.ts {
        Some(text) => parse_ts(text),
        None => None,
    };
    let problems = |milestones: &[Object], directions: &[(String, Object)]| {
        let mut problems =
            validate_milestone(request.record, folder, milestones, directions, request.git);
        if let Some(text) = request.ts
            && at.is_none()
        {
            problems.push(Problem {
                path: "--ts".to_owned(),
                kind: ProblemKind::NotAnInstant(text.to_owned()),
            });
        }
        problems
    };
    let found = problems(&milestones(folder)?, &directions(folder)?);
    if !found.is_empty() {
        return Err(RecordError::Invalid(found));
    }
    let (dir, _lock) = locked(folder)?;
    let (milestones, directions) = (milestones(folder)?, directions(folder)?);
    let found = problems(&milestones, &directions);
    if !found.is_empty() {
        return Err(RecordError::Invalid(found));
    }
    let Json::Object(record) = request.record else {
        unreachable!("a valid record is an object")
    };
    let format = format();
    let keys = &format.milestone;
    let at = at.unwrap_or(request.now);
    let id = new_id(at, request.random);
    let refs = record
        .value(&keys.refs)
        .as_object()
        .cloned()
        .unwrap_or_default();
    let list = |key: &str| {
        refs.value(key)
            .as_list()
            .map(<[Json]>::to_vec)
            .unwrap_or_default()
    };
    let mut issues: Vec<i128> = list(&format.refs.issue)
        .iter()
        .filter_map(|number| {
            if let Json::Int(n) = number {
                Some(*n)
            } else {
                None
            }
        })
        .collect();
    issues.sort_unstable();
    let commits: Vec<Json> = list(&format.refs.commit)
        .iter()
        .filter_map(Json::as_str)
        .map(|hash| {
            Json::Str(
                request
                    .git
                    .full_hash(folder, hash)
                    .filter(|full| !full.is_empty())
                    .unwrap_or_else(|| hash.to_owned()),
            )
        })
        .collect();
    let reports: Vec<Json> = list(&format.refs.report)
        .iter()
        .filter_map(Json::as_str)
        .map(|report| Json::Str(report.replace('\\', "/")))
        .collect();
    let mut rif = Object::new();
    rif.insert(
        format.refs.issue.clone(),
        Json::List(issues.iter().map(|n| Json::Int(*n)).collect()),
    );
    rif.insert(format.refs.commit.clone(), Json::List(commits));
    rif.insert(format.refs.report.clone(), Json::List(reports));
    let process = process(&issues, &records(folder, &format.aggregates)?)?;
    let ts = at.format(INSTANT).to_string();
    let snapshot = record
        .value(&keys.snapshot)
        .as_object()
        .cloned()
        .unwrap_or_default();
    let sk = &format.snapshot;
    let mut sidecar = Object::new();
    sidecar.insert(
        sk.schema.clone(),
        Json::Str(format.schemas.snapshot.clone()),
    );
    sidecar.insert(sk.id.clone(), Json::Str(id.clone()));
    sidecar.insert(sk.project.clone(), Json::Str(request.project.to_owned()));
    sidecar.insert(sk.ts.clone(), Json::Str(ts.clone()));
    for key in [
        &sk.changed,
        &sk.open_decisions,
        &sk.risks,
        &sk.direction,
        &sk.next,
    ] {
        sidecar.insert(key.clone(), snapshot.value(key).clone());
    }
    for key in [&sk.changed_claims, &sk.deviations, &sk.in_brief] {
        if let Some(value) = snapshot.get(key) {
            sidecar.insert(key.clone(), value.clone());
        }
    }
    sidecar.insert(sk.process.clone(), process.clone());
    let author = record
        .value(&keys.author)
        .as_object()
        .cloned()
        .unwrap_or_default();
    let ak = &format.author;
    let mut by = Object::new();
    for key in [&ak.role, &ak.agent, &ak.model, &ak.session] {
        by.insert(key.clone(), author.value(key).clone());
    }
    let sidecar_name = format!("{id}.{}", format.snapshot_extension);
    let mut milestone = Object::new();
    milestone.insert(
        keys.schema.clone(),
        Json::Str(format.schemas.milestone.clone()),
    );
    milestone.insert(keys.id.clone(), Json::Str(id.clone()));
    milestone.insert(keys.ts.clone(), Json::Str(ts.clone()));
    milestone.insert(keys.project.clone(), Json::Str(request.project.to_owned()));
    for key in [
        &keys.kind,
        &keys.direction,
        &keys.parents,
        &keys.title,
        &keys.health,
    ] {
        milestone.insert(key.clone(), record.value(key).clone());
    }
    milestone.insert(keys.refs.clone(), Json::Object(rif));
    milestone.insert(keys.process.clone(), process.clone());
    milestone.insert(keys.author.clone(), Json::Object(by));
    milestone.insert(
        keys.snapshot.clone(),
        Json::Str(format!("{}/{sidecar_name}", format.snapshots)),
    );
    let opens = record.value(&keys.opens_direction).as_object().cloned();
    let opened = match &opens {
        Some(opens) => {
            let dk = &format.direction;
            let mut direction = Object::new();
            direction.insert(
                dk.schema.clone(),
                Json::Str(format.schemas.direction.clone()),
            );
            direction.insert(dk.id.clone(), opens.value(&dk.id).clone());
            direction.insert(dk.title.clone(), opens.value(&dk.title).clone());
            direction.insert(dk.opened_by.clone(), Json::Str(id.clone()));
            direction.insert(
                dk.status.clone(),
                Json::Str(format.direction_status["active"].clone()),
            );
            direction.insert(dk.reason.clone(), opens.value(&dk.reason).clone());
            Some(direction)
        }
        None => None,
    };
    let sidecar_path = dir.join(&format.snapshots).join(&sidecar_name);
    write(
        &sidecar_path,
        &[&format.snapshots, &sidecar_name],
        &format!("{}\n", pyjson::dumps_indented(&Json::Object(sidecar))),
    )?;
    let file = dir.join(&format.milestones);
    write(
        &file,
        &[&format.milestones],
        &jsonl(milestones.iter().chain([&milestone])),
    )?;
    if let Some(direction) = &opened {
        let text = jsonl(
            directions
                .iter()
                .map(|(_, record)| record)
                .chain([direction]),
        );
        write(&dir.join(&format.directions), &[&format.directions], &text)?;
    }
    Ok(RecordedMilestone {
        id,
        ts,
        file,
        snapshot: sidecar_path,
        process,
        opened_direction: opens.and_then(|opens| {
            opens
                .value(&format.direction.id)
                .as_str()
                .map(str::to_owned)
        }),
    })
}

/// `registra_direzione`: makes a direction, or changes its status and reason.
pub fn record_direction(folder: &Path, record: &Json) -> Result<RecordedDirection, RecordError> {
    let found = validate_direction(record, &milestones(folder)?, &directions(folder)?);
    if !found.is_empty() {
        return Err(RecordError::Invalid(found));
    }
    let (dir, _lock) = locked(folder)?;
    let (milestones, directions) = (milestones(folder)?, directions(folder)?);
    let found = validate_direction(record, &milestones, &directions);
    if !found.is_empty() {
        return Err(RecordError::Invalid(found));
    }
    let Json::Object(record) = record else {
        unreachable!("a valid record is an object")
    };
    let format = format();
    let keys = &format.direction;
    let id = record
        .value(&keys.id)
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let mut new = Object::new();
    new.insert(
        keys.schema.clone(),
        Json::Str(format.schemas.direction.clone()),
    );
    for key in [
        &keys.id,
        &keys.title,
        &keys.opened_by,
        &keys.status,
        &keys.reason,
    ] {
        new.insert(key.clone(), record.value(key).clone());
    }
    let exists = directions.iter().any(|(known, _)| *known == id);
    let mut list: Vec<&Object> = directions
        .iter()
        .map(|(known, existing)| if *known == id { &new } else { existing })
        .collect();
    if !exists {
        list.push(&new);
    }
    let file = dir.join(&format.directions);
    write(&file, &[&format.directions], &jsonl(list))?;
    Ok(RecordedDirection {
        id,
        outcome: if exists {
            DirectionOutcome::Updated
        } else {
            DirectionOutcome::Created
        },
        file,
    })
}

/// Whether `parents` names `id`, as Python's `in` reads a list or a text.
fn names(parents: &Json, id: &str, place: &str) -> Result<bool, MoviolaError> {
    match parents {
        Json::List(items) => Ok(items.iter().any(|item| item.as_str() == Some(id))),
        Json::Str(text) => Ok(text.contains(id)),
        _ => Err(MoviolaError::Invalid {
            place: place.to_owned(),
            problem: format!("`{}` is not a list", format().milestone.parents),
        }),
    }
}

/// `annulla`: removes the milestone `id` and what it made; refused when it is the parent of another, or a direction it
/// opened is walked by another.
pub fn undo(project: &str, folder: &Path, id: &str) -> Result<Undone, RecordError> {
    let format = format();
    let not_found = || RecordError::NotFound {
        id: id.to_owned(),
        project: project.to_owned(),
    };
    let Some(dir) = moviola_dir(folder)? else {
        return Err(not_found());
    };
    let _lock = WriteLock::take(&dir, &shown(&[]))?;
    let (milestones, directions) = (milestones(folder)?, directions(folder)?);
    let keys = &format.milestone;
    let id_of = |milestone: &Object| {
        milestone
            .value(&keys.id)
            .as_str()
            .unwrap_or_default()
            .to_owned()
    };
    if !milestones.iter().any(|milestone| id_of(milestone) == id) {
        return Err(not_found());
    }
    let mut children = Vec::new();
    for milestone in &milestones {
        let parents = milestone
            .get(&keys.parents)
            .cloned()
            .unwrap_or(Json::List(Vec::new()));
        if names(&parents, id, &shown(&[&format.milestones]))? {
            children.push(id_of(milestone));
        }
    }
    if !children.is_empty() {
        return Err(RecordError::Parent {
            id: id.to_owned(),
            children,
        });
    }
    let dk = &format.direction;
    let mut opened = Vec::new();
    for (name, direction) in &directions {
        let place = shown(&[&format.directions]);
        let by = direction
            .get(&dk.opened_by)
            .ok_or_else(|| MoviolaError::Invalid {
                place,
                problem: format!("`{}` is missing", dk.opened_by),
            })?;
        if by.as_str() == Some(id) {
            opened.push((name.clone(), direction));
        }
    }
    for (name, _) in &opened {
        let users: Vec<String> = milestones
            .iter()
            .filter(|milestone| {
                id_of(milestone) != id
                    && milestone.value(&keys.direction).as_str() == Some(name.as_str())
            })
            .map(id_of)
            .collect();
        if !users.is_empty() {
            return Err(RecordError::DirectionInUse {
                direction: name.clone(),
                id: id.to_owned(),
                users,
            });
        }
    }
    let mut removed = Vec::new();
    let rest: Vec<&Object> = milestones
        .iter()
        .filter(|milestone| id_of(milestone) != id)
        .collect();
    let rest_directions: Vec<&Object> = directions
        .iter()
        .filter(|(_, direction)| direction.value(&dk.opened_by).as_str() != Some(id))
        .map(|(_, direction)| direction)
        .collect();
    for (name, list) in [
        (&format.milestones, rest),
        (&format.directions, rest_directions),
    ] {
        let path = dir.join(name);
        if !list.is_empty() {
            write(&path, &[name], &jsonl(list))?;
        } else if fs::symlink_metadata(&path).is_ok() {
            fs::remove_file(&path).map_err(|source| MoviolaError::Write {
                file: shown(&[name]),
                source,
            })?;
            removed.push(name.clone());
        }
    }
    let snapshots = dir.join(&format.snapshots);
    if let Ok(metadata) = fs::symlink_metadata(&snapshots) {
        if metadata.file_type().is_symlink() {
            return Err(MoviolaError::Link(shown(&[&format.snapshots])).into());
        }
        if metadata.is_dir() {
            // The generated pages of the prototype's `build`, which the product does not port, go with the sidecar.
            let wanted: Vec<String> = [format.snapshot_extension.as_str(), "html", "svg"]
                .iter()
                .map(|extension| format!("{id}.{extension}"))
                .collect();
            let listing = fs::read_dir(&snapshots).map_err(|source| MoviolaError::Read {
                file: shown(&[&format.snapshots]),
                source,
            })?;
            let present: Vec<(String, PathBuf)> = listing
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    entry
                        .file_name()
                        .into_string()
                        .ok()
                        .map(|name| (name, entry.path()))
                })
                .collect();
            for name in &wanted {
                if let Some((_, path)) = present.iter().find(|(found, path)| {
                    found == name && fs::symlink_metadata(path).is_ok_and(|m| !m.is_dir())
                }) {
                    fs::remove_file(path).map_err(|source| MoviolaError::Write {
                        file: shown(&[&format.snapshots, name]),
                        source,
                    })?;
                    removed.push(format!("{}/{name}", format.snapshots));
                }
            }
            let empty = fs::read_dir(&snapshots)
                .map(|mut entries| entries.next().is_none())
                .unwrap_or(false);
            if empty {
                match fs::remove_dir(&snapshots) {
                    Ok(()) => {}
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(source) => {
                        return Err(MoviolaError::Write {
                            file: shown(&[&format.snapshots]),
                            source,
                        }
                        .into());
                    }
                }
            }
        }
    }
    Ok(Undone {
        undone: id.to_owned(),
        removed,
        directions_removed: opened
            .iter()
            .map(|(name, _)| Json::Str(name.clone()))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_a_ulid_of_the_instant_and_the_random_bits() {
        let at = parse_ts("2026-10-19T18:00:00Z").unwrap();
        let id = new_id(at, 0);
        assert_eq!(id.len(), 26);
        assert!(id.ends_with("0000000000000000"), "{id}");
        assert_eq!(&new_id(at, 1)[25..], "1");
        assert_eq!(&new_id(at, (1u128 << 80) - 1)[10..], "ZZZZZZZZZZZZZZZZ");
        assert!(
            new_id(at, 0) < new_id(parse_ts("2026-10-19T18:00:01Z").unwrap(), 0),
            "ids sort by instant"
        );
        assert_ne!(random_bits(), random_bits());
    }

    #[test]
    fn a_slug_and_a_hash_end_where_python_s_dollar_does() {
        assert!(direction_slug().is_match("esplora-harness") && direction_slug().is_match("a\n"));
        assert!(
            !direction_slug().is_match("A")
                && !direction_slug().is_match("-a")
                && !direction_slug().is_match("a\n\n")
        );
        assert!(
            commit_hash().is_match("abcdef0")
                && commit_hash().is_match("abcdef0\n")
                && !commit_hash().is_match("ABCDEF0")
        );
    }
}
