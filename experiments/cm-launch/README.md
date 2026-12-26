# cm-launch

Stack traces and the output of Rust's `dbg!`, written in CM and called from Rust ([DEC-019](../../docs/cm-integration/DECISIONS.md)). It asks how CM's
regular expressions do with the 17 patterns that Coiman has for traces.
**Coiman uses the stack traces now** ([DEC-025](../../docs/cm-integration/DECISIONS.md)), made faster: changes go into
[`crates/coiman-cm`](../../crates/coiman-cm/README.md). This is the trial as it was measured. Coiman does not use the part for `dbg!`.

| Path | Contents |
|---|---|
| `src/stacktrace.cm` | The part of `crates/coiman-core/src/launch/stacktrace.rs` that reads text: repairing a trace, and finding its frames |
| `src/dbgout.cm` | All of `crates/coiman-core/src/launch/dbgout.rs`: values that `dbg!` printed, and taking its calls out of code |
| `src/library.cm` | The 10 functions for C |
| `rust/` | The same functions as Coiman's, the comparison and the measurements, as in [cm-table](../cm-table/README.md) |

Which file of the project a frame means stays in Rust: that asks the disk.

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names, built from that version in the CM
repository (0.24.4 is `0aa0e1a`). Tested on Linux x64 only.

```sh
CM=/path/to/cm sh test.sh                                              # the first time also builds coiman-core, some minutes
cd rust && CM=/path/to/cm cargo run --release --locked --bin bench     # the first time a release build, some minutes
```

## What is the same

The patterns are the same texts as in Rust. For every input tried, both gave the same frames, lines, values and edits:

- The two Rust files themselves, and every text in quotes of them, so what their tests read.
- 60,000 lines and 12,000 traces of 20 kinds with something taken out, put in or put twice.
- 60,000 random outputs with values, and 150,000 random pieces of code with `dbg!`, quotes, comments and characters of other scripts.
- Numbers around the largest, values around the longest, and calls inside each other up to and past the limit.

`SEED=2 cargo test` tries others. Of 26 mistakes that were planted in the CM code, the comparison found 24. One was at the largest number, for
which it has a test now. The other changes nothing.

## What it found

- **In Coiman:** some thousand `dbg!` calls inside each other used up the stack, which ends the program. Both now leave calls alone that are deeper than 100.
- **In CM:** a small closure took memory each time it was made, a third of the time of `dbg!`. Since 0.24.4 those that are only called take none.

## Speed

Milliseconds, median of seven.

| | CM | Rust | CM / Rust |
|---|---|---|---|
| The first trace, with making the patterns ready | 0.6 | 9 | 0.1 |
| Repair a trace of 11 lines | 0.02 | 0.004 | 5 |
| Repair 11,000 lines | 16 to 20 | 3 to 4 | 5 to 6 |
| Frames of 11,000 lines | 33 to 38 | 10 to 14 | 2 to 4 |
| Values in 12,000 lines of output | 6 | 1.3 | 5 |
| Take 3,000 calls out of 10,500 lines | 7 to 10 | 2 | 4 to 5 |

A person sees one trace at a time, and for that CM is done before Rust has its patterns ready. For long logs Rust is faster: its library
looks for fixed parts of a pattern with special instructions, and many lines have no frame.

## Building

`cm check` takes 0.04 s, making the C 0.04 s, and `clang -O2` 5 s. 2.9 s of that are CM's regular expressions, which a program has once. The CM code has 609
lines without its tests, and Coiman's 837, some of them for finding files.

## Limits

As for [cm-emmet](../cm-emmet/README.md#limits): building it needs a CM compiler or the C code that it writes, and only Linux x64 was tried.
