# cm-buffer

The text buffer and undo, written in CM: the second stage of the pilot
([DEC-013 and DEC-014](../../docs/cm-integration/DECISIONS.md)). It asks whether CM is good enough for the core of an editor.
Coiman does not use it. It is measured inside CM, and called from Rust
([DEC-015](../../docs/cm-integration/DECISIONS.md)).

| Path | Contents |
|---|---|
| `src/rope.cm` | The text: a tree with pieces as its leaves, cheap to change and to copy. Coiman has the crate `ropey` for this |
| `src/buffer.cm` | Selections, edits and undo, as in `crates/coiman-core/src/editor/buffer.rs` |
| `src/undo_tree.cm` | What was undone stays on branches, as in `buffer/undo_tree.rs` |
| `src/main.cm`, `rust/src/lib.rs` | Do the steps of a script, and print the state after each: with CM, and with Coiman's buffer |
| `src/textbuffer.cm`, `rust/src/cm.rs`, `rust/build.rs` | The buffer as a library: its functions for C, how Rust calls them, and how it is built in |
| `rust/tests/same_as_rust.rs` | Compares the two, through the scripts and through calls from Rust |
| `src/bench.cm`, `rust/src/bin/bench.rs`, `compare.sh` | The measurements |

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names, built from that version in the CM
repository. Calls from Rust need `@export`, which is on the branch `claude/wonderful-lamport-a7ekhq` there (`6fba354`) and in no
version yet: its compiler also says 0.19.12. Tested on Linux x64 only.

```sh
CM=/path/to/cm sh test.sh                    # the first time also builds coiman-core, some minutes
CM=/path/to/cm sh compare.sh <new-folder>    # Linux only; the first time a release build, some minutes
```

## What is the same

- 1,000 random scripts, about 100,000 steps: typing, deleting, several cursors, edits from a server, undo, redo, groups,
  jumps in the undo tree. After every step the text, selections, version and number of undo steps are the same, and so are the
  edits for the parser, the rows of the undo tree and what each step changed, when a script asks for them.
- Another 800 random series of 100 calls from Rust, in four threads: after every call the text, main selection, version, a line and
  a word are the same.
- The limits of 1,000 undo steps and 1,000 texts on branches.
- For every Unicode character, whether it is part of a word, a space or neither.
- Nothing stays allocated at the end.

## What is not here

- What typing does by itself: pairs, indentation, end tags, comments (`type_text`, `insert_newline`, `insert_tab`).
- Moving the cursor, columns on screen, finding brackets, the next occurrence, and line commands.
- Vim mode, highlighting and drawing.

## Speed

Microseconds, median of three runs, with a text made of copies of `buffer.rs`. "Longest" is the longest of 5,000 for typing.
Coiman's target for a key is 4,000 µs, with highlighting, which is not in these numbers.

| 100,000 lines (3.8 MB) | CM, median | CM, longest | Rust, median | CM / Rust |
|---|---|---|---|---|
| Type a letter, an undo step each | 21 | 255 | 3.9 | 5.4 |
| The same, all over the text | 23 | 189 | 5.8 | 4.0 |
| Delete a letter | 6.8 | 188 | 2.0 | 3.4 |
| Undo | 0.2 | 5 | 0.1 | 2 |
| Text of 50 lines to show | 91 | 291 | 53 | 1.7 |
| Line of 1,000 places | 521 | 1,274 | 219 | 2.4 |
| Type with 100 cursors | 875 | 1,247 | 175 | 5.0 |
| 1,000 edits in one step | 14,399 | 16,141 | 3,674 | 3.9 |
| Open | 7,714 | 10,238 | 3,286 | 2.3 |

The size of the text hardly matters for a key: 19 µs in 10,000 lines and 21 µs in 1,000,000. Opening 1,000,000 lines (38 MB)
takes 74 ms in CM and 29 ms in Rust.

**Memory.** With 1,000,000 lines and 1,000 undo steps all over, the CM program has 55 MB and the Rust one 93 MB. That is not a gain
of CM: the leaves in CM are parts of the text that was read, so it is there once, while the Rust program keeps that text
besides its buffer. Without it Rust would have about as much as CM. In CM, that text stays in memory for as long as one leaf
is still a part of it.

## Lines

Only `\n` ends a line here, as in Coiman. The comparison found that Coiman did not keep to that: a form feed, a lone `\r` and
some others ended lines too, as another crate turned that on in `ropey`. That is fixed with a patch
([patches/README.md](../../patches/README.md)), which the comparison uses too.
