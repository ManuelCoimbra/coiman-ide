//! What an editor does often or needs Rust's libraries for: the text with its undo, syntax trees and search. All of it is
//! Coiman's own code. The program around it is in CM and calls the functions here.
//!
//! Rules for all functions:
//! - One thread calls them. Only `wake` is called from another one.
//! - A document is a number. One that does not exist does nothing, so a mistake in CM cannot reach wrong memory.
//! - Lines start at 0, and places in a line are bytes, as texts in CM have them.
//! - What a function gives as a pointer stays as it is until the next call for the same engine.
//! - The engine is one from `engine_new` that is not freed yet, or null. Texts end with a zero, and `out` has room for what is written.
//! - A panic in here does not reach CM. `engine_error` then tells about it.

#![allow(clippy::missing_safety_doc, reason = "what each pointer has to be is the same everywhere, and is said above")]

mod rows;

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};

use coiman_core::appearance::theme::{self, Color};
use coiman_core::editor::buffer::{Buffer, Selection};
use coiman_core::editor::document::Document;
use coiman_core::editor::find::{FindOptions, find_all};
use coiman_core::editor::structure::{self, FoldRange};
use coiman_core::language::highlight::Span as Colored;
use coiman_core::language::syntax::SyntaxWorker;
use ropey::Rope;
use rows::Rows;

/// More matches than anybody looks at.
const MATCHES: usize = 20_000;

/// Of how many lines the colors are kept.
const COLORED: usize = 2_000;

pub struct Engine {
    open: Vec<Option<Open>>,
    worker: SyntaxWorker,
    folds: FoldWorker,
    error: CString,
    text: CString,
    spans: Vec<Span>,
    marks: Vec<Mark>,
    rows: Vec<Line>,
}

struct Open {
    doc: Document,
    query: FindOptions,
    /// The matches, and the version of the text that they are from.
    matches: Vec<(usize, usize)>,
    matches_of: Option<u64>,
    rows: Rows,
    /// The other thread is finding out what can be folded.
    asked: bool,
    /// The colors of lines, and of which text and tree they are.
    colors: HashMap<usize, Vec<Colored>>,
    colors_of: (u64, Option<u64>),
}

/// Finds what can be folded in a thread, as it goes through the whole text.
struct FoldWorker {
    ask: Sender<FoldAsk>,
    done: Receiver<(usize, Rope, Vec<FoldRange>)>,
}

type Find = Box<dyn FnOnce(&Rope) -> Vec<FoldRange> + Send>;

struct FoldAsk {
    id: usize,
    rope: Rope,
    find: Find,
}

impl FoldWorker {
    fn spawn(wake: impl Fn() + Send + 'static) -> Self {
        let (ask, asks) = channel::<FoldAsk>();
        let (tell, done) = channel();
        std::thread::spawn(move || {
            for a in asks {
                // What goes wrong in there only leaves nothing to fold.
                let found = catch_unwind(AssertUnwindSafe(|| (a.find)(&a.rope))).unwrap_or_default();
                if tell.send((a.id, a.rope, found)).is_err() {
                    break;
                }
                wake();
            }
        });
        Self { ask, done }
    }
}

/// A row that the window shows: a line, or a piece of one that is wrapped. `start` is the byte in the line that it starts at,
/// and `hang` the columns that are empty before it. `first` and `last` say whether it starts and ends its line.
/// `fold` is 0 if nothing can be folded at the line, 1 if something can, and 2 if it is.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub line: i32,
    pub start: i32,
    pub hang: i32,
    pub fold: i32,
    pub first: bool,
    pub last: bool,
}

/// A part of a row with a color. `row` counts from the first one that is shown.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub row: i32,
    pub start: i32,
    pub end: i32,
    pub color: u32,
}

/// A part of a row that is selected (0), a cursor (1) or a match (2). `more` says that the end of the line is selected too.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub row: i32,
    pub start: i32,
    pub end: i32,
    pub kind: i32,
    pub more: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub lines: i64,
    pub version: i64,
    /// Where the main cursor is.
    pub line: i64,
    pub byte: i64,
    pub column: i64,
    /// Where what the main cursor selects starts. It is the cursor itself if nothing is selected.
    pub anchor_line: i64,
    pub anchor_byte: i64,
    pub cursors: i64,
    pub selected: i64,
    pub matches: i64,
    /// How many rows there are, in which the main cursor is, and how many lines are folded away.
    pub rows: i64,
    pub row: i64,
    pub folded: i64,
    pub changed: bool,
    /// Whether it has a syntax tree, and whether that is the one of the text as it is now.
    pub colored: bool,
    pub current: bool,
}

#[repr(C)]
pub struct Shown {
    /// The rows, with `\n` between them and a zero at the end.
    pub text: *const c_char,
    pub rows: *const Line,
    pub row_count: i64,
    pub spans: *const Span,
    pub span_count: i64,
    pub marks: *const Mark,
    pub mark_count: i64,
}

/// What `engine_do` does. The numbers are the same in `src/engine.cm`.
mod command {
    pub const LEFT: i32 = 0;
    pub const RIGHT: i32 = 1;
    pub const WORD_LEFT: i32 = 2;
    pub const WORD_RIGHT: i32 = 3;
    /// By `amount` rows, up if it is below 0.
    pub const LINES: i32 = 4;
    pub const HOME: i32 = 5;
    pub const END: i32 = 6;
    pub const START: i32 = 7;
    pub const FINISH: i32 = 8;
    pub const BACK: i32 = 9;
    pub const BACK_WORD: i32 = 10;
    pub const DELETE: i32 = 11;
    pub const DELETE_WORD: i32 = 12;
    pub const NEW_LINE: i32 = 13;
    pub const TAB: i32 = 14;
    pub const UNDO: i32 = 15;
    pub const REDO: i32 = 16;
    pub const SELECT_ALL: i32 = 17;
    pub const ONE_CURSOR: i32 = 18;
    pub const NEXT_SAME: i32 = 19;
    pub const CURSOR_ABOVE: i32 = 20;
    pub const CURSOR_BELOW: i32 = 21;
}

/// The next number is for `Document::uid`, which the thread for syntax trees tells documents apart by.
fn uid(id: usize) -> u64 {
    id as u64 + 1
}

fn number(c: Color) -> u32 {
    u32::from_le_bytes([c.r, c.g, c.b, c.a])
}

/// A text for C. A zero in it would end it too early.
fn c_text(text: String) -> CString {
    CString::new(text.replace('\0', "\u{1}")).unwrap_or_default()
}

/// # Safety
/// `text` is null or ends with a zero.
unsafe fn given<'a>(text: *const c_char) -> std::borrow::Cow<'a, str> {
    if text.is_null() { "".into() } else { unsafe { CStr::from_ptr(text) }.to_string_lossy() }
}

/// Does `work`, and keeps a panic from going further.
///
/// # Safety
/// `engine` is null or comes from `engine_new`, and nothing else uses it now.
unsafe fn with<T>(engine: *mut Engine, other: T, work: impl FnOnce(&mut Engine) -> T) -> T {
    let Some(engine) = (unsafe { engine.as_mut() }) else { return other };
    match catch_unwind(AssertUnwindSafe(|| work(engine))) {
        Ok(out) => out,
        Err(why) => {
            let why =
                why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|s| (*s).to_owned()));
            engine.error = c_text(format!("the engine failed: {}", why.unwrap_or_default()));
            other
        }
    }
}

impl Engine {
    fn get(&mut self, id: i64) -> Option<&mut Open> {
        self.open.get_mut(usize::try_from(id).ok()?)?.as_mut()
    }

    /// Lets the other threads look at what changed, and shows where the cursors are if that was folded.
    fn sync(&mut self, id: i64) {
        let Ok(at) = usize::try_from(id) else { return };
        let Some(Some(o)) = self.open.get_mut(at) else { return };
        o.rows.update(&o.doc.buffer);
        o.rows.open_at_cursors(&o.doc.buffer);
        if let Some(ts) = &mut o.doc.ts {
            ts.sync(uid(at), &mut o.doc.buffer, &self.worker);
        }
        self.ask_folds(at);
    }

    /// Asks what can be folded, if that is not known and a tree of the text as it is now is there.
    fn ask_folds(&mut self, at: usize) {
        let Some(Some(o)) = self.open.get_mut(at) else { return };
        if o.asked || o.rows.known || o.doc.large {
            return;
        }
        let b = &o.doc.buffer;
        let find: Find = match &o.doc.ts {
            Some(ts) => {
                if ts.tree_version() != Some(b.version()) {
                    return;
                }
                let Some(tree) = ts.current_tree(b) else { return };
                let lang = ts.lang;
                Box::new(move |_| structure::folds_from_tree(&tree, lang))
            }
            None => Box::new(structure::indent_folds),
        };
        o.asked = self.folds.ask.send(FoldAsk { id: at, rope: b.rope().clone(), find }).is_ok();
    }
}

impl Open {
    /// The place of a byte in a line, or the nearest one.
    fn place(&self, line: i64, byte: i64) -> usize {
        let b = &self.doc.buffer;
        let line = usize::try_from(line).unwrap_or(0).min(b.len_lines() - 1);
        let (start, end) = (b.line_start(line), b.line_end(line));
        let first = b.rope().char_to_byte(start);
        let byte = first + usize::try_from(byte).unwrap_or(0);
        if byte >= b.rope().char_to_byte(end) { end } else { b.rope().byte_to_char(byte) }
    }

    /// Finds the colors of the lines in `all`, which are in order, as far as they are not known.
    fn color(&mut self, all: &[Line]) {
        let (Some(ts), b) = (&mut self.doc.ts, &self.doc.buffer) else { return };
        let of = (b.version(), ts.tree_version());
        if self.colors_of != of || self.colors.len() > COLORED {
            self.colors.clear();
            self.colors_of = of;
        }
        let missing = all.iter().map(|r| r.line as usize).filter(|line| !self.colors.contains_key(line));
        let missing: Vec<usize> = missing.collect();
        for run in missing.chunk_by(|a, b| b - a <= 1) {
            ts.prepare(b, run[0], run[run.len() - 1], false);
            self.colors.extend(ts.lines.iter().map(|(line, colors)| (*line, colors.clone())));
        }
    }

    fn find(&mut self) -> Result<(), String> {
        let version = self.doc.buffer.version();
        if self.matches_of != Some(version) {
            self.matches.clear();
            if !self.query.query.is_empty() {
                self.matches = find_all(&self.doc.buffer.text(), &self.query, MATCHES)?;
            }
            self.matches_of = Some(version);
        }
        Ok(())
    }
}

/// The byte in its line of a place in the text.
fn byte_in_line(b: &Buffer, line: usize, pos: usize) -> usize {
    b.rope().char_to_byte(pos) - b.rope().char_to_byte(b.line_start(line))
}

/// `wake` is called from another thread when there is something for `engine_poll`.
#[unsafe(no_mangle)]
pub extern "C" fn engine_new(wake: Option<extern "C" fn()>) -> *mut Engine {
    let wake = move || {
        if let Some(wake) = wake {
            wake();
        }
    };
    Box::into_raw(Box::new(Engine {
        open: Vec::new(),
        worker: SyntaxWorker::spawn(wake),
        folds: FoldWorker::spawn(wake),
        error: CString::default(),
        text: CString::default(),
        spans: Vec::new(),
        marks: Vec::new(),
        rows: Vec::new(),
    }))
}

/// # Safety
/// For this and all below: `engine` comes from `engine_new` and was not freed, texts end with a zero, and what is filled in
/// is there.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_free(engine: *mut Engine) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}

/// What went wrong last, and forgets it. Empty if nothing did.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_error(engine: *mut Engine) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            e.text = std::mem::take(&mut e.error);
            e.text.as_ptr()
        })
    }
}

/// The colors of Coiman's theme: the background, text, side, line, weak text, number of a line, line with the cursor, selection,
/// match and accent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_colors(out: *mut u32) {
    let p = theme::current().palette;
    let all = [
        p.editor_bg,
        p.editor_fg,
        p.sidebar_bg,
        p.border,
        p.text_dim,
        p.line_number,
        p.current_line,
        p.selection,
        p.bracket_match,
        p.accent,
    ];
    for (i, c) in all.into_iter().enumerate() {
        unsafe { out.add(i).write(number(c)) };
    }
}

/// Opens a file, or an empty text if `path` is empty. Gives the number of the document, or -1.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_open(engine: *mut Engine, path: *const c_char) -> i64 {
    unsafe {
        with(engine, -1, |e| {
            let path = given(path);
            let doc = if path.is_empty() { Ok(Document::untitled(1)) } else { Document::open(Path::new(&*path)) };
            let mut doc = match doc {
                Ok(doc) => doc,
                Err(why) => {
                    e.error = c_text(format!("cannot open `{path}`: {why}"));
                    return -1;
                }
            };
            let id = e.open.len();
            doc.uid = uid(id);
            e.open.push(Some(Open {
                rows: Rows::new(&doc.buffer),
                doc,
                query: FindOptions::default(),
                matches: Vec::new(),
                matches_of: None,
                asked: false,
                colors: HashMap::new(),
                colors_of: (0, None),
            }));
            e.sync(id as i64);
            id as i64
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_close(engine: *mut Engine, id: i64) {
    unsafe {
        with(engine, (), |e| {
            if e.get(id).is_some() {
                e.open[id as usize] = None;
                e.worker.close(uid(id as usize));
            }
        })
    }
}

/// Saves it, as `path` if that is not empty.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_save(engine: *mut Engine, id: i64, path: *const c_char) -> bool {
    unsafe {
        with(engine, false, |e| {
            let path = given(path);
            let Some(o) = e.get(id) else { return false };
            let done =
                if path.is_empty() { o.doc.save().map(|_| ()) } else { o.doc.save_as(Path::new(&*path).to_path_buf()) };
            e.sync(id);
            if let Err(why) = &done {
                e.error = c_text(format!("cannot save: {why}"));
            }
            done.is_ok()
        })
    }
}

/// Takes the syntax trees and what can be folded, as far as they are ready. Says whether there were any.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_poll(engine: *mut Engine) -> bool {
    unsafe {
        with(engine, false, |e| {
            let mut any = false;
            while let Some(parsed) = e.worker.try_recv() {
                if let Some(ts) =
                    e.open.get_mut(parsed.uid as usize - 1).and_then(Option::as_mut).and_then(|o| o.doc.ts.as_mut())
                {
                    let at = parsed.uid as usize - 1;
                    ts.accept(parsed);
                    e.ask_folds(at);
                    any = true;
                }
            }
            while let Ok((at, rope, found)) = e.folds.done.try_recv() {
                let Some(Some(o)) = e.open.get_mut(at) else { continue };
                o.rows.take_folds(&found, &rope);
                o.asked = false;
                e.ask_folds(at);
                any = true;
            }
            any
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_state(engine: *mut Engine, id: i64, out: *mut State) {
    unsafe {
        let state = with(engine, State::default(), |e| {
            let Some(o) = e.get(id) else { return State::default() };
            let b = &o.doc.buffer;
            let head = b.primary().head;
            let line = b.char_to_line(head);
            let anchor = b.primary().anchor;
            let anchor_line = b.char_to_line(anchor);
            let row = o.rows.row_of(b, head);
            let tree = o.doc.ts.as_ref().and_then(|ts| ts.tree_version());
            State {
                lines: b.len_lines() as i64,
                version: b.version() as i64,
                line: line as i64,
                byte: byte_in_line(b, line, head) as i64,
                column: b.visual_col(head) as i64,
                anchor_line: anchor_line as i64,
                anchor_byte: byte_in_line(b, anchor_line, anchor) as i64,
                cursors: b.selections().len() as i64,
                selected: b.selections().iter().map(|s| s.end() - s.start()).sum::<usize>() as i64,
                matches: o.matches.len() as i64,
                rows: o.rows.count() as i64,
                row: row as i64,
                folded: o.rows.unseen() as i64,
                changed: o.doc.is_dirty(),
                colored: o.doc.ts.is_some(),
                current: tree == Some(b.version()),
            }
        });
        out.write(state);
    }
}

/// What a person typed, at all cursors, with the pairs and indentation that Coiman adds.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_type(engine: *mut Engine, id: i64, text: *const c_char) {
    unsafe {
        with(engine, (), |e| {
            if let Some(o) = e.get(id) {
                o.doc.buffer.type_text(&given(text));
            }
            e.sync(id);
        })
    }
}

/// Text from elsewhere, as it is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_paste(engine: *mut Engine, id: i64, text: *const c_char) {
    unsafe {
        with(engine, (), |e| {
            if let Some(o) = e.get(id) {
                o.doc.buffer.insert(&given(text).replace("\r\n", "\n"));
            }
            e.sync(id);
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_do(engine: *mut Engine, id: i64, what: i32, extend: bool, amount: i64) {
    unsafe {
        with(engine, (), |e| {
            let Some(o) = e.get(id) else { return };
            let b = &mut o.doc.buffer;
            match what {
                command::LEFT => b.move_horizontal(false, false, extend),
                command::RIGHT => b.move_horizontal(true, false, extend),
                command::WORD_LEFT => b.move_horizontal(false, true, extend),
                command::WORD_RIGHT => b.move_horizontal(true, true, extend),
                command::LINES => o.rows.move_by(b, amount as isize, extend),
                command::HOME => b.move_home(extend),
                command::END => b.move_end(extend),
                command::START => b.move_doc_edge(false, extend),
                command::FINISH => b.move_doc_edge(true, extend),
                command::BACK => b.delete_backward(false),
                command::BACK_WORD => b.delete_backward(true),
                command::DELETE => b.delete_forward(false),
                command::DELETE_WORD => b.delete_forward(true),
                command::NEW_LINE => b.insert_newline(),
                command::TAB => b.insert_tab(),
                command::UNDO => drop(b.undo()),
                command::REDO => drop(b.redo()),
                command::SELECT_ALL => b.select_all(),
                command::ONE_CURSOR => b.collapse_to_primary(),
                command::NEXT_SAME => b.add_next_occurrence(),
                command::CURSOR_ABOVE => b.add_cursor_vertical(false),
                command::CURSOR_BELOW => b.add_cursor_vertical(true),
                _ => {}
            }
            e.sync(id);
        })
    }
}

/// A click in a line: puts the cursor there (0), selects up to there (1), adds a cursor (2), or selects the word (3) or the line (4).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_point(engine: *mut Engine, id: i64, line: i64, byte: i64, how: i32) {
    unsafe {
        with(engine, (), |e| {
            let Some(o) = e.get(id) else { return };
            let pos = o.place(line, byte);
            let b = &mut o.doc.buffer;
            match how {
                0 => b.set_single(Selection::cursor(pos)),
                1 => b.set_single(Selection::new(b.primary().anchor, pos)),
                2 => b.add_selection(Selection::cursor(pos)),
                3 => {
                    let (from, to) = b.word_at(pos).unwrap_or((pos, pos));
                    b.set_single(Selection::new(from, to));
                }
                _ => {
                    b.set_single(Selection::cursor(pos));
                    b.select_lines();
                }
            }
            e.sync(id);
        })
    }
}

/// Lets lines go on in the next row after `columns` columns, or not if it is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_wrap(engine: *mut Engine, id: i64, columns: i64) {
    unsafe {
        with(engine, (), |e| {
            if let Some(o) = e.get(id) {
                o.rows.wrap(usize::try_from(columns).ok().filter(|c| *c > 0));
            }
        })
    }
}

/// Folds or opens parts: one around the main cursor, all, or the one that starts in `line`. See `rows::fold`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_fold(engine: *mut Engine, id: i64, what: i32, line: i64) {
    unsafe {
        with(engine, (), |e| {
            if let Some(o) = e.get(id) {
                o.rows.fold(&mut o.doc.buffer, what, usize::try_from(line).unwrap_or(0));
            }
        })
    }
}

/// The row of a place.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_row(engine: *mut Engine, id: i64, line: i64, byte: i64) -> i64 {
    unsafe {
        with(engine, 0, |e| {
            let Some(o) = e.get(id) else { return 0 };
            let pos = o.place(line, byte);
            o.rows.row_of(&o.doc.buffer, pos) as i64
        })
    }
}

/// The selected texts, with a new line between them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_selected(engine: *mut Engine, id: i64) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let text = e.get(id).map(|o| o.doc.buffer.selected_texts().join("\n")).unwrap_or_default();
            e.text = c_text(text);
            e.text.as_ptr()
        })
    }
}

/// What to look for from now on. Gives how many there are, or -1 if `regex` is no regular expression.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_find(
    engine: *mut Engine,
    id: i64,
    text: *const c_char,
    match_case: bool,
    regex: bool,
) -> i64 {
    unsafe {
        with(engine, -1, |e| {
            let Some(o) = e.get(id) else { return 0 };
            let query = FindOptions { query: given(text).into_owned(), match_case, whole_word: false, regex };
            if o.query != query {
                (o.query, o.matches_of) = (query, None);
            }
            match o.find() {
                Ok(()) => o.matches.len() as i64,
                Err(why) => {
                    o.matches.clear();
                    e.error = c_text(why);
                    -1
                }
            }
        })
    }
}

/// Selects the next match, or the one before, and starts over at the end.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_next(engine: *mut Engine, id: i64, forward: bool) {
    unsafe {
        with(engine, (), |e| {
            let Some(o) = e.get(id) else { return };
            if o.find().is_err() || o.matches.is_empty() {
                return;
            }
            let now = o.doc.buffer.primary();
            let at = if forward {
                o.matches.iter().position(|m| m.0 >= now.end()).unwrap_or(0)
            } else {
                o.matches.iter().rposition(|m| m.1 <= now.start()).unwrap_or(o.matches.len() - 1)
            };
            let (from, to) = o.matches[at];
            o.doc.buffer.set_single(Selection::new(from, to));
            e.sync(id);
        })
    }
}

/// Only the text of `count` lines from `first` on, each at most `longest` bytes long, for a screen reader.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_lines(
    engine: *mut Engine,
    id: i64,
    first: i64,
    count: i64,
    longest: i64,
) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let mut text = String::new();
            if let Some(o) = e.get(id) {
                let b = &o.doc.buffer;
                let (first, last) = lines(b, first, count);
                let longest = usize::try_from(longest).unwrap_or(0);
                for line in first..=last {
                    if line > first {
                        text.push('\n');
                    }
                    push_part(b, b.line_start(line), b.line_end(line), longest, &mut text);
                }
            }
            e.text = c_text(text);
            e.text.as_ptr()
        })
    }
}

/// The first and the last of `count` lines from `first` on, as far as they are there.
fn lines(b: &Buffer, first: i64, count: i64) -> (usize, usize) {
    let first = usize::try_from(first).unwrap_or(0).min(b.len_lines() - 1);
    (first, first.saturating_add(usize::try_from(count).unwrap_or(0).max(1)).min(b.len_lines()) - 1)
}

/// Adds a part of the text to another one, at most `longest` bytes of it. Gives how many characters that were.
fn push_part(b: &Buffer, start: usize, end: usize, longest: usize, text: &mut String) -> usize {
    let (from, mut count) = (text.len(), 0);
    for c in b.rope().slice(start..end).chars() {
        if text.len() - from + c.len_utf8() > longest {
            break;
        }
        text.push(c);
        count += 1;
    }
    count
}

/// All that the window shows of `count` rows from `first` on, each at most `longest` bytes long.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_show(
    engine: *mut Engine,
    id: i64,
    first: i64,
    count: i64,
    longest: i64,
    out: *mut Shown,
) {
    unsafe {
        let none = Shown {
            text: c"".as_ptr(),
            rows: std::ptr::null(),
            row_count: 0,
            spans: std::ptr::null(),
            span_count: 0,
            marks: std::ptr::null(),
            mark_count: 0,
        };
        let shown = with(engine, none, |e| {
            let (mut rows, mut spans, mut marks, mut text) = (
                std::mem::take(&mut e.rows),
                std::mem::take(&mut e.spans),
                std::mem::take(&mut e.marks),
                String::new(),
            );
            rows.clear();
            spans.clear();
            marks.clear();
            if let Some(o) = e.get(id) {
                let all = (&mut text, &mut rows, &mut spans, &mut marks);
                show(o, first, count, usize::try_from(longest).unwrap_or(0), all);
            }
            (e.rows, e.spans, e.marks, e.text) = (rows, spans, marks, c_text(text));
            Shown {
                text: e.text.as_ptr(),
                rows: e.rows.as_ptr(),
                row_count: e.rows.len() as i64,
                spans: e.spans.as_ptr(),
                span_count: e.spans.len() as i64,
                marks: e.marks.as_ptr(),
                mark_count: e.marks.len() as i64,
            }
        });
        out.write(shown);
    }
}

type Out<'a> = (&'a mut String, &'a mut Vec<Line>, &'a mut Vec<Span>, &'a mut Vec<Mark>);

fn show(o: &mut Open, first: i64, count: i64, longest: usize, (text, rows, spans, marks): Out) {
    // A search in a large text takes a while: after a change it is done once the lines are asked for.
    let _ = o.find();
    let all = o.rows.count();
    let first = usize::try_from(first).unwrap_or(0).min(all - 1);
    let end = first.saturating_add(usize::try_from(count).unwrap_or(0).max(1)).min(all);
    let b = &o.doc.buffer;
    let places: Vec<rows::Row> = (first..end).map(|row| o.rows.row(b, row)).collect();
    rows.extend(places.iter().map(|r| Line {
        line: r.line as i32,
        start: byte_in_line(b, r.line, r.start) as i32,
        hang: r.hang as i32,
        fold: i32::from(o.rows.can_fold(r.line)) + i32::from(o.rows.is_folded(r.line)),
        first: r.first,
        last: r.last,
    }));
    o.color(rows);
    let b = &o.doc.buffer;
    let plain = theme::current().palette.editor_fg;
    for (i, r) in places.iter().enumerate() {
        if i > 0 {
            text.push('\n');
        }
        let start = text.len();
        let size = push_part(b, r.start, r.end, longest, text);
        let Some(colors) = o.colors.get(&r.line) else { continue };
        // The colors are those of the whole line, and of these the row has the characters from `low` to `high`.
        let low = r.start - b.line_start(r.line);
        let high = low + size;
        let mut chars = text[start..].char_indices();
        let (mut at, mut from) = (0, 0);
        for s in colors {
            let (a, z) = (at.max(low), (at + s.len).min(high));
            at += s.len;
            if a >= z {
                if at > high {
                    break;
                }
                continue;
            }
            let to = chars.by_ref().nth(z - a - 1).map_or(text.len() - start, |(i, c)| i + c.len_utf8());
            if s.color != plain {
                spans.push(Span { row: i as i32, start: from as i32, end: to as i32, color: number(s.color) });
            }
            from = to;
        }
    }
    let (from, to) = (places[0].start, places[places.len() - 1].end);
    let mut add = |start: usize, end: usize, kind: i32| {
        // The rows are in order: those before it are left out at once.
        let skip = places.partition_point(|r| r.end < start);
        for (i, r) in places.iter().enumerate().skip(skip).take_while(|(_, r)| r.start <= end) {
            let more = r.last && end > r.end;
            let (s, e) = (start.max(r.start), end.min(r.end));
            // The end of a piece is the start of the next one, and a cursor is there.
            if s < e || more || kind == 1 && (r.last || s < r.end) {
                let first = b.rope().char_to_byte(r.start);
                let byte = |pos| (b.rope().char_to_byte(pos) - first).min(longest) as i32;
                marks.push(Mark { row: i as i32, start: byte(s), end: byte(e), kind, more });
            }
        }
    };
    let at = o.matches.partition_point(|m| m.1 < from);
    for m in o.matches[at..].iter().take_while(|m| m.0 <= to) {
        add(m.0, m.1, 2);
    }
    for s in b.selections().iter().filter(|s| s.end() >= from && s.start() <= to) {
        if !s.is_empty() {
            add(s.start(), s.end(), 0);
        }
        add(s.head, s.head, 1);
    }
}

#[cfg(test)]
mod tests;
