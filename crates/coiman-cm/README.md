# coiman-cm

The components of Coiman that are written in [CM](https://github.com/ManuelCoimbra/cm-language). So far Emmet
([DEC-022](../../docs/cm-integration/DECISIONS.md)).

| Path | Contents |
|---|---|
| `cm/coiman.cm` | The functions that Rust calls |
| `cm/emmet.cm` | Emmet, with tests |
| `generated/coiman.c` | The C that CM makes of them. Not edited by hand |
| `cm-version` | The CM it was made with |
| `build.rs`, `src/lib.rs` | Compiles the C, and gives Rust safe functions |

Building Coiman needs no CM. The C is compiled like the grammars of tree-sitter, by the same C compiler.

## To change something

1. Change `cm/`, and the version in Rust in `crates/coiman-core/src/editor/emmet.rs` the same way.
2. Build CM in the version of `cm-version`, from its repository.
3. Run this. It also checks the format of the CM code and runs its tests:

   ```sh
   CM=/path/to/cm python scripts/build-cm.py
   ```

4. `cargo test --workspace` compares the two versions, and fails if step 3 was forgotten.

## If it fails

A panic in the CM code ends only that call. Coiman writes it to its log and uses the version in Rust. A crash of the C code itself, or a full
stack, would end Coiman: that is why the limits of Emmet are tested with a stack of 1 MB.

To build Coiman without CM, remove `"cm"` from `default` in `crates/coiman-core/Cargo.toml`.

## Speed and size

Microseconds for one call on Linux x64 with CM 0.24.6: `cargo run --release -p coiman-core --example emmet_speed`.

| | CM | Rust |
|---|---|---|
| `ul#nav>li.item$*5>a{Item $}` | 23 | 7 |
| `m10-20` in CSS | 1.5 | 0.4 |
| `p` after 1,000 lines of HTML | 280 | 74 |
| `p` after 100,000 lines of HTML (5.6 MB) | 28,000 | 8,100 |

Coiman's target for a key is 4,000. The C code adds about 130 KB to the program and about 2 seconds to a build from nothing.

## To add a component

It gets a file in `cm/` and its functions in `cm/coiman.cm`. All go into this one library: two CM libraries in one program would
have some names twice. It needs a decision in `docs/cm-integration/DECISIONS.md` first.
