# cm-extensions

Coiman's extensions run from CM. They are WebAssembly components, and Coiman runs them with
[wasmtime](https://wasmtime.dev), a Rust library that also has an interface for C. This experiment asks whether a program in CM
can do the same through that interface. It can. Coiman does not use any of this, and it is no stage of the pilot.

| Path | Contents |
|---|---|
| `src/wasmtime.cm` | The 36 functions of wasmtime's C interface that are used, as CM sees them |
| `src/value.cm` | The values that an extension and its host give each other, from CM to C and back |
| `src/host.cm` | Loads and calls extensions, with the same limits as Coiman: 2 seconds for a call, 64 MB, and nothing but the functions it is given |
| `src/coiman.cm` | 13 of the functions that Coiman gives its extensions, with permissions and the sandbox of the open folder |
| `src/main.cm`, `rust/src/main.rs` | Run an extension through a script and print everything that it asks for: with CM, and with Coiman's own host |
| `wasmtime-c/` | Builds the C interface of wasmtime 50.0.0, the version that Coiman uses |
| `tests/` | The scripts, and a folder for the extensions to work in |

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names (0.20.1 is `b027f03` in the CM repository).
Tested on Linux x64 only.

```sh
CM=/path/to/cm sh test.sh      # the first time also builds wasmtime twice and coiman-core, some minutes
```

## What is the same

- `test-plugin`, `word-count` and the four built-in extensions say the same, line for line, with both hosts: 115 lines of status items,
  messages, panels, lists, colors, problems and errors.
- Paths that lead out of the open folder are refused: `..`, whole paths, and links to a file or folder outside.
- An endless loop is stopped after 2 seconds, and a crash ends only the extension. It can be loaded again.
- Permissions that are taken away while an extension runs.
- All 41 extension files in this repository load.
- 700,000 calls need no more memory than 3,000 (18 MB), and nothing stays allocated at the end.

## What is not here

- 51 of the 64 functions of `wit/plugin.wit`, such as jobs, serial ports, chat, graphs and storage. An extension that calls one is stopped.
  They need nothing new from CM or wasmtime: numbers, texts, lists, records and variants all work.
- A thread of its own for the extensions. Here the program waits for them.
- `.gitignore` is not looked at when files are listed.
- Extensions made for an older version of the interface get no explanation of their own.

## Speed

Microseconds for a call from the host to the extension and back, best of three runs. The extension calls the host again inside it.

| | CM 0.20.1 | CM after it | Coiman |
|---|---|---|---|
| Load `test-plugin` (40 KB) | 71,000 | 72,000 | 78,000 |
| Show a panel | 5 | 4 | 1 |
| Give the open file, 1 MB | 330 | 360 | 160 |
| Look for a file name among 30 files | 200 | 180 | 90 |
| Read a file of 1 MB and show it | 7,100 | 1,500 | 730 |
| `word-count`: count the words of 1 MB | 27,800 | 27,700 | 27,200 |

A call costs more because the C interface has one type for all values, whose parts are allocated one by one; Rust makes code for each
type when it is compiled. What an extension does itself takes the same time: wasmtime makes the machine code in both.

The program is 32 MB with wasmtime in it, 18 MB without the names for a debugger.

## What it showed about CM

- Structs like those of C, functions for C to call, and pointers were enough. No C or Rust was written for it.
- A function that C calls cannot use variables from outside it, so all functions for extensions are in one shared list, and wasmtime
  gives back the number of the one it calls.
- Copying memory to and from C was slow, and so were reading files and loops with `indexed()`. All of that is faster in the CM after 0.20.1.
- Why an extension stopped can only be told from the text of the error: the C interface has no number for it here.
