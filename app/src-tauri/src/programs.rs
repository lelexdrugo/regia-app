//! The programs the app starts, as the owner confirmed them (threat model T06, V13): the check of `regia-exec`, turned
//! on before anything starts, the system's question when a program is new, moved or replaced, and the settings' area
//! that shows them and asks again. The webview gets the paths to show, and never sends one.
//!
//! - **At the start** the check goes on with the file's confirmations (`main`, before the window and the controller).
//!   One question then lists every program to confirm, from a thread of its own: the controller does not wait for it,
//!   and its rounds meet a refused start with its reason until the yes; the brief waits for the answer.
//! - **Before an owner's gesture** that starts a program (a session, the controller, the dailies' chat) the survey
//!   runs again, and a program that changed since the last question is asked about: a file replaced while the app runs
//!   is asked, never started unseen. A program the owner already said no to, as it is, is not asked again.
//! - **The area**: `get_programs` shows the six programs, with their paths, state and last refusal; its button,
//!   `confirm_programs`, asks again whatever was said before. Neither takes an argument.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use regia_exec::Program;
use regia_exec::confirmed::{Change, Confirmed, Fingerprint, Refusal};
use regia_i18n::Catalog;
use regia_runtime::programs::{self, Asked, Confirmations, Seen, Standing};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};

use crate::controller::{Confirm, Native};
use crate::settings::Store;

/// What a program is, for the area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ProgramState {
    Confirmed,
    ToConfirm,
    NotFound,
}

/// What changed since the owner's yes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ProgramChange {
    New,
    Moved,
    Replaced,
}

impl ProgramChange {
    pub fn of(change: &Change) -> ProgramChange {
        match change {
            Change::New => ProgramChange::New,
            Change::Moved { .. } => ProgramChange::Moved,
            Change::Replaced => ProgramChange::Replaced,
        }
    }
}

/// One program of the area: its name, where it is, its state, and its last refused start since the app started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ProgramView {
    pub name: String,
    pub path: Option<String>,
    pub state: ProgramState,
    pub change: Option<ProgramChange>,
    /// The confirmed path, when it is another one.
    pub from: Option<String>,
    /// Why it was not found.
    pub missing: Option<String>,
    /// The last refused start, as an instant in UTC.
    pub refused_at: Option<String>,
}

/// The area of the programs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ProgramsView {
    pub programs: Vec<ProgramView>,
    /// The confirmations' file does not read: everything is asked again.
    pub unreadable: bool,
}

/// What the button did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ProgramsOutcome {
    /// Nothing to confirm: no question.
    Nothing,
    Confirmed,
    /// The system had no yes: nothing was written.
    Declined,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ProgramsAnswer {
    pub outcome: ProgramsOutcome,
    pub programs: ProgramsView,
}

/// What the area needs of the machine. A test's stand-in resolves its own files and keeps what the check would hold.
pub trait ProgramsSource: Send + Sync {
    /// The folder of the confirmations' file.
    fn dir(&self) -> Option<PathBuf>;
    /// Each program, resolved as the crates resolve it, judged against `confirmed`.
    fn survey(&self, confirmed: &[Confirmed]) -> Vec<Seen>;
    /// The check holds these from now on: the machine's is the check of `regia-exec`.
    fn trust(&self, confirmed: &[Confirmed]);
    /// The check's last refusal of each program.
    fn refusals(&self) -> Vec<Refusal>;
}

/// This machine's: the user's configuration folder (a smoke run's own), `Pin::resolve`, and the check of `regia-exec`,
/// which [`Programs::of_this_machine`] turns on.
pub struct MachinePrograms {
    pub dir: Option<PathBuf>,
}

impl ProgramsSource for MachinePrograms {
    fn dir(&self) -> Option<PathBuf> {
        self.dir.clone()
    }

    fn survey(&self, confirmed: &[Confirmed]) -> Vec<Seen> {
        programs::survey(confirmed)
    }

    fn trust(&self, confirmed: &[Confirmed]) {
        regia_exec::confirmed::require(confirmed.to_vec());
    }

    fn refusals(&self) -> Vec<Refusal> {
        regia_exec::confirmed::refusals()
    }
}

struct Inner {
    confirmed: Vec<Confirmed>,
    unreadable: bool,
    /// What a question already asked about in this run: the program, its path and its file.
    asked: HashSet<(Program, PathBuf, Fingerprint)>,
}

/// The programs of the app, managed by Tauri.
pub struct Programs {
    source: Arc<dyn ProgramsSource>,
    inner: Mutex<Inner>,
    /// One question at a time.
    asking: Mutex<()>,
    /// The question of the start has its answer, or there was none to ask.
    settled: (Mutex<bool>, Condvar),
    /// In place of the system's dialog: a smoke run's, which says yes, or a test's.
    confirm: Option<Arc<dyn Confirm>>,
}

impl Programs {
    pub fn new(source: Arc<dyn ProgramsSource>, read: Confirmations) -> Programs {
        Programs {
            source,
            inner: Mutex::new(Inner {
                confirmed: read.confirmed,
                unreadable: read.unreadable,
                asked: HashSet::new(),
            }),
            asking: Mutex::new(()),
            settled: (Mutex::new(false), Condvar::new()),
            confirm: None,
        }
    }

    /// This machine's, with the check of `regia-exec` turned on: from here on only a confirmed program starts in this
    /// process. Called once, by `main`, before anything can start a program.
    pub fn of_this_machine(dir: Option<PathBuf>) -> Programs {
        let read = programs::arm(dir.as_deref());
        Programs::new(Arc::new(MachinePrograms { dir }), read)
    }

    /// The questions answered by `confirm` instead of the system's dialog.
    #[cfg(any(test, feature = "smoke"))]
    pub fn with_confirm(mut self, confirm: Arc<dyn Confirm>) -> Programs {
        self.confirm = Some(confirm);
        self
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The system's dialog, or the answer this was given in its place.
    pub fn confirm_of<R: Runtime>(&self, app: &AppHandle<R>) -> Arc<dyn Confirm> {
        self.confirm
            .clone()
            .unwrap_or_else(|| Arc::new(Native { app: app.clone() }))
    }

    /// The starts the check refused since the app turned it on, the last one of each program: what the console
    /// shows, without surveying the programs.
    pub fn refused(&self) -> Vec<programs::Refused> {
        programs::refused(&self.source.refusals())
    }

    /// Whether the questions go to the system's dialog, which waits for the owner.
    pub fn asks_the_system(&self) -> bool {
        self.confirm.is_none()
    }

    /// The area, from a survey made now.
    pub fn view(&self) -> ProgramsView {
        let (confirmed, unreadable) = {
            let inner = self.lock();
            (inner.confirmed.clone(), inner.unreadable)
        };
        let refusals = self.source.refusals();
        let seen = self.source.survey(&confirmed);
        ProgramsView {
            programs: seen.iter().map(|item| row(item, &refusals)).collect(),
            unreadable,
        }
    }

    /// Asks the owner to confirm every program to confirm, in one question; with `only_new`, only when one of them
    /// changed since the last question of this run. A yes is written, then held by the check.
    ///
    /// # Errors
    ///
    /// The yes could not be kept: nothing is confirmed then.
    pub fn ask(
        &self,
        confirm: &dyn Confirm,
        catalog: &Catalog,
        only_new: bool,
    ) -> Result<Asked, String> {
        let _one = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        let confirmed = self.lock().confirmed.clone();
        let seen = self.source.survey(&confirmed);
        let keys: Vec<_> = seen
            .iter()
            .filter(|item| item.to_confirm())
            .filter_map(Seen::key)
            .collect();
        {
            let mut inner = self.lock();
            if keys.is_empty() || (only_new && keys.iter().all(|key| inner.asked.contains(key))) {
                return Ok(Asked::Nothing);
            }
            inner.asked.extend(keys);
        }
        let dir = self.source.dir();
        let asked = programs::ask_and_keep(
            dir.as_deref(),
            &confirmed,
            &seen,
            catalog,
            &|title, text| confirm.confirm(title, text),
        )?;
        if let Asked::Yes(after) = &asked {
            self.source.trust(after);
            let mut inner = self.lock();
            inner.confirmed = after.clone();
            inner.unreadable = false;
        }
        Ok(asked)
    }

    /// Before an owner's gesture that starts a program: a question only for what changed since the last one. Whatever
    /// it answers the gesture goes on, and the check refuses what stays unconfirmed, with its reason.
    pub fn before_gesture(&self, confirm: &dyn Confirm, catalog: &Catalog) {
        if let Err(error) = self.ask(confirm, catalog, true) {
            eprintln!("programs: {error}");
        }
    }

    /// The question of the start has had its answer.
    pub fn settle(&self) {
        *self
            .settled
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = true;
        self.settled.1.notify_all();
    }

    /// Waits, at most `limit`, for the answer to the question of the start.
    pub fn wait_settled(&self, limit: Duration) {
        let settled = self
            .settled
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let _ = self
            .settled
            .1
            .wait_timeout_while(settled, limit, |settled| !*settled);
    }
}

fn instant(refusal: &Refusal) -> String {
    programs::utc(refusal.at)
}

fn row(item: &Seen, refusals: &[Refusal]) -> ProgramView {
    let (state, change, from) = match &item.standing {
        Standing::Confirmed => (ProgramState::Confirmed, None, None),
        Standing::NotFound => (ProgramState::NotFound, None, None),
        Standing::ToConfirm(Change::New) => {
            (ProgramState::ToConfirm, Some(ProgramChange::New), None)
        }
        Standing::ToConfirm(Change::Moved { from }) => (
            ProgramState::ToConfirm,
            Some(ProgramChange::Moved),
            Some(programs::shown(from)),
        ),
        Standing::ToConfirm(Change::Replaced) => {
            (ProgramState::ToConfirm, Some(ProgramChange::Replaced), None)
        }
    };
    ProgramView {
        name: item.program.name().to_owned(),
        path: item.path().map(programs::shown),
        state,
        change,
        from,
        missing: item.missing.as_deref().map(regia_core::text::normalize),
        refused_at: refusals
            .iter()
            .find(|refusal| refusal.program == item.program)
            .map(instant),
    }
}

/// The question of the start, once the window is up: from a thread of its own when it goes to the system's dialog,
/// which waits for the owner and is shown by the main thread; at once with a smoke run's answer. The brief waits for
/// it; the controller does not.
pub fn ask_at_start<R: Runtime>(app: &AppHandle<R>) {
    let ask = |app: &AppHandle<R>| {
        let programs = app.state::<Programs>();
        let catalog = Catalog::new(app.state::<Store>().load().speaks());
        let confirm = programs.confirm_of(app);
        if let Err(error) = programs.ask(confirm.as_ref(), &catalog, false) {
            eprintln!("programs: {error}");
        }
        programs.settle();
    };
    if app.state::<Programs>().asks_the_system() {
        let app = app.clone();
        std::thread::spawn(move || ask(&app));
    } else {
        ask(app);
    }
}

/// The six programs, their paths and their state. Off the main thread: it looks for each program.
#[tauri::command(async)]
pub fn get_programs(programs: State<'_, Programs>) -> ProgramsView {
    programs.view()
}

/// The button of the area: one question of the system for every program to confirm, whatever was said before, then
/// the area again. Off the main thread: the question waits for the owner.
#[tauri::command(async)]
pub fn confirm_programs<R: Runtime>(
    app: AppHandle<R>,
    programs: State<'_, Programs>,
    store: State<'_, Store>,
) -> Result<ProgramsAnswer, String> {
    let confirm = programs.confirm_of(&app);
    let asked = programs.ask(
        confirm.as_ref(),
        &Catalog::new(store.load().speaks()),
        false,
    )?;
    Ok(ProgramsAnswer {
        outcome: match asked {
            Asked::Nothing => ProgramsOutcome::Nothing,
            Asked::Yes(_) => ProgramsOutcome::Confirmed,
            Asked::No => ProgramsOutcome::Declined,
        },
        programs: programs.view(),
    })
}

/// Where a test's programs are: a folder under `target/`, never the machine's.
#[cfg(test)]
pub mod tests {
    use std::fs;
    use std::path::Path;

    use regia_exec::{ExecError, Pin};
    use regia_i18n::Language;

    use super::*;
    use crate::controller::tests::Answer;

    /// The test's programs: copies of this test binary in a folder of its own; the check is a list it keeps.
    pub struct Fakes {
        pub dir: PathBuf,
        pub trusted: Mutex<Vec<Vec<Confirmed>>>,
    }

    impl Fakes {
        pub fn new(label: &str) -> Arc<Fakes> {
            let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/test-settings/programs")
                .join(label);
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("bin")).unwrap();
            for program in [Program::Gh, Program::Git] {
                fs::copy(std::env::current_exe().unwrap(), Fakes::path(&dir, program)).unwrap();
            }
            Arc::new(Fakes {
                dir,
                trusted: Mutex::new(Vec::new()),
            })
        }

        fn path(dir: &Path, program: Program) -> PathBuf {
            dir.join("bin").join(format!(
                "{}{}",
                program.name(),
                std::env::consts::EXE_SUFFIX
            ))
        }

        pub fn program(&self, program: Program) -> PathBuf {
            Fakes::path(&self.dir, program)
        }
    }

    impl ProgramsSource for Fakes {
        fn dir(&self) -> Option<PathBuf> {
            Some(self.dir.join("config"))
        }

        fn survey(&self, confirmed: &[Confirmed]) -> Vec<Seen> {
            programs::survey_with(
                &|program| {
                    let path = self.program(program);
                    if path.is_file() {
                        Pin::at(program, &path)
                    } else {
                        Err(ExecError::NotFound {
                            program,
                            variable: program.env_name(),
                        })
                    }
                },
                confirmed,
            )
        }

        fn trust(&self, confirmed: &[Confirmed]) {
            self.trusted.lock().unwrap().push(confirmed.to_vec());
        }

        fn refusals(&self) -> Vec<Refusal> {
            Vec::new()
        }
    }

    /// Programs a test about something else does not look at: nothing to confirm is found.
    pub fn quiet() -> Programs {
        struct Nothing;
        impl ProgramsSource for Nothing {
            fn dir(&self) -> Option<PathBuf> {
                None
            }
            fn survey(&self, confirmed: &[Confirmed]) -> Vec<Seen> {
                programs::survey_with(
                    &|program| {
                        Err(ExecError::NotFound {
                            program,
                            variable: program.env_name(),
                        })
                    },
                    confirmed,
                )
            }
            fn trust(&self, _confirmed: &[Confirmed]) {}
            fn refusals(&self) -> Vec<Refusal> {
                Vec::new()
            }
        }
        let programs = Programs::new(Arc::new(Nothing), Confirmations::default())
            .with_confirm(Answer::new(false));
        programs.settle();
        programs
    }

    fn catalog() -> Catalog {
        Catalog::new(Language::En)
    }

    /// V26 (threat model §3.8): without the system's yes nothing is confirmed, the file is not written and the check
    /// holds nothing new; with it the file holds the files the question showed, and the check holds them too. The
    /// question is the core's own text, with each program to confirm and its path.
    #[test]
    fn a_program_is_confirmed_only_after_the_native_yes() {
        let fakes = Fakes::new("yes");
        let answer = Answer::new(false);
        let programs =
            Programs::new(fakes.clone(), Confirmations::default()).with_confirm(answer.clone());
        let view = programs.view();
        assert_eq!(
            view.programs
                .iter()
                .map(|row| (row.name.as_str(), row.state))
                .collect::<Vec<_>>()[..3],
            [
                ("gh", ProgramState::ToConfirm),
                ("git", ProgramState::ToConfirm),
                ("python", ProgramState::NotFound)
            ]
        );
        assert_eq!(
            programs.ask(answer.as_ref(), &catalog(), false),
            Ok(Asked::No)
        );
        let config = fakes.dir.join("config");
        assert!(!config.join(programs::FILE).exists(), "a no writes nothing");
        assert!(fakes.trusted.lock().unwrap().is_empty());
        let question = answer.asked.lock().unwrap()[0].clone();
        let gh = programs::shown(&fakes.program(Program::Gh));
        assert!(
            question.contains(&gh) && question.contains("git"),
            "{question}"
        );

        answer.yes.store(true, std::sync::atomic::Ordering::SeqCst);
        let Ok(Asked::Yes(after)) = programs.ask(answer.as_ref(), &catalog(), false) else {
            panic!("the yes was not kept")
        };
        assert_eq!(programs::read(Some(&config)).confirmed, after);
        assert_eq!(*fakes.trusted.lock().unwrap(), vec![after]);
        assert!(
            programs
                .view()
                .programs
                .iter()
                .take(2)
                .all(|row| row.state == ProgramState::Confirmed)
        );
        assert_eq!(
            programs.ask(answer.as_ref(), &catalog(), false),
            Ok(Asked::Nothing),
            "nothing left to ask"
        );
        assert_eq!(answer.asked.lock().unwrap().len(), 2);
    }

    /// While the app runs a confirmed file is replaced: the next gesture asks about it, as the same path with a new
    /// file, once; after a no the next gesture asks nothing more about the same file, and the area's button does.
    #[test]
    fn a_file_replaced_while_the_app_runs_is_asked_before_the_next_gesture() {
        let fakes = Fakes::new("gesture");
        let answer = Answer::new(true);
        let programs =
            Programs::new(fakes.clone(), Confirmations::default()).with_confirm(answer.clone());
        programs.ask(answer.as_ref(), &catalog(), false).unwrap();
        programs.before_gesture(answer.as_ref(), &catalog());
        assert_eq!(answer.asked.lock().unwrap().len(), 1, "nothing changed");

        fs::write(fakes.program(Program::Gh), b"another file").unwrap();
        answer.yes.store(false, std::sync::atomic::Ordering::SeqCst);
        programs.before_gesture(answer.as_ref(), &catalog());
        let asked = answer.asked.lock().unwrap().clone();
        assert_eq!(asked.len(), 2);
        assert!(
            asked[1].contains(&catalog().message("settings-programs-change-replaced")),
            "{}",
            asked[1]
        );
        let row = programs.view().programs[0].clone();
        assert_eq!(
            (row.state, row.change),
            (ProgramState::ToConfirm, Some(ProgramChange::Replaced))
        );
        programs.before_gesture(answer.as_ref(), &catalog());
        assert_eq!(answer.asked.lock().unwrap().len(), 2, "not asked twice");
        assert_eq!(
            programs.ask(answer.as_ref(), &catalog(), false),
            Ok(Asked::No),
            "the button asks again"
        );
        assert_eq!(answer.asked.lock().unwrap().len(), 3);
    }

    /// The area never carries a path of the webview: it has no argument, and what it shows went through the core's
    /// normalization (threat model T19).
    #[test]
    fn the_area_shows_paths_made_visible() {
        let fakes = Fakes::new("visible");
        let programs = Programs::new(fakes.clone(), Confirmations::default());
        let row = programs.view().programs[0].clone();
        assert_eq!(
            row.path.as_deref(),
            Some(programs::shown(&fakes.program(Program::Gh)).as_str())
        );
        assert_eq!(row.change, Some(ProgramChange::New));
        assert!(row.refused_at.is_none());
    }
}
