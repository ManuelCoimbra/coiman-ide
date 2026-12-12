# Translating the interface

Coiman IDE's menus, buttons, Settings and panels can be shown in other languages. This page says
where the translations are and how to fix one or add a language.

## Where they are

Each language is one file in `crates/coiman-core/locales/`, named by its code:

| File | Language |
|---|---|
| `pt-PT.toml` | Portuguese (Portugal) |
| `pt-BR.toml` | Portuguese (Brazil): only where Brazil says it differently; the rest comes from `pt-PT.toml` |
| `es.toml` | Spanish |
| `fr.toml` | French |
| `de.toml` | German |
| `it.toml` | Italian |
| `nl.toml` | Dutch |
| `pl.toml` | Polish |
| `cs.toml` | Czech |
| `uk.toml` | Ukrainian |
| `sv.toml` | Swedish |
| `tr.toml` | Turkish |
| `id.toml` | Indonesian |
| `zh-Hans.toml` | Simplified Chinese |
| `ja.toml` | Japanese |
| `ko.toml` | Korean |
| `ru.toml` | Russian |
| `hi.toml` | Hindi |
| `he.toml` | Hebrew |
| `ar-arz.toml` | Egyptian Arabic (Masri) |
| `ar-ary.toml` | Moroccan Arabic (Darija): only where it differs from `ar-arz.toml` |
| `ar-apc.toml` | Levantine Arabic (Syria, Lebanon, Jordan, Palestine): only where it differs from `ar-arz.toml` |
| `ur.toml` | Urdu |

German, Italian, Dutch, Polish, Czech, Ukrainian, Swedish, Turkish, Indonesian, Japanese, Korean,
Russian, Hindi, Hebrew, Arabic and Urdu were translated by AI and no native speaker has read
them yet: corrections are very welcome. Darija and Levantine were made from the Egyptian texts, mostly
by rule, so they need a reader most.

Each line is the English text, as the code has it, and its translation:

```toml
"Save All" = "Guardar tudo"
"Move {what} to the Recycle Bin?" = "Mover {what} para a Reciclagem?"
```

- Keep every `{name}` as it is: the program puts a file name, a number or the like there.
  `{{` and `}}` are a brace.
- `\t` before a shortcut (`"Copy\tCtrl+C"`) keeps the shortcut in its own column.
- Text missing from a file shows in English. Nothing breaks.
- In a right-to-left language, write the text as it reads and add no direction marks: the program
  adds one when a translation starts with a name or a `{value}`.
- A message that names a command ("Macro: Save...") uses that command's own translated title.
- `same.txt` lists texts that stay as written in every language: names such as `clangd`, keys,
  examples.

A text that changes with a number is listed by its English plural, with a form for each case the
language has (CLDR plural rules); `other` is always needed:

```toml
"{n} files" = { one = "{n} ficheiro", other = "{n} ficheiros" }
```

## How much is done

```
python scripts/i18n.py                 how many texts each language has
python scripts/i18n.py missing es      the texts Spanish lacks, as lines to fill in
python scripts/i18n.py stale es        texts in es.toml the code no longer has
python scripts/i18n.py bare            text the interface shows without t!, by file and line
python scripts/i18n.py check           both of the above at once; fails if any is found
```

`scripts/check.ps1`, and so CI, runs `check`: new interface text has to be wrapped in `t!` and
translated in every file before it goes in.

`cargo test -p coiman-core i18n` checks that every file reads and keeps each `{name}`.

## Adding a language

1. Add a file with the language's code (`ja.toml`), starting with a comment that names the
   language and the words chosen for "file", "folder", "save", "settings", "tab" and the like.
2. Add the language to `LANGUAGES` in `crates/coiman-core/src/i18n.rs` (its code, its name in its
   own language, the file), and its plural rule in `plural()` if it has one not there yet.
3. Add it to `LANGUAGE_CHOICES` in `crates/coiman-ide/src/app/shell/settings_ui.rs`.
4. Fill it with `python scripts/i18n.py missing ja`.

## Writing new interface text in the code

Wrap it in `t!`, with named values, so it can be translated:

```rust
ui.button(t!("Save All"));
ui.label(t!("Saved {name}", name = file_name));
ui.label(tn!("{n} file", "{n} files", count));
```

Text in a constant table can't call `t!`: mark it with `tx!("...")`, which leaves it as it is, and
translate the value where it is drawn with `t!(value)`. Command titles (`COMMANDS` in
`commands.rs`) and the Settings rows are translated where they are drawn, so they need neither.

Write whole sentences. Joining words made in English (`format!("No {} function", "next")`) leaves
the joined part English; give each case its own text, or use `tn!` for a count.

`bare` looks at text given straight to a button, label, hover text, heading, window title or the
status bar. A line with `i18n: as is` in it (a comment) is left alone: use it for names, codes and
examples that stay the same in every language.

## The documents on the website

`docs/pt/FEATURES.md` has the sections of [FEATURES.md](FEATURES.md) translated to Portuguese so far;
`python site/make.py` puts them on the Portuguese side of the website, and the rest stays in English.
Each section starts with a comment that names the English heading and marks the English text it was
translated from. When that text changes, `make.py` says so, and the page does too, until the translation
is brought up to date and takes the new mark. Buttons and commands have the names `pt-PT.toml` gives them.
