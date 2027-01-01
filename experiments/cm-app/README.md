# cm-app: the program in CM, the engine in Rust

The other way round from the other experiments: here CM is the program, and calls Rust for the parts that have to be fast or need Rust's libraries.
It is the trial of [DEC-030](../../docs/cm-integration/DECISIONS.md#dec-030-cm-as-the-program-rust-as-its-engine), and the plan that it belongs to is
[CM_APP_PLAN.md](../../docs/cm-integration/CM_APP_PLAN.md). Coiman does not use it.

It is a small editor: a list of files, tabs, a text with colors and line numbers, several cursors, undo, search, saving, and questions about what is not saved.

| Part | Language | Lines, without tests |
|---|---|---|
| Window, tabs, search row, drawing the text, keys and pointer: `src/app.cm`, `view.cm`, `main.cm` | CM | 428 |
| The functions of the engine, for the rest of the program: `src/engine.cm` | CM | 180 |
| The engine: `engine/src/lib.rs`, on top of `coiman-core` with its buffer, grammars, search and safe saving | Rust | 611 |

## Trying it

It needs CM in the version of `cm-version`, Cargo, and Linux.

```sh
sh test.sh                      # builds it and runs all tests
build/editor . src/view.cm      # a folder, and files to open
sh build.sh --single            # also build/editor-single, one file with the engine in it
sh measure.sh                   # size, start, memory and the time of building again
build/bench some/file.rs        # how long keys take
```

## How the two talk

- The engine is a library with 17 functions in C's form. A text is a number, lines count from 0, and places in lines are bytes.
- For each picture CM asks for the lines that can be seen, and gets their text, colors and marks in one call. The text itself never leaves Rust as a whole.
- Syntax trees are made in a thread of the engine. It wakes the window when one is ready (`gui.wake`).
- A panic in Rust becomes an error that the status line shows. Numbers and places that do not exist do nothing.
- Only `src/engine.cm` knows pointers.

## Results

On 2027-01-01, on the machine of [BASELINE.md](../../docs/cm-integration/BASELINE.md): 4 processors, Linux x64, a virtual screen drawn by the processor.

Time from a key to the finished list of what to draw, in milliseconds, 1,000 times each. Coiman's goal for a key is 4 ms. The drawing itself is not in it.

| | 10,000 lines | 99,000 lines | 1,000,000 lines |
|---|---|---|---|
| Open | 24 | 29 | 74 |
| Until the colors are there, in a thread | 93 | 573 | no colors: too large for Coiman too |
| A letter: median | 0.75 | 0.72 | 0.54 |
| A letter: 99 of 100 stay below | 1.5 | 1.9 | 0.8 |
| A letter: longest | 1.7 | 2.9 | 0.9 |
| Of that, changing the text, in Rust | 0.01 | 0.01 | below 0.01 |
| A line down: median, longest | 0.56, 1.0 | 0.61, 18 | 0.31, 1.6 |
| A page up: median, longest | 0.27, 19 | 0.64, 1.5 | 0.33, 0.7 |

One in thousands of pictures took 17 to 35 ms in some runs, when moving and not when typing. Why was not looked into.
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
| CM, `--quick`, as one file with the engine | 2.0 to 2.4 s |
| The functions of the engine, as for a release | 2.5 s |
| `coiman-core`, as for a release | 66 s |
| For comparison, Coiman after a change in `find.rs`, not as for a release ([BASELINE.md](../../docs/cm-integration/BASELINE.md#builds)) | 12 s |

The program is small, so its times say little about one of Coiman's size. CM's own compiler, 22,000 lines of CM, is built again in 0.75 s with `--quick`.
The engine from nothing took 6 min 39 s.

## What it does not say

- Nobody compared it with Coiman's own window in the same way. Coiman's start in BASELINE.md, 78 to 88 ms until the first picture, was measured differently.
- It was tried on Linux x64 only. Windows, macOS and Android are open.
- Screen readers cannot read it: `std.gui` has nothing for them yet. Coiman has that from egui.
- Missing against Coiman's editor: folding, wrapped lines, the map at the side, suggestions, errors in the text, text from right to left as Coiman lays it out, touch, and much more.
- Lines are cut after 2,000 bytes on the screen.

## What CM should get

- It does not ask the linker to leave out what is never called. As one file the program had 113 MB instead of 27.6. `build.sh` gives the option itself.
- There is no way to say that a library is beside the program. `build.sh` does that too.
- `cm build` cannot build the library in Rust. It has to be built first.
