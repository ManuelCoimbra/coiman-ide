# Plan: Coiman as a CM program with a Rust engine

**Status:** The trial (step 1) is done, and step 2 has begun. Each later step needs approval of its own ([DEC-030](DECISIONS.md#dec-030-cm-as-the-program-rust-as-its-engine))
**Last reviewed:** 2027-01-01

Until now Rust was the program and called small components in CM. This plan turns that round: CM is the program and holds most of the code, and Rust is a library for what
has to be fast or needs libraries that exist only in Rust.

Coiman stays as it is, and is developed further, until the new program is good enough to take its place. Nothing here changes a release.

## Who does what

| Stays in Rust, as the engine | Moves to CM |
|---|---|
| Text buffer, undo, and search in texts and across files | Windows, panels, menus, tabs, settings, themes, translations |
| Syntax trees and the colors from them | Drawing the text, keys, pointer, touch |
| Terminal, extensions in WebAssembly, spelling, formatters | Commands of the editor, Vim mode, Emmet |
| What needs Rust's libraries for Git and language servers | The project tree, building and running, the views of Git |

The eight components of `crates/coiman-cm`, and Vim mode, are CM already. In the new program CM calls them itself, without a border.

Rules for the border:

1. The engine has functions in C's form, and only one file in CM knows pointers.
2. A call gives everything that a picture needs. The engine never gives away whole texts for drawing.
3. Slow work happens in threads of the engine, which wake the window.
4. A panic in Rust becomes an error that is shown. Nothing that CM passes may reach wrong memory.
5. The engine knows nothing about windows. What `coiman-core` can do already is used, not written again.

## How much it is

Counted with tests, in lines: `coiman-core` has 87,200 and `coiman-ide`, the interface, 71,600. The interface cannot be translated: it is built on egui, and becomes a new
program on `std.gui`. About half of the core could be CM, as [CANDIDATES.md](CANDIDATES.md#how-much-of-the-core-could-move) says, but none of it has to move first. So the
interface decides whether this plan works, and it comes first.

## Steps

| | Step | It is done when |
|---|---|---|
| 1 | **Trial.** A small editor: [cm-app](../../experiments/cm-app/README.md) | Done: keys, start, size and building again are measured on Linux |
| 2 | **The platforms.** The trial on Windows, macOS and Android, with the engine built for each. Begun: it [runs](../../experiments/cm-app/README.md#the-other-systems) in Wine and in the emulator of Android | The same tests pass on each, and the trial was used on a real Windows computer and a real phone |
| 3 | **Screen readers** in `std.gui`. Built: Orca [reads and uses](../../experiments/cm-app/README.md#with-a-screen-reader) the trial on Linux. Left: Narrator or NVDA on a real Windows | A screen reader can read and use the trial on Windows and Linux |
| 4 | **The text view.** Folding, wrapped lines, map, errors and suggestions in the text, text from right to left, touch. Built: [folding and wrapped lines](../../experiments/cm-app/README.md#wrapped-and-folded-lines), [errors and suggestions](../../experiments/cm-app/README.md#errors-and-suggestions), and [the map, letters from the right, and fingers](../../experiments/cm-app/README.md#the-map-letters-from-the-right-and-fingers). Not tried on real devices yet | The tests of Coiman's editor have a counterpart that passes, and a key stays below 4 ms in 100,000 lines |
| 5 | **The frame.** Panels, command list, keyboard settings, settings, themes, translations. Built: [it uses Coiman's own files and words](../../experiments/cm-app/README.md#settings-keys-themes-and-words). Not tried on real devices yet | It reads Coiman's settings and themes as they are |
| 6 | **Working with a project.** Project tree, search in files, language servers, terminal, building, running, debugging, Git. Built: language servers in step 4, [the project tree and the search](../../experiments/cm-app/README.md#the-project-tree-and-the-search-in-all-files), and [terminals and running a file](../../experiments/cm-app/README.md#terminals-and-running-programs). Left: debugging, Git, and building a whole project. Not tried on real devices yet | Coiman itself can be developed in it for a week |
| 7 | **The rest.** Extensions, previews, the special views, the app for Android | Every entry of Coiman's list of features is there, or was left out by decision |
| 8 | **The change.** | A decision, after the new program was offered beside Coiman for a while |

Steps 2 and 3 come early because they can end the plan: if one of them fails, little was spent.

## When to stop

- A key takes longer than 4 ms in step 4, and it cannot be made faster.
- One of Coiman's platforms cannot be reached.
- The new program falls further behind Coiman instead of catching up.

What was built until then is not lost: the components in CM stay in use, and the engine is a layer over `coiman-core` that Coiman can ignore.

## Risks

| Risk | What is done about it |
|---|---|
| Two programs to look after for a long time | Coiman's core is shared, so that what is fixed there is fixed in both. The new program gets no features of its own before step 8 |
| `std.gui` lacks what egui has | It is developed with this program. The trial's list is in [its README](../../experiments/cm-app/README.md#what-cm-should-get) |
| CM is slower than Rust | The first versions of most components took 2 to 6 times as long, and were made faster. What stays too slow goes into the engine |
| People who know Rust but not CM | The engine stays Rust, and its tests need no CM |
| The engine is slow to build: 69 s after a change in the core, as for a release | Most changes are in CM, where building again takes about a second. For work on the engine a build without these optimizations can be added |
