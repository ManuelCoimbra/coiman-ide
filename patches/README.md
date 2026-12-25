# Patched crates

Crates from crates.io with a change Coiman needs that isn't upstream yet. Each is the published
crate as it was, plus the change, and is used through `[patch.crates-io]` in the workspace's
`Cargo.toml`. When the change is released upstream, the folder goes.

## winit 0.30.13

The window and its input. License: Apache-2.0, as the original
(<https://github.com/rust-windowing/winit>). Its docs, examples and tests are left out.

The change, in `src/platform_impl/android/mod.rs` (`modifiers_changed` and `mouse`), is for Android
only:

- Shift, Ctrl, Alt and Meta of a hardware keyboard are told, so its shortcuts work.
- A mouse is a mouse: it hovers, has its buttons and its wheel. It was a finger before.
- A touchpad's press is the mouse's; its two-finger scroll stays a touch, as Android sends it.
- No window event is told before there is a window. Focus or a turned device could come first, and
  eframe then ended the app as it started.
- A pen hovers; it touches as a finger does, and with its button held it drags as a mouse.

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

Another, in `src/text/font_face.rs` (`rasterize_color_glyph`): a color glyph wider than two letters,
as the flag of Qatar is, has room for its whole width. It was cut off on the right.

A third, in `src/text/emoji.rs` and `src/text/family.rs`: emojis are taken from a font with colors, even if one
without is before it, and signs that have an emoji form (▶, ⚠, ❤) from one without, unless U+FE0F or a skin tone
follows. The lists are those of Unicode 17.

## oxc_data_structures 0.156.0

A part of oxc, which turns TSX into JavaScript for React Preview. License: MIT, as the original
(<https://github.com/oxc-project/oxc>).

The change is one line in `Cargo.toml`: `default-features = false` for `ropey`. Cargo builds one
`ropey` for the whole program, with the features that anyone asks for. With the default ones a form
feed, a lone `\r`, U+000B, U+0085, U+2028 and U+2029 end a line, and they did in the editor too, whose
line numbers then weren't those of Git and compilers. In oxc it only changes the lines it counts in
code with such characters.

Its version must be the one `oxc_transformer` asks for: with another, Cargo leaves the patch out, and
the test `only_a_line_feed_ends_a_line` in `buffer.rs` fails.
