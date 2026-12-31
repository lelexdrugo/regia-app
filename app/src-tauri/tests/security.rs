//! The threat model's checks on the app's own files (dossier, `docs/app/architettura/modello-minacce.md`, §6):
//! V01 the capabilities, V02 the three lists of commands, V05 `tauri.conf.json` and the release configuration
//! fused over it (what `release.yml` passes with `--config`), V08 no markup from strings in
//! the frontend, V27 no devtools in a release build, V28 no listener on the webview's events. Each check returns
//! the problems it finds, so that every test can also show its check failing on an altered copy.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// The exact policy, with ADR 0001 §9's six directives first and the threat model's other seven after
/// (§3.5): `base-uri` and `form-action` do not fall back to `default-src`, and the rest say it again.
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; \
                   connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'; \
                   frame-src 'none'; worker-src 'none'; media-src 'none'; manifest-src 'none'";

/// The commands of the threat model's §3.4: no other command may reach the webview without a new row there.
/// `get_snapshot` has none yet: it is the route of a sidecar that the gate of #400 of the dossier turned into a
/// command (row F132 of the dossier's inventory), and the row is to add. `close_daily` writes the dailies' note
/// (#479), with its row there. `get_machine_sections` is the brief's second phase (#450), with its row there.
/// `get_story` is the story as text, the document of `moviola export`, with its row there. `run_first_project_step` makes
/// the first project (#846), and its row is to add.
const COMMANDS_OF_THE_MODEL: [&str; 45] = [
    "get_app_info",
    "get_setup_status",
    "get_brief",
    "get_machine_sections",
    "list_projects",
    "get_project",
    "get_task",
    "get_document",
    "get_timeline",
    "get_snapshot",
    "get_story",
    "list_sessions",
    "get_session_transcript",
    "get_daily",
    "get_console_feed",
    "get_settings",
    "get_controller_status",
    "run_setup_step",
    "decide_gate",
    "defer_gate",
    "set_settings",
    "open_session",
    "open_external_link",
    "copy_context_pack",
    "close_daily",
    "leave_idea",
    "get_session",
    "stop_session",
    "set_controller_state",
    "release_session",
    "check_for_update",
    "install_update",
    "export_diagnostics",
    "get_levers",
    "get_project_levers",
    "set_project_levers",
    "set_budget_levers",
    "get_dailies_schedule",
    "set_dailies_schedule",
    "start_dailies",
    "get_programs",
    "confirm_programs",
    "get_dailies_file",
    "get_github",
    "run_first_project_step",
];

/// The commands of the model that are not written yet. A build declares all the others, no more and no fewer: the task
/// that writes one of these takes its name out of here.
const NOT_WRITTEN_YET: [&str; 4] = [
    "get_project",
    "get_document",
    "open_external_link",
    "export_diagnostics",
];

/// The only core permissions the model admits (§3.3), and only once a view listens to the core's events.
const CORE_PERMISSIONS: [&str; 2] = ["core:event:allow-listen", "core:event:allow-unlisten"];

/// Plugin prefixes no capability may name (V01).
const FORBIDDEN_PREFIXES: [&str; 18] = [
    "shell:",
    "fs:",
    "http:",
    "opener:",
    "process:",
    "dialog:",
    "clipboard-manager:",
    "store:",
    "sql:",
    "stronghold:",
    "upload:",
    "websocket:",
    "os:",
    "notification:",
    "global-shortcut:",
    "autostart:",
    "updater:",
    "deep-link:",
];

fn app_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&read(path)).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// `get_brief` → `allow-get-brief`: the identifier `AppManifest::commands` generates (closes the threat
/// model's first [NV] of V29: the build fails on an identifier that does not exist).
fn permission_of(command: &str) -> String {
    format!("allow-{}", command.replace('_', "-"))
}

/// A named change to a copy of a file, which its check must notice.
type Alteration = (&'static str, fn(&mut Value));

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

// V01 ----------------------------------------------------------------------------------------------------

fn capability_problems(capability: &Value, allowed_commands: &[&str]) -> Vec<String> {
    let mut problems = Vec::new();
    if capability.get("remote").is_some() {
        problems.push("a remote origin may reach the IPC".to_owned());
    }
    if strings(&capability["windows"]) != ["main"] {
        problems.push(format!(
            "windows is {}, not exactly [\"main\"]",
            capability["windows"]
        ));
    }
    if capability.get("webviews").is_some() {
        problems.push("the capability names webviews".to_owned());
    }
    let Some(permissions) = capability["permissions"].as_array() else {
        problems.push("permissions is not a list of identifiers".to_owned());
        return problems;
    };
    for permission in permissions {
        let Some(permission) = permission.as_str() else {
            problems.push(format!("a scoped permission: {permission}"));
            continue;
        };
        if let Some(prefix) = FORBIDDEN_PREFIXES
            .iter()
            .find(|prefix| permission.starts_with(*prefix))
        {
            problems.push(format!("{permission}: the {prefix} plugin is forbidden"));
        }
        if permission == "core:default"
            || (permission.starts_with("core:") && permission.ends_with(":default"))
        {
            problems.push(format!(
                "{permission}: a default set grants devtools and emit"
            ));
        }
        if permission.starts_with("core:event:allow-emit")
            || permission.starts_with("core:webview:allow-create")
            || permission.contains("internal-toggle-devtools")
        {
            problems.push(format!("{permission} is forbidden"));
        }
        let own = allowed_commands
            .iter()
            .any(|command| permission_of(command) == permission);
        if !own && !CORE_PERMISSIONS.contains(&permission) {
            problems.push(format!("{permission} is not in the versioned list"));
        }
    }
    problems
}

fn admitted_commands() -> Vec<&'static str> {
    COMMANDS_OF_THE_MODEL.to_vec()
}

/// Only `main.json` is compiled into a release build: `build.rs` reads `capabilities/*.json` without
/// recursion, and the smoke capability lives one folder down. The measure build's is in a folder of its own beside
/// `capabilities`, where the patterns of the other two builds do not look.
#[test]
fn v01_one_capability_covers_the_window_and_it_stays_minimal() {
    let directory = app_dir().join("capabilities");
    let mut files: Vec<String> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(
        files,
        ["main.json"],
        "a release build compiles every file here"
    );

    let main = read_json(&directory.join("main.json"));
    assert_eq!(main["identifier"], "main");
    assert_eq!(
        capability_problems(&main, &admitted_commands()),
        Vec::<String>::new(),
        "capabilities/main.json"
    );

    let smoke = read_json(&directory.join("smoke/smoke.json"));
    let smoke_commands = ["smoke_report", "smoke_corpus", "smoke_capture"];
    assert_eq!(
        capability_problems(&smoke, &smoke_commands),
        Vec::<String>::new(),
        "capabilities/smoke/smoke.json"
    );
    assert_eq!(
        strings(&smoke["permissions"]),
        [
            "allow-smoke-report",
            "allow-smoke-corpus",
            "allow-smoke-capture",
            "core:event:allow-listen",
            "core:event:allow-unlisten"
        ]
    );

    let measure = read_json(&app_dir().join("capabilities-measure/measure.json"));
    assert_eq!(
        capability_problems(&measure, &["measure_mark"]),
        Vec::<String>::new(),
        "capabilities-measure/measure.json"
    );
    assert_eq!(strings(&measure["permissions"]), ["allow-measure-mark"]);
}

#[test]
fn v01_fails_on_each_alteration_of_the_capability() {
    let main = read_json(&app_dir().join("capabilities/main.json"));
    let alterations: [Alteration; 10] = [
        ("core:default", |c| {
            c["permissions"]
                .as_array_mut()
                .unwrap()
                .push(json!("core:default"))
        }),
        ("core:window:default", |c| {
            c["permissions"]
                .as_array_mut()
                .unwrap()
                .push(json!("core:window:default"))
        }),
        ("shell", |c| {
            c["permissions"]
                .as_array_mut()
                .unwrap()
                .push(json!("shell:allow-execute"))
        }),
        ("fs", |c| {
            c["permissions"]
                .as_array_mut()
                .unwrap()
                .push(json!("fs:allow-read-file"))
        }),
        ("emit", |c| {
            c["permissions"]
                .as_array_mut()
                .unwrap()
                .push(json!("core:event:allow-emit"))
        }),
        ("devtools", |c| {
            c["permissions"]
                .as_array_mut()
                .unwrap()
                .push(json!("core:webview:allow-internal-toggle-devtools"))
        }),
        ("an unknown command", |c| {
            c["permissions"]
                .as_array_mut()
                .unwrap()
                .push(json!("allow-run-anything"))
        }),
        ("remote", |c| {
            c["remote"] = json!({ "urls": ["https://example.com"] })
        }),
        ("every window", |c| c["windows"] = json!(["*"])),
        ("a second window", |c| {
            c["windows"] = json!(["main", "other"])
        }),
    ];
    for (name, alter) in alterations {
        let mut altered = main.clone();
        alter(&mut altered);
        assert!(
            !capability_problems(&altered, &admitted_commands()).is_empty(),
            "V01 misses {name}"
        );
    }
}

// V02 ----------------------------------------------------------------------------------------------------

/// The quoted names of a `const <name>: &[&str] = &[...];` in `build.rs`.
fn build_list(source: &str, name: &str) -> Vec<String> {
    let declaration = format!("const {name}: &[&str] = &[");
    let start = source
        .find(&declaration)
        .unwrap_or_else(|| panic!("build.rs has no {name}"))
        + declaration.len();
    let body = &source[start..];
    let body = &body[..body.find("];").unwrap()];
    body.split(',')
        .map(|item| item.trim().trim_matches('"').to_owned())
        .filter(|item| !item.is_empty())
        .collect()
}

/// The command names in each `generate_handler![...]` of `main.rs`, without their module path.
fn handler_lists(source: &str) -> Vec<Vec<String>> {
    source
        .match_indices("generate_handler![")
        .map(|(start, needle)| {
            let body = &source[start + needle.len()..];
            let body = &body[..body.find(']').unwrap()];
            body.split(',')
                .map(|item| {
                    item.trim()
                        .rsplit("::")
                        .next()
                        .unwrap_or_default()
                        .to_owned()
                })
                .filter(|item| !item.is_empty())
                .collect()
        })
        .collect()
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

/// The commands of each build in its three places: the list in `build.rs`, the handlers in `main.rs`, and the
/// capability that grants them. A release build has `COMMANDS` alone; the smoke and the measure build add their own,
/// each granted by a capability only that build compiles.
fn command_list_problems(s: &Sources) -> Vec<String> {
    let mut problems = Vec::new();
    let release = sorted(build_list(&s.build, "COMMANDS"));
    let handlers: Vec<Vec<String>> = handler_lists(&s.main).into_iter().map(sorted).collect();
    if handlers.len() != 3 {
        problems.push(format!(
            "{} generate_handler! lists, not one per build",
            handlers.len()
        ));
    }
    if !handlers.contains(&release) {
        problems.push(format!(
            "no generate_handler! registers exactly {release:?}: {handlers:?}"
        ));
    }
    for (name, list, capability) in [
        ("main.json", "COMMANDS", &s.capability),
        ("smoke.json", "SMOKE_COMMANDS", &s.smoke),
        ("measure.json", "MEASURE_COMMANDS", &s.measure),
    ] {
        let own = sorted(build_list(&s.build, list));
        if list != "COMMANDS" {
            let all = sorted([release.clone(), own.clone()].concat());
            if !handlers.contains(&all) {
                problems.push(format!(
                    "no generate_handler! registers exactly {all:?}: {handlers:?}"
                ));
            }
        }
        let granted = sorted(
            strings(&capability["permissions"])
                .into_iter()
                .filter(|permission| !CORE_PERMISSIONS.contains(permission))
                .map(str::to_owned)
                .collect(),
        );
        let expected = sorted(own.iter().map(|command| permission_of(command)).collect());
        if granted != expected {
            problems.push(format!(
                "{name} grants {granted:?}, build.rs declares {expected:?}"
            ));
        }
    }
    for command in &release {
        if !admitted_commands().contains(&command.as_str()) {
            problems.push(format!(
                "{command} is not a command of the threat model's §3.4"
            ));
        }
        if NOT_WRITTEN_YET.contains(&command.as_str()) {
            problems.push(format!(
                "{command} is declared and listed as not written yet"
            ));
        }
    }
    for command in admitted_commands() {
        if !NOT_WRITTEN_YET.contains(&command) && !release.iter().any(|name| name == command) {
            problems.push(format!(
                "{command} is a command of the model that no build declares"
            ));
        }
    }
    problems
}

#[derive(Clone)]
struct Sources {
    build: String,
    main: String,
    capability: Value,
    smoke: Value,
    measure: Value,
}

fn sources() -> Sources {
    let dir = app_dir();
    Sources {
        build: read(&dir.join("build.rs")),
        main: read(&dir.join("src/main.rs")),
        capability: read_json(&dir.join("capabilities/main.json")),
        smoke: read_json(&dir.join("capabilities/smoke/smoke.json")),
        measure: read_json(&dir.join("capabilities-measure/measure.json")),
    }
}

#[test]
fn v02_build_rs_the_handlers_and_the_capability_list_the_same_commands() {
    assert_eq!(command_list_problems(&sources()), Vec::<String>::new());
}

type SourcesAlteration = (&'static str, fn(&mut Sources));

fn grant(capability: &mut Value, permission: &str) {
    capability["permissions"]
        .as_array_mut()
        .unwrap()
        .push(json!(permission));
}

#[test]
fn v02_fails_when_one_list_drifts() {
    let alterations: [SourcesAlteration; 6] = [
        ("a handler no capability allows", |s| {
            s.main = s
                .main
                .replacen("generate_handler![", "generate_handler![read_file, ", 1);
        }),
        ("a command build.rs forgot", |s| {
            let without = s.build.replacen(", \"get_brief\"", "", 1);
            assert_ne!(without, s.build, "the alteration must change build.rs");
            s.build = without;
        }),
        ("a permission with no handler", |s| {
            grant(&mut s.capability, "allow-get-daily");
        }),
        ("a smoke grant of a release command", |s| {
            grant(&mut s.smoke, "allow-get-brief");
        }),
        ("a measure grant of a release command", |s| {
            grant(&mut s.measure, "allow-get-brief");
        }),
        ("the measure's mark among the release's commands", |s| {
            s.build = s
                .build
                .replacen("\"get_app_info\"", "\"get_app_info\", \"measure_mark\"", 1);
        }),
    ];
    for (name, alter) in alterations {
        let mut altered = sources();
        alter(&mut altered);
        assert!(
            !command_list_problems(&altered).is_empty(),
            "V02 misses {name}"
        );
    }
}

/// The list is exact both ways: a command taken away by mistake from all three places agrees with itself and is still
/// missed, and one that gets written has to leave the list of those not written yet.
#[test]
fn v02_fails_when_a_command_goes_or_one_not_written_arrives() {
    let mut gone = sources();
    let build = gone.build.replacen(", \"get_brief\"", "", 1);
    assert_ne!(build, gone.build, "the alteration must change build.rs");
    gone.build = build;
    assert_eq!(gone.main.matches("        get_brief,").count(), 3);
    gone.main = gone.main.replace("        get_brief,", "");
    let permissions = gone.capability["permissions"].as_array_mut().unwrap();
    permissions.retain(|permission| permission != "allow-get-brief");
    assert_eq!(
        command_list_problems(&gone),
        ["get_brief is a command of the model that no build declares"]
    );

    let mut arrived = sources();
    arrived.build =
        arrived
            .build
            .replacen("\"get_app_info\"", "\"get_app_info\", \"get_project\"", 1);
    arrived.main = arrived
        .main
        .replace("generate_handler![", "generate_handler![get_project, ");
    grant(&mut arrived.capability, "allow-get-project");
    assert_eq!(
        command_list_problems(&arrived),
        ["get_project is declared and listed as not written yet"]
    );
}

// V05 ----------------------------------------------------------------------------------------------------

fn csp_directive<'a>(csp: &'a str, name: &str) -> Vec<&'a str> {
    csp.split(';')
        .map(str::trim)
        .find_map(|directive| {
            let mut tokens = directive.split_whitespace();
            (tokens.next() == Some(name)).then(|| tokens.collect())
        })
        .unwrap_or_default()
}

fn config_problems(conf: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    let app = &conf["app"];
    let security = &app["security"];
    match security["csp"].as_str() {
        None => problems.push(format!("csp is {}, not the policy string", security["csp"])),
        Some(csp) => {
            if csp != CSP {
                problems.push(format!("csp is not the exact policy: {csp}"));
            }
            for directive in [
                "script-src",
                "connect-src",
                "img-src",
                "font-src",
                "style-src",
                "default-src",
            ] {
                for token in csp_directive(csp, directive) {
                    if token.starts_with("'unsafe-")
                        || ["*", "http:", "https:", "data:", "blob:"].contains(&token)
                    {
                        problems.push(format!("{directive} allows {token}"));
                    }
                }
            }
        }
    }
    if app["withGlobalTauri"] != json!(false) {
        problems.push(format!(
            "withGlobalTauri is {}, not false",
            app["withGlobalTauri"]
        ));
    }
    if security["freezePrototype"] != json!(true) {
        problems.push("freezePrototype is not true".to_owned());
    }
    if security["assetProtocol"] != json!({ "enable": false }) {
        problems.push(format!(
            "assetProtocol is {}, not {{\"enable\": false}}",
            security["assetProtocol"]
        ));
    }
    for forbidden in [
        "devCsp",
        "capabilities",
        "dangerousDisableAssetCspModification",
    ] {
        if security.get(forbidden).is_some() {
            problems.push(format!("security sets {forbidden}"));
        }
    }
    if security["headers"].get("Content-Security-Policy").is_some() {
        problems.push("the CSP is set as a header too".to_owned());
    }
    if conf["build"].get("devUrl").is_some() {
        problems.push("a devUrl serves the assets without the CSP".to_owned());
    }
    let windows = app["windows"].as_array().cloned().unwrap_or_default();
    if windows.len() != 1 || windows[0]["label"] != "main" || windows[0]["create"] != json!(false) {
        problems.push("the one window, main, is not left to Rust with create: false".to_owned());
    }
    for window in &windows {
        if window
            .get("useHttpsScheme")
            .is_some_and(|value| value != &json!(false))
        {
            problems.push("useHttpsScheme moves the app's origin on Windows".to_owned());
        }
        if window.get("url").is_some() {
            problems.push("the window names a url".to_owned());
        }
        if window
            .get("devtools")
            .is_some_and(|value| value != &json!(false))
        {
            problems.push("the window turns the devtools on".to_owned());
        }
    }
    problems.extend(updater_problems(&conf["plugins"]["updater"]));
    problems
}

/// V21 on the configuration (threat model §3.10): no switch that loosens the transport, the certificates or
/// the versions, whichever spelling the plugin accepts (`allowDowngrades` or `allow-downgrades`); signatures
/// that carry their version; https endpoints; and a key that is empty (updates off, until the owner generates
/// it) or a minisign key.
fn updater_problems(updater: &Value) -> Vec<String> {
    let Some(fields) = updater.as_object() else {
        return vec!["plugins.updater is missing: the plugin would not start".to_owned()];
    };
    let mut problems = Vec::new();
    let loosening = [
        "dangerousinsecuretransportprotocol",
        "dangerousacceptinvalidcerts",
        "dangerousacceptinvalidhostnames",
        "allowdowngrades",
    ];
    for (name, value) in fields {
        let plain = name.replace(['-', '_'], "").to_ascii_lowercase();
        if loosening.contains(&plain.as_str()) && value != &json!(false) {
            problems.push(format!("the updater sets {name}"));
        }
    }
    if updater["requireSignedVersion"] != json!(true) {
        problems.push("requireSignedVersion is not true".to_owned());
    }
    if strings(&updater["endpoints"])
        .iter()
        .any(|endpoint| !endpoint.starts_with("https://"))
    {
        problems.push("an updater endpoint is not https".to_owned());
    }
    match updater["pubkey"].as_str() {
        None => problems.push("the updater has no pubkey field".to_owned()),
        Some("") => {}
        Some(key) if regia_update::key_decodes(key) => {}
        Some(_) => problems.push("the updater's pubkey is not a minisign public key".to_owned()),
    }
    problems
}

#[test]
fn v05_tauri_conf_has_the_exact_csp_and_the_safe_switches() {
    let conf = read_json(&app_dir().join("tauri.conf.json"));
    assert_eq!(config_problems(&conf), Vec::<String>::new());
}

#[test]
fn v05_fails_on_each_alteration_of_the_configuration() {
    let conf = read_json(&app_dir().join("tauri.conf.json"));
    let alterations: [Alteration; 21] = [
        ("devtools on", |c| {
            c["app"]["windows"][0]["devtools"] = json!(true)
        }),
        ("downgrades", |c| {
            c["plugins"]["updater"]["allowDowngrades"] = json!(true)
        }),
        ("downgrades, kebab-case", |c| {
            c["plugins"]["updater"]["allow-downgrades"] = json!(true)
        }),
        ("invalid certificates", |c| {
            c["plugins"]["updater"]["dangerousAcceptInvalidCerts"] = json!(true)
        }),
        ("invalid hostnames", |c| {
            c["plugins"]["updater"]["dangerous-accept-invalid-hostnames"] = json!(true)
        }),
        ("unsigned versions", |c| {
            c["plugins"]["updater"]["requireSignedVersion"] = json!(false)
        }),
        ("a key that is no key", |c| {
            c["plugins"]["updater"]["pubkey"] = json!("bm90IGEga2V5")
        }),
        ("no updater configuration", |c| c["plugins"] = json!({})),
        ("unsafe-inline", |c| {
            c["app"]["security"]["csp"] =
                json!(CSP.replace("script-src 'self'", "script-src 'self' 'unsafe-inline'"))
        }),
        ("unsafe-eval", |c| {
            c["app"]["security"]["csp"] =
                json!(CSP.replace("script-src 'self'", "script-src 'self' 'unsafe-eval'"))
        }),
        ("https images", |c| {
            c["app"]["security"]["csp"] =
                json!(CSP.replace("img-src 'self'", "img-src 'self' https:"))
        }),
        ("no policy", |c| c["app"]["security"]["csp"] = Value::Null),
        ("a global Tauri", |c| {
            c["app"]["withGlobalTauri"] = json!(true)
        }),
        ("the asset protocol", |c| {
            c["app"]["security"]["assetProtocol"] = json!({ "enable": true })
        }),
        ("no frozen prototype", |c| {
            c["app"]["security"]["freezePrototype"] = json!(false)
        }),
        ("CSP modification off", |c| {
            c["app"]["security"]["dangerousDisableAssetCspModification"] = json!(true)
        }),
        ("a dev policy", |c| {
            c["app"]["security"]["devCsp"] = json!("default-src *")
        }),
        ("a window Tauri creates", |c| {
            c["app"]["windows"][0]["create"] = json!(true)
        }),
        ("https on Windows", |c| {
            c["app"]["windows"][0]["useHttpsScheme"] = json!(true)
        }),
        ("a dev server", |c| {
            c["build"]["devUrl"] = json!("http://localhost:1420")
        }),
        (
            "an http updater",
            |c| {
                c["plugins"]["updater"] = json!({ "endpoints": ["http://example.com/latest.json"] })
            },
        ),
    ];
    for (name, alter) in alterations {
        let mut altered = conf.clone();
        alter(&mut altered);
        assert!(!config_problems(&altered).is_empty(), "V05 misses {name}");
    }
}

// V05 on the release configuration ----------------------------------------------------------------------

/// What the release configuration may add to `tauri.conf.json`, as JSON pointers to the leaves it sets, each with
/// its reason. Any other key, new or overriding, fails V05 until someone adds it here with the reason it is safe.
const RELEASE_ADDITIONS: [(&str, &str); 1] = [(
    "/bundle/externalBin",
    "the CLI beside the app: release.yml copies it to binaries/ first, and the package carries it next to the app",
)];

fn release_additions() -> Vec<&'static str> {
    RELEASE_ADDITIONS.iter().map(|(path, _)| *path).collect()
}

/// JSON Merge Patch (RFC 7396): an object merges key by key, `null` deletes the key, and anything else (an array
/// too) replaces. It is what the Tauri CLI does with every `--config`: `load_config` in
/// `crates/tauri-cli/src/helpers/config.rs` of tauri-cli 2.12.4, the version `TAURI_CLI` pins in release.yml,
/// folds the files together and applies the result with `json_patch::merge`, the RFC's algorithm.
fn merge_patch(target: &mut Value, patch: &Value) {
    let Value::Object(patch) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = json!({});
    }
    if let Value::Object(object) = target {
        for (key, value) in patch {
            if value.is_null() {
                object.remove(key);
            } else {
                merge_patch(object.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
    }
}

/// The JSON pointers a patch sets: every leaf, where a leaf is a scalar, an array, a `null` or an empty object.
fn leaves(patch: &Value, at: &str, out: &mut Vec<String>) {
    match patch {
        Value::Object(map) if !map.is_empty() => {
            for (key, value) in map {
                leaves(value, &format!("{at}/{key}"), out);
            }
        }
        _ => out.push(at.to_owned()),
    }
}

/// The `--config` arguments of every `tauri build` in a workflow, one list per invocation, in order. A shell
/// line may continue with a backslash; what follows a bare `--` goes to cargo, whose `--config` is another thing.
/// Both `--config=file` and `--config file` are read; a `-c file` is kept as the text `-c file`, which is no file,
/// so it fails the check and tells the author to spell it out.
fn tauri_builds(workflow: &str) -> Vec<Vec<String>> {
    let mut lines = Vec::new();
    let mut pending = String::new();
    for line in workflow.lines() {
        match line.trim_end().strip_suffix('\\') {
            Some(head) => {
                pending.push_str(head);
                pending.push(' ');
            }
            None => {
                pending.push_str(line);
                lines.push(std::mem::take(&mut pending));
            }
        }
    }
    let mut builds = Vec::new();
    for line in lines
        .iter()
        .filter(|line| !line.trim_start().starts_with('#'))
    {
        let tokens: Vec<&str> = line
            .split_whitespace()
            .map(|token| token.trim_matches(['"', '\'']))
            .collect();
        let Some(cli) = tokens
            .iter()
            .position(|token| matches!(*token, "$TAURI_CLI" | "${TAURI_CLI}"))
        else {
            continue;
        };
        if tokens.get(cli + 1) != Some(&"build") {
            continue;
        }
        let mut configs = Vec::new();
        let mut rest = tokens[cli + 2..].iter();
        while let Some(token) = rest.next() {
            if *token == "--" {
                break;
            } else if *token == "--config" {
                configs.push(rest.next().unwrap_or(&"").to_string());
            } else if *token == "-c" {
                configs.push(format!("-c {}", rest.next().unwrap_or(&"")));
            } else if let Some(file) = token.strip_prefix("--config=") {
                configs.push(file.to_owned());
            }
        }
        builds.push(configs);
    }
    builds
}

/// V05 on one fused configuration: the files merged over the base in the order the CLI takes them, no key set
/// that `allowed` does not name, and the same checks as the base on the result. The second check also catches a
/// key that a `null` deletes, which the first sees only as a leaf.
fn fused_problems(base: &Value, patches: &[(String, Value)], allowed: &[&str]) -> Vec<String> {
    let mut fused = base.clone();
    let mut problems = Vec::new();
    for (name, patch) in patches {
        let mut paths = Vec::new();
        leaves(patch, "", &mut paths);
        for path in paths {
            if !allowed.contains(&path.as_str()) {
                problems.push(format!(
                    "{name} sets {path:?}, which is not one of the declared additions (RELEASE_ADDITIONS)"
                ));
            }
        }
        merge_patch(&mut fused, patch);
    }
    problems.extend(
        config_problems(&fused)
            .into_iter()
            .map(|problem| format!("the fused configuration: {problem}")),
    );
    problems
}

/// V05 on what the release builds: each `tauri build` of the workflow, with the files its `--config` names, read
/// through `files` (`None` when the name is no file of the repo). Nothing here names a file: a new `--config`
/// enters the check by being written in release.yml.
fn release_config_problems(
    workflow: &str,
    base: &Value,
    allowed: &[&str],
    files: &dyn Fn(&str) -> Option<String>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let builds = tauri_builds(workflow);
    if builds.is_empty() {
        problems.push(
            "the workflow has no `tauri build` through $TAURI_CLI: the release is not checked"
                .to_owned(),
        );
    }
    let code: Vec<&str> = workflow
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect();
    let spelled: usize = code
        .iter()
        .map(|line| line.matches("--config").count())
        .sum();
    let found: usize = builds.iter().map(Vec::len).sum();
    if spelled != found {
        problems.push(format!(
            "the workflow spells --config {spelled} times and {found} of them belong to a `tauri build` before `--`"
        ));
    }
    if code.iter().any(|line| line.contains("TAURI_CONFIG")) {
        problems.push(
            "the workflow sets TAURI_CONFIG, a configuration this check does not read".to_owned(),
        );
    }
    for configs in &builds {
        let mut patches = Vec::new();
        for name in configs {
            match files(name).map(|text| serde_json::from_str::<Value>(&text)) {
                None => problems.push(format!(
                    "the config argument `{name}` is not a file of the repo (relative to app/src-tauri; `-c` is not read, spell `--config <file>`), so the release cannot be checked"
                )),
                Some(Err(error)) => problems.push(format!("{name} is not JSON: {error}")),
                Some(Ok(patch)) => patches.push((name.clone(), patch)),
            }
        }
        problems.extend(fused_problems(base, &patches, allowed));
    }
    problems.sort();
    problems.dedup();
    problems
}

/// The CLI also merges, without any `--config`, the file of the platform it builds on (`tauri.linux.conf.json`,
/// `Tauri.windows.toml`...) and a second form of the base: a file like that, which no `--config` names, would reach
/// the package unseen.
fn stray_config_problems(names: &[String], declared: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|name| {
            let lower = name.to_ascii_lowercase();
            lower.starts_with("tauri.")
                && (lower.contains(".conf.") || lower.ends_with(".toml"))
                && name.as_str() != "tauri.conf.json"
                && !declared.contains(name)
        })
        .map(|name| format!("{name} is a Tauri configuration that no --config names: the CLI merges it on its own"))
        .collect()
}

fn release_workflow() -> String {
    read(&app_dir().join("../../.github/workflows/release.yml"))
}

fn repo_file(name: &str) -> Option<String> {
    fs::read_to_string(app_dir().join(name)).ok()
}

#[test]
fn v05_the_release_configuration_fused_has_the_same_guarantees() {
    let base = read_json(&app_dir().join("tauri.conf.json"));
    let workflow = release_workflow();
    let builds = tauri_builds(&workflow);
    assert!(
        builds.iter().any(|configs| !configs.is_empty()),
        "release.yml passes no --config: V05 on the release has nothing to read, or the parser lost it"
    );
    assert_eq!(
        release_config_problems(&workflow, &base, &release_additions(), &repo_file),
        Vec::<String>::new()
    );
    let names: Vec<String> = fs::read_dir(app_dir())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        stray_config_problems(&names, &builds.concat()),
        Vec::<String>::new()
    );
}

/// A key as `tauri signer generate` writes its public half, so a valid key that is not the owner's.
fn another_key() -> String {
    use base64::Engine;
    let pair = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    base64::engine::general_purpose::STANDARD.encode(pair.pk.to_box().unwrap().to_string())
}

/// A change to the release file, and whether the fused configuration's own checks must catch it even with the
/// keys it sets declared (a key made valid, or a key that is simply not declared, is the list's to catch).
type ReleaseAlteration = (&'static str, fn(&mut Value), bool);

const RELEASE_ALTERATIONS: [ReleaseAlteration; 13] = [
    (
        "a relaxed policy only in the release file",
        |r| {
            r["app"]["security"]["csp"] =
                json!(CSP.replace("script-src 'self'", "script-src 'self' 'unsafe-inline'"))
        },
        true,
    ),
    (
        "https images only in the release file",
        |r| {
            r["app"]["security"]["csp"] =
                json!(CSP.replace("img-src 'self'", "img-src 'self' https:"))
        },
        true,
    ),
    (
        "devtools on",
        |r| r["app"]["windows"] = json!([{ "label": "main", "create": false, "devtools": true }]),
        true,
    ),
    (
        "no window at all",
        |r| r["app"]["windows"] = json!([]),
        true,
    ),
    (
        "another update key",
        |r| r["plugins"]["updater"]["pubkey"] = json!(another_key()),
        false,
    ),
    (
        "updates off by an empty key",
        |r| r["plugins"]["updater"]["pubkey"] = json!(""),
        false,
    ),
    (
        "downgrades",
        |r| r["plugins"]["updater"]["allowDowngrades"] = json!(true),
        true,
    ),
    (
        "unsigned versions",
        |r| r["plugins"]["updater"]["requireSignedVersion"] = json!(false),
        true,
    ),
    (
        "a key the list does not declare",
        |r| r["bundle"]["resources"] = json!(["../secrets"]),
        false,
    ),
    (
        "a sidecar's neighbour the list does not declare",
        |r| r["bundle"]["createUpdaterArtifacts"] = json!(true),
        false,
    ),
    (
        "the policy deleted with null",
        |r| r["app"]["security"]["csp"] = Value::Null,
        true,
    ),
    (
        "the updater deleted with null",
        |r| r["plugins"]["updater"] = Value::Null,
        true,
    ),
    (
        "the frozen prototype deleted with null",
        |r| r["app"]["security"]["freezePrototype"] = Value::Null,
        true,
    ),
];

fn problems_of_release_file(release: &Value, allowed: &[&str]) -> Vec<String> {
    let base = read_json(&app_dir().join("tauri.conf.json"));
    let text = release.to_string();
    release_config_problems(&release_workflow(), &base, allowed, &|_| Some(text.clone()))
}

/// The release file as it is, read through the workflow's own first `--config`.
fn release_file() -> Value {
    let workflow = release_workflow();
    let name = tauri_builds(&workflow)
        .concat()
        .into_iter()
        .next()
        .expect("release.yml names a --config");
    read_json(&app_dir().join(name))
}

#[test]
fn v05_fails_on_each_alteration_of_the_release_configuration() {
    let release = release_file();
    // The file as it is passes, so that every failure below is the alteration's.
    assert_eq!(
        problems_of_release_file(&release, &release_additions()),
        Vec::<String>::new()
    );
    for (name, alter, _) in RELEASE_ALTERATIONS {
        let mut altered = release.clone();
        alter(&mut altered);
        assert!(
            !problems_of_release_file(&altered, &release_additions()).is_empty(),
            "V05 misses {name} in the release file"
        );
    }
}

#[test]
fn v05_checks_the_fused_configuration_apart_from_the_list_of_additions() {
    let release = release_file();
    for (name, alter, by_the_fused_checks) in RELEASE_ALTERATIONS {
        if !by_the_fused_checks {
            continue;
        }
        let mut altered = release.clone();
        alter(&mut altered);
        // With every key the file sets declared, only the fused configuration's own checks are left.
        let mut paths = Vec::new();
        leaves(&altered, "", &mut paths);
        let declared: Vec<&str> = paths.iter().map(String::as_str).collect();
        assert!(
            !problems_of_release_file(&altered, &declared).is_empty(),
            "the fused configuration's checks miss {name}"
        );
    }
}

#[test]
fn v05_reads_every_config_of_the_workflow_and_fails_on_one_it_cannot_read() {
    let base = read_json(&app_dir().join("tauri.conf.json"));
    let release = r#"{ "bundle": { "externalBin": ["binaries/regia"] } }"#;
    let loose = r#"{ "app": { "security": { "csp": "default-src *" } } }"#;
    let files = |name: &str| match name {
        "a.json" => Some(release.to_owned()),
        "b.json" | "extra.json" => Some(loose.to_owned()),
        _ => None,
    };
    let check =
        |workflow: &str| release_config_problems(workflow, &base, &release_additions(), &files);
    let build = |arguments: &str| {
        format!("        npx --yes \"$TAURI_CLI\" build --ci {arguments} -- --locked\n")
    };

    assert_eq!(check(&build("--config a.json")), Vec::<String>::new());
    assert_eq!(
        check("npx --yes \"$TAURI_CLI\" build --ci \\\n  --config a.json\n"),
        Vec::<String>::new()
    );
    assert_eq!(check(&build("--config=a.json")), Vec::<String>::new());
    for (name, workflow) in [
        ("a file that does not exist", build("--config missing.json")),
        (
            "a configuration written inline",
            build("--config '{\"app\":{}}'"),
        ),
        (
            "a file of the repo that loosens the policy",
            build("--config=extra.json"),
        ),
        (
            "a second file, found from the workflow",
            build("--config a.json --config b.json"),
        ),
        ("the short flag", build("-c a.json")),
        (
            "a build with no tauri build",
            "run: cargo build --release\n".to_owned(),
        ),
        (
            "TAURI_CONFIG",
            format!(
                "env:\n  TAURI_CONFIG: x\nrun: |\n{}",
                build("--config a.json")
            ),
        ),
        (
            "a --config that is not tauri's",
            "npx --yes \"$TAURI_CLI\" build --config a.json -- --config foo\n".to_owned(),
        ),
    ] {
        assert!(!check(&workflow).is_empty(), "V05 misses {name}");
    }

    let names: Vec<String> = [
        "tauri.conf.json",
        "tauri.release.conf.json",
        "tauri.linux.conf.json",
        "Tauri.windows.toml",
        "Cargo.toml",
        "build.rs",
    ]
    .map(str::to_owned)
    .into();
    assert_eq!(
        stray_config_problems(&names, &["tauri.release.conf.json".to_owned()]).len(),
        2
    );
}

/// RFC 7396, appendix A: the merge the check runs is the one the CLI runs.
#[test]
fn v05_the_merge_is_json_merge_patch() {
    let cases = [
        (json!({"a": "b"}), json!({"a": "c"}), json!({"a": "c"})),
        (
            json!({"a": "b"}),
            json!({"b": "c"}),
            json!({"a": "b", "b": "c"}),
        ),
        (json!({"a": "b"}), json!({"a": null}), json!({})),
        (
            json!({"a": "b", "b": "c"}),
            json!({"a": null}),
            json!({"b": "c"}),
        ),
        (json!({"a": ["b"]}), json!({"a": "c"}), json!({"a": "c"})),
        (json!({"a": "c"}), json!({"a": ["b"]}), json!({"a": ["b"]})),
        (
            json!({"a": {"b": "c"}}),
            json!({"a": {"b": "d", "c": null}}),
            json!({"a": {"b": "d"}}),
        ),
        (
            json!({"a": [{"b": "c"}]}),
            json!({"a": [1]}),
            json!({"a": [1]}),
        ),
        (json!(["a", "b"]), json!(["c", "d"]), json!(["c", "d"])),
        (json!({"a": "b"}), json!(["c"]), json!(["c"])),
        (json!({"a": "foo"}), json!(null), json!(null)),
        (json!({"a": "foo"}), json!("bar"), json!("bar")),
        (
            json!({"e": null}),
            json!({"a": 1}),
            json!({"e": null, "a": 1}),
        ),
        (
            json!([1, 2]),
            json!({"a": "b", "c": null}),
            json!({"a": "b"}),
        ),
        (
            json!({}),
            json!({"a": {"bb": {"ccc": null}}}),
            json!({"a": {"bb": {}}}),
        ),
    ];
    for (target, patch, expected) in cases {
        let mut merged = target.clone();
        merge_patch(&mut merged, &patch);
        assert_eq!(merged, expected, "{target} patched with {patch}");
    }
    // The real pair: the release file changes the base, so the merge did something.
    let base = read_json(&app_dir().join("tauri.conf.json"));
    let mut fused = base.clone();
    merge_patch(&mut fused, &release_file());
    assert_ne!(fused, base);
}

// V08 ----------------------------------------------------------------------------------------------------

/// What turns a string into markup in the webview (§3.7, point 2), as the frontend's sources spell it: the
/// threat model's list, and the newer APIs and Svelte's tag that do the same.
const MARKUP_SINKS: [&str; 11] = [
    "innerHTML",
    "outerHTML",
    "insertAdjacentHTML",
    "document.write",
    "DOMParser",
    "createContextualFragment",
    "setHTMLUnsafe",
    "parseHTMLUnsafe",
    "srcdoc",
    "insertHTML",
    "{@html",
];

/// `name` as a whole word, followed after spaces by one of `next`: `eval(` and `(0, eval)`, not `evaluate(`
/// nor a mention in a string such as `"csp: eval"`.
fn names_before(line: &str, name: &str, next: &[char]) -> bool {
    line.match_indices(name).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + name.len()..].trim_start().chars().next();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$')
            && after.is_some_and(|c| next.contains(&c))
    })
}

/// A timer given code as a string, which it evaluates: `setTimeout("…", 10)`.
fn timer_with_a_string(line: &str, timer: &str) -> bool {
    line.match_indices(timer).any(|(at, _)| {
        let rest = line[at + timer.len()..].trim_start();
        rest.strip_prefix('(')
            .is_some_and(|args| args.trim_start().starts_with(['"', '\'', '`']))
    })
}

/// A use is allowed only with its reason on the same line.
fn has_a_reason(line: &str) -> bool {
    line.split_once("V08:")
        .is_some_and(|(_, reason)| reason.trim().len() >= 3)
}

fn markup_problems(file: &str, source: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (number, line) in source.lines().enumerate() {
        if has_a_reason(line) {
            continue;
        }
        let mut found: Vec<&str> = MARKUP_SINKS
            .iter()
            .copied()
            .filter(|sink| line.contains(sink))
            .collect();
        if names_before(line, "eval", &['(', ')']) {
            found.push("eval");
        }
        if names_before(line, "Function", &['(']) {
            found.push("Function");
        }
        found.extend(
            ["setTimeout", "setInterval"]
                .into_iter()
                .filter(|timer| timer_with_a_string(line, timer)),
        );
        problems.extend(
            found
                .into_iter()
                .map(|sink| format!("{file}:{}: {sink} without `V08: <reason>`", number + 1)),
        );
    }
    problems
}

fn ui_dir() -> PathBuf {
    app_dir().join("../ui")
}

/// What the app's webview loads: `index.html` and everything under `src/`. The harness and the proofs are
/// another bundle, which never ships (app/ui/README.md).
fn frontend_sources() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|ext| {
                ["ts", "js", "mjs", "svelte", "html"]
                    .iter()
                    .any(|e| ext == *e)
            }) {
                out.push(path);
            }
        }
    }
    let mut files = vec![ui_dir().join("index.html")];
    walk(&ui_dir().join("src"), &mut files);
    files
}

#[test]
fn v08_no_markup_from_a_string_in_the_frontend() {
    let files = frontend_sources();
    assert!(
        files.iter().any(|path| path.ends_with("App.svelte")),
        "the frontend's sources are read"
    );
    let problems: Vec<String> = files
        .iter()
        .flat_map(|path| {
            markup_problems(
                &path
                    .strip_prefix(ui_dir())
                    .unwrap()
                    .display()
                    .to_string()
                    .replace('\\', "/"),
                &read(path),
            )
        })
        .collect();
    assert_eq!(problems, Vec::<String>::new());
}

#[test]
fn v08_fails_on_each_sink_and_on_a_use_without_its_reason() {
    let app = read(&ui_dir().join("src/App.svelte"));
    let sinks = [
        "    node.innerHTML = title;",
        "    node.outerHTML = title;",
        "    node.insertAdjacentHTML(\"beforeend\", title);",
        "    document.write(title);",
        "    new DOMParser().parseFromString(title, \"text/html\");",
        "    range.createContextualFragment(title);",
        "    node.setHTMLUnsafe(title);",
        "    Document.parseHTMLUnsafe(title);",
        "    frame.srcdoc = title;",
        "    document.execCommand(\"insertHTML\", false, title);",
        "<p>{@html title}</p>",
        "    eval(title);",
        "    (0, eval)(title);",
        "    window.eval(title);",
        "    new Function(title)();",
        "    setTimeout(\"run()\", 10);",
        "    window.setInterval( `run()`, 10);",
    ];
    for sink in sinks {
        assert!(
            !markup_problems("App.svelte", &format!("{app}\n{sink}\n")).is_empty(),
            "V08 misses {sink}"
        );
        let explained = format!("{app}\n{sink} // V08: the reason\n");
        assert_eq!(
            markup_problems("App.svelte", &explained),
            Vec::<String>::new(),
            "V08 refuses {sink} with its reason"
        );
    }
    // Not sinks: a call that shares a prefix, a mention in a string, a name that starts the same, a timer
    // given a function.
    let harmless = format!(
        "{app}\n  page.evaluate(x);\n  checks.push({{ name: \"csp: eval\" }});\n  const evalRan = true;\n  setTimeout(resolve, ms);\n"
    );
    assert_eq!(
        markup_problems("App.svelte", &harmless),
        Vec::<String>::new()
    );
    // The one use there is, smoke.ts's probe of the CSP, fails without its reason.
    let smoke = read(&ui_dir().join("src/lib/smoke.ts"));
    let bare = smoke.replace(" // V08: the CSP probe, which the policy must refuse", "");
    assert_ne!(bare, smoke, "smoke.ts gives its reason on the line");
    assert!(
        !markup_problems("smoke.ts", &bare).is_empty(),
        "V08 misses smoke.ts's eval without its reason"
    );
}

// V27 ----------------------------------------------------------------------------------------------------

/// Tauri compiles devtools into a release build only with its `devtools` feature. Only manifests of this
/// workspace can turn it on: the app has no Tauri plugin that could.
fn devtools_problems(workspace: &toml::Table, app: &toml::Table) -> Vec<String> {
    let mut problems = Vec::new();
    let features = |dependency: &toml::Value| -> Vec<String> {
        dependency
            .get("features")
            .and_then(toml::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    let workspace_tauri = &workspace["workspace"]["dependencies"]["tauri"];
    if features(workspace_tauri)
        .iter()
        .any(|feature| feature == "devtools")
    {
        problems.push("the workspace turns on tauri/devtools".to_owned());
    }
    let app_tauri = app.get("dependencies").and_then(|deps| deps.get("tauri"));
    if app_tauri.is_some_and(|tauri| features(tauri).iter().any(|feature| feature == "devtools")) {
        problems.push("regia-app turns on tauri/devtools".to_owned());
    }
    if let Some(own) = app.get("features").and_then(toml::Value::as_table) {
        for (name, enables) in own {
            if enables.as_array().is_some_and(|items| {
                items
                    .iter()
                    .any(|item| item.as_str() == Some("tauri/devtools"))
            }) {
                problems.push(format!("the feature {name} turns on tauri/devtools"));
            }
        }
    }
    problems
}

fn manifests() -> (toml::Table, toml::Table) {
    let dir = app_dir();
    let workspace = toml::from_str(&read(&dir.join("../../Cargo.toml"))).unwrap();
    let app = toml::from_str(&read(&dir.join("Cargo.toml"))).unwrap();
    (workspace, app)
}

#[test]
fn v27_no_devtools_in_a_release_build() {
    let (workspace, app) = manifests();
    assert_eq!(devtools_problems(&workspace, &app), Vec::<String>::new());
    // V01 refuses `internal-toggle-devtools` in a capability; this is the build side.
    let (mut workspace, mut with_feature) = (workspace, app);
    workspace["workspace"]["dependencies"]["tauri"]["features"]
        .as_array_mut()
        .unwrap()
        .push("devtools".into());
    assert!(
        !devtools_problems(&workspace, &with_feature).is_empty(),
        "V27 misses a devtools feature on the workspace"
    );
    let (workspace, _) = manifests();
    with_feature["features"].as_table_mut().unwrap().insert(
        "inspect".into(),
        vec![toml::Value::from("tauri/devtools")].into(),
    );
    assert!(
        !devtools_problems(&workspace, &with_feature).is_empty(),
        "V27 misses a feature that turns devtools on"
    );
}

// V03, the npm side --------------------------------------------------------------------------------------

/// The Rust side is `deny.toml`'s bans, which read the lockfile. Here: no `@tauri-apps/plugin-*` package
/// in the frontend's manifest or in its lockfile, where a transitive one would show.
fn npm_plugin_problems(manifest: &Value, lock: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    for section in [
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
    ] {
        for name in manifest[section]
            .as_object()
            .into_iter()
            .flat_map(|deps| deps.keys())
        {
            if name.starts_with("@tauri-apps/plugin-") {
                problems.push(format!("package.json {section} has {name}"));
            }
        }
    }
    for path in lock["packages"]
        .as_object()
        .into_iter()
        .flat_map(|packages| packages.keys())
    {
        if path.contains("node_modules/@tauri-apps/plugin-") {
            problems.push(format!("package-lock.json installs {path}"));
        }
    }
    problems
}

/// The plugins of V03, in the Rust graph: `deny.toml` bans them in CI, and this keeps the same rule in
/// every `cargo test`, as the conformance guards did before it. `tauri-plugin-autostart` left the list with the
/// owner's Decision of 16/12 on #481 (question 1 B): the core calls it, and no capability names `autostart:`.
const FORBIDDEN_PLUGINS: [&str; 10] = [
    "tauri-plugin-shell",
    "tauri-plugin-fs",
    "tauri-plugin-http",
    "tauri-plugin-opener",
    "tauri-plugin-process",
    "tauri-plugin-clipboard-manager",
    "tauri-plugin-store",
    "tauri-plugin-sql",
    "tauri-plugin-stronghold",
    "tauri-plugin-deep-link",
];

#[test]
fn v03_the_lockfile_has_no_forbidden_plugin() {
    let lock: toml::Table = toml::from_str(&read(&app_dir().join("../../Cargo.lock"))).unwrap();
    let names: Vec<&str> = lock["package"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|package| package["name"].as_str())
        .collect();
    assert!(names.contains(&"tauri"), "the lockfile is read");
    for name in names {
        assert!(
            !FORBIDDEN_PLUGINS.contains(&name),
            "{name} is not allowed (threat model §3.9)"
        );
    }
}

/// V04 in every `cargo test`, as `deny.toml` bans it in CI: two IPC advisories fixed in 2.11.6 (threat
/// model §0, ADR 0001 §14).
const TAURI_FLOOR: (u64, u64, u64) = (2, 11, 6);

fn tauri_versions_below_the_floor(lock: &toml::Table) -> Vec<String> {
    lock["package"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|package| package["name"].as_str() == Some("tauri"))
        .filter_map(|package| package["version"].as_str())
        .filter(|version| {
            let mut parts = version
                .split(['.', '-'])
                .map(|part| part.parse::<u64>().unwrap_or(0));
            let found = (
                parts.next().unwrap_or(0),
                parts.next().unwrap_or(0),
                parts.next().unwrap_or(0),
            );
            found < TAURI_FLOOR
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn v04_tauri_is_at_least_the_floor() {
    let lock: toml::Table = toml::from_str(&read(&app_dir().join("../../Cargo.lock"))).unwrap();
    assert_eq!(tauri_versions_below_the_floor(&lock), Vec::<String>::new());
    let altered: toml::Table =
        toml::from_str("[[package]]\nname = \"tauri\"\nversion = \"2.11.5\"\n").unwrap();
    assert_eq!(
        tauri_versions_below_the_floor(&altered),
        ["2.11.5"],
        "V04 misses an old Tauri"
    );
}

#[test]
fn v03_the_frontend_installs_no_tauri_plugin() {
    let ui = app_dir().join("../ui");
    let manifest = read_json(&ui.join("package.json"));
    let lock = read_json(&ui.join("package-lock.json"));
    assert_eq!(npm_plugin_problems(&manifest, &lock), Vec::<String>::new());
    assert!(
        lock["packages"]
            .as_object()
            .is_some_and(|packages| packages.contains_key("node_modules/@tauri-apps/api"))
    );

    let mut with_shell = manifest.clone();
    with_shell["dependencies"]["@tauri-apps/plugin-shell"] = json!("2.0.0");
    assert!(
        !npm_plugin_problems(&with_shell, &lock).is_empty(),
        "V03 misses a plugin in package.json"
    );
    let mut with_transitive = lock.clone();
    with_transitive["packages"]["node_modules/x/node_modules/@tauri-apps/plugin-fs"] =
        json!({ "version": "2.0.0" });
    assert!(
        !npm_plugin_problems(&manifest, &with_transitive).is_empty(),
        "V03 misses a plugin in the lockfile"
    );
}

// V28 ----------------------------------------------------------------------------------------------------

/// The core listens to no event of the webview: events go from the core to the webview only (T16).
fn listener_problems(file: &str, source: &str) -> Vec<String> {
    [
        ".listen(",
        ".listen_any(",
        ".once(",
        ".once_any(",
        "listen_global(",
    ]
    .iter()
    .filter(|call| source.contains(*call))
    .map(|call| format!("{file} calls {call}"))
    .collect()
}

fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

// V21, in the sources -------------------------------------------------------------------------------------

/// No comparator of versions of our own (threat model §3.10 point 5): the plugin's default offers only a
/// greater version, and a comparator or `allowDowngrades` could admit a downgrade.
fn comparator_problems(file: &str, source: &str) -> Vec<String> {
    [
        "version_comparator",
        "allow_downgrades",
        "allowDowngrades",
        "allow-downgrades",
    ]
    .iter()
    .filter(|needle| source.contains(*needle))
    .map(|needle| format!("{file} names {needle}"))
    .collect()
}

#[test]
fn v21_no_comparator_of_versions_of_our_own() {
    let mut files = Vec::new();
    for dir in [
        "src",
        "../../crates/regia-update/src",
        "../../crates/regia-cli/src",
    ] {
        rust_sources(&app_dir().join(dir), &mut files);
    }
    assert!(
        files.iter().any(|path| path.ends_with("update.rs")),
        "the updater's sources are read"
    );
    let problems: Vec<String> = files
        .iter()
        .flat_map(|path| comparator_problems(&path.display().to_string(), &read(path)))
        .collect();
    assert_eq!(problems, Vec::<String>::new());
    let altered =
        "app.updater_builder().version_comparator(|current, update| update.version != current)";
    assert!(
        !comparator_problems("altered.rs", altered).is_empty(),
        "V21 misses a comparator"
    );
}

#[test]
fn v28_the_core_listens_to_no_webview_event() {
    let mut files = vec![app_dir().join("build.rs")];
    rust_sources(&app_dir().join("src"), &mut files);
    let problems: Vec<String> = files
        .iter()
        .flat_map(|path| listener_problems(&path.display().to_string(), &read(path)))
        .collect();
    assert_eq!(problems, Vec::<String>::new());
    assert!(
        !listener_problems("altered.rs", "app.listen(\"tauri://drag\", |_| {});").is_empty(),
        "V28 misses listen"
    );
}

/// What is wrong with the implementations of `Confirm` in `source`: every one but the system's own dialog (`Native`)
/// must be compiled only in tests or with the `smoke` feature, the attribute on the line before it. A file that is a
/// test module, included under `#[cfg(test)]`, is all tests.
fn fake_confirm_problems(file: &str, source: &str) -> Vec<String> {
    if file.ends_with("tests.rs") {
        return Vec::new();
    }
    let lines: Vec<&str> = source.lines().collect();
    let mut problems = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if !line.contains("Confirm for ") || line.contains("Native<R>") {
            continue;
        }
        let before = index.checked_sub(1).map_or("", |at| lines[at].trim());
        if before != "#[cfg(feature = \"smoke\")]" && before != "#[cfg(test)]" {
            problems.push(format!("{file}:{}: {}", index + 1, line.trim()));
        }
    }
    problems
}

/// V26: the confirmation's fakes never reach a release build. The test's `Answer` lives in a test module; a smoke run's
/// `Refuse` and `Agree`, which say no and yes without a window, need the `smoke` feature, which `main.rs` refuses in a
/// release build. The second half is the control: an unguarded fake is seen.
#[test]
fn v26_the_fake_confirmations_are_not_in_a_release_build() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let main = fs::read_to_string(src.join("main.rs")).expect("main.rs");
    assert!(
        main.contains("#[cfg(all(feature = \"smoke\", not(debug_assertions)))]\ncompile_error!("),
        "the smoke feature is refused in a release build"
    );
    let mut sources = Vec::new();
    rust_sources(&src, &mut sources);
    let mut problems = Vec::new();
    let mut seen = 0;
    for path in &sources {
        let source = fs::read_to_string(path).expect("a source");
        seen += source.matches("Confirm for ").count();
        problems.extend(fake_confirm_problems(&path.display().to_string(), &source));
    }
    assert!(seen >= 4, "the scan reads the implementations: {seen}");
    assert!(
        problems.is_empty(),
        "fakes outside the test builds: {problems:?}"
    );
    assert!(
        !fake_confirm_problems("altered.rs", "pub struct Yes;\nimpl Confirm for Yes {\n")
            .is_empty(),
        "V26 misses an unguarded fake"
    );
}

// The measure feature ------------------------------------------------------------------------------------

/// The call only a build with the `measure` feature holds, as text in its binary: release.yml looks for it in every
/// binary it packages, and `app-measure` in the one it is asked to measure.
const MEASURE_CALL: &str = "measure_mark";

/// What decides whether a package has the `measure` feature.
#[derive(Clone)]
struct Packaging {
    app: toml::Table,
    /// The other manifests of the workspace, its root included.
    others: Vec<(String, toml::Table)>,
    /// `tauri.conf.json` and the files the release adds.
    configs: Vec<(String, Value)>,
    workflow: String,
    build: String,
    script: String,
}

fn packaging() -> Packaging {
    let root = app_dir().join("../..");
    let (workspace, app) = manifests();
    let mut others = vec![("Cargo.toml".to_owned(), workspace)];
    for entry in fs::read_dir(root.join("crates")).unwrap() {
        let manifest = entry.unwrap().path().join("Cargo.toml");
        others.push((
            manifest.display().to_string(),
            toml::from_str(&read(&manifest)).unwrap(),
        ));
    }
    let workflow = release_workflow();
    let mut configs = vec!["tauri.conf.json".to_owned()];
    configs.extend(tauri_builds(&workflow).concat());
    configs.sort();
    configs.dedup();
    Packaging {
        app,
        others,
        configs: configs
            .into_iter()
            .map(|name| (name.clone(), read_json(&app_dir().join(name))))
            .collect(),
        workflow,
        build: read(&app_dir().join("build.rs")),
        script: read(&app_dir().join("src/measure.js")),
    }
}

/// Every way the feature could reach a package: another feature that brings it, a manifest that asks for it, the
/// features Tauri's configuration hands to cargo, and the workflow's own words. Then the two barriers: `build.rs`
/// refuses it under the Tauri CLI, and each job that builds a package looks for its call in the binary.
fn measure_in_a_package(p: &Packaging) -> Vec<String> {
    let mut problems = Vec::new();
    let features = p.app["features"].as_table().unwrap();
    if !features.contains_key("measure") {
        problems.push("the app has no feature measure: this check reads nothing".to_owned());
    }
    for (name, brings) in features {
        if brings.as_array().is_some_and(|items| {
            items
                .iter()
                .any(|item| item.as_str().is_some_and(|item| item == "measure"))
        }) {
            problems.push(format!("the app's feature {name} brings measure"));
        }
    }
    for (file, manifest) in &p.others {
        if manifest.to_string().contains("regia-app") {
            problems.push(format!("{file} names the app: it could turn measure on"));
        }
    }
    for (file, config) in &p.configs {
        if !config["build"]["features"].is_null() {
            problems.push(format!(
                "{file} hands features to cargo: {}",
                config["build"]["features"]
            ));
        }
    }
    let code: Vec<&str> = p
        .workflow
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect();
    for line in &code {
        let mut words = line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'));
        if words.any(|word| word == "measure" || word == "--all-features") {
            problems.push(format!("release.yml: {}", line.trim()));
        }
    }
    let looks = code
        .iter()
        .filter(|line| line.contains(&format!("grep -aq {MEASURE_CALL} ")))
        .count();
    let builds = tauri_builds(&p.workflow).len();
    if looks != builds || builds == 0 {
        problems.push(format!(
            "{looks} of the {builds} jobs that package look for {MEASURE_CALL} in the binary"
        ));
    }
    if !p.script.contains(&format!("\"{MEASURE_CALL}\"")) {
        problems.push(format!(
            "measure.js does not call {MEASURE_CALL}: nothing would be found"
        ));
    }
    if !p.build.contains(
        "if feature(\"MEASURE\") && std::env::var_os(\"TAURI_CONFIG\").is_some() {\n        panic!(",
    ) {
        problems.push("build.rs does not refuse the feature under the Tauri CLI".to_owned());
    }
    problems
}

#[test]
fn the_measure_feature_never_reaches_a_package() {
    assert_eq!(measure_in_a_package(&packaging()), Vec::<String>::new());
}

type PackagingAlteration = (&'static str, fn(&mut Packaging));

/// The end of each `tauri build` of release.yml, where a flag would be added.
const BUILD: &str = "--config tauri.release.conf.json -- --locked";

#[test]
fn a_package_with_the_measure_feature_is_seen_on_each_way_in() {
    let alterations: [PackagingAlteration; 12] = [
        ("a default feature", |p| {
            p.app["features"]
                .as_table_mut()
                .unwrap()
                .insert("default".into(), vec!["measure"].into());
        }),
        ("a feature that brings it", |p| {
            p.app["features"]
                .as_table_mut()
                .unwrap()
                .insert("extra".into(), vec!["measure"].into());
        }),
        ("another manifest", |p| {
            p.others[1].1.insert(
                "features".into(),
                toml::toml! { on = ["regia-app/measure"] }.into(),
            );
        }),
        ("the base configuration", |p| {
            p.configs[0].1["build"]["features"] = json!(["measure"]);
        }),
        ("the release configuration", |p| {
            p.configs.last_mut().unwrap().1["build"] = json!({ "features": ["measure"] });
        }),
        ("the Tauri CLI's flag", |p| {
            p.workflow = p
                .workflow
                .replacen(BUILD, &format!("--features measure {BUILD}"), 1);
        }),
        ("the Tauri CLI's flag, joined", |p| {
            p.workflow = p
                .workflow
                .replacen(BUILD, &format!("--features=measure {BUILD}"), 1);
        }),
        ("cargo's flag, after the two dashes", |p| {
            p.workflow = p
                .workflow
                .replacen(BUILD, &format!("{BUILD} -F smoke,measure"), 1);
        }),
        ("every feature", |p| {
            p.workflow = p
                .workflow
                .replacen(BUILD, &format!("{BUILD} --all-features"), 1);
        }),
        ("a job that does not look in its binary", |p| {
            p.workflow = p
                .workflow
                .replacen(&format!("grep -aq {MEASURE_CALL} "), "true ", 1);
        }),
        ("a call renamed in the script alone", |p| {
            p.script = p.script.replace(MEASURE_CALL, "say");
        }),
        ("no barrier in build.rs", |p| {
            p.build = p.build.replace("TAURI_CONFIG", "OTHER");
        }),
    ];
    for (name, alter) in alterations {
        let mut altered = packaging();
        alter(&mut altered);
        assert!(
            !measure_in_a_package(&altered).is_empty(),
            "the check misses {name}"
        );
    }
}
