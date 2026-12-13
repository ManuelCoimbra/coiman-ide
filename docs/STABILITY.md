# Stability first

How Coiman IDE gets from "many features" to "works every time". Decided on 2026-12-11; the
releases it shapes are in [ROADMAP.md](ROADMAP.md).

The aim: someone can install Coiman, open a project, work, run their code and come back to it,
without surprises. Progress is how reliable what exists is, and whether a release can come out
without breaking anything, not how many features there are.

## What stays

- No AI built into the core. The Agents panel drives a program the user installs.
- No telemetry and no account. Nothing in this plan collects data from users.
- Modular: features are extensions where they can be.
- Local first.
- 1.0 means mature, not a date reached.

## Order of work

1. Make what exists work every time.
2. Fix what blocks the main tasks.
3. Add regression and integration tests.
4. Check the main journeys on each platform.
5. Improve installing, updating and packaging.
6. Testing by other people (below).
7. Finish the documentation.
8. Settle the extension interface.
9. See whether 1.0 is ready.

Which bug first:

1. Coiman doesn't start or can't be used.
2. Data can be lost.
3. Opening projects, editing files or running code is broken.
4. More than one platform is hit.
5. It gets in the way, but work can go on.

## A feature is done when

- It is built and in the main branch.
- It has tests that fit it, and they pass.
- It is documented.
- It works on every platform it is said to work on.
- It handles the errors that can be foreseen.
- It has no known regression.
- It looks and behaves like the rest of Coiman.

Otherwise it stays in progress, or moves to a later release.

## Tests

| Kind | What for |
|---|---|
| Unit | One function or part on its own. |
| Integration | Parts working together. |
| End to end | Real tasks in the IDE. |
| Regression | A bug fixed stays fixed: every fix gets one. |
| Compatibility | Different systems and set-ups. |

## The journey

Run by hand on each platform before a release. Each step is noted with its result (done, partly,
blocked), what went wrong, how bad (critical, high, medium, low), the platform, and the issue.

Runs so far: [Windows, 2026-12-11](journeys/windows-2026-12-11.md).

1. Install Coiman.
2. Start it for the first time.
3. Create a project.
4. Open an existing project.
5. Clone a Git repository.
6. Create, move, rename and delete files.
7. Install and set up a language server.
8. Write a small program in C.
9. Write a small program in Java.
10. Run a program that opens its own window.
11. Use the tests and the debugger.
12. Install and use an extension.
13. Close and reopen the project.
14. Check that changes and settings were kept.

Also looked at: alignment and consistency, resizing and moving panels, closing and reopening
side panels, tabs and dragging, keyboard shortcuts, arrow keys keeping the column, scrolling in
long lists, error messages, empty states and progress, and the file dialogs.

## Testing by other people

Three channels, with no account of Coiman's own and nothing collected automatically:

| Channel | What | For |
|---|---|---|
| Stable | The releases, for everyday work. | Everyone. |
| Preview | Builds close to a release. | People who offer to test. |
| Nightly | Built often, with the newest changes. | Experienced testers and contributors. |

Bugs go to GitHub issues, using the issue forms; ideas and questions to
[GitHub Discussions](https://github.com/ManuelCoimbra/coiman-ide/discussions) (on since
2026-12-11). A
report gives Coiman's version, the system and its version, the processor, the steps, what was
expected, what happened, logs if there are any, and how often it happens. Experimental builds
say so, and each one worth testing has release notes.

## Packaging and trust

- **Windows**: winget (waiting for review), signing the programs (SignPath, if it suits the
  project), and install, update and uninstall checked on a clean machine.
- **Linux**: the formats there are, what each distribution needs and can't do, and install,
  update and removal checked.
- **macOS**: Apple silicon and Intel, signing and notarisation looked into, first start on a
  clean machine.
- **Android**: the APK on each release, tried on real phones: permissions, storage, language
  servers, programs that open windows (JavaFX), the keyboard and the Back button, and the
  terminal still taking input after running a program. What was tried, on one phone so far:
  [ANDROID-APP.md](ANDROID-APP.md).
- Every release: SHA-256 checksums, each file named by its version, clear notes, the platforms
  and processors it was tested on, and what to do when an update fails.

## Documentation

- **Users**: what it needs, installing on each platform, the first start, projects, languages
  and language servers, running and testing, Git, extensions, and common problems.
- **Contributors**: the repository's layout and what each part does, setting up, running the
  tests, code style, pull requests, reviews and releases.
- **Extensions**: their layout, the interface, life cycle, permissions, compatibility between
  versions, small examples, and installing and sharing them.
- **Platforms**: what works differently, or not at all, on Windows, Linux, macOS and Android.
  Nothing is assumed to work on one because it works on another.

## Extensions

Before the interface grows: list what extensions use now, separate public from internal, write
the compatibility rules, document the entry points, keep example extensions, and test
installing, updating and removing them. Each extension says the oldest Coiman it needs, the
newest if there is one, its platforms, what it depends on and what it uses. Breaking changes
only when they can't be avoided, with how to move over written down.

## Taken from other Rust editors

Looked at on 2026-12-11: DotCraft (a .NET IDE in Rust and egui) and CodeCraft (TypeScript and
Python, in Rust).

- **A soak test**: `scripts/soak.ps1 -Minutes 120` drives the window off screen through 151
  files in turn (typing and undoing, scrolling, Find, panels, saving, closing tabs) and samples
  its memory, handles and threads every 30 seconds. Each minute it reports frame times, how much
  the files changed (they must not), and egui's layers and stored values.
  - First two hours (2026-12-11): 3,135 rounds, no failure, files unchanged, handles flat at 166,
    memory 89 MB to 108 MB. Frames grew slower over time: each tab drew on a layer named after
    its file, egui keeps every layer it is given, and a file opened again got a new one, so a
    layer was added each round. Tab layers are now named by place, and stay at about 13.
  - Closing a tab now also drops what was worked out for that file (colors, hints, what was last
    checked), which stayed until Coiman was closed (2026-12-12).
  - One hour with both changes (2026-12-12): 2,148 rounds, no failure, files unchanged, 13 layers
    throughout. Handles stayed at 166 and threads at 19; memory went from 87 MB after the first
    quarter to 99 MB. Frames took 65 ms on average in the first minutes, then 79 to 90 ms from
    minute 18 to 54. In the last six they reached 114 ms, with a browser and the website's pages
    open on the same computer, so whether they still grow needs a longer run on an idle one.
- **Window snapshot tests** drawn off screen, kept out of the normal test run (`#[ignore]`) and
  run on their own, so the look of a panel is checked without slowing every build.
- **Integration tests against the real tools** (an SDK, a language server, a debugger) on fixture
  projects, as Coiman's Maven test now does with Maven.
- **A tag makes a draft release**, published by hand once its files are checked.

Coiman already has what they share otherwise: asking before trusting a folder, language servers
installed only after a click with their downloads checked, and checks of formatting, clippy and
tests on every push.

## Measured by

Open critical bugs, bugs reopened, the journeys passing, installs that worked, platforms checked,
reproducible issues solved, extensions that still work, and documentation up to date. All from
local tests, CI and what testers choose to say.

## Who does what

The owner keeps the architecture, the principles, the public interface, structural reviews,
the order of the roadmap, what a release must meet, and what is supported. Bounded tasks with
clear acceptance criteria can be handed to contributors or to Claude Code: tests, reproducible
bugs, documentation, translation reviews, compatibility tests, build scripts, CI, example
extensions. Their work is reviewed before it goes in.
