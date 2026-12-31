//! The setup's commands on machines of the tests' own, under `target/`: never the user's home, gh or configuration.
//! The plan comes from a port answered from memory, in place of gh, whose writes a test never reaches: what applying
//! writes is the engine's, proven against `regia init apply` by `regia-conformance`'s `setup_cross`.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use regia_core::init::{
    GhUser, InitError, InitReads, InitWrite, InitWrites, ProjectNode, RepoFacts, WriteAnswer,
};
use regia_exec::{ExecError, Pin, Program};

use super::*;
use crate::controller::tests::Answer;

/// A machine of the test's own under `target/`, empty: no home, no state, no configuration yet.
pub fn machine(name: &str) -> Machine {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-setup")
        .join(name);
    let _ = fs::remove_dir_all(&root);
    Machine {
        home: Some(root.join("home")),
        state_dir: Some(root.join("state")),
        config_dir: Some(root.join("config")),
        regia_home: None,
    }
}

/// GitHub as a port answers it from memory: `gh` signed in as `example` with the scopes the setup needs, and neither
/// the repo nor a Project. A write is never reached.
struct Empty;

impl InitReads for Empty {
    fn user(&mut self) -> Result<GhUser, InitError> {
        Ok(GhUser {
            login: "example".into(),
            scopes: Some(BTreeSet::from(["repo".into(), "project".into()])),
        })
    }
    fn repository(&mut self, _owner: &str, _repo: &str) -> Result<RepoFacts, InitError> {
        Err(InitError::Gh {
            said: regia_core::init::GhSaid::Text("HTTP 404: Not Found".into()),
            not_found: true,
        })
    }
    fn projects(&mut self, _owner: &str) -> Result<Option<Vec<ProjectNode>>, InitError> {
        Ok(Some(Vec::new()))
    }
    fn label_names(&mut self, _owner: &str, _repo: &str) -> Result<BTreeSet<String>, InitError> {
        Ok(BTreeSet::new())
    }
    fn calls(&self) -> Vec<String> {
        Vec::new()
    }
}

impl InitWrites for Empty {
    fn write(&mut self, write: &InitWrite) -> Result<WriteAnswer, InitError> {
        unreachable!("a test of the app writes nothing to the tracker: {write:?}")
    }
}

/// The setup on `machine`, with `gh` found when `gh` says so, its plan from [`Empty`].
pub struct Stand {
    machine: Machine,
    gh: bool,
    port: Mutex<Empty>,
}

impl Stand {
    fn new(machine: Machine, gh: bool) -> Stand {
        Stand {
            machine,
            gh,
            port: Mutex::new(Empty),
        }
    }
}

impl SetupSource for Stand {
    fn configured(&self) -> bool {
        configured_on(&self.machine)
    }

    fn machine(&self) -> Machine {
        self.machine.clone()
    }

    fn read(&self, desk: Option<&DeskProject>, catalog: &Catalog) -> Read {
        // A found gh is this test's own executable: the port answers in its place, and nothing starts.
        let gh = self.gh;
        let resolve = move |program: Program| {
            if gh && program == Program::Gh {
                Pin::at(program, &std::env::current_exe().unwrap())
            } else {
                Err(ExecError::NotFound {
                    program,
                    variable: program.env_name(),
                })
            }
        };
        let mut port = self.port.lock().unwrap();
        Read::State(Box::new(engine::read_state_with(
            &self.machine,
            &mut *port,
            &resolve,
            desk,
            catalog,
        )))
    }

    fn act(
        &self,
        action: &Action,
        shown: &SetupState,
        catalog: &Catalog,
    ) -> Result<engine::Acted, ActError> {
        let mut port = self.port.lock().unwrap();
        engine::act_with(action, shown, &self.machine, &mut *port, catalog)
    }
}

/// A stand-in whose gh the owner has not confirmed.
struct Unconfirmed;

impl SetupSource for Unconfirmed {
    fn configured(&self) -> bool {
        false
    }
    fn machine(&self) -> Machine {
        Machine::default()
    }
    fn read(&self, _desk: Option<&DeskProject>, _catalog: &Catalog) -> Read {
        Read::Unconfirmed(Change::New)
    }
    fn act(
        &self,
        _action: &Action,
        _shown: &SetupState,
        _catalog: &Catalog,
    ) -> Result<engine::Acted, ActError> {
        unreachable!("nothing is held to act on")
    }
}

/// A test's setup about something else: a machine of its own with no gh, whose window says no.
pub fn quiet() -> Setup {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let name = format!("quiet-{}", NEXT.fetch_add(1, Ordering::SeqCst));
    Setup::new(Arc::new(Stand::new(machine(&name), false))).with_confirm(Answer::new(false))
}

fn step(view: &SetupView, id: SetupStepName) -> &SetupStepView {
    view.steps.iter().find(|step| step.id == id).unwrap()
}

/// The clean machine with the tools: every step is read, the tracker's items in the plan's words, the places of the
/// writes listed; the window that says no writes nothing, and asks again for each step that writes.
#[test]
fn a_window_that_says_no_writes_nothing() {
    let machine = machine("declined");
    let setup = Setup::new(Arc::new(Stand::new(machine.clone(), true)));
    let desk = DeskProject::parse("desk").unwrap();
    let view = setup.read(Some(desk), Language::En);
    assert!(step(&view, SetupStepName::Tools).done);
    assert!(step(&view, SetupStepName::Github).done, "{view:?}");
    assert!(!step(&view, SetupStepName::Tracker).done);
    assert_eq!(view.login.as_deref(), Some("example"));
    assert!(view.can_apply && !view.writes.is_empty() && !view.needs_desk);
    assert!(
        view.items
            .iter()
            .any(|item| item.scope == ItemScope::Tracker && item.detail.contains("private")),
        "the details are the plan's words: {:?}",
        view.items
    );
    let named = |item: &str| view.items.iter().find(|row| row.item == item);
    assert_eq!(named("repo").unwrap().name, "Repository");
    assert!(
        view.items
            .iter()
            .all(|row| row.name != row.item && !row.detail.contains("init")),
        "names and details for a window, not for a terminal: {:?}",
        view.items
    );
    assert!(matches!(
        view.places.first(),
        Some(SetupPlaceView::Tracker { writes, .. }) if *writes > 0
    ));
    assert!(
        view.places
            .iter()
            .any(|place| matches!(place, SetupPlaceView::Folder { .. })),
        "the skill's copies are listed"
    );

    let no = Answer::new(false);
    let answer = setup
        .run(SetupStep::ApplyPlan, no.as_ref(), Language::En)
        .unwrap();
    assert_eq!(answer.outcome, SetupOutcome::Declined);
    let asked = no.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "one window");
    assert!(
        asked[0].contains("example/")
            && asked[0].contains(&engine::python_path(machine.home.as_ref().unwrap())),
        "the window names the tracker and the home's copies: {}",
        asked[0]
    );
    let answer = setup
        .run(SetupStep::GrantProbes, no.as_ref(), Language::En)
        .unwrap();
    assert_eq!(answer.outcome, SetupOutcome::Declined);
    assert_eq!(
        no.asked.lock().unwrap().len(),
        2,
        "a window for each step that writes"
    );
    for dir in [&machine.home, &machine.state_dir, &machine.config_dir] {
        assert!(
            !dir.as_ref().unwrap().exists(),
            "nothing written in {dir:?}"
        );
    }
}

/// A write that failed is said by the name of what it was making: an item of the tracker, or the skill with its copy.
#[test]
fn a_failed_write_is_said_by_its_name() {
    let words = Catalog::new(Language::En);
    let gh = WriteFailure::Gh(regia_core::init::GhSaid::Exit(1));
    let last = "repo".to_owned();
    assert_eq!(failed_item(&gh, Some(&last), &words), "Repository");
    let copy = WriteFailure::Skill {
        destination: "/x/skills/s".into(),
        error: "denied".into(),
    };
    assert_eq!(
        failed_item(&copy, Some(&last), &words),
        "Skill for the agents, /x/skills/s"
    );
}

/// The answer to the probes, from the step: the window lists the settings' file, a yes writes the answer there and
/// only there, the state reads it back, and the same answer again asks nothing.
#[test]
fn the_probes_refused_from_the_step_are_written_once() {
    let machine = machine("probes");
    let setup = Setup::new(Arc::new(Stand::new(machine.clone(), false)));
    let view = setup.read(None, Language::En);
    assert_eq!(view.probes, None);
    assert!(
        step(&view, SetupStepName::Services)
            .missing
            .contains(&SetupMissing::Probes)
    );
    let yes = Answer::new(true);
    let answer = setup
        .run(SetupStep::RefuseProbes, yes.as_ref(), Language::En)
        .unwrap();
    assert_eq!(answer.outcome, SetupOutcome::Done, "{answer:?}");
    assert_eq!(answer.view.probes, Some(ProbesAnswer::Refused));
    assert!(step(&answer.view, SetupStepName::Services).done);
    let settings = machine.config_dir.as_ref().unwrap().join("agents.toml");
    assert!(
        yes.asked.lock().unwrap()[0].contains(&engine::python_path(&settings)),
        "the window names the file"
    );
    assert_eq!(
        fs::read_to_string(&settings).unwrap().trim(),
        "probes = \"refused\""
    );
    assert!(
        !machine.home.as_ref().unwrap().exists() && !machine.state_dir.as_ref().unwrap().exists(),
        "nothing else"
    );
    let again = setup
        .run(SetupStep::RefuseProbes, yes.as_ref(), Language::En)
        .unwrap();
    assert_eq!(again.outcome, SetupOutcome::Nothing);
    assert_eq!(yes.asked.lock().unwrap().len(), 1, "no window for nothing");
    // Without gh there is no plan to apply: nothing to confirm.
    let blocked = setup
        .run(SetupStep::ApplyPlan, yes.as_ref(), Language::En)
        .unwrap();
    assert_eq!(blocked.outcome, SetupOutcome::Blocked);
    assert_eq!(yes.asked.lock().unwrap().len(), 1);
}

/// Nothing runs before a read, and a gh the owner has not confirmed is never started: the tools step says so.
#[test]
fn nothing_runs_unread_and_an_unconfirmed_gh_is_not_started() {
    let setup = Setup::new(Arc::new(Unconfirmed));
    let yes = Answer::new(true);
    assert!(
        setup
            .run(SetupStep::RefuseProbes, yes.as_ref(), Language::En)
            .is_err()
    );
    let view = setup.read(None, Language::En);
    assert_eq!(
        step(&view, SetupStepName::Tools).missing,
        [SetupMissing::Unconfirmed {
            change: ProgramChange::New
        }]
    );
    assert!(!view.can_apply && view.items.is_empty());
    assert!(
        setup
            .run(SetupStep::ApplyPlan, yes.as_ref(), Language::En)
            .is_err(),
        "nothing is held"
    );
    assert!(yes.asked.lock().unwrap().is_empty());
}

/// Without a desk project the skill cannot be rendered, and the view says the field is needed.
#[test]
fn without_a_desk_project_the_view_asks_for_one() {
    let setup = Setup::new(Arc::new(Stand::new(machine("desk"), true)));
    let view = setup.read(None, Language::En);
    assert!(view.needs_desk && view.desk.is_none());
    assert!(!view.can_apply, "the skill's item stops every write");
    let view = setup.read(Some(DeskProject::parse("inbox").unwrap()), Language::En);
    assert!(!view.needs_desk && view.can_apply);
    assert_eq!(view.desk.as_deref(), Some("inbox"));
}

/// #846, Acceptance 5: only an id a project can have, and the message says the rule, its length included.
#[test]
fn a_desk_project_is_checked_before_anything_is_read() {
    let words = Catalog::new(Language::En);
    assert!(checked_desk("desk-1", &words).is_ok());
    let long = "x".repeat(DeskProject::MAX + 1);
    for bad in ["", "-x", "a b", "../x", "a/b", "Desk_1", "desk.1", &long] {
        let said = checked_desk(bad, &words).unwrap_err();
        assert!(
            said.contains("lowercase letters") && said.contains("41"),
            "{bad:?}: {said}"
        );
    }
}

/// An id no project can have, written in the skill's copies by an older setup: the view says it, the first project hears
/// it as it is, and only another one the owner gives takes its place.
#[test]
fn a_desk_the_installed_skill_names_is_said_when_no_project_can_have_it() {
    let machine = machine("desk-unusable");
    let skill = &engine::embedded_skills()[0].name;
    let copy = machine
        .home
        .as_ref()
        .unwrap()
        .join(".claude")
        .join("skills")
        .join(skill);
    std::fs::create_dir_all(&copy).unwrap();
    let record = serde_json::json!({
        "skill": skill, "source": "older", "values": {"DESK_PROJECT": "Desk_1"}, "files": {},
    });
    std::fs::write(
        copy.join(regia_core::init::SKILL_RECORD),
        record.to_string(),
    )
    .unwrap();
    let setup = Setup::new(Arc::new(Stand::new(machine, true)));
    let view = setup.read(None, Language::En);
    assert_eq!(view.desk_unusable.as_deref(), Some("Desk_1"));
    assert!(!view.needs_desk && view.desk.is_none());
    assert_eq!(setup.desk().as_deref(), Some("Desk_1"));
    let view = setup.read(Some(DeskProject::parse("desk").unwrap()), Language::En);
    assert!(view.desk_unusable.is_none());
    assert_eq!(setup.desk().as_deref(), Some("desk"));
}

/// #820: the setup has the board's page as the configuration names it, and whole; a machine without one has none.
#[test]
fn the_board_s_page_is_the_configuration_s() {
    let url = format!(
        "https://github.com/users/example/projects/7?{}",
        "a".repeat(300)
    );
    let bare = machine("board");
    assert_eq!(board_of(&bare), None);
    let home = bare
        .home
        .as_deref()
        .expect("a folder of the test's own")
        .join("dossier");
    fs::create_dir_all(home.join("config")).unwrap();
    let config = serde_json::json!({
        "owner": "example", "repo": "tracker", "project_id": "PVT_1", "status_field_id": "F_1", "status_options": {},
        "project_url": url
    });
    fs::write(home.join("config/tracker.json"), config.to_string()).unwrap();
    let configured = Machine {
        regia_home: Some(home),
        ..bare
    };
    let view = Setup::new(Arc::new(Stand::new(configured, true))).read(None, Language::En);
    assert_eq!(view.board_url, Some(url));
}
