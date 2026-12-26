# coiman-cm

The components of Coiman that are written in [CM](https://github.com/ManuelCoimbra/cm-language). So far Emmet
([DEC-022](../../docs/cm-integration/DECISIONS.md)), the colors, fonts and selectors of CSS (DEC-023),
CSV tables (DEC-024), stack traces (DEC-025), the help for HTML (DEC-026), the rules of the project tree (DEC-027), the simple syntax colors (DEC-028), and the output of `dbg!` (DEC-029).

| Path | Contents |
|---|---|
| `cm/coiman.cm` | The functions that Rust calls |
| `cm/emmet.cm` | Emmet, with tests |
| `cm/css_sheet.cm` | Reading a style sheet, and how specific selectors are, with tests |
| `cm/css_color.cm`, `cm/css_names.cm` | Colors, with tests |
| `cm/css_fonts.cm` | Font families, with tests |
| `cm/table.cm` | CSV and TSV files as tables, with tests |
| `cm/html_tags.cm` | End tags, quotes, and the partner of a tag, with tests |
| `cm/html_complete.cm`, `cm/html_names.cm` | Suggestions in HTML and Vue, with tests |
| `cm/html_text.cm` | Small steps on texts for both |
| `cm/tree_folders.cm`, `cm/tree_files.cm` | What folders and files are, with tests |
| `cm/tree_templates.cm` | The texts of new files, with tests |
| `cm/light_colors.cm` | Simple syntax colors, with tests |
| `cm/light_rules.cm` | The words and signs of each language for them |
| `cm/stacktrace.cm` | Repairing stack traces and finding their frames, with tests |
| `cm/dbgout.cm` | Reading what `dbg!` printed, and taking its calls out, with tests |
| `generated/coiman.c` | The C that CM makes of them. Not edited by hand |
| `cm-version` | The CM it was made with |
| `build.rs`, `src/lib.rs` | Compiles the C, and gives Rust safe functions |

Building Coiman needs no CM. The C is compiled like the grammars of tree-sitter, by the same C compiler.

## To change something

1. Change `cm/`, and the version in Rust the same way: `editor/emmet.rs`, `language/css.rs`, `data/table.rs`, `launch/stacktrace.rs`, `launch/dbgout.rs`,
   `editor/auto_tags.rs`, `language/html_complete.rs`, `language/html_attributes.rs`,
   `language/light_syntax.rs`, `project/project_tree.rs` or `appearance/file_icons.rs` in `crates/coiman-core/src`.
2. Build CM in the version of `cm-version`, from its repository.
3. Run this. It also checks the format of the CM code and runs its tests:

   ```sh
   CM=/path/to/cm python scripts/build-cm.py
   ```

4. `cargo test --workspace` compares the two versions, and fails if step 3 was forgotten.

## If it fails

A panic in the CM code ends only that call. Coiman writes it to its log, each only once, and uses the version in Rust. A crash of the C code itself, or a full
stack, would end Coiman: that is why Emmet and `:is()` inside `:is()` have limits, which the tests go past.

To build Coiman without CM, remove `"cm"` from `default` in `crates/coiman-core/Cargo.toml`.

## Speed and size

Microseconds for one call on Linux x64 with CM 0.24.7: `cargo run --release -p coiman-core --example emmet_speed`, and `css_speed`.

| | CM | Rust |
|---|---|---|
| Emmet, on Tab: `ul#nav>li.item$*5>a{Item $}` | 22 | 6 |
| `m10-20` in CSS | 1.4 | 0.4 |
| `p` after 1,000 lines of HTML | 240 | 90 |
| `p` after 100,000 lines of HTML (5.6 MB) | 27,000 | 10,000 |
| CSS, after each change: colors of a rule | 5 | 4 |
| Colors of 9,000 lines of CSS | 4,300 | 3,200 |
| Colors of 4,000 lines of Rust | 450 | 440 |
| Font names of 9,000 lines of CSS | 2,700 | 2,500 |

Milliseconds for a CSV file of 1,000,000 rows (25.5 MB) with CM 0.24.8: `cargo run --release -p coiman-core --example table_speed`.

| | CM | Rust |
|---|---|---|
| Read the file | 84 | 38 |
| Filter | 37 | 69 |
| Sort by numbers | 186 | 247 |
| Sort by words | 214 | 233 |
| Colors of 1 MB, after each change of the text | 3 | 3 |

Microseconds for one line of a stack trace: `cargo run --release -p coiman-core --example stacktrace_speed`.

| | CM | Rust |
|---|---|---|
| Repair it | 0.6 | 0.3 |
| Find its frame | 1.8 | 0.8 |
| A line that has none | 0.3 | 0.7 |

Milliseconds for HTML: `cargo run --release -p coiman-core --example html_speed`.

| | CM | Rust |
|---|---|---|
| The partner of a tag, 10,000 lines between them | 5.5 | 3.9 |
| The partner on the same line, in a file of 10,000 | 0.8 | 3.7 |
| `</` after 64 KB, the most that is looked at | 0.8 | 0.15 |
| Suggest attributes | 0.036 | 0.021 |

Milliseconds for the project tree: `cargo run --release -p coiman-core --example tree_speed`.

| | CM | Rust |
|---|---|---|
| What a file of 200 lines is | 0.012 | 0.022 |
| What a file of 3,500 lines is | 0.42 | 0.65 |
| What belongs under what, 3,000 files | 2.4 | 1.0 |

Milliseconds for the simple syntax colors: `cargo run --release -p coiman-core --example light_speed`.

| | CM | Rust |
|---|---|---|
| 10,000 lines of Lean | 3.5 | 3.9 |
| 8,000 lines of COBOL | 2.3 | 2.1 |
| 4,000 lines of APL | 2.8 | 1.7 |

Milliseconds for the output of `dbg!`: `cargo run --release -p coiman-core --example dbgout_speed`.

| | CM | Rust |
|---|---|---|
| Values in 12,000 lines of output | 1.8 | 0.8 |
| 12,000 lines without a value | 0.15 | 0.15 |
| Take 3,000 calls out of 10,500 lines | 4.0 | 1.2 |

Coiman's target for a key is 4 ms. The C code adds about 930 KB to the program and about 14 seconds to a build from nothing.

In a library CM counts references for several threads, which costs about 5 ns each. In code that runs for every character, use `c.text` and the
like where they are, and do not give them a name of their own with `let`.

## To add a component

It gets a file in `cm/` and its functions in `cm/coiman.cm`. All go into this one library, which has CM's runtime once,
some 100 KB. It needs a decision in `docs/cm-integration/DECISIONS.md` first.
