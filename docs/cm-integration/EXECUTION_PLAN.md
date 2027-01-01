# CM Integration Execution Plan

**Status:** Proposal. Phases 0 to 4 are done for both stages of the pilot, on Linux x64: [BASELINE.md](BASELINE.md), [COMPARISON.md](COMPARISON.md), and DEC-013 to DEC-015 in [DECISIONS.md](DECISIONS.md)  
**Rule:** Do not start a dependent phase before the previous phase meets its exit criteria.

## Phase 0. Coiman baseline

**Goal:** Record current behaviour and costs before introducing CM.

Tasks:
- Record the commit, version, operating system, architecture and toolchain.
- Measure clean and incremental builds.
- Measure workspace tests.
- Record artifact size and memory usage where relevant.
- Identify the existing search and replace tests.

Deliverables:
- Baseline report.
- Exact commands used.
- Recorded environment and results.

Exit criterion: another person can reproduce the measurements.

## Phase 1. Communication proof of concept

**Goal:** Validate the integration mechanism without changing the IDE.

Tasks:
- Select a stable CM version and pin it for the experiment.
- Confirm how to compile and run a CM program.
- Create a minimal request/response process.
- Define errors, encoding and shutdown behaviour.
- Measure start-up and communication costs.

Deliverables:
- Isolated prototype.
- Initial contract.
- Protocol tests.

Exit criterion: a Rust process can send a request and interpret a CM response, including errors.

## Phase 2. cm-find pilot

**Goal:** Reproduce the functionality of `find.rs` without replacing Rust.

Tasks:
- Create `experiments/cm-find/`.
- Implement the required operations in CM.
- Reuse existing test cases as the behavioural specification.
- Add cases for limits and Unicode.
- Record differences and limitations.

Exit criterion: all mandatory cases pass, or every difference is documented and accepted as a known blocker.

## Phase 3. Comparison

**Goal:** Compare Rust and CM under the same conditions.

Metrics:
- Clean and incremental compilation.
- Process start-up.
- Per-request latency.
- Execution time.
- Memory usage.
- Artifact size.
- Maintenance complexity.

Exit criterion: a reproducible report with conclusions and limitations.

## Phase 4. Pilot decision

Possible outcomes:
- Approve further work.
- Fix limitations and repeat the experiment.
- Select another integration mechanism.
- Suspend the experiment.

Do not automatically proceed to other components.

## Phase 5. Additional components

Only after the pilot is approved may new candidates be evaluated. EditorConfig is one possibility, subject to review of the current code and availability of reference tests.

Each new component requires a record covering scope, interfaces, tests, metrics, risks and ownership.

The first one is Vim mode, as a trial that Coiman does not use: DEC-016. The second is Emmet, also as a trial, called from Rust: DEC-017. The third is the table of CSV files, in the same way: DEC-018. The fourth is stack traces and the output of `dbg!`: DEC-019. The fifth is CSS: DEC-020. The last three that only read text are the simple syntax colors, the help for HTML and the rules of the project tree: DEC-021.

## Phase 6. Build integration

This phase starts only after an explicit decision. It includes CI, packaging, platform compatibility, installation documentation and a rollback plan.

It has started with Emmet, on the development branch: [DEC-022](DECISIONS.md#dec-022-coiman-uses-emmet-in-cm). CSS, CSV tables, stack traces, the help for HTML, the project tree, the simple syntax colors and the output of `dbg!` followed: [DEC-023](DECISIONS.md#dec-023-coiman-uses-css-in-cm), [DEC-024](DECISIONS.md#dec-024-coiman-uses-csv-tables-in-cm), [DEC-025](DECISIONS.md#dec-025-coiman-uses-stack-traces-in-cm), [DEC-026](DECISIONS.md#dec-026-coiman-uses-the-help-for-html-in-cm),
[DEC-027](DECISIONS.md#dec-027-coiman-uses-the-rules-of-the-project-tree-in-cm),
[DEC-028](DECISIONS.md#dec-028-coiman-uses-the-simple-syntax-colors-in-cm),
[DEC-029](DECISIONS.md#dec-029-coiman-uses-the-output-of-dbg-in-cm). CI and packaging need no change, since the
C code is in the repository and is built like the grammars. It ends for all eight when real Windows and Android devices were tried.

## Phase 7. Review

Review decisions, risks, costs and benefits. Integration may continue, remain limited to selected components or be suspended.

What could follow the components, a program in CM with an engine in Rust, has steps of its own: [CM_APP_PLAN.md](CM_APP_PLAN.md).

## Ownership

Names have not yet been assigned. Each phase must identify:
- Technical owner.
- Reviewer.
- Test owner.
- Person authorised to approve the phase transition.

## Scheduling rule

Set deadlines after collecting the baseline and confirming availability. Do not treat estimates as release commitments.
