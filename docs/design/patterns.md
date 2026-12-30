# Desktop patterns

How regia behaves as a desktop app: where things live, how it tells you something, when it interrupts you, and how it updates. The look is [`DESIGN.md`](../../DESIGN.md); the words are [`writing.md`](writing.md).

The bar: a person who uses good desktop apps every day (an editor, a mail client, Orca, Linear) should find regia's behaviour familiar at every step. Familiar beats clever. Our own style lives in the details, not in new ways to do standard things.

## Only what exists

- A section, a screen or a block appears only once it works. Nothing says "coming soon" or "not in this version".
- A block the app can't read in this version isn't drawn. A block it couldn't read *this time* shows its error state.
- Every setting lives in Settings, and only there. No duplicates in the sidebar or elsewhere.

## Telling the person something

From the lightest to the heaviest. Use the lightest that works.

| Pattern | When | Example |
|---|---|---|
| **Inline status** | The result of something the person just did on this screen | "Saved." under the settings; "You're up to date." next to the button |
| **State in place** | A block that is empty, loading or failed | a skeleton while the brief loads; "Couldn't read the tracker." with Retry |
| **Corner notice** | Something happened outside the person's last action and they may want to act on it, but nothing is urgent | an update is ready |
| **Native dialog** | A decision the webview must not be able to take for the person (threat model §3.8) | approving a gate; turning the controller on |
| **System notification** | Not used yet. Reserved for work that finishes while the window is closed | |

A modal is never the first choice. If the person can keep working, don't block them.

### Notices

A notice is a small floating panel in the bottom-right corner of the window, above the screen.

- **Content:** a title saying what happened ("regia 0.0.7 is ready"), at most one line of text, then actions: at most one primary, plus a way to dismiss ("Later" or the close button).
- **Behaviour:** it doesn't take the focus and doesn't block the screen. It stays until the person acts or dismisses it; it doesn't time out, because what it offers would be lost. It appears without an entrance animation, like everything in the app.
- **Accessibility:** a labelled region, announced politely (`aria-live="polite"`). Its actions are buttons reachable with Tab; Esc doesn't dismiss it (Esc belongs to the screen and to dialogs).
- **One at a time.** A newer notice of the same kind replaces the older one.
- **Dismissed means dismissed** for this session. If it offered something still available, the same thing stays reachable from its home (for updates: Settings › Updates).

### Native dialogs

Only for the actions listed in §3.8 of the threat model: approving, discarding or answering a gate, turning the controller on, the setup steps that write, opening a host other than github.com. The dialog is the operating system's, opened by the core, with a summary the core computes itself. Its buttons name the action ("Turn on", "Approve"), never just "Yes".

One dialog confirms nothing: when the app can't open, the system's own message says so, because there is no window to say it in. It says what happened and what to do, then the error as it is, on its own line: with no window and no log yet, that line is all a person can report. Its only button closes it, and the app ends.

Installing an update is not on that list (decision of 17/12/2026, issue 834): the core installs only an official, signed release newer than the running one, which it reads itself. The worst a forged click can do is restart regia early into that version.

## Updates

The model is the one of mainstream desktop apps: check quietly, download in the background, offer a restart.

1. **At start,** the app checks for a newer release, with no account and no prompt. If there's one, it downloads it in the background.
2. **When it's ready,** a notice in the corner says "regia x.y.z is ready" with **Restart to update** and **Later**.
3. **Restart to update** checks the package's signature, installs it and starts the new version. If anything fails, the notice says "Couldn't install the update. Try again later." and the reason goes to the log.
4. **Later** dismisses the notice for this session. Settings › Updates still shows the ready version, with the same button.
5. **Settings › Updates** shows the running version and **Check for updates**, which runs the same check and, if a release is ready, offers the same restart.

Nothing installs without the person's click, and the app never restarts on its own.

## States

Every block has four states, and each is designed:

- **Loading:** a skeleton in the shape of what's coming, not a spinner in the middle of the content. The screen is marked `aria-busy`.
- **Empty:** what will be here, and the next step if there is one.
- **Error:** what couldn't be read, the last good data and when it's from if there is any, and Retry.
- **Ready:** the content.

## Keyboard and focus

- **Go to a section:** `g` then a letter (`g b` brief, `g m` moviola, `g c` console, `g s` settings), within 1.2 s, with no modifier and no field focused.
- **Help:** `?` opens the keys and the words; Esc closes it.
- **Focus follows navigation, and only navigation:** opening a section moves the focus to its heading. Notices, results and background events never move the focus.
- **Every control is reachable with Tab** and shows a visible focus ring.
- **A new shortcut with a modifier** uses Ctrl on Windows and Linux and Cmd on macOS.

## Windows and the system

- **Minimum window:** 1024 × 700. Below that, or at 200 % zoom, the sidebar closes and panels stack.
- **The window's colour** follows the chosen look from the first frame: no white flash at start.
- **Closing the window** with the controller on keeps the app alive in the tray (Windows, Linux) or the menu bar (macOS); the tray menu is the core's.
- **Open at login** is a setting, off by default.
- **The app icon** is the regia mark on its dark tile, in every format, from `app/src-tauri/icons/source`. Check it at 16 and 32 px before a release.

## Before a release

- Every new screen, block or notice has its four states and both languages.
- `cargo test -p regia-i18n` passes (no promises of future versions in the catalogs).
- `npm run prove` passes: contrast, catalog, limits, keyboard, language.
- Icons and name are right in the taskbar, the Dock, the installer and Settings › Updates.
- The release notes say what changed for the person, in their words.
