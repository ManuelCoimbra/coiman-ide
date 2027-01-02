# Changelog

All notable changes. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Changed

- **Emmet runs on code written in CM**, a language of its own project. It does the same as before, and if it ever fails, the version in Rust
  takes over. Building Coiman needs nothing new.
- **So does reading CSS**: the colors shown in all files, the color picker, how specific a selector is, and font names.
- **And CSV and TSV files as tables.** A long one is filtered and sorted a little faster, and read a little slower: 1,000,000 rows take 0.08 s.
- **And stack traces**: putting wrapped ones back together, and finding their frames.
- **And the help for HTML, XML, JSX and Vue**: end tags, `=""`, suggestions, and the partner of a tag. Moving the cursor in long files is faster, as the
  file is only read when the cursor is in a tag.
- **And the rules of the project tree**: what folders and files are, which files go under which, and new files. Drawing the tree of a large folder takes
  less, as this is worked out once and not for every frame.
- **And the colors of languages without a grammar here**: Lean, Agda, Coq, APL, COBOL, HolyC and CM.
- **And the output of `dbg!`**: reading the values, and taking the calls out of code.

### Fixed

- **Suggestions of several lines**, such as `match` behind a value in Rust, go as far in as the line that they are written in. In files with Windows line ends the cursor
  is at the right place after them.
- **The end of a list in a pinned side bar is no longer under the bottom bar** (Extensions, and the others; the Agents panel too). The list took the
  margins around it for room of its own. [#3](https://github.com/ManuelCoimbra/coiman-ide/issues/3)
- **Run, and tests, in a Maven project whose `pom.xml` says its Java only as `maven.compiler.release`, or not at all.** Older Mavens, such as the one on Android, took it
  for Java 5, which today's Java refuses ("Source option 5 is no longer supported"). It is now the release the pom has, or else this computer's own Java.
- **Android: Run says when JavaFX or Java isn't set up**, and shows the page to install it, instead of failing later.
- **Android: JavaFX versions published without files for ARM work**, such as 21.0.2 to 21.0.10 and all before 17: Run gets those of the nearest
  version that has them, without a change to the `pom.xml`.
- **Messages about a run stay on a phone's screen**, and one no longer lies over another.
- **Home in the project tree scrolls to the project's row.** It was picked, but stayed out of view.
- **Typing in a long page or script with many `style="…"` or `fontFamily`** no longer waits for the font names. Finding them took 18 ms in a
  page with 1,000 such lines and 30 ms in a script with 4,000, after each key. It takes 5 ms now.
- **Undo and redo in a large file keep the colors and no longer stop the editor for a moment.** All of the file was read again after each, and letting go of
  what was known before took 0.15 s with 99,000 lines. Now only what is different is read.
- **Typing no longer stops for up to 20 ms now and then** when a change makes much of the syntax tree new. The old one is let go in the background.
- **Long files with much of them folded are fast again.** With 99,000 lines and all blocks folded, each picture took 50 ms, as each folded block was looked for in the
  list of all blocks. It takes 5 ms now.
- **The minimap no longer slows typing down.** All of its lines were colored again after each letter, which took about 5 ms. They now keep their colors, and get new ones
  in the pictures after it.
- **The filter of a table finds cells with a quote in the middle**: `a"b"` reads `ab`, and typing `ab` did not find it.

## [0.11.3] - 2026-12-26

### Fixed

- **Vim mode: text objects select while selecting.** `viw`, `vi(`, `va"` and the others only moved the cursor. A second one
  selects more, as does a count.
- **Vim mode: `p` over a selection keeps the text it replaced**, for the next `p`. It was lost. `P` keeps the register as it is,
  and lines over characters, or the other way around, go in as in Vim.
- **Vim mode: a very large count no longer ends Coiman.** `99999999999p` asked for more memory than there is. It says that the
  text would be too long now, and moving, undoing or searching stops when there is nothing more to do.
- **Vim and Helix mode: pasting lines in a file with Windows line endings** wrote broken ones (`\r\r\n`).
- **Vim mode: `.` repeats a change of a selection**, as after `vjd` or `viwcnew`, with as much text from the cursor on. It waited for
  more keys before.
- **Vim mode: `di{` over several lines** deletes whole lines, `aw` leaves the indentation, `da"` takes the space before the quotes if
  there is none after them, and the cursor is where Vim has it after pasting text of several lines.
- **Emmet: Tab after a line with thousands of brackets no longer ends Coiman.** An abbreviation has at most 10,000 bytes and 100 levels
  now.
- **Table view: a filter with a quote in it finds something.** In the file a quote in a cell is written twice, which the filter did not expect.
- **Style sheets: typing no longer ends Coiman** after a font name without its closing quote yet, like `font-family: "日本`, or a
  `\` at the end of a line. Font names are found while they are typed.
- **Thousands of `:is(` or `dbg!(` inside each other no longer end Coiman.** Deeper ones than 100 are left alone.
- **A YAML file with 254 or more levels no longer ends Coiman as it is opened**, nor do a Python file with hundreds of them, or
  files of any language nested thousands of times: JSON beside its tree, the outline, *Run* buttons, flowcharts and the checks for
  likely mistakes leave out what is nested too deeply.
- **Alt+Down with whole lines selected**, just before the last line, ended Coiman. They move to the end now.
- **`/**` before a function with letters like `ß` or `日` in its name or its parameters** ended Coiman.
- **An odd `.editorconfig` can't stop Coiman**: many `{a,b}` or `*` in one section took minutes and all the memory.
- **A broken Go coverage report** that names billions of lines no longer fills the memory.
- **`rgb(nan 0 0)` and `rgb(inf 0 0)` are not shown as colors.**
- **Finding the colors in a style sheet, a page or code takes less time.** It happens after each letter typed.
- **JSX, TSX and Vue: tags with a `>` in a value** like `onClick={() => save()}` or `v-if="a > b"` get their end tag, and suggestions go on
  after it. `</` took them for elements that were still open, and closed the wrong one.
- **JSX and TSX: `</` in the text of an element** closes it, as in `<p>hello</`, and tags typed there get their end. `useState<string>` and `a < b`
  are not taken for tags anymore.
- **CM files: colors of texts with expressions** like `"{names.join(", ")}"`, of raw texts, of texts over several lines, and of what comes
  after `/* a /* b */`.

## [0.11.2] - 2026-12-25

### Fixed

- **What you type right after the start goes into the right file.** While last time's tabs came back, each
  was in front for a moment, and a letter typed then went into that one. The tab that was in front comes
  first now, and the others around it.
- **The right tab is in front after a start.** It was the last one if the first had been in front, and
  another one if a file had been deleted meanwhile. A file opened with Coiman, as by a double click, was
  behind last time's tabs.
- **Closing Coiman while last time's tabs were still coming back** could forget the others, with their
  unsaved text.
- **Large projects open sooner**: the window waited until all folders near the top of the project, and
  those of `node_modules`, had been searched for Maven projects. That happens beside it now, and
  `node_modules` is left out.
- **A Maven module that was made later, or whose pom was broken for a while**, appears by itself. Before,
  it stayed away until Refresh.
- **Deleting with several cursors closed Coiman** when two of them deleted the same text, as with
  Ctrl+Backspace and two cursors in one word, or Backspace with two in one indentation.
- **Line numbers were wrong after a form feed**, a lone carriage return and a few rare characters: each
  counted as the end of a line, which it isn't for Git and compilers.

## [0.11.1] - 2026-12-24

### Fixed

- **Replace in files damaged files that were not open** when two matches touched, as with `a` in `aa` or
  the spaces of an indentation: from there on, the rest of the file was written twice. If you replaced
  something like that with an earlier version, check those files. Files open in the editor were right.
- **Android: Run of C, C++ and Rust files** built them and then said the program wasn't there. What
  Ubuntu's compilers make now runs inside Ubuntu.
- **Android: files in the device's own folders** are seen by Ubuntu's programs, such as compilers and
  language servers, when Coiman may read them.
- **Android: Run of a Maven project** shows what Maven is downloading. The first run could sit for
  minutes with nothing on screen.
- **The Welcome page on a narrow screen**: the tour's offer no longer draws over itself, and the tiles'
  lines break instead of being cut.
- **Android: scrolling the file tree** with a finger no longer drags a folder along with it. Move files
  with Cut and Paste from the long-press menu.
- **Cloning a private repository** asks for a user name and a token (on GitHub, a personal access token)
  when there is no credential manager to sign in, as on Android. It is kept for that repository's
  fetches and pushes.
- **Android: Git works in the shared storage** (Download, Documents). Git took no folder there for
  a repository, as they belong to Android's media user.
- **Clone takes a URL without `https://`**, as `github.com/owner/repo`, and GitHub's short
  `owner/repo`. Git took them for a folder.
- **Android: Settings fit a phone**: the environment variables and picture paths no longer push the window
  off the screen.
- **The Maven panel** stops saying "not downloaded" once a run or a build has downloaded it.
- **Android: the dock fits the screen** when a project adds views to it.
- **Android: no keyboard with nothing to type into** after the app was stopped with it up.

## [0.11.0] - 2026-12-13

### Added

- **Android: programs, language servers and windows**. The app's terminal has bash, git and Python, and
  `linux install java` (or `cpp`, `node`, `python`, or any Ubuntu package) brings the rest, from an Ubuntu
  kept in the app's folder. C++, TypeScript, Python and Java have their language servers on the phone,
  and programs that open windows (JavaFX, Swing, tkinter) show them in an **App window** tab, whose
  **Close** ends the program.
- **Android: a keyboard for code**, optional: brackets and symbols without changing pages. A row of keys
  (Esc, Tab, Ctrl, Alt, arrows) sits above either keyboard, and its last key changes between them.
- **Android: a page made for a phone**. The status bar, the navigation bar and the keyboard no longer cover
  anything, panels take the whole page, Back closes what is on top, long lines wrap, a finger scrolls the
  terminal, and text is copied from and pasted into other apps.
- **Android: the phone's keyboard types as in other apps**, with accents, suggestions and corrections (off
  in code, where they would change names; there is a setting). It comes once and stays, and opening a file
  no longer brings it up.
- **Android: long jobs go on behind a notification** when you leave the app, with a **Stop** button.
- **Android: nothing lost when the system closes the app**: unsaved text and the cursor come back.
- **Android: one window to set up languages**: what each downloads, the room it takes, the room left on the
  device, and a button to remove it (**Language: Set Up Languages**).
- **Android: files of other apps**: **Open with**, Share, and Android's own file chooser with its clouds.
  Saving gives the file back to the app it came from. The File Manager can also open the device's own folders.
- **Android: editing with a finger**: handles at the ends of a selection, a magnifier, a bar with Cut, Copy,
  Paste and Select all, and a tap with two fingers to undo.
- **Android: tablets**: a program's window opens beside the code, and a keyboard with real keys, a mouse or a
  trackpad work as on a computer.
- **Android: recent projects on the app's icon**, and a short vibration for each key of the code keyboard.
- **Android: less memory used**: language servers that aren't in front stop sooner when the device runs short
  or another app is in front, and Maven and Node.js have smaller limits.
- **Android: a new icon** that takes the launcher's shape, without the white square.
- **Wrapped lines keep their indentation**: they go on under the code they belong to, not at the left edge.
- **Run starts more languages**: HolyC, CURSED, Fortran, COBOL, Clojure, Lean, Nix, D, Nim, Julia, Scala,
  Groovy, Erlang, F# scripts, Raku, Tcl, Crystal and AWK, with the compiler or interpreter you have.
- **JavaFX applications without a `main`** are found and run, through JavaFX's Maven plugin in a Maven project.
- **Scripts and Settings**, a new extension: what a shell script deletes or overwrites, and what it would
  delete if a variable were empty; bash in a plain `sh` script; cron lines in words with their next run;
  `.env` and `appsettings` files side by side, with the value that wins and secrets hidden.
- **Convert Code**, a new extension: C, C++ and Rust to Assembly (also for ARM64, RISC-V and
  WebAssembly) and LLVM IR, Java and Python to bytecode, TypeScript to JavaScript, with each source line
  above what it became. C and C++ are also built both ways and run, to check they behave the same.
- **Colors for color blindness**: Settings > **Color blindness** shows errors, successes, warnings and
  changed lines in colors that can be told apart when red and green, or blue and yellow, look alike. The
  terminal's colors follow.
- **Letter and line spacing** for the code, in Settings > Editor.
- **Reduced motion follows your system**, and covers scrolling, switches and the turning ring.
- **Problems in every file**: **Check every file** in the Problems panel looks for problems in closed
  files too, through Coiman's own checks, the language servers and Cargo. A setting does it by itself
  when a folder opens and after a save.
- **More tabs in view**: Settings > **When tabs don't fit** scrolls the bar, makes the tabs narrower or
  puts them in more rows. The mouse wheel scrolls the bar, the file in front is always brought into sight,
  and a button lists every open tab while some are hidden.
- **Spelling**: dots under misspelled words in comments, sentences in strings, Markdown and plain
  text, with suggestions on a right-click or `Ctrl+.`. English comes with Coiman; other languages
  come from your computer. Off until you turn it on in Settings.
- **Mouse shortcuts**: any command can have a click of any button, or a turn of the wheel, with or without
  Ctrl, Shift or Alt. In Keyboard Shortcuts, **Change** has a box to click in.
- **Your own settings for a folder**: Settings > **This folder, only me** changes settings for the open
  folder alone and keeps them on your computer, out of the project.
- **Undo tree**: what you undo isn't lost when you type something else. **Edit: Show Undo Tree** shows every
  text the file has had since it was opened, and a click goes to one.
- **Tab groups**: tabs kept together under a name and a color, or only a color. They fold with a click
  on the name, move by dragging, and come back on the next launch. Right-click a tab, or use the Tabs
  commands.
- **Languages without a language server** get Coiman's own Go to Definition (the lines that
  declare the word, across the project) and completion from the file's words: the start of the
  language services milestone. Works on Android too.
- **Right to left, first part**: Settings > Look > Direction mirrors the window's edges (activity
  bar, rails, side bar, side panels), the title bar and the window's buttons, the explorer and
  the other side bar views, the tab strip, the menus, Settings, the Welcome page, the dock, the
  status bar, the right-click menus, the dialogs, the bottom panels, the Agents panel and the
  notebook. Automatic follows the interface language. In the editor, the cursor, the selection and
  clicks land on the letter they belong to on lines with right-to-left text. The Markdown preview
  lays out each paragraph, list and quote by the direction of its own text.
- **The interface in Hebrew, Arabic (Egyptian, Moroccan and Levantine), Urdu, Hindi, Japanese, Korean
  and Russian**: not read by native speakers yet, so corrections are welcome
  ([docs/TRANSLATING.md](docs/TRANSLATING.md)). The Agents panel is translated too, in every
  language. Moroccan (Darija) and Levantine Arabic were made from the Egyptian texts, mostly by rule.
  A computer set to Morocco's Arabic, or to Syria's, Lebanon's, Jordan's or Palestine's, starts in
  its own; any other country's starts in Egyptian.
- **The interface in German, Italian, Dutch, Polish, Czech, Ukrainian, Swedish, Turkish and
  Indonesian**: not read by native speakers yet either.
- **Keyboard shortcuts**: the list shows the commands' names in the interface's language, and its
  filter finds them by either name.
- **Settings in a tab**: in a right-to-left language the labels no longer run off the right edge, and
  the tab's name is translated. The gear brings the tab to the front; it used to open behind the file.
- **HolyC and CURSED**: colors, comments and Coiman's own completion and Go to Definition for
  `.HC`/`.HH` and `.💀` files.
- **Android terminal**: the APK can carry its own Linux system (bash, python, git), unpacked into
  `files/usr` on the first start; without it the terminal runs Android's `/system/bin/sh`.
  Target SDK 28.
- **Checksums for every release file**: each release has `SHA256SUMS-windows.txt`,
  `SHA256SUMS-linux.txt` and `SHA256SUMS-macos.txt`; the README says how to check a download.
- **What each platform can't do**: [docs/PLATFORMS.md](docs/PLATFORMS.md), for Windows, Linux,
  macOS and Android.
- **Extensions say where they work**: `coiman = "0.11.0"` (the oldest Coiman) and
  `platforms = [...]` in `plugin.toml`. One that doesn't fit isn't installed or loaded, and the
  Extensions view says why.
- **A soak test**: `scripts/soak.ps1 -Minutes 120` draws the whole window for that long while
  files are opened, edited, searched, saved and closed, and records memory, handles and threads.
- **The Android terminal's system** is built by a workflow of its own (Android bootstrap), from
  termux-packages for Coiman's folder.
- **The interface in French**, chosen in **Settings > Look > Language**, or taken from the computer
  when it is set to French.
- **Back** in extension panels: when a button or form in a panel (Architecture's Changes since,
  for one) replaces what it showed, **Back** shows the view before.
- **Issue forms** on GitHub for bugs and ideas, asking for the version, system and steps, and
  **Discussions** for questions and ideas to talk over.
- **Hebrew, Arabic, Urdu and Hindi text** shows, with the system's fonts (Segoe UI and Nirmala UI on
  Windows, the Noto fonts on Linux, the system's own on macOS), in the right order when right-to-left
  and left-to-right text are mixed, with brackets mirrored. In the editor, Arabic and Urdu letters
  join and Hindi's vowel signs sit on their letters; the cursor on such lines still goes by columns.

### Changed

- **Stability first**: 0.11 is about making what exists work every time, with new features beside it.
  The plan is in docs/STABILITY.md; the roadmap now has the next release in detail, the ones
  after it in order, and 1.0 by what it must meet rather than a date.

### Fixed

- **Linux and Android**: with a folder open, Coiman could redraw without end and use most of a processor
  core: reading a file counted as a change in the folder.
- **Android: Settings** no longer closes the app when a tall keyboard leaves little room, and the field you
  type in stays in sight above the keyboard (the same in notebooks, plugin panels, debugging and merges).
- **Java**: two projects open at once shared one index, and the second one's server could not start.
- An enlarged panel keeps its margins: its text no longer touches the window's edge.
- **CSS, SCSS and Less warnings** (unknown properties and the like) appear. The language server asked
  Coiman for its settings, got nothing usable and gave up checking.
- **Coiman's own tests** keep their settings and recent files in a temporary folder. They used to add
  their files to the recent list of whoever ran them, pushing the real ones off it.
- **Opening**: the Welcome page asked Git for your name and held the window until it answered, over
  a second the first time Git runs in a while. Git is now asked in the background.
- **Closing**: the window goes as soon as everything is kept. It used to stay until the language
  servers had stopped, up to half a second for each.
- **Page preview**: closing it keeps its web engine ready for five minutes, so opening it again
  shows the page at once. While the engine starts, the panel says it's loading.
- **Code with Hebrew or Arabic in it** always reads from the left, in the editor, the search results
  and the notebook: a comment that began in Hebrew had its `<!--` and `-->` swapped.
- **Choice lists and error messages** stayed in English in a translated interface: the indentation and
  encoding pickers, Clear Recently Opened, what undoing a file change says, and why something could
  not be run, opened, saved, installed or debugged. What plugin authors read stays in English.
- **About 250 labels and messages** stayed in English in a translated interface: the buttons beside
  the tabs (Hex, Table, Tree), the status bar (Read-only, Spaces), Git, the language server and
  debugger states, and more.
- **Live preview** left its address in the status bar after it stopped, in a translated interface.
- **Japanese text** stood higher than the rest of its line (with Windows' Yu Gothic font).
- **Long sessions slowed down**: every file opened left a drawing layer behind, so frames took
  longer the more files had been opened. Found by the two-hour soak test.
- **Closed files stayed in memory**: their colors, hints and checks were kept until Coiman was
  closed. Closing the tab now drops them.
- **Bottom panel tabs and the Run button** were in English in a translated interface (Problems,
  References, Output, Debug console, Terminal and the rest; "Current File"; REMOTES in Git).
- **Scrolling the editor with a finger** (phone app, touch screens): a finger dragged over the
  text started a selection, so only the scroll bar scrolled. Now a finger drags the text, which
  glides on when let go; a long press (half a second, still) selects the word and the finger
  then drags the selection; a tap places the cursor. A mouse selects by dragging as before.
- **The window offering a missing tool was much taller than its text**, and its text was English
  in every language.
- **A pack said "Installed" before any of its extensions was approved**: it now says to approve
  each, and at the end how many were installed. One extension missing from this copy no longer
  stops the rest from being offered.
- **Maven tests ran only with `mvn` on PATH**: the Test panel now uses the Maven the Maven panel
  finds (the project's wrapper, `mvn` on PATH, or the one Coiman fetched), and offers to fetch it
  when there is none. The fetched Maven is called by its path: Coiman found it in its own
  tools folder but wrote a bare `mvn`, which the shell couldn't find. `-Dtest=` is quoted, so
  PowerShell passes it whole.
- **Run Tests said "No tests in this file" in Java, Kotlin and C#**: it now runs the file's
  class through Maven, Gradle or dotnet, and finds tests written on the annotation's line
  (`@Test void adds() {…}`, `[Fact] public void Adds()`).
- **The page preview, missing beside a build from source**, now says the command that builds it.
- **English left in a translated interface**: about 380 more buttons, labels, hover texts and
  status messages showed in English whatever the language (bookmarks, macros, Git, Maven, the
  debugger, plugins, tests and others), and a few sentences joined English words into translated
  ones. All now follow the interface language, in all five. The checks now fail on interface text
  shown without `t!` or missing from a language (`scripts/i18n.py check`).
- **Architecture stopped on large projects on a busy computer** ("took longer than 2 s"): it now
  reads and follows imports in steps of a fixed time, not a fixed number of files (Architecture
  1.5.1).
- **Python through the Microsoft Store shortcut**: when PATH has Windows' `python.exe` shortcut to
  the Store before a real Python, Coiman passed it to extensions and tools, and they ended with
  exit code 9009. The shortcut is now passed over when a real one is found.
- **Typing after Run on a phone** went to the editor, not the program: the Run terminal now tells
  the Android port to bring up the keyboard for it, as a tap does (issue #2).
- **Vue and Svelte work again**: 0.8.0 lost them in a merge. `.vue` and `.svelte` files have their
  tags, attributes and Vue's directives suggested, their markup checked, tags closed, framed and
  renamed in pairs, indentation, Emmet, colors and font names shown, and Prettier or Biome to
  format them. The project tree knows their components, pages and build folders, and New offers
  both. In their scripts, the file's own words are suggested. Architecture follows their imports
  (Architecture 1.5.2). An apostrophe in a Svelte script's comment, which used to hide the braces
  after it from the checks, no longer does.
- **Vue and Svelte files are colored**; they were plain text. The markup, the script (JavaScript, or
  TypeScript with `lang="ts"`) and the style (CSS, Sass or Less) each have their own colors, and so
  does the code in `{{ }}`, `@click`, `:prop`, `{#if}` and the like. The language Doctor now says a
  file has colors whenever it does.
- **Scripts and styles in HTML files are colored**; they were plain text. `<script>` reads as
  JavaScript, or TypeScript with `lang="ts"`, JSON when it holds data, and `<style>` as CSS. Brackets in
  them get rainbow colors, and bracket matching passes over those in their strings and comments.

## [0.10.0] - 2026-12-06

### Added

- **The interface in other languages**: Portuguese (Portugal and Brazil), Spanish and Simplified
  Chinese, besides English. On the first start the language is the computer's; **Settings > Look >
  Language** changes it at once, without a restart. Menus, buttons, the Command Palette (which
  still finds commands by their English names), Settings and most panels are translated; messages
  in the status bar come later. Text not translated yet shows in English. How to fix or add a
  translation: [TRANSLATING.md](docs/TRANSLATING.md).
- **macOS** app, for Apple silicon and Intel (macOS 11 or later): a disk image and a zip with
  "Coiman IDE.app". It isn't signed by Apple yet, so macOS asks once before opening it (see the
  README). Shortcuts show as `Cmd` and `Option`, the window buttons are dots on the left, and
  programs run from it find Homebrew's tools and cargo even when it's opened from the Dock.
  Not used day to day on a Mac yet: reports of what doesn't work are welcome.
- A first Android app (APK) built from this repository: it opens Coiman from its own icon, and
  files can be edited and saved in the app's own folder. Built by `scripts/android-apk.ps1`; no
  programs, Git or terminal yet. See [ANDROID-APP.md](docs/ANDROID-APP.md).
- **Olive Console** theme: olive-green panels, khaki text and a mustard accent, in the style
  of early-2000s game menus and consoles. Buttons, windows, menus, cards and panels have
  raised edges. Text fields and pressed buttons are sunken, and separators are etched.
- **Green Terminal** and **Amber Terminal** themes, in a new Terminal style: one color in
  shades on black, the code font everywhere, square outlines, a faint glow on text and faint
  scanlines.
- More of the window to choose in Settings: **Window buttons** (flat, dots, circles, raised
  boxes or `[_] [#] [X]`, following the Style by default), on the right or the left, with or
  without the red close; **Tabs** (chips, underline, square or slanted folder tabs); **Scroll
  bars** (default, thin, wide or hidden); **Density** (compact, normal or roomy); and the text
  cursor's **shape** (line, block or underline), **blinking** and **width**.
- **Style** setting (`workbench.style`): the theme's own look, or flat, bevelled or terminal
  for every theme, in that theme's colors.
- Work on files that stopped half way is offered back on the next start: a copy, a move, a
  delete or a Replace in Files, with what was done and what wasn't. **Finish** it, **Put Back**
  what was done, or **Leave It**. Nothing is written over. Project Snapshots does the same for a
  restore stopped half way.
- A [website](https://manuelcoimbra.github.io/coiman-ide/), in English and Portuguese.
- What a folder can run, seen before trusting it (**See What It Can Run** beside the question, or
  **Workspaces: Show What This Folder Can Run**): Git hooks and settings, build and install
  scripts, tasks, editor settings, agents' hooks and servers, each with its file and line. Only
  read; nothing runs.
- Undo and redo of moves, renames and deletes, with `Ctrl+Z` and `Ctrl+Y` in the Explorer and the
  File Manager (**File: Undo Move, Rename or Delete**). Nothing is written over.

### Fixed

- A window that opens larger than the screen (the default size on a small screen, or a size
  saved on a bigger one) is maximized instead of running off its edges.
- Changes to files in a folder opened through a symbolic link are seen.

- Android: a program run with **Run** takes what is typed on the keyboard (Python's `input()`,
  say), shows it, and prints each line from the left edge. A port's terminal on pipes now does
  what a terminal would; `Started` has a `piped` field for ports that build it themselves
  ([#2](https://github.com/manuelcoimbra/coiman-ide/issues/2)).
- Extension commands, such as Class Diagram's, show in Search Everywhere's Commands, not only after `>`.
- Files and folders are asked for in Coiman's File Manager, not the system's dialog: Git: Clone
  and Maven: New Project choose their destination there (a new folder can be made first), and so
  do Save As, Add Folder to Workspace, the plugin, background, breakpoint, coverage, profile, log
  and hex pickers and path settings. **Reveal in File Manager** and **Properties** open Coiman's
  own views on every system; Android keeps its picker. The File Manager's **Reveal in File
  Explorer** is gone, so Coiman opens no system file manager.
- Folders take the icon pack's icons in the Explorer and the File Manager (Material Icon Theme,
  Catppuccin and vscode-icons): by name, open or closed, and the project's folder. A pack without
  them keeps Coiman's own folder, now in the color theme's colors (sources in its accent, tests
  in its green, output in its color for changed files).
- Catppuccin's icons follow the Catppuccin color theme in use: Mocha, Macchiato, Frappé or Latte.
- Icon themes installed in VS Code are in **Preferences: File Icon Theme** as they are, read from
  VS Code's extensions folder (VSCode Great Icons, VS Code Modern Icons). Icons drawn as PNG
  pictures or in `currentColor` (the theme's text color) are drawn too; font ones (Seti) are left
  out. **Import from VS Code** takes an extension's icon themes as well.
- Material Icon Theme is 5.41.0.
- Markdown from GitHub reads as it does there: HTML headings (`<h1 align="center">`) are
  headings, not plain lines; `<p>` and `<div>` are paragraphs of their own; the room between
  paragraphs, headings, code, tables and lists follows the text size, and nested lists and
  quotes no longer leave extra gaps.
- Windows 11's taskbar shows the icon in the theme's accent, not the program's blue one: each
  window gets Coiman's app id and that icon. The installer's shortcuts share the app id. A
  shortcut to the same program that was pinned or put in the Start menu by hand gets the app id
  too, so the pin and the running window are one button, and the accent's icon, from a copy
  beside the program (Windows 11's taskbar draws a pinned button blank when its icon is in the
  config folder). The pinned button changes as soon as the theme does. Where the program's
  folder can't be written, it keeps the program's icon; an icon someone chose is kept.
- Code Health says how many files it read and parsed (**Checked 12 files (9 parsed for
  complexity)**), so a folder with nothing to read isn't taken for a clean one.
- The Agents icon, menu item and command show only while the Agents pack is installed and its
  extension runs, rather than leading to "isn't running".
- Installing or updating an extension with a long description, changelog or list of permissions
  scrolls, with **Install** and **Cancel** always in reach; Language Servers, Language Doctor,
  MCP Servers, New Plugin and "A tool is missing" scroll too in a small window.
- Recent files follow what is done in Coiman: deleting a folder removes the files that were in
  it, and renaming or moving one takes them along, after a restart too.
- An extension's panel no longer says only "Nothing to show yet": shown empty, it runs the
  command that fills it for the open folder, and fills again a moment after files change. While
  it waits it says why: reading the project, no folder open, the extension not running, or which
  of its commands fill it.
- Maven projects: Project Metadata reads and edits `pom.xml` (name, version, description,
  licence, repository) and shows the Java version, the dependencies and the build plugins. Code
  Health lists `pom.xml`'s dependencies in its tree and says that it doesn't look up newer
  versions or audit them for Maven. Benchmarks says it doesn't run Maven benchmarks (such as JMH)
  instead of showing an empty history.
- Moving a folder with a file in use no longer copies it and removes part of the original: it
  stays whole where it was. Across drives, the original goes only once the whole copy is there.
- Windows: the taskbar icon takes the theme's accent from the start; it stayed blue until the theme was changed.
- The classic layout's title bar shows Coiman's own icon, in the theme's accent, instead of the old cog.
- The release's packaging finds the web engine's loader whichever Cargo builds it.

## [0.9.0] - 2026-11-29

### Added

- A commit asks first about what looks left from debugging: breakpoints in the code, debug prints,
  tests run alone, conflict markers (`git.ask_leftovers`).
- Macros outside Vim and Helix modes: record typing, keys and editing commands, replay them once,
  many times or to the end of the file as one undo step, save them by name as readable text
  (`macros.toml`, or a trusted project's `.coiman/macros.toml`) and run them by a key of their own.
- A terminal asks before pasting lines that would run by themselves or characters that don't show
  (`terminal.ask_before_paste`); what is pasted can no longer act on the terminal or end the paste
  early. Stray variation selectors count as hidden characters.
- [Help wanted](docs/HELP-WANTED.md): what needs trying or building on hardware, systems and
  programs the project doesn't have.
- Saving survives a crash, a full disk or a lost drive half way: the new text is kept until the
  file is whole, and offered back on the next start. A save no longer writes over a file another
  program has just changed, and a Save As that fails leaves the document where it was.
- Files between Coiman and other programs: copy or cut in the Explorer or the File Manager and
  paste anywhere, paste here what was copied elsewhere (a picture becomes a file), drag rows out
  to other programs (Windows), and drop files on a folder, a terminal or the editor. **Reveal in
  File Explorer**, **Open in Default Program**, **Open With…** and **Properties** on a right click.
- Commands typed in a terminal are colored where the shell leaves them plain
  (`terminal.highlight_commands`), with the theme's colors.
- Diagrams from the code (Code analysis pack): the function at the cursor as a UML activity
  diagram, as a sequence diagram of the project's functions it calls (followed across files, with
  its ifs and loops), and as a data flow diagram from its parameters to what it returns and keeps;
  and the project as a UML component diagram, its packages or folders with what each provides and
  requires.
- Testing Extras (Code analysis pack): mutation testing with cargo-mutants, mutmut and Stryker
  (surviving mutants listed and noted on their lines); property-based tests of proptest, quickcheck
  and Hypothesis with the failing example each shrank to; cargo-fuzz and Atheris targets with their
  crash inputs in hex and text, run again one at a time; and test environments, named sets of
  variables in `.coiman/test-environments.toml` whose secrets are read from the environment and
  never shown. It installs nothing: a missing tool is named with its install command.
- Web Extras (Web and APIs pack): a GraphQL explorer (the schema from a file or asked of the server,
  types and search, queries with variables and headers through curl, an operation written from a
  field, history without secrets); a WebSocket client through your Node 22 or Python 3 (text and
  bytes, each message with its time and direction); load and stress tests with k6, oha, hey, ab or
  wrk, results kept and compared, k6 scripts written from `.http` requests. Nothing connects before a
  button that names the host is pressed, and a load test of any host but this computer asks first.
- HTTP Client: `# @assert` lines check the status, headers, JSON, body and time of a response
  (✓ or ✗ under it, and a problem on the line), and **Run all** sends every request of a file with
  a summary.
- Data Viewers (Databases pack): CSV and TSV files as a table with each column's type, missing
  and distinct values, range and mean, filtered, sorted and in pages; line, bar, scatter and
  histogram charts of chosen columns, saved as SVG; Parquet read by your own Python (pyarrow or
  pandas); pickles never loaded without a warning and a yes; NumPy's `.npy` and `.npz` as slices
  with a heat map; and the PNG and SVG pictures your code saves, newest first, two compared.
- On Windows, a page preview in the editor (**Preview: Open Page in the Editor**): the live
  preview's page beside the code, in the system's web engine in a program of its own, with the
  engine's inspector (elements, styles, console, network, performance, accessibility). The page
  reaches only this computer; everything else is refused, and the preview says so.

- Build Insights (Code analysis pack): the project's build and cache folders by size (Rust's
  `target/` by profile, `node_modules`, `.next`, `dist`, `__pycache__`, `.pytest_cache`,
  `.gradle`, Maven and CMake builds; Python environments shown apart), cleaned with
  `cargo clean`, `--release`, `--doc` or `-p <crate>` after a yes; why cargo built each crate
  again (`cargo build -v` with its fingerprint log); and `cargo build --timings` read into a
  plot of units at once, the longest units, the total time and the jobs used.
- Project Status (Code analysis pack): one panel with the git branch, ahead and behind,
  uncommitted and untracked files, the last commit, and the languages with their file counts;
  outdated conventions (old Rust editions and `extern crate`, `setup.py` alone, npm's first
  lockfile format, old Node.js and Python floors, `.eslintrc`, Java 8, Gradle's `compile`, CI
  services that are gone) with what to use now; and structure suggestions (README, LICENSE,
  `.gitignore`, `.editorconfig`, tests, very large files and folders, code at the top, build
  output in git), each dismissable per project. Read again when a file is saved.
- Markdown preview: math (`$…$`, `$$…$$`, ```math) set with KaTeX's fonts, without a web engine;
  a **Copy** button on code blocks; task list boxes that tick in the text with a click, as an
  undoable edit; numbered footnotes with links both ways; GitHub's alerts; folding `<details>`;
  `<sub>` and `<sup>`; where a link leads, shown before it's clicked; and headings the Outline
  goes to brought into view. Pictures on the web show their address and **Load picture**: they
  are fetched, by the system's `curl`, only on that click, and kept in the config folder.
  Pictures outside the open folder are read only after **Show picture**. Other raw HTML shows
  as text.
- Code Review (Git pack): the folder's changes against a branch or commit, comments on lines
  shown above them in the editor (following their line as code moves), replies, resolving,
  a verdict, and the review as Markdown for a pull request. All on this computer.
- Infrastructure Files (Containers, remote and CI pack): Kubernetes manifests, Helm charts,
  Terraform and Ansible checked offline while typing (kinds and apiVersions, image tags, limits,
  Service selectors, duplicate keys and bad YAML; chart values used but not set and set but
  unused; undeclared references, unused variables and unclosed blocks; unnamed tasks, unknown
  play keys and missing includes and roles), a panel of the files and their problems, a
  dependency graph, and `helm lint`, `terraform validate` and `ansible-lint` when approved.
- API Docs (Code analysis pack): the project's API documentation with its own tool
  (`cargo doc`, pydoc or javadoc), one Markdown page from the doc comments in its files with
  links to the code, and a page of its dependencies with their versions and licences, read from
  `Cargo.lock`, `package.json`, `requirements.txt` and `pyproject.toml`. Both pages can be saved
  in `docs/`. Nothing is fetched from the network.

- Python Calls and Memory (Code analysis pack): how many times each function of a Python file
  is called (cProfile), and the memory each line holds with its peak (tracemalloc), with
  lines holding too much flagged.

- Benchmarks (Code analysis pack): runs `cargo bench` or `go test -bench`, keeps each run with
  its commit, flags benchmarks slower than a threshold, plots them over the runs, and compares
  any two runs.

- Project Metadata (Code analysis pack): the name, version, description, licence and repository
  in `Cargo.toml`, `package.json` and `pyproject.toml`, edited in a form and saved in place.

- Project Snapshots (Git pack): keep the whole open folder under a name, compare it with how it
  is now, with another snapshot or with another folder, and restore it all or a file. Kept by
  git in a repository of its own in Coiman's data folder, never in the project.

- For plugin authors: `coiman-plugin docs` writes a plugin's documentation from its
  `plugin.toml`, `coiman-plugin test` runs its `tests.toml` (commands, then what its panels,
  messages and status bar must say) with no window, and the Extensions view shows each
  plugin's call times.

- Architecture 1.3: **Architecture: Show Build Graph**: the project's own Cargo, npm, Gradle and
  Maven packages and how they depend on each other, with cycles.

- Terminal Commands 1.1: **Terminal: Run Routine...** runs the project's routines, named lists
  of commands in `.coiman/routines.toml`, one after the other in a terminal tab, stopping at
  the first that fails; a step `@name` runs another routine.

- SQL Databases 1.2: **Back up** the open database (SQLite, PostgreSQL, MySQL/MariaDB, SQL
  Server, through their own tools) and **Restore** one, after saying what it replaces.

- **Roll back** in the Extensions view: an update keeps the version it replaced, and one click
  puts it back (with what was granted to it), checked against its recorded hashes.

- The **Project Docs** extension (Code analysis pack): the project's Markdown documents, read
  without a build: an index with their titles and headings, the links between them as a graph,
  broken links and documents nothing links to, and documents older than the code they name.

- Code Health 1.5: the project's own settings in `.coiman/health.toml`: paths left out,
  findings allowed on purpose (each with why), and quality gates, shown in a **Gates** tab.

- Architecture 1.2: **Architecture: Changes Since...**: how the imports changed since a commit,
  tag or branch (new cycles, imports and files added and removed), through `git`.
- Architecture 1.1: **Architecture: Check Rules**: the imports that break the project's own
  rules in `.coiman/architecture.toml`: layers from the top down (none may import one above
  it) and rules naming what a part may not import, each with why.

- Code Health 1.4: in the Dependencies tab, **Changes since** a commit, tag or branch: the
  packages each lockfile added, removed or moved to another version since then.
- Code Health 1.3: dependencies the code never uses, in its Dependencies tab: crates a
  `Cargo.toml` names that no Rust file under it uses, and packages a `package.json` names that
  nothing imports and no script or tool's settings names.

- Code Health 1.2: a **Debt** tab with the `TODO`, `FIXME`, `HACK` and `XXX` notes in
  comments, by area and by age (from `git blame`), the months the ones still here were
  written, and each note, oldest first.

### Removed

- Running VS Code extensions left the releases until it works well: the Open VSX marketplace
  tab, the Node.js extension host with its webviews, and language servers taken from VS Code
  extensions (ESLint, Tailwind CSS, Stylelint, YAML, Pylance). They go on in the
  `vscode-extensions` branch. What only reads VS Code's files stays: themes from Open VSX,
  Import from VS Code (themes, snippets, languages), the compatibility report, the
  vscode-icons pack, `.vscode/launch.json` and VS Code's keys. The settings that turned them
  on (`plugins.vscode_extensions`, `plugins.marketplace`, `lsp.extension_host`,
  `lsp.extension_servers`) are ignored without a warning.

### Changed

- Coiman won't be submitted to Flathub for now: its policy rules out AI-written manifests and
  AI-prepared submissions (`docs/PUBLISHING.md`). The release's Flatpak bundle stays. The docs
  now also say the signed APT and RPM repository is online.

### Fixed

- An SVG picture naming another picture by its path made the preview read that file, and a path
  on another computer would have been contacted. Only pictures inside the SVG itself are read.
- What plugins put above lines (a review comment, an `.http` request's Send) no longer
  disappears when the file's language server answers or has nothing to say: the server's lenses
  and each plugin's are kept apart and shown together.
- A folder opened from the command line with `/` in its path (`coiman-ide C:/proj`) no longer
  loses what plugins put on its files' lines (a review comment, a request's Send above it): on
  Windows `/` and `\` now name the same file.
- Built-in extensions no longer offer **Roll back**: they come with the editor. The same
  version rebuilt now says "Roll back to the earlier 1.0.1 build", not "Roll back to 1.0.1".
- Installing a pack offers its extensions one after the other; **Cancel** on one now goes on
  to the next instead of skipping the rest. Updating an extension no longer offers the ones
  of its pack you left out.
- With the Agents extension missing, the Agents panel's edge reaches the bottom like the side
  bar's.

## [0.8.0] - 2026-11-26

### Added

- Code Health 1.1: a **Security** tab with code an attacker could use, each place with why:
  SQL put together from strings (injection), HTML made from data (cross-site scripting), C
  and C++ calls that can write past a buffer (`gets`, `strcpy`, `sprintf`…), and Rust's
  `unsafe`, saying which have a `SAFETY:` note.
- SQL Databases 1.1: **Compare…** lists what differs between the open database's tables and
  another's (a SQLite file, or a connection used before) and writes the SQL that makes the open
  one like it, in its dialect (SQLite tables are made again with their rows copied where
  `ALTER TABLE` can't). **Migrations** lists the project's sqlx, Diesel, Alembic and Flyway
  migrations and, with a database open, which have run or failed.
- Binary Size has a **Memory** tab for firmware (ELF programs): the memory regions from the
  project's `memory.x`, a linker script or a GNU linker map, how full each is and what sits in
  it, and each section with where it runs and where it's loaded from.
- Work by [MostafaXS1](https://github.com/MostafaXS1):
  - **The Open VSX marketplace**, a tab of the Extensions view beside Coiman's own extensions
    and packs: search, filters, and a page for each extension with its details,
    contributions, changelog and runtime status. open-vsx.org is reached through `curl`, only
    when the tab is used, and the first time the tab says what it contacts before anything is
    sent; pictures are kept on disk. `plugins.marketplace = false` removes it.
  - **VS Code extensions' code**, in a Node.js extension host with a `vscode` API shim
    (`plugins.vscode_extensions`, off by default). The first time, Coiman says what it means
    and asks; it runs for trusted folders only. Webviews open in your browser, served from
    127.0.0.1 under a secret path, only while open, with the extensions' own files only.
  - **Language servers from VS Code extensions** beside a file's own: ESLint, Tailwind CSS,
    Stylelint, YAML, Pylance and any extension that ships one; trusted folders only.
  - **Prettier and Biome** format web files, from the project or a VS Code extension.
  - **Sticky scroll**, a find box set inside the text area, a scrolling completion list with
    fuzzy ranking, and TypeScript taken from the project.
  - **The Agents panel**, reworked: a sessions rail beside the conversation when it's wide,
    and a floating sheet in the Dock layout.

- The Serial Monitor and Binary Size are now the Serial Monitor and Binary Size extensions of
  the Embedded and systems pack, each in a panel. Their built-in windows and code left the
  program. The Memory and Disassembly views stay built in (they belong to the debugger).
  - Serial Monitor: **Save log…** became **Open as text** (save it from the editor), and the
    lines sent before come back as **Send again** buttons rather than with Up and Down.
  - Binary Size: a program of hundreds of megabytes is read in steps, a page at a time, and
    only its headers, sections and symbol names are read. **Choose…** became a path in the
    open folder.
- Android is now the Android extension of the Mobile pack, in a panel, still through `adb`.
  Its built-in window and code left the program. **Install APK…** offers the APKs built in
  the project (`build/outputs/apk`) or a path in the open folder; logcat runs until **Stop
  logcat**, and shows the newest 10,000 matching lines.
- The Agents panel is now filled by the Agents extension of the Agents pack: running
  `opencode`, reading what it prints as it comes, its sessions, models and choices left the
  program. The editor keeps the panel itself (the conversation, the box you type in), as a chat
  view any extension can fill. Plan or Agent, Manual or Auto and the model are kept by the
  extension, so they're asked for again once.
- Shader problems while typing and Preview: Shader are now the Shaders extension of the
  Graphics pack; the preview is a panel. The editor keeps only what needs its OpenGL:
  compiling a GLSL shader for the extension, and drawing its `shader` block. naga (WGSL) left
  the program.
- Plugin API 0.7: the `serial` permission (`serial-ports`, `serial-open`, `serial-write`,
  `serial-set-lines`, `serial-close`, and the `serial-data` and `serial-closed` events);
  `read-bytes` and `file-size` for files that aren't text; `read-dir` gives each entry's
  size and when it changed; `log` blocks (many lines, only those in view drawn, each with
  its color and a file it links to), `plot` blocks and `shader` blocks (a GLSL program drawn
  live, with time and mouse); `compile-shader` has the graphics driver compile a GLSL shader
  (`shader-compiled` brings its log); `memory = <MB>` in `plugin.toml` for
  a plugin that needs more than 64 MB; `set-chat`, the `chat-action` event and
  `start-job-lines-with` for the chat view. Plugins built for 0.6 need rebuilding.

### Fixed

- The Agents panel's model list was empty until something was typed in its search box.
- A note opencode writes (a permission it turned down) starts on a line of its own, not run on
  from the reply.
- An extension's panel comes to the front when one of its commands runs, not each time it
  changes: a log that keeps coming (logcat, a serial port) no longer takes the bottom panel
  back from the Terminal or another tab.
- Tests that load a large extension no longer take minutes in a debug build: Wasmtime's
  compiler is built optimized there too.

## [0.7.0] - 2026-11-24

### Added

- SQL databases (SQLite, PostgreSQL, MySQL/MariaDB, SQL Server) are now the SQL Databases
  extension of the Databases pack, in a panel; a SQLite file opens in it from the Explorer.
  The diagram is drawn in the graph window. Its built-in window and code left the program.
  Connections used before aren't carried over from the old window (they held no passwords).
- Redis and MongoDB are now the Redis and MongoDB extensions of the Databases pack, each in
  a panel, still through `redis-cli` and `mongosh`. Their built-in windows and code left the
  program. Recent connections aren't carried over from the old windows.
- Plugin API: `password` and `multiline` form fields, `start-job-with` (environment variables
  for one run, the plugin's own folder), openers in `plugin.toml`, the document's
  `selection`; programs are also found where database clients' installers put them; a
  `table` block draws only the rows in view.
- The AppImage can be updated with AppImageUpdate: it carries where its updates are (the
  latest GitHub release), and each release has its `.zsync` file beside it.
- Windows setup program beside the zip: installs for you alone or for everyone, and the setup
  of a newer version replaces the older one in place.
- Scoop: install from each release's `coiman-ide.json`; `scoop update coiman-ide` finds newer
  versions. Coiman itself still never checks for updates.
- The release workflow is ready for winget, a signed APT and RPM repository, the Snap Store,
  the AUR and Flathub; each starts in a later release, once set up (`docs/PUBLISHING.md`).
- A new install starts light, in the new Coiman Light theme (the icon's blue on white), and
  in Coiman Dark only when the computer is set to dark mode; it follows a change of mode
  while running. **Follow system (light or dark)** in the theme picker goes back to that
  after choosing a theme. A chosen theme is never changed, and settings from before keep
  Coiman Dark.
- Remote debugging is now the Remote Debugging extension of the Containers pack, with a panel;
  the debugger still attaches gdb, restarts and ends the session. Its built-in window and code
  left the program. The Containers pack is all extensions now.
- Plugin API: `start-job-lines` (`job-line` events), `debug-attach`, `debug-console`;
  `write-file` makes the folders a file goes in.
- Remote folders over SSH and SSH terminals are now the Remote over SSH extension of the
  Containers pack, with a Remote panel; mirrors live in the extension's own folder. Their
  built-in window and code left the program; the editor still maps a remote folder's paths in
  build output and terminals to the mirror.
- Plugin API: a plugin's own folder (`data-folder`, `data-write`, `data-remove`, `data-rename`,
  `start-job-into`, `start-data-job`), `ssh-config`, `deleted` and `renamed` events; with no
  folder open, plugins' programs run in their own folder; a plugin's terminal output is read
  for problems.
- GitHub Actions is now an extension of the Containers pack, in a panel (runs, jobs and steps,
  the log of what failed, a failed step in its workflow file); re-running failed jobs asks
  first. Its built-in panel and code left the program. Plugin API: `open-url`.
- Docker is now an extension of the Containers pack, in a panel (containers, images, Compose,
  their actions, logs and shells in terminals); removing a container or an image asks first.
  Its built-in window and code left the program.
- The Web and APIs pack is all extensions now: **HTTP Client** (`.http` files through curl,
  environments, named responses, history and comparison, in a panel) and **OpenAPI** (a
  spec's endpoints and models, in a panel; an endpoint written to a `.http` file). Their
  built-in windows and code left the program; `.http` files are still colored.
- Plugin API: `set-code-lenses`, `now`, `random`, `environment-variable` (with a new
  `environment` permission) and `open-text`.
- Git Graph is now an extension of the Git pack, in a panel: the graph with its lanes, a
  commit's files, cherry-pick, revert, a branch, interactive rebase, compare, merge, rebase
  onto, and worktrees. Its built-in window and code left the program; the Merge Conflicts
  window stays in it, and the extension opens it.
- Plugin API: `commit-graph` panel blocks (lanes drawn by the editor, a right-click menu),
  `button` and `line-break` form fields, `open-compare-diff`, `copy-text`,
  `show-merge-conflicts`, `open-folder`; programs plugins run never open an editor.
- Git Tools is now an extension of the Git pack (search history, submodules, hooks,
  `.gitignore` rules) with a panel and a tab for each, instead of a window; its built-in code
  left the program.
- Plugin API: `form` panel blocks (text fields, check boxes, choices and buttons; a press sends
  `form-submitted`), `open-commit-diff`, `rename-file`, `set-executable`; programs plugins run
  never wait on a Git password prompt.
- Code Health is now an extension of the Code analysis pack (secrets, complexity, duplicates,
  undocumented items, dependencies with their tree in the Explorer, licences, audits) with a
  panel instead of a window, and Project: Generate Overview comes with it. The built-in window
  and its six analysis modules left the program; complexity stays in the editor, which plugins
  ask through `syntax-functions`.
- Plugin API: `links` and `rows` panel blocks, `run-in-terminal`, `show-markdown`,
  `syntax-functions`; an approved `python` is the project's interpreter.
- Architecture is now an extension of the Code analysis pack (the dependency graph, by file or
  folder; cycles, most used and unused files in a panel; the impact of the current file),
  drawn in the same graph window as the class diagrams, and read in steps. The built-in
  window and its code left the program.
- Packs: what goes beyond editing comes in packs by kind of work (Web and APIs, Databases,
  Containers/remote/CI, Embedded and systems, Mobile, Graphics, Code analysis, Git, Agents,
  Terminal extras), installed from the Extensions view. A pack that isn't installed adds no
  commands, windows, panels, lenses or background work. New installs start with none; settings
  from before keep every pack. A project can pick its own with `[packs] installed`.
- Extensions that come with Coiman: new features ship as extensions that nothing runs until
  you install them (Extensions view, **COMES WITH COIMAN**), so Coiman stays as light as you
  keep it. The first is **Terminal Commands**: commands run in a shell are kept (with the
  shells' own history files read too); **Ctrl+Space** in a shell suggests, for the line being
  typed, commands run before, the project's, and paths; **Terminal: Search Command History...**
  and **Terminal: Run Project Command...** (`package.json` scripts, Makefile targets, `justfile`
  recipes, Taskfile and Deno tasks, Cargo commands).
- **Class Diagram**, an extension that comes with Coiman: the project's classes, interfaces,
  enums, structs and traits as an interactive UML class diagram, read from the code (Java,
  Kotlin, C#, TypeScript, JavaScript, C++, Swift, Dart, Scala, PHP, Python, Rust, Go), for the
  whole project or the file in front, with export to SVG, Mermaid and PlantUML.
- Plugin API 0.6: graphs drawn by the editor (`show-graph`), work in steps (`continue-later`),
  pick lists, the `terminal` permission (`terminal-command` and
  `terminal-suggest` events, `active-terminal-line`, `terminal-type`, `shell-history`),
  `read-dir`, `workspace-path`, and each plugin's own storage. Plugins built for 0.5 need
  rebuilding.
- Git Tools, one window with four tabs. **Search History** finds commits by message, author,
  file, or a change that adds or removes a text (`git log -S`, or `-G` for a regular
  expression), with the matching lines; **Submodules** shows each one's state and fetches,
  moves to the newest commit, adds and removes them; **Hooks** creates, edits, turns off and
  on, and runs them; **.gitignore** shows what each rule hides, why a path is ignored, and what
  a new rule would hide before it's added.
- OpenAPI and Swagger files (JSON or YAML): `OpenAPI: Show Endpoints` lists the endpoints by tag
  and the models; an endpoint opens as a request in a `.http` file beside the spec, with an
  example body made from its schema.
- HTTP client: `.http` and `.rest` files (JetBrains' and VS Code's format) get ▶ Send and
  Copy as curl above each request, sent through `curl`, with variables, environments,
  values from earlier responses, a history of responses and a comparison of two.
- `Serial: Open Monitor...`: a board's serial port (speed, format, DTR/RTS), what it prints as
  text with times, hex or a plot of its numbers, sending lines with a chosen ending, and
  saving the log. A named pipe or FIFO can stand in for a board.

### Fixed

- Switching Windows between light and dark mode while Coiman ran brought back egui's own
  colors, spacing and font sizes in place of the theme's.
- A floating sheet (Extensions, Explorer…) whose content no longer fit, when the bottom panel
  opened, drew the rest over the panel; it stays inside the sheet.
- An extension's panel tab keeps its name as written ("HTTP Client", not "Http client").
- An extension installed from the copy that comes with Coiman shows **Update…** when that copy
  changed (rebuilt for a newer plugin API) even with the same version, instead of stopping
  with "built for an older plugin API".
- CI's Android build check again: the clipboard crate the Agents panel uses is left out on
  Android.
- Linux packages: `build-rpm.sh` runs again (it had lost its executable bit).

## [0.6.0] - 2026-11-21

### Fixed

- Agents: works with older opencode releases too (1.19, which has no `--standalone`): new
  chats, sessions reopened, and Manual really asks there (edits and commands it can't ask
  about are turned down, and the panel says so). No console window flashes on Windows.
- Folders are watched the whole tree at once again on Windows and macOS (one at a time stays
  for Linux), so changes deep in folders not yet listed are seen.
- Linux startup with a large folder: folders are watched as the Explorer lists them instead of
  all at once before the first frame (a contributor's change).
- Terminal: programs that ask for the mouse get it (TUIs); Shift still selects. Equal padding.
- Open VSX: `.vsix` packages unpack with `unzip` on Linux and macOS.
- The Python REPL's Jupyter kernel didn't see `jupyter_client` installed with `pip --user`.
- The "Tests at once" tooltip had long runs of spaces inside it.

### Added

- SQL Server in the Database window, through `sqlcmd` (LocalDB found by name). `Database:
  Redis...` (keys, values, time to live, a console, through `redis-cli`) and `Database:
  MongoDB...` (collections, documents found by filter, edit, add, delete, scripts, through
  `mongosh`).
- Shaders: GLSL, HLSL and WGSL files are colored. GLSL problems come from the graphics
  driver and WGSL problems from naga, while typing. `Preview: Shader` draws the active
  fragment shader live (Shadertoy and The Book of Shaders uniforms, WGSL through naga).
- `Build: Analyze Binary Size...`: what takes room in a program, library or object file (ELF,
  PE, Mach-O, COFF): symbols grouped by crate or namespace, symbols, sections, flash and RAM
  for embedded programs, and what changed since it was last analyzed.
- `Agents: MCP Servers...` (also a button in the Agents panel): the MCP servers opencode
  gives the agent, for this project (`opencode.json`) or every project
  (`~/.config/opencode/opencode.json`): add a program or an address, edit, turn on and off,
  remove, and ask opencode which it reaches. Only the `mcp` section of the file changes.
- **Agents** panel (from a contributor): drives the `opencode` program installed on this
  computer, with sessions, models, context chips and a working set; it asks before acting
  (Manual) unless switched to Auto. `workbench.agents_enabled` hides it.
- Settings can open as an editor tab (`workbench.settings_in_tab`).
- **Sticky scroll** (`editor.sticky_scroll`, off by default).
- Jupyter notebooks: `.ipynb` opens as cells, run in a Python kernel, with printed text,
  values, errors and plots; saved back keeping what Coiman doesn't edit.
- `Android: Devices and Logcat`: devices through adb, logcat filtered by level, text and app,
  stack frames in the project as links, a shell, and APK installs.
- `Docker: Show Containers, Images and Compose`: containers (start, stop, restart, remove,
  logs, shell), images (remove) and the project's Compose services (up, down, build, logs).
- PlantUML preview: ```plantuml blocks in Markdown and `.puml` files, drawn by a PlantUML
  jar in the config folder's `tools/plantuml` or a `plantuml` program.
- `Remote: Run Command There...`: errors and warnings it prints go to Problems and link to
  the files here, from remote absolute or relative paths.
- Remote folders: deletes and renames go there too; `Remote: Open Terminal There` and
  `Remote: Run Command There...` work in the remote folder.
- `Remote: Open SSH Folder...`: a folder on another machine, mirrored here over ssh and tar;
  each save goes back. `Remote: Download Folder Again` refreshes it.
- `Architecture: Show Flow of Function at Cursor`: the function as a Mermaid flowchart (ifs,
  loops, returns, breaks), opened with its preview.
- `Project: Show Session Statistics`: active time per project and day, kept on this
  computer only.
- `Project: Generate Overview`: a Markdown page about the open folder (languages, lines,
  folders, largest files, build files, Git), opened with its preview.
- Find in Files' **Doc** switch, and `Search: Find in Documentation`: only documentation is
  searched (doc files, and doc comments in code).
- Code Health's **Undocumented** tab: public items with no doc comment, in Rust, Go, Python,
  JavaScript and TypeScript, each a link to its line.
- `Terminal: New SSH Terminal...`: pick a host named in `~/.ssh/config` and get a terminal
  running `ssh` to it; the tab stays open after ssh ends, with its last words.

## [0.5.0] - 2026-11-16

### Fixed

- A plugin's `list-files` returned build output and ignored files in a folder that isn't a
  Git repository; it now lists what Quick Open lists.
- In the Dock layout the editor (and the side bar) touched the window's left edge while
  keeping a gap on the right; both sides now keep the same gap.
- `[symbols]` in settings no longer reports each of its names as an unknown setting.
- Turning `editor.font_ligatures` off works again: egui itself draws a font's ligatures, so
  Coiman's own drawing of them is gone, and off now keeps the characters apart.
- The terminal types what an input method composes, and the input method's window follows its
  cursor.
- On a touch screen, a tap in the editor places the cursor, and the tap that opens the command
  palette (or Explorer's New File and Rename) no longer closes it at once.
- After a theme change, the colors a language server gives (functions, types) kept the theme
  before's until the file changed; they now follow the new theme at once.

### Added

- `Plugins: New Plugin...` makes a plugin folder from a template (a command and status bar
  item, a panel, or problems on save) that builds as it is. `Plugins: Start Dev Mode` builds
  the open plugin folder, loads it, and builds and loads it again on every save.
- `Debug: Remote (gdbserver)...`: debug a program on another machine with gdb. Over ssh,
  Coiman starts gdbserver there (copying the program first with scp if asked) and carries its
  port here; or gdb connects to a gdbserver already running. Kept per project.
- Breakpoint groups: right-click a breakpoint in BREAKPOINTS to put it in a group, new or
  one there is; a group's box turns all its breakpoints on or off at once. Groups are kept
  with the breakpoints and in exports.
- Tests at once: the Testing view's **At once** (and `[testing] parallel`) sets how many tests
  each runner runs at the same time, from one at a time up; the view says which runner is
  running and how many are still to go.
- `Testing: Review Snapshots`: insta's pending snapshots, each as what changed, to accept or
  reject one by one or all at once; in a Jest or Vitest project, Update Snapshots runs its `-u`.
- The Testing view's Timeline: each test as a bar as long as it took, in the order they ran.
- Source Control's Repository picker: in a workspace of several folders, Git follows the one
  chosen.
- Database connections can be named; the profiler shows time (ms) beside each share.
- Settings > Terminal > Environment variables: `[env]` without opening the file.
- Workspaces with more than one folder: Add Folder to Workspace in the Explorer, each folder a
  tree of its own and searched by Quick Open and Find in Files; `.code-workspace` files open.
- The Welcome page greets you by name (`workbench.greeting_name`, else your Git name).
- Git worktrees from the Git Graph (list, add, open, remove), and a GitHub Actions panel
  (runs, jobs and steps, the failed log, re-run, the failed step in its workflow file),
  through `gh`.
- Code Health, **Dependencies**: the lockfile tree (Cargo, npm, Poetry, uv), packages pinned
  at more than one version, what's out of date (major, minor or patch), and Update or Remove
  through the package manager.
- A project's own keybindings (`.coiman/keybindings.toml`) and environment variables (`[env]`
  in settings, for terminals, Run and tasks); `editor.font_ligatures_off` leaves chosen
  ligatures out; the PROFILE panel compares a profile with the one before.
- **PostgreSQL and MySQL/MariaDB** in the Database window: Connect, then tables, results,
  diagram and query plans as for SQLite, through `psql` and the `mariadb`/`mysql` client.
- **Profiling**: Run: Profile Current File (py-spy for Python, perf on Linux) and a PROFILE panel
  with a flame graph and the hottest functions; Profile: Open Profile File reads collapsed
  stacks or perf script output.
- **Git Graph**: every branch's commits drawn with their branches and merges; a commit's files;
  cherry-pick, revert, a branch at a commit, and interactive rebase (reorder, reword, squash,
  fix up, drop) from a commit's menu.
- **Font ligatures** for code fonts that have them (`editor.font_ligatures`).
- **Coiman High Contrast** themes, dark and light.
- The minimap draws the code in its syntax colors.
- Git Graph: compare a branch with the current one, merge it, or rebase the current branch
  onto it; in Merge Conflicts, a result to write by hand.
- For ports (the Android build): `coiman-ide` is a library too, with hooks to run programs
  another way, add to the status bar, hear of taps in the text, and find the selection, so a
  port needs no edits to Coiman's source; its file dialogs and terminals go through hooks too. CI checks the
  Android build. See [docs/PORTING.md](docs/PORTING.md).
- **Merge Conflicts** window: each conflict side by side, settled by taking current, incoming
  or both; mark files resolved, then continue or abort the merge, cherry-pick, revert or rebase.

## [0.4.3] - 2026-11-14

### Added

- Terminal: Ctrl+click on `file:line[:col]` in the output opens the file there; profiles
  (the shells found, and `[[terminal.profiles]]`) from a ▾ beside +; a split showing two
  terminals side by side (`Ctrl+Shift+5`); the shells open at closing start again next
  time, in their folders (`terminal.restore`).
- The color theme picker shows a theme the pointer rests on for a second, without choosing it.
- The log says how long starting took, and names any step of it that took 50 ms or more.

### Changed

- `editor.smooth_scrolling` off makes the mouse wheel move the text at once, three lines a
  notch, as VS Code does; before, it only stopped keys from gliding.

### Fixed

- Linux: opening a project with tens of thousands of folders (an Android SDK, `vendor`)
  could hold the window up for many seconds while it was watched for changes; that now
  happens in the background.
- A maximized panel left a strip of the editor at the top.

## [0.4.2] - 2026-11-14

### Added

- **Run History**: test runs with what broke, was fixed or got slower since the run before,
  flaky tests (passing and failing by turns), and builds, checks and runs with their first
  error. Failed Cargo tests can be run again on their own.
- `docs/SPEC-COVERAGE.md`: each item of the feature specification, done, partial or missing.
- **Database** window: query plans (Explain, Ctrl+Shift+Enter) with full table scans and
  temporary sorts marked, each table's indexes, and a diagram of the tables and their foreign
  keys, which also copies or previews as a Mermaid `erDiagram`.
- **Minimap** in place of the scrollbar (`editor.minimap`, off by default).
- A **right-click menu** in the editor: go to, rename, quick fix, format, undo and redo,
  clipboard, comment.
- **30 bundled color themes**: Catppuccin, Dracula, GitHub, Gruvbox, Nord, One Dark Pro and
  Tokyo Night (all MIT).
- **File icon packs**: Catppuccin and vscode-icons beside Material (Preferences: File Icon
  Theme), and SVG icon themes from VS Code extensions.
- **Themes from Open VSX**: search and install color and icon themes from open-vsx.org,
  fetched with `curl`; only the themes are kept.
- The logo, in the window and as the taskbar icon, takes the color theme's accent.
- **Maximize Panel**: the terminal (or any panel) fills the editor's room, and restores.

### Changed

- Less space around the line numbers.
- Settings fits narrow windows and phones: the category buttons wrap, and each option goes
  under its description when there's no room beside it.

### Fixed

- A theme whose focus border is nearly its background (Nord) hid what's drawn in the accent,
  such as the Welcome page's icons: the accent is now the first theme color that stands out.
- A theme file with a comment between a trailing comma and the closing bracket (Tokyo
  Night Light) didn't load.
- Linux, Wayland: the taskbar showed a default icon when Coiman ran from the AppImage or the
  tar.gz without installing, since Wayland takes a window's icon only from its launcher
  entry. It now adds its own entry and icons under `~/.local/share` when none is installed.
  In the Snap the window's app id now matches the launcher snapd installs.

## [0.4.1] - 2026-11-14

### Added

- **Code Health** window: secrets left in files (shown masked), each function's complexity,
  duplicate code, the dependencies' licences, and `cargo audit` / `npm audit` results.

### Changed

- An Android build of Coiman (an APK that runs its tools through Termux) keeps Android's own
  picker for Open File and Open Folder, since only it grants access to what's picked.

### Removed

- The on-screen keyboard and the Termux:X11 guide added in 0.4.0. Coiman on Android is an APK
  with Android's keyboard and its own keyboard button, so a second keyboard only got in the
  way. Touch sizes are now off unless asked for.

### Fixed

- The dock sat off the middle of the bottom strip when no panel was open (noticeable at 125%):
  the editor and side bar no longer leave a gap of their own above it.

## [0.4.0] - 2026-11-14

### Added

- The Markdown preview draws ```mermaid blocks (flowchart, class, sequence, state, ER and more) with
  merman, matching Mermaid's look without a browser; `.mmd` files preview too.
- The Architecture window's Mermaid export groups files by folder, escapes names Mermaid would
  read as syntax, marks tests green and cycles red, and falls back to the folder graph past
  Mermaid's 500-arrow limit. **Preview Mermaid** shows the diagram in a Markdown draft.
- Files and folders can be dragged onto a folder in the Explorer (or the project row) to move
  them there, with open tabs following and name conflicts reported.
- Dragging a tab works like a browser: the tab follows the pointer and the others slide aside
  to show where it will land. Dragged off the bar, a card follows the pointer, and over the
  right half of the editor a band says it will open beside the current file.
- **Replace in files** (`Ctrl+Shift+H`) opens the search sheet with its replace row, and
  Search Everywhere has a **Replace…** button that takes what was typed along.
- Movable panels: the panel's ≡ menu puts it at the bottom, at the right or in a window of
  its own (dragged to the editor's bottom or right edge, it docks there again). The side bar
  can go right of the editor. Positions, sizes and a pinned sheet are kept with the session;
  **View: Reset Layout** puts everything back.
- Linux packages for x86_64 and ARM64: deb, rpm, AppImage, Flatpak, Snap, Arch PKGBUILDs
  (from source and prebuilt) and a tar.gz with install and uninstall scripts. Each installs a
  launcher with the icon and the file types it opens, and CI installs and starts each one on
  Debian, Ubuntu, Fedora, openSUSE and Arch before a release. See `docs/INSTALL-LINUX.md`.
- `coiman-ide --version` prints the version.
- A File Manager in place of the editor, with one or two panes, tabs, bookmarks, a preview,
  sorting and filtering. It copies, moves, renames and deletes with open files following,
  and drags and the clipboard work with the Explorer. Open File and Open Folder now choose
  with it instead of the system's dialog.
- On Android in Termux (with Termux:X11): an on-screen keyboard made for code, whose button
  cycles OFF, ON and AUTO (`workbench.soft_keyboard`, kept between runs). AUTO shows it while
  typing and hides it while a hardware keyboard is used. It comes with larger touch sizes
  (`workbench.touch`) and the phone's storage and Termux's home in the File Manager. See
  `docs/ANDROID-TERMUX.md`.

### Changed

- One search button: the dock's magnifier is gone, as it did what the top bar's search box
  does. `Ctrl+Shift+F` still opens the search sheet.

### Fixed

- The buttons at the right of the tab bar (Hex, Preview…) sat higher than the tab names in the
  Dock layout; they're centred on the bar as drawn now, at any interface scale. Settings with a
  choice (Font, Keyboard mode and others) show their value at the right edge with ▾, like
  Color theme, instead of left-aligned in a wide drop-down.
- The dock's icons line up and its open-tool dot no longer sits squeezed on the tile's edge.
- The Explorer's type badges follow each language: C, Rust and Go structs show S, not C;
  headers with only functions, typedefs and type aliases show no type.
- Classic layout: clicking the open tool's icon hides the side bar, and that is remembered.
- Up and Down move by rows on screen when lines wrap or folds hide some, keeping the column,
  instead of skipping a wrapped line's rows or landing in a fold. Typing on an empty line
  inside a block starts at the block's indentation.
- The bottom panel's tabs no longer run under its buttons: they scroll sideways in the room
  the buttons leave. The status bar's right side keeps what fits, by priority (line and
  column first), instead of running over the left side.
- The error count drops as errors are fixed: what a cargo check, a run or a test run said
  about a file stops counting once the file is edited, and counts again at the next run.
- Git: branches pushed by others appear in Checkout after Fetch or Pull (as `origin/name`),
  and picking one makes a local branch that tracks it. Fetch and Pull drop branches deleted
  on the remote. The branch label shows only what there is to pull (↓) and push (↑).
- Renaming or moving an open file with unsaved edits no longer says it changed on disk, and
  saving writes to the new name. A change on disk now counts only when the file no longer
  holds what it held when last read or saved.
- Mermaid diagrams too big for merman's default layout budget (a project's folder graph)
  draw instead of showing their text.
- Deleting many files or folders no longer freezes the window: the work runs in the
  background, unsaved tabs under the deleted paths are saved first, and the status bar
  reports how many items went to the Recycle Bin.
- New File and New Folder make the item in the selected folder (or the selected file's
  folder) from the Explorer's header and a folder's own New menu, not always in the project
  root.
- Shift+Tab outdents the caret's line, or every selected line, as Tab indents them.

## [0.3.0] - 2026-11-08

### Changed

- The last traces of the old name, Rust Code, are gone:
  - `PRIVACY.md` names Coiman IDE and its folders.
  - The publisher's tool is `coiman-plugin` (was `rcplugin`).
  - The plugin API is `coiman:plugin@0.5.0`. Plugins built for the old package are told to
    rebuild; registry signatures made before the rename are still accepted.
  - Built-in extensions are `coiman.*`, keeping their on/off choice and permissions.
  - Command ids are `coiman.*`. Keybindings saved with `rustCode.*`, `rustcode.*` or
    `rust-code.*` still work.
  - Development variables are `COIMAN_TEST_PANIC`, `COIMAN_REPAINT_LOG` and `COIMAN_VIM`.

### Fixed

- The Debug view's floating scroll bar covered the remove buttons of breakpoints.
- A debugger that quit before starting ended the session without saying why.

### Added

- Debugging: function breakpoints, exception breakpoints (the debugger's own filters, such as
  C++ throw and catch in gdb), data breakpoints ("on change" beside a variable; gdb through its
  watchpoints), export and import of breakpoints as JSON, and Debug: Attach to Process with
  gdb, CodeLLDB, debugpy, js-debug or Delve. Breakpoints are kept per project between runs.
- `scripts/tidy.ps1`: frees the space old builds leave in `target/` (it reached 38 GB here).

## [0.2.0] - 2026-11-08

### Changed

- The project is a workspace of `crates/coiman-core`, `crates/coiman-ide` and `crates/rcplugin`,
  with plugins in `plugins/`. Core modules and app files are grouped in folders by area.
- Docs split: features in `docs/FEATURES.md`, the layout in `docs/ARCHITECTURE.md`.

### Fixed

- Workspace trust: a file not created yet in a trusted folder counted as untrusted when the
  folder's path was written another way (a junction, `..`, or a Windows short name such as
  `RUNNER~1`).

### Added

- The Database window for SQLite: tables, views, columns and foreign keys, SQL with a result
  grid per statement, history, and running a `.sql` file or selection against it.
- The Architecture window: the project's dependency graph by file or folder for eight languages,
  import cycles, the most used and unused files, the impact of a change (files and tests),
  SVG export and Mermaid copy. Commands: Architecture: Show Dependency Graph, Architecture:
  Impact of Current File.
- MIT license, contributing guide, this changelog, and CI on Windows (format, clippy, tests).
- The Dock layout, now the default (`workbench.ui = "dock"`): tools in a dock at the bottom,
  opening as sheets over the code that can be pinned beside it; open files as cards; the
  bottom panel as a floating card; a new top bar with the icon as the menu and Run, its target
  and Debug in one pill. Islands and Classic remain as settings.
- Settings with section pills, rows on cards and switches; a restyled command palette.
- Transitions: the lit file card and the dock's dot glide, sheets slide in, a tool's content
  slides in when it changes. They follow the reduced motion setting.

## [0.1.0] - 2026-11-07

The first version, as Coiman IDE (it began as Rust Code on 2026-10-24).

### Added

- **Editor**: rope buffer, multiple cursors and column selection, find and replace, folding,
  outline, smart selection, Vim and Helix modes, indentation by each language's blocks, tags and
  quotes closed as you type, Emmet, snippets, bookmarks, split panes, local history, auto save.
- **Languages**: tree-sitter and syntect highlighting, rainbow brackets, language servers for
  Rust, Python, JavaScript and TypeScript, C and C++, Java, C# and Go and more, with completion,
  navigation, inlay hints, semantic tokens, code lens and hierarchies; ESLint and Tailwind from
  VS Code extensions; HTML, XML, Vue and Svelte checked while typing; a language Doctor.
- **Run and debug**: Run for every language with project rules, run configurations, Cargo and
  Maven, a Testing view, coverage, debugging with CodeLLDB, debugpy, Delve, js-debug and gdb,
  REPLs and live sessions, print debugging, stack trace analysis, problem matchers.
- **Project**: Explorer with a JetBrains-style tree, keyboard and file operations, Quick Open,
  Search Everywhere, find in files, Git (status, staging lines, history, stash, push and pull,
  setup), workspace trust, recent projects and files.
- **Views**: Markdown and SVG previews, live preview in the browser, CSV tables, logs of any size,
  bytes, memory and disassembly, images.
- **Look**: Coiman Dark theme, VS Code themes, island layout, background pictures, themes by time
  of day, file icons, a Welcome page and a tour.
- **Extensions**: WebAssembly plugins with signed registries; import of VS Code themes, snippets
  and languages; a VS Code compatibility report.
- **Privacy**: no telemetry, no network access from the app, no account.
