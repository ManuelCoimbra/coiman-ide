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

use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use coiman_core::appearance::theme::{self, Color};
use coiman_core::editor::buffer::{Buffer, Selection};
use coiman_core::editor::document::Document;
use coiman_core::editor::find::{FindOptions, find_all};
use coiman_core::language::syntax::SyntaxWorker;

/// More matches than anybody looks at.
const MATCHES: usize = 20_000;

pub struct Engine {
    open: Vec<Option<Open>>,
    worker: SyntaxWorker,
    error: CString,
    text: CString,
    spans: Vec<Span>,
    marks: Vec<Mark>,
}

struct Open {
    doc: Document,
    query: FindOptions,
    /// The matches, and the version of the text that they are from.
    matches: Vec<(usize, usize)>,
    matches_of: Option<u64>,
}

/// A part of a line with a color.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub line: i32,
    pub start: i32,
    pub end: i32,
    pub color: u32,
}

/// A part of a line that is selected (0), a cursor (1) or a match (2). `more` says that a selection goes on in the next line.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub line: i32,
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
    pub changed: bool,
    /// Whether it has a syntax tree, and whether that is the one of the text as it is now.
    pub colored: bool,
    pub current: bool,
}

#[repr(C)]
pub struct Shown {
    /// The lines, with `\n` between them and a zero at the end.
    pub text: *const c_char,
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
    /// By `amount` lines, up if it is below 0.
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

    /// Lets the other thread look at what changed.
    fn sync(&mut self, id: i64) {
        let Ok(at) = usize::try_from(id) else { return };
        if let Some(Some(o)) = self.open.get_mut(at)
            && let Some(ts) = &mut o.doc.ts
        {
            ts.sync(uid(at), &mut o.doc.buffer, &self.worker);
        }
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
    let worker = SyntaxWorker::spawn(move || {
        if let Some(wake) = wake {
            wake();
        }
    });
    let (error, text) = (CString::default(), CString::default());
    Box::into_raw(Box::new(Engine { open: Vec::new(), worker, error, text, spans: Vec::new(), marks: Vec::new() }))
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
            e.open.push(Some(Open { doc, query: FindOptions::default(), matches: Vec::new(), matches_of: None }));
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

/// Takes the syntax trees that are ready. Says whether there were any.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_poll(engine: *mut Engine) -> bool {
    unsafe {
        with(engine, false, |e| {
            let mut any = false;
            while let Some(parsed) = e.worker.try_recv() {
                if let Some(ts) =
                    e.open.get_mut(parsed.uid as usize - 1).and_then(Option::as_mut).and_then(|o| o.doc.ts.as_mut())
                {
                    ts.accept(parsed);
                    any = true;
                }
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
                command::LINES => b.move_vertical(amount as isize, extend),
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
                    push_line(b, line, longest, &mut text);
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

/// Adds a line to a text, without its end and at most `longest` bytes of it.
fn push_line(b: &Buffer, line: usize, longest: usize, text: &mut String) {
    let start = text.len();
    for c in b.rope().slice(b.line_start(line)..b.line_end(line)).chars() {
        if text.len() - start + c.len_utf8() > longest {
            break;
        }
        text.push(c);
    }
}

/// All that the window shows of `count` lines from `first` on, each at most `longest` bytes long.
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
            spans: std::ptr::null(),
            span_count: 0,
            marks: std::ptr::null(),
            mark_count: 0,
        };
        let shown = with(engine, none, |e| {
            let (mut spans, mut marks, mut text) =
                (std::mem::take(&mut e.spans), std::mem::take(&mut e.marks), String::new());
            spans.clear();
            marks.clear();
            if let Some(o) = e.get(id) {
                show(o, first, count, usize::try_from(longest).unwrap_or(0), &mut text, &mut spans, &mut marks);
            }
            (e.spans, e.marks, e.text) = (spans, marks, c_text(text));
            Shown {
                text: e.text.as_ptr(),
                spans: e.spans.as_ptr(),
                span_count: e.spans.len() as i64,
                marks: e.marks.as_ptr(),
                mark_count: e.marks.len() as i64,
            }
        });
        out.write(shown);
    }
}

fn show(
    o: &mut Open,
    first: i64,
    count: i64,
    longest: usize,
    text: &mut String,
    spans: &mut Vec<Span>,
    marks: &mut Vec<Mark>,
) {
    // A search in a large text takes a while: after a change it is done once the lines are asked for.
    let _ = o.find();
    let b = &o.doc.buffer;
    let (first, last) = lines(b, first, count);
    if let Some(ts) = &mut o.doc.ts {
        ts.prepare(b, first, last, false);
    }
    let plain = theme::current().palette.editor_fg;
    for line in first..=last {
        if line > first {
            text.push('\n');
        }
        let start = text.len();
        push_line(b, line, longest, text);
        let Some(colors) = o.doc.ts.as_ref().and_then(|ts| ts.lines.get(&line)) else { continue };
        let mut chars = text[start..].char_indices();
        let mut from = 0;
        for s in colors {
            let to = chars.by_ref().nth(s.len - 1).map_or(text.len() - start, |(i, c)| i + c.len_utf8());
            if s.color != plain && to > from {
                spans.push(Span { line: line as i32, start: from as i32, end: to as i32, color: number(s.color) });
            }
            from = to;
        }
    }
    let (from, to) = (b.line_start(first), b.line_end(last));
    let mut add = |start: usize, end: usize, kind: i32| {
        if end < from || start > to {
            return;
        }
        for line in b.char_to_line(start.max(from))..=b.char_to_line(end.min(to)) {
            let (line_start, line_end) = (b.line_start(line), b.line_end(line));
            let more = end > line_end;
            let (s, e) = (start.max(line_start).min(line_end), end.min(line_end));
            if s < e || more || kind == 1 {
                let byte = |pos| byte_in_line(b, line, pos).min(longest) as i32;
                marks.push(Mark { line: line as i32, start: byte(s), end: byte(e), kind, more });
            }
        }
    };
    let at = o.matches.partition_point(|m| m.1 < from);
    for m in o.matches[at..].iter().take_while(|m| m.0 <= to) {
        add(m.0, m.1, 2);
    }
    for s in b.selections() {
        if !s.is_empty() {
            add(s.start(), s.end(), 0);
        }
        add(s.head, s.head, 1);
    }
}

#[cfg(test)]
mod tests;
