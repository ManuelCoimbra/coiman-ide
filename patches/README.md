# Patched crates

Crates from crates.io with a change Coiman needs that isn't upstream yet. Each is the published
crate as it was, plus the change, and is used through `[patch.crates-io]` in the workspace's
`Cargo.toml`. When the change is released upstream, the folder goes.

## epaint 0.37.0

egui's text layout. License: MIT or Apache-2.0, as the original
(<https://github.com/emilk/egui>).

The change, in `src/text/text_layout.rs`, puts right-to-left text (Hebrew, Arabic, Urdu) in order,
following the Unicode Bidirectional Algorithm through the `unicode-bidi` crate:

- A right-to-left run is kept in reading order after shaping, so each glyph still stands for the
  character at its index, as the cursor and selection code expect.
- After wrapping, a row with right-to-left letters has its pieces placed in display order. Rows
  without any are left as they were.
- Each run is shaped in its bidi direction, so brackets in right-to-left text are mirrored. The
  levels are found over the whole text of the job, so a section with no right-to-left letters of
  its own still takes its neighbours' direction.
- A paragraph goes by its first letter, unless the job says `left_to_right` (a field added to
  `LayoutJob`): code does, so a comment in Hebrew keeps its `//` at the left.
- A row aligned to the right or centred is measured from its outermost letters, not from its
  first to its last.
- A section's `extra_letter_spacing` is kept in such a row, after each letter.

See docs/RIGHT-TO-LEFT.md.
