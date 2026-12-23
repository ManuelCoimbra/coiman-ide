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

## Current status

- CM integration is in the planning stage.
- The current Coiman architecture remains based on a Cargo workspace.
- Logic that does not depend on the graphical interface belongs in `crates/coiman-core`.
- The Rust search and replace engine is located at `crates/coiman-core/src/editor/find.rs`.
- The proposed CM pilot is an isolated experiment. It is not yet a Coiman dependency.

## Reading rules

The documents distinguish proposals from approved decisions. A proposal becomes a project rule only after approval and registration in [DECISIONS.md](DECISIONS.md).

Do not treat protocol examples as an existing implementation. Do not add CM to the normal Coiman build before a technical decision and reproducible tests are in place.

## First step

Collect a Coiman baseline and prepare the `experiments/cm-find/` experiment. Keep the existing Rust implementation unchanged during the comparison.
