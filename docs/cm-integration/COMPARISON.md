# Comparison: search in Rust and in CM

**Status:** Phase 3 of the [execution plan](EXECUTION_PLAN.md), measured on 2026-12-24 on Linux x64. The decision that follows
from it (Phase 4) is DEC-014 in [DECISIONS.md](DECISIONS.md).

**Since then:** the patterns of CM 0.20 remember the combinations that they have seen, as Rust's do. The numbers here are from CM 0.19.12, and
have not been measured again.

## In short

- **CM can do the job.** `experiments/cm-find` gives what `find.rs` gives, but for some rare patterns that it refuses.
- **It should not replace `find.rs`.** The editor searches again after every key while the find bar is open, on the
  thread that draws. In a file of 10,000 lines CM takes 5 to 38 ms, where `find.rs` takes less than 2. In one of 100,000
  lines it takes 56 to 366 ms, where `find.rs` takes less than 4.
- **Part of the reason is not CM.** The same process in Rust takes 15 to 36 ms for the 100,000 lines, all but 4 of them for
  JSON and sending. That is about a third of what CM takes for literal text, and a tenth for patterns. Messages with the
  whole text do not suit work that is done at every key.
- **For patterns it is `std.regex`:** 217 of 283 ms for the pattern at the line end.

## What was compared

| Name | What it is |
|---|---|
| CM | The process of `experiments/cm-find`, asked by the client in Rust |
| Rust process | `rust/src/bin/server.rs`: the same protocol, on `find.rs`. It passes the same tests |
| Rust function | `find.rs` by itself, as the editor calls it |
| Text kept | The process got the text before, with `open`, and a request has only its name |

CM 0.19.12 with clang 18.1.3 and `-O2`; rustc 1.97.0, release with thin LTO; the machine of the [baseline](BASELINE.md).
Coiman `4f1a695` with the tools of this commit. To repeat it: `CM=/path/to/cm sh experiments/cm-find/compare.sh <new-folder>`,
which takes 6 minutes, with nothing else running.

## Time of a request

Milliseconds. The middle one of three runs of the program, each the middle one of 40 requests (20 for 100,000 lines). At
most 10,000 matches, as in the editor. 100,000 lines are 3.3 MB.

| Lines | Operation | Search | CM | CM, text kept | Rust process | Rust process, text kept | Rust function |
|---:|---|---|---:|---:|---:|---:|---:|
| 1,000 | `find_all` | literal, any case | 1.6 | 1.4 | 0.9 | 0.8 | 0.12 |
| 1,000 | `find_all` | literal, match case | 1.4 | 1.1 | 0.7 | 0.6 | 0.02 |
| 1,000 | `find_all` | no match | 0.6 | 0.3 | 0.3 | 0.2 | 0.09 |
| 1,000 | `find_all` | regex, groups | 3.9 | 3.6 | 2.2 | 2.1 | 1.53 |
| 1,000 | `find_all` | regex, line end | 3.1 | 2.8 | 1.0 | 0.9 | 0.51 |
| 10,000 | `find_all` | literal, any case | 17 | 14 | 8.3 | 7.2 | 0.55 |
| 10,000 | `find_all` | literal, match case | 15 | 12 | 7.6 | 6.9 | 0.15 |
| 10,000 | `find_all` | no match | 5.4 | 1.9 | 1.4 | 0.3 | 0.13 |
| 10,000 | `find_all` | regex, groups | 38 | 35 | 6.3 | 5.4 | 1.86 |
| 10,000 | `find_all` | regex, line end | 30 | 26 | 5.0 | 3.3 | 0.68 |
| 100,000 | `find_all` | literal, any case | 119 | 69 | 34 | 20 | 1.35 |
| 100,000 | `find_all` | literal, match case | 95 | 52 | 36 | 21 | 0.41 |
| 100,000 | `find_all` | literal, whole word | 113 | 65 | 32 | 19 | 0.92 |
| 100,000 | `find_all` | accents, any case | 104 | 64 | 35 | 20 | 0.63 |
| 100,000 | `find_all` | no match | 56 | 15 | 15 | 0.7 | 0.49 |
| 100,000 | `find_all` | regex, groups | 366 | 321 | 36 | 21 | 3.69 |
| 100,000 | `find_all` | regex, line end | 283 | 246 | 36 | 20 | 1.55 |
| 100,000 | `replace_in_text` | literal, any case | 124 | | 42 | | 13 |
| 100,000 | `replace_in_text` | regex, groups | 389 | | 44 | | 15 |

The slowest 5% of the requests to CM took up to 25% longer in most rows. In 73 of the 123 numbers the three runs differed
by less than 15%; those of less than 1 ms differed by up to twice.

## Where the time of CM goes

Inside the CM process, with 100,000 lines (`src/parts.cm`, the middle one of 15 runs):

| Part | ms |
|---|---:|
| Read the request as JSON | 20 |
| Literal: find all 40,000 matches | 20 |
| Pattern at the line end: find all 20,000 matches | 217 |
| Count the characters, for places in characters | 3 |
| Make the answer, 10,000 matches | 4 |
| Write the answer as JSON | 11 |

- To keep the text saves 40 to 50 ms, and does nothing for the patterns.
- `std.regex` cannot stop after 10,000 matches. A part of the time goes into matches that nobody sees.
- The pattern itself is slow because all ways to match are followed one by one. Rust remembers the combinations that it
  has seen.

## Other costs

| | CM | Rust process |
|---|---:|---:|
| Start, until ready | 1.4 ms | 1.7 ms |
| A request without work | 0.07 ms | 0.07 ms |
| Memory after the start | 2 MB | 3 MB |
| Most memory, 10,000 lines | 14 MB | 13 MB |
| Most memory, 100,000 lines | 46 MB | 28 MB |
| Program | 0.28 MB | 3.0 MB |
| Program without debug symbols | 0.26 MB | 2.3 MB |
| Check for errors after an edit | 0.04 s | 0.11 s |
| Fast build after an edit | 0.43 s | 0.34 s |
| Release build after an edit | 2.0 s | 7.2 s |
| Release build from nothing | 2.0 s | 13.1 s |

Builds are the middle one of three. Those of CM keep nothing between them. Those of Rust from nothing include the crates
`regex` and `serde_json`; those of CM include its standard modules. For Coiman as a whole CM would be one more step, not a
replacement of the 12 s after an edit that the baseline has.

## Maintenance

| | CM | Rust |
|---|---:|---:|
| Lines of the search, without tests, comments and empty lines | 125 | 100 |
| Lines of the process | 113 | 111 |
| Lines that only an integration needs: the client | about 200 | |

- The code is about as long, and as easy to follow. CM needed its own `expand` for `$1` and `${name}`, as its rules differ.
- The language was not in the way. The work was in what the libraries do: the pilot led to CM 0.19.10, 0.19.11 and 0.19.12.
- Two engines have to agree for ever, or a search finds other things in one place than in another. It took 60,000 random
  cases to find the differences, and each new version of either can bring more.
- It also found a bug of Coiman that damaged files, fixed in 0.11.1.
- A second compiler would be needed for each system. Only Linux has been tried, not
  Windows, macOS or Android.

## Criteria of the testing strategy

| Criterion | Met |
|---|---|
| Passes all mandatory cases | Yes |
| Differences are documented | Yes, in [its README](../../experiments/cm-find/README.md) |
| Handles errors predictably, validates requests and answers | Yes |
| Reproducible, with instructions | Yes, on Linux |
| Results of performance | Yes, here |

## Limits

- One virtual machine, and texts made by a program. Real files have fewer matches, so the answer is shorter.
- Each edit added a comment, which is the cheapest kind.
- The client in Rust also costs time in both processes. It has not been taken out of the numbers.
