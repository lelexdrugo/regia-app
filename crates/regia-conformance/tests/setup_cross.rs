//! #928: the guided setup's engine (`regia-runtime`'s `setup`) against `regia init`, on the same fake `gh` and the same
//! fake home.
//!
//! - **The state** (Acceptance 2): on a machine with no configuration, the plan the state shows has the items of
//!   `regia init plan --json`, each with its scope, outcome and action, in the clean case and in the prototype's three
//!   deviations: no `gh`, a token without the scope `project`, a tracker that is already there.
//! - **The apply** (Acceptance 3): applying from the module and `regia init apply` leave the same files, byte for
//!   byte, after the same calls to `gh` and the same writes; the second time nothing is written, and the module writes
//!   only where its action said it would.
//! - **The control** (Acceptance 4): a tracker that changes between the state and the apply stops it with nothing
//!   written, also when the change leaves no write to the tracker and only the skill and the configuration to write.
//! - **The probes** (Acceptance 5): refused from the setup, `regia budget` says `probe_off` and never reads the fake
//!   credentials, which do not read; granted, it reads them and says something else.
//! - **The login** (Acceptance 6): `gh` signed in as another owner than the anchored tracker's: the state says so and
//!   nothing is written.
//!
//! The module reads its `gh` from the environment, as the app does: one test sets it for each case, in turn, so no
//! other test of this binary sees it. Its folders are given, the same a run of the binary gets from `own_folders`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use regia_conformance::{
    Case, app_config_dir, fake_gh_for_run, fixture_for_rust, prepare_state_dir, regia_binary,
    writes_of_run,
};
use regia_core::init::{default_project_title, default_repo};
use regia_core::{TrackerAnchor, anchor_file, base_labels};
use regia_exec::{Output, Program};
use regia_i18n::{Catalog, Language};
use regia_identity::{env_var, prototype_env_var};
use regia_runtime::setup::{
    ActError, Acted, Action, DeskProject, Machine, Missing, Place, ProbeConsent, SetupState,
    StepId, act, read_state,
};
use serde_json::{Value, json};

/// The desk project both sides render the skill with.
const DESK: &str = "desk";

/// The fixture's responses, moved to the tracker both sides plan on a machine with no configuration: the default
/// repo and Project title, under the user `gh` is signed in as (`example`), then changed by `change`.
fn responses(name: &str, change: impl FnOnce(&mut Value)) -> Value {
    let text = fs::read_to_string(Case::named(name).responses_path())
        .unwrap()
        .replace(
            "repos/example/tracker",
            &format!("repos/example/{}", default_repo()),
        );
    let mut value: Value = serde_json::from_str(&text).unwrap();
    if let Some(nodes) = value["owner"]["repositoryOwner"]["projectsV2"]["nodes"].as_array_mut() {
        for node in nodes {
            node["title"] = json!(default_project_title());
        }
    }
    change(&mut value);
    value
}

/// The complete tracker of `init-apply-complete` without its last two base labels: `apply` creates them.
fn two_labels_missing() -> Value {
    responses("init-apply-complete", |value| {
        let key = format!(
            "GET repos/example/{}/labels?per_page=100&page=1",
            default_repo()
        );
        let read = value["rest"].as_object_mut().unwrap().remove(&key).unwrap();
        let base = base_labels();
        let dropped = [&base[base.len() - 1].name, &base[base.len() - 2].name];
        let names: Vec<Value> = read["body"]
            .as_array()
            .unwrap()
            .iter()
            .map(|label| label["name"].clone())
            .filter(|name| !dropped.iter().any(|dropped| name == *dropped))
            .collect();
        value["labels"] = json!(names);
        value["rest"][format!("POST repos/example/{}/labels", default_repo())] =
            json!({"body": {}});
    })
}

/// A state folder with no configuration: the fixture's `tracker.json` taken away.
fn clean(label: &str) -> PathBuf {
    let state = prepare_state_dir(label);
    fs::remove_file(state.join("tracker.json")).unwrap();
    state
}

/// The folders a run of the binary gets in `state` (`own_folders`), and no prototype.
fn machine(state: &Path) -> Machine {
    Machine {
        home: Some(state.to_path_buf()),
        state_dir: Some(state.to_path_buf()),
        config_dir: Some(app_config_dir(state)),
        regia_home: None,
    }
}

fn write_responses(state: &Path, responses: &Value) -> PathBuf {
    let file = state.join("responses.json");
    fs::write(&file, responses.to_string()).unwrap();
    file
}

/// The binary on `args` in `state`, with the fake `gh` answering `responses`, in English.
fn cli(state: &Path, args: &[&str], responses: &Value) -> Output {
    cli_with_gh(state, args, responses, None)
}

/// [`cli`] with the `gh` at `gh` in place of the fake, when given.
fn cli_with_gh(state: &Path, args: &[&str], responses: &Value, gh: Option<&Path>) -> Output {
    let file = write_responses(state, responses);
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let (mut launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&regia_binary(), &args, state),
        &file,
        state,
    );
    if let Some(gh) = gh {
        launch = launch.env(&Program::Gh.env_name(), gh);
    }
    // The folders of other accounts are the run's own, never the shell's: only the fake credentials are read.
    launch
        .env(&env_var("LANG"), "en")
        .without(&prototype_env_var("CLAUDE_CARTELLE"))
        .run()
        .expect("regia runs")
}

/// The module's `gh`, as the app finds it: the fake of `state`, answering `responses`.
fn as_the_app(state: &Path, responses: &Value) {
    let file = write_responses(state, responses);
    let (gh, _) = fake_gh_for_run(state, &file);
    set_gh(&gh);
}

fn set_gh(gh: &Path) {
    // SAFETY: the only test of this binary sets the environment here, between its cases, and nothing else reads it.
    unsafe { std::env::set_var(Program::Gh.env_name(), gh) };
}

fn state_of(state: &Path) -> SetupState {
    let desk = DeskProject::parse(DESK).unwrap();
    read_state(&machine(state), Some(&desk), &Catalog::new(Language::En))
}

fn apply(shown: &SetupState, state: &Path) -> Result<Acted, ActError> {
    act(
        &Action::ApplyPlan,
        shown,
        &machine(state),
        &Catalog::new(Language::En),
    )
}

/// The calls the fake `gh` of `state` answered, in order.
fn calls(state: &Path) -> Vec<String> {
    fs::read_to_string(state.join("fake-gh").join("calls.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Every file under `state` with its bytes, but the fake `gh`'s, its writes log and the responses.
fn tree(state: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if ["fake-gh", "responses.json", "gh-writes.jsonl"].contains(&relative.as_str()) {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.insert(relative, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(state, state, &mut out);
    out
}

/// The items of a plan as `init plan --json` gives them: name, scope, outcome and action.
fn items_of_json(printed: &Value) -> Vec<[String; 4]> {
    printed["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            ["item", "scope", "outcome", "action"].map(|key| item[key].as_str().unwrap().to_owned())
        })
        .collect()
}

fn items_of_state(shown: &SetupState) -> Vec<[String; 4]> {
    let word = |value: Value| value.as_str().unwrap().to_owned();
    shown
        .plan
        .as_ref()
        .expect("a plan")
        .items
        .iter()
        .map(|item| {
            [
                item.name.clone(),
                word(serde_json::to_value(item.scope).unwrap()),
                word(serde_json::to_value(item.outcome).unwrap()),
                word(serde_json::to_value(item.action).unwrap()),
            ]
        })
        .collect()
}

/// Acceptance 2, on the case `name` changed by `change`: the state's plan has the items of `init plan --json`.
fn same_items_as_init_plan(label: &str, name: &str, change: impl FnOnce(&mut Value)) -> SetupState {
    let responses = responses(name, change);
    let state = clean(&format!("{label}-cli"));
    let output = cli(
        &state,
        &["init", "plan", "--desk-project", DESK, "--json"],
        &responses,
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{label}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
    let state = clean(&format!("{label}-module"));
    as_the_app(&state, &responses);
    let shown = state_of(&state);
    assert_eq!(items_of_state(&shown), items_of_json(&printed), "{label}");
    assert!(
        writes_of_run(&state).is_empty(),
        "{label}: the state writes nothing"
    );
    shown
}

fn the_state_has_the_items_of_init_plan() {
    // The clean case: no repo, no Project, an empty home.
    let shown = same_items_as_init_plan("setup-clean", "init-plan-repo-missing", |_| {});
    assert!(shown.step(StepId::Github).done && !shown.step(StepId::Tracker).done);
    assert!(shown.can_apply() && !shown.writes.is_empty());
    assert!(
        !shown.step(StepId::Services).done,
        "the probes are not answered"
    );
    assert!(
        shown
            .step(StepId::Services)
            .missing
            .contains(&Missing::Probes)
    );
    // No scope `project`: the step github says so, and the plan is not applied.
    let shown = same_items_as_init_plan("setup-scope", "init-plan-scope-missing", |_| {});
    let github = shown.step(StepId::Github);
    assert!(!github.done && matches!(github.missing[..], [Missing::Item(_)]));
    assert_eq!(
        shown.step(StepId::Tracker).missing,
        [Missing::Unchecked(StepId::Github)]
    );
    assert!(!shown.can_apply());
    // The tracker is there: nothing to write to it, the skill and the configuration still to write.
    let shown = same_items_as_init_plan("setup-existing", "init-apply-complete", |_| {});
    assert!(shown.writes.is_empty() && shown.can_apply());
    assert!(
        shown
            .step(StepId::Tracker)
            .missing
            .contains(&Missing::LocalToWrite)
    );
    // No gh: `init plan` has no plan, and the state says the program is missing.
    let state = clean("setup-no-gh");
    let missing = state.join("no-such-gh");
    let output = cli_with_gh(
        &state,
        &["init", "plan", "--json"],
        &json!({}),
        Some(&missing),
    );
    assert_eq!(output.status.code(), Some(1));
    set_gh(&missing);
    let shown = state_of(&state);
    let tools = shown.step(StepId::Tools);
    assert!(!tools.done);
    assert!(tools.missing.iter().any(|missing| matches!(
        missing,
        Missing::Program {
            program: Program::Gh,
            ..
        }
    )));
    assert_eq!(
        shown.step(StepId::Github).missing,
        [Missing::Unchecked(StepId::Tools)]
    );
    assert!(shown.plan.is_none() && !shown.can_apply());
}

fn applying_from_the_module_is_init_apply() {
    let responses = two_labels_missing();
    // The binary first, then the module, in the same folder made anew: the skill names the folder.
    let state = clean("setup-apply");
    let output = cli(
        &state,
        &["init", "apply", "--desk-project", DESK, "--json"],
        &responses,
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (by_cli, cli_calls, cli_writes) = (tree(&state), calls(&state), writes_of_run(&state));
    assert_eq!(cli_writes.len(), 2, "the two labels");
    let state = clean("setup-apply");
    as_the_app(&state, &responses);
    let shown = state_of(&state);
    let places = Action::ApplyPlan.writes(&shown, &machine(&state));
    assert!(matches!(&places[0], Place::Tracker { writes, .. } if writes.len() == 2));
    let before = calls(&state).len();
    let acted = apply(&shown, &state).expect("the plan applies");
    assert!(matches!(acted, Acted::Applied { ref writes, .. } if writes.len() == 2));
    assert_eq!(tree(&state), by_cli, "the same files");
    assert_eq!(calls(&state)[before..], cli_calls[..], "the same calls");
    assert_eq!(writes_of_run(&state), cli_writes, "the same writes");
    // The module wrote only where its action said.
    for path in tree(&state).keys() {
        let path = state.join(path);
        assert!(
            places.iter().any(|place| match place {
                Place::File(file) => *file == path,
                Place::Folder(folder) => path.starts_with(folder),
                Place::Tracker { .. } => false,
            }),
            "{} is not where the action said it writes",
            path.display()
        );
    }
    // The second time: nothing to write, nothing written.
    let shown = state_of(&state);
    assert!(
        Action::ApplyPlan
            .writes(&shown, &machine(&state))
            .is_empty()
    );
    assert!(
        shown.step(StepId::Tracker).done,
        "{:?}",
        shown.step(StepId::Tracker)
    );
    let acted = apply(&shown, &state).expect("nothing to apply");
    assert!(matches!(acted, Acted::Applied { ref writes, local: None, .. } if writes.is_empty()));
    assert_eq!(tree(&state), by_cli);
    assert_eq!(writes_of_run(&state), cli_writes, "no write more");
}

fn a_tracker_that_changed_stops_the_apply() {
    // A label created by someone else between the state and the apply.
    let state = clean("setup-changed");
    let missing = two_labels_missing();
    as_the_app(&state, &missing);
    let shown = state_of(&state);
    let mut changed = missing.clone();
    let last = base_labels().last().unwrap().name.clone();
    changed["labels"].as_array_mut().unwrap().push(json!(last));
    write_responses(&state, &changed);
    assert_eq!(apply(&shown, &state).unwrap_err(), ActError::Changed);
    assert!(writes_of_run(&state).is_empty());
    assert!(tree(&state).is_empty(), "{:?}", tree(&state).keys());
    // Nothing to write to the tracker, and the repo turned public: the skill and the configuration stay unwritten.
    let state = clean("setup-changed-local");
    let complete = responses("init-apply-complete", |_| {});
    as_the_app(&state, &complete);
    let shown = state_of(&state);
    assert!(shown.writes.is_empty() && shown.can_apply());
    let mut changed = complete.clone();
    changed["rest"][format!("GET repos/example/{}", default_repo())]["body"]["private"] =
        json!(false);
    write_responses(&state, &changed);
    assert_eq!(apply(&shown, &state).unwrap_err(), ActError::Changed);
    assert!(writes_of_run(&state).is_empty());
    assert!(tree(&state).is_empty(), "{:?}", tree(&state).keys());
}

fn refused_probes_never_read_the_credentials() {
    let state = clean("setup-probes");
    // The credentials the run's variables name: there, and not readable as credentials.
    for name in ["no-claude-credentials.json", "no-codex-auth.json"] {
        fs::write(state.join(name), b"\xff\xfe not credentials").unwrap();
    }
    let budget = |state: &Path| -> Value {
        let output = cli(state, &["budget", "--json"], &json!({}));
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let shown = state_of(&state);
    let refuse = Action::SetProbes(ProbeConsent::Refused);
    assert_eq!(
        refuse.writes(&shown, &machine(&state)),
        [Place::File(app_config_dir(&state).join("agents.toml"))]
    );
    let catalog = Catalog::new(Language::En);
    assert!(matches!(
        act(&refuse, &shown, &machine(&state), &catalog),
        Ok(Acted::Settings { changed: true })
    ));
    let printed = budget(&state);
    for provider in ["claude", "codex"] {
        assert_eq!(
            printed["provider"][provider]["status"], "probe_off",
            "{printed}"
        );
    }
    let shown = state_of(&state);
    assert_eq!(shown.probes, Some(ProbeConsent::Refused));
    assert!(shown.step(StepId::Services).done);
    // The control: granted, the same files are read, and what they say is not `probe_off`.
    let grant = Action::SetProbes(ProbeConsent::Granted);
    assert!(matches!(
        act(&grant, &shown, &machine(&state), &catalog),
        Ok(Acted::Settings { changed: true })
    ));
    let printed = budget(&state);
    assert_ne!(
        printed["provider"]["claude"]["status"], "probe_off",
        "{printed}"
    );
}

fn another_login_than_the_anchored_owner_writes_nothing() {
    // The anchored tracker is complete but for two labels, and answers under its owner: only the login stops the apply.
    let owner = "another-owner";
    let tracker = serde_json::to_string(&two_labels_missing())
        .unwrap()
        .replace("repos/example/", &format!("repos/{owner}/"));
    let mut responses: Value = serde_json::from_str(&tracker).unwrap();
    responses["expect"]["o"] = json!(owner);
    let state = clean("setup-login");
    let anchor = TrackerAnchor {
        owner: owner.into(),
        repo: default_repo(),
        project_number: 1,
        project_id: "PROJECT_FIXTURE".into(),
        statuses: None,
    };
    let dir = app_config_dir(&state);
    fs::create_dir_all(&dir).unwrap();
    fs::write(anchor_file(&dir), anchor.file_text()).unwrap();
    as_the_app(&state, &responses);
    let shown = state_of(&state);
    assert_eq!(shown.plan.as_ref().unwrap().owner.as_deref(), Some(owner));
    assert_eq!(
        shown.writes.len(),
        2,
        "the tracker reads, two labels to create"
    );
    let github = shown.step(StepId::Github);
    assert!(!github.done);
    assert_eq!(
        github.missing,
        [Missing::Login {
            login: "example".into(),
            owner: owner.into(),
        }]
    );
    assert!(!shown.can_apply());
    assert!(
        Action::ApplyPlan
            .writes(&shown, &machine(&state))
            .is_empty()
    );
    assert_eq!(apply(&shown, &state).unwrap_err(), ActError::Blocked);
    assert!(writes_of_run(&state).is_empty());
    assert_eq!(
        tree(&state).len(),
        1,
        "the anchor alone: {:?}",
        tree(&state).keys()
    );
}

/// The tracker is not the configured one: nothing is written, the anchor does not move and no second Project is born.
fn a_tracker_that_is_not_the_configured_one_writes_nothing() {
    // The anchor names another Project of the same repo than the one under the title.
    let state = clean("setup-other-project");
    let anchor = TrackerAnchor {
        owner: "example".into(),
        repo: default_repo(),
        project_number: 1,
        project_id: "PROJECT_ELSEWHERE".into(),
        statuses: None,
    };
    let dir = app_config_dir(&state);
    fs::create_dir_all(&dir).unwrap();
    fs::write(anchor_file(&dir), anchor.file_text()).unwrap();
    as_the_app(&state, &responses("init-apply-complete", |_| {}));
    let shown = state_of(&state);
    let other = Missing::OtherTracker {
        configured: "PROJECT_ELSEWHERE".into(),
    };
    assert!(shown.step(StepId::Tracker).missing.contains(&other));
    assert!(!shown.can_apply());
    assert_eq!(apply(&shown, &state).unwrap_err(), ActError::Blocked);
    assert!(writes_of_run(&state).is_empty());
    assert_eq!(
        tree(&state).len(),
        1,
        "the anchor alone: {:?}",
        tree(&state).keys()
    );
    // The configuration names a Project with another title than the one the setup plans: the plan would create one.
    let state = prepare_state_dir("setup-other-title");
    let before = tree(&state);
    as_the_app(
        &state,
        &serde_json::from_str::<Value>(
            &fs::read_to_string(Case::named("init-apply-complete").responses_path()).unwrap(),
        )
        .unwrap(),
    );
    let shown = state_of(&state);
    assert!(
        shown
            .writes
            .iter()
            .any(|(item, _)| item == &shown.plan.as_ref().unwrap().items[2].name)
    );
    assert!(
        shown
            .step(StepId::Tracker)
            .missing
            .contains(&Missing::OtherTracker {
                configured: "PROJECT_FIXTURE".into(),
            })
    );
    assert!(!shown.can_apply());
    assert_eq!(apply(&shown, &state).unwrap_err(), ActError::Blocked);
    assert!(writes_of_run(&state).is_empty());
    assert_eq!(tree(&state), before, "nothing written");
}

/// The cases in turn: each sets the module's `gh`, which the next one sets again.
#[test]
fn the_setup_s_engine_does_what_init_does() {
    the_state_has_the_items_of_init_plan();
    applying_from_the_module_is_init_apply();
    a_tracker_that_changed_stops_the_apply();
    refused_probes_never_read_the_credentials();
    another_login_than_the_anchored_owner_writes_nothing();
    a_tracker_that_is_not_the_configured_one_writes_nothing();
}
