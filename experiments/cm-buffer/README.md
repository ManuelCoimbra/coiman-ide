# cm-buffer

The text buffer, undo and Vim mode, written in CM: the second stage of the pilot
([DEC-013 and DEC-014](../../docs/cm-integration/DECISIONS.md)). It asks whether CM is good enough for the core of an editor.
Coiman does not use it. It is measured inside CM, and called from Rust
([DEC-015](../../docs/cm-integration/DECISIONS.md)). Vim mode came later
([DEC-016](../../docs/cm-integration/DECISIONS.md)), and is measured inside CM only.

| Path | Contents |
|---|---|
| `src/rope.cm` | The text: a tree with pieces as its leaves, cheap to change and to copy. Coiman has the crate `ropey` for this |
| `src/buffer.cm` | Selections, edits and undo, as in `crates/coiman-core/src/editor/buffer.rs` |
| `src/undo_tree.cm` | What was undone stays on branches, as in `buffer/undo_tree.rs` |
| `src/vim.cm`, `src/vim_text.cm` | Vim mode and the way of Helix, as in `editor/vim.rs`; and what they know about words, lines and search |
| `src/widths.cm`, `rust/src/bin/widths.rs` | How many columns each character takes, and what writes that table with Coiman's own function |
| `src/main.cm`, `rust/src/lib.rs` | Do the steps of a script, and print the state after each: with CM, and with Coiman's buffer |
| `src/textbuffer.cm`, `rust/src/cm.rs`, `rust/build.rs` | The buffer as a library: its functions for C, how Rust calls them, and how it is built in |
| `rust/tests/same_as_rust.rs` | Compares the two, through the scripts and through calls from Rust |
| `rust/tests/vim_as_rust.rs` | Compares Vim mode, through the scripts |
| `src/bench.cm`, `rust/src/bin/bench.rs`, `compare.sh` | The measurements of the buffer |
| `src/vim_bench.cm`, `rust/src/bin/vim_bench.rs`, `vim-bench.txt` | The measurement of Vim mode, and its keys |

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names, built from that version in the CM
repository (0.24.1 is `4d7add2`). Tested on Linux x64 only.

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
- Vim mode: see [below](#vim-mode).
- Nothing stays allocated at the end.

## What is not here

- What typing does by itself: pairs, indentation, end tags, comments (`type_text`, `insert_newline`, `insert_tab`).
- The next occurrence, line commands, highlighting and drawing.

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

## Vim mode

`vim.rs` has 2,151 lines without its tests, and the CM code 1,692 without them. It is all of it: normal, insert and visual mode, counts, operators with
motions and text objects, registers, `.`, search, the command line, and Helix.

**The same.** After every step the text, cursor, mode, status bar, undo steps and what the editor must do are the same:

- 2,000 random scripts, about 300,000 steps, in Vim and Helix mode, with and without indentation: keys, and between them clicks,
  edits, undo and jumps in the undo tree. More sets, with other values of `SEED`, were tried too.
- The 119 cases that Coiman's own tests compare, those for Vim with Vim itself.
- Capital and small letters of all characters, and how wide each one is.
- 15 mistakes were put into the CM code on purpose, one at a time, and the tests found each of them.

**Not the same.** Enter in insert mode with indentation on, when `.` or a count types it again: Coiman uses `insert_newline`, which knows
about comments and brackets, and here the line above is copied. What a user types, the editor types itself in both.

**Speed.** Microseconds for all keys of a row together, median of five runs taken in turns, 100,000 lines, CM 0.24.0, before the fixes below. The target for a key is 4,000.

| Keys | CM | Rust | CM / Rust |
|---|---|---|---|
| `j` | 8.7 | 2.5 | 3.5 |
| `w` | 4.6 | 1.8 | 2.6 |
| `dw` | 18 | 3.8 | 4.7 |
| `.` | 16 | 2.6 | 6.0 |
| `u` | 7.6 | 1.4 | 5.4 |
| `cwx<Esc>` | 19 | 7.4 | 2.6 |
| `dd` | 20 | 6.7 | 3.0 |
| `>>j` | 29 | 11 | 2.7 |
| `n` | 523 | 2,254 | 0.2 |
| `/` with a text that is not there | 3,301 | 6,588 | 0.5 |
| `:%s/self/this/g` in all lines | 195,780 | 111,824 | 1.8 |

Searching is faster in CM for a reason that has nothing to do with the language: `vim.rs` counts characters from the start of the text to turn a
place into bytes and back, and here the rope is asked, which `ropey` could do as well.

**Building** after a changed text in Vim mode, 4 processors: CM checks this trial (3,500 lines) in 0.05 s, and builds it in 0.4 s with `--quick` and
in 2 s for a release. `cargo check` of `coiman-core` takes 3.4 s, and building its tests 8 to 9 s. That is a crate with 82,000 lines, so the two are
no comparison of the languages; it is what one waits for today, and what one would wait for with Vim mode as a part of its own.

**What was found on the way**

- In CM:
  - `cm check` said that an import is never used, although it gave a type its methods. Right since 0.24.1.
  - `"".repeat(n)` took memory for each time, even for no text, so a large count could end the program. `vim.cm` goes around it, and CM's repository
    has it right after 0.24.1.
- In Coiman, compared with Vim itself. All of it is fixed in `vim.rs`, and here the same way:
  - `viw`, `vi(` and the like selected nothing.
  - `p` over a selection emptied the register, where Vim keeps the text that was replaced.
  - A count such as `99999999999p` asked for more memory than there is, which ended Coiman.
  - Pasting lines in a file with Windows line ends wrote `\r\r\n`.
  - `.` after a change of a selection did not do it again.
- Still different from Vim, in both: word objects stay in their line, and between two quoted texts `i"` takes the next one, not the gap.

**What it does not show.** Coiman keeps its buffer in Rust (DEC-015), and this Vim mode works on the buffer in CM. To use one without the other, each question
about the text would be a call into Rust. That was not tried.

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

### With CM 0.24.0

Median of three runs, 100,000 lines, in microseconds: typing a letter takes 9 inside CM and 11 called from Rust, with 3.7 in Coiman's buffer;
50 lines to show 91, 112 and 52; 1,000 edits in one step 11,039, 12,934 and 3,332; opening 6,731, 7,758 and 2,673. A call that does nothing takes 16 ns.

### When CM panics

Until 0.19.13 a panic in CM ended the whole program. Now every call from Rust gives a `Result`, and a panic is an error with its
message and place (`rust/src/cm.rs`). A test makes CM panic in the middle of a change and goes on.

- A buffer that was being changed may be half changed. Every other call with it is an error too, so its text is lost.
- `CmBuffer::copy` keeps the text and the undo steps from before. It copies nothing by itself, but the next change does: with a copy before
  each letter, typing took 59 to 75 µs in place of 37 to 43, and another 16 to 18 for making the copy and freeing the last one. One
  copy each time typing pauses would hardly be noticed.
- The memory that the failed call used is not freed. CM 0.20 frees it, if its C is compiled with `-fexceptions`, which was not tried here.
- A call that does nothing took 17 ns in place of 3, because Rust asks after each call whether CM panicked. No other row of the table
  above got slower by more than the runs differ: five runs of each version, taken in turns.
- A panic in a thread that CM started, or no memory left, still ends the program. The buffer starts no threads.

## Lines

Only `\n` ends a line here, as in Coiman. The comparison found that Coiman did not keep to that: a form feed, a lone `\r` and
some others ended lines too, as another crate turned that on in `ropey`. That is fixed with a patch
([patches/README.md](../../patches/README.md)), which the comparison uses too.
