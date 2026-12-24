# ADR 0004: Four places where the code and ADR 0001 differ

- **Status:** Accepted, 2026-12-24, within the mandate (task #924 of the dossier): each point records what `main` already does, and each is reversible. None reverses a choice the owner made explicitly: the owner's two choices on ADR 0001 (#396) are untouched, and points 1 and 2 follow later decisions of the owner (#601, #812, #494).
- **Replaces:** the fragments of ADR 0001 quoted in each point below. ADR 0001 is not rewritten, its note "Implementation status" included, and the rest of it stands.
- **Scope:** the text of ADR 0001 only; no code changes. Line numbers are at commit `dbe0e0c`; the function or test named beside each one ages less.

## Context

ADR 0001's note "Implementation status, 2026-12-24" already says that the code differs from sections 13 and 15, and for section 7 it lists where D1–D3 are held. It records and decides nothing, so a reader of the decision can still follow a line that no longer holds; and on D3 the note points to the wrong file (point 4). For each point: the sentence, what the code does, where it comes from, and the verdict.

## Decision

### 1. The update token (section 15)

**ADR 0001:** "Private assets need authentication and the package holds no token, so the app reads one at runtime with `gh auth token` and passes it as a header." And, in "Alternatives rejected", of a token read with `gh auth token`: "kept only for update downloads".

**The code** tells two reads apart. `Token::for_selector` (`crates/regia-update/src/lib.rs:173`) gives no token for `Selector::Latest`, the latest published release, and asks `gh auth token` only for `Selector::Tag`, a release named by its tag in `REGIA_UPDATE_TAG` (`Selector::variable`, `:196`), which may be a draft; it asks for any tag, a published one too. `Channel::release` (`:434`) reads `/releases/latest` for the first, and for the second the listing, where a draft shows only to a token that can see it. The app (`app/src-tauri/src/update.rs:206`) and `regia self-update` (`crates/regia-cli/src/self_update.rs:75`) both go through `for_selector`. Tests: `the_latest_release_reads_without_any_token` (`crates/regia-update/src/tests.rs:505`); `a_tag_finds_a_draft_in_the_listing_and_its_absence_says_why` (`:455`); and `only_a_tag_asks_for_a_token` (`:533`), which asserts only the half with no token; the other half is the `match` itself.

**From:** the repo and its releases became public by the owner's decision (#601); updates without `gh` came at the owner's request (#812, commit `16a599d`).

**Verdict: the code holds.** The latest published release is read with no token and no `gh`. The token `gh` keeps is read at runtime, and held in memory, only for a release named by its tag: the owner's test of a draft; that read, not every update download, is what keeps the token. The rest of the line stands: `tauri-plugin-updater`, and *not proven end to end*.

### 2. The Linux packages (section 15)

**ADR 0001:** "AppImage and deb on Linux, built in an Ubuntu 22.04 container".

**The code** builds an rpm too. `"targets"` in `app/src-tauri/tauri.conf.json:29` lists `rpm`. The job `linux` of `.github/workflows/release.yml` builds `deb,rpm,appimage` in the `ubuntu:22.04` container (`:285`); the job `linux-install` (`:309`) installs the rpm on `fedora:44` with `dnf` and checks the CLI's version and the app's libraries (`:330`); `latest.json` names it `linux-x86_64-rpm` (`:475`, an entry added with #495). The README offers it (`README.md:104`, `:112`).

**From:** the release workflow of #494 (commit `91b7ba9`, 2026-11-11). The owner's decision on that task names the Linux proof as the deb and the rpm on three distributions.

**Verdict: the code holds.** The Linux packages are the AppImage, the deb and the rpm, all built in that container. This states what the workflow does, not that a run of it passed.

### 3. `bits-ui` (section 13)

**ADR 0001:** "with `bits-ui` for accessible components".

**The code** has no component library: `app/ui/package.json:15` lists `@fluent/bundle`, `@tauri-apps/api` and `svelte` alone, and the first UI slice (#473, commit `e12a428`) shipped without `bits-ui`. No written decision to drop it was found. The components are written by hand, on native elements and ARIA roles. What holds their accessibility today:

- **Svelte's compile-time check.** `npm run check` is `svelte-check --fail-on-warnings` (`app/ui/package.json:11`), so an accessibility warning of the compiler fails it; CI runs it on Linux. Three places opt out with a `svelte-ignore a11y_*` comment, under `app/ui/src/screens/`: `moviola/Frame.svelte:125`, `moviola/Timeline.svelte:462`, `Session.svelte:217`.
- **The proofs in `app/ui/prove`,** all run by `npm run prove` (`PROOFS` in `index.js:26`) in CI on Linux; the browser ones in Chrome on the harness under the app's CSP, not in the app's webviews:
  - `keyboard.js`: five of the six sections reached by `g` and a letter (not `g i`, the idea), the focus on its heading; the help a modal dialog, the focus inside it, and back where it was on Esc; the first nine Tab stops, the skip link and the sidebar, in order and each with a visible ring; settings and a memo's options as radios chosen by the arrow keys; no transition on the sidebar's links under `prefers-reduced-motion`; the moviola's search and filters from the keyboard. Most controls are found by role and name in Chrome's accessibility tree, through `roles.js`. Its negative controls: on the harness's control page, `g s`, `?` and the first Tab stop must find nothing, and the UX prototype's help and quota must fail the words they lacked.
  - `language.js`: the language changed by the arrow keys without a reload, the focus kept on the chosen radio.
  - `access.js`: the moviola only. On a story of 2,700 moments, every moment reached once by keys, as the chosen option of the canvas, a listbox, with its title and place; at most 31 options in the page; groups named at the coarser zoom; the live lines quiet on the stage; and the story as text, absent while closed and the core's document byte for byte once open. Three negative controls: no list, a list cut at 200, the story's text with its spaces collapsed. It reads Chrome's tree with its own function, not `roles.js`.
  - `contrast.js`, in Node: the WCAG ratio of the colour tokens, 4.5:1 for text and 3:1 for marks, for every pair the design uses, in its three directions. It reads `src/tokens.css`, not rendered screens.
  - `roles.js` is not a proof: it is the helper `keyboard.js`, `language.js` and `settings.js` use to read Chrome's accessibility tree.
- **Not done:** nobody has listened to the app with a real screen reader (#726). The guide for that round, `app/ui/screen-readers.md`, covers the moviola only. `prove/uia.mjs`, on WebView2's UI Automation tree, runs by hand and is not among the proofs `npm run prove` runs.

**Verdict: the code holds.** The components are hand-written, and their accessibility rests on the compiler's check and these proofs, within the limits above. A component library, `bits-ui` or another, would be a new decision. React 19 stays the fallback, as section 13 says.

### 4. The tests of D1–D3 (section 7)

**ADR 0001:** "The engine's tests cover all three with an injected clock".

**The code:**

- **D1** is tested at four of the five launch points section 7 lists, in `crates/regia-conformance/tests/`. The step: `a_lock_stolen_between_the_renewal_and_the_launch_launches_nothing` and `with_two_candidates_a_lock_stolen_during_the_first_launch_stops_the_second` (`controller_engine.rs:819`, `:837`), where a manual clock passes the lock's expiry and another holder takes it. The token's wake-up: `a_lock_lost_before_the_wake_up_wakes_nothing` (`:870`), on a fake lock lost from its third renewal. The chronicler: `a_lock_stolen_before_the_launch_starts_no_session` (`controller_chronicler.rs:1519`). The chat: `a_lock_stolen_before_the_chat_opens_no_chat_and_marks_nothing` (`controller_schedule.rs:1591`). In these last two a manual clock sets the hour of the operation, and the lock is lost by a release and a takeover, not by expiry. The resume has the guard in the code (`tick.guard()`, `crates/regia-controller/src/resume/mod.rs:1210` and `:1378`) and no test that loses the lock before it.
- **D2** is the registry `StoreSteps` (`crates/regia-controller/src/engine/native.rs:334`): `load` (`:428`) and `save` (`:515`) read and write through the lock's fence, `Store::as_holder` (`crates/regia-store/src/held.rs:36`). Tests in `controller_resident.rs`, among others there: through a resident, `a_record_the_old_controller_wrote_between_building_and_lock_stays` (`:582`); on `StoreSteps` itself, `a_record_added_after_the_load_survives_the_save` (`:653`), `a_change_to_a_record_another_writer_changed_keeps_the_stored_one` (`:684`) and `the_registry_is_not_read_without_the_lock` (`:726`).
- **D3** is the store's, not the engine's. `regia step start` (`crates/regia-cli/src/state.rs:417`) calls `Store::open_step` (`crates/regia-store/src/step.rs:151`), which in one `BEGIN IMMEDIATE` transaction checks that the lock is the caller's and only then writes the step's cursor. Tests: `a_lock_lost_before_the_step_is_written_leaves_every_cursor_as_it_was` (`crates/regia-store/tests/state.rs:545`), with the store's manual clock; and `d3_on_the_product` (`crates/regia-conformance/tests/step_cross.rs:234`), which runs the binary's `step start` while a trigger of the database hands the lock to another holder, and expects exit 3 with the step's cursor untouched. ADR 0001's note points D3 to `held.rs`; the step's cursor is written in `step.rs`, and `held.rs` is the fence D2 goes through.

**Verdict: the code holds, with one gap.** "The engine's tests cover all three" is replaced by the list above: D1 tested at the step, the wake-up, the chronicler and the chat, and only guarded at the resume; D2 by tests of the registry and the resident; D3 by a test of the store and one of the binary. A test of D1 at the resume is missing.

**Update, 2026-12-24:** that test is written, so the gap is closed. In `controller_resume.rs`, another holder takes the lock after the tick's last read of the registry: `a_lock_stolen_before_a_resume_resumes_nothing_and_counts_no_attempt` for the resume of a session, `a_lock_stolen_before_a_message_sends_nothing_and_writes_no_attempt` for the message that wakes one. Before the message the guard is not the only protection: the attempt is saved before the message is sent, and D2's fence refuses that save.

## Consequences

- ADR 0001 keeps its text and its note. A reader of its sections 7, 13 and 15 reads this ADR for these four fragments.
- A test that loses the lock right before a resume was still to be written, by another task; it is written now (point 4, the update).
- If the repo or its releases became private again, point 1 would be decided again: the latest release would need a token too.
