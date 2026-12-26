# cm-table

CSV and TSV files as a table, written in CM and called from Rust ([DEC-018](../../docs/cm-integration/DECISIONS.md)). It asks how CM does
with large files, and with a component that has many functions instead of one.
**Coiman uses it now** ([DEC-024](../../docs/cm-integration/DECISIONS.md)), made faster: changes go into
[`crates/coiman-cm`](../../crates/coiman-cm/README.md). This is the trial as it was measured.

| Path | Contents |
|---|---|
| `src/table.cm` | All of `crates/coiman-core/src/data/table.rs` but two lists of names, with tests |
| `src/library.cm` | The 15 functions for C |
| `rust/src/lib.rs`, `rust/build.rs` | The same functions as Coiman's, and how the CM code is built in |
| `rust/tests/same_as_rust.rs` | Compares the two |
| `rust/src/bin/bench.rs` | The measurements |

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names, built from that version in the CM
repository (0.24.4 is `0aa0e1a`). Tested on Linux x64 only.

```sh
CM=/path/to/cm sh test.sh                                              # the first time also builds coiman-core, some minutes
cd rust && CM=/path/to/cm cargo run --release --locked --bin bench     # the first time a release build, some minutes
```

## What is the same

Records, cells and their places, the columns' widths, the guess of a header and a delimiter, filters, sorting, and the colored fields:

- For every text in quotes of `table.rs`, so what its tests read, with each delimiter.
- For 15,000 random files with quotes, line endings and characters of other scripts, and 4,000 with what may be a number.
  `SEED=2 cargo test` tries others.
- For files that are longer than the part that widths are taken from, and with tables that go to another thread.

## What it found

- **In Coiman:** the filter found nothing if it had a quote in it, because a quote in a cell is written twice in the file. Fixed in Rust, and in CM the same way.
- **In CM:** a Greek capital sigma at the end of a word became `σ` instead of `ς` in lower case if a letter without upper and lower case follows, as in
  `ΑΣ日`. Fixed in 0.24.4.

## Speed

Milliseconds, median of five, for a file with 1,000,000 rows (25.5 MB).

| | CM | Rust | CM / Rust |
|---|---|---|---|
| Read the file | 61 | 43 | 1.4 |
| Cells of 50 rows, what a window shows | 0.01 | 0.01 | 1.6 |
| Widths of the columns | 0.8 | 0.2 | 3 |
| Filter | 113 | 42 | 2.7 |
| Filter with a quote | 328 | 269 | 1.2 |
| Sort by numbers | 491 | 242 | 2.0 |
| Sort by words | 472 | 273 | 1.7 |
| Colors of the first MB | 10 | 4 | 2.5 |
| Find the delimiter | 26 | 0.01 | |

The last one is the way between the languages: text that Rust gives is copied and checked as a whole, although only 50 lines are looked at. A program that
uses this would read the file and find the delimiter in one call.

The table takes 47 MB of memory in CM and 44 MB in Rust, each with a copy of the text.

## Building

`cm check` takes 0.02 s, making the C 0.01 s, and `clang -O2` 1.1 s for it. The CM code has 299 lines without its tests, and Coiman's 305.

## Limits

As for [cm-emmet](../cm-emmet/README.md#limits): building it needs a CM compiler or the C code that it writes, and only Linux x64 was tried.
