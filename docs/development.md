# Development

This page is for people who want to work on regia's code. To install or build the app, start from the [README](../README.md).

## Layout

| Path | What it is |
|---|---|
| `crates/regia-identity` | The product name in one constant, and what derives from it |
| `crates/regia-core` | Domain model and rules, with ports. Starts no process, opens no socket |
| `crates/regia-exec` | The only crate that starts a process: a closed list of programs, typed arguments, limits |
| `crates/regia-github` | Tracker adapter through the user's `gh` |
| `crates/regia-git` | The git port, through the user's git |
| `crates/regia-store` | Machine-local state in SQLite: documents and the project lock |
| `crates/regia-agents` | Which agent runs a role, with which model and effort, and where |
| `crates/regia-controller` | The controller: whether there is work, and the steps it launches |
| `crates/regia-update` | The update channel shared by the app and the CLI, with its signature check |
| `crates/regia-i18n` | The language catalog (Project Fluent) for the CLI and the app |
| `crates/regia-facade` | The table between the CLI's English contract and the reference implementation it is checked against |
| `crates/regia-runtime` | The composition root shared by the CLI and the app |
| `crates/regia-cli` | The `regia` binary, the agents' interface |
| `crates/regia-conformance` | Dev only: the harness that compares the CLI with the reference implementation |
| `crates/regia-moviola-bench` | Dev only: the window the project-history viewer's bench runs in |
| `app/` | The Tauri 2 app and its static frontend |
| `fixtures/` | Synthetic cases and the expected answers for them, one folder per family of commands |
| `docs/contract/commands.md` | The CLI's English names: commands, arguments, JSON keys, exit codes |
| `docs/adr/` | Architecture decisions, starting from [0001](adr/0001-product-architecture.md) |

## Build and test

You need what the README's [build section](../README.md#build-it-yourself) lists: git, Rust 1.90 or later with its build tools, Node.js 22 or later for the app's frontend, which the workspace build embeds, and [Tauri's system prerequisites](https://v2.tauri.app/start/prerequisites/) for your system. Each POSIX block is followed by its PowerShell version.

```sh
(cd app/ui && npm ci --ignore-scripts && npm run build)
cargo build --workspace
cargo test --workspace
./target/debug/regia brief --json   # needs an authenticated gh and a tracker.json
```

```powershell
Push-Location app\ui; npm ci --ignore-scripts; npm run build; Pop-Location
cargo build --workspace
cargo test --workspace
.\target\debug\regia.exe brief --json   # needs an authenticated gh and a tracker.json
```

The conformance test needs no network and no credentials: it runs on committed fixtures. To watch the app render the same brief as the CLI, in each language, run the README's [smoke test](../README.md#the-smoke-test).

To measure the app's start, memory and packages against their targets, see [Measure the app](measure.md).

## Conformance

regia's command line was ported from the system its author runs every day, and that system is the reference the port is checked against. A fixture case in `fixtures/brief/cases/` holds what the tracker answered and what the reference printed. The test runs the real `regia` binary against the same answers through a fake `gh`, passes the reference's output through the facade table, and requires an empty diff. Object key order does not count; array order does.

The other commands have their families too, each a folder of `fixtures/` with its cases in `cases/<case>/`: the tracker's reads and writes, `setup` and `init`, the state and dossier commands, the budget, the controller, the moviola. A case can hold the state before the run and after it, a dossier, the arguments of every write the fake `gh` received, and REST answers besides GraphQL. The product starts the fake `gh` by the absolute path in `REGIA_GH`, while the reference finds it first on `PATH`. Each run has its own state folder, which is also its home (`HOME`, `USERPROFILE`) and holds the app's configuration folder, so no run reads the machine's. Bodies are compared with LF line ends. `REGIA_ENGINE=rust` runs a command in the binary even where the reference would answer, and `REGIA_ENGINE=python` through the facade; in CI, where the reference is not, `fake-python` stands in for its interpreter and replays what it printed.

Fixtures are recorded locally and committed, because CI cannot reach the reference. Due dates count from today, so every fixture is recorded and checked on one fixed day, `FIXTURE_TODAY` in `crates/regia-conformance/src/lib.rs`, and the product reads the day from `REGIA_TODAY`. Locks, leases and steps read the time too, so every case also runs at one fixed instant, `FIXTURE_NOW`, which the product reads from `REGIA_NOW`. Fixtures are synthetic on purpose, because this repo is public. Never record real titles, names or URLs into them; `fixtures_are_synthetic` checks the obvious ones.

## Releases

A tag `vX.Y.Z` on a commit that passed CI builds the installers on Windows, macOS and Linux, signs the update packages and leaves everything on a draft release, which the maintainer publishes after trying it. The workflow is `.github/workflows/release.yml`; its header explains each job.
