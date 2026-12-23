//! The system's terminal, for a session the owner leads (#478, R10 of the dossier's inventory): a window of the
//! system's own terminal, opened on a task's folder with the agent started in it, as the owner would start it, and the
//! prompt left on the clipboard by the caller. Nothing in the app is a terminal (R09).
//!
//! The arguments hold only the agent's program, with no option, and the folder: never a title, a body or a prompt,
//! and never a shell or a command line composed into one string (threat model §3.6, rules 2 and 3). The agent starts
//! with its own default permissions: none of the options that skip its confirmations, because the owner is there.
//!
//! - **Windows**: Windows Terminal, `wt --window=new new-tab --startingDirectory=<folder> <agent>`. `wt` reads `;` as
//!   the end of a command, so a folder or an agent's path holding one is refused. An agent that runs through
//!   `cmd.exe`, as npm's `codex.cmd` does, is started by it: its path must fit the narrow alphabet of rule 9.
//! - **macOS**: Terminal, `open -a Terminal <folder>`. Starting the agent in it would take `osascript` or a script
//!   written for the purpose: neither is done. The terminal opens on the folder, and the caller shows the command.
//! - **Linux**: the terminal the system chose, `x-terminal-emulator -e <agent>`, started in the folder.

use crate::{AbsolutePath, Args, InvalidValue};

/// The system whose terminal opens. A parameter, so the arguments of each are proved on any machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Windows,
    MacOs,
    Linux,
}

impl System {
    /// The system this build runs on.
    pub fn this() -> System {
        if cfg!(windows) {
            System::Windows
        } else if cfg!(target_os = "macos") {
            System::MacOs
        } else {
            System::Linux
        }
    }
}

/// What opens the terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opening {
    pub args: Args,
    /// The agent starts in the terminal; on macOS it does not, and the owner starts it.
    pub starts_the_agent: bool,
}

const KIND: &str = "terminal";

/// The arguments of the terminal of `system` on `folder`, with `agent` started in it where the system allows it.
/// `through_batch` says the agent runs through `cmd.exe` (its pin's [`crate::Pin::through_batch`]).
///
/// # Errors
///
/// On Windows: a folder or an agent's path with a `;`, which `wt` would read as the end of its command; an agent run
/// through `cmd.exe` whose path is outside the alphabet of rule 9.
pub fn open(
    system: System,
    agent: &AbsolutePath,
    through_batch: bool,
    folder: &AbsolutePath,
) -> Result<Opening, InvalidValue> {
    match system {
        System::Windows => {
            if folder.as_str().contains(';') {
                return Err(InvalidValue {
                    kind: KIND,
                    reason: "the folder has a `;`, which Windows Terminal reads as the end of a command",
                });
            }
            if agent.as_str().contains(';') {
                return Err(InvalidValue {
                    kind: KIND,
                    reason: "the agent's path has a `;`, which Windows Terminal reads as the end of a command",
                });
            }
            if through_batch && !agent.fits_batch() {
                return Err(InvalidValue {
                    kind: KIND,
                    reason: "the agent runs through cmd.exe, and its path is outside the characters it takes",
                });
            }
            Ok(Opening {
                args: Args::new()
                    .word("--window=new")
                    .word("new-tab")
                    .opt("--startingDirectory", folder)
                    .value(agent),
                starts_the_agent: true,
            })
        }
        System::MacOs => Ok(Opening {
            args: Args::new().word("-a").word("Terminal").value(folder),
            starts_the_agent: false,
        }),
        System::Linux => Ok(Opening {
            args: Args::new().word("-e").value(agent),
            starts_the_agent: true,
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn absolute(text: &str) -> AbsolutePath {
        AbsolutePath::new(Path::new(text)).unwrap()
    }

    fn tokens(opening: &Opening) -> Vec<String> {
        opening
            .args
            .tokens()
            .map(|token| token.to_string_lossy().into_owned())
            .collect()
    }

    fn paths() -> (AbsolutePath, AbsolutePath) {
        if cfg!(windows) {
            (absolute(r"C:\tools\claude.exe"), absolute(r"C:\work\alpha"))
        } else {
            (absolute("/opt/tools/claude"), absolute("/work/alpha"))
        }
    }

    /// Only the agent's program, with no option, and the folder: no prompt, no shell, nothing that skips the agent's
    /// confirmations.
    #[test]
    fn each_system_s_terminal_gets_the_agent_and_the_folder_only() {
        let (agent, folder) = paths();
        let windows = open(System::Windows, &agent, false, &folder).unwrap();
        assert_eq!(
            tokens(&windows),
            [
                "--window=new".to_owned(),
                "new-tab".to_owned(),
                format!("--startingDirectory={}", folder.as_str()),
                agent.as_str().to_owned(),
            ]
        );
        assert!(windows.starts_the_agent);

        let mac = open(System::MacOs, &agent, false, &folder).unwrap();
        assert_eq!(tokens(&mac), ["-a", "Terminal", folder.as_str()]);
        assert!(!mac.starts_the_agent, "no osascript, no script");

        let linux = open(System::Linux, &agent, false, &folder).unwrap();
        assert_eq!(tokens(&linux), ["-e", agent.as_str()]);
        assert!(linux.starts_the_agent);

        for opening in [&windows, &mac, &linux] {
            for token in tokens(opening) {
                assert!(
                    !token.contains("dangerously") && !token.contains("bypass"),
                    "{token}"
                );
            }
        }
    }

    /// `wt` ends a command at a `;`: a folder or a path holding one would start something else.
    #[test]
    fn a_semicolon_never_reaches_windows_terminal() {
        let (agent, _) = paths();
        let folder = if cfg!(windows) {
            absolute(r"C:\work\a;calc.exe")
        } else {
            absolute("/work/a;calc")
        };
        assert!(open(System::Windows, &agent, false, &folder).is_err());
        let agent = if cfg!(windows) {
            absolute(r"C:\to;ols\claude.exe")
        } else {
            absolute("/to;ols/claude")
        };
        let (_, folder) = paths();
        assert!(open(System::Windows, &agent, false, &folder).is_err());
        // Elsewhere the folder is not read as a command list: macOS takes it as one argument.
        assert!(open(System::MacOs, &agent, false, &folder).is_ok());
    }

    /// Windows Terminal's `wt.exe` is an execution alias of its package, a file of 0 bytes that the system resolves:
    /// it pins like any program. Proved where it is installed; a machine without it has nothing to prove.
    #[cfg(windows)]
    #[test]
    fn windows_terminal_s_alias_pins_where_it_is_installed() {
        let Some(base) = std::env::var_os("LOCALAPPDATA") else {
            return;
        };
        let alias = std::path::PathBuf::from(base).join(r"Microsoft\WindowsApps\wt.exe");
        if !alias.exists() {
            return;
        }
        let pin = crate::Pin::at(crate::Program::Terminal, &alias).expect("the alias pins");
        assert_eq!(pin.path(), alias.as_path());
        assert!(!pin.through_batch());
    }

    /// An agent run through `cmd.exe` keeps rule 9: a path with a space or an accent is refused.
    #[test]
    fn an_agent_through_cmd_keeps_the_narrow_alphabet() {
        let (_, folder) = paths();
        let shim = if cfg!(windows) {
            absolute(r"C:\npm\codex.cmd")
        } else {
            absolute("/npm/codex.cmd")
        };
        assert!(open(System::Windows, &shim, true, &folder).is_ok());
        let spaced = if cfg!(windows) {
            absolute(r"C:\Program Files\npm\codex.cmd")
        } else {
            absolute("/Program Files/npm/codex.cmd")
        };
        assert!(open(System::Windows, &spaced, true, &folder).is_err());
        assert!(open(System::Windows, &spaced, false, &folder).is_ok());
    }
}
