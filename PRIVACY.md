# Privacy

Coiman IDE is built to be trusted with your code. These are commitments, and
`scripts/check.ps1` enforces the network one on every run.

## What Coiman IDE never does

- **No telemetry.** No usage statistics, crash reports or analytics are
  collected or sent, and there is no setting to turn them on.
- **No network access.** The editor makes no network connections: no update
  checks, no downloads, no "what's new" feeds. Debugging Go or JavaScript starts Delve or js-debug listening on a port of this computer only, and connects to it. js-debug 1.140.0 is downloaded from github.com/microsoft only if you agree, and checked against its hash.

The live session panel connects only when you press Connect, to an address on this computer. For a BEAM node, Coiman IDE's helper joins it as a hidden node on this computer, using Erlang's own distribution. For a Python kernel or a BEAM node, a small helper script is written to the system's temporary folder and run from there. The one other socket it opens is to a
  language server already running on this computer (`tcp://` in `[lsp.paths]`,
  or Godot's editor for `.gd` files), and it refuses any other address. The live
  preview listens on `127.0.0.1` only, while it runs, and answers only requests
  addressed to that name; it serves the open folder but not hidden files. The build fails if a networking
  crate (HTTP clients, TLS, async network runtimes) enters the dependency tree.
  Nothing connects when Coiman starts.
- **No account.** Nothing requires signing in.
- **No built-in AI.** The optional Agents panel (the Agents extension) talks to the
  `opencode` program, if you installed it; Coiman itself sends nothing. opencode uses the provider and
  key you set up in it. By default the agent asks before it edits a file or runs a
  command, and `workbench.agents_enabled = false` hides the panel.

Anything that needs the network asks first and says what will be downloaded
from where:

- **Installing language servers.** If the server for a file is missing, Coiman
  IDE offers to install it and says exactly how:
  - rust-analyzer: `rustup component add rust-analyzer` (static.rust-lang.org);
  - pyright and typescript-language-server: `npm install -g …` (registry.npmjs.org);
  - pylsp: `python -m pip install --user python-lsp-server` (pypi.org);
  - csharp-ls: `dotnet tool install --global csharp-ls` (nuget.org);
  - gopls: `go install golang.org/x/tools/gopls@latest` (proxy.golang.org);
  - clangd and the Java language server: downloaded with your system's `curl`
    from github.com/clangd and download.eclipse.org. When no Java 25 is
    installed, a Java runtime from Eclipse Temurin (api.adoptium.net) comes too.

  Nothing runs until you click **Install**. npm, pip, dotnet and go tools install
  into those tools' own global folders.
- **The page preview in the editor** (Windows) runs the live preview's page in Microsoft's
  WebView2 (Edge's engine, part of Windows), in a program of its own. The page, and the engine's
  own background work, can reach only this computer (`127.0.0.1`, `localhost`): every other
  address is refused. Cookies, storage and cache go to a folder in the system's temporary
  folder, removed when the preview ends (or at the next one). Nothing starts until you open it.
- **Themes from Open VSX** (Preferences: Get Themes from Open VSX). A search, and
  then the extension you click **Install** on, are fetched from open-vsx.org with your
  system's `curl`, over HTTPS only; the package is checked against the SHA-256 Open VSX
  publishes. Only its color and icon themes are kept: its code, snippets and languages
  never are. Nothing is fetched until you search.
- **Pictures on the web in a Markdown preview.** One shows its address and the site it would
  contact, and is fetched from there with your system's `curl` only when you click **Load
  picture**. It's kept in the config folder, so it's fetched once.
- **GraphQL, WebSocket and load tests** (the Web Extras extension). Each goes through a program
  you have and approved: `curl`; `node` or `python`; `k6`, `oha`, `hey`, `ab` or `wrk`. Nothing
  connects until you press a button that names the host. Redirects aren't followed. A load or
  stress test of any host but this computer asks again, with the host and the number of requests,
  and is held to 10,000 requests and 50 at once. k6 is told not to report its use. Secrets are
  named as environment variables: they aren't typed, shown or kept, and never go on a command line.
- **Git: Push, Pull and Fetch.** They run `git` against your repository's remote,
  and only when you click them or run the command. Nothing fetches on a timer.
- **Language servers themselves** are separate programs, as in other editors.
  Some fetch what your project needs. rust-analyzer runs `cargo metadata` and
  `cargo check`, so Cargo downloads dependencies from crates.io. jdtls may
  resolve Maven or Gradle dependencies. Set `lsp.enabled = false` to never
  start them.
- **Downloading the debugger.** If CodeLLDB isn't found, the Debug view offers
  to download it from github.com/vadimcn/codelldb (the latest release
  package). The download runs your system's `curl`, and the system `tar`
  unpacks it. Coiman IDE itself still opens no connection. Nothing is
  downloaded until you click **Download**.
- **debugpy.** Debugging Python, or attaching to a Python program, needs debugpy. If the
  Python in use doesn't have it, the Debug view offers to install it with that Python's
  `pip` from pypi.org. Nothing is installed until you click **Install**.
- **Plugin registries.** The Extensions view reads the registry set in
  `plugins.registry` only when you click refresh, **Install…** or **Update…**.
  There are no automatic update checks. A URL is fetched with your system's
  `curl`; a folder is read directly. Nothing is installed until you approve the
  plugin's permissions.
- **Build tools.** When Run finds a CMake project on Windows with no build tool or compiler, it
  offers Ninja from github.com/ninja-build, or GCC from github.com/brechtsanders. Fixed versions,
  fetched with your system's `curl` and `tar`, and checked against a known hash. Nothing is
  downloaded until you click **Download**.
- **Plugins themselves** have no network access. They run sandboxed with only
  the editor's plugin API, and they reach your files and editor only through
  the permissions you granted.
- **Programs started by plugins are not sandboxed.** A plugin's `plugin.toml` can
  name programs it wants to start, such as `dotnet`. Each one starts unapproved
  and runs only if you tick it, by that exact name found on PATH, in a folder you
  trust. A program you approve runs with all your rights: it can read and change
  your files and use the network, so this promise stops at that program. Every
  start is written to the plugin's log, and you can withdraw approval at any time.

## What Coiman IDE reads and writes on your machine

| Location | Read | Written | Why |
| --- | --- | --- | --- |
| Files and folders you open | yes | when you save | editing |
| `<config>\logs\coiman-ide.log`, `crash.log` | when you open them | as the app runs, and when it crashes; they go nowhere | what the app did and why it stopped: commands, file paths, clicks, what's on screen, run titles. Never text you type, or run command lines |
| `~\.vscode\extensions`, a `.vsix` or folder you choose | when you use **Extensions: Import from VS Code** | copies to `<config>\themes`, `snippets.toml`, `languages.toml` | themes, snippets and language names only. An extension's code is never run, and nothing is downloaded |
| Pictures or folders named by `workbench.background_*` | when set | no | a faint backdrop. Local files only, never a web address |
| Pictures a Markdown file names | while its preview is open | no | drawn in the preview. One outside the open folder is read only after **Show picture** |
| `<config>\pictures\` | while a Markdown preview is open | when you click **Load picture** | pictures on the web you asked for; the last 200 |
| `workbench.theme_location`, if you type one | in the settings file | no | sunrise and sunset, worked out on this computer. It's never sent anywhere or looked up |
| `<config>\settings.toml`, `keybindings.toml` | yes | when you edit them, pick a theme, or choose "Don't Ask Again" | your settings |
| `<config>\session.json` | yes | every second while editing | hot exit: restores tabs and unsaved text; each project's breakpoints |
| `<config>\themes\*.json` | yes | never | your extra color themes |
| `<config>\trusted_folders.toml` | yes | when you trust or restrict a folder | which folders may run things (workspace trust) |
| `<config>\history\` | yes | on every save (and outside change) of a file | local history: earlier versions of your files (`history.enabled = false` turns it off) |
| `<config>\recovery\` | only while a file is saved | on every save | the whole new text, removed once the file is whole; after a save stopped half way it stays until you restore or discard it (`files.safe_save = false` turns it off) |
| `<config>\operations\` | only while files are copied, moved, deleted or replaced in | at each item of that work | what the work is and how far it got (the paths); for Replace in Files, each changed file's text from before. Removed when the work ends; after a crash it stays until you finish it, put it back or leave it |
| `<config>\plugins\` (plugin files, `plugins.lock`) | yes | when you install, update, uninstall, enable or change a plugin's permissions | installed plugins, their hashes, trusted publisher keys and what you granted |
| `<config>\lsp\` | yes | when you agree to download a language server (clangd, jdtls, its Java runtime) | language servers Coiman IDE installed itself; jdtls keeps its index there too |
| `<config>\codelldb\` | yes | when you agree to download the debugger | CodeLLDB, the debug adapter |
| `<config>\tools\` | yes | when you agree to download a build tool | Ninja, or GCC from winlibs, for CMake projects; only what Coiman IDE runs uses them |
| `<folder>\.coiman\settings.toml` (a `.rust-code` folder from before the rename is still read) | yes | when you edit it | workspace settings |
| Installed VS Code themes (`%LOCALAPPDATA%\Programs\Microsoft VS Code`, `~\.vscode\extensions`) | theme files only | never | the Color Theme picker |
| An installed VS Code CodeLLDB extension (`~\.vscode\extensions\vadimcn.vscode-lldb-*`) | its adapter only | never | debugging without a second download |

Turning off `files.hot_exit` stops unsaved text from being stored in
`session.json` (open tabs are still remembered).

## Builds

Release builds are not yet code-signed. Until they are, build from source with
`cargo build --release` if you need to verify what you run.

`<config>` is `%APPDATA%\coiman-ide` on Windows, `$XDG_CONFIG_HOME/coiman-ide` or `~/.config/coiman-ide` elsewhere.
A `rust-code` folder there from before the rename is moved to `coiman-ide` on first start.
