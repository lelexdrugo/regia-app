//! The Project's field that mirrors the project label (ADR 0021 of the dossier), as the prototype writes it: the label
//! `<prefix><id>` is the source, and the single-select field with an option per project is its mirror, for the views
//! of the Project, which group and slice by fields and not by labels. The ids of the field and of its options are in
//! the tracker's configuration, by the vocabulary's keys, as the status's are; they are written back into the file the
//! configuration was read from when the tracker has others.
//!
//! - [`Mirror::write_issue`]: the value of one issue, which `task new`, `task move` and `project new` write after their
//!   own work. Its error is for a warning: the mirror never stops the command that calls it.
//! - [`Mirror::add_option`]: the option of a new project, added to the field, or the field created with it when the
//!   Project has none (a single-select field needs one option, so the field is born with the first project).
//! - [`Mirror::fill`]: the field of every issue of the Project, closed ones included, brought to its label, the items
//!   already right left alone; a dry run writes nothing, not even the options.
//!
//! A value is written with the option's id the configuration holds. When the tracker refuses it, or the configuration
//! has no id for the project, the field is read again and its ids written back, and the value is written once more if
//! the id changed. The tracker rewrites the whole list of options at each change, so the options it has are sent
//! again with their id, color and description, and keep them.
//!
//! The errors are data, [`FieldError`]: the CLI words them. A configuration is written only if it still has the keys
//! the prototype requires, through the port [`ConfigFile`], which replaces the file at once.

use std::collections::BTreeSet;
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use serde_json::{Map, Value};

use crate::init::{FieldNode, FieldOption, OptionInput, other_option_color, project_field_colors};
use crate::moviola::pyjson::{self, Json, Object};
use crate::tracker::{ProjectItem, Tracker, TrackerError};
use crate::v1::{TrackerBinding, project_field_keys};

/// The pause between two writes of a fill when the command names none, as the prototype's: the tracker's secondary
/// limit stops bursts of writes.
pub const DEFAULT_PAUSE: Duration = Duration::from_millis(400);

/// The attempts of one write of a fill: a refusal for a limit of the tracker is waited out, longer each time.
const ATTEMPTS: u64 = 4;

/// What one attempt waits after a refusal for a limit, times its rank: the first waits this, the second twice.
const LIMIT_WAIT: Duration = Duration::from_secs(30);

/// The keys a local `tracker.json` must have, as the prototype checks them before it writes one (`CHIAVI_CONFIG`).
const REQUIRED_KEYS: [&str; 7] = [
    "owner",
    "repo",
    "project_number",
    "project_id",
    "project_url",
    "status_field_id",
    "status_options",
];

/// The words of the tracker's refusals for a limit, which a fill waits out, as the prototype reads them.
fn limit_words() -> &'static Regex {
    static WORDS: OnceLock<Regex> = OnceLock::new();
    WORDS.get_or_init(|| {
        Regex::new("(?i)rate limit|secondary|abuse|retry").expect("a valid pattern")
    })
}

/// The ids of the field as the configuration holds them: each value as the file has it, `None` when its key is
/// missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldIds {
    id: Option<Value>,
    options: Option<Value>,
}

impl FieldIds {
    /// The ids of the configuration `config`, read as JSON, by the vocabulary's keys.
    #[must_use]
    pub fn of(config: &Value) -> FieldIds {
        let (id_key, options_key) = project_field_keys();
        FieldIds {
            id: config.get(&id_key).cloned(),
            options: config.get(&options_key).cloned(),
        }
    }

    /// The prototype's test of the configured field: its id is a value that is not empty, false, zero or null, and its
    /// options are an object.
    #[must_use]
    pub fn configured(&self) -> bool {
        let id = match &self.id {
            None | Some(Value::Null) => false,
            Some(Value::Bool(flag)) => *flag,
            Some(Value::Number(number)) => number.as_f64() != Some(0.0),
            Some(Value::String(text)) => !text.is_empty(),
            Some(Value::Array(items)) => !items.is_empty(),
            Some(Value::Object(fields)) => !fields.is_empty(),
        };
        id && self.options.as_ref().is_some_and(Value::is_object)
    }

    /// The id of the project's option; `None` when the configuration has none, or not as text.
    #[must_use]
    pub fn option(&self, project: &str) -> Option<String> {
        self.options
            .as_ref()?
            .as_object()?
            .get(project)?
            .as_str()
            .map(str::to_owned)
    }

    /// The field's id, as a write sends it: the text, or the value as JSON when it is not text.
    #[must_use]
    pub fn field_id(&self) -> String {
        match &self.id {
            Some(Value::String(text)) => text.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        }
    }

    /// Whether the configuration holds these ids already: the same id, and the same options whatever their order,
    /// as Python compares two `dict`s.
    fn same_as(&self, id: &str, options: &[(String, String)]) -> bool {
        self.id.as_ref() == Some(&Value::String(id.to_owned()))
            && self.options.as_ref() == Some(&Value::Object(options_map(options)))
    }

    fn set(&mut self, id: &str, options: &[(String, String)]) {
        self.id = Some(Value::String(id.to_owned()));
        self.options = Some(Value::Object(options_map(options)));
    }
}

fn options_map(options: &[(String, String)]) -> Map<String, Value> {
    options
        .iter()
        .map(|(name, id)| (name.clone(), Value::String(id.clone())))
        .collect()
}

/// The file the configuration was read from, which the mirror writes the field's ids back into.
pub trait ConfigFile {
    /// The file's text, as it is now.
    fn read(&self) -> Result<String, String>;
    /// Replaces the file with `text` at once: a reader sees the old text or the new one, never a part.
    fn write(&mut self, text: &str) -> Result<(), String>;
}

/// Why the mirror did not write.
#[derive(Debug, thiserror::Error)]
pub enum FieldError {
    /// The configuration has no field: its id or its options are missing.
    #[error("the Project's field is not in the configuration")]
    NotConfigured,
    /// The field has no option for the project, in the configuration or on the tracker.
    #[error("the Project's field has no option '{0}'")]
    NoOption(String),
    /// The tracker has no issue of this number.
    #[error("issue #{0} not found")]
    IssueMissing(u64),
    #[error(transparent)]
    Tracker(#[from] TrackerError),
    /// The configuration, written again, would miss these keys: it was not written.
    #[error("invalid configuration (missing {0}): not written")]
    ConfigInvalid(String),
    /// The configuration's file could not be read, parsed or written: why.
    #[error("{0}")]
    ConfigFile(String),
}

impl FieldError {
    /// Whether the error is one the prototype raises as its own (`RegiaError`): a refusal, a tracker that did not
    /// answer, a missing option or key. An answer that does not read and a file that cannot be written are not: a fill
    /// stops on them instead of counting the item among the failed ones.
    #[must_use]
    pub fn recoverable(&self) -> bool {
        !matches!(
            self,
            FieldError::Tracker(TrackerError::BadResponse(_)) | FieldError::ConfigFile(_)
        )
    }

    /// Whether the tracker refused for one of its limits, which a fill waits out: the error's own words name it.
    fn is_limit(&self) -> bool {
        let said = match self {
            FieldError::Tracker(
                TrackerError::Refused(text)
                | TrackerError::Unavailable(text)
                | TrackerError::BadResponse(text),
            )
            | FieldError::NoOption(text)
            | FieldError::ConfigInvalid(text)
            | FieldError::ConfigFile(text) => text.as_str(),
            FieldError::NotConfigured | FieldError::IssueMissing(_) => "",
        };
        limit_words().is_match(said)
    }
}

/// An answer of the tracker that lacks what the mirror reads: the prototype's `KeyError`.
fn malformed(what: &str) -> FieldError {
    FieldError::Tracker(TrackerError::BadResponse(format!(
        "the field has no {what}"
    )))
}

/// What a fill found and did, as the prototype reports it.
#[derive(Debug, Default)]
pub struct FillReport {
    pub dry_run: bool,
    /// The issues of the Project, closed ones included.
    pub items: usize,
    /// The projects of the registry the field had no option for: added, or in a dry run to add.
    pub options_added: Vec<String>,
    /// The issues whose field had the value of their label already.
    pub already_right: usize,
    /// The issues whose field differs from their label, in the Project's order: number, the value it had, the project.
    pub to_write: Vec<(u64, Option<String>, String)>,
    /// How many of them were written.
    pub written: usize,
    /// The issues with no project label, which keep no value.
    pub unlabeled: Vec<u64>,
    /// The issues whose label names a project the registry does not have, left as they are.
    pub unknown_label: Vec<(u64, String)>,
    /// The writes that failed, with why: a fill run again writes them.
    pub failed: Vec<(u64, FieldError)>,
}

/// The mirror of the project label, on a tracker and the configuration's file.
pub struct Mirror<'a> {
    tracker: &'a dyn Tracker,
    binding: &'a TrackerBinding,
    file: &'a mut dyn ConfigFile,
    ids: FieldIds,
}

impl<'a> Mirror<'a> {
    /// The mirror of `tracker`, with the ids of the configuration read from `file`.
    pub fn new(
        tracker: &'a dyn Tracker,
        binding: &'a TrackerBinding,
        file: &'a mut dyn ConfigFile,
        ids: FieldIds,
    ) -> Mirror<'a> {
        Mirror {
            tracker,
            binding,
            file,
            ids,
        }
    }

    /// The ids as they are now, the last ones written back included.
    #[must_use]
    pub fn ids(&self) -> &FieldIds {
        &self.ids
    }

    /// The value of issue `number`: the issue's node is read first, whatever the configuration, then its item in the
    /// Project, added to it if it is not there; then the value, with the retry of the module's documentation.
    pub fn write_issue(&mut self, number: u64, project: &str) -> Result<(), FieldError> {
        let issue = self
            .tracker
            .issue_node(number)?
            .ok_or(FieldError::IssueMissing(number))?;
        if !self.ids.configured() {
            return Err(FieldError::NotConfigured);
        }
        let item = self.tracker.project_item(&issue.id)?;
        self.write_item(&item, project)
    }

    /// The option `project` added to the field, which is created with it when the Project has none, and the ids
    /// written back; nothing written when the field has the option already, but its ids. Whether the tracker changed
    /// the ids of the options it had: the items then lost their value, and a fill puts it back.
    pub fn add_option(&mut self, project: &str) -> Result<bool, FieldError> {
        let colors = project_field_colors();
        let Some(field) = self.read_field()? else {
            let option = OptionInput {
                id: None,
                name: project.to_owned(),
                color: colors[0].clone(),
                description: String::new(),
            };
            let created = self
                .tracker
                .create_project_field(self.binding.project_field_name(), &[option])?;
            self.sync(&created)?;
            return Ok(false);
        };
        let options = field.options.as_deref().unwrap_or_default();
        let before = by_name(options);
        if before.iter().any(|(name, _)| name == project) {
            self.sync(&field)?;
            return Ok(false);
        }
        let other = other_option_color();
        let mut inputs: Vec<OptionInput> = options
            .iter()
            .map(|option| OptionInput {
                id: Some(option.id.clone()).filter(|id| !id.is_empty()),
                name: option.name.clone(),
                color: option
                    .color
                    .clone()
                    .filter(|color| !color.is_empty())
                    .unwrap_or_else(|| other.clone()),
                description: option.description.clone().unwrap_or_default(),
            })
            .collect();
        inputs.push(OptionInput {
            id: None,
            name: project.to_owned(),
            color: colors[before.len() % colors.len()].clone(),
            description: String::new(),
        });
        let field_id = field.id.clone().ok_or_else(|| malformed("id"))?;
        let after = self.tracker.update_project_field(&field_id, &inputs)?;
        self.sync(&after)?;
        let after = by_name(after.options.as_deref().unwrap_or_default());
        Ok(before
            .iter()
            .any(|(name, id)| lookup(&after, name) != Some(id.as_str())))
    }

    /// Every issue of the Project brought to its label. The registry is read first, the projects of the open
    /// Objectives, so a project born in the meantime enters by itself; the field gets an option for each project it
    /// lacks, then the items are read. An item already right is not written, so a second fill writes nothing. `sleep`
    /// waits `pause` between two writes, and a refusal for a limit of the tracker before a new attempt.
    pub fn fill(
        &mut self,
        dry_run: bool,
        pause: Duration,
        sleep: &mut dyn FnMut(Duration),
    ) -> Result<FillReport, FieldError> {
        let registry = self.registry()?;
        let field = self.read_field()?;
        let names: BTreeSet<String> = field
            .iter()
            .flat_map(|field| field.options.iter().flatten())
            .map(|option| option.name.clone())
            .collect();
        let added: Vec<String> = registry
            .iter()
            .filter(|project| !names.contains(*project))
            .cloned()
            .collect();
        if !dry_run {
            for project in &added {
                self.add_option(project)?;
            }
            if field.is_some() {
                let again = self.read_field()?.ok_or_else(|| malformed("options"))?;
                self.sync(&again)?;
            }
        }
        let items = self
            .tracker
            .project_items(self.binding.project_field_name())?;
        let prefix = self.binding.project_label("");
        let mut report = FillReport {
            dry_run,
            items: items.len(),
            options_added: added,
            ..FillReport::default()
        };
        let mut writes: Vec<(ProjectItem, String)> = Vec::new();
        for item in items {
            let project = item
                .labels
                .iter()
                .find_map(|label| label.strip_prefix(prefix.as_str()))
                .map(str::to_owned);
            match project {
                None => report.unlabeled.push(item.number),
                Some(project) if !registry.contains(&project) => {
                    report.unknown_label.push((item.number, project));
                }
                Some(project) if item.value.as_deref() == Some(project.as_str()) => {
                    report.already_right += 1;
                }
                Some(project) => {
                    report
                        .to_write
                        .push((item.number, item.value.clone(), project.clone()));
                    writes.push((item, project));
                }
            }
        }
        if dry_run {
            return Ok(report);
        }
        let count = writes.len();
        for (at, (item, project)) in writes.into_iter().enumerate() {
            for attempt in 0..ATTEMPTS {
                match self.write_item(&item.id, &project) {
                    Ok(()) => {
                        report.written += 1;
                        break;
                    }
                    Err(error) if !error.recoverable() => return Err(error),
                    Err(error) if attempt + 1 < ATTEMPTS && error.is_limit() => {
                        sleep(LIMIT_WAIT * u32::try_from(attempt + 1).unwrap_or(u32::MAX));
                    }
                    Err(error) => {
                        report.failed.push((item.number, error));
                        break;
                    }
                }
            }
            if at + 1 < count {
                sleep(pause);
            }
        }
        Ok(report)
    }

    /// The projects of the open Objectives, in order: the registry a fill brings the field to.
    fn registry(&self) -> Result<BTreeSet<String>, FieldError> {
        let prefix = self.binding.project_label("");
        let mut out = BTreeSet::new();
        for issue in self.tracker.open_issues()? {
            if !issue
                .labels
                .iter()
                .any(|label| self.binding.is_objective_label(label))
            {
                continue;
            }
            let project = issue
                .labels
                .iter()
                .find_map(|label| label.strip_prefix(prefix.as_str()));
            if let Some(project) = project.filter(|project| !project.is_empty()) {
                out.insert(project.to_owned());
            }
        }
        Ok(out)
    }

    /// The field named so, the first of that name among the Project's fields, if it is a single select.
    fn read_field(&self) -> Result<Option<FieldNode>, FieldError> {
        let name = self.binding.project_field_name();
        let fields = self.tracker.project_fields()?;
        Ok(fields
            .into_iter()
            .find(|field| field.name.as_deref() == Some(name))
            .filter(|field| field.options.is_some()))
    }

    /// The ids of `field` written back into the configuration, unless it holds them already.
    fn sync(&mut self, field: &FieldNode) -> Result<(), FieldError> {
        let id = field.id.clone().ok_or_else(|| malformed("id"))?;
        let options = by_name(
            field
                .options
                .as_deref()
                .ok_or_else(|| malformed("options"))?,
        );
        if self.ids.same_as(&id, &options) {
            return Ok(());
        }
        let text = self.file.read().map_err(FieldError::ConfigFile)?;
        let rewritten = rewrite_config(&text, &id, &options)?;
        self.file
            .write(&rewritten)
            .map_err(FieldError::ConfigFile)?;
        self.ids.set(&id, &options);
        Ok(())
    }

    /// The value of `item`, with the id the configuration has for the project; refused, or with no id, the field is
    /// read again and the value written once more if its id changed. Else the first error.
    fn write_item(&mut self, item: &str, project: &str) -> Result<(), FieldError> {
        let option = self.ids.option(project);
        let first = match &option {
            None => Err(FieldError::NoOption(project.to_owned())),
            Some(option) => self
                .tracker
                .set_field_option(item, &self.ids.field_id(), option)
                .map_err(FieldError::from),
        };
        let original = match first {
            Ok(()) => return Ok(()),
            Err(error) if !error.recoverable() => return Err(error),
            Err(error) => error,
        };
        let Some(field) = self.read_field()? else {
            return Err(original);
        };
        self.sync(&field)?;
        match self.ids.option(project) {
            Some(again) if option.as_deref() != Some(again.as_str()) => self
                .tracker
                .set_field_option(item, &self.ids.field_id(), &again)
                .map_err(FieldError::from),
            _ => Err(original),
        }
    }
}

/// The options by name, as a Python `dict` built from them holds them: each name where it first is, with the id of
/// its last option.
fn by_name(options: &[FieldOption]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for option in options {
        match out.iter_mut().find(|(name, _)| *name == option.name) {
            Some(entry) => entry.1.clone_from(&option.id),
            None => out.push((option.name.clone(), option.id.clone())),
        }
    }
    out
}

fn lookup<'o>(options: &'o [(String, String)], name: &str) -> Option<&'o str> {
    options
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, id)| id.as_str())
}

/// `text`, a configuration, with the field's id and options set, as the prototype writes it back: its keys in their
/// order, a key already there in its place and a new one last, two spaces at each level, every character as it is
/// but the quote, the backslash and the controls, and a line break at the end. Refused when the result would miss a
/// key the prototype requires, or when `text` is not a JSON object.
pub fn rewrite_config(
    text: &str,
    id: &str,
    options: &[(String, String)],
) -> Result<String, FieldError> {
    let mut config = match pyjson::loads(text) {
        Ok(Json::Object(object)) => object,
        Ok(_) => {
            return Err(FieldError::ConfigFile(
                "the configuration is not a JSON object".to_owned(),
            ));
        }
        Err(error) => return Err(FieldError::ConfigFile(error.to_string())),
    };
    let (id_key, options_key) = project_field_keys();
    config.insert(id_key, Json::Str(id.to_owned()));
    let options: Object = options
        .iter()
        .map(|(name, id)| (name.clone(), Json::Str(id.clone())))
        .collect();
    config.insert(options_key, Json::Object(options));
    let missing: Vec<&str> = REQUIRED_KEYS
        .into_iter()
        .filter(|key| !config.contains_key(key))
        .collect();
    if !missing.is_empty() {
        return Err(FieldError::ConfigInvalid(missing.join(", ")));
    }
    let mut out = pyjson::dumps_indented_two(&Json::Object(config));
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests;
