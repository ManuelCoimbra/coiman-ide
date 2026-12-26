# cm-css

The colors, fonts and selectors of CSS, written in CM and called from Rust ([DEC-020](../../docs/cm-integration/DECISIONS.md)). It is the largest
component of the trials, and asks how CM does with much calculating.
**Coiman uses it now** ([DEC-023](../../docs/cm-integration/DECISIONS.md)), made faster: changes go into
[`crates/coiman-cm`](../../crates/coiman-cm/README.md). This is the trial as it was measured.

| Path | Contents |
|---|---|
| `src/sheet.cm` | Reading a style sheet, and selectors with how specific they are |
| `src/color.cm` | Colors in all their forms, other color spaces, contrast, and writing them again |
| `src/fonts.cm` | Font families and what they would look like |
| `src/names.cm` | The names of colors and properties |
| `src/library.cm` | The functions for C |
| `rust/` | The same functions as Coiman's, the comparison and the measurements, as in [cm-table](../cm-table/README.md) |

Together they are all of `crates/coiman-core/src/language/css.rs`.

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names, built from that version in the CM
repository (0.24.5 is `8292cb4`). Tested on Linux x64 only.

```sh
CM=/path/to/cm sh test.sh                                              # the first time also builds coiman-core, some minutes
cd rust && CM=/path/to/cm cargo run --release --locked --bin bench     # the first time a release build, some minutes
```

## What is the same

For every input tried, both gave the same places, colors, fonts and texts, and every number was the same to its last bit:

- The Rust file itself, and every text in quotes of it, so what its tests read.
- 25,000 random texts made of pieces of style sheets, pages and code, with the cursor at random places.
- 60,000 random color functions in all twelve forms, valid ones and broken ones.
- 200,000 random colors, also outside of what a screen can show, written in every form and compared for contrast.
- Thousands of brackets inside each other, closed and not closed.

`SEED=2 cargo test` tries others. Of 49 mistakes that were planted in the CM code, the comparison found 42 at first. Three of the others change
nothing, and it finds the other four now.

That numbers are the same to the last bit holds where both use the same C library, as here. On Windows and macOS Rust and CM each call the
system's, so it should hold there too, but nobody tried.

## What it found

- **In Coiman:** its own code made a text of each word before it asked whether that could be a color, and went through all names for each. Without
  that, finding the colors of a page takes a third of the time, and those of code a tenth.
- **In CM:** `std.math` had no logarithm to the base 2 or 10, no cube root and others, and `trim` knew only the spaces of ASCII. CM 0.24.5 has them.

## Speed

Milliseconds, median of seven.

| | CM | Rust | CM / Rust |
|---|---|---|---|
| Colors of one rule | 0.006 | 0.003 | 2 |
| Colors of 9,000 lines | 8 | 2.7 | 3 |
| Colors of a page with them | 12 | 3.3 | 4 |
| Colors of 4,000 lines of code | 5.5 | 1.2 | 5 |
| Families of 9,000 lines | 7.6 | 2.0 | 4 |
| The selector in 9,000 lines | 2.3 | 0.9 | 3 |
| How specific a selector is | 0.0015 | 0.0005 | 3 |
| Write an `oklch` color | 0.0012 | 0.0007 | 2 |

Before the change in Coiman that is named above, Rust took 11 ms for the 9,000 lines, and 12 ms for the page and for the code. CM was the faster one then.
How it is written decided more than the language.

## Building

`cm check` takes 0.02 s, making the C 0.03 s, and `clang -O2` 2.6 s. The CM code has 1,269 lines without its tests and the functions for C, and
Coiman's 1,254.

## Limits

As for [cm-emmet](../cm-emmet/README.md#limits): building it needs a CM compiler or the C code that it writes, and only Linux x64 was tried.
