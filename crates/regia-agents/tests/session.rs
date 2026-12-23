//! #478: the app's sessions on the fakes. A session with no interface is launched as the prototype launches a step,
//! its log reads as it grows, and the stop ends it before it ends by itself (Acceptance 3). The system's terminal gets
//! the agent and the folder, and nothing on its input: the prompt stays on the clipboard (Acceptance 4, R10).

mod common;

use std::path::Path;
use std::time::Duration;

use common::{Trial, args, exe};
use regia_agents::watch::{EntryKind, read_page};
use regia_agents::{LaunchRequest, ServiceId, open_with};
use regia_exec::terminal::System;
use regia_exec::{AbsolutePath, Program};

/// The fake in `slow` mode sleeps 8 s once its session is open, then writes `claude.done`: the stop comes first, and
/// the mark never appears. The log shows the session's first line before the stop.
#[test]
fn a_session_with_no_interface_shows_its_log_and_stops_on_request() {
    let trial = Trial::new("session-held");
    trial.mode("slow");
    let request = LaunchRequest::new(ServiceId::Claude, "alpha", &trial.folder, "work on #9")
        .expect("a valid request");
    let held = trial.cli().launch_held(&request);
    let receipt = held.outcome.expect("the session opened");
    let mut process = held.process.expect("the app holds the process");
    assert!(process.running(), "it works until stopped");
    let log = receipt.log.expect("the log");
    let page = read_page(ServiceId::Claude, Path::new(&log), 0, 50);
    assert!(
        page.entries
            .iter()
            .any(|entry| entry.kind == EntryKind::Note && entry.text == "init"),
        "{page:?}"
    );
    // The prompt went on stdin, as the prototype's launcher sends it, and is the transcript's first line.
    assert_eq!(trial.record("claude", 0)["stdin"], "work on #9");
    let transcript = receipt.transcript.expect("the transcript's path");
    let lines = read_page(ServiceId::Claude, Path::new(&transcript), 0, 50);
    assert_eq!(lines.entries[0].text, "work on #9");

    process.stop().expect("stopped");
    assert!(!process.running());
    std::thread::sleep(Duration::from_secs(9));
    assert!(
        !trial.bin.join("claude.done").exists(),
        "the agent was stopped before its end"
    );
}

/// Without a held process nothing stops: a session whose start failed before any effect has none.
#[test]
fn a_start_that_fails_before_any_effect_holds_nothing() {
    let trial = Trial::new("session-refused");
    let missing = trial.folder.join("missing");
    assert!(LaunchRequest::new(ServiceId::Claude, "alpha", &missing, "p").is_err());
    trial.mode("dies");
    let held = trial.cli().launch_held(&trial.request(ServiceId::Claude));
    assert!(held.outcome.is_err());
}

/// R10: the terminal, a fake standing in for Windows Terminal, gets `--window=new new-tab --startingDirectory=<folder>
/// <agent>` and nothing on its input; it starts in the folder. Neither its arguments nor its input hold the prompt.
#[test]
fn the_terminal_gets_the_agent_and_the_folder_and_no_prompt() {
    let trial = Trial::new("session-terminal");
    std::fs::copy(common::fake(), trial.bin.join(exe("terminal"))).expect("the fake terminal");
    let agent = trial.pin(Program::Claude, "claude");
    let terminal = trial.pin(Program::Terminal, "terminal");
    for (system, n) in [(System::Windows, 0), (System::Linux, 1), (System::MacOs, 2)] {
        let opened = open_with(
            system,
            ServiceId::Claude,
            &trial.folder,
            Some(&trial.state),
            &agent,
            &terminal,
            &trial.env(),
        )
        .expect("the terminal opened");
        trial.wait_for(
            || trial.bin.join(format!("terminal.{n}.json")).exists(),
            Duration::from_secs(20),
        );
        let record = trial.record("terminal", n);
        let folder = trial.folder.canonicalize().unwrap();
        let folder = AbsolutePath::new(&folder_plain(&folder)).unwrap();
        let agent_path = AbsolutePath::new(agent.path()).unwrap();
        let expected: Vec<String> = match system {
            System::Windows => vec![
                "--window=new".to_owned(),
                "new-tab".to_owned(),
                format!("--startingDirectory={}", folder.as_str()),
                agent_path.as_str().to_owned(),
            ],
            System::Linux => vec!["-e".to_owned(), agent_path.as_str().to_owned()],
            System::MacOs => vec![
                "-a".to_owned(),
                "Terminal".to_owned(),
                folder.as_str().to_owned(),
            ],
        };
        assert_eq!(args(&record), expected, "{system:?}");
        assert_eq!(record["stdin"], "", "{system:?}: nothing on its input");
        assert_eq!(
            opened.starts_the_agent,
            system != System::MacOs,
            "{system:?}"
        );
        assert_eq!(opened.command, "claude");
        let cwd = std::path::PathBuf::from(record["cwd"].as_str().unwrap());
        assert_eq!(
            cwd.canonicalize().unwrap(),
            trial.folder.canonicalize().unwrap(),
            "{system:?}: it starts in the folder"
        );
    }
    // The agent itself never started: the terminal starts it, and this one is a fake.
    assert!(!trial.started("claude"));
}

/// The folder as the launch request resolves it: without the `\\?\` prefix Windows gives a canonical path.
fn folder_plain(path: &Path) -> std::path::PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) => std::path::PathBuf::from(rest),
        None => path.to_path_buf(),
    }
}

/// R10 on the real Windows Terminal, by hand (`cargo test -p regia-agents --test session -- --ignored`): it opens two
/// windows on this machine's desktop. The fake agent stands in for the agent, in a folder with a space, and then as a
/// `.cmd` shim, as npm installs codex: each records the folder it started in, and the arguments it got.
#[cfg(windows)]
#[test]
#[ignore = "opens windows of the real Windows Terminal"]
fn the_real_windows_terminal_starts_the_agent_in_the_folder() {
    let trial = Trial::new("session-real-wt");
    let terminal =
        regia_exec::Pin::resolve(Program::Terminal).expect("Windows Terminal on this machine");
    let spaced = trial.dir.join("a folder with spaces");
    std::fs::create_dir_all(&spaced).unwrap();
    let agent = trial.pin(Program::Claude, "claude");
    open_with(
        System::Windows,
        ServiceId::Claude,
        &spaced,
        Some(&trial.state),
        &agent,
        &terminal,
        &trial.env(),
    )
    .expect("the terminal opened");
    trial.wait_for(|| trial.started("claude"), Duration::from_secs(30));
    let record = trial.record("claude", 0);
    assert_eq!(
        Path::new(record["cwd"].as_str().unwrap())
            .canonicalize()
            .unwrap(),
        spaced.canonicalize().unwrap(),
        "the agent started in the folder"
    );
    assert!(args(&record).is_empty(), "no argument: {:?}", args(&record));

    let shim = trial.dir.join("shim");
    std::fs::create_dir_all(&shim).unwrap();
    std::fs::write(
        shim.join("codex.cmd"),
        format!("@\"{}\" %*\r\n", trial.bin.join(exe("codex")).display()),
    )
    .unwrap();
    let batch = regia_exec::Pin::at(Program::Codex, &shim.join("codex.cmd")).unwrap();
    assert!(batch.through_batch());
    open_with(
        System::Windows,
        ServiceId::Codex,
        &trial.folder,
        Some(&trial.state),
        &batch,
        &terminal,
        &trial.env(),
    )
    .expect("the terminal opened");
    trial.wait_for(|| trial.started("codex"), Duration::from_secs(30));
    let record = trial.record("codex", 0);
    assert_eq!(
        Path::new(record["cwd"].as_str().unwrap())
            .canonicalize()
            .unwrap(),
        trial.folder.canonicalize().unwrap(),
        "the shim's agent started in the folder"
    );
}
