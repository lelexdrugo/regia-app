//! The first project (#846): the way out of the guided setup for whoever has no project yet. Three questions, then the
//! desk project is made, the answers become an idea in its Inbox, and the deepening session opens on it.
//!
//! One command, `run_first_project_step`, whose steps are a closed list:
//!
//! - **look** reads the tracker. With a project there already nothing is to make, and the screen goes to «Leave an idea»;
//!   else it says what would be made, and where: the project, the folder, the idea.
//! - **choose_folder** opens the system's folder picker, from the core: a path never comes from the webview.
//! - **start** takes the three answers. The system's window says what will be written first (threat model §3.8); without
//!   a yes nothing is, on the tracker or on the disk. Then the desk is made as `project new` makes a project
//!   (`regia_runtime::project`), and the idea is left as «Leave an idea» leaves one, with its rule of the same words.
//!
//! What was made before something failed is kept here, never made again: the step run again goes on from there.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use regia_i18n::{Arg, Catalog};
use regia_runtime::idea::{checked, title_of};
use regia_runtime::project::{
    DeskPlan, Made, ProjectError, Standing, chosen_folder, proposed_folder, registry_folder,
};
use regia_runtime::setup::DeskProject;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime, State};

use super::{IdeaView, Sessions, confirm_of, lock};
use crate::controller::Confirm;
use crate::ipc::line;
use crate::settings::Store;

/// What the webview may ask: a closed list, with the owner's three answers and never a path.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum FirstProjectStep {
    /// Reads whether the tracker has a project, and what the first one needs.
    Look,
    /// Opens the system's folder picker, for a project still to make.
    ChooseFolder,
    /// The three answers: the system's window first, then the writes.
    Start(FirstAnswers),
}

/// The owner's three answers: what to work on, what to delegate, a name. Only the first must have words. Nothing else is
/// taken with them: a folder, for one, is refused.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FirstAnswers {
    pub work: String,
    pub delegate: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum FirstStanding {
    /// The first project can be made, or finished.
    Ready,
    /// The tracker has a project already: the idea goes there, and nothing is made.
    Exists,
    /// Nothing names the desk project: the setup's tracker step does.
    NoDesk,
    /// The agents' skill on this computer names the desk with an id no project can have.
    DeskUnusable,
}

/// What the tracker and this computer have for the first project, and what it would make.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FirstProjectView {
    pub standing: FirstStanding,
    /// The desk project's id.
    pub desk: Option<String>,
    /// The tracker, `owner/repo`.
    pub tracker: Option<String>,
    /// The desk's Objective, when it is on the tracker already: a run that stopped goes on from it.
    pub project: Option<u64>,
    /// The project's folder on this computer, on one line.
    pub folder: Option<String>,
    /// The folder is there, with its files.
    pub folder_ready: bool,
    /// The host app is on this computer: the folder is added there, and the conversation opens in it.
    pub host: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum FirstOutcome {
    /// Read, or the folder chosen: nothing was written.
    Shown,
    /// The system's window had no yes: nothing was written.
    Declined,
    /// The tracker got a project since it was read: nothing was written, and the view is the new one.
    Changed,
    /// Something failed before the idea was left: the view says what is there already.
    Stopped,
    /// The idea is in the project, with its session or why there is none.
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FirstProjectAnswer {
    pub outcome: FirstOutcome,
    pub view: FirstProjectView,
    /// Why it stopped, in the core's words.
    pub reason: Option<String>,
    /// What went wrong while the project was made, without stopping it.
    pub warnings: Vec<String>,
    /// The idea left, and its session.
    pub idea: Option<IdeaView>,
}

/// The system's folder picker. A test's stand-in answers by itself.
pub trait PickFolder: Send + Sync {
    /// The folder the owner chose, from a window that opens on `start`; `None` when they chose none.
    fn pick(&self, title: &str, start: &Path) -> Option<PathBuf>;
}

/// The system's, from the core and modal on the main window, as [`crate::controller::Native`] shows a question.
pub struct NativePicker<R: Runtime> {
    pub app: AppHandle<R>,
}

impl<R: Runtime> PickFolder for NativePicker<R> {
    fn pick(&self, title: &str, start: &Path) -> Option<PathBuf> {
        use tauri::Manager as _;
        let (sent, received) = std::sync::mpsc::channel();
        let window = self.app.get_webview_window("main");
        let (title, start) = (title.to_owned(), start.to_path_buf());
        self.app
            .run_on_main_thread(move || {
                let mut dialog = rfd::AsyncFileDialog::new()
                    .set_title(title)
                    .set_directory(start)
                    .set_can_create_directories(true);
                if let Some(window) = window
                    .as_ref()
                    .filter(|window| window.is_visible().unwrap_or(false))
                {
                    dialog = dialog.set_parent(window);
                }
                let picked = dialog.pick_folder();
                std::thread::spawn(move || {
                    let _ = sent.send(tauri::async_runtime::block_on(picked));
                });
            })
            .ok()?;
        let picked = received.recv().ok()??;
        Some(picked.path().to_path_buf())
    }
}

/// A smoke run's picker: no window opens, and no folder is chosen.
#[cfg(feature = "smoke")]
pub struct NoPicker;

#[cfg(feature = "smoke")]
impl PickFolder for NoPicker {
    fn pick(&self, _: &str, _: &Path) -> Option<PathBuf> {
        None
    }
}

/// The first project between two steps: it stays on the Rust side.
#[derive(Default)]
pub struct First {
    /// The folder the owner chose for the project to make.
    chosen: Option<PathBuf>,
    /// The project made in this run of the app, whose idea is still to leave or whose making stopped.
    made: Option<Made>,
    /// The folder of `made` is written.
    ready: bool,
    /// What the screen shows, which a yes is about.
    shown: Option<Shown>,
    /// This run of the app has made the first project and left its idea: there is a project, whatever a late list says.
    done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    desk: DeskProject,
    plan: DeskPlan,
    tracker: String,
}

/// How a step asks the owner: the system's windows, or a test's stand-ins.
pub struct Asks<'a> {
    pub confirm: &'a dyn Confirm,
    pub picker: &'a dyn PickFolder,
}

/// The idea in the owner's words, as they are: the name first, when there is one, and so the issue's title; what to
/// work on; then, after a line that says so, what to delegate.
fn words_of(answers: &FirstAnswers, catalog: &Catalog) -> String {
    let (work, delegate, name) = (
        answers.work.trim(),
        answers.delegate.trim(),
        answers.name.trim(),
    );
    let mut parts = Vec::new();
    if !name.is_empty() {
        parts.push(name.to_owned());
    }
    parts.push(work.to_owned());
    if !delegate.is_empty() {
        parts.push(format!(
            "{}\n{delegate}",
            catalog.message("first-idea-delegate")
        ));
    }
    format!("{}\n", parts.join("\n\n"))
}

/// The closest folder to `folder` that is there: where the picker opens.
fn nearest(folder: &str) -> PathBuf {
    Path::new(folder)
        .ancestors()
        .find(|at| at.is_dir())
        .map_or_else(PathBuf::new, Path::to_path_buf)
}

impl Sessions {
    /// One step of the first project, with the desk project `desk` as the setup knows it.
    ///
    /// # Errors
    ///
    /// A tracker that does not answer the look, answers without words, or a step before the look.
    pub fn first_step(
        &self,
        step: &FirstProjectStep,
        desk: Option<&str>,
        asks: &Asks<'_>,
        catalog: &Catalog,
    ) -> Result<FirstProjectAnswer, String> {
        let _one = lock(&self.opening);
        match step {
            FirstProjectStep::Look => self
                .look(desk, catalog)
                .map(|view| FirstProjectAnswer::of(FirstOutcome::Shown, view)),
            FirstProjectStep::ChooseFolder => {
                let shown = self.shown(desk, catalog)?;
                let view = self.choose(shown, asks.picker, catalog)?;
                Ok(FirstProjectAnswer::of(FirstOutcome::Shown, view))
            }
            FirstProjectStep::Start(answers) => {
                if title_of(&answers.work).is_none() {
                    return Err(catalog.message("first-work-missing"));
                }
                let text = words_of(answers, catalog);
                checked(&text).map_err(|error| error.to_string())?;
                let shown = self.shown(desk, catalog)?;
                self.start(&shown, &text, asks.confirm, catalog)
            }
        }
    }

    /// What the last look showed, for the same desk project.
    fn shown(&self, desk: Option<&str>, catalog: &Catalog) -> Result<Shown, String> {
        lock(&self.first)
            .shown
            .clone()
            .filter(|shown| desk == Some(shown.desk.as_str()))
            .ok_or_else(|| catalog.message("first-unread"))
    }

    fn look(&self, desk: Option<&str>, catalog: &Catalog) -> Result<FirstProjectView, String> {
        let nothing = |standing, desk: Option<&str>| FirstProjectView {
            standing,
            desk: desk.map(line),
            tracker: None,
            project: None,
            folder: None,
            folder_ready: false,
            host: self.host,
        };
        let Some(name) = desk else {
            return Ok(nothing(FirstStanding::NoDesk, None));
        };
        let Ok(desk) = DeskProject::parse(name) else {
            return Ok(nothing(FirstStanding::DeskUnusable, Some(name)));
        };
        let mut first = lock(&self.first);
        if first.done {
            return Ok(nothing(FirstStanding::Exists, Some(name)));
        }
        let folder = match (&first.chosen, self.machine.home()) {
            (Some(chosen), _) => chosen.clone(),
            (None, Some(home)) => proposed_folder(&home, desk.as_str()),
            (None, None) => return Err(catalog.message("first-no-home")),
        };
        let folder =
            registry_folder(&folder).ok_or_else(|| catalog.message("first-folder-unusable"))?;
        let (standing, tracker) = self.machine.first(&desk, first.made.as_ref(), &folder)?;
        match standing {
            Standing::Exists => {
                *first = First::default();
                Ok(FirstProjectView {
                    tracker: Some(line(&tracker)),
                    ..nothing(FirstStanding::Exists, Some(name))
                })
            }
            Standing::Desk(plan) => {
                let shown = Shown {
                    desk,
                    plan,
                    tracker,
                };
                first.shown = Some(shown.clone());
                Ok(self.first_view(&shown, first.ready))
            }
        }
    }

    fn first_view(&self, shown: &Shown, ready: bool) -> FirstProjectView {
        FirstProjectView {
            standing: FirstStanding::Ready,
            desk: Some(shown.desk.as_str().to_owned()),
            tracker: Some(line(&shown.tracker)),
            project: shown.plan.number(),
            folder: Some(line(shown.plan.folder())),
            folder_ready: ready,
            host: self.host,
        }
    }

    /// Another folder for the project to make. One that is on the tracker already keeps the folder of its registry.
    fn choose(
        &self,
        mut shown: Shown,
        picker: &dyn PickFolder,
        catalog: &Catalog,
    ) -> Result<FirstProjectView, String> {
        if let DeskPlan::Create { folder } = &shown.plan
            && let Some(picked) =
                picker.pick(&catalog.message("first-folder-pick"), &nearest(folder))
        {
            let chosen = chosen_folder(&picked, shown.desk.as_str());
            let folder =
                registry_folder(&chosen).ok_or_else(|| catalog.message("first-folder-unusable"))?;
            shown.plan = DeskPlan::Create { folder };
            let mut first = lock(&self.first);
            first.chosen = Some(chosen);
            first.shown = Some(shown.clone());
        }
        let ready = lock(&self.first).ready;
        Ok(self.first_view(&shown, ready))
    }

    /// The question, then the project, the idea and its session.
    fn start(
        &self,
        shown: &Shown,
        text: &str,
        confirm: &dyn Confirm,
        catalog: &Catalog,
    ) -> Result<FirstProjectAnswer, String> {
        let ready = lock(&self.first).ready;
        let (title, question) = self.question(shown, text, catalog);
        if !confirm.confirm(&title, &question) {
            return Ok(FirstProjectAnswer::of(
                FirstOutcome::Declined,
                self.first_view(shown, ready),
            ));
        }
        let mut warnings = Vec::new();
        let made = self
            .machine
            .ready(&shown.desk, &shown.plan, catalog, &mut |warning| {
                warnings.push(line(warning));
            });
        let stopped = |made: Option<Made>, ready: bool, reason: String, warnings: Vec<String>| {
            let mut first = lock(&self.first);
            let plan = made.as_ref().map_or_else(
                || shown.plan.clone(),
                |made| DeskPlan::Complete {
                    number: made.number,
                    folder: shown.plan.folder().to_owned(),
                },
            );
            let shown = Shown {
                plan,
                ..shown.clone()
            };
            let view = self.first_view(&shown, ready);
            first.made = made.or(first.made.take());
            first.ready = ready;
            first.shown = Some(shown);
            FirstProjectAnswer {
                reason: Some(line(&reason)),
                warnings,
                ..FirstProjectAnswer::of(FirstOutcome::Stopped, view)
            }
        };
        let made = match made {
            Ok(made) => made,
            Err(ProjectError::Changed) => {
                let view = self.look(Some(shown.desk.as_str()), catalog)?;
                return Ok(FirstProjectAnswer::of(FirstOutcome::Changed, view));
            }
            Err(ProjectError::After { number, reason }) => {
                let made = Made {
                    number,
                    folder: Some(shown.plan.folder().to_owned()),
                };
                return Ok(stopped(Some(made), false, reason, warnings));
            }
            Err(error) => return Ok(stopped(None, ready, error.to_string(), warnings)),
        };
        match self.leave_in(
            shown.desk.as_str(),
            Some(&made),
            text,
            true,
            confirm,
            catalog,
        ) {
            Err(reason) => Ok(stopped(Some(made), true, reason, warnings)),
            Ok(idea) => {
                // Done: from here on there is a project, also for a tracker's list that does not show it yet.
                *lock(&self.first) = First {
                    done: true,
                    ..First::default()
                };
                let shown = Shown {
                    plan: DeskPlan::Complete {
                        number: made.number,
                        folder: shown.plan.folder().to_owned(),
                    },
                    ..shown.clone()
                };
                Ok(FirstProjectAnswer {
                    warnings,
                    idea: Some(idea),
                    ..FirstProjectAnswer::of(FirstOutcome::Done, self.first_view(&shown, true))
                })
            }
        }
    }

    /// The system's window before anything is written: its title, and what will be made, a line each.
    fn question(&self, shown: &Shown, text: &str, catalog: &Catalog) -> (String, String) {
        let (desk, tracker) = (shown.desk.as_str(), line(&shown.tracker));
        let project = match shown.plan.number() {
            None => catalog.message_args(
                "first-confirm-project",
                &[("desk", Arg::Text(desk)), ("repo", Arg::Text(&tracker))],
            ),
            Some(number) => catalog.message_args(
                "first-confirm-project-there",
                &[
                    ("desk", Arg::Text(desk)),
                    ("n", Arg::Text(&number.to_string())),
                ],
            ),
        };
        let mut lines = vec![
            catalog.message("first-confirm-intro"),
            project,
            catalog.message_with("first-confirm-folder", "path", &line(shown.plan.folder())),
            catalog.message_with(
                "first-confirm-idea",
                "title",
                &line(&title_of(text).unwrap_or_default()),
            ),
        ];
        if self.host {
            lines.push(catalog.message("first-confirm-host"));
        }
        lines.push(String::new());
        lines.push(catalog.message("first-confirm-after"));
        (catalog.message("first-confirm-title"), lines.join("\n"))
    }
}

impl FirstProjectAnswer {
    fn of(outcome: FirstOutcome, view: FirstProjectView) -> FirstProjectAnswer {
        FirstProjectAnswer {
            outcome,
            view,
            reason: None,
            warnings: Vec::new(),
            idea: None,
        }
    }
}

/// A step of the first project (threat model §3.4): a value of a closed list, the owner's answers and no path. The desk
/// project's id is the setup's, never the webview's. Off the main thread: the windows wait for the owner, and the writes
/// for gh.
#[tauri::command(async, rename_all = "snake_case")]
pub fn run_first_project_step<R: Runtime>(
    app: AppHandle<R>,
    sessions: State<'_, Sessions>,
    setup: State<'_, crate::setup::Setup>,
    store: State<'_, Store>,
    programs: State<'_, crate::programs::Programs>,
    step: FirstProjectStep,
) -> Result<FirstProjectAnswer, String> {
    let catalog = Catalog::new(store.load().speaks());
    if matches!(step, FirstProjectStep::Start(_)) {
        // It ends in a session: an agent replaced since the last question is asked about first (threat model T06).
        programs.before_gesture(programs.confirm_of(&app).as_ref(), &catalog);
    }
    let picker: Arc<dyn PickFolder> = sessions
        .picker
        .clone()
        .unwrap_or_else(|| Arc::new(NativePicker { app: app.clone() }));
    let confirm = confirm_of(&sessions, app);
    let asks = Asks {
        confirm: confirm.as_ref(),
        picker: picker.as_ref(),
    };
    sessions.first_step(&step, setup.desk().as_deref(), &asks, &catalog)
}

#[cfg(test)]
mod tests;
