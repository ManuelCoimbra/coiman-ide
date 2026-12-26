# cm-colors

Colors for languages that Coiman has no grammar for, such as Lean, APL, COBOL and CM itself, written in CM and called from Rust
([DEC-021](../../docs/cm-integration/DECISIONS.md)). They run after each letter typed.
**Coiman uses it now** ([DEC-028](../../docs/cm-integration/DECISIONS.md)), made faster: changes go into
[`crates/coiman-cm`](../../crates/coiman-cm/README.md). This is the trial as it was measured.

| Path | Contents |
|---|---|
| `src/colors.cm` | Reading a text: comments, texts, numbers, words and signs |
| `src/rules.cm` | The words and signs of each language |
| `src/library.cm` | The function for C |
| `rust/` | The same functions as Coiman's, the comparison and the measurements, as in [cm-table](../cm-table/README.md) |

Together they are `crates/coiman-core/src/language/light_syntax.rs`.

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names, built from that version in the CM
repository (0.24.5 is `8292cb4`). Tested on Linux x64 only.

```sh
CM=/path/to/cm sh test.sh                                              # the first time also builds coiman-core, some minutes
cd rust && CM=/path/to/cm cargo run --release --locked --bin bench     # the first time a release build, some minutes
```

## What is the same

For every input tried, both gave the same colors at the same places:

- The Rust file itself and every text in quotes of it, as a file of each language, so what its tests read.
- 80,000 random texts made of words, signs and quotes of all the languages, each as one of them and as CM.
- Every character of Unicode, alone and in a word.

`SEED=2 cargo test` tries others. The comparison noticed all of 35 mistakes that were planted in the CM code.

## What it found

In Coiman, files of CM had wrong colors: after `/* a /* b */`, whose comment ends at the first `*/`, all the rest was a comment. An expression in a
text, as in `"{names.join(", ")}"`, ended the text too early. Both are repaired there.

## Speed

Milliseconds, median of seven.

| | CM | Rust | CM / Rust |
|---|---|---|---|
| 5 lines of Lean | 0.014 | 0.003 | 4 to 6 |
| 10,000 lines of Lean | 6 to 10 | 4.5 to 8 | 1.3 |
| 8,000 lines of COBOL | 4 to 6 | 2.6 to 5 | 1.4 |
| 4,000 lines of APL | 7 to 10 | 2.3 to 5 | 2 to 3 |
| The CM code of this component, ten times | 4 to 6 | 1.2 to 2 | 3 |

## Building

`cm check` takes 0.02 s, making the C 0.02 s, and `clang -O2` 0.8 s. The CM code has 449 lines without its tests and the function for C, and Coiman's 665.

## Limits

As for [cm-emmet](../cm-emmet/README.md#limits): building it needs a CM compiler or the C code that it writes, and only Linux x64 was tried.
