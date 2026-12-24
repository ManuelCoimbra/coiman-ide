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
| `rust/src/bin/bench.rs` | The timings below |

## Run it

It needs Rust, a C compiler and CM in the version that [cm-version](cm-version) names, built from the tag or commit of that
version in the CM repository (0.19.12 is `93400c8`).

```sh
CM=/path/to/cm sh test.sh          # builds and tests
CM=/path/to/cm sh test.sh bench    # also times it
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
| `\p{L}`, `[[:alpha:]]`, `(?x)`, `(?U)`, `\a`, `\U00000041`, `\b{start}`, `\_`, `x{ 2 }` | `std.regex` does not have them |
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

On the machine of the [baseline](../../docs/cm-integration/BASELINE.md), with its texts, on 2026-12-24. Milliseconds, the
middle one of 40 runs (20 for 100,000 lines); one run of the program. CM includes sending the text and the answer. Measured with CM 0.19.11; 0.19.12 only changes what is an error.

| Operation | Search | 1k lines, CM | Rust | 100k lines, CM | Rust |
|---|---|---:|---:|---:|---:|
| `find_all` | literal, any case | 1.6 | 0.11 | 98 | 1.3 |
| `find_all` | literal, match case | 1.4 | 0.02 | 86 | 0.4 |
| `find_all` | literal, whole word | 1.8 | 0.08 | 99 | 0.9 |
| `find_all` | accents, any case | 1.4 | 0.05 | 100 | 0.7 |
| `find_all` | no match | 0.5 | 0.09 | 51 | 0.5 |
| `find_all` | regex, groups | 3.9 | 1.56 | 364 | 3.8 |
| `find_all` | regex, line end | 3.2 | 0.52 | 286 | 1.6 |
| `replace_in_text` | literal, any case | 1.0 | 0.20 | 113 | 13.4 |
| `replace_in_text` | regex, groups | 4.0 | 1.68 | 390 | 15.8 |

- The process is ready after 1.4 ms. A request without work takes 0.07 ms, so a second process costs little by itself.
- The program is 0.3 MB, and used at most 41 MB.
- With 100,000 lines, a search that finds nothing takes 51 ms. Most of that should be the text, 3.3 MB, that goes along with
  every request, but the parts have not been timed one by one.
