# cm-emmet

Emmet, the short forms that Tab grows into HTML and CSS (`ul>li.item$*3`, `m10-20`), written in CM and called from Rust
([DEC-017](../../docs/cm-integration/DECISIONS.md)). It is the first component whose interface is small enough for Coiman to use it as
it is: the text before the cursor goes in, and a snippet comes out. 
**Coiman uses it now** ([DEC-022](../../docs/cm-integration/DECISIONS.md)): changes go into
[`crates/coiman-cm`](../../crates/coiman-cm/README.md). This is the trial as it was measured.

| Path | Contents |
|---|---|
| `src/emmet.cm` | All of `crates/coiman-core/src/editor/emmet.rs`, with tests |
| `src/library.cm` | The one function for C |
| `rust/src/lib.rs`, `rust/build.rs` | `expand`, with the same parameters as Coiman's, and how the CM code is built in |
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

The snippet and how many characters it replaces, for HTML, JSX and CSS, on Tab and as a command:

- Every text in quotes of `emmet.rs`, so its tests and all its names, with endings and in several places.
- 40,000 random abbreviations and 150,000 random texts. `SEED=2 cargo test` tries others.
- Every Unicode character, as part of a name, before one and in a text.
- Very long and very deep ones, with a stack of 1 MB, as the main thread has on Windows.

## What it found in Coiman

Tab after thousands of brackets, or after `a>a>a>…` with thousands of elements, ended Coiman, because each level needs some of the
stack. So did 65,536 `$` in a row. In Rust and in CM an abbreviation now has at most 10,000 bytes and 100 levels.

## Speed

Microseconds for one call, median of five. The faster `find_last` of CM 0.24.2 came
out of this trial.

| | CM 0.24.1 | CM 0.24.2 | Rust | 0.24.2 / Rust |
|---|---|---|---|---|
| `p`, nothing before it | 1.1 | 1.1 | 0.4 | 2.5 |
| `ul#nav>li.item$*5>a{Item $}` | 18 | 17 | 5.0 | 3.4 |
| `table>tr*40>td*40`, 1,681 elements | 483 | 479 | 308 | 1.6 |
| `m10-20` in CSS | 1.2 | 1.0 | 0.3 | 3.4 |
| `p` after 1,000 lines of HTML | 3,895 | 269 | 71 | 3.8 |
| `p` after 100,000 lines of HTML (5.6 MB) | 396,380 | 33,677 | 9,276 | 3.6 |
| `m10` after 100,000 lines of CSS | 2,867 | 2,916 | 6,544 | 0.4 |

Coiman's target for a key is 4,000 µs. In a file of ordinary size nobody could tell the difference; in one of 100,000 lines both miss the target. After
300,000 calls the program has no more memory than before.

## Building

| | Seconds |
|---|---|
| `cm check`, all of the CM code | 0.02 |
| CM to C | 0.02 |
| C to machine code, optimized (`clang -O2`) | 1.9 |

`cargo check` of `coiman-core` after a change of `emmet.rs` takes 3 s, and an optimized build of it with this trial 56 s. That
crate has 56,000 lines and Emmet about 800, so this compares how long one waits, not the compilers.
The last step took 4.9 s with CM 0.24.1, which made the tables of names with code at the start of the program. Since 0.24.3 they are
plain data.

## Limits

- The Rust side here needs a CM compiler to build. `crates/coiman-cm` doesn't: the C code is in the repository.
- Only Linux x64 was tried with this trial. DEC-022 says what was tried since.
