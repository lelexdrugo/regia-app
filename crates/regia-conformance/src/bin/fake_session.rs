//! Stands in for `claude` or `codex` as the product's `launch` starts it (#915): no network, no account. It plays the
//! agent its file is named after, as the fake agent of `regia-agents` does: the first event of that agent's stream on
//! stdout, and the session's transcript where the agent would write it, under the agent's folder variable, which it
//! requires, so it never writes in a real home.
//!
//! Then it does what an agent does in its shell: it runs the commands of `commands.json` beside it, in order, each
//! found on PATH as a shell finds it and started with the environment the launch gave this process, plus the variables
//! the command names, as `NAME=value command` would. It writes `session.json` beside itself first (its argv, its folder
//! and the names of the variables it got, never their values), then `results.json` once every command has ended: for
//! each, the argv, the variables, the file that ran, the exit code and what it printed.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use regia_exec::Limits;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// The session the fake opens.
const SESSION: &str = "91591591-5915-4915-8915-915915915915";

/// How long one command may run.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Deserialize)]
struct Command {
    argv: Vec<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct Ran {
    argv: Vec<String>,
    env: BTreeMap<String, String>,
    program: Option<String>,
    exit: Option<i32>,
    stdout: String,
    stderr: String,
}

fn main() -> ExitCode {
    let exe = env::current_exe().expect("own path");
    let dir = exe.parent().expect("own folder").to_path_buf();
    let name = exe
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut stdin = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut stdin);
    let folder_variable = match name.as_str() {
        "claude" => "CLAUDE_CONFIG_DIR",
        "codex" => "CODEX_HOME",
        other => {
            eprintln!("the fake session does not play {other}");
            return ExitCode::from(64);
        }
    };
    let Some(home) = env::var_os(folder_variable)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
    else {
        eprintln!("the fake {name} needs {folder_variable}: it does not write in a real home");
        return ExitCode::from(65);
    };
    let cwd = env::current_dir().expect("own folder");
    let mut names: Vec<String> = env::vars_os()
        .map(|(key, _)| key.to_string_lossy().into_owned())
        .collect();
    names.sort();
    let record = json!({
        "args": env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect::<Vec<_>>(),
        "cwd": cwd.display().to_string(),
        "env_names": names,
        "stdin_bytes": stdin.len(),
    });
    fs::write(dir.join("session.json"), record.to_string()).expect("the record");
    if name == "claude" {
        say(&json!({"type": "system", "subtype": "init", "session_id": SESSION}).to_string());
        let slug: String = cwd
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        write(
            &home.join("projects").join(slug),
            &format!("{SESSION}.jsonl"),
            "{}\n",
        );
    } else {
        say(&json!({"type": "thread.started", "thread_id": SESSION}).to_string());
        write(
            &home.join("sessions").join("2026").join("12").join("24"),
            &format!("rollout-2026-12-24T00-00-00-{SESSION}.jsonl"),
            "{}\n",
        );
    }
    let commands: Vec<Command> = fs::read_to_string(dir.join("commands.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let ran: Vec<Ran> = commands
        .into_iter()
        .map(|command| run(&cwd, command))
        .collect();
    let scratch = dir.join("results.json.part");
    fs::write(
        &scratch,
        serde_json::to_string_pretty(&ran).expect("the results"),
    )
    .expect("the results");
    fs::rename(&scratch, dir.join("results.json")).expect("the results");
    if name == "claude" {
        say(&json!({"type": "result", "is_error": false, "session_id": SESSION}).to_string());
    } else {
        say(&json!({"type": "turn.completed"}).to_string());
    }
    ExitCode::SUCCESS
}

/// One command, as a shell runs it: the first word found on PATH, the rest as arguments, the environment inherited.
fn run(cwd: &Path, command: Command) -> Ran {
    let program = command.argv.first().and_then(|word| on_path(word));
    let mut ran = Ran {
        argv: command.argv.clone(),
        env: command.env.clone(),
        program: program.as_ref().map(|path| path.display().to_string()),
        exit: None,
        stdout: String::new(),
        stderr: String::new(),
    };
    let Some(program) = program else {
        ran.stderr = "not found on PATH".to_owned();
        return ran;
    };
    let mut launch =
        regia_exec::harness::launch(&program, &command.argv[1..], cwd).limits(Limits {
            timeout: COMMAND_TIMEOUT,
            ..Limits::default()
        });
    for (name, value) in &command.env {
        launch = launch.env(name, value);
    }
    match launch.run() {
        Ok(output) => {
            ran.exit = output.status.code();
            ran.stdout = String::from_utf8_lossy(&output.stdout).into_owned();
            ran.stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        }
        Err(error) => ran.stderr = error.to_string(),
    }
    ran
}

/// The first file named `word` on PATH, as a shell looks it up: on Windows with each extension of PATHEXT.
fn on_path(word: &str) -> Option<PathBuf> {
    let extensions: Vec<String> = if cfg!(windows) {
        env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_owned())
            .split(';')
            .filter(|extension| !extension.is_empty())
            .map(str::to_ascii_lowercase)
            .collect()
    } else {
        vec![String::new()]
    };
    env::split_paths(&env::var_os("PATH")?).find_map(|dir| {
        extensions
            .iter()
            .map(|extension| dir.join(format!("{word}{extension}")))
            .find(|candidate| candidate.is_file())
    })
}

/// One line on stdout, flushed: the surface reads the log while the fake runs.
fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

fn write(folder: &Path, file: &str, text: &str) {
    fs::create_dir_all(folder).expect("the transcript folder");
    fs::write(folder.join(file), text).expect("the transcript");
}
