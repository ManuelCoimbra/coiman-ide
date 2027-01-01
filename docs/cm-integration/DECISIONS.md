# CM Integration Decision Register

**Overall status:** DEC-001 to DEC-012 are proposals awaiting approval. From DEC-013 on, each says what was approved  
**Last reviewed:** 2027-01-01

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

## DEC-014. Outcome of the first stage

- Status: Approved
- Date: 2026-12-24
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
The first stage of the pilot (DEC-013) works and was compared with Rust in [COMPARISON.md](COMPARISON.md). CM gives the same
results. It is too slow for the find bar, which searches after every key on the thread that draws.

### Decision
1. `find.rs` stays. `experiments/cm-find` stays an experiment, and is not developed further for now.
2. A process with JSON is kept for work that is done now and then, not for work at every key or every frame.
3. The second stage, the text buffer and undo, can start. It is written and measured inside CM first, without a process
   between it and Rust, as an editor asks its buffer many times for each frame.

### Alternatives considered
Make `std.regex` as fast as Rust first: a large change, and the messages would still cost more than the search. Stop here:
then the question of the second stage, whether CM is fit for the core of an editor, stays open.

### Rationale
The stage had to show how Rust and CM talk to each other, and it did.

### Consequences
- If the buffer in CM is good enough, Rust has to call it without a process. CM 0.19 has no functions that C or Rust can
  call by name (specification, section 13), so that would be needed first.
- DEC-004 and DEC-005 (a process, JSON) hold for the experiment only.

### References
[COMPARISON.md](COMPARISON.md), [experiments/cm-find](../../experiments/cm-find/README.md)

## DEC-015. After the buffer in CM

- Status: Approved
- Date: 2026-12-24
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
The text buffer and undo work in CM and give the same results as Coiman's. A key takes about 0.02 ms, and the longest of 5,000
took 0.3 ms, where the target is 4 ms with highlighting. Coiman's own is 2 to 5 times faster, but both are far below what one
can notice. See [experiments/cm-buffer](../../experiments/cm-buffer/README.md).

### Decision
1. The speed of CM is good enough for the buffer of an editor.
2. Coiman keeps its buffer in Rust. Nothing here makes Coiman better for the people who use it.
3. The next step is in CM and not in Coiman: functions that Rust and C can call by name. Then `cm-buffer` is called from Rust
   in the experiment, and that is measured.

### Alternatives considered
Port more first (typing, Vim mode): it would show more of the language, but not the open question, which is the call from Rust.
Stop here: CM then stays a language for programs of its own.

### Rationale
Without such functions no part of Coiman that is asked many times for each frame can be in CM, however fast it is.

### Consequences
- It is a feature of the language, so the request follows the rule in section 6 of `docs/coiman-integration/SCOPE.md` in the CM
  repository, and it has a decision of its own there.
- Measured since: a call from Rust costs about 3 ns, and the buffer called from Rust is about as fast as inside CM, except for typing,
  opening and many edits at once, which take up to twice as long
  ([measurements](../../experiments/cm-buffer/README.md#called-from-rust)).
- Since CM 0.19.14 a panic in CM is an error in Rust and no longer ends the program
  ([what is lost](../../experiments/cm-buffer/README.md#when-cm-panics)).
- Not shown yet: other systems than Linux x64.

### References
[experiments/cm-buffer](../../experiments/cm-buffer/README.md)

## DEC-016. Vim mode in CM, as a trial

- Status: Approved
- Date: 2026-12-25
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
The owner asked how close a port of Coiman to CM is, with faster builds as the reason. The two stages of the pilot are small and close to algorithms.
Vim mode is a larger component with many rules, it has tests that were compared with Vim itself, and it needs nothing from other crates.

### Decision
Vim mode is written in CM as a trial, on top of the buffer in `experiments/cm-buffer`. Coiman keeps `vim.rs`, and nothing of the product changes.

- Scope: all of `crates/coiman-core/src/editor/vim.rs`, and the functions of the buffer that it needs.
- Interfaces: keys go in, and the text, the selection and what the editor must do come out, as in Rust. It is not called from Rust.
- Tests: the same random keys and the same cases in both, compared after every step.
- Metrics: the time for a key, and the time to build after a change.
- Risks: a second Vim mode has to follow changes of the first. It only does so if somebody keeps it up; `cm-version` and the tests tell when it no longer fits.
- Ownership: the owner of Coiman and CM.

### Alternatives considered
EditorConfig, which the plan names: small, and it would say little that the search did not. Port the buffer's typing first: it depends on the
rules for each language.

### Rationale
It answers how much of the code of an editor can move to CM as it is, and what is missing in CM for that.

### Consequences
- All of it could be written in CM 0.24 without a change of the language, and behaves as Coiman's in every step compared
  ([results](../../experiments/cm-buffer/README.md#vim-mode)).
- A key that moves or edits takes 2 to 6 times as long as in Rust, and still less than a hundredth of the target. Searching 100,000 lines takes up to 3 ms, half of what Rust
  needs.
- With the search, the buffer and undo, about 3 % of Coiman's 154,000 lines exist in CM. The rest is not like these parts: it
  uses about 60 crates directly, among them for syntax trees, the terminal, WebAssembly, spelling and the whole interface (`egui`). Those need C libraries that CM can call, or
  code in CM. This trial says nothing about them.
- A decision to use any of it in Coiman is another one, and needs tests on Windows, macOS and Android first.

- Coiman's own Vim mode got better by it: the comparison with Vim itself found mistakes that are fixed in Rust now, and in CM the same way.

### References
[experiments/cm-buffer](../../experiments/cm-buffer/README.md)

## DEC-017. Emmet in CM, as a trial

- Status: Approved
- Date: 2026-12-25
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
Vim mode (DEC-016) cannot be used by Coiman while the buffer is in Rust, because it asks for something at every step. The owner chose the first of the
[candidates](CANDIDATES.md): Emmet gets its text once and gives a small answer.

### Decision
Emmet is written in CM as a trial, in `experiments/cm-emmet`, and called from Rust. Coiman keeps `emmet.rs`, and nothing of the product
depends on CM.

- Scope: all of `crates/coiman-core/src/editor/emmet.rs`.
- Interfaces: one function with the parameters and the result of `expand`. A panic in CM comes back as an error.
- Tests: the same texts for both, compared as a whole.
- Metrics: the time for a call, also in large files, the memory, and the time to build after a change.
- Risks: a second Emmet has to follow changes of the first. `cm-version` and the tests tell when it no longer fits.
- Ownership: the owner of Coiman and CM.

### Alternatives considered
Tables of CSV (`data/table.rs`), the next in the list: a better test of speed, but Coiman reads them piece by piece, so more to connect.

### Rationale
It shows the whole way of a component that Coiman could use: CM code, C, Rust, and one call.

### Consequences
- Both do the same in every case compared, and a call costs 2 to 4 times as long as in Rust: microseconds
  ([results](../../experiments/cm-emmet/README.md)).
- It found that Tab after thousands of brackets ended Coiman. Fixed in Rust, and in CM the same way.
- It found that CM's `find_last` was slow in large texts, and that constant tables make the C code slow to build.
- To use it, Coiman would need a CM compiler for its build, or the C code in its repository, and tests on Windows, macOS and
  Android. That is another decision.

### References
[experiments/cm-emmet](../../experiments/cm-emmet/README.md)

## DEC-018. CSV tables in CM, as a trial

- Status: Approved
- Date: 2026-12-25
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
Emmet (DEC-017) works on short texts through one function. The next of the [candidates](CANDIDATES.md) reads files of any size and is asked for
its cells while a table is on the screen.

### Decision
The table reader is written in CM as a trial, in `experiments/cm-table`, and called from Rust. Coiman keeps `table.rs`, and nothing of the
product depends on CM.

- Scope: `crates/coiman-core/src/data/table.rs`, without the names of delimiters and of file types.
- Interfaces: the functions of Coiman's, with a table that stays in CM and that Rust only has a pointer to.
- Tests: the same files for both, every result compared.
- Metrics: the time with a million rows, the memory, and the time to build.
- Risks: as for DEC-017.
- Ownership: the owner of Coiman and CM.

### Alternatives considered
Stack traces (`launch/stacktrace.rs`): they test CM's regular expressions, but say little about speed.

### Rationale
It shows what CM costs when there is much to do, and how a value of CM lives in a Rust program.

### Consequences
- A million rows are read in 61 ms, against 43 ms in Rust, and sorted in half a second, about twice as long as in Rust
  ([results](../../experiments/cm-table/README.md)). For the 50 rows on the screen both need a hundredth of a millisecond.
- It found that Coiman's filter never matched text with a quote in it, and a mistake with a Greek letter in CM. Both are fixed.
- Text is copied on its way to CM. An interface should give a large text once and not for each question.

### References
[experiments/cm-table](../../experiments/cm-table/README.md)

## DEC-019. Stack traces and `dbg!` in CM, as a trial

- Status: Approved
- Date: 2026-12-25
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
The next two of the [candidates](CANDIDATES.md) are small and belong together. Traces need regular expressions, which no trial had used from Rust.

### Decision
What reads text in `launch/stacktrace.rs`, and all of `launch/dbgout.rs`, is written in CM as a trial, in `experiments/cm-launch`, and called from
Rust. Coiman keeps its own, and nothing of the product depends on CM.

- Scope: repairing traces, finding frames, reading the values of `dbg!`, and taking its calls out. Which file a frame means stays in Rust.
- Interfaces: Coiman's functions.
- Tests: the same texts for both, every result compared.
- Metrics: the time for one trace and for long logs, and the time to build.
- Risks: as for DEC-017.
- Ownership: the owner of Coiman and CM.

### Alternatives considered
CSS (`language/css.rs`): three times as large.

### Rationale
It tests CM's regular expressions with patterns that somebody else needed.

### Consequences
- All 17 patterns work in CM as they are, with the same result for each text tried.
- For one trace CM is faster, because its patterns are ready sooner. For long logs it takes 2 to 6 times as long
  ([results](../../experiments/cm-launch/README.md)).
- It found one way to crash Coiman, and made small closures in CM faster.
- CM's regular expressions cost each optimized build 3 s in the C compiler. A program with several components in CM has them once only if they are one
  library.

### References
[experiments/cm-launch](../../experiments/cm-launch/README.md)

## DEC-020. CSS in CM, as a trial

- Status: Approved
- Date: 2026-12-26
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
CSS is the largest of the [candidates](CANDIDATES.md) that needs nothing else of Coiman, and the first with much calculating: twelve ways to write a
color, some in other color spaces.

### Decision
All of `language/css.rs` is written in CM as a trial, in `experiments/cm-css`, and called from Rust. Coiman keeps its own, and nothing of the product
depends on CM.

- Scope: colors, what is seen against them, contrast, fonts, selectors and how specific they are.
- Interfaces: Coiman's functions.
- Tests: the same texts and colors for both, every result compared, numbers to the last bit.
- Metrics: the time for style sheets, pages and code, and the time to build.
- Risks: as for DEC-017.
- Ownership: the owner of Coiman and CM.

### Alternatives considered
Simple syntax colors: they run for each letter typed, so they are a harder test of speed, and one for later.

### Rationale
It is a whole file of ordinary size, so it shows how CM is to work with better than the small ones do.

### Consequences
- Every number is the same to the last bit on Linux, because both call the same C library.
- Texts are taken apart about as fast as in Rust ([results](../../experiments/cm-css/README.md#speed)).
- CM got the functions of `std.math` that were missing, and its `trim` now knows the spaces of Unicode (CM 0.24.5).
- Coiman finds colors faster: measuring both showed two things that its own code did for nothing.

### References
[experiments/cm-css](../../experiments/cm-css/README.md)

## DEC-021. Simple colors, HTML help and the project tree in CM, as trials

- Status: Approved
- Date: 2026-12-26
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
These are the next three of the [candidates](CANDIDATES.md). The colors run for each letter typed, the rules of the tree for each file, and the help for
HTML is the first that writes for the person.

### Decision
`language/light_syntax.rs`, the help for HTML (`editor/auto_tags.rs`, `language/html_complete.rs` and `html_attributes.rs`) and
`project/project_tree.rs` are written in CM as trials, in `experiments/cm-colors`, `cm-html` and `cm-tree`, and called from Rust. Coiman keeps its own,
and nothing of the product depends on CM.

- Scope: all of these files, except whether a program starts in a file: that needs syntax trees, and stays in Rust.
- Interfaces: Coiman's functions.
- Tests: the same texts and names for both, every result compared.
- Metrics: the time for each call, and the time to build.
- Risks: as for DEC-017.
- Ownership: the owner of Coiman and CM.

### Alternatives considered
Compile databases and settings: both read files, and need tests on Windows first.

### Rationale
They finish the part of the list that only reads text, so that what is left are questions of another kind: files, other libraries, and the build.

### Consequences
- Both sides give the same for every input tried.
- Reading both closely found mistakes in Coiman, which are repaired: the colors of CM files, and tags whose values have a `>`.
- Nothing is left on the list that needs no files. The next step is not another trial, but whether Coiman shall use one of them
  ([Phase 6](EXECUTION_PLAN.md#phase-6-build-integration)).

### References
[experiments/cm-colors](../../experiments/cm-colors/README.md), [experiments/cm-html](../../experiments/cm-html/README.md),
[experiments/cm-tree](../../experiments/cm-tree/README.md)

## DEC-022. Coiman uses Emmet in CM

- Status: Approved for the development branch. `main` follows after a test on a real Windows computer.
- Date: 2026-12-26
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
Seven components of Coiman exist in CM as trials (DEC-017 to DEC-021), with the same results as in Rust. The next question was
[Phase 6](EXECUTION_PLAN.md#phase-6-build-integration): whether Coiman shall use one. Emmet has the smallest interface, one text in and one out,
and a mistake in it could only insert a wrong snippet, which one undo takes back.

### Decision
Coiman expands Emmet abbreviations with the CM code in `crates/coiman-cm`, on all of its platforms.

- Build: the C that CM makes is in the repository (`generated/coiman.c`), and `build.rs` compiles it. Building Coiman needs no CM, only the C
  compiler that the grammars of tree-sitter need already.
- Changes: whoever changes the CM code runs `scripts/build-cm.py` with the CM version of `cm-version`. A test fails if the C is older than the CM code.
- Failure: a panic in CM ends only that call. It is written to the log, and the Rust version does the work.
- Way back: remove `"cm"` from `default` in `crates/coiman-core/Cargo.toml`. Coiman is then built without any CM. The Rust version stays, and tests
  compare the two.
- All components in CM go into this one library, so that they share CM's runtime, some 100 KB. The trials use `coiman-core` without its feature `cm`, since they
  compare with Rust.
- Tests: `crates/coiman-core/tests/emmet_in_cm.rs`, `crates/coiman-cm/tests/generated.rs`, and the panic in `crates/coiman-cm/src/lib.rs`.
- Ownership: the owner of Coiman and CM.

### Alternatives considered
- Running the CM compiler in Coiman's build: everyone who builds Coiman would need it.
- A process of its own (DEC-002): more to pack and to start, for a call of microseconds.
- Without the Rust version: too early, since real use may still find something.

### Rationale
It is the smallest step that puts CM into the real product, and it can be taken back by one word.

### Consequences
- A change to Emmet goes into both versions, until the one in Rust is given up.
- The repository gets one generated file of about 8,800 lines. It is marked as generated for GitHub.
- A panic in CM leaves the memory of that call in use on Windows. Elsewhere it is freed, on Android since CM 0.24.7.
- Two things about CM libraries came up and are repaired in CM 0.24.7: two of them clashed in one program, and that memory on Android.

| Platform | What was tried |
|---|---|
| Linux x64 | All tests, and Coiman's own |
| Windows x64 | The comparison and the panic, built with MinGW and run in Wine. Not yet on a real Windows |
| Android ARM64 | A shorter comparison and the panic, built with the Android NDK and run in an emulated processor. Not yet on a device |
| macOS, both processors | The C code compiles. Not linked or run |

### References
[crates/coiman-cm](../../crates/coiman-cm/README.md), [experiments/cm-emmet](../../experiments/cm-emmet/README.md)

## DEC-023. Coiman uses CSS in CM

- Status: Approved for the development branch. `main` follows after a test on a real Windows computer.
- Date: 2026-12-26
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
After Emmet (DEC-022), CSS is the second component. Emmet runs when Tab is pressed. The colors and font names of a file are looked for after every
change of its text, and in the trial (DEC-020) CM took two to four times as long for them as Rust. So it had to become faster first.

### Decision
Coiman reads CSS with the CM code in `crates/coiman-cm`, in the way that DEC-022 describes: the same library, the same log and the same way back.

- In CM: colors of all kinds of files, colors in the margin, the color at a place and the one it is seen against, writing a color, gamut, contrast
  and `oklch`, selectors and how specific they are, and font names.
- Only in Rust: `srgb8` and `readable_on`, which are asked for each color on each change, where the call would take longer than the work. And reading
  declarations for Baseline (`segments`), which gives a list that only Rust uses.
- Tests: `crates/coiman-core/tests/css_in_cm.rs`, in which both versions get the same texts and numbers.

### Alternatives considered
- Leaving what runs on every key in Rust: then little of it would be in use. It was planned for whatever stayed too slow.
- Making the CM compiler better first: it was the code that asked for too much.

### Rationale
In microseconds, `cargo run --release -p coiman-core --example css_speed` on Linux x64:

| | CM, trial | CM | Rust |
|---|---|---|---|
| Colors of a rule | 7.4 | 5.1 | 3.9 |
| Colors of 9,000 lines of CSS | 7,400 | 4,300 | 3,200 |
| The same with accents | | 5,500 | 3,300 |
| Colors of 4,000 lines of TypeScript | 5,400 | 2,000 | 1,700 |
| Font names of 9,000 lines of CSS | 7,400 | 2,700 | 2,500 |
| The selector in 9,000 lines | 2,100 | 760 | 1,100 |

What made the difference: one byte for each character instead of two numbers of 8 bytes, a table of what each character can start or end, colors by name in
a map, no copy of a text only to look at it, and `-O3`, with which GCC does what Clang does with `-O2`. References are counted for several threads
in a library, so a copy of one costs more there than in a program of CM: the hot loops have none now.

All that runs after a key in a style sheet of 9,000 lines takes 12 ms, and 10 ms in Rust. Both are over the target of 4 ms, which is kept up to about
3,000 lines.

### Consequences
- A change to `language/css.rs` goes into both versions.
- The C code grows from 8,800 to 18,700 lines, and what it adds to the program from 130 to 325 KB.
- Found on the way: Rust counted characters from the start of the file for each `style="…"` and `fontFamily`. That is repaired: 18 ms became 3 ms in a page
  with 1,000 of them, and 30 ms became 2 ms in a script with 4,000.
- ARM's C compilers make one step of `a * b + c`, which gave colors other last digits there. Since CM 0.24.8 the C of CM forbids it.
- On Windows, a sine and a cosine at once have other last digits than each alone, and Rust uses that. The difference is in about the 16th digit, and the
  test allows it there.

| Platform | What was tried |
|---|---|
| Linux x64 | All tests, Coiman's own, and the app with CM as it is and broken on purpose: the same picture |
| Windows x64 | The comparison and a panic, built with MinGW and run in Wine. Not yet on a real Windows |
| Android ARM64 | A shorter comparison and a panic, built with the Android NDK and run in an emulated processor. Not yet on a device |
| macOS, both processors | The C code compiles. Not linked or run |

## DEC-024. Coiman uses CSV tables in CM

- Status: Approved for the development branch. `main` follows after a test on a real Windows computer.
- Date: 2026-12-26
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
The third component after Emmet (DEC-022) and CSS (DEC-023), and the first that Rust keeps hold of: a table stays in CM as long as its file is shown.
The app draws it while another thread filters or sorts it. In the trial (DEC-018) filtering and sorting took up to three times as long as in Rust, so
they had to become faster first.

### Decision
Coiman reads CSV and TSV files with `cm/table.cm` in `crates/coiman-cm`, with the same log and the same way back as DEC-022 describes.

- In CM: the delimiter, the records, their cells and where they are, whether the first row is a header, widths, filter and order, writing a cell,
  and the colors of the columns.
- Only in Rust: the names of delimiters and file types, and the fields of one line, which are asked for each line that is drawn.
- The way back: if a call fails, Rust gets the text back from CM, reads the table itself once, and answers. So a file is not in memory twice for it.
- For the delimiter CM gets only the lines that it looks at. It copies the texts that it is given.
- Tests: `crates/coiman-core/tests/table_in_cm.rs`, in which both versions get the same files, also with four threads at one table.

### Alternatives considered
- Making the table in Rust too for each file, to have it if CM fails: twice the memory for what is not expected.
- Giving Rust the places of all records, with CM only reading: then the filter and the order, which are most of the work, would stay in Rust.

### Rationale
In milliseconds for 1,000,000 rows (25.5 MB), `cargo run --release -p coiman-core --example table_speed` on Linux x64:

| | CM, trial | CM | Rust |
|---|---|---|---|
| Read the file | 61 | 84 | 38 |
| Cells of the 50 rows on the screen | 0.01 | 0.01 | 0.01 |
| Widths of the columns | 0.8 | 0.1 | 0.3 |
| Filter | 113 | 37 | 69 |
| Filter with a quote | 328 | 79 | 71 |
| Sort by numbers | 491 | 186 | 247 |
| Sort by words | 472 | 214 | 233 |
| Colors of the first MB | 10 | 3 | 3 |
| Memory for the table, in MB | | 48 | 43 |

The trial was measured on another day, when Rust took 43 ms to read the file, 42 to filter, 242 and 273 to sort. What made the difference: the filter
looks at bytes, and reads cells only where these cannot tell. Sorting reads one cell of a record instead of all. Widths are counted without making cells.

Reading takes twice as long as in Rust, about 3 ms for each MB. CM copies the text, checks it and copies it again as bytes. It happens away from the
interface, once after each change while the table is shown.

### Consequences
- A change to `data/table.rs` goes into both versions.
- The C code grows from 18,700 to 21,300 lines, and what it adds to the program from 325 to 370 KB.
- Found on the way: Coiman's filter missed a cell with a quote in the middle, such as `a"b"`, which reads `ab`. Repaired in Rust too.

| Platform | What was tried |
|---|---|
| Linux x64 | All tests, Coiman's own, checks of threads and memory by GCC, and the app with CM as it is and broken on purpose |
| Windows x64 | The comparison, threads and a panic, built with MinGW and run in Wine. Not yet on a real Windows |
| Android ARM64 | The same, built with the Android NDK and run in an emulated processor. Not yet on a device |
| macOS | Not tried |

## DEC-025. Coiman uses stack traces in CM

- Status: Approved for the development branch. `main` follows after a test on a real Windows computer.
- Date: 2026-12-26
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
The fourth component, and the first in Coiman that uses the regular expressions of CM. A trace that is pasted is read once, away from the interface. But the
panel of tests looks for a frame in each line of a failure's message each time it is drawn, so one line must not take long. In the trial (DEC-019) CM took
two to six times as long as Rust.

### Decision
Coiman repairs traces and finds their frames with `cm/stacktrace.cm` in `crates/coiman-cm`, with the same log and the same way back as DEC-022 describes.

- In CM: `repair` and `parse_frame`, with the 17 patterns as they are in Rust.
- Only in Rust: which file of the project a frame means (`locate`), as that asks the disk.
- Not part of this: the output of `dbg!`, the other half of the trial. It would be a decision of its own.
- Tests: `crates/coiman-core/tests/stacktrace_in_cm.rs`, in which both versions get the same lines and traces, also in four threads.

### Alternatives considered
- Trying all patterns on each line, as Rust does: too slow, and most lines are no frame.
- Making CM's regular expressions look for fixed parts by themselves: better for all programs in CM, but a larger change to the language's library.

### Rationale
In milliseconds, `cargo run --release -p coiman-core --example stacktrace_speed` on Linux x64:

| | CM, trial | CM | Rust |
|---|---|---|---|
| The first trace, with making the patterns ready | 0.6 | 0.1 | 6.3 |
| Repair a trace of 11 lines | 0.02 | 0.01 | under 0.01 |
| Repair 11,000 lines | 16 to 20 | 6.5 | 2.8 |
| Frames of 11,000 lines, 7 of 11 with one | 33 to 38 | 20 | 9 |
| Frames of 11,000 lines without any | | 3 | 7.5 |

What made the difference: before a pattern is tried, the line is looked at for what the pattern cannot do without, such as `#` at its start or `.go:`.
Lines of 100,000 characters, made to be hard for the patterns, took less than 20 ms each.

### Consequences
- A change to the patterns goes into both versions. A new one in CM also needs its condition: a wrong one passes over frames, which the test
  `starts_of_frames` is for.
- The C code grows from 21,300 to 33,300 lines, and what it adds to the program from 370 to 660 KB. Most of it is CM's regular expressions with their tables of
  characters, which the next component that needs them has for free.

| Platform | What was tried |
|---|---|
| Linux x64 | All tests, Coiman's own, checks of threads and memory by GCC, and the app with CM as it is and broken on purpose: the same picture |
| Windows x64 | The comparison and threads, built with MinGW and run in Wine. Not yet on a real Windows |
| Android ARM64 | The same, built with the Android NDK and run in an emulated processor. Not yet on a device |
| macOS | Not tried |

## DEC-026. Coiman uses the help for HTML in CM

- Status: Approved for the development branch. `main` follows after a test on a real Windows computer.
- Date: 2026-12-26
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
The fifth component. It runs while typing: `>`, `</` and `=` in HTML, XML, JSX and Vue, suggestions of elements, attributes and values, and the partner of the
tag that the cursor is in, for marking it and for renaming both. In the trial (DEC-021) CM took four to seven times as long as Rust for the partner and
for `</`.

### Decision
Coiman uses `cm/html_tags.cm` and `cm/html_complete.cm` in `crates/coiman-cm`, with the same log and the same way back as DEC-022 describes.

- In CM: `matching_tag`, `on_type` and `suggest`.
- Only in Rust: the checks of markup (`markup.rs`), which read elements and attributes from the same table of names. So the names are there twice, and the
  tests compare what each of them gives.
- Before either version reads a text for the partner of a tag, Rust looks whether there is a `<` or `</` before the word at the cursor. If not, the cursor
  is in no name of a tag.
- Tests: `crates/coiman-core/tests/html_in_cm.rs`, in which both versions get the same texts, with the cursor at many places.

### Alternatives considered
- Leaving the partner of a tag in Rust, as it is asked for most often: not needed after the look above.
- Giving CM the characters as Coiman has them, instead of a text: CM would have no text to search in.

### Rationale
In milliseconds, `cargo run --release -p coiman-core --example html_speed` on Linux x64:

| | CM, trial | CM | Rust |
|---|---|---|---|
| The partner of a tag, 12 lines | 0.026 | 0.006 | 0.003 |
| The partner of a tag, 10,000 lines between them | 20 to 24 | 5.5 | 3.7 to 4.1 |
| The partner on the same line, in a file of 10,000 | | 0.8 | 3.5 to 4 |
| The cursor in no tag, in the same file | | under 0.001 | 3.5 to 7 before |
| `</` after 64 KB, the most that is looked at | | 0.8 | 0.15 |
| Suggest attributes | 0.035 | 0.036 | 0.021 |
| Suggest values | 0.006 | 0.007 | 0.002 |

What made the difference: tags are read one by one and only up to the partner, and names are compared where they are instead of in a new text for each.

### Consequences
- A change to `editor/auto_tags.rs`, `language/html_complete.rs` or the names in `language/html_attributes.rs` goes into both versions.
- The C code grows from 33,300 to 39,000 lines, and what it adds to the program from 660 to 760 KB.
- Moving the cursor in long markup is faster than before also without CM, as the text is not read outside of tags.

| Platform | What was tried |
|---|---|
| Linux x64 | All tests, Coiman's own, checks of threads and memory by GCC, and typing in the app with CM as it is and broken on purpose: the same pictures |
| Windows x64 | The comparison, built with MinGW and run in Wine. Not yet on a real Windows |
| Android ARM64 | The same, built with the Android NDK and run in an emulated processor. Not yet on a device |
| macOS | Not tried |

## DEC-027. Coiman uses the rules of the project tree in CM

- Status: Approved for the development branch. `main` follows after a test on a real Windows computer.
- Date: 2026-12-26
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
The sixth component: what a folder is, what a file is by its name and its text, which files go under which, the badge of a project and the texts of new
files. The tree asks for these for what it draws, and reads up to 16 files a frame, 128 KB of each. In the trial (DEC-021) CM took four to six times as
long as Rust for the text of a file.

### Decision
Coiman uses `cm/tree_folders.cm`, `cm/tree_files.cm` and `cm/tree_templates.cm` in `crates/coiman-cm`, with the same log and the same way back as DEC-022
describes.

- In CM: the functions of `project/project_tree.rs`, and `is_test_file` of `appearance/file_icons.rs`.
- Only in Rust: whether a program starts in a file, which needs syntax trees for some languages and which CM is told; and the list of what New offers, which
  the menu shows. CM has the texts, by the same labels. If a label is missing there, the text comes from Rust.
- The app keeps the kind of a folder and what goes under what until a folder is read again. Before, with and without CM, both were worked out for every frame.
- Tests: `crates/coiman-core/tests/tree_in_cm.rs`, in which both versions get the same names and texts, and a test of what the app keeps in
  `ui/explorer.rs`.

### Alternatives considered
- One call to CM for a whole folder: not needed once the answers are kept.

### Rationale
In milliseconds, `cargo run --release -p coiman-core --example tree_speed` on Linux x64:

| | CM, trial | CM | Rust |
|---|---|---|---|
| The kind of a folder with 4 in it | 0.002 | 0.001 | 0.0002 |
| What a file is, by its name | 0.005 | 0.002 | 0.0004 |
| What a file of 200 lines is | 0.27 | 0.012 | 0.022 |
| What a file of 3,500 lines is | | 0.42 | 0.65 |
| The same, in a language with marks of tests | | 0.95 | 0.86 |
| What belongs under what, 3,000 files | 3.5 to 5 | 2.4 | 1.0 |
| The badge of a project | 0.0006 | 0.0004 | 0.0001 |

What made the difference: only a line with a word that can declare a type is taken apart, and names of files are only put together until one is there.

### Consequences
- A change to `project/project_tree.rs`, or to what `file_icons.rs` calls a test or code, goes into both versions.
- The C code grows from 39,000 to 43,500 lines, and what it adds to the program from 760 to 850 KB.
- A folder with 3,000 files costs 1 ms less for each frame than before also without CM.

| Platform | What was tried |
|---|---|
| Linux x64 | All tests, Coiman's own, checks of threads and memory by GCC, and a tree unfolded in the app with CM as it is and broken on purpose: the same pictures |
| Windows x64 | The comparison, built with MinGW and run in Wine. Not yet on a real Windows |
| Android ARM64 | The same, built with the Android NDK and run in an emulated processor. Not yet on a device |
| macOS | Not tried |

## DEC-028. Coiman uses the simple syntax colors in CM

- Status: Approved for the development branch. `main` follows after a test on a real Windows computer.
- Date: 2026-12-26
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
The seventh component: colors for languages without a grammar in Coiman, such as Lean, Agda, Coq, APL, COBOL, HolyC and CM. They run over the whole file
after each letter typed, and the spell check reads comments and texts from them. In the trial (DEC-021) CM took 1.3 to 5 times as long as Rust.

### Decision
Coiman uses `cm/light_colors.cm` and `cm/light_rules.cm` in `crates/coiman-cm`, with the same log and the same way back as DEC-022 describes.

- In CM: `tokens` of `language/light_syntax.rs`.
- In Rust too: `colors`, which says whether a type of file is colored here. It is asked for in every frame and only looks at the ending.
- Tests: `crates/coiman-core/tests/light_in_cm.rs`, in which both versions get the same texts.

### Alternatives considered
- Coloring only the lines that changed: a comment can start or end lines further down, and the whole of a file is within the target.

### Rationale
In milliseconds, `cargo run --release -p coiman-core --example light_speed` on Linux x64:

| | CM, trial | CM | Rust |
|---|---|---|---|
| 5 lines of Lean | 0.014 | 0.003 | 0.002 |
| 10,000 lines of Lean | 6 to 10 | 3.5 | 3.9 |
| 8,000 lines of COBOL | 4 to 6 | 2.3 | 2.1 |
| 4,000 lines of APL | 7 to 10 | 2.8 | 1.7 |
| About 4,000 lines of CM | | 1.3 | 1.3 |

What made the difference: the bytes of the text are read once and not line by line in new texts, most words are told from keywords by their length and first
letter, and what a sign of APL is gets looked up once.

### Consequences
- A change to `language/light_syntax.rs` goes into both versions.
- The C code grows from 43,500 to 45,600 lines, and what it adds to the program from 850 to 900 KB.

| Platform | What was tried |
|---|---|
| Linux x64 | All tests, Coiman's own, checks of threads and memory by GCC, and typing in files of CM, APL and COBOL in the app with CM as it is and broken on purpose: the same pictures |
| Windows x64 | The comparison, built with MinGW and run in Wine. Not yet on a real Windows |
| Android ARM64 | The same, built with the Android NDK and run in an emulated processor. Not yet on a device |
| macOS | Not tried |

## DEC-029. Coiman uses the output of `dbg!` in CM

- Status: Approved for the development branch. `main` follows after a test on a real Windows computer.
- Date: 2026-12-26
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
The eighth component, and the last of the trials that Coiman can use as it is: the values that Rust's `dbg!` printed, shown in a panel and beside the code,
and taking the calls out again. While there is output, it is read again every 0.4 seconds. In the trial (DEC-019) CM took four to five times as long as Rust.

### Decision
Coiman uses `cm/dbgout.cm` in `crates/coiman-cm`, with the same log and the same way back as DEC-022 describes.

- In CM: finding the values, and `remove` of `launch/dbgout.rs`.
- Rust keeps the lines and CM gives places in them, so no value is copied from one to the other. If CM fails, even in the middle of a value, Rust reads the same
  lines from the first one on and loses nothing.
- In Rust too: `short_value`, which cuts a value to one line, and leaving out lines that cannot start a value and texts without `dbg`.
- Tests: `crates/coiman-core/tests/dbgout_in_cm.rs`, in which both versions get the same texts.

### Alternatives considered
- Giving each value as five texts, as in the trial: 6.3 ms for 12,000 lines.

### Rationale
In milliseconds, `cargo run --release -p coiman-core --example dbgout_speed` on Linux x64:

| | CM, trial | CM | Rust |
|---|---|---|---|
| Values in 12,000 lines of output | 6 | 1.8 | 0.8 |
| 12,000 lines without a value | | 0.15 | 0.15 |
| Take 3,000 calls out of 10,500 lines | 7 to 10 | 4.0 | 1.2 |

Both are within the 4 ms for a key, and taking calls out is a command and not done while typing.

### Consequences
- A change to `launch/dbgout.rs` goes into both versions.
- The C code grows from 45,600 to 47,600 lines, and what it adds to the program from 900 to about 930 KB.

| Platform | What was tried |
|---|---|
| Linux x64 | All tests, Coiman's own, checks of threads and memory by GCC, and in the app values from the terminal, beside the code and in the panel, and taking the calls out, with CM as it is and broken on purpose: the same pictures |
| Windows x64 | The comparison, built with MinGW and run in Wine. Not yet on a real Windows |
| Android ARM64 | The same, built with the Android NDK and run in an emulated processor. Not yet on a device |
| macOS | Not tried |

## DEC-030. CM as the program, Rust as its engine

- Status: The trial is approved for the development branch and done. The direction is the owner's, and each further step of [the plan](CM_APP_PLAN.md) needs approval. Replacing Coiman is not decided.
- Date: 2027-01-01
- Owner: the owner of Coiman and CM
- Reviewers: not assigned

### Context
Eight components in CM are called from Rust. Each is small, and the interface, nearly half of Coiman, is not reached that way. The owner suggested to turn it round: Rust for the
parts that have to be fast, and CM for most of the code.

### Decision
- CM becomes the program, and Rust a library that it calls, in the way that [CM_APP_PLAN.md](CM_APP_PLAN.md) describes.
- A small editor was built first, to measure it: [experiments/cm-app](../../experiments/cm-app/README.md).
- Coiman stays as it is, and is developed further, until a later decision.
- This goes beyond DEC-001, which sets no amount of CM: for the new program most of the code is to be CM. For Coiman as it is, DEC-001 to DEC-029 stay as they are.

### Alternatives considered
- Going on with small components in Rust's program: safe, but the interface and with it the time of building stay as they are.
- Everything in CM: syntax trees, the terminal and WebAssembly would have to be written again, or need C libraries.
- The interface in CM inside Coiman's window: two libraries for windows would share one, with two ways of drawing and of handling keys.

### Rationale
Measured on Linux x64:

| | |
|---|---|
| A letter in 99,000 lines with colors, without the drawing itself | median 0.7 ms, longest 2.9 ms. The goal is 4 ms |
| A call from CM to Rust | 10 to 20 ns |
| Start until the first picture, and the end | 106 to 112 ms, nearly all of it the window |
| Building again after a change in CM | 0.7 s, or about 3 s as for a release. Coiman needs 12 s |
| Size | 28 MB |

The border costs nothing that can be noticed, so what decides is the interface: how much work it is, the platforms, and screen readers.

### Consequences
- The engine is a second user of `coiman-core`, so changes to its functions have to fit both.
- Nothing in Coiman's build or releases changes.
- Steps 2 and 3, the platforms and screen readers, come first, since they can end the plan.

| Platform | What was tried |
|---|---|
| Linux x64 | Tests of the engine and of the editor without a window, and the editor itself on a virtual screen |
| Windows x64 | The editor and its measurements, built with MinGW and run in Wine. Not yet on a real Windows |
| Android | The editor in the emulator, x86_64. For ARM64 it was built only. Not yet on a device |
| macOS | Not tried. The scripts and a workflow are prepared |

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
| 2026-12-24 | Added DEC-014, approved: the outcome of the first stage |
| 2026-12-24 | Added DEC-015, approved: what follows from the buffer in CM |
| 2026-12-25 | Added DEC-016, approved: Vim mode in CM as a trial |
| 2026-12-25 | Added [CANDIDATES.md](CANDIDATES.md), what could be ported next |
| 2026-12-25 | Added DEC-017, approved: Emmet in CM as a trial |
| 2026-12-25 | Added DEC-018, approved: CSV tables in CM as a trial |
| 2026-12-25 | Added DEC-019, approved: stack traces and `dbg!` in CM as a trial |
| 2026-12-26 | Added DEC-020, approved: CSS in CM as a trial |
| 2026-12-26 | Added DEC-021, approved: simple colors, HTML help and the project tree in CM as trials |
| 2026-12-26 | Added DEC-022, approved for the development branch: Coiman uses Emmet in CM |
| 2026-12-26 | Added DEC-023, approved for the development branch: Coiman uses CSS in CM |
| 2026-12-26 | Added DEC-024, approved for the development branch: Coiman uses CSV tables in CM |
| 2026-12-26 | Added DEC-025, approved for the development branch: Coiman uses stack traces in CM |
| 2026-12-26 | Added DEC-026, approved for the development branch: Coiman uses the help for HTML in CM |
| 2026-12-26 | Added DEC-027, approved for the development branch: Coiman uses the rules of the project tree in CM |
| 2026-12-26 | Added DEC-028, approved for the development branch: Coiman uses the simple syntax colors in CM |
| 2026-12-26 | Added DEC-029, approved for the development branch: Coiman uses the output of `dbg!` in CM |
| 2027-01-01 | Added DEC-030: CM as the program and Rust as its engine, with [a plan](CM_APP_PLAN.md) and a trial |
