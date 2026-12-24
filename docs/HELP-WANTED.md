# Help wanted

Some of Coiman IDE needs a board, a computer, a program or an experience its makers don't have.
Those parts are written with stand-ins, half done, or not started. If you have what one of them
needs, half an hour of trying it is worth as much as code.

Nobody owes anything: no deadlines, no schedule, and you can stop at any time. There is no pay.
Your name goes in the [changelog](../CHANGELOG.md) if you want it there.

## Ways to help

| Way | What it takes | What you do |
|---|---|---|
| **Try** | A little time, and the thing in the list | Follow the steps of one row and say what happened |
| **Lend a sample** | Files or output you may share | Send what a real tool or device prints, so stand-ins match it |
| **Say how you work** | Experience | Tell us what the feature should do, before anyone writes it |
| **Build** | Rust | Write it, as an extension ([CONTRIBUTING.md](../CONTRIBUTING.md)) |

Trying things that already exist comes first: it finds mistakes in what people use today.

## What is needed

**Try** means something is there to try. **Build** means there isn't yet; the rows are in
[SPEC-COVERAGE.md](SPEC-COVERAGE.md), which says what is missing.

### Boards and electronics

| You have | Try | Build |
|---|---|---|
| A board with a serial port (Arduino, ESP32, Pico, any) | Serial Monitor: text, hex, plot, DTR and RTS (tried with a pipe only) | Arduino, ESP-IDF and PlatformIO projects, flashing |
| A debug probe (ST-Link, J-Link, CMSIS-DAP) | Remote Debugging against its gdb server | OpenOCD and probe-rs, peripheral registers |
| I2C or SPI devices, or a logic analyser | | Inspection of both |
| A cross compiler you use | Binary Size on its firmware | Cross-compilation, linker and board profiles |

### Phones

| You have | Try | Build |
|---|---|---|
| An Android phone or emulator | Android: devices, logcat, shell, installing an APK | SDK and emulators, APK inspection, building and signing |
| A Mac with Xcode | | iOS projects and simulators |

### Graphics and computing on the graphics card

| You have | Try | Build |
|---|---|---|
| An NVIDIA card and CUDA | | Monitoring, CUDA debugging |
| An AMD or Intel card | Shaders: problems and live preview on its driver | Monitoring |
| RenderDoc, Vulkan or OpenGL work | Shaders | Frame capture, validation layers |

### Game engines

| You have | Try | Build |
|---|---|---|
| Godot | Its language server in Coiman | Scenes, running, debugging |
| Unity | Editing its C# | Project files, running, debugging, profiling |
| Unreal Engine | Editing its C++ | Project files, building, profiling |

Use a project of your own or one you may share. Nothing of an engine's code goes in this
repository.

### Computers

| You have | Try | Build |
|---|---|---|
| Linux, on X11 and on Wayland | The packages; files dropped and pasted; the terminal; screen scaling | Dragging files out, the page preview |
| A Mac | Everything: the app is built, tested and started on one by the checks, never used there by hand | Dragging files out, the page preview |
| Windows on ARM | Starting, language servers, debugging | Packages |
| Linux on a processor with performance counters | | Recording and replaying a program (`rr`), reverse debugging |
| A hard disk, a network drive or a memory card | Saving: how long it takes, and pulling the plug on a copy of a file | |
| Little memory (8 GB or less) or an old processor | How it feels, with a project you know | Low memory mode |

### Reading and writing code in other ways

| You use | Try | Build |
|---|---|---|
| A screen reader (NVDA, JAWS, VoiceOver, Orca) | Opening, editing, searching and running a small project | What it doesn't say |
| Only the keyboard, or voice, or a switch | The same | What can't be reached |
| Larger text, other colours, or less motion | The same | What is hard to see |
| Chinese, Japanese or Korean input | Typing in the editor, the terminal and every box | |
| Arabic, Hebrew or another right-to-left script | The interface in it, and editing text in it | What is still in the wrong order or place |
| A keyboard that isn't Latin, or isn't QWERTY | Shortcuts | Shortcuts by place |
| Another language as your own | The interface in it: 18 of its languages were translated by AI and nobody has read them ([TRANSLATING.md](TRANSLATING.md)) | A language it doesn't have |

### Tools tried with stand-ins only

Their output was copied from their documentation. If you use one, run Coiman's panel for it and
compare with what the tool says itself.

- **Testing:** cargo-mutants, mutmut, Stryker, cargo-fuzz, Atheris, Hypothesis.
- **Data:** pandas and pyarrow (Parquet), NumPy files made by real work.
- **Infrastructure:** Docker and Compose with a running engine, kubectl, Helm, Terraform,
  ansible-lint.
- **Servers:** a remote folder over SSH on a machine far away, MongoDB, Redis, SQL Server and
  MySQL with real data.

## How to try something

1. Install the newest version, or build it ([README](../README.md)). Use a copy of a project,
   not the only one.
2. Pick one row. Do what its part of [FEATURES.md](FEATURES.md) says.
3. Open an issue on GitHub with:
   - the row, Coiman's version, and your system;
   - the device or program, and its version;
   - what you did, what you expected, what happened;
   - a picture or the text it showed, if it helps.

"It works" is a useful report too: it lets a row lose its "not checked".

## Before you send anything

- **Take out what is private:** keys, tokens, passwords, names, addresses, serial numbers, and
  code that isn't yours to share. Look in logs, pictures and file paths too.
- **Found a way to do harm?** Not in a public issue:
  [report it privately](https://github.com/ManuelCoimbra/coiman-ide/security/advisories/new). Only the
  project's maintainers see it until it's fixed.
- **Only try it on what is yours**, or where you were told you may: this goes for load tests,
  remote machines and devices above all.
- Flashing a board or signing a build can go wrong. Use one you can spare.

## Building one

Say so in an issue first, so two people don't write the same thing. Then
[CONTRIBUTING.md](../CONTRIBUTING.md) has the rules. The ones that surprise people:

- anything beyond editing is an extension, in a pack;
- nothing connects anywhere unless the user asks, and then through a program they have;
- nothing is installed or downloaded without asking;
- it has tests that run without the hardware (a stand-in), and a note of what was tried on the
  real thing;
- the code is under the project's [MIT licence](../LICENSE).

A part that only one person can test stays marked that way in
[SPEC-COVERAGE.md](SPEC-COVERAGE.md), with what they tried, so nobody takes it for more than it is.
