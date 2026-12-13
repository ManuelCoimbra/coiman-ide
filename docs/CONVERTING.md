# Converting code between languages

Researched 2026-12-13. It comes as an extension, **Convert Code**, that uses the compilers and
converters on the computer and installs nothing.

## What can be trusted

Conversions fall into three kinds, and Coiman says which one a result is.

| Kind | What it means | Examples |
|---|---|---|
| **Exact** | The compiler's own output: it is what runs | C, C++, Rust or Go to Assembly; Java and Python to bytecode; TypeScript to JavaScript |
| **Converted** | A converter made for the pair, with known limits | Python to C or C++; C to Rust; C to Go |
| **Suggested** | Written by an agent; may be wrong in ways that read well | Java to Kotlin; C++ to Rust; any other pair |

A study of 1,700 programs in five languages found that between 2.1% and 47.3% of what language
models translated was correct ([Lost in Translation](https://arxiv.org/abs/2308.03109)). So a
suggested conversion is never called done before both versions were run and compared.

## The converters

| From | To | With | Limits |
|---|---|---|---|
| C, C++ | Assembly | GCC or Clang | For the computer's own processor; Clang also for ARM64, RISC-V and WebAssembly |
| C, C++ | LLVM IR, preprocessed code | Clang; GCC or Clang | |
| Rust | Assembly, LLVM IR, MIR | rustc | One file without other crates |
| Go | Assembly | go | Not in the extension yet |
| Java | Bytecode | javac, javap | |
| Python | Bytecode | Python's own `dis` | Differs between versions of Python |
| TypeScript | JavaScript | The project's TypeScript; Node.js 22.13 or later | With Node.js, types are taken out; `enum` and namespaces aren't converted |
| Python | C, C++ | [Cython](https://cython.org) | All of Python, but the C calls Python's library, so Python is still needed, and it's long to read |
| Python | C++ | [Shed Skin](https://github.com/shedskin/shedskin) | C++ of its own that people can read, from a part of Python: one type per variable, few libraries, nothing dynamic |
| Python | Rust, Go, C++, Kotlin and others | [py2many](https://github.com/py2many/py2many) | Small programs; often needs finishing by hand |
| C | Rust | [c2rust](https://github.com/immunant/c2rust) | C99; keeps C's pointers, so nearly all of it is `unsafe` |
| C | Go | [ccgo](https://pkg.go.dev/modernc.org/ccgo/v4) | Hard to read; needs its own C library for Go |

Left to an agent: Java to Kotlin (JetBrains' converter runs only inside an editor of theirs or its
VS Code extension) and every pair not listed.

## Comparing how they behave

Both versions are built and run with the same arguments and the same input, and compared by what
they print, what they report as errors and their exit code. That is evidence, not proof: it says
nothing about input that wasn't tried.

- **Assembly** is assembled, linked and run, against the source built without optimizing. A
  difference nearly always means the source relies on something C doesn't promise.
- **Differences expected**: times, addresses, random numbers, and the order of sets. They show as
  differences, and the reader judges.
- Programs run with the user's rights, like any other run in Coiman, and only in a trusted folder.

## Steps

1. Exact conversions, each source line above what it became (**done**).
2. The check that both behave the same (**done** for C and C++).
3. Python to C and C++ with Cython and Shed Skin; then py2many, c2rust and ccgo.
4. Suggested conversions through the agent the user has, always followed by the check.
