# CM Integration Strategy for Coiman IDE

**Status:** Proposal for review  
**Scope:** Experimental integration of CM into Coiman IDE

## 1. Context

Coiman is organised as a Cargo workspace. Logic that can run without a window is located in `coiman-core`; the graphical application is located in `coiman-ide`. Extensions are developed separately and use WebAssembly.

CM is an independent language with its own compiler and tools. Its use in Coiman must be validated through real, isolated components.

## 2. Goals

- Test CM in a project of meaningful size.
- Identify limitations in the compiler, runtime and standard library.
- Measure compilation, execution, memory and distribution costs.
- Preserve Coiman's stability and architecture.
- Allow contributors to continue working in Rust.
- Keep both repositories and their release cycles independent.

## 3. Initial exclusions

The first phase does not aim to rewrite the IDE, replace Rust, migrate the egui interface, change the extension system or introduce a CM dependency into a stable release.

DEC-030 adds a second way beside this one: a new program in CM that uses `coiman-core` as a library. It has [a plan of its own](CM_APP_PLAN.md), and Coiman stays as it is meanwhile.

## 4. Principles

1. **Incremental integration.** Evaluate each component independently.
2. **Preserve Rust.** Keep the original implementation available during the experiment.
3. **Isolation.** Experimental code must not change the normal build.
4. **Explicit contracts.** The language boundary must define inputs, outputs and errors.
5. **Measurement.** Performance decisions must use reproducible benchmarks.
6. **Compatibility.** A migration must not remove support for existing platforms without approval.
7. **Community.** CM knowledge must not be required for contributions to Rust areas.
8. **Reversibility.** Every promoted component must have a rollback plan.

## 5. Proposed first pilot

The initial candidate is the search and replace engine in `crates/coiman-core/src/editor/find.rs`.

The current Rust implementation provides literal and regular expression search, case sensitivity and whole-word options, character-based offsets, a search result limit and replacements with capture groups.

The CM experiment must reproduce the behaviour documented by the existing tests. Before declaring equivalence, review Unicode, CRLF, limits, invalid patterns, empty matches and replacement cases.

## 6. Proposed integration model

The first experiment should evaluate a separate CM process using structured messages. JSON is an initial hypothesis, not a final decision.

The architecture should avoid making Coiman depend on CM runtime internals.

## 7. Criteria to continue

The experiment may proceed only when:
- Functional results match the reference tests.
- Error behaviour is defined.
- Communication is reproducible.
- Start-up and serialization costs are measured.
- Compilation is compatible with target platforms.
- A maintainer is assigned.

## 8. Criteria to stop or roll back

Suspend the experiment if CM cannot support essential requirements, integration introduces disproportionate risks, compatibility is insufficient or no maintenance capacity is available.

## 9. Related documents

- The plan is in [EXECUTION_PLAN.md](EXECUTION_PLAN.md).
- The plan for a program in CM is in [CM_APP_PLAN.md](CM_APP_PLAN.md).
- Decisions are in [DECISIONS.md](DECISIONS.md).
- Architecture is in [ARCHITECTURE.md](ARCHITECTURE.md).
- The protocol is in [INTEGRATION_PROTOCOL.md](INTEGRATION_PROTOCOL.md).
- Validation is in [TESTING_STRATEGY.md](TESTING_STRATEGY.md).
