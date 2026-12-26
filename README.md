<p align="center"><img src="assets/icon/coiman-256.png" alt="" width="96"></p>
<h1 align="center">Coiman IDE</h1>
<p align="center"><b>Your code stays on your computer.</b><br>
A whole IDE written in Rust, without Electron. It opens no connection unless you ask for one.</p>
<p align="center"><a href="https://manuelcoimbra.github.io/coiman-ide/">Website</a> ·
<a href="https://github.com/ManuelCoimbra/coiman-ide/releases/latest">Download</a> ·
<a href="docs/FEATURES.md">Every feature</a> · <a href="docs/ROADMAP.md">Roadmap</a> ·
<a href="https://github.com/ManuelCoimbra/coiman-ide/issues">Problems</a> ·
<a href="https://github.com/ManuelCoimbra/coiman-ide/discussions">Questions and ideas</a></p>

![Coiman IDE with a Rust file open](assets/screenshots/main.png)

## What it does

- **Code**: language servers, macros, structural selection, snippets, Vim and Helix modes.
- **Run and debug**: a run button that knows the project, tests, coverage, breakpoints through CodeLLDB,
  debugpy, Delve, js-debug and gdb.
- **Git**: single lines, graph, interactive rebase, conflicts, reviews, and a question before debug prints
  are committed.
- **Understand a project**: diagrams from the code, dependencies, duplicates, complexity.
- **Data and web**: databases, tables and charts, HTTP, GraphQL and WebSocket, previews, Markdown with math.
- **Yours**: VS Code themes, snippets and keys, any code font, and extensions in WebAssembly.
- **In your language**: the interface in English, French, Portuguese (Portugal and Brazil), Spanish,
  Simplified Chinese, German, Italian, Dutch, Polish, Czech, Ukrainian, Swedish, Turkish,
  Indonesian, Japanese, Korean, Russian, Hindi, Hebrew, Arabic (Egyptian, Moroccan and Levantine)
  and Urdu. The last eighteen are AI translations no native speaker has read yet.

Larger features are extensions that come with Coiman, in packs: install what you use.
[docs/FEATURES.md](docs/FEATURES.md) has all of it.

## Privacy

No telemetry, no account, no built-in AI, and no connection unless you ask for one (themes
from Open VSX, a language server's install, Git's push and pull). The optional Agents panel uses
the `opencode` program you install yourself, and asks before the agent edits or runs anything. See [PRIVACY.md](PRIVACY.md) for what
is read and written on your machine.

## Install

Coiman never updates itself and opens no connection to look for updates. Updates come the way
Coiman came, when you ask for them.

Windows, from the [releases page](https://github.com/ManuelCoimbra/coiman-ide/releases):

- **Setup program** (`coiman-ide-<version>-windows-x64-setup.exe`): installs for you alone
  (no administrator rights) or for everyone, with a Start menu entry. To update, run the
  newer version's setup: it replaces the older one in place. Uninstall from Settings > Apps.
- **Scoop**: `scoop install https://github.com/ManuelCoimbra/coiman-ide/releases/latest/download/coiman-ide.json`,
  then `scoop update coiman-ide`. Scoop reads that address again to find the newest version.
- **Zip** (`coiman-ide-<version>-windows-x64.zip`): unpack anywhere and run `coiman-ide.exe`.
  To update, unpack the newer zip in its place.

None of these touch your settings (`%APPDATA%\coiman-ide`), and uninstalling keeps them.

Linux also has a signed APT and RPM repository ([docs/INSTALL-LINUX.md](docs/INSTALL-LINUX.md)).
winget is waiting for its first review; the Snap Store and the AUR are ready in the release
workflow but not set up yet ([docs/PUBLISHING.md](docs/PUBLISHING.md)).

macOS 11 or later, Apple silicon and Intel: `coiman-ide-<version>-macos.dmg` (or the `.zip`).
Open the image and drag **Coiman IDE** onto **Applications**. The app isn't signed by Apple, so
the first time macOS refuses it: open **System Settings > Privacy & Security** and choose
**Open Anyway** (or run `xattr -dr com.apple.quarantine "/Applications/Coiman IDE.app"`). To
update, drag the newer one over it. Shortcuts use `Cmd` where this page says `Ctrl`.

Linux: deb, rpm, AppImage (updated by AppImageUpdate), Flatpak, Snap, Arch PKGBUILDs and a
tar.gz, for x86_64 and ARM64; see
[docs/INSTALL-LINUX.md](docs/INSTALL-LINUX.md) for installing, updating and removing each.

Android, 8.0 or later on a 64-bit ARM phone: a test APK, `coiman-ide-<version>-android-arm64-test.apk`,
starting with 0.10.0. From 0.11.0 it has its own terminal, with bash, Git and Python, and can set up
languages with their servers.
It is signed with a test key, so the first APK signed with the project's key will need this one
uninstalled first. [docs/ANDROID-APP.md](docs/ANDROID-APP.md) says what comes next.

To check a download (from 0.11 on), compare it with the release's `SHA256SUMS-windows.txt`,
`SHA256SUMS-linux.txt` or `SHA256SUMS-macos.txt`. In PowerShell:
`(Get-FileHash coiman-ide-<version>-windows-x64-setup.exe).Hash` gives the value to find in it; on
Linux, `sha256sum -c --ignore-missing SHA256SUMS-linux.txt` in the download folder; on macOS,
`shasum -a 256 -c --ignore-missing SHA256SUMS-macos.txt`. The Windows setup isn't signed by a
publisher yet, so this is how to know it is the one the release built.

## Settings

Settings (`Ctrl+,`) and keyboard shortcuts (`Ctrl+K Ctrl+S`) each have a window; **Edit as File** opens the TOML
behind them. They are in `%APPDATA%\coiman-ide` on Windows, and `$XDG_CONFIG_HOME/coiman-ide` or
`~/.config/coiman-ide` elsewhere, macOS included. The default theme follows the
system: **Coiman Dark** when it is set to dark, else **Coiman Light**.

## Where it stands

Version 0.11, on the way to [1.0](docs/ROADMAP.md). Used and tested most on Windows; the Linux packages are
built and installed by the release's own checks, with fewer people trying them by hand. The macOS
app is new: it is built, tested and started on a Mac by the checks of `main` and of each release, but no one has used it
day to day yet. If something doesn't work on your Mac, please
[open an issue](https://github.com/ManuelCoimbra/coiman-ide/issues) saying what.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Have a board, a Mac, a screen reader, a game engine or
another thing we don't? [Help wanted](docs/HELP-WANTED.md) lists what you could try, without writing
code. Changes are listed in [CHANGELOG.md](CHANGELOG.md).

## Build, run and test

You need Rust (stable, edition 2024). On Windows the GNU toolchain is used, and MinGW's
`windres` (MSYS2: `pacman -S mingw-w64-ucrt-x86_64-binutils`) puts the icon into the
program; without it the program builds without its icon in the file.

```
cargo run --release -- [folder-or-file]
```

The page preview (Live Preview of HTML) is a program of its own, built with
`cargo build --release -p coiman-preview`; it goes beside `coiman-ide`.

On Linux, the build needs a C compiler, `pkg-config` and the Wayland, xkbcommon, X11 and
OpenGL development files (Debian and Ubuntu: `build-essential pkg-config libwayland-dev
libxkbcommon-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev`).

The program is `target/release/coiman-ide.exe` (`coiman-ide` on Linux). Tests and lints, as the checks run them:

```
cargo test --workspace
cargo clippy --all-targets
powershell -File scripts/check.ps1
```

## Project structure

A Cargo workspace. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how the parts fit.

```
crates/
  coiman-core/   everything that needs no UI, tested and benchmarked headlessly
  coiman-ide/    the egui app: the window, its panels and widgets
  coiman-cm/     components written in CM, as C code that needs no CM to build
  coiman-plugin/ the plugin publisher's tool: keys, components, signing, registries
  coiman-preview/ the page preview, a program of its own (Windows)
  coiman-android/ the shell around the app on Android
plugins/
  built-in/      plugins shipped inside the app (WebAssembly)
  extensions/    the extensions that come with Coiman, one per feature, installed by pack
  examples/      example plugins
assets/icon/     the icon: coiman.svg and what is made from it
docs/            features, architecture, the audit
android/, packaging/  what the Android app and the packages are made with
patches/         crates with a change Coiman needs
experiments/     trials with the CM language; nothing of them is in the app
site/            the website
scripts/         checks, benchmarks, plugin builds, data generators
```

Checks (no networking crates, formatting, clippy with warnings as errors, tests):

```
powershell -File scripts/check.ps1
```

`cargo lint` runs just clippy for the workspace.

Benchmarks against the performance targets (keystroke latency, incremental reparse, line
commands, large-file open, Quick Open over 100k files, startup time, idle memory):

```
powershell -File scripts/bench.ps1 [-Quick]
```

`cargo bench -p coiman-core` runs only the headless part. Each row prints p50/p99 and
PASS, FAIL or GAP; a GAP is a known shortfall tracked on the roadmap and doesn't fail the run.

How long it takes until the first typed letter is on the screen, with files open from last time and
also in messy folders (86,000 folders in `node_modules`, 100,000 source files):

```
python scripts/startup.py [--quick]
```

## Icon

`assets/icon/coiman.svg` is the icon: a hexagon, three linked nodes making a C, and a small
square for the editor, in navy, electric blue and white. The PNGs (16 to 1024 pixels) and
`coiman.ico` beside it are made from it:

```
cargo run --release --example make_icons
```

## Thanks

Thank you to everyone who has helped Coiman IDE along:

- [probonopd](https://github.com/probonopd), creator of AppImage, for adding Coiman IDE to the
  [AppImageHub](https://appimage.github.io) catalog
  ([AppImage/appimage.github.io#12471](https://github.com/AppImage/appimage.github.io/pull/12471)).
  The review that came with it led to the light theme by default and to AppImage updates
  through AppImageUpdate.
- [MostafaXS1](https://github.com/MostafaXS1), for the Android build: the APK port in
  [artcraft-android](https://github.com/MostafaXS1/artcraft-android) that runs Coiman IDE on
  Android, and the testing that shaped the porting hooks in [docs/PORTING.md](docs/PORTING.md);
  and for the Open VSX marketplace and VS Code extensions with their webviews and language
  servers (now on the `vscode-extensions` branch until they're ready), Prettier and Biome
  formatting, sticky scroll, the find box, fuzzy completion and the reworked Agents panel.
- Everyone who starred, tried or shared the project.
