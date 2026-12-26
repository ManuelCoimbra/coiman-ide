# What could be ported to CM next

A list to choose from, not a plan. Nothing here is decided: each component needs a record of its own first ([Phase 5](EXECUTION_PLAN.md#phase-5-additional-components)).
Counted on 2026-12-25, in lines without tests.

## How much of the core could move

`coiman-core` has 56,100 lines without its tests:

| Its files use | Lines | Share |
|---|---|---|
| no other library | 15,500 | 28 % |
| only what CM's own library has too: JSON, TOML, regular expressions, and the text buffer that the pilot wrote | 12,700 | 23 % |
| something else: syntax trees, the terminal, WebAssembly, Git, spelling, formatters | 27,900 | 50 % |

So about half could be written in CM without waiting for anything. The other half needs those libraries in CM, or C libraries that CM calls.
The interface, `coiman-ide`, is not part of this. It is built on `egui`, and would be a new program on `std.gui`.

## What makes a good next one

- Text goes in, and a small answer comes out. Vim mode asks its buffer for something at every step, so it cannot be used by Coiman while the
  buffer is in Rust. A component that gets its text once can.
- It has tests, so that a difference shows.
- It does not touch files, processes or the network, so that Windows, macOS and Android need no code of their own.

## The list

| | Component | Lines | Tests | Why, or why not yet |
|---|---|---|---|---|
| 1 | Emmet, `editor/emmet.rs` | 776 | 10 | Done as a trial (DEC-017): [cm-emmet](../../experiments/cm-emmet/README.md). One function: an abbreviation in, a snippet out. The best first one that Coiman could really use |
| 2 | Tables, `data/table.rs` | 303 | 13 | Done as a trial (DEC-018): [cm-table](../../experiments/cm-table/README.md). CSV of any size: a good test of speed with large files |
| 3 | Stack traces, `launch/stacktrace.rs` | 430 | 13 | Done as a trial (DEC-019), without finding the files: [cm-launch](../../experiments/cm-launch/README.md). Uses regular expressions, and tests those of CM with real texts |
| 4 | Debug output, `launch/dbgout.rs` | 403 | 11 | Done in the same trial. Lines in, entries out |
| 5 | CSS colors, fonts and selectors, `language/css.rs` | 1,239 | 15 | Done as a trial (DEC-020): [cm-css](../../experiments/cm-css/README.md). The largest that needs nothing, and the first with much calculating |
| 6 | Simple syntax colors, `language/light_syntax.rs` and `component_syntax.rs` | 1,025 | 14 | Done as a trial (DEC-021): [cm-colors](../../experiments/cm-colors/README.md). Runs while typing, so the time for each call counts. `component_syntax.rs` is one long text for another library, so it stays |
| 7 | HTML help, `language/html_attributes.rs`, `html_complete.rs` and `editor/auto_tags.rs` | 1,086 | 11 | Done as a trial (DEC-021): [cm-html](../../experiments/cm-html/README.md). Mostly tables of names |
| 8 | The project tree's rules, `project/project_tree.rs` | 619 | 18 | Done as a trial (DEC-021): [cm-tree](../../experiments/cm-tree/README.md). Names in, kinds and labels out. Called for every file, often |
| 9 | Compile databases, `build/compile_db.rs` | 771 | 14 | JSON, but it reads files: needs tests on Windows |
| 10 | Settings, `settings.rs` | 1,075 | 16 | TOML and files, and everything depends on it: late |

Not worth it as a next step: `editor/commands.rs` (a list of names, which the whole interface uses), and all that is built on syntax trees or `wasmtime`.
