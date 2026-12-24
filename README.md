<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
    <img src="docs/assets/logo-light.svg" alt="regia logo: a film frame cut by an amber line" width="96" height="96">
  </picture>
</p>

<h1 align="center">regia</h1>

<p align="center"><b>You direct. All your ideas, in production.</b></p>

<p align="center">
  <a href="https://regia.gscaffidi.ovh">Website</a> ·
  <a href="https://github.com/lelexdrugo/regia-app/releases">Download</a> ·
  <a href="https://github.com/lelexdrugo/regia-app/issues">Feedback</a>
</p>

<p align="center">
  <a href="https://github.com/lelexdrugo/regia-app/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/lelexdrugo/regia-app?include_prereleases&label=release"></a>
  <a href="#license"><img alt="License: MIT or Apache-2.0" src="https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue"></a>
</p>

**regia** (Italian for film direction) is a project manager for your AI agents. It keeps every project moving, in parallel, and brings you only the decisions that are yours.

It is built for people who already run Claude Code or Codex on several long projects and keep losing the thread between sessions. Thinkers, researchers, writers, inventors and software engineers: the projects can be papers, books, courses, talks or code.

> **Under active development.** Leave a ⭐ to follow the project and stay updated, and choose **Watch → Custom → Releases** to hear about each new version.

## Where it comes from

regia was born from a real need: many projects of different kinds, running at once, without losing the thread. Which one was next? Where did that choice get written? In which chat? You reread a whole conversation just to press Yes one more time, and each Yes costs more than the last.

It started as the system its author uses every day to run research, teaching and software side by side, and it is becoming an app anyone can install.

## The goal

Be the owner of your ideas again, with AI that lets you explore further than you could alone. Ideas leave your head the moment they come, every project moves while you are away, and you sit down to one short queue of the questions that only you can answer.

Vibe coding is one take. Directing is the whole film.

## How it works

1. **An idea comes in**, in your own words, and becomes an issue in your private tracker on GitHub.
2. **It goes deeper before anything is built.** An agent asks what a top professional would do, from what raw material, with what methods, and what outside proof would settle it. You get a pitch with a recommendation and a default.
3. **Approved work splits into parts** that agents take at the same time: Claude Code, Codex, or both, with one reviewing the other.
4. **It moves in rounds.** A small controller with no language model watches the plan and starts a new round only when a result comes back or you answer. Each round rereads what is written, plans only the next layer, and stops at anything that needs you.
5. **Everything lands in one queue, the brief:** what waits for you, across every project, with the longest dependency chain first.

**It runs on the subscriptions you already pay for.** The agents use your Claude Code or Codex subscription, so there is no separate per-token bill. Before every automatic start regia reads how much of your usage window is left and starts nothing new above the limit you set (75% of the 5-hour window by default). Work already running finishes, and spare quota goes to thinking through the ideas that are waiting.

**Your work stays yours.** The plan is a private repository of issues in your own GitHub account, and each project keeps its documents and code in repositories you own. If you stop using regia, everything stays where it is.

## Principles

- **Augment, don't replace.** You keep the direction, the voice and the taste. The agents do the legwork, and you stop relaying messages between them.
- **Human in the loop where it matters.** Anything irreversible or outward-facing, such as publishing, sending, spending or deleting, waits for your word, on every project.
- **Only the choices that are yours.** Everything else moves inside the mandate you approved. What reaches you comes with a recommendation and a default, so most answers take one line.
- **Deeper, not wider.** An idea is thought through before it is split, and only the next layer of work is planned.
- **On file, not in a chat's memory.** Every idea, choice and discarded option stays written down, linked to the work it led to. Whoever does a task does not judge it: every task names an independent check that could say no.

The full method, with all ten principles, is on the [website](https://regia.gscaffidi.ovh/#principles).

## Features

### Available now

- **The brief.** One queue across all your projects, read from your tracker: what waits for you, what is ready, what is running. The longest dependency chain comes first, then whatever unblocks the most.
- **The moviola.** Replay a project the way an editor runs film: the milestones, the forks, the reviews that changed course, and the options dropped, with their reasons.
- **Your quota at a glance.** How much of your Claude and Codex usage windows is left, read only after you consent.
- **The `regia` command line.** The interface the agents work through: the brief, the plan as a tree, the budget and its policy, the agents assigned to each role, the launch of an agent session on a step, and the resident controller that starts each round.
- **The agents' playbook.** The instructions every agent follows, for planning, doing, reviewing and reporting, in [`skills/regia/`](skills/regia/SKILL.md). `regia init apply` installs it where Claude Code and Codex look for their skills.
- **English and Italian**, with a light and a dark look and two densities.
- **Signed updates.** The app and the command line update themselves from this repository's releases, with no account needed, after checking the signature of every download. Settings has a **Check for updates** button.

### Coming soon

- **Guided setup.** On its first start the app checks what it needs, creates your private tracker once you say yes, and lets you pick your main agent. Signing in to GitHub takes one command in a terminal, which the setup shows. At its end, a guided tour of the app on a sample project with invented data, which you can take again from **Settings › General**.
- **Decisions in the app.** The question, the options and a recommendation. Answer with two keys, and take it back within eight seconds.
- **The dailies.** What moved since last time, then the questions that wait for you, one at a time. Each answer is applied on the spot and signed as yours. Schedule them for when you sit down.
- **The control room.** Turn the controller on and off from the app, see what moves tonight, and set each project's pace and the usage limit.
- **The moviola writes itself.** A chronicler builds each project's history from the reports the agents leave.
- **The complete brief.** Next to the queue: the controller's state, your projects' working folders, and commitments written somewhere other than the plan.

### Coming to the app later

- **Drop an idea from anywhere.** A chat message or a voice note lands in the inbox in your own words. When it grows into a project, regia sets up a home for its documents and, if there is software, a repository for its code.
- **The sweep.** On request, an agent rereads a period's chats and brings back the commitments that never reached the plan.
- **Ideas on spare quota.** At times you choose, regia looks for new ideas for your projects and leaves them in the inbox, waiting for your direction.
- **More agents.** GitHub Copilot, Antigravity and other tools you pay for, by subscription or API key, next to Claude Code and Codex.
- **A guided first project.** Your first project set up through a short conversation with your agent, instead of from scratch.
- **Feedback from inside the app**, with guided issue templates.

### Ideas we are exploring

- **Work that continues with your computer off**, through scheduled cloud runs that take ideas from the inbox to a pitch.
- **A local mode**: the plan without GitHub, on one board that shows local and GitHub projects together.
- **regia for teams**: shared state and one controller for projects run by several people.
- **A guide** to the method and the reasons behind it, with the research on human-centred AI it draws from.

Every piece of feedback is welcome: a bug, a question, a feature you would like, or an idea that does not fit any list above. [Open an issue](https://github.com/lelexdrugo/regia-app/issues).

## Install

Take the file for your system from the [latest release](https://github.com/lelexdrugo/regia-app/releases): the setup `.exe` on Windows, the `.dmg` on macOS, the `.AppImage`, `.deb` or `.rpm` on Linux, or the command-line archive for your platform. Releases numbered 0.0.x are previews: they show where the app is today, and the list above says what comes next.

**What you need.** A GitHub account, with the [GitHub CLI](https://cli.github.com/) `gh` signed in (`gh auth login`), and a Claude Code or Codex subscription. The app reads your tracker: a private GitHub repository for the issues plus a GitHub Project with a Status field.

**The guided setup prepares it.** On a computer with no tracker yet, the app opens a guided setup on its first start. It checks the programs it needs and your `gh` sign-in, then lists what your tracker and your computer are missing, before anything is written. After you say yes in the system's window, it creates the private repository, the Project with its Status field and the labels, and installs the agents' playbook in the folders where Claude Code and Codex look for skills. It also asks whether the app may read your agents' quota, and leaves the controller off: you turn it on later, in the Console. You can open the setup again from **Settings › General**. Two cases still go through the command line, and the setup says so and shows the command: a tracker under an organization, and a Project with a title of your own. There `regia init` lists what is missing and `regia init apply` creates it. The playbook reads whole without the author's own setup, the Python prototype regia grew from, which is not published yet: where that folder is missing, the few steps that need it (the scheduled sessions, the search for lost commitments and for new ideas, the cost of a session) say so, and the agent tells you. The whole cycle does not run on your own projects yet: the scheduled operations still read their settings from the prototype's folder. Without a tracker, try the [sample in your browser](https://regia.gscaffidi.ovh/#try): a sample project, with invented data.

**The binaries are not code-signed yet.** Windows and macOS warn you the first time you open them:

- **Windows (SmartScreen):** on "Windows protected your PC", click **More info**, then **Run anyway**. The installer is per user and needs no administrator. A computer managed by an organisation may block unsigned programs altogether; then ask whoever manages it.
- **macOS (Gatekeeper):** the app is signed ad hoc, not by a registered Apple developer, so the first launch is refused. Open **System Settings → Privacy & Security**, scroll to **Security**, and click **Open Anyway** next to the message about regia; confirm with your password. On macOS 14 and earlier, right-click the app in Finder and choose **Open**. From a terminal, `xattr -d com.apple.quarantine /Applications/regia.app` removes the quarantine flag; do that only on an app you downloaded yourself from the Releases page.
- **Linux:** there is no system warning. Make the AppImage executable (`chmod +x regia_*.AppImage`), or install the package with `sudo apt install ./regia_*_amd64.deb` or `sudo dnf install ./regia-*.x86_64.rpm`.

Every release lists a `SHA256SUMS` file next to the packages. Check your download against it before you open it:

```sh
sha256sum --ignore-missing -c SHA256SUMS        # Linux
shasum -a 256 --ignore-missing -c SHA256SUMS    # macOS
```

On Windows, `Get-FileHash .\regia_<version>_x64-setup.exe` in PowerShell prints the hash to compare with the file's line in `SHA256SUMS`.

## Build it yourself

If you want to try the newest code, you can build the app yourself from this repository. You need:

- [git](https://git-scm.com/downloads/), to clone the repository. On Windows it also brings Git Bash, a POSIX shell.
- [Rust](https://rustup.rs/) 1.90 or later, and the build tools it links with:
  - **Windows:** the Microsoft C++ Build Tools, with the "Desktop development with C++" workload. The Rust installer offers to install them; [rustup's Windows guide](https://rust-lang.github.io/rustup/installation/windows-msvc.html) explains the choices.
  - **macOS:** the Xcode Command Line Tools: run `xcode-select --install`. The full Xcode is not needed.
  - **Linux:** a C compiler, `pkg-config` and the OpenSSL headers (`build-essential`, `pkg-config` and `libssl-dev` on Debian and Ubuntu).
- For the desktop app: [Node.js](https://nodejs.org/en/download) 22 or later, which comes with npm, and [Tauri's system prerequisites](https://v2.tauri.app/start/prerequisites/) for your system. On Windows, that means the same C++ Build Tools plus WebView2, which Windows 11, and Windows 10 from version 1803, already have. On macOS, the Xcode Command Line Tools above are enough. On Linux, it means WebKitGTK 4.1 and the other packages that page lists for your distribution.

The blocks below are written for a POSIX shell: a terminal on Linux or macOS, or Git Bash on Windows. Each one is followed by its PowerShell version.

The command line needs only git, Rust and Rust's build tools:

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

The agents call the command line by its name, `regia`, so put it on your `PATH`.
`cargo install --locked --path crates/regia-cli` builds it and copies it into `~/.cargo/bin`, which the Rust installer
already added to your `PATH`. With the command-line archive of a release, put its `regia` in a folder on your `PATH`.

Every command that reads your tracker finds it in a file, `tracker.json`: the tracker's repository (`owner`, `repo`),
its GitHub Project (`project_number`, `project_id`, `project_url`), and the ids of the Project's Status field and of
each of its options (`status_field_id`, `status_options`). You do not write it by hand: `regia init apply`, after it
has created what your tracker lacks, writes it, and so does `regia init derive` for a tracker that has everything
already. It lives in regia's state folder: `%LOCALAPPDATA%\regia` on Windows, `~/.local/state/regia` on Linux and
macOS (`$XDG_STATE_HOME/regia` when that variable is set), or the folder the variable `REGIA_RUNTIME` names. Without
it, a command that needs the tracker stops with `no tracker config: looked in …`, followed by the path it tried.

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

### The smoke test

To watch the app render a brief from synthetic data, with no account at all, build the frontend as above (the lines up to `cd ../..`), then:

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

It opens the app on a fake tracker, once in each language, checks what the window rendered against the command line, and exits with 0 if every check passed. On Linux without a display, run the last one as `xvfb-run -a ./target/debug/app-smoke` (`xvfb-run` comes in the `xvfb` package on Debian and Ubuntu).

To work on the code, read [docs/development.md](docs/development.md): the layout of the crates, the tests and how releases are made.

## Security

Do not open a public issue for a vulnerability. Report it privately, as [SECURITY.md](SECURITY.md) explains.

## License

regia is free and open source, licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
