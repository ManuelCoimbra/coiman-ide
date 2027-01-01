# CM Integration in Coiman IDE

This directory contains the strategy, decisions, contracts and validation criteria for the experimental integration of the CM language into Coiman IDE.

The integration is incremental. Rust remains the foundation of Coiman until each CM experiment demonstrates functional equivalence, compatibility, acceptable performance and maintainability.

## Documents

| Document | Contents |
|---|---|
| [STRATEGY.md](STRATEGY.md) | Goals, principles and scope |
| [EXECUTION_PLAN.md](EXECUTION_PLAN.md) | Phases, deliverables and exit criteria |
| [DECISIONS.md](DECISIONS.md) | Decision register and approval status |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Boundaries between Rust and CM components |
| [INTEGRATION_PROTOCOL.md](INTEGRATION_PROTOCOL.md) | Proposed communication protocol and contracts |
| [TESTING_STRATEGY.md](TESTING_STRATEGY.md) | Testing, equivalence and continuous integration |
| [BASELINE.md](BASELINE.md) | What Coiman costs without CM, measured on Linux |
| [CANDIDATES.md](CANDIDATES.md) | Components that could follow, with their sizes |
| [CM_APP_PLAN.md](CM_APP_PLAN.md) | The plan for a program in CM with an engine in Rust |
| [COMPARISON.md](COMPARISON.md) | The search in Rust and in CM, compared |

## Current status

- The baseline (Phase 0) is measured on Linux. The pilot has two stages, approved as DEC-013. DEC-001 to DEC-012 are still proposals.
- The first stage works on Linux: [experiments/cm-find](../../experiments/cm-find/README.md). It was compared with Rust in [COMPARISON.md](COMPARISON.md), and DEC-014 says what follows from it: `find.rs` stays, and the second stage starts.
- The second stage works on Linux: [experiments/cm-buffer](../../experiments/cm-buffer/README.md). DEC-015 says what follows from it: Coiman keeps its buffer in Rust, and CM gets functions that Rust can call. CM has them since 0.19.13, and the buffer was called from Rust and measured.
- Vim mode is written in CM too, as a trial that Coiman does not use (DEC-016): [its results](../../experiments/cm-buffer/README.md#vim-mode).
- Emmet is written in CM and called from Rust, first as a trial (DEC-017): [experiments/cm-emmet](../../experiments/cm-emmet/README.md). It is the
  first component that Coiman uses (DEC-022): [crates/coiman-cm](../../crates/coiman-cm/README.md).
- The table of CSV files was a trial (DEC-018), [experiments/cm-table](../../experiments/cm-table/README.md), and is the third component that Coiman uses (DEC-024).
- Stack traces are the fourth (DEC-025), after a trial together with the output of `dbg!` (DEC-019), [experiments/cm-launch](../../experiments/cm-launch/README.md).
- The other half of that trial, the output of `dbg!`, is the eighth (DEC-029).
- The project tree was a trial too (DEC-021), [experiments/cm-tree](../../experiments/cm-tree/README.md), and is the sixth component that Coiman uses (DEC-027). So were the simple colors,
  [experiments/cm-colors](../../experiments/cm-colors/README.md), which are the seventh (DEC-028).
- The help for HTML was a trial too (DEC-021), [experiments/cm-html](../../experiments/cm-html/README.md), and is the fifth component that Coiman uses (DEC-026).
- The largest so far is CSS, first as a trial (DEC-020), [experiments/cm-css](../../experiments/cm-css/README.md). It is the second component that Coiman
  uses (DEC-023), after it was made faster.
- The other way round, a program in CM that calls Rust, has [a plan](CM_APP_PLAN.md) and a first trial (DEC-030), [experiments/cm-app](../../experiments/cm-app/README.md). Coiman does not change because of it.
- The current Coiman architecture remains based on a Cargo workspace.
- Logic that does not depend on the graphical interface belongs in `crates/coiman-core`.
- The Rust search and replace engine is located at `crates/coiman-core/src/editor/find.rs`.
- Everything in `experiments/` is isolated from Coiman. Only `crates/coiman-cm` is part of it, and `coiman-core` can be built without that.

## Reading rules

The documents distinguish proposals from approved decisions. A proposal becomes a project rule only after approval and registration in [DECISIONS.md](DECISIONS.md).

Do not treat protocol examples as an existing implementation. Do not add another component to the normal Coiman build before a technical decision and reproducible tests are in place.

## Where it stands

The baseline is collected, and `experiments/cm-find/` has the communication (Phase 1) and the search (Phase 2). The comparison (Phase 3) is done. The first stage is decided (Phase 4), as DEC-014. The second stage, the text buffer and undo, is written and measured, in CM alone and called from Rust (DEC-015). Both stages were tried on Linux x64 only. Eight further components followed (Phase 5): Vim mode in CM alone (DEC-016), and Emmet (DEC-017), CSV tables (DEC-018), stack traces (DEC-019), CSS (DEC-020), and simple colors, HTML help and the project tree (DEC-021), called from Rust. Coiman uses all but Vim mode: Emmet (Phase 6, DEC-022), CSS (DEC-023), CSV tables (DEC-024), stack traces (DEC-025), HTML help (DEC-026), the project tree (DEC-027), simple syntax colors (DEC-028) and the output of `dbg!` (DEC-029). Nothing more is chosen: each needs a decision of its own, and [CANDIDATES.md](CANDIDATES.md) lists what there is. Keep the existing Rust implementation of each.
