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
repository (0.19.16 is `09fce73`). Tested on Linux x64 only.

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

## Called from Rust

Microseconds, median of five runs taken in turns, 100,000 lines. The machine was busier than for the table above, so only
compare within this one.

| | Inside CM | Inside CM, counting for threads | Called from Rust | Coiman's buffer |
|---|---|---|---|---|
| Type a letter | 32 | 44 | 57 | 4.3 |
| The same, all over the text | 32 | 48 | 52 | 7.0 |
| Delete a letter | 12 | 10 | 15 | 2.4 |
| Text of 50 lines to show | 118 | 149 | 121 | 58 |
| Line of 1,000 places | 867 | 796 | 776 | 351 |
| Type with 100 cursors | 1,008 | 1,125 | 1,045 | 199 |
| 1,000 edits in one step | 16,226 | 18,504 | 28,602 | 4,505 |
| Open | 13,095 | 10,708 | 18,289 | 4,084 |

- A call that does nothing takes about 3 ns, so calls for each line or place on the screen cost almost nothing more.
- Typing takes longer mostly because a library counts references in a way that is safe with several threads. The longest key took
  0.3 ms, of the 4 ms that Coiman allows.
- Text that goes to CM is copied and checked, which shows when a file is opened and with 1,000 edits. Text that comes back is not copied.
- The C compiler matters: with `gcc`, which the crate `cc` takes on Linux, the same calls took up to twice as long as with
  `clang`, which CM prefers. `rust/build.rs` asks for `clang`.
- These numbers are from CM 0.19.13.

### With CM 0.19.16

CM 0.19.15 made `Array.insert` and `Array.remove` faster, and programs built with `gcc`. Each letter takes the oldest of 1,000 undo
steps out of an array, so typing gained most. CM 0.19.16 corrected how threads see each other's changes on processors such as ARM;
the buffer starts no threads.

Microseconds, median of five runs taken in turns, called from Rust, 100,000 lines. Single runs differed by half
or more. With `clang` only typing a letter is clearly faster, and the other rows changed by less than the runs differ. Compare
within this table only.

| | 0.19.14, clang | 0.19.16, clang | 0.19.14, gcc | 0.19.16, gcc | Coiman's buffer |
|---|---|---|---|---|---|
| Type a letter | 47 | 14 | 80 | 19 | 3.9 |
| The same, all over the text | 57 | 14 | 98 | 19 | 6.5 |
| Delete a letter | 12 | 10 | 29 | 18 | 2.5 |
| Text of 50 lines to show | 144 | 125 | 381 | 162 | 61 |
| Line of 1,000 places | 702 | 818 | 2,498 | 804 | 266 |
| Type with 100 cursors | 1,293 | 1,666 | 3,258 | 1,471 | 214 |
| 1,000 edits in one step | 25,961 | 22,805 | 42,890 | 23,141 | 4,425 |
| Open | 12,775 | 10,229 | 21,428 | 14,724 | 3,332 |

### When CM panics

Until 0.19.13 a panic in CM ended the whole program. Now every call from Rust gives a `Result`, and a panic is an error with its
message and place (`rust/src/cm.rs`). A test makes CM panic in the middle of a change and goes on.

- A buffer that was being changed may be half changed. Every other call with it is an error too, so its text is lost.
- `CmBuffer::copy` keeps the text and the undo steps from before. It copies nothing by itself, but the next change does: with a copy before
  each letter, typing took 59 to 75 µs in place of 37 to 43, and another 16 to 18 for making the copy and freeing the last one. One
  copy each time typing pauses would hardly be noticed.
- The memory that the failed call used is not freed. CM 0.20 frees it, if its C is compiled with `-fexceptions`; this experiment uses 0.19.16.
- A call that does nothing took 17 ns in place of 3, because Rust asks after each call whether CM panicked. No other row of the table
  above got slower by more than the runs differ: five runs of each version, taken in turns.
- A panic in a thread that CM started, or no memory left, still ends the program. The buffer starts no threads.

## Lines

Only `\n` ends a line here, as in Coiman. The comparison found that Coiman did not keep to that: a form feed, a lone `\r` and
some others ended lines too, as another crate turned that on in `ropey`. That is fixed with a patch
([patches/README.md](../../patches/README.md)), which the comparison uses too.
