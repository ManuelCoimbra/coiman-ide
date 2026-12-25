# cm-emmet

Emmet, the short forms that Tab grows into HTML and CSS (`ul>li.item$*3`, `m10-20`), written in CM and called from Rust
([DEC-017](../../docs/cm-integration/DECISIONS.md)). It is the first component whose interface is small enough for Coiman to use it as
it is: the text before the cursor goes in, and a snippet comes out. Coiman does not use it.

| Path | Contents |
|---|---|
| `src/emmet.cm` | All of `crates/coiman-core/src/editor/emmet.rs`, with tests |
| `src/library.cm` | The one function for C |
| `rust/src/lib.rs`, `rust/build.rs` | `expand`, with the same parameters as Coiman's, and how the CM code is built in |
| `rust/tests/same_as_rust.rs` | Compares the two |
| `rust/src/bin/bench.rs` | The measurements |

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names, built from that version in the CM
repository (0.24.1 is `4d7add2`). Tested on Linux x64 only.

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

Microseconds for one call, median of five. "Fixed" is CM with a faster `find_last`, which came out of this trial and is in no
version yet.

| | CM 0.24.1 | CM, fixed | Rust | Fixed / Rust |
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
| C to machine code, optimized (`clang -O2`) | 4.9 |

`cargo check` of `coiman-core` after a change of `emmet.rs` takes 3 s, and an optimized build of it with this trial 56 s. That
crate has 56,000 lines and Emmet about 800, so this compares how long one waits, not the compilers.
Half of the 4.9 s goes into the tables of names: CM makes them with code at the start of the program. As plain data they would cost next to
nothing, which is something to improve in CM.

## Limits

- The Rust side needs a CM compiler to build, or the C code that it writes. Coiman's build has neither.
- Only Linux x64 was tried. Windows, macOS and Android need their own tests before Coiman could use it.
