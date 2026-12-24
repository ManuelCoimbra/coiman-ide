# Right-to-left text and complex scripts

What Coiman IDE needed before its interface could be in Hebrew, Arabic (Darija, Masri, Levantine) and
Urdu, which are written from right to left, and in Hindi, whose letters change shape when joined.
They came with 0.11.0. The first three parts below are from before, checked on 2026-12-06 with egui 0.37;
[What was done](#what-was-done) says how it is now.

## What already worked

egui 0.37 shapes text with harfrust, a Rust port of HarfBuzz. A test window showed:

- Arabic and Urdu letters join as they should, and Hindi's vowel signs and conjuncts are drawn
  right.
- Text in a single direction reads right: "פתח קובץ" and "فتح الملف" come out from right to left.
- `Layout::right_to_left` already puts widgets from right to left.

## What didn't

- **Mixed text comes out in the wrong order.** egui has no bidirectional algorithm (Unicode
  Bidi, UAX #9). "שמור את main.rs עכשיו" is drawn as if the line ran left to right, so the words
  around the file name swap sides. Menus and messages mix the two all the time: file names, keys,
  numbers.
- **Nothing is mirrored.** Panels, menus, tree indents, checkboxes and text alignment all stay
  left to right.
- **Fonts.** The built-in fonts have no Arabic, Hebrew or Devanagari letters.
- **Urdu is usually written in Nastaliq**, a sloping style. Systems seldom have a Nastaliq font.

## How each was to be solved

1. **Order (bidi).** The `unicode-bidi` crate, already in the build through other crates,
   splits a line into runs of one direction and puts them in display order. Tried in the test
   window: each run became its own section of a `LayoutJob`, and "שמור את main.rs עכשיו" read
   right. Brackets around a number inside Arabic and spaces between runs still need care.
   Wrapped lines have to be reordered after wrapping, which happens inside egui's text layout. So
   the reordering goes into egui's `epaint` crate, patched in this repository
   (`[patch.crates-io]`), so every label, menu and the editor get it. The change is offered back
   to egui.
2. **Mirroring.** When the interface language is right to left, Coiman's own layout code swaps
   sides: the side bar and panels, menus, tree indents and row alignment. This is Coiman's code,
   not egui's, one area at a time.
3. **Fonts.** New fallbacks in `crates/coiman-core/src/appearance/fonts.rs`, found on the system:
   - Arabic and Hebrew: Segoe UI on Windows, Geeza Pro and SF Hebrew on macOS, Noto Sans Arabic
     and Hebrew or DejaVu Sans on Linux.
   - Devanagari: Nirmala UI on Windows, Kohinoor Devanagari on macOS, Noto Sans Devanagari on
     Linux.
4. **Urdu.** Shown in the Naskh style of the Arabic font above, as Windows itself does. When the
   system has a Nastaliq font (Windows' optional "Urdu Supplemental Fonts", Noto Nastaliq Urdu on
   Linux), it is used instead. Coiman downloads no font.

## Order of work

1. Fonts, so the letters show at all. **Done.**
2. Bidi in `epaint`: labels, menus and wrapped text first, then the cursor and selection in the
   editor. **Done.**
3. Mirroring, area by area. **Done.**
4. The translations: French needs none of the above and is done first. **Done:** French, Hebrew, Arabic
   (Egyptian, Darija and Levantine), Hindi and Urdu.

## What was done

- **Settings → Look → Direction** (`workbench.interface_direction`): Automatic mirrors the window
  when the interface language is written from the right (Arabic, Hebrew, Persian, Urdu and a
  few more); Right to left does it in any language, to try it before those translations exist.
  Mirrored now: the activity bar and the Islands rails, the side bar, the Agents panel and the
  panel docked at the side. Inside the side bar, the explorer's rows start at the right (indents,
  chevrons pointing left, names), and headings and notes align right. The first tab is the
  rightmost, and dragging a tab swaps it with the neighbour it passes on either side. Outline,
  Search (its box, toggles and results) and Source Control follow. Checked in the window on
  2026-12-11. The title bar too: the window's buttons at the left (close outermost), Run and
  Settings beside them, the project at the right; and the side bar's section headings.
  Settings: each option's name and help at the right, its control at the left, and the
  search and category chips above them. The menus (names at the right, keys at the left, smaller
  menus opening to the left), the Welcome page, the dock, the status bar and the Restricted Mode
  bar. Checked in the Dock, Islands and classic layouts on 2026-12-12. Then the right-click menus,
  the dialogs, the bottom panels, the Agents panel, the notebook and the page preview's bar. Code,
  diffs, code blocks and the terminal stay left to right on purpose.
- The Markdown preview goes by the text, not by the interface: a paragraph, list or quote whose
  first letter reads from the right is laid out from the right.
- A translation that starts with a name or a `{value}` gets a right-to-left mark when the catalog is
  read (`from_its_side` in `i18n.rs`), or the whole line would run from the left.

- `patches/epaint` (see [patches/README.md](../patches/README.md)) puts each row in display order
  with the `unicode-bidi` crate, after wrapping, and shapes each run in its own direction, so
  brackets in right-to-left text are mirrored. The levels are worked out over the whole text, not
  per section, because the editor splits a line into many sections.
- A paragraph's direction comes from its first letter (rule P2): a tab named "ملاحظات (2).md"
  reads from the right. When the interface is in a right-to-left language this is what it
  should do; in an English interface a file name starting in Arabic still reads from the right.
  The interface's own direction may decide this later, with mirroring. Code always reads from the
  left (`left_to_right`), so `// הערה` keeps its slashes at the left and only the words turn.
- The editor keeps letters that join or combine (Arabic, Hebrew points, Devanagari and the other
  scripts of India, Thai) in one piece, so the font shapes them, and pads the piece to its
  columns. On a line with right-to-left text the cursor, the selection, clicks and marks go by
  where each letter is drawn (`ui/bidi_row.rs`). Left and Right still move in reading order, and a
  line with inlay hints still goes by columns.
