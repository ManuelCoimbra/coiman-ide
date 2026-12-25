//! The code editor widget: draws only the visible rows of a rope-backed
//! [`Document`], handles keyboard/mouse/IME/clipboard input itself, and keeps
//! its own scroll position. egui is only used for painting and raw input.

use egui::text::LayoutJob;
use egui::{Color32, Event, EventFilter, FontId, Key, Modifiers, Pos2, Rect, Sense, Stroke, TextFormat, Vec2};

use crate::buffer::{Buffer, Selection, index_at_col, tab_width, visual_width};
use crate::document::Document;
use crate::ui::bidi_row::{self, BidiRow};
use crate::ui::theme;
use crate::ui::touch::{self, Gesture};
use crate::ui::touch_handles::{self, End, Handles, Spot};
use coiman_core::editor::emoji::{Columns, picture_len};
use coiman_core::editor::macros::{self, Press, Recorder, Step};

pub(crate) const SCROLLBAR: f32 = 12.0;
/// The minimap's width, when it stands in for the scrollbar.
pub(crate) const MINIMAP: f32 = 96.0;
/// Height of one row and width of one column in the minimap.
const MINI_ROW: f32 = 2.0;
const MINI_COL: f32 = 1.0;
/// Width of the gutter strip (left of the text) where change markers sit.
const CHANGE_ZONE: f32 = 12.0;
/// Width of the strip at the gutter's left edge for test run buttons.
const RUN_ZONE: f32 = 14.0;
/// Width of the strip (left of the change markers) for fold chevrons.
const FOLD_ZONE: f32 = 14.0;
/// Width of the strip after the run buttons for the quick fix light bulb.
const BULB_ZONE: f32 = 14.0;
/// How far to look for a matching bracket around the cursor.
const BRACKET_SEARCH_LIMIT: usize = 20_000;
/// How far to look for a non-blank line when sizing indent guides on blank lines.
const GUIDE_SEARCH_LINES: usize = 100;

/// A part of the window that zooms on its own under Ctrl+wheel or pinch.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ZoomPart {
    Code,
    Terminal,
}

impl ZoomPart {
    /// Notes the part under the pointer for the app, which reads it next frame.
    pub fn mark_hovered(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("zoom_part"), self));
    }

    pub fn take_hovered(ctx: &egui::Context) -> Option<Self> {
        let id = egui::Id::unique("zoom_part");
        ctx.data_mut(|d| {
            let part = d.get_temp(id);
            d.remove::<Self>(id);
            part
        })
    }
}

/// Display options from settings.
#[derive(Clone, Copy)]
pub struct Options {
    pub font_size: f32,
    pub spacing: Spacing,
    pub word_wrap: bool,
    pub indent_guides: bool,
    /// Brighten the guide of the block holding the cursor.
    pub active_indent_guide: bool,
    pub rainbow_brackets: bool,
    /// Mark the partner of the tag the cursor is in.
    pub matching_tags: bool,
    /// Draw a guide down the bracket pair the cursor is in.
    pub bracket_pair_guides: bool,
    /// Draw the cursor as a block (Vim/Helix normal mode).
    pub block_cursor: bool,
    /// The cursor's shape, width and blinking, from settings.
    pub caret: Caret,
    pub smooth_scrolling: bool,
    /// Keep the enclosing symbol at the top while scrolling.
    pub sticky_scroll: bool,
    /// A picture of the whole file in place of the vertical scrollbar.
    pub minimap: bool,
    /// Draw the editor font's ligatures (`->`, `!=`), when it has them.
    pub ligatures: bool,
    /// Which pane this is, when the editor is split.
    pub pane: u8,
    /// Whether this is the focused pane; the other one leaves focus requests alone.
    pub active: bool,
}

/// Room around the code's letters (`editor.letter_spacing`, `line_spacing`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spacing {
    /// Points added after each character.
    pub letters: f32,
    /// A line's height, in times the font's own.
    pub lines: f32,
}

impl Default for Spacing {
    fn default() -> Self {
        Self { letters: 0.0, lines: 1.0 }
    }
}

impl Spacing {
    pub fn from_settings(s: &coiman_core::settings::EditorSettings) -> Self {
        Self { letters: s.letter_spacing.clamp(0.0, 6.0), lines: s.line_spacing.clamp(1.0, 3.0) }
    }
}

/// The text cursor's shape.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CaretShape {
    Line,
    Block,
    Underline,
}

/// How the text cursor is drawn (`editor.cursor_style`, `cursor_width`, `cursor_blink`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Caret {
    pub shape: CaretShape,
    /// Width of the line, or height of the underline.
    pub width: f32,
    pub blink: bool,
}

impl Default for Caret {
    fn default() -> Self {
        Self { shape: CaretShape::Line, width: 2.0, blink: false }
    }
}

impl Caret {
    pub fn from_settings(s: &coiman_core::settings::EditorSettings) -> Self {
        let shape = match s.cursor_style.as_str() {
            "block" => CaretShape::Block,
            "underline" => CaretShape::Underline,
            _ => CaretShape::Line,
        };
        Self { shape, width: s.cursor_width.clamp(1.0, 6.0), blink: s.cursor_blink }
    }
}

/// Half a blink: shown this long, then hidden this long.
const BLINK: f64 = 0.53;

/// Whether a blinking cursor shows now. It shows for a full beat after each move or edit, so
/// it never vanishes while typing, and asks for the next frame when it changes.
fn caret_shown(ui: &egui::Ui, heads: u64) -> bool {
    let id = ui.scope_id().with("caret_blink");
    let now = ui.input(|i| i.time);
    let since = ui.ctx().data_mut(|d| {
        let (last, start) = d.get_temp::<(u64, f64)>(id).unwrap_or((heads, now));
        let start = if last == heads { start } else { now };
        d.insert_temp(id, (heads, start));
        now - start
    });
    let beat = (since / BLINK).floor();
    let next = (beat + 1.0) * BLINK - since;
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(next.max(0.01)));
    (beat as u64).is_multiple_of(2)
}

/// Problem severity, as in LSP: 1 error, 2 warning, 3 information, 4 hint.
pub type Severity = u8;

/// A diagnostic shown in the text: a squiggle, plus the message after the
/// line for errors and warnings.
pub struct Mark {
    pub start: usize,
    pub end: usize,
    /// Line of `start`.
    pub line: usize,
    pub severity: Severity,
    pub message: String,
}

/// By line: (char column, text), sorted by column.
pub type Inlays = std::sync::Arc<std::collections::HashMap<usize, Vec<(usize, String)>>>;

/// Coloring on part of a line (columns in characters).
#[derive(Clone, Debug, PartialEq)]
pub struct Highlight {
    pub start: usize,
    pub end: usize,
    pub foreground: Option<Color32>,
    pub background: Option<Color32>,
    pub italic: bool,
    /// Struck through, as deprecated code is.
    pub strike: bool,
    /// A thin line around the background, where it would vanish into the editor's.
    pub frame: Option<Color32>,
}

/// How a run of text is set, besides its color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Look {
    italic: bool,
    strike: bool,
}

/// How a run of lines differs from the version in Git's index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Modified,
    /// Lines were removed just before `lines.start`.
    Deleted,
}

/// A gutter change marker.
pub struct ChangeMark {
    pub kind: ChangeKind,
    pub lines: std::ops::Range<usize>,
}

/// Underlined columns by line.
pub type Underlines = std::sync::Arc<std::collections::HashMap<usize, Vec<(usize, usize)>>>;

/// Extra things drawn over the text (language server and Git).
#[derive(Default)]
pub struct Decorations {
    /// Sorted by `start`.
    pub marks: Vec<Mark>,
    /// Coloring by line, in layers: later ones paint over earlier ones.
    pub highlights: Vec<std::sync::Arc<std::collections::HashMap<usize, Vec<Highlight>>>>,
    /// Misspelled words: columns by line.
    pub spelling: Option<Underlines>,
    /// Line and column where a word is still being typed: not underlined yet.
    pub spelling_typed: Option<(usize, usize)>,
    /// Text shown between characters, like inferred types.
    pub inlays: Option<Inlays>,
    /// Columns by line of characters to draw as `?`, since they may not show.
    pub hidden: Option<std::sync::Arc<std::collections::HashMap<usize, Vec<usize>>>>,
    /// Sorted by line.
    pub changes: Vec<ChangeMark>,
    /// Values printed by `dbg!`, shown after the end of their lines. Sorted by line.
    pub values: Vec<(usize, String)>,
    /// Blame text shown after the end of this line.
    pub blame: Option<(usize, String)>,
    /// Foldable regions (from the syntax tree or indentation).
    pub folds: Vec<coiman_core::editor::structure::FoldRange>,
    /// Breakpoints: (line, color, has a condition or log message).
    pub breakpoints: Vec<(usize, Color32, bool)>,
    /// The line the debugger is paused on.
    pub debug_line: Option<usize>,
    /// Bookmarked lines, sorted.
    pub bookmarks: Vec<usize>,
    /// Coverage marks, by line from 0.
    pub coverage: Vec<(usize, Color32)>,
    /// Columns to draw a line after.
    pub rulers: Vec<usize>,
    /// Columns to dim, from 1 and inclusive. An end of 0 runs on.
    pub dim_columns: Vec<(usize, usize)>,
    /// Lines with a runnable test, and its last result (gutter run buttons).
    pub runnables: Vec<(usize, Option<crate::ui::icons::Icon>, Color32)>,
    /// Lines with a color written on them, and it.
    pub color_marks: Vec<(usize, Color32)>,
    /// The line offering quick fixes, and the light bulb's color.
    pub bulb: Option<(usize, Color32)>,
    /// Words drawn as pictures over their own characters, by line: font names in their
    /// font. Not on the cursor's line, where the text is being edited.
    pub word_images: Option<std::sync::Arc<std::collections::HashMap<usize, Vec<WordImage>>>>,
}

/// A word drawn as a picture in the cells its characters take.
#[derive(Clone, Copy, Debug)]
pub struct WordImage {
    /// Char columns within the line.
    pub start: usize,
    pub end: usize,
    pub texture: egui::TextureId,
    /// The picture's size in points, drawn at the code font's size.
    pub size: Vec2,
    /// How far down the picture its text's baseline is, in points.
    pub baseline: f32,
}

/// Room a word picture keeps after its text's ink, in points.
pub const WORD_IMAGE_MARGIN: f32 = 2.0;

/// Where a word drawn as a picture sits in a row: the cells its characters take, and
/// where it was drawn instead, both in points from the row's text origin.
#[derive(Clone, Copy, Debug)]
struct WordShift {
    cells: (f32, f32),
    drawn: (f32, f32),
}

/// Where cell position `x` was drawn, in a row whose words were drawn as pictures.
fn shifted(shifts: &[WordShift], x: f32) -> f32 {
    let mut moved = 0.0;
    for s in shifts {
        if x < s.cells.0 {
            return x - moved;
        }
        if x < s.cells.1 {
            let into = (x - s.cells.0) / (s.cells.1 - s.cells.0).max(1.0);
            return s.drawn.0 + into * (s.drawn.1 - s.drawn.0);
        }
        moved = s.cells.1 - s.drawn.1;
    }
    x - moved
}

/// The cell position under drawn position `x`, in a row whose words were drawn as pictures.
fn unshift(shifts: &[WordShift], x: f32) -> f32 {
    let mut moved = 0.0;
    for s in shifts {
        if x < s.drawn.0 {
            return x + moved;
        }
        if x < s.drawn.1 {
            let into = (x - s.drawn.0) / (s.drawn.1 - s.drawn.0).max(1.0);
            return s.cells.0 + into * (s.cells.1 - s.cells.0);
        }
        moved = s.cells.1 - s.drawn.1;
    }
    x + moved
}

/// The syntax color of char `col` in `line`, before plugin coloring.
fn syntax_color(doc: &mut Document, line: usize, col: usize) -> Color32 {
    let spans = match &doc.ts {
        Some(ts) => ts.lines.get(&line).map(Vec::as_slice),
        None => doc.highlighter.spans(&doc.buffer, line),
    };
    let mut end = 0;
    for s in spans.into_iter().flatten() {
        end += s.len;
        if col < end {
            return theme::c32(s.color);
        }
    }
    theme::colors().editor_fg
}

impl Decorations {
    fn change_at(&self, line: usize) -> Option<&ChangeMark> {
        self.changes.iter().find(|c| c.lines.contains(&line) || (c.lines.is_empty() && c.lines.start == line))
    }
}

/// Gutter colors for changes (VS Code's defaults).
fn change_color(kind: ChangeKind) -> Color32 {
    match kind {
        ChangeKind::Added => crate::ui::signal::signal(Color32::from_rgb(0x2E, 0xA0, 0x43)),
        ChangeKind::Modified => crate::ui::signal::signal(Color32::from_rgb(0x00, 0x78, 0xD4)),
        ChangeKind::Deleted => crate::ui::signal::signal(Color32::from_rgb(0xF8, 0x51, 0x49)),
    }
}

/// What happened in the editor this frame, for popups and language features.
pub struct Output {
    /// Char under the mouse pointer (only over text) and the pointer position.
    pub hover: Option<(usize, Pos2)>,
    /// Char clicked with Ctrl held (go to definition).
    pub ctrl_click: Option<usize>,
    /// A gutter change marker was clicked: its line and the pointer position.
    pub change_click: Option<(usize, Pos2)>,
    /// A gutter run button was clicked: its line.
    pub run_click: Option<usize>,
    /// A code lens title was clicked: its line, and how far into the text drawn.
    pub lens_click: Option<(usize, usize)>,
    /// The breakpoint margin was clicked on this line.
    pub breakpoint_click: Option<usize>,
    /// The light bulb was clicked.
    pub bulb_click: bool,
    /// The text was right-clicked here: the app shows its menu.
    pub context_click: Option<Pos2>,
    /// A mouse shortcut put the cursor here.
    pub placed: bool,
    /// What Vim/Helix mode asked for this frame (`:w`, `:q`, clipboard).
    pub vim_effects: Vec<coiman_core::editor::vim::Effect>,
    /// Screen rectangle of the primary cursor.
    pub cursor_rect: Rect,
    /// Where the bar for what a finger selected goes: by these rows.
    pub touch_bar: Option<Rect>,
}

/// Color of a diagnostic severity (VS Code's defaults).
pub fn severity_color(severity: Severity) -> Color32 {
    match severity {
        1 => crate::ui::signal::signal(Color32::from_rgb(0xF1, 0x4C, 0x4C)),
        2 => crate::ui::signal::signal(Color32::from_rgb(0xCC, 0xA7, 0x00)),
        3 => crate::ui::signal::signal(Color32::from_rgb(0x37, 0x94, 0xFF)),
        _ => Color32::from_gray(0x99),
    }
}

pub fn editor_id(uid: u64, pane: u8) -> egui::Id {
    egui::Id::unique(("editor", uid, pane))
}

/// A text version and cursor position, which cached lookups are valid for.
type CursorKey = (u64, usize);
/// A start tag's name and its end tag's, as char ranges.
type TagPair = [(usize, usize); 2];

/// Per-document view state that survives between frames.
#[derive(Default)]
pub struct ViewState {
    /// Scroll offset in points (x: horizontal, y: vertical).
    scroll: Vec2,
    /// The tag pair found for (version, cursor), so it isn't looked for every frame.
    tag_pair: Option<(CursorKey, Option<TagPair>)>,
    /// The bracket pair around the cursor, for (version, cursor).
    enclosing: Option<(CursorKey, Option<(usize, usize)>)>,
    /// The bracket next to the cursor and its partner, for (version, cursor).
    bracket: Option<(CursorKey, Option<(usize, usize)>)>,
    /// Rows whose words were drawn as pictures, by start char, so a click finds its char.
    word_shifts: std::collections::HashMap<usize, Vec<WordShift>>,
    /// Rows with right-to-left letters as last drawn, by where they start.
    bidi_rows: std::collections::HashMap<usize, BidiRow>,
    /// Widest line seen so far, in visual columns (for the horizontal scroll range).
    max_cols_seen: usize,
    /// Row layout when word wrap is on, rebuilt when the text or width changes.
    rows: Option<RowMap>,
    /// IME composition text, shown at the cursor until committed.
    preedit: String,
    /// Text last copied in "whole line" mode (copy with no selection), so
    /// pasting it inserts full lines above the cursor like VS Code.
    line_clipboard: Option<String>,
    /// Whether the current mouse drag started on the vertical/horizontal scrollbar.
    dragging_scrollbar: Option<bool>,
    /// How far the painted view still is from `scroll.y`, while gliding.
    scroll_offset: f32,
    /// Fixed corner (line, visual column) of the column selection being dragged.
    column_anchor: Option<(usize, usize)>,
    /// Char clicked with Ctrl this frame.
    ctrl_click: Option<usize>,
    /// Gutter change marker clicked this frame.
    change_click: Option<(usize, Pos2)>,
    /// Gutter run button clicked this frame.
    run_click: Option<usize>,
    lens_click: Option<(usize, usize)>,
    /// Breakpoint margin clicked this frame.
    breakpoint_click: Option<usize>,
    bulb_click: bool,
    /// The press that's down was on a margin button: it isn't selecting text.
    margin_press: bool,
    /// A finger's press on the text: scrolling it, or selecting after a long press.
    touch: Gesture,
    /// What the finger does to the text this frame, if a finger is on it.
    touch_action: Option<touch::Action>,
    /// Where the scrolling finger was last frame.
    touch_last: Pos2,
    /// How fast the scrolling finger moves, in points a second.
    touch_speed: Vec2,
    /// The speed the text glides on at after a finger let go of it.
    fling: Vec2,
    /// The word a long press selected.
    pressed_word: (usize, usize),
    /// More than one finger on the text.
    fingers: touch::Fingers,
    /// The handles on what a finger selected.
    pub handles: Handles,
    /// First lines of the folded regions.
    folded: std::collections::BTreeSet<usize>,
    /// The macro being recorded, lent for the frame: keys go through it.
    pub recorder: Option<Recorder>,
}

impl ViewState {
    pub fn folded(&self) -> &std::collections::BTreeSet<usize> {
        &self.folded
    }

    pub fn set_folded(&mut self, start: usize, folded: bool) {
        if folded {
            self.folded.insert(start);
        } else {
            self.folded.remove(&start);
        }
    }

    pub fn clear_folds(&mut self) {
        self.folded.clear();
    }
}

/// Hidden line ranges for the folded regions, merged and sorted.
fn hidden_lines(
    folded: &std::collections::BTreeSet<usize>,
    folds: &[coiman_core::editor::structure::FoldRange],
) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for f in folds.iter().filter(|f| folded.contains(&f.start) && f.end > f.start) {
        let (a, b) = (f.start + 1, f.end);
        match out.last_mut() {
            Some(last) if a <= last.1 + 1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// Word-wrap layout: `first_row[line]` is the first visual row of `line`.
struct RowMap {
    version: u64,
    /// Wrap width (`usize::MAX` when not wrapping).
    cols: usize,
    /// Hidden (folded) line ranges the map was built for.
    hidden: Vec<(usize, usize)>,
    first_row: Vec<usize>,
}

/// One visual row: a whole line, or one wrapped segment of it.
#[derive(Clone, Copy)]
struct Row {
    line: usize,
    /// Char range of the row within the document.
    start: usize,
    end: usize,
    /// Whether this is the first row of its line (shows the line number).
    first: bool,
}

/// Char offsets (relative to the line) where each wrapped segment starts.
/// Breaks after the last space that fits, or mid-word if there is none.
fn wrap_segments(line: &str, cols: usize) -> Vec<usize> {
    let mut starts = vec![0];
    let hang = hang(line.chars(), cols);
    let mut columns = Columns::default();
    let mut seg_start = 0;
    let mut last_space: Option<usize> = None;
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let before = columns;
        columns.add(chars[i]);
        if columns.col > cols && i > seg_start && !Columns::continues(before, chars[i]) {
            let brk = match last_space {
                Some(s) if s + 1 > seg_start && s + 1 < i + 1 => s + 1,
                _ => i,
            };
            starts.push(brk);
            seg_start = brk;
            last_space = None;
            columns = Columns::at(hang + visual_width(chars[seg_start..i].iter().copied()));
            continue;
        }
        if chars[i] == ' ' {
            last_space = Some(i);
        }
        i += 1;
    }
    starts
}

/// The columns left empty before a wrapped line's further rows, which start under its own
/// indentation. At most two fifths of the width: a deep line still needs room for its text.
fn hang(line: impl Iterator<Item = char>, cols: usize) -> usize {
    visual_width(line.take_while(|c| matches!(c, ' ' | '\t')).take(cols)).min(cols * 2 / 5)
}

/// [`hang`] for the row starting at `row_start`: none for the first row of a line.
fn row_hang(buf: &Buffer, row_start: usize, wrap_cols: Option<usize>) -> usize {
    let Some(cols) = wrap_cols else { return 0 };
    let line_start = buf.line_start(buf.char_to_line(row_start));
    if row_start == line_start { 0 } else { hang(buf.rope().slice(line_start..row_start).chars(), cols) }
}

struct Layout {
    wrap_cols: Option<usize>,
    total_rows: usize,
    /// Hidden line ranges (inclusive), sorted and disjoint.
    hidden: Vec<(usize, usize)>,
}

/// The hidden range containing `line`, if any.
fn hidden_range(hidden: &[(usize, usize)], line: usize) -> Option<(usize, usize)> {
    let i = hidden.partition_point(|r| r.1 < line);
    hidden.get(i).copied().filter(|r| r.0 <= line)
}

impl Layout {
    fn new(doc: &Document, view: &mut ViewState, wrap_cols: Option<usize>, hidden: &[(usize, usize)]) -> Self {
        let buf = &doc.buffer;
        if wrap_cols.is_none() && hidden.is_empty() {
            view.rows = None;
            return Self { wrap_cols: None, total_rows: buf.len_lines(), hidden: Vec::new() };
        }
        let cols = wrap_cols.unwrap_or(usize::MAX);
        let stale =
            view.rows.as_ref().is_none_or(|r| r.version != buf.version() || r.cols != cols || r.hidden != hidden);
        if stale {
            let mut first_row = Vec::with_capacity(buf.len_lines() + 1);
            let mut row = 0;
            for line in 0..buf.len_lines() {
                first_row.push(row);
                if hidden_range(hidden, line).is_some() {
                    continue;
                }
                row += match wrap_cols {
                    Some(cols) => wrap_segments(&buf.line_text(line), cols).len(),
                    None => 1,
                };
            }
            first_row.push(row);
            view.rows = Some(RowMap { version: buf.version(), cols, hidden: hidden.to_vec(), first_row });
        }
        let total_rows = *view.rows.as_ref().unwrap().first_row.last().unwrap();
        Self { wrap_cols, total_rows, hidden: hidden.to_vec() }
    }

    fn row(&self, doc: &Document, view: &ViewState, row: usize) -> Row {
        let buf = &doc.buffer;
        let Some(map) = view.rows.as_ref() else {
            let line = row.min(buf.len_lines() - 1);
            return Row { line, start: buf.line_start(line), end: buf.line_end(line), first: true };
        };
        let line = map.first_row.partition_point(|&r| r <= row).saturating_sub(1).min(buf.len_lines() - 1);
        let (ls, le) = (buf.line_start(line), buf.line_end(line));
        match self.wrap_cols {
            Some(cols) => {
                let seg = row - map.first_row[line];
                let starts = wrap_segments(&buf.line_text(line), cols);
                let seg = seg.min(starts.len() - 1);
                let start = ls + starts[seg];
                let end = starts.get(seg + 1).map_or(le, |s| ls + s);
                Row { line, start, end, first: seg == 0 }
            }
            None => Row { line, start: ls, end: le, first: true },
        }
    }

    /// Visual row containing `pos` (a position inside a fold maps to its first line).
    fn row_of(&self, doc: &Document, view: &ViewState, pos: usize) -> usize {
        let buf = &doc.buffer;
        let mut line = buf.char_to_line(pos);
        let mut col = pos - buf.line_start(line);
        if let Some((first, _)) = hidden_range(&self.hidden, line) {
            line = first.saturating_sub(1);
            col = 0;
        }
        let Some(map) = view.rows.as_ref() else { return line };
        let seg = match self.wrap_cols {
            Some(cols) => wrap_segments(&buf.line_text(line), cols).partition_point(|&s| s <= col).saturating_sub(1),
            None => 0,
        };
        map.first_row[line] + seg
    }
}

struct Metrics {
    font_id: FontId,
    row_h: f32,
    /// Between the top of a row and the top of its text, with lines spaced out.
    text_top: f32,
    char_w: f32,
    /// The part of `char_w` that is room after the character.
    letter_gap: f32,
    gutter_w: f32,
    /// The width lines wrap at.
    wrap_cols: Option<usize>,
    inlays: Option<Inlays>,
    hidden: Option<std::sync::Arc<std::collections::HashMap<usize, Vec<usize>>>>,
}

/// Draws and runs the editor for `doc` in all remaining space of `ui`.
pub fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    view: &mut ViewState,
    opts: Options,
    deco: &Decorations,
    vim: Option<&mut coiman_core::editor::vim::Vim>,
) -> Output {
    let mut vim_effects = Vec::new();
    let (font_size, word_wrap) = (opts.font_size, opts.word_wrap);
    let id = editor_id(doc.uid, opts.pane);
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let response = ui.interact(rect, id, Sense::click_and_drag());

    let font_id = FontId::monospace(font_size);
    let text_h = ui.fonts_mut(|f| f.row_height(&font_id));
    let row_h = if opts.spacing.lines > 1.0 { (text_h * opts.spacing.lines).round() } else { text_h };
    let char_w = ui.fonts_mut(|f| f.glyph_width(&font_id, '0')) + opts.spacing.letters;
    let digits = doc.buffer.len_lines().to_string().len().max(2);
    let mut m = Metrics {
        // The numbers, 3 px either side, then the Git bar and the fold chevrons.
        gutter_w: digits as f32 * char_w + 3.0 + CHANGE_ZONE + RUN_ZONE + BULB_ZONE + FOLD_ZONE,
        font_id,
        row_h,
        text_top: ((row_h - text_h) / 2.0).round().max(0.0),
        char_w,
        letter_gap: opts.spacing.letters,
        wrap_cols: None,
        inlays: deco.inlays.clone(),
        hidden: deco.hidden.clone(),
    };
    let text_rect = Rect::from_min_max(
        Pos2::new(rect.left() + m.gutter_w, rect.top()),
        Pos2::new(rect.right() - if opts.minimap { MINIMAP } else { SCROLLBAR }, rect.bottom()),
    );
    let wrap_cols = word_wrap.then(|| ((text_rect.width() - char_w) / char_w).floor().max(20.0) as usize);
    m.wrap_cols = wrap_cols;

    if let Some(line) = doc.buffer.take_edited_from_line() {
        doc.highlighter.invalidate_from(line);
    }

    // ----- focus ---------------------------------------------------------------
    if doc.request_focus && opts.active {
        response.request_focus();
        doc.request_focus = false;
    }
    // A finger scrolling the text doesn't bring the keyboard up: only a tap or a long press does.
    let finger = view.touch != Gesture::Idle || ui.input(|i| i.any_touches());
    if response.clicked() || (response.drag_started() && !finger) {
        response.request_focus();
        crate::hooks::text_tapped();
    }
    let has_focus = response.has_focus();
    if has_focus {
        ui.memory_mut(|mem| {
            mem.set_focus_lock_filter(
                id,
                EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true },
            );
        });
    }
    if response.hovered() && text_rect.contains(ui.input(|i| i.pointer.hover_pos()).unwrap_or_default()) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }

    // ----- input ---------------------------------------------------------------
    // Forget folds whose region no longer exists (once the structure is known).
    let mut folds = deco.folds.clone();
    if !folds.is_empty() {
        view.folded.retain(|s| folds.iter().any(|f| f.start == *s));
    }
    let mut layout = Layout::new(doc, view, wrap_cols, &hidden_lines(&view.folded, &folds));
    let visible_rows = (text_rect.height() / row_h).floor().max(1.0) as usize;
    let mut reveal = std::mem::take(&mut doc.reveal);
    let line_before = doc.buffer.char_to_line(doc.buffer.primary().head);
    let lines_before = doc.buffer.len_lines();

    // Two fingers tapped undo, three redo.
    let now = ui.input(|i| i.time);
    let taps = ui.input(|i| i.events.iter().filter_map(|e| view.fingers.take(e, text_rect, now)).last());
    if let Some(fingers) = taps.filter(|_| response.contains_pointer() || has_focus) {
        reveal |= match fingers {
            2 => doc.buffer.undo(),
            3 => doc.buffer.redo(),
            _ => false,
        };
    }
    handle_scrolling(ui, view, &layout, &m, rect, text_rect, &response, opts.minimap, opts.smooth_scrolling);
    let scroll_before = view.scroll.y;
    let before_mouse = view.recorder.is_some().then(|| macros::Mark::new(&doc.buffer));
    reveal |= handle_mouse(ui, doc, view, &layout, &m, text_rect, &response, deco);
    if let (Some(r), Some(mark)) = (&mut view.recorder, before_mouse)
        && mark.changed(&doc.buffer)
    {
        r.leave_out("mouse clicks");
    }
    if has_focus {
        let version = doc.buffer.version();
        reveal |= match vim {
            Some(vim) => vim_keyboard(ui, doc, view, &m, visible_rows, vim, &mut vim_effects),
            None => handle_keyboard(ui, doc, view, &m, visible_rows),
        };
        if doc.buffer.version() != version {
            if let Some(line) = doc.buffer.take_edited_from_line() {
                doc.highlighter.invalidate_from(line);
            }
            // Lines were added or removed: move folds below the edit along.
            let delta = doc.buffer.len_lines() as isize - lines_before as isize;
            if delta != 0 {
                let shift = |l: usize| if l > line_before { (l as isize + delta).max(0) as usize } else { l };
                view.folded = view.folded.iter().map(|&l| shift(l)).collect();
                for f in &mut folds {
                    (f.start, f.end) = (shift(f.start), shift(f.end));
                }
            }
        }
    }
    // A folded region the cursor moved into: step over it when moving up or
    // down, otherwise (go to line, search) open it.
    let hidden = hidden_lines(&view.folded, &folds);
    let line = doc.buffer.char_to_line(doc.buffer.primary().head);
    if let Some((first, last)) = hidden_range(&hidden, line) {
        let vertical =
            ui.input(|i| [Key::ArrowUp, Key::ArrowDown, Key::PageUp, Key::PageDown].iter().any(|k| i.key_pressed(*k)));
        // A macro's Up and Down go by lines, so one being recorded opens the region.
        if vertical && view.recorder.is_none() && hidden_range(&hidden, line_before).is_none() {
            let target = if line > line_before { (last + 1).min(doc.buffer.len_lines() - 1) } else { first - 1 };
            let vcol = doc.buffer.visual_col(doc.buffer.primary().head);
            let pos = doc.buffer.pos_at_visual_col(target, vcol);
            doc.buffer.set_single(Selection::cursor(pos));
        } else {
            view.folded.retain(|s| !(first..=last).contains(&(s + 1)) && *s + 1 != first);
        }
    }
    layout = Layout::new(doc, view, wrap_cols, &hidden_lines(&view.folded, &folds));

    // ----- scroll limits and reveal ---------------------------------------------
    let content_h = layout.total_rows as f32 * row_h;
    let max_y = (content_h - row_h).max(0.0);
    let primary = doc.buffer.primary();
    let cursor_row = layout.row_of(doc, view, primary.head);
    let cursor_row_start = layout.row(doc, view, cursor_row).start;
    let cursor_x = match view.bidi_rows.get(&cursor_row_start) {
        Some(drawn) => drawn.cursor(primary.head.saturating_sub(cursor_row_start)),
        None => col_x(&doc.buffer, cursor_row_start, primary.head, &m),
    };
    if reveal {
        let top = cursor_row as f32 * row_h;
        let view_h = text_rect.height();
        if top < view.scroll.y {
            view.scroll.y = top;
        } else if top + row_h > view.scroll.y + view_h {
            view.scroll.y = top + row_h - view_h;
        }
        if wrap_cols.is_none() {
            let view_w = text_rect.width();
            let margin = 4.0 * char_w;
            if cursor_x < view.scroll.x + margin {
                view.scroll.x = (cursor_x - margin).max(0.0);
            } else if cursor_x > view.scroll.x + view_w - margin {
                view.scroll.x = cursor_x - view_w + margin;
            }
        }
    }
    let max_x = if wrap_cols.is_some() {
        0.0
    } else {
        (view.max_cols_seen as f32 * char_w - text_rect.width() + 4.0 * char_w)
            .max(cursor_x - text_rect.width() + 4.0 * char_w)
            .max(0.0)
    };
    view.scroll.y = view.scroll.y.clamp(0.0, max_y);
    view.scroll.x = view.scroll.x.clamp(0.0, max_x);
    glide(ui, view, opts.smooth_scrolling, scroll_before.clamp(0.0, max_y) - view.scroll.y, text_rect.height());

    // ----- paint ---------------------------------------------------------------
    let sticky = paint(ui, doc, view, PaintCtx { layout: &layout, m: &m, rect, text_rect, has_focus, opts, deco });
    if let Some(line) = sticky {
        // Clicking a sticky header scrolls to it without moving the cursor.
        let row = layout.row_of(doc, view, doc.buffer.line_start(line));
        view.scroll.y = row as f32 * row_h;
        ui.ctx().request_repaint();
    }
    if opts.minimap {
        paint_minimap(ui, doc, view, &layout, &m, rect, text_rect);
    }
    paint_scrollbars(ui, view, rect, text_rect, if opts.minimap { 0.0 } else { content_h }, max_x);

    let row_y = text_rect.top() + cursor_row as f32 * row_h - view.scroll.y;
    let x = text_rect.left() + cursor_x - view.scroll.x;
    let cursor_rect = Rect::from_min_size(Pos2::new(x, row_y), Vec2::new(2.0, row_h));
    if has_focus {
        let to_global = ui.ctx().layer_transform_to_global(ui.layer_id()).unwrap_or_default();
        ui.output_mut(|o| {
            o.ime = Some(egui::output::IMEOutput {
                purpose: egui::IMEPurpose::Normal,
                rect: to_global * rect,
                cursor_rect: to_global * cursor_rect,
                should_interrupt_composition: false,
            });
        });
    }
    let touch_bar = finger_tools(ui, id, doc, view, &layout, &m, text_rect);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, t!("Editor")));

    // The char under the pointer, only over actual text (not the space after a line).
    let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|p| text_rect.contains(*p));
    let idle = !ui.input(|i| i.pointer.any_down());
    let hover = pointer.filter(|_| idle && response.hovered()).and_then(|p| {
        let pos = pos_at(doc, view, &layout, &m, text_rect, p - Vec2::new(char_w / 2.0, 0.0));
        let row = layout.row(doc, view, layout.row_of(doc, view, pos));
        let end = match view.bidi_rows.get(&row.start) {
            Some(drawn) => drawn.right(),
            None => col_x(&doc.buffer, row.start, row.end, &m),
        };
        let end_x = text_rect.left() + end - view.scroll.x;
        (p.x < end_x).then_some((pos, p))
    });
    // Right click: the cursor moves there, unless it's inside a selection (so the menu acts
    // on that), and the app shows the menu.
    // (A finger's long press counts as one to egui; here it selects, and brings a bar of its own.)
    let context_click = if response.secondary_clicked() && !response.long_touched() {
        ui.input(|i| i.pointer.interact_pos()).filter(|p| text_rect.contains(*p)).inspect(|&p| {
            let pos = pos_at(doc, view, &layout, &m, text_rect, p);
            let inside = doc.buffer.selections().iter().any(|s| !s.is_empty() && s.start() <= pos && pos <= s.end());
            if !inside {
                doc.buffer.set_selections(vec![Selection::cursor(pos)], 0);
            }
            response.request_focus();
        })
    } else {
        None
    };
    // A click that is a shortcut moves the cursor the same way, for its command to act there.
    super::mouse::mark(ui, super::mouse::Place::Code, text_rect);
    let placed = super::mouse::take_cursor(ui.ctx(), text_rect);
    if let Some(p) = placed {
        let pos = pos_at(doc, view, &layout, &m, text_rect, p);
        let inside = doc.buffer.selections().iter().any(|s| !s.is_empty() && s.start() <= pos && pos <= s.end());
        if !inside {
            doc.buffer.set_selections(vec![Selection::cursor(pos)], 0);
        }
        response.request_focus();
    }
    if has_focus {
        publish_selection(
            ui,
            id,
            doc,
            text_rect,
            cursor_row as f32 * row_h - view.scroll.y,
            cursor_x - view.scroll.x,
            row_h,
            char_w,
        );
    }
    Output {
        hover,
        context_click,
        placed: placed.is_some(),
        ctrl_click: view.ctrl_click.take(),
        change_click: view.change_click.take(),
        run_click: view.run_click.take(),
        lens_click: view.lens_click.take(),
        breakpoint_click: view.breakpoint_click.take(),
        bulb_click: std::mem::take(&mut view.bulb_click),
        vim_effects,
        cursor_rect,
        touch_bar,
    }
}

/// The handles on what a finger selected, and the bar's place. Moves the end a finger drags.
fn finger_tools(
    ui: &egui::Ui,
    id: egui::Id,
    doc: &mut Document,
    view: &mut ViewState,
    layout: &Layout,
    m: &Metrics,
    text_rect: Rect,
) -> Option<Rect> {
    let (now, other) = ui.input(|i| {
        let typed = i.events.iter().any(|e| {
            matches!(
                e,
                Event::Key { pressed: true, .. } | Event::Text(_) | Event::Paste(_) | Event::Cut | Event::Ime(_)
            )
        });
        (i.time, typed || (i.pointer.any_pressed() && !i.any_touches()))
    });
    match view.touch_action {
        Some(touch::Action::PlaceCursor) => {
            let selected = !doc.buffer.primary().is_empty();
            view.handles.placed(now, selected);
        }
        Some(touch::Action::StartSelecting) => view.handles.placed(now, true),
        _ if other => view.handles.away(),
        _ => {}
    }
    if doc.buffer.selections().len() > 1 {
        view.handles.away();
    }
    let selection = doc.buffer.primary();
    let selected = !selection.is_empty();
    let spot = |doc: &Document, view: &ViewState, end: End, pos: usize| {
        let row = layout.row_of(doc, view, pos);
        let start = layout.row(doc, view, row).start;
        let x = match view.bidi_rows.get(&start) {
            Some(drawn) => drawn.cursor(pos.saturating_sub(start)),
            None => col_x(&doc.buffer, start, pos, m),
        };
        let top = text_rect.min + Vec2::new(x - view.scroll.x, row as f32 * m.row_h - view.scroll.y);
        Spot { end, top, row_h: m.row_h, last: pos == selection.end() }
    };
    let head = spot(doc, view, End::Head, selection.head);
    let anchor = spot(doc, view, End::Anchor, selection.anchor);
    let mut spots = if selected { vec![anchor, head] } else { vec![head] };
    let seen = text_rect.expand2(Vec2::new(2.0, 1.0));
    // One that is dragged stays, also while its line scrolls.
    spots.retain(|s| view.handles.held() || seen.contains(s.top) && seen.contains(s.top + Vec2::new(0.0, m.row_h)));
    let dragged = view.handles.show(ui, id, &spots, selected);
    let mut moving = (view.touch == Gesture::Selecting).then_some(selection.head);
    if let Some((end, to)) = dragged {
        let p = to.clamp(text_rect.min, text_rect.max);
        let pos = pos_at(doc, view, layout, m, text_rect, p);
        moving = Some(pos);
        match end {
            _ if !selected => doc.buffer.set_single(Selection::cursor(pos)),
            // Both ends in one place would be no selection, and its handles gone.
            End::Head if pos != selection.anchor => doc.buffer.set_single(Selection::new(selection.anchor, pos)),
            End::Anchor if pos != selection.head => doc.buffer.set_single(Selection::new(pos, selection.head)),
            _ => {}
        }
        // At an edge the text comes along.
        let past = (to.y - text_rect.bottom() + m.row_h).max(0.0) - (text_rect.top() + m.row_h - to.y).max(0.0);
        if past != 0.0 {
            view.scroll.y = (view.scroll.y + past * 12.0 * ui.input(|i| i.stable_dt)).max(0.0);
        }
        ui.ctx().request_repaint();
    }
    if let (Some(pos), Some(finger)) = (moving, ui.input(|i| i.pointer.interact_pos())) {
        let row = layout.row(doc, view, layout.row_of(doc, view, pos));
        let line = doc.buffer.rope().slice(row.start..row.end).to_string();
        let selection = doc.buffer.primary();
        let within = |p: usize| p.clamp(row.start, row.end) - row.start;
        let place = spot(doc, view, End::Head, pos).top + Vec2::new(0.0, m.row_h / 2.0);
        let place = Pos2::new(finger.x, place.y.clamp(text_rect.top(), text_rect.bottom()));
        let selected = within(selection.start())..within(selection.end());
        touch_handles::magnify(ui, (&line, pos - row.start), selected, place, m.font_id.size, ui.ctx().content_rect());
    }
    let still =
        view.touch == Gesture::Idle && view.fling == Vec2::ZERO && !view.handles.held() && !view.fingers.several();
    (view.handles.bar && still).then(|| {
        let rows = Rect::from_two_pos(head.top, anchor.top + Vec2::new(0.0, m.row_h))
            .union(Rect::from_min_size(head.top, Vec2::new(0.0, m.row_h)));
        rows.intersect(text_rect)
    })
}

/// X offset (in points, relative to the text area) of `pos` on the row starting at `row_start`.
fn col_x(buf: &Buffer, row_start: usize, pos: usize, m: &Metrics) -> f32 {
    let line = buf.char_to_line(row_start);
    let line_start = buf.line_start(line);
    let row_col = visual_width(buf.rope().slice(line_start..row_start).chars());
    let pos = pos.max(row_start);
    let pos_col = visual_width(buf.rope().slice(line_start..pos).chars());
    let hints = inlay_cols(m, line, row_start - line_start, pos - line_start);
    (row_hang(buf, row_start, m.wrap_cols) + pos_col - row_col + hints) as f32 * m.char_w
}

/// Columns taken by inlay hints in a row, up to and including char column `to`.
fn inlay_cols(m: &Metrics, line: usize, from: usize, to: usize) -> usize {
    let Some(hints) = m.inlays.as_ref().and_then(|i| i.get(&line)) else { return 0 };
    hints.iter().filter(|(col, _)| (from..=to).contains(col)).map(|(_, t)| t.chars().count()).sum()
}

/// Document position under a screen point.
fn pos_at(doc: &Document, view: &ViewState, layout: &Layout, m: &Metrics, text_rect: Rect, p: Pos2) -> usize {
    let (mut row_start, mut row_end, mut line, mut col) = cell_at(doc, view, layout, m, text_rect, p);
    if let Some(drawn) = view.bidi_rows.get(&row_start) {
        return (row_start + drawn.at(p.x - text_rect.left() + view.scroll.x)).min(row_end);
    }
    if let Some(shifts) = view.word_shifts.get(&row_start) {
        let drawn = p.x - text_rect.left() + view.scroll.x;
        let cells = unshift(shifts, drawn);
        (row_start, row_end, line, col) = cell_at(doc, view, layout, m, text_rect, Pos2::new(p.x + cells - drawn, p.y));
    }
    doc.buffer.pos_at_visual_col(line, col).clamp(row_start, row_end)
}

/// The code lens title under `p`, if any: its line, and how far into the drawn text.
/// Titles are the hint that ends a line, set off by two spaces.
fn lens_at(
    doc: &Document,
    view: &ViewState,
    layout: &Layout,
    m: &Metrics,
    text_rect: Rect,
    p: Pos2,
) -> Option<(usize, usize)> {
    let y = p.y - text_rect.top() + view.scroll.y;
    let row_idx = (y / m.row_h).floor().max(0.0) as usize;
    if row_idx >= layout.total_rows || p.x < text_rect.left() {
        return None;
    }
    let row = layout.row(doc, view, row_idx);
    let buf = &doc.buffer;
    let hints = m.inlays.as_ref()?.get(&row.line)?;
    let (col, text) = hints.last().filter(|(_, t)| t.starts_with("  "))?;
    let line_start = buf.line_start(row.line);
    if line_start + col != row.end {
        return None;
    }
    let in_row = (row.start - line_start)..*col;
    let others: usize = hints[..hints.len() - 1]
        .iter()
        .filter(|(c, _)| in_row.contains(c) || c == col)
        .map(|(_, t)| t.chars().count())
        .sum();
    let hang = row_hang(buf, row.start, m.wrap_cols);
    let start = hang + visual_width(buf.rope().slice(row.start..row.end).chars()) + others;
    let screen = ((p.x - text_rect.left() + view.scroll.x) / m.char_w).floor().max(0.0) as usize;
    let into = screen.checked_sub(start)?;
    (2..text.chars().count()).contains(&into).then_some((row.line, into))
}

/// The start and end of the row under `p`, its line, and the visual column
/// under `p`, which may lie past the end of the line.
fn cell_at(
    doc: &Document,
    view: &ViewState,
    layout: &Layout,
    m: &Metrics,
    text_rect: Rect,
    p: Pos2,
) -> (usize, usize, usize, usize) {
    let y = p.y - text_rect.top() + view.scroll.y;
    let row_idx = ((y / m.row_h).floor().max(0.0) as usize).min(layout.total_rows.saturating_sub(1));
    let row = layout.row(doc, view, row_idx);
    let buf = &doc.buffer;
    let line_start = buf.line_start(row.line);
    let row_col = visual_width(buf.rope().slice(line_start..row.start).chars());
    let hang = row_hang(buf, row.start, m.wrap_cols) as f32 * m.char_w;
    let x = p.x - text_rect.left() + view.scroll.x - hang;
    let mut col = (x / m.char_w).round().max(0.0) as usize;
    // Screen column to text column: hints take room but aren't text.
    if let Some(hints) = m.inlays.as_ref().and_then(|i| i.get(&row.line)) {
        let in_row = (row.start - line_start)..=(row.end - line_start);
        let mut taken = 0;
        for (hint, text) in hints.iter().filter(|(c, _)| in_row.contains(c)) {
            let at = buf.visual_col(line_start + *hint) - row_col + taken;
            let len = text.chars().count();
            if col <= at {
                break;
            }
            if col < at + len {
                // Inside the hint: the place it sits.
                col = at;
                break;
            }
            taken += len;
        }
        col = col.saturating_sub(taken);
    }
    (row.start, row.end, row.line, row_col + col)
}

/// Eases the painted view toward `scroll.y` after a jump of `jump` from keys
/// or reveal. Wheel and scrollbar moves are outside `jump`. Long jumps cut.
fn glide(ui: &egui::Ui, view: &mut ViewState, smooth: bool, jump: f32, view_h: f32) {
    let offset = view.scroll_offset + jump;
    if !smooth || offset.abs() > view_h * 3.0 {
        view.scroll_offset = 0.0;
        return;
    }
    let dt = ui.input(|i| i.stable_dt);
    view.scroll_offset = offset * (-dt / 0.04).exp();
    if view.scroll_offset.abs() < 0.5 {
        view.scroll_offset = 0.0;
    } else {
        ui.ctx().request_repaint();
    }
}

#[allow(clippy::too_many_arguments)] // the editor's per-frame geometry, passed through
fn handle_scrolling(
    ui: &mut egui::Ui,
    view: &mut ViewState,
    layout: &Layout,
    m: &Metrics,
    rect: Rect,
    text_rect: Rect,
    response: &egui::Response,
    minimap: bool,
    smooth: bool,
) {
    if response.contains_pointer() {
        ZoomPart::Code.mark_hovered(ui.ctx());
        // Without smooth scrolling the wheel moves the text at once, three lines a notch, as
        // VS Code does; egui's own delta glides.
        let delta = if smooth {
            ui.input(|i| i.smooth_scroll_delta)
        } else {
            let page = text_rect.height();
            ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        Event::MouseWheel { unit, delta, modifiers, .. } if !modifiers.command => Some(match unit {
                            egui::MouseWheelUnit::Point => *delta,
                            egui::MouseWheelUnit::Line => *delta * m.row_h * 3.0,
                            egui::MouseWheelUnit::Page => *delta * page,
                        }),
                        _ => None,
                    })
                    .fold(Vec2::ZERO, |a, b| a + b)
            })
        };
        if delta != Vec2::ZERO {
            view.scroll -= delta;
        }
        // Don't let parent scroll areas also react, nor a glide carry on.
        ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
    }

    if handle_touch(ui, view, text_rect, response) {
        return;
    }

    // Scrollbar dragging: decide on press whether the drag belongs to a scrollbar.
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let content_h = layout.total_rows as f32 * m.row_h;
    let view_h = text_rect.height();
    // A click on the minimap brings that part of the file to the middle of the view.
    if minimap
        && response.clicked()
        && let Some(p) = pointer.filter(|p| p.x >= text_rect.right())
    {
        let first = minimap_first(layout.total_rows, rect.height(), view.scroll.y, m.row_h);
        let row = first + (p.y - rect.top()) / MINI_ROW;
        view.scroll.y = (row * m.row_h - view_h / 2.0).max(0.0);
        return;
    }
    if response.drag_started() {
        view.dragging_scrollbar = pointer.and_then(|p| {
            if p.x >= text_rect.right() {
                Some(true)
            } else if p.y >= rect.bottom() - SCROLLBAR && layout.wrap_cols.is_none() {
                Some(false)
            } else {
                None
            }
        });
    }
    if !response.dragged() {
        if !response.drag_started() {
            view.dragging_scrollbar = None;
        }
        return;
    }
    let d = response.drag_delta();
    match view.dragging_scrollbar {
        // A minimap that shows the whole file moves with its rows; a longer one by its height.
        Some(true) if minimap => {
            let whole = layout.total_rows as f32 * MINI_ROW <= rect.height();
            view.scroll.y += if whole { d.y * m.row_h / MINI_ROW } else { d.y * content_h / rect.height() };
        }
        Some(true) => view.scroll.y += d.y * content_h.max(view_h) / view_h,
        Some(false) => {
            let content_w = view.max_cols_seen as f32 * m.char_w;
            view.scroll.x += d.x * content_w.max(text_rect.width()) / text_rect.width();
        }
        None => {}
    }
}

/// A finger on the text scrolls it, a long press selects and a tap places the cursor (see
/// `touch`); after a scroll the text glides on. True while a finger's press is handled here, so
/// the scrollbars don't take it. What it means for the selection is left in `touch_action`.
fn handle_touch(ui: &egui::Ui, view: &mut ViewState, text_rect: Rect, response: &egui::Response) -> bool {
    view.touch_action = None;
    if view.fingers.several() {
        (view.touch, view.touch_speed) = (Gesture::Idle, Vec2::ZERO);
        view.fingers.rest();
        return true;
    }
    let (finger, pressed, released, down, origin, pos, since, dt) = ui.input(|i| {
        (
            // A tap may start and end within one frame: its touch events are still there.
            i.any_touches() || i.events.iter().any(|e| matches!(e, Event::Touch { .. })),
            i.pointer.primary_pressed(),
            i.pointer.primary_released(),
            i.pointer.primary_down(),
            i.pointer.press_origin(),
            i.pointer.interact_pos(),
            i.pointer.press_start_time().map(|t| i.time - t),
            i.stable_dt,
        )
    });
    if pressed {
        view.fling = Vec2::ZERO;
    }
    if view.fling != Vec2::ZERO {
        view.scroll -= view.fling * dt;
        view.fling = touch::slow_down(view.fling, dt);
        ui.ctx().request_repaint();
    }
    if view.touch == Gesture::Idle {
        let on_text = origin.is_some_and(|o| text_rect.contains(o) && !view.handles.takes(o));
        if !(finger && pressed && on_text && response.contains_pointer()) {
            return false;
        }
    }
    let moved = origin.zip(pos).map_or(0.0, |(o, p)| o.distance(p));
    let held = since.unwrap_or(0.0);
    let tapped = view.touch == Gesture::Idle && pressed && released;
    let was = view.touch;
    let (next, action) = was.step(touch::Frame { down, tapped, moved, held });
    match action {
        touch::Action::Scroll => {
            if let Some(p) = pos {
                // The first scrolling frame moves by all the finger went before it was a scroll.
                let last = if was == Gesture::Scrolling { view.touch_last } else { origin.unwrap_or(p) };
                let d = p - last;
                view.scroll -= d;
                if dt > 0.0 {
                    view.touch_speed = view.touch_speed * 0.5 + d / dt * 0.5;
                }
                view.touch_last = p;
            }
        }
        touch::Action::Fling => {
            view.fling = std::mem::take(&mut view.touch_speed);
            ui.ctx().request_repaint();
        }
        _ => {}
    }
    if next == Gesture::Waiting {
        // Wake up when the press becomes a long one, even if nothing else happens.
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((touch::LONG_PRESS - held).max(0.01)));
    }
    if next == Gesture::Idle {
        view.touch_speed = Vec2::ZERO;
    }
    view.touch = next;
    view.touch_action = Some(action);
    true
}

/// Returns true if the cursor moved and should be kept in view.
#[allow(clippy::too_many_arguments)] // the editor's per-frame geometry, passed through
fn handle_mouse(
    ui: &mut egui::Ui,
    doc: &mut Document,
    view: &mut ViewState,
    layout: &Layout,
    m: &Metrics,
    text_rect: Rect,
    response: &egui::Response,
    deco: &Decorations,
) -> bool {
    if view.dragging_scrollbar.is_some() {
        return false;
    }
    let Some(p) = ui.input(|i| i.pointer.interact_pos()) else { return false };
    // A tap on a touch screen presses and releases in one frame, and egui forgets the button
    // was down on this widget on the release: `clicked` is what's still true then.
    let pressed =
        (response.is_pointer_button_down_on() || response.clicked()) && ui.input(|i| i.pointer.primary_pressed());
    let mods = ui.input(|i| i.modifiers);
    let pos = pos_at(doc, view, layout, m, text_rect, p);
    let (_, _, line, col) = cell_at(doc, view, layout, m, text_rect, p);
    let in_text = text_rect.x_range().contains(p.x);
    let lens = if mods.any() || !response.hovered() { None } else { lens_at(doc, view, layout, m, text_rect, p) };
    if lens.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if let Some(action) = view.touch_action {
        match action {
            touch::Action::PlaceCursor if lens.is_some() => view.lens_click = lens,
            touch::Action::PlaceCursor if response.double_clicked() => {
                if let Some((s, e)) = doc.buffer.word_at(pos) {
                    doc.buffer.set_single(Selection::new(s, e));
                }
            }
            touch::Action::PlaceCursor => doc.buffer.set_single(Selection::cursor(pos)),
            touch::Action::StartSelecting => {
                response.request_focus();
                let (s, e) = doc.buffer.word_at(pos).unwrap_or((pos, pos));
                view.pressed_word = (s, e);
                doc.buffer.set_single(Selection::new(s, e));
            }
            touch::Action::ExtendSelection => {
                // The pressed word stays selected whole, whichever way the finger goes from it.
                let (s, e) = view.pressed_word;
                let (anchor, head) = if pos < s { (e, pos) } else { (s, pos.max(e)) };
                doc.buffer.set_single(Selection::new(anchor, head));
                // Past the top or bottom edge, the text scrolls to follow.
                if p.y < text_rect.top() || p.y > text_rect.bottom() {
                    ui.ctx().request_repaint();
                    return true;
                }
            }
            touch::Action::Nothing | touch::Action::Scroll | touch::Action::Fling => {}
        }
        return false;
    }

    if !ui.input(|i| i.pointer.primary_down() || i.pointer.middle_down()) {
        view.column_anchor = None;
        view.margin_press = false;
    }
    // The middle button drags a column selection from where it goes down.
    if in_text
        && response.is_pointer_button_down_on()
        && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Middle))
    {
        view.column_anchor = Some((line, col));
        doc.buffer.select_column((line, col), (line, col));
        return false;
    }

    if pressed && p.x >= text_rect.left() - m.gutter_w && p.x < text_rect.right() {
        view.column_anchor = None;
        let cell = (line, col);
        let line = doc.buffer.char_to_line(pos);
        let gutter_left = text_rect.left() - m.gutter_w;
        // The left margin runs a test on test lines, and toggles a breakpoint elsewhere.
        if p.x < gutter_left + RUN_ZONE {
            view.margin_press = true;
            if deco.runnables.iter().any(|r| r.0 == line) && !deco.breakpoints.iter().any(|b| b.0 == line) {
                view.run_click = Some(line);
            } else {
                view.breakpoint_click = Some(line);
            }
            return false;
        }
        let in_bulb_zone = (gutter_left + RUN_ZONE..gutter_left + RUN_ZONE + BULB_ZONE).contains(&p.x);
        if in_bulb_zone && deco.bulb.is_some_and(|(at, _)| at == line) {
            view.bulb_click = true;
            view.margin_press = true;
            return false;
        }
        let fold_x = text_rect.left() - CHANGE_ZONE - FOLD_ZONE;
        if (fold_x..fold_x + FOLD_ZONE).contains(&p.x) && deco.folds.iter().any(|f| f.start == line) {
            let folded = view.folded.contains(&line);
            view.set_folded(line, !folded);
            view.margin_press = true;
            return false;
        }
        if p.x < text_rect.left() && p.x >= text_rect.left() - CHANGE_ZONE && deco.change_at(line).is_some() {
            view.change_click = Some((line, p));
            view.margin_press = true;
            return false;
        }
        if lens.is_some() {
            view.lens_click = lens;
        } else if p.x < text_rect.left() {
            // Click in the gutter selects the whole line.
            let next = (line + 1 < doc.buffer.len_lines()).then(|| doc.buffer.line_start(line + 1));
            let end = next.unwrap_or_else(|| doc.buffer.len_chars());
            doc.buffer.set_single(Selection::new(doc.buffer.line_start(line), end));
        } else if mods.alt && mods.shift {
            // From the cursor to the pointer, like Shift+click but as a block.
            let head = doc.buffer.primary().head;
            let anchor = (doc.buffer.char_to_line(head), doc.buffer.visual_col(head));
            view.column_anchor = Some(anchor);
            doc.buffer.select_column(anchor, cell);
        } else if mods.alt {
            doc.buffer.add_selection(Selection::cursor(pos));
        } else if mods.command {
            doc.buffer.set_single(Selection::cursor(pos));
            view.ctrl_click = Some(pos);
        } else if mods.shift {
            let anchor = doc.buffer.primary().anchor;
            doc.buffer.set_single(Selection::new(anchor, pos));
        } else {
            doc.buffer.set_single(Selection::cursor(pos));
        }
        return false;
    }

    if view.margin_press {
        return false;
    }
    if response.triple_clicked() {
        let line = doc.buffer.char_to_line(pos);
        let next = (line + 1 < doc.buffer.len_lines()).then(|| doc.buffer.line_start(line + 1));
        doc.buffer
            .set_single(Selection::new(doc.buffer.line_start(line), next.unwrap_or_else(|| doc.buffer.len_chars())));
        return false;
    }
    if response.double_clicked() {
        if let Some((s, e)) = doc.buffer.word_at(pos) {
            let mut sels = doc.buffer.selections().to_vec();
            let primary = sels.iter().position(|s| *s == doc.buffer.primary()).unwrap_or(0);
            sels[primary] = Selection::new(s, e);
            doc.buffer.set_selections(sels, primary);
        }
        return false;
    }

    if let Some(anchor) = view.column_anchor {
        if response.dragged() && !pressed {
            doc.buffer.select_column(anchor, (line, col));
            if p.y < text_rect.top() || p.y > text_rect.bottom() {
                ui.ctx().request_repaint();
                return true;
            }
        }
        return false;
    }

    if response.dragged() && !pressed && ui.input(|i| i.pointer.primary_down()) {
        // Extend the selection being dragged (the primary one) to the pointer.
        let mut sels = doc.buffer.selections().to_vec();
        let primary_sel = doc.buffer.primary();
        let idx = sels.iter().position(|s| *s == primary_sel).unwrap_or(0);
        sels[idx] = Selection::new(primary_sel.anchor, pos);
        doc.buffer.set_selections(sels, idx);
        // Auto-scroll when dragging past the top or bottom edge.
        if p.y < text_rect.top() || p.y > text_rect.bottom() {
            ui.ctx().request_repaint();
            return true;
        }
    }
    false
}

/// Returns true if the cursor moved or text changed (keep cursor in view).
/// The Vim/Helix key for an egui key press, if it means anything to them.
fn vim_key(key: Key, mods: Modifiers) -> Option<coiman_core::editor::vim::Key> {
    use coiman_core::editor::vim::Key as V;
    if mods.command || mods.ctrl {
        let name = key.name();
        let letter = name.chars().next().filter(|c| name.len() == 1 && c.is_ascii_alphabetic())?;
        return Some(V::Ctrl(letter.to_ascii_lowercase()));
    }
    Some(match key {
        Key::Escape => V::Esc,
        Key::Enter => V::Enter,
        Key::Backspace => V::Backspace,
        Key::Tab => V::Tab,
        Key::ArrowLeft => V::Left,
        Key::ArrowRight => V::Right,
        Key::ArrowUp => V::Up,
        Key::ArrowDown => V::Down,
        Key::Delete => V::Char('x'),
        _ => return None,
    })
}

/// Keyboard input in Vim/Helix mode: commands go to the engine; in insert
/// mode the editor types as usual and the engine just watches (for `.`).
fn vim_keyboard(
    ui: &mut egui::Ui,
    doc: &mut Document,
    view: &mut ViewState,
    m: &Metrics,
    visible_rows: usize,
    vim: &mut coiman_core::editor::vim::Vim,
    effects: &mut Vec<coiman_core::editor::vim::Effect>,
) -> bool {
    use coiman_core::editor::vim::{Key as V, Mode};
    let events = ui.input(|i| i.events.clone());
    let mut moved = false;
    for event in events {
        if vim.mode() == Mode::Insert {
            match &event {
                Event::Key { key: Key::Escape, pressed: true, .. } => {
                    effects.extend(vim.handle(&mut doc.buffer, V::Esc));
                    moved = true;
                    continue;
                }
                Event::Text(t) => t.chars().for_each(|c| vim.observe(V::Char(c))),
                Event::Paste(t) => t.chars().for_each(|c| vim.observe(if c == '\n' { V::Enter } else { V::Char(c) })),
                Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if modifiers.is_none() => {
                    vim.observe(V::Enter)
                }
                Event::Key { key: Key::Backspace, pressed: true, .. } => vim.observe(V::Backspace),
                Event::Key { key: Key::Tab, pressed: true, modifiers, .. } if modifiers.is_none() => {
                    vim.observe(V::Tab)
                }
                _ => {}
            }
            // Type normally, as without Vim.
            moved |= handle_events(ui, doc, view, m, visible_rows, vec![event]);
            continue;
        }
        match event {
            Event::Text(text) => {
                for c in text.chars().filter(|c| !c.is_control()) {
                    if c == '%' {
                        vim.set_bracket_hint(bracket_hint(doc));
                    }
                    effects.extend(vim.handle(&mut doc.buffer, V::Char(c)));
                    vim.clear_bracket_hint();
                }
                moved = true;
            }
            Event::Key { key, pressed: true, modifiers, .. } => {
                // Printable keys arrive as text; only special keys here.
                if let Some(k) = vim_key(key, modifiers) {
                    effects.extend(vim.handle(&mut doc.buffer, k));
                    moved = true;
                }
            }
            Event::Copy => copy(ui, doc, view, false),
            _ => {}
        }
    }
    moved
}

/// The cursor line's code brackets and their partners, for Vim's `%`.
fn bracket_hint(doc: &mut Document) -> coiman_core::editor::vim::BracketHint {
    let line = doc.buffer.char_to_line(doc.buffer.primary().head);
    let mut q = doc.buffer.line_start(line);
    let mut brackets = Vec::new();
    while let Some(at) = doc.bracket_ahead(q) {
        brackets.push((at, doc.matching_bracket(at, 1_000_000)));
        q = at + 1;
    }
    (line, brackets)
}

fn handle_keyboard(
    ui: &mut egui::Ui,
    doc: &mut Document,
    view: &mut ViewState,
    m: &Metrics,
    visible_rows: usize,
) -> bool {
    let events = ui.input(|i| i.events.clone());
    handle_events(ui, doc, view, m, visible_rows, events)
}

fn handle_events(
    ui: &mut egui::Ui,
    doc: &mut Document,
    view: &mut ViewState,
    m: &Metrics,
    visible_rows: usize,
    events: Vec<Event>,
) -> bool {
    let mut moved = false;
    for event in events {
        match event {
            Event::Text(text) => {
                if !text.is_empty() && !text.chars().any(char::is_control) {
                    match &mut view.recorder {
                        Some(r) => {
                            r.perform(&mut doc.buffer, Step::typed(&text));
                        }
                        None => doc.buffer.type_text(&text),
                    }
                    moved = true;
                }
            }
            Event::Ime(egui::ImeEvent::Preedit { text, .. }) => view.preedit = text,
            Event::Ime(egui::ImeEvent::Commit(text)) => {
                view.preedit.clear();
                if !text.is_empty() {
                    match &mut view.recorder {
                        Some(r) => {
                            r.perform(&mut doc.buffer, Step::Insert { text, lines: false });
                        }
                        None => doc.buffer.insert(&text),
                    }
                    moved = true;
                }
            }
            Event::Copy => copy(ui, doc, view, false),
            Event::Cut => {
                copy(ui, doc, view, true);
                moved = true;
            }
            Event::Paste(text) => {
                paste(doc, view, &text);
                moved = true;
            }
            Event::Key { key, pressed: true, modifiers, .. } => {
                let step = macro_step(key, modifiers, visible_rows);
                match (&mut view.recorder, step) {
                    (Some(r), Some(step)) => moved |= r.perform(&mut doc.buffer, step),
                    _ => moved |= handle_key(doc, view, key, modifiers, m, visible_rows),
                }
            }
            _ => {}
        }
    }
    moved
}

/// Up and Down by what's on screen when lines wrap or folds hide some: each cursor moves to
/// the next visual row and keeps its column within the row, instead of skipping a wrapped
/// line's other rows or landing inside a fold. Returns false (move by lines instead) when
/// nothing wraps or is hidden, or the row map is from before this frame's edits.
fn move_by_rows(b: &mut Buffer, rows: Option<&RowMap>, by: isize, extend: bool) -> bool {
    let Some(map) = rows.filter(|m| m.version == b.version()) else { return false };
    let wrap = (map.cols != usize::MAX).then_some(map.cols);
    let total = map.first_row.last().copied().unwrap_or(0);
    if total == 0 {
        return false;
    }
    // A row's char range, by the same rules the layout draws with.
    let row_range = |b: &Buffer, row: usize| -> (usize, usize, bool) {
        let line = map.first_row.partition_point(|&r| r <= row).saturating_sub(1).min(b.len_lines() - 1);
        let (ls, le) = (b.line_start(line), b.line_end(line));
        match wrap {
            Some(cols) => {
                let starts = wrap_segments(&b.line_text(line), cols);
                let seg = (row - map.first_row[line]).min(starts.len() - 1);
                let end = starts.get(seg + 1).map_or(le, |s| ls + s);
                (ls + starts[seg], end, seg + 1 == starts.len())
            }
            None => (ls, le, true),
        }
    };
    let row_of = |b: &Buffer, pos: usize| -> usize {
        let mut line = b.char_to_line(pos);
        let mut col = pos - b.line_start(line);
        if let Some((first, _)) = hidden_range(&map.hidden, line) {
            line = first.saturating_sub(1);
            col = 0;
        }
        let seg = match wrap {
            Some(cols) => wrap_segments(&b.line_text(line), cols).partition_point(|&s| s <= col).saturating_sub(1),
            None => 0,
        };
        map.first_row[line] + seg
    };
    let primary = b.primary();
    let moved: Vec<Selection> = b
        .selections()
        .iter()
        .map(|s| {
            let row = row_of(b, s.head);
            let (start, _, _) = row_range(b, row);
            let goal = s.goal.unwrap_or_else(|| {
                row_hang(b, start, wrap) + visual_width(b.rope().slice(start..s.head.max(start)).chars())
            });
            let target = row as isize + by;
            let head = if target < 0 {
                0
            } else if target as usize >= total {
                b.len_chars()
            } else {
                let (start, end, last) = row_range(b, target as usize);
                // A wrapped row's end is the next row's start: stop just before it.
                let end = if last { end } else { end.saturating_sub(1).max(start) };
                let goal = goal.saturating_sub(row_hang(b, start, wrap));
                start + index_at_col(b.rope().slice(start..end), goal)
            };
            Selection { anchor: if extend { s.anchor } else { head }, head, goal: Some(goal) }
        })
        .collect();
    let primary_index = b.selections().iter().position(|s| *s == primary).unwrap_or(0);
    b.set_selections(moved, primary_index);
    true
}

fn handle_key(
    doc: &mut Document,
    view: &mut ViewState,
    key: Key,
    mods: Modifiers,
    m: &Metrics,
    visible_rows: usize,
) -> bool {
    let b = &mut doc.buffer;
    let (ctrl, shift) = (mods.command, mods.shift);
    match key {
        Key::ArrowLeft | Key::ArrowRight if !mods.alt => b.move_horizontal(key == Key::ArrowRight, ctrl, shift),
        Key::ArrowUp | Key::ArrowDown if !mods.alt => {
            let dir = if key == Key::ArrowDown { 1.0 } else { -1.0 };
            if ctrl {
                // Ctrl+Up/Down scrolls without moving the cursor.
                view.scroll.y += dir * m.row_h;
                return false;
            }
            if !move_by_rows(b, view.rows.as_ref(), dir as isize, shift) {
                b.move_vertical(dir as isize, shift);
            }
        }
        Key::PageUp | Key::PageDown => {
            let dir: isize = if key == Key::PageDown { 1 } else { -1 };
            if !move_by_rows(b, view.rows.as_ref(), dir * visible_rows as isize, shift) {
                b.move_vertical(dir * visible_rows as isize, shift);
            }
            view.scroll.y += dir as f32 * visible_rows as f32 * m.row_h;
        }
        Key::Home if ctrl => b.move_doc_edge(false, shift),
        Key::End if ctrl => b.move_doc_edge(true, shift),
        Key::Home => b.move_home(shift),
        Key::End => b.move_end(shift),
        Key::Backspace => b.delete_backward(ctrl),
        Key::Delete => b.delete_forward(ctrl),
        Key::Enter if ctrl => {
            // Ctrl+Enter: insert a line below without splitting the current one.
            b.move_end(false);
            b.insert_newline();
        }
        Key::Enter => b.insert_newline(),
        Key::Tab if mods.is_none() => b.insert_tab(),
        Key::A if ctrl => b.select_all(),
        Key::Z if ctrl && shift => {
            b.redo();
        }
        Key::Z if ctrl => {
            b.undo();
        }
        Key::Y if ctrl => {
            b.redo();
        }
        Key::L if ctrl => b.select_lines(),
        Key::Escape => {
            if b.selections().len() > 1 {
                b.collapse_to_primary();
            } else if !b.primary().is_empty() {
                let head = b.primary().head;
                b.set_single(Selection::cursor(head));
            } else {
                return false;
            }
        }
        _ => return false,
    }
    true
}

/// Copy (or cut) the selections. With nothing selected the whole line is copied,
/// like VS Code.
fn copy(ui: &egui::Ui, doc: &mut Document, view: &mut ViewState, cut: bool) {
    let clip = macros::copied(&doc.buffer);
    ui.ctx().copy_text(clip.text.clone());
    view.line_clipboard = clip.lines.then_some(clip.text);
    match (&mut view.recorder, cut) {
        (Some(r), true) => {
            r.perform(&mut doc.buffer, Step::Cut);
        }
        (Some(r), false) => {
            r.perform(&mut doc.buffer, Step::Copy);
        }
        (None, true) => macros::cut(&mut doc.buffer),
        (None, false) => {}
    }
}

fn paste(doc: &mut Document, view: &mut ViewState, text: &str) {
    let lines = view.line_clipboard.as_deref() == Some(text);
    match &mut view.recorder {
        Some(r) => {
            r.paste(&mut doc.buffer, text, lines);
        }
        None => macros::paste(&mut doc.buffer, text, lines),
    }
}

/// The step of a macro a key is, if it edits or moves in the text.
fn macro_step(key: Key, mods: Modifiers, visible_rows: usize) -> Option<Step> {
    let (ctrl, shift) = (mods.command, mods.shift);
    let press = match key {
        Key::ArrowLeft if !mods.alt => return Some(Step::key(Press::Left, ctrl, shift)),
        Key::ArrowRight if !mods.alt => return Some(Step::key(Press::Right, ctrl, shift)),
        Key::ArrowUp if !mods.alt && !ctrl => Press::Up,
        Key::ArrowDown if !mods.alt && !ctrl => Press::Down,
        Key::PageUp => Press::PageUp(visible_rows),
        Key::PageDown => Press::PageDown(visible_rows),
        Key::Home if ctrl => Press::Top,
        Key::End if ctrl => Press::Bottom,
        Key::Home => Press::Home,
        Key::End => Press::End,
        Key::Backspace => return Some(Step::key(Press::Backspace, ctrl, false)),
        Key::Delete => return Some(Step::key(Press::Delete, ctrl, false)),
        Key::Enter if ctrl => return Some(Step::key(Press::LineBelow, false, false)),
        Key::Enter => return Some(Step::key(Press::Enter, false, false)),
        Key::Tab if mods.is_none() => return Some(Step::key(Press::Tab, false, false)),
        Key::A if ctrl => return Some(Step::key(Press::SelectAll, false, false)),
        Key::Z if ctrl && !shift => return Some(Step::key(Press::Undo, false, false)),
        Key::Z | Key::Y if ctrl => return Some(Step::key(Press::Redo, false, false)),
        Key::L if ctrl => return Some(Step::key(Press::SelectLine, false, false)),
        Key::Escape => return Some(Step::key(Press::OneCursor, false, false)),
        _ => return None,
    };
    Some(Step::key(press, false, shift))
}

/// Everything [`paint`] needs besides the document and its view state.
#[derive(Clone, Copy)]
struct PaintCtx<'a> {
    layout: &'a Layout,
    m: &'a Metrics,
    rect: Rect,
    text_rect: Rect,
    has_focus: bool,
    opts: Options,
    deco: &'a Decorations,
}

/// The enclosing symbols a sticky-scroll header shows, outermost first.
fn sticky_chain(
    symbols: &[coiman_core::editor::structure::Symbol],
    top_line: usize,
) -> Vec<(usize, coiman_core::editor::structure::SymbolKind)> {
    const MAX_ROWS: usize = 5;
    let mut chain: Vec<_> = symbols
        .iter()
        .filter(|s| s.start_line < top_line && top_line <= s.end_line && s.end_line > s.start_line)
        .map(|s| (s.start_line, s.kind))
        .collect();
    chain.sort_by_key(|(line, _)| *line);
    chain.dedup_by_key(|(line, _)| *line);
    let innermost_first: Vec<_> = chain.into_iter().rev().take(MAX_ROWS).collect();
    innermost_first.into_iter().rev().collect()
}

fn paint(ui: &mut egui::Ui, doc: &mut Document, view: &mut ViewState, ctx: PaintCtx) -> Option<usize> {
    let PaintCtx { layout, m, rect, text_rect, has_focus, opts, deco } = ctx;
    let mut sticky_click = None;
    let pal = theme::colors();
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme::colors().editor_bg);
    let text_painter = painter.with_clip_rect(text_rect);

    let scroll = Vec2::new(view.scroll.x, (view.scroll.y + view.scroll_offset).max(0.0));
    let first_row = (scroll.y / m.row_h).floor() as usize;
    let y_offset = first_row as f32 * m.row_h - scroll.y;
    let rows_on_screen = (rect.height() / m.row_h).ceil() as usize + 1;
    let last_row = (first_row + rows_on_screen).min(layout.total_rows);

    let primary = doc.buffer.primary();
    let primary_line = doc.buffer.char_to_line(primary.head);
    let primary_row = layout.row_of(doc, view, primary.head);
    let bracket = if primary.is_empty() {
        let key = (doc.buffer.version(), primary.head);
        match view.bracket {
            Some((k, pair)) if k == key => pair,
            _ => {
                let pair = doc.matching_bracket(primary.head, BRACKET_SEARCH_LIMIT);
                view.bracket = Some((key, pair));
                pair
            }
        }
    } else {
        None
    };
    let tag_pair = if opts.matching_tags && primary.is_empty() {
        let key = (doc.buffer.version(), primary.head);
        match view.tag_pair {
            Some((k, pair)) if k == key => pair,
            _ => {
                let pair = tag_pair_at(doc, primary.head);
                view.tag_pair = Some((key, pair));
                pair
            }
        }
    } else {
        None
    };
    // The pair around the cursor, spanning lines: (first line inside, last line inside,
    // column, the opener's color).
    let pair_guide = if opts.bracket_pair_guides {
        let key = (doc.buffer.version(), primary.head);
        let pair = match view.enclosing {
            Some((k, pair)) if k == key => pair,
            _ => {
                let pair = doc.enclosing_brackets(primary.head, BRACKET_SEARCH_LIMIT);
                view.enclosing = Some((key, pair));
                pair
            }
        };
        pair.and_then(|(open, close)| {
            let (lo, lc) = (doc.buffer.char_to_line(open), doc.buffer.char_to_line(close));
            (lc > lo + 1).then(|| {
                let col = indent_cols(&doc.buffer, lo).min(indent_cols(&doc.buffer, lc));
                let color = syntax_color(doc, lo, open - doc.buffer.line_start(lo));
                (lo + 1, lc - 1, col, color)
            })
        })
    } else {
        None
    };
    let active_guide = (opts.indent_guides && opts.active_indent_guide)
        .then(|| {
            let buf = &doc.buffer;
            let guide = if buf.indent.use_tabs { tab_width() } else { buf.indent.size.max(1) };
            active_guide(buf, primary_line, guide)
        })
        .flatten();
    let x0 = text_rect.left() - scroll.x;
    let gutter_hovered = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| p.x < text_rect.left() && p.x >= rect.left() && rect.contains(p));

    // Highlight the visible lines in one pass (tree-sitter documents).
    if last_row > first_row {
        let first_line = layout.row(doc, view, first_row).line;
        let last_line = layout.row(doc, view, last_row - 1).line;
        if let Some(ts) = &mut doc.ts {
            ts.prepare(&doc.buffer, first_line, last_line, opts.rainbow_brackets);
        } else {
            doc.highlighter.set_rainbow(opts.rainbow_brackets);
        }
    }

    view.bidi_rows.clear();
    for (i, row_idx) in (first_row..last_row).enumerate() {
        let row = layout.row(doc, view, row_idx);
        if let Some(drawn) = bidi_row_of(ui, doc, view, &row, m, opts.ligatures) {
            view.bidi_rows.insert(row.start, drawn);
        }
        let bidi = view.bidi_rows.get(&row.start).cloned();
        let y = rect.top() + y_offset + i as f32 * m.row_h;
        let buf = &doc.buffer;

        // Indent guides: one line per indentation level, also across blank lines.
        let guide = if buf.indent.use_tabs { tab_width() } else { buf.indent.size.max(1) };
        let mut levels = if opts.indent_guides { indent_cols(buf, row.line) / guide } else { 0 };
        // Where the row's text starts: under the line's indentation when it goes on from above.
        let hang = if bidi.is_some() { 0 } else { row_hang(buf, row.start, m.wrap_cols) };
        if !row.first {
            levels = levels.min(hang.div_ceil(guide));
        }
        let text_x = x0 + hang as f32 * m.char_w;
        for level in 0..levels {
            let x = (x0 + (level * guide) as f32 * m.char_w).round() + 0.5;
            let active = active_guide.is_some_and(|(l, first, last)| l == level && (first..=last).contains(&row.line));
            let color = if active { pal.indent_guide_active } else { pal.indent_guide };
            text_painter.vline(x, y..=y + m.row_h, Stroke::new(1.0, color));
        }
        if let Some((first, last, col, color)) = pair_guide
            && (first..=last).contains(&row.line)
        {
            let x = (x0 + col as f32 * m.char_w).round() + 0.5;
            text_painter.vline(x, y..=y + m.row_h, Stroke::new(1.0, color));
        }

        for ruler in &deco.rulers {
            let x = (x0 + *ruler as f32 * m.char_w).round() + 0.5;
            text_painter.vline(x, y..=y + m.row_h, Stroke::new(1.0, pal.indent_guide));
        }

        // Where words drawn as pictures moved this row's text when it was last painted, so
        // selections, brackets and marks follow it. The cursor's line is drawn plain.
        let row_shifts: Vec<WordShift> = if row.line == doc.buffer.char_to_line(doc.buffer.primary().head) {
            Vec::new()
        } else {
            view.word_shifts.get(&row.start).cloned().unwrap_or_default()
        };

        // Where characters `a` to `b` are, from the left: in pieces where directions meet.
        let spans = |buf: &Buffer, a: usize, b: usize| match &bidi {
            Some(drawn) => {
                let pieces = drawn.spans(a - row.start, b.max(a) - row.start);
                pieces.into_iter().map(|(xa, xb)| (x0 + xa, x0 + xb)).collect()
            }
            None => vec![(
                x0 + shifted(&row_shifts, col_x(buf, row.start, a, m)),
                x0 + shifted(&row_shifts, col_x(buf, row.start, b, m)),
            )],
        };
        // Where the row's text stops.
        let row_right = |buf: &Buffer| match &bidi {
            Some(drawn) => x0 + drawn.right(),
            None => x0 + shifted(&row_shifts, col_x(buf, row.start, row.end, m)),
        };

        // Current line highlight.
        if row_idx == primary_row {
            text_painter.rect_stroke(
                Rect::from_min_max(Pos2::new(text_rect.left(), y), Pos2::new(text_rect.right(), y + m.row_h)),
                0.0,
                Stroke::new(1.0, pal.current_line),
                egui::StrokeKind::Inside,
            );
        }

        // Selections on this row; a selection continuing past the line end
        // shows one extra cell for the newline.
        for s in buf.selections() {
            if s.is_empty() || s.end() < row.start || s.start() > row.end {
                continue;
            }
            let a = s.start().max(row.start);
            let b = s.end().min(row.end);
            let mut pieces = spans(buf, a, b);
            if s.end() > row.end && row.end == buf.line_end(row.line) {
                let right = row_right(buf);
                match pieces.last_mut().filter(|last| (last.1 - right).abs() < 0.5) {
                    Some(last) => last.1 += m.char_w * 0.6,
                    None => pieces.push((right, right + m.char_w * 0.6)),
                }
            }
            for (xa, xb) in pieces.into_iter().filter(|(xa, xb)| xb > xa) {
                text_painter.rect_filled(
                    Rect::from_min_max(Pos2::new(xa, y), Pos2::new(xb, y + m.row_h)),
                    0.0,
                    pal.selection,
                );
            }
        }

        // The tag pair the cursor is in: both names framed.
        for (s, e) in tag_pair.into_iter().flatten() {
            let (a, b) = (s.max(row.start), e.min(row.end));
            for (xa, xb) in spans(buf, a, b).into_iter().filter(|_| b > a) {
                text_painter.rect_stroke(
                    Rect::from_min_max(Pos2::new(xa, y), Pos2::new(xb, y + m.row_h)),
                    0.0,
                    Stroke::new(1.0, pal.bracket_match),
                    egui::StrokeKind::Inside,
                );
            }
        }

        // Matching brackets.
        if let Some((open, close)) = bracket {
            for p in [open, close] {
                if p >= row.start && p < row.end {
                    let x = spans(buf, p, p + 1).first().map_or(x0, |s| s.0);
                    text_painter.rect_stroke(
                        Rect::from_min_size(Pos2::new(x, y), Vec2::new(m.char_w, m.row_h)),
                        0.0,
                        Stroke::new(1.0, pal.bracket_match),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }

        // Plugin coloring: backgrounds under the text, the rest in the text itself.
        let mut line_highlights: Vec<Highlight> =
            deco.highlights.iter().filter_map(|h| h.get(&row.line)).flatten().cloned().collect();
        // Words drawn as pictures: their own characters are hidden under them.
        let cursor_line = doc.buffer.char_to_line(doc.buffer.primary().head);
        let word_images: &[WordImage] = deco
            .word_images
            .as_ref()
            .filter(|_| row.line != cursor_line && bidi.is_none())
            .and_then(|w| w.get(&row.line))
            .map_or(&[], Vec::as_slice);
        for image in word_images {
            line_highlights.push(Highlight {
                start: image.start,
                end: image.end,
                foreground: Some(Color32::TRANSPARENT),
                background: None,
                italic: false,
                strike: false,
                frame: None,
            });
        }
        if !line_highlights.is_empty() {
            let highlights = &line_highlights;
            let line_start = buf.line_start(row.line);
            for h in highlights {
                let (a, b) = ((line_start + h.start).max(row.start), (line_start + h.end).min(row.end));
                let (Some(color), true) = (h.background, b > a) else { continue };
                for (xa, xb) in spans(buf, a, b) {
                    let chip = Rect::from_min_max(Pos2::new(xa, y + 1.0), Pos2::new(xb, y + m.row_h - 1.0));
                    text_painter.rect_filled(chip, 2.0, color);
                    if let Some(frame) = h.frame {
                        text_painter.rect_stroke(chip, 2.0, egui::Stroke::new(1.0, frame), egui::StrokeKind::Inside);
                    }
                }
            }
        }

        // Each picture takes the color its first character would have, quote or letter.
        let image_colors: Vec<Color32> = word_images.iter().map(|w| syntax_color(doc, row.line, w.start)).collect();
        // Text.
        let job = row_job(
            doc,
            view,
            &row,
            m,
            Some(&line_highlights).filter(|h| !h.is_empty()).map(|h| h.as_slice()),
            opts.ligatures,
        );
        let galley = ui.fonts_mut(|f| {
            let job = fit_to_cells(job, m.char_w, m.letter_gap, f);
            f.layout_job(job)
        });
        let text_y = y + m.text_top;
        // The code's baseline, so the pictures' text sits on it.
        let baseline = galley.rows.first().and_then(|r| r.glyphs.first().map(|g| text_y + r.pos.y + g.pos.y));
        let buf = &doc.buffer;
        // Names take their own font's width, on the code's baseline, in their syntax color,
        // and the rest of the row closes up behind them (or makes room), as text would.
        let clip = text_painter.clip_rect();
        let text_color = theme::colors().text;
        let mut shifts = Vec::new();
        let (mut from, mut shift) = (f32::NEG_INFINITY, 0.0);
        for (image, color) in word_images.iter().zip(image_colors) {
            let line_start = buf.line_start(row.line);
            let (a, b) = ((line_start + image.start).max(row.start), (line_start + image.end).min(row.end));
            if b <= a {
                continue;
            }
            let (xa, xb) = (x0 + col_x(buf, row.start, a, m), x0 + col_x(buf, row.start, b, m));
            // The text up to the name, moved left by what the names before it saved.
            let before = Rect::from_x_y_ranges((from - shift).max(clip.left())..=(xa - shift), clip.y_range());
            text_painter.with_clip_rect(before.intersect(clip)).galley(
                Pos2::new(text_x - shift, text_y),
                galley.clone(),
                text_color,
            );
            let at = xa - shift;
            let top = baseline.map_or(y + (m.row_h - image.size.y) / 2.0, |b| b - image.baseline);
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            text_painter.image(image.texture, Rect::from_min_size(Pos2::new(at, top), image.size), uv, color);
            // The picture is cropped a little past the ink; the name's own width ends there.
            let width = (image.size.x - WORD_IMAGE_MARGIN).max(0.0);
            shifts.push(WordShift { cells: (xa - x0, xb - x0), drawn: (at - x0, at + width - x0) });
            shift += (xb - xa) - width;
            from = xb;
        }
        let rest = Rect::from_x_y_ranges((from - shift).max(clip.left())..=clip.right(), clip.y_range());
        text_painter.with_clip_rect(rest.intersect(clip)).galley(Pos2::new(text_x - shift, text_y), galley, text_color);
        if shifts.is_empty() {
            view.word_shifts.remove(&row.start);
        } else {
            view.word_shifts.insert(row.start, shifts);
        }
        // Columns that don't count: laid over the text, so its colors fade evenly.
        if row.first {
            for (from, to) in &deco.dim_columns {
                let xa = x0 + (from.saturating_sub(1)) as f32 * m.char_w;
                let xb = if *to == 0 { text_rect.right() } else { x0 + *to as f32 * m.char_w };
                if xb > xa {
                    let area = Rect::from_min_max(Pos2::new(xa, y), Pos2::new(xb, y + m.row_h));
                    text_painter.rect_filled(area, 0.0, pal.editor_bg.gamma_multiply(0.65));
                }
            }
        }

        // Misspelled words: dots, so they aren't taken for the squiggle of a problem.
        for &(from, to) in deco.spelling.iter().flat_map(|s| s.get(&row.line)).flatten() {
            if deco.spelling_typed.is_some_and(|(line, at)| line == row.line && (from..=to).contains(&at)) {
                continue;
            }
            let line_start = buf.line_start(row.line);
            let (a, b) = ((line_start + from).max(row.start), (line_start + to).min(row.end));
            if a < b {
                for (xa, xb) in spans(buf, a, b) {
                    dots(&text_painter, xa, xb, y + m.row_h - 2.0, severity_color(3));
                }
            }
        }

        // Diagnostics: squiggles under their text, and the most severe
        // error/warning message after the end of its line.
        let mut inline: Option<&Mark> = None;
        for mark in deco.marks.iter().take_while(|k| k.start <= row.end.max(row.start + 1)) {
            if mark.severity <= 2 && mark.line == row.line && inline.is_none_or(|i| mark.severity < i.severity) {
                inline = Some(mark);
            }
            let before = mark.end < row.start || (mark.end == row.start && mark.start < row.start);
            let after = mark.start > row.end || (mark.start == row.end && mark.end > row.end);
            if mark.severity > 3 || before || after {
                continue;
            }
            let a = mark.start.max(row.start);
            let b = mark.end.min(row.end);
            let color = severity_color(mark.severity);
            if b > a {
                for (xa, xb) in spans(buf, a, b) {
                    squiggle(&text_painter, xa, xb, y + m.row_h - 2.0, color);
                }
            } else {
                let xa = match &bidi {
                    Some(drawn) => x0 + drawn.cursor(a - row.start),
                    None => x0 + shifted(&row_shifts, col_x(buf, row.start, a, m)),
                };
                squiggle(&text_painter, xa, xa + m.char_w, y + m.row_h - 2.0, color);
            }
        }
        let printed = deco.values.binary_search_by_key(&row.line, |v| v.0).ok().map(|at| &deco.values[at].1);
        if inline.is_none()
            && row.end == buf.line_end(row.line)
            && let Some(value) = printed
        {
            let x = row_right(buf) + 3.0 * m.char_w;
            text_painter.text(Pos2::new(x, text_y), egui::Align2::LEFT_TOP, value, m.font_id.clone(), pal.accent);
        } else if inline.is_none()
            && row.end == buf.line_end(row.line)
            && let Some((_, blame)) = deco.blame.as_ref().filter(|(line, _)| *line == row.line)
        {
            let x = row_right(buf) + 3.0 * m.char_w;
            text_painter.text(Pos2::new(x, text_y), egui::Align2::LEFT_TOP, blame, m.font_id.clone(), pal.text_dim);
        }
        if let Some(mark) = inline
            && row.end == buf.line_end(row.line)
        {
            let x = row_right(buf) + 3.0 * m.char_w;
            let message = mark.message.lines().next().unwrap_or_default();
            text_painter.text(
                Pos2::new(x, text_y),
                egui::Align2::LEFT_TOP,
                message,
                m.font_id.clone(),
                severity_color(mark.severity).gamma_multiply(0.8),
            );
        }

        // Coverage: a bar beside where Git's goes.
        if row.first
            && let Some((_, color)) = deco.coverage.iter().find(|(line, _)| *line == row.line)
        {
            let x = text_rect.left() - CHANGE_ZONE + 6.0;
            painter.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(3.0, m.row_h)), 0.0, *color);
        }

        // Git change marker: a bar beside the line numbers, or a wedge where lines were deleted.
        if let Some(change) = deco.change_at(row.line) {
            let x = text_rect.left() - CHANGE_ZONE + 2.0;
            let color = change_color(change.kind);
            if change.kind == ChangeKind::Deleted {
                if row.first {
                    let tip = Pos2::new(x + 6.0, y);
                    painter.add(egui::Shape::convex_polygon(
                        vec![Pos2::new(x, y - 4.0), tip, Pos2::new(x, y + 4.0)],
                        color,
                        Stroke::NONE,
                    ));
                }
            } else {
                painter.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(3.0, m.row_h)), 0.0, color);
            }
        }

        // Fold chevron: always for folded regions, on gutter hover for open ones.
        if row.first
            && let Some(f) = deco.folds.iter().find(|f| f.start == row.line)
        {
            let folded = view.folded.contains(&f.start);
            if folded || gutter_hovered {
                let size = (m.row_h * 0.7).min(FOLD_ZONE);
                let center = Pos2::new(text_rect.left() - CHANGE_ZONE - FOLD_ZONE / 2.0, y + m.row_h / 2.0);
                let icon =
                    if folded { crate::ui::icons::Icon::ChevronRight } else { crate::ui::icons::Icon::ChevronDown };
                crate::ui::icons::paint(
                    &painter,
                    Rect::from_center_size(center, Vec2::splat(size)),
                    icon,
                    pal.line_number,
                );
            }
            if folded && row.end == buf.line_end(row.line) {
                // "…" box after the line, like VS Code's folded-region marker.
                let x = row_right(buf) + m.char_w;
                let pill = Rect::from_min_size(Pos2::new(x, y + 2.0), Vec2::new(3.0 * m.char_w, m.row_h - 4.0));
                text_painter.rect_filled(pill, 3.0, pal.hover_bg);
                for k in 0..3 {
                    let dot = Pos2::new(pill.left() + (k as f32 + 0.5) * m.char_w, pill.center().y);
                    text_painter.circle_filled(dot, 1.3, pal.text_dim);
                }
            }
        }

        // Paused line: highlighted, with an arrow in the margin.
        if deco.debug_line == Some(row.line) {
            let band = Rect::from_min_max(Pos2::new(text_rect.left(), y), Pos2::new(text_rect.right(), y + m.row_h));
            text_painter.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(0xFF, 0xD7, 0x00, 28));
        }
        let margin = |size: f32| {
            Rect::from_center_size(
                Pos2::new(text_rect.left() - m.gutter_w + RUN_ZONE / 2.0 + 1.0, y + m.row_h / 2.0),
                Vec2::splat(size),
            )
        };
        if row.first && deco.bookmarks.binary_search(&row.line).is_ok() {
            let left = text_rect.left() - m.gutter_w + 1.0;
            let bar = Rect::from_min_max(Pos2::new(left, y + 1.0), Pos2::new(left + 4.0, y + m.row_h - 1.0));
            painter.rect_filled(bar, 1.0, pal.accent);
        }
        let breakpoint = deco.breakpoints.iter().find(|b| b.0 == row.line).filter(|_| row.first);
        if let Some((_, color, special)) = breakpoint {
            let r = margin(m.row_h * 0.55);
            painter.circle_filled(r.center(), r.width() / 2.0, *color);
            if *special {
                // Conditions and log points get a mark in the middle.
                painter.hline(r.x_range().shrink(r.width() * 0.25), r.center().y, Stroke::new(1.5, pal.editor_bg));
            }
        }
        if deco.debug_line == Some(row.line) && row.first {
            crate::ui::icons::paint(
                &painter,
                margin(m.row_h * 0.8),
                crate::ui::icons::Icon::Play,
                Color32::from_rgb(0xFF, 0xCC, 0x00),
            );
        }
        if row.first
            && breakpoint.is_none()
            && let Some((_, color)) = deco.color_marks.iter().find(|c| c.0 == row.line)
        {
            let size = (m.row_h * 0.6).min(RUN_ZONE);
            let at = Rect::from_center_size(
                Pos2::new(text_rect.left() - m.gutter_w + RUN_ZONE / 2.0 + 1.0, y + m.row_h / 2.0),
                Vec2::splat(size),
            );
            painter.rect_filled(at, 2.0, *color);
            painter.rect_stroke(at, 2.0, Stroke::new(1.0, Color32::from_gray(0x80)), egui::StrokeKind::Outside);
        }
        // Test run button (with the last result's icon and color).
        if row.first
            && breakpoint.is_none()
            && deco.debug_line != Some(row.line)
            && let Some((_, icon, color)) = deco.runnables.iter().find(|r| r.0 == row.line)
        {
            let size = (m.row_h * 0.8).min(RUN_ZONE);
            let at = Rect::from_center_size(
                Pos2::new(text_rect.left() - m.gutter_w + RUN_ZONE / 2.0 + 1.0, y + m.row_h / 2.0),
                Vec2::splat(size),
            );
            crate::ui::icons::paint(&painter, at, icon.unwrap_or(crate::ui::icons::Icon::Play), *color);
        }

        if row.first
            && let Some((_, color)) = deco.bulb.filter(|(at, _)| *at == row.line)
        {
            let size = (m.row_h * 0.85).min(BULB_ZONE);
            let center = Pos2::new(text_rect.left() - m.gutter_w + RUN_ZONE + BULB_ZONE / 2.0, y + m.row_h / 2.0);
            crate::ui::icons::paint(
                &painter,
                Rect::from_center_size(center, Vec2::splat(size)),
                crate::ui::icons::Icon::Bulb,
                color,
            );
        }

        // Line number.
        if row.first {
            let color =
                if row.line == primary_line { theme::colors().line_number_active } else { theme::colors().line_number };
            painter.text(
                Pos2::new(text_rect.left() - CHANGE_ZONE - FOLD_ZONE - 1.5, text_y),
                egui::Align2::RIGHT_TOP,
                (row.line + 1).to_string(),
                m.font_id.clone(),
                color,
            );
        }
    }

    // Sticky scroll: the enclosing symbols stay pinned above the code, one
    // line per nesting level, outermost first. Clicking one scrolls to it.
    if opts.sticky_scroll && first_row > 0 {
        let top_line = layout.row(doc, view, first_row).line;
        let chain = sticky_chain(&doc.structure().symbols, top_line);
        for (i, (line, kind)) in chain.into_iter().enumerate() {
            let row = Rect::from_min_size(
                Pos2::new(text_rect.left(), text_rect.top() + i as f32 * m.row_h),
                Vec2::new(text_rect.width(), m.row_h),
            );
            let resp = ui.interact(row, egui::Id::unique(("sticky_scroll", doc.uid, line)), Sense::click());
            let bg = if resp.hovered() { pal.hover_bg } else { pal.widget_bg };
            painter.rect_filled(row, 0.0, bg);
            painter.hline(row.x_range(), row.bottom(), Stroke::new(1.0, pal.border));
            let text = doc.buffer.line_text(line).trim_end().to_owned();
            let indent = indent_cols(&doc.buffer, line).min(12) as f32 * m.char_w;
            let glyph = kind.word().chars().next().unwrap_or('·').to_ascii_uppercase().to_string();
            painter.text(
                Pos2::new(row.left() + 4.0 + indent, row.center().y),
                egui::Align2::LEFT_CENTER,
                glyph,
                m.font_id.clone(),
                pal.accent,
            );
            painter.text(
                Pos2::new(row.left() + 20.0 + indent, row.center().y),
                egui::Align2::LEFT_CENTER,
                text,
                m.font_id.clone(),
                pal.text,
            );
            if resp.clicked() {
                sticky_click = Some(line);
            }
        }
    }

    // Cursors.
    let shown = has_focus && {
        if opts.caret.blink {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            for s in doc.buffer.selections() {
                s.head.hash(&mut h);
            }
            doc.buffer.version().hash(&mut h);
            caret_shown(ui, h.finish())
        } else {
            true
        }
    };
    if shown {
        for s in doc.buffer.selections() {
            // A block cursor sits on the last selected char of a forward selection.
            let block_at = if opts.block_cursor && s.head > s.anchor { s.head - 1 } else { s.head };
            let row_idx = layout.row_of(doc, view, block_at);
            if row_idx < first_row || row_idx >= last_row {
                continue;
            }
            let row = layout.row(doc, view, row_idx);
            let y = rect.top() + y_offset + (row_idx - first_row) as f32 * m.row_h;
            let drawn = view.bidi_rows.get(&row.start);
            let x = match drawn {
                Some(drawn) => x0 + drawn.cursor(s.head.saturating_sub(row.start)),
                None => x0 + col_x(&doc.buffer, row.start, s.head, m),
            };
            if opts.block_cursor {
                // A block on the char under the cursor (the last selected char
                // when a selection extends forward, as in Vim's visual mode).
                let at = block_at.max(row.start);
                let letter = drawn.and_then(|d| d.spans(at - row.start, at - row.start + 1).first().copied());
                let x = match (letter, drawn) {
                    (Some((left, _)), _) => x0 + left,
                    (None, Some(_)) => x,
                    (None, None) => x0 + col_x(&doc.buffer, row.start, at, m),
                };
                let block = Rect::from_min_size(Pos2::new(x, y), Vec2::new(m.char_w, m.row_h));
                text_painter.rect_filled(block, 0.0, pal.cursor.gamma_multiply(0.55));
            } else {
                let caret = match opts.caret.shape {
                    CaretShape::Line => Rect::from_min_size(Pos2::new(x, y), Vec2::new(opts.caret.width, m.row_h)),
                    CaretShape::Block => Rect::from_min_size(Pos2::new(x, y), Vec2::new(m.char_w, m.row_h)),
                    CaretShape::Underline => Rect::from_min_size(
                        Pos2::new(x, y + m.row_h - opts.caret.width),
                        Vec2::new(m.char_w, opts.caret.width),
                    ),
                };
                let color =
                    if opts.caret.shape == CaretShape::Block { pal.cursor.gamma_multiply(0.55) } else { pal.cursor };
                text_painter.rect_filled(caret, 0.0, color);
            }
            if *s == primary && !view.preedit.is_empty() {
                let galley = ui.fonts_mut(|f| f.layout_no_wrap(view.preedit.clone(), m.font_id.clone(), pal.editor_fg));
                let w = galley.size().x;
                text_painter.rect_filled(
                    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, m.row_h)),
                    0.0,
                    theme::colors().editor_bg,
                );
                text_painter.galley(Pos2::new(x, y + m.text_top), galley, pal.editor_fg);
                text_painter.hline(x..=x + w, y + m.row_h - 1.0, Stroke::new(1.0, pal.editor_fg));
            }
        }
    }
    sticky_click
}

/// How the characters of a row with right-to-left letters are drawn. `None` for any other row,
/// which goes by columns, and for one with inlay hints in it.
fn bidi_row_of(
    ui: &egui::Ui,
    doc: &mut Document,
    view: &mut ViewState,
    row: &Row,
    m: &Metrics,
    ligatures: bool,
) -> Option<BidiRow> {
    let text = doc.buffer.rope().slice(row.start..row.end);
    if !bidi_row::has_rtl(text.chars()) {
        return None;
    }
    let line_start = doc.buffer.line_start(row.line);
    let mut columns = Columns::at(visual_width(doc.buffer.rope().slice(line_start..row.start).chars()));
    let mut chars = Vec::with_capacity(row.end - row.start);
    for c in text.chars() {
        let w = columns.add(c);
        chars.push((c, if c == '\t' { w } else { 1 }));
    }
    let job = row_job(doc, view, row, m, None, ligatures);
    let galley = ui.fonts_mut(|f| {
        let job = fit_to_cells(job, m.char_w, m.letter_gap, f);
        f.layout_job(job)
    });
    BidiRow::new(&chars, &galley)
}

/// A wavy underline from `x0` to `x1` around height `y`.
fn dots(painter: &egui::Painter, x0: f32, x1: f32, y: f32, color: Color32) {
    let mut x = x0 + 1.0;
    while x < x1 {
        painter.circle_filled(Pos2::new(x, y), 1.0, color);
        x += 4.0;
    }
}

fn squiggle(painter: &egui::Painter, x0: f32, x1: f32, y: f32, color: Color32) {
    let mut points = Vec::new();
    let mut x = x0;
    let mut up = true;
    while x <= x1 + 0.5 {
        points.push(Pos2::new(x, if up { y - 1.0 } else { y + 1.0 }));
        x += 2.0;
        up = !up;
    }
    if points.len() >= 2 {
        painter.add(egui::Shape::line(points, Stroke::new(1.0, color)));
    }
}

/// Visual columns of leading whitespace; blank lines take the smaller indent of
/// the nearest non-blank lines above and below (as VS Code does for guides).
/// How far around the cursor to look for its tag's partner, in chars.
const TAG_WINDOW: usize = 200_000;
/// How far the active indent guide is followed up and down, in lines.
const ACTIVE_GUIDE_LINES: usize = 2_000;

/// The tag name under `pos` and its partner's, as char ranges, in markup files.
fn tag_pair_at(doc: &Document, pos: usize) -> Option<TagPair> {
    let mode = coiman_core::editor::auto_tags::TagMode::for_extension(&doc.extension());
    if mode == coiman_core::editor::auto_tags::TagMode::Off {
        return None;
    }
    let buf = &doc.buffer;
    let (a, b) = (pos.saturating_sub(TAG_WINDOW), (pos + TAG_WINDOW).min(buf.len_chars()));
    let chars: Vec<char> = buf.rope().slice(a..b).chars().collect();
    let pair = coiman_core::editor::auto_tags::matching_tag(mode, &chars, pos - a)?;
    Some(pair.map(|(s, e)| (s + a, e + a)))
}

/// The indent guide of the block holding `line`, as VS Code highlights it: its level and
/// the lines it runs through. A line that opens a deeper block takes that block's guide.
fn active_guide(buf: &Buffer, line: usize, guide: usize) -> Option<(usize, usize, usize)> {
    let level = |l: usize| indent_cols(buf, l) / guide;
    let here = level(line);
    let next = if line + 1 < buf.len_lines() { level(line + 1) } else { 0 };
    let (guide_level, from) = if next > here {
        (here, line + 1)
    } else if here > 0 {
        (here - 1, line)
    } else {
        return None;
    };
    let inside = |l: usize| level(l) > guide_level;
    let mut first = from;
    while first > 0 && from - first < ACTIVE_GUIDE_LINES && inside(first - 1) {
        first -= 1;
    }
    let mut last = from;
    while last + 1 < buf.len_lines() && last - from < ACTIVE_GUIDE_LINES && inside(last + 1) {
        last += 1;
    }
    Some((guide_level, first, last))
}

fn indent_cols(buf: &Buffer, line: usize) -> usize {
    let leading = |l: usize| -> Option<usize> {
        let text = buf.line_text(l);
        let ws: String = text.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        (ws.len() < text.len()).then(|| visual_width(ws.chars()))
    };
    if let Some(cols) = leading(line) {
        return cols;
    }
    let above = (line.saturating_sub(GUIDE_SEARCH_LINES)..line).rev().find_map(leading);
    let below = (line + 1..(line + GUIDE_SEARCH_LINES).min(buf.len_lines())).find_map(leading);
    above.unwrap_or(0).min(below.unwrap_or(0))
}

/// Builds the text for one row: syntax colors, tabs expanded to spaces.
/// Syntax color runs with plugin colors on top.
fn overlay_runs(runs: &[(usize, Color32, Look)], highlights: &[Highlight], len: usize) -> Vec<(usize, Color32, Look)> {
    let mut styles = Vec::with_capacity(len);
    for &(end, color, look) in runs {
        let end = end.min(len);
        if end > styles.len() {
            styles.resize(end, (color, look));
        }
    }
    styles.resize(len, (theme::colors().editor_fg, Look::default()));
    for h in highlights {
        for style in styles.iter_mut().take(h.end.min(len)).skip(h.start) {
            style.0 = h.foreground.unwrap_or(style.0);
            style.1.italic |= h.italic;
            style.1.strike |= h.strike;
        }
    }
    let mut out: Vec<(usize, Color32, Look)> = Vec::new();
    for (i, (color, look)) in styles.into_iter().enumerate() {
        match out.last_mut() {
            Some(last) if last.1 == color && last.2 == look => last.0 = i + 1,
            _ => out.push((i + 1, color, look)),
        }
    }
    out
}

/// Characters from a fallback font aren't as wide as the code font's. Columns are,
/// so each such character gets spacing that makes it take up its cells, or all
/// the text after it would drift from the cursor.
///
/// Scripts whose letters join or combine (Arabic, Hebrew with points, Devanagari and
/// the other scripts of India, Thai...) are kept together so the font can shape them:
/// a run of them is one piece, and the room it lacks, or takes too much, goes before
/// the text after it.
///
/// `gap` is the part of a cell that is room after its letter. egui puts it before each letter
/// but the row's first.
fn fit_to_cells(mut job: LayoutJob, char_w: f32, gap: f32, fonts: &mut egui::epaint::text::FontsView<'_>) -> LayoutJob {
    if gap > 0.0 {
        for section in &mut job.sections {
            section.format.extra_letter_spacing = gap;
        }
    }
    if job.text.is_ascii() {
        return job;
    }
    let mut sections = Vec::with_capacity(job.sections.len());
    // Room owed by a shaped run at the end of a section, given to the next one.
    let mut owed = 0.0;
    for section in &job.sections {
        let (start, end) = (section.byte_range.start.0, section.byte_range.end.0);
        let mut from = start;
        let mut leading = section.leading_space + std::mem::take(&mut owed);
        let mut push = |range: std::ops::Range<usize>, format: TextFormat, leading: &mut f32| {
            if !range.is_empty() {
                sections.push(egui::text::LayoutSection {
                    leading_space: std::mem::take(leading),
                    byte_range: egui::epaint::text::ByteIndex(range.start)..egui::epaint::text::ByteIndex(range.end),
                    format,
                });
            }
        };
        // The shaped run being read: where it starts and how many cells it takes.
        let mut run: Option<(usize, usize)> = None;
        let mut chars = job.text[start..end].char_indices().peekable();
        while let Some((offset, c)) = chars.next() {
            let at = start + offset;
            // An emoji, or the letters of a flag: one picture, no wider than its cells.
            let rest = &job.text[at..end];
            let len = if c.is_ascii() && !rest[1..].starts_with(['\u{FE0F}', '\u{20E3}']) {
                1
            } else {
                picture_len(rest.chars())
            };
            let cells = if len > 1 || (!c.is_ascii() && coiman_core::editor::emoji::is_emoji(c)) {
                visual_width(rest.chars().take(len))
            } else {
                0
            };
            if cells == 2 {
                for _ in 1..len {
                    chars.next();
                }
                push(from..at, section.format.clone(), &mut leading);
                from = at + rest.chars().take(len).map(char::len_utf8).sum::<usize>();
                if at > 0 {
                    leading += gap;
                }
                let room = cells as f32 * char_w - gap;
                let (font_id, width) = fit_picture(&job.text[at..from], &section.format.font_id, room, fonts);
                let format = TextFormat { extra_letter_spacing: 0.0, font_id, ..section.format.clone() };
                push(at..from, format, &mut leading);
                leading = room - width;
                continue;
            }
            let cells = if c.is_ascii() { 1 } else { crate::buffer::char_width(c, 0) };
            if is_shaped_script(c) || (cells == 0 && run.is_some()) {
                let (run_start, run_cells) = run.get_or_insert((at, 0));
                *run_cells += cells;
                let (run_start, run_cells) = (*run_start, *run_cells);
                let joins = |n: char| is_shaped_script(n) || (!n.is_ascii() && crate::buffer::char_width(n, 0) == 0);
                if chars.peek().is_some_and(|&(_, n)| joins(n)) {
                    continue;
                }
                run = None;
                let run_end = at + c.len_utf8();
                push(from..run_start, section.format.clone(), &mut leading);
                // Joined letters stay joined: the room goes around the run, not into it.
                if run_start > 0 {
                    leading += gap;
                }
                let format = TextFormat { extra_letter_spacing: 0.0, ..section.format.clone() };
                push(run_start..run_end, format, &mut leading);
                let shaped = fonts.layout_no_wrap(
                    job.text[run_start..run_end].to_owned(),
                    section.format.font_id.clone(),
                    Color32::WHITE,
                );
                leading = run_cells as f32 * char_w - gap - shaped.size().x;
                from = run_end;
                continue;
            }
            if c.is_ascii() || cells == 0 {
                continue;
            }
            let advance = if matches!(c as u32, 0x2600..=0x27BF | 0x1F000..) {
                // Emoji are drawn at another size than the font tells.
                let font = section.format.font_id.clone();
                fonts.layout_no_wrap(c.to_string(), font, Color32::WHITE).size().x
            } else {
                fonts.glyph_width(&section.format.font_id, c)
            };
            let room = cells as f32 * char_w - gap - advance;
            if room.abs() < 0.05 {
                continue;
            }
            push(from..at, section.format.clone(), &mut leading);
            // As leading space, which the row's first letter gets too.
            leading += room;
            push(at..at + c.len_utf8(), section.format.clone(), &mut leading);
            from = at + c.len_utf8();
        }
        push(from..end, section.format.clone(), &mut leading);
        owed = leading;
    }
    LayoutJob { sections, ..job }
}

/// The font size at which `picture`, an emoji or a flag, is no wider than `room`, and its width then.
pub(crate) fn fit_picture(
    picture: &str,
    font: &FontId,
    room: f32,
    fonts: &mut egui::epaint::text::FontsView<'_>,
) -> (FontId, f32) {
    let mut width = |font: &FontId| fonts.layout_no_wrap(picture.to_owned(), font.clone(), Color32::WHITE).size().x;
    let full = width(font);
    if full <= room {
        return (font.clone(), full);
    }
    let smaller = FontId::new(font.size * room / full, font.family.clone());
    let width = width(&smaller);
    (smaller, width)
}

/// Whether `c` is in a script whose letters join or combine, so it is shaped as a run
/// rather than drawn a letter at a time.
fn is_shaped_script(c: char) -> bool {
    matches!(c as u32,
        // Hebrew, Arabic, Syriac, Thaana, N'Ko, Samaritan, Mandaic
        0x0590..=0x08FF
        // Devanagari, Bengali, Gurmukhi, Gujarati, Oriya, Tamil, Telugu, Kannada, Malayalam, Sinhala
        | 0x0900..=0x0DFF
        // Thai, Lao, Tibetan, Myanmar
        | 0x0E00..=0x109F
        // Khmer
        | 0x1780..=0x17FF
        // Devanagari extended
        | 0xA8E0..=0xA8FF
        // Hebrew and Arabic presentation forms
        | 0xFB1D..=0xFDFF
        | 0xFE70..=0xFEFF
        // Zero-width non-joiner and joiner
        | 0x200C..=0x200D
    )
}

/// Appends `text` to the row; `apart` keeps it a section of its own, which `append` merges
/// into the one before when the format is the same. egui joins a font's ligatures only
/// within a section.
fn append_piece(job: &mut LayoutJob, text: &str, format: TextFormat, apart: bool) {
    if !apart || job.sections.is_empty() {
        job.append(text, 0.0, format);
        return;
    }
    let start = job.text.len();
    job.text.push_str(text);
    let byte_range = egui::text::ByteIndex(start)..egui::text::ByteIndex(job.text.len());
    job.sections.push(egui::text::LayoutSection { leading_space: 0.0, byte_range, format });
}

fn row_job(
    doc: &mut Document,
    view: &mut ViewState,
    row: &Row,
    m: &Metrics,
    highlights: Option<&[Highlight]>,
    ligatures: bool,
) -> LayoutJob {
    let line_start = doc.buffer.line_start(row.line);
    let line_text = doc.buffer.line_text(row.line);
    let chars: Vec<char> = line_text.chars().collect();
    let (seg_a, seg_b) = (row.start - line_start, row.end - line_start);
    // egui joins a font's ligatures within a section: one ends where they mustn't join.
    let breaks = crate::ui::ligatures::breaks(&chars, ligatures);
    // The next piece starts a section of its own (a ligature mustn't join across).
    let mut apart = false;

    // Visual column of the row start (tab stops are relative to the line start).
    let mut columns = Columns::at(visual_width(chars[..seg_a].iter().copied()));
    let width = columns.col + visual_width(chars[seg_a..seg_b].iter().copied());
    view.max_cols_seen = view.max_cols_seen.max(width);

    // (end char index within line, color, look) runs.
    let mut runs: Vec<(usize, Color32, Look)> = Vec::new();
    let spans = match &doc.ts {
        Some(ts) => ts.lines.get(&row.line).map(Vec::as_slice),
        None => doc.highlighter.spans(&doc.buffer, row.line),
    };
    match spans {
        Some(spans) => {
            let mut end = 0;
            for s in spans {
                end += s.len;
                runs.push((end, theme::c32(s.color), Look { italic: s.italic, strike: false }));
            }
        }
        None => runs.push((chars.len(), theme::colors().editor_fg, Look::default())),
    }
    if let Some(highlights) = highlights.filter(|h| h.iter().any(|x| x.foreground.is_some() || x.italic || x.strike)) {
        runs = overlay_runs(&runs, highlights, chars.len());
    }

    let mut job = LayoutJob { left_to_right: true, ..Default::default() };
    let hint_format =
        TextFormat { font_id: m.font_id.clone(), color: theme::colors().text_dim, italics: true, ..Default::default() };
    let hints: Vec<(usize, String)> = m
        .inlays
        .as_ref()
        .and_then(|i| i.get(&row.line))
        .map(|h| h.iter().filter(|(c, _)| (seg_a..=seg_b).contains(c)).cloned().collect())
        .unwrap_or_default();
    if !hints.is_empty() {
        // Runs also end at hints, so hints land between pieces.
        let mut split = Vec::with_capacity(runs.len() + hints.len());
        let mut from = 0;
        for &(end, color, look) in &runs {
            for (col, _) in hints.iter().filter(|(c, _)| *c > from && *c < end) {
                split.push((*col, color, look));
            }
            split.push((end, color, look));
            from = end;
        }
        split.dedup_by_key(|r| r.0);
        runs = split;
    }
    let hidden = m.hidden.as_ref().and_then(|h| h.get(&row.line));
    let mut hint_at = 0;
    let mut idx = seg_a;
    for (end, color, look) in runs {
        if end <= idx {
            continue;
        }
        let stop = end.min(seg_b);
        if stop <= idx {
            break;
        }
        while let Some((_, text)) = hints.get(hint_at).filter(|(c, _)| *c <= idx) {
            job.append(text, 0.0, hint_format.clone());
            hint_at += 1;
        }
        let format = |color: Color32| TextFormat {
            font_id: m.font_id.clone(),
            color,
            italics: look.italic,
            strikethrough: if look.strike { egui::Stroke::new(1.0, color) } else { egui::Stroke::NONE },
            ..Default::default()
        };
        // Pieces of one color, cut where a ligature mustn't join.
        let mut piece = String::with_capacity(stop - idx);
        for (i, &c) in (idx..stop).zip(&chars[idx..stop]) {
            let w = columns.add(c);
            if breaks.binary_search(&i).is_ok() {
                if !piece.is_empty() {
                    append_piece(&mut job, &piece, format(color), apart);
                    piece.clear();
                }
                apart = true;
            }
            if c == '\t' {
                piece.extend(std::iter::repeat_n(' ', w));
            } else if hidden.is_some_and(|h| h.contains(&i)) {
                piece.push('?');
            } else {
                piece.push(c);
            }
        }
        append_piece(&mut job, &piece, format(color), apart);
        apart = false;
        idx = stop;
        if idx >= seg_b {
            break;
        }
    }
    // Hints after the last character.
    for (_, text) in &hints[hint_at.min(hints.len())..] {
        job.append(text, 0.0, hint_format.clone());
    }
    job.wrap.max_width = f32::INFINITY;
    job
}

/// The first row the minimap shows (fractional): 0 while the whole file fits, else moving
/// through the file as the view scrolls, as VS Code's does.
fn minimap_first(total_rows: usize, track_h: f32, scroll_y: f32, row_h: f32) -> f32 {
    let shown = track_h / MINI_ROW;
    let total = total_rows as f32;
    if total <= shown {
        return 0.0;
    }
    let max_scroll = (total * row_h - row_h).max(1.0);
    (scroll_y / max_scroll).clamp(0.0, 1.0) * (total - shown)
}

/// The file drawn small beside the text: each run of characters a bar in the text's colour,
/// the part in view under a lighter band.
fn paint_minimap(
    ui: &mut egui::Ui,
    doc: &mut Document,
    view: &ViewState,
    layout: &Layout,
    m: &Metrics,
    rect: Rect,
    text_rect: Rect,
) {
    let pal = theme::colors();
    let track = Rect::from_min_max(Pos2::new(text_rect.right(), rect.top()), rect.max);
    let painter = ui.painter_at(track);
    painter.line_segment([track.left_top(), track.left_bottom()], Stroke::new(1.0, pal.border.gamma_multiply(0.6)));
    let view_h = text_rect.height();
    let first = minimap_first(layout.total_rows, track.height(), view.scroll.y, m.row_h);
    let start = first.floor() as usize;
    let shift = (first - start as f32) * MINI_ROW;
    let rows = (track.height() / MINI_ROW).ceil() as usize + 1;
    let max_cols = ((track.width() - 8.0) / MINI_COL) as usize;
    // Colored as the text is: tree-sitter's spans for these lines, else the grammar's.
    let last_row = (start + rows).min(layout.total_rows.max(1) - 1);
    let (first_line, last_line) =
        (layout.row(doc, view, start.min(last_row)).line, layout.row(doc, view, last_row).line);
    if let Some(ts) = &mut doc.ts {
        ts.prepare_minimap(&doc.buffer, first_line, last_line);
    }
    let mut cached: Option<(usize, Vec<char>, usize, Vec<Color32>)> = None;
    for k in 0..rows {
        let r = start + k;
        if r >= layout.total_rows {
            break;
        }
        let row = layout.row(doc, view, r);
        if cached.as_ref().is_none_or(|c| c.0 != row.line) {
            let chars: Vec<char> = doc.buffer.line_text(row.line).chars().collect();
            let spans = match &doc.ts {
                Some(ts) => ts.minimap_lines.get(&row.line).map(Vec::as_slice),
                None => doc.highlighter.spans(&doc.buffer, row.line),
            };
            let mut colors = Vec::with_capacity(chars.len());
            for span in spans.into_iter().flatten() {
                colors.extend(std::iter::repeat_n(theme::c32(span.color), span.len));
            }
            cached = Some((row.line, chars, doc.buffer.line_start(row.line), colors));
        }
        let Some((_, chars, line_start, colors)) = cached.as_ref() else { continue };
        // Faint, as VS Code's: the shape of the code, its colors a hint.
        let ink = |i: usize| colors.get(i).copied().unwrap_or(pal.text).gamma_multiply(0.6);
        let y = track.top() + k as f32 * MINI_ROW - shift;
        let (a, b) = (row.start - line_start, (row.end - line_start).min(chars.len()));
        let mut col = 0usize;
        // A run of one color: (first column, color).
        let mut run: Option<(usize, Color32)> = None;
        let flush = |from: usize, to: usize, color: Color32| {
            let from = from.min(max_cols);
            let to = to.min(max_cols);
            if to > from {
                let x = track.left() + 5.0 + from as f32 * MINI_COL;
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(x, y), Vec2::new((to - from) as f32 * MINI_COL, MINI_ROW * 0.7)),
                    0.0,
                    color,
                );
            }
        };
        for (i, &c) in chars.iter().enumerate().take(b).skip(a) {
            let w = if c == '\t' { 4 - col % 4 } else { 1 };
            if c.is_whitespace() {
                if let Some((from, color)) = run.take() {
                    flush(from, col, color);
                }
            } else {
                let color = ink(i);
                match run {
                    Some((_, now)) if now == color => {}
                    Some((from, now)) => {
                        flush(from, col, now);
                        run = Some((col, color));
                    }
                    None => run = Some((col, color)),
                }
            }
            col += w;
            if col >= max_cols {
                break;
            }
        }
        if let Some((from, color)) = run {
            flush(from, col, color);
        }
    }
    // The part in view.
    let top = track.top() + (view.scroll.y / m.row_h - first) * MINI_ROW;
    let band = Rect::from_min_size(
        Pos2::new(track.left() + 1.0, top),
        Vec2::new(track.width() - 1.0, view_h / m.row_h * MINI_ROW),
    );
    let hovered = ui.rect_contains_pointer(track);
    painter.rect_filled(band, 0.0, pal.text.gamma_multiply(if hovered { 0.16 } else { 0.09 }));
}

fn paint_scrollbars(ui: &mut egui::Ui, view: &ViewState, rect: Rect, text_rect: Rect, content_h: f32, max_x: f32) {
    use crate::ui::theme::Scrollbars;
    let painter = ui.painter_at(rect);
    let thumb = Color32::from_rgba_unmultiplied(0x79, 0x79, 0x79, 0x66);
    // How much of the track the thumb fills across, by the Scroll bars setting.
    let inset = match theme::chrome().scrollbars {
        Scrollbars::Hidden => return,
        Scrollbars::Thin => 4.0,
        Scrollbars::Wide => 1.0,
        Scrollbars::Default => 2.0,
    };
    let view_h = text_rect.height();
    if content_h > view_h {
        let track = Rect::from_min_max(Pos2::new(text_rect.right(), rect.top()), rect.max);
        let h = (view_h / content_h * track.height()).max(20.0);
        let t = view.scroll.y / (content_h - view_h).max(1.0);
        let top = track.top() + t.clamp(0.0, 1.0) * (track.height() - h);
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(track.left() + inset, top), Vec2::new(SCROLLBAR - 2.0 * inset, h)),
            3.0,
            thumb,
        );
    }
    if max_x > 0.0 {
        let view_w = text_rect.width();
        let content_w = view_w + max_x;
        let w = (view_w / content_w * view_w).max(20.0);
        let left = text_rect.left() + (view.scroll.x / max_x).clamp(0.0, 1.0) * (view_w - w);
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(left, rect.bottom() - SCROLLBAR + inset + 1.0),
                Vec2::new(w, SCROLLBAR - 2.0 * inset - 2.0),
            ),
            3.0,
            thumb,
        );
    }
}

/// Where the selection is, for a platform text bar (see `coiman_core::selection`): next to the
/// cursor, when there is one. On Android the bar also looks for a `TextEdit`'s selection under
/// the editor's id, so it's stored there too.
#[allow(clippy::too_many_arguments)]
fn publish_selection(
    ui: &egui::Ui,
    id: egui::Id,
    doc: &Document,
    text_rect: Rect,
    y: f32,
    x: f32,
    row_h: f32,
    char_w: f32,
) {
    let selection = doc.buffer.primary();
    let selected = selection.anchor != selection.head;
    let (left, top) = (text_rect.left() + x, text_rect.top() + y);
    coiman_core::selection::set(selected.then_some([left, top, left + char_w * 6.0, top + row_h]));
    if cfg!(target_os = "android") {
        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(selection.anchor),
            egui::text::CCursor::new(selection.head),
        )));
        state.store(ui.ctx(), id);
    }
}

#[cfg(test)]
mod spacing_tests {
    use super::*;

    /// Each letter starts its own cell, however wide cells are made and whatever font it's from,
    /// so the cursor and the selection, which go by cells, stay on the text.
    #[test]
    fn letters_keep_to_their_cells_when_spaced() {
        let ctx = egui::Context::default();
        let font = FontId::monospace(14.0);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.fonts_mut(|f| {
                for gap in [0.0, 2.5] {
                    let char_w = f.glyph_width(&font, '0') + gap;
                    for text in ["let x = 1;", "😀😀 = abc", "a😀b😀c", "a👍🏽b", "1#2", "→x→y", "a🇵🇹b🇶🇦c", "🇧🇷 = x"]
                    {
                        let mut job = LayoutJob::default();
                        // In two colors, as code is: the second starts mid-word.
                        let half = text.char_indices().nth(1).unwrap().0;
                        job.append(&text[..half], 0.0, TextFormat::simple(font.clone(), Color32::WHITE));
                        job.append(&text[half..], 0.0, TextFormat::simple(font.clone(), Color32::RED));
                        let job = fit_to_cells(job, char_w, gap, f);
                        let galley = f.layout_job(job);
                        let latin = |c: char| c.is_ascii_alphanumeric();
                        let drawn: Vec<_> =
                            galley.rows[0].glyphs.iter().filter(|g| latin(g.chr)).map(|g| (g.chr, g.pos.x)).collect();
                        let mut columns = Columns::default();
                        let mut meant = Vec::new();
                        for c in text.chars() {
                            if latin(c) {
                                meant.push((c, columns.col as f32 * char_w));
                            }
                            columns.add(c);
                        }
                        assert_eq!(drawn.len(), meant.len(), "{text}");
                        for ((c, at), (_, cell)) in drawn.into_iter().zip(meant) {
                            assert!((at - cell).abs() < 1.0, "{text:?} gap {gap}: {c} at {at}, its cell at {cell}");
                        }
                    }
                }
            });
        });
        out.textures_delta.clear();
    }

    /// egui with its own fonts and that of emojis and flags.
    fn with_pictures() -> egui::Context {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("pictures".to_owned(), crate::app::picture_font());
        for names in fonts.families.values_mut() {
            names.insert(1, "pictures".to_owned());
        }
        ctx.set_fonts(fonts);
        ctx
    }

    /// An emoji of several characters is one picture in two cells, and signs that code and
    /// Coiman's own buttons have stay signs.
    #[test]
    fn an_emoji_is_one_picture() {
        let ctx = with_pictures();
        let font = FontId::monospace(14.0);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.fonts_mut(|f| {
                for gap in [0.0, 2.5] {
                    let char_w = f.glyph_width(&font, '0') + gap;
                    for text in [
                        "😀",
                        "👍🏽",
                        "👩\u{200D}🚀",
                        "👩🏽\u{200D}🚀",
                        "❤\u{FE0F}",
                        "❤\u{FE0F}\u{200D}🔥",
                        "1\u{FE0F}\u{20E3}",
                        "🇵🇹",
                        "👩🏻\u{200D}❤\u{FE0F}\u{200D}👨🏿",
                        "😮\u{200D}💨",
                        "🏳\u{FE0F}\u{200D}🌈",
                        "©\u{FE0F}",
                        "⚡",
                    ] {
                        let job = format!("a{text}{text}b");
                        let job = LayoutJob::simple_singleline(job, font.clone(), Color32::WHITE);
                        let job = fit_to_cells(job, char_w, gap, f);
                        let galley = f.layout_job(job);
                        let drawn: Vec<_> = galley.rows[0].glyphs.iter().filter(|g| !g.uv_rect.is_nothing()).collect();
                        assert_eq!(drawn.len(), 4, "{text} twice between two letters");
                        for (glyph, cell) in drawn.iter().zip([0.0, 1.0, 3.0, 5.0]) {
                            assert!(
                                (glyph.pos.x - cell * char_w).abs() < 1.0,
                                "{text}: {} at {}",
                                glyph.chr,
                                glyph.pos.x
                            );
                        }
                        assert!(drawn[1].uv_rect.size.x <= 2.0 * char_w + 1.0, "{text} is too wide");
                        assert!(drawn[1].is_color, "{text} has no colors");
                    }
                }
                for sign in ["▶", "⚠", "❤", "✔", "ℹ", "↩", "⏭", "©"] {
                    let galley = f.layout_no_wrap(sign.to_owned(), FontId::proportional(14.0), Color32::WHITE);
                    let glyph = &galley.rows[0].glyphs[0];
                    assert!(!glyph.uv_rect.is_nothing() && !glyph.is_color, "{sign}");
                }
            });
        });
        out.textures_delta.clear();
    }

    /// The two letters of a flag are one picture, in the cells of both.
    #[test]
    fn a_flag_is_one_picture() {
        let ctx = with_pictures();
        let font = FontId::monospace(14.0);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.fonts_mut(|f| {
                let char_w = f.glyph_width(&font, '0');
                let job = LayoutJob::simple_singleline("a🇵🇹🇶🇦b".to_owned(), font.clone(), Color32::WHITE);
                let job = fit_to_cells(job, char_w, 0.0, f);
                let galley = f.layout_job(job);
                let drawn: Vec<_> = galley.rows[0].glyphs.iter().filter(|g| !g.uv_rect.is_nothing()).collect();
                assert_eq!(drawn.len(), 4, "two letters and two flags");
                for (glyph, cell) in drawn.iter().zip([0.0, 1.0, 3.0, 5.0]) {
                    assert!((glyph.pos.x - cell * char_w).abs() < 1.0, "{} at {}", glyph.chr, glyph.pos.x);
                }
                assert!(drawn[1].uv_rect.size.x <= 2.0 * char_w + 1.0);
                // Ohio's, as text outside code has it: a black flag, then hidden letters that say which.
                let ohio = "\u{1F3F4}\u{E0075}\u{E0073}\u{E006F}\u{E0068}\u{E007F}".to_owned();
                let galley = f.layout_no_wrap(ohio, FontId::proportional(14.0), Color32::WHITE);
                let drawn = galley.rows[0].glyphs.iter().filter(|g| !g.uv_rect.is_nothing()).count();
                assert_eq!(drawn, 1);
                let black = f.layout_no_wrap("\u{1F3F4}".to_owned(), FontId::proportional(14.0), Color32::WHITE);
                assert!((galley.size().x - black.size().x).abs() > 1.0, "not the plain black flag");
            });
        });
        out.textures_delta.clear();
    }

    /// A row with right-to-left text is put in order by our epaint patch, which must keep the room.
    #[test]
    fn rows_with_hebrew_are_spaced_too() {
        let ctx = egui::Context::default();
        let font = FontId::monospace(14.0);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.fonts_mut(|f| {
                let char_w = f.glyph_width(&font, '0') + 3.0;
                let job = LayoutJob::simple_singleline("abc שלום".to_owned(), font.clone(), Color32::WHITE);
                let job = fit_to_cells(job, char_w, 3.0, f);
                let galley = f.layout_job(job);
                let x = |i: usize| galley.rows[0].glyphs[i].pos.x;
                assert!((x(2) - x(0) - 2.0 * char_w).abs() < 1.0, "{} {} for {char_w}", x(0), x(2));
            });
        });
        out.textures_delta.clear();
    }

    #[test]
    fn spacing_stays_in_bounds() {
        let settings =
            coiman_core::settings::EditorSettings { letter_spacing: -4.0, line_spacing: 0.2, ..Default::default() };
        assert_eq!(Spacing::from_settings(&settings), Spacing::default());
        assert_eq!(Spacing::from_settings(&Default::default()), Spacing::default());
    }
}

#[cfg(test)]
mod caret_tests {
    use super::{Caret, CaretShape};
    use coiman_core::settings::EditorSettings;

    /// The cursor's settings: a still line by default, shapes by name, width kept in range.
    #[test]
    fn caret_reads_the_settings() {
        assert_eq!(Caret::from_settings(&EditorSettings::default()), Caret::default());
        let s = EditorSettings {
            cursor_style: "underline".to_owned(),
            cursor_blink: true,
            cursor_width: 40.0,
            ..EditorSettings::default()
        };
        assert_eq!(Caret::from_settings(&s), Caret { shape: CaretShape::Underline, width: 6.0, blink: true });
        let s = EditorSettings { cursor_style: "block".to_owned(), cursor_width: 0.0, ..s };
        let c = Caret::from_settings(&s);
        assert_eq!((c.shape, c.width), (CaretShape::Block, 1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, ViewState, WordShift, move_by_rows, shifted, sticky_chain, unshift, wrap_segments};
    use crate::buffer::Selection;
    use crate::document::Document;

    /// Up and Down go row by row through a wrapped line, keeping the column, and step over a
    /// fold instead of into it.
    #[test]
    fn arrows_move_by_rows_when_lines_wrap_or_fold() {
        let mut doc = Document::untitled_with(
            1,
            "aaaa bbbb cccc dddd
xy
folded
last line
",
        );
        let mut view = ViewState::default();
        // Wrapped at 10 columns: "aaaa bbbb " and "cccc dddd" are two rows of line 0.
        Layout::new(&doc, &mut view, Some(10), &[]);
        doc.buffer.set_single(Selection::cursor(2));
        assert!(move_by_rows(&mut doc.buffer, view.rows.as_ref(), 1, false));
        assert_eq!(doc.buffer.primary().head, 12, "same column on the line's second row");
        assert!(move_by_rows(&mut doc.buffer, view.rows.as_ref(), 1, false));
        assert_eq!(doc.buffer.primary().head, doc.buffer.line_start(1) + 2, "column 2 of \"xy\" is its end");
        assert!(move_by_rows(&mut doc.buffer, view.rows.as_ref(), -1, false));
        assert_eq!(doc.buffer.primary().head, 12, "back, with the goal kept");
        // Line 2 folded away: Down from line 1 lands on line 3.
        Layout::new(&doc, &mut view, None, &[(2, 2)]);
        doc.buffer.set_single(Selection::cursor(doc.buffer.line_start(1) + 1));
        assert!(move_by_rows(&mut doc.buffer, view.rows.as_ref(), 1, false));
        assert_eq!(doc.buffer.char_to_line(doc.buffer.primary().head), 3);
        // Nothing wraps or folds: lines are rows, and the caller moves by lines.
        Layout::new(&doc, &mut view, None, &[]);
        assert!(!move_by_rows(&mut doc.buffer, view.rows.as_ref(), 1, false));
    }

    #[test]
    fn words_drawn_narrower_close_up_the_row() {
        // Cells 10..50 drawn in 25 points, then cells 60..80 drawn in 30.
        let shifts = [
            WordShift { cells: (10.0, 50.0), drawn: (10.0, 35.0) },
            WordShift { cells: (60.0, 80.0), drawn: (45.0, 75.0) },
        ];
        for (cell, drawn) in
            [(5.0, 5.0), (10.0, 10.0), (30.0, 22.5), (50.0, 35.0), (55.0, 40.0), (70.0, 60.0), (90.0, 85.0)]
        {
            assert_eq!(shifted(&shifts, cell), drawn, "cell {cell}");
            assert_eq!(unshift(&shifts, drawn), cell, "drawn {drawn}");
        }
    }

    #[test]
    fn sticky_headers_run_outermost_first() {
        use coiman_core::editor::structure::{Symbol, SymbolKind};
        let symbol = |name: &str, kind, start, end| Symbol {
            name: name.to_owned(),
            kind,
            depth: 0,
            line: start,
            start_line: start,
            end_line: end,
        };
        let symbols = vec![
            symbol("outer", SymbolKind::Function, 0, 100),
            symbol("middle", SymbolKind::Function, 10, 50),
            symbol("inner", SymbolKind::Function, 20, 30),
            symbol("past", SymbolKind::Function, 40, 60),
        ];
        let chain = sticky_chain(&symbols, 25);
        assert_eq!(chain.iter().map(|(line, _)| *line).collect::<Vec<_>>(), vec![0, 10, 20]);
        assert!(sticky_chain(&symbols, 0).is_empty(), "the top of a symbol isn't hidden");
    }

    #[test]
    fn wraps_at_last_space_or_mid_word() {
        assert_eq!(wrap_segments("aaaa bbbb cccc", 10), vec![0, 10]);
        assert_eq!(wrap_segments("abcdefghijkl", 5), vec![0, 5, 10]);
        assert_eq!(wrap_segments("short", 10), vec![0]);
        assert_eq!(wrap_segments("", 10), vec![0]);
        // Further rows start under the line's indentation, so less fits in them.
        assert_eq!(wrap_segments("    aaaa bbbb cccc", 10), vec![0, 9, 14]);
        assert_eq!(wrap_segments("        abcdefgh", 10), vec![0, 8, 14], "never more than two fifths");
    }

    /// A wrapped line's rows start under its indentation, and the cursor keeps its place on screen.
    #[test]
    fn wrapped_rows_keep_the_indentation() {
        let mut doc = Document::untitled_with(1, "    aaaa bbbb cccc\n");
        let mut view = ViewState::default();
        Layout::new(&doc, &mut view, Some(10), &[]);
        doc.buffer.set_single(Selection::cursor(6));
        for (by, at) in [(1, 11), (1, 16), (-1, 11), (-1, 6)] {
            assert!(move_by_rows(&mut doc.buffer, view.rows.as_ref(), by, false));
            assert_eq!(doc.buffer.primary().head, at);
        }
        // From the first row's indentation down: the start of the text.
        doc.buffer.set_single(Selection::cursor(1));
        assert!(move_by_rows(&mut doc.buffer, view.rows.as_ref(), 1, false));
        assert_eq!(doc.buffer.primary().head, 9);
    }
}
