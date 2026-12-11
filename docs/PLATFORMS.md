# What each platform can't do

Coiman IDE runs on Windows, Linux, macOS and Android. Most of it is the same on all four. This
page lists what works differently, or not at all, on some of them. When something here changes,
the change goes in this page too.

Windows is where Coiman is used most and checked most: the 14-step journey of
[STABILITY.md](STABILITY.md) was last run there on 2026-12-11. Linux and macOS are built and
tested by CI on every change; their journey is still to be run by hand.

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
- **Folder watching** watches each folder as it is listed (inotify), so a very large project can
  reach the system's limit on watches (`fs.inotify.max_user_watches`).
- Profiling: Python with py-spy, and anything Run can run with `perf` (from your distribution's
  linux-tools or perf package).

## macOS

- **The app isn't signed by Apple.** The first time, macOS refuses it: open **System Settings >
  Privacy & Security** and choose **Open Anyway** (the README has the command line way).
- **The page in the editor** is Windows only for now (see Linux).
- **Files cut in another program** are copied, as on Linux.
- **Profiling** works for Python files only.
- Shortcuts use `Cmd` where the docs say `Ctrl`, and `Option` for `Alt`.
- Programs started from the Dock don't get the terminal's `PATH`: Coiman asks the login shell for
  it when it starts (three seconds at most), so tools from Homebrew, cargo and the rest are found.

## Android

The Android app is a test APK (8.0 or later, 64-bit ARM). [ANDROID-APP.md](ANDROID-APP.md) has
its plan. What it can't do yet:

- **No terminal, so nothing runs**: Run, Debug, tests, Git, builds and language servers are off,
  and the app says why. They come with the app's own terminal (step 4 of the plan).
- **Files** are opened and saved in the app's own folder, through Coiman's File Manager.
- **No Trash**: deleting asks for **Delete Permanently** instead.
- **No page preview**, and no extension panels that need a program.
- **A hardware keyboard's `Ctrl` shortcuts** arrive without `Ctrl`; use the menus.
- The app draws under the status bar unless it is full screen; a menu stays open after a tap;
  the File Manager and the Welcome page are wider than a phone; some icons show as boxes.
- Touch: drag a finger to scroll, hold still for half a second to select, tap to place the
  cursor. The same works on a Windows touch screen.
- The APK is signed with a test key: the first APK signed with the project's key will need this
  one uninstalled first.

## Extensions

Extensions run the same on every platform, in a sandbox. An extension that starts a program
(`git`, `adb`, `curl`) needs that program on the computer, and on Android none can be started
yet. Each extension's `plugin.toml` says which Coiman versions and platforms it works with; one
that doesn't fit is listed with the reason and isn't loaded.
