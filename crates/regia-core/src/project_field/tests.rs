//! The mirror on a tracker that keeps its state, as the prototype's tests of the field fake GitHub: the field and its
//! options, the items and their values, a write that fails on a piece of its text, refusals for a limit, and options
//! whose ids the tracker changes at each update. The stateless fake of the conformance cases cannot show a second fill
//! that writes nothing, or ids that change and come back: these tests do.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::*;
use crate::model::{IssueState, Maturity};
use crate::tracker::{IssueRef, RawIssue};
use crate::v1::{TrackerConfigV1, status_option_names};

const SINGLE_SELECT: &str = "ProjectV2SingleSelectField";

/// The configuration of the prototype's tests, as `json.dumps(indent=2)` writes it.
const BASE: &str = "{\n  \"owner\": \"o\",\n  \"repo\": \"r\",\n  \"project_number\": 2,\n  \"project_id\": \"PVT_x\",\n  \"project_url\": \"u\",\n  \"status_field_id\": \"S\",\n  \"status_options\": {\n    \"Inbox\": \"1\"\n  }\n}\n";

fn binding() -> TrackerBinding {
    let status_options = status_option_names()
        .into_iter()
        .enumerate()
        .map(|(at, name)| (name, format!("opt-{at}")))
        .collect();
    TrackerBinding::new(&TrackerConfigV1 {
        owner: "o".into(),
        repo: "r".into(),
        project_id: "PVT_x".into(),
        status_field_id: "S".into(),
        status_options,
        project_url: None,
        project_field_configured: false,
        project_field: FieldIds::default(),
    })
    .expect("a binding")
}

#[derive(Default)]
struct State {
    next: u32,
    field: Option<String>,
    /// Name and id, in order.
    options: Vec<(String, String)>,
    regenerate: bool,
    /// Item, number, labels, in the Project's order.
    items: Vec<(String, u64, Vec<String>)>,
    values: BTreeMap<String, String>,
    /// The writes of a value: item and option's name.
    writes: Vec<(String, String)>,
    /// The writes of the field: `create` or `update`.
    field_writes: Vec<&'static str>,
    /// A piece of the text of a write that fails.
    fails: String,
    /// How many writes of a value answer with a limit before one passes.
    limits: u32,
    /// Every call fails, as a tracker that does not answer.
    down: bool,
    open: Vec<RawIssue>,
    calls: Vec<String>,
}

/// The tracker of the prototype's tests, `Github`.
struct Github {
    binding: TrackerBinding,
    state: RefCell<State>,
}

impl Github {
    fn new(options: &[&str]) -> Github {
        let github = Github {
            binding: binding(),
            state: RefCell::default(),
        };
        if !options.is_empty() {
            let mut state = github.state.borrow_mut();
            state.field = Some("F1".to_owned());
            for name in options {
                let id = new_id(&mut state);
                state.options.push(((*name).to_owned(), id));
            }
        }
        github
    }

    fn regenerating(options: &[&str]) -> Github {
        let github = Github::new(options);
        github.state.borrow_mut().regenerate = true;
        github
    }

    /// The item of issue `number`, with its labels and its value.
    fn add(&self, number: u64, labels: &[String], value: Option<&str>) {
        let item = format!("I{number}");
        let mut state = self.state.borrow_mut();
        state.items.push((item.clone(), number, labels.to_vec()));
        if let Some(value) = value {
            state.values.insert(item, value.to_owned());
        }
    }

    fn label(&self, project: &str) -> String {
        self.binding.project_label(project)
    }

    /// The open Objectives of these projects.
    fn objectives(&self, projects: &[&str]) {
        let objective = self.binding.objective_label().to_owned();
        self.state.borrow_mut().open = projects
            .iter()
            .enumerate()
            .map(|(at, project)| raw(at as u64 + 5, &[self.label(project), objective.clone()]))
            .collect();
    }

    fn field(&self) -> Option<FieldNode> {
        let state = self.state.borrow();
        state.field.as_ref().map(|id| FieldNode {
            kind: Some(SINGLE_SELECT.to_owned()),
            id: Some(id.clone()),
            name: Some(self.binding.project_field_name().to_owned()),
            options: Some(
                state
                    .options
                    .iter()
                    .map(|(name, id)| FieldOption {
                        id: id.clone(),
                        name: name.clone(),
                        color: Some("GRAY".to_owned()),
                        description: Some(String::new()),
                    })
                    .collect(),
            ),
        })
    }

    fn options(&self) -> Vec<(String, String)> {
        self.state.borrow().options.clone()
    }

    fn names(&self) -> Vec<String> {
        self.options().into_iter().map(|(name, _)| name).collect()
    }

    fn value(&self, item: &str) -> Option<String> {
        self.state.borrow().values.get(item).cloned()
    }

    fn writes(&self) -> Vec<(String, String)> {
        let mut writes = self.state.borrow().writes.clone();
        writes.sort();
        writes
    }

    fn call(&self, call: String) -> Result<(), TrackerError> {
        let mut state = self.state.borrow_mut();
        state.calls.push(call);
        if state.down {
            return Err(TrackerError::Unavailable("network".to_owned()));
        }
        Ok(())
    }

    fn write_field(
        &self,
        creation: bool,
        options: &[OptionInput],
    ) -> Result<FieldNode, TrackerError> {
        let mutation = if creation {
            "createProjectV2Field"
        } else {
            "updateProjectV2Field"
        };
        self.call(mutation.to_owned())?;
        {
            let mut state = self.state.borrow_mut();
            if !state.fails.is_empty() && mutation.contains(&state.fails) {
                return Err(TrackerError::Refused("HTTP 500".to_owned()));
            }
            state
                .field_writes
                .push(if creation { "create" } else { "update" });
            if creation {
                state.field = Some("F1".to_owned());
            }
            let regenerate = state.regenerate;
            let mut fresh = Vec::new();
            for option in options {
                let id = match &option.id {
                    Some(id) if !regenerate => id.clone(),
                    _ => new_id(&mut state),
                };
                fresh.push((option.name.clone(), id));
            }
            if regenerate && !creation {
                state.values.clear();
            }
            state.options = fresh;
        }
        Ok(self.field().expect("the field written"))
    }
}

fn new_id(state: &mut State) -> String {
    state.next += 1;
    format!("o{}", state.next)
}

fn raw(number: u64, labels: &[String]) -> RawIssue {
    RawIssue {
        number,
        title: String::new(),
        state: IssueState::Open,
        state_reason: None,
        body: String::new(),
        url: String::new(),
        updated_at: String::new(),
        created_at: None,
        closed_at: None,
        labels: labels.to_vec(),
        parent: None,
        sub_issues: vec![],
        blocked_by: vec![],
        blocked_by_total: 0,
        status_option_id: None,
        field_values: vec![],
    }
}

impl Tracker for Github {
    fn open_issues(&self) -> Result<Vec<RawIssue>, TrackerError> {
        self.call("open issues".to_owned())?;
        Ok(self.state.borrow().open.clone())
    }

    fn issue_node(&self, number: u64) -> Result<Option<IssueRef>, TrackerError> {
        self.call(format!("issue {number}"))?;
        Ok(Some(IssueRef {
            id: format!("ID{number}"),
            state: IssueState::Open,
        }))
    }

    fn project_item(&self, issue: &str) -> Result<String, TrackerError> {
        self.call(format!("item {issue}"))?;
        Ok(format!("ITEM-{issue}"))
    }

    fn set_field_option(&self, item: &str, field: &str, option: &str) -> Result<(), TrackerError> {
        self.call(format!("value {item}"))?;
        let mut state = self.state.borrow_mut();
        assert_eq!(Some(field), state.field.as_deref(), "the field's id");
        let text = format!("value {item}");
        if !state.fails.is_empty() && text.contains(&state.fails) {
            return Err(TrackerError::Refused("HTTP 500".to_owned()));
        }
        if state.limits > 0 {
            state.limits -= 1;
            return Err(TrackerError::Refused(
                "You have exceeded a secondary rate limit".to_owned(),
            ));
        }
        let Some(name) = state
            .options
            .iter()
            .find(|(_, id)| id == option)
            .map(|(name, _)| name.clone())
        else {
            return Err(TrackerError::Refused(
                "Could not resolve to a node".to_owned(),
            ));
        };
        state.values.insert(item.to_owned(), name.clone());
        state.writes.push((item.to_owned(), name));
        Ok(())
    }

    fn project_fields(&self) -> Result<Vec<FieldNode>, TrackerError> {
        self.call("fields".to_owned())?;
        let mut fields = vec![
            FieldNode {
                kind: Some(SINGLE_SELECT.to_owned()),
                id: Some("S".to_owned()),
                name: Some("Status".to_owned()),
                options: Some(vec![]),
            },
            FieldNode {
                kind: Some("ProjectV2Field".to_owned()),
                id: Some("T".to_owned()),
                name: Some("Title".to_owned()),
                options: None,
            },
        ];
        fields.extend(self.field());
        Ok(fields)
    }

    fn create_project_field(
        &self,
        name: &str,
        options: &[OptionInput],
    ) -> Result<FieldNode, TrackerError> {
        assert_eq!(name, self.binding.project_field_name());
        self.write_field(true, options)
    }

    fn update_project_field(
        &self,
        field: &str,
        options: &[OptionInput],
    ) -> Result<FieldNode, TrackerError> {
        assert_eq!(Some(field), self.state.borrow().field.as_deref());
        self.write_field(false, options)
    }

    fn project_items(&self, field: &str) -> Result<Vec<ProjectItem>, TrackerError> {
        assert_eq!(field, self.binding.project_field_name());
        self.call("items".to_owned())?;
        let state = self.state.borrow();
        Ok(state
            .items
            .iter()
            .map(|(item, number, labels)| ProjectItem {
                id: item.clone(),
                number: *number,
                labels: labels.clone(),
                value: state.values.get(item).cloned(),
            })
            .collect())
    }
}

/// The configuration's file, in memory.
struct Memory {
    text: String,
    writes: usize,
}

impl Memory {
    fn base() -> Memory {
        Memory {
            text: BASE.to_owned(),
            writes: 0,
        }
    }

    /// The options of the field, as the file has them.
    fn options(&self) -> Vec<(String, String)> {
        let (_, options_key) = project_field_keys();
        match pyjson::loads(&self.text).unwrap() {
            Json::Object(config) => config
                .value(&options_key)
                .as_object()
                .map(|options| {
                    options
                        .iter()
                        .map(|(name, id)| (name.to_owned(), id.as_str().unwrap().to_owned()))
                        .collect()
                })
                .unwrap_or_default(),
            _ => panic!("not an object"),
        }
    }

    fn field_id(&self) -> Option<String> {
        let (id_key, _) = project_field_keys();
        match pyjson::loads(&self.text).unwrap() {
            Json::Object(config) => config.value(&id_key).as_str().map(str::to_owned),
            _ => None,
        }
    }
}

impl ConfigFile for Memory {
    fn read(&self) -> Result<String, String> {
        Ok(self.text.clone())
    }

    fn write(&mut self, text: &str) -> Result<(), String> {
        self.text = text.to_owned();
        self.writes += 1;
        Ok(())
    }
}

/// The mirror on `github` and `file`, with the field's ids written into the file when the tracker has the field, as
/// the prototype's tests start.
fn mirror<'a>(github: &'a Github, file: &'a mut Memory) -> Mirror<'a> {
    let mut mirror = Mirror::new(github, &github.binding, file, FieldIds::default());
    if let Some(field) = github.field() {
        mirror.sync(&field).expect("the first ids");
    }
    mirror
}

/// The Project of the prototype's tests of the fill: alpha's issue with no value, beta's with alpha's value, alpha's
/// right already, beta's closed one with no value, one with no project label, one of a project the registry lacks.
fn world(github: &Github) {
    let (p, q) = (github.label("p"), github.label("q"));
    let ready = github.binding.maturity_label(Maturity::Ready).to_owned();
    github.add(1, std::slice::from_ref(&p), None);
    github.add(2, std::slice::from_ref(&q), Some("p"));
    github.add(3, &[p], Some("p"));
    github.add(4, &[q], None);
    github.add(5, &[ready], None);
    github.add(6, &[github.label("old")], None);
    github.objectives(&["p", "q"]);
}

fn no_sleep(_: Duration) {}

// ---------- the value of one issue: `task new`, `task move` ----------

#[test]
fn a_new_task_writes_the_field_with_its_project() {
    let github = Github::new(&["p", "q"]);
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    mirror.write_issue(77, "q").unwrap();
    assert_eq!(github.writes(), [("ITEM-ID77".to_owned(), "q".to_owned())]);
}

#[test]
fn without_a_configured_field_the_issue_is_read_and_nothing_written() {
    let github = Github::new(&["p", "q"]);
    let mut file = Memory::base();
    let mut mirror = Mirror::new(&github, &github.binding, &mut file, FieldIds::default());
    assert!(matches!(
        mirror.write_issue(77, "q"),
        Err(FieldError::NotConfigured)
    ));
    assert_eq!(github.state.borrow().calls, ["issue 77"]);
    assert!(github.writes().is_empty());
}

#[test]
fn a_refused_write_is_the_error_after_the_field_is_read_again() {
    let github = Github::new(&["p", "q"]);
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    let before = file_text(&mirror);
    github.state.borrow_mut().fails = "value ITEM-ID77".to_owned();
    let error = mirror.write_issue(77, "q").unwrap_err();
    assert!(
        matches!(&error, FieldError::Tracker(TrackerError::Refused(text)) if text == "HTTP 500"),
        "{error:?}"
    );
    assert_eq!(
        github.state.borrow().calls,
        ["issue 77", "item ID77", "value ITEM-ID77", "fields"],
        "the field is read again, and with the same id the value is not written twice"
    );
    assert_eq!(file_text(&mirror), before);
}

/// The text of the mirror's file, through its ids: the file is borrowed by the mirror.
fn file_text(mirror: &Mirror<'_>) -> String {
    mirror.file.read().unwrap()
}

#[test]
fn a_move_changes_the_field_with_the_label() {
    let github = Github::new(&["p", "q"]);
    github
        .state
        .borrow_mut()
        .values
        .insert("ITEM-ID9".to_owned(), "p".to_owned());
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    mirror.write_issue(9, "q").unwrap();
    assert_eq!(github.value("ITEM-ID9").as_deref(), Some("q"));
}

#[test]
fn a_refused_move_is_the_error() {
    let github = Github::new(&["p", "q"]);
    github.state.borrow_mut().fails = "value ITEM-ID9".to_owned();
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    assert!(mirror.write_issue(9, "q").is_err());
    assert_eq!(github.value("ITEM-ID9"), None);
}

// ---------- the option of a new project: `project new` ----------

#[test]
fn a_new_project_adds_its_option_and_values_its_objective() {
    let github = Github::new(&["p", "q"]);
    github.add(1, &[github.label("p")], Some("p"));
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    assert!(!mirror.add_option("demo").unwrap());
    mirror.write_issue(90, "demo").unwrap();
    assert_eq!(github.names(), ["p", "q", "demo"]);
    assert_eq!(github.value("ITEM-ID90").as_deref(), Some("demo"));
    let ids = mirror.ids().clone();
    drop(mirror);
    assert_eq!(file.options(), github.options());
    for (name, id) in github.options() {
        assert_eq!(ids.option(&name), Some(id), "the ids in memory too");
    }
}

#[test]
fn the_ids_there_stay_and_the_items_keep_their_value() {
    let github = Github::new(&["p", "q"]);
    github.add(1, &[github.label("p")], Some("p"));
    let before = github.options();
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    mirror.add_option("demo").unwrap();
    assert_eq!(github.options()[..2], before[..]);
    assert_eq!(github.value("I1").as_deref(), Some("p"));
    assert_eq!(github.state.borrow().field_writes, ["update"]);
}

#[test]
fn ids_the_tracker_changed_are_read_again_and_the_fill_puts_the_values_back() {
    let github = Github::regenerating(&["p", "q"]);
    github.add(1, &[github.label("p")], Some("p"));
    github.add(2, &[github.label("q")], Some("q"));
    github.objectives(&["p", "q", "demo"]);
    let old = github.options();
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    assert!(mirror.add_option("demo").unwrap(), "the ids changed");
    let report = mirror.fill(false, DEFAULT_PAUSE, &mut no_sleep).unwrap();
    assert_eq!(report.written, 2);
    assert_ne!(github.options()[0], old[0], "the tracker made new ids");
    assert_eq!(github.value("I1").as_deref(), Some("p"));
    assert_eq!(github.value("I2").as_deref(), Some("q"));
    drop(mirror);
    assert_eq!(file.options(), github.options(), "with the new ids");
}

#[test]
fn without_the_field_it_is_created_with_the_first_option() {
    let github = Github::new(&[]);
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    assert!(!mirror.add_option("first").unwrap());
    assert_eq!(github.state.borrow().field_writes, ["create"]);
    assert_eq!(github.names(), ["first"]);
    drop(mirror);
    assert_eq!(file.field_id().as_deref(), Some("F1"));
}

#[test]
fn a_refused_option_leaves_the_configuration_without_it() {
    let github = Github::new(&["p", "q"]);
    github.state.borrow_mut().fails = "updateProjectV2Field".to_owned();
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    assert!(mirror.add_option("demo").is_err());
    drop(mirror);
    assert!(!file.options().iter().any(|(name, _)| name == "demo"));
}

#[test]
fn a_tracker_that_does_not_answer_is_the_error_of_the_option() {
    let github = Github::new(&[]);
    github.state.borrow_mut().down = true;
    let mut file = Memory::base();
    let mut mirror = Mirror::new(&github, &github.binding, &mut file, FieldIds::default());
    assert!(matches!(
        mirror.add_option("demo"),
        Err(FieldError::Tracker(TrackerError::Unavailable(_)))
    ));
    assert_eq!(file.writes, 0);
}

// ---------- the configuration, written back ----------

#[test]
fn a_configuration_missing_a_key_is_not_written() {
    let error = rewrite_config("{\"owner\": \"o\"}", "F", &[]).unwrap_err();
    assert!(
        matches!(&error, FieldError::ConfigInvalid(keys) if keys == "repo, project_number, project_id, project_url, status_field_id, status_options"),
        "{error:?}"
    );
    let github = Github::new(&["p"]);
    let mut file = Memory {
        text: "{\"owner\": \"o\"}".to_owned(),
        writes: 0,
    };
    let mut mirror = Mirror::new(&github, &github.binding, &mut file, FieldIds::default());
    assert!(matches!(
        mirror.add_option("p"),
        Err(FieldError::ConfigInvalid(_))
    ));
    assert!(
        !mirror.ids().configured(),
        "the ids in memory stay as they were"
    );
    drop(mirror);
    assert_eq!(file.writes, 0);
}

#[test]
fn a_configuration_is_written_as_the_prototype_writes_it() {
    let (id_key, options_key) = project_field_keys();
    let options = [
        ("p".to_owned(), "1".to_owned()),
        ("q".to_owned(), "2".to_owned()),
    ];
    let expected = format!(
        "{}  \"{id_key}\": \"F\",\n  \"{options_key}\": {{\n    \"p\": \"1\",\n    \"q\": \"2\"\n  }}\n}}\n",
        BASE.strip_suffix("\n}\n").unwrap().to_owned() + ",\n"
    );
    assert_eq!(rewrite_config(BASE, "F", &options).unwrap(), expected);
    // A key already there keeps its place, a new one goes last; every character as it is but the controls.
    let text = format!(
        "{{\"_note\": \"citt\u{e0} \u{ab}x\u{bb}\\u0007\", \"{options_key}\": {{}}, \"owner\": \"o\", \"{id_key}\": \"OLD\", \"n\": 1.5, \"e\": [], \"l\": [1, {{\"a\": null, \"b\": true}}], \"repo\": \"r\", \"project_number\": 2, \"project_id\": \"x\", \"project_url\": \"u\", \"status_field_id\": \"S\", \"status_options\": {{}}}}"
    );
    let options = [
        ("b".to_owned(), "2".to_owned()),
        ("a".to_owned(), "1".to_owned()),
    ];
    let expected = format!(
        "{{\n  \"_note\": \"citt\u{e0} \u{ab}x\u{bb}\\u0007\",\n  \"{options_key}\": {{\n    \"b\": \"2\",\n    \"a\": \"1\"\n  }},\n  \"owner\": \"o\",\n  \"{id_key}\": \"F2\",\n  \"n\": 1.5,\n  \"e\": [],\n  \"l\": [\n    1,\n    {{\n      \"a\": null,\n      \"b\": true\n    }}\n  ],\n  \"repo\": \"r\",\n  \"project_number\": 2,\n  \"project_id\": \"x\",\n  \"project_url\": \"u\",\n  \"status_field_id\": \"S\",\n  \"status_options\": {{}}\n}}\n"
    );
    assert_eq!(rewrite_config(&text, "F2", &options).unwrap(), expected);
    assert!(matches!(
        rewrite_config("[1]", "F", &[]),
        Err(FieldError::ConfigFile(_))
    ));
    assert!(matches!(
        rewrite_config("{", "F", &[]),
        Err(FieldError::ConfigFile(_))
    ));
}

#[test]
fn stale_option_ids_are_read_again_from_the_tracker() {
    let github = Github::new(&["p", "q"]);
    let mut file = Memory::base();
    let (id_key, options_key) = project_field_keys();
    let stale = FieldIds::of(&serde_json::json!({
        id_key: "F1",
        options_key: {"p": "stale", "q": "stale-too"},
    }));
    let mut mirror = Mirror::new(&github, &github.binding, &mut file, stale);
    mirror.write_issue(1, "q").unwrap();
    assert_eq!(github.value("ITEM-ID1").as_deref(), Some("q"));
    drop(mirror);
    assert_eq!(file.options(), github.options());
}

#[test]
fn the_same_ids_in_another_order_are_not_written_again() {
    let github = Github::new(&["p", "q"]);
    let mut file = Memory::base();
    let (id_key, options_key) = project_field_keys();
    let options = github.options();
    let reversed = FieldIds::of(&serde_json::json!({
        id_key: "F1",
        options_key: {&options[1].0: &options[1].1, &options[0].0: &options[0].1},
    }));
    let mut mirror = Mirror::new(&github, &github.binding, &mut file, reversed);
    mirror.add_option("q").unwrap();
    drop(mirror);
    assert_eq!(file.writes, 0, "a dict compares whatever its order");
}

// ---------- the fill ----------

#[test]
fn a_dry_run_writes_nothing() {
    let github = Github::new(&["p", "q"]);
    world(&github);
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    let mut slept = Vec::new();
    let report = mirror
        .fill(true, DEFAULT_PAUSE, &mut |pause| slept.push(pause))
        .unwrap();
    assert!(github.writes().is_empty());
    assert!(github.state.borrow().field_writes.is_empty());
    let mut to_write: Vec<u64> = report.to_write.iter().map(|(n, _, _)| *n).collect();
    to_write.sort_unstable();
    assert_eq!(to_write, [1, 2, 4]);
    assert_eq!(report.already_right, 1);
    assert_eq!(report.unlabeled, [5]);
    assert_eq!(report.unknown_label, [(6, "old".to_owned())]);
    assert_eq!(
        report.to_write[1],
        (2, Some("p".to_owned()), "q".to_owned())
    );
    assert!(slept.is_empty());
    drop(mirror);
    assert_eq!(file.writes, 1, "only the first ids, before the dry run");
}

#[test]
fn a_dry_run_lists_the_options_it_would_add_and_adds_none() {
    let github = Github::new(&["p"]);
    world(&github);
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    let report = mirror.fill(true, DEFAULT_PAUSE, &mut no_sleep).unwrap();
    assert_eq!(report.options_added, ["q"]);
    assert_eq!(github.names(), ["p"]);
}

#[test]
fn a_fill_writes_every_issue_closed_ones_too_and_skips_the_right_ones() {
    let github = Github::new(&["p", "q"]);
    world(&github);
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    let mut slept = Vec::new();
    let report = mirror
        .fill(false, DEFAULT_PAUSE, &mut |pause| slept.push(pause))
        .unwrap();
    assert_eq!(
        github.writes(),
        [
            ("I1".to_owned(), "p".to_owned()),
            ("I2".to_owned(), "q".to_owned()),
            ("I4".to_owned(), "q".to_owned())
        ]
    );
    assert_eq!(report.written, 3);
    assert_eq!(github.value("I5"), None);
    assert_eq!(github.value("I6"), None);
    assert_eq!(
        slept,
        [DEFAULT_PAUSE, DEFAULT_PAUSE],
        "between the writes, not after the last"
    );
}

#[test]
fn a_second_fill_writes_nothing() {
    let github = Github::new(&["p", "q"]);
    world(&github);
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    mirror.fill(false, DEFAULT_PAUSE, &mut no_sleep).unwrap();
    github.state.borrow_mut().writes.clear();
    let report = mirror.fill(false, DEFAULT_PAUSE, &mut no_sleep).unwrap();
    assert!(github.writes().is_empty());
    assert_eq!((report.written, report.to_write.len()), (0, 0));
}

#[test]
fn a_project_born_in_the_meantime_enters_by_itself() {
    let github = Github::new(&["p", "q"]);
    world(&github);
    github.add(7, &[github.label("demo")], None);
    github.objectives(&["p", "q", "demo"]);
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    let report = mirror.fill(false, DEFAULT_PAUSE, &mut no_sleep).unwrap();
    assert_eq!(report.options_added, ["demo"]);
    assert_eq!(github.value("I7").as_deref(), Some("demo"));
    drop(mirror);
    assert!(file.options().iter().any(|(name, _)| name == "demo"));
}

#[test]
fn a_secondary_limit_is_waited_and_tried_again() {
    let github = Github::new(&["p", "q"]);
    world(&github);
    github.state.borrow_mut().limits = 1;
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    let mut slept = Vec::new();
    let report = mirror
        .fill(false, Duration::ZERO, &mut |pause| slept.push(pause))
        .unwrap();
    assert_eq!((report.written, report.failed.len()), (3, 0));
    assert!(slept.contains(&Duration::from_secs(30)), "{slept:?}");
}

#[test]
fn a_limit_is_waited_three_times_longer_each_time_then_the_item_fails() {
    let github = Github::new(&["p", "q"]);
    world(&github);
    github.state.borrow_mut().limits = 4;
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    let mut slept = Vec::new();
    let report = mirror
        .fill(false, Duration::ZERO, &mut |pause| slept.push(pause))
        .unwrap();
    let waits: Vec<u64> = slept
        .iter()
        .filter(|pause| !pause.is_zero())
        .map(Duration::as_secs)
        .collect();
    assert_eq!(waits, [30, 60, 90]);
    assert_eq!(report.failed.len(), 1);
    assert!(matches!(
        &report.failed[0],
        (1, FieldError::Tracker(TrackerError::Refused(text))) if text.contains("secondary rate limit")
    ));
    assert_eq!(report.written, 2);
}

#[test]
fn a_failure_leaves_the_item_among_the_failed_and_a_new_fill_closes_it() {
    let github = Github::new(&["p", "q"]);
    world(&github);
    github.state.borrow_mut().fails = "value I2".to_owned();
    let mut file = Memory::base();
    let mut mirror = mirror(&github, &mut file);
    let report = mirror.fill(false, DEFAULT_PAUSE, &mut no_sleep).unwrap();
    let failed: Vec<u64> = report.failed.iter().map(|(n, _)| *n).collect();
    assert_eq!(failed, [2]);
    assert_eq!(
        github.writes(),
        [
            ("I1".to_owned(), "p".to_owned()),
            ("I4".to_owned(), "q".to_owned())
        ]
    );
    github.state.borrow_mut().fails.clear();
    let report = mirror.fill(false, DEFAULT_PAUSE, &mut no_sleep).unwrap();
    assert_eq!((report.written, report.failed.len()), (1, 0));
}

#[test]
fn an_answer_that_does_not_read_stops_the_fill() {
    struct Garbled<'g>(&'g Github);
    impl Tracker for Garbled<'_> {
        fn open_issues(&self) -> Result<Vec<RawIssue>, TrackerError> {
            self.0.open_issues()
        }
        fn project_fields(&self) -> Result<Vec<FieldNode>, TrackerError> {
            self.0.project_fields()
        }
        fn project_items(&self, field: &str) -> Result<Vec<ProjectItem>, TrackerError> {
            self.0.project_items(field)
        }
        fn set_field_option(&self, _: &str, _: &str, _: &str) -> Result<(), TrackerError> {
            Err(TrackerError::BadResponse("not JSON".to_owned()))
        }
    }
    let github = Github::new(&["p", "q"]);
    world(&github);
    let garbled = Garbled(&github);
    let mut file = Memory::base();
    let mut mirror = Mirror::new(&garbled, &github.binding, &mut file, FieldIds::default());
    if let Some(field) = github.field() {
        mirror.sync(&field).unwrap();
    }
    assert!(matches!(
        mirror.fill(false, Duration::ZERO, &mut no_sleep),
        Err(FieldError::Tracker(TrackerError::BadResponse(_)))
    ));
}
