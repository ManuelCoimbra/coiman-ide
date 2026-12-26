# Contributing

Thanks for helping. A few rules keep the editor fast, private and easy to change.

Not writing code? [docs/HELP-WANTED.md](docs/HELP-WANTED.md) lists what needs trying on hardware,
systems and programs the project doesn't have.

Found a bug? Open an [issue](https://github.com/ManuelCoimbra/coiman-ide/issues/new/choose): the
form asks for what helps. Questions and ideas to talk over go to
[Discussions](https://github.com/ManuelCoimbra/coiman-ide/discussions). How bugs are ordered and
when a change counts as done: [docs/STABILITY.md](docs/STABILITY.md).

## Setup

Rust stable (edition 2024). On Windows the GNU toolchain (`stable-x86_64-pc-windows-gnu`) is
what the project is built and tested with; MinGW's `windres` puts the icon into the program.

```
cargo run --release -- [folder-or-file]
```

The page preview (Live Preview of HTML) is a program of its own, built with
`cargo build --release -p coiman-preview`; it goes beside `coiman-ide`.

## Before a pull request

```
powershell -File scripts/check.ps1
```

It runs, and CI runs the same:

- no networking crates in the dependency tree (see [PRIVACY.md](PRIVACY.md)),
- `cargo fmt --all -- --check`,
- `cargo lint` (clippy, warnings are errors),
- `cargo test --workspace`.

## Disk space

Cargo never deletes old builds, so `target/` grows by gigabytes as you work. Now and then:

```
powershell -File scripts/tidy.ps1
```

It removes old copies of this workspace's crates and the incremental caches, keeping
dependencies built, so the next build only recompiles our crates. `-All` removes everything
(`cargo clean`). Either way `target/release/coiman-ide.exe` is kept.

Two things keep it smaller from the start:

- Test the whole workspace (`cargo test --workspace`), with a name to run only some tests. With
  `-p coiman-core` alone, some libraries are built with fewer features, and then everything that uses
  them is built a second time, beside the first.
- The tests in `crates/coiman-core/tests/` are one program. Each file for itself would be another
  100 MB with a copy of the core in it.

## Where code goes

- Anything that works without a window goes in `crates/coiman-core`, with unit tests. The app
  crate only draws and wires. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) lists the areas.
- A new feature in the app is a file under `crates/coiman-ide/src/app/<area>/` adding methods to
  `CodeApp`, declared in that area's `mod.rs` and in the `use` list in `app/mod.rs`.
- Emmet, `language/css.rs`, `data/table.rs`, `launch/stacktrace.rs`, `launch/dbgout.rs`, `editor/auto_tags.rs`, `language/html_complete.rs`, the names in
  `language/html_attributes.rs`, `language/light_syntax.rs`, `project/project_tree.rs` and `is_test_file` in `appearance/file_icons.rs` are written twice, in Rust and in CM, and a change goes into both:
  [crates/coiman-cm/README.md](crates/coiman-cm/README.md) says how. Building Coiman needs no CM.
- Anything beyond editing is an extension: a WebAssembly plugin in
  `plugins/extensions/<name>/`, in a pack (`crates/coiman-core/src/packs.rs`). If the plugin
  API can't do what it needs yet, grow the API (`crates/coiman-core/wit/plugin.wit`) rather
  than building the feature into the program.
- Plugins are rebuilt with `scripts/build-plugins.ps1`, and their `plugin.wasm` is committed.
  An extension's own tests run in its folder
  (`cargo test --lib`, with `CARGO_TARGET_DIR=../../../target/plugins`); its tests in the real
  plugin host are in `crates/coiman-core/tests/`: a new file is listed in `main.rs` there, and each
  test starts with `alone!();`, which gives it a process of its own.
- A feature that connects anywhere does it through a program on the computer and only when the
  user asks, saying first what it contacts (see [PRIVACY.md](PRIVACY.md)).

## Style

- `rustfmt.toml` sets the format.
- Comments and docs in plain English: short sentences, saying what and why.
- No telemetry and no network access from the app itself. Downloads (language servers,
  debuggers) only ever happen after asking, through tools the user already has.
- Never commit secrets, personal credentials or local configuration.

## Commits

One change per commit, with a subject saying what it does in the imperative ("Add ...", "Fix ...").
Add what you changed to [CHANGELOG.md](CHANGELOG.md) under Unreleased.
