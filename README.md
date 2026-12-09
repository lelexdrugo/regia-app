# regia

**An async project manager for your coding agents.** regia keeps the plan of several long projects in GitHub Issues, has Claude Code or Codex turn your raw ideas into proposals and carry out the approved work in short steps, and brings you only the decisions that need you, in one queue across all your projects: the brief.

It is made for one person with several long projects who already works with Claude Code or Codex and keeps losing the thread between sessions. "regia" is Italian for film direction, and the name is provisional.

## Where it stands

**Pre-v0.1.** This repository is the product, a Rust command line (`regia`) and a Tauri 2 desktop app, ported from a private Python prototype that the author uses every day. The architecture is in [docs/adr/0001-product-architecture.md](docs/adr/0001-product-architecture.md). Today that means:

- **No release is published yet.** Installers and binaries will be on the [Releases](https://github.com/lelexdrugo/regia-app/releases) page. Until the first one is published, the way to try regia is to build it from source.
- **You can build and run it, but not yet the whole cycle on your own projects.** Most CLI commands run natively. A few still run only on the prototype (`init apply`, which creates the tracker, is one): on your machine they stop with a message that they are not ported yet. The instructions the agents follow in each step are not published yet.
- **There is no guided setup.** The tracker is a GitHub repository for the issues plus a GitHub Project with a Status field, set up by hand. `regia init` lists what your machine and your tracker already have and what is missing.

## Try it today

You need:

- [git](https://git-scm.com/downloads/), to clone the repository. On Windows it also brings Git Bash, a POSIX shell.
- [Rust](https://rustup.rs/) 1.90 or later, and the build tools it links with:
  - **Windows:** the Microsoft C++ Build Tools, with the "Desktop development with C++" workload. The Rust installer offers to install them; [rustup's Windows guide](https://rust-lang.github.io/rustup/installation/windows-msvc.html) explains the choices.
  - **macOS:** the Xcode Command Line Tools: run `xcode-select --install`. The full Xcode is not needed.
  - **Linux:** a C compiler, `pkg-config` and the OpenSSL headers (`build-essential`, `pkg-config` and `libssl-dev` on Debian and Ubuntu).
- For the desktop app: [Node.js](https://nodejs.org/en/download) 22 or later, which comes with npm, and [Tauri's system prerequisites](https://v2.tauri.app/start/prerequisites/) for your system. On Windows, that means the same C++ Build Tools plus WebView2, which Windows 11, and Windows 10 from version 1803, already have. On macOS, the Xcode Command Line Tools above are enough. On Linux, it means WebKitGTK 4.1 and the other packages that page lists for your distribution.
- To read and write a tracker: the [GitHub CLI](https://cli.github.com/) `gh`, signed in with `gh auth login`.
- To have agents do the work: Claude Code or Codex, on a subscription.

The command blocks below are written for a POSIX shell: a terminal on Linux or macOS, or Git Bash on Windows. Each one is followed by its PowerShell version.

To build the command line you need only git, Rust and Rust's build tools:

```sh
git clone https://github.com/lelexdrugo/regia-app.git
cd regia-app
cargo build --release -p regia-cli
./target/release/regia --help
./target/release/regia init --json   # reads only: what your machine and your tracker have, and what is missing
```

```powershell
git clone https://github.com/lelexdrugo/regia-app.git
cd regia-app
cargo build --release -p regia-cli
.\target\release\regia.exe --help
.\target\release\regia.exe init --json   # reads only: what your machine and your tracker have, and what is missing
```

The desktop app embeds a frontend that you build first:

```sh
cd app/ui
npm ci --ignore-scripts
npm run build
cd ../..
cargo run --release -p regia-app
```

```powershell
cd app\ui
npm ci --ignore-scripts
npm run build
cd ..\..
cargo run --release -p regia-app
```

The app shows the same brief as `regia brief`, so it needs the same tracker configuration; without one, it shows the error instead of a brief.

### The smoke test

To watch the app render a brief from synthetic data, with no account at all, build the frontend as above (the lines up to `cd ../..`; the app itself need not run), then:

```sh
cargo build --locked -p regia-cli -p regia-conformance --bin regia --bin fake-gh --bin app-smoke
cargo build --locked -p regia-app --features smoke
./target/debug/app-smoke
```

```powershell
cargo build --locked -p regia-cli -p regia-conformance --bin regia --bin fake-gh --bin app-smoke
cargo build --locked -p regia-app --features smoke
.\target\debug\app-smoke.exe
```

It opens the app on a fake tracker, once in each language, checks what the window rendered against the CLI, and exits with 0 if every check passed. These are the commands CI runs. On Linux without a display, as on a CI runner, run the last one as `xvfb-run -a ./target/debug/app-smoke` (`xvfb-run` comes in the `xvfb` package on Debian and Ubuntu).

## Reporting a problem

- **A bug, a question or an idea:** open an [issue](https://github.com/lelexdrugo/regia-app/issues).
- **A security vulnerability:** do not open a public issue. Report it privately, as [SECURITY.md](SECURITY.md) explains.

## Installing a release

When a release is published, take the file for your system from the [Releases](https://github.com/lelexdrugo/regia-app/releases) page: the setup `.exe` on Windows, the `.dmg` on macOS, the `.AppImage`, `.deb` or `.rpm` on Linux, or the CLI archive for your platform.

**The binaries are not code-signed yet.** Windows and macOS will warn you the first time you open them:

- **Windows (SmartScreen):** on "Windows protected your PC", click **More info**, then **Run anyway**. The installer is per user and needs no administrator. A computer managed by an organisation may block unsigned programs altogether; then ask whoever manages it.
- **macOS (Gatekeeper):** the app is signed ad hoc, not by a registered Apple developer, so the first launch is refused. Open **System Settings → Privacy & Security**, scroll to **Security**, and click **Open Anyway** next to the message about regia; confirm with your password. On macOS 14 and earlier, right-clicking the app in Finder and choosing **Open** does the same. From a terminal, `xattr -d com.apple.quarantine /Applications/regia.app` removes the quarantine flag; do that only on an app you downloaded yourself from the Releases page.
- **Linux:** there is no system warning. Make the AppImage executable (`chmod +x regia_*.AppImage`), or install the package with `sudo apt install ./regia_*_amd64.deb` or `sudo dnf install ./regia-*.x86_64.rpm`.

Every release lists a `SHA256SUMS` file next to the packages. Checking your download against it before you open it catches a damaged or incomplete file:

```sh
sha256sum --ignore-missing -c SHA256SUMS        # Linux
shasum -a 256 --ignore-missing -c SHA256SUMS    # macOS
```

On Windows, `Get-FileHash .\regia_<version>_x64-setup.exe` in PowerShell prints the hash to compare with the file's line in `SHA256SUMS`.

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
| `crates/regia-facade` | The disposable table between the English contract and the Python prototype |
| `crates/regia-runtime` | The composition root shared by the CLI and the app |
| `crates/regia-cli` | The `regia` binary, the agents' interface |
| `crates/regia-conformance` | Dev only: the harness that compares the two implementations |
| `crates/regia-moviola-bench` | Dev only: the window the project-history viewer's bench runs in |
| `app/` | The Tauri 2 app and its static frontend |
| `fixtures/brief/` | Synthetic scenarios and what the prototype answered for them |
| `docs/contract/commands.md` | The CLI's English names: commands, arguments, JSON keys, exit codes |

## Build and test

You need what [Try it today](#try-it-today) lists: git, Rust 1.90 or later with its build tools (the C++ Build Tools on Windows, the Xcode Command Line Tools on macOS), Node.js 22 or later for the app's frontend, which the workspace build embeds, and [Tauri's system prerequisites](https://v2.tauri.app/start/prerequisites/) for your system. As above, each POSIX block is followed by its PowerShell version.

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

The conformance test needs no network, no credentials and no Python: it runs on committed fixtures. To watch the app render the same brief as the CLI, in each language, run [the smoke test](#the-smoke-test).

## Conformance

The Python prototype is the oracle and lives in a private repo. A fixture case in `fixtures/brief/cases/` holds what the tracker answered and what the prototype printed. The test runs the real `regia` binary against the same answers through a fake `gh`, passes the prototype's output through the facade table, and requires an empty diff. Object key order does not count; array order does.

Fixtures are recorded locally and committed, because CI cannot read the prototype's repo. With a checkout of it, clean in `tools/`, and in a POSIX shell (Git Bash on Windows):

```sh
cargo run -p regia-conformance --bin record -- --dossier <path>
./target/debug/live-check --dossier <path>     # both implementations on the real tracker; prints no data
```

Run `live-check` directly, not through `cargo run`: cargo changes `PATH`. Due dates count from today, so every fixture is recorded and checked on one fixed day, `FIXTURE_TODAY` in `crates/regia-conformance/src/lib.rs`: `record` runs the prototype through `crates/regia-conformance/oracle/fixed_today.py`, which only replaces the prototype's own date function, and the product reads the day from `REGIA_TODAY`. `live-check` uses the real day on both sides. Fixtures are synthetic on purpose, because this repo is public. Never record real titles, names or URLs into them; `fixtures_are_synthetic` checks the obvious ones.

The brief's three machine-local sections (controller, dossier, outside the tracker) are not ported or compared yet. See the ADR.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
