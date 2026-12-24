# cm-find

Find and replace, written in CM: the first stage of the pilot ([DEC-013](../../docs/cm-integration/DECISIONS.md)). It does
what `crates/coiman-core/src/editor/find.rs` does, in a process of its own that Rust talks to. Coiman does not use it.

| Path | Contents |
|---|---|
| `src/find.cm` | The search, with its tests |
| `src/main.cm` | The process: reads requests, writes answers |
| `rust/src/lib.rs` | The client. It checks every answer, and stops a process that does not answer in time |
| `rust/tests/same_as_rust.rs` | The same questions for CM and for `find.rs` |
| `rust/tests/contract.rs` | Wrong requests, wrong answers, and processes that end or hang |
| `rust/src/bin/server.rs` | The same process in Rust, to compare with |
| `rust/src/bin/bench.rs`, `src/parts.cm`, `compare.sh` | The measurements |

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names, built from the tag or commit of that
version in the CM repository (0.19.12 is `93400c8`).

```sh
CM=/path/to/cm sh test.sh                    # builds and tests, 1 minute
CM=/path/to/cm sh compare.sh <new-folder>    # measures, 6 minutes, Linux only
```

Tested on Linux x64 only. The tests with processes that misbehave need `sh`, and are left out on Windows.

## What is the same

- All that the tests of `find.rs` ask for, and the cases of
  [TESTING_STRATEGY.md](../../docs/cm-integration/TESTING_STRATEGY.md): 29 texts with 27 searches and 12 replacements.
- 60,000 random searches: 34,000 with a pattern that both take (5,480 of them with matches) gave the same, and for 23,171
  both said that the pattern is wrong. For the other 2,829, see below.

## What is not

**Patterns that Coiman takes and this refuses**, with an error that says why. None is known to find something else.

| Pattern | Why |
|---|---|
| `\p{L}`, `[[:alpha:]]`, `(?x)`, `(?U)`, `\a`, `\U00000041`, `\b{start}`, `\_`, `x{ 2 }` | `std.regex` does not have them. CM 0.20 has `\p{L}` |
| `a**`, `a+*`, `a?+`, `a{2}{3}` | `std.regex` wants `(?:...)` around what is repeated again |
| `a{1001}` | `std.regex` repeats by number up to 1000 times |
| `(?<n.x>a)`, `(?<é>a)` | Names of groups have ASCII letters, digits and `_` |
| `[a-z&&[^b]]`, `[a--b]`, `[a~~b]`, `[a[b]]`, `\<`, `\>` | Errors since CM 0.19.12. Before, `std.regex` took them for plain characters |

**A pattern that this takes and Coiman refuses:** `[\w-.]`, with a class, a `-` and a character. CM takes the `-` as itself.
The options `(?ii)` and `(?i-i)` are also only taken by CM. `find.cm` refuses `\0` itself, which `std.regex` takes and Coiman
does not.

The texts of the errors are others than those of Rust.

**The limit** only cuts the answer: all matches are looked for first, where Rust stops at the limit.

## Speed

A search takes 0.6 to 4 ms in a text of 1,000 lines, 5 to 38 ms in 10,000 and 56 to 366 ms in 100,000. The comparison with
Rust, and where the time goes, is in [COMPARISON.md](../../docs/cm-integration/COMPARISON.md).
