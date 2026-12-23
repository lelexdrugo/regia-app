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
//!     cargo run -p regia-conformance --bin app-smoke

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use regia_conformance::{
    Case, bin_dir, fixture_for_rust, fixtures_root, placed_responses, prepare_case_state,
    prepare_dossier, prepare_state_dir, read_json, run_case_on_dossier, run_rust,
};
use regia_core::{base_labels, registry_key, registry_marker};
use regia_exec::{ExecError, Launch, Limits, Output};
use regia_i18n::{Catalog, Language};
use regia_identity::env_var;
use serde::Deserialize;
use serde_json::{Value, json};

/// A language's run, the views included; the app's own watchdog ends a run that never reports before this.
const TIMEOUT: Duration = Duration::from_secs(180);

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
        ids.push("brief-offtracker");
    }
    ids
}

/// One run of the app on `case` in `language`: on `tracker` in place of the case's responses when there is one, and
/// photographing the views with `camera` when there is one.
fn check(
    language: Language,
    case: &Case,
    tracker: Option<&Path>,
    expected: &Value,
    camera: Option<&Camera>,
) -> Result<(), String> {
    let (state, responses) = prepared(&format!("smoke-{}-{language}", case.name), case);
    let responses = tracker.map_or(responses, Path::to_path_buf);
    let out = state.join("smoke.json");
    let app = bin_dir().join(format!(
        "{}-app{}",
        regia_identity::PRODUCT_NAME,
        std::env::consts::EXE_SUFFIX
    ));
    let (launch, _) = fixture_for_rust(
        regia_exec::harness::launch(&app, &[], &state),
        &responses,
        &state,
    );
    let launch = launch
        .env(&env_var("LANG"), language.tag())
        .env(&env_var("SMOKE_OUT"), &out)
        // WebView2's folder, the run's own: by default one per app in the machine's local data, which the run
        // before can still hold for a moment after its app exits, and then the next one fails to start.
        .env("WEBVIEW2_USER_DATA_FOLDER", state.join("webview2"))
        .limits(Limits {
            timeout: TIMEOUT,
            stdout: 8 << 20,
            stderr: 8 << 20,
        });
    let shots = state.join("shots");

    let start = Instant::now();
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
        "{}, {language}: reported after {:.1}s: {:?}",
        case.name,
        start.elapsed().as_secs_f32(),
        report.sections
    );

    let mut problems = Vec::new();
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
            if let Err(message) = check(language, &case, tracker.as_deref(), &expected, camera) {
                eprintln!("FAILED {message}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        println!(
            "the app shows the CLI's brief in {} languages, with the sections of this machine",
            Language::ALL.len()
        );
        ExitCode::SUCCESS
    }
}
