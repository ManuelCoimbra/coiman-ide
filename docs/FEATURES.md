# Features

Everything Coiman IDE does, area by area. The [README](../README.md) says how to build it.

| Area | What is in it |
| --- | --- |
| [Getting started](#getting-started) | [Installing and updating](#installing-and-updating), [First steps](#first-steps), [The window](#the-window), [Packs](#packs), [Workspace trust](#workspace-trust), [Settings, keybindings and themes](#settings-keybindings-and-themes), [Interface languages](#interface-languages) |
| [Files and folders](#files-and-folders) | [Explorer](#explorer), [File Manager](#file-manager), [Recently opened](#recently-opened), [Saving and reloading](#saving-and-reloading), [Undo and interrupted work](#undo-and-interrupted-work), [Local history](#local-history), [Project snapshots](#project-snapshots), [Workspaces with more than one folder](#workspaces-with-more-than-one-folder) |
| [The editor](#the-editor) | [Writing code](#writing-code), [Finding things](#finding-things), [Syntax colors and guides](#syntax-colors-and-guides), [Code structure](#code-structure), [Indentation](#indentation), [Tags and quotes](#tags-and-quotes), [Colors](#colors), [Fonts](#fonts), [Snippets and macros](#snippets-and-macros), [Markdown preview](#markdown-preview), [VS Code editor actions](#vs-code-editor-actions), [Vim and Helix modes](#vim-and-helix-modes) |
| [Programming languages](#programming-languages) | [Language servers](#language-servers), [Without a language server](#without-a-language-server), [Code generation and NULL checks](#code-generation-and-null-checks), [C and C++](#c-and-c), [Maven](#maven), [Converting code](#converting-code), [Scripts and settings files](#scripts-and-settings-files) |
| [Run, debug and test](#run-debug-and-test) | [Run Program](#run-program), [Terminal](#terminal), [Debugging](#debugging-codelldb), [Run, test and check](#run-test-and-check-cargo), [Testing extras](#testing-extras), [Run history](#run-history), [Profiling](#profiling), [Benchmarks](#benchmarks) |
| [Git and review](#git-and-review) | [Source control](#source-control-git), [Code review](#code-review) |
| [Understanding a project](#understanding-a-project) | [Architecture](#architecture), [Code health](#code-health), [Project status](#project-status), [Project metadata](#project-metadata), [Project docs](#project-docs), [API docs](#api-docs), [Build insights](#build-insights) |
| [Web, data and devices](#web-data-and-devices) | [HTTP client](#http-client), [OpenAPI](#openapi), [Web extras](#web-extras), [Databases](#databases-sqlite-postgresql-mysql-sql-server-redis-mongodb), [Data viewers](#data-viewers), [Infrastructure files](#infrastructure-files), [Shaders](#shaders), [Serial monitor](#serial-monitor), [Binary size](#binary-size) |
| [Agents and extensions](#agents-and-extensions) | [Agents](#agents-opencode), [Plugins](#plugins-webassembly) |

## Getting started

Installing, finding your way, and making Coiman yours.

### Installing and updating

Coiman never updates itself and opens no connection to look for updates. Each way of
installing it has its own updater outside the program, used when you ask for it
(`docs/PUBLISHING.md` for how a release reaches each one):

- **Windows setup program**: installs for one user or for everyone, with a Start menu entry
  and an Apps list entry. Running a newer version's setup replaces the older one in place and
  removes extensions it no longer ships; a running Coiman is asked to close first.
- **Scoop**: installed from the release's `coiman-ide.json` address, which always gives the
  newest version, so `scoop update coiman-ide` finds it.
- **AppImage**: AppImageUpdate downloads only the changed parts, using the `.zsync` file beside
  each release's AppImage.
- **APT and RPM repository**: signed, on GitHub Pages; `apt upgrade`, `dnf upgrade` or
  `zypper update` bring each new version (`docs/INSTALL-LINUX.md`).
- **Later**: winget (waiting for its first review), the Snap Store and the AUR. The release
  workflow has them; each starts once its account and secret are set up
  (`docs/PUBLISHING.md`). Coiman isn't on Flathub (see `docs/PUBLISHING.md`).
- **Zip, tar.gz and the package files**: install the newer file the same way.

Settings stay in `%APPDATA%\coiman-ide` or `~/.config/coiman-ide` through every update and
uninstall.

### First steps

- **Help: Take the Tour** shows where things are, one part of the window at a time, with a button to
  try each: projects, the editor, search and commands, run and debug, the terminal, language
  tooling, Git, settings and extensions.
  - The Welcome page offers it until it's been taken. **Help: New Sample Project...** makes a small
    Python, C, Java, JavaScript or Rust project and opens it, ready to run with Ctrl+Shift+F10.

### The window

- Integrated title bar, as in VS Code: menus, the window title and the window buttons share
  one bar. Drag it to move the window, double-click it to maximize, resize from any edge.
- **Search in the top bar**: the box in the middle opens Search Everywhere (or press Shift
  twice). `workbench.search_in_top_bar = false` puts a magnifier on the right instead. It is
  the one search button: the dock has none.
- **Moving the panel and side bar**: the ≡ button on the panel's header puts the panel at the
  bottom, at the right or in a window of its own over the editor.
  - Drag that window by its header to the editor's bottom or right edge and it docks there again.
  - The same menu moves the side bar to the other side of the editor (in the Islands layout, drag a
    tool's icon to the other rail instead).
  - Positions, the sizes edges are dragged to, and a pinned side bar are kept with the project.
    **View: Reset Layout** puts everything back as it started.
- Zoom the whole window, text, icons and panels (`Ctrl+=`, `Ctrl+-`, `Ctrl+0`, `Ctrl`+wheel, pinch),
  saved as `workbench.zoom`, 50% to 300%, default 125%.
  - `Ctrl`+wheel or pinch over the code or terminal zooms only that part (`editor.font_size`,
    `terminal.font_size`), and `Ctrl+Shift+=`, `Ctrl+Shift+-`, `Ctrl+Shift+0` zoom the code.
  - The magnifying glass in the status bar has buttons for each; toggle side bar (`Ctrl+B`)
- **Touch sizes** (`workbench.touch`): larger buttons, rows and scroll bars for fingers. Off
  unless turned on; Auto turns them on on Android.
- **Frame rate**: nothing is drawn while nothing changes. While something does, frames
  keep to the refresh rate of the display the window is on; `workbench.max_fps` sets a
  lower limit to save power (0 follows the display).

### Packs

Coiman itself is the editor: files, languages and their servers, search, the terminal, Run,
Debug and testing, Git's status, commits, branches and diffs, settings and looks. What goes
beyond that comes in **packs**, one per kind of work, installed from the **PACKS** section of
the Extensions view. A pack that isn't installed adds nothing: its commands aren't in the
palette (a shortcut to one says which pack has it), its windows, panels and code lenses don't
appear, and its background work doesn't run.

| Pack | What it brings |
| --- | --- |
| Web and APIs | HTTP client, OpenAPI, GraphQL explorer, WebSocket client, load and stress tests |
| Databases | SQLite, PostgreSQL, MySQL, SQL Server, Redis, MongoDB; Jupyter notebooks; data files and saved plots |
| Containers, remote and CI | Docker, GitHub Actions, Kubernetes, Helm, Terraform and Ansible files, remote folders and SSH terminals, remote debugging |
| Embedded and systems | Serial monitor, binary size, memory and disassembly views |
| Mobile | Android |
| Graphics | Shader problems while typing, shader preview |
| Code analysis | Class diagrams, architecture, flow, code health, project docs, overview, session statistics, profiler, coverage, run history, stack traces, rules, search by syntax tree, API docs, build insights, project status, mutation testing, property-based tests, fuzzing, test environments, code converted to what the compilers make, scripts and settings files read |
| Git, more of it | Git Graph, history search, submodules, hooks, `.gitignore` rules |
| Agents | Agents (opencode), MCP servers |
| Terminal extras | Command history and Ctrl+Space suggestions, routines |

Installing a pack also offers its extensions, one after the other (Class Diagram,
Architecture, Code Health, Project Docs, Project Metadata, Benchmarks, Python Calls and Memory, API Docs, Build Insights, Project Status, Testing Extras, Convert Code and Scripts and Settings come with Code analysis, Git Graph, Git Tools, Project Snapshots and Code Review with Git, HTTP Client,
OpenAPI and Web Extras with Web and APIs, Docker, GitHub Actions, Remote over SSH, Remote Debugging and Infrastructure Files with Containers,
SQL Databases, Redis, MongoDB and Data Viewers with Databases, Serial Monitor and Binary Size with Embedded
and systems, Android with Mobile, Shaders with Graphics, Terminal Commands
with Terminal extras); removing it
uninstalls them. The choice is `[packs] installed`
in the settings (`"all"` for every pack); a project's `.coiman/settings.toml` can set its own,
so a project gets the environment it needs. A new install starts with none; settings from
before packs have every pack, so an update takes nothing away.

### Workspace trust

Opening a folder runs nothing from it. Until you click **Trust Folder**, it stays in Restricted
Mode: you can read and edit files, but its `.coiman/settings.toml` is ignored, and language
servers, Git, Cargo, run configurations, Run Program and debugging are off. Trust covers
subfolders and is remembered outside the project. **Workspaces: Trust or Restrict This Folder**
changes your mind later. The built-in terminal is your own shell and stays available.

**What a folder can run**: **See What It Can Run**, beside the trust question, or **Workspaces: Show What
This Folder Can Run**, lists what the folder brings that can run programs: Git hooks and settings (a
`core.fsmonitor`, a filter, an alias), `build.rs` and proc macros, package install scripts, `setup.py`,
Gradle and CMake files, tasks that run on opening, `.envrc`, container commands, agents' hooks, servers and
instructions, each with its file and line (a click opens it). It only reads, as text: links and a `.git` that
points elsewhere aren't followed, characters that don't show are written out, and installed packages and built
folders aren't looked into. It can miss what a program hides in a file of its own.

### Settings, keybindings and themes

- **Settings** (`Ctrl+,`): TOML, layered defaults → user (`<config>\settings.toml`) → workspace
  (`<folder>/.coiman/settings.toml`) → your own for that folder (`<config>\projects\…\settings.toml`).
  - **User**, **This folder** and **This folder, only me** in Settings choose which to change. The last
    stays on your computer, never in the project, so nobody else gets it; it goes over the folder's, and
    applies in Restricted Mode too. **Preferences: Open My Own Settings for This Folder** opens it. It
    goes by the folder's place: move the folder and it starts anew.
  - Files can `extends = "other.toml"` and have `[windows]` / `[macos]` / `[linux]` tables. Unknown
    keys and errors show in the status bar; saving a settings file applies it.
  - Separate `editor.font_size` and `workbench.ui_font_size`, on top of `workbench.zoom`.
- **Keybindings** (`Ctrl+K Ctrl+S`): `<config>\keybindings.toml` with VS Code command IDs, two-key
  chords, `when = "editorTextFocus"`, and `-command` to remove a default.
  - Menus and the palette show the active shortcuts.
  - **The mouse too**: `key = "ctrl+middleclick"` runs a command with a click. `click`, `middleclick`,
    `rightclick`, `mouseback`, `mouseforward`, `wheelup` and `wheeldown`, with Ctrl, Shift or Alt; the middle
    and side buttons work alone as well. **Change** in Keyboard Shortcuts has a box to click in.
    - In the code, a click puts the cursor where it lands first, unless it's in a selection, so Go to
      Definition goes to what was clicked. A command keeps its keys, and the click no longer does what it did.
      Clicks in menus and dialogs are left alone.
  - A project's own `<folder>/.coiman/keybindings.toml`, in the same form, goes over yours: its
    bindings win, and its `-command` entries take yours or the defaults away. Saving it applies it.
- **Environment variables** (`[env]` in settings): `RUST_LOG = "debug"` and the like, for terminals,
  Run and tasks.
  - A project's `.coiman/settings.toml` adds to and overrides yours; `${NAME}` is a variable as
    Coiman was started with it (`PATH = "${PATH};C:/tools"`).
  - In Restricted Mode only yours apply, so a folder not trusted can't set what a shell runs on
    start.
  - Settings > Terminal > **Environment variables** edits them: each variable with its value, × to
    take one away, and a row to add one; with **This folder** chosen, the project's own.
- **Light or dark as the computer is set**: with no theme chosen, Coiman starts in Coiman Light, or
  in Coiman Dark when the computer is set to dark mode (Windows' app mode, macOS, and on Linux the
  window system, else GNOME's style, the GTK theme or KDE's color scheme; `GTK_THEME` too), and
  follows a change while it runs.
  - Coiman Light is the icon's blue on white with Light Modern's code colors.
  - **Follow system (light or dark)**, first in the theme picker, goes back to it after choosing a
    theme; a theme chosen by hand or by the schedule always wins.
  - Settings from before this kept the Coiman Dark they had. `COIMAN_SYSTEM_THEME=light` or `dark`
    stands in for the computer's mode, to try it.
- **Olive Console** theme: olive-green panels, khaki text and a mustard accent, as game menus and
  developer consoles looked in the early 2000s.
  - Its buttons, windows and menus have raised edges, light above and left and dark below and right.
    Text fields and pressed buttons are sunken, and separators are etched.
  - Corners are square and windows have no shadow. Coiman's own cards, panels and dock are square
    with raised edges too.
- **Green Terminal** and **Amber Terminal** themes: a phosphor screen's one color in shades on
  black.
  - Code is told apart by brightness, with comments dim and in italics, and red kept for errors.
  - Their Terminal style writes everything in the code font, draws square outlines that light up
    under the pointer, gives text a faint halo and runs faint lines across the window.
- **Style** (`workbench.style`, Settings > Workbench): **From the theme** (the default:
  Olive Console bevelled, the Terminal themes in the Terminal style, the others flat),
  **Flat**, **Bevelled** or **Terminal** for every theme, in that theme's colors.
- **Window buttons** (`workbench.window_buttons`, Settings > Workbench): minimize, maximize and
  close **From the style** (flat; raised boxes when bevelled; `[_] [#] [X]` in the Terminal style),
  or always **Flat**, **Dots** (three colored dots, marks on hover), **Circles**, **Boxes** or
  **Brackets**.
  - **Window buttons side** puts them at the **Right** or the **Left** of the top bar (close first
    on the left). **Red close button** off gives close and the dots the theme's colors.
- **Tabs** (`workbench.tab_style`): the editor's tabs **From the layout**, or always **Chips**,
  **Underline** (a line under the open one), **Square** (boxed, with a line on top) or
  **Slanted** (folder tabs).
- **When tabs don't fit** (`workbench.tabs_fit`): **Scroll** (the mouse wheel moves the bar),
  **Narrower tabs** (long names are cut, and shown whole under the pointer; very narrow tabs close
  with a middle click) or **More rows** (four in sight, the rest by scrolling). The tab in front is
  always brought into sight, and while some are hidden a button at the end of the bar lists all.
- **Scroll bars** (`workbench.scrollbars`): **Default** (over the content, shown while scrolling
  or under the pointer), **Thin** and **Wide** (always shown), or **Hidden** (scrolling still
  works).
- **Density** (`workbench.density`): **Compact**, **Normal** or **Roomy** space around rows,
  buttons and lists, the Explorer's rows included.
- **Color blindness** (`workbench.color_vision`): **Red and green look alike** (`red_green`) or
  **Blue and yellow look alike** (`blue_yellow`) shows errors, successes, warnings, test results and
  added, changed and removed lines in colors that can be told apart, on dark and light themes. The
  terminal's red, green and yellow follow, and so do the status colors extensions use. A theme's
  colors for code stay as they are.
- **Reduced motion** (`workbench.reduced_motion`): panels, tabs, popups and scrolling change at once,
  and what is waiting shows three still dots instead of a turning ring. It's also on while your system
  asks for less motion: Windows' **Animation effects** off, the Mac's **Reduce motion**, or GNOME's
  **Reduced animation**.
- **Letter and line spacing** (Settings > Editor): `editor.letter_spacing` adds 0 to 6 points after each
  character of the code, `editor.line_spacing` makes its lines 1 to 3 times as high as the font's.
  Joined letters (Arabic) stay joined, and ligatures are off while letters are spaced.
- **Text cursor** (Settings > Editor): **Cursor shape** **Line**, **Block** or **Underline**
  (`editor.cursor_style`); **Cursor blinks** (`editor.cursor_blink`, off by default: it shows
  steady while you type and blinks after a pause); **Cursor width**, 1 to 6
  (`editor.cursor_width`). Vim and Helix keep their block in normal mode.
- **Color themes** (`Ctrl+K Ctrl+T`): any VS Code theme. In the picker, a theme the pointer rests on
  for a second is shown without being chosen; leaving brings the chosen one back.
  - The picker lists themes from the installed VS Code (bundled and `~/.vscode/extensions`) and
    `<config>\themes`; `workbench.color_theme` also accepts a path to a theme `.json`.
  - Theme files may use comments and `include`; token colors apply to tree-sitter and syntect
    highlighting.
- **The Welcome page greets you by name** ("Good afternoon, Manuel."): from
  `workbench.greeting_name`, else the first word of Git's `user.name`, else the account's
  name; `-` for no name.
- **The logo follows the theme**: Coiman's icon on the Welcome page, in the dock and as the window's
  icon (taskbar, Alt+Tab) takes the theme's accent color, its hexagon a deep shade of it.
  - The accent is the first of the theme's focus border, active border, button and link colors that
    stands out from its background.
  - Wayland keeps the launcher's icon: a window can't change it there.
  - On Windows the window has Coiman's app id and the accent icon to relaunch with, so Windows 11's
    taskbar shows it too, and a pin made from the running window keeps it.
  - The installer's shortcuts share the app id, so a pinned one and the running window are one
    button.
  - Shortcuts to the same program pinned to the taskbar or put in the Start menu by hand get the app
    id too, when Coiman starts or the theme changes; shortcuts to other programs, or to another copy
    of Coiman, are left alone.
  - They get the accent's icon as well, from a copy (`coiman-icon-*.ico`) beside the program:
    Windows 11's taskbar draws a pinned button blank when its icon is in the config folder.
  - Where the program's folder can't be written (an install for every user), they keep the program's
    icon; an icon someone chose for the shortcut is kept.
  - A new accent shows on the pinned button at once.
- **Font ligatures** (`editor.font_ligatures`, on): with a code font that has them (Fira Code,
  JetBrains Mono, Cascadia Code, set in `editor.font_family`), `->`, `=>`, `!=`, `>=`, `===`, `<!--`
  and the rest are drawn as the font joins them.
  - Each character keeps its cell, so the cursor and selections move through them one character at a
    time. Turned off, the font's characters are drawn each on its own.
  - `editor.font_ligatures_off = ["==", "!="]` leaves those out (a longer one holding them, `===` or
    `!==`, goes too, so no half of a ligature is drawn).
- **Coiman High Contrast** and **Coiman High Contrast Light**: black on white or white on
  black, bright borders, and syntax colors chosen to stay readable.
- **Bundled themes**: Catppuccin (Mocha, Macchiato, Frappé, Latte), Dracula (and Soft),
  GitHub (nine), Gruvbox (six), Nord, One Dark Pro (five) and Tokyo Night (Night, Storm,
  Light), taken unchanged from their MIT-licensed extensions (`data/themes/LICENSES.md`).
- **File icon packs** (**Preferences: File Icon Theme**, `workbench.icon_theme`): Material Icon
  Theme (the default), Catppuccin and vscode-icons, all MIT.
  - Catppuccin follows the Catppuccin color theme in use (Mocha, Macchiato, Frappé; Latte in light
    themes): its flavors are the same icons in other colors, so Coiman keeps one set and swaps the
    colors.
  - A VS Code icon theme whose icons are SVG files or pictures (PNG and the like) can be added from
    Open VSX or with **Import from VS Code**, and those installed in VS Code are listed as they are
    ("(VS Code)"), read from its extensions folder.
  - Icons in `currentColor` take the theme's text color, as in VS Code; themes drawn with a font
    (Seti) can't be used.
  - Folders take the pack's icons too, in the Explorer and the File Manager: by name (`src`, `test`,
    `docs`), open or closed, and the project's own folder.
  - A pack with no folder icons keeps Coiman's outline, colored by what the folder holds in the
    color theme's colors (sources in its accent, tests in its green, output in its color for changed
    files); a pack added from Open VSX before folders came gets them when added again.
- **Themes from Open VSX** (**Preferences: Get Themes from Open VSX**, or Settings > More
  themes): search open-vsx.org for color and icon themes and install them; **Use** applies
  one at once. `curl` does the fetching, so the app opens no connections; only the
  extension's themes are kept, never its code, snippets or languages (see PRIVACY.md).

### Interface languages

- **Interface languages**: English, French, Portuguese (Portugal and Brazil), Spanish, Simplified
  Chinese, German, Italian, Dutch, Polish, Czech, Ukrainian, Swedish, Turkish, Indonesian, Japanese,
  Korean, Russian, Hindi, Hebrew, Arabic (Egyptian, Moroccan and Levantine) and Urdu (the last
  eighteen not read by native speakers yet).
  - The first start takes the computer's language (on Windows the user's display language, on macOS
    the first preferred language, elsewhere `LANG`); **Settings > Look > Language**
    (`workbench.language`) changes it at once.
  - The Command Palette finds a command by its name in either language. Text not translated yet
    shows in English. Scripts other than Latin use the system's fonts.
- **Right to left**: **Settings > Look > Direction** (`workbench.interface_direction`) mirrors the
  window, with the activity bar, side bar and side panels on the right.
  - Automatic does it for languages written from the right. Menus, right-click menus, dialogs,
    panels, Settings and the Welcome page follow; code, diffs and the terminal stay left to right.
  - A Markdown preview goes by the direction of its own text (see RIGHT-TO-LEFT.md). See
    [TRANSLATING.md](TRANSLATING.md).

## Files and folders

Opening, moving and saving files, and getting back what you had.

### Explorer

- File explorer (lazy folder tree), tabs with unsaved markers, breadcrumbs, file-type icons, and create, rename and delete in the Explorer (right-click; delete goes to the Recycle Bin). **New** makes files and folders in the selected folder, or next to the selected file.
- The Explorer works from the keyboard, with VS Code's keys. A click selects a row and opens a file
  while the keyboard stays in the Explorer; Ctrl+click and Shift+click pick more rows; a double
  click or **Enter** takes the file to the editor, and **Space** opens it and stays.
  - Arrows move, Left and Right close and open folders or go up and in, Home, End and Page keys
    jump, and typing a name jumps to it.
  - **F2** renames, **Delete** moves the selected rows to the Recycle Bin and **Shift+Delete**
    deletes them for good, each after asking (Enter confirms, Escape cancels).
  - **Ctrl+C**, **Ctrl+X** and **Ctrl+V** copy, cut and paste files and folders ("a copy.txt" when
    the name is taken; open files follow a move), **Shift+Alt+C** copies paths, **Ctrl+A** selects
    all and Escape drops the selection and a pending cut.
  - Drag a file or folder onto a folder to move it there, or onto the project row to bring it back
    to the root; open files follow.
  - Conflicting names are left where they are, with the reason in the status bar. The open folder
    itself is never deleted, cut or renamed.
  - These keys are commands in **Keyboard Shortcuts**, marked Explorer, and can be changed there or
    in the keybindings file with `when = "filesExplorerFocus"`.
- **Filter Files** (`Ctrl+Alt+F`, or the magnifier in the Explorer's header) filters the whole
  project, not only open folders: matches show as a tree, Enter opens the first, Down goes into
  them, Escape closes the filter. It searches an index built off the UI thread and rebuilt on
  Refresh.
- **Sort order** (Settings > Workbench) orders folders like VS Code's `explorer.sortOrder`: folders
  first, mixed, files first, by type or by date modified.
- Folders are read on their own thread, so a slow or huge folder never freezes the window; a
  refresh keeps what's shown until the new listing arrives. Rows out of sight are skipped, so a
  folder of 20,000 files scrolls like a small one.
- **Files shared with other programs.** Copy or Cut in the Explorer or the File Manager and paste in
  any program (Windows' File Explorer, an email, a chat): the files themselves, with their paths as
  text for what only takes text.
  - Files copied or cut elsewhere paste here; a picture on the clipboard pastes as `image.png`.
    Pasted copies never replace a file.
  - On Windows, drag rows out of the window to copy or link them elsewhere (never a move, so nothing
    leaves the project by a drag).
  - Files dropped on the window are copied into the folder they're dropped on, typed as quoted paths
    in a terminal, attached in Agents, or opened anywhere else; a dropped folder opens as the
    project if none is open, else in the File Manager.
  - Right click for **Reveal in File Manager** (`Shift+Alt+R`, or **File: Reveal in File Manager**:
    Coiman's File Manager opens at its folder, with it picked), **Properties**, **Open in Default
    Program**, and on Windows **Open With…**.
  - Programs and scripts aren't opened this way. Files that exist only inside another program (an
    email's attachment, a zip's contents) can't be pasted: save them first.
  - On Linux and macOS, cut files pasted in another program are copied, and paths aren't put as
    text.

### File Manager

- **File Manager** (**View: Open File Manager**, or **Open in File Manager** on a folder in
  the Explorer): folders in place of the editor, in one pane or two, each pane with tabs.
  Beside them are the project, the home folder and its usual folders, the drives, and
  bookmarks. A preview shows the picked file's details and first lines.
  - **Properties** and **Open in default program** on a right click. Coiman never opens the
    system's file manager: files and folders are shown, picked and chosen here.
  - Columns sort by name (file2 before file10), size, date or type, folders first. A filter
    takes words or patterns such as `*.rs`, and hidden files show on request.
  - Click, Ctrl+click and Shift+click (or Shift+arrows) pick several. Drag them onto a
    folder to move them, holding Ctrl to copy. Drags work between the panes and the Explorer
    both ways, and the clipboard is the Explorer's too.
  - Keys: Enter opens, Backspace goes up, Alt+Left and Alt+Right go back and forward, F2
    renames, F5 and F6 copy and move to the other pane, F7 makes a folder, Delete goes to
    the Recycle Bin (Shift+Delete deletes for good, after asking), Tab changes pane, Ctrl+T
    opens a tab.
  - Open files follow what moves or is renamed, and unsaved work is saved before a delete.
  - Bookmarks, the panes' folders and tabs are kept between runs.
  - **Open File** and **Open Folder** choose with the File Manager instead of the system's
    dialog. A bar says what is being chosen, with Open and Cancel; a double-click on a file
    opens it. An Android build keeps Android's picker, which is what grants it access.
  - On Android, the File Manager also lists the phone's storage (once access is granted) and
    Termux's home folder, when they can be read.
- Coiman asks for files and folders in its own File Manager, not in the system's dialog: Open File
  and Open Folder, Save As, Git: Clone (the folder to clone into), Maven: New Project and New Sample
  Project (the folder to make it in), Add Folder to Workspace, plugin and VS Code extension folders,
  a .vsix, background pictures, breakpoint, coverage, profile, log and hex files, and settings that
  are paths.
  - A bar above the folders says what is asked, with the button that answers it and Cancel (Escape).
    **New folder** makes a destination.
  - Saving takes a name, says when it would replace a file, and asks for the right kind (`.svg`,
    `.json`). An Android build keeps Android's picker, which is what grants it access.
- Each of those opens where it was last left (each remembers its own), kept in `dialogs.json`
  in the config folder.
- **Properties** (right click in the Explorer or the File Manager) shows a file's or folder's
  kind, location, size (a folder's contents are counted on their own thread), dates, read-only
  and hidden marks, where a link points and, on Linux and macOS, its permissions, in a window of
  Coiman's own.

### Recently opened

- Recent projects (folders) and recent files are kept apart, newest first, with when each was last
  opened: 20 projects and 30 files.
  - `Ctrl+R` (**Open Recent**) lists both, then **Clear Recently Opened**; the × on a row, or
    Shift+Delete, removes it and the list stays open.
  - The Welcome page shows a few of each with an × each, More and Clear; **File > Open Recent** has
    the same with their places, and the project menu (the folder name at the top) lists recent
    projects as the bar shows the open one: badge, name, a Git mark for a repository and an × that
    removes it while the menu stays open.
  - The menu is as wide as the longest name. Then **Manage Recent**.
  - What is deleted in Coiman (the Explorer, the File Manager, undo and redo, work finished after a
    stop) leaves the list, with every file that was inside a deleted folder; what is renamed or
    moved there stays listed at its new place, with what was inside.
  - A folder or file that's gone some other way stays listed, struck through and marked "not found",
    since its drive may only be disconnected: opening it says so, and **File: Remove Missing from
    Recently Opened** drops all such entries.
  - Clearing asks first. The list lives in `recent.json` in the config folder; the old folders-only
    list still reads.

### Saving and reloading

- Save / Save As / Save All (`Ctrl+K S`)
- Auto save (`files.auto_save`): after a delay, or on leaving the file or window. Saves after a
  delay don't each add a local history entry, and files changed on disk wait for you
- **Saving that isn't lost half way.** A file isn't emptied before it's written: what it grows by is
  written first, so a disk that fills up leaves the old text whole.
  - Meanwhile the whole new text is kept in the config folder's `recovery`, flushed to the disk, and
    removed once the file is whole (`files.safe_save`, on by default).
  - After a crash or a lost drive half way through a save, the next start offers it: **Restore**,
    **Show the Kept Text**, **Discard** or **Later**.
  - The file is written in place, so its permissions, links and streams stay.
  - A file another program changed since it was read isn't written over unseen: the save stops and
    the bar above the text asks.
  - Also for Replace in Files, merges, notebooks, settings, keybindings and what extensions write.
- Hot exit: open folder, tabs and unsaved text are restored on next launch, even after a crash
  (backed up every second to `<config>\session.json`; no "save changes?" prompt on exit)
- External changes: files edited by other programs reload automatically when the tab has no
  unsaved changes; otherwise a bar offers Reload or Keep mine. Deleted files are flagged
  (saving recreates them). The explorer and Quick Open index follow created/deleted files
- Encodings: files are detected from their BOM, then UTF-8, falling back to Windows 1252.
  - Click the encoding in the status bar to Reopen with Encoding or Save with Encoding (UTF-8
    with/without BOM, UTF-16 LE/BE, Windows and ISO code pages, Shift JIS, GBK, Big5, EUC-KR...).
  - Saving refuses characters the encoding can't represent instead of losing them
- Line endings: click `LF`/`CRLF` in the status bar to convert the file (undoable). New
  files use `files.eol` (`"auto"`, `"lf"`, `"crlf"`) and `files.encoding`

### Undo and interrupted work

- **Undo of moves, renames and deletes**: `Ctrl+Z` and `Ctrl+Y` with the keyboard in the Explorer or
  the File Manager, or **File: Undo Move, Rename or Delete** and its Redo: the last 100 since the
  folder was opened.
  - Open files follow, deletes come back from the Recycle Bin (Windows and Linux), and nothing is
    written over: what can't go back (its name is taken, its folder is gone, it left the bin) stays
    where it is, and the status bar says why.
  - Deleting for good, copies and new files aren't undone.
- **Work on files that stopped half way.** A copy, a move, a delete, or a Replace in Files that
  changes files on the disk keeps a note while it runs (in the config folder's `operations`),
  written to the disk before and after each item.
  - If Coiman stops part way (a crash, a full disk, a lost drive, the power), the next start shows
    **Work that was stopped**: what it was, and each item done, stopped half way or not done.
  - **Finish** does what is left (an item stopped half way is done again from its start, what of it
    was there going to the Recycle Bin); **Put Back** sends the copies made to the Recycle Bin,
    moves back what moved, takes what was deleted out of the Recycle Bin, and gives replaced files
    their text from before; **Leave It** keeps everything as it is; **Later** asks again next time.
  - Nothing is written over, nothing happens unasked, and a file changed since is left as it is.
    What was deleted for good can't come back.

### Local history

A copy of each file is kept every time it is saved and when another program changes it,
independently of Git, in `<config>\history` (50 versions or 30 days per file by
default; `history.enabled`, `history.max_entries`, `history.max_days`, `history.max_file_kb`).

- The **Timeline** section of the Explorer lists the active file's versions ("Saved · 3
  minutes ago"). Click one to compare it side by side with the current text and **Revert**
  single changes, or **Restore File** to bring the whole version back.
- **Local History: Find Entry to Restore...** picks a version from the palette.
- Restoring is an unsaved, undoable edit, and the text it replaces is kept as a "Before
  restore" version.

### Project snapshots

The **Project Snapshots** extension (Git pack) keeps the whole open folder as it is now, under a
name, in the **Project Snapshots** panel (**Snapshots: Show**; **Snapshots: Take Snapshot**
takes one at once). Where local history keeps each file, a snapshot keeps them all together.

- Snapshots are kept by `git`, in a repository of their own in Coiman's data folder
  (`<config>\plugins\data\coiman.snapshots`): never in the project, never in its Git repository, and
  the folder doesn't need to be one.
  - What Git would ignore (the folder's `.gitignore` files), `target/` and `node_modules/` aren't
    kept. A file in many snapshots is stored once.
- **Compare with now** lists the files changed, added and removed since, with the lines added
  and removed; **Diff** shows a file's changes, **Open** opens it, and **Restore file** brings
  that one file back as the snapshot had it.
- **Compare** picks any two of the snapshots and now. **Compare with folder** compares the open
  folder with another one (a copy of the project, a colleague's version): its own `.gitignore`
  files count, and nothing is written in it.
- **Restore…** brings every file the snapshot kept back as it was, after asking; files made since
  stay.
  - What there was before is kept first, as a snapshot named "Before restoring …", so a restore can
    be undone.
  - A restore that stops half way (Coiman closed, a full disk) is shown the next time the panel
    opens: **Finish** it, **Put back** what it changed (files it added stay), or **Leave it**.
- **Delete…** removes a snapshot, after asking, and frees what only it kept.

### Workspaces with more than one folder

- **Add Folder to Workspace…** (right click the project's row in the Explorer) puts another
  folder in the window, beside the project: its own tree in the Explorer, its files in Quick
  Open (under the folder's name, `shared/x.rs`) and in Find in Files. **Remove Folder from
  Workspace** on its row takes it out; the folder itself stays.
- They're kept in the project's `.coiman/settings.toml` as `[workspace] folders` (relative
  to the project when beside it, `../shared`), so the project opens with them next time.
- A VS Code **`.code-workspace`** file opens as one: its first folder as the project, the
  others added to it.
- **Source Control** has a **Repository** picker then: the project or one of the other
  folders, and Git (status, branch, commits, the Graph) follows the one chosen. A folder not
  trusted says so, with a button to trust it. Run and the language servers stay with the
  project's own folder.

## The editor

Writing, reading and finding text.

### Writing code

- VS Code editing behaviour: auto-indent on Enter (splits `{|}`), smart Home, `Ctrl+L` line
  select, copy/cut whole line with no selection, `Ctrl+Enter` line below
- Brackets and quotes type in pairs, step over their closer, surround a selection, and Backspace
  removes an empty pair (`editor.auto_close_brackets`)
- Indentation follows `.editorconfig`, then how the file is already indented, then
  `editor.tab_size` and `editor.insert_spaces`. `.editorconfig` also sets
  `trim_trailing_whitespace` and `insert_final_newline` on save. Tabs display `editor.tab_size` columns wide
- The status bar's indentation opens a picker: spaces, tabs, or detect from the content
- Multiple cursors: `Ctrl+D` adds the next occurrence, `Ctrl+Shift+L` selects all of them,
  `Alt+click` and `Ctrl+Alt+Up/Down` add cursors. Column selection with `Shift+Alt`+drag (from the
  cursor) or a middle-button drag
- `Esc` returns to one cursor. Undo and redo (`Ctrl+Z`, `Ctrl+Y`) are kept per document and go word by word
- **Paths complete in strings**: in `"./`, `src="`, `href="`, `url(`, imports and `#include`,
  the folder's files and folders are offered, folders first; picking a folder lists
  what's in it. `/` starts at the open folder. `editor.path_completion` turns it off.
- Split the editor with `Ctrl+\\` or by dragging a tab onto the right half of the editor; each pane
  scrolls on its own. `Ctrl+1` / `Ctrl+2` move between them, `Shift+Alt+0` flips the layout, the
  divider drags, and **View > Single Editor** goes back to one. Drag tabs to reorder them
- **Undo tree**: what you undo isn't lost when you type something else. **Edit: Show Undo Tree** lists
  every text the file has had since it was opened, the latest first, with what each changed and when,
  and a line to the text it was made from. A click goes to one, and `Ctrl+Z` and `Ctrl+Y` follow its
  branch from there. **Edit: Go to Earlier Text** and **Go to Later Text** pass through all of them in
  the order they were made. It lasts until the file is closed
- **Tab groups**: right-click a tab, or run **Tabs: Add to New Group...**, to keep tabs together under
  a name and a color, or only a color. A click on the name folds the group; the tab in front stays in
  sight. Drag a tab in among a group's to add it and past the group's end to take it out, or drag the
  name to move the whole group. A right click on the name renames it, changes its color, ungroups it or
  closes its tabs, asking about unsaved ones. Groups come back on the next launch
- **Right-click menu** in the text: Go to Definition, Type Definition, Implementations and
  References; Rename Symbol, Quick Fix, Format Document; Undo, Redo; Cut, Copy, Paste; Toggle Line
  Comment, Select All Occurrences; the Command Palette. A right click outside the selection
  moves the cursor there first, as in VS Code; inside it, the menu acts on the selection
- Bookmarks: `Ctrl+Alt+K` toggles, `Ctrl+Alt+L` / `Ctrl+Alt+J` go next and previous, **Bookmarks: List
  All** covers every file. They follow their lines as you edit and survive a restart
- The view glides when the wheel or keys move it (`editor.smooth_scrolling`, Settings > Smooth
  scrolling); off, the wheel and keys move it at once, as VS Code does. Long jumps cut straight there
- **Minimap** (`editor.minimap`, off by default, or **View: Toggle Minimap**): the whole file
  drawn small, in its syntax colors, in place of the scrollbar, the part in view under a
  lighter band. Click it to
  bring that part to the middle; drag to scroll. A long file's minimap moves with the view

### Finding things

- Quick Open (`Ctrl+P`): background index of the folder (respects `.gitignore`, skips
  `target`/`node_modules`/`.git`) ranked by nucleo, with matched letters highlighted;
  Command Palette (`Ctrl+Shift+P`), Go to Line (`Ctrl+G`)
- Find in file (`Ctrl+F`); Find in files (`Ctrl+Shift+F`) with the ripgrep crates: search as you
  type, results stream in grouped by file, match case / whole word / regex, files to include/exclude
  globs, binary files skipped; clicking a result selects the match.
  - Replace in files (`Ctrl+Shift+H`, or **Replace…** in Search Everywhere, which brings what was
    typed) opens the same sheet with its replace row **Doc** (or **Search: Find in Documentation**)
    keeps to documentation: Markdown, reST, AsciiDoc and text files whole, and in code only doc
    comments (`///`, `//!`, `/** */`, Python docstrings, Go's comments).
  - Replace All is off while it's on.
- Find and replace (`Ctrl+F`, `Ctrl+H`): match case, whole word, regular expressions with `$1`
  groups. The Search view replaces across the project after showing the count; open files change
  with undo and stay unsaved, others change on disk (UTF-8 only)

### Syntax colors and guides

- Tree-sitter highlighting for Rust, Python, JavaScript/JSX, TypeScript/TSX, Java, C, C++,
  C#, Go, HTML, CSS, Bash, JSON, TOML, YAML and Markdown: incremental parsing on a
  background thread, queries only over the visible lines, VS Code Dark+ colors. Code
  folding, rainbow brackets, expand/shrink selection and the Outline work in all of them
  (for Python, JS/TS, Java, C/C++, C# and Go the Outline lists classes, interfaces,
  functions and methods).
- Other languages: syntect highlighting with parser checkpoints every 32 lines
- In HTML files, `<script>` and `<style>` have the colors and rainbow brackets of their own language:
  JavaScript (TypeScript with `lang="ts"`, JSX with `type="text/babel"`) and CSS. Data such as
  `application/json` or an import map reads as JSON; a script that holds something else, such as a
  template or a shader, stays plain.
- Vue and Svelte files: tags, `<script>` and `<style>` are each colored. A script reads as JavaScript,
  or TypeScript with `lang="ts"`; a style as CSS, with Sass and Less's additions when `lang` names one.
  Code in the markup is colored as code: `{{ }}`, `@click`, `:prop` and `v-` directives in Vue,
  `{expressions}` and blocks such as `{#if}` in Svelte. One left open doesn't color the rest of the file
  wrong. A `lang="pug"` template stays plain.
- Rainbow brackets by nesting depth, in every highlighted language (by syntax tree where there
  is one, else by the grammar's scopes, so brackets in strings and comments are left alone). A
  closing bracket that closes nothing, or the wrong kind, is red. Themes' `editorBracketHighlight`
  colors are used.
- Indent guides, with the guide of the block holding the cursor brightened (the block a line opens,
  when the cursor is on its first line), and a line in the bracket's own color down the bracket pair
  the cursor is in, from opener to closer.
  - Line numbers, current-line and matching-bracket highlight.
  - Matching, the pair guide, **Go to Bracket** and Vim's `%` pass over brackets in strings and
    comments, as the highlighting knows them.
- In HTML, XML, Vue, Svelte and JSX, the cursor in a tag's name frames that tag and its partner.
  Elements nest by name; comments, `<script>` and `<style>` text and attribute values are skipped;
  void and self-closing tags have none. Settings: **Rainbow brackets**, **Active indent guide**,
  **Bracket pair guide**, **Matching tags**.
- Bidi controls, invisible characters and Private Use Area characters show as a red `?`, with a
  warning above the file and **Next** to step through them, naming each one in the status bar. They
  stay in the file until you delete them (`editor.unicode_warnings`)
- Custom editor widget on a rope (`ropey`): only visible rows are laid out and drawn, so
  million-line files stay responsive; files over 16 MB / 100k lines open in large-file mode
  (no highlighting or wrap)

### Code structure

From the tree-sitter syntax tree (Rust, JSON, TOML, YAML, Markdown); other files fold by
indentation.

- **Folding**: chevrons beside the line numbers (shown on hover; folded regions keep a `›` and a `…`
  marker after the line).
  - `Ctrl+Shift+[` / `Ctrl+Shift+]` fold/unfold at the cursor, `Ctrl+K Ctrl+L` toggles,
    `Ctrl+K Ctrl+0` / `Ctrl+K Ctrl+J` fold/unfold everything.
  - Arrow keys step over folded regions; jumping into one (search, go to line) opens it.
- **Outline**: an Outline section at the bottom of the Explorer (functions, types, impls,
  fields, variants, modules; headings in Markdown; tables and keys in TOML/JSON/YAML), with
  the symbol at the cursor highlighted. The breadcrumbs show the symbol path at the cursor
  (`src › main.rs › mod tests › fn adds`); click a symbol to jump, or the file name for
  **Go to Symbol in Editor** (`Ctrl+Shift+O`).
- **Expand / Shrink Selection** (`Shift+Alt+Right` / `Shift+Alt+Left`): grow the selection
  to the enclosing syntax node, and back.
- **Text objects** (Selection menu and palette): Select Function (with its attributes and doc
  comments), Function Body, Type, Argument, Comment; Go to Next/Previous Function.

### Spelling

Off until you turn it on: Settings > **Spelling**, or **Spelling: Turn On or Off** in the
Command Palette. Misspelled words then get a line of dots under them.

- **What is read**: comments, strings of three words or more, the text of HTML pages, and
  Markdown and plain text from start to end. Code, names, paths, addresses and what is in
  `backticks` are left alone, and so are the names the file's own code uses.
- **Putting it right**: right-click the word, or press `Ctrl+.` on it, and pick a suggestion.
- **Your own words**: the same menu adds a word to your dictionary (`dictionary.txt` beside your
  settings) or to the folder's (`.coiman/dictionary.txt`, which can go into Git for the team).
- **Languages**: English comes with Coiman. Others come from your computer: on Windows, the
  languages you added for typing; on Linux, the Hunspell dictionaries installed; on macOS, the
  ones in `Library/Spelling`. A Hunspell `.aff` and `.dic` pair put in the `dictionaries` folder
  beside your settings works everywhere. Nothing is downloaded.
- **Spelling languages** in Settings names the ones to use, as in `en, pt-PT`; a word is right if
  any of them knows it. Empty is English and the interface's language. `en` takes British and
  American spelling, `en-US` American only.

Chinese, Japanese, Korean and Thai aren't checked: they put no spaces between words.

### Indentation

Enter keeps the line's indentation and goes a level in after what opens a block in the file's
language:

- **Brackets:** `{`, `(` and `[` in C-like languages, CSS and JSON. `{|}` splits onto three lines.
- **Python:** `:`.
- **HTML and XML:** a start tag. `<p>|</p>` splits onto three lines.
- **Ruby:** `do`, `def`, `if` and the like.
- **Lua and shell:** `then` and `do`.
- **Elixir:** `do`.
- **YAML:** a key ending in `:`.

In Python, the line after `return`, `pass`, `break`, `continue` or `raise` comes out a level.

Typing these moves the line back to where it belongs:

- a closing bracket alone on its line, back to its opener's level
- `</` in markup
- Python's `else:`, `elif …:`, `except …:` and `finally:`
- Ruby's, Lua's, shell's and Elixir's `end`, `else`, `fi`, `done` and the like, once the word is finished or on Enter, so `ending` stays

Other behaviour:

- `/**` comments go on with ` * `.
- A line left blank keeps no spaces.
- Backspace in indentation made of spaces goes back to the tab stop before.
- Tabs or spaces, and their width, follow `.editorconfig`, then the file itself, then the settings.

### Tags and quotes

In HTML, XML, Vue, Svelte and JSX, typing does part of the tag for you, as VS Code's
`html.autoClosingTags` and `html.autoCreateQuotes` do:

- `>` at the end of a start tag adds its end tag, with the cursor between them, and Enter there
  splits them onto three lines. Not after a void element such as `<br>`, a self-closing tag, a
  comment or `<!doctype>`.
- `</` finishes the end tag of the innermost element still open, and moves the line back if
  that's all it holds.
- `=` after an attribute's name adds `""` with the cursor inside, in HTML and XML. The closing
  quote is stepped over when you type it.

In JSX and TSX a tag only starts where an expression can, so `Array<string>` and
`useState<number>` are left alone. Nothing is completed inside `<script>` or `<style>`.
`editor.auto_close_tags` and `editor.auto_create_quotes` turn these off.

With no language server for them, HTML, its templates, Vue and Svelte get suggestions as you type,
or with `Ctrl+Space`:

- element names after `<`
- the element's own attributes first, then global ones and events; an attribute that takes a
  value goes in as `name="|"`, and those already on the tag aren't offered
- values for attributes with a fixed set: `type`, `target`, `rel` (one word at a time),
  `method`, `loading`, `autocomplete`, `<meta name>` and others

In Vue files, the suggestions also include:

- Vue's directives (`v-if`, `v-for`, `v-model`…)
- Vue's own components (`transition`, `keep-alive`…)
- `:` for bound attributes and `@` for events
- `<script setup>`, `<style scoped>` and the other block attributes

In the `<script>` of a Vue or Svelte file, the file's own words are offered, from the third letter.

Vue templates are checked like HTML with Vue's rules: any tag may close itself, `{{ }}` and
`<script setup>` are fine, and a `lang="pug"` template is left alone. Svelte components are
checked too, reading around `{#if}`, `{:else}`, `{/if}`, `{@html}` and `{expressions}`, with
`on:`, `bind:` and `class:` attributes and `<script context>` allowed.

- **Tags rename in pairs**: typing in a tag's name changes its partner too, in HTML, XML,
  JSX, Vue and Svelte, and one undo takes both back. `editor.rename_tags` turns it off.

### Colors

Colors written in a file are shown on themselves: the text of `#e53935`, `rgb(...)`, `hsl(...)`,
`oklch(...)` or `tomato` sits on that color, in black or white, whichever reads. That's white on
red, blue or black, and black on yellow, lime or white. A color too close to the editor's
background, such as black on a dark theme, gets a thin frame. A see-through color is shown as it
would look over the editor.

Where colors are found:

- **Style sheets** (CSS, SCSS, Sass, Less, Stylus): everywhere, names included.
- **Pages, Vue, Svelte and SVG:** in `<style>`, `style="..."`, color attributes such as `fill` and
  `stroke`, and anything written as a color.
- **Code** (JS, TS, JSON, YAML, TOML, Python, Go, Rust, C#, Java, Kotlin, Swift, Dart, Lua, Ruby):
  inside strings only, so `#cafe` in a comment or `#[derive]` stays plain. Flutter's
  `Color(0xFF42A5F5)` counts too.

`editor.color_decorators = false` turns this off. It replaces the Color Preview extension that
used to come with the app, which is removed if it was the bundled copy.

With a language server's semantic colors, kinds of type each have their own:

| Dark Modern | Kinds |
|---|---|
| Teal | Classes |
| Green | Structs |
| Pale green | Interfaces and traits, enums, type parameters |
| Light blue | Constants, read-only variables, enum members |

Deprecated code is struck through. Themes can set these themselves: a VS Code theme's
`semanticTokenColors` (`class`, `interface`, `*.deprecated`, `variable.readonly`…) are read. A
theme without them uses its TextMate colors for `entity.name.type.class`,
`entity.name.type.interface` and the like, falling back to types in general.

### Fonts

Font names in a font list are written in their own font: in `font-family: "Segoe UI", Georgia,
serif`, "Segoe UI" shows in Segoe UI and Georgia in Georgia, quotes included, in the code's
syntax color and size and on its baseline. Each name takes its own font's width and the rest of
the line closes up behind it, as text set in that font would; clicks, selections and marks follow.
A generic family shows in the font it
stands for here, such as `serif` in Times New Roman. A font that isn't installed stays as written,
so a name in plain code is one the page can't use on this machine. The line with the cursor shows
plain text, for editing.

Lists are found in style sheets, in `<style>` and `style="..."` in pages, Vue and Svelte, and in
`fontFamily` strings in JS and TS. Resting the pointer on a list opens a card with a sample line in
each font, marking the one a browser here would use and showing a missing one in its fallback.
**CSS: Preview Font Family** opens the card for the list under the cursor. Both are under
**Settings > Editor > Fonts in themselves**.

### Snippets and macros

- Your own snippets (**Snippets: Manage**): type a prefix and press Tab, or **Snippets: Insert
  Snippet**. Bodies use `$1`, `${1:text}` and `$0`, kept in `<config>/snippets.toml`. Only the first
  stop is selected; there is no tabbing between stops yet
- **Macros** outside Vim and Helix modes, which keep their registers: **Macro: Start Recording**, do
  the thing once, **Macro: Stop Recording** (or click **Recording macro** in the status bar), then
  **Macro: Replay**, or **Macro: Replay Many Times...** with a count up to 10,000 or `end` to go on
  to the end of the file. It records what's typed and deleted, cursor and selection moves by key
  (Up and Down by lines, whatever is wrapped or folded), copy, cut and paste with a clipboard of
  the macro's own, editing commands (comment, move, join, sort, case, next occurrence, cursors above
  and below, structural selection and edits, Emmet), and what a completion or a snippet put in, as it
  was put in. Not mouse clicks, dialogs, the find bar, saving, running, Git, terminals or extensions,
  nor changes away from the cursor (an import a completion adds, a tag's partner renamed): the status
  bar says what was left out. Replaying is one undo step, works at several cursors, and ends at the
  first step that does nothing (no next match, the last line), at a limit, or with Escape
  - **Macro: Save...** keeps one by name in `<config>/macros.toml`, a readable line per step (the
    file's head explains them; **Macro: Edit Saved** opens it); **Macro: Run Saved...** lists them.
    - A trusted project's `.coiman/macros.toml` adds its own. A macro with a mistake is said and
      left out, and the rest work.
    - To give one a key, in the keybindings file: `key = "ctrl+alt+1"`,
      `command = "macros.runSaved"`, `name = "Quote line"`

### Markdown preview

- Markdown preview (`Ctrl+K V`, **View > Markdown Preview**) beside the editor, updating as you type. It reads CommonMark with GitHub's tables, task lists, strikethrough, footnotes, alerts and math ([pulldown-cmark](https://crates.io/crates/pulldown-cmark)), and draws it in the editor itself, without a web engine: nothing in a document runs.
  - **Math**: `$…$`, `$$…$$` and
    ```math blocks are set as KaTeX sets them, by [RaTeX](https://crates.io/crates/ratex-layout) with KaTeX's fonts (SIL Open Font License, in `core/data/math_fonts_LICENSE.txt`), on this computer: fractions, roots, scripts, Greek letters, sums, integrals, matrices, `cases`, `aligned`
    and the usual symbols.
    - A wide formula scrolls sideways. A command that isn't known shows as it's written, and a
      formula that can't be read shows its source.
  - **Code blocks** have the editor's colors, their language, a **Copy** button, and scroll sideways. **Tables** have their columns aligned, a header row and striped rows, and scroll sideways when they don't fit.
  - **Task lists**: a click on a box ticks or clears it in the text, and Undo takes it back. In a notebook, it changes the cell.
  - **Footnotes** are numbered, at the bottom, with links there and back (↩). **Alerts** (`> [!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]`) have their icon and color.
  - **HTML**: `<details>` folds (Markdown inside included), and `<b>`, `<i>`, `<s>`, `<code>`,
    `<kbd>`, `<sub>`, `<sup>`, `<br>`, `<a>` and `<img>` are read.
    - `<h1>` to `<h6>` are headings, as the tops of many READMEs written for GitHub have, and `<p>`,
      `<div>` and `<hr>` are paragraphs and a rule.
    - Other tags that only arrange a page (`<span>`, `<table>`…) are left out around their text. Any
      other tag (`<script>`, `<iframe>`, `<form>`…) is shown as the text it is.
  - **Pictures** beside the file (PNG, JPEG, GIF, WebP, BMP, SVG) are drawn.
    - One outside the open folder shows its path and a **Show picture** button.
    - One on the web shows its address and a **Load picture** button, and says which site loading it
      contacts: nothing is fetched until you click.
    - The system's `curl` then fetches it (up to 16 MB, an `https` address never by way of an
      insecure one) into the config folder's `pictures`, which keeps the last 200, so it shows from
      there afterwards.
  - **Links** open in the browser, open the file they name here, or scroll to a `#heading`, a
    footnote or an `<a id>`.
    - Where the link under the pointer leads shows at the bottom of the preview before you click;
      for a file outside the open folder, that is its whole path.
    - Going to a heading in the editor, from the Outline too, brings it into view in the preview.
  - **Diagrams**: ```mermaid blocks are drawn as diagrams (flowchart, class, sequence, state, ER, and the other kinds Mermaid knows) by [merman](https://crates.io/crates/merman), without a browser, in Mermaid's light or dark theme to match the editor; a diagram that can't be drawn shows its text and why. `.mmd` and `.mermaid` files preview as their diagram. ```plantuml (or ```puml) blocks and `.puml`, `.plantuml`, `.pu`, `.iuml` and `.wsd` files are drawn by PlantUML itself, in its dark mode with a dark theme: a `plantuml*.jar` in the config folder's `tools/plantuml` (run with Java), or a `plantuml` program on PATH. Coiman downloads nothing; without PlantUML the block shows its text and where to put it. `@startuml`/`@enduml` are added when missing.

### VS Code editor actions

Command IDs, labels and default keybindings were taken from VS Code 1.143.1's
shipped `workbench.desktop.main.js` and `nls.messages.json`.

| Command | Keys |
| --- | --- |
| Toggle Line Comment | `Ctrl+/` |
| Move Line Up / Down | `Alt+Up` / `Alt+Down` |
| Copy Line Up / Down | `Shift+Alt+Up` / `Shift+Alt+Down` |
| Delete Line | `Ctrl+Shift+K` |
| Indent / Outdent Line | `Ctrl+]` / `Ctrl+[` (also `Tab` / `Shift+Tab` on a line or a selection) |
| Add Selection to Next Find Match (single selection) | `Ctrl+D` |
| Go to Bracket | `Ctrl+Shift+\` |
| Toggle Word Wrap (a wrapped line goes on under its own indentation) | `Alt+Z` |
| Toggle Zen Mode | `Ctrl+K Z` (`Esc` exits) |
| Reopen Closed Editor | `Ctrl+Shift+T` |

Palette only: Join Lines, Duplicate Selection, Sort Lines Ascending/Descending,
Delete Duplicate Lines, Reverse Lines, Transform to Uppercase/Lowercase/Title Case.

### Vim and Helix modes

`editor.keyboard_mode = "vim"` (or **Toggle Vim Mode**) turns on modal editing;
`"helix"` selects first, then acts. The status bar shows the mode and the command being typed.

- **Vim**: normal, insert, visual (`v`, `V`) and command-line modes; counts; motions
  (`h j k l w b e W B E 0 ^ $ gg G f F t T ; , % { } n N * #`); operators `d c y > < g~ gu gU`
  with motions, doubled (`dd`, `cc`, `>>`…) and text objects (`iw aw i( a" i{`…); `x X s S r ~
  J p P o O i a I A D C Y`; registers (`"a`–`"z`, `"0`, `"+` to the clipboard); `.` repeat;
  `u` / `Ctrl+R` undo whole changes; `/ ?` search; `:w`, `:q`, `:q!`, `:wq`, `:x`, `:<line>`,
  `:s/a/b/g`, `:%s/a/b/g`.
- **Helix**: `w e b W E B` select words, `x` lines, `%` everything, `v` extends, `f t` select
  to a char, then `d c y p P r ~ > < J` act on the selection; `i a I A o O` insert; `u U`
  undo/redo; `gg ge gh gl gs` go to; `;` collapses.
- Insert mode is the normal editor (completion, auto-indent, IME); `Esc` returns to normal.

The engine (`crates/coiman-core/src/vim.rs`) is checked by golden files (`crates/coiman-core/tests/golden/`): every Vim
case is also run in real Vim (`vim -u NONE`, found on `PATH`, in Git for Windows, or at
`COIMAN_VIM`) and the test fails if Vim disagrees.

## Programming languages

Completion, errors and fixes, and what each language gets.

### Language servers

Opening a file starts its language server for the file's project. Each server is found on
`PATH`, in the usual tool folders, or at `lsp.paths.<language>` (a program, optionally with
arguments):

| Language | Server | If it is missing, the bar offers to |
| --- | --- | --- |
| Rust | [rust-analyzer](https://rust-analyzer.github.io/) (`lsp.rust_analyzer_path` also works) | `rustup component add rust-analyzer` |
| Python | pyright (or basedpyright, pylsp) | `npm install -g pyright`, or `pip install --user python-lsp-server` without Node.js |
| JavaScript, TypeScript | typescript-language-server (TypeScript comes from the project, npm, VS Code, or `lsp.typescript_path`) | `npm install -g typescript-language-server typescript@6` |
| C, C++ | clangd (also found in `C:\Program Files\LLVM`) | download the latest clangd release |
| Java | Eclipse JDT Language Server | download it; plus a Java 25 runtime (Eclipse Temurin) if Java 25+ isn't installed |
| C# | csharp-ls (or a downloaded OmniSharp) | `dotnet tool install --global csharp-ls` |
| Go | gopls | `go install golang.org/x/tools/gopls@latest` |

The bar says exactly what it will run or download, and nothing happens unless you click
**Install** (**Don't Ask Again** sets `lsp.ask_to_install = false`). Without the tools to
install a server (Node.js, the .NET SDK, Go), it says what to install. Downloaded servers go to
`<config>\lsp`. The status bar shows the active file's server.

| Feature | How |
| --- | --- |
| Errors and warnings | Squiggles, the message after the line (Error Lens style), hover for details; Problems panel (`Ctrl+Shift+M`), counts in the status bar; `F8` / `Shift+F8` next/previous problem |
| Problems in every file | **Check every file** in the Problems panel (or `Problems: Check Every File`) looks for problems in the folder's closed files too. Coiman's own checks (endless loops, leaks, markup) read every file. Each language server is given the closed files of its language a few at a time, without tabs, and servers started only for this are stopped afterwards. Rust is checked whole, by rust-analyzer or `cargo check`. Settings > **Problems in every file** (`editor.problems_in_every_file = true`, off at first) does it by itself when a folder opens, and checks a language's files again after a save; the servers then keep running, and Cargo isn't started for it. Files in `.gitignore`, downloaded and built folders, C and C++ headers, and files over 1 MB are left out. Servers get up to 5000 files, and up to 5000 problems are kept. A language with no server installed is named beside the button. In Restricted Mode only Coiman's own checks run |
| Markup problems | HTML is checked while you type, with no language server. That covers `.html`, `.htm` and `.xhtml`, and Jinja, Nunjucks, Handlebars, Mustache, EJS, Twig and Liquid templates. It finds tags never closed, closed in the wrong order or never opened; broken tags such as an unclosed quote; a repeated attribute; `<div/>`, which HTML doesn't close; and attributes an element doesn't have, from the HTML standard's list. `data-*`, `aria-*`, event handlers and framework attributes (Vue, Angular, Alpine, htmx, Svelte) are left alone, and obsolete ones such as `bgcolor` are noted. Tags HTML closes by itself (`<li>`, `<p>`, `<td>` and others) are noted, not called errors. Template tags (`{% %}`, `{{ }}`, `<% %>`, `<?php ?>`) are read around. `.vue` and `.svelte` components are checked by their framework's rules (see Tags and quotes). Where a template has branches, which can open and close tags, a tag that looks unbalanced is only noted. XML files (`.xml`, `.svg`, `.csproj`, `.xaml` and others) report every mismatched tag and repeated attribute, and read on past a syntax error where they can. They show in the editor and in Problems. `editor.markup_problems = false` turns this off |
| Completion | As you type, after `.`/`:`, or `Ctrl+Space`; `Enter`/`Tab` accepts, snippets place the cursor. The narrow list shows twelve rows at a time and scrolls for the rest, below the current line or above it when there is no room below. The picked entry's signature and docs show beside the list (to its left when there's no room). Completions of names not yet imported (rust-analyzer's `HashMap` from anywhere) add the `use` line when taken: the server fills an entry in on request (`completionItem/resolve`), even after the list was fetched again as you typed |
| Hover | Rest the pointer on a symbol, or `Ctrl+K Ctrl+I` at the cursor |
| Go to Definition / Implementations | `F12` or `Ctrl+Click` / `Ctrl+F12` |
| Go to Type Definition | **Go > Go to Type Definition**, or the command palette |
| Workspace symbols | `Ctrl+T`, or type `#` in the palette |
| Signature help | Shows after `(` and `,`; `Ctrl+Shift+Space` at the cursor |
| Inlay hints | Inferred types and parameter names inside the line (`editor.inlay_hints`) |
| Code lens | Reference counts and the like at the end of the line (`editor.code_lens`); **Show Code Lens on This Line** runs commands the server itself handles |
| Call and type hierarchy | **Show Incoming Calls** (`Shift+Alt+H`), **Outgoing Calls**, **Supertypes** and **Subtypes** list one level in the locations panel |
| Pull diagnostics | Servers that report problems on request, like kotlin-lsp, show them with the rest |
| Virtual documents | Go to definition reaches what only the server can read, like classes in a jar (`jdt://`, `workspace/textDocumentContent`), in a read-only tab kept under `<config>\virtual`. Hover, go to definition and references work inside it during the session, several results list together with real files, and going there again refreshes the text |
| Debugging | `F5` debugs Rust with CodeLLDB and Python with debugpy, from the project's environment, offering to install it first. `debugger` and `debug_type` in `languages.toml` add any adapter speaking DAP over stdio |
| REPL | `Ctrl+Enter` sends the selection, the `# %%` cell or the line to an interactive session in a terminal tab, then moves on, and shows the answer beside the code. Cells get a run button. Python uses the project's environment. Node, R and Julia are built in, and `repl` in `languages.toml` adds others |
| C and C++ flags | `C/C++: Show Compile Flags`, or the status bar, says what clangd reads for this file: the database, its compiler, standard, defines and includes, whether the file is listed or its flags are borrowed or guessed, and whether the database is older than `CMakeLists.txt`. Choose among databases clangd wouldn't find (`out/build/*`, `cmake-build-*`) and, in a Ninja Multi-Config database, a configuration (`cpp.compile_commands_dir`, `cpp.config`). With no database it gives the command that fits, knowing CMake's Visual Studio generators don't write one. `Alt+O` switches between header and source |
| Stack traces | `Stack Trace: Analyze` takes a trace pasted from a log, ticket or chat, or the selected text. It rejoins wrapped lines, opens up traces flattened into one line or escaped in JSON, drops timestamps and quoting, and links frames from Java, Kotlin, C#, Python, JavaScript, TypeScript, Rust, Go, C and C++, PHP, Ruby, Dart, Elixir and more to files in this project, even when the paths come from another machine. A frame matching only by file name is marked as a guess |
| Language profiles | A `languages.toml` entry can ask for rulers, dim columns, backslash symbols (`\\to` becomes `→` as you type, or on Tab), a bar of glyphs to click, and an include statement with search paths for `Go to Include at Cursor`. COBOL, fixed-form Fortran, Lean, Agda and APL ship with theirs. `Insert Symbol` finds any symbol by name in any file. `Insert Emoji or Flag` (Ctrl+Shift+I) finds emojis and the flags of countries by their English or Portuguese name; Tab changes the skin tone, and the ones used last come first; in Markdown and plain text, `:rock` offers them as you type. `[symbols]` in settings adds your own names, `editor.rulers` draws rulers elsewhere, and `editor.include_paths` adds folders |
| CSV and TSV | Columns are colored in the text. `CSV: Toggle Table View`, or the status bar, shows a table that stays quick at a million rows: click a header to sort (numbers by value, gaps last), filter, drag column edges, move with the arrow keys, copy a cell, and double-click a row for its line in the text. It follows edits, finds the delimiter and says when rows are uneven or a quote never closes. The table only views: edit in the text |
| Tests in any language | The Testing view finds a project's runner and reads its results, not its printed text: `go test -json`, pytest, unittest, `node --test`, Vitest, Jest, `dotnet test`, Maven, Gradle and RSpec. Tests are listed before they run where their text shows them, with a run button and a pass or fail mark there and in the gutter. A failure shows its message, with links to the frames in this project. A project adds its own runner in `.coiman/tests.toml`, naming a command and its `format` (`gojson`, `junit`, `trx`, `tap`, `unittest`, `rspec`, `jest`). **Timeline** shows each test as a bar as long as it took, end to end in the order they ran, colored by how it went, with the total and the slowest; a click on a bar selects the test. **At once** (also in Cargo's view, and `[testing] parallel` in settings) sets how many tests run at the same time: the runner's own choice, one at a time, or a number. It's passed on as Go's `-p` and `-parallel`, pytest-xdist's `-n` (when installed), `node --test`'s `--test-concurrency`, Jest's and Vitest's `--maxWorkers`, dotnet's `RunConfiguration.MaxCpuCount`, Maven's `-DforkCount`, Gradle's `--max-workers`, and Cargo's `RUST_TEST_THREADS` (`NEXTEST_TEST_THREADS` for nextest); unittest and RSpec can't be told, and the view says so. A runner in `tests.toml` takes it as `workers = "-j {n}"` (at `{workers}` in its command, else at the end), and `{jobs}` in its command is the number. While runners run in turn, the view names the one running and how many are left |
| Snapshot tests | `Testing: Review Snapshots` lists the snapshots insta left to review (`.snap.new` beside the `.snap`), a new one marked. Each shows what changed against the accepted one, its header left out, removed lines red and added green. **Accept** makes it the snapshot, **Reject** deletes it, and **Accept all** or **Reject all** settle every one; **Open** shows the file. In a project whose `package.json` uses Jest or Vitest, **Update Snapshots** runs `npx jest -u` or `npx vitest run -u` in a terminal |
| Large logs | Logs from 16 MB, and any file from 128 MB, open in a view that reads only the lines on screen, so size doesn't matter. `Log: Open in Log View` opens any file there. Filter by regex as you type (case, invert), follow as lines arrive, and double-click a filtered row for the lines around it. It starts over if the file is truncated or rotated, colors lines by level, and hands the selected line onward to `Stack Trace: Analyze`. It keeps reading behind other tabs; the status bar brings it back |
| Bytes | A binary file opens as hex instead of garbled text, and `Hex: Open File` shows any file that way, at any size, with a jump to an offset. While debugging, if the adapter offers them, the Debug view adds Memory and Disassembly: read memory at an address, an expression or a variable (`mem`), with bytes that changed since the last stop in red, and step by instruction with the current one highlighted |
| Coverage | Beside the code, bars show which lines ran, which only partly, and which never did. Reports are read from where tools leave them (LCOV, Cobertura, JaCoCo, coverage.py JSON, Go profiles), or with `Coverage: Load Report`, including ones written on another machine. The Testing view's Coverage button runs tests with it for `node --test`, pytest with pytest-cov, `dotnet test`, Go, Jest and Vitest. The COVERAGE tab lists files, least covered first. Marks hide once a file changes, as its line numbers no longer match. Plugins add other formats through `set-coverage` |
| At the cursor | `View: Show Cursor Info` opens a panel that follows the cursor with what the language server says about that spot and any problems there. In Lean and Coq it shows the goals too, with lines new since the last answer in green. Pause freezes it, and Pin keeps watching a place while you work elsewhere, asking again as its file changes |
| Structure and rules | In Lisp files, `Ctrl+Alt+Right` slurps and `Ctrl+Alt+Left` barfs, with `Shift` for the backward moves. `Shift+Alt+R` raises, `Shift+Alt+S` splices and `Shift+Alt+W` wraps, and the `Structure:` commands wrap in other brackets. Other languages raise and wrap through their syntax tree. `Search: Find by Syntax Tree` runs a tree-sitter query over the project. A project's own lint rules go in `.coiman/rules.toml` (`id`, `language`, `query`, `message`, optional `severity` and `fix` using `$capture`), and reach Problems for the open file or with `Rules: Check Project`. `Rules: Apply Fixes in File` applies fixes. Rules see syntax only, not types |
| Lenses and hierarchies | Code lens titles beside the code can be clicked: rust-analyzer's Run, Run Test and implementation counts work here. Call and type hierarchies open as a tree in the References panel, a level at a time |
| Live sessions | `Preview: Constant Preview` keeps showing what the active file does: a page or stylesheet follows edits in your browser, Markdown shows its preview, and a program saves and runs again after each pause in typing, marking the lines of output that changed, or runs its tests if it's a library. Only in trusted folders, so anything the program does happens again on each run. `Live: Show Session` attaches to a running system on this computer: nREPL (reading `.nrepl-port` if there is one), a Python kernel (a new one, or an existing `kernel-*.json`; needs `jupyter_client` and `ipykernel`), Swank for Common Lisp, a BEAM node for Elixir and Erlang (needs Erlang on `PATH`), or RIDE for Dyalog APL. It says what it's attached to and what the server offers, and Interrupt only appears if the server can. In Clojure files, `Ctrl+Enter` sends the selection or the top-level form and shows the answer beside it, gone once the line changes, and slow code never holds up the editor. The inspector shows the namespace's values, in the same rows as the debugger's variables, opening maps and lists. New systems add a `Session` adapter |
| Web authoring | Tab grows Emmet abbreviations in HTML and CSS (`ul>li.item$*3`, `m10-20`); `Emmet: Expand Abbreviation` also works in JSX and PHP. `Color: Pick Color at Cursor` keeps a color's format and shows WCAG contrast and when it leaves sRGB or Display P3. Hover shows Baseline availability and selector specificity. `web.baseline` (`widely`, `newly` or a year, in `.coiman/settings.toml`) flags what falls below a project's target. Image files (PNG, JPEG, GIF, WebP, BMP, ICO, TIFF) open in a viewer. It fits the picture or zooms it: `+`, `-`, `1` for actual size and `0` to fit, Ctrl and the wheel or a pinch about the pointer, a double click to fit. Drag or the wheel moves it. It's smooth when smaller and shows crisp pixels when zoomed in, with a checkerboard behind transparency. Photos are turned the way their EXIF says. GIFs and WebPs animate. A picture wider than the graphics card holds is shown smaller, and says so. A broken file says what is wrong, and AVIF, HEIC, JPEG XL and PSD say they can't be shown. HTML, CSS and JSON use `vscode-langservers-extracted` if it's on PATH. Format on save runs the project's Prettier or Biome when they are set up, looking in the project's `node_modules` or in the installed VS Code extension, and the doctor names formatters that conflict. Baseline data comes from [web-features](https://github.com/web-platform-dx/web-features) (Apache-2.0), regenerated by `scripts/gen-baseline.py` |
| One Python | The terminal, Run and Python's language server all use the same Python: the project's `.venv`, `venv` or `env`, then `.python-version` with pyenv, `environment.yml` with conda, what was active at launch, then PATH. The status bar names it and why; click it to choose (`python.interpreter`) |
| Languages as data | Add a language with a few lines in `languages.toml` (**Language: Open languages.toml**): extensions, comment, server, root markers, run command. Thirteen ship ready, finding their servers on PATH. **Language: Doctor** shows for the active file what works, what doesn't and why |
| Live preview | Run on an HTML file (or **Preview: Open Live Preview**) shows it in your browser from a server on this computer. Edits appear as you type: stylesheets swap in place, anything else reloads. TypeScript compiles with no setup, `console` output lands in the **PAGE** panel, script errors in Problems, and `Alt`+click in the page jumps to the element's line |
| Page in the editor | On Windows, **Preview: Open Page in the Editor** (or **Page** above an HTML file) shows the live preview's page in a panel beside the code, drawn by the system's web engine (WebView2) in a program of its own (`coiman-preview.exe`), so a page that misbehaves can't take the editor down. Same live updates as the browser preview. **Inspect** (or F12 in the page) opens the engine's own tools: elements and styles, console, network, performance and accessibility. **Reload**, **Open in Browser**, **Close**. The page reaches only this computer (`127.0.0.1`, `localhost`): every other address, and WebRTC, is refused, popups and downloads are blocked, and a note says what was kept from being reached. Its cookies and storage last no longer than the panel. It waits off screen while a dialog, menu or the palette would be under it |
| Problems from running | Errors printed by what Run and run configurations start land in Problems: gcc, clang, javac, Go, MSBuild, tsc and rustc, and crashes in Python, JavaScript, Java, .NET and Rust. `matcher` in `launch.toml` sets a pattern of your own. `Ctrl`+click opens a web address in a terminal |
| Servers over TCP | `[lsp.paths] go = "tcp://127.0.0.1:7000"` connects to a server already running on this computer. `.gd` files use Godot's editor on port 6005; start it first, or run **Language Servers: Restart** after. Other addresses are refused |
| Show document | A server can open a file or a page on this computer; other web addresses are not opened |
| Semantic highlighting | Colors from the server over the syntax colors (`editor.semantic_highlighting`) |
| Symbol highlight | Other uses of the symbol under the cursor are marked |
| Find References | `Shift+F12`, results in the References panel |
| Rename Symbol | `F2`; files that aren't open are opened with the changes unsaved, so you can review and undo |
| Code actions | `Ctrl+.` (quick fixes, refactors) |
| File icons | Every file type gets its own icon, from [Material Icon Theme](https://github.com/material-extensions/vscode-material-icon-theme) (MIT, license in `core/data/file_icons_LICENSE.txt`; `scripts/build_file_icons.py` builds the pack). Language logos remain their owners' trademarks. Test files get a flask on their icon |
| Islands | The window's panels are rounded islands on a darker canvas, in any color theme. `workbench.ui = "classic"` brings back square panels edge to edge |
| Top bar | In the island layout: every menu behind one button, the project with its own initials and color, the branch, what Run starts, Run, Debug, Go to File and Settings |
| Tool rails | In the island layout, icons on both edges of the window open tools on that side; click again to close. Drag an icon to the other rail to move its tool there: the panel's tools take the whole panel to the right. It's remembered with the session |
| Search Everywhere | Shift twice, or the search button, opens one box over files, symbols, commands (the running extensions' too), settings and text. Tab goes through them; Ctrl+P, Ctrl+Shift+P and the rest keep working. `workbench.double_shift` turns Shift twice off |
| Logs | Two files in `<config>/logs`. `coiman-ide.log` says what the app did: commands, files opened, clicks, status messages and each change to what's on screen, with times. `crash.log` holds each panic's place, message, backtrace and the last lines of the log, and notes a session that ended without closing. **Developer: Open Log** and **Developer: Open Crash Log** open them. They stay on this computer and never hold text you type |
| Motion | Panels slide, a line slides between tabs, and rail icons and popups ease in, in under a sixth of a second. `workbench.reduced_motion`, or the system asking for less motion, makes it all immediate |
| File buttons | Beside the tabs, what the active file can do: Preview for Markdown and SVG, Table for CSV, Live Preview for HTML, Tree and Format for JSON, YAML and TOML, Scripts for `package.json`, Header/Source and Flags for C and C++, Log View, Run Tests and Coverage, REPL, and Hex for anything |
| Import from VS Code | **Extensions: Import from VS Code**, or the arrow in Extensions, takes themes, snippets and language names and comments from an installed extension, a `.vsix` or a folder. **Extensions: VS Code Compatibility Report**, or the check mark beside the arrow, lists every installed extension: built in here (and by what), data that imports, a pack, or code that can't run (with the VS Code APIs it calls and what's similar here). An extension's code doesn't run: running VS Code extensions (a Node.js host, webviews, the Open VSX marketplace, language servers from extensions) is being finished on the `vscode-extensions` branch and isn't in releases yet. TextMate colors aren't read; the status bar says what stayed behind |
| Background image | **Background: Choose Image** or **Choose Folder of Images** lays a picture faintly over the window or just the editor, without patching anything. The editor, side bars and panel can have their own pictures over it. Set its strength with `workbench.background_opacity`, a folder's rotation with `workbench.background_interval`, and `workbench.background_random` for no order |
| Theme schedule | `workbench.theme_schedule = "sunrise Coiman Light; 19:00 Coiman Dark"` changes theme by this computer's clock. `sunrise` and `sunset` are worked out here from `workbench.theme_location`, which you type in; nothing looks up where you are. A theme chosen by hand stays until the next time on the list |
| Project tree | The Explorer reads like a JetBrains project tree, going by each language's conventions: a project root row, blue source roots, green test roots, resources with bars, packages with a dot and chains as one `org.example` row (`workbench.compact_folders`), orange build output, a blue square on modules. In every language a file named after the type it declares shows that type in a ring (C, I, E, R, A, @, T, O); Java, Kotlin, Scala, Groovy and C# also drop the extension. A green triangle marks where a program starts and a flask where tests are, in the tree and on tabs. The gutter gets a play button on `main` in some 25 languages. Completion rows use the same rings, from any language server. New (the + button or right click) offers 29 kinds of file, those already in the project first, filling in `package` where it is known. Web projects get the same: `app`, `pages`, `components` as source roots and `public` as resources beside a `package.json`, framework output in orange, rings for components, hooks, pages, routes and CSS Modules, and a file's tests, styles and built files nested under it (`workbench.nest_files`). The gutter gets a play button on each `package.json` script, on `<html>` and `<script>`, on `describe`, and on a page, which opens its address on the dev server, starting it if needed; stylesheets show their colors there. A running dev server's address appears in the status bar. New offers React, Vue, Svelte, Astro, CSS Module and test files according to the project's dependencies. Collapse All and Select Opened File |
| Other tabs | Log views (several at once, kept across restarts), the byte view and images each get a tab beside the files, and go on existing behind other tabs |
| Word colors | COBOL, Lean, Agda, Coq and APL have no grammar here, so they're colored by reading their comments, strings, numbers and keywords |
| SVG | `Preview: Constant Preview` on an `.svg` draws it beside its text, following edits. It reads only the text: no files or addresses the picture names |
| Debugging Go and JavaScript | `F5` on a `.go` file uses Delve (`dlv`, on `PATH` or in `go install`'s folder). On a `.js`, `.mjs` or `.cjs` file it uses js-debug on Node, offered as a small pinned download the first time. TypeScript isn't covered yet |
| Quick fixes | A light bulb in the margin of the cursor's line when the language server offers actions there: yellow for fixes, grey for refactorings. Click it or press `Ctrl+.` |
| Likely problems | Warns while you type about loops that look endless (Python, JS, TS, Java, C, C++, C#, Go, Rust, Zig) and memory that looks leaked (C, C++, Zig; `mem::forget` in Rust). C and C++ also use `clang-tidy`'s analyzer on save if it's on `PATH`, in trusted folders. These are likely findings, not proof: some are wrong and some leaks are missed. `editor.likely_problems = false` turns them off |
| Formatting | `Shift+Alt+F`; `editor.format_on_save = true` formats before saving. Web files use the project's Prettier or Biome, from its `node_modules` or a VS Code extension; other files ask their language server |

Click the server's name in the status bar, or run **Language Servers: Show Status**, for its state,
how long it has been running, memory use, and each task with its elapsed time. **Restart** restarts
that server; rust-analyzer also gets **Reload Workspace**, **Rebuild Proc Macros**, **Run Check** and
**Cancel Check**, and the window shows the size of the build folder.

**Memory use** picks a preset (`lsp.rust_analyzer_memory`): `default`, `low` (fewer cached syntax
trees, no cache warm-up on load) or `minimal` (also no build scripts or proc macros, so code that
depends on them shows false errors). **Own build folder** (`lsp.rust_analyzer_separate_target`)
stops cargo waiting on rust-analyzer's checks, and costs disk because build output is duplicated
under `target/rust-analyzer`; it is off by default. Either change restarts rust-analyzer. When a cargo
job started here waits for the build folder, a bar says what holds it and offers both ways out.
Waits in the terminal aren't detected.

Edits are sent to the server as small incremental changes. **Language Servers: Restart**
restarts them (e.g. after changing `lsp.paths`); `lsp.enabled = false` turns language
servers off.

### Without a language server

A file in a language no server knows (HolyC, a language of your own, a config format) still gets
Coiman's own service, which reads only the text and works on every platform:

- **Go to Definition** (F12) finds the lines that declare the word (`fn`, `def`, `class`,
  `function`, `name = function`, a C-like `type name(...)` at the start of a line), in the file
  and in the project's files with the same extension. One goes there; more are listed in
  References.
- **Completion**: the words the file uses that start like the one being typed, the most used
  first, from the third letter (Ctrl+Space at any time). Not while typing prose (`.txt`, `.md`).

- **HolyC** (`.HC`, `.HH`, TempleOS's C) and **CURSED** (`.💀`, Go with Gen Z keywords:
  `slay`, `sus`, `fr fr` comments, `no cap` … `on god` blocks) are colored, comment with
  Ctrl+/, and get both of the above. Run starts `hcc -jit` (the
  [HolyC compiler](https://github.com/Jamesbarford/holyc-lang), for Linux and macOS) or
  [`cursed`](https://github.com/ghuntley/cursed) when they are on PATH, and says which one is missing
  otherwise. Coiman brings neither.

It is a guess from the text, not an understanding of the language: when a server is there, the
server answers instead.

### Code generation and NULL checks

Ctrl+. (or the light bulb) offers code made here, with no language server needed, after
any the server offers:

- **Java**, in a class: Generate Getters and Setters (or just one kind), a Constructor,
  `toString()`, and `equals()` with `hashCode()`. Only what's missing is offered.
- **C#**, in a class or struct: Generate Properties for fields, a Constructor,
  `ToString()`, and `Equals()` with `GetHashCode()`.
- **C and C++**: a pointer from `malloc`, `fopen`, `strchr` and the like, read before it's
  checked, gets a note on the line, and the yellow bulb offers to add the check after
  the line that set it.

Nothing is changed until an action is picked.

### C and C++

Projects laid out as C courses give them (a `makefile`, MinGW on Windows, and VS Code's
`.vscode/launch.json` and `tasks.json`) run and debug as they do in VS Code:

- **Run** (`Ctrl+Shift+F10` or ▶) builds with the makefile, then runs the program it names
  (`-o prog`, with variables such as `$(EXECUTABLE)` read), in a terminal tab that takes input:
  `make; .\prog.exe`.
  - `make` is used when there is one, else MinGW's `mingw32-make`, found on PATH or in
    `C:\MinGW\bin`, `C:\mingw32\bin`, `D:\mingw32\bin`, `C:\msys64\ucrt64\bin` and the like.
  - A MinGW folder that isn't on PATH is added to the app's PATH when it starts, so make finds gcc
    and programs find MinGW's DLLs.
- **Debug** (`F5`) uses gdb's own debug adapter (gdb 14 or later).
  - It builds first: as `.vscode/launch.json` says when it has a `cppdbg` launch (running its
    `preLaunchTask` from `tasks.json`, with Linux paths such as `/usr/bin/make` and `/usr/bin/gdb`
    replaced by the tools found here), else with the makefile's `debug` target, else with `gcc -g`.
  - The program gets its own console window, for its input and output. Breakpoints, stepping,
    Locals, Watch (`str[i]`) and the call stack work as in VS Code; registers wait behind "show".
- **Doxygen**: `/**` and Enter above a function writes its comment, as VS Code's Doxygen
  Documentation Generator does: `@brief`, one `@param` per parameter, and `@return` unless it
  returns `void`.
  - Above anything else, `@brief`; elsewhere `/**` is closed with ` */`.
  - For C, C++, Java, JavaScript, TypeScript, C#, PHP, Kotlin, Swift, Scala, Groovy and Dart
    (**Settings > Editor > Doc comment templates**).

### Maven

A folder with a `pom.xml` gets a MAVEN section in the Explorer, as the VS Code Maven
extension has it:

- **Projects and modules**, each with its **Lifecycle** (click a phase, or its ▶, to run
  `mvn <phase>` in a terminal tab), **Plugins** with their goals (goals Coiman IDE doesn't
  know are read with `mvn help:describe`), and **Dependencies** as a tree.
- The tree is read from the local repository (`~/.m2/repository`, or `<localRepository>` in
  `settings.xml`) the way Maven resolves it: nearest wins, scopes, exclusions, parents, imported
  BOMs, profiles for this OS and JDK, classifiers such as JavaFX's `win` jars.
  - Conflicts and what isn't downloaded yet are marked. **Resolve Dependencies** (right click) has
    Maven download what's missing and shows its own `dependency:tree`.
- **Maven: Run Goal...**, **Custom Goal...** (with a history), **Show Effective POM**,
  **Add Dependency...** (searches Maven Central, asks the scope, writes it into the pom as
  one undo step and saves), **Resolve Dependencies**, **New Project from Archetype...**
  (quickstart, webapp or simple; inside a parent with `<packaging>pom</packaging>` it's
  added as a module), **Refresh** and **View: Show Maven**, in the palette.
- poms are read again when they change, and the Java language server is told.
- The project's `mvnw` is used first, then `mvn` from PATH. Without either, Coiman IDE
  offers to download Apache Maven 3.9.16 (9 MB, checked against its SHA-512) into its
  config folder. Maven needs Java.

### Converting code

The **Convert Code** extension (Code analysis pack) turns the file in front into another language with
the compilers you have, in trusted folders and once approved, and installs none. Run **Convert Code:
Convert This File**; the **Convert Code** panel has the choices and the result.

| From | To | With |
|---|---|---|
| C, C++ | Assembly, LLVM IR, the file without its includes and macros | GCC or Clang (LLVM IR: Clang) |
| Rust | Assembly, LLVM IR, MIR | rustc, for a file that needs no other crate or module |
| Java | Bytecode | `javac` and `javap` |
| Python | Bytecode | Python; the file isn't run |
| TypeScript | JavaScript | The project's TypeScript, else Node.js 22.13 or later, which takes out the types but doesn't convert `enum` |

- **Each source line stands above what it became**, and a click on it goes there. **This function** and
  **This line** show only the part at the cursor. What is only for the assembler, the linker and the
  debugger is left out, and C++ and Rust names read as in the source.
- **Choices**: how much it's optimized, Intel's or AT&T's way of writing, more flags for the
  compiler, and the processor: this computer's, ARM64, RISC-V 64 or WebAssembly (with Clang, whose own
  headers are then the only ones; Rust needs that target installed). Header folders, macros and the
  language's version are taken from the project's `compile_commands.json`.
- **Again on each save** converts the file again whenever it's saved.
- **Open as Text** and **Save Beside the File** give the whole result as the compiler wrote it. A file
  that was there already isn't replaced.
- **Do both behave the same?** (C and C++, for this computer): builds the file without optimizing,
  builds the result, runs both with each line of arguments and the same input, and compares what they
  print and their exit codes. A difference that isn't the time, an address or a random number means
  the source relies on something C doesn't promise. The file has to be a whole program. Both run with
  your rights in the open folder, so what they write there is written twice.

What other conversions can be trusted, and what comes next, is in [CONVERTING.md](CONVERTING.md).

### Scripts and settings files

The **Scripts and Settings** extension (Code analysis pack) reads shell scripts, cron lines and settings
files while you type. It runs nothing and connects to nothing. What it finds is in the editor and the
Problems panel; **Scripts: Show Scripts and Cron Lines** lists the whole folder.

- **What a script deletes or overwrites**, line by line, in the panel. A problem is shown when:
  - a variable that could be empty would turn `rm -rf "$OUT/"*` into deleting everything on the disk
    (`${OUT:?}` stops there instead);
  - a `cd` could fail just before an `rm`, which would then delete in the wrong folder;
  - a file is emptied before it is read (`sort list > list`).
- **Where a script runs**: bash's own syntax in a script that starts with `#!/bin/sh` is a problem. What a
  Mac's older bash and tools do differently, and lines that end as on Windows, are in the panel. Other
  systems, such as BusyBox, aren't checked.
- **Cron lines in words**, with their next run above them: in a `crontab`, in `cron.d`, and under `cron:`
  or `schedule:` in YAML (GitHub's are in UTC). `*/7` isn't every 7 minutes, and a day no month has
  never comes: both are said.
- **Settings files side by side** (**Scripts: Compare Settings Files**): every `.env` file of a folder,
  or .NET's `appsettings` files, key by key. It says which differ, what the example has and yours
  lacks, and which value wins when the program runs, as Next.js, Vite, .NET or most `dotenv` libraries
  read them. What the code itself falls back to isn't read. Values of keys that look secret are never
  shown, only whether they are the same.

ShellCheck, when you have it, finds more kinds of mistakes: see [Language servers](#language-servers).

## Run, debug and test

Starting programs, stopping them where it matters, and checking that they work.

### Run Program

The green button in the title bar (or `Shift+F10`, or the Run menu) saves your files and runs
the active file the way its language runs, in a terminal tab:

| Language | What runs |
| --- | --- |
| Python | The project's `.venv`, `venv` or `env` if there is one, else `python` |
| JavaScript, TypeScript | `node` (a project's `tsx` for TypeScript if it has one) |
| Java | Finds the class with `main` and its package, even from another file (asks if several fit). `mvn exec:java` or `gradle run` in those projects, otherwise `javac` then `java`. Java 25 classless files run directly |
| C, C++ | Checks for `main`, compiles with `gcc`/`g++` or `clang`/`clang++`, runs. CMake, Make and Meson projects need a run configuration |
| Rust | `cargo run`, `--bin` or `--example` from the file's place (asks if several binaries fit). `rustc` outside Cargo |
| Go | `go run .` in a module, else the file. Only `package main` |
| C# | `dotnet run --project`, or the file alone without a project (.NET 10) |
| Others | Shell, PowerShell, batch, Ruby, PHP, Lua, Perl, R, Dart, Swift, Kotlin; HTML opens in the browser |

Build output goes to the system temp folder, never your project. For anything else, use
**Run: Open Configurations**.

What Run starts is chosen in the title bar: **Current File**, or a configuration. Picking one with
`Ctrl+F5` chooses it too, and the status bar says so. **Run: Run Current File** (`Ctrl+Shift+F10`)
and the ▶ beside `main` always run the file in front, whatever is chosen. Every way of running
saves changed files first. Programs start in the folder the project is opened at.

- **Run** (`Shift+F10`): the title bar button shows only for files that can run, and its tooltip
  names the program and command before you click (`(project)` when the file stands for its package).
  - In a Cargo project, what runs comes from `cargo metadata`: a file that starts a target runs that
    target (tests and benches through `cargo test` and `cargo bench`), and modules, the library and
    `Cargo.toml` run the package's program.
  - C# reads `OutputType` and solutions, C and C++ use `add_executable` and `make run`, and
    `package.json`, `Makefile`, `Dockerfile` and Compose files offer what they define.
  - `F5` follows the same rules for Rust, and says so for other languages. The gutter also runs
    single Go, Python and JavaScript or TypeScript tests.
  - Anything else says why it can't, beside the button

### Terminal

- Integrated terminal (`` Ctrl+` ``): real shells in a pseudo-terminal (ConPTY on Windows) with
  alacritty's emulator, so PowerShell/bash line editing, colors and full-screen programs (vim, less,
  htop) work.
  - Several terminals as tabs (`` Ctrl+Shift+` `` for a new one), 10,000 lines of scrollback (wheel,
    `Shift+PageUp/Down`), drag to select, `Ctrl+C` copies a selection or interrupts, right-click
    copies, `Ctrl+V` pastes (bracketed paste).
  - A paste whose lines would run by themselves, or with characters that don't show, is asked about
    first, those written out (`terminal.ask_before_paste`); control characters in it are never sent.
  - **Pop Out** moves the terminal into its own window; closing that window puts it back in the
    panel.
  - Ctrl+click on `file:line[:col]` in the output (`src/main.rs:12:5`, `File "a.py", line 3`,
    `Program.cs(10,7)`, `at x.js:4:2`) opens the file there; with Ctrl held, a file that exists is
    underlined.
  - **Profiles**: the ▾ beside + (or **Terminal: New Terminal With Profile...**) starts any shell
    found (Windows: PowerShell, PowerShell 7, Command Prompt, Git Bash, MSYS2, WSL; elsewhere the
    shells in `/etc/shells`) or one of your own, `[[terminal.profiles]]` with `name` and `command`.
  - **Terminal: New SSH Terminal...** (the Remote over SSH extension) lists the hosts named in
    `~/.ssh/config` and opens a terminal running `ssh` to the one picked (ssh asks for a password or
    passphrase there); the tab stays open after ssh ends, with its last words.
  - **Split** (the split button or `Ctrl+Shift+5`) shows a second terminal beside the active one; a
    click gives one the keyboard.
  - The shells open when Coiman closes start again next time, in their folders, with the split
    (`terminal.restore`); programs run in a tab don't.
  - **Maximize Panel** (the corners button, or **View: Toggle Maximized Panel**) gives the panel all
    the room the editor had, and restores it.
  - The shell is `terminal.shell` (default: PowerShell on Windows, `$SHELL` elsewhere).
  - **Command colors** (`terminal.highlight_commands`): what is typed at a shell's prompt (bash,
    zsh, Command Prompt, PowerShell), and the commands sent before, take the theme's colors:
    commands, keywords, options, text, variables, operators, comments.
  - A line the shell colors itself (PowerShell with PSReadLine, fish) is left as it is, and so are
    other programs' prompts
- Terminal search (`Ctrl+F` in a terminal): scrollback included, across wrapped lines, with match
  case; `Enter` and `Shift+Enter` move through matches
- Terminal command history, suggestions and project commands come with the **Terminal
  Commands** extension (see [Extensions that come with Coiman](#extensions-that-come-with-coiman)).

### Debugging (CodeLLDB)

Coiman IDE debugs through [CodeLLDB](https://github.com/vadimcn/codelldb) over the Debug
Adapter Protocol. It uses `debug.codelldb_path`, then its own copy in
`<config>\codelldb`, then an installed VS Code CodeLLDB extension. If none is
found, the Debug view offers to download it (about 135 MB once unpacked). Nothing is
downloaded unless you click **Download**.

- **Start**: `F5` builds with cargo and debugs a binary (asks which one when there are
  several). The bug button next to Run in the Testing view, or `Ctrl+; Ctrl+C`, debugs
  the test at the cursor. The program runs in a **Debug:** terminal tab, so it can read
  input too.
- **Print debugging**: values printed by `dbg!` in any terminal or in test output collect in the
  **DBG** panel, where a filter narrows them and clicking a location goes to the call.
  - The latest value, and how many were printed, show beside each call while the line still holds
    it.
  - **Rust: Remove dbg! from This File** and **from Workspace** take the calls out and keep what
    they evaluate: `dbg!(f(x))` becomes `f(x)`, and `dbg!(x);` goes entirely.
  - Workspace removal asks first and leaves files open and unsaved to review or undo. Calls holding
    comments stay. Not done yet: comparing with logpoints, and reading `dbg!` in the Debug Console
- **Breakpoints**: `F9` or a click left of a line number. **Debug: Add Conditional
  Breakpoint...** pauses only when an expression is true. **Debug: Add Logpoint...**
  prints a message to the Debug Console without pausing. The BREAKPOINTS list enables,
  disables and removes them.
- **Function breakpoints**: type a function's name under BREAKPOINTS (Enter) to pause when it
  is entered, with debuggers that take them (gdb, CodeLLDB, debugpy, Delve, js-debug).
- **Exception breakpoints**: the EXCEPTIONS list shows what the debugger offers, such as gdb's
  C++ exceptions when thrown, re-thrown or caught, or debugpy's raised and uncaught exceptions.
  Choices are kept for the next session.
- **Data breakpoints**: while paused, **on change** beside a variable pauses when it is written.
  CodeLLDB uses data breakpoints; gdb, whose adapter has none, uses its own watchpoint on the
  variable's memory (`watch -location`), so only the names at the top of a scope offer it there.
  They last for the session.
- **Breakpoint groups**: right-click a line or function breakpoint in BREAKPOINTS and type a name to
  start a group, or move it to a group there is, or out of its group.
  - Each group shows under its name with how many it holds; its box turns them all on or off at once
    (half-filled when some are on), and its cross undoes the group, leaving the breakpoints.
  - Groups are kept between runs and go into exports.
- **Export and import**: **Debug: Export Breakpoints...** saves line, function and exception
  breakpoints to a JSON file (paths inside the project are relative, so the file travels with it);
  **Import Breakpoints...** adds a file's breakpoints to those set.
  - Both are under BREAKPOINTS too. Without exporting, each project's line, function and exception
    breakpoints are kept between runs of the app.
- **Remote debugging**, the Remote Debugging extension of the Containers pack (`workspace-read`,
  `workspace-write`; programs `ssh`, `scp`), in its panel: **Debug: Remote (gdbserver)...** debugs a
  program on another machine with gdb, using a copy of the same build here for its symbols.
  - **Start gdbserver over ssh** runs `ssh host gdbserver :PORT program args` with key login only
    (no password prompt), and `-L` carries the port here (to another local port if the same number
    is taken); **Copy the program there first** sends it with scp.
  - **ssh options** go to both ssh and scp (`-i key`, `-o Port=2222`, `-F file`).
  - **Connect to a gdbserver running** attaches to `host:port`. gdbserver stops the program as gdb
    connects; Continue runs it to the breakpoints.
  - If gdb hears nothing for 15 seconds the debug console says so (wrong host or port, gdbserver not
    running), and Stop gives up.
  - Stop ends the program, gdbserver and ssh; Restart starts it all again. The form is kept in the
    project's `.coiman/remote_debug.toml`.
- **Attach to a process**: **Debug: Attach to Process...** (also in the Run menu) lists what's
  running, then asks which debugger: gdb, CodeLLDB, debugpy, js-debug or Delve, the likeliest first
  (debugpy for `python.exe`, js-debug for `node.exe`).
  - Stop detaches and leaves the program running. Attaching debugpy to a Python without it offers to
    install it first.
- **Controls**: `F5` continue, `F10` step over, `F11` step into, `Shift+F11` step out,
  `F6` pause, `Shift+F5` stop, `Ctrl+Shift+F5` restart.
- **Debug view** (`Ctrl+Shift+D`): variables, watch expressions, call stack and
  breakpoints. Rust types show readably through CodeLLDB's Rust formatters: `Vec` and
  `HashMap` with their sizes and items, `String`, `Option`. Expanded variables stay
  expanded while stepping.
- **Debug Console** (`Ctrl+Shift+Y`): log point messages and the exit code. While paused,
  it evaluates expressions in the selected frame. Prefix LLDB commands with `` ` ``.
- **Not into std**: stepping skips `std`, `core` and `alloc`. Set
  `debug.step_into_std = true` to step into them.

### Run, test and check (Cargo)

- **Run configurations** live in `.coiman/launch.toml` (commit it to share them): `name`, `command`
  (run through the shell, so pipes and `&&` work), optional `cwd` and `env`.
  - Without the file, Coiman IDE offers what Cargo implies: run each binary, test, check and clippy
    the workspace.
  - The title bar's **Current File** selector sets what Run starts: the active file, or a
    configuration, remembered per folder.
  - `Ctrl+F5` runs the selected configuration (asks the first time), **Run: Select and Start
    Configuration...** picks another, **Run: Open Configurations** creates the file.
  - Each run gets a terminal tab that stays open with its exit code.
- **Testing view** (flask icon): every `#[test]` (also `#[tokio::test]`, `#[rstest]`,
  `#[test_case]`) found in the source, grouped by file and module, with its last result.
  - Run all, one file, one module or one test. Run buttons also sit in the editor gutter next to
    each test and test module, showing pass/fail after a run.
  - `Ctrl+; C` runs the test at the cursor, `Ctrl+; F` the current file, `Ctrl+; A` all.
- **Runner**: `cargo test`, or `cargo nextest` when it is installed
  (`cargo.test_runner = "auto" | "cargo" | "nextest"`). Output streams into the **Output**
  panel (`Ctrl+Shift+U`); runs can be cancelled.
- **Check and clippy**: **Cargo: Check** / **Cargo: Clippy** put compiler errors and
  warnings in Problems and the editor. `cargo.check_command = "clippy"` makes rust-analyzer
  run clippy instead of check on every save.

### Testing extras

The **Testing Extras** extension (Code analysis pack) adds, in the **Testing Extras** panel, four
tabs about tests. It runs the tools you have, in trusted folders and once approved, and installs
none: one that isn't there is named, with the command that installs it. What a run prints shows as
it goes, **Stop** stops it, and **More arguments** are passed on to the tool.

- **Mutation** (**Testing: Mutation Testing**): the tool changes the code a little at a time and
  runs the tests; a change no test notices is a gap in them. **cargo-mutants** (the whole project,
  or the Rust file in front), **mutmut**, **Stryker** (StrykerJS, run from the project's own
  `node_modules`; the whole project or the file in front) and **Stryker.NET**. The results are read
  from what each leaves: `mutants.out`, `mutants/` (mutmut 3), `mutmut results` and `mutmut show`
  (mutmut 2, whose surviving mutants are asked for one by one, the first 60 with their line),
  `reports/mutation/mutation.json` and the newest `StrykerOutput`. So a run made in a terminal or
  by CI shows too, after **Read again**.
  - Each surviving mutant is listed with its file and line, to open, and is a note on that line in
    the editor and in Problems. Code that no test runs is told apart.
  - The score is the share of mutants the tests noticed (one that made them hang counts).
  - A file changed since the run says so in the list, and its notes go: its lines may have moved.
  - Stryker runs in the open folder only; reports of packages in its subfolders are read.
- **Properties** (**Testing: Property-Based Tests**) lists the tests of proptest, quickcheck and
  Hypothesis, with **Open** and **Run** (`cargo test`, or pytest), and the failing example each
  shrank to: from what the last run printed, from proptest's regression files
  (`proptest-regressions/`, `*.proptest-regressions`) and from Hypothesis' patches
  (`.hypothesis/patches`).
  - A failing example of the last run is a note on its test.
  - A regression file doesn't say which test an example is of: it's told by the names of its values,
    and where two tests have the same ones it is listed apart.
- **Fuzzing** (**Testing: Fuzzing**) lists the targets of cargo-fuzz and Atheris, with **Fuzz** (for
  the seconds set) and the inputs that made each fail.
  - **Show** shows one as hex and as text (the first 4 KB), **Run again** runs the target on it
    once, to see whether it still fails. cargo-fuzz needs nightly Rust: **Nightly** runs
    `cargo +nightly`, and rustup is told not to fetch a toolchain that isn't there.
  - Atheris' inputs go to `fuzz-artifacts/` beside the script, with a `.gitignore` of its own.
- **Environments** (**Testing: Test Environments**): named sets of environment variables in
  `.coiman/test-environments.toml`.
  - Every run in the panel has a choice of one, remembered for the project; **Run cargo test**,
    pytest, `npm test`, `go test` or `dotnet test` runs all the tests in it.
  - The Testing view's own runs don't use them.

  ```toml
  [local]
  DATABASE_URL = "postgres://localhost/test"
  API_KEY = { env = "MY_API_KEY" }
  ```

  A secret has no place in the project: `{ env = "NAME" }` reads it from that variable when a run
  starts, and a run is refused when it isn't set. The panel's form refuses to write a value that
  looks like a secret, and one written by hand is hidden and flagged. Values read that way are
  blotted out (•••) of what the run prints. `PATH`, `HOME` and the like can't be set.

### Run history

**Testing: Show Run History** keeps every test run, build, check and program started with Run,
per project and between sessions (the last 100 of each).

- **Test runs:** newest first, with what passed, failed and was skipped, and how long the run took.
  - A picked run shows what changed since the run before by the same runner: tests that broke, were
    fixed, got slower (half as long again, and 100 ms more), are new or are gone.
  - Its failures show with their message, and how many runs in a row each has failed. **Run the
    failed ones again** runs just those Cargo tests (`cargo test -- … --exact`, or nextest's
    filter).
- **Flaky:** tests that both passed and failed in their last 10 runs, those that flip most
  first, each run a dot.
- **Builds:** `cargo check` and `cargo clippy`, and programs started with Run, with how long
  they took, their exit code, the errors and warnings their output reported, and the first
  error, which opens the file there.

Cargo's tests and every Testing runner (pytest, Go, Jest and the others) are recorded.

### Profiling

- **Run: Profile Current File** runs the file to its end under a sampling profiler, then shows the
  **PROFILE** panel.
  - Python files use **py-spy** (`pip install py-spy`; Coiman finds it on `PATH` or where pip put it
    for the project's Python). On Linux, anything Run can run uses **perf**.
  - The profiler is a program of its own; Coiman doesn't install it.
- The panel has a **flame graph**: the outermost calls on top, what they called below, each as wide
  as its share of the time.
  - Hover for the name, file and line, and its share.
  - A run here also gives the time (samples × 5 ms at 200 a second) beside each share; fewer than 10
    samples are flagged, as the run was too short or the profiler started late.
  - Click a function to zoom into it, click the top row to zoom back out, and double-click to open
    its code.
  - **Hottest** lists functions by time spent in themselves (then with what they call), each a link
    to its code.
- **Compare**: once there's a profile before this one, the panel's Compare box shows each
  function's share of the time before and now, and the change, biggest first, slower in red
  and faster in green. Shares, not times, so runs of different lengths compare.
- **Profile: Open Profile File...** reads a profile made elsewhere: collapsed stacks
  (`main;work;fib 12`, what py-spy's `raw` format and flame graph tools write) or `perf script`
  output.

#### Calls and memory (Python)

The **Python Calls and Memory** extension (Code analysis pack) runs the Python file in front to
its end under what comes with Python, nothing to install, and shows the results in its panel:

- **Python: Count Calls (cProfile)**: how many times each function was called (a recursive one
  says how many calls came from outside), its own time, its time with what it calls, and the
  time a call. Most called first.
- **Python: Memory by Line (tracemalloc)**: the peak, and the memory each line still holds at
  the end, with how many objects and the line's code. A line holding 100,000 objects or more, or
  over 1 MB and a tenth of the peak, is in red.
- **Only the project's own code** (on at first) hides Python's and libraries' functions and
  lines; **Open** goes to the code. What the program printed is shown below, apart. An
  exception says where the results stop; `input()` gets nothing.
- C, C++ and Rust aren't counted yet: the sampling profiler above shows their time.

### Benchmarks

The **Benchmarks** extension (Code analysis pack) keeps a history of the project's benchmark
runs, in the **Benchmarks** panel (**Benchmarks: Show History**).

- **Run benchmarks** (**Benchmarks: Run and Record**) runs `cargo bench --workspace` (Criterion's
  results, or `#[bench]`'s on nightly Rust) or, in a Go module, `go test -bench`, showing what it
  prints as it goes.
  - A harness of the project's own is read too when it prints a table with a `p50` column (Coiman's
    own `cargo bench` does): each row's p50 is its time. **Stop** stops it.
- With neither a `Cargo.toml` nor a `go.mod` at the top of the folder, the panel says there is no
  supported benchmark setup, and names the build tool it found instead (Maven's `pom.xml`,
  Gradle, npm): their benchmarks, such as JMH, aren't run. Runs kept from before can still be
  forgotten.
- Each run is kept with the commit it was made at (`abc1234+` when there were changes not
  committed), at most 100 runs per project, in the extension's own storage.
- The latest run is shown against the one before: each benchmark's time, what it was, and the
  change. Slower by more than the **threshold** (10% at first, set in the panel) is a
  **regression**, in red, and a message says how many there were; faster by as much is green.
- A plot shows each benchmark over the runs, as a percentage of its first run, so benchmarks of
  very different lengths fit together.
- **Compare** picks any two runs (by commit and time) and shows the same table between them.
- **Forget runs…** clears this project's history, after asking.

## Git and review

Commits, branches, conflicts and reading changes.

### Source control (Git)

Uses the `git` command line, like VS Code. Fetch, pull, push, clone and publishing reach the
network, and only when you ask. All git work runs in the background.

- **Setting up**: Source Control says when Git isn't installed (with a link to git-scm.com).
  - When Git doesn't know your name and email, a card says so and opens a form: they're what Git
    writes into each commit, set for all repositories (`git config --global`) or only this one, and
    the form explains that signing in to GitHub doesn't set them (GitHub links commits to your
    account by that email).
  - Otherwise one line says who you commit as, with **Change** (**Git: Set Commit Author**).
- **Starting a repository**: a folder that isn't one offers **Initialize Repository** (`git init`,
  first branch `main`) and **Clone Repository...** (**Git: Clone**): a URL, then the folder it goes
  into; it opens when done.
- **Remotes**: listed under Remotes, each with an × to remove it; a form adds one (the first is
  `origin`). **Publish to GitHub** creates the repository on GitHub, adds it as `origin` and pushes,
  through the GitHub CLI (`gh`, signed in with `gh auth login`); without it, it says how else.
- **What a commit would leave behind**: before it's made, the lines it adds are looked through for
  debugger calls (`dbg!`, `debugger;`, `breakpoint()`, `var_dump`…), tests run alone (`it.only`),
  conflict markers, and prints in a file that had none.
  - They're listed, a click opens one, and **Commit Anyway** goes ahead. Comments and lines marked
    `leftover:ok` aren't asked about, nor what a merge brings in; `git.ask_leftovers` turns it off.
- Under the branch, one line says where it stands: up to date with `origin/main`, commits to push
  or pull, not on the remote yet (Push publishes it), or no remote yet.
- Git's errors come with what they mean and what to do: no author set, signing in, an SSH key not
  accepted, a branch with no upstream, a rejected push, a remote not found, no connection.
- **Git Graph**, an extension of the Git pack (`workspace-read`; program `git`), in a panel (**Git:
  Show Graph**): every branch's commits with lines for branches and merges, branch and tag names,
  author and age; a click lists a commit's files (**Show change** shows one).
  - Right click a commit to **cherry-pick** it onto the current branch, **revert** it, **create a
    branch** there, or **rebase interactively from here**: the commits after it, oldest first, to
    move up and down (↑ ↓) and pick, reword, squash, fix up or drop (changing a message rewords it),
    then **Start rebase**.
  - On a branch (or commit) also: **Compare with the Current Branch** (the commits only on each, and
    the files it changed since they parted, each opening its change), **Merge into the Current
    Branch** and **Rebase the Current Branch onto** it.
- **Worktrees** (the button at the top of the Git Graph, or **New Worktree for…** on a branch): the
  repository's working folders, each on its own branch, with **Open** (as the project) and
  **Remove…** (asks first; **Even with changes** forces it).
  - A new one takes a branch (an existing one, or **New branch** from the current commit) and a
    folder, named `<repository>-<branch>` beside it unless typed.
  - Ones whose folder is gone can be forgotten.
  - While a merge, cherry-pick, revert or rebase waits on conflicts, the graph says so, with
    **Resolve conflicts…** (the Merge Conflicts window), **Continue** and **Abort**.
  - **Refresh** reads the graph again after work done elsewhere.
- **GitHub Actions**, an extension of the Containers pack (`workspace-read`; program `gh`)
  (**GitHub: Show Actions**): its panel lists the repository's latest workflow runs (or **Only
  failed**), each with its workflow, branch, state and age.
  - A run shows its jobs and steps; a failed one has **Log of what failed** (only the errors and the
    lines before each, or the whole log, 3,000 lines at most), **Re-run failed jobs…** (asks first:
    it uses GitHub's minutes), **Open on GitHub**, and **Open in workflow** on a failed step, at its
    line in the workflow file.
  - It all goes through the `gh` program and your GitHub login.
- **Merge Conflicts** (**Git: Resolve Merge Conflicts**, or **Resolve Merge Conflicts…** in
  Source Control): while a merge, cherry-pick, revert or rebase waits on conflicts, each
  conflicted file shows its conflicts side by side, current and incoming (and what both
  started from, when git wrote it), with **Accept Current**, **Accept Incoming**, **Accept
  Both** and **Both, Incoming First**, or a **Result** to write by hand and **Use This Result**;
  **Open in Editor** for anything else. **Mark as
  Resolved** stages the file; **Continue** goes on once every file is, **Abort** gives the
  operation up.

- **Gutter markers** beside the line numbers: green added, blue modified, red wedge for deleted
  lines, compared with the index.
  - Click one to see the old lines and **Stage** or **Revert** just that change; `Alt+F5` /
    `Shift+Alt+F5` jump between changes; `Ctrl+K Ctrl+Alt+S` stages and `Ctrl+K Ctrl+R` reverts the
    change at the cursor, or only the selected lines when there is a selection.
  - Reverting edits the buffer, so it can be undone.
- **Inline blame** after the cursor line ("You, 3 days ago • Fix parser"), including
  unsaved edits; `git.blame_inline` or **Git: Toggle Inline Blame** turns it off.
- **Source Control view** (`Ctrl+Shift+G`): commit message (`Ctrl+Enter` commits), staged, unstaged
  and conflicted files with stage / unstage / discard (discard asks first), and **Stage All and
  Commit** when nothing is staged.
  - **Pull**, **Push** (publishing a new branch) and **Fetch** show how many commits each way; they
    run only when you ask, using your Git credentials.
  - **Amend last commit** replaces the last commit. **Stash** puts all changes away, with **Apply**,
    **Pop** and **Drop** on each stash.
  - **History** lists the latest 200 commits; click one for its files, and a file for what the
    commit changed (**Git: Show History**).
- **Side-by-side diff**: click a file for index vs working tree (or HEAD vs index for
  staged files), with per-change Stage / Revert / Unstage, previous/next change and
  **Ignore whitespace**.
- **Branches**: the branch in the status bar (with `*` for uncommitted changes and
  ahead/behind counts) opens **Git: Checkout to...**, which can also create a branch.
  Switching runs in the background and open files reload when they change.
- **Git Tools**, an extension of the Git pack (`workspace-read`, `workspace-write`; program
  `git`), in a panel with a tab for each:
  - **Search History** (**Git: Search History...**): commits by words in the message, by author, by
    file or folder, or by a change: **Added or removed text** finds the commits where a name or text
    came in or went out (`git log -S`), **Changed lines matching** takes a regular expression
    (`-G`).
    - It can be kept to a file or folder, and cover all branches. A commit lists its files (a click
      shows what it changed in one) and, for a change search, the lines that match.
  - **Submodules** (**Git: Submodules**): each one's folder, state (up to date, not fetched,
    at another commit, in conflict), URL and branch, with **Fetch** (at the recorded commit),
    **Newest** (its branch's newest commit; commit to record it) and **Remove…** (asks
    first). **Fetch all** fetches every one; a URL and a folder add a new one.
  - **Hooks** (**Git: Hooks**): the scripts Git runs at points of its work, each on, off, an example
    only, or none.
    - **Create** writes a shell script and opens it, **Off** renames it so Git skips it (**On**
      brings it back), **Run** runs it now as Git would and shows what it printed.
    - A `core.hooksPath` set by a tool such as Husky is shown.
  - **.gitignore** (**Git: Explain .gitignore**): every rule, from which file and line, and
    what it hides now (a click lists it); a rule that hides nothing can go. **Why is … ignored?**
    names the rule that hides a path; **New rule** shows what a rule would hide (and the tracked
    files it would match, which stay tracked) before **Add to .gitignore**.

### Code review

The **Code Review** extension (Git pack) reviews the open folder's changes on this computer,
in the **Code Review** panel (**Review: Show**). Nothing is sent anywhere.

- **Compare with** a branch or a commit (`main` or `master` at first, when there is one; empty
  is the last commit): the files changed with the lines added and removed, and files Git
  doesn't track yet. **Diff** shows a file's changes, **Open** opens it.
- **Review: Comment on This Line** comments on the line the cursor is on. The comment shows
  above that line in the editor (click it to find it in the panel), and follows its line
  when lines are added or removed above it. When the line itself changes, the comment says
  it's outdated.
- Each comment can be **replied** to, **resolved** (its mark leaves the editor), reopened,
  or deleted (after asking).
- The **verdict** (comment, approve or request changes) and a summary for the author.
- **Export as Markdown** (or **Review: Export as Markdown**) opens the review as Markdown,
  ready to paste into a pull request: the verdict, the summary, the files changed and the open
  comments with the code they're on and their replies.
- The review is kept per folder in the extension's own storage, across restarts.

## Understanding a project

Pictures, reports and checks of a whole project.

### Architecture

The **Architecture** extension (in the Code analysis pack) reads which file imports which, for
Rust, Python, JavaScript and TypeScript (and Vue and Svelte components), Java, C#, Go, and C and
C++. It reads the import lines
and finds them among the project's files, without a build or a language server, in steps, so a
project of a few hundred files takes about a second and the editor stays responsive. Libraries
from outside the project are left out.

- **Architecture: Show Dependency Graph**: the files in layers, what a file uses below it,
  imports in a cycle red, test files green, in the graph window (drag, zoom, find, a click
  lights what a file is linked to, a double click opens it). **Architecture: Show Folder
  Graph** shows folders instead, each line labelled with how many imports it stands for.
- The **Architecture** panel lists the **cycles** (files that import each other round in a
  circle, largest first), the **most used** files (with how many use them and how many they
  use), and the **unused** ones (nothing imports them and they import nothing; entry points
  and scripts show here too).
- **Architecture: Impact of Current File**: the files a change to the file in front reaches,
  each with how many steps away, and the tests among them, in the panel; the graph shows just
  them.
- **Architecture: Check Rules** (and every file graph's report): the imports that break the
  project's own rules, in `.coiman/architecture.toml`, each opening the import's line and
  saying which rule:

  ```toml
  # From the top down: a file may import its own layer and those below, never one above.
  layers = ["src/ui/**", "src/app/**", "src/domain/**", "src/infra/**"]

  [[rule]]
  from = "src/ui/**"
  not = ["src/db/**"]
  why = "the UI goes through the services"
  ```

  Paths are globs (`**` any folders, `*` part of a name); one without `*` is a file or
  everything under a folder. A file in no layer has no layer rule.
- **Architecture: Show Build Graph**: the project's own packages and how they depend on each other,
  read from the build files without a build: Cargo (`Cargo.toml` with `[package]`; a renamed
  dependency by its `package`), npm, pnpm and yarn (`package.json` names), Gradle (the settings
  file's `include`, then `project(':x')` and `projects.x` in each build file) and Maven (`pom.xml`
  modules by `artifactId`).
  - Dev, build and test dependencies are labelled; packages in a cycle are red. The panel lists each
    with how many use it and how many it uses.
- **Architecture: Changes Since...**: how the imports changed since a commit, tag or branch
  (`HEAD~1` at first).
  - `git diff` says which source files changed; those are read as they were (`git show`), the graph
    is made again from them, and the two are compared: new cycles, imports added and removed, cycles
    gone, files added and removed.
  - It needs `git` approved.
- **Export SVG...**, **Copy Mermaid** (a flowchart, one subgraph per folder, colours kept),
  **Copy PlantUML** and **Preview Mermaid**.

Rust: `mod x;` means a file contains another, not that it uses it, so it makes no edge.
Paths through `crate::`, `super::`, `self::`, other crates of the workspace and child modules
count. Python: absolute, relative and `from x import y` of a module. JavaScript and TypeScript:
relative paths, `@/` and `~/` for `src`, `index` files, `require` and dynamic `import()`.
Java: imports, wildcards, static imports and classes of the same package. C#: types through
`using` and the namespace. Go: packages of the module in `go.mod`. C and C++: `#include` of the
project's own headers.

### Code health

The **Code Health** extension (Code analysis pack). **Code Health: Check Project** reads the
project's files in steps, Git-ignored ones and folders such as `node_modules`, `target` and
`dist` left out, and shows what it found in the **Code Health** panel, one tab at a time (the
buttons at its top, each with how many it found; **Scan again**). A click on a place opens the
file there. The package managers (`cargo`, `npm`, `python`, `poetry`, `uv`) and `git` run only
as far as they were approved at install, in trusted folders.

- **Gates** and the project's own settings, in `.coiman/health.toml`:

  ```toml
  ignore = ["vendor/**", "**/*.generated.rs"]   # paths no check reads

  [[allow]]                 # a finding allowed on purpose
  check = "security"        # secrets, security, complexity, debt, duplicates, undocumented, unused
  path = "src/ffi/**"       # optional: everywhere
  rule = "unsafe"           # optional: words the finding has
  why = "the FFI layer needs unsafe"

  [gates]                   # the most of each the project accepts
  secrets = 0
  security = 0
  complexity = 15           # the most complex function
  debt = 50
  ```

  Allowed findings leave their tab and are listed under **Allowed on purpose**, with why.
  The **Gates** tab says which gates pass and fail (its button counts the failing ones), and
  Check Project's message says it too. A mistake in the file (an unknown check, an allowance
  with no `why`) is shown there.
- **Security:** code an attacker could use, in four groups, each place with why it's there
  and the group with what to do about it. Lines are read one at a time, so these are places
  to look at, not proof; a line with `nosec` or `coiman:allow` in it is left out, and so are
  comments.
  - **SQL built from strings** (injection), in Python, JavaScript and TypeScript, Java,
    Kotlin, C#, Go, PHP, Ruby and Rust: SQL text joined with a value (`+`, `%`, `.format`),
    a value put in with `f"…{x}"`, `` `…${x}` `` or `$"…{x}"`, and SQL made by `format!`,
    `fmt.Sprintf`, `String.format` or `sprintf`. Parameters (`?`, `$1`) aren't reported.
  - **HTML made from data** (cross-site scripting): `innerHTML`, `outerHTML`,
    `insertAdjacentHTML` and `document.write` given a value, React's
    `dangerouslySetInnerHTML`, Vue's `v-html`, Svelte's `{@html}`, Angular's
    `bypassSecurityTrust…`, Django's `mark_safe` and `Markup` and Flask's
    `render_template_string` given a value, Jinja's `|safe`, and PHP echoing `$_GET` and the
    like.
  - **C and C++ calls that can write past a buffer:** `gets`, `strcpy`, `strcat`, `sprintf`,
    `vsprintf` (and their wide forms), and `scanf` with a `%s` that has no width.
  - **Rust unsafe code:** each `unsafe` block, function, impl, trait and extern block, saying
    whether a `// SAFETY:` comment (or a `# Safety` doc section) explains why it's sound.
- **Debt:** the `TODO`, `FIXME`, `HACK` and `XXX` notes in comments (in capitals, as a word):
  how many of each, by area (the project's top folders; `src/…` and `crates/…` one level
  deeper), by age (under a month to over two years) and the months the ones still here were
  written, then the notes themselves, oldest first, each opening its file at the line. Their
  ages come from `git blame`, one file at a time, when `git` was approved at install; without
  it the notes are listed and the tab says why they have no ages.
- **Secrets:** keys and tokens by their shape: private keys, AWS, GitHub, GitLab, Slack,
  Stripe, Google, npm, OpenAI-style keys, JSON Web Tokens and passwords in URLs. It also
  finds quoted passwords and keys assigned in code that look random enough to be real, and
  unquoted ones in settings files (`.env`, `.ini`, `.properties`, YAML).
  - Values from the environment and placeholders (`${KEY}`, `changeme`, `<token>`) aren't
    reported.
  - A line marked `gitleaks:allow`, `pragma: allowlist secret` or `not-a-secret` is skipped.
  - What's found shows masked: only its first four characters.
- **Complexity:** each function's cyclomatic complexity and length, through the editor's own
  parser (tree-sitter, asked with `syntax-functions`), for
  Rust, Python, JavaScript, TypeScript, Java, C, C++, C# and Go. It shows the 200 most
  complex. Up to 10 is plain, to 20 complex, above that very complex.
- **Undocumented:** public items with no doc comment, each a link to its line: Rust's `pub`
  items (no `///` above), Go's exported names (no `//` above), Python's public top-level `def`
  and `class` (no docstring), JavaScript's and TypeScript's `export`s (no `/** */` above).
  Tests are left out.
- **Project: Generate Overview** (Code Health) writes a Markdown page about the open folder
  and opens it: the README's title and first paragraph, files, lines of code and test
  files, the build files found, languages with files and lines, the largest top-level folders
  and files, and from `git` the branch, commits, first and last dates, authors and last tag.
  Tests inside code files (Rust's `#[cfg(test)]`) aren't counted as test files.
- **Project: Show Session Statistics**: active time per project and day, kept on this computer only
  (`activity.json` in the config folder).
  - Time counts while the window is in front and something was typed or clicked in the last two
    minutes.
  - The page shows today, the last 7 and 30 days, the days with use, today's projects, the last 14
    days and every project's total.
- **Architecture: Show Flow of Function at Cursor** draws the function around the cursor as a
  Mermaid flowchart, opened with its preview: ifs with yes and no, matches and switches with each
  case, loops with each and done, returns and throws to the end, breaks out of their loop, continues
  back to it; plain statements in a row share one box.
  - Rust, Python, JavaScript, TypeScript, Java, C, C++, C# and Go. A `let … else`, a `?`, or a match
    inside a larger expression stays inside its box.
  - **Show Activity Diagram of Function at Cursor** draws the same as a UML activity diagram.
- **Architecture: Show Sequence Diagram of Function at Cursor** (the same languages): the project's
  functions it calls, in order, as a Mermaid sequence diagram.
  - Ifs, matches and switches are `alt` or `opt` blocks, loops `loop` blocks; calls are followed
    into the functions they reach, across files, up to four deep and 120 calls.
  - A lifeline is a type, or a file for functions outside one.
  - Calls are followed by name, without a build: to the same type for `self` and `this`, to the type
    or module a call names, to the same file, or to the only function of that name.
  - One that could be several isn't drawn, nor is a library's. A method whose name is the project's
    only one of that name is taken to be it, whatever it's called on.
- **Architecture: Show Data Flow of Function at Cursor** (the same languages): how values get from
  the parameters and the object's fields, through variables and calls, to what the function
  returns and keeps. The order things happen in, and which branch, isn't shown.
- **Architecture: Show Component Diagram** (the Architecture extension): the project's packages
  (Cargo, npm, Gradle, Maven), or its folders without them, as UML components; the files others
  import as the interfaces they provide, and a dashed arrow from each component that requires one,
  with how many of its files do.
  - With the PlantUML text under it. The 30 largest components, four interfaces each.
- **Remote over SSH**, an extension of the Containers pack (`workspace-read`, `terminal` for the ssh
  config; programs `ssh` and `tar`), in the **Remote** panel.
  - **Remote: Open SSH Folder...** works on a folder on another machine: it asks for the ssh host
    (the hosts of `~/.ssh/config` are offered), the folder there and any ssh options, brings the
    folder here with `ssh … tar` (build folders such as `target` and `node_modules` left out) into a
    mirror in the extension's own folder (`<config>\plugins\data\coiman.remote\mirrors`), and opens
    the mirror as the project; a failed download leaves the last mirror as it was.
  - Each file saved there goes back over ssh, its folders made first; deleting (or moving to the
    Recycle Bin) and renaming in the Explorer happen there too.
  - **Remote: Download Folder Again** brings the remote folder's current state (save changed files
    first: what comes down replaces them).
  - **Remote: Open Terminal There** opens a shell in the remote folder, and **Remote: Run Command
    There...** runs a command in it (`cargo build`, `make`), the shell staying for more; errors and
    warnings it prints go to Problems, paths in the remote folder (absolute or relative) pointing at
    the files here, and Ctrl+click opens them in the terminal too.
  - Language servers run here, on the copy, with the tools installed on this computer. ssh logs in
    with a key (no password prompt). The mirror's `.coiman-remote.toml` says where it comes from.
  - A file goes back as text: a binary file saved in the mirror isn't sent byte for byte.
- **Docker** (an extension of the Containers pack; `workspace-read`, program `docker`), in a panel:
  **Docker: Show Containers, Images and Compose** asks the `docker` program (Docker Desktop, Docker
  Engine or anything that answers like it).
  - **Containers**: name, image, status and ports, running ones in green; **Stop**, **Restart** and
    **Shell** (bash, else sh, in a terminal) for running ones, **Start** and **Remove…** (asks
    first) for stopped ones, **Logs** (followed, in a terminal) for all.
  - **Images**: size and age, **Remove…** (Docker refuses one a container uses, and says so).
  - **Compose**, when the folder has `compose.yaml` or `docker-compose.yml`: its services with
    status and ports, **up** (with `--build`) and **build** and **logs** in terminals, **down**.
  - Without Docker, or with its engine stopped, the panel says which.
- **Android: Devices and Logcat** (the **Android** extension, in its panel) asks `adb` (on PATH, in
  the Android SDK, or unpacked into the config folder's `tools/platform-tools`).
  - It lists the devices, saying what to do with one that is unauthorized or offline.
  - **Logcat** follows a device's log live, colored by level, filtered by level, by text in the tag
    or message, and by app (`com.example.app`: its running processes); **Pause** and **Clear**; the
    newest 10,000 matching lines are shown.
  - A Java or Kotlin stack frame naming a file of the open project is a link to its line.
  - **Shell** opens `adb shell` in a terminal, and **Install APK** runs `adb install -r` there, with
    an APK built in the project (`build/outputs/apk`) or one typed.
  - **Stop logcat**, or Coiman closing, stops it.
- **Jupyter notebooks**: an `.ipynb` file opens as its cells. Markdown cells are drawn as the
  Markdown preview draws them (double-click to edit); code cells are edited in place and run in a
  Python kernel (`jupyter_client` and `ipykernel` in that Python): ▶ or Shift+Enter, or **Run All**,
  **Interrupt**, **Restart**.
  - Below each cell: what it printed (stderr in red), its value, its error, and pictures (plots).
    Cells can be added, moved, deleted and switched between code and Markdown.
  - **Save** (Ctrl+S) writes nbformat 4, keeping every field Coiman doesn't edit and the outputs of
    cells not run again; **Open as JSON** shows the file's text.
- **Duplicates:** code written twice: runs of 6 lines or more that appear again, in another
  file or the same one, whitespace aside. Blank lines, comments, imports and lines of only
  brackets don't count.
- **Dependencies not used by the code:** crates a `Cargo.toml` names (each crate of a workspace on
  its own; `build.rs` for build dependencies; renamed ones by their key) that no `.rs` file under it
  uses (`use name`, `name::`, `extern crate name`), and packages a `package.json` names that nothing
  under it imports or requires, and no script or tool's settings file (`.eslintrc`, `*.config.*`,
  `tsconfig.json`) names.
  - Ones a feature switches on aren't counted, nor `@types/…`. Each says what was looked for, and
    **Open** opens its manifest.
- **Changes since** a commit, tag or branch (`HEAD~1` at first; **Compare**): each lockfile
  as it was there, read through `git show`, against now: the packages added, removed and
  moved to another version (with whether it's a major, minor or patch step), the project's
  own left out. It needs `git` approved at install.
- **Dependencies:** each lockfile in the folder (`Cargo.lock`, `package-lock.json`,
  `poetry.lock`, `uv.lock`; and Maven's `pom.xml`, with only the dependencies it declares, since
  Maven keeps no lockfile) as a tree under **Dependencies** in the Explorer, from the
  project's own packages down, a level opened per click; and the packages pinned at more than
  one version, with what wants each version.
  - **Check for updates** asks `cargo update --dry-run`, `npm outdated` and, for a Python project,
    the project's `pip list --outdated` (they ask their registries themselves).
    - For Maven it says that newer versions aren't looked up: Code Health doesn't run Maven.
    - Each package shows its version now, what an update gets within the project's requirement, and
      the newest, marked a major, minor or patch step.
  - **Update** and **Remove** run the package manager's own command in a terminal
    (`cargo update -p`, `cargo remove`, `npm update`, `npm uninstall`, `pip install --upgrade`,
    `pip uninstall`, and Poetry's and uv's).
    - Remove is offered for packages the project names itself. When the newest is beyond the
      requirement, there is no Update: raise the version in the manifest.
- **Licences:** each dependency's licence, from `cargo metadata --offline` and npm's
  `node_modules`. Each is rated permissive, weak copyleft (MPL, LGPL, EPL), copyleft (GPL,
  AGPL) or unknown, reading SPDX expressions with `OR` and `AND`.
- **Audits:** **Run the audits** runs `cargo audit` beside a `Cargo.lock` and `npm audit` beside a
  `package-lock.json` (Maven's dependencies aren't audited, and it says so), most severe first, with
  the fix and each advisory's address.
  - These tools fetch the lists of known vulnerabilities themselves. When one isn't installed, the
    tab says how to get it.

In Restricted Mode, Cargo and npm don't run (they read the project's settings), so licences
come from `node_modules` alone, and the audits, update checks and updates wait for the folder
to be trusted. Lockfiles are read either way.

### Project status

The **Project Status** extension (Code analysis pack) shows the state of the open folder in one
panel, **Project Status** (**Project: Show Status**). It reads the project in steps, Git-ignored
files left out, and again whenever a file is saved, deleted or renamed. Nothing is fetched from
the network; `git` runs only if it was approved at install, in a trusted folder.

- **Status:** the branch, how far it is ahead of and behind its upstream, how many files are
  uncommitted and untracked (and in a merge conflict), the last commit with its author and date, the
  languages with their file counts, how many conventions and suggestions it found, and the commands
  of other extensions worth running next (Code Health, Project Overview, Project Docs,
  Architecture).
  - An extension can only run its own commands, so these are named, not buttons. The editor's own
    errors and warnings stay in the Problems panel: extensions can't read them.
- **Conventions** (**Project: Find Outdated Conventions**): settings and code written the way
  older tools wanted, each with where it is (a click opens it), why it is outdated and what to
  use now.
  - Rust: an `edition` older than 2021 or none at all (Cargo then builds it as 2015),
    `[profile]` settings that are Cargo's defaults already, `extern crate` in 2018+ code, `try!`.
  - Python: `setup.py` with no `pyproject.toml`, metadata only in `setup.cfg`, a
    `requires-python` (or `python_requires`, or Poetry's `python`) that allows a Python with no
    more security fixes.
  - JavaScript and TypeScript: `package-lock.json` in format 1, `engines.node` allowing a Node.js
    with no more fixes, `import`/`export` in `.js` files with no `"type"` in `package.json`, and
    `.eslintrc*` or `eslintConfig` instead of `eslint.config.js`.
  - Java and Kotlin: a source, target or release of 8 or older in Maven or Gradle, and Gradle's
    `compile`, `testCompile`, `runtime` and `testRuntime` configurations.
  - CI files of services that are gone: `.travis.yml`, `circle.yml`, `wercker.yml`,
    `shippable.yml`, `.github/main.workflow`.

  The oldest versions not flagged (Python 3.11, Node.js 22, Java 11, Rust edition 2021) are kept
  in one table, shown under the list with the date it was last checked.
- **Suggestions** (**Project: Suggest Structure Improvements**), each with a short why:
  - no README, LICENSE, `.gitignore` or `.editorconfig` at the top;
  - no tests at all, or tests in `src/main` (Maven, Gradle) or mixed into Python's `src/`;
  - files of more than 1000 lines, and folders with more than 40 code files side by side;
  - code at the top of the folder that the build file expects in `src/` (Rust, Java, Python,
    TypeScript);
  - build output committed to git (`target/`, `node_modules/`, `dist/`, `__pycache__/`), from
    `git ls-files`.
- **Dismiss** hides a convention or suggestion in this project; **Show dismissed** lists them
  with **Restore**. The list is kept in the extension's own storage, never in the project.

Code Health covers what is about the code itself (secrets, security, complexity, debt,
duplicates, dependencies); Project Status doesn't repeat it.

### Project metadata

The **Project Metadata** extension (Code analysis pack) shows, for each of `Cargo.toml`,
`package.json`, `pyproject.toml` and Maven's `pom.xml` at the top of the open folder, a form with
its **name, version, description, licence and repository** (**Project: Edit Metadata**). With
none of them, it says which files it reads.

- For `pom.xml`, also what the project builds with: its `groupId:artifactId`, packaging, Java
  version (from `maven.compiler.release`, `maven.compiler.source`, `java.version` or the compiler
  plugin's settings), parent and modules; each dependency with its version (`${…}` read from
  `<properties>`) and scope; and the build plugins.
  - The licence is `<licenses><license><name>` and the repository `<scm><url>`: when there is no
    `<licenses>` or `<scm>` yet, Save says to add it in the file. Maven's name may have spaces.

- **Save** writes only the values changed, in place: comments, the order of keys and the rest of
  the file stay as they were. A value not there yet is added to `[package]` (`[project]` in
  `pyproject.toml`) or to the top of `package.json`.
- A version that isn't three numbers (Cargo, npm), an empty name, or an npm name with capitals or
  spaces is refused, and the file is left alone.
- A value that isn't plain text (`version.workspace = true`, say) isn't shown, and is never
  overwritten.
- The forms show the file again after it is saved, in the editor too.

### Project docs

The **Project Docs** extension (Code analysis pack) reads the open folder's Markdown documents
(`.md`, `.markdown`, `.mdx`) without a build, and shows them in the **Project Docs** panel:

- **Docs: Show Index**: each document with its title (its front matter's `title:`, else its
  first heading), path, headings, words and when git last changed it; **Open** opens it and
  **Headings** lists its headings, each opening its line.
- **Docs: Check Links**: the links between documents (`[x](path)`, `<a href>`, `[x]: path`),
  the broken ones (a file that isn't there, or a `#heading` the document hasn't, as GitHub makes
  the anchors), and the documents no other document links to (READMEs aside). Links to the web
  are counted, not checked: Coiman opens no connections.
- **Docs: Show Link Graph**: the documents as boxes with their headings, a line for each link,
  those with broken links in red, in the graph window (export to SVG, Mermaid or PlantUML).
- **Docs: Find Outdated Documents**: documents that name a file (in `inline code`, or by a link)
  that git changed after the document last was, each with both dates, the longest gap first.
  It reads one `git log` of the project, when `git` was approved at install.

### API docs

The **API Docs** extension (Code analysis pack) makes the project's API documentation on this
computer, in the **API Docs** panel (**API Docs: Show**). Nothing is fetched from the network.

- **Generate** (**API Docs: Generate with the Project's Tool**) runs the project's own tool, picked
  from its files or in the panel: `cargo doc --no-deps` for Rust (with `--document-private-items`
  when **private items too** is ticked), pydoc for Python (each of the project's modules, with an
  index page, into the extension's own folder), or `javadoc -d` over `src/main/java` (or the
  project's Java files) for Java, into the extension's own folder.
  - The panel then shows where the front page went, with **Copy path**: the editor opens only web
    addresses in the browser, so paste the path into it. When the tool fails, its output is shown.
- **Page from doc comments** (**API Docs: Page from Doc Comments**) needs no tool: it reads the
  doc comments of the project's own files (Rust `///` and `//!`, Python docstrings, `/** */` in
  JavaScript, TypeScript and Java, `///` and `/** */` in C and C++; tests, bundles and `vendor`
  left out) and opens one Markdown page: each file's own comment, then each documented item with
  its signature, its comment (Javadoc's `@param`, `@return` and `@throws` as a list) and a link
  to its line. Function names come from the editor's parser where it knows them.
- **Dependencies** (**API Docs: Dependency Documentation**) opens a page of the project's
  dependencies, a table for each kind of project, with each one's version, licence, whether it
  is direct, and its documentation on disk when there is some:
  - Rust: the crates in `Cargo.lock`, direct or pulled in by others, with their licences from
    `cargo metadata --offline` (only crates already downloaded) and a link to
    `target/doc/<crate>` where `cargo doc` made it;
  - JavaScript: `package.json`'s dependencies, with the version and licence installed in
    `node_modules` and the package's README;
  - Python: `requirements.txt` and `pyproject.toml` (PEP 621 and Poetry), with the version and
    licence installed in the project's virtual environment (`.venv`, `venv` or `env`).
  What isn't installed shows the version wanted, and a note says so.
- Either page can be shown again, and saved as `docs/API.md` or `docs/DEPENDENCIES.md`; an
  existing file is replaced only after asking. Their links start at the open folder, so they
  still lead to the code from `docs/`.

### Build insights

The **Build Insights** extension (Code analysis pack) shows, in the **Build Insights** panel
(**Build Insights: Show**), three tabs about the project's builds. It opens no network
connections, and runs only `cargo` and `npm`, once approved.

- **Build caches** (**Build Insights: Build Caches**) lists the build and cache folders of the
  open folder with their sizes, a total, and a bar for each. It walks the folders a little at a
  time, so the editor never stalls, and finds:
  - Rust's `target/` (a `Cargo.toml` beside it, or cargo's marker files in it), split into
    `debug`, `release`, `doc` and the rest;
  - `node_modules/` (with pnpm, only `node_modules/.pnpm`, where the files are), Next.js's
    `.next/`, and `dist/`, `build/` and `out/` beside a `package.json`;
  - Python's `__pycache__` and `.pytest_cache` folders (each kind as one row), and `.venv/` or
    `venv/` (with a `pyvenv.cfg`), shown apart: an environment, not a cache;
  - Gradle's `.gradle/` and `build/`, Maven's `target/` (a `pom.xml` beside it), and CMake build
    folders (`build*/` or `cmake-build-*/` with a `CMakeCache.txt`).

  Hidden folders and `node_modules` aren't searched for more, and the search goes six folders
  deep.
- **Cleaning** happens only through cargo, and only after a yes: **cargo clean**, **Release**
  (`cargo clean --release`), **Docs** (`cargo clean --doc`) and **Clean one crate**
  (`cargo clean -p <crate>`) first say what is deleted and its size, and that it can't be undone.
  - A `target/` in a subfolder is cleaned with `--manifest-path`. The folders are measured again
    afterwards.
  - Build Insights deletes nothing itself: for the other kinds it says how to clean them by hand
    (**Copy path** copies the folder's full path).
  - **npm cache verify** checks npm's own cache, outside the project, and drops what is unused
    there.
- **Why did it rebuild?** (**Build Insights: Why Did It Rebuild?**) runs `cargo build -v` with
  cargo's fingerprint log on (`CARGO_LOG` set for that run only) and shows how many crates were
  fresh and how many compiled, then a table of each crate built again: why (a source file changed, a
  dependency was rebuilt, flags or settings changed, or a new build), the file or dependency, and
  cargo's own words.
  - It reads the `Dirty` lines of cargo 1.73 and later, and the fingerprint log for older cargo.
  - A crate compiled with no reason given was never built with these settings: a first build, a
    cleaned `target/`, or flags (like `RUSTFLAGS`) that change every crate's hash.
  - This builds the project, as `cargo build` does.
- **Build timings** (**Build Insights: Build Timings**) runs `cargo build --timings` with the **Jobs
  (-j)** typed (empty: cargo's default).
  - It first tries `--timings=html,json` (nightly cargo), and runs plain `--timings` again when
    cargo refuses it.
  - While it builds, the output streams in, with "N of about M crates" from the `Compiling` and
    `Fresh` lines against the packages in `Cargo.lock`.
  - Then it reads the report cargo saved (`target/cargo-timings/cargo-timing.html`) and shows the
    total time, the jobs and CPUs, the most units at once and the average, a plot of units running
    (and waiting for a job) over the build, and the longest units with their share of the work.
  - **Read the last report** shows the last report without building. A report saved outside the open
    folder (with `CARGO_TARGET_DIR` set) can't be read, and the panel says where it is.

## Web, data and devices

Tools for one kind of work, each an extension.

### HTTP client

The **HTTP Client** extension of the Web and APIs pack (`workspace-read`, `editor-read`,
`environment` for `{{$processEnv}}`; program `curl`). Requests written in `.http` (or `.rest`)
files, the format JetBrains' HTTP Client and VS Code's REST Client use, are sent through
`curl`: Coiman opens no connection itself. The files are colored without it.

- **Writing them:** `###` between requests (with a title after it), `METHOD URL`, headers, a blank
  line and the body; `< ./file.json` sends a file.
  - `@name = value` lines define variables; `{{name}}` uses them.
  - `# @name login` names a request, so later ones can use its response:
    `{{login.response.body.$.token}}` (a path into its JSON) or
    `{{login.response.headers.Location}}`.
  - Also `{{$uuid}}`, `{{$timestamp}}`, `{{$randomInt 1 10}}`, `{{$datetime iso8601}}`,
    `{{$processEnv NAME}}` and `{{$dotenv NAME}}` (from `.env`).
  - `# @no-redirect`, `# @timeout 10` and `# @insecure` change how it's sent.
- **Sending:** **▶ Send** above each request, or **HTTP: Send Request at Cursor**.
  **Copy as curl** beside it copies the request, values filled in, as a command.
- **Environments:** `http-client.env.json` beside the file (or in a folder above it), with
  `http-client.private.env.json` over it for secrets (keep that one out of Git), or VS
  Code's `rest-client.environmentVariables`. The **HTTP Client** panel chooses one per
  folder; an undefined name says which and where to define it.
- **The response** (in the HTTP Client panel, **HTTP: Show Client**): status, time, size,
  where redirects ended; the body (JSON indented), to copy or open in a tab; the headers.
- **Assertions:** comments of a request that say what its response must be, above the request
  line, among the headers, or last, after the body:

  ```http
  ### Orders
  # @assert status == 200
  # @assert header Content-Type contains json
  # @assert json $.items.length > 0
  # @assert json $.user == "{{user}}"
  # @assert time < 500
  GET {{host}}/orders
  ```

  They look at `status`, `time` (milliseconds), `body`, `header NAME` or `json PATH`
  (`.length` is how many an array has), with `==`, `!=`, `<`, `<=`, `>`, `>=`, `contains`,
  `not contains`, `starts with`, `ends with`, `exists` or `missing`. Numbers compare as numbers,
  and `{{variables}}` are filled in. Each shows under the response as ✓ or ✗ with what came
  instead; a failed one is also a problem on its line, until the file is edited. One that can't
  be read fails, and says what can be written.
- **Run all** (above the file's first line, in the panel, or **HTTP: Run All Requests in This
  File**) sends every request in order, so later ones can use the responses of earlier ones, and
  lists them with a summary: requests passed and failed, assertions that hold.
  - A request with no assertions passes when its status is below 400; one that can't be sent fails
    and the rest go on. **Stop** stops it.
- **History:** each file keeps its last 30 responses, bodies up to 64 KB, 3 MB for all files (in the
  extension's storage in the config folder, not the project).
  - A body is kept as text: a binary download or `< file` isn't kept byte for byte.
  - Choose **A** and **B** to **Compare** them: the status, headers that differ (dates and request
    ids left out), and the body line by line.

### OpenAPI

The **OpenAPI** extension of the Web and APIs pack (`workspace-read`, `workspace-write`,
`editor-read`). An OpenAPI (3.x) or Swagger (2.0) file, in JSON or YAML, gets a line at its
top saying how many endpoints and models it has; a click (or **OpenAPI: Show Endpoints**)
opens the **OpenAPI** panel.

- **Endpoints** by tag, each with its method in color (deprecated ones struck through), and a
  filter (Enter applies it, to models too). **Details** shows its parameters (where each goes, its type, whether it's required), its
  body with an example made from the schema, its responses, and the security it needs.
- **Open as request** adds it to a `.http` file beside the spec (`shop.yaml` → `shop.http`, made
  with `@baseUrl` from the spec's server if new), ready for ▶ Send: path and required query
  parameters as `{{variables}}`, optional ones in a comment, the auth header the spec asks for
  (`Authorization: Bearer {{token}}`, an API key's header), and the example body (read-only fields
  left out).
  - One already there is shown, not added twice. **All as a .http file** writes every endpoint at
    once.
- **Models** lists the schemas with their fields, types and which are required.
- `$ref`s, `allOf`/`oneOf`, server variables and Swagger 2's `host`, `basePath` and body
  parameters are followed. **Go to it** jumps to where the spec declares an endpoint.

### Web extras

The **Web Extras** extension of the Web and APIs pack (`workspace-read`, `editor-read`,
`environment`). One panel with three tabs. It uses the programs you have and approve, installs
nothing, and connects only when you press a button that names the host (**Send to
api.example.com**). Redirects aren't followed.

**Secrets:** a header that holds one (`Authorization`, `Cookie`, a token or key) must name an
environment variable, `Authorization: Bearer {{$processEnv MY_TOKEN}}`; the value itself is
refused. It's read when the request is sent, hidden (•••) where the server says it back, and never
kept, logged or put on a command line.

**GraphQL** (**GraphQL: Show Explorer**, program `curl`):

- **The schema** is read from a `.graphqls`, `.graphql` or `.gql` file or introspection's JSON (the
  project's are listed; **GraphQL: Explore Schema in This File** reads the one in the editor), or
  asked of the server with **Ask *host* for its schema**. What the server says can be opened in a
  tab, to keep.
- **Queries**, **Mutations**, **Subscriptions** and **Types** with their arguments, descriptions and
  deprecations, where a type is used, and a search of types, fields, arguments and values.
  **Write** beside a field writes an operation that asks for it, with its required arguments as
  variables and the others in a comment.
- **An operation** is written with variables (JSON) and headers; **Check** looks at its brackets and
  variables without sending. **Send to *host*** shows the status, time, data, and each error with
  its path and place. Subscriptions aren't sent: they need the server's own protocol, over the
  WebSocket tab.
- **History:** the last 30 operations, without answers. Values of variables, arguments and parts of
  the address named like a secret are left out.

**WebSocket** (**WebSocket: Show Client**) connects through `node` (22 or later, which has a
WebSocket of its own), else `python` or `python3` (3.6 or later; nothing but its standard library).
When neither is there and approved, it says so. Address, subprotocols and headers; text or bytes
(hexadecimal) sent; messages newest first with their time, direction (→ sent, ← received) and size,
each to open in a tab; **Copy all**. `{{$processEnv NAME}}` in a message is filled in by the
program. The last 500 messages are kept while the editor runs, the first 64 KB of each; past 100 in
a second, the rest are counted, not shown. `curl` and `websocat` can't serve here: an extension
gives a program its input once, at the start, and curl puts no mark between messages.

**Load and stress tests** (**Load Test: Show**, or **Load test** above a request of a `.http` file,
with its environment). Programs `oha`, `k6`, `hey`, `ab` or `wrk`: the first that's here, or the one
chosen.

- **A load test** sends a number of requests, so many at once (wrk: for a number of seconds, up to
  60).
  - The result: requests a second, average, 50, 90, 95 and 99%, slowest, and the answers by status.
  - An error is a request with no answer or a status from 400 (for ab from 300; wrk counts its own).
    The last 60 runs are kept; **A** and **B** compare two.
- **A stress test** goes from one number at once to another in 2 to 10 steps, and stops when errors
  pass a limit: it says the most the server took within it, and draws requests a second, times and
  errors by step.
- **Safety:** an address of this computer (`localhost`, `127.…`, `[::1]`) runs at once, up to
  100,000 requests and 500 at once.
  - Any other asks first, with the host, the number of requests and that you should test only
    servers you may test; up to 10,000 requests and 50 at once, and not with wrk, which can't be
    told a number.
  - **Stop** ends it.
- A request with a secret goes only through k6 (its script on standard input) or wrk (the
  environment): the others would have it on their command line. A request that uses another one's
  response can't be sent this way.
- **Write a k6 script** opens one for the request, to keep: plain variables filled in, the others
  read from `__ENV`. **Copy the command** copies the oha, hey or ab command, secrets named.

### Databases (SQLite, PostgreSQL, MySQL, SQL Server, Redis, MongoDB)

SQL databases are the **SQL Databases** extension of the Databases pack (`workspace-read`,
`editor-read`; programs `sqlite3`, `psql`, `mariadb`, `mysql`, `sqlcmd`, `SqlLocalDB`), in its
panel. A SQLite file opens there from the Explorer or Quick Open (it is recognised by its
contents, whatever its name), or with **Database: Open SQLite File...** (a list of the open
folder's `.db`, `.sqlite` and `.sqlite3` files).

- **Tables and views**, each with **Rows** (the first 200) and **Columns**: the columns, with
  the primary key marked, types, `not null`, where a foreign key points (`→ customer.id`),
  and the table's indexes (unique, partial, or made by a constraint).
- **SQL** in the box, one statement or several; **Run** or Ctrl+Enter. Each statement that
  returns rows gets its own result, in a table that only draws the rows in view, with NULL
  said. Statements that change rows say how many, and the tables are read again after a
  change. The last runs are kept (**Again** runs one more time).
- **Explain** shows how the database would carry out each statement (`EXPLAIN QUERY PLAN`),
  as an indented tree. Steps that read a whole table or sort in a temporary table are marked,
  since an index could spare them. Nothing runs: SQLite opens the database read-only for it.
- **Diagram**: the tables as boxes with their columns (`#` for the primary key) and a line
  from each foreign key to the table it points to, in the graph window (zoom, filter, export
  to SVG, Mermaid or PlantUML).
- **Compare…** (**Database: Compare Schema With...**) compares the open database's tables with
  another's: a SQLite file of the folder, or a connection used before (on the same server, the open
  one's password is used for it).
  - It lists what differs (tables, columns with their type and `not null`, primary keys, foreign
    keys, indexes; `+` what only the other has, `−` what only the open one has, `~` what changed)
    and writes the SQL that makes the open database like the other, in its own dialect: tables made
    in the order their keys need, changed columns (`ALTER COLUMN`, `MODIFY COLUMN`), indexes dropped
    and made again, tables dropped last.
  - SQLite can't alter a column or a key, so such a table is made again and its rows copied over, in
    one transaction.
  - What can't be written is said in a comment (a key's name that isn't read, a NOT NULL column the
    rows need a value for, a view).
  - The SQL opens as text or goes in the SQL box; nothing runs by itself. **Compare again** reads
    both again.
  - Migration tools' own tables (`_sqlx_migrations`, `flyway_schema_history`, `alembic_version`…)
    are left out.
- **Migrations** (**Database: Show Migrations**) lists the open folder's migrations: sqlx
  (`migrations/<version>_<name>.sql`), Diesel (`migrations/<version>_<name>/up.sql`), Alembic
  (`versions/*.py`, in the order of their `down_revision`) and Flyway (`V<version>__<name>.sql`).
  With a database open, each says whether it **ran**, is **not run** or **failed**, from the
  table the tool keeps there (Alembic's head and every revision before it ran); **Open** opens
  its file.
- **Back up** copies the open database into the extension's own folder
  (`<config>\plugins\data\coiman.sql\backups`), named by the database and the time: SQLite's
  `.backup`, `pg_dump` (with `--clean`, so it restores over the database as it is), `mariadb-dump`
  or `mysqldump`, and SQL Server's `BACKUP DATABASE` (written by the server, so a remote one writes
  on its own disk).
  - The backups made are listed with **Restore…**; **Restore from** takes an older one's path.
  - A restore asks first, saying what it replaces, then puts the backup back (`.restore`, `psql -f`,
    `mysql source`, or `RESTORE DATABASE … WITH REPLACE` from `master`) and reads the tables again.
- **Database: Run SQL (Selection or File)** runs the selection, or the whole `.sql` file in
  front, against the open database. **Database: Explain Query Plan (Selection or File)**
  explains it instead, and **Database: Show Tables Diagram (ER)** opens the diagram.

- **PostgreSQL, MySQL (or MariaDB) and SQL Server**: **Connect…** in the panel, or **Database:
  Connect to PostgreSQL, MySQL or SQL Server...**, asks for the host, port, user, database and
  password (shown as dots).
  - The same tables, columns, keys, indexes, results, diagram and query plans follow (the plan is
    the server's `EXPLAIN`; nothing runs). Errors say which statement they're in.
  - **Used before** keeps the connections, without passwords: the password is held only while the
    extension runs, and given to the client for each run in its environment (`PGPASSWORD`,
    `MYSQL_PWD`, `SQLCMDPASSWORD`), never in its arguments.
  - A connection can have a **Name** of its own ("Shop, staging"). The clients are found on `PATH`
    or where their installers put them under Program Files.
- **SQL Server** goes through `sqlcmd` (Microsoft's Go version, or the one with SQL Server's tools).
  - An empty user signs in with Windows. The host can be `(localdb)\MSSQLLocalDB`: the extension
    starts that LocalDB instance and finds its pipe.
  - Each statement runs in a batch of its own, so `CREATE VIEW` and `CREATE PROCEDURE` work beside
    others; the plan is `SHOWPLAN_TEXT`. Line breaks and tabs inside values show as spaces.
- **Database: Redis...** (the **Redis** extension, in its panel; Redis, Valkey, Memurai, through
  `redis-cli`): the keys, found with `SCAN` and a pattern (`user:*`), each with its type, size and
  time to live; **Open** shows what it holds (a string to edit and save, a hash's fields, a list's
  items, a set's members, a sorted set's scores, a stream's entries).
  - **Expires in** sets or removes a key's time to live, and **Delete…** asks first. The **console**
    runs any command and shows the reply as `redis-cli` does.
  - The database number is chosen at the top, with how many keys each holds. The password goes to
    `redis-cli` in its environment (`REDISCLI_AUTH`) for each run and is never saved.
- **Database: MongoDB...** (the **MongoDB** extension, in its panel, through `mongosh`): databases
  and their collections (with about how many documents), and a collection's documents as a table,
  found with a **Filter**, **Sort** and **Fields** in the shell's own syntax
  (`{ price: { $gt: 2 } }`, `ObjectId("…")`), 200 at a time.
  - **Open** on a document shows it as Extended JSON to edit and **Save**, or **Delete…**; **Add a
    document** adds one.
  - **Script** runs any shell script in the chosen database and shows its result.

It runs through the `sqlite3` program (on `PATH`, or MSYS2's), in its safe mode, so a
`.sql` file can't reach the shell with dot-commands; servers through `psql`, the `mariadb`
or `mysql` client, `sqlcmd`, `redis-cli` and `mongosh` (on `PATH`, where their installers put
them, or unpacked into the config folder's `tools` folder). No database code is built
into the app, and it opens no connections of its own: the clients do. Results keep 10,000
rows each.

### Data viewers

The **Data Viewers** extension (Databases pack) looks into data files without code. Its panel has
three tabs. It reads only files in the open folder, and fetches and installs nothing. (The
editor's own CSV table view, **CSV: Toggle Table View**, stays: it shows the text being edited.)

- **Table** (**Data: View Table (CSV, TSV, Parquet)** takes the file in front, or lists the
  project's data files): the delimiter and the header are found, or say whether the first row has
  the names.
  - **Rows**, 100 to a page and 40 columns across. One filter (contains, is, less than, at least,
    is missing…) on a column or any of them, and one order: numbers by value, missing values last.
    It is read again when it is saved in the editor, the filter kept.
  - **Columns**: each one's guessed type (whole number, number, date, true or false, text), missing
    values, distinct values, smallest, largest, mean and standard deviation.
    - **Values** lists the 30 most common, and **Only these rows** filters by one. A code with zeros
      in front (`007`) stays text, and after `;` a comma is the decimal mark.
  - **Chart**: a **Line** or **Scatter** of one to three columns over another (numbers, dates or the
    row number), a **Bar** for each value of a column (rows counted, or another column's sum, mean,
    smallest or largest; 40 at most), or a **Histogram**.
    - **From** and **to** narrow it, and the filter's rows are the ones drawn. The panel draws
      lines, bars and a density grid of points, and lists the values.
    - **Show as a picture** opens the chart as SVG on a page (with **Show picture**, as it is kept
      outside the project) and **Save SVG** puts it in the project, never over a file there.
    - Up to 3,000 points are drawn, evenly spaced rows of more.
  - A large file: the first 32 MB, 1,000,000 rows and 2,000 columns, and the panel says so. Up to
    10,000 distinct values of a column are counted. UTF-8 only.
- **Parquet** is read by your own Python (the project's interpreter, `pyarrow` or else `pandas`),
  if `python` was approved at install and the folder is trusted: up to 200,000 rows or 12 MB of
  text. Without them the panel says what is missing. Modules in the open folder can't stand in for
  Python's.
- **Pickles** (`.pkl`, `.pickle`): loading one runs whatever code is inside it, so opening one only
  says that.
  - It is loaded by Python after ticking a box and pressing **Run its code and load it**, asked anew
    each time and again if the file's size has changed, and never in a folder that isn't trusted.
  - Data frames, series, arrays, lists and dictionaries of lists show as a table, anything else as
    its text.
- **Matrix** (**Data: View Matrix (.npy, .npz)**): NumPy arrays, read here without Python. Whole
  numbers, floats (16 to 64 bits), complex numbers, true and false, text, bytes, dates and lengths
  of time, either byte order, C and Fortran order. Choose which axes go down and across and where
  the others stay; the panel shows 60 rows by 24 columns, the slice's smallest, largest and mean
  and how many values aren't finite, a heat map of the whole slice (each cell an average), and a
  plot for one axis. The heat map can be shown or saved as SVG. An `.npz` lists its arrays, packed
  or not.
  - The header is read as data, never run. An array whose header asks for more than the file holds
    isn't read. Arrays up to 64 MB are held; of a larger one only the values shown are read, with
    no range and the heat map of those values; a packed one over 64 MB isn't unpacked. Structured
    arrays and Python objects aren't shown.
- **Plot history** (**Data: Show Plot History**): the PNG and SVG pictures in the project (what Git
  ignores left out) or in a folder chosen in it (ignored or not, 6 folders deep), newest first,
  with the time saved, size in pixels and bytes. Press **Look again** after a run: nothing hooks
  into your Python, so a plot only shown in a window isn't listed.
  - **Show** opens one on a page, **Open file** the file, **Compare** on two opens both on one page
    with what differs, and **Forget** takes one off the list (the file stays; saved again, it is
    listed again).
    - When a picture is saved over, the older one stays listed, and its text is kept in the
      extension's folder for the 40 newest SVGs (256 KB each): those can still be shown and
      compared.
    - An older PNG isn't kept.

### Infrastructure files

The **Infrastructure Files** extension (Containers, remote and CI pack) checks Kubernetes
manifests, Helm charts, Terraform and Ansible while you type, offline: no cluster, no cloud
account and no download. The open folder is read the first time a YAML or `.tf` file opens (or
with **Infrastructure: Show Files**); the problems go to the Problems panel and are underlined,
and an edit is checked before it is saved.

- **Kubernetes** (a YAML document with `apiVersion` or `kind`): a missing `apiVersion`, `kind`
  or `metadata.name`; a built-in kind with the wrong `apiVersion` (`Deployment` in
  `extensions/v1beta1`; custom resources aren't judged); container images with no tag or with
  `:latest`; containers with no `resources.limits` (a hint); a key twice in one mapping; what
  YAML itself rejects, such as bad indentation; and a Service whose selector matches the labels
  of no workload in its folder.
- **Helm** (a folder with `Chart.yaml`): the `.Values.x.y` its templates use that
  `values.yaml` doesn't set, and values set that no template uses (a hint; subcharts' values
  and `global` are left alone). Values reached through `with` or `range` aren't followed.
- **Terraform** (each folder of `.tf` files read as one module): references to a `var.`,
  `local.`, `module.`, `data.` or resource that isn't declared there; variables nothing uses
  (a hint); blocks, brackets, strings, heredocs and comments that aren't closed.
- **Ansible** (playbooks, and roles' `tasks/` and `handlers/`): keys a play doesn't have, tasks
  with no `name`, `import_tasks`, `include_tasks`, `include_vars`, `vars_files`,
  `import_playbook` and roles that point at nothing, and variables used that no `vars`,
  defaults, `group_vars`, `host_vars`, inventory, `register` or `set_fact` in the folder sets (a
  hint: `-e` may still give them).
- The **Infrastructure Files** panel lists the files found by kind, each with its problems,
  every one a link to its line. **Check again** reads the folder again.
- **Graph** (**Infrastructure: Show Dependency Graph**) draws Kubernetes objects linked by
  Service selectors, ConfigMap, Secret, claim and service account references, Ingress backends
  and autoscaler targets (an object named but not in the folder is drawn grey), and Terraform
  resources, data sources, modules and outputs by their references, a local module's outputs
  under it.
- **Run tools** (**Infrastructure: Run helm, terraform and ansible-lint**) runs, when approved,
  `helm lint` and `helm template` for each chart, `terraform fmt -check` and `terraform validate` in
  each top Terraform folder, and `ansible-lint`, and shows what each printed, with the places it
  names as links.
  - `terraform init`, `plan` and `helm dependency` are never run: they reach the network. `validate`
    needs a folder initialised once by you.

### Shaders

GLSL (`.glsl`, `.vert`, `.frag`, `.geom`, `.comp`, `.tesc`, `.tese`), HLSL (`.hlsl`, `.fx`)
and WGSL (`.wgsl`) files are colored. The rest is the **Shaders** extension of the Graphics
pack; nothing more needs installing.

- **Problems while typing.** WGSL is read and checked by naga (the checker wgpu uses), as you type.
  - GLSL is compiled by your graphics driver itself after each pause in typing, through the OpenGL
    that draws Coiman, and its messages land on the file's own lines (NVIDIA, AMD, Intel and Mesa
    write them differently; all are read).
  - HLSL is colored only: checking it needs Microsoft's `dxc`.
- **Preview: Shader** draws the active fragment shader live in a panel. It
  follows the file as you type; when the file doesn't compile, the last picture that did
  stays and the errors show under it. **Pause**, **Play** and **Restart** control the time.
  - Shadertoy style: a `mainImage(out vec4, in vec2)` with `iTime`, `iTimeDelta`, `iFrame`,
    `iResolution` and `iMouse` (where the mouse is while pressed, and where it was pressed).
  - The Book of Shaders style: `void main()` writing `gl_FragColor`, with `u_time`,
    `u_resolution` and `u_mouse` (where the pointer is over the picture).
  - Files without `#version` get 1.20 if they write `gl_FragColor`, else 3.30 core. Uniforms
    the file doesn't declare are added for it.
  - WGSL: a `@fragment` function, turned into GLSL by naga, with y growing downward as in
    wgpu. Time, size and mouse come in a
    uniform block at group 0, binding 0:
    `struct Coiman { time: f32, resolution: vec2f, mouse: vec4f }` and
    `@group(0) @binding(0) var<uniform> coiman: Coiman;`.

### Serial monitor

**Serial: Open Monitor...** (the **Serial Monitor** extension, in its panel) opens a board's
serial port (an Arduino, ESP32 or Pico on USB), like the Arduino IDE's monitor. Nothing more
needs installing: Coiman talks to the port itself.

- **The port** comes from a list of the ports there are (on Windows, what the drivers
  registered, with the kind of chip; on Linux `ttyUSB`/`ttyACM` and built-in ports; on macOS
  `cu.*`), or is typed (`COM7`, `/dev/ttyUSB0`). **Refresh** after plugging a board in.
- **Speed** (300 to 921600 baud, or any typed) and **format** (`8N1`, `8E1`, `8O1`, `7E1`,
  `8N2`). **DTR** and **RTS** can be switched while connected: many boards restart when DTR
  goes on.
- **Text** shows each line as it comes, with the time it came when **Times** is on;
  **Follow** keeps the newest in view. **Hex** shows the last 64 KiB as bytes. **Plot** draws
  the numbers on each line over time, one colored line per value, as Arduino's plotter reads
  them (`21.5,40`, or named: `temp:21.5 hum:40`).
- **Send** sends a line with the chosen ending (none, LF, CR, or CR LF); the last lines sent
  each have **Send again**. **Open as text** puts what came in an editor tab, to save where
  you like; **Clear** empties the view.
- A Windows named pipe (`\\.\pipe\name`) or a Unix FIFO opens too, with no settings to
  apply, so a program can stand in for a board. **Disconnect** closes the port.

### Binary size

**Build: Analyze Binary Size...** (the **Binary Size** extension, in its panel) shows what
takes room in a program, a shared library or an object file (ELF, PE, Mach-O and COFF, read by
the extension itself: no tool needed). It picks the file open in the editor if it is one, else
the newest one in the project's build folders (`target`, `build`, `out`, `cmake-build-*`);
**Built here** lists them, and another path in the open folder can be typed. A large program
is read in steps, and only its headers, sections and symbol names: the panel shows how far
it got.

- The summary gives the format and processor, the file's size and what is loaded with the
  program, split into code, read-only data, data and zero-filled data. For an ELF program
  (embedded firmware) it adds **flash** (code, read-only data and data's start values) and
  **RAM** (data and zero-filled data), as `size` counts them.
- **Groups** adds up the symbols by crate (Rust) or namespace (C++), names demangled: what
  `core`, `std`, `serde_json` or the program's own code cost. Click one for its symbols.
- **Symbols** lists them biggest first, with a filter. Where the file gives no sizes (PE,
  COFF, Mach-O), a symbol runs to the next one.
- **Sections** lists `.text`, `.rodata`, `.data`, `.bss`, debug info and the rest.
- **Memory**, for an ELF program (firmware): its memory map. The regions come from the project's
  `memory.x` or another linker script's `MEMORY { … }` (sizes like `256K` and `64 * 1024` are read),
  or from the "Memory Configuration" of a map GNU ld wrote (`-Map`), found beside the program or in
  the project, or named by hand.
  - Each region shows how full it is and what sits in it, with its biggest symbols; `.data` counts
    twice, where it runs (RAM) and where its start values are kept (flash).
  - Below, every section with where it runs, where it's loaded from, its size and whether it has
    contents or is zero-filled. A section outside every region is pointed out.
- **Analyze again** after a build shows the change: in total, and for each group (bigger in
  red, smaller in green).
- A program built with Visual C++ (or Rust's MSVC toolchain) keeps its symbols in a `.pdb`
  beside it; the panel says so and shows the sections only.

## Agents and extensions

Working with an AI agent, and adding to Coiman.

### Agents (opencode)

The **Agents** panel chats with the `opencode` program installed on this computer
(`npm install -g opencode-ai`); Coiman itself opens no connection. It comes with the **Agents**
extension of the Agents pack, which runs `opencode` (an approved program) in the open folder
and fills the panel; nothing runs until the panel is opened. It keeps opencode's sessions,
picks the model, adds the open file or the selection as context, and shows the files the agent
changed. By default the agent asks before it edits a file or runs a command (**Manual**);
where opencode has no one to ask, it is turned down and the panel says so. **Auto** lets it
act. Newer opencode releases and older ones (1.19) both work. `workbench.agents_enabled = false`
hides the panel. Without the Agents pack, or while its extension isn't running, nothing offers
the panel: no icon, View menu item or command.

**Agents: MCP Servers...** (or the panel's MCP button) lists the MCP servers opencode gives the
agent as tools, for **This project** (`opencode.json`, or `opencode.jsonc`, in its folder) or **Every project**
(`~/.config/opencode/opencode.json`). A server is a program opencode starts (a command, and
environment variables) or an address (with headers, such as `Authorization`). Servers can be
added, edited, turned on and off and removed; **Save** writes only the file's `mcp` section,
keeping the rest (its comments are dropped, and the window says so first). **Check with
opencode** runs `opencode mcp list` to show which servers it reaches.

### Plugins (WebAssembly)

Plugins are WebAssembly components written against `crates/coiman-core/wit/plugin.wit` and run in
[Wasmtime](https://wasmtime.dev/), on their own thread.

- **Sandboxed**: a plugin gets only the editor's plugin API. It has no WASI, so it has no file
  system, network, clock or environment of its own.
  - File access stays inside the open folder. Each call has a 2-second time limit and each plugin a
    64 MB memory limit (up to 1024 MB when its `plugin.toml` says `memory = <MB>`).
  - A plugin that crashes or runs too long is stopped, and the Extensions view shows why.
- **Where it works**: `coiman = "0.11.0"` in `plugin.toml` is the oldest Coiman it works with,
  and `platforms = ["windows", "linux", "macos", "android"]` the systems it works on (left out:
  any version, every system). One that doesn't fit isn't installed, and one installed earlier
  isn't loaded; the Extensions view says why ([PLATFORMS.md](PLATFORMS.md)).
- **Programs**: `programs = ["git"]` in `plugin.toml` asks to start programs by name. `"./"` asks to
  start what the plugin had a compiler build in its own folder, as `./name`.
  - They run outside the sandbox with your rights, so each starts unapproved until you tick it, only
    in trusted folders, and each start is logged.
  - `start-job` has no time limit and reports back with a `job-finished` event, with stdin, stdout,
    stderr and the exit code.
- **Permissions**: `plugin.toml` lists what a plugin needs: `workspace-read`, `workspace-write`,
  `editor-read`, `editor-write`, `language-server` (standard or custom requests to the active file's
  server), `terminal` (the command lines of the terminals, typing into them, the shells' history
  files, and folders outside the open folder), `serial` (the serial ports: listing, opening, reading
  and sending).
  - You approve them before it is installed and can uncheck any of them, then or later. A call
    without its permission fails with `permission denied`.
- **Contribution points** are declared in `plugin.toml` and drawn by the editor:
  - status bar items;
  - bottom panel tabs (headings, text, code, lists, buttons, colored text, tables, diffs).
    - A panel's `command` names the command that fills it (`show` when not said): shown empty, the
      panel runs it once for the open folder, and again a moment after files change while it shows
      what that command filled it with (not while it holds a form).
    - Until then it says why it's empty: reading the project, no folder open, the extension not
      running, or a button for each of its commands.
    - A message the command sends instead shows in the panel;
  - tree views in the Explorer;
  - Command Palette commands;
  - pick lists (`show-pick`): a box to type in and rows to choose from, below the terminal's
    cursor or at the top of the window, narrowed by the editor or by the plugin as typing
    goes on, with Enter, Shift+Enter and a ✕ per row.

  Plugins fill them with data and receive the events they subscribe to: `opened`, `saved`,
  `active-changed`, `edited`, and with the `terminal` permission `terminal-command` (a
  command sent with Enter in a shell) and `terminal-suggest` (Ctrl+Space in a shell; the key
  goes to the shell when no plugin listens).
- **Graphs** (`show-graph`): nodes with a kind, a group, member lines and a place in a file,
  and edges that inherit, implement, hold or use, drawn by the editor as a UML diagram in a
  window of its own, with zoom, filtering, opening and export to SVG, Mermaid and PlantUML.
- **Long work** goes in steps: `continue-later` has the plugin called again (`resumed`) after
  what is waiting, so no call runs into the time limit and the editor stays responsive.
- **More for panels**: `links` blocks (places in files, a click opens one) and `rows` blocks
  (coloured cells with buttons).
  - **`run-in-terminal`** runs an approved program in a terminal tab; **`show-markdown`** opens a
    page; **`syntax-functions`** gives a file's functions with their length and complexity from the
    editor's parser.
  - An approved `python` is the project's interpreter.
- **Forms** (`form` blocks): text fields, check boxes and choices on one line with buttons; a press,
  or Enter in a text field, sends `form-submitted` with what each field holds.
  - What was typed stays until the plugin sends a field a new value.
  - **`open-commit-diff`** shows what a commit changed in a file; **`rename-file`** and
    **`set-executable`** (`workspace-write`) rename a file and make a script runnable.
  - Git never waits on a password prompt or opens an editor in a program a plugin runs. A form's
    `button` field sends the form with its id, and `line-break` starts a new line.
- **Code lenses** (`set-code-lenses`, `editor-read`): lines above lines of a file that run a plugin
  command.
  - **`now`** (the time, and how far local time is from UTC), **`random`**,
    **`environment-variable`** (the `environment` permission: they may hold secrets) and
    **`open-text`** (text in a new tab).
  - **`open-url`** opens a web page in the browser.
- **Its own folder** (`data-folder`, `data-write`, `data-remove`, `data-rename`), in the config
  folder, never the project; `start-job-into` puts what a program prints there as it is (an
  archive), and `start-data-job` runs a program in it.
  - With no folder open, programs run there. **`ssh-config`** (`terminal`) reads `~/.ssh/config`.
    Events **`deleted`** and **`renamed`** follow the Explorer.
  - What a program run in a terminal prints is read for problems.
  - **`start-job-lines`** sends each line a program prints as it's printed (`job-line`);
    **`debug-attach`** starts gdb attached to a gdbserver (a restart runs the plugin's `restart`
    command, the end `debug-ended`); **`debug-console`** writes in the Debug Console.
  - `write-file` makes the folders a file goes in.
- **More for forms and jobs**: `password` fields (dots, never kept after the editor closes) and
  `multiline` ones (Ctrl+Enter sends); **`start-job-with`** gives a program environment variables
  for one run (a password, never in its arguments; `PATH` and the like can't be set) and can run it
  in the plugin's own folder.
  - A program named by a plugin is also looked for where database clients' installers put it.
  - **Openers** in `plugin.toml` (extensions, and how the file starts) hand a file to the plugin
    instead of a tab. The `document` has its `selection`, current when a command runs.
  - A `table` block draws only the rows in view.
- **Serial ports and large files** (API 0.7): with `serial`, **`serial-ports`** lists the ports,
  **`serial-open`** opens one (speed, format, DTR, RTS; a named pipe or FIFO stands in for a board),
  and what it receives comes as `serial-data` events, gathered for up to a tenth of a second;
  `serial-write`, `serial-set-lines` and `serial-close` go with it, and `serial-closed` says when a
  board went away.
  - **`read-bytes`** reads part of a file that isn't text (8 MB at a time) and **`file-size`** gives
    its size; `read-dir` gives each entry's size and when it changed.
  - **`log`** blocks hold many fixed-width lines (only those in view are drawn, and they can follow
    the newest), each with its color and a file of the open folder it links to; **`plot`** blocks
    draw numbers over time.
  - **`shader`** blocks have the editor's OpenGL draw a GLSL program live (time, size and mouse as
    Shadertoy and The Book of Shaders name them; a new `id` links it again), and
    **`compile-shader`** has the graphics driver compile a shader, its log coming back as
    `shader-compiled`.
- **The chat view** (API 0.7): **`set-chat`** fills the editor's Agents panel (a transcript of
  messages with text, thinking and tool cards, sessions, models and choices; a message from an index
  on replaces the rest, so a growing reply goes alone), and what is done there comes back as
  **`chat-action`** events (send, with attachments; stop, new, open, delete, continue, the lists,
  the choices).
  - The editor keeps the box you type in, its history, queue and attachments.
    **`start-job-lines-with`** is `start-job-lines` with environment variables.
  - Programs a plugin starts don't get the variables of an opencode session Coiman runs in.
- **Commit graphs** (`commit-graph` blocks): commits with the lanes their lines run in, drawn
  by the editor with branch and tag chips, a click and a right-click menu that run plugin
  commands. **`open-compare-diff`** shows how a file differs between two revisions;
  **`copy-text`**, **`show-merge-conflicts`** and **`open-folder`** (a folder as the project).
- **Storage**: each plugin keeps its own text (`storage-read`, `storage-write`, 4 MB) in
  `<config>\plugins\data`, without a permission.
- **Registry**: `plugins.registry` is a folder or URL with a `registry.json`.
  - Nothing is fetched until you click refresh in the Extensions view (`Ctrl+Shift+X`). Each version
    is signed with the publisher's Ed25519 key.
  - A plugin installs only if its files match their hashes and the signature verifies. The first
    install from a publisher shows the key's fingerprint and asks you to trust it.
- **Lockfile**: `<config>\plugins\plugins.lock` records each plugin's version,
  source, publisher key, file hashes and granted permissions. A plugin whose files changed
  since install isn't loaded; **Reinstall…** fetches it again.
- **Updates** are only looked for when you check the registry. Before updating you see:
  - the version change and changelog;
  - new and dropped permissions (new ones are marked);
  - added and removed contributions;
  - the size change;
  - a warning if the signing key changed.
- **Install from Folder…** installs an unsigned plugin you are developing (marked
  unsigned).
- **Plugins: New Plugin...** asks for a name, a folder and a template: **Command and status bar
  item**, **Panel**, or **Problems on save**.
  - It writes a folder that builds as it is (`Cargo.toml`, `plugin.toml`, `src/lib.rs`, a copy of
    `wit/plugin.wit`, `.gitignore`, a README) and opens it.
  - The id is `dev.` and the name in lowercase with dashes.
- **Plugins: Start Dev Mode** works on the open plugin folder: it runs
  `cargo build --release --target wasm32-unknown-unknown` (Rust's wasm32 target is needed), turns
  the module into the component Coiman loads, and loads it, asking first for its permissions as an
  install does.
  - After that, each save of a `.rs`, `.toml` or `.wit` file in the folder builds and loads it
    again, quietly while it asks for no more than was granted; a new permission brings the prompt
    back.
  - Cargo's output goes to the Output panel; a build that fails leaves the last one running.
  - The Extensions view shows **Dev mode** with **Stop** (**Plugins: Stop Dev Mode**); the plugin
    stays installed as last built.

#### Extensions that come with Coiman

Features that not everyone needs come as extensions: they ship with Coiman (in `extensions`
beside the program, or `share/coiman-ide/extensions` on Linux), but nothing of them runs until
you install one under **COMES WITH COIMAN** in the Extensions view. Coiman stays as light as
you keep it; uninstalling one takes it out again. When the copy beside Coiman changes (a new
version, or rebuilt for a newer plugin API), the installed one shows **Update…**.

An update keeps the version it replaced (in the plugin's `previous` folder): **Roll back to
<version>** puts it back, with what was granted to it, and keeps the newer one so that can be
put back the same way. Its files are checked against the hashes recorded when it was
installed; changed ones aren't put back. Any plugin can be rolled back, not only those that
come with Coiman, except the built-in ones (Comment Highlights, Trailing Spaces): they come with
the editor, and an earlier build may not load in it. The same version rebuilt says **Roll back
to the earlier <version> build**.

- **Terminal Commands** (`terminal`, `workspace-read`; programs `pwsh`, `powershell`, `sh` for
  routines): keeps each command sent with Enter in
  a shell (the line after the prompt, 1,000 at most, in its storage) and reads the shells' own
  history files (PowerShell, bash, zsh, fish).
  - **Ctrl+Space** in a shell (**Terminal: Suggest Commands**) lists, for the line being
    typed: paths (once the command has a word after it, or the word has a `/` or `\`), the
    project's commands, commands run before (those that start with the line first) and the
    shells' history. Typing narrows the list; arrows move; **Enter** puts the choice on the
    command line in place of what was typed, **Shift+Enter** runs it; **✕** forgets one.
  - **Terminal: Search Command History...** opens the same list with only commands run
    before, this project's first.
  - **Terminal: Run Project Command...** lists what the project offers, and **Enter** runs it:
    `package.json` scripts (with npm, pnpm, yarn or bun, by the lock file), Makefile targets
    (with their `##` comment or first line), `justfile` recipes, Taskfile and Deno tasks, and
    Cargo's build, run (each program and example), test, check, clippy and fmt.
  - **Terminal: Run Routine...** lists the project's routines, named lists of commands in
    `.coiman/routines.toml`, and runs the chosen one in a terminal tab of its own: each step
    is shown before it runs, and the routine stops at the first that fails (an exit code
    other than 0, or a PowerShell error). A step `@name` runs another routine's steps there
    (a circle of them is refused).

    ```toml
    [[routine]]
    name = "check"
    description = "What CI runs"
    steps = ["cargo fmt --check", "cargo clippy -- -D warnings", "@test"]

    [[routine]]
    name = "test"
    steps = ["cargo test"]
    shell = "sh"      # optional: powershell (pwsh, else Windows PowerShell) or sh
    ```

    Without `shell`, PowerShell is used where it's there, else `sh`. The shells run only as
    approved at install, in trusted folders.
- **Architecture** (`workspace-read`, `editor-read`): the dependency graph, its cycles and
  what a change reaches; see [Architecture](#architecture).
- **Project Docs** (`workspace-read`; program `git`): the project's Markdown documents; see
  [Project docs](#project-docs).
- **Project Metadata** (`workspace-read`, `workspace-write`; no programs): the project's name,
  version and the like, edited in place; see [Project metadata](#project-metadata).
- **Benchmarks** (`workspace-read`; programs `cargo`, `go`, `git`): each run of the project's
  benchmarks kept with its commit; see [Benchmarks](#benchmarks).
- **Python Calls and Memory** (`workspace-read`, `editor-read`; program `python`): how often
  each function is called and what holds memory; see the end of [Profiling](#profiling).
- **Infrastructure Files** (`workspace-read`, `editor-read`; programs `helm`, `terraform`,
  `ansible-lint`): Kubernetes, Helm, Terraform and Ansible files checked offline while typing;
  see [Infrastructure files](#infrastructure-files).
- **API Docs** (`workspace-read`, `workspace-write`; programs `cargo`, `python`, `javadoc`): the
  project's API documentation from its own tool or its doc comments, and a page of its
  dependencies; see [API docs](#api-docs).
- **Build Insights** (`workspace-read`; programs `cargo`, `npm`): build and cache folders by
  size, why cargo built crates again, and how a build used its parallel jobs; see
  [Build insights](#build-insights).
- **Project Status** (`workspace-read`; program `git`): one panel with the project's git state,
  languages, outdated conventions and structure suggestions; see [Project status](#project-status).
- **Testing Extras** (`workspace-read`, `workspace-write`, `editor-read`, `environment`; programs
  `cargo`, `python`, `node`, `npm`, `go`, `dotnet`): mutation testing, property-based tests,
  fuzzing and test environments; see [Testing extras](#testing-extras).
- **Convert Code** (`workspace-read`, `workspace-write`, `editor-read`; programs `gcc`, `g++`,
  `clang`, `clang++`, `rustc`, `javac`, `javap`, `python`, `node`, and those it builds from your
  code): the file in front in another language; see [Converting code](#converting-code).
- **Scripts and Settings** (`workspace-read`, `editor-read`, `environment`): what shell scripts delete,
  cron lines in words, settings files compared; see
  [Scripts and settings files](#scripts-and-settings-files).
- **Code Health** (`workspace-read`; programs `cargo`, `npm`, `python`, `poetry`, `uv`, `git`):
  secrets, security, complexity, debt, duplicates, docs, dependencies, licences, audits and the
  project overview; see [Code health](#code-health).
- **SQL Databases** (`workspace-read`, `editor-read`; programs `sqlite3`, `psql`, `mariadb`,
  `mysql`, `sqlcmd`, `SqlLocalDB`): SQLite files and SQL servers; see Databases.
- **Redis** (programs `redis-cli`, `valkey-cli`, `memurai-cli`): a Redis server's keys,
  values and a console; see Databases.
- **MongoDB** (program `mongosh`): a MongoDB server's collections, documents and scripts;
  see Databases.
- **Serial Monitor** (`serial`): a board's serial port; see Serial monitor.
- **Binary Size** (`workspace-read`; up to 512 MB of memory): what takes room in a program;
  see Binary size.
- **Android** (`workspace-read`; program `adb`): devices, logcat, a shell and APK installs;
  see Android below.
- **Shaders** (`workspace-read`, `editor-read`): GLSL and WGSL problems while typing and
  Preview: Shader; see Shaders.
- **Remote Debugging** (`workspace-read`, `workspace-write`; programs `ssh`, `scp`): gdb on a
  program under gdbserver on another machine; see Remote debugging under Debugging.
- **Remote over SSH** (`workspace-read`, `terminal`; programs `ssh`, `tar`): a folder on
  another machine as a mirror here, terminals and commands there, SSH terminals.
- **GitHub Actions** (`workspace-read`; program `gh`): workflow runs, jobs, failed logs,
  re-runs; see **GitHub Actions** under Git.
- **Docker** (`workspace-read`; program `docker`): containers, images, Compose; see **Docker** further down,
  beside the remote folders.
- **HTTP Client** (`workspace-read`, `editor-read`, `environment`; program `curl`): `.http`
  requests, environments, assertions, history; see [HTTP client](#http-client).
- **OpenAPI** (`workspace-read`, `workspace-write`, `editor-read`): a spec's endpoints and
  models; see [OpenAPI](#openapi).
- **Web Extras** (`workspace-read`, `editor-read`, `environment`; programs `curl`, `node`,
  `python`, `python3`, `k6`, `oha`, `hey`, `ab`, `wrk`): GraphQL, WebSocket, load and stress
  tests; see [Web extras](#web-extras).
- **Git Graph** (`workspace-read`; program `git`): the commit graph and what's done from a
  commit; see Git Graph under Git.
- **Git Tools** (`workspace-read`, `workspace-write`; program `git`): history search,
  submodules, hooks and `.gitignore` rules; see Git Tools under Git.
- **Project Snapshots** (`workspace-read`, `workspace-write`; program `git`): the whole open
  folder kept under a name, compared and restored; see [Project snapshots](#project-snapshots).
- **Code Review** (`workspace-read`, `editor-read`; program `git`): the folder's changes
  reviewed on this computer, with comments on lines; see [Code review](#code-review).
- **Class Diagram** (`workspace-read`, `editor-read`): the project's classes, interfaces,
  enums, structs, records and traits as a UML class diagram, read from the code without a
  compiler: Java, Kotlin, C#, TypeScript and JavaScript, C and C++, Swift, Dart, Scala, PHP,
  Python, Rust and Go. Each box has the type's fields and methods with their visibility
  (`+` public, `-` private, `#` protected, `~` package); lines show what it extends (solid,
  hollow triangle) and implements (dashed, hollow triangle), and a diamond the project's types
  it holds in a field. A parent from outside the project (a library's) gets a grey box.
  - **Class Diagram: Whole Project**: every type, the 400 most related when there are more.
  - **Class Diagram: Current File**: the types of the file in front, their parents up to the
    top, their children, and what they hold or are held by.

  The window lays parents above children. Drag to move, scroll to zoom, **Fit**; **Find a
  class** dims the others (Enter picks the first and centres it); a click picks a box and
  lights what it is related to; a double click opens the file at the type. **Members** shows
  or hides the fields and methods. **Export SVG...**, **Copy Mermaid**, **Copy PlantUML** and
  **Preview Mermaid**.

**Built in**, as plugins you can turn off in the Extensions view:

- **Comment Highlights**: TODO, FIXME, BUG, HACK, XXX and NOTE tags, and comments starting with
  `!`, `?` or `*`.
- **Trailing Spaces**: marks whitespace at line ends.
- **SCS Units** (optional, not installed by default; **Plugins: Install from Folder...** on
  `plugins/built-in/scs-sii`): Euro Truck Simulator 2 and American Truck Simulator `.sii` files get colors, a
  **SII Units** list in the Explorer, and checks for unbalanced braces, unclosed strings, duplicate
  unit names, malformed lines and a missing `SiiNunit`.

Plugins can color text (`set-decorations`) and report in the Problems panel (`set-problems`), and
hear about edits (`edited` event). VS Code extensions themselves can't load here: they need VS
Code's JavaScript host and full system access, which is what this sandbox exists to avoid.

Writing one: see `plugins/examples/word-count`. It has a status item, a panel, a TODO tree
view and commands. Build it with `scripts/build-plugins.ps1`, which needs
`rustup target add wasm32-unknown-unknown`. Publish it with:

```
coiman-plugin keygen my.key
coiman-plugin publish plugins/examples/word-count <registry-folder> --key my.key --changelog "..."
```

- **`coiman-plugin docs <folder>`** writes a plugin's documentation as Markdown from its
  `plugin.toml`: what it does, the permissions and programs it asks for (each said in words),
  its commands, panels, Explorer sections and status bar items, the events it hears and the
  files it opens.
- **`coiman-plugin test <folder>`** runs the tests in its `tests.toml` in a plugin host with no
  window: each `[[test]]` gets a copy of its `fixture` folder as the open folder, the file in front
  (`document`), the programs it approves, and its steps: a `command` to run, then what a `panel`, a
  `message` or the `status` bar must come to say (within `timeout` seconds).
  - A failure says which step and what was there instead. `plugins/examples/word-count/tests.toml`
    is an example.
- The Extensions view shows each running plugin's **call times**: how many calls, their
  average and the slowest (in amber from 200 ms), so a plugin that slows the editor is seen.
