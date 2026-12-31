## Commands

- `(cd app/ui && npm ci --ignore-scripts && npm run build)`: builds the frontend, which the workspace build embeds, so run it before the first `cargo` command in a fresh clone (proven 2026-12-22).
- `cargo test --workspace --locked`: the whole suite, as CI runs it (proven 2026-12-22).
- `cargo fmt --all -- --check`: fails on any Rust file that is not in rustfmt's default style; `cargo fmt --all` fixes it (proven 2026-12-22).
- `cargo build -p regia-cli`: rebuilds the `regia` binary, which embeds the facade table; `cargo test -p regia-conformance` runs the binary already in `target/` and does not rebuild it, so after a change to the table or to the CLI's arguments run this first, or those tests pass on the old binary (proven 2026-12-23). In a fresh worktree run it before any `regia-conformance` test or tool: without the binary, `exec` and `record` fail with "regia.exe not found" (proven 2026-12-24).
- `cargo build -p regia-agents --examples --locked`: builds `fake_agent`, which `cargo test -p regia-agents --test orca` run alone does not build and cannot find, so run this before it (proven 2026-12-24).
- `cargo test -p regia-agents --test orca`: fails if a source outside `regia-agents` names the host app, comments included, in a file under a `src` folder; run it before CI after writing one (#445, #846; proven 2026-12-25).
- `cargo test -p regia-conformance --test guards`: fails if a source under `crates/` or `app/`, comments and unit tests included, holds a guarded Italian word (`no_italian_identifiers_in_the_sources`, which exempts `crates/regia-conformance/tests`) or the product's name as a quoted string outside `regia-identity` (`only_the_identity_crate_spells_the_name_in_a_string`, which exempts no test folder); take v1 values from a format or data file and invent the others (proven 2026-12-24).
- `REGIA_HOME=<absolute path> cargo test -p regia-conformance --test init -- --ignored`: the cross tests against the prototype, which CI does not run; `REGIA_HOME` names a copy of the prototype, a `git archive` of its `tools`, `policies`, `config`, `skills` and `templates`. The same copy runs `--test project_writes -- --ignored`, and `first_launch`'s `a_launched_session_reaches_the_fake_tracker_on_both_engines` by name, since `--ignored` alone there also starts a real agent (proven 2026-12-24).
- `cargo build -p regia-conformance --bins`, then `cargo run -p regia-conformance --bin record -- --dossier <clone> --family <name>`: re-records a family's fixtures; without the fakes built it fails on `fake-gh`, and `<clone>` is a clone of the prototype with its git history at the wanted commit: a copy without `.git` inside this repo silently writes this repo's commit in `RECORDED.json` (proven 2026-12-24).

## Decisions and invariants

- The Rust style is rustfmt's default and `rustfmt.toml` sets no option; do not add one without reformatting what it touches in the same commit (#649, decision A of 2026-11-26).
- A test places an executable it will start with `place_fake`, never `fs::copy`: on Linux it is a hard link to the build's file, and a fresh copy can fail with "Text file busy". To change a placed fake, remove it and write a new file: writing into it rewrites the build's file for every later test (#610, #827).
- The machine's time zone comes from `regia_core::time::Zone`, never from `jiff`, whose own lookup on Windows says UTC, in silence, for a zone name it does not know. `clippy.toml` refuses `jiff`'s calls, and CI fails on them: `cargo clippy --workspace --all-targets --locked -- -D clippy::disallowed-methods` (#669).
- A text from a tracker, a state file or a transcript is read as a date or an instant by `regia_core::time`, never by `jiff`'s own `parse` or `strptime`, which accept and refuse other texts; a test may use those on a literal. No check enforces this one (#669).
- An app started by hand for a trial gets `REGIA_CONFIG_DIR`, `REGIA_RUNTIME`, `REGIA_HOME` and, on Windows, `WEBVIEW2_USER_DATA_FOLDER` together, each naming a folder of the trial: with one left out, the app reads or writes the machine's own there (#820, #1000).
- Test texts are invented from their subject up: a translated tracker text passes the confidentiality script (#969).

## Definition of done

- `cargo fmt --all -- --check` passes, and CI's `format` job runs it on every push to main (#649).
- `cargo test --workspace --locked` passes.
