# Plan: Coiman IDE as an Android app

A plan, under way: step 1 is done. Before it Coiman ran on a phone two ways, neither its own: inside Termux
(proot-distro, the ARM64 `.deb`, shown through Termux:X11), and the APK port in
artcraft-android, which is no longer kept up. This plan makes an APK built from this
repository.

## What is there already

- `coiman-ide` builds for `aarch64-linux-android` and CI checks it with clippy on each push.
- The hooks in [PORTING.md](PORTING.md): programs routed elsewhere (`set_command_router`),
  terminals started elsewhere (`set_terminal_starter`), a file picker, status bar items, taps.
- Phone-sized parts: Settings on narrow screens, the on-screen keyboard
  (`workbench.soft_keyboard`), the File Manager listing the phone's storage, a tap placing the
  cursor.
- The rest of the toolchain on this computer: the Android Rust target, Java 21, `adb`. The
  Android SDK, the NDK, Gradle and `cargo-ndk` are not here (downloads, asked for first).

## The hard part: running programs

Coiman runs programs all the time: git, cargo, compilers, language servers, the terminal's
shell. An Android app can't run programs it writes to its own storage (Android 10 and later
refuse it). So the app keeps editing to itself and hands every program to Termux:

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

## Steps

| Step | What | Done when |
|---|---|---|
| 1. Try it | Download the SDK pieces (with an okay). Build an APK that only opens Coiman (no Termux). Install it on the phone with `adb`. | Coiman opens on the phone from its own icon, a file can be edited and saved. |
| 2. The app shell | A Gradle project in `android/` around `libcoiman_ide.so`, built with `cargo-ndk`. GameActivity in place of NativeActivity: the phone's own keyboard (and its input methods) and screen readers come with it. Back button, rotation, screen insets (notch, bars), pausing and resuming without losing work. | Typing with the phone's keyboard, turning the phone, leaving and coming back all work. |
| 3. Files | Folders on the phone's storage (the "all files" permission, asked for with an explanation) and the app's own folder. A folder shared with Termux, so the bridge sees the same files. | Open a folder, edit, and find the change from Termux. |
| 4. The bridge | `coiman-bridge` in this repository, built for Termux. Programs, terminals, stopping, resizing. | git, cargo and a language server run from the app, the terminal works. |
| 5. Extensions | Extensions run as on the desktop (wasmtime compiles them in memory, which Android allows; to be checked). | The Extensions view installs and runs one. |
| 6. Release | APK signed with your key (kept as a CI secret), built in CI and attached to each GitHub release. F-Droid later; Google Play only if its rules on running programs and "all files" allow it. | A release has an APK that installs over the last one. |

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

Found, for step 2:

- `Ctrl` shortcuts from a hardware keyboard arrive without `Ctrl` (winit's NativeActivity sends
  no modifier keys). The menus work.
- The app draws under the status bar unless full screen: insets are not handled yet.
- A menu stays open after an item is tapped.
- The File Manager and the Welcome page are wider than a phone screen; some icons show as
  boxes (no icon font for them on Android).

## Needed from the owner

- An okay for the downloads in step 1 (file, source and size given for each).
- The phone plugged in for each step's test (2201116SG).
- A signing key for step 6 (made by the owner; it never goes into Git).

## Where it fits

Decided 2026-12-05: no release of its own. The steps go on beside the releases in
[ROADMAP.md](ROADMAP.md), a step when there's room; the planned releases come first. Each step
is noted in the CHANGELOG of the release it lands in.

Until step 6, the step 1 APK is attached to releases by hand as a test, from 0.10.0 on
(`coiman-ide-<version>-android-arm64-test.apk`, built with `scriptsndroid-apk.ps1 -Release`
at the release's tag). It is signed with the debug key, so the first APK signed with the
project's key won't install over it.
