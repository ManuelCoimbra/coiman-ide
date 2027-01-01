# cm-app: the program in CM, the engine in Rust

The other way round from the other experiments: here CM is the program, and calls Rust for the parts that have to be fast or need Rust's libraries.
It is the trial of [DEC-030](../../docs/cm-integration/DECISIONS.md#dec-030-cm-as-the-program-rust-as-its-engine), and the plan that it belongs to is
[CM_APP_PLAN.md](../../docs/cm-integration/CM_APP_PLAN.md). Coiman does not use it.

It is a small editor: a list of files, tabs, a text with colors and line numbers, several cursors, wrapped and folded lines, undo, search, saving, and questions about what is not saved.

| Part | Language | Lines, without tests |
|---|---|---|
| Window, tabs, search row, drawing the text, keys and pointer: `src/app.cm`, `view.cm`, `main.cm` | CM | 750 |
| The functions of the engine, for the rest of the program: `src/engine.cm` | CM | 228 |
| The engine: `engine/src/lib.rs` and `rows.rs`, on top of `coiman-core` with its buffer, grammars, search and safe saving | Rust | 1,325 |

## Trying it

It needs CM in the version of `cm-version`, and Cargo. Linux, macOS and Windows use the same scripts; on Windows they need a shell like that of Git.

```sh
sh test.sh                      # builds it and runs all tests
build/editor . src/view.cm      # a folder, and files to open
sh build.sh --single            # also build/editor-single, one file with the engine in it
sh build.sh --android           # build/editor.apk, for phones and tablets
sh measure.sh                   # on Linux: size, start, memory and the time of building again
build/bench some/file.rs        # how long keys take
```

## How the two talk

- The engine is a library with 21 functions in C's form. A text is a number, lines count from 0, and places in lines are bytes.
- For each picture CM asks for the rows that can be seen, which are lines or pieces of wrapped ones, and gets their text, colors and marks in one call. The text itself never leaves Rust as a whole. Only a screen reader gets more: 2,000 lines around the cursor.
- Syntax trees are made in a thread of the engine, and what can be folded is found in another one. They wake the window when something is ready (`gui.wake`).
- A panic in Rust becomes an error that the status line shows. Numbers and places that do not exist do nothing.
- Only `src/engine.cm` knows pointers.

## Wrapped and folded lines

The rules are those of Coiman's editor, and its tests for them have counterparts in `engine/src/tests.rs` and `src/test.cm`.

- Alt+Z wraps long lines, after the last space that fits. Further rows start below the first letter of the line. The setting is for all tabs, and is not kept.
- Ctrl+Shift+[ folds and Ctrl+Shift+] opens the part around the cursor; Ctrl+K and then Ctrl+0 folds all, Ctrl+J opens all, and Ctrl+L turns one around. The same is in the View menu,
  except for the last. A click on the arrow beside a line number or on the box behind a folded line does it too. For fingers the arrows are always there.
- Up, down and the pages go by rows, and step over what is folded. Anything else that puts the cursor in there opens it, as a match of a search does.
- What was first in the window stays there when lines are wrapped or folded, or the window gets another size.
- A screen reader has the folded lines too. It is told how many lines were folded or opened.

Coiman counts the rows of the whole text again after each change. Here only the lines that changed are wrapped again, and a test changes texts 1,600 times and compares with counting all.

## With a screen reader

`std.gui` says what buttons, lists and menus are. The editor adds its text, the tabs, and what it says aloud: how many matches there are, the line of a match, what was opened, saved or went wrong.

- Tab writes spaces in the text, so F6 leaves it for the list of files, and goes back.
- A reader can choose a part of the text and change it. Only what is different is written, so that it can be undone as usual.
- A text of more than 2,000 lines is given as the part around the cursor. When the cursor leaves that, the reader gets another part, and its numbers of lines are those in the part.
- It was used with Orca on Linux. In Wine the parts, names and places are right through UI Automation. Nobody tried Narrator or NVDA yet.
- While a reader listens, a letter in a text of 200,000 lines takes up to 2 ms and not 0.3 (without a window, `Ui.frame`). Without a reader nothing changes.
- Left: the arrows do not go through the list of files, only Tab does, and the line numbers are not told, except in the line at the bottom.

## Results

On 2027-01-01, on the machine of [BASELINE.md](../../docs/cm-integration/BASELINE.md): 4 processors, Linux x64, a virtual screen drawn by the processor.

Time from a key to the finished list of what to draw, in milliseconds, 1,000 times each. Coiman's goal for a key is 4 ms. The drawing itself is not in it.

| | 10,000 lines | 99,000 lines | 1,000,000 lines |
|---|---|---|---|
| Open | 20 | 21 | 76 |
| Until the colors are there, in a thread | 47 | 549 | no colors: too large for Coiman too |
| A letter: median, 99 of 100 stay below, longest | 0.5, 0.7, 0.9 | 0.8, 1.0, 1.3 | 1.8, 2.1, 3.9 |
| Of that, changing the text, in Rust | 0.01 | 0.05 | 1.6 |
| A new line | 0.3, 0.6, 0.9 | 0.5, 0.9, 1.1 | 1.8, 2.1, 2.7 |
| A line down | 0.3, 0.4, 0.6 | 0.4, 0.5, 17 | 0.4, 0.4, 0.6 |
| A page up | 0.2, 0.6, 16 | 0.6, 0.8, 1.0 | 0.4, 0.4, 0.6 |
| With wrapped lines, a letter | 0.4, 0.6, 0.6 | 0.5, 0.7, 0.8 | 1.9, 2.9, 3.7 |
| With wrapped lines, a new line | 0.3, 0.5, 1.2 | 0.7, 0.9, 16 | 2.6, 3.0, 5.0 |
| Wrapped and all folded that can be, a letter | 0.9, 1.2, 1.4 | 0.8, 1.3, 1.5 | nothing can be folded without colors |
| Wrapped and all folded that can be, a new line | 0.3, 0.8, 1.5 | 1.4, 1.8, 17 | |

Single pictures, one of 1,000, took 10 to 60 ms in some runs, for two reasons. The first time that a letter needs another font, here `├`, that font is loaded: 12 to 20 ms,
once. And the first picture after a new syntax tree has to find the colors again. That is code of `coiman-core`, so Coiman has it too.

Two other reasons are gone, in `coiman-core` and so for Coiman too. To let go of an old syntax tree took up to 20 ms, for 1 letter of 100 in a folded text of 10,000 lines;
a thread does that now. And after an undo the whole text was read again, and the old tree of 99,000 lines let go in 146 ms; now only what is different is read.

To wrap all of 99,000 lines again, as when the window gets another width, takes 16 to 29 ms. A single line of 1 MB is wrapped again with each letter, which takes 15 ms.

Calling a function of Rust that has nothing to do takes 10 to 20 ns, with its protection against panics. A picture needs about ten calls, so the border costs nothing that one could notice.

| | |
|---|---|
| Start, until the first picture, and ending | 106 to 112 ms. An empty window of CM needs 86 to 105 ms |
| Memory with a file of 2,400 lines open | 147 MB, of which 72 MB belong to the program alone |
| The program, and the engine beside it | 1.1 MB and 27.9 MB |
| As one file | 27.6 MB |

Building again after a change:

| What changed | Time |
|---|---|
| CM, `--quick` | 0.65 to 0.70 s |
| CM, as for a release | 2.7 to 3.4 s |
| CM, `--quick`, as one file with the engine | 0.5 to 0.7 s |
| `coiman-core`, as for a release | 69 s |
| For comparison, Coiman after a change in `find.rs`, not as for a release ([BASELINE.md](../../docs/cm-integration/BASELINE.md#builds)) | 12 s |

The program is small, so its times say little about one of Coiman's size. CM's own compiler, 22,000 lines of CM, is built again in 0.75 s with `--quick`.
The engine from nothing took 6 min 39 s.

## The other systems

| | What was tried | Size |
|---|---|---|
| Windows x64 | Built with MinGW and run in Wine: the tests of the engine, the window with typing and search, and `bench`. A letter in 99,000 lines took 2.0 ms in the middle and 3.8 ms for 99 of 100, next to other work, and one of 1,000 took 66 ms | 27 MB |
| Android x86_64 | In the emulator. Android 14: opening files, typing with the keyboard of the phone, scrolling. Android 9: a finger that stays chooses a word and opens the menu | 28 MB |
| Android ARM64 | Built only | 28 MB |
| macOS | Not tried. The scripts are written for it | |

`.github/workflows/cm-app.yml` builds it and runs the tests on a real Windows and a real Mac. It runs only when somebody starts it, which GitHub offers once it is on `main`.

On a screen that is narrower than 620 points, the list of files takes the place of the text, and a button shows it. On Android the editor shows the folder of the app, with two
files in it the first time, as an app may not read others, and a new text is saved there without a question.

The engine must not be built as an `rlib` besides the other two kinds. Cargo then leaves out `lto` without a word, and on Windows, where the linker finds less to leave out, all of
`coiman-core` was in the program: 106 MB.

## What it does not say

- Nobody compared it with Coiman's own window in the same way. Coiman's start in BASELINE.md, 78 to 88 ms until the first picture, was measured differently.
- Nobody used it on a real Windows, Mac or phone yet: see [the other systems](#the-other-systems).
- Screen readers can read it on Linux and Windows only. Coiman has that from egui on macOS too.
- Missing against Coiman's editor: the map at the side, suggestions, errors in the text, text from right to left as Coiman lays it out, and much more.
- Rows are cut after 2,000 bytes on the screen. Without wrapping that is the line.

## What CM should get

- On Linux, Alt and a letter wrote that letter too. The fix is on CM's development branch, and until it is released `view.cm` leaves such letters out.
- It did not ask the linker to leave out what is never called. As one file the program had 113 MB instead of 27.6. CM does that since 0.24.13 (D-135).
- There is no way to say that a library is beside the program. `build.sh` does that too.
- `cm build` cannot build the library in Rust. It has to be built first.
