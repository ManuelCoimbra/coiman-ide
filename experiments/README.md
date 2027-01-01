# CM Experiments in Coiman

This directory contains CM proof-of-concept projects related to Coiman IDE.

## Rules

- Code in this directory is experimental.
- It is not built by the main workspace by default.
- It is not used in stable releases.
- Each experiment has its own instructions.
- Each experiment identifies the required CM version.
- Each experiment includes tests and known limitations.
- Do not replace Rust code without approval recorded in `docs/cm-integration/DECISIONS.md`.

## The experiments

| Folder | What it is |
|---|---|
| [`baseline/`](baseline/README.md) | Measures Coiman without CM |
| [`cm-find/`](cm-find/README.md) | The first stage of the pilot (DEC-013): the search of `crates/coiman-core/src/editor/find.rs`, in a process of its own |
| [`cm-buffer/`](cm-buffer/README.md) | The second stage: the text buffer and undo, called from Rust; and Vim mode, in CM alone |
| [`cm-emmet/`](cm-emmet/README.md) | Emmet, called from Rust (DEC-017). Coiman uses it now, from `crates/coiman-cm` (DEC-022) |
| [`cm-table/`](cm-table/README.md) | The table of CSV files, called from Rust (DEC-018). Coiman uses it now, from `crates/coiman-cm` (DEC-024) |
| [`cm-launch/`](cm-launch/README.md) | Stack traces and the output of `dbg!`, called from Rust (DEC-019). Coiman uses both now, from `crates/coiman-cm` (DEC-025, DEC-029) |
| [`cm-css/`](cm-css/README.md) | The colors, fonts and selectors of CSS, called from Rust (DEC-020). Coiman uses it now, from `crates/coiman-cm` (DEC-023) |
| [`cm-colors/`](cm-colors/README.md) | Colors for languages without a grammar, called from Rust (DEC-021). Coiman uses it now, from `crates/coiman-cm` (DEC-028) |
| [`cm-html/`](cm-html/README.md) | Tags typed for you and suggestions in HTML and Vue, called from Rust (DEC-021). Coiman uses it now, from `crates/coiman-cm` (DEC-026) |
| [`cm-tree/`](cm-tree/README.md) | What the folders and files of a project are, called from Rust (DEC-021). Coiman uses it now, from `crates/coiman-cm` (DEC-027) |
| [`cm-app/`](cm-app/README.md) | The other way round: an editor in CM that calls Coiman's core in Rust (DEC-030) |
| [`cm-extensions/`](cm-extensions/README.md) | No stage of the pilot: runs Coiman's extensions from CM, through the C interface of wasmtime |

Both stages are done. DEC-014 and DEC-015 say what follows from them, DEC-016 is about Vim mode, DEC-017 about Emmet, DEC-018 about CSV tables, DEC-019 about stack traces, DEC-020 about CSS, and DEC-021 about colors, HTML and the project tree.

## Recommended structure

```text
experiments/
  README.md
  cm-find/
    README.md
    cm-version    the version of CM that it needs
    src/          the CM code
    rust/         the Rust side, its tests and measurements
    test.sh
    compare.sh
```

Create experiment files only after the CM version, execution mechanism and build commands have been confirmed.

## Related documentation

See:
- `docs/cm-integration/STRATEGY.md`
- `docs/cm-integration/EXECUTION_PLAN.md`
- `docs/cm-integration/ARCHITECTURE.md`
- `docs/cm-integration/INTEGRATION_PROTOCOL.md`
- `docs/cm-integration/TESTING_STRATEGY.md`
