# Roadmap

What's planned for Coiman IDE, in order. `docs/SPEC-COVERAGE.md` has each item of the
feature specification and where it stands; `docs/AUDIT.md` §11 has the phases.

Coiman opens no network connections of its own: where something needs the network, a program
of its own does it (`git`, `gh`, `cargo`, `npm`, `psql`…). AI works the same way: the Agents
panel drives the `opencode` program, if it is installed, and asks before the agent acts.

## Now

- 0.12, then the milestones: see "Next, on the way to 1.0" below.

## Done lately

- The interface in Portuguese (Portugal and Brazil), Spanish and Simplified Chinese (0.10.0).
- Work on files that stopped half way, offered back: finished or put back.
- The website, and what a folder can run, listed before trusting it.
- Undo of moves, renames and deletes.
- The specification's next chapters, 34 to 50: 192 more items, from research.
- A question before committing debug prints, breakpoints, tests run alone or conflict markers.
- Macros in the plain editor: recorded, replayed as one undo step, saved as readable text, run by a key.
- Saving that survives a crash half way, and doesn't write over another program's change.
- Files shared with other programs: the system's clipboard, drags out and in, reveal and open with.
- Diagrams from the code: activity, sequence and data flow of a function, and the project's components.
- Web Extras: a GraphQL explorer, a WebSocket client, and load and stress tests through the tools you have.
- Testing Extras: mutation testing, property-based tests with their failing examples, fuzz targets with their crash inputs, and test environments.
- HTTP client: `# @assert` lines checked against responses, and a whole file run with a summary.
- Data Viewers: CSV, TSV and Parquet tables with their columns and charts, NumPy slices with heat maps, and the plots your code saves.
- A page preview in the editor (Windows): the live preview's page in the system's web engine, local only, with its inspector.
- Build Insights: build and cache folders by size with cargo clean after a yes, why cargo rebuilt each crate, and build timings with units at once.
- Project Status: git state, languages, outdated conventions and structure suggestions in one panel, read again on save.
- Markdown preview: math, alerts, footnotes, task boxes, folding details, Copy on code, web pictures only on a click.
- Code Review: comments on lines in the editor, replies, a verdict, the review as Markdown.
- Infrastructure Files: Kubernetes, Helm, Terraform and Ansible checked offline while typing, with a dependency graph and helm, terraform and ansible-lint when approved.
- API Docs: cargo doc, pydoc or javadoc; a page from doc comments; dependencies with versions and licences.
- Running VS Code extensions (marketplace, extension host, webviews, servers from extensions) moved to the `vscode-extensions` branch until ready; reading VS Code's files stays.
- Python Calls and Memory: calls per function (cProfile), memory per line (tracemalloc).
- Benchmarks: history by commit, regressions against a threshold, a plot, any two runs compared.
- Project Metadata: name, version, description, licence and repository edited in place.
- Project Snapshots: the whole folder kept, compared (with now, a snapshot, another folder), restored.
- Technical debt in Code Health: notes by area and age, and the months they were written.
- Security checks in Code Health: SQL and HTML made from strings, unsafe C calls, Rust unsafe.
- Databases: compare two schemas, with the SQL that turns one into the other; the project's
  migrations (sqlx, Diesel, Alembic, Flyway) with which have run.
- The Agents panel moved out of the program into an extension (Agents pack); the editor keeps a
  chat view for it. MCP Servers stays built in: it edits opencode's settings in your home
  folder, which plugins can't reach.
- SQL databases moved out of the program into an extension (Databases pack).
- Remote debugging moved out of the program into an extension; the Containers pack is all extensions.
- Remote folders and SSH terminals moved out of the program into an extension (Containers pack).
- GitHub Actions moved out of the program into an extension (Containers pack).
- Docker moved out of the program into an extension (Containers pack).
- The HTTP client and OpenAPI moved out of the program into extensions (Web and APIs pack).
- Git Graph moved out of the program into an extension; the Git pack is all extensions now.
- Git Tools moved out of the program into an extension (Git pack); plugins got forms.
- Code Health and the project overview moved out of the program into an extension.
- Architecture moved out of the program into an extension (Code analysis pack).
- Packs: every extra in a pack by kind of work, installed only when wanted.
- Class diagrams from the code, as an extension that comes with Coiman (UML, 13 languages, SVG/Mermaid/PlantUML).
- Extensions that come with Coiman, installed only when wanted; the first, Terminal Commands: history, Ctrl+Space suggestions, project commands.
- Git Tools: history search (by text and by change), submodules, hooks, `.gitignore` rules.
- OpenAPI and Swagger specs: endpoints, models, each endpoint as a `.http` request.
- An HTTP client: `.http` files, environments, named responses, history and comparison, through curl.
- A serial monitor: text, hex and plot views, sending, DTR/RTS (tested with a pipe standing in for a board).
- SQL Server (with LocalDB), Redis and MongoDB, each through its own command-line client.
- Shaders: GLSL, HLSL and WGSL colored; GLSL and WGSL problems while typing; a live preview.
- Binary size: groups by crate or namespace, symbols, sections, flash and RAM.
- Agents: MCP Servers: the tools opencode gives the agent, for the project or every project.
- The Agents panel (a contributor's): chats with the `opencode` program.
- Jupyter notebooks: cells, a Python kernel, outputs and plots.
- Android: devices, logcat (filters, links to the project's frames), shell and APK installs through adb.
- Docker and Compose window (tested with a stand-in docker: no engine here).
- PlantUML preview (the user's PlantUML draws it).
- Remote folders: a command's errors there link to the files here.
- SSH remote folders: deletes and renames go there; a terminal and commands in the folder.
- SSH remote folders: mirrored here, saves sent back over ssh.
- A function's flowchart (Architecture: Show Flow of Function at Cursor).
- Session statistics: active time per project, kept locally.
- Project: Generate Overview.
- Search the project's documentation (Find in Files' Doc switch).
- Code Health lists public items without a doc comment.
- Plugin templates and dev mode.
- Remote debugging: gdbserver over ssh, or one already running.
- Breakpoint groups.
- Tests at once: one setting for every test runner.
- Snapshot testing: Review Snapshots (insta), Update Snapshots (Jest, Vitest).
- The Testing view's timeline.
- Multi-root: Git follows the folder chosen in Source Control.
- An editor for `[env]` in Settings; named database connections; profiler times.
- Workspaces with more than one folder (Explorer, Quick Open, Find in Files,
  `.code-workspace` files).
- Git worktrees, and a GitHub Actions view (through `gh`).
- The Welcome page greets by name.
- The Dock layout's island gaps, even on both sides.

## Extensions, not built in

Everything beyond editing is in packs (see `docs/FEATURES.md`, Packs), installed only when
wanted. New features come as extensions in a pack. The features still built into the program
move into their pack's extensions one at a time, as the plugin API grows to carry them, so the
program itself gets smaller too:

1. Code analysis: the dependency graph (Architecture) and Code Health with the overview are
   done; left: session statistics, the profiler, coverage, run history, stack traces, rules
   and search by syntax tree, and the function flow (it needs the editor's parser).
2. Git, more of it: done (Git Graph and Git Tools).
3. Web and APIs: done (HTTP Client, OpenAPI and Web Extras).
4. Containers: done (Docker, GitHub Actions, remote over SSH, remote debugging).
   Databases: done (SQL Databases, Redis, MongoDB; notebooks stay built in). Embedded: done
   (Serial Monitor, Binary Size; the debugger's Memory and Disassembly views stay built in).
   Mobile: done (Android). Graphics: done (Shaders; the editor keeps an OpenGL service for it).
5. Agents: done (the Agents extension; the editor keeps the chat view, and MCP Servers).

## Next, on the way to 1.0

The specification is frozen at 872 items (864 on 2026-11-29, and 8 about converting code since): new ideas wait for after 1.0.
The one exception is converting code between languages, put ahead of section 50's other kinds of
work because more people would use it.

Decided 2026-12-11: **stable, with new features beside it**. Making what is there work every
time is 0.11's goal ([STABILITY.md](STABILITY.md) has the plan), and new features go on at the
same time, each meeting the same bar. The roadmap has three horizons: the next release in
detail, the milestones in order, and 1.0 by what it must meet.

### Next release: 0.12

Added on 2026-12-14, ahead of the rule that new ideas wait for 1.0; ideas from
[rscode](https://github.com/rokartur/rscode).

| | |
|---|---|
| Goal | Moving from VS Code is easy, and Coiman's speed is shown with numbers. |
| Included | **Extensions: Import from VS Code** also brings your settings and keyboard shortcuts, those that have a match in Coiman, and lists what it left out. `scripts/bench.ps1` also measures idle CPU and quit time; the same measures for VS Code and Zed go in a table in the README, with the machine, the versions and the date. |
| Depends on | VS Code and Zed installed on the machine that measures. |
| Done when | A real VS Code profile imports without errors, with a test; the table can be made again with one command. |

### Released: 0.11, stability

Released on 2026-12-13. What it set out to do:

| | |
|---|---|
| Goal | Installing, opening a project, working, running code and coming back to it, without surprises. |
| Included | Every open issue sorted by how bad it is, and the blocking ones fixed. A regression test for each bug fixed. Clean install, update and uninstall checked on Windows and Linux. The 14-step journey of [STABILITY.md](STABILITY.md) run on Windows and Linux, and what it finds fixed. Issue forms for bugs and ideas. A page of what each platform can't do. Extensions saying which Coiman versions and platforms they work with. Already in: the page preview tells how to get it when it's missing, Maven tests run with the Maven Coiman fetched, extension panels have **Back**, French, right-to-left text in order. |
| Depends on | Nothing. |
| Done when | No known bug that stops Coiman starting, loses data or stops opening, editing or running code; the journey passes on Windows and Linux; each fix has its test. |
| Tested on | Windows 11 and a Linux machine by hand; macOS and Linux packages by CI. |
| Alongside | New features don't wait for it (decided 2026-12-11): the Android terminal and the milestones below go on beside it, each with the same bar (tests, docs, working on its platforms). |

### Milestones, in order (no fixed dates; started beside 0.11)

1. **Language services**: one interface for what a language gets (completion, errors, go to
   definition), chosen per platform from the language servers found, with Coiman's own where
   none fits; the first languages through it on Windows, Linux, macOS and Android. Then the
   HolyC and CURSED programming languages on it, and a way to run them that Coiman brings itself
   (asked for on 2026-12-13): no compiler for HolyC runs on Windows. Today Run uses `hcc` and
   `cursed` when they are installed.
2. **Right-to-left interface**: the window mirrored, then the interface in Hebrew, Arabic
   (Darija, Masri, Levantine), Hindi and Urdu ([RIGHT-TO-LEFT.md](RIGHT-TO-LEFT.md)). **Done**;
   native speakers still have to read them.
3. **Environment and changes**: health and drift, missing settings, saving to slow, locked or
   full drives, why it was slow; order of a review, what is reviewed kept, moved code, tests that
   reach changed lines, lines an agent wrote.
   Planned step by step in [ENVIRONMENT-AND-CHANGES.md](ENVIRONMENT-AND-CHANGES.md).
4. **The editor**: tab groups, undo as a tree, settings per project, mouse shortcuts,
   spelling and problems in every file (**done**). The interface in Japanese, Korean and Russian is done.
5. **Access**: larger targets, spacing, less motion, colour vision (**done**). Interface in Indonesian,
   Turkish, German.
6. **Converting code** between languages, both sides shown and checked to behave the same
   ([CONVERTING.md](CONVERTING.md)). C, C++, Rust, Java, Python and TypeScript to what their compilers
   make (**done**), then Python to C or C++, C to Rust and Go, and other pairs by an agent.
7. **Sections 34 to 50**: scripts and settings files (**done**), versions and API changes, translation files, decisions,
   assembly, regular expressions.

Each gets a version number when its scope is clear, and the same fields as 0.11 above. Version
0.10.0 was released on 2026-12-06 (safety, and the first interface languages), and 0.11.0 on
2026-12-13 (stability, the editor, access, and the Android app).

### 1.0.0, by what it must meet

Released when these hold, not on a date (the earlier guess was July 2027):

- Sections 22 to 33 done or left out by name.
- The main journeys work every time, with no known critical bug and no known loss of data.
- Every platform said to be supported was tested on it, real Linux machines included.
- Installers and files named and documented; updating checked.
- Documentation for users complete, and the known limits written down.
- The extension interface has written rules for compatibility.
- A way to report problems that everyone can find.

The Android app ([ANDROID-APP.md](ANDROID-APP.md)) has no release of its own: its steps go on beside the work above, a step when there's room, and never take a release's place.

**Every item**: around **November 2028**, between spring 2028 and the end of 2030. The 600 left are
taken as 240 small ones at 25 a week, 240 middling at 8, and 120 large at 2: 100 weeks from
December 2026. About 140 were built in the first 15 days, but those were the easier ones.
What needs hardware, other systems or programs ([HELP-WANTED.md](HELP-WANTED.md)) waits for
someone who has them, and the 13 items marked Network may never be done. These dates are guesses,
looked at again at each release.

Interface languages, chosen 2026-12-04 by where developers are and grow (GitHub's Octoverse
2025 and 2026), how much English they read (EF English Proficiency Index 2025), and what VS Code
offers. A batch comes with each 0.x.0 release, never a patch release. The language is taken from
the system on the first start and can be changed in Settings; text not yet translated shows in
English. Chinese, Japanese and Korean use the system's fonts. Hebrew, Arabic and Urdu need
right-to-left text and a mirrored window; Arabic and Hindi need their letters joined and shaped,
and Urdu its Nastaliq style: what that takes is in [RIGHT-TO-LEFT.md](RIGHT-TO-LEFT.md). Persian
comes later.

## Ideas from Kodemo

From reading [Kodemo](https://github.com/miguel04685/kodemo)'s README (by miguel04685, GPL-3.0) on 2026-11-29.
Only ideas: its code, pictures and sounds stay its own. Written anew, in this order:

Already in the specification, with Kodemo as a second reason:

- **Energy saver** on battery: less background work, previews put to sleep (row "Battery mode", 0.10).
- **Sound cues** for errors, crashes and results, optional (row "Sounds for errors, breakpoints and results").
- **Another interface language**, chosen from the system's on the first start; Kodemo has Brazilian
  Portuguese (row "The interface in other languages", from 0.10 in batches: see below).
- **Heavy parts let go when idle**, and the memory used said (row "Low memory mode").

New, for after 1.0 unless moved up:

- **Drawing by software when the graphics driver fails**, by itself, so old machines can start it.
- **Minimum and recommended machines** written down, and measured on an old one.
- **Hover cards in the Explorer**: a picture with its size in pixels, a sound or video's first moment.
- **CSS design tools**: `border-radius`, `box-shadow` and `font-size` with sliders, seen while chosen.
- **The preview's size and ratio** in its header.
- **Boilerplate in an empty file**, taken away by one undo, and starter projects by a short word (`!axum`).
- **A crash window** that shows the log when it happens, rather than at the next start.

Not taken: checking for updates at startup and downloading models by itself (Coiman opens no
connections of its own), and installing packages as administrator.

## Later, each needing a download first

Downloads are asked for first, with the file, where it comes from and its size.

- Nothing left here for now.

## Publishing, for a later release

The release workflow already has each of these; they wait for the one-time setup in
`docs/PUBLISHING.md`, and skip quietly until then.

- winget: the first version by hand, then `WINGET_TOKEN`.
- Signed APT and RPM repository: a signing key (`REPO_GPG_KEY`) and GitHub Pages.
- Snap Store: register the name, ask for classic confinement, `SNAPCRAFT_STORE_CREDENTIALS`.
- AUR: an account and an SSH key (`AUR_SSH_KEY`).

## Releases

Releases gather several of these at a time; what's done since the last one is under
"Unreleased" in `CHANGELOG.md`.
