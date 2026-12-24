# Coverage of the IDE Feature Specification

Each item of the revised `Coiman IDE Feature Specification`, checked against the code as of
2026-11-29 (after v0.8.0). Status:

- **Done**: works and is documented in `docs/FEATURES.md`.
- **Partial**: some of it exists; the note says what.
- **Missing**: nothing yet.
- **Network**: would need a service on the network.
- **Holds**: a rule the specification sets for a kind of feature, and Coiman keeps it today.

Rows that need hardware, systems or programs the project doesn't have are in
[HELP-WANTED.md](HELP-WANTED.md), for whoever has them.

**Summary:** 872 items. Done 255, partial 221, missing 370,
network 13, rules that hold 13.

| Area | Done | Partial | Missing | Network | Holds |
|---|---|---|---|---|---|
| 1. Code intelligence and static analysis | 7 | 7 | 2 |  |  |
| 2. Architecture and dependency analysis | 22 | 5 | 2 |  |  |
| 3. Advanced debugging and performance analysis | 17 | 6 | 15 |  |  |
| 4. Git and collaboration | 15 | 2 | 1 | 9 | 3 |
| 5. Build systems and dependency management | 14 | 20 | 4 | 1 | 3 |
| 6. Terminal and command-line environment | 13 | 4 | 1 |  |  |
| 7. Documentation and developer knowledge | 10 | 8 | 1 |  |  |
| 8. Web development | 11 | 10 | 5 |  |  |
| 9. Database development | 18 | 5 |  |  |  |
| 10. Data science and machine learning | 8 | 4 | 10 |  |  |
| 11. Systems programming and embedded development | 5 | 5 | 14 |  |  |
| 12. Game development | 1 | 6 | 14 |  |  |
| 13. Mobile development | 4 | 5 | 6 |  |  |
| 14. DevOps, containers and cloud development | 7 | 7 | 8 | 2 | 1 |
| 15. Testing and quality assurance | 12 | 7 | 2 |  |  |
| 16. Security and code quality | 10 | 7 | 2 |  |  |
| 17. Accessibility and user experience | 9 | 7 | 4 |  |  |
| 18. Remote development and distributed workflows | 4 | 4 | 6 | 1 | 4 |
| 19. Plugin ecosystem | 12 | 7 | 2 |  | 2 |
| 20. Workspace and project management | 7 | 10 |  |  |  |
| 21. Experimental and differentiating features | 14 | 14 | 9 |  |  |
| 22. Operational reliability and developer protection | 2 | 9 | 14 |  |  |
| 23. Trust in what is opened and run | 3 | 1 | 10 |  |  |
| 24. Work that is never lost | 5 | 2 | 3 |  |  |
| 25. Attention and understanding |  | 6 | 4 |  |  |
| 26. Reading and writing code in every way | 3 | 6 | 4 |  |  |
| 27. Light on the computer |  | 5 | 3 |  |  |
| 28. Checking code nobody wrote by hand |  | 3 | 6 |  |  |
| 29. Change that stays safe over time |  | 4 | 9 |  |  |
| 30. What people have long asked editors for | 12 | 5 | 14 |  |  |
| 31. Reading changes | 2 | 2 | 7 |  |  |
| 32. Debugging and testing as people do it | 2 | 2 | 8 |  |  |
| 33. Learning, teaching and showing |  | 4 | 8 |  |  |
| 34. Programs for other people's languages |  |  | 8 |  |  |
| 35. Designing hardware |  |  | 11 |  |  |
| 36. Machines and factories |  |  | 9 |  |  |
| 37. Software that must not fail |  |  | 10 |  |  |
| 38. Proving programs right |  | 1 | 8 |  |  |
| 39. Numbers that are right |  | 1 | 9 |  |  |
| 40. Large computers and research |  | 2 | 10 |  |  |
| 41. Old systems that still run |  | 1 | 10 |  |  |
| 42. Programs that use language models |  | 2 | 11 |  |  |
| 43. Promises between programs |  | 3 | 9 |  |  |
| 44. Scripts and configuration | 3 | 5 | 5 |  |  |
| 45. Close to the machine |  | 2 | 13 |  |  |
| 46. Getting it to people |  |  | 13 |  |  |
| 47. Why it is the way it is |  |  | 10 |  |  |
| 48. The user's side of the program |  | 1 | 12 |  |  |
| 49. Energy |  |  | 7 |  |  |
| 50. Other kinds of work |  | 3 | 13 |  |  |
| 51. Converting code | 3 | 1 | 4 |  |  |

## 0. Principles

| Requirement | Status | Note |
|---|---|---|
| 0.1 Privacy by default | Holds | No telemetry, account or crash reports sent; logs stay in the config folder; nothing connects at start |
| 0.2 Local-first operation | Holds | Editing, navigation, Git, run, debug and tests work offline |
| 0.3 Explicit network consent | Holds | Installs, downloads and Git say what they contact and run on a click; Open VSX themes are fetched only when asked for |
| 0.4 Transparency and control | Holds | Permissions shown and revocable; programs approved and logged; agent edits reviewable; PRIVACY.md says what is kept |
| 0.5 Security boundaries | Holds | Plugins sandboxed apart from the programs they may start; trusted folders; downloads checked against hashes; VS Code extensions said to run with your rights |
| 0.6 Feature review checklist | Partial | FEATURES and PRIVACY say what each feature contacts and starts; not as a checklist per feature |

## 1. Code intelligence and static analysis

### Code quality analysis

| Item | Status | Note |
|---|---|---|
| Detect duplicated code across a project | Done | Code Health extension, Duplicates |
| Identify potentially unused code and unreachable paths | Partial | Files nothing imports (Architecture, Unused); not functions or unreachable paths |
| Detect suspicious or circular dependencies | Partial | Circular dependencies: Architecture; suspicious ones: Code Health licences and audits |
| Identify overly complex functions and modules | Done | Code Health extension, Complexity, by function and by file |
| Detect code smells using configurable rules | Partial | Search by syntax tree keeps rules that flag what a pattern matches; no smell catalogue |
| Analyse project complexity and dependency health | Done | Code Health: complexity, licences, `cargo audit`/`npm audit`, outdated dependencies |
| Identify potential performance bottlenecks through static analysis | Missing |  |
| Identify common security weaknesses using local rule sets | Done | Code Health: Security (injection, XSS, unsafe C calls, Rust unsafe), Secrets, `cargo audit`, `npm audit` |
| Explain each finding through source locations, rules and evidence | Partial | Each finding links to its place and says what it found; rules aren't shown for every kind |
| Suppress, configure and review findings at project level | Done | Code Health: `.coiman/health.toml` leaves paths out and allows findings with why; the Gates tab lists them |

### Project structure analysis

| Item | Status | Note |
|---|---|---|
| Detect architectural patterns from source structure and dependencies | Missing |  |
| Explain relationships between classes, modules and packages | Partial | Module graph; type and call hierarchies through LSP |
| Generate architecture documentation from source code and project metadata | Partial | SVG, Mermaid and PlantUML export of the graphs |
| Generate diagrams from detected symbols and dependencies | Done | Architecture and Class Diagram extensions |
| Track architecture changes between revisions | Done | Architecture: Changes Since: imports, cycles and files, through git |
| Show the impact of changing a symbol, module or public interface | Partial | Affected tests and modules (Impact), references through LSP |

## 2. Architecture and dependency analysis

### Visual architecture

| Item | Status | Note |
|---|---|---|
| Interactive class diagrams | Done | Class Diagram extension: the project or the file in front; zoom, find, pick, open |
| UML class diagrams | Done | Class Diagram extension: from the code of 13 languages, exported as SVG, Mermaid or PlantUML |
| UML sequence diagrams | Done | Of the function at the cursor, from the code of 9 languages; calls followed by name |
| UML activity diagrams | Done | Of the function at the cursor, from the code of 9 languages |
| UML component diagrams | Done | Architecture extension: packages or folders, what each provides and requires; Mermaid and PlantUML |
| Package dependency diagrams | Done | Architecture, Folders |
| Module dependency graphs | Done | 8 languages |
| Project architecture visualisation | Done |  |
| Automatic diagram generation from source code | Done | Dependency graphs |
| Export diagrams to SVG and PNG | Partial | SVG and Mermaid; no PNG |
| Navigate from diagram elements to source code | Done | Double click opens the file |

### Dependency analysis

| Item | Status | Note |
|---|---|---|
| Visualise dependencies between modules | Done |  |
| Detect circular dependencies | Done | Cycles tab |
| Identify highly coupled modules | Done | Most used, fan-in and fan-out |
| Identify isolated modules | Done | Unused tab |
| Analyse dependency direction | Done | Layered graph |
| Detect architectural violations | Done | Architecture: Check Rules, against layers and rules in `.coiman/architecture.toml` |
| Track dependency changes between commits | Done | Code Health, Dependencies: Changes since a commit, tag or branch, from each lockfile through git |
| Identify unused dependencies | Done | Code Health, Dependencies: crates (Cargo.toml) and npm packages (package.json) the code never uses |
| Show transitive dependency trees | Partial | Maven dependency tree; Cargo crates in the project tree |
| Compare dependency versions | Partial | The version locked and the newest, side by side in Code Health's Dependencies |
| Detect outdated dependencies | Done | Code Health, Dependencies: Check for updates (`cargo update --dry-run`, `npm outdated`, `pip list --outdated`) |

### Code impact analysis

| Item | Status | Note |
|---|---|---|
| Identify which files depend on a selected class or function | Partial | Per file (Impact); per symbol through LSP references |
| Identify potential breaking changes | Missing |  |
| Show affected tests after a modification | Done | Impact |
| Show affected modules after an API change | Done | Impact |
| Analyse call chains | Done | Call hierarchy (LSP) |
| Visualise execution paths | Missing |  |
| Estimate the impact of removing a symbol | Partial | References |

## 3. Advanced debugging and performance analysis

### Advanced debugging

| Item | Status | Note |
|---|---|---|
| Conditional breakpoints with more advanced expressions | Done | Conditions and hit counts |
| Logpoints | Done |  |
| Data breakpoints | Done | `dataBreakpoint` or gdb's `watch -location` |
| Function breakpoints | Done |  |
| Exception breakpoints | Done | Adapter's filters |
| Breakpoint groups | Done | Line and function breakpoints; a group turned on or off at once; kept and exported |
| Breakpoint import and export | Done |  |
| Reverse debugging where supported | Missing |  |
| Execution recording and replay | Missing |  |
| Timeline of executed functions | Missing |  |
| Visualisation of call stacks | Done | Call stack view |
| Thread activity visualisation | Partial | Thread list |
| Better multi-threaded debugging | Partial | Threads, pause and step per thread |
| Remote debugging | Done | Remote Debugging extension: gdb with gdbserver, started over ssh (scp copy optional) or already running |
| Attach to running processes | Done |  |
| Debug multiple processes simultaneously | Missing |  |

### Memory analysis

| Item | Status | Note |
|---|---|---|
| Heap visualisation | Missing |  |
| Allocation tracking | Missing |  |
| Memory usage over time | Missing |  |
| Memory leak detection | Missing |  |
| Object lifetime analysis | Missing |  |
| Stack memory visualisation | Partial | Memory view (hex) |
| Memory snapshots | Missing |  |
| Compare memory snapshots | Missing |  |
| Memory ownership analysis | Missing |  |
| Reference cycle detection | Missing |  |
| Detect excessive allocations | Partial | Python: lines holding 100,000 objects or a tenth of the peak, flagged |

### Performance analysis

| Item | Status | Note |
|---|---|---|
| CPU profiler | Done | py-spy (Python), perf (Linux); profiles from elsewhere too |
| Flame graphs | Done | PROFILE panel: zoom, hottest functions, jump to code |
| Function execution times | Done | The profiler: share and time per function, sampled |
| Function call frequency | Partial | Python (cProfile, exact counts); C, C++ and Rust not yet |
| Allocation profiling | Partial | Python (tracemalloc): memory held per line, and the peak |
| Thread performance analysis | Missing |  |
| I/O performance analysis | Missing |  |
| Performance comparison between executions | Done | PROFILE panel: Compare with the profile before |
| Benchmark history | Done | Benchmarks extension: cargo bench (Criterion, #[bench]), go test -bench |
| Performance regression detection | Done | Benchmarks: slower than a set threshold against the run before |
| Visualise performance changes between commits | Done | Benchmarks: plot over runs by commit; any two runs compared |

## 4. Git and collaboration

### Advanced Git

| Item | Status | Note |
|---|---|---|
| Interactive rebase interface | Done | Git Graph extension: reorder, reword, squash, fixup, drop |
| Cherry-pick interface | Done | Git Graph extension, with revert |
| Merge conflict resolution editor | Done | Merge Conflicts window, per conflict |
| Three-way merge visualisation | Done | Both sides, the base (diff3), and a result to edit |
| Interactive staging by individual lines and sections | Done | Line staging |
| Commit graph visualisation | Done | Git Graph extension, every branch |
| Branch comparison | Done | Git Graph extension: commits each way, files changed |
| Visualise repository history | Done | Git Graph, file history, blame |
| Search through commit history | Done | Git Tools extension: by message, author, file, or a change that adds or removes a text (`-S`, `-G`) |
| Compare arbitrary commits | Partial | Git Graph: a branch or commit against the current branch (commits on each side, files changed) |
| Git worktree management | Done | Git Graph extension: list, add, open, remove, prune |
| Submodule management | Done | Git Tools extension: state, fetch, newest commit, add, remove |
| Git hooks management | Done | Git Tools extension: create, edit, turn off and on, run now |
| Git LFS integration | Missing |  |
| Advanced `.gitignore` editor | Done | Git Tools extension: what each rule hides, why a path is ignored, a rule tried before it's added |

### Collaboration

| Item | Status | Note |
|---|---|---|
| Live collaborative editing | Network |  |
| Collaboration disabled by default, with explicit session creation and invitations | Holds | No collaboration feature, so nothing is shared |
| Clearly show the server or peer endpoint and information shared with participants | Holds | Same |
| Prefer self-hosted and local-network options where practical | Holds | Same |
| Shared cursors | Network |  |
| Shared selections | Network |  |
| Follow another developer's cursor | Network |  |
| Collaborative debugging | Network |  |
| Shared terminals | Network |  |
| Shared development sessions | Network |  |
| Inline comments on code | Done | Code Review: comments on lines, shown above them in the editor, following the code |
| Code review interface | Done | Code Review panel: changes against a base, diffs, comments, replies, verdict, Markdown export |
| Review requests and approvals | Network | Possible through `gh` |
| Integration with GitHub and GitLab | Partial | GitHub through `gh`: publish, Actions runs, logs and re-runs; no GitLab |
| Conflict detection during collaborative editing | Network |  |

## 5. Build systems and dependency management

### Build management

| Item | Status | Note |
|---|---|---|
| Unified build configuration interface | Partial | Run configurations (`launch.toml`) and the Run picker |
| Visual build task editor | Missing |  |
| Build profiles | Partial | Run configurations |
| Debug and release configurations | Partial | Run configurations |
| Custom build pipelines | Missing |  |
| Build dependency graphs | Done | Architecture: Show Build Graph (Cargo, npm/pnpm/yarn, Gradle, Maven) |
| Parallel build monitoring | Partial | Build Insights: `cargo build --timings` with `-j`, live N of M crates, units at once over time, longest units (cargo only) |
| Build output filtering | Partial | Output panel, problem matchers |
| Build history | Done | Run History, Builds (B4) |
| Build failure analysis | Partial | First error, problem matchers, Problems |
| Incremental build information | Partial | Build Insights: Why did it rebuild? (fresh against compiled, each crate's reason from `-v` and the fingerprint log; cargo only) |
| Build cache management | Partial | Build Insights: sizes of Rust, JavaScript, Python, Gradle, Maven and CMake build folders; cleans only through `cargo clean` (others by hand), `npm cache verify` |

### Dependency management

| Item | Status | Note |
|---|---|---|
| Unified dependency manager | Partial | Code Health, Dependencies: Cargo, npm, Poetry, uv, pip together |
| Dependency installation interface | Partial | Maven: search Maven Central and add |
| Dependency removal interface | Done | Remove, through the package manager |
| Dependency update management | Done | Check for updates, Update |
| Dependency vulnerability analysis | Done | Code Health, Audits |
| Dependency licence analysis | Done | Code Health, Licences |
| Dependency conflict detection | Done | Packages pinned at more than one version, and by whom |
| Dependency version comparison | Done | Now, what an update gets, newest; major, minor or patch |
| Lockfile visualisation | Done | Cargo.lock, package-lock.json, poetry.lock, uv.lock as trees |
| Offline dependency management | Missing |  |
| Private package registries | Network |  |
| Show package source and require user-initiated or explicitly approved downloads | Holds | Every install says the command and where it downloads from, and runs on a click |
| Do not run package installation scripts without making execution clear | Holds | Installs run in a terminal you see |
| Preserve offline dependency workflows where supported | Holds | Nothing in Coiman needs the network to build or run |

### Build system support

| Item | Status | Note |
|---|---|---|
| CMake | Done |  |
| Make | Done |  |
| Ninja | Done |  |
| Meson | Partial | Run only |
| Gradle | Partial | Run only |
| Maven | Done |  |
| MSBuild | Partial | Its errors are read; no build view |
| Bazel | Missing |  |
| Webpack | Partial | Through npm scripts |
| Vite | Partial | npm scripts, dev server address found |
| npm | Done |  |
| pnpm | Partial | Run only |
| Yarn | Partial | Run only |
| Poetry | Partial | poetry.lock read; update and remove through it |
| uv | Partial | Its environments are found |
| Pip | Partial | Environments; debugpy install offer |

## 6. Terminal and command-line environment

### Improvements

| Item | Status | Note |
|---|---|---|
| Multiple terminal sessions | Done | Tabs |
| Terminal profiles | Done | Shells found, plus `[[terminal.profiles]]` |
| Custom shell configurations | Done | Shell setting and profiles |
| Persistent terminal sessions | Partial | Shells start again in their folders; running programs don't survive |
| Terminal session restoration | Done | Shells, the active one and the split |
| Split terminal panes | Done | Two side by side |
| Terminal tabs | Done |  |
| Terminal command history | Done | Terminal Commands extension: the commands run in Coiman's shells, and the shells' own history files |
| Command autocomplete | Done | Terminal Commands extension, Ctrl+Space in a shell: commands run before, the project's, and paths |
| Command syntax highlighting | Done | What is typed at a shell's prompt, where the shell doesn't color it itself |
| Command suggestions based on project context | Done | Terminal Commands extension: `package.json` scripts, Makefile targets, `justfile` recipes, Taskfile and Deno tasks, Cargo |
| Environment variable editor | Done | Settings > Terminal: add, change, take away; yours or the project's |
| Environment profile management | Partial | `[env]` for the user and per project, with an editor in Settings; no named profiles |
| SSH terminal integration | Partial | Terminal: New SSH Terminal..., hosts from `~/.ssh/config` |
| Remote shell support | Missing |  |
| Task automation through terminal commands | Partial | Run configurations |
| Terminal output linked to source locations | Done | Ctrl+click `file:line[:col]`; errors also go to Problems |
| Automatic detection of compiler errors in terminal output | Done | Problem matchers |

## 7. Documentation and developer knowledge

| Item | Status | Note |
|---|---|---|
| Documentation browser | Partial | Project Docs: the project's own documents, with their headings; not library docs |
| Documentation search | Done | Find in Files' Doc switch: doc files and doc comments |
| Documentation generation | Partial | Doc comment templates |
| API documentation generation | Done | API Docs: cargo doc, pydoc or javadoc through approved programs, or a page from doc comments with no tool |
| Automatic documentation updates | Missing |  |
| Project documentation index | Done | Project Docs: Show Index |
| Documentation relationship graphs | Done | Project Docs: Show Link Graph, broken links, documents nothing links to |
| Documentation coverage analysis | Partial | What lacks a doc comment is listed, not given as a share |
| Detect outdated documentation | Done | Project Docs: documents older than the files they name, from git |
| Detect undocumented public APIs | Done | Code Health, Undocumented: Rust, Go, Python, JavaScript, TypeScript |
| Preview documentation for different formats | Partial | Markdown (with math), SVG, Mermaid, PlantUML |
| Markdown documentation workspace | Partial | Preview (math, alerts, footnotes, task boxes that tick in the text, folding details), outline in step with it; no editing in the preview itself |
| Mermaid diagram preview | Done |  |
| PlantUML integration | Done | Markdown blocks and .puml files, drawn by the user's PlantUML |
| LaTeX preview and editing | Partial | Formulas only, in the Markdown preview (`$…$`, `$$…$$`, math blocks) as KaTeX sets them; `.tex` documents have no preview, and editing is plain text |
| Documentation templates | Partial | Doc comment templates |
| Generate documentation from code comments | Done | API Docs: one Markdown page from Rust, Python, JavaScript, TypeScript, Java, C and C++ doc comments, linking to the code; saved as docs/API.md |
| Generate dependency documentation | Done | API Docs: Cargo.lock, package.json, requirements.txt, pyproject.toml, with versions and licences from what is installed (offline); not Go, Maven or Gradle |
| Generate architecture reports | Partial | SVG and Mermaid export |

## 8. Web development

### Frontend

| Item | Status | Note |
|---|---|---|
| Integrated browser developer tools | Partial | Page console; in the editor's page preview (Windows) the engine's own tools |
| DOM inspector | Partial | In the editor's page preview (Windows), the engine's own tools (F12) |
| CSS inspector | Partial | In the editor's page preview (Windows), the engine's own tools (F12) |
| Live CSS editing | Partial | Live preview reloads on edit |
| Responsive design preview | Partial | Device sizes in the preview |
| Device viewport presets | Partial |  |
| Network request inspector | Partial | In the editor's page preview (Windows), the engine's own tools (F12); the page reaches only this computer |
| Browser console | Done | Page console |
| JavaScript performance profiling | Partial | In the editor's page preview (Windows), the engine's own tools (F12) |
| Accessibility inspection | Partial | In the editor's page preview (Windows), the engine's own tools (F12) |
| Visual component tree | Missing |  |
| React component inspection | Missing |  |
| Vue component inspection | Missing |  |
| Angular component inspection | Missing |  |
| Hot module replacement management | Missing |  |

### Backend

| Item | Status | Note |
|---|---|---|
| HTTP request client | Done | HTTP Client extension: `.http` files sent through curl |
| REST API testing environment | Done | `.http` files, environments, history |
| GraphQL explorer | Done | Web Extras: a schema from a file or by introspection through curl, types and search, queries with variables and headers, skeletons, history without secrets |
| WebSocket client | Done | Web Extras: through Node 22 or later, or Python 3; text and bytes, time and direction of each message |
| API endpoint explorer | Done | Endpoints by tag, each opening as a `.http` request |
| OpenAPI specification viewer | Done | OpenAPI extension: endpoints, models, examples |
| API documentation generation | Partial | API Docs documents the code (cargo doc, pydoc, javadoc, doc comments); no page of HTTP endpoints from the routes in the code |
| Request history | Done | The last 30 responses of each `.http` file |
| Environment-based API configurations | Done | http-client.env.json and private, VS Code's settings |
| Authentication token management | Done | Named responses' values (`{{login.response.body.$.token}}`) |
| API response comparison | Done | Compare two responses from the history |

## 9. Database development

| Item | Status | Note |
|---|---|---|
| Database connection manager | Done | SQLite files; Connect for PostgreSQL and MySQL, with recent connections |
| SQL editor | Done | `.sql` files run from the editor |
| SQL syntax highlighting and completion | Partial | Highlighting; no completion |
| Query execution | Done |  |
| Query result viewer | Done |  |
| Table data editor | Partial | Through SQL statements |
| Database schema visualisation | Done | Tables, views, columns, keys |
| ER diagrams | Done | SQL Databases extension: the tables in the graph window; SVG, Mermaid and PlantUML export |
| Foreign key visualisation | Done | Lines from each key to its table |
| Index inspection | Done | Each table's indexes, unique and partial marked |
| Query execution plans | Done | Explain: `EXPLAIN QUERY PLAN` as a tree |
| Query performance analysis | Partial | Time per statement; full scans and temporary sorts flagged |
| Database migration management | Partial | SQL Databases, Migrations: sqlx, Diesel, Alembic and Flyway migrations, with which ran or failed; running them is the tool's |
| Schema comparison | Done | SQL Databases, Compare…: tables, columns, keys and indexes, with the SQL that makes one like the other |
| Database backup and restore | Done | SQL Databases: Back up and Restore, through each database's own tools |
| Multiple database connections | Partial | Named connections kept (SQLite files, PostgreSQL, MySQL); one open per window |
| Connection profiles | Done | Recent connections with names of their own (no passwords) |
| Support for SQLite | Done | SQL Databases extension |
| Support for PostgreSQL | Done | SQL Databases extension, through psql |
| Support for MySQL and MariaDB | Done | Through the `mariadb` or `mysql` client |
| Support for Microsoft SQL Server | Done | Through sqlcmd; LocalDB by name |
| Support for MongoDB | Done | MongoDB extension, through mongosh |
| Redis browser | Done | Redis extension, through redis-cli: keys, values, TTL, console |

## 10. Data science and machine learning

| Item | Status | Note |
|---|---|---|
| Interactive notebook editor | Done | .ipynb as cells: edit, run, outputs, save |
| Jupyter notebook support | Done | .ipynb with a Python kernel through jupyter_client |
| Python notebook execution | Done | Cells run in a Python kernel; plots shown |
| R notebook support | Missing | R REPL |
| Julia notebook support | Missing | Julia REPL |
| Interactive variable explorer | Partial | Debugger variables |
| DataFrame viewer | Done | Data Viewers extension: CSV and TSV; Parquet through your own Python; pickles only after a warning |
| Matrix viewer | Done | Data Viewers extension: .npy and .npz, slices, heat map |
| Interactive plots | Partial | Data Viewers extension: line, bar, scatter and histogram of chosen columns, redrawn from a form; no hovering, zooming or panning |
| Plot history | Done | Data Viewers extension: saved PNG and SVG pictures, newest first, two compared; pictures shown only inline (plt.show) aren't seen |
| Dataset preview | Done | CSV and TSV tables |
| CSV data analysis | Partial | Table view, column colours |
| SQL data exploration | Done | SQLite |
| Environment and package management | Partial | Python environments |
| Virtual environment comparison | Missing |  |
| GPU monitoring | Missing |  |
| CUDA debugging | Missing |  |
| Machine learning experiment tracking | Missing |  |
| Model visualisation | Missing |  |
| Tensor inspection | Missing |  |
| Training metrics dashboard | Missing |  |
| Model performance comparison | Missing |  |

## 11. Systems programming and embedded development

### New features

| Item | Status | Note |
|---|---|---|
| Embedded development profiles | Missing |  |
| Cross-compilation configuration | Missing |  |
| Toolchain manager | Partial | MinGW and build tools found, installs offered |
| Compiler configuration interface | Partial | Compile databases |
| Linker configuration | Missing |  |
| Assembly language support improvements | Partial | Disassembly view |
| Assembly-level debugging | Partial | Disassembly while debugging |
| Register visualisation | Partial | Registers in the debugger |
| Peripheral register inspection | Missing |  |
| Hardware debugging integration | Missing |  |
| GDB integration | Done |  |
| OpenOCD integration | Missing |  |
| Serial monitor | Done | Serial Monitor extension: text, hex, plot, send, log |
| UART communication tools | Missing |  |
| I2C inspection | Missing |  |
| SPI inspection | Missing |  |
| Firmware flashing interface | Missing |  |
| Microcontroller project templates | Missing |  |
| PlatformIO integration | Missing |  |
| Arduino development support | Missing |  |
| ESP-IDF integration | Missing |  |
| Memory map visualisation | Done | Binary Size extension, Memory: regions from memory.x, a linker script or a GNU map, and what sits in each |
| Binary size analysis | Done | Binary Size extension: groups, symbols, sections, flash and RAM, changes |
| Firmware section analysis | Done | Binary Size extension, Memory: each section's run and load addresses, size and kind |

## 12. Game development

### New features

| Item | Status | Note |
|---|---|---|
| Game project templates | Missing |  |
| Game asset browser | Partial | File Manager and image viewer |
| Sprite viewer | Partial | Image viewer |
| Texture viewer | Partial | Image viewer |
| Animation preview | Partial | Animated GIF and WebP |
| Audio asset preview | Missing |  |
| Shader editor | Done | GLSL, HLSL and WGSL colored; Shaders extension: Preview: Shader draws fragment shaders live |
| Shader compilation and diagnostics | Partial | Shaders extension: GLSL by the graphics driver and WGSL by naga while typing; HLSL needs dxc |
| GPU debugging integration | Missing |  |
| Scene file inspection | Missing |  |
| Game resource dependency analysis | Missing |  |
| Physics debugging visualisation | Missing |  |
| Game performance profiling | Missing |  |
| Frame time analysis | Missing |  |
| FPS monitoring | Missing |  |
| Engine integration | Missing |  |
| Godot integration | Partial | Godot language server |
| Unity project support | Missing | C# editing only |
| Unreal Engine project support | Missing | C++ editing only |
| OpenGL development tools | Missing |  |
| Vulkan development tools | Missing |  |

## 13. Mobile development

### New features

| Item | Status | Note |
|---|---|---|
| Android project support | Partial | Android folders in the project tree |
| Android SDK management | Missing |  |
| Android emulator integration | Missing |  |
| Android device manager | Partial | Android extension: devices listed with their state; no emulators started |
| ADB terminal integration | Done | adb shell per device, in a terminal |
| APK inspection | Missing |  |
| APK build and signing | Missing |  |
| Android logcat viewer | Done | Android extension: live, by level, text and app; project frames as links |
| Gradle Android integration | Missing |  |
| Flutter development support | Done | Run, stack traces |
| Dart language tools | Done |  |
| iOS project support where the host platform allows it | Missing |  |
| Mobile device preview | Partial | Device sizes in the web preview |
| Responsive layout inspection | Partial | Same |
| Mobile application debugging | Partial | Flutter run |

## 14. DevOps, containers and cloud development

| Item | Status | Note |
|---|---|---|
| Docker integration | Done | Docker extension over the `docker` program; run rule for a Dockerfile |
| Container management | Done | Start, stop, restart, remove, logs |
| Container image inspection | Partial | Images listed with size and age, removed; layers not shown |
| Dockerfile editor and diagnostics | Partial | Editing and run; no diagnostics |
| Docker Compose management | Done | Services with status and ports; up, down, build, logs |
| Container terminal | Done | Shell into a running container, in a terminal |
| Container debugging | Missing |  |
| Kubernetes integration | Missing |  |
| Kubernetes resource explorer | Missing |  |
| YAML validation for Kubernetes | Done | Infrastructure Files extension, offline while typing: apiVersion and kind against a table of built-in kinds, metadata.name, untagged or :latest images, missing limits (hint), duplicate keys, YAML syntax and indentation, Service selectors matching no workload in the folder. No schema of every field, no custom resources |
| Helm chart support | Partial | Values the templates use but values.yaml lacks, and values set but unused; Chart.yaml checked; `helm lint` and `helm template` when approved. Templates aren't rendered by Coiman itself; values through `with`/`range` aren't followed |
| Terraform integration | Partial | `.tf` read per folder: undeclared `var`/`local`/`module`/`data`/resource references, unused variables, unclosed blocks and strings; `terraform fmt -check` and `terraform validate` when approved. No `init`, `plan` or `apply` (they reach the network), no provider schemas |
| Infrastructure dependency graphs | Done | Kubernetes objects by selectors, ConfigMap/Secret/claim refs, Ingress backends; Terraform resources, data, modules and outputs by references |
| Ansible support | Partial | Playbooks and roles: unknown play keys, unnamed tasks, includes, imports and roles that aren't there, variables set nowhere in the folder (hint); `ansible-lint` when approved. No running of playbooks, no module argument checks |
| CI/CD pipeline editor | Missing |  |
| GitHub Actions integration | Done | GitHub Actions extension through `gh`: runs, jobs, failed log, re-run, step in its workflow |
| GitLab CI integration | Missing |  |
| Pipeline execution history | Partial | GitHub Actions runs, jobs and failed logs through `gh` |
| Deployment configuration | Missing |  |
| Cloud resource explorer | Network |  |
| Remote development environments | Missing |  |
| SSH project access | Partial | Remote over SSH extension: a mirror; saves, deletes and renames go back |
| Development containers | Missing |  |
| Cloud workspace management | Network |  |
| Cloud workspace features are optional and require explicit connection and data-transfer consent | Holds | No cloud workspaces |

## 15. Testing and quality assurance

### Improvements

| Item | Status | Note |
|---|---|---|
| Unified test explorer | Done | Testing view, every language |
| Test execution timeline | Done | Testing view, Timeline: bars by time, in run order |
| Test history | Done | Run History (B4) |
| Test comparison between runs | Done | Run History: broke, fixed, slower (B4) |
| Flaky test detection | Done | Run History, Flaky (B4) |
| Automatic test reruns | Partial | Run the failed ones again, by hand, for Cargo (B4) |
| Test dependency visualisation | Partial | Impact lists the tests a file reaches |
| Test coverage heatmaps | Partial | Coverage in the gutter |
| Branch coverage | Partial | Read, not shown |
| Mutation testing | Done | Testing Extras: cargo-mutants, mutmut, Stryker; survivors listed and noted on their lines |
| Property-based testing integration | Done | Testing Extras: proptest, quickcheck, Hypothesis; run one, the failing example it shrank to |
| Fuzz testing integration | Done | Testing Extras: cargo-fuzz, Atheris; crash inputs in hex and text, run again |
| Snapshot testing | Partial | insta reviewed in the app; Jest and Vitest updated with `-u` |
| Visual regression testing | Missing |  |
| API testing | Done | HTTP Client: `# @assert` lines, Run all with a summary |
| Load testing | Done | Web Extras: k6, oha, hey, ab or wrk you have; results kept and compared; k6 scripts written |
| Stress testing | Done | Web Extras: the load goes up in steps and stops when errors pass a limit |
| Security testing | Missing |  |
| Test environment profiles | Partial | Testing Extras: `.coiman/test-environments.toml`, chosen per run of its panel; the Testing view's own runs don't use them |
| Parallel test execution management | Done | At once, for every runner that can be told; Cargo through RUST_TEST_THREADS / NEXTEST_TEST_THREADS |
| Test failure analysis | Partial | Failure place, message, Problems, failing streaks |

## 16. Security and code quality

### A more complete security environment could include

| Item | Status | Note |
|---|---|---|
| Static application security testing | Partial | Likely problems, Clang-Tidy, secrets |
| Dependency vulnerability scanning | Done | Code Health, Audits |
| Secret detection | Done | Code Health, Secrets |
| Hardcoded credential detection | Done | Same |
| Licence compliance | Partial | Licence report; no policy to check against |
| Security-focused code review | Missing |  |
| Common vulnerability pattern detection | Partial | Code Health, Security: injection, XSS, unsafe C calls, Rust unsafe, line by line |
| SQL injection detection | Done | Code Health, Security: SQL put together from strings, in 10 languages |
| Cross-site scripting detection | Done | Code Health, Security: HTML made from data (DOM, React, Vue, Svelte, Angular, Django, Flask, Jinja, PHP) |
| Unsafe memory operation detection | Done | Code Health, Security: `gets`, `strcpy`, `strcat`, `sprintf`, `scanf("%s")`; Rust `unsafe` without a SAFETY note |
| Buffer overflow detection | Partial | The C calls that can write past a buffer; no analysis of sizes |
| Race condition detection | Missing |  |
| Security audit reports | Partial | Code Health |
| Code quality dashboards | Partial | Code Health |
| Technical debt tracking | Done | Code Health, Debt: TODO, FIXME, HACK and XXX notes by area and age (git blame), and when they were written |
| Complexity analysis | Done | Code Health, Complexity |
| Maintainability analysis | Partial | Complexity, duplicates |
| Code duplication analysis | Done | Code Health, Duplicates |
| Configurable quality gates | Done | Code Health, Gates: the most of each check a project accepts, pass or fail |

## 17. Accessibility and user experience

### Improvements

| Item | Status | Note |
|---|---|---|
| Full screen reader support | Partial | AccessKit is wired in; not checked with a reader |
| Keyboard-only navigation | Partial | Commands and shortcuts for most things |
| Accessibility audit of all interface components | Missing |  |
| High contrast themes | Done | Coiman High Contrast (dark and light), GitHub's |
| Custom colour palettes | Done | Themes, VS Code themes |
| Per-language editor layouts | Missing |  |
| Per-project interface profiles | Partial | Folder settings |
| Custom panel layouts | Done | Panel bottom, right or in a window; side bar left or right |
| Save and restore workspace layouts | Done | Kept per project; Reset Layout |
| Customisable toolbars | Missing |  |
| Command palette extensions | Done | Plugin commands |
| Advanced keybinding editor | Done |  |
| Context-sensitive shortcuts | Done | Editor-only and Explorer-only keys |
| Mouse gesture support | Missing |  |
| Custom editor rulers | Done |  |
| Customisable minimap | Partial | `editor.minimap`, on or off, in syntax colors |
| Better font rendering | Partial |  |
| Ligature configuration | Done | On or off, and ligatures left out (`editor.font_ligatures_off`) |
| Font fallback configuration | Partial | Fallback fonts exist; not configurable |
| Multi-monitor workspace support | Partial | Terminal in its own window |

## 18. Remote development and distributed workflows

### New features

| Item | Status | Note |
|---|---|---|
| SSH remote development | Partial | A remote folder mirrored here, saves sent back, an ssh terminal; builds run here |
| Remote connections require explicit configuration and approval | Holds | Remote folders and terminals start from Open Remote Folder or an SSH host you choose |
| Display the destination host and explain which files or commands are accessed remotely | Holds | The host is in the title and the status bar; commands are logged |
| Never silently synchronise project files or credentials | Holds | A remote folder's mirror sends only what you save in it; credentials stay with ssh |
| Remote project explorer | Done | The mirror in the Explorer; saves, deletes and renames go there |
| Remote terminal | Done | Remote: Open Terminal There, in the remote folder; ssh terminals to `~/.ssh/config` hosts |
| Remote LSP execution | Partial | Language servers run here, on the copy; not on the remote machine |
| Remote debugging | Done | See Debugging: gdbserver over ssh |
| Remote build execution | Done | Remote: Run Command There; its errors go to Problems on the files here |
| Remote test execution | Missing |  |
| Remote file synchronisation | Partial | Saves go up; Download Folder Again comes down |
| Remote workspace profiles | Missing |  |
| Remote environment configuration | Missing |  |
| Container-based development environments | Missing |  |
| Cloud development workspaces | Network |  |
| Remote sessions must be started explicitly and show the remote destination and data flow | Holds | Same |
| Connection management | Partial | Hosts read from `~/.ssh/config`; no editor |
| Remote session recovery | Missing |  |
| Remote performance monitoring | Missing |  |

## 19. Plugin ecosystem

### Improvements

| Item | Status | Note |
|---|---|---|
| Public plugin SDK | Done | `coiman-plugin` |
| Plugin development templates | Done | Plugins: New Plugin..., three templates that build as they are |
| Plugin documentation generator | Done | `coiman-plugin docs`, from plugin.toml |
| Plugin API versioning | Done | Plugin API 0.7; a plugin built for an older one is stopped with the reason, and one that comes with Coiman offers Update… |
| Plugin compatibility checker | Done | Same |
| Plugin dependency management | Partial | Lockfile |
| Plugin debugging tools | Partial | Dev mode, each plugin's log, `coiman-plugin test` saying what was shown instead; no stepping |
| Plugin profiling | Done | Extensions view: each plugin's calls, average and slowest time |
| Plugin sandbox inspection | Partial | Permissions shown |
| Plugin test framework | Done | `coiman-plugin test`: tests.toml run in a plugin host with no window |
| Plugin marketplace interface | Done | Extensions view: Coiman's extensions and packs, and registries |
| Marketplace access only on explicit user action, with no automatic refresh or update checks | Holds | Registries are reached only when used; nothing checks by itself (see 0.3) |
| Show publisher, requested permissions and external processes before installation | Partial | Coiman's extensions: publisher, signature, permissions and programs before installing |
| Do not grant plugins network access by default | Holds | WebAssembly plugins have no network; programs are approved one by one; VS Code extensions' code doesn't run |
| Plugin ratings and reviews | Missing | Open VSX ratings were shown by the marketplace, now on the `vscode-extensions` branch |
| Plugin categories and tags | Partial | Coiman's own extensions grouped by pack |
| Plugin update notifications | Done | Check for plugin updates |
| Plugin changelogs | Missing | Open VSX changelogs were in the marketplace, now on the `vscode-extensions` branch |
| Plugin rollback | Done | Extensions view, Roll back: the version an update replaced, with its grants, checked against its hashes |
| Plugin installation profiles | Done | Packs install a kind of work's extensions together |
| Workspace-specific plugin configurations | Partial | A project's `.coiman/settings.toml` sets its own packs |
| Plugin discovery through the command palette | Partial | Plugin commands are in the palette; installing isn't |
| Plugin development mode with automatic reload | Done | Plugins: Start Dev Mode: build, load, rebuild on save |

## 20. Workspace and project management

### Potential additions

| Item | Status | Note |
|---|---|---|
| Multi-root workspaces | Partial | More folders: Explorer, Quick Open, Find in Files, `.code-workspace`, Git by a picker; Run and language servers for the project's folder |
| Workspace profiles | Partial | Folder settings |
| Project templates | Partial | Sample projects, Maven archetypes, file templates |
| Project scaffolding | Partial | Same |
| Project initialisation wizard | Partial | Sample Project, Git init and clone |
| Project configuration editor | Done | Settings, This folder |
| Workspace-specific environment variables | Done | `[env]` in `.coiman/settings.toml` |
| Workspace task management | Partial | Run configurations |
| Workspace dependency overview | Partial | Code Health, Licences |
| Workspace health dashboard | Partial | Code Health |
| Project metadata editor | Done | Project Metadata extension: Cargo.toml, package.json, pyproject.toml |
| Project migration tools | Partial | Database migrations listed with which ran (SQL Databases) |
| Project backup and restore | Done | Local history (per file); Project Snapshots (the whole folder) |
| Project snapshots | Done | Project Snapshots extension, kept outside the project |
| Project comparison | Done | Project Snapshots: now, snapshots or another folder, file by file |
| Project-specific keybindings | Done | `.coiman/keybindings.toml` over the user's |
| Project-specific themes | Partial | Folder settings |

## 21. Experimental and differentiating features

### Developer Workspace Intelligence

| Item | Status | Note |
|---|---|---|
| Detect the type of project automatically | Done | Run, Testing, language Doctor |
| Identify the tools required by the project | Done | Language Doctor |
| Recommend missing development tools | Done | Install offers |
| Detect incorrect project configurations | Partial | Settings and `launch.toml` problems |
| Identify outdated project conventions | Done | Project Status: old Rust editions, `extern crate`, `try!`, `setup.py` alone, old Python and Node.js floors, npm lockfile 1, `.eslintrc`, Java 8, Gradle `compile`, CI services that are gone; version table dated |
| Suggest improvements to project structure | Done | Project Status: missing README, LICENSE, `.gitignore`, `.editorconfig`; tests; very large files and folders; code at the top; build output in git; dismissable per project |
| Monitor project health | Partial | Code Health |
| Generate a project overview | Done | Project: Generate Overview (Markdown with its preview) |
| Provide a unified project status dashboard | Partial | Project Status: git branch, ahead/behind, changes, last commit, languages, findings; read again on save. The editor's problems and other extensions' panels can't be reached from an extension, so they are named, not shown |

### Code visualisation

| Item | Status | Note |
|---|---|---|
| Execution flow visualisation | Partial | A function's flowchart (ifs, loops, returns) from its code; not from a run |
| Memory layout visualisation | Missing |  |
| Object relationship visualisation | Missing |  |
| Data flow diagrams | Partial | Inside the function at the cursor; not across the project |
| Function call graphs | Partial | Call hierarchy |
| Real-time variable visualisation | Missing |  |
| Algorithm visualisation | Missing |  |
| Interactive recursion visualisation | Missing |  |
| Concurrency visualisation | Missing |  |

### Advanced editor concepts

| Item | Status | Note |
|---|---|---|
| Structural code editing | Done |  |
| Semantic navigation across languages | Partial | LSP, per language |
| Cross-language symbol references | Missing |  |
| Intelligent code transformations | Partial | Code actions, refactorings through LSP |
| Visual refactoring | Missing |  |
| Interactive AST explorer | Partial | Find by Syntax Tree |
| Query editor for syntax trees | Done | Find by Syntax Tree |
| Custom language grammar support | Partial | Language profiles and registry |
| Custom language server profiles | Done | Server paths, extension servers |

### Development productivity

| Item | Status | Note |
|---|---|---|
| Personal productivity dashboard | Partial | The session statistics page; no charts |
| Coding session statistics stored locally | Done | Project: Show Session Statistics; `activity.json` |
| Project activity timeline | Partial | Local history timeline, per file |
| Time spent per project | Done | Active time per project and day |
| Task and issue integration | Missing |  |
| Personal snippets library | Done | Snippets |
| Reusable project workflows | Partial | Run configurations |
| Automated project setup | Partial | Tool install offers |
| Command sequences | Done | Terminal Commands: routines, steps run in order, stopping at a failure |
| Custom development routines | Done | Terminal Commands: `.coiman/routines.toml`, routines that call each other |

## 22. Operational reliability and developer protection

Added on 2026-11-29. All of it on this computer: nothing sent, nothing running by itself.

### Project environment diagnostics

| Item | Status | Note |
|---|---|---|
| Environment health check | Partial | Language Doctor, for the active file's language; not the whole project at once |
| Environment drift detection | Missing |  |
| Missing tool detection | Partial | Language Doctor and Run say what is missing; versions a project asks for aren't compared |
| Configuration validation | Partial | Infrastructure files, test environments and run configurations; not every tool's |
| Environment comparison | Missing |  |

### Data integrity and recovery

| Item | Status | Note |
|---|---|---|
| Workspace integrity check | Partial | Open files changed or removed by others are said; Project Snapshots compare the folder |
| Backup verification | Missing |  |
| Recovery history | Partial | Local History per file, Project Snapshots, unsaved work kept between sessions; not in one place |
| Interrupted operation recovery | Done | Copies, moves, deletes and Replace in Files keep a note while they run; the next start says what was done and offers to finish it or put it back. Project Snapshots does the same for a restore |
| Safe file operations | Done | Copies never overwrite, moves refuse taken names and stay whole when a file is in use, deletes go to the Recycle Bin, and all but copies are undone |

### Reproducible development

| Item | Status | Note |
|---|---|---|
| Build environment fingerprint | Missing |  |
| Reproducible build check | Missing |  |
| Dependency integrity verification | Missing |  |
| Build provenance | Partial | Run History keeps builds, with their time and result; not tools and versions |
| Environment export | Missing |  |

### Execution transparency

| Item | Status | Note |
|---|---|---|
| Execution history | Partial | Terminal Commands' history, Run History, and each extension's log of the programs it started; not in one place |
| Execution preview | Partial | Some actions show their command first; not all |
| Process monitor | Missing |  |
| Resource limits | Partial | Extensions have memory and time limits; programs run don't |
| Child process tracking | Missing |  |

### Project compatibility

| Item | Status | Note |
|---|---|---|
| Platform compatibility check | Missing |  |
| Architecture compatibility | Missing |  |
| Path compatibility | Missing |  |
| Case sensitivity check | Missing |  |
| Portability report | Missing |  |

## 23. Trust in what is opened and run

Sections 23 to 33 were added on 2026-11-29 from research into what developers lose work, time and
secrets to, each item checked against the code that day. **Why** says where it came from.

**Why:** malware now hides in characters that don't show, in a project's own settings files that
run on opening, in packages' install scripts, and in package names an AI made up
([GlassWorm](https://labs.cloudsecurityalliance.org/research/csa-research-note-glassworm-supply-chain-developer-toolchain/),
[tasks and lifecycle scripts](https://opensourcemalware.com/blog/how-malware-abuses-npm-lifecycle-scripts-and-vs-code-tasks),
[made-up packages](https://labs.cloudsecurityalliance.org/research-rb/csa-research-note-slopsquatting-ai-coding-assistant-supply-c/)).
The EU's Cyber Resilience Act has its reporting duties
[in force](https://www.traverssmith.com/knowledge/knowledge-container/the-eu-cyber-resilience-acts-vulnerability-and-incident-reporting-requirements-are-now-live/)
for makers of products sold there; software given away without earning from it is mostly outside it.

| Item | Status | Note |
|---|---|---|
| Characters that hide | Done | Bidi controls, invisible and private use characters, and stray variation selectors, in open files |
| Look-alike letters in names | Missing | A Cyrillic `a` in an identifier |
| Hidden characters across the project and in diffs | Missing | Open files only |
| What this project can run, before trusting it | Done | A list beside the trust question, from the files known to run programs; installed packages aren't looked into |
| Package install scripts shown before installing | Missing |  |
| Package names checked before installing | Missing | Whether it exists, how old, how close to a known one; asked on a click |
| Just-published versions held back | Missing | A day or more; [pnpm does since version 11](https://pnpm.io/supply-chain-security) |
| Lockfile changes reviewed | Partial | Code Health, Dependencies: changes since a commit; no warning for a changed source or hash |
| Warning before pasting commands | Done | Lines that would run by themselves, and characters that don't show |
| Secrets kept out of what is shared | Missing | Copies, attachments, agents and snapshots aren't checked |
| Files agents may never read | Missing | Nothing of Coiman's; the agent program's own rules apply |
| Bill of materials (CycloneDX, SPDX) | Missing |  |
| Signatures of what is built | Missing | Extensions are signed; a project's own builds aren't |
| Security contact and support dates | Missing | `SECURITY.md`, and how long each version is supported |

## 24. Work that is never lost

**Why:** the sound way to save is a new file, flushed, put in the old one's place, with its
permissions and links kept ([an implementation](https://docs.rs/par-term-config/0.14.1/src/par_term_config/atomic_save.rs.html));
doing only part of it breaks network drives
([Sublime Text](https://forum.sublimetext.com/t/annoying-problem-with-saving/13525)).

| Item | Status | Note |
|---|---|---|
| Saving survives a crash or a full disk | Done | The whole text is kept until the file is whole, and offered back on the next start; written in place, not swapped in one step |
| Save checks the file wasn't changed meanwhile | Done | Looked at again when saving; the save stops and asks |
| Links, permissions and hidden flags kept | Done | Written in place, so they stay; to be kept by any safer way of saving |
| Saving to slow, locked or lost drives | Partial | The error is said and the text stays; no retry |
| Characters an encoding can't hold | Done | Saving refuses rather than lose them |
| Undo that survives closing the file | Missing | Local History keeps saved versions |
| Undo of moves, renames and deletes | Done | Since the folder was opened; deletes not on macOS, whose Trash can't be asked |
| Git safety net | Missing | Commits no branch reaches any more, and undoing the last Git action |
| Space checked before large work | Missing | Builds, copies and snapshots |
| Settings and sessions that repair themselves | Partial | A broken settings file is said; the last good one isn't offered |

## 25. Attention and understanding

**Why:** understanding code takes about 58% of developers' time and moving around it 24%
([a study of 78 developers](https://soarsmu.github.io/papers/2018/Xia2018ProgramComprehension.pdf));
88% of 1,200 engineers and leaders said switching between tools affects their productivity
([Chainguard](https://www.chainguard.dev/2026-engineering-reality-report)).

| Item | Status | Note |
|---|---|---|
| Where you left off | Partial | Files and cursors come back; not the last failure, the edits in hand or what came next |
| Contexts per task | Missing | Open files, breakpoints, terminals and branch put away and brought back together |
| Notes on code, for yourself | Partial | Bookmarks, Code Review's comments on lines; no plain notes that follow the code |
| Guided tours of the code | Missing | Written in the project, followed step by step |
| Where to start reading | Partial | Generate Overview, Architecture's most used; no reading order |
| Trail of places visited | Partial | Back and forward; no picture of the path |
| The words of this project | Missing | A glossary from names and documents |
| Quiet while typing | Partial | Zen Mode; messages and badges aren't held back |
| Why is this here | Partial | Blame and file history; not joined with the review or issue behind a line |
| Names for what changed most | Missing | Files changed often and together, and who knows them |

## 26. Reading and writing code in every way

**Why:** editors can be used with a screen reader, but much is still said only by sight
([CodeTalk](https://www.microsoft.com/en-us/research/blog/codetalk-rethinking-ide-accessibility));
support for developers with
[dyslexia](https://arxiv.org/html/2511.00706v1) and [ADHD](https://arxiv.org/abs/2506.10598) has been
studied much less.

| Item | Status | Note |
|---|---|---|
| Sounds for errors, breakpoints and results | Missing |  |
| The structure around the cursor, said or listed | Partial | Outline and breadcrumbs; no "where am I" |
| Letter, word and line spacing | Partial | Letters and lines, in the editor; words are not, since code goes by columns |
| Reading line or ruler | Partial | The current line; not a dimmed rest |
| Never colour alone | Partial | Status colours can be swapped for ones told apart (`workbench.color_vision`); not every place has a second sign |
| Colour vision simulation | Missing | Of the theme, and of pages previewed |
| Less motion | Done | Follows its setting and the system's |
| Larger targets | Done | `workbench.touch` |
| Voice control | Missing | The system's own works on named controls only |
| One-handed and sticky shortcuts | Missing |  |
| The interface in other languages | Partial | 24, right-to-left ones too; no native speaker has read eighteen of them, and the extensions' panels are in English |
| Right-to-left text | Done | Shown, edited and mirrored ([RIGHT-TO-LEFT.md](RIGHT-TO-LEFT.md)); no native speaker has checked it |
| Input methods (Chinese, Japanese, Korean) | Partial | In the editor and terminal; not checked with each |

## 27. Light on the computer

**Why:** typing delay differs widely between editors, from milliseconds to hundreds
([measurements](https://danluu.com/term-latency/)), and the makers of the largest still work on it
([JetBrains, 2026](https://blog.jetbrains.com/platform/2026/04/road-to-responsive-ides/)). Few tools say
what they themselves cost.

| Item | Status | Note |
|---|---|---|
| Typing delay measured and shown | Partial | Benchmarks and slow frames in the log; not in the app |
| Memory and processor use by feature | Partial | Language servers and extensions; not the whole |
| Budgets for language servers and tools | Partial | Presets for rust-analyzer; nothing for others |
| Battery mode | Missing | Less background work when unplugged |
| Low memory mode | Missing | A warning, and what can be let go |
| Low disk mode | Missing |  |
| What Coiman keeps on disk, and clearing it | Partial | Build Insights cleans builds; not Coiman's own history and caches |
| Why it was slow | Partial | Slow starts and draws are logged; no report |

## 28. Checking code nobody wrote by hand

**Why:** 66% of developers are frustrated by AI answers that are almost right, and 45% say
fixing them takes longer than writing the code
([Stack Overflow 2025](https://stackoverflow.co/internal/resources/2025-stack-overflow-developer-survey-for-leaders/productivity-paradox/)).
Agents with a developer's rights can be steered by text in a project
([over 30 flaws in AI editors](https://thehackernews.com/2025/12/researchers-uncover-30-flaws-in-ai.html)).

| Item | Status | Note |
|---|---|---|
| Which lines an agent wrote | Missing | Edits are reviewed when made; not marked after |
| Review by risk | Missing | Changes to security, data and settings first |
| Names and calls that don't exist | Partial | Language servers say so; made-up packages aren't looked for |
| Tests that reach the changed lines | Missing | Coverage is per file, not of the change |
| Behaviour before and after | Missing | The same runs on both versions, compared |
| Tests that can't fail | Partial | Mutation testing shows what no test notices; tests without checks aren't listed |
| Copied code and its licence | Missing | Duplicates are found inside the project only |
| Instructions hidden in files | Missing | Text meant for an agent, in comments, documents and names |
| What an agent did, kept | Partial | The chat and its edits; no record of every command and file read |

## 29. Change that stays safe over time

**Why:** a database change that takes the wrong lock stops everyone
([Squawk](https://github.com/sbdchd/squawk) checks PostgreSQL's). The others were chosen from how such
failures happen, without a study behind them.

| Item | Status | Note |
|---|---|---|
| Migrations checked for locks and loss | Missing | Migrations are listed and run in order; not judged |
| Settings the code reads, and which are missing | Missing | Environment variables and configuration keys |
| Feature flags, and the stale ones | Missing |  |
| Dates, time zones and locale mistakes | Missing |  |
| Text encodings and line endings, project-wide | Partial | Per file, with a conversion; no report |
| Personal data in logs | Missing |  |
| Saved data old versions can read | Missing | Formats and schemas compared between versions |
| End of life of languages and tools | Partial | Project Status knows some old floors; no dates |
| Handing a project over | Partial | Generate Overview; not how to build, run and release it, checked |
| Comments that no longer match their code | Missing | Changes that leave them behind were about 1.5 times as likely to [bring in a bug](https://arxiv.org/html/2409.10781v1) |
| Configuration checked against the code | Missing | Mistakes in it are among [the main causes of failures](https://www.netapp.com/atg/publications/publications-an-empirical-study-on-configuration-errors-in-commercial-and-open-source-systems-20115823) |
| Cryptography in use, and the weak or quantum-breakable | Missing | [An inventory first, then what to do about it](https://arxiv.org/pdf/2503.19531) |
| Links and commands in documents that still work | Partial | Project Docs finds broken links between documents; commands aren't tried |

## 30. What people have long asked editors for

**Why:** the requests with the most votes still open on 2026-11-29, from
[VS Code](https://github.com/microsoft/vscode/issues?q=is%3Aissue+is%3Aopen+sort%3Areactions-%2B1-desc),
[Zed](https://github.com/zed-industries/zed/issues?q=is%3Aissue+is%3Aopen+sort%3Areactions-%2B1-desc),
[Helix](https://github.com/helix-editor/helix/issues?q=is%3Aissue+is%3Aopen+sort%3Areactions-%2B1-desc) and
[Neovim](https://github.com/neovim/neovim/issues?q=is%3Aissue+is%3Aopen+sort%3Areactions-%2B1-desc). Votes and the
year asked are in the note. Those in other sections aren't repeated.

| Item | Status | Note |
|---|---|---|
| Interface font size apart from the code's | Done | `workbench.ui_font_size`; the font itself can't be chosen (VS Code 3808, 2015) |
| Mouse shortcuts of one's own | Done | Any button or the wheel, in Keyboard Shortcuts or `keybindings.toml` (VS Code 1938, 2016; Zed 202) |
| Problems in every file, not only open ones | Done | Check every file in Problems, or by itself with a setting; Rust through Cargo (VS Code 1511, 2016) |
| Settings built on other settings files | Done | `extends` (VS Code 1375, 2016) |
| Settings per system | Done | `[windows]`, `[macos]`, `[linux]` (VS Code 1152, 2016) |
| Macros recorded and replayed | Done | Macro: Start Recording and Replay; saved ones by name or key; Vim and Helix modes keep their registers. The find bar's searches aren't recorded (VS Code 1229, 2016) |
| Formatted text in problem messages | Missing | VS Code 1051, 2018 |
| Own settings for a project, not shared | Done | Settings > This folder, only me; kept with your settings (VS Code 1048, 2017) |
| Several projects in one window | Partial | More folders; one project leads (VS Code 948, 2018) |
| Tab groups, named and coloured | Done | Right-click a tab, or the Tabs commands; folded by a click on the name, moved by dragging, kept between runs (VS Code 858, 2020) |
| Tabs down the side | Missing | VS Code 663, 2020 |
| Views in windows of their own | Partial | The terminal and the panel (VS Code 810, 2017; Zed 474 and 298, 2024) |
| Reading inside zip archives | Missing | VS Code 645, 2019 |
| Printing, and PDF | Missing | VS Code 627, 2016 |
| Terminal colours shown in files | Partial | The log view (VS Code 380, 2017) |
| Files picked for a search | Partial | By pattern; not from a picked set (VS Code 359, 2017) |
| Focus that follows the mouse | Missing | VS Code 353, 2020 |
| Smooth scrolling | Done | `editor.smooth_scrolling` (Zed 922, 2023) |
| Jumping to any place by two letters | Missing | Zed 479 and 403 |
| Undo as a tree | Done | Edit: Show Undo Tree; until the file is closed (Zed 127, 2024; Helix 51, 2021) |
| Undo of cursor moves and selections | Missing | Helix 96, 2022 |
| Spelling in comments and text | Done | `editor.spelling`, off at first; English built in, others from the system or Hunspell files (Helix 66, 2024) |
| Saving as administrator when needed | Missing | Zed 152, 2024; Neovim 99, 2020 |
| A switch that turns all network use off | Missing | Nothing connects by itself already (Zed 156 and 172) |
| Shortcuts on keyboards that aren't Latin | Missing | By where the key is (Zed 113, 2024) |
| Elastic tab stops | Missing | Neovim 110, 2014 |
| Jujutsu | Missing | Zed 587, 2024; Helix 50, 2023 |
| Several Git repositories at once | Partial | The folder chosen in Source Control (Zed 109, 2026) |
| Quarto and Org files | Missing | Zed 128 and 110, 2024 |
| A file kept in view, and quick slots | Missing | Pinned tabs, and a few files a key away (Helix 45, 2022) |
| Telemetry only after a yes | Done | There is none (VS Code 1005, 2023) |

## 31. Reading changes

**Why:** in an experiment with 106 developers, defects in the last file of a review were
[64% less likely to be found](https://arxiv.org/pdf/2609.22610); of 1,355 surveyed, only 10.2% think alphabetical
order best and 66% want to choose ([ICSE 2026](https://arxiv.org/pdf/2609.04207)). Merges by structure resolve more
than merges by line, and [miss some real conflicts](https://arxiv.org/pdf/2608.11345), so they need a look.

| Item | Status | Note |
|---|---|---|
| Differences by structure, not by line | Missing | Zed 320, 2024 |
| Moved code shown as moved | Missing |  |
| Spacing left out of differences | Done | In the diff view |
| Order of files in a review | Missing | By what depends on what, or by risk |
| What is reviewed, kept | Partial | Code Review keeps comments and a verdict; not which files were read |
| Merges by structure, offered and checked | Missing | With the program for it, where there is one |
| Three versions side by side | Done | The Merge Conflicts window: current, incoming, and what both started from when git wrote it (Zed 171 and 109) |
| Single lines committed | Partial | By hunk; not by line (Zed 160, 2025) |
| Fixes put in the commit they belong to | Missing | And a series kept in order on top |
| Differences of notebooks, tables and pictures | Missing |  |
| A change said in words | Missing | From its structure: added, renamed, changed signature |

## 32. Debugging and testing as people do it

**Why:** many use prints although a debugger is there
([176 developers surveyed](https://research.tudelft.nl/en/publications/on-the-dichotomy-of-debugging-behavior-among-programmers)),
and forget them: one study found
[548,880 such lines](https://arxiv.org/abs/2501.09892) removed by later commits. Many regular expressions mean
something else in another language, about [10% differ in speed](https://arxiv.org/pdf/2105.04397), and most developers don't
know [their risks](https://arxiv.org/pdf/2303.02555). Of 863,878 notebooks run again,
[24% ran through and 4% gave the same](https://leomurta.github.io/papers/pimentel2019a.pdf). 13% of failing test
runs were [flaky](https://www.cs.ubc.ca/~rtholmes/papers/fse_2017_labuschange.pdf).

| Item | Status | Note |
|---|---|---|
| Prints as debugging, without touching the code | Done | Logpoints, and `dbg!` values collected |
| Prints and switches left behind, before committing | Done | Prints in a file that had none, debugger calls, tests run alone and conflict markers, in the lines the commit adds |
| Notes of what was tried | Missing | What was thought, what was run, what came of it |
| What changed since it last worked | Partial | Run History says what broke; not joined with the changes |
| The commit that broke it, found | Missing | `git bisect`, driven by a test |
| Tests an edit reaches, run by themselves | Missing | Impact lists the affected test files |
| A failing test made smaller | Partial | Property-based tests only |
| Regular expression workshop | Missing | What it means, samples, other languages, slow cases |
| Traces and measurements of a local run | Missing | OpenTelemetry received on this computer only |
| Notebooks: cells out of date or out of order | Missing |  |
| Notebooks run from nothing, and compared | Missing |  |
| Random, time and order made to repeat | Missing | Seeds and clocks of test runs, kept |

## 33. Learning, teaching and showing

**Why:** full editors
[overwhelm beginners](https://www.academia.edu/28871992/Evaluation_of_a_Frame_based_Programming_Editor), and error
messages that are short, plain and say what to do
[get mistakes fixed sooner](https://scispace.com/papers/error-message-readability-and-novice-debugging-performance-742o5sde3a).
People leak keys [while sharing their screen](https://dev.to/razcodev/i-leaked-an-api-key-while-screen-sharing-this-chrome-extension-wouldve-saved-me-fbg).
Poor setup and documents slow a newcomer's
[first work](https://newsletter.getdx.com/p/onboarding). In surveys of programmers, most have
[neck or eye strain](https://dijms.journals.ekb.eg/article_420108_8339c287d03c98fac94f0f6430dd4574.pdf).

| Item | Status | Note |
|---|---|---|
| A simple mode, that grows | Missing | Fewer things on screen for a beginner |
| Error messages in plain words | Partial | Git's errors; not compilers' |
| Worked examples and exercises | Partial | Sample projects; no steps, checks or hints |
| Seeing a program run | Partial | The debugger; no picture of memory and calls for learners |
| Exam mode | Missing | Offline, chosen tools only, and a record the student can see |
| How a piece of work came to be | Missing | A record the author chooses to share; kept here |
| Documents of the version used, offline | Partial | API Docs builds a project's own; none for languages and libraries |
| First day in a project | Missing | Steps to build, test and run it, checked one by one |
| Showing the screen safely | Missing | Secrets, paths and names masked while presenting |
| Presenting | Missing | Large type, keys shown, one thing lit |
| Handing in, with what is needed to run it | Missing | A zip without build output and secrets |
| Breaks, if wanted | Missing | Off unless turned on |

## 34. Programs for other people's languages

**Why:** Translating is thought of late, and the debt is large
([an engineer's account](https://transifex.com/?p=21060)); a study of open projects found the practice
[little changed](https://core.ac.uk/works/26557017). This is the program being written, not Coiman itself (section 26).

| Item | Status | Note |
|---|---|---|
| Text in the code that should be translatable | Missing |  |
| Text taken out to a message file | Missing | As a refactoring, with its comment for translators |
| Message files side by side (PO, XLIFF, ARB, resx, JSON, Fluent) | Missing | What is missing, unused or out of date in each language |
| Plurals, genders and placeholders checked | Missing | The same placeholders, and every plural form the language has |
| Pseudo-languages | Missing | Longer, accented and right-to-left text, to see what breaks |
| Where each message shows | Missing | From the message to its uses and back |
| Dates, numbers, names and addresses per region | Missing | Formats shown for several regions at once |
| Length limits and cut text | Missing |  |

## 35. Designing hardware

**Why:** Verifying takes the most effort of a chip's design (28% in
[a UK survey](https://dev.to/alpinumblogs/inside-the-uk-fpga-landscape-insights-from-the-desn-industry-survey-2025-52np)), and the waveform viewer
is one of its [most important tools](https://link.springer.com/chapter/10.1007/978-3-031-98685-7_19).

| Item | Status | Note |
|---|---|---|
| Verilog, SystemVerilog and VHDL support | Missing | Coloring, outline and language servers |
| Simulators run (Icarus, Verilator, GHDL) | Missing | Their errors as problems |
| Waveform viewer (VCD, FST, GHW) | Missing | From a signal to its source and back |
| Module hierarchy and ports | Missing |  |
| Testbenches as tests (cocotb, VUnit, UVM) | Missing |  |
| Synthesis and timing reports read | Missing | The slow path shown in the source |
| Clock domain crossings and latches flagged | Missing |  |
| Register maps (SystemRDL, IP-XACT) | Missing | Headers and documents made from one description |
| Pin and constraint files checked | Missing |  |
| High-level hardware languages (Chisel, Amaranth, Spade) | Missing |  |
| Boards flashed through open tools | Missing | openFPGALoader, after a yes |

## 36. Machines and factories

**Why:** PLC suppliers in general don't support keeping the source in Git
([CERN, 2021](https://jacow.org/icalepcs2021/papers/TUPV035.pdf)). In robots, people can't tell which source a running node came from:
[one found it by grep, half an hour in](https://arxiv.org/pdf/1801.05366).

| Item | Status | Note |
|---|---|---|
| Structured Text and the other IEC 61131-3 languages | Missing | PLCopen XML too |
| Ladder and function blocks shown and compared | Missing | Read from their text form |
| PLC logic tested in simulation | Missing | Open tools only; never on a running machine |
| ROS 2 packages, nodes and launch files | Missing | From a node to its source |
| Graph of nodes, topics and services | Missing | Of a system running here |
| Recordings replayed and plotted (bag, MCAP) | Missing |  |
| Robot models shown (URDF, SDF) | Missing |  |
| CAN and Modbus traffic decoded | Missing | DBC files; listening only unless asked |
| Real-time limits measured | Missing | Worst and usual times of a loop |

## 37. Software that must not fail

**Why:** Standards such as DO-178C and ISO 26262 want every requirement linked to code and tests, and a stronger
coverage ([MC/DC](https://www.vector.com/en/business-unit/code-testing-and-verification/verification-solutions/coverage-traceability-and-verification-evidence/)) that open tools
rarely offer. Helping with the evidence is not certifying.

| Item | Status | Note |
|---|---|---|
| Requirements kept as files in the project | Missing |  |
| Links from requirements to code and tests | Missing | And what has none, both ways |
| Requirements exchanged (ReqIF, CSV) | Missing |  |
| Coding standards checked (MISRA, CERT, AUTOSAR) | Missing | Through the checkers a person has; the rules' text isn't ours |
| Deviations recorded, with a reason | Missing |  |
| Condition coverage (MC/DC) | Missing | From the compilers that measure it |
| Stack use and worst time, bounded | Missing |  |
| Evidence gathered in one report | Missing | Versions, settings, results and hashes |
| Hazard and threat tables beside the code | Missing |  |
| Reviews with a checklist and a signature | Missing |  |

## 38. Proving programs right

**Why:** Proving is hard to learn, and what is least studied is
[keeping proofs working and finding why one fails](https://arxiv.org/html/2510.20514v2). Many people struggle
[just to get a tool running](https://arxiv.org/pdf/2010.16345).

| Item | Status | Note |
|---|---|---|
| Proof assistants (Lean, Rocq, Isabelle, Agda) | Partial | Language servers for some; no view of the goals |
| Goals and hypotheses beside the cursor | Missing |  |
| Verifiers (Dafny, Verus, Kani, Creusot, Frama-C) | Missing | Failed parts shown with the values that break them |
| Models checked (TLA+, Alloy, P) | Missing | The steps that lead to a failure, as a trace to walk |
| Contracts written in the code | Missing | Shown on hover, and tested when they can't be proved |
| Proofs that take long or come and go | Missing | Times kept; those that change between runs |
| What is proved, assumed or left out | Missing | `sorry`, `admit`, `assume` listed |
| Proofs mended after a change | Missing |  |
| Tool setup checked step by step | Missing |  |

## 39. Numbers that are right

**Why:** Numerical bugs mostly show as [wrong results](https://huiguoo.github.io/files/slides-numerical_bug_study.pdf), not crashes; in
programs for graphics cards, [about a quarter](https://arxiv.org/pdf/2611.05121) come from precision. Many people
who write research software don't know [the tools for testing it](https://arxiv.org/html/2501.17739v1).

| Item | Status | Note |
|---|---|---|
| Comparing floats for equality, and lost precision | Partial | Where the language's own checker says so |
| The exact value behind a number | Missing | Bits, rounding and neighbours, on hover |
| Where a NaN or infinity first appeared | Missing | In a debug run |
| Overflow and narrowing shown as ranges | Missing |  |
| Units of measure checked | Missing | From types, names or notes |
| The same run at another precision, compared | Missing |  |
| Tolerances chosen for tests | Missing | From how far results really vary |
| Money never in floats | Missing |  |
| Random seeds recorded with results | Missing |  |
| Formulas shown as mathematics | Missing | A line of code as it would be written by hand, and back |

## 40. Large computers and research

**Why:** A 2026 survey asked [422 users of shared computing](https://zenodo.org/records/18860612) where repeating results fails; unlike machines and
strict access [make it harder](https://arxiv.org/pdf/2508.21289).

| Item | Status | Note |
|---|---|---|
| Batch jobs (Slurm, PBS, LSF) | Missing | Written, sent and followed over the person's own SSH |
| Job scripts checked before they wait in line | Missing | Modules, memory and time asked for |
| Fortran, with its old forms | Partial | A language server; fixed form and COMMON blocks aren't checked |
| MPI and OpenMP mistakes | Missing | Tags, counts and shared variables |
| Parallel debugging by groups of processes | Missing |  |
| Performance across many processes | Missing | Who waited for whom |
| Workflows (Snakemake, Nextflow, CWL) | Missing | Graph, what would run again and why |
| Provenance of each result | Missing | Code, data, settings and machine, as RO-Crate |
| Large data read in part (HDF5, NetCDF, Zarr) | Missing |  |
| Citing software, and being cited (CITATION.cff) | Missing |  |
| Papers with their code (Typst, LaTeX, Quarto) | Partial | LaTeX preview; Quarto in section 30 |
| References (BibTeX, CSL) | Missing | Keys completed, unused and missing ones |

## 41. Old systems that still run

**Why:** People new to COBOL struggle most with [understanding and locating faults](https://arxiv.org/abs/2105.01830), and
[few open tools exist](https://arxiv.org/pdf/2206.06260). Nearly every spreadsheet audited, [94%](https://arxiv.org/pdf/0809.3587), held errors.

| Item | Status | Note |
|---|---|---|
| COBOL with copybooks expanded | Partial | A language server; copybooks aren't expanded in place |
| JCL, PL/I, RPG and REXX read | Missing |  |
| EBCDIC and packed decimals shown | Missing | Through a copybook's layout |
| Record layouts over a data file | Missing |  |
| Business rules found and listed | Missing | With the lines they come from |
| Old dialects and compilers named | Missing | VB6, Delphi, Classic ASP, FoxPro, Perl 4 |
| Behaviour captured before changing | Missing | Inputs and outputs kept as tests |
| Moved piece by piece | Missing | What is still in the old system, and who calls it |
| Spreadsheets read as programs | Missing | Formulas, what feeds what, and odd ones in a row |
| Macros taken out to text (VBA) | Missing | To compare and review; never run |
| Access and other desktop databases read | Missing |  |

## 42. Programs that use language models

**Why:** Of 1,262 changes to prompts in public projects, [21.9% were explained](https://arxiv.org/html/2412.17298v2) in the commit, and some
contradicted the rest of the prompt. People testing them can't tell [wrong from unexpected](https://arxiv.org/pdf/2508.00198). These are tools for the
program being written; sending anything needs a yes each time, or a local model.

| Item | Status | Note |
|---|---|---|
| Prompts as files, with their variables checked | Missing |  |
| Prompts found in the code | Missing |  |
| Contradictions and unused parts of a prompt | Missing |  |
| Tests of answers, scored over several runs | Missing | Spread shown, not one result |
| Two prompts or models side by side | Missing |  |
| Cost and tokens before sending | Partial | Context is counted in the agent; not for a program's prompts |
| Recorded answers replayed | Missing | Tests run with no network |
| MCP servers written and tried | Partial | Coiman uses them; no bench for writing one |
| Tool descriptions checked for hidden orders | Missing |  |
| Searches behind an answer (RAG) inspected | Missing | What was found, and what wasn't used |
| Where a person's text meets a prompt | Missing | Paths an injection could take |
| Model files read (safetensors, GGUF, ONNX) | Missing | Their layers and licence; nothing in them run |
| What a model saw, kept as a record | Missing |  |

## 43. Promises between programs

**Why:** In package ecosystems, many [small releases break](https://arxiv.org/pdf/2605.24397) what uses them: in Go,
[28.6% of them](https://arxiv.org/pdf/2309.02894). In web interfaces, breaking changes come
[2.44 times as often](https://design.inf.usi.ch/sites/default/files/biblio/Souhaila_Serbout_PhD_Thesis.pdf) as others.

| Item | Status | Note |
|---|---|---|
| A library's public surface compared with its last release | Partial | Symbol changes are found; not judged by version rules |
| The version number the changes call for | Missing |  |
| OpenAPI, GraphQL and AsyncAPI compared | Missing | Breaking changes named |
| Protocol Buffers, Avro, Thrift and Cap'n Proto | Missing | Support, and field numbers never used again |
| JSON Schema, XSD and their documents | Partial | Language servers check some; schemas aren't compared |
| Code and schema kept the same | Missing | What was made from what, and when |
| Contracts between services tested (Pact) | Missing |  |
| Data contracts on tables and files | Missing |  |
| Deprecations: who still uses them, and until when | Missing |  |
| Who would break, among the projects on this computer | Missing |  |
| Change notes written from the changes | Partial | The commits; breaking changes aren't pointed out |
| Minimum versions that really work | Missing | Built with the oldest allowed |

## 44. Scripts and configuration

**Why:** Of 116 documented bugs in real shell programs, the usual checker
[found 36%](https://atlas.cs.brown.edu/pdf/sash:sosp:2026.pdf). Checkers of infrastructure code are
[often wrong](https://www.cin.ufpe.br/~damorim/publications/reisETAL_ASE22.pdf), so people stop reading them.

| Item | Status | Note |
|---|---|---|
| Shell scripts checked | Partial | A language server; ShellCheck only when it is there |
| What a script would delete or overwrite | Done | Scripts and Settings: each place listed; a path that could be empty, or a `cd` that could fail, is a problem |
| A script's portability | Partial | Bash in plain sh, macOS, Windows line ends; not BusyBox |
| Scripts tried on a copy of the folder | Missing |  |
| Scripts stepped line by line | Missing |  |
| CUE, Dhall, Jsonnet, KCL, Pkl | Missing | And what they come out as |
| Nix and Guix | Partial | A Nix language server; no packages or build view |
| Where a setting's value comes from | Partial | `.env` files, appsettings and the environment: the one that wins; not the default in the code |
| Two environments' settings compared | Done | `.env` and appsettings files key by key; secrets masked |
| systemd units, launchd, scheduled tasks | Missing | Checked, and their next run |
| Cron lines in words | Done | With the next run; crontab, cron.d and YAML |
| Regular files that are programs (Makefile, justfile, Taskfile) | Partial | Offered to run; not checked |
| Findings ranked by how often they were right here | Missing | So noise goes down with use |

## 45. Close to the machine

**Why:** For eBPF, people ask most about [the verifier's messages, maps and speed](https://unpaywall.org/10.1145%2F3672197.3673429), and
[friendly tools are few](https://arxiv.org/html/2410.00026v2). Compilers can say what they didn't optimise, but
[that is hard to find](https://llvm.org/devmtg/2025-10/slides/technical_talks/stadler.pdf).

| Item | Status | Note |
|---|---|---|
| A function's assembly beside it, as compiled here | Partial | Convert Code: lines matched, compiler and flags chosen; two results aren't compared |
| What the compiler couldn't optimise, and why | Missing | Its remarks, at their lines |
| Intermediate code (LLVM IR, MIR, GIMPLE, bytecode) | Missing |  |
| Calls that were inlined, and sizes of generics | Missing |  |
| Layout of types: padding and cache lines | Missing |  |
| Crash dumps opened | Missing | With the symbols of that build |
| System calls of a run | Missing | strace, ETW, dtrace: whichever is there |
| eBPF programs, and the verifier's messages explained | Missing |  |
| Kernel modules and drivers | Missing | Build against chosen headers; in a virtual machine only |
| Device trees and Kconfig | Missing |  |
| Undefined behaviour sanitizers as run choices | Missing |  |
| WebAssembly looked into | Partial | Memory and speed limits for plugins; no text or size view |
| Linker maps and symbols | Missing | Why this is in the program |
| Two builds compared, down to functions | Missing |  |
| Binary formats described and read (Kaitai, 010) | Missing |  |

## 46. Getting it to people

**Why:** Publishing a desktop program means signing for each system, warnings only
[partly documented](https://www.osola.org.uk/blog/publish_apps.html), and
[four files or more](https://dev.to/susumun/distributing-a-python-desktop-app-on-windows-and-mac-the-full-release-pipeline-1n4) whose version must match. In Europe, makers must report
exploited flaws [within a day since 11 September 2026](https://www.traverssmith.com/knowledge/knowledge-container/the-eu-cyber-resilience-acts-vulnerability-and-incident-reporting-requirements-are-now-live/).

| Item | Status | Note |
|---|---|---|
| The version, the same in every file | Missing |  |
| A release checklist that checks itself | Missing |  |
| Packages for each system described in one place | Missing | MSI, MSIX, DMG, deb, rpm, Flatpak, Snap |
| What a package would install, listed | Missing | Files, services, registry, permissions |
| Installing, updating and removing tried in a sandbox | Missing |  |
| Signing checked: dates, chain, what is unsigned | Missing | Keys stay where the person keeps them |
| Store rules checked before sending | Missing | Privacy manifests, permissions, icons |
| Old systems and hardware a build still runs on | Missing |  |
| Update feeds and their signatures checked | Missing |  |
| Vulnerabilities that don't affect this (VEX) | Missing |  |
| A report of a flaw, prepared for the authorities | Missing | A draft to fill in; sent by the person |
| Release notes for people, from the changes | Missing |  |
| Rolling back a release, rehearsed | Missing |  |

## 47. Why it is the way it is

**Why:** About half of the projects that record decisions stop at
[five or fewer](https://research.jku.at/en/publications/using-architecture-decision-records-in-open-source-projects-an-ms/), and about 63% of records were
[written already accepted](https://conf.researchr.org/details/icsa-2026/icsa-2026-papers/34/Architecture-Decision-Records-Adoption-Impact-and-Developer-Engagement-in-Open-Sou): the thinking wasn't kept.

| Item | Status | Note |
|---|---|---|
| Decisions as files, with their options | Missing |  |
| Decisions shown at the code they rule | Missing |  |
| Code that goes against a decision | Missing |  |
| Decisions whose reason is gone | Missing | The library left, the limit lifted |
| Who knows each part, kept on this computer | Missing | To find someone to ask; never to rate people |
| Parts only one person knows | Missing |  |
| Owners of files (CODEOWNERS) checked | Missing | Patterns that match nothing, people gone |
| Questions asked of the code, and the answers kept | Missing |  |
| What broke before, and what was learnt | Missing | Notes of incidents, linked to the fix |
| Promises in the code with a date | Missing | TODO until, remove after |

## 48. The user's side of the program

**Why:** What people meet (access, privacy, a slow phone) is mostly seen after release, when it costs most to change.

| Item | Status | Note |
|---|---|---|
| Desktop and mobile interfaces checked for access | Partial | Web pages are; native interfaces aren't |
| A screen reader's words for the page, as text | Missing |  |
| Flows tried with the keyboard only | Missing |  |
| Personal data: what is asked, kept, and for how long | Missing | A map from the form to the database |
| Permissions asked for, and where they're used | Missing |  |
| Trackers and third parties in a page | Missing | Listed from the files |
| Deceptive patterns | Missing | Ticked boxes, hidden costs, a hard way out |
| How it does on a slow phone or line | Missing |  |
| How it does offline | Missing |  |
| Emails shown as their readers will see them | Missing | HTML and plain, dark and light |
| Text a person can understand | Missing | Long sentences and jargon in messages |
| Error messages that say what to do | Missing |  |
| Printing and paper | Missing |  |

## 49. Energy

**Why:** Most people who try to save energy [judge by processor use or time](https://arxiv.org/pdf/2608.30527), few by measuring. Shown energy in the editor,
people chose the better version [97.7% of the time, against 56.8%](https://repository.tudelft.nl/file/File_48e26246-4451-4519-babb-2a38452f7da3).

| Item | Status | Note |
|---|---|---|
| Energy of a run or a test | Missing | From the processor's counters, where the system lets a program read them |
| Two versions compared | Missing | Several runs, and whether the difference is real |
| The meter's own cost said | Missing | [It isn't nothing](https://arxiv.org/html/2604.26815) |
| Energy of builds and checks | Missing | And what could be skipped |
| Wakeups, polling and timers found | Missing |  |
| Pages: bytes, images and scripts not used | Missing |  |
| Heavy work put off to mains power | Missing |  |

## 50. Other kinds of work

**Why:** Whole fields write code in editors not made for them.

| Item | Status | Note |
|---|---|---|
| Music and sound (SuperCollider, Faust, Csound, Sonic Pi) | Missing | Run, stop and hear a part |
| Drawings from code (Processing, p5, OpenSCAD, CadQuery) | Missing | Seen as it changes |
| 3D models looked at (glTF, STL, OBJ, STEP) | Missing |  |
| Maps (GeoJSON, Shapefile, GeoPackage, SQL with places) | Missing | Drawn from local files only |
| Circuits (KiCad, SPICE) | Missing | Drawn, compared and simulated |
| Quantum programs (OpenQASM, Qiskit, Q#) | Missing | Circuit drawn, small ones simulated here |
| Smart contracts (Solidity, Move) | Missing | Checked and tested on a local chain; keys never asked for |
| Life sciences files (FASTA, VCF, PDB) | Missing |  |
| Statistics languages (R, Stata, SAS, Julia) | Partial | Language servers for some; no plots or data views of their own |
| Writing long texts | Partial | Markdown, notes and spelling; no outline of chapters or word goals |
| Games in text (Ink, Twine, Ren'Py) | Missing | Branches drawn, dead ends found |
| Making a language | Partial | Syntax tree explorer; no grammar tests, conflicts or sample runs |
| Browser and office add-ons | Missing | Manifests and permissions checked |
| Chat bots, home automation and small devices' rules | Missing | ESPHome, Home Assistant, Node-RED read as text |
| Law, rules and forms written as code (Catala, OpenFisca) | Missing |  |
| Accounts in plain text (Beancount, hledger) | Missing |  |

## 51. Converting code

**Why:** Seeing what code becomes teaches and finds faults; moving it to another language is slow and
easy to get wrong ([CONVERTING.md](CONVERTING.md)). Added 2026-12-13.

| Item | Status | Note |
|---|---|---|
| C and C++ to Assembly | Done | Convert Code: GCC or Clang, four processors; LLVM IR too |
| Rust, Java, Python and TypeScript to what their compilers make | Done | Assembly, MIR, bytecode, JavaScript |
| Each source line matched with what it became | Done | Not for MIR, nor for JavaScript from the project's TypeScript |
| Both versions run and compared | Partial | C and C++ |
| Python to C or C++ | Missing | Cython, Shed Skin |
| C to Rust and to Go | Missing | c2rust, ccgo |
| Python to Rust, Go and others | Missing | py2many |
| Any other pair, by an agent | Missing | Never called done before both were run and compared |
