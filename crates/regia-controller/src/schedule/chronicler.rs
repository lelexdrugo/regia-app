//! The chronicler's operation (F134, F154 and F155 of the dossier's inventory; #493): the prototype's `_cronista`
//! and its half for one project, as a branch of the scheduled operations' hook.
//!
//! - **Once a day, for every active project** (its Objective neither done nor discarded): `moviola due`, and when a
//!   snapshot is due `moviola collect` and a session of the chronicler with nobody in front of it, on a
//!   [`LaunchSurface`] of its own. It takes no project's lock, enters no steps registry and is no live step.
//! - **As the other operations**: with a session suspended or resuming it does nothing and does not mark the day.
//! - **As the steps**: with the budget's gate closed it does nothing and does not mark the day, and a later tick
//!   tries again. The gate is the precheck's ([`BudgetGate`]): with the usage probes refused, the default, it is
//!   open, so the chronicler is never held back for ever.
//! - **What is done is in the cursor before the effect**: each project's outcome is written before its session
//!   starts, so a fall halfway does not repeat a project already tried, and the projects left are done at the next
//!   tick. The day is complete once every active project was seen.
//! - **D1** (ADR 0001 §7): the tick's guard renews the lock right before a project is marked as launching and its
//!   session starts, outside the launch's error handling, and again after each project. A lost lock ends the tick.
//! - **No `sync`**: the product has no `moviola sync` before the v0.1 (DD3 of the dossier's plan), so the voice has
//!   no key for it and the prompt asks for none; nor `build`, which the product drops (DD4).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use regia_agents::{LaunchRequest, LaunchSurface};
use regia_exec::{Effort, ModelId};
use regia_identity::{BIN_NAME, PRODUCT_NAME};
use regia_store::WallTime;
use serde_json::{Map, Value, json};

use super::words::format as words;
use super::{ChatAgent, Operation, Stop, cut, objects, text_of, voice};
use crate::engine::words::format as engine_words;
use crate::engine::{StateError, StepReceipt, TickContext, iso};

/// What `moviola due` says of a project: whether a snapshot is due, why, and of which kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub due: bool,
    pub reason: String,
    pub kind: Option<String>,
}

impl Due {
    /// As `moviola due` prints it: the JSON the prompt carries.
    #[must_use]
    pub fn json(&self) -> Value {
        json!({"due": self.due, "reason": self.reason, "kind": self.kind})
    }
}

/// The moviola's two reads the chronicler makes before a session, as the product's `moviola due` and `moviola
/// collect` answer them. An error is the sentence that says why, which the project's row keeps.
pub trait Moviola: Send + Sync {
    /// Whether a snapshot of `project` is due at `now`; `folder` is its dossier, as the registry names it.
    ///
    /// # Errors
    ///
    /// When the moviola cannot tell.
    fn due(&self, project: &str, folder: Option<&Path>, now: DateTime<Utc>) -> Result<Due, String>;

    /// The facts of `project` since its last milestone, as pointers.
    ///
    /// # Errors
    ///
    /// When the moviola cannot gather them.
    fn collect(&self, project: &str, folder: &Path, now: DateTime<Utc>) -> Result<Value, String>;
}

/// The active projects: those whose Objective is neither done nor discarded, by id, with their folder as the
/// registry names it.
pub trait ActiveProjects: Send + Sync {
    /// # Errors
    ///
    /// When the registry cannot be read.
    fn active(&self) -> Result<BTreeMap<String, Option<String>>, String>;
}

/// The budget's gate of automatic work: whether it may start at `now`, and the detail the voice keeps when it may
/// not. A gate that cannot read is closed, with its reason in the detail.
pub trait BudgetGate: Send + Sync {
    fn check(&self, now: WallTime) -> (bool, Value);
}

/// What the chronicler's operation works with: the moviola, the registry's active projects, the budget's gate and
/// the surface its sessions start on, with the agent of its sessions when the operation names none.
#[derive(Clone)]
pub struct Chronicler {
    moviola: Arc<dyn Moviola>,
    projects: Arc<dyn ActiveProjects>,
    budget: Arc<dyn BudgetGate>,
    surface: Arc<dyn LaunchSurface + Send + Sync>,
    agent: ChatAgent,
    only: Vec<String>,
}

/// What the hook gives the chronicler's day: its operation, today in the machine's local time, the regia's home,
/// and whether a session is suspended or resuming.
pub(super) struct Day<'a> {
    pub(super) operation: &'a Operation,
    pub(super) today: &'a str,
    pub(super) home: Option<&'a Path>,
    pub(super) blocked: bool,
}

/// Writes the operation's entry with the others, before the next effect.
pub(super) type Save<'a> = dyn FnMut(&Map<String, Value>) -> Result<(), StateError> + 'a;

impl Chronicler {
    /// The chronicler on these ports, with the default agent until [`Chronicler::with_agent`].
    #[must_use]
    pub fn new(
        moviola: Arc<dyn Moviola>,
        projects: Arc<dyn ActiveProjects>,
        budget: Arc<dyn BudgetGate>,
        surface: Arc<dyn LaunchSurface + Send + Sync>,
    ) -> Chronicler {
        Chronicler {
            moviola,
            projects,
            budget,
            surface,
            agent: ChatAgent::default(),
            only: Vec::new(),
        }
    }

    /// The agent of a session whose operation names no model or effort: the `chronicler` role's.
    #[must_use]
    pub fn with_agent(mut self, agent: ChatAgent) -> Chronicler {
        self.agent = agent;
        self
    }

    /// Only these projects, as a run that names some (`--project`); all of them when empty.
    #[must_use]
    pub fn only(mut self, projects: Vec<String>) -> Chronicler {
        self.only = projects;
        self
    }

    /// The day of the operation, once it is due: the prototype's `_cronista`. `entry` is the operation's entry in the
    /// cursor, `save` writes it, and the voices of the tick's line get the chronicler's.
    pub(super) fn run(
        &self,
        day: &Day<'_>,
        entry: &mut Map<String, Value>,
        save: &mut Save<'_>,
        tick: &TickContext<'_>,
        voices: &mut Vec<Map<String, Value>>,
    ) -> Result<(), Stop> {
        let (e, o, v) = (&words().entry, &words().outcomes, &words().voices);
        let name = day.operation.name.as_str();
        let is_today = text_of(entry.get(&e.day)) == Some(day.today);
        if is_today && text_of(entry.get(&e.outcome)) == Some(o.completed.as_str()) {
            let outcome = entry.get(&e.outcome).cloned().unwrap_or(Value::Null);
            voices.push(voice(
                name,
                &v.actions.already_done,
                [(v.outcome.clone(), outcome)],
            ));
            return Ok(());
        }
        if day.blocked {
            voices.push(voice(name, &v.actions.postponed_suspended, []));
            return Ok(());
        }
        let now = tick.now();
        let at = WallTime::from_unix_secs_f64(now)
            .ok_or_else(|| Stop::Failed(format!("no instant for {now}")))?;
        // As for the steps: with the budget's gate closed nothing starts, and the day is not marked.
        let (open, budget) = self.budget.check(at);
        if !open {
            voices.push(voice(
                name,
                &v.actions.postponed_budget,
                [(v.budget.clone(), budget)],
            ));
            return Ok(());
        }
        let attempts = if is_today {
            entry.get(&e.attempts).and_then(Value::as_i64).unwrap_or(0) + 1
        } else {
            1
        };
        entry.insert(e.attempts.clone(), json!(attempts));
        entry.insert(e.day.clone(), json!(day.today));
        entry.insert(e.outcome.clone(), json!(o.in_progress));
        entry.insert(e.t.clone(), json!(iso(now)));
        let mut projects = objects(entry.get(&e.projects));
        entry.insert(e.projects.clone(), Value::Object(projects.clone()));
        save(entry)?;
        let mut rows: Vec<Map<String, Value>> = Vec::new();
        let active = match self.projects.active() {
            Ok(active) => active,
            Err(error) => {
                // The registry does not read: no effect, and a later tick tries again.
                entry.insert(e.outcome.clone(), json!(o.retry));
                voices.push(voice(
                    name,
                    &v.actions.registry_error,
                    [
                        (v.projects.clone(), json!([])),
                        (v.reason.clone(), json!(cut(&error))),
                    ],
                ));
                save(entry)?;
                return Ok(());
            }
        };
        for (project, folder) in &active {
            if !self.only.is_empty() && !self.only.contains(project) {
                continue;
            }
            let old = projects
                .get(project)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            // Seen today already; only one in progress, which fell before any effect, is done again.
            if text_of(old.get(&e.day)) == Some(day.today)
                && text_of(old.get(&e.outcome)) != Some(o.in_progress.as_str())
            {
                continue;
            }
            let mut row =
                Map::from_iter([(words().chronicler.row.project.clone(), json!(project))]);
            let mut current = Map::from_iter([
                (e.day.clone(), json!(day.today)),
                (e.outcome.clone(), json!(o.in_progress)),
                (e.t.clone(), json!(iso(tick.clock()))),
            ]);
            projects.insert(project.clone(), Value::Object(current.clone()));
            entry.insert(e.projects.clone(), Value::Object(projects.clone()));
            save(entry)?;
            let mut project_save = |current: &Map<String, Value>| {
                projects.insert(project.clone(), Value::Object(current.clone()));
                entry.insert(e.projects.clone(), Value::Object(projects.clone()));
                save(entry)
            };
            let project_day = ProjectDay {
                project,
                folder: folder.as_deref(),
                operation: day.operation,
                home: day.home,
            };
            self.project(
                &project_day,
                &mut current,
                &mut row,
                &mut project_save,
                tick,
            )?;
            project_save(&current)?;
            rows.push(row);
            tick.guard()?;
        }
        entry.insert(e.outcome.clone(), json!(o.completed));
        save(entry)?;
        let c = &words().chronicler;
        let summary = if rows.is_empty() {
            c.none.clone()
        } else {
            rows.iter()
                .map(|row| {
                    let text = |key: &str| text_of(row.get(key)).unwrap_or_default().to_owned();
                    format!("{} {}", text(&c.row.project), text(&c.row.action))
                })
                .collect::<Vec<_>>()
                .join(&c.joiner)
        };
        voices.push(voice(
            name,
            &v.actions.evaluated,
            [
                (
                    v.projects.clone(),
                    Value::Array(rows.into_iter().map(Value::Object).collect()),
                ),
                (v.summary.clone(), json!(summary)),
            ],
        ));
        Ok(())
    }

    /// One project: `due`, and when a snapshot is due `collect` and the session. `current` is the project's entry in
    /// the cursor, `row` its row in the voice; the entry is marked as launching, and saved, right before the session
    /// starts: from there on a fall does not repeat it, before it does, as nothing happened.
    fn project(
        &self,
        day: &ProjectDay<'_>,
        current: &mut Map<String, Value>,
        row: &mut Map<String, Value>,
        save: &mut Save<'_>,
        tick: &TickContext<'_>,
    ) -> Result<(), Stop> {
        let (w, e, c) = (words(), &words().entry, &words().chronicler);
        let r = &c.row;
        let close = |current: &mut Map<String, Value>,
                     row: &mut Map<String, Value>,
                     outcome: &str,
                     reason: &str| {
            current.insert(e.outcome.clone(), json!(outcome));
            current.insert(e.reason.clone(), json!(reason));
            row.insert(r.action.clone(), json!(outcome));
            if !reason.is_empty() {
                row.insert(r.reason.clone(), json!(reason));
            }
        };
        let now = utc(tick.clock())?;
        let folder = day.folder.map(Path::new);
        let due = match self.moviola.due(day.project, folder, now) {
            Ok(due) => due,
            Err(error) => {
                close(current, row, &c.outcomes.due_error, &cut(&error));
                return Ok(());
            }
        };
        let reason = cut(&due.reason);
        row.insert(r.due.clone(), json!(due.due));
        row.insert(r.kind.clone(), json!(due.kind));
        row.insert(r.reason.clone(), json!(reason));
        if !due.due {
            close(current, row, &c.outcomes.not_due, &reason);
            return Ok(());
        }
        let Some(folder) = folder.filter(|folder| folder.is_dir()) else {
            let shown = day.folder.unwrap_or("-");
            let reason = w.reasons.no_folder.replace("{folder}", shown);
            close(current, row, &c.outcomes.launch_error, &cut(&reason));
            return Ok(());
        };
        let facts = match self.moviola.collect(day.project, folder, now) {
            Ok(facts) => facts,
            Err(error) => {
                close(current, row, &c.outcomes.collect_error, &cut(&error));
                return Ok(());
            }
        };
        let mut facts_text = ascii_json(&facts);
        let length = facts_text.chars().count();
        if length > c.collect_max {
            facts_text = format!(
                "(too large for the prompt: {length} characters; run `{BIN_NAME} moviola collect --project {}` \
                 yourself)",
                day.project
            );
        }
        let spec_file = spec_file(day.home, day.operation.spec.as_deref());
        let spec = match std::fs::read_to_string(&spec_file) {
            Ok(spec) => spec,
            Err(error) => {
                let reason = w
                    .reasons
                    .spec_unreadable
                    .replace("{file}", &spec_file.display().to_string())
                    .replace("{error}", &error.to_string());
                close(current, row, &c.outcomes.launch_error, &cut(&reason));
                return Ok(());
            }
        };
        let request = match self.request(day, folder, &spec, &due, &facts_text, tick.now()) {
            Ok(request) => request,
            Err(error) => {
                close(current, row, &c.outcomes.launch_error, &cut(&error));
                return Ok(());
            }
        };
        // D1: `due` and `collect` take time, so the lock is renewed right before the project is marked as launching,
        // which a new controller skips; outside the launch's error handling, so a lost lock ends the tick.
        tick.guard()?;
        current.insert(e.outcome.clone(), json!(c.outcomes.launching));
        save(current)?;
        match self.surface.launch(&request) {
            Ok(receipt) => {
                let receipt = StepReceipt::of(&receipt);
                let v = &w.voices;
                current.insert(e.outcome.clone(), json!(c.outcomes.launched));
                for map in [&mut *current, &mut *row] {
                    map.insert(v.adapter.clone(), json!(receipt.adapter));
                    map.insert(v.session.clone(), json!(receipt.session));
                    map.insert(v.log.clone(), json!(receipt.log));
                }
                row.insert(r.action.clone(), json!(c.outcomes.launched));
                row.insert(
                    r.model.clone(),
                    json!(request.model.as_ref().map(ModelId::as_str)),
                );
                row.insert(
                    r.effort.clone(),
                    json!(request.effort.as_ref().map(Effort::as_str)),
                );
            }
            // The session may exist already, or nothing started: either way it is not repeated today.
            Err(error) => close(
                current,
                row,
                &c.outcomes.launch_error,
                &cut(&error.to_string()),
            ),
        }
        Ok(())
    }

    /// The session's request: its label, the project's folder, the prompt, and the agent with the operation's model
    /// and effort over the role's.
    fn request(
        &self,
        day: &ProjectDay<'_>,
        folder: &Path,
        spec: &str,
        due: &Due,
        facts: &str,
        now: f64,
    ) -> Result<LaunchRequest, String> {
        let model = match &day.operation.model {
            Some(model) => Some(ModelId::parse(model).map_err(|error| error.to_string())?),
            None => self.agent.model.clone(),
        };
        let effort = match &day.operation.effort {
            Some(effort) => Some(Effort::parse(effort).map_err(|error| error.to_string())?),
            None => self.agent.effort,
        };
        let prompt = prompt(&PromptParts {
            project: day.project,
            folder: day.folder.unwrap_or_default(),
            spec,
            due,
            facts,
            model: model.as_ref().map(ModelId::as_str),
            effort: effort.as_ref().map(Effort::as_str),
            t: &iso(now),
        });
        let label = format!("{}{}", words().chronicler.label, day.project);
        Ok(
            LaunchRequest::new(self.agent.service, &label, folder, &prompt)
                .map_err(|error| error.to_string())?
                .model(model)
                .effort(effort),
        )
    }
}

/// One project of the day.
struct ProjectDay<'a> {
    project: &'a str,
    folder: Option<&'a str>,
    operation: &'a Operation,
    home: Option<&'a Path>,
}

fn utc(secs: f64) -> Result<DateTime<Utc>, Stop> {
    WallTime::from_unix_secs_f64(secs)
        .and_then(|at| DateTime::from_timestamp_micros(at.unix_micros()))
        .ok_or_else(|| Stop::Failed(format!("no instant for {secs}")))
}

/// The chronicler's specification: the operation's, else the format's, relative to the regia's home.
fn spec_file(home: Option<&Path>, spec: Option<&str>) -> PathBuf {
    let spec = Path::new(spec.unwrap_or(&words().chronicler.spec));
    home.map_or_else(|| spec.to_path_buf(), |home| home.join(spec))
}

/// `value` as compact JSON with every character past ASCII escaped, as Python's `json.dumps(value,
/// ensure_ascii=True, separators=(",", ":"))` writes it.
#[must_use]
pub fn ascii_json(value: &Value) -> String {
    let text = serde_json::to_string(value).unwrap_or_default();
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() && c != '\u{7f}' {
            out.push(c);
        } else {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    out
}

/// What the chronicler's prompt is made of: the project and its folder, the specification, what `due` and
/// `collect` said at the launch (`collect`'s JSON, or the sentence that takes its place), the model and effort of
/// the session, and the instant of the tick.
pub struct PromptParts<'a> {
    pub project: &'a str,
    pub folder: &'a str,
    pub spec: &'a str,
    pub due: &'a Due,
    pub facts: &'a str,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    pub t: &'a str,
}

/// The prompt of the chronicler's session: the prototype's `costruisci_prompt_cronista`, in English and with the
/// product's commands (#493). It is text for agents: it names the product's commands, never the prototype's, and
/// says which of the specification's phases the product does not have. It asks for `in_breve` as the
/// specification does (#430 of the dossier), since it is the first text a reader without context sees.
#[must_use]
pub fn prompt(parts: &PromptParts<'_>) -> String {
    let p = &words().chronicler.prompt;
    let PromptParts {
        project,
        folder,
        spec,
        due,
        facts,
        model,
        effort,
        t,
    } = parts;
    let (model, effort) = (model.unwrap_or("-"), effort.unwrap_or("-"));
    let moviola = |command: &str| format!("`{BIN_NAME} moviola {command} --project {project}`");
    format!(
        "You are the CHRONICLER of the {PRODUCT_NAME} on the project \"{project}\" (folder {folder}), started by the \
         resident controller ({t}): nobody follows you in chat and nobody can answer. Use the {PRODUCT_NAME} skill.\n\n\
         The parameters of this session:\n\
         - project: {project}\n\
         - the project's folder: {folder}\n\
         - the model and effort you were launched with: {model} / {effort} (the model goes in `{author_model}`)\n\n\
         The limits, in short (the specification below says them in full): write only in the project's moviola \
         (`{moviola_folder}`), and only with `{BIN_NAME} moviola record`. Never touch the tracker, the reports \
         (`{reports}`), `{state}` or `{decisions}`. No stash, checkout or reset, and no papercuts: the global \
         instructions on commits and pushes do **not** apply here. Commit and push only in the last phase, with \
         {commit}, which commits and pushes the moviola's files alone.\n\n\
         Write `{in_brief}` in every snapshot: two to four sentences for a reader without context, who has opened no \
         issue and knows none of the internal names, saying what changed for the project and where it stands. If \
         there is nothing to say, leave the field out: never an empty string.\n\n\
         The specification names the prototype's commands: use the product's instead, {due_command}, \
         {consolidate}, {collect}, `{BIN_NAME} moviola record milestone` and `{BIN_NAME} moviola record direction` \
         (each with `--project {project}`) and {commit}. The product has no `sync` and no `build`: skip those \
         phases, and version the moviola with {commit} instead of git by hand.\n\n\
         # The chronicler's specification\n\n\
         {spec}\n\n\
         # What the controller saw ({t})\n\n\
         {due_command} says the snapshot is due (run it again anyway, as the first phase):\n\
         {due_json}\n\n\
         {collect} at the launch (pointers only; run it again yourself after {consolidate}):\n\
         {facts}\n",
        author_model = p.author_model,
        moviola_folder = p.moviola,
        reports = p.reports,
        state = engine_words().dossier.state_file,
        decisions = p.decisions,
        in_brief = p.in_brief,
        commit = moviola("commit"),
        due_command = moviola("due"),
        consolidate = moviola("consolidate"),
        collect = moviola("collect"),
        spec = spec.trim(),
        due_json = ascii_json(&due.json()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_json_escapes_what_is_past_ascii_as_python_does() {
        let value = json!({"b": "caff\u{e8} \u{1f600}", "a": [1, null, true], "c": "\u{7f}"});
        assert_eq!(
            ascii_json(&value),
            r#"{"a":[1,null,true],"b":"caff\u00e8 \ud83d\ude00","c":"\u007f"}"#
        );
    }

    #[test]
    fn the_spec_is_the_operation_s_else_the_format_s_under_the_home() {
        let home = Path::new("home");
        assert_eq!(
            spec_file(Some(home), None),
            home.join(&words().chronicler.spec)
        );
        assert_eq!(
            spec_file(Some(home), Some("other.md")),
            home.join("other.md")
        );
        assert_eq!(spec_file(None, Some("other.md")), PathBuf::from("other.md"));
    }
}
