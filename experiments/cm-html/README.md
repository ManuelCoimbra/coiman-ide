# cm-html

What Coiman types for you in HTML, XML, JSX and Vue, the partner of a tag, and suggestions, written in CM and called from Rust
([DEC-021](../../docs/cm-integration/DECISIONS.md)).
**Coiman uses it now** ([DEC-026](../../docs/cm-integration/DECISIONS.md)), made faster: changes go into
[`crates/coiman-cm`](../../crates/coiman-cm/README.md). This is the trial as it was measured.

| Path | Contents |
|---|---|
| `src/tags.cm` | `crates/coiman-core/src/editor/auto_tags.rs`: end tags, quotes, and the partner of a tag |
| `src/complete.cm` | `language/html_complete.rs`: elements, attributes and values to suggest |
| `src/names.cm` | `language/html_attributes.rs`: the names |
| `src/text.cm` | Small steps on texts that both need |
| `src/library.cm` | The functions for C |
| `rust/` | The same functions as Coiman's, the comparison and the measurements, as in [cm-table](../cm-table/README.md) |

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names, built from that version in the CM
repository (0.24.5 is `8292cb4`). Tested on Linux x64 only.

```sh
CM=/path/to/cm sh test.sh                                              # the first time also builds coiman-core, some minutes
cd rust && CM=/path/to/cm cargo run --release --locked --bin bench     # the first time a release build, some minutes
```

## What is the same

For every input tried, both gave the same partners, texts, cursors and suggestions, in the same order:

- Two of the Rust files, and every text in quotes of them with the cursor at each place, so what their tests read.
- Every element and attribute, as a tag, in capital letters, and with an open quote.
- 30,000 random texts: half are pieces of markup in any order, half elements inside each other, with values, comparisons and arrow functions.
- Thousands of elements inside each other, closed and not closed.

`SEED=2 cargo test` tries others. Of 85 mistakes that were planted in the CM code, the comparison noticed 73 at first. Four of the others change nothing, and
it notices the other eight now.

## What it found

In Coiman, a `>` in a value ended a tag too early. In React, `<button onClick={() => save()}>` got no end tag, and after `<Button onClick={…} />` a
`</` closed that one, and not the element around it. In Vue, nothing was suggested after `v-if="a > b"`. `</` after text did nothing in JSX, and
`useState<string>` was taken for a tag. All of that is repaired there, and here in the same way.

## Speed

Milliseconds, median of seven.

| | CM | Rust | CM / Rust |
|---|---|---|---|
| The partner of a tag, 12 lines | 0.026 | 0.005 | 5 |
| The partner of a tag, 10,000 lines | 20 to 24 | 4.8 | 4 to 5 |
| `</` after 10,000 lines | 22 | 3.1 | 7 |
| Suggest attributes | 0.035 | 0.026 | 1.4 |
| Suggest values | 0.006 | 0.003 | 2 |

Finding the partner includes making a text for CM of the characters that Coiman has.

## Building

`cm check` takes 0.02 s, making the C 0.03 s, and `clang -O2` 1.8 s. The CM code has 750 lines without its tests and the functions for C, and
Coiman's 1,150.

## Limits

As for [cm-emmet](../cm-emmet/README.md#limits): building it needs a CM compiler or the C code that it writes, and only Linux x64 was tried.
