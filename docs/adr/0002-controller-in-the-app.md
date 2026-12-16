# ADR 0002: The controller's life in the app, and its icon in the notification area

- **Status:** Accepted, 2026-12-16, by the owner's Decision of 16/12 on task #481 of the dossier, question 1 B: pause and resume, «open at login» and the icon in the notification area belong to the slice that brings the controller into the app.
- **Replaces:** one line of ADR 0001, section 7: "Closing the window stops the app's controller. A tray comes later, in its own slice." ADR 0001 is not rewritten; that line no longer holds, and this ADR says what holds instead.
- **Scope:** the app's host of the controller (`app/src-tauri/src/controller.rs`, `tray.rs`, `console.rs`, `main.rs`) and its screen (`app/ui/src/screens/Console.svelte`). The CLI's `regia controller run` and the engine (`regia-controller`, `regia-runtime`) do not change.

## Context

ADR 0001 put the controller's engine in a thread of the app, started only after the user switches it on (sections 7 and 14), and left the rest for later: closing the window stopped the controller. The owner's Decision of 16/12 brings three things into #481: a pause and a resume with a visible state, «open at login», and an icon in the notification area, so that closing the window no longer stops the controller.

Two rules of ADR 0001 hold unchanged. The controller is off on every installation until the user consents to the workers' permission mode (section 14; threat model V25). Only one controller runs, across languages, by the prototype's lock in `regia.db`, with its 600-second TTL (section 7).

## Decision

### 1. What the owner chooses, and what the console shows

The owner's choice is saved in `controller.toml`, in the app's configuration folder: off, on or paused, with the consent and the permission mode it was given for. A consent counts only for the mode of this build: a build whose workers start with other flags asks again.

What the console shows is the core's, derived from that choice and the resident: **on**, **paused**, **off**, **blocked** (another process held the lock, and nothing started), **failed** (the resident ended with an error). Nothing retries by itself: blocked and failed wait for the owner's «Resume».

- **Start** asks first in the system's own window, never in the webview (threat model §3.8). The first start names the permission mode with its flags and saves the consent with it; a no starts nothing and saves nothing.
- **Pause**: no new round. The resident ends at its current round's end and releases the lock.
- **Resume**: a new resident under the lock's rule. If another process holds the lock, the app says who and starts nothing.
- **One round**, when nothing runs: one `tick()`, under the same rule (R07).
- **Stop**: off.

Each action and its outcome go to an append-only journal, `console-journal.jsonl` next to `controller.toml`. The console's log shows it beside the controller's rounds, each entry saying who did it.

### 2. Closing the window, the icon, quitting

- With the controller on or paused and its icon in the notification area, closing the main window hides it: hiding tells the host nothing, and the rounds go on. The first time, a native message says what closing does. With the controller off, or with no notification area, closing the window exits the app, as before.
- The icon's menu has «Open», «Pause» or «Resume», and «Quit». The menu asks nothing: a resume from it starts only with a consent already given to the current mode, and without one it does nothing, since the console is where the consent is given.
- **«Quit»** stops the resident and waits up to 15 seconds for it to release the lock at the end of its round, then closes the app. A round that runs longer is left to end by itself; if the process is gone first, its lock expires with the TTL, as any controller's does. Every other exit of the app runs the same stop.
- The owner's choice survives «Quit». At the next start of the app, a controller left on starts again only with a consent to the current mode; without one it is off.

### 3. «Open at login»

- A setting, off by default, saved with the others in `interface.toml`. Turning it on adds the app to the system's list of programs opened at login through `tauri-plugin-autostart` (the registry's Run key on Windows, a LaunchAgent on macOS, an autostart entry on Linux), and turning it off takes it away. If the system refuses, the setting goes back and the settings screen says why.
- Opening at login opens the app and nothing else: the controller starts only as in section 2, with a consent to the current mode.
- The plugin is called from Rust only, in `set_settings`. No capability grants `autostart:*`, and the security tests keep the prefix forbidden to the webview. The threat model's V03 row in the dossier is updated by the same Decision of 16/12, and so is the ban in `deny.toml`, each with a comment that cites it.

### 4. No system service

The app installs no system service and no daemon. The controller lives in the app's process, and the icon with it; with the app closed nothing runs. The user service of ADR 0001, section 7, stays the CLI's.

### 5. One licence

On Linux the icon loads libappindicator through `libloading`, under ISC. `deny.toml` accepts ISC for that crate alone, as the orchestrator's choice on #481, open to review; ISC stays out of the list of licences allowed everywhere. The attribution in the Linux packages is task #499's.

## Alternatives rejected

- **A system service for the app's controller** (a Windows service, a systemd unit, a launchd daemon): outside the task's constraints, and a second host to keep in step with the first.
- **Closing the window stops the controller**, as ADR 0001 had it: the owner chose the icon (1 B).
- **`autostart:*` permissions in the webview's capability**: a compromised page could add the app to the programs opened at login. The setting goes through `set_settings`, whose Rust code calls the plugin.
- **Retrying a blocked start by itself**: it would contend the lock with its holder at every round. The owner decides when to try again.
- **Asking the system's window from the icon's menu**: the window would open over whatever the owner is doing, with the app hidden. The menu resumes only what the owner has already consented to.

## Proof

- The host's tests on a `Dry` engine, with a clock the test moves (`app/src-tauri/src/controller/tests.rs`): a fresh install off, with no round, no step and no lock in a simulated hour; the first start asking the consent, and a no starting nothing; no round while paused for a simulated hour, and resume under the lock's rule, blocked by another holder without retrying; one round as one tick, blocked the same way; the app's start needing the consent; «Quit» releasing the lock; closing the window with the controller on hiding it while the rounds go on; the journal in order.
- The webview's calls through the ACL (`app/src-tauri/src/main.rs`): a start goes through the native confirmation, and nothing runs without its yes; «open at login» off by default, and reaching the system only when turned on.
- `app-smoke` on each engine: the controller off before any consent, and a start the system's window refuses leaving it off, with no round.
- `app/ui/prove/console.js`: the console's states, buttons and log on synthetic fixtures.

## Consequences

- The menu's item reads «Pause» or «Resume» from the state at the app's start and after each action, from the console or from the menu. A resident that ends by itself, blocked or failed, leaves the item as it was until the next action; the item still does what that state asks, a resume.
- An app quit during a round longer than 15 seconds leaves its lock to the TTL: another controller may wait up to 600 seconds to start.
