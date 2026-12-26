# cm-tree

What the folders and files of a project are, written in CM and called from Rust ([DEC-021](../../docs/cm-integration/DECISIONS.md)): sources, tests, build
output, the type that a file declares, pages of web frameworks, files that belong under others, and new files.
**Coiman uses it now** ([DEC-027](../../docs/cm-integration/DECISIONS.md)), made faster: changes go into
[`crates/coiman-cm`](../../crates/coiman-cm/README.md). This is the trial as it was measured.

| Path | Contents |
|---|---|
| `src/folders.cm` | What a folder is, and which files are tests |
| `src/files.cm` | What a file is, by its name and its text, files under others, and the badge of a project |
| `src/templates.cm` | New files |
| `src/library.cm` | The functions for C |
| `rust/` | The same functions as Coiman's, the comparison and the measurements, as in [cm-table](../cm-table/README.md) |

Together they are `crates/coiman-core/src/project/project_tree.rs`, and `is_test_file` of `appearance/file_icons.rs`. Whether a program starts in a file
needs syntax trees for some languages. That stays in Rust, which tells CM the answer.

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names, built from that version in the CM
repository (0.24.5 is `8292cb4`). Tested on Linux x64 only.

```sh
CM=/path/to/cm sh test.sh                                              # the first time also builds coiman-core, some minutes
cd rust && CM=/path/to/cm cargo run --release --locked --bin bench     # the first time a release build, some minutes
```

## What is the same

For every input tried, both gave the same kinds, addresses, names and texts:

- Every text in quotes of the two Rust files, as a name, in several folders, in capital letters, and as the text of files of 28 types.
- 60,000 random paths, and as many folders with files in them.
- 120,000 random texts made of words that declare something in some language.
- 20,000 random folders of files that belong together, and every template with names and folders.

`SEED=2 cargo test` tries others. Of 74 mistakes that were planted in the CM code, the comparison noticed 65 at first. Three of the others change nothing, and
it notices the other six now.

## What it found

Nothing in Coiman, and nothing in CM that had to change.

## Speed

Milliseconds, median of seven.

| | CM | Rust | CM / Rust |
|---|---|---|---|
| The kind of a folder with 4 in it | 0.002 | 0.0005 | 4 to 5 |
| What a file is, by its name | 0.005 | 0.001 | 5 |
| What a file of 200 lines is | 0.27 | 0.04 to 0.07 | 4 to 6 |
| What belongs under what, 3,000 files | 3.5 to 5 | 1.2 to 2.4 | 2 to 3 |
| The badge of a project | 0.0006 | 0.0001 | 6 |

The name of a file is looked at once for each file that is on the screen, and its text is read once.

## Building

`cm check` takes 0.02 s, making the C 0.02 s, and `clang -O2` 1.7 s. The CM code has 519 lines without its tests and the functions for C, and
Coiman's 620.

## Limits

As for [cm-emmet](../cm-emmet/README.md#limits): building it needs a CM compiler or the C code that it writes, and only Linux x64 was tried.
