# Plan: Coiman IDE as an Android app

A plan, under way. Step 1 is done, and since 0.11.0 the test APK has the terminal of step 4, languages and their servers from an
Ubuntu, files of other apps, and a page that keeps clear of the system's bars. What was seen on a device, and what wasn't, is in each
part below; [PLATFORMS.md](PLATFORMS.md) says how it works for the person who uses it.

Before it Coiman ran on a phone two ways, neither its own: inside Termux
(proot-distro, the ARM64 `.deb`, shown through Termux:X11), and the APK port in
artcraft-android, which is no longer kept up. This plan makes an APK built from this
repository.

## What is there already

- `coiman-ide` builds for `aarch64-linux-android` and CI checks it with clippy, for `main` and pull requests.
- The hooks in [PORTING.md](PORTING.md): programs routed elsewhere (`set_command_router`),
  terminals started elsewhere (`set_terminal_starter`), a file picker, status bar items, taps.
- Phone-sized parts: Settings on narrow screens, Coiman's own keyboard for code
  (`workbench.code_keyboard`), the File Manager listing the phone's storage, a tap placing the
  cursor.
- The rest of the toolchain on this computer: the Android Rust target, Java 21, `adb`. The
  Android SDK, the NDK, Gradle and `cargo-ndk` are not here (downloads, asked for first).

## The hard part: running programs

Coiman runs programs all the time: git, cargo, compilers, language servers, the terminal's
shell. An Android app can't run programs it writes to its own storage (Android 10 and later
refuse it). The first plan, kept here for reference, handed every program to Termux; it was
replaced on 2026-12-11 by a terminal of the app's own (below):

- A small helper, `coiman-bridge`, runs inside Termux. The app reaches it through a local
  socket and asks it to start a program or a terminal. The bridge answers with the output, the
  input, the exit code and a way to stop it.
- In the app, `set_command_router` and `set_terminal_starter` send everything to the bridge.
  Nothing else in Coiman changes.
- The user installs Termux, then the bridge (one command, shown by the app). With no Termux,
  Coiman still opens, edits and saves files, and says why Run, Git and the terminal are off.
- The socket is on the phone only: the app connects to nothing outside it.

To check first, on the phone: which socket works between two apps (a local TCP port needs the
network permission; an abstract Unix socket may be refused by Android's security rules).

## A terminal of its own instead of Termux

Asked for on 2026-12-09 (users of the APK port, comparing with AndroidIDE and similar apps):
a terminal in the app, without installing Termux. How such apps do it, and what it would cost:

- They carry a small Linux system (a "bootstrap": a shell, core tools and a package manager)
  and unpack it into the app's own folder on the first start. Packages beyond it (git,
  compilers, language servers) are downloaded when asked for.
- Termux's own packages can't be used as they are: their paths name Termux's folder
  (`/data/data/com.termux/files/usr`). They have to be built again for Coiman's folder, or the
  terminal runs them through a translation layer, which is slower.
- Android 10 and later refuse to start programs from an app's own storage when the app says it
  was made for Android 10 or later (target SDK 29+). These apps say they were made for Android 9
  (target SDK 28). Google Play refuses such apps, so this works only for an APK from the
  releases page, F-Droid or similar.
- The bootstrap adds tens of MB to the APK, or is a download on the first start (with an okay).

**Decided 2026-12-11: a terminal of its own.** Not being on Google Play is accepted, for more
freedom for the user: the APK comes from the releases page (and F-Droid later). Step 4 below is
now the built-in terminal, not the Termux bridge:

- The manifest's target SDK goes to 28 with that step (not before: it changes how the app behaves
  and has to be tested with it). The lowest Android stays 8.0.
- A bootstrap built for Coiman's folder (`/data/data/<Coiman's package>/files/usr`), from the
  termux-packages build scripts. Its source, licences and size are listed, and the download
  asked for, before anything is fetched. It is unpacked on the first start, with an okay.
- Packages beyond it (git, python, clang, language servers) come from a package repository
  built the same way, installed when the user asks, as in Termux.
- `set_terminal_starter` and `set_command_router` start programs in it, so the rest of Coiman is
  the same as on the desktop. Termux, if installed, isn't needed.

The error some users saw, `coiman-<n>-<hex>.pty.sh: No such file or directory` under
`/data/data/com.termux/files/usr/tmp`, comes from the APK port, not from this repository.

## Steps

| Step | What | Done when |
|---|---|---|
| 1. Try it | Download the SDK pieces (with an okay). Build an APK that only opens Coiman (no Termux). Install it on the phone with `adb`. | Coiman opens on the phone from its own icon, a file can be edited and saved. |
| 2. The app shell | A Gradle project in `android/` around `libcoiman_ide.so`, built with `cargo-ndk`. GameActivity in place of NativeActivity: the phone's own keyboard (and its input methods) and screen readers come with it. Back button, rotation, screen insets (notch, bars), pausing and resuming without losing work. | Typing with the phone's keyboard, turning the phone, leaving and coming back all work. |
| 3. Files | Folders on the phone's storage (the "all files" permission, asked for with an explanation) and the app's own folder. | Open a folder on the phone's storage, edit, and find the change from another app. |
| 4. Its own terminal | Target SDK 28. The bootstrap for Coiman's folder, unpacked on the first start; packages on request. Programs, terminals, stopping, resizing (see "A terminal of its own" above). | git, python and a language server run from the app, the terminal works, with no Termux. |
| 5. Extensions | Extensions run as on the desktop (wasmtime compiles them in memory, which Android allows; to be checked). | The Extensions view installs and runs one. |
| 6. Release | APK signed with your key (kept as a CI secret), built in CI and attached to each GitHub release. F-Droid later; not Google Play (target SDK 28, decided 2026-12-11). | A release has an APK that installs over the last one. |

## Step 4: the terminal, so far

- `.github/workflows/android-bootstrap.yml` (run by hand) builds the Linux system from
  termux-packages at a fixed commit, with Coiman's package name, for 64-bit ARM: the base
  system (bash, coreutils, apt and the rest) plus python and git. Only what those need to run goes
  in (`scripts/android_runtime_debs.py`), not what was built to build them. Its artifact has the
  zip, its SHA-256 and each package's version and licence (`PACKAGES.txt`).
- `scripts/android-apk.ps1` puts the zip in the APK when it is in
  `target\android\assets\bootstrap-aarch64.zip`.
- On the first start the app unpacks it into `files/usr` (`coiman_core::terminal::bootstrap`):
  beside it first, moved into place only when complete; links from `SYMLINKS.txt`; every file
  runnable by the app only. Then the terminal and Run use its bash and programs (`PREFIX`,
  `PATH`, `TMPDIR` set before anything else starts). An APK without it uses `/system/bin/sh`.
- Target SDK 28, so Android 10 and later start programs from the app's folder.

Checked on the owner's phone on 2026-12-13 (2201116SG, Android 13): bash, git, Python, Ctrl+C, and
input after a program ended.

### What the system lacks: an Ubuntu beside it

Java, clangd, Node.js and most language servers aren't in the system, and packages for it have to be
built one by one (below). So `linux` (`android/linux/linux`, put among the system's programs) keeps an
Ubuntu 24.04 in `files/linux/ubuntu` and runs its programs through `proot`, with no root:

- `linux install <names>` downloads Ubuntu's base (29 MB, checked against its SHA-256) the first time,
  then the packages. The sets `java`, `cpp`, `node`, `python`, `go`, `rust` and `csharp` name what a
  language needs, its server included.
- Each of Ubuntu's programs gets a link in `files/linux/bin`, after the system's own on `PATH`; so
  `clangd` or `java` just work, in the terminal, in Run and for Coiman. Python's are in
  `files/linux/first`, before it: Ubuntu's has pip and tkinter.
- Programs that open windows draw on a VNC screen of their own (TigerVNC, on a Unix socket in the
  app's folder, so no other app or network reaches it). Coiman shows it in the **App window** tab
  (`coiman_core::screen`).
- An app update adds to the system the programs that came since (`bootstrap::add_missing`); what is
  there stays.

Checked on the same phone, the same day: clangd, TypeScript's server, pyright and Java's server
(errors, completion or hints in each; Java's in a Maven project with JavaFX), Coiman's own offer
installing Java's server, and windows of JavaFX, Swing and tkinter. With one server running, about
150 MB for it and 190 MB for Coiman; Java's takes more. Not checked yet: Go, Rust and C#, a phone
turned on its side, and Ubuntu on a tablet.

### Packages on request (a draft, 2026-12-12)

Termux's servers can't be used: their packages name Termux's folder. As built, though, the system
asks them: `apt`'s source is Termux's, and Termux's `pkg` picks one of its servers each time. So:

- `packaging/android/pkg` is Coiman's own `pkg`: `install`, `uninstall`, `upgrade`, `search` and
  the rest, through `apt`. It connects only when one of them is typed.
- `scripts/android_repo.py` puts it and Coiman's source in the system (in the zip when the APK is
  packed, and in the recipes when packages are built). With no key in the repository yet, there is
  no source, and `pkg install` says so.
- `.github/workflows/android-packages.yml` (run by hand) builds the packages asked for, and what
  they need to run, from the same termux-packages commit as the system. It makes a repository of
  them and has a real `apt` read it. Without **publish** it stops there, signed with a key made for
  the run. With it, the packages go on a release of their own, `android-packages`, marked as a
  pre-release. Packages published before stay in the list, if the key really signed it.
- The build runs other people's scripts, so it has neither the key nor the right to write here.

To turn it on, once the terminal works on the phone:

1. The owner makes the signing key on their own computer, and keeps a copy somewhere safe. Without
   it, no update can reach the terminals that trust it:

       gpg --quick-generate-key "Coiman IDE packages" ed25519 sign never
       gpg --output packaging/android/coiman-packages.gpg --export "Coiman IDE packages"
       gpg --armor --export-secret-keys "Coiman IDE packages"

   The second file is public and goes into Git. What the third prints is secret: it goes into the
   GitHub secret `ANDROID_REPO_KEY` and nowhere else. A GitHub runner can't type a passphrase, so
   this key has none.
2. Run the workflow without **publish**, then with it, for a few small packages. Then one large one
   at a time: a job may last 6 hours, and clang or Node.js may not fit.
3. Build the bootstrap and the APK again, so they carry the key, and try `pkg install make`.

Open questions: whether clang fits in 6 hours; a move to a newer termux-packages commit (the system
and every package have to be built again together); a release holds 1,000 files, and old versions
are kept. Packages' install scripts haven't been tried on the phone either: the bootstrap leaves
its own for the first login shell to run.

## Step 1: what was built

- `crates/coiman-android`: the library Android loads, `libcoiman_android.so`. It points Coiman's
  home, settings and temporary folders at the app's own storage, makes a `projects` folder there
  and opens Coiman on it.
- `android/AndroidManifest.xml`: a NativeActivity around the library, no Java code, full screen.
- `scripts/android-apk.ps1`: builds the library with the NDK, packs and signs the APK with the
  SDK's tools (no Gradle), and with `-Install` puts it on the plugged-in phone and starts it.
  `-Release` builds it optimized. It signs with the debug key in `%USERPROFILE%\.android`, made
  on first use; that key never goes into Git.

Checked on the phone (2201116SG, Android 13): the app opens from its icon, the phone's keyboard
types into the editor, and **File > Save** saves a new file through Coiman's own File Manager.

Checked on the owner's phone on 2026-12-11, with the test APK built that day: a finger dragged
over the code scrolls it, holding still for half a second selects the word and then drags the
selection, and a tap places the cursor (reported in a Discord video: dragging used to select).

Found, for step 2:

- `Ctrl` shortcuts from a hardware keyboard arrive without `Ctrl` (winit's NativeActivity sends
  no modifier keys). The menus work.
- ~~The app draws under the status bar unless full screen.~~ Done on 2026-12-13: it keeps clear of
  the bars and the keyboard, and Back closes what is on top.
- ~~A menu stays open after an item is tapped. The File Manager is wider than a phone screen; some
  icons show as boxes.~~ Done on 2026-12-13, seen on the phone: one tap opens a folder, and symbols
  come from Android's own fonts.

Seen on the phone (2201116SG) on 2026-12-13: a JavaFX project opened, Run pressed once, its window
shown; typing, a button and a long press (right click) reach it; completion in JavaFX code; **Close**
ends the program. Not seen yet: turning the screen, two fingers in a program's window.

Seen on the tablet (SM-X510, Android 16) on 2026-12-13: the terminal; typing with the tablet's own
keyboard in the editor, the terminal and Settings (a suggestion taken, an accent, fast typing); the
keyboard called once and staying; a field in Settings kept in sight above it; unsaved text and the
cursor back after Android had closed the app; a job going on with the app out of sight, its
notification, and **Stop** in it. Not seen yet: typing by swiping or by voice, and Gboard (a crash with
it was reported; what is thought to be its cause is fixed).

## The list agreed on 2026-12-13

All of it is built. What was seen on the tablet:

- Files from other apps: a file handed to Coiman opens.
- Selection handles, and the small bar with Cut, Copy and Paste.
- The App window beside the code (**Show beside the code**), the mouse wheel in it, **Close**; `Ctrl`
  shortcuts from a (simulated) hardware keyboard.
- **Language: Set Up Languages...** opens with the free space and each set's size.
- Wrapped lines keep their indent, and a tap lands on the right letter.
- A recent project opened the way the app icon's shortcut does it.

Not seen on a device yet: a language installed or removed from that page; the key vibration (the tablet
seems to have no motor); a real pen, mouse or keyboard; DeX and split screen; the tablet held upright;
the storage permission and **This device**; Coiman picked in another app's **Open with** list; two
fingers to undo. All of it is still to be seen on the phone.

## Needed from the owner

- An okay for the downloads in step 1 (file, source and size given for each).
- The phone plugged in for each step's test (2201116SG).
- A signing key for step 6 (made by the owner; it never goes into Git).

## Where it fits

Decided 2026-12-05: no release of its own. The steps go on beside the releases in
[ROADMAP.md](ROADMAP.md), a step when there's room; the planned releases come first. Each step
is noted in the CHANGELOG of the release it lands in.

Until step 6, the step 1 APK is attached to releases by hand as a test, from 0.10.0 on
(`coiman-ide-<version>-android-arm64-test.apk`, built with `scripts/android-apk.ps1 -Release`
at the release's tag). It is signed with the debug key, so the first APK signed with the
project's key won't install over it.
