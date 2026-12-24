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

## Proposed initial experiment

[`cm-find/`](cm-find/README.md) is the first experiment, the first stage of the pilot (DEC-013). [`baseline/`](baseline/README.md) measures Coiman without CM. [`cm-buffer/`](cm-buffer/README.md) is the second stage: the text buffer and undo.

The goal is to compare a CM implementation with `crates/coiman-core/src/editor/find.rs`.

## Recommended structure

```text
experiments/
  README.md
  cm-find/
    README.md
    src/
    tests/
    benchmarks/
    results/
```

Create experiment files only after the CM version, execution mechanism and build commands have been confirmed.

## Related documentation

See:
- `docs/cm-integration/STRATEGY.md`
- `docs/cm-integration/EXECUTION_PLAN.md`
- `docs/cm-integration/ARCHITECTURE.md`
- `docs/cm-integration/INTEGRATION_PROTOCOL.md`
- `docs/cm-integration/TESTING_STRATEGY.md`
