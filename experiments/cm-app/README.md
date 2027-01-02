# cm-app: the program in CM, the engine in Rust

The other way round from the other experiments: here CM is the program, and calls Rust for the parts that have to be fast or need Rust's libraries.
It is the trial of [DEC-030](../../docs/cm-integration/DECISIONS.md#dec-030-cm-as-the-program-rust-as-its-engine), and the plan that it belongs to is
[CM_APP_PLAN.md](../../docs/cm-integration/CM_APP_PLAN.md). Coiman does not use it.

It is a small editor: a project tree, search in all files, terminals, running programs, tabs, a text with colors and line numbers, several cursors, wrapped and folded lines, a map at the side, errors and
suggestions of language servers, text from right to left, touch, undo, search, saving, and questions about what is not saved. Around it are a command list, settings,
keyboard shortcuts, themes and a list of problems, with Coiman's own files and words.

| Part | Language | Lines, without tests |
|---|---|---|
| Window, tabs, search row, drawing the text, pointer, suggestions: `src/app.cm`, `view.cm`, `suggest.cm`, `map.cm`, `touch.cm`, `main.cm` | CM | 2,585 |
| The project tree, its icons, its questions, and the search in all files: `src/explorer.cm`, `icons.cm`, `prompts.cm`, `search.cm` | CM | 1,280 |
| The terminals: `src/terminal.cm` | CM | 523 |
| Commands, keys, the command list, and the pages for settings and shortcuts: `src/commands.cm`, `keys.cm`, `palette.cm`, `settings.cm`, `shortcuts.cm` | CM | 843 |
| The functions of the engine, for the rest of the program: `src/engine.cm` | CM | 907 |
| The engine: `engine/src/lib.rs`, `frame.rs`, `rows.rs`, `map.rs`, `language.rs`, `project.rs` and `terminal.rs`, on top of `coiman-core` with its buffer, grammars, search, language servers, terminal and safe saving | Rust | 4,570 |

## Trying it

It needs CM in the version of `cm-version`, and Cargo. Linux, macOS and Windows use the same scripts; on Windows they need a shell like that of Git.

```sh
sh test.sh                      # builds it and runs all tests
build/editor . src/view.cm      # a folder, and files to open
sh build.sh --single            # also build/editor-single, one file with the engine in it
sh build.sh --android           # build/editor.apk, for phones and tablets
sh measure.sh                   # on Linux: size, start, memory and the time of building again
build/bench some/file.rs        # how long keys take
build/bench --project           # the same with 10,000 files in the tree, and with 20,000 results of a search
build/bench --terminal          # the same in a full terminal, and while a program prints without a pause
```

## How the two talk

- The engine is a library with 93 functions in C's form. A text is a number, lines count from 0, and places in lines are bytes.
- For each picture CM asks for the rows that can be seen, which are lines or pieces of wrapped ones, and gets their text, colors and marks in one call. The text itself never leaves Rust as a whole. Only a screen reader gets more: 2,000 lines around the cursor.
- Syntax trees are made in a thread of the engine, what can be folded is found in another one, and a third one talks to the language servers. They wake the window when something is ready (`gui.wake`).
- A panic in Rust becomes an error that the status line shows. Numbers and places that do not exist do nothing.
- Only `src/engine.cm` knows pointers.

## Wrapped and folded lines

The rules are those of Coiman's editor, and its tests for them have counterparts in `engine/src/tests.rs` and `src/test.cm`.

- Alt+Z wraps long lines, after the last space that fits. Further rows start below the first letter of the line. That is for all tabs until the program ends; the setting "Word wrap" keeps it.
- Ctrl+Shift+[ folds and Ctrl+Shift+] opens the part around the cursor; Ctrl+K and then Ctrl+0 folds all, Ctrl+J opens all, and Ctrl+L turns one around. The same is in the View menu,
  except for the last. A click on the arrow beside a line number or on the box behind a folded line does it too. For fingers the arrows are always there.
- Up, down and the pages go by rows, and step over what is folded. Anything else that puts the cursor in there opens it, as a match of a search does.
- What was first in the window stays there when lines are wrapped or folded, or the window gets another size.
- A screen reader has the folded lines too. It is told how many lines were folded or opened.

Coiman counts the rows of the whole text again after each change. Here only the lines that changed are wrapped again, and a test changes texts 1,600 times and compares with counting all.

## The map, letters from the right, and fingers

The rules and numbers are those of Coiman's editor, and its tests for them have counterparts in `src/test.cm` and `engine/src/tests.rs`. What a bar of the map is, and which row is
first in it, is in `coiman-core` now (`editor/minimap.rs`), so both use the same code.

- The map is off at first, as in Coiman, and "Minimap" in the View menu or the settings shows it in place of the bar that scrolls. A click brings a part of the text to the middle, and dragging and the
  wheel scroll.
- Code is read from the left, also when it has Hebrew or Arabic letters in it. The cursor is at the side where the next letter starts, and what is chosen can be in several pieces.
  Wrapped rows with such letters start at the left.
- One difference: a click right of a row that is read from the right is its start, also if numbers are in it. In Coiman it is the end then.
- A tap puts the cursor, and a second one chooses the word. A finger that moves scrolls. One that stays chooses the word, and more when it moves on; once it is gone a menu opens.
- Handles move the cursor, for 4 seconds after a tap, or the ends of what is chosen. A tap on one opens the menu. Above the finger is a glass with what it covers. At an edge the text
  comes along.
- Two fingers that tap undo, and three redo. Two that go apart make the letters larger, and so does Ctrl with the wheel.
- Left: the map does not show errors or matches.

The lines in the map keep their colors through a change, and get new ones with the pictures after it. To find all of them again after each letter took 3.2 ms, and over 50 ms
with folded parts in between. That is in `coiman-core` too (`LineColors`), so Coiman's map has it.

## Errors and suggestions

They come from the language servers that Coiman uses, with its client and its rules. The rules that were in Coiman's window are in `coiman-core` now
(`language/lsp/suggest.rs`), so both use the same ones.

- Errors, warnings and remarks have a wavy line below them, and the worst of a line is told behind it. The pointer shows all of it, and so do F8 and Shift+F8, which go to the next one
  and the one before. The line at the bottom counts them. They move with the text until the server tells new ones.
- Suggestions come while one types, and with Ctrl+Space. The arrows and pages choose, Enter and Tab take one, a click too, and Escape closes the list. Beside it is what the server says
  about the one that is chosen. What fits is found again for each letter, without asking the server again unless it said that there is more.
- Without a server the words of the file are suggested, from the third letter on.
- A server runs code of the project, so it starts only in folders that somebody trusts. The button for that is at the bottom, and the list of folders is Coiman's.
- A screen reader is told the problem that F8 goes to, and each suggestion that is chosen.
- It was used with the real rust-analyzer. The tests play the server themselves: `engine/src/tests.rs`, and `src/fake.cm` for those in CM.
- Left: what stands below the pointer, the parameters of a call, quick fixes, problems of files that are not open, names of files in texts, and
  suggestions for HTML and CSS without a server.

## The project tree and the search in all files

The rules are Coiman's. Those for what a file or folder is come from the packages in CM that Coiman's own tree uses (`crates/coiman-cm/cm`), and the search, the undo for files and
the icons from `coiman-core`.

- Ctrl+Shift+E shows the tree, and Ctrl+Shift+F the search. Folders are read in a thread, when they are opened, and again when something in them changes on the disk.
- The arrows, Home, End and the pages go through the tree; right opens and left closes. Letters that are typed go to the next name with them, and a filter shows only what fits.
- Its menu makes files and folders, renames, copies, moves and deletes. What is deleted goes to the recycle bin, or for good after a question. Ctrl+Z in the tree undoes it.
  An open file follows when it is renamed or moved.
- Files can be dragged to another folder. Fingers only scroll; one that stays opens the menu.
- The search has upper and lower case, whole words, regular expressions, and which files to look in and to leave out. It can replace all that it found, after a question.
- A screen reader gets the tree with its levels and what is open, and how many results there are.
- Left: "Open With…", "Open in Default Program" and "Properties". What went wrong in a question is told in the question, not at the bottom.
- Wine cannot move files to the recycle bin: the file stays, and the reason is shown. Nobody tried that on a real Windows yet.

## Terminals, and running programs

What a terminal is, how each language runs, and where a file is named in the output is in `coiman-core`. What was in Coiman's window of it (which keys and clicks a program gets
as what, the colors, and which keys stay with the editor) is there now too, so both use the same code.

- Ctrl+\` shows the terminal, goes to it, and hides it again. Ctrl+Shift+\` starts another one, and the Terminal menu one with another shell. The shell, how many lines are kept, and the
  size of the letters are in Coiman's settings.
- Shift+F10 or the button with the arrow runs the file that is shown, as Coiman does: what is not saved is saved first, and where there are several programs it asks which.
  It needs a folder that somebody trusts. The output stays, with the number that the program ended with, until the next run.
- Most keys are for the program. The editor keeps those that Coiman keeps, and F1, Ctrl+P, Ctrl+Shift+P and F6, which goes back to the text. Ctrl+C copies if something is chosen, and stops the program otherwise.
- Ctrl and a click open a file at its line, or a page. Two clicks choose a word, three a line. Shift and the pages scroll, and so does the wheel. Programs that want the mouse get it, unless Shift is held.
- It asks before something is pasted that would run at once, or that has signs in it that do not show.
- Fingers scroll; one that stays chooses the word and opens the menu. Above the terminal are the keys that the keyboard on the screen lacks: Esc, Tab, Ctrl and the arrows.
  On a narrow screen the View menu opens the terminal, and the other commands are behind its `…`.
- A screen reader can walk through the rows, and is told what is printed once the output is calm for 0.3 s, or after 1.5 s. Orca calls it a read-only text, though one can type in it.
- Programs write from the left, also where the window is mirrored.
- The tests use a plain shell, so those in CM run on Linux and macOS only.
- A shell that ends within two seconds, for example because of a wrong setting, is told at the bottom.
- Left: two terminals beside each other, and debugging.

## Settings, keys, themes and words

All of it is Coiman's: the same files, the same names in them, and the same words in all its languages. Who uses both programs has one set of settings.
Reading, checking and writing settings is the code of `coiman-core`. What was in Coiman's window of it (the rules for a text, and changing one setting) is there now too.

- Ctrl+Shift+P or F1 lists the commands, Ctrl+P the files, and `:` and a number goes to a line. What fits is found and ordered by Coiman's code.
- Ctrl+, opens the settings: those of the person, of the folder, and of the person for the folder. The page shows the 20 that do something here. The files can have all of Coiman's,
  and a change keeps the comments in them. Saving a file, in this program or another, counts within a second. A mistake is told at the bottom.
- Ctrl+K Ctrl+S opens the keyboard shortcuts. A command gets other keys by typing them, and the page says which command has them already. Chords work, and so do bindings that remove one.
  A binding for a command that only Coiman has is read and ignored without a word; the keys of the mouse are too.
- Ctrl+K Ctrl+T lists the themes: those of Coiman, and of VS Code's extensions where they are installed. The one that is chosen is shown at once, and Escape brings back the old one.
- The window is mirrored in Arabic, Hebrew and the like. Code still starts at the left.
- Ctrl+= and Ctrl+- change the size of the window, with Shift only that of the code. It is written half a second after the last change.
- On Android the settings are in the folder of the app.
- The settings of a folder count only once somebody trusts it, as in Coiman.
- Left: a few sentences that Coiman does not have are in English only, CM cannot say whether Android and macOS are set to dark.

## With a screen reader

`std.gui` says what buttons, lists and menus are. The editor adds its text, the tabs, and what it says aloud: how many matches there are, the line of a match, what was opened, saved or went wrong.

- Tab writes spaces in the text, so F6 leaves it for the list of files, then for the problems if they are shown, and goes back.
- A reader can choose a part of the text and change it. Only what is different is written, so that it can be undone as usual.
- A text of more than 2,000 lines is given as the part around the cursor. When the cursor leaves that, the reader gets another part, and its numbers of lines are those in the part.
- It was used with Orca on Linux. In Wine the parts, names and places are right through UI Automation. Nobody tried Narrator or NVDA yet.
- While a reader listens, a letter in a text of 200,000 lines takes up to 2 ms and not 0.3 (without a window, `Ui.frame`). Without a reader nothing changes.
- Left: the line numbers are not told, except in the line at the bottom.

## Results

On 2027-01-01, on the machine of [BASELINE.md](../../docs/cm-integration/BASELINE.md): 4 processors, Linux x64, a virtual screen drawn by the processor.

Time from a key to the finished list of what to draw, in milliseconds, 1,000 times each. Coiman's goal for a key is 4 ms. The drawing itself is not in it.

| | 10,000 lines | 99,000 lines | 1,000,000 lines |
|---|---|---|---|
| Open | 20 | 21 | 76 |
| Until the colors are there, in a thread | 47 | 549 | no colors: too large for Coiman too |
| A letter: median, 99 of 100 stay below, longest | 0.7, 0.9, 1.0 | 1.0, 1.6, 1.8 | 1.5, 1.8, 3.6 |
| Of that, changing the text, in Rust | 0.01 | 0.05 | 1.6 |
| A new line | 0.3, 0.6, 0.9 | 0.5, 0.9, 1.1 | 1.8, 2.1, 2.7 |
| A line down | 0.3, 0.4, 0.6 | 0.4, 0.5, 17 | 0.4, 0.4, 0.6 |
| A page up | 0.2, 0.6, 16 | 0.6, 0.8, 1.0 | 0.4, 0.4, 0.6 |
| With wrapped lines, a letter | 0.5, 0.9, 1.8 | 0.6, 0.9, 1.1 | 1.5, 2.9, 6.5 |
| With wrapped lines, a new line | 0.3, 0.5, 1.2 | 0.7, 0.9, 16 | 2.6, 3.0, 5.0 |
| Wrapped and all folded that can be, a letter | 1.1, 1.7, 2.1 | 1.1, 1.9, 8.0 | nothing can be folded without colors |
| Wrapped and all folded that can be, a new line | 0.3, 0.8, 1.5 | 1.4, 1.8, 17 | |
| With the map, a letter | 1.2, 2.0, 4.6 | 1.5, 1.8, 2.0 | 3.1, 4.7, 7.1 |
| With the map, a page up | 0.7, 2.3, 2.6 | 2.1, 2.5, 3.7 | 1.3, 2.4, 2.5 |
| With the map, wrapped and folded, a letter | 2.2, 2.7, 3.5 | 2.5, 4.1, 5.0 | |
| With a server, 900 problems and a list of 5,000 suggestions, a letter | 1.8, 3.5, 4.6 | 1.4, 3.3, 5.5 | no server: too large for Coiman too |
| The same, a key down in the list | 0.8, 1.4, 1.5 | 0.8, 1.5, 4.6 | |

With a project, on 2027-01-02:

| | Median | 99 of 100 stay below | Longest |
|---|---|---|---|
| 10,000 files in the tree, a key down in it | 0.5 | 0.6 | 1.3 |
| The same, a letter in the text | 0.9 | 1.2 | 1.5 |
| The same, a letter in the filter | 0.5 | 1.1 | 18, once |
| A search that found 20,000 places, a letter in the text | 0.8 | 1.5 | 3.0 |

With a terminal that shows a shell with 5,000 rows above it, on the same day:

| | Median | 99 of 100 stay below | Longest |
|---|---|---|---|
| Nothing happens | 0.5 | 0.6 | 1.0 |
| A letter in the terminal | 0.6 | 0.8 | 1.0 |
| The wheel | 0.4 | 0.6 | 0.7 |
| While a program prints without a pause, nothing | 0.4 | 1.3 | 2.1 |
| The same, a letter in the text | 1.0 | 3.0 | 3.6 |

In another run, next to other work, the last one took 1.0, 3.4 and 4.0 ms.

The rows with a letter, with the map or with a server are from 2027-01-02, before there were settings and keys; the others are from the day before.
With those a letter in 99,000 lines took 1.1 ms in the middle and up to 1.8 ms for 99 of 100, with the map 1.6 and 2.4, and all at once 2.5 and 4.0. Writing a new size to the
settings takes one picture of about 10 ms. With the long list a few letters
of 1,000 took more than 4 ms: for the first ones of a word most of the 5,000 have to be looked at. After that only those that fitted before are.

All at once, which is the map, wrapped lines and everything folded, is at the limit in 99,000 lines: 99 of 100 letters stayed below 3.5 ms in one run and below 4.1 ms in another.
In a file of 1,000,000 lines the map takes a letter above 4 ms more than once in 100 times.

Single pictures, one of 1,000, took 10 to 60 ms in some runs, for two reasons. The first time that a letter needs another font, here `├`, that font is loaded: 12 to 20 ms,
once. And the first picture after a new syntax tree has to find the colors again. That is code of `coiman-core`, so Coiman has it too.

Two other reasons are gone, in `coiman-core` and so for Coiman too. To let go of an old syntax tree took up to 20 ms, for 1 letter of 100 in a folded text of 10,000 lines;
a thread does that now. And after an undo the whole text was read again, and the old tree of 99,000 lines let go in 146 ms; now only what is different is read.

To wrap all of 99,000 lines again, as when the window gets another width, takes 16 to 29 ms. A single line of 1 MB is wrapped again with each letter, which takes 15 ms.

Calling a function of Rust that has nothing to do takes 10 to 20 ns, with its protection against panics. A picture needs about ten calls, so the border costs nothing that one could notice.

| | |
|---|---|
| Start, until the first picture, and ending | 125 to 146 ms, and 276 the first time. Before there was a project tree it was 111 to 126 |
| Memory with a file of 2,400 lines open | 157 MB, of which 74 MB belong to the program alone |
| The program, and the engine beside it | 3.0 MB and 48.7 MB. The engine grew by 13 MB with the settings, themes and translations, and by 7 MB with the icons and what a project needs, and by 1 MB with the terminal |
| As one file | 51.6 MB |

Building again after a change:

| What changed | Time |
|---|---|
| CM, `--quick` | 0.9 s |
| CM, as for a release | 2.6 s, and 12.5 s from nothing |
| CM, `--quick`, as one file with the engine | 1.1 s |
| `coiman-core`, as for a release | 69 s, and 40 s for the engine alone |
| For comparison, Coiman after a change in `find.rs`, not as for a release ([BASELINE.md](../../docs/cm-integration/BASELINE.md#builds)) | 12 s |

The program is small, so its times say little about one of Coiman's size. CM's own compiler, 22,000 lines of CM, is built again in 0.75 s with `--quick`.
The engine from nothing took 6 min 39 s.

## The other systems

| | What was tried | Size |
|---|---|---|
| Windows x64 | Built with MinGW and run in Wine: the tests of the engine, the window with typing and search, and `bench`. A letter in 99,000 lines took 2.0 ms in the middle and 3.8 ms for 99 of 100, next to other work, and one of 1,000 took 66 ms. Settings and the command list were tried there too. A terminal was not: in Wine a shell in a pseudo console ends at once, in the smallest program in C as well. The editor says so then | 59 MB, not stripped |
| Android x86_64 | In the emulator. Android 14: opening files, typing with the keyboard of the phone, scrolling. Android 9: what fingers do, as above, except a second tap, three that tap, and the edges; the keyboard of the phone stays open while a handle moves, the map, the command list, and a setting that is kept after a restart. With the project tree, on Android 9: the tree, its menu, renaming, deleting, and the search. With the terminal, also on Android 9: a shell, typing, scrolling, the menu, the row of keys, and Ctrl+C. There is nothing that could run a program in Rust, and it says that | 52 MB |
| Android ARM64 | Built only, before there were settings | 28 MB |
| macOS | Not tried. The scripts are written for it | |

`.github/workflows/cm-app.yml` builds it and runs the tests on a real Windows and a real Mac. It runs only when somebody starts it, which GitHub offers once it is on `main`.

On a screen that is narrower than 620 points, the tree or the search takes the place of the text, and a button shows it. On Android the editor shows the folder of the app, with two
files in it the first time, as an app may not read others, and a new text is saved there without a question.

The engine must not be built as an `rlib` besides the other two kinds. Cargo then leaves out `lto` without a word, and on Windows, where the linker finds less to leave out, all of
`coiman-core` was in the program: 106 MB.

## What it does not say

- Nobody compared it with Coiman's own window in the same way. Coiman's start in BASELINE.md, 78 to 88 ms until the first picture, was measured differently.
- Nobody used it on a real Windows, Mac or phone yet: see [the other systems](#the-other-systems).
- Screen readers can read it on Linux and Windows only. Coiman has that from egui on macOS too.
- Missing against Coiman's editor: [parts of what servers can do](#errors-and-suggestions), and much more.
- Rows are cut after 2,000 bytes on the screen. Without wrapping that is the line.

## What CM should get

- On Linux, Alt and a letter wrote that letter too. The fix is on CM's development branch, and until it is released `view.cm` leaves such letters out.
- It did not ask the linker to leave out what is never called. As one file the program had 113 MB instead of 27.6. CM does that since 0.24.13 (D-135).
- There is no way to say that a library is beside the program. `build.sh` does that too.
- A part that a program draws itself does not hear when a finger that stayed moves on. `touch.cm` follows the fingers itself for that.
- A closure that uses one field of a value keeps all of it, and the next change copies everything that they share. `|x| … ui.right_to_left …` for a row of the tree made each new letter
  copy the 16 MB with all letters, 11 ms each time. `Ui.paint_lines` in `std.gui` does the same: after 20,000 rectangles a straight line takes 0.25 ms, and a rectangle 0.0002 ms.
- A text field does not say `lost_focus` in the picture of Enter or Escape, though its description says so. Here that is `field.focused && ui.key("Enter")`.
- While a thread waits in `Listener.accept`, `Listener.port` waits too, maybe for ever.
- `cm build` cannot build the library in Rust. It has to be built first.
