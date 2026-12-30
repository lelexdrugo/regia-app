//! Starts the real app on a fixture, once per language, and checks that the webview rendered the same
//! brief the CLI prints: the same tasks in the same order, the catalog's headings, and hostile titles
//! as plain text. On `full`, whose state folder and dossier fill the sections of this machine, it checks the
//! headings of the three too: the controller's, the dossiers' and the one outside the tracker (#476/V4). The app
//! must be built with its `smoke` feature, which reports the DOM and exits.
//!
//! On Linux and macOS the core case's first language's run also shows the moviola's views, and this photographs
//! each with the system's screenshot tool into `shots/` of the run's state folder (#597 of the dossier):
//! ImageMagick's `import` on the X display, Xvfb's on CI, and `screencapture` on macOS. Windows has no such tool
//! here, and the run says the views were not photographed. The core case's Objectives point at the moviola's
//! fixtures, so the views have a story to show.
//!
//! On Windows the core case runs once more with WebView2's folder held for its first seconds (#895), as the app that
//! was there before can hold it: the app tries again until its window opens, and then shows the same brief. And once
//! with WebView2 not installed, where no other attempt can end otherwise: the app ends at once.
//!
//! Then the guided setup (#483), four runs at alternate languages on a computer with no configuration and an empty
//! home, which the app opens in the setup and the webview walks by its screens (`setupSmoke` in
//! `app/ui/src/lib/smoke.ts`): the plan's items, by id and outcome, are `regia init plan`'s on the same fake `gh`;
//! then what each run writes, and what it must not. Each run also opens the guided demo on a sample project from
//! the setup's last step (#845), walks its tour and leaves it: the webview counts the commands the app asked the
//! core for in between, which must be none, so the demo neither writes nor calls `gh`. A run that ends the setup also
//! opens the first project (#846) from there: the screen names the tracker and a folder under the run's home, the start
//! gets a no from the system's window, and no write follows, on the tracker or on the disk.
//!
//!     cargo run -p regia-conformance --bin app-smoke

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use regia_conformance::{
    Case, app_config_dir, bin_dir, fixture_for_rust, fixtures_root, placed_responses,
    prepare_case_state, prepare_dossier, prepare_state_dir, read_json, regia_binary,
    run_case_on_dossier, run_rust, writes_of_run,
};
use regia_core::init::{default_project_title, default_repo};
use regia_core::{anchor_file, base_labels, local_config_file, registry_key, registry_marker};
use regia_exec::{ExecError, Launch, Limits, Output, Program};
use regia_i18n::{Catalog, Language};
use regia_identity::env_var;
use serde::Deserialize;
use serde_json::{Value, json};

/// A language's run, the views included; the app's own watchdog ends a run that never reports before this.
const TIMEOUT: Duration = Duration::from_secs(180);

/// How long the app goes on trying to open its window, and how it ends when it did not (`app/src-tauri/src/main.rs`).
const OPENING_LIMIT: Duration = Duration::from_secs(10);
const NOT_OPENED: i32 = 3;

/// How long WebView2's folder is held in the run of [`check`] that holds it: less than [`OPENING_LIMIT`], and more than
/// an app takes to make its first attempt on a slow machine.
const HELD: Duration = Duration::from_secs(5);

/// What WebView2 answers about a folder in use, as the app's first attempt writes it on stderr.
const IN_USE: &str = "0x800700AA";

/// The view the checks leave the app on, photographed first.
const FIRST: &str = "brief";

/// A view the run shows after the brief: its name, the address that shows it, a selector that matches once it shows
/// its data, and the element to scroll to the top of the window, or none for the screen's top.
struct View {
    name: &'static str,
    address: &'static str,
    ready: &'static str,
    scroll: Option<&'static str>,
}

/// The moviola's views photographed after the brief, in order, all of `alpha`, one of the moviola's fixtures: the
/// portfolio; the lanes with the overview (the filters, the strip of the time window, the panel at the playhead);
/// the overview's directions, on the same address; the filters at work with a lane chosen; a search with its
/// results; a moment chosen on the stage, and its frame on the same address, last because a moment opened stays
/// chosen when the address moves on. In a window narrower than 1180 px, as on the macOS runner's screen, the
/// directions and the frame are under the stage, out of the window until the screen scrolls; in a wider one they
/// are beside it, and the views that scroll show what the view before showed.
const VIEWS: [View; 7] = [
    View {
        name: "projects",
        address: "#/moviola",
        ready: "li[data-project=\"alpha\"]",
        scroll: None,
    },
    View {
        name: "lanes",
        address: "#/moviola/alpha",
        ready: "#moviola-status[data-selected=\"\"]",
        scroll: None,
    },
    View {
        name: "directions",
        address: "#/moviola/alpha",
        ready: "aside.overview #moviola-directions",
        scroll: Some("aside.overview"),
    },
    View {
        name: "filters",
        address: "#/moviola/alpha?filters=advanced&hide=gate&lane=probe-b",
        ready: "#moviola-found:not([data-count=\"0\"])",
        scroll: None,
    },
    View {
        name: "search",
        address: "#/moviola/alpha?q=probe",
        ready: ".results-list li",
        scroll: None,
    },
    View {
        name: "moment",
        address: "#/moviola/alpha/01JCM300000000000000000000",
        ready: "#moviola-status[data-selected=\"01JCM300000000000000000000\"]",
        scroll: None,
    },
    View {
        name: "frame",
        address: "#/moviola/alpha/01JCM300000000000000000000",
        ready: "aside.frame[data-moment=\"01JCM300000000000000000000\"]:not([data-frame=\"loading\"])",
        scroll: Some("aside.frame[data-moment=\"01JCM300000000000000000000\"]"),
    },
];

/// The projects of the moviola's fixtures that the core case's Objectives point at, in their order, with a title.
const PROJECTS: [(&str, &str); 2] = [
    ("alpha", "Alpha, a synthetic project"),
    ("gamma", "Gamma, with no story yet"),
];

#[derive(Debug, Deserialize)]
struct Report {
    language: String,
    /// The brief's second phase when the webview took the report: `ready` once the sections of this machine are in
    /// (#450). The webview waits for it, and only then looks for their headings.
    machine: String,
    sections: std::collections::BTreeMap<String, Vec<u64>>,
    headings: Vec<String>,
    images: u64,
    scripts_inline: u64,
    text: String,
}

fn numbers(section: &Value) -> Vec<u64> {
    section
        .as_array()
        .expect("a section is a list")
        .iter()
        .map(|task| task["number"].as_u64().expect("a number"))
        .collect()
}

/// The core case's tracker with a registry in the body of its Objectives, each pointing at a project of the
/// moviola's fixtures by its folder at run time: the app's `list_projects` keeps the projects whose folder is on
/// this machine. The brief's second phase reads the registry too, for the dossiers' git and the checks outside the
/// tracker (#450): the CLI reads this same tracker, so the two briefs still compare.
fn tracker_with_registry(responses: &Path) -> PathBuf {
    let objective = base_labels()
        .into_iter()
        .find(|label| label.id == "type:objective")
        .expect("the Objectives' label")
        .name;
    let folders = fixtures_root().join("moviola").join("projects");
    let mut tracker: Value = read_json(responses);
    let mut projects = PROJECTS.iter();
    let pages = tracker["issue_pages"]
        .as_array_mut()
        .expect("the pages of issues");
    for issue in pages.iter_mut().flat_map(|page| {
        page["repository"]["issues"]["nodes"]
            .as_array_mut()
            .expect("a page's issues")
    }) {
        let labels = issue["labels"]["nodes"].as_array();
        if !labels.is_some_and(|labels| labels.iter().any(|label| label["name"] == *objective)) {
            continue;
        }
        let Some((id, title)) = projects.next() else {
            break;
        };
        issue["body"] = json!(format!(
            "<!-- {}\n{}: {id}\n{}: {}\n{}: {title}\n-->\n",
            registry_marker(),
            registry_key("id"),
            registry_key("folder"),
            folders.join(id).display(),
            registry_key("title"),
        ));
    }
    assert!(
        projects.next().is_none(),
        "the core case has an Objective for each project of the moviola's fixtures"
    );
    let path = prepare_state_dir("smoke-tracker").join("responses.json");
    fs::write(&path, tracker.to_string()).expect("the tracker with a registry");
    path
}

/// The system's screenshot of the whole screen, with the app's window on it.
struct Camera {
    program: PathBuf,
    /// The arguments before the file.
    args: &'static [&'static str],
}

impl Camera {
    /// This system's, chosen at run time so that every system compiles each branch; none on Windows.
    fn of_this_system() -> Option<Camera> {
        match std::env::consts::OS {
            "linux" => Some(Camera {
                program: PathBuf::from("import"),
                args: &["-silent", "-window", "root"],
            }),
            "macos" => Some(Camera {
                program: PathBuf::from("/usr/sbin/screencapture"),
                args: &["-x"],
            }),
            _ => None,
        }
    }

    /// The screenshot, into `file`; what it is, or why there is none.
    fn take(&self, file: &Path) -> Result<String, String> {
        let mut args: Vec<String> = self.args.iter().map(|&arg| arg.to_owned()).collect();
        args.push(file.display().to_string());
        let folder = file.parent().expect("the screenshots' folder");
        let output = regia_exec::harness::launch(&self.program, &args, folder)
            .limits(Limits {
                timeout: Duration::from_secs(20),
                stdout: 1 << 20,
                stderr: 1 << 20,
            })
            .run()
            .map_err(|error| format!("{}: {error}", self.program.display()))?;
        if !output.status.success() {
            return Err(format!(
                "{} exited with {}: {}",
                self.program.display(),
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        png_size(file)
    }
}

/// A PNG's width, height and length, from its header; a file that is not a PNG is an error.
fn png_size(file: &Path) -> Result<String, String> {
    let bytes = fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
    if bytes.len() < 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || &bytes[12..16] != b"IHDR" {
        return Err(format!("{} is not a PNG", file.display()));
    }
    let number = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
    Ok(format!(
        "{} x {} px, {} KB",
        number(16),
        number(20),
        bytes.len() / 1024
    ))
}

/// What `<view>.done` says to the app's `smoke_capture`: the screenshot and the view to show next, or the error.
fn answer(camera: &Camera, dir: &Path, view: &str) -> Value {
    let next = if view == FIRST {
        Some(0)
    } else {
        VIEWS
            .iter()
            .position(|planned| planned.name == view)
            .map(|at| at + 1)
    };
    let Some(next) = next else {
        return json!({ "error": format!("{view} is not a view app-smoke photographs") });
    };
    let file = format!("{view}.png");
    match camera.take(&dir.join(&file)) {
        Ok(detail) => json!({
            "file": file,
            "detail": detail,
            "next": VIEWS.get(next).map(|view| json!({
                "view": view.name,
                "address": view.address,
                "ready": view.ready,
                "scroll": view.scroll,
            })),
        }),
        Err(error) => json!({ "error": error }),
    }
}

/// Runs the app and, while it runs, photographs the views its webview asks for in `dir`: `<view>.want` asks,
/// `<view>.png` is the screenshot, and `<view>.done`, written whole, answers.
fn run_photographing(launch: Launch, camera: &Camera, dir: &Path) -> Result<Output, ExecError> {
    std::thread::scope(|scope| {
        let app = scope.spawn(move || launch.run());
        let mut answered = BTreeSet::new();
        while !app.is_finished() {
            let asked: Vec<String> = fs::read_dir(dir)
                .expect("the screenshots' folder")
                .filter_map(|entry| {
                    let name = entry.ok()?.file_name().into_string().ok()?;
                    name.strip_suffix(".want").map(str::to_owned)
                })
                .collect();
            for view in asked {
                if answered.insert(view.clone()) {
                    let reply = answer(camera, dir, &view);
                    let part = dir.join(format!("{view}.part"));
                    fs::write(&part, reply.to_string()).expect("an answer");
                    fs::rename(&part, dir.join(format!("{view}.done"))).expect("an answer, whole");
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        app.join().expect("the app's run")
    })
}

/// The case's state folder, with its files and its dossier, and the responses that name that dossier.
fn prepared(label: &str, case: &Case) -> (PathBuf, PathBuf) {
    let state = prepare_case_state(label, case);
    let responses = match &case.spec.dossier {
        Some(spec) => {
            let dossier = prepare_dossier(&state, spec);
            placed_responses(&case.responses_path(), &state, &dossier)
        }
        None => case.responses_path(),
    };
    (state, responses)
}

/// The headings the CLI's brief says the page must have: the queue's always, and each section of this machine the
/// brief has.
fn headings(expected: &Value) -> Vec<&'static str> {
    let mut ids = vec!["brief-waiting", "brief-ready", "brief-in-progress"];
    if !expected["controller"].is_null() {
        ids.push("brief-controller");
    }
    if expected["dossier"]
        .as_array()
        .is_some_and(|list| !list.is_empty())
    {
        ids.push("brief-dossiers");
    }
    if expected["outside_tracker"]
        .as_object()
        .is_some_and(|section| !section.is_empty())
    {
        ids.push("brief-forgotten");
    }
    ids
}

/// One run of the app on `case` in `language`: on `tracker` in place of the case's responses when there is one, and
/// photographing the views with `camera` when there is one. With `held`, WebView2's folder is in use for that long.
fn check(
    language: Language,
    case: &Case,
    tracker: Option<&Path>,
    expected: &Value,
    camera: Option<&Camera>,
    held: Option<Duration>,
) -> Result<(), String> {
    let run = if held.is_some() { "-held" } else { "" };
    let (state, responses) = prepared(&format!("smoke-{}-{language}{run}", case.name), case);
    let responses = tracker.map_or(responses, Path::to_path_buf);
    let out = state.join("smoke.json");
    let (launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&app_binary(), &[], &state),
        &responses,
        &state,
    );
    let launch = app_launch(launch, language, &state, &out);
    let shots = state.join("shots");

    let start = Instant::now();
    if let Some(held) = held {
        let lock = hold(&webview_folder(&state));
        std::thread::spawn(move || {
            std::thread::sleep(held);
            drop(lock);
        });
    }
    let output = match camera {
        Some(camera) => {
            fs::create_dir_all(&shots).expect("the screenshots' folder");
            run_photographing(launch.env(&env_var("SMOKE_SHOTS"), &shots), camera, &shots)
        }
        None => launch.run(),
    }
    .map_err(|error| format!("{language}: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "{language}: the app exited with {}: {}",
            output.status,
            stderr.trim()
        ));
    }
    let report: Report = read_json(&out);
    println!(
        "{}, {language}{run}: reported after {:.1}s: {:?}",
        case.name,
        start.elapsed().as_secs_f32(),
        report.sections
    );

    let mut problems = Vec::new();
    if held.is_some() && !String::from_utf8_lossy(&output.stderr).contains(IN_USE) {
        problems.push(format!(
            "no attempt found WebView2's folder in use, held for {} s: this run proves nothing",
            HELD.as_secs()
        ));
    }
    if report.language != language.tag() {
        problems.push(format!("language is {}", report.language));
    }
    if report.machine != "ready" {
        problems.push(format!(
            "the brief's second phase is {:?}, not ready",
            report.machine
        ));
    }
    for key in ["waiting_on_owner", "ready", "in_progress"] {
        let wanted = numbers(&expected[key]);
        if report.sections.get(key) != Some(&wanted) {
            problems.push(format!(
                "{key}: rendered {:?}, CLI says {wanted:?}",
                report.sections.get(key)
            ));
        }
    }
    let catalog = Catalog::new(language);
    for id in headings(expected) {
        let heading = catalog.message(id);
        if !report.headings.contains(&heading) {
            problems.push(format!("heading missing: {heading}"));
        }
    }
    if report.images != 0 || report.scripts_inline != 0 {
        problems.push(format!(
            "a hostile title became markup: {} images, {} inline scripts",
            report.images, report.scripts_inline
        ));
    }
    if case.name == "core" && !report.text.contains("<img src=x onerror=") {
        problems.push("the hostile title is not shown as plain text".to_owned());
    }
    if camera.is_some() {
        for view in std::iter::once(FIRST).chain(VIEWS.iter().map(|view| view.name)) {
            match png_size(&shots.join(format!("{view}.png"))) {
                Ok(size) => println!("{language}: {view} photographed, {size}"),
                Err(error) => problems.push(format!("{view} not photographed: {error}")),
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{}, {language}: {}",
            case.name,
            problems.join("; ")
        ))
    }
}

/// The app built with its `smoke` feature.
fn app_binary() -> PathBuf {
    bin_dir().join(format!(
        "{}-app{}",
        regia_identity::PRODUCT_NAME,
        std::env::consts::EXE_SUFFIX
    ))
}

/// The app where WebView2 is not installed: it ends at once and says why, with no other attempt, since Tauri's release
/// build shows its own message at each. How long it took, or what went wrong.
fn without_webview2() -> Result<Duration, String> {
    let (state, responses) = prepared("smoke-no-webview2", &Case::named("core"));
    let nowhere = state.join("no-webview2");
    fs::create_dir_all(&nowhere).expect("an empty folder");
    let (launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&app_binary(), &[], &state),
        &responses,
        &state,
    );
    let start = Instant::now();
    let output = app_launch(launch, Language::ALL[0], &state, &state.join("smoke.json"))
        .env("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", &nowhere)
        .run()
        .map_err(|error| error.to_string())?;
    let took = start.elapsed();
    if output.status.code() == Some(NOT_OPENED) && took < OPENING_LIMIT {
        Ok(took)
    } else {
        Err(format!(
            "the app exited with {} after {:.1}s: {}",
            output.status,
            took.as_secs_f32(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Where WebView2 keeps its data in a run on `state`.
fn webview_folder(state: &Path) -> PathBuf {
    state.join("webview2")
}

/// Holds WebView2's `folder` as an app that is still ending does: its `lockfile` open and shared with nobody, until the
/// file is dropped. WebView2 then refuses the folder at once, with the error seen in the wild (0x800700AA, the resource
/// is in use). A file in the folder's place would prove nothing: WebView2 waits a minute for it by itself, and opens.
fn hold(folder: &Path) -> fs::File {
    let own = folder.join("EBWebView");
    fs::create_dir_all(&own).expect("WebView2's folder");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0);
    options
        .open(own.join("lockfile"))
        .expect("WebView2's lockfile")
}

/// The app's run in `language`, reporting to `out` in `state`.
fn app_launch(launch: Launch, language: Language, state: &Path, out: &Path) -> Launch {
    launch
        .env(&env_var("LANG"), language.tag())
        .env(&env_var("SMOKE_OUT"), out)
        // WebView2's folder, the run's own: by default one per app in the machine's local data, which the run
        // before can still hold for a moment after its app exits, and then the next one starts late.
        .env("WEBVIEW2_USER_DATA_FOLDER", webview_folder(state))
        .limits(Limits {
            timeout: TIMEOUT,
            stdout: 8 << 20,
            stderr: 8 << 20,
        })
}

/// The guided setup's runs (#483/V1), each on a computer with no configuration and an empty home, at alternate
/// languages, as `setupSmoke` walks them: the probes refused in English and granted in Italian.
/// - `clean`: the tracker lacks two base labels. The setup applies its plan (the two labels, the agents' skill, this
///   computer's configuration), the probes are refused, and the run reaches the control room.
/// - `existing`: the tracker has everything. The setup writes the skill and this computer's configuration alone, and
///   the probes are granted.
/// - `nogh`: no `gh`. Nothing is read, and nothing is written.
/// - `noscope`: the token lacks the scope `project`. The GitHub step stops, and nothing is written.
const SETUP_RUNS: [(&str, Language); 4] = [
    ("clean", Language::En),
    ("existing", Language::It),
    ("nogh", Language::En),
    ("noscope", Language::It),
];

/// A setup fixture's responses moved to the tracker a computer with no configuration plans: the default repo and
/// Project title, under the user `gh` is signed in as (`example`), as the engine's cross test moves them.
fn setup_responses(name: &str) -> Value {
    let text = fs::read_to_string(Case::named(name).responses_path())
        .expect("the setup's fixture")
        .replace(
            "repos/example/tracker",
            &format!("repos/example/{}", default_repo()),
        );
    let mut value: Value = serde_json::from_str(&text).expect("the setup's fixture is JSON");
    if let Some(nodes) = value["owner"]["repositoryOwner"]["projectsV2"]["nodes"].as_array_mut() {
        for node in nodes {
            node["title"] = json!(default_project_title());
        }
    }
    value
}

/// The complete tracker without its last two base labels, which applying creates: the fake `gh` lists them after.
fn two_labels_missing() -> Value {
    let mut value = setup_responses("init-apply-complete");
    let key = format!(
        "GET repos/example/{}/labels?per_page=100&page=1",
        default_repo()
    );
    let read = value["rest"]
        .as_object_mut()
        .expect("the REST answers")
        .remove(&key)
        .expect("the labels' page");
    let base = base_labels();
    let dropped = [&base[base.len() - 1].name, &base[base.len() - 2].name];
    let names: Vec<Value> = read["body"]
        .as_array()
        .expect("the labels")
        .iter()
        .map(|label| label["name"].clone())
        .filter(|name| !dropped.iter().any(|dropped| name == *dropped))
        .collect();
    value["labels"] = json!(names);
    value["rest"][format!("POST repos/example/{}/labels", default_repo())] = json!({"body": {}});
    value
}

/// A state folder with no configuration, and `responses` in it.
fn setup_state(label: &str, responses: &Value) -> (PathBuf, PathBuf) {
    let state = prepare_state_dir(label);
    let _ = fs::remove_file(state.join("tracker.json"));
    let file = state.join("responses.json");
    fs::write(&file, responses.to_string()).expect("the responses");
    (state, file)
}

/// `regia` on `args` in `state`, on the fake `gh` of `responses`, or on none.
fn setup_cli(state: &Path, responses: &Path, args: &[&str], no_gh: bool) -> Output {
    let args: Vec<String> = args.iter().map(|&arg| arg.to_owned()).collect();
    let (mut launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&regia_binary(), &args, state),
        responses,
        state,
    );
    if no_gh {
        launch = launch.env(&Program::Gh.env_name(), state.join("no-such-gh"));
    }
    launch
        .env(&env_var("LANG"), "en")
        .run()
        .expect("regia runs")
}

/// Each item's id and outcome, in order, from `items`: `init plan --json`'s, or the setup's in the report.
fn ids_and_outcomes(items: &Value) -> Vec<(String, String)> {
    items
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    let word = |key: &str| item[key].as_str().unwrap_or_default().to_owned();
                    (word("item"), word("outcome"))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Whether `dir` holds a file, at any depth.
fn holds_a_file(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let path = entry.path();
            path.is_file() || holds_a_file(&path)
        })
    })
}

/// `responses` with a tracker that lists no issue yet, for the first project's look: the repo is the one the setup makes.
fn with_an_empty_tracker(mut responses: Value) -> Value {
    responses["issue_pages"] = json!([{"repository": {"issues": {
        "nodes": [], "pageInfo": {"endCursor": null, "hasNextPage": false}
    }}}]);
    responses["expect"] = json!({"o": "example", "r": default_repo()});
    responses
}

/// One run of the guided setup: `init plan` on the same fake `gh`, then the app on a computer with no configuration,
/// then the checks of `name`. What the run did, or what went wrong.
fn setup_run(name: &str, language: Language) -> Result<String, String> {
    let label = format!("smoke-setup-{name}-{language}");
    let responses = match name {
        "clean" => two_labels_missing(),
        "existing" => setup_responses("init-apply-complete"),
        "noscope" => setup_responses("init-plan-scope-missing"),
        _ => json!({}),
    };
    let no_gh = name == "nogh";
    let responses = with_an_empty_tracker(responses);
    // `init plan` first, in a folder of its own, with the desk project the setup suggests in this language.
    let desk = Catalog::new(language).message("setup-desk-suggested");
    let (cli_state, cli_responses) = setup_state(&format!("{label}-cli"), &responses);
    let planned = setup_cli(
        &cli_state,
        &cli_responses,
        &["init", "plan", "--desk-project", &desk, "--json"],
        no_gh,
    );
    let expected = if planned.status.success() {
        let printed: Value = serde_json::from_slice(&planned.stdout).expect("init plan's JSON");
        ids_and_outcomes(&printed["items"])
    } else {
        Vec::new()
    };

    let (state, file) = setup_state(&label, &responses);
    let out = state.join("smoke.json");
    let (mut launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&app_binary(), &[], &state),
        &file,
        &state,
    );
    if no_gh {
        launch = launch.env(&Program::Gh.env_name(), state.join("no-such-gh"));
    }
    let start = Instant::now();
    let output = app_launch(launch, language, &state, &out)
        .run()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "the app exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let report: Value = read_json(&out);
    let setup = &report["setup"];
    let mut problems = Vec::new();
    if report["language"] != language.tag() {
        problems.push(format!("language is {}", report["language"]));
    }
    let shown = ids_and_outcomes(&setup["items"]);
    if shown != expected {
        problems.push(format!(
            "the plan's items: the setup shows {shown:?}, init plan says {expected:?}"
        ));
    }
    if no_gh == planned.status.success() {
        problems.push(format!(
            "init plan exited with {}, without gh: {no_gh}",
            planned.status
        ));
    }
    let word = |key: &str| setup[key].as_str().unwrap_or_default().to_owned();
    // The guided demo (#845): the tour's seven steps (app/ui/src/lib/demo/tour.svelte.ts), each on its screen, no
    // command of the app asked between its opening and its exit, and back at the last step.
    let demo = &setup["demo"];
    let walked = demo["steps"].as_array().map_or(0, Vec::len);
    let demo_asked = demo["asked"].as_array().map_or(usize::MAX, Vec::len);
    if walked != 7 || demo_asked != 0 || demo["back"] != "#/setup/finish" {
        problems.push(format!(
            "the demo walked {walked} steps, asked {} and came back to {}",
            demo["asked"], demo["back"]
        ));
    }
    // The first project (#846): offered only once every step is done; a no writes nothing.
    let first = &setup["first"];
    let done = !no_gh && name != "noscope";
    let said = |key: &str| first[key].as_str().unwrap_or_default().to_owned();
    if first["offered"] != done {
        problems.push(format!("the first project is offered {}", first["offered"]));
    }
    let folder = PathBuf::from(said("folder"));
    if done
        && (said("standing") != "ready"
            || said("ended") != "declined"
            || !said("plan").contains(&format!("example/{}", default_repo()))
            || !folder.starts_with(&state)
            || folder.exists())
    {
        problems.push(format!("the first project: {first}"));
    }
    if word("controller") != "off" {
        problems.push(format!("the controller is {}", word("controller")));
    }
    let writes = writes_of_run(&state).len();
    let config =
        local_config_file(&state).is_file() && anchor_file(&app_config_dir(&state)).is_file();
    let skill = holds_a_file(&state.join(".claude").join("skills"))
        && holds_a_file(&state.join(".agents").join("skills"));
    let all_done = ["tools", "github", "tracker", "services"]
        .iter()
        .all(|step| setup["steps"][step] == true);
    if no_gh || name == "noscope" {
        let config_dir = app_config_dir(&state);
        if word("applied") != "none" || word("probes") != "none" {
            problems.push(format!(
                "applied {}, probes {}",
                word("applied"),
                word("probes")
            ));
        }
        let held = holds_a_file(&config_dir);
        if writes != 0 || state.join("tracker.json").exists() || held || skill {
            problems.push(format!(
                "something was written: {writes} writes to the tracker, a file in the configuration's folder {held}, the skill {skill}"
            ));
        }
        let stopped = if no_gh { "tools" } else { "github" };
        if setup["steps"][stopped] != false {
            problems.push(format!("the step {stopped} is done: {}", setup["steps"]));
        }
    } else {
        let wanted_writes = if name == "clean" { 2 } else { 0 };
        if word("applied") != "done" || word("probes") != "done" {
            problems.push(format!(
                "applied {}, probes {}",
                word("applied"),
                word("probes")
            ));
        }
        if !all_done || word("end") != "#/brief" {
            problems.push(format!(
                "the steps {} and the end {}",
                setup["steps"],
                word("end")
            ));
        }
        if writes != wanted_writes || !config || !skill {
            problems.push(format!(
                "{writes} writes to the tracker, the configuration written {config}, the skill installed {skill}"
            ));
        }
        // What the probes' answer leaves, as `regia budget` reads it on this computer.
        let budget = setup_cli(&state, &file, &["budget", "--json"], false);
        let printed: Value = serde_json::from_slice(&budget.stdout).unwrap_or_default();
        let off = ["claude", "codex"]
            .iter()
            .all(|provider| printed["provider"][provider]["status"] == "probe_off");
        if off != (name == "clean") {
            problems.push(format!(
                "regia budget says probe_off {off}: {}",
                printed["provider"]
            ));
        }
    }
    if problems.is_empty() {
        Ok(format!(
            "{} items as init plan's, applied {}, probes {}, {writes} writes, controller {}, the demo's {walked} steps with no command, after {:.1}s",
            shown.len(),
            word("applied"),
            word("probes"),
            word("controller"),
            start.elapsed().as_secs_f32()
        ))
    } else {
        Err(problems.join("; "))
    }
}

/// The CLI's brief on `case`, with its state folder and its dossier.
fn cli_brief(case: &Case) -> Value {
    let run = run_case_on_dossier(&format!("smoke-cli-{}", case.name), case, |_| Vec::new());
    assert_eq!(run.exit, Some(0), "the CLI brief: {}", run.stderr);
    serde_json::from_slice(&run.stdout).expect("the CLI brief is JSON")
}

fn main() -> ExitCode {
    let camera = Camera::of_this_system();
    match &camera {
        Some(camera) => println!(
            "the moviola's views are photographed in the {} run, with {}",
            Language::ALL[0].tag(),
            camera.program.display()
        ),
        None => println!(
            "the moviola's views are not photographed on {}: no screenshot tool here",
            std::env::consts::OS
        ),
    }
    let mut failed = false;
    for name in ["core", "full"] {
        let case = Case::named(name);
        // The core case's Objectives point at the moviola's fixtures, for its views: the CLI and the app read that
        // same tracker.
        let tracker = (name == "core").then(|| tracker_with_registry(&case.responses_path()));
        let expected = match &tracker {
            Some(tracker) => {
                run_rust("smoke-cli-core", &case.spec.args, tracker).expect("the CLI brief")
            }
            None => cli_brief(&case),
        };
        if name == "full" {
            assert_eq!(
                headings(&expected).len(),
                6,
                "the full case fills the three sections of this machine"
            );
        }
        for (index, language) in Language::ALL.into_iter().enumerate() {
            // The views once, in the first language of the case whose Objectives point at the moviola.
            let camera = camera.as_ref().filter(|_| tracker.is_some() && index == 0);
            let tracker = tracker.as_deref();
            if let Err(message) = check(language, &case, tracker, &expected, camera, None) {
                eprintln!("FAILED {message}");
                failed = true;
            }
        }
        // WebView2 is Windows's, and so are the app's other attempts.
        if name == "core" && cfg!(windows) {
            let (language, tracker) = (Language::ALL[0], tracker.as_deref());
            if let Err(message) = check(language, &case, tracker, &expected, None, Some(HELD)) {
                eprintln!("FAILED with WebView2's folder held: {message}");
                failed = true;
            }
            match without_webview2() {
                Ok(took) => println!("without WebView2: ended after {:.1}s", took.as_secs_f32()),
                Err(message) => {
                    eprintln!("FAILED without WebView2: {message}");
                    failed = true;
                }
            }
        }
    }
    for (name, language) in SETUP_RUNS {
        match setup_run(name, language) {
            Ok(summary) => println!("setup {name}, {language}: {summary}"),
            Err(message) => {
                eprintln!("FAILED setup {name}, {language}: {message}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        println!(
            "the app shows the CLI's brief in {} languages, with the sections of this machine, and walks the guided setup in {} runs",
            Language::ALL.len(),
            SETUP_RUNS.len()
        );
        ExitCode::SUCCESS
    }
}
