# ADR 0004: Four places where the code and ADR 0001 differ

- **Status:** Accepted, 2026-12-24, within the mandate (task #924 of the dossier): each point records what `main` already does, and each is reversible. None reverses a choice the owner made explicitly: the owner's two choices on ADR 0001 (#396) are untouched, and points 1 and 2 follow later decisions of the owner (#601, #812, #494).
- **Replaces:** four fragments of ADR 0001, quoted in each point below. ADR 0001 is not rewritten, its note "Implementation status" included, and the rest of it stands.
- **Scope:** the text of ADR 0001 only; no code changes. Line numbers are at commit `dbe0e0c`; the function or test named beside each one ages less.

## Context

ADR 0001's note "Implementation status, 2026-12-24" already says that the code differs from sections 7, 13 and 15. It records the difference and decides nothing, so a reader of the decision can still follow the line that no longer holds. For each point: the sentence, what the code does, where it comes from, and the verdict.

## Decision

### 1. The update token (section 15)

**ADR 0001:** "Private assets need authentication and the package holds no token, so the app reads one at runtime with `gh auth token` and passes it as a header."

**The code** tells two reads apart. `Token::for_selector` (`crates/regia-update/src/lib.rs:173`) gives no token for `Selector::Latest`, the latest published release, and asks `gh auth token` only for `Selector::Tag`, a release named by its tag in `REGIA_UPDATE_TAG` (`Selector::variable`, `:196`), which may be a draft; it asks for any tag, a published one too. `Channel::release` (`:434`) reads `/releases/latest` for the first, and for the second the listing, where a draft shows only to a token that can see it. The app (`app/src-tauri/src/update.rs:205`) and `regia self-update` (`crates/regia-cli/src/self_update.rs:74`) both go through `for_selector`. Tests: `the_latest_release_reads_without_any_token` (`crates/regia-update/src/tests.rs:505`), and `only_a_tag_asks_for_a_token` (`:533`), which asserts only the half with no token; the other half is the `match` itself.

**From:** the repo and its releases became public by the owner's decision (#601); updates without `gh` came at the owner's request (#812, commit `16a599d`).

**Verdict: the code holds.** The latest published release is read with no token and no `gh`. The token `gh` keeps is read at runtime, and held in memory, only for a release named by its tag: the owner's test of a draft. The rest of the line stands: `tauri-plugin-updater`, and *not proven end to end*.

### 2. The Linux packages (section 15)

**ADR 0001:** "AppImage and deb on Linux, built in an Ubuntu 22.04 container".

**The code** builds an rpm too. `"targets"` in `app/src-tauri/tauri.conf.json:29` lists `rpm`. The job `linux` of `.github/workflows/release.yml` builds `deb,rpm,appimage` in the `ubuntu:22.04` container (`:285`); the job `linux-install` (`:310`) installs the rpm on `fedora:44` with `dnf` and checks the CLI's version and the app's libraries (`:330`); `latest.json` names it `linux-x86_64-rpm` (`:475`). The README offers it (`README.md:104`, `:112`).

**From:** the release workflow of #494 (commit `91b7ba9`, 2026-11-11). The owner's decision on that task names the Linux proof as the deb and the rpm on three distributions.

**Verdict: the code holds.** The Linux packages are the AppImage, the deb and the rpm, all built in that container. This states what the workflow does, not that a run of it passed.

### 3. `bits-ui` (section 13)

**ADR 0001:** "with `bits-ui` for accessible components".

**The code** has no component library: `app/ui/package.json:15` lists `@fluent/bundle`, `@tauri-apps/api` and `svelte` alone, and the first UI slice (#473, commit `e12a428`) shipped without `bits-ui`. No written decision to drop it was found. The components are written by hand, on native elements and ARIA roles. What holds their accessibility today:

- **Svelte's compile-time check.** `npm run check` is `svelte-check --fail-on-warnings` (`app/ui/package.json:11`), so an accessibility warning of the compiler fails it; CI runs it on Linux. Three places opt out with a `svelte-ignore a11y_*` comment, under `app/ui/src/screens/`: `moviola/Frame.svelte:125`, `moviola/Timeline.svelte:462`, `Session.svelte:217`.
- **The proofs in `app/ui/prove`,** all run by `npm run prove` (`PROOFS` in `index.js:26`), in CI on Linux, in Chrome on the harness under the app's CSP, not in the app's webviews:
  - `keyboard.js`: each section reached by `g` and a letter, the focus on its heading; the help a modal dialog, the focus inside it, and back where it was on Esc; the Tab order from the skip link, with a visible ring on every stop; settings and a memo's options as radios chosen by the arrow keys; no transition under `prefers-reduced-motion`; the moviola's search and filters from the keyboard. Each control is found by its role and name in Chrome's accessibility tree, and the same checks must fail on the harness's control page.
  - `access.js`: the moviola's list of moments, and nothing else. On a story of 2,700 moments, every moment is reached once by keys, as the chosen option of the canvas, a listbox, with its title and place; the page holds at most 31 options; groups are named at the coarser zoom; the live lines keep quiet on the stage. Negative controls: no list, and a list cut at 200.
  - `contrast.js`: the WCAG ratio of the colour tokens, 4.5:1 for text and 3:1 for marks, for every pair the design uses, in its three directions. It reads `src/tokens.css`, not rendered screens.
  - `roles.js` is not a proof: it is the helper that reads Chrome's accessibility tree for the others.
- **Not done:** nobody has listened to the app with a real screen reader (#726); `app/ui/screen-readers.md` is the guide for that round. `prove/uia.mjs`, on WebView2's UI Automation tree, is not among the proofs `npm run prove` runs.

**Verdict: the code holds.** The components are hand-written, and their accessibility rests on the compiler's check and these proofs, within the limits above. A component library, `bits-ui` or another, would be a new decision. React 19 stays the fallback, as section 13 says.

### 4. The tests of D1–D3 (section 7)

**ADR 0001:** "The engine's tests cover all three with an injected clock".

**The code:**

- **D1** is tested at four of the five launch points section 7 lists, in `crates/regia-conformance/tests/`. The step: `a_lock_stolen_between_the_renewal_and_the_launch_launches_nothing` and `with_two_candidates_a_lock_stolen_during_the_first_launch_stops_the_second` (`controller_engine.rs:819`, `:837`), where a manual clock passes the lock's expiry and another holder takes it. The token's wake-up: `a_lock_lost_before_the_wake_up_wakes_nothing` (`:870`), on a fake lock lost from its third renewal. The chronicler: `a_lock_stolen_before_the_launch_starts_no_session` (`controller_chronicler.rs:1519`). The chat: `a_lock_stolen_before_the_chat_opens_no_chat_and_marks_nothing` (`controller_schedule.rs:1591`). In these last two the lock is released and taken by another holder, with no clock. The resume has the guard in the code (`tick.guard()`, `crates/regia-controller/src/resume/mod.rs:1210` and `:1378`) and no test that loses the lock before it.
- **D2** is the registry `StoreSteps` (`crates/regia-controller/src/engine/native.rs:334`): `load` (`:428`) and `save` (`:515`) read and write through the lock's fence, `Store::as_holder` (`crates/regia-store/src/held.rs:36`). Tests in `controller_resident.rs`: `the_registry_is_not_read_without_the_lock` (`:726`), `a_record_the_old_controller_wrote_between_building_and_lock_stays` (`:582`), `a_record_added_after_the_load_survives_the_save` (`:653`), `a_change_to_a_record_another_writer_changed_keeps_the_stored_one` (`:684`).
- **D3** is the store's, not the engine's. `regia step start` (`crates/regia-cli/src/state.rs:417`) calls `Store::open_step` (`crates/regia-store/src/step.rs:151`), which in one `BEGIN IMMEDIATE` transaction checks that the lock is the caller's and only then writes the step's cursor. Test: `a_lock_lost_before_the_step_is_written_leaves_every_cursor_as_it_was` (`crates/regia-store/tests/state.rs:545`), with the store's manual clock. ADR 0001's note points D3 to `held.rs`; the step's cursor is written in `step.rs`, and `held.rs` is the fence D2 goes through.

**Verdict: the code holds, with one gap.** "The engine's tests cover all three" is replaced by the list above: D1 tested at the step, the wake-up, the chronicler and the chat, and only guarded at the resume; D2 by the resident's tests; D3 by a test of the store. A test of D1 at the resume is missing.

## Consequences

- ADR 0001 keeps its text and its note. A reader of its sections 7, 13 and 15 reads this ADR for these four fragments.
- A test that loses the lock right before a resume is still to be written, by another task.
- If the repo or its releases became private again, point 1 would be decided again: the latest release would need a token too.
