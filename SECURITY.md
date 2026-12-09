# Security policy

## Reporting a vulnerability

Please report security problems privately, through GitHub's private vulnerability reporting: open the [Security tab](https://github.com/lelexdrugo/regia-app/security) of this repository and click **Report a vulnerability**, or go straight to <https://github.com/lelexdrugo/regia-app/security/advisories/new>.

Do not open a public issue, pull request or discussion for a vulnerability. A private report is visible only to you and the maintainer, and the discussion of the fix happens there.

A useful report says which version or commit you tested, on which system, what an attacker can do, and the steps to reproduce it.

## Scope

In scope: the code in this repository.

- the `regia` command line (`crates/regia-cli`) and the crates it is built from (`crates/`)
- the desktop app (`app/`): its Rust core, its webview frontend, and its configuration and permissions
- the update channel (`crates/regia-update`): how the app and the CLI check what they download
- the release and CI workflows in `.github/workflows/`

Out of scope, because this project does not maintain them; please report to their maintainers:

- the GitHub CLI `gh`, git, and GitHub itself, including the repositories and Projects that hold your tracker
- Claude Code, Codex, and the models and services behind them
- the terminal or IDE you launch the agents from (Orca, or any other)
- Tauri, the system webview, and other third-party dependencies, unless the problem comes from how regia uses them

## Supported versions

regia is pre-v0.1. Only the latest version receives security fixes: the newest published release, or the tip of `main` until the first release is published.
