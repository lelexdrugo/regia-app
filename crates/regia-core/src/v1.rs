//! Reader of the v1 formats, as the prototype leaves them on disk and in the tracker.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::due::DueRule;
use crate::model::{Maturity, Status, Task};
use crate::project_field::FieldIds;
use crate::tracker::RawIssue;

pub(crate) const VOCABULARY: &str = include_str!("../formats/tracker_v1.toml");

#[derive(Debug, thiserror::Error)]
pub enum V1Error {
    #[error("cannot read {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("invalid tracker config {path}: {source}")]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("no tracker config: looked in {0}")]
    Missing(String),
    #[error("tracker config has no option for status `{0}`")]
    MissingStatus(&'static str),
    #[error("issue #{number} has status option `{option}`, which the tracker config does not bind")]
    UnknownOption { number: u64, option: String },
    #[error("invalid local tracker config {path}: {problem}")]
    Local { path: PathBuf, problem: String },
    #[error("invalid tracker anchor {path}: {problem}")]
    InvalidAnchor { path: PathBuf, problem: String },
    #[error("{file} names the tracker {found}, but this app is anchored to {anchored} by {anchor}")]
    AnchorMismatch {
        file: PathBuf,
        anchor: PathBuf,
        found: Box<TrackerNames>,
        anchored: Box<TrackerNames>,
    },
    #[error(
        "{file} binds the statuses as {found}, but this app's anchor {anchor} binds them as {anchored}"
    )]
    StatusMismatch {
        file: PathBuf,
        anchor: PathBuf,
        found: Box<StatusNames>,
        anchored: Box<StatusNames>,
    },
}

/// The file of the tracker's anchor in the configuration folder.
pub const ANCHOR_FILE: &str = "anchor.toml";

/// The anchor of a configuration folder: the one place its path is built.
#[must_use]
pub fn anchor_file(config_dir: &Path) -> PathBuf {
    config_dir.join(ANCHOR_FILE)
}

/// The tracker this machine's app follows, kept in the app's configuration folder, outside the dossier (threat model
/// T08, V17): `init derive` writes it when it writes this machine's configuration, and [`TrackerConfigV1::load`] stops
/// on a `tracker.json` that names another repo or another Project, or binds the statuses otherwise. Not format v1: the
/// prototype has no anchor. The Project is anchored by its id too, since every read and write of the tracker goes by
/// the id and none by the number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "AnchorFile", into = "AnchorFile")]
pub struct TrackerAnchor {
    pub owner: String,
    pub repo: String,
    pub project_number: u64,
    pub project_id: String,
    /// `None` in an anchor written before the statuses were anchored (#685): they are checked from the next
    /// `init derive`, which writes them.
    pub statuses: Option<StatusAnchor>,
}

/// The statuses of an anchor, as `init derive` found them: the Project's status field and the option of each status,
/// by its name. They decide the dispatches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusAnchor {
    pub field_id: String,
    pub options: BTreeMap<String, String>,
}

/// The anchor as its file holds it: the keys of `tracker.json`, the two of the statuses together or not at all, last,
/// and no other.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnchorFile {
    owner: String,
    repo: String,
    project_number: u64,
    project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    status_field_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    status_options: Option<BTreeMap<String, String>>,
}

impl TryFrom<AnchorFile> for TrackerAnchor {
    type Error = String;

    fn try_from(file: AnchorFile) -> Result<Self, String> {
        let statuses = match (file.status_field_id, file.status_options) {
            (Some(field_id), Some(options)) => Some(StatusAnchor { field_id, options }),
            (None, None) => None,
            _ => return Err("status_field_id and status_options go together".to_owned()),
        };
        Ok(Self {
            owner: file.owner,
            repo: file.repo,
            project_number: file.project_number,
            project_id: file.project_id,
            statuses,
        })
    }
}

impl From<TrackerAnchor> for AnchorFile {
    fn from(anchor: TrackerAnchor) -> Self {
        let (status_field_id, status_options) = anchor
            .statuses
            .map(|statuses| (statuses.field_id, statuses.options))
            .unzip();
        Self {
            owner: anchor.owner,
            repo: anchor.repo,
            project_number: anchor.project_number,
            project_id: anchor.project_id,
            status_field_id,
            status_options,
        }
    }
}

/// How a tracker binds its statuses where an anchor and a `tracker.json` differ, as `name=id`: the status field first,
/// then the option of each status, in their order. A value that is missing reads `?`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusNames(pub Vec<(String, String)>);

impl std::fmt::Display for StatusNames {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let entries: Vec<String> = self
            .0
            .iter()
            .map(|(name, id)| format!("{name}={id}"))
            .collect();
        f.write_str(&entries.join(", "))
    }
}

/// What names a tracker, as an anchor holds it or a `tracker.json` says it: `owner/repo #number id`. A value that is
/// missing reads `?`, one that is not a string its JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackerNames {
    pub owner: String,
    pub repo: String,
    pub project_number: String,
    pub project_id: String,
}

impl std::fmt::Display for TrackerNames {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}/{} #{} {}",
            self.owner, self.repo, self.project_number, self.project_id
        )
    }
}

impl TrackerNames {
    fn of(config: &serde_json::Value) -> Self {
        let text = |key: &str| match config.get(key) {
            None | Some(serde_json::Value::Null) => "?".to_owned(),
            Some(serde_json::Value::String(text)) => text.clone(),
            Some(other) => other.to_string(),
        };
        Self {
            owner: text("owner"),
            repo: text("repo"),
            project_number: text("project_number"),
            project_id: text("project_id"),
        }
    }
}

impl TrackerAnchor {
    /// The file as it is written: TOML, as the other files of the configuration folder.
    #[must_use]
    pub fn file_text(&self) -> String {
        toml::to_string(self).expect("four plain values serialize")
    }

    /// The anchor at `path`: `None` when there is no file. A file that is there and does not read, or does not hold
    /// exactly the four values, is an error, never no anchor.
    pub fn read(path: &Path) -> Result<Option<Self>, V1Error> {
        let invalid = |problem: String| V1Error::InvalidAnchor {
            path: path.to_path_buf(),
            problem,
        };
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(invalid(error.to_string())),
        };
        toml::from_str(&text)
            .map(Some)
            .map_err(|error| invalid(error.message().to_owned()))
    }

    /// Whether `config`, a `tracker.json` as JSON, names this tracker: the same owner and repo, which GitHub compares
    /// without case, the same number as Python compares numbers (`7 == 7.0`), and the same id.
    fn names(&self, config: &serde_json::Value) -> bool {
        let text = |key: &str| config.get(key).and_then(serde_json::Value::as_str);
        text("owner").is_some_and(|owner| owner.eq_ignore_ascii_case(&self.owner))
            && text("repo").is_some_and(|repo| repo.eq_ignore_ascii_case(&self.repo))
            && config.get("project_number").is_some_and(|number| {
                crate::init::python_equal(number, &serde_json::Value::from(self.project_number))
            })
            && text("project_id") == Some(self.project_id.as_str())
    }

    fn tracker_names(&self) -> TrackerNames {
        TrackerNames {
            owner: self.owner.clone(),
            repo: self.repo.clone(),
            project_number: self.project_number.to_string(),
            project_id: self.project_id.clone(),
        }
    }

    /// Where `config`, a `tracker.json` as JSON, binds the statuses otherwise than this anchor: the status field, then
    /// the option of each status of the format, which is what [`TrackerBinding`] reads. An option beyond those binds no
    /// status and is not compared. `None` when they agree, or when the anchor has no statuses (#685).
    fn status_differences(&self, config: &serde_json::Value) -> Option<(StatusNames, StatusNames)> {
        let anchored = self.statuses.as_ref()?;
        let shown = |value: Option<&serde_json::Value>| match value {
            None | Some(serde_json::Value::Null) => "?".to_owned(),
            Some(serde_json::Value::String(text)) => text.clone(),
            Some(other) => other.to_string(),
        };
        let options = config.get("status_options");
        let mut pairs = vec![(
            "status_field_id".to_owned(),
            config.get("status_field_id"),
            Some(anchored.field_id.as_str()),
        )];
        pairs.extend(status_option_names().into_iter().map(|name| {
            let (in_file, held) = (
                options.and_then(|options| options.get(&name)),
                anchored.options.get(&name).map(String::as_str),
            );
            (name, in_file, held)
        }));
        let (found, held): (Vec<_>, Vec<_>) = pairs
            .into_iter()
            .filter(|(_, in_file, held)| in_file.and_then(serde_json::Value::as_str) != *held)
            .map(|(name, in_file, held)| {
                (
                    (name.clone(), shown(in_file)),
                    (name, held.unwrap_or("?").to_owned()),
                )
            })
            .unzip();
        (!found.is_empty()).then_some((StatusNames(found), StatusNames(held)))
    }
}

/// Stops on the `tracker.json` at `file`, read as `config`, when the anchor at `anchor` names another tracker, or binds
/// the statuses otherwise. No configuration folder, or no anchor in it, checks nothing; an anchor without statuses
/// checks the tracker only.
fn check_anchor(
    anchor: Option<&Path>,
    file: &Path,
    config: &serde_json::Value,
) -> Result<(), V1Error> {
    let Some(path) = anchor else { return Ok(()) };
    let Some(anchored) = TrackerAnchor::read(path)? else {
        return Ok(());
    };
    if !anchored.names(config) {
        return Err(V1Error::AnchorMismatch {
            file: file.to_path_buf(),
            anchor: path.to_path_buf(),
            found: Box::new(TrackerNames::of(config)),
            anchored: Box::new(anchored.tracker_names()),
        });
    }
    match anchored.status_differences(config) {
        Some((found, held)) => Err(V1Error::StatusMismatch {
            file: file.to_path_buf(),
            anchor: path.to_path_buf(),
            found: Box::new(found),
            anchored: Box::new(held),
        }),
        None => Ok(()),
    }
}

/// The keys a local `tracker.json` must have, as the prototype checks them (`CHIAVI_CONFIG`).
const LOCAL_KEYS: [&str; 7] = [
    "owner",
    "repo",
    "project_number",
    "project_id",
    "project_url",
    "status_field_id",
    "status_options",
];

#[derive(Debug, Deserialize)]
struct Vocabulary {
    labels: Labels,
    fields: Fields,
    body: Body,
    status_labels: BTreeMap<String, Status>,
    base_labels: Vec<BaseLabel>,
}

/// A label `setup` and `init` create on the tracker, with its color and description.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BaseLabel {
    /// The canonical id, in English: a label named so is this label on any tracker, as one with the v1 name is.
    pub id: String,
    /// The v1 name, the prototype's: the label of the owner's tracker.
    pub name: String,
    pub color: String,
    /// The v1 description, the prototype's.
    pub description: String,
}

/// The names a label of the format is recognized by: its v1 name and its id. It is written with the one the tracker
/// has ([`LabelNames::written`]).
#[derive(Debug, Clone)]
struct LabelNames {
    v1: String,
    id: String,
}

impl LabelNames {
    /// The label of `v1`'s name, with the id of the base label of that name.
    fn of(v1: String, base: &[BaseLabel]) -> Self {
        let id = base
            .iter()
            .find(|label| label.name == v1)
            .map(|label| label.id.clone());
        Self {
            id: id.unwrap_or_else(|| panic!("the format gives `{v1}` no id among its base labels")),
            v1,
        }
    }

    fn names(&self, label: &str) -> bool {
        label == self.v1 || label == self.id
    }

    /// The name a write gives the label on a tracker whose labels are named `present`: the id when the tracker has the
    /// id and not the v1 name, else the v1 name. With both, the v1 name wins; with neither, or with no names (a read
    /// that failed), the v1 name is written as before the read, and the tracker's refusal is the write's error.
    fn written(&self, present: Option<&BTreeSet<String>>) -> &str {
        match present {
            Some(names) if !names.contains(&self.v1) && names.contains(&self.id) => &self.id,
            _ => &self.v1,
        }
    }

    /// Whether the tracker has both names of the label.
    fn both_in(&self, present: Option<&BTreeSet<String>>) -> bool {
        present.is_some_and(|names| names.contains(&self.v1) && names.contains(&self.id))
    }
}

/// The names a reader recognizes the base label whose v1 name is `v1` by: that name, and the label's id. A name that is
/// no base label's is recognized by itself alone.
#[must_use]
pub fn label_names_of(v1: &str) -> Vec<String> {
    let id = base_labels()
        .into_iter()
        .find(|label| label.name == v1)
        .map(|label| label.id);
    std::iter::once(v1.to_owned()).chain(id).collect()
}

#[derive(Debug, Deserialize)]
struct Fields {
    project: String,
    project_field_id_key: String,
    project_options_key: String,
}

#[derive(Debug, Deserialize)]
struct Body {
    due_key: String,
    due_placeholder: String,
}

#[derive(Debug, Deserialize)]
struct Labels {
    project_prefix: String,
    objective: String,
    session: String,
    parked: String,
    maturity: MaturityLabels,
}

#[derive(Debug, Deserialize)]
struct MaturityLabels {
    draft: String,
    ready: String,
}

fn vocabulary() -> Vocabulary {
    toml::from_str(VOCABULARY).expect("the embedded v1 vocabulary is valid")
}

/// The labels `setup` and `init` create, in their order (T6 of the dossier's conformance study).
#[must_use]
pub fn base_labels() -> Vec<BaseLabel> {
    vocabulary().base_labels
}

/// The names of the options of the Project's status field, in the order of the statuses.
#[must_use]
pub fn status_option_names() -> Vec<String> {
    let by_name = vocabulary().status_labels;
    Status::ALL
        .into_iter()
        .filter_map(|status| {
            by_name
                .iter()
                .find(|(_, bound)| **bound == status)
                .map(|(name, _)| name.clone())
        })
        .collect()
}

/// The name of the option of `status` in the Project's status field: the status an issue carries in the prototype's
/// lists (`regia --json task list`), which the moviola reads.
#[must_use]
pub fn status_label(status: Status) -> Option<String> {
    vocabulary()
        .status_labels
        .into_iter()
        .find(|(_, bound)| *bound == status)
        .map(|(name, _)| name)
}

/// The name of the Project's field that mirrors the project label.
#[must_use]
pub fn project_field_name() -> String {
    vocabulary().fields.project
}

/// The prefix of a project's label, which the project's id follows.
#[must_use]
pub fn project_label_prefix() -> String {
    vocabulary().labels.project_prefix
}

/// The local `tracker.json` of a state folder, which wins over the dossier's: the one place its path is built.
#[must_use]
pub fn local_config_file(state_dir: &Path) -> PathBuf {
    state_dir.join("tracker.json")
}

/// The `tracker.json` of a dossier, which a state folder with none of its own reads.
fn shared_config_file(dossier: &Path) -> PathBuf {
    dossier.join("config").join("tracker.json")
}

/// The file [`TrackerConfigV1::load`] reads, by its rule: the state folder's when it is there, else the dossier's,
/// there or not. `None` with neither folder. The mirror of the project label writes the ids of its field back into it,
/// as the prototype writes the file it read.
#[must_use]
pub fn config_file(state_dir: Option<&Path>, dossier: Option<&Path>) -> Option<PathBuf> {
    state_dir
        .map(local_config_file)
        .filter(|path| path.is_file())
        .or_else(|| dossier.map(shared_config_file))
}

/// The keys of `tracker.json` that configure the field mirroring the project label: its id, and its options by
/// project.
#[must_use]
pub fn project_field_keys() -> (String, String) {
    let fields = vocabulary().fields;
    (fields.project_field_id_key, fields.project_options_key)
}

/// The project an issue's labels name, as a comment reads it (`_contesto_commento`): what follows the
/// project's prefix in the first label that has it; `None` without one, or with nothing after the prefix.
#[must_use]
pub fn project_of_labels(labels: &[String]) -> Option<String> {
    let prefix = vocabulary().labels.project_prefix;
    labels
        .iter()
        .find_map(|label| label.strip_prefix(prefix.as_str()))
        .filter(|project| !project.is_empty())
        .map(str::to_owned)
}

/// `tracker.json`, in the v1 format. Only the fields this slice reads.
#[derive(Debug, Clone, Deserialize)]
pub struct TrackerConfigV1 {
    pub owner: String,
    pub repo: String,
    pub project_id: String,
    pub status_field_id: String,
    pub status_options: BTreeMap<String, String>,
    /// The Project's page, for the moviola's link (§8 of its contract): `None` when it is missing or not a
    /// string, which the prototype passes on as it is and no other reader needs.
    #[serde(default, deserialize_with = "string_or_none")]
    pub project_url: Option<String>,
    /// The Project's field that mirrors the label is configured: its id and its options by project are there, as
    /// the prototype asks. Read from the file's JSON, by the vocabulary's keys.
    #[serde(skip)]
    pub project_field_configured: bool,
    /// The ids of that field as the file holds them, which its mirror writes with and writes back when they change.
    #[serde(skip)]
    pub project_field: FieldIds,
}

/// The prototype's test of the configured field: its id is a value that is not empty, false, zero or null, and its options are
/// an object.
fn project_field_configured(value: &serde_json::Value) -> bool {
    FieldIds::of(value).configured()
}

fn string_or_none<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    Ok(serde_json::Value::deserialize(deserializer)?
        .as_str()
        .map(str::to_owned))
}

impl TrackerConfigV1 {
    /// Same rule as the prototype (`config_tracker`): `tracker.json` in the state folder, otherwise
    /// `config/tracker.json` of the dossier. A local file is checked as the prototype checks it, every key
    /// there and an option for every status, and an invalid one is an error, never a fallback on the
    /// dossier's, which is the owner's tracker.
    ///
    /// The file read is then checked against the anchor of `config_dir`, the app's configuration folder, which the
    /// prototype does not have (T08, V17): one that names another repo or Project is an error, whichever of the two
    /// it is. With no folder, or no anchor in it, nothing changes.
    pub fn load(
        state_dir: Option<&Path>,
        dossier: Option<&Path>,
        config_dir: Option<&Path>,
    ) -> Result<Self, V1Error> {
        let anchor = config_dir.map(anchor_file);
        let local = state_dir.map(local_config_file);
        if let Some(path) = local.as_ref().filter(|path| path.is_file()) {
            let (config, value) = Self::read_local(path)?;
            check_anchor(anchor.as_deref(), path, &value)?;
            return Ok(config);
        }
        let shared = dossier.map(shared_config_file);
        if let Some(path) = shared.as_ref().filter(|path| path.is_file()) {
            let (config, value) = Self::read_with_value(path)?;
            check_anchor(anchor.as_deref(), path, &value)?;
            return Ok(config);
        }
        let tried: Vec<String> = [local, shared]
            .into_iter()
            .flatten()
            .map(|p| p.display().to_string())
            .collect();
        Err(V1Error::Missing(tried.join(", ")))
    }

    /// The configuration as the prototype's moviola takes it for its links (`config_tracker` of its `fonti.py`): a
    /// local file that does not read is an error, as in [`load`](Self::load), since no configuration would drop
    /// the URLs in silence and the dossier's would name another tracker; with no local file, a configuration of
    /// the dossier that is missing or does not read is none. The anchor is checked as `load` checks it, and a file
    /// that names another tracker, or an anchor that does not read, is an error whichever file was read: no links
    /// would hide it.
    pub fn load_for_links(
        state_dir: Option<&Path>,
        dossier: Option<&Path>,
        config_dir: Option<&Path>,
    ) -> Result<Option<Self>, V1Error> {
        match Self::load(state_dir, dossier, config_dir) {
            Ok(config) => Ok(Some(config)),
            Err(
                error @ (V1Error::AnchorMismatch { .. }
                | V1Error::StatusMismatch { .. }
                | V1Error::InvalidAnchor { .. }),
            ) => Err(error),
            Err(error) if state_dir.is_some_and(|dir| local_config_file(dir).is_file()) => {
                Err(error)
            }
            Err(_) => Ok(None),
        }
    }

    /// The local file, checked as the prototype checks it, and the JSON it holds.
    fn read_local(path: &Path) -> Result<(Self, serde_json::Value), V1Error> {
        let local = |problem: String| V1Error::Local {
            path: path.to_path_buf(),
            problem,
        };
        let text = std::fs::read_to_string(path).map_err(|source| V1Error::Read {
            path: path.to_path_buf(),
            source,
        })?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|source| V1Error::Parse {
                path: path.to_path_buf(),
                source,
            })?;
        let object = value
            .as_object()
            .ok_or_else(|| local("not a JSON object".to_owned()))?;
        let missing: Vec<&str> = LOCAL_KEYS
            .into_iter()
            .filter(|key| !object.contains_key(*key))
            .collect();
        if !missing.is_empty() {
            return Err(local(format!("missing the keys {}", missing.join(", "))));
        }
        let options = object["status_options"]
            .as_object()
            .ok_or_else(|| local("status_options is not an object".to_owned()))?;
        let without: Vec<String> = vocabulary()
            .status_labels
            .into_keys()
            .filter(|label| !options.contains_key(label))
            .collect();
        if !without.is_empty() {
            return Err(local(format!(
                "status_options without {}",
                without.join(", ")
            )));
        }
        let mut config: Self =
            serde_json::from_value(value.clone()).map_err(|source| V1Error::Parse {
                path: path.to_path_buf(),
                source,
            })?;
        config.project_field_configured = project_field_configured(&value);
        config.project_field = FieldIds::of(&value);
        Ok((config, value))
    }

    /// The file at `path`, with no anchor and no check of the keys: for the tests and the recorder. The commands read
    /// through [`load`](Self::load).
    pub fn read(path: &Path) -> Result<Self, V1Error> {
        Self::read_with_value(path).map(|(config, _)| config)
    }

    /// The file and the JSON it holds; the errors of the configuration are those of the file read as it.
    fn read_with_value(path: &Path) -> Result<(Self, serde_json::Value), V1Error> {
        let parse = |source| V1Error::Parse {
            path: path.to_path_buf(),
            source,
        };
        let text = std::fs::read_to_string(path).map_err(|source| V1Error::Read {
            path: path.to_path_buf(),
            source,
        })?;
        let mut config: Self = serde_json::from_str(&text).map_err(parse)?;
        let value: serde_json::Value = serde_json::from_str(&text).map_err(parse)?;
        config.project_field_configured = project_field_configured(&value);
        config.project_field = FieldIds::of(&value);
        Ok((config, value))
    }
}

/// Binds option ids to canonical statuses and gives labels their meaning. The labels of the objective, of the session,
/// of a parked item and of the two maturities are recognized by their v1 name or by their id (#452). A write gives them
/// the name the tracker has, from the names of the repo's labels (`*_on`); without those names, their v1 name.
#[derive(Debug, Clone)]
pub struct TrackerBinding {
    by_option: BTreeMap<String, Status>,
    /// The options' names, as a change of Status writes them.
    by_name: BTreeMap<String, Status>,
    project_prefix: String,
    objective: LabelNames,
    session: LabelNames,
    parked: LabelNames,
    draft: LabelNames,
    ready: LabelNames,
    project_field: String,
    due: DueRule,
}

impl TrackerBinding {
    pub fn new(config: &TrackerConfigV1) -> Result<Self, V1Error> {
        let vocabulary = vocabulary();
        let mut by_option = BTreeMap::new();
        for (label, status) in &vocabulary.status_labels {
            let option = config
                .status_options
                .get(label)
                .ok_or(V1Error::MissingStatus(status.id()))?;
            by_option.insert(option.clone(), *status);
        }
        let (labels, base) = (vocabulary.labels, vocabulary.base_labels);
        Ok(Self {
            by_option,
            by_name: vocabulary.status_labels,
            project_prefix: labels.project_prefix,
            objective: LabelNames::of(labels.objective, &base),
            session: LabelNames::of(labels.session, &base),
            parked: LabelNames::of(labels.parked, &base),
            draft: LabelNames::of(labels.maturity.draft, &base),
            ready: LabelNames::of(labels.maturity.ready, &base),
            project_field: vocabulary.fields.project,
            due: DueRule::new(&vocabulary.body.due_key, &vocabulary.body.due_placeholder),
        })
    }

    /// The tracker label that marks a task as needing a working session with the owner, by its v1 name or its id.
    pub fn is_session_label(&self, label: &str) -> bool {
        self.session.names(label)
    }

    /// The name of the Project field that mirrors the project label.
    pub fn project_field_name(&self) -> &str {
        &self.project_field
    }

    /// Whether `label` marks an Objective, by its v1 name or its id.
    pub fn is_objective_label(&self, label: &str) -> bool {
        self.objective.names(label)
    }

    /// The label of the issues of `project`.
    pub fn project_label(&self, project: &str) -> String {
        format!("{}{project}", self.project_prefix)
    }

    /// The label of an Objective, as it is written: its v1 name.
    pub fn objective_label(&self) -> &str {
        &self.objective.v1
    }

    /// The label of `maturity`, as it is written: its v1 name.
    pub fn maturity_label(&self, maturity: Maturity) -> &str {
        self.maturity_names(maturity).v1.as_str()
    }

    fn maturity_names(&self, maturity: Maturity) -> &LabelNames {
        match maturity {
            Maturity::Draft => &self.draft,
            Maturity::Ready => &self.ready,
        }
    }

    /// Whether `label` marks an item parked, out of the backlog, by its v1 name or its id.
    pub fn is_parked_label(&self, label: &str) -> bool {
        self.parked.names(label)
    }

    /// The label of an Objective as a write names it on a tracker whose labels are named `present`: the name the tracker
    /// has, its v1 name unless the tracker has only its id. `None`, names that did not read: the v1 name.
    pub fn objective_label_on(&self, present: Option<&BTreeSet<String>>) -> &str {
        self.objective.written(present)
    }

    /// The label of `maturity` as a write names it on a tracker whose labels are named `present`, by the rule of
    /// [`objective_label_on`](Self::objective_label_on).
    pub fn maturity_label_on(
        &self,
        maturity: Maturity,
        present: Option<&BTreeSet<String>>,
    ) -> &str {
        self.maturity_names(maturity).written(present)
    }

    /// The parked label as a step is told to write it on a tracker whose labels are named `present`, by the rule of
    /// [`objective_label_on`](Self::objective_label_on).
    pub fn parked_label_on(&self, present: Option<&BTreeSet<String>>) -> &str {
        self.parked.written(present)
    }

    /// The other maturity of `added`, as `task maturity` takes it off an issue on a tracker whose labels are named
    /// `present`: the name an issue there can carry, the one the tracker has. When the tracker has both names, the
    /// issue's own labels say which it carries: `carried` reads them, only then; an issue that carries neither, or
    /// whose labels do not read, has the v1 name taken off.
    pub fn maturity_taken_off(
        &self,
        added: Maturity,
        present: Option<&BTreeSet<String>>,
        carried: impl FnOnce() -> Option<Vec<String>>,
    ) -> &str {
        let other = self.maturity_names(added.other());
        if !other.both_in(present) {
            return other.written(present);
        }
        let carried = carried().unwrap_or_default();
        if !carried.contains(&other.v1) && carried.contains(&other.id) {
            &other.id
        } else {
            &other.v1
        }
    }

    /// The status an option stands for, by its name, as a change of Status names it; `None` for a name
    /// the format does not know.
    pub fn status_of_name(&self, name: &str) -> Option<Status> {
        self.by_name.get(name).copied()
    }

    /// The name of the option of `status`.
    pub fn status_name(&self, status: Status) -> Option<&str> {
        self.by_name
            .iter()
            .find(|(_, bound)| **bound == status)
            .map(|(name, _)| name.as_str())
    }

    /// The id of the option the config binds to `status`.
    pub fn option_id(&self, status: Status) -> Option<&str> {
        self.by_option
            .iter()
            .find(|(_, bound)| **bound == status)
            .map(|(option, _)| option.as_str())
    }

    /// The status of an option id of issue `number`; an option the config does not bind is an error.
    pub fn status(&self, number: u64, option: Option<&str>) -> Result<Option<Status>, V1Error> {
        option
            .map(|option| {
                self.by_option
                    .get(option)
                    .copied()
                    .ok_or_else(|| V1Error::UnknownOption {
                        number,
                        option: option.to_owned(),
                    })
            })
            .transpose()
    }

    pub fn resolve(&self, raw: RawIssue) -> Result<Task, V1Error> {
        let status = self.status(raw.number, raw.status_option_id.as_deref())?;
        let project = raw
            .labels
            .iter()
            .find_map(|label| label.strip_prefix(self.project_prefix.as_str()))
            .map(str::to_owned);
        let maturity = raw.labels.iter().find_map(|label| {
            if self.draft.names(label) {
                Some(Maturity::Draft)
            } else if self.ready.names(label) {
                Some(Maturity::Ready)
            } else {
                None
            }
        });
        let objective = raw.labels.iter().any(|label| self.objective.names(label));
        // The last value wins, as for the status.
        let project_field = raw
            .field_values
            .iter()
            .rev()
            .find(|(field, _)| *field == self.project_field)
            .map(|(_, option)| option.clone());
        Ok(Task {
            number: raw.number,
            title: raw.title,
            state: raw.state,
            state_reason: raw.state_reason,
            status,
            project,
            project_field,
            maturity,
            objective,
            labels: raw.labels,
            parent: raw.parent,
            sub_issues: raw.sub_issues,
            blocked_by: raw.blocked_by,
            blocked_by_total: raw.blocked_by_total,
            url: raw.url,
            updated_at: raw.updated_at,
            created_at: raw.created_at,
            closed_at: raw.closed_at,
            due: self.due.read(&raw.body),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::IssueState;

    fn config() -> TrackerConfigV1 {
        let vocabulary = vocabulary();
        let status_options = vocabulary
            .status_labels
            .iter()
            .map(|(label, status)| (label.clone(), format!("opt-{}", status.id())))
            .collect();
        TrackerConfigV1 {
            owner: "o".into(),
            repo: "r".into(),
            project_id: "p".into(),
            status_field_id: "f".into(),
            status_options,
            project_url: None,
            project_field_configured: false,
            project_field: FieldIds::default(),
        }
    }

    fn raw(option: Option<&str>) -> RawIssue {
        RawIssue {
            number: 1,
            title: "t".into(),
            state: IssueState::Open,
            state_reason: None,
            body: String::new(),
            url: "u".into(),
            updated_at: "d".into(),
            created_at: None,
            closed_at: None,
            labels: vec![],
            parent: None,
            sub_issues: vec![],
            blocked_by: vec![],
            blocked_by_total: 0,
            status_option_id: option.map(str::to_owned),
            field_values: vec![],
        }
    }

    /// The first label with the prefix names the project; one with nothing after the prefix names none.
    #[test]
    fn a_comment_reads_its_issue_s_project_from_the_labels() {
        let prefix = vocabulary().labels.project_prefix;
        let labels = |names: &[&str]| {
            names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        let (alpha, beta) = (format!("{prefix}alpha"), format!("{prefix}beta"));
        assert_eq!(
            project_of_labels(&labels(&["bug", alpha.as_str(), beta.as_str()])).as_deref(),
            Some("alpha")
        );
        assert_eq!(project_of_labels(&labels(&["bug"])), None);
        assert_eq!(project_of_labels(&labels(&[prefix.as_str()])), None);
        assert_eq!(project_of_labels(&[]), None);
    }

    #[test]
    fn the_project_field_is_read_by_its_name_and_the_last_value_wins() {
        let binding = TrackerBinding::new(&config()).unwrap();
        let name = binding.project_field_name().to_owned();
        let mut issue = raw(None);
        issue.field_values = vec![
            (name.clone(), "alpha".into()),
            ("Priority".into(), "High".into()),
            (name, "beta".into()),
        ];
        assert_eq!(
            binding.resolve(issue).unwrap().project_field.as_deref(),
            Some("beta")
        );
        let mut other = raw(None);
        other.field_values = vec![("Priority".into(), "High".into())];
        assert_eq!(binding.resolve(other).unwrap().project_field, None);
    }

    #[test]
    fn the_due_date_comes_from_the_spec_in_the_body() {
        let binding = TrackerBinding::new(&config()).unwrap();
        let vocabulary = vocabulary();
        let mut issue = raw(None);
        issue.body = format!("```yaml\n{}: 2026-11-05\n```\n", vocabulary.body.due_key);
        let expected =
            chrono::NaiveDate::from_ymd_opt(2026, 11, 5).map(crate::model::DueDate::Date);
        assert_eq!(binding.resolve(issue).unwrap().due, expected);
        let mut placeholder = raw(None);
        placeholder.body = format!(
            "```yaml\n{}: {}\n```\n",
            vocabulary.body.due_key, vocabulary.body.due_placeholder
        );
        assert_eq!(binding.resolve(placeholder).unwrap().due, None);
    }

    #[test]
    fn status_comes_from_the_option_id() {
        let binding = TrackerBinding::new(&config()).unwrap();
        let task = binding.resolve(raw(Some("opt-in_progress"))).unwrap();
        assert_eq!(task.status, Some(Status::InProgress));
    }

    /// T1 of the dossier's conformance study: the first label with the project's prefix wins, in the order
    /// the tracker gives the labels; the same holds for maturity.
    #[test]
    fn the_first_project_label_wins() {
        let binding = TrackerBinding::new(&config()).unwrap();
        let labels = vocabulary().labels;
        let mut issue = raw(None);
        issue.labels = vec![
            "other".to_owned(),
            format!("{}beta", labels.project_prefix),
            labels.maturity.ready.clone(),
            format!("{}alpha", labels.project_prefix),
            labels.maturity.draft.clone(),
        ];
        let task = binding.resolve(issue).unwrap();
        assert_eq!(
            (task.project.as_deref(), task.maturity),
            (Some("beta"), Some(Maturity::Ready))
        );
    }

    #[test]
    fn an_unknown_option_is_an_error_not_a_silent_guess() {
        let binding = TrackerBinding::new(&config()).unwrap();
        assert!(matches!(
            binding.resolve(raw(Some("opt-x"))),
            Err(V1Error::UnknownOption { .. })
        ));
    }

    #[test]
    fn a_config_without_an_option_is_rejected() {
        let mut config = config();
        config.status_options.pop_first();
        assert!(matches!(
            TrackerBinding::new(&config),
            Err(V1Error::MissingStatus(_))
        ));
    }

    /// The labels `setup` and `init` create are those the rest of the format reads, in the prototype's order: the
    /// objective, the two maturities, the parked one, the session.
    #[test]
    fn the_base_labels_are_the_labels_of_the_format() {
        let labels = vocabulary().labels;
        let names: Vec<String> = base_labels().into_iter().map(|label| label.name).collect();
        assert_eq!(names.len(), 5);
        assert_eq!(
            [&names[0], &names[1], &names[2], &names[3], &names[4]],
            [
                &labels.objective,
                &labels.maturity.draft,
                &labels.maturity.ready,
                &labels.parked,
                &labels.session
            ]
        );
        assert!(
            base_labels().iter().all(|label| label.color.len() == 6
                && label.color.chars().all(|c| c.is_ascii_hexdigit()))
        );
        let ids: Vec<String> = base_labels().into_iter().map(|label| label.id).collect();
        assert_eq!(
            ids,
            [
                "type:objective",
                "maturity:draft",
                "maturity:ready",
                "parked",
                "session"
            ],
            "the canonical ids, in English"
        );
        assert!(
            ids.iter().all(|id| !names.contains(id)),
            "no id is a v1 name: {ids:?}"
        );
    }

    /// #452: a label is recognized by its id as by its v1 name, the owner's tracker's, and the two read the same; a
    /// label is written with its v1 name.
    #[test]
    fn a_label_is_recognized_by_its_id_and_by_its_v1_name() {
        let binding = TrackerBinding::new(&config()).unwrap();
        let base = base_labels();
        let (objective, draft, ready, session) = (&base[0], &base[1], &base[2], &base[4]);
        let picks: [fn(&BaseLabel) -> String; 2] =
            [|label| label.name.clone(), |label| label.id.clone()];
        for pick in picks {
            for (maturity, label) in [(Maturity::Draft, draft), (Maturity::Ready, ready)] {
                let mut issue = raw(None);
                issue.labels = vec![binding.project_label("alpha"), pick(label), pick(objective)];
                let task = binding.resolve(issue).unwrap();
                assert_eq!(
                    (task.project.as_deref(), task.maturity, task.objective),
                    (Some("alpha"), Some(maturity), true),
                    "{}",
                    pick(label)
                );
            }
            assert!(binding.is_session_label(&pick(session)));
        }
        let mut issue = raw(None);
        issue.labels = [
            "maturity",
            "ready",
            "type:",
            "objective",
            "Session",
            "sessions",
        ]
        .map(str::to_owned)
        .to_vec();
        let task = binding.resolve(issue).unwrap();
        assert_eq!(
            (task.maturity, task.objective),
            (None, false),
            "only the whole id or the whole v1 name"
        );
        assert!(!binding.is_session_label("Session") && !binding.is_session_label(""));
        assert_eq!(
            [
                binding.objective_label(),
                binding.maturity_label(Maturity::Draft),
                binding.maturity_label(Maturity::Ready)
            ],
            [
                objective.name.as_str(),
                draft.name.as_str(),
                ready.name.as_str()
            ],
            "written with the v1 names"
        );
    }

    /// A folder of its own under `target/`, beside the test's executable.
    /// A write gives a base label the name the tracker has: the id only when the tracker has the id and not the v1
    /// name; the v1 name when it has both, neither, or when its names did not read. The parked label is recognized by
    /// both names, as the others.
    #[test]
    fn a_label_is_written_with_the_name_the_tracker_has() {
        let binding = TrackerBinding::new(&config()).unwrap();
        let base = base_labels();
        let (objective, draft, ready, parked) = (&base[0], &base[1], &base[2], &base[3]);
        let set = |names: &[&String]| -> BTreeSet<String> {
            names.iter().map(|name| (*name).clone()).collect()
        };
        let v1 = set(&[&objective.name, &draft.name, &ready.name, &parked.name]);
        let ids = set(&[&objective.id, &draft.id, &ready.id, &parked.id]);
        let both: BTreeSet<String> = v1.union(&ids).cloned().collect();
        let other = set(&[&"bug".to_owned()]);
        for (present, expected) in [
            (
                Some(&ids),
                [&objective.id, &draft.id, &ready.id, &parked.id],
            ),
            (
                Some(&v1),
                [&objective.name, &draft.name, &ready.name, &parked.name],
            ),
            (
                Some(&both),
                [&objective.name, &draft.name, &ready.name, &parked.name],
            ),
            (
                Some(&other),
                [&objective.name, &draft.name, &ready.name, &parked.name],
            ),
            (
                None,
                [&objective.name, &draft.name, &ready.name, &parked.name],
            ),
        ] {
            assert_eq!(
                [
                    binding.objective_label_on(present),
                    binding.maturity_label_on(Maturity::Draft, present),
                    binding.maturity_label_on(Maturity::Ready, present),
                    binding.parked_label_on(present),
                ],
                expected.map(String::as_str),
                "{present:?}"
            );
        }
        assert!(binding.is_parked_label(&parked.name) && binding.is_parked_label(&parked.id));
        assert!(!binding.is_parked_label("Parked") && !binding.is_parked_label(""));
        assert_eq!(
            label_names_of(&parked.name),
            [parked.name.clone(), parked.id.clone()]
        );
        assert_eq!(label_names_of("bug"), ["bug"]);
    }

    /// `task maturity` takes the other maturity off by the name the tracker has; with both names on the tracker, by the
    /// one the issue carries, whose labels are read only then.
    #[test]
    fn the_other_maturity_is_taken_off_by_the_name_the_issue_can_carry() {
        let binding = TrackerBinding::new(&config()).unwrap();
        let base = base_labels();
        let draft = &base[1];
        let unread = || -> Option<Vec<String>> { panic!("the issue's labels are not read") };
        let set = |names: &[&str]| -> BTreeSet<String> {
            names.iter().map(|name| (*name).to_owned()).collect()
        };
        let english = set(&[&draft.id]);
        let prototype = set(&[&draft.name]);
        assert_eq!(
            binding.maturity_taken_off(Maturity::Ready, Some(&english), unread),
            draft.id
        );
        assert_eq!(
            binding.maturity_taken_off(Maturity::Ready, Some(&prototype), unread),
            draft.name
        );
        assert_eq!(
            binding.maturity_taken_off(Maturity::Ready, None, unread),
            draft.name
        );
        let both = set(&[&draft.name, &draft.id]);
        let carried = |labels: &[&str]| {
            let labels: Vec<String> = labels.iter().map(|label| (*label).to_owned()).collect();
            move || Some(labels)
        };
        assert_eq!(
            binding.maturity_taken_off(Maturity::Ready, Some(&both), carried(&[&draft.id])),
            draft.id
        );
        assert_eq!(
            binding.maturity_taken_off(Maturity::Ready, Some(&both), carried(&[&draft.name])),
            draft.name
        );
        assert_eq!(
            binding.maturity_taken_off(Maturity::Ready, Some(&both), carried(&[])),
            draft.name
        );
        assert_eq!(
            binding.maturity_taken_off(Maturity::Ready, Some(&both), || None),
            draft.name
        );
    }

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("v1-anchor-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    /// A valid local `tracker.json` in `state`, naming `Acme/tasks`, Project #7 `PVT_7`.
    fn write_local(state: &Path) {
        let options: serde_json::Map<String, serde_json::Value> = vocabulary()
            .status_labels
            .into_keys()
            .map(|label| {
                (
                    label.clone(),
                    serde_json::Value::String(format!("opt-{label}")),
                )
            })
            .collect();
        let file = serde_json::json!({"owner": "Acme", "repo": "tasks", "project_number": 7, "project_id": "PVT_7", "project_url": "u",
                                      "status_field_id": "f", "status_options": options});
        std::fs::create_dir_all(state).unwrap();
        std::fs::write(local_config_file(state), file.to_string()).unwrap();
    }

    fn anchored_to(
        owner: &str,
        repo: &str,
        project_number: u64,
        project_id: &str,
    ) -> TrackerAnchor {
        TrackerAnchor {
            owner: owner.into(),
            repo: repo.into(),
            project_number,
            project_id: project_id.into(),
            statuses: None,
        }
    }

    /// The statuses of [`write_local`]'s file: the field `f`, and `opt-<name>` for each status.
    fn local_statuses() -> StatusAnchor {
        StatusAnchor {
            field_id: "f".into(),
            options: status_option_names()
                .into_iter()
                .map(|name| (name.clone(), format!("opt-{name}")))
                .collect(),
        }
    }

    fn with_statuses(statuses: StatusAnchor) -> TrackerAnchor {
        TrackerAnchor {
            statuses: Some(statuses),
            ..anchored_to("acme", "tasks", 7, "PVT_7")
        }
    }

    /// #685, #456/V16 (T08): an anchor with the statuses stops a `tracker.json` with another status field, another
    /// option for a status, or no option where the anchor has one, and shows only what differs; an option beyond the
    /// format's binds no status, on either side, and is not compared. An anchor written before, without statuses,
    /// checks the tracker only, until the next `init derive` writes them. For the links too.
    #[test]
    fn the_anchor_stops_a_tracker_json_that_binds_the_statuses_otherwise() {
        let root = scratch("statuses");
        let (state, config) = (root.join("state"), root.join("config"));
        write_local(&state);
        let load = || TrackerConfigV1::load(Some(&state), None, Some(&config));
        let names = status_option_names();
        write_anchor(&config, &with_statuses(local_statuses()));
        assert!(load().is_ok(), "the same statuses");
        let mut beyond = local_statuses();
        beyond.options.insert("Parked".into(), "opt-parked".into());
        write_anchor(&config, &with_statuses(beyond));
        assert!(
            load().is_ok(),
            "an option beyond the format's is not compared"
        );
        let mut field = local_statuses();
        field.field_id = "g".into();
        let mut option = local_statuses();
        option.options.insert(names[2].clone(), "opt-other".into());
        let mut without = local_statuses();
        without.options.remove(&names[4]);
        let pair = |name: &str, id: &str| vec![(name.to_owned(), id.to_owned())];
        let cases = [
            (
                "field",
                field,
                pair("status_field_id", "f"),
                pair("status_field_id", "g"),
            ),
            (
                "option",
                option,
                pair(&names[2], &format!("opt-{}", names[2])),
                pair(&names[2], "opt-other"),
            ),
            (
                "without",
                without,
                pair(&names[4], &format!("opt-{}", names[4])),
                pair(&names[4], "?"),
            ),
        ];
        for (what, statuses, in_file, held) in cases {
            write_anchor(&config, &with_statuses(statuses));
            match load() {
                Err(V1Error::StatusMismatch {
                    file,
                    anchor,
                    found,
                    anchored,
                }) => {
                    assert_eq!(
                        (file, anchor),
                        (local_config_file(&state), anchor_file(&config)),
                        "{what}"
                    );
                    assert_eq!(
                        (found.0.clone(), anchored.0.clone()),
                        (in_file, held),
                        "{what}"
                    );
                }
                result => panic!("{what}: {result:?}"),
            }
        }
        let mut file: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(local_config_file(&state)).unwrap())
                .unwrap();
        file["status_field_id"] = "g".into();
        file["status_options"]["Parked"] = "opt-parked".into();
        std::fs::write(local_config_file(&state), file.to_string()).unwrap();
        write_anchor(&config, &anchored_to("acme", "tasks", 7, "PVT_7"));
        assert!(
            load().is_ok(),
            "an anchor without statuses checks the tracker only"
        );
        write_anchor(&config, &with_statuses(local_statuses()));
        assert!(
            matches!(load(), Err(V1Error::StatusMismatch { ref found, .. }) if found.to_string() == "status_field_id=g"),
            "{:?}",
            load()
        );
        assert!(matches!(
            TrackerConfigV1::load_for_links(Some(&state), None, Some(&config)),
            Err(V1Error::StatusMismatch { .. })
        ));
        std::fs::remove_dir_all(&root).unwrap();
    }

    fn write_anchor(config: &Path, anchor: &TrackerAnchor) {
        std::fs::create_dir_all(config).unwrap();
        std::fs::write(anchor_file(config), anchor.file_text()).unwrap();
    }

    /// T08, V17: with an anchor, the same tracker loads, owner and repo in any case; another owner, repo, number or id
    /// is an error that names both files and shows both trackers. Without an anchor, or without a configuration
    /// folder, the file loads as before.
    #[test]
    fn the_anchor_stops_a_tracker_json_that_names_another_tracker() {
        let root = scratch("cases");
        let (state, config) = (root.join("state"), root.join("config"));
        write_local(&state);
        let load = || TrackerConfigV1::load(Some(&state), None, Some(&config));
        assert_eq!(load().unwrap().project_id, "PVT_7", "no anchor: as before");
        write_anchor(&config, &anchored_to("acme", "Tasks", 7, "PVT_7"));
        assert_eq!(load().unwrap().project_id, "PVT_7", "the same tracker");
        assert_eq!(
            TrackerConfigV1::load(Some(&state), None, None)
                .unwrap()
                .project_id,
            "PVT_7",
            "no folder: as before"
        );
        let others = [
            ("owner", anchored_to("other", "tasks", 7, "PVT_7")),
            ("repo", anchored_to("acme", "other", 7, "PVT_7")),
            ("number", anchored_to("acme", "tasks", 8, "PVT_7")),
            ("id", anchored_to("acme", "tasks", 7, "PVT_8")),
        ];
        for (what, other) in others {
            write_anchor(&config, &other);
            match load() {
                Err(V1Error::AnchorMismatch {
                    file,
                    anchor,
                    found,
                    anchored,
                }) => {
                    assert_eq!(
                        (file, anchor),
                        (local_config_file(&state), anchor_file(&config)),
                        "{what}"
                    );
                    assert_eq!(
                        (found.to_string(), *anchored),
                        ("Acme/tasks #7 PVT_7".to_owned(), other.tracker_names()),
                        "{what}"
                    );
                }
                result => panic!("another {what} loads: {result:?}"),
            }
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The dossier's file is checked too, its number compared as Python compares it, and a number it does not have is
    /// another tracker; for the links too, where a file that does not read is no links but another tracker is an
    /// error. An anchor that does not read, or holds a key more or less, is an error, never no anchor.
    #[test]
    fn the_dossier_s_file_is_anchored_too_and_a_broken_anchor_is_an_error() {
        let root = scratch("dossier");
        let (dossier, config) = (root.join("dossier"), root.join("config"));
        let shared = dossier.join("config").join("tracker.json");
        std::fs::create_dir_all(shared.parent().unwrap()).unwrap();
        let mut file = serde_json::json!({"owner": "acme", "repo": "tasks", "project_number": 7.0, "project_id": "PVT_7", "status_field_id": "f", "status_options": {}});
        std::fs::write(&shared, file.to_string()).unwrap();
        let load = || TrackerConfigV1::load(None, Some(&dossier), Some(&config));
        let links = || TrackerConfigV1::load_for_links(None, Some(&dossier), Some(&config));
        write_anchor(&config, &anchored_to("acme", "tasks", 7, "PVT_7"));
        assert!(load().is_ok() && links().unwrap().is_some());
        file.as_object_mut().unwrap().remove("project_number");
        std::fs::write(&shared, file.to_string()).unwrap();
        assert!(
            matches!(load(), Err(V1Error::AnchorMismatch { ref found, .. }) if found.project_number == "?")
        );
        assert!(
            matches!(links(), Err(V1Error::AnchorMismatch { .. })),
            "another tracker is not just no links"
        );
        let anchor = anchored_to("acme", "tasks", 7, "PVT_7");
        assert_eq!(
            toml::from_str::<TrackerAnchor>(&anchor.file_text()).unwrap(),
            anchor
        );
        let full = with_statuses(local_statuses());
        assert_eq!(
            toml::from_str::<TrackerAnchor>(&full.file_text()).unwrap(),
            full,
            "{}",
            full.file_text()
        );
        let more = format!("{}more = 1\n", anchor.file_text());
        let field_alone = format!("{}status_field_id = \"f\"\n", anchor.file_text());
        let options_alone = format!("{}[status_options]\nParked = \"opt\"\n", anchor.file_text());
        let broken = [
            "owner = ",
            "owner = \"acme\"\n",
            "owner = \"acme\"\nrepo = \"tasks\"\nproject_number = -7\nproject_id = \"PVT_7\"\n",
        ];
        for text in
            broken
                .into_iter()
                .chain([more.as_str(), field_alone.as_str(), options_alone.as_str()])
        {
            std::fs::write(anchor_file(&config), text).unwrap();
            assert!(
                matches!(load(), Err(V1Error::InvalidAnchor { .. })),
                "{text}"
            );
            assert!(
                matches!(links(), Err(V1Error::InvalidAnchor { .. })),
                "{text}"
            );
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The options of the status field, in the order of the statuses, each bound to its status.
    #[test]
    fn the_status_options_follow_the_order_of_the_statuses() {
        let names = status_option_names();
        let binding = TrackerBinding::new(&config()).unwrap();
        let statuses: Vec<Status> = names
            .iter()
            .map(|name| binding.status_of_name(name).unwrap())
            .collect();
        assert_eq!(statuses, Status::ALL);
    }

    /// #454: the file the mirror of the project label writes its ids back into is the one the loader reads, the state
    /// folder's when it is there, else the dossier's, there or not, and none with neither folder; the loader gives the
    /// field's ids of that file.
    #[test]
    fn the_file_written_back_is_the_one_the_loader_reads() {
        let root = scratch("config-file");
        let (state, dossier) = (root.join("state"), root.join("dossier"));
        std::fs::create_dir_all(&state).unwrap();
        assert_eq!(
            config_file(Some(&state), Some(&dossier)),
            Some(dossier.join("config").join("tracker.json"))
        );
        assert_eq!(config_file(Some(&state), None), None);
        assert_eq!(config_file(None, None), None);
        write_local(&state);
        assert_eq!(
            config_file(Some(&state), Some(&dossier)),
            Some(local_config_file(&state))
        );
        let loaded = TrackerConfigV1::load(Some(&state), Some(&dossier), None).unwrap();
        assert!(!loaded.project_field.configured(), "no field yet");
        let file = local_config_file(&state);
        let mut value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let (id_key, options_key) = project_field_keys();
        value[id_key.as_str()] = serde_json::json!("FIELD_P");
        value[options_key.as_str()] = serde_json::json!({"alpha": "opt-alpha"});
        std::fs::write(&file, value.to_string()).unwrap();
        let loaded = TrackerConfigV1::load(Some(&state), Some(&dossier), None).unwrap();
        assert!(loaded.project_field.configured());
        assert_eq!(
            loaded.project_field.option("alpha").as_deref(),
            Some("opt-alpha")
        );
        assert_eq!(loaded.project_field.option("beta"), None);
    }
}
