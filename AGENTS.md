## Commands

- `(cd app/ui && npm ci --ignore-scripts && npm run build)`: builds the frontend, which the workspace build embeds, so run it before the first `cargo` command in a fresh clone (proven 2026-12-22).
- `cargo test --workspace --locked`: the whole suite, as CI runs it (proven 2026-12-22).
- `cargo fmt --all -- --check`: fails on any Rust file that is not in rustfmt's default style; `cargo fmt --all` fixes it (proven 2026-12-22).
- `cargo build -p regia-cli`: rebuilds the `regia` binary, which embeds the facade table; `cargo test -p regia-conformance` runs the binary already in `target/` and does not rebuild it, so after a change to the table or to the CLI's arguments run this first, or those tests pass on the old binary (proven 2026-12-23).
- `cargo build -p regia-agents --examples --locked`: builds `fake_agent`, which `cargo test -p regia-agents --test orca` run alone does not build and cannot find, so run this before it (proven 2026-12-24).

## Decisions and invariants

- The Rust style is rustfmt's default and `rustfmt.toml` sets no option; do not add one without reformatting what it touches in the same commit (#649, decision A of 2026-11-26).

## Definition of done

- `cargo fmt --all -- --check` passes, and CI's `format` job runs it on every push to main (#649).
- `cargo test --workspace --locked` passes.
