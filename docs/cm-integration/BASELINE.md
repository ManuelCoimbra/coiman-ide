# Baseline: Coiman before CM

**Status:** Phase 0 of the [execution plan](EXECUTION_PLAN.md), measured on 2026-12-24 on Linux x64. Windows, macOS and
Android have not been measured.

These are the costs of Coiman with no CM in it. The search pilot is compared with them. To repeat them:
`sh experiments/baseline/measure.sh <new-folder>` ([instructions](../../experiments/baseline/README.md)).

## What was measured, and where

| | |
|---|---|
| Coiman | 0.11.0, commit `3973e8e` |
| System | Ubuntu 24.04.5, Linux 6.18, x86_64, a virtual machine in the cloud |
| Processor and memory | 4 processors, Intel Xeon at 2.60 GHz, 15 GB |
| Tools | rustc and cargo 1.97.0, gcc 13.3.0 |

## Builds

Dependencies were downloaded before. "Edit" adds a public function to `find.rs`.

| Step | Command | Seconds | Runs |
|---|---|---:|---:|
| App and all tests, from nothing | `cargo test --workspace --locked --no-run` | 398 | 1 |
| The same, nothing changed | the same | 0.7 | 1 |
| App after an edit | `cargo build --locked` | 11.9 to 12.1 | 3 |
| Search tests after an edit, built and run | `cargo test --locked -p coiman-core --lib editor::find` | 6.2 | 2 |
| Release, from nothing | `cargo build --release --locked -p coiman-ide` | 844 | 1 |
| `find-bench`, from nothing | `cargo build --release --locked` | 15 | 1 |

The release program is 241 MB, with the debug information that `Cargo.toml` asks to keep.

## Tests

`cargo test --workspace --locked --no-fail-fast` took 135 s. Two tests failed, both because of this machine:

| Test | Why it failed | Checked |
|---|---|---|
| `editor::safe_save::tests::links_and_read_only_stay` | It ran as root, who can write to files that are read-only | Passes as another user |
| `convert_extension` | `NODE_PATH` led Node to a TypeScript installed for the whole machine, where the test expects none | Passes without `NODE_PATH` |

Clippy (`cargo lint`) stops at one warning on Linux: the constant `NO_WEBRTC` of `coiman-preview` is never
used, because only the code for Windows uses it. The other crates have no warnings. CI checks `coiman-preview` only on Windows.

### Tests of search and replace

`find.rs` has two tests, `finds_with_each_option` and `replaces_literally_or_with_groups`. They cover all that
[TESTING_STRATEGY.md](TESTING_STRATEGY.md#2-reference-tests) lists. They did not cover these, which were
added after the baseline:

- an empty text or an empty query, and a limit of zero
- capitals and small letters beyond ASCII, such as `É` and `é`
- whole words next to letters beyond ASCII, such as `caf` in `café`
- matches without characters, which `find.rs` leaves out
- groups that had no part in the match, and `${name}` in the replacement
- `^` and `.` in lines that end with `\r\n`

## Search and replace

`find-bench` calls `find.rs` 40 times for each row. The table has the middle one of three runs of the program, in
milliseconds. `find_all` stops at 10,000 matches, as the editor does; `replace_in_text` replaces all.
"100k" is 100,000 lines, 3.3 MB. With `\r\n` line ends the times were at most 11% lower.

| Operation | Search | 1k lines, p50 | 100k lines, p50 | 100k lines, p95 |
|---|---|---:|---:|---:|
| `find_all` | literal, any case | 0.12 | 1.42 | 1.84 |
| `find_all` | literal, match case | 0.02 | 0.39 | 0.53 |
| `find_all` | literal, whole word | 0.08 | 0.91 | 1.32 |
| `find_all` | accents, any case | 0.05 | 0.68 | 0.89 |
| `find_all` | no match | 0.08 | 0.53 | 0.75 |
| `find_all` | regex, groups | 1.61 | 4.30 | 5.28 |
| `find_all` | regex, line end | 0.49 | 1.58 | 2.06 |
| `replace_in_text` | literal, any case | 0.18 | 13.55 | 15.06 |
| `replace_in_text` | regex, groups | 1.89 | 18.05 | 19.44 |

The program used at most 17 MB, with all three texts in memory. Making the pattern is part of each time, and is most of it
for the patterns in the text of 1,000 lines.

## Starting

On a virtual screen, drawn by the processor. A computer with a graphics card gives other numbers.

| | |
|---|---:|
| Until the first frame, first start | 355 ms |
| Until the first frame, the next five | 78 to 88 ms |
| Memory of an empty window after 6 s | 162 MB |

## The benchmarks of the editor

`cargo bench -p coiman-core --bench editor` meets its targets, but for one gap that it reports itself: opening a log of 2 GB
(3.9 s, by calculation from 256 MB, where the target is 1 s).

## What this says about the pilot

- **A process of its own is affordable.** A small CM program starts and ends in about 1.5 ms here.
- **The speed of the search is the question.** In rough timings of all matches in the 100k text, with no limit on either
  side, `std.regex` of CM 0.19.11 took 20 to 30 ms for literal text and 190 to 300 ms for the two patterns, where Rust
  takes 3 to 12 ms. CM 0.19.10 took up to 570 ms. It has to be measured properly in Phase 3.
- **The language is ready for the search.** `std.regex` has had Unicode and `\r\n` since CM 0.19.10, and gives the
  same matches as the crate `regex` for 20,000 random patterns. Only `\p{…}` is missing.

## Limits of these numbers

- One machine, and a virtual one: other programs on the same computer can slow it down.
- Builds from nothing were timed once, so their variance is not known.
- The release build was timed twice. The table has the second time, with nothing beside it; the first was 957 s, with other
  work running.
- The three edits of the search tests include one of 180 s that also built dependencies and is left out.
- Starting and memory were measured after the rest, because a library was missing at first.
