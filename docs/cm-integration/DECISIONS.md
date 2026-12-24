# CM Integration Decision Register

**Overall status:** DEC-013 is approved. The others are proposals awaiting approval  
**Last reviewed:** 2026-12-24

This document is the source of truth for decisions about the integration. A proposal is not an approved decision.

## Status values

- **Proposed:** awaiting evaluation.
- **Approved:** accepted by the responsible owner.
- **Rejected:** will not be pursued.
- **Deferred:** will be reconsidered later.
- **Superseded:** replaced by a later decision.

## DEC-001. Hybrid Rust/CM architecture

**Status:** Proposed

Keep Rust and CM in the same product, choosing the language per component. Do not set a target percentage of CM code.

## DEC-002. Rust during the experimental phase

**Status:** Proposed

Keep Rust as Coiman's foundation while CM integration is evaluated. Do not change the stable build before approval.

## DEC-003. Isolated components

**Status:** Proposed

Introduce CM through independent experiments. First candidate: the search and replace engine in `crates/coiman-core/src/editor/find.rs`.

## DEC-004. Separate CM process

**Status:** Proposed

First evaluate a separate CM process. Do not assume this is the final architecture before measuring its cost and verifying CM capabilities.

## DEC-005. JSON as the initial protocol

**Status:** Proposed

Evaluate JSON for requests and responses. Document the protocol version, fields and errors before stabilising the interface.

## DEC-006. Preserve Rust implementations

**Status:** Proposed

Keep the Rust implementation during the comparison phase and until replacement is explicitly approved.

## DEC-007. Contributions without CM knowledge

**Status:** Proposed

Do not require CM knowledge for Rust tasks. Document interfaces so contributors can maintain them without knowing language internals.

## DEC-008. Pin CM versions

**Status:** Proposed

Pin the compiler and runtime versions used by each experiment. Stable releases must use a validated and reproducible version.

## DEC-009. Benchmarks

**Status:** Proposed

Require comparable measurements when a migration may affect performance, start-up, memory, artifact size or compilation.

## DEC-010. Rollback

**Status:** Proposed

Every integrated component must have a tested disable or rollback procedure.

## DEC-011. Component-by-component expansion

**Status:** Proposed

Do not start new migrations before evaluating the previous pilot.

## DEC-012. Approval authority

**Status:** Proposed

The Coiman owner approves product changes and migrations. The CM owner is consulted when a decision affects the compiler, runtime, standard library or language. Technical validation must include the test owners.

## DEC-013. Pilot in two stages

- Status: Approved
- Date: 2026-12-24
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
This plan proposed the search and replace engine as the first pilot. The readiness assessment of CM proposed the text
buffer, undo tree and Vim mode.

### Decision
Do both, in this order (Option C of `docs/coiman-integration/SCOPE.md` in the CM repository):
1. A small search component, to test how Rust and CM talk to each other.
2. The text buffer and undo, to test whether CM is fit for the core of the editor.

### Alternatives considered
Search only, and then decide (Option A). Buffer and undo first (Option B).

### Rationale
It keeps the risk of the protocol apart from the question of whether the language is good enough.

### Consequences
- The search component stays small and never becomes a dependency of a release.
- The second stage starts only after the first has been evaluated (DEC-011).
- It approves no other decision here: process, protocol, pinning and the rest are still proposals.

### References
[EXECUTION_PLAN.md](EXECUTION_PLAN.md), [BASELINE.md](BASELINE.md)

## Template for new decisions

```markdown
## DEC-XXX. Title

- Status: Proposed
- Date:
- Owner:
- Reviewers:

### Context
### Decision
### Alternatives considered
### Rationale
### Consequences
### References
```

## Change history

| Date | Change |
|---|---|
| 2026-12-23 | Created DEC-001 through DEC-012 as proposals |
| 2026-12-24 | Added DEC-013, approved: the pilot has two stages |
