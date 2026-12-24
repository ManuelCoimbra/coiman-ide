# What each platform can't do

Coiman IDE runs on Windows, Linux, macOS and Android. Most of it is the same on all four. This
page lists what works differently, or not at all, on some of them. When something here changes,
the change goes in this page too.

Windows is where Coiman is used most and checked most: the 14-step journey of
[STABILITY.md](STABILITY.md) was last run there on 2026-12-11. CI runs the tests on Windows for
`main` and pull requests, on macOS for `main` and releases, and installs and starts the Linux packages for releases and when the
packaging changes. The journey on Linux and macOS is still to be run by hand.

## Windows

- **The setup program isn't signed by a publisher.** Windows SmartScreen may warn the first
  time. Check the download against the release's `SHA256SUMS-windows.txt` (see the README).
- **Profiling** works for Python files only (py-spy). Other languages need `perf`, which is
  Linux's.
- **Open With…** in the Explorer's menu is Windows only.

## Linux

- **The page in the editor** (Preview: Open Page in the Editor) is Windows only for now: it
  uses WebView2. The live preview in the browser works.
- **Files cut in another program** and pasted in Coiman are copied, not moved, and pasting files
  into another program gives no paths as text.
- **Dragging files out** of the window into another program is Windows only for now.
- **Folder watching** watches each folder as it is listed (inotify), so a very large project can
  reach the system's limit on watches (`fs.inotify.max_user_watches`).
- Profiling: Python with py-spy, and anything Run can run with `perf` (from your distribution's
  linux-tools or perf package).

## macOS

- **The app isn't signed by Apple.** The first time, macOS refuses it: open **System Settings >
  Privacy & Security** and choose **Open Anyway** (the README has the command line way).
- **The page in the editor** is Windows only for now (see Linux).
- **Files cut in another program** are copied, and none can be dragged out, as on Linux.
- **Profiling** works for Python files only.
- Shortcuts use `Cmd` where the docs say `Ctrl`, and `Option` for `Alt`.
- Programs started from the Dock don't get the terminal's `PATH`: Coiman asks the login shell for
  it when it starts (three seconds at most), so tools from Homebrew, cargo and the rest are found.

## Android

The Android app is a test APK (8.0 or later, 64-bit ARM). [ANDROID-APP.md](ANDROID-APP.md) has
its plan and what was checked on a phone and a tablet.

**The terminal** has bash, git and Python, unpacked on the first start, with no other app needed.

**More programs** come from an Ubuntu (24.04) of the app's own, kept in its folder. Nothing of it is
there until you ask: **Language: Set Up Languages** (in the Command Palette, and in Settings > Language
servers) lists them with what each downloads, the room it takes and what removing it gives back. Or type
`linux install` and a name in the terminal, or press **Install** when Coiman offers a language server.

| `linux install` | What it brings | About |
|---|---|---|
| `java` | Java 25 and Maven | 140 MB |
| `javafx` | Java 25, Maven and what JavaFX windows need | 260 MB |
| `cpp` | clang, clangd, CMake | 200 MB |
| `node` | Node.js, TypeScript and its language server | 130 MB |
| `python` | Python with pip and tkinter, and its language server | 170 MB |
| `go`, `rust`, `csharp` | The language's tools and server (not tried on a phone yet) | 120 to 250 MB |
| any Ubuntu package | That package | |

The first one brings Ubuntu itself too (29 MB). `linux` alone lists what it can do, and
`linux remove` deletes all of it. With a name after it, `linux remove` takes only that away, and leaves
what another language still needs.

**Programs that open windows** (JavaFX, Swing, tkinter) show them in a tab of Coiman's, **App
window**, which opens and closes with them. Tap and drag work as a mouse; **Keyboard** types in them.
Where there is room (a tablet on its side) the window opens beside the code instead: drag the edge between
them, or press **Whole page** for its own tab and **Show beside the code** to come back.

**Language servers** are kept small, so that music and other apps go on: one at a time, for the file
in front, with less memory than on a computer. One whose files aren't in front stops after 45
seconds, or 10 when the device runs short of memory or another app is in front, and starts again when you
come back to them.

**Keyboards**: a row above the phone's keyboard has Esc, Tab, Ctrl, Alt and the arrows. Its last key
changes to Coiman's own keyboard, made for code, and back: brackets and symbols have their own keys,
each key's small mark is typed by sliding up or holding, and sliding along the space bar moves the
cursor. Use the phone's for accents and other alphabets. Each key gives a short vibration, if the device's
settings allow it; Settings > **Keyboard vibration** turns that off.

**The phone's keyboard** types as in other apps: accents, suggestions and corrections. In code its
corrections are off, as they would change names; Settings > **Keyboard suggestions in code** turns them on.
Opening a file doesn't bring the keyboard up: tap in the text.

**Editing with a finger**: hold on a word to select it. Drag the handles at its ends to take in more; a
magnifier shows the text under your finger. A small bar has Cut, Copy, Paste and Select all. Tap with two
fingers to undo.

**A keyboard with real keys, a mouse or a trackpad** work as on a computer, shortcuts included. Coiman's own
row of keys goes away while a keyboard is attached.

**Files of other apps**: choose Coiman in **Open with** or **Share**, or press **From other apps...** in
the File Manager for Android's file chooser, which has the clouds too. Saving gives the file back to the app
it came from. **This device...** in the File Manager asks for access to the device's own folders
(Downloads, a memory card).

**Recent projects** are on the app's icon: hold it, and choose one. Each can be dragged out as an icon of
its own.

**Long jobs** (a build, a server) go on when you leave Coiman. A notification shows what runs in the
terminals, and its **Stop** ends it as `Ctrl+C` would. Android 13 and later ask once whether Coiman may
send notifications; without them the jobs go on all the same. They keep the device awake for an hour at most.

**When Android closes Coiman** to make room for other apps, your files come back the next time as you left
them, with what you hadn't saved and the cursor where it was.

**Swiping Coiman away** from the recent apps closes it, as closing the window does on a computer: what runs in
its terminals ends too. To leave it running, go to the home screen or another app.

What it can't do, or not as on a computer:

- **Programs from Ubuntu** run through a translation of file names (`proot`), so they start slower.
- **No Trash**: deleting asks for **Delete Permanently** instead.
- **No page preview**.
- Java files outside a project are checked for their syntax only. In a project (Maven, Gradle) they
  are checked in full.
- Touch: drag a finger to scroll, hold still for half a second to select, tap to place the
  cursor. The same works on a Windows touch screen.
- The APK is signed with a test key: the first APK signed with the project's key will need this
  one uninstalled first.

## Extensions

Extensions run the same on every platform, in a sandbox. An extension that starts a program
(`git`, `adb`, `curl`) needs that program on the computer or the phone. Each extension's `plugin.toml` says which Coiman versions and platforms it works with; one
that doesn't fit is listed with the reason and isn't loaded.
