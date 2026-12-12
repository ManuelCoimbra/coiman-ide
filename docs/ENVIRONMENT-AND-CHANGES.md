# Environment and changes: the plan

Milestone 3 of [ROADMAP.md](ROADMAP.md), planned on 2026-12-12 from the specification's sections
22, 24, 27, 28, 29 and 31 ([SPEC-COVERAGE.md](SPEC-COVERAGE.md)) and the code as it is that day.
Nothing here is built yet.

**Goal:** know whether this computer can build the project, never lose or wait on a save, and read
a change in an order that finds its mistakes.

## What is there to build on

| Piece | Where | What it gives |
|---|---|---|
| Saving in place, with a whole copy kept until the file is whole | `coiman-core/src/editor/safe_save.rs` | Each way a save can stop, already told apart |
| Language Doctor | `coiman-ide/src/app/language/doctor.rs` | Finds tools, for the active file's language only |
| Project Status, Project Metadata | `plugins/extensions/status`, `metadata` | A panel of the project's state; versions read from its files |
| Code Review | `plugins/extensions/review` | Files changed against a base, comments on lines, a verdict |
| Line differences | `coiman-core/src/project/git.rs` (`diff_lines`) | Hunks, with spacing left out when asked |
| Coverage | `coiman-core/src/launch/coverage.rs` | Covered lines per file, which follow edits |
| Local History | `coiman-core/src/project/history.rs` | Versions, each with why it was kept |
| The agent's tool calls | `coiman-ide/src/app/agents.rs` (`ToolPart`) | Each file edit an agent made, while the chat is open |

Found while planning: **a save runs on the window's thread** (`save_doc` calls `Document::save`,
which also waits for the disk to flush). On a network drive that is slow or gone, the whole window
waits with it.

## The steps, in order

Each step is a change of its own: tests, docs and translations with it, then pushed.

### 1. Saving to slow, locked or full drives (section 24; in the program)

- The file is written on a thread of its own, from a copy of the text. The tab shows that it is
  saving, and typing goes on; what is typed meanwhile leaves the file marked as changed.
- Two saves of a file never run together: the second waits, then writes the newest text.
- A locked file is tried again for about two seconds, then the message offers **Try again** and
  **Save as...**.
- After some seconds without an answer, the message says which drive is slow. The text stays.
- The space left is checked before writing, and before copies and Project Snapshots.
- Closing a tab, quitting, **Save all**, formatting on save and runs that save first wait for the
  result, and stop if it failed.

Largest risk of the milestone: every caller of `save_doc` takes its answer at once today. The
callers move first, with saving still on the same thread; the thread comes after.

**Done when:** a test drive that answers after 10 seconds never holds the window for more than a
frame; a full, a read-only and a locked target each keep the text and say why; the existing
safe-save tests still pass.

### 2. Environment health and drift (section 22; a new extension, in the Code analysis pack)

- **Health:** one list for the whole project: each tool it needs, the version it asks for
  (`rust-toolchain.toml`, `rust-version`, `.nvmrc`, `engines`, `.python-version`, `requires-python`,
  `.tool-versions`, `global.json`, `go.mod`, the pom's Java), the version here, and how to fix it.
- **Drift:** **Keep as the good one** stores the versions found. The list then says what changed
  since, and when a build breaks, this is the first place to look.
- **Compare and export:** the same list as a file, to compare with another computer's. It holds tool
  names, versions and the system, never variables' values, user names or paths.
- It runs when its panel is opened or **Check again** is pressed, never by itself, and only in a
  trusted folder, since asking a tool its version starts it.

**Done when:** Rust, Node, Python, Java, Go, C# and C++ projects each show right, wrong and missing
versions in tests, and the 14-step journey's projects show no false alarm.

### 3. Settings the code reads, and which are missing (section 29; in the same extension)

- Finds the environment variables the code reads, in Rust, JavaScript and TypeScript, Python, Java,
  Go, C# and C, and where.
- Says which aren't set by `.env`, `.env.example`, Coiman's own `[env]` or the system, and which are
  in `.env.example` but nothing reads.
- Values are never shown or stored: set or not set is all it says.

### 4. Why it was slow (section 27; in the program)

- The start and each frame over the limit already go to the log. They are kept in memory too, with
  what was running at the time: a save, a search, a language server, an extension.
- **Help: Why Was It Slow** lists the worst moments of this session, with the part that took the
  time. The report can be copied, with file names left out unless asked for.
- The soak test writes the same report, so a rise in frame times names its cause.

### 5. Reading a change (section 31; Code Review)

- **What is reviewed is kept:** a mark per file, tied to its content. If the file changes, the mark
  goes and the list says "changed since you read it".
- **Order:** by what depends on what (files others use first), by risk, or by name. Risk puts
  security, data, build files, settings and lockfiles first. The choice is kept.
- **Moved code:** lines taken out in one place and put in another are shown as moved, in the diff
  and the review, with a link to the other end. Blocks of three lines or more, spacing aside.

### 6. What the tests reach, and what an agent wrote (section 28)

- **Tests that reach the changed lines:** the changed lines against the last coverage report: reached,
  not reached, unknown. If the report is older than the change, it says so.
- **Lines an agent wrote:** an agent's edits become their own source in Local History, and
  the lines get a mark in the margin and a filter in Code Review. The marks follow edits, and
  a line the user changes loses its mark. Kept in Coiman's config folder, not in the project.
- Only edits made through the Agents panel are known. Programs that edit files from a terminal
  aren't, and the documentation says it.

## Left for later

These are in the same sections but wait: reproducible builds and provenance, process monitor and
limits for programs, differences by structure, merges by structure, migrations, feature flags,
cryptography inventory, battery mode.

## What it needs from the plugin API

Code Review and the new extension need three additions, kept compatible with today's extensions:
the last coverage report (to read), moved ranges in the compare view, and which lines an agent
wrote. Steps 1 to 4 need none.

## Rules that hold

No connection is opened by itself. Nothing is fetched: an old tool is named, with the command that
updates it. Text goes through `t!`, in every language. Each panel works in right to left, and on
Android the steps that start programs say so where they can't.
