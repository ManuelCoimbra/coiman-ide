# CM Integration Testing Strategy

**Status:** Proposal

## 1. Goal

Verify that a CM component reproduces the expected behaviour, communicates correctly with Rust and does not introduce regressions in Coiman.

## 2. Reference tests

The implementation in `crates/coiman-core/src/editor/find.rs` is the initial reference for the pilot.

Existing tests cover:
- Literal and regex search.
- Case sensitivity.
- Whole-word matching.
- Character offsets with Unicode text.
- Invalid patterns.
- Search result limits.
- Literal replacement.
- Capture groups.
- CRLF line endings.

Before implementing CM, review the tests and identify behaviours that are not yet covered.

## 3. Additional cases

Add tests for:
- Empty text and empty query.
- Zero and high limits.
- Multibyte characters before, inside and after a match.
- Unicode combinations and word boundaries.
- Adjacent matches.
- Empty regex matches.
- Missing or optional capture groups.
- Replacements containing special characters.
- CRLF, LF and text without a final newline.
- Truncated or malformed JSON messages.
- Timeouts and unexpected process termination.

## 4. Test categories

### Unit tests
Test each CM operation without an external process.

### Contract tests
Confirm that Rust and CM interpret the same requests and responses.

### Integration tests
Start the CM process and execute real requests.

### Regression tests
Compare results with the Rust implementation.

### Platform tests
Validate compilation and execution on declared supported systems.

### Performance tests
Measure start-up, latency, throughput, memory and serialization overhead.

## 5. Acceptance criteria

A pilot does not pass merely because it compiles. It must:
1. Pass all mandatory cases.
2. Have documented differences.
3. Handle errors predictably.
4. Validate inputs and responses.
5. Be reproducible.
6. Include performance results.
7. Include instructions for running the tests.

## 6. Continuous integration

The first phase must keep CM tests outside the mandatory workflows of the main build. A dedicated workflow may be added after the proof of concept.

Promotion to the mandatory build requires:
- A pinned CM toolchain.
- Reproducible installation.
- Deterministic tests.
- Confirmed support on required platforms.
- Acceptable CI execution time.

## 7. Results report

Each benchmark run must record:
- Coiman commit.
- CM commit or version.
- Operating system and architecture.
- Toolchain versions.
- Commands executed.
- Number of repetitions.
- Results and variance.
- Known limitations.

## 8. Failure policy

A test failure must not be ignored to allow a migration. Classify it as a bug, specification difference, language limitation or environment issue. Record the decision and rerun the tests after the fix.
