# Baseline

What Coiman costs today, before any CM is in it: Phase 0 of the
[execution plan](../../docs/cm-integration/EXECUTION_PLAN.md). It needs no CM.

The results and what they mean are in [BASELINE.md](../../docs/cm-integration/BASELINE.md).

## Run it

```sh
sh experiments/baseline/measure.sh /tmp/coiman-baseline
```

On Linux, with what Coiman needs to build, and `bc`. With `xvfb-run` and `libxkbcommon-x11-0` it also measures how long the
program takes to start, and the memory of an empty window. Run it as a normal user: one test fails for root.
It takes a while, since it builds Coiman from nothing twice, and needs about 20 GB. Close other programs first.

It works in a clone of the last commit, in the folder you name, so your files and your `target/` stay as they are.
Changes that are not committed are not measured, except in `find-bench`, which reads the `find.rs` of your folder.

| File in that folder | Contents |
|---|---|
| `environment.txt` | Commit, system, processors, tools, size of the program |
| `timings.tsv` | Step, seconds, exit code, command |
| `find-bench-1.md` to `-3.md` | The search engine, three times |
| `startup-*.txt` | Milliseconds until the window is ready, and until the first frame |
| `idle.txt` | Memory of an empty window |
| `log.txt` | All that the commands printed |

## Only the search engine

```sh
cd experiments/baseline/find-bench
cargo run --release                       # the table
cargo run --release -- --write <folder>   # the texts it searches, for the CM version to read
```

It compiles `crates/coiman-core/src/editor/find.rs` itself, not a copy, with the versions of `regex` that Coiman uses.

## Known limits

- Only Linux. Windows, macOS and Android have no numbers yet.
- Clean builds are timed once in a run.
- On a virtual screen the processor draws the window, so starting is slower than on a computer with a graphics card.
