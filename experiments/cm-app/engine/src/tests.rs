//! The functions as C calls them, with what CM would never give too.

use std::sync::{RwLock, RwLockReadGuard};

use super::*;
use crate::language::state;
use coiman_core::language::lsp::{convert, transport};
use serde_json::{Value, json};

/// The settings, the theme and the language are the same for the whole program, so what changes them runs alone.
static SHARED: RwLock<()> = RwLock::new(());

/// For a test that only reads them.
fn calm() -> RwLockReadGuard<'static, ()> {
    SHARED.read().unwrap_or_else(|e| e.into_inner())
}

struct Made(*mut Engine, #[allow(dead_code, reason = "held until the test ends")] Option<RwLockReadGuard<'static, ()>>);

impl Drop for Made {
    fn drop(&mut self) {
        unsafe { engine_free(self.0) };
    }
}

fn c(text: &str) -> CString {
    CString::new(text).unwrap()
}

fn read(text: *const c_char) -> String {
    unsafe { CStr::from_ptr(text) }.to_str().unwrap().to_owned()
}

/// A file with `text`, open in an engine.
fn open(name: &str, text: &str) -> (Made, i64, std::path::PathBuf) {
    open_in(name, text, Some(calm()))
}

fn open_in(name: &str, text: &str, shared: Option<RwLockReadGuard<'static, ()>>) -> (Made, i64, std::path::PathBuf) {
    let folder = std::env::temp_dir().join(format!("cm-app-engine-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    std::fs::write(&path, text).unwrap();
    let engine = Made(engine_new(None), shared);
    let id = unsafe { engine_open(engine.0, c(path.to_str().unwrap()).as_ptr()) };
    assert_eq!(id, 0, "{}", read(unsafe { engine_error(engine.0) }));
    (engine, id, path)
}

fn state(engine: &Made, id: i64) -> State {
    let mut out = State::default();
    unsafe { engine_state(engine.0, id, &mut out) };
    out
}

fn shown(engine: &Made, id: i64, first: i64, count: i64, longest: i64) -> (String, Vec<Span>, Vec<Mark>) {
    let mut out = Shown {
        text: std::ptr::null(),
        rows: std::ptr::null(),
        row_count: 0,
        spans: std::ptr::null(),
        span_count: 0,
        marks: std::ptr::null(),
        mark_count: 0,
        notes: std::ptr::null(),
    };
    unsafe {
        engine_show(engine.0, id, first, count, longest, &mut out);
        let list = |n: i64| usize::try_from(n).unwrap();
        (
            read(out.text),
            std::slice::from_raw_parts(out.spans, list(out.span_count)).to_vec(),
            std::slice::from_raw_parts(out.marks, list(out.mark_count)).to_vec(),
        )
    }
}

fn mapped(
    engine: &Made,
    id: i64,
    fit: f64,
    columns: i64,
    scrolled: f64,
    most: f64,
) -> (f64, Vec<(i32, i32, i32)>, Vec<u32>) {
    let mut out = Mapped { first: 0.0, bars: std::ptr::null(), bar_count: 0, more: false };
    unsafe {
        engine_map(engine.0, id, fit, columns, scrolled, most, &mut out);
        while out.more {
            engine_map(engine.0, id, fit, columns, scrolled, most, &mut out);
        }
        if out.bar_count == 0 {
            return (out.first, Vec::new(), Vec::new());
        }
        let bars = std::slice::from_raw_parts(out.bars, usize::try_from(out.bar_count).unwrap());
        (out.first, bars.iter().map(|b| (b.row, b.start, b.end)).collect(), bars.iter().map(|b| b.color).collect())
    }
}

#[test]
fn the_map_has_a_bar_for_each_word_and_follows_the_rows() {
    let (e, id, _) = open("map.txt", "one two\n\n\tthree\nfour");
    assert_eq!(mapped(&e, id, 100.0, 80, 0.0, 0.0).1, [(0, 0, 3), (0, 4, 7), (2, 4, 9), (3, 0, 4)]);
    // A change is in it at once, and so is another width.
    unsafe {
        engine_point(e.0, id, 0, 3, 0);
        engine_type(e.0, id, c("s").as_ptr());
    }
    assert_eq!(mapped(&e, id, 100.0, 6, 0.0, 0.0).1, [(0, 0, 4), (0, 5, 6), (2, 4, 6), (3, 0, 4)]);
    // Wrapped lines have more rows.
    unsafe { engine_wrap(e.0, id, 5) };
    let rows = mapped(&e, id, 100.0, 80, 0.0, 0.0).1;
    assert_eq!(rows.last().unwrap().0, state(&e, id).rows as i32 - 1);
    assert!(rows.len() >= 5);
    // Nonsense does nothing.
    assert!(mapped(&e, 7, 100.0, 80, 0.0, 0.0).1.is_empty());
    assert!(mapped(&e, id, f64::NAN, -1, f64::NAN, f64::INFINITY).1.is_empty());
    assert!(!mapped(&e, id, f64::INFINITY, i64::MAX, -5.0, -5.0).1.is_empty());
}

#[test]
fn the_map_of_a_long_text_has_its_colors_and_moves() {
    let (e, id, _) = open("map.rs", &"fn a() { \"b\" }\n".repeat(1000));
    while !state(&e, id).current {
        std::thread::sleep(std::time::Duration::from_millis(1));
        unsafe { engine_poll(e.0) };
    }
    let (first, bars, colors) = mapped(&e, id, 300.0, 80, 0.0, 960.0);
    assert_eq!((first, bars[0], bars.last().unwrap().0), (0.0, (0, 0, 2), 300));
    assert!(colors[0] != colors[1], "a word of the language and a name");
    let (first, bars, again) = mapped(&e, id, 300.0, 80, 960.0, 960.0);
    assert_eq!((first, bars[0]), (701.0, (0, 0, 2)));
    assert_eq!(colors[..3], again[..3]);
    assert!((mapped(&e, id, 300.0, 80, 480.0, 960.0).0 - 350.5).abs() < 0.01);
}

#[test]
fn the_map_keeps_the_colors_of_lines_that_a_change_moves() {
    let text = (0..400).map(|i| if i % 3 == 0 { format!("fn f{i}() {{}}\n") } else { format!("// {i}\n") });
    let (e, id, _) = open("moved.rs", &text.collect::<String>());
    let wait = || {
        while !state(&e, id).current {
            std::thread::sleep(std::time::Duration::from_millis(1));
            unsafe { engine_poll(e.0) };
        }
    };
    wait();
    mapped(&e, id, 300.0, 80, 0.0, 100.0);
    unsafe {
        engine_point(e.0, id, 9, 0, 0);
        engine_type(e.0, id, c("struct A;\n\n").as_ptr());
    }
    let mut out = Mapped { first: 0.0, bars: std::ptr::null(), bar_count: 0, more: false };
    // Before all lines have new colors none has those of another.
    let at_once = unsafe {
        engine_map(e.0, id, 300.0, 80, 0.0, 100.0, &mut out);
        std::slice::from_raw_parts(out.bars, usize::try_from(out.bar_count).unwrap()).to_vec()
    };
    wait();
    let (_, bars, colors) = mapped(&e, id, 300.0, 80, 0.0, 100.0);
    let (e, id, _) = open("moved2.rs", &read(unsafe { engine_lines(e.0, id, 0, 1000, 100) }));
    while !state(&e, id).current {
        std::thread::sleep(std::time::Duration::from_millis(1));
        unsafe { engine_poll(e.0) };
    }
    assert_eq!(mapped(&e, id, 300.0, 80, 0.0, 100.0), (0.0, bars, colors.clone()));
    let far = |bars: &[Bar]| bars.iter().filter(|b| b.row > 20).map(|b| b.color).collect::<Vec<_>>();
    assert_eq!(far(&at_once)[..], colors[colors.len() - far(&at_once).len()..]);
}

#[test]
fn a_wrapped_row_with_letters_from_the_right_starts_at_the_left() {
    let (e, id, _) = open("right.txt", "    abcd efgh\n    אבגד הוזח");
    unsafe { engine_wrap(e.0, id, 10) };
    let mut out = Shown {
        text: std::ptr::null(),
        rows: std::ptr::null(),
        row_count: 0,
        spans: std::ptr::null(),
        span_count: 0,
        marks: std::ptr::null(),
        mark_count: 0,
        notes: std::ptr::null(),
    };
    let rows = unsafe {
        engine_show(e.0, id, 0, 10, 100, &mut out);
        std::slice::from_raw_parts(out.rows, usize::try_from(out.row_count).unwrap())
    };
    assert_eq!(rows.iter().map(|r| (r.line, r.hang)).collect::<Vec<_>>(), [(0, 0), (0, 4), (1, 0), (1, 0)]);
}

#[test]
fn a_reader_gets_lines_and_where_the_selection_starts() {
    let (e, id, _) = open("lines.txt", "one\nzwei ü\n\nfour");
    let lines = |first, count, longest| read(unsafe { engine_lines(e.0, id, first, count, longest) });
    assert_eq!(lines(0, 100, 100), "one\nzwei ü\n\nfour");
    assert_eq!(lines(1, 2, 6), "zwei \n");
    assert_eq!(lines(-5, 0, 100), "one");
    assert_eq!(lines(99, i64::MAX, 100), "four");
    unsafe {
        engine_point(e.0, id, 1, 7, 0);
        engine_point(e.0, id, 0, 1, 1);
    }
    let s = state(&e, id);
    assert_eq!((s.anchor_line, s.anchor_byte, s.line, s.byte), (1, 7, 0, 1));
    assert_eq!(read(unsafe { engine_lines(std::ptr::null_mut(), id, 0, 1, 1) }), "");
}

/// Waits for the other thread.
fn wait(engine: &Made, id: i64) {
    for _ in 0..2000 {
        unsafe { engine_poll(engine.0) };
        if state(engine, id).current {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("no syntax tree");
}

#[test]
fn types_and_saves() {
    let (e, id, path) = open("types.rs", "fn main() {\n}\n");
    unsafe {
        engine_point(e.0, id, 0, 100, 0);
        engine_do(e.0, id, command::NEW_LINE, false, 0);
        for letter in "let é = (1".chars() {
            engine_type(e.0, id, c(&letter.to_string()).as_ptr());
        }
        let s = state(&e, id);
        // Coiman indents the line and closes the pair.
        assert_eq!((s.lines, s.line, s.byte, s.column, s.changed), (4, 1, 15, 14, true));
        assert!(engine_save(e.0, id, c("").as_ptr()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "fn main() {\n    let é = (1)\n}\n");
        assert!(!state(&e, id).changed);
        while state(&e, id).lines > 3 {
            engine_do(e.0, id, command::UNDO, false, 0);
        }
        assert!(state(&e, id).changed);
    }
}

#[test]
fn colors_are_places_in_the_lines() {
    let (e, id, _) = open("colors.rs", "// é😀 x\nlet s = \"ç\"; // 1\n\nfn f() {}\n");
    wait(&e, id);
    let (text, spans, _) = shown(&e, id, 0, 10, 2000);
    let lines: Vec<&str> = text.split('\n').collect();
    assert_eq!(lines, ["// é😀 x", "let s = \"ç\"; // 1", "", "fn f() {}", ""]);
    let parts: Vec<&str> = spans.iter().map(|s| &lines[s.row as usize][s.start as usize..s.end as usize]).collect();
    for part in ["// é😀 x", "let", "\"ç\"", "// 1", "fn"] {
        assert!(parts.contains(&part), "{part}: {parts:?}");
    }
    // Lines are cut between letters, and so are their colors.
    for longest in 0..20 {
        let (text, spans, _) = shown(&e, id, 0, 2, longest);
        let lines: Vec<&str> = text.split('\n').collect();
        assert!(lines.iter().all(|l| l.len() <= longest as usize));
        for s in &spans {
            assert!(lines[s.row as usize].get(s.start as usize..s.end as usize).is_some(), "{longest}: {s:?}");
        }
    }
}

#[test]
fn marks_what_is_selected_and_found() {
    let (e, id, _) = open("marks.txt", "one two\n\ntwo é two\n");
    unsafe {
        assert_eq!(engine_find(e.0, id, c("two").as_ptr(), false, false), 3);
        engine_point(e.0, id, 0, 4, 0);
        engine_point(e.0, id, 2, 5, 1);
        let mark = |row, start, end, kind, more| Mark { row, start, end, kind, more };
        let all = shown(&e, id, 0, 10, 2000).2;
        let wanted = [
            mark(0, 4, 7, 2, false),
            mark(2, 0, 3, 2, false),
            mark(2, 7, 10, 2, false),
            mark(0, 4, 7, 0, true),
            mark(1, 0, 0, 0, true),
            mark(2, 0, 4, 0, false),
            mark(2, 4, 4, 1, false),
        ];
        // The byte 5 is in the middle of `é`.
        assert_eq!(all, wanted);
        assert_eq!(read(engine_selected(e.0, id)), "two\n\ntwo ");
        // Only what is in the lines that are asked for.
        assert_eq!(shown(&e, id, 1, 1, 2000).2, [mark(0, 0, 0, 0, true)]);
        engine_next(e.0, id, true);
        assert_eq!((state(&e, id).line, state(&e, id).byte), (2, 10));
        engine_next(e.0, id, true);
        assert_eq!((state(&e, id).line, state(&e, id).byte), (0, 7));
        engine_next(e.0, id, false);
        assert_eq!((state(&e, id).line, state(&e, id).byte), (2, 10));
        assert_eq!(engine_find(e.0, id, c("(").as_ptr(), false, true), -1);
        assert!(!read(engine_error(e.0)).is_empty());
        assert!(read(engine_error(e.0)).is_empty());
    }
}

#[test]
fn nothing_wrong_reaches_memory() {
    let (e, id, _) = open("zero.txt", "a\0b\r\nc\n");
    unsafe {
        assert_eq!(shown(&e, id, 0, 2, 100).0, "a\u{1}b\nc");
        for (first, count, longest) in
            [(-5, -5, -5), (i64::MAX, i64::MAX, i64::MAX), (1, i64::MAX / 2, 3), (i64::MIN, 0, 0)]
        {
            shown(&e, id, first, count.min(1 << 40), longest);
        }
        for (line, byte) in [(-1, -1), (i64::MAX, i64::MAX), (0, i64::MAX / 2)] {
            for how in -1..6 {
                engine_point(e.0, id, line, byte, how);
            }
        }
        for columns in [i64::MIN, 0, 1, i64::MAX] {
            engine_wrap(e.0, id, columns);
            for what in -2..30 {
                engine_do(e.0, id, what, true, 3);
                engine_do(e.0, id, command::LINES, false, if what % 2 == 0 { i64::MAX } else { i64::MIN });
                for line in [i64::MIN, 0, i64::MAX] {
                    engine_fold(e.0, id, what, line);
                    engine_row(e.0, id, line, line);
                }
                shown(&e, id, 0, 50, 100);
            }
        }
        // Documents that are not there, no longer there, and no engine.
        engine_close(e.0, id);
        for (engine, id) in [(e.0, id), (e.0, -1), (e.0, 99), (e.0, i64::MIN), (std::ptr::null_mut(), 0)] {
            engine_type(engine, id, c("x").as_ptr());
            engine_paste(engine, id, std::ptr::null());
            engine_do(engine, id, 0, false, 0);
            engine_point(engine, id, 0, 0, 0);
            engine_next(engine, id, true);
            engine_wrap(engine, id, 5);
            engine_fold(engine, id, rows::fold::ALL, 0);
            assert_eq!(engine_row(engine, id, 3, 3), 0);
            engine_close(engine, id);
            assert!(!engine_save(engine, id, c("").as_ptr()));
            assert_eq!(read(engine_selected(engine, id)), "");
            let mut out = State { lines: 7, ..State::default() };
            engine_state(engine, id, &mut out);
            assert_eq!(out, State::default());
        }
        assert_eq!(engine_open(e.0, c("/no/such/file").as_ptr()), -1);
        assert!(read(engine_error(e.0)).starts_with("cannot open `/no/such/file`"));
    }
}

#[test]
fn a_panic_is_an_error() {
    let e = Made(engine_new(None), Some(calm()));
    assert_eq!(unsafe { with(e.0, 5, |_| panic!("on purpose")) }, 5);
    assert_eq!(read(unsafe { engine_error(e.0) }), "the engine failed: on purpose");
}

/// The rows, as the lines and the bytes that they start at.
fn rows_of(engine: &Made, id: i64) -> Vec<(i32, i32)> {
    let mut out = Shown {
        text: c"".as_ptr(),
        rows: std::ptr::null(),
        row_count: 0,
        spans: std::ptr::null(),
        span_count: 0,
        marks: std::ptr::null(),
        mark_count: 0,
        notes: std::ptr::null(),
    };
    unsafe {
        engine_show(engine.0, id, 0, 1000, 2000, &mut out);
        std::slice::from_raw_parts(out.rows, out.row_count as usize).iter().map(|r| (r.line, r.start)).collect()
    }
}

/// Waits until it is known what can be folded.
fn wait_folds(engine: &Made, id: i64) {
    for _ in 0..2000 {
        unsafe { engine_poll(engine.0) };
        if unsafe { &mut *engine.0 }.get(id).unwrap().rows.known {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("nobody knows what can be folded");
}

fn goes(engine: &Made, id: i64, by: i64) -> (i64, i64) {
    unsafe { engine_do(engine.0, id, command::LINES, false, by) };
    let s = state(engine, id);
    (s.line, s.byte)
}

// The next four have the same texts and places as the tests in Coiman's `editor_view.rs`.

#[test]
fn wraps_at_the_last_space_or_in_a_word() {
    for (text, cols, starts) in [
        ("aaaa bbbb cccc", 10, vec![0, 10]),
        ("abcdefghijkl", 5, vec![0, 5, 10]),
        ("short", 10, vec![0]),
        ("", 10, vec![0]),
        ("    aaaa bbbb cccc", 10, vec![0, 9, 14]),
        ("        abcdefgh", 10, vec![0, 8, 14]),
    ] {
        let (e, id, _) = open("wraps.txt", text);
        unsafe { engine_wrap(e.0, id, cols) };
        assert_eq!(rows_of(&e, id), starts.into_iter().map(|s| (0, s)).collect::<Vec<_>>(), "{text}");
    }
}

#[test]
fn arrows_move_by_rows_when_lines_wrap_or_fold() {
    let (e, id, _) = open("arrows.txt", "aaaa bbbb cccc dddd\nxy\n folded\nlast line\n");
    wait_folds(&e, id);
    unsafe {
        engine_wrap(e.0, id, 10);
        engine_point(e.0, id, 0, 2, 0);
        assert_eq!(goes(&e, id, 1), (0, 12));
        assert_eq!(goes(&e, id, 1), (1, 2));
        assert_eq!(goes(&e, id, -1), (0, 12));
        engine_wrap(e.0, id, 0);
        engine_point(e.0, id, 1, 1, 0);
        engine_fold(e.0, id, rows::fold::FOLD, 0);
        assert_eq!(state(&e, id).folded, 1);
        assert_eq!(goes(&e, id, 1), (3, 1));
        assert_eq!(goes(&e, id, -1), (1, 1));
        assert_eq!(goes(&e, id, -5), (0, 0));
        assert_eq!(goes(&e, id, 50), (4, 0));
    }
}

#[test]
fn wrapped_rows_keep_the_indentation() {
    let (e, id, _) = open("hang.txt", "    aaaa bbbb cccc\n");
    unsafe {
        engine_wrap(e.0, id, 10);
        engine_point(e.0, id, 0, 6, 0);
        for (by, at) in [(1, 11), (1, 16), (-1, 11), (-1, 6)] {
            assert_eq!(goes(&e, id, by), (0, at));
        }
        engine_point(e.0, id, 0, 1, 0);
        assert_eq!(goes(&e, id, 1), (0, 9));
        // At the end of a piece the cursor stays in it.
        engine_point(e.0, id, 0, 8, 0);
        assert_eq!(goes(&e, id, 1), (0, 13));
    }
}

const CODE: &str = "fn a() {\n    if b {\n        c();\n    }\n}\n\nfn d() {\n    e();\n}\n";

#[test]
fn what_is_folded_stays_so_while_the_text_changes() {
    let (e, id, _) = open("folds.rs", CODE);
    wait_folds(&e, id);
    let lines = || rows_of(&e, id).into_iter().map(|r| r.0).collect::<Vec<_>>();
    unsafe {
        engine_fold(e.0, id, rows::fold::LINE, 6);
        assert_eq!(lines(), [0, 1, 2, 3, 4, 5, 6, 8, 9]);
        // A new line above moves it down, and does not open it.
        engine_point(e.0, id, 5, 0, 0);
        engine_do(e.0, id, command::NEW_LINE, false, 0);
        assert_eq!(lines(), [0, 1, 2, 3, 4, 5, 6, 7, 9, 10]);
        wait_folds(&e, id);
        assert_eq!(lines(), [0, 1, 2, 3, 4, 5, 6, 7, 9, 10]);
        // In the line that is left one can write, and behind its end is what was folded.
        engine_point(e.0, id, 7, 99, 0);
        engine_type(e.0, id, c(" ").as_ptr());
        wait_folds(&e, id);
        assert_eq!(state(&e, id).folded, 1);
        engine_do(e.0, id, command::RIGHT, false, 0);
        assert_eq!((state(&e, id).line, state(&e, id).folded), (8, 0));
        // Undo does not open what it does not change.
        engine_fold(e.0, id, rows::fold::LINE, 0);
        assert_eq!(state(&e, id).folded, 3);
        engine_do(e.0, id, command::UNDO, false, 0);
        wait_folds(&e, id);
        assert_eq!(state(&e, id).folded, 3);
        // Without its bracket nothing is there to be folded.
        engine_point(e.0, id, 0, 7, 0);
        engine_do(e.0, id, command::DELETE, false, 0);
        wait_folds(&e, id);
        assert!(state(&e, id).folded < 3);
    }
}

#[test]
fn folds_around_the_cursor_and_all() {
    let (e, id, _) = open("around.rs", CODE);
    wait_folds(&e, id);
    let fold = |what| unsafe { engine_fold(e.0, id, what, 0) };
    unsafe { engine_point(e.0, id, 2, 9, 0) };
    fold(rows::fold::FOLD);
    // The inner part, and the cursor is at the end of its first line.
    assert_eq!((state(&e, id).folded, state(&e, id).line, state(&e, id).byte), (1, 1, 10));
    fold(rows::fold::FOLD);
    assert_eq!((state(&e, id).folded, state(&e, id).line), (3, 0));
    fold(rows::fold::UNFOLD);
    assert_eq!(state(&e, id).folded, 1);
    fold(rows::fold::ALL);
    assert_eq!((state(&e, id).folded, state(&e, id).rows), (4, 6));
    fold(rows::fold::NONE);
    assert_eq!((state(&e, id).folded, state(&e, id).rows), (0, 10));
    fold(rows::fold::TOGGLE);
    assert_eq!(state(&e, id).folded, 3);
    // A match in there is shown.
    unsafe {
        engine_find(e.0, id, c("c()").as_ptr(), false, false);
        engine_next(e.0, id, true);
    }
    assert_eq!((state(&e, id).folded, state(&e, id).line), (0, 2));
}

#[test]
fn colors_and_marks_are_places_in_the_rows() {
    let (e, id, _) = open("pieces.rs", "    let é = \"ab cd\"; // one two\nx\n");
    wait(&e, id);
    unsafe {
        engine_wrap(e.0, id, 14);
        engine_find(e.0, id, c("cd\"; // o").as_ptr(), false, false);
        engine_point(e.0, id, 0, 2, 0);
        engine_point(e.0, id, 1, 0, 1);
    }
    let (text, spans, marks) = shown(&e, id, 0, 10, 2000);
    let rows: Vec<&str> = text.split('\n').collect();
    assert_eq!(rows, ["    let é = ", "\"ab cd\"; ", "// one two", "x", ""]);
    let part = |row: i32, start: i32, end: i32| &rows[row as usize][start as usize..end as usize];
    let colored: Vec<&str> = spans.iter().map(|s| part(s.row, s.start, s.end)).collect();
    for wanted in ["let", "\"ab cd\"", "// one two"] {
        assert!(colored.contains(&wanted), "{wanted}: {colored:?}");
    }
    let marked: Vec<(&str, i32, bool)> = marks.iter().map(|m| (part(m.row, m.start, m.end), m.kind, m.more)).collect();
    let wanted = [
        ("cd\"; ", 2, false),
        ("// o", 2, false),
        ("  let é = ", 0, false),
        ("\"ab cd\"; ", 0, false),
        ("// one two", 0, true),
        ("", 1, false),
    ];
    assert_eq!(marked, wanted);
    // Where a row ends, the cursor is in the next one.
    unsafe { engine_point(e.0, id, 0, 13, 0) };
    let cursor = shown(&e, id, 0, 10, 2000).2.into_iter().find(|m| m.kind == 1).unwrap();
    assert_eq!((cursor.row, cursor.start, state(&e, id).row), (1, 0, 1));
}

/// Whatever is changed, the rows are those that one gets by going through the whole text.
#[test]
fn only_changed_lines_are_wrapped_again_and_nothing_is_missed() {
    let _shared = calm();
    let mut seed = 7_u64;
    let mut next = move |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % n
    };
    let line = "    some words \tand 漢字 in a_line_that_is_long_enough_to_wrap\n";
    for text in ["".to_owned(), "a\n".repeat(30), line.repeat(200), "one line only ".repeat(300)] {
        let mut b = Buffer::new(&text);
        let mut rows = Rows::new(&b);
        let cols = [None, Some(3), Some(20), Some(33)];
        for _ in 0..400 {
            let size = b.len_chars() + 1;
            match next(12) {
                0 => drop(b.undo()),
                1 => drop(b.redo()),
                2 => rows.wrap(cols[next(4)]),
                3 => b.select_all(),
                4 => b.add_selection(Selection::cursor(next(size))),
                5 | 6 => b.set_single(Selection::new(next(size), next(size))),
                7 if b.primary().end() - b.primary().start() < 300 => b.delete_backward(false),
                _ => {
                    b.collapse_to_primary();
                    if b.primary().end() - b.primary().start() > 300 {
                        b.set_single(Selection::cursor(next(size)));
                    }
                    b.insert(
                        ["x", "\n", " ", "\r\n", "\r", "a long part of a line, longer\nthan a row\n\n", "漢", "\t"]
                            [next(8)],
                    );
                }
            }
            rows.update(&b);
            let mut again = Rows::new(&b);
            again.wrap(rows.columns());
            assert_eq!(rows.count(), again.count());
            let all: Vec<rows::Row> = (0..rows.count()).map(|row| rows.row(&b, row)).collect();
            // Together they are the text, and each place is in the row that has it.
            for (i, r) in all.iter().enumerate() {
                assert_eq!(*r, again.row(&b, i));
                assert!(r.last || r.end == all[i + 1].start);
                assert_eq!(rows.row_of(&b, r.start), i);
                assert!(r.first || r.end > r.start);
            }
        }
    }
}

/// A language server that the test plays itself: it reads what the engine asks, and writes the answers.
struct Fake {
    got: Receiver<Value>,
    out: std::net::TcpStream,
}

const WAIT: std::time::Duration = std::time::Duration::from_secs(20);

impl Fake {
    /// Starts one, and turns the servers of the engine on with it.
    fn new(engine: &Made, capabilities: Value) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let command = format!("rust=tcp://{}", listener.local_addr().unwrap());
        unsafe { engine_serve(engine.0, c("").as_ptr(), c(&command).as_ptr(), false) };
        let out = listener.accept().unwrap().0;
        let (tell, got) = channel();
        let read = out.try_clone().unwrap();
        std::thread::spawn(move || {
            let mut read = std::io::BufReader::new(read);
            while let Ok(Some(message)) = transport::read_message(&mut read) {
                if tell.send(message).is_err() {
                    break;
                }
            }
        });
        let fake = Self { got, out };
        let start = fake.next("initialize");
        fake.answer(&start, json!({ "capabilities": capabilities }));
        fake.next("initialized");
        fake
    }

    /// The next message with that method. Those before it are left out.
    fn next(&self, method: &str) -> Value {
        loop {
            let message = self.got.recv_timeout(WAIT).unwrap_or_else(|_| panic!("no {method}"));
            if message["method"] == method {
                return message;
            }
        }
    }

    fn write(&self, message: &Value) {
        use std::io::Write;
        (&self.out).write_all(&transport::encode(message)).unwrap();
    }

    fn answer(&self, to: &Value, result: Value) {
        self.write(&json!({ "jsonrpc": "2.0", "id": to["id"], "result": result }));
    }

    fn problems(&self, path: &Path, all: Value) {
        let uri = convert::uri_from_path(path).unwrap();
        let params = json!({ "uri": uri, "diagnostics": all });
        self.write(&json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": params }));
    }
}

fn helped(engine: &Made, id: i64) -> Helped {
    let mut out = Helped::default();
    unsafe { engine_help(engine.0, id, &mut out) };
    out
}

/// Waits until what the server says has arrived.
#[track_caller]
fn until(engine: &Made, id: i64, what: impl Fn(&Helped) -> bool) -> Helped {
    let start = std::time::Instant::now();
    while start.elapsed() < WAIT {
        unsafe { engine_poll(engine.0) };
        let now = helped(engine, id);
        if what(&now) {
            return now;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("it did not come: {:?}", helped(engine, id));
}

fn range(line: u32, from: u32, to: u32) -> Value {
    json!({ "start": { "line": line, "character": from }, "end": { "line": line, "character": to } })
}

fn names(engine: &Made, id: i64) -> Vec<String> {
    let all = 0..helped(engine, id).count;
    all.map(|i| read(unsafe { engine_suggestion(engine.0, id, i) }).split('\t').nth(3).unwrap().to_owned()).collect()
}

fn all_text(engine: &Made, id: i64) -> String {
    read(unsafe { engine_lines(engine.0, id, 0, 1000, 1000) })
}

fn type_in(engine: &Made, id: i64, text: &str) {
    for letter in text.chars() {
        unsafe { engine_type(engine.0, id, c(&letter.to_string()).as_ptr()) };
    }
}

fn problem(engine: &Made, id: i64, line: i64, byte: i64) -> String {
    read(unsafe { engine_problem(engine.0, id, line, byte) })
}

#[test]
fn problems_stay_at_their_words_until_there_are_new_ones() {
    let (e, id, path) = open("problems.rs", "fn é() {\n    bad(😀, worse);\n}\n\nlast\n");
    let fake = Fake::new(&e, json!({ "textDocumentSync": 2 }));
    assert_eq!(fake.next("textDocument/didOpen")["params"]["textDocument"]["languageId"], "rust");
    assert_eq!(until(&e, id, |h| h.state == state::READY).errors, 0);
    // The server counts as UTF-16 does.
    fake.problems(
        &path,
        json!([
            { "range": range(1, 12, 17), "severity": 1, "message": "worse is unknown\nmore about it" },
            { "range": range(1, 4, 7), "severity": 2, "message": "bad is not good" },
            { "range": range(4, 4, 4), "severity": 3, "message": "the end" },
            { "range": range(0, 0, 2), "severity": 4, "message": "only a hint" },
        ]),
    );
    let h = until(&e, id, |h| h.errors > 0);
    assert_eq!((h.errors, h.warnings), (1, 1));
    let marks = |e: &Made| -> Vec<(i32, i32, i32, i32)> {
        let all = shown(e, id, 0, 10, 2000).2;
        all.iter().filter(|m| m.kind >= 3).map(|m| (m.row, m.start, m.end, m.kind)).collect()
    };
    assert_eq!(marks(&e), [(1, 4, 7, 4), (1, 14, 19, 3), (4, 4, 4, 5)]);
    assert_eq!(problem(&e, id, 1, 15), "1worse is unknown\nmore about it");
    assert_eq!(problem(&e, id, 1, 4), "2bad is not good");
    assert_eq!(problem(&e, id, 1, 10), "");
    unsafe {
        // The line tells its worst one behind it, in its last row.
        let mut out: Shown = std::mem::zeroed();
        engine_show(e.0, id, 0, 10, 2000, &mut out);
        let rows = std::slice::from_raw_parts(out.rows, out.row_count as usize);
        assert_eq!(rows.iter().map(|r| r.note).collect::<Vec<_>>(), [0, 1, 0, 0, 0, 0]);
        assert_eq!(read(out.notes), "worse is unknown\n");
        // What is typed before one moves it, and behind it does not make it longer.
        engine_point(e.0, id, 0, 0, 0);
        engine_do(e.0, id, command::NEW_LINE, false, 0);
        engine_point(e.0, id, 2, 4, 0);
        type_in(&e, id, "x");
        engine_point(e.0, id, 2, 8, 0);
        type_in(&e, id, "y");
        assert_eq!(marks(&e), [(2, 5, 8, 4), (2, 16, 21, 3), (5, 4, 4, 5)]);
        // In the middle of one it does, and one whose words are deleted is gone.
        engine_point(e.0, id, 2, 18, 0);
        type_in(&e, id, "é");
        engine_point(e.0, id, 2, 4, 0);
        engine_point(e.0, id, 2, 9, 1);
        engine_do(e.0, id, command::BACK, false, 0);
        assert_eq!(marks(&e), [(2, 11, 18, 3), (5, 4, 4, 5)]);
        // From one to the next, and around.
        engine_point(e.0, id, 0, 0, 0);
        let mut at = Vec::new();
        for forward in [true, true, true, false] {
            assert!(engine_next_problem(e.0, id, forward));
            at.push((state(&e, id).line, state(&e, id).byte));
        }
        assert_eq!(at, [(2, 11), (5, 4), (2, 11), (5, 4)]);
        fake.next("textDocument/didChange");
        fake.problems(&path, json!([]));
        until(&e, id, |h| h.errors == 0);
        assert!(marks(&e).is_empty() && !engine_next_problem(e.0, id, true));
    }
}

#[test]
fn problems_that_the_server_tells_when_it_is_asked() {
    let (e, id, _) = open("pulled.rs", "bad\n");
    let fake = Fake::new(
        &e,
        json!({ "diagnosticProvider": { "interFileDependencies": true, "workspaceDiagnostics": false } }),
    );
    let item = json!({ "range": range(0, 0, 3), "message": "no" });
    fake.answer(&fake.next("textDocument/diagnostic"), json!({ "kind": "full", "items": [item] }));
    until(&e, id, |h| h.errors == 1);
    type_in(&e, id, "x");
    fake.answer(&fake.next("textDocument/diagnostic"), json!({ "kind": "full", "items": [] }));
    until(&e, id, |h| h.errors == 0);
}

#[test]
fn suggestions_fit_what_is_typed_and_bring_their_imports() {
    let (e, id, path) = open("suggest.rs", "fn main() {\n    \n}\n");
    let can = json!({ "completionProvider": { "triggerCharacters": [".", ":"], "resolveProvider": true }, "textDocumentSync": 2 });
    let fake = Fake::new(&e, can);
    until(&e, id, |h| h.state == state::READY);
    assert_eq!(read(unsafe { engine_help_text(e.0, id, about::TRIGGERS) }), ".:");
    unsafe {
        engine_point(e.0, id, 1, 4, 0);
        type_in(&e, id, "H");
        engine_suggest(e.0, id, c("").as_ptr());
        let first = fake.next("textDocument/completion");
        assert_eq!(first["params"]["position"], json!({ "line": 1, "character": 5 }));
        // A second question before the first answer: only that one counts.
        type_in(&e, id, "a");
        engine_suggest(e.0, id, c("").as_ptr());
        let second = fake.next("textDocument/completion");
        fake.answer(&first, json!([{ "label": "Hag" }]));
        let map = json!({
            "label": "HashMap", "kind": 22, "sortText": "2", "labelDetails": { "description": "std::collections" },
            "textEdit": { "range": range(1, 4, 6), "newText": "HashMap" }, "commitCharacters": [":"],
        });
        let all = json!([{ "label": "Hash", "kind": 8, "sortText": "3", "deprecated": true }, map, { "label": "hat", "sortText": "1" }, { "label": "other" }]);
        fake.answer(&second, json!({ "isIncomplete": false, "items": all }));
        let h = until(&e, id, |h| h.open && !h.waiting);
        assert_eq!((h.chosen, h.word, h.empty), (0, 2, false));
        assert_eq!(names(&e, id), ["hat", "HashMap", "Hash"]);
        assert_eq!(read(engine_suggestion(e.0, id, 2)), "8\t1\t\tHash\t\t");
        assert_eq!(read(engine_suggestion(e.0, id, 1)), "22\t0\t\tHashMap\t\tstd::collections");
        // What somebody chose stays chosen while more is typed.
        engine_choose(e.0, id, 1);
        type_in(&e, id, "s");
        assert_eq!((names(&e, id), helped(&e, id).chosen), (vec!["HashMap".to_owned(), "Hash".to_owned()], 0));
        // The server tells more about it.
        let asked = loop {
            let asked = fake.next("completionItem/resolve");
            if asked["params"]["label"] == "HashMap" {
                break asked;
            }
        };
        let mut told = map.clone();
        told["documentation"] = json!({ "kind": "markdown", "value": "A **map**." });
        told["detail"] = json!("struct");
        fake.answer(&asked, told);
        until(&e, id, |_| !read(engine_help_text(e.0, id, about::CHOSEN)).starts_with("std"));
        assert_eq!(read(engine_help_text(e.0, id, about::CHOSEN)), "struct\nA **map**.");
        // `.` is for the text, and `:` takes it.
        assert!(!engine_accept(e.0, id, c(".").as_ptr()));
        assert!(engine_accept(e.0, id, c(":").as_ptr()));
        assert_eq!(all_text(&e, id), "fn main() {\n    HashMap:\n}\n");
        assert_eq!(state(&e, id).byte, 12);
        assert!(!helped(&e, id).open && !engine_accept(e.0, id, c("").as_ptr()));

        // One that is taken before the server told more gets its import later, as one step to undo.
        engine_suggest(e.0, id, c(":").as_ptr());
        let asked = fake.next("textDocument/completion");
        assert_eq!(asked["params"]["context"], json!({ "triggerKind": 2, "triggerCharacter": ":" }));
        let new = json!({ "label": "new()", "insertText": "new(${1:size})$0", "insertTextFormat": 2 });
        fake.answer(&asked, json!([new]));
        until(&e, id, |h| h.count == 1);
        assert!(engine_accept(e.0, id, c("").as_ptr()));
        assert_eq!(read(engine_selected(e.0, id)), "size");
        let mut told = new.clone();
        told["additionalTextEdits"] = json!([{ "range": range(0, 0, 0), "newText": "use x;\n" }]);
        // Once for the list, and once as it was taken.
        for _ in 0..2 {
            let asked = fake.next("completionItem/resolve");
            assert_eq!(asked["params"]["label"], "new()");
            fake.answer(&asked, told.clone());
        }
        until(&e, id, |_| state(&e, id).line == 2);
        assert_eq!(all_text(&e, id), "use x;\nfn main() {\n    HashMap:new(size)\n}\n");
        assert_eq!(read(engine_selected(e.0, id)), "size");

        // The list closes when the cursor leaves the word, and when nothing fits.
        for leave in [command::LEFT, command::NEW_LINE] {
            engine_do(e.0, id, command::FINISH, false, 0);
            type_in(&e, id, " ab");
            engine_suggest(e.0, id, c("").as_ptr());
            fake.answer(&fake.next("textDocument/completion"), json!([{ "label": "abc" }]));
            until(&e, id, |h| h.count == 1);
            for _ in 0..3 {
                engine_do(e.0, id, leave, false, 0);
            }
            assert!(!helped(&e, id).open);
        }
        assert!(engine_save(e.0, id, c("").as_ptr()));
        let saved = fake.next("textDocument/didSave");
        assert_eq!(saved["params"]["textDocument"]["uri"], json!(convert::uri_from_path(&path).unwrap()));
    }
}

#[test]
fn without_a_server_the_words_of_the_file_are_suggested() {
    let (e, id, _) = open("words.hc", "parser parsed parser\n\n");
    unsafe {
        engine_point(e.0, id, 1, 0, 0);
        type_in(&e, id, "pars");
        assert_eq!((helped(&e, id).state, helped(&e, id).word), (state::NONE, 4));
        engine_suggest(e.0, id, c("").as_ptr());
        until(&e, id, |h| h.count == 2);
        assert_eq!(names(&e, id), ["parser", "parsed"]);
        engine_choose(e.0, id, 1);
        assert!(engine_accept(e.0, id, c("").as_ptr()));
        assert_eq!(all_text(&e, id), "parser parsed parser\nparsed\n");
        engine_suggest(e.0, id, c("").as_ptr());
        engine_dismiss(e.0, id);
        // What was asked for before it was closed does not open it again.
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!until(&e, id, |_| true).open);
        engine_help(std::ptr::null_mut(), id, &mut Helped::default());
        engine_choose(e.0, 99, -1);
        assert_eq!(read(engine_suggestion(e.0, id, -1)), "");
        assert_eq!(read(engine_help_text(e.0, id, 77)), "");
    }
}

#[test]
fn a_server_that_is_gone_is_started_again_and_then_not_any_more() {
    let (e, id, path) = open("gone.rs", "bad\n");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let command = format!("rust=tcp://{}", listener.local_addr().unwrap());
    unsafe { engine_serve(e.0, c("").as_ptr(), c(&command).as_ptr(), false) };
    for i in 0..3 {
        use std::io::Write;
        let mut read = std::io::BufReader::new(listener.accept().unwrap().0);
        let start = transport::read_message(&mut read).unwrap().unwrap();
        let answer = json!({ "jsonrpc": "2.0", "id": start["id"], "result": { "capabilities": {} } });
        read.get_mut().write_all(&transport::encode(&answer)).unwrap();
        let uri = convert::uri_from_path(&path).unwrap();
        let params = json!({ "uri": uri, "diagnostics": [{ "range": range(0, 0, 3), "message": format!("no {i}") }] });
        // The text is there before its problems are told.
        while transport::read_message(&mut read).unwrap().unwrap()["method"] != "textDocument/didOpen" {}
        let told = json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": params });
        read.get_mut().write_all(&transport::encode(&told)).unwrap();
        until(&e, id, |_| problem(&e, id, 0, 1) == format!("1no {i}"));
    }
    let h = until(&e, id, |h| h.state == state::STOPPED);
    assert!(read(unsafe { engine_help_text(e.0, id, about::SERVER) }).contains("stopped"));
    until(&e, id, |h| h.errors == 0);
    assert!(!h.open);
}

#[test]
fn old_requests_for_words_do_not_hold_up_the_new_one() {
    let (e, id, _) = open("many_words.xyz", &"alpha beta gamma delta epsilon zeta\n".repeat(60_000));
    let start = std::time::Instant::now();
    unsafe { engine_suggest(e.0, id, c("").as_ptr()) };
    until(&e, id, |h| !h.waiting);
    let one = start.elapsed();
    let start = std::time::Instant::now();
    type_in(&e, id, "al");
    for _ in 0..200 {
        unsafe { engine_suggest(e.0, id, c("").as_ptr()) };
    }
    until(&e, id, |h| h.count > 0 && !h.waiting);
    // To look for each of them would take 200 times as long as for one, and other tests run beside this one.
    assert!(start.elapsed() < one * 100, "{:?} for 200, {one:?} for one", start.elapsed());
}

/// One test for all of it, as the files of settings and the theme are the same for the whole program.
#[test]
fn settings_themes_and_words_are_those_of_coiman() {
    let _alone = SHARED.write().unwrap_or_else(|e| e.into_inner());
    frame::engine_keep_apart();
    let (e, id, path) = open_in("frame.rs", "fn a() {}\n", None);
    let folder = path.parent().unwrap().join("frame");
    std::fs::create_dir_all(folder.join(".coiman")).unwrap();
    let at = c(folder.to_str().unwrap());
    let load =
        || -> Value { serde_json::from_str(&read(unsafe { frame::engine_settings(e.0, at.as_ptr()) })).unwrap() };
    let set = |scope: i32, table: &str, key: &str, value: &str| unsafe {
        frame::engine_set(e.0, at.as_ptr(), scope, c(table).as_ptr(), c(key).as_ptr(), c(value).as_ptr())
    };
    // Not the language of whoever runs this.
    assert!(set(0, "workbench", "language", "\"en\""));
    assert!(set(0, "workbench", "color_theme", "\"Coiman Dark\""));
    let first = load();
    assert_eq!(first["values"]["editor"]["tab_size"], 4);
    assert_eq!((&first["look"]["name"], &first["look"]["dark"]), (&json!("Coiman Dark"), &json!(true)));
    assert_eq!(first["problems"], json!([]));
    let dark = first["look"]["back"].clone();

    // A theme, and what Tab writes, as the file says it.
    assert!(set(0, "workbench", "color_theme", "\"Coiman Light\""));
    assert!(set(0, "editor", "tab_size", "2"));
    let now = load();
    assert_eq!((&now["look"]["name"], &now["look"]["dark"]), (&json!("Coiman Light"), &json!(false)));
    assert_ne!(now["look"]["back"], dark);
    assert_eq!(now["user"]["editor"]["tab_size"], 2);
    unsafe {
        engine_do(e.0, id, command::START, false, 0);
        engine_do(e.0, id, command::TAB, false, 0);
    }
    assert!(shown(&e, id, 0, 1, 100).0.starts_with("  fn a"));

    // The folder's own settings count once somebody trusts it.
    assert!(set(1, "editor", "tab_size", "8"));
    let now = load();
    assert_eq!((&now["values"]["editor"]["tab_size"], &now["trusted"]), (&json!(2), &json!(false)));
    assert!(unsafe { frame::engine_trust_folder(e.0, at.as_ptr()) });
    assert_eq!(load()["values"]["editor"]["tab_size"], 8);
    assert!(set(2, "editor", "tab_size", "3"));
    assert_eq!(load()["values"]["editor"]["tab_size"], 3);
    assert!(set(2, "editor", "tab_size", "") && set(1, "editor", "tab_size", ""));
    assert_eq!(load()["values"]["editor"]["tab_size"], 2);

    // What is wrong in a file is said, and the rest counts.
    let file = load()["user_file"].as_str().unwrap().to_owned();
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.clone() + "\n[editor.nonsense]\nx = 1\n").unwrap();
    assert!(load()["problems"][0].as_str().unwrap().contains("nonsense"));
    std::fs::write(&file, "[editor\n").unwrap();
    assert_eq!(
        (load()["problems"].as_array().unwrap().len(), load()["values"]["editor"]["tab_size"].clone()),
        (1, json!(4))
    );
    std::fs::write(&file, text).unwrap();

    // Themes can be looked at without a change of the settings.
    let look = |name: &str| -> Value {
        serde_json::from_str(&read(unsafe { frame::engine_look(e.0, c(name).as_ptr()) })).unwrap()
    };
    let themes = read(unsafe { frame::engine_themes(e.0) });
    assert!(themes.lines().count() > 6 && themes.lines().any(|t| t == "Olive Console"));
    for name in themes.lines() {
        assert_eq!(look(name)["name"], name);
    }
    assert_eq!(look("")["name"], "Coiman Light");
    assert_eq!(read(unsafe { engine_error(e.0) }), "");
    look("No such theme");
    assert!(read(unsafe { engine_error(e.0) }).contains("No such theme"));

    // Words of the language, forms for numbers, and the side that it is read from.
    let word = |text: &str| read(unsafe { frame::engine_word(c(text).as_ptr()) });
    assert_eq!(word("Open File..."), "Open File...");
    assert!(set(0, "workbench", "language", "\"pt-PT\""));
    assert_eq!((&load()["language"], word("Open File...").as_str()), (&json!("pt-PT"), "Abrir ficheiro..."));
    assert_eq!(word("nobody wrote this"), "nobody wrote this");
    assert!(set(0, "workbench", "language", "\"he\""));
    assert_eq!(load()["from_right"], true);
    assert!(read(frame::engine_languages()).contains("pt-PT\tPortuguês (Portugal)"));
    for key in ["language", "color_theme"] {
        assert!(set(0, "workbench", key, if key == "language" { "\"en\"" } else { "" }));
    }
    load();
}

#[test]
fn commands_have_their_names_and_are_found_by_letters() {
    let _shared = calm();
    let all = read(frame::engine_commands());
    assert!(all.lines().any(|l| l == "workbench.action.files.save\tFile: Save"));
    let id = |text: &str| read(unsafe { frame::engine_command(c(text).as_ptr()) });
    assert_eq!((id("rustCode.openLog").as_str(), id("no.such").as_str()), ("coiman.openLog", ""));
    let rank = |names: &str, query: &str| read(unsafe { frame::engine_rank(c(names).as_ptr(), c(query).as_ptr()) });
    assert_eq!(rank("Go to é\nGit: Commit\nFold", "git"), "1 0 1 2");
    // Places are bytes.
    assert_eq!(rank("é: ab", "ab"), "0 4 5");
    assert_eq!(rank("a\nb", "").lines().count(), 2);
    assert_eq!(rank("a", "zz"), "");
}

#[test]
fn files_of_a_folder_are_found() {
    let (e, _, path) = open("files.txt", "");
    let folder = path.parent().unwrap().join("files");
    std::fs::create_dir_all(folder.join("src")).unwrap();
    for (name, text) in [(".gitignore", "no.txt\n"), ("no.txt", ""), ("src/main.rs", ""), ("other.md", "")] {
        std::fs::write(folder.join(name), text).unwrap();
    }
    let at = c(folder.to_str().unwrap());
    let find = |query: &str| loop {
        let found = read(unsafe { frame::engine_files(e.0, at.as_ptr(), c(query).as_ptr(), 50, false) });
        if let Some(rest) = found.strip_prefix("0") {
            return rest.trim_start().to_owned();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let until = |query: &str, want: &str| {
        (0..400).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            find(query) == want
        })
    };
    assert!(until("main", &format!("src{0}main.rs\t4 5 6 7", std::path::MAIN_SEPARATOR)), "{}", find("main"));
    assert!(until("no.t", ""));
    assert!(until("other", "other.md\t0 1 2 3 4"));
}

#[test]
fn line_commands_are_those_of_coiman() {
    let (e, id, _) = open("lines.rs", "b\na\nlet x = (1);\n");
    let run = |name: &str| unsafe { frame::engine_edit(e.0, id, c(name).as_ptr()) };
    let text = || shown(&e, id, 0, 9, 100).0;
    assert!(run("editor.action.moveLinesDownAction"));
    assert!(text().starts_with("a\nb\n"));
    assert!(run("editor.action.commentLine"));
    assert!(text().starts_with("a\n// b\n"), "{}", text());
    assert!(run("editor.action.deleteLines"));
    assert!(text().starts_with("a\nlet x"));
    assert!(run("editor.action.transformToUppercase"));
    unsafe { engine_point(e.0, id, 1, 8, 0) };
    assert!(run("editor.action.jumpToBracket"));
    assert_eq!(state(&e, id).byte, 10);
    assert!(!run("workbench.action.files.save") && !run("nonsense"));
    assert!(!unsafe { frame::engine_edit(e.0, 99, c("editor.action.deleteLines").as_ptr()) });
}

#[test]
fn fonts_are_found_in_the_background() {
    let (e, _, _) = open("fonts.txt", "");
    unsafe { frame::engine_fonts(e.0, c("no such font").as_ptr()) };
    let mut found = String::new();
    for _ in 0..2000 {
        found = read(unsafe { frame::engine_fonts_found(e.0) });
        if !found.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let found: Value = serde_json::from_str(&found).unwrap();
    assert!(found["file"].is_null() && found["families"].is_array());
    assert_eq!(read(unsafe { frame::engine_fonts_found(e.0) }), "");
}

/// A new folder with these files.
fn project(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("cm-app-engine-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

/// Asks until there is an answer.
fn soon<T>(mut ask: impl FnMut() -> Option<T>) -> T {
    for _ in 0..1000 {
        if let Some(found) = ask() {
            return found;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("nothing came in ten seconds");
}

fn files_do(engine: &Made, job: &Value) -> Value {
    unsafe {
        assert!(engine_files_do(engine.0, c(&job.to_string()).as_ptr()), "{}", read(engine_error(engine.0)));
        soon(|| {
            Some(read(engine_files_done(engine.0))).filter(|t| !t.is_empty()).map(|t| serde_json::from_str(&t).unwrap())
        })
    }
}

use crate::project::*;

#[test]
fn files_move_with_their_texts_and_back() {
    let root = project("move", &[("a/one.rs", "fn a() {}\n"), ("b/x", "")]);
    let engine = Made(engine_new(None), Some(calm()));
    let at = |p: &str| root.join(p).display().to_string();
    unsafe {
        let id = engine_open(engine.0, c(&at("a/one.rs")).as_ptr());
        engine_type(engine.0, id, c("// ").as_ptr());
        let done = files_do(&engine, &json!({ "do": "move", "pairs": [[at("a"), at("b/a")]] }));
        assert_eq!((done["moved"].as_array().unwrap().len(), &done["failed"]), (1, &json!([])), "{done}");
        // The text went along with its folder, and is saved there.
        assert_eq!(read(engine_path(engine.0, id)), at("b/a/one.rs"));
        assert!(engine_save(engine.0, id, std::ptr::null()));
        assert!(!root.join("a").exists() && std::fs::read_to_string(at("b/a/one.rs")).unwrap().starts_with("// fn"));
        let done = files_do(&engine, &json!({ "do": "undo" }));
        assert_eq!(read(engine_path(engine.0, id)), at("a/one.rs"), "{done}");
        // There is nothing else to undo, but to do again.
        assert!(!engine_files_do(engine.0, c(r#"{"do":"undo"}"#).as_ptr()));
        assert_eq!(read(engine_error(engine.0)), "No move, rename or delete to undo");
        assert!(read(engine_redo_deletes(engine.0)).is_empty());
        files_do(&engine, &json!({ "do": "redo" }));
        assert!(root.join("b/a/one.rs").exists());
        // What is there already stays as it is.
        let done = files_do(&engine, &json!({ "do": "copy", "pairs": [[at("b/a"), at("c")], [at("b/x"), at("c")]] }));
        assert_eq!((&done["made"], done["failed"].as_array().unwrap().len()), (&json!([at("c")]), 1), "{done}");
        assert!(root.join("c/one.rs").exists() && root.join("b/a/one.rs").exists());
        let done = files_do(&engine, &json!({ "do": "delete", "paths": [at("c"), at("nothing"), "no/absolute/path"] }));
        assert_eq!((&done["gone"], done["failed"].as_array().unwrap().len()), (&json!([at("c")]), 1), "{done}");
        assert!(!engine_files_do(engine.0, c("nonsense").as_ptr()) && !engine_files_do(engine.0, std::ptr::null()));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn the_recycle_bin_gives_back() {
    let root = project("bin", &[("gone/one.txt", "1"), ("stays.txt", "2")]);
    let engine = Made(engine_new(None), Some(calm()));
    let gone = root.join("gone").display().to_string();
    let done = files_do(&engine, &json!({ "do": "bin", "paths": [gone] }));
    assert_eq!((&done["gone"], root.join("gone").exists()), (&json!([gone]), false), "{done}");
    let done = files_do(&engine, &json!({ "do": "undo" }));
    assert_eq!(
        (&done["made"], std::fs::read_to_string(root.join("gone/one.txt")).unwrap()),
        (&json!([gone]), "1".into())
    );
    assert_eq!(done["label"], "delete of gone");
    assert_eq!(read(unsafe { engine_redo_deletes(engine.0) }), gone);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn texts_follow_the_disk() {
    let root = project("disk", &[("a.txt", "one\n"), ("sub/b.txt", "b\n")]);
    let engine = Made(engine_new(None), Some(calm()));
    let file = root.join("a.txt");
    let changes = |least: i32| soon(|| Some(unsafe { engine_changes(engine.0) }).filter(|n| *n >= least));
    unsafe {
        engine_watch(engine.0, c(root.to_str().unwrap()).as_ptr());
        engine_watch_folders(engine.0, c(root.join("sub").to_str().unwrap()).as_ptr());
        let id = engine_open(engine.0, c(file.to_str().unwrap()).as_ptr());
        // The thread that adds watches needs a moment.
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::fs::write(&file, "two\nlines\n").unwrap();
        soon(|| {
            engine_changes(engine.0);
            (state(&engine, id).lines == 3).then_some(())
        });
        assert_eq!((engine_disk(engine.0, id), state(&engine, id).changed), (0, false));
        // One that has changes of its own keeps them until somebody says what counts.
        engine_type(engine.0, id, c("mine ").as_ptr());
        std::fs::write(&file, "theirs\n").unwrap();
        soon(|| {
            engine_changes(engine.0);
            (engine_disk(engine.0, id) == 1).then_some(())
        });
        assert!(engine_settle(engine.0, id, false) && engine_save(engine.0, id, std::ptr::null()));
        assert!(std::fs::read_to_string(&file).unwrap().contains("mine "));
        engine_type(engine.0, id, c("more").as_ptr());
        std::fs::write(&file, "theirs\n").unwrap();
        soon(|| {
            engine_changes(engine.0);
            (engine_disk(engine.0, id) == 1).then_some(())
        });
        assert!(engine_settle(engine.0, id, true));
        assert_eq!((state(&engine, id).lines, engine_disk(engine.0, id)), (2, 0));
        // A new file in a folder of the folder.
        std::fs::write(root.join("sub/new.txt"), "").unwrap();
        changes(2);
        std::fs::remove_file(&file).unwrap();
        soon(|| {
            engine_changes(engine.0);
            (engine_disk(engine.0, id) == 2).then_some(())
        });
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn search_and_replace_in_all_files() {
    let text = "\tlet é = needle(needle);\nno\n";
    let root = project(
        "search",
        &[("a.rs", text), ("b/c.md", "needle\n"), ("no.txt", "x\n"), (".gitignore", "out\n"), ("out/o.rs", "needle")],
    );
    let engine = Made(engine_new(None), Some(calm()));
    let folder = c(root.to_str().unwrap());
    let search = |query: &Value| {
        unsafe { engine_search(engine.0, folder.as_ptr(), c(&query.to_string()).as_ptr()) };
        let mut all = String::new();
        soon(|| {
            all += &read(unsafe { engine_search_news(engine.0, 1) });
            all.lines().any(|l| l.starts_with('D') || l.starts_with('E')).then_some(())
        });
        let mut lines: Vec<String> = all.lines().filter(|l| *l != "+").map(str::to_owned).collect();
        lines.sort();
        lines
    };
    let query = json!({ "text": "needle", "match_case": true });
    let found = search(&query);
    let a = format!("F\t{}", root.join("a.rs").display());
    assert_eq!(found[0], "D\t4\t0", "{found:?}");
    assert!(
        found.contains(&a) && found.contains(&"M\t1\t9\t15\t9-15,16-22\tlet é = needle(needle);".to_owned()),
        "{found:?}"
    );
    assert_eq!(found.len(), 5);
    assert!(search(&json!({ "text": "(", "regex": true })).iter().any(|l| l.starts_with("E\t")));
    unsafe {
        let id = engine_open(engine.0, c(root.join("a.rs").to_str().unwrap()).as_ptr());
        engine_select(engine.0, id, 0, 9, 15);
        assert_eq!(read(engine_selected(engine.0, id)), "needle");
        engine_select(engine.0, id, 90, -5, 999);
        // Files that are open are changed in their texts, and the others on the disk.
        let paths: Vec<String> = ["a.rs", "b/c.md"].iter().map(|p| root.join(p).display().to_string()).collect();
        let done = files_do(&engine, &json!({ "do": "replace", "paths": paths, "query": query, "with": "pin" }));
        assert_eq!((&done["count"], &done["files"]), (&json!(1), &json!(1)), "{done}");
        assert_eq!(std::fs::read_to_string(root.join("b/c.md")).unwrap(), "pin\n");
        assert_eq!(engine_replace(engine.0, id, c(&query.to_string()).as_ptr(), c("pin").as_ptr()), 2);
        assert_eq!(std::fs::read_to_string(root.join("a.rs")).unwrap(), text);
        assert!(state(&engine, id).changed);
        assert_eq!(engine_replace(engine.0, 7, c("{}").as_ptr(), c("").as_ptr()), -1);
        // The files for the filter of the tree: without those that Git leaves out.
        let filter = |q: &str| read(engine_filter(engine.0, folder.as_ptr(), c(q).as_ptr(), 300));
        soon(|| filter("").lines().next().unwrap().ends_with("\t0").then_some(()));
        assert_eq!(filter("c.md"), format!("1\t0\n{}", Path::new("b").join("c.md").display()));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn icons_and_new_files() {
    let _shared = calm();
    unsafe {
        let icon = |p: &str, kind| read(engine_icon(c(p).as_ptr(), kind, false));
        let svg = |name: &str| read(engine_svg(c(name).as_ptr()));
        assert!(svg(&icon("src/main.rs", 0)).contains("<svg"));
        assert!(svg("no such icon").is_empty() && !icon("x.unknown-ending", 0).is_empty());
        for kind in 1..=3 {
            let name = icon("src", kind);
            assert!(name.is_empty() || !svg(&name).is_empty());
        }
        assert!(engine_starts(c("a.rs").as_ptr(), c("fn main() {}\n").as_ptr()));
        assert!(
            !engine_starts(c("a.rs").as_ptr(), c("fn other() {}\n").as_ptr())
                && !engine_starts(std::ptr::null(), std::ptr::null())
        );
    }
    let all = read(engine_templates());
    assert!(
        all.lines().any(|l| l == "Java Class\tjava\t\t")
            && all.lines().any(|l| l == "package.json\tjson\t\tpackage.json"),
        "{all}"
    );
}

#[cfg(unix)]
mod terminals {
    use super::*;
    use crate::terminal::*;
    use coiman_core::project::trust;

    fn shell(e: &Made, folder: &std::path::Path) -> i64 {
        let id = unsafe {
            engine_terminal_start(
                e.0,
                c(folder.to_str().unwrap()).as_ptr(),
                c("sh -c \"PS1='> ' exec sh -i\"").as_ptr(),
            )
        };
        assert!(id > 0, "{}", read(unsafe { engine_error(e.0) }));
        id
    }

    fn rows(e: &Made, id: i64) -> String {
        read(unsafe { engine_terminal_rows(e.0, id) })
    }

    fn until(e: &Made, what: impl Fn() -> bool) {
        let start = std::time::Instant::now();
        while !what() {
            unsafe { engine_terminal_poll(e.0) };
            assert!(start.elapsed().as_secs() < 20, "nothing came: {}", rows(e, 1));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn enter(e: &Made, id: i64, text: &str) {
        unsafe {
            engine_terminal_type(e.0, id, c(text).as_ptr());
            assert!(engine_terminal_key(e.0, id, c("Enter").as_ptr(), 0));
        }
    }

    struct Seen {
        pieces: Vec<(Piece, String)>,
        spans: Vec<Span>,
        stretches: Vec<Stretch>,
        screen: Screen,
    }

    fn seen(e: &Made, id: i64) -> Seen {
        let mut out = std::mem::MaybeUninit::<Screen>::uninit();
        unsafe {
            assert!(engine_terminal_show(e.0, id, out.as_mut_ptr()));
            let screen = out.assume_init();
            let of = |n: i64| n as usize;
            let pieces = std::slice::from_raw_parts(screen.pieces, of(screen.piece_count)).to_vec();
            let text = read(screen.text);
            assert_eq!(text.split('\n').count(), pieces.len().max(1));
            Seen {
                pieces: pieces.into_iter().zip(text.split('\n').map(str::to_owned)).collect(),
                spans: std::slice::from_raw_parts(screen.spans, of(screen.span_count)).to_vec(),
                stretches: std::slice::from_raw_parts(screen.stretches, of(screen.stretch_count)).to_vec(),
                screen,
            }
        }
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("cm-app-engine-{}", std::process::id())).join(name);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_shell_answers_and_goes() {
        let e = Made(engine_new(None), Some(calm()));
        let folder = temp("shell");
        std::fs::write(folder.join("here.txt"), "a\nb\n").unwrap();
        let id = shell(&e, &folder);
        until(&e, || rows(&e, id).contains("> "));
        unsafe { engine_terminal_resize(e.0, id, 40, 6) };
        enter(&e, id, "printf 'x\\033[31mred\\033[0m \\033[44mback\\033[0m \\344\\275\\240!\\n'; pwd; echo here.txt:2");
        until(&e, || rows(&e, id).contains("here.txt:2\n> "));
        let s = seen(&e, id);
        assert_eq!((s.screen.columns, s.screen.rows), (40, 6));
        let (i, (at, text)) = s.pieces.iter().enumerate().find(|(_, p)| p.1.starts_with("xred")).unwrap();
        assert_eq!((at.column, text.as_str()), (0, "xred back"));
        let of: Vec<_> = s.spans.iter().filter(|p| p.row == i as i32).map(|p| (p.start, p.end)).collect();
        assert_eq!(of, [(0, 1), (1, 4), (5, 9)]);
        // A wide letter stands for itself, and the next one two columns behind it.
        assert_eq!((s.pieces[i + 1].0.column, s.pieces[i + 1].1.as_str()), (10, "你"));
        assert_eq!((s.pieces[i + 2].0.column, s.pieces[i + 2].1.as_str()), (12, "!"));
        assert!(s.stretches.iter().any(|b| (b.row, b.start, b.end, b.kind) == (at.row, 5, 9, 0)), "{:?}", s.stretches);
        assert!(s.screen.cursor > 0 && s.screen.cursor_column == 2);

        // What a file and its line lead to, and only where there is such a file.
        let row = s.pieces.iter().find(|p| p.1.starts_with("here.txt:2")).unwrap().0.row as i64;
        let link = |column: i64, row: i64| {
            read(unsafe { engine_terminal_link(e.0, id, column, row, c(folder.to_str().unwrap()).as_ptr()) })
        };
        let found: Value = serde_json::from_str(&link(3, row)).unwrap();
        assert!(found["file"].as_str().unwrap().ends_with("here.txt"));
        assert_eq!((&found["line"], &found["cells"][0]), (&json!(2), &json!([0, row])));
        assert_eq!(link(30, row), "");

        // Selecting, over what is drawn.
        unsafe {
            engine_terminal_select(e.0, id, 1, 2, row, false);
            assert!(read(engine_terminal_selected(e.0, id)).starts_with("here.txt"));
            assert!(seen(&e, id).stretches.iter().any(|b| b.kind == 3));
            engine_terminal_select(e.0, id, 5, 0, 0, false);
            assert_eq!(read(engine_terminal_selected(e.0, id)), "");
            engine_terminal_select(e.0, id, 4, 0, 0, false);
            assert!(read(engine_terminal_selected(e.0, id)).contains("xred back"));
        }

        // Scrolling, and back down with the next key.
        enter(&e, id, "i=0; while [ $i -lt 50 ]; do echo line$i; i=$((i+1)); done");
        until(&e, || rows(&e, id).contains("line49\n> "));
        assert_eq!(seen(&e, id).screen.scrolled, 0);
        unsafe { engine_terminal_scroll(e.0, id, 0, 10) };
        assert_eq!(seen(&e, id).screen.scrolled, 10);
        assert!(!rows(&e, id).contains("line49") && rows(&e, id).starts_with("-1\n"));
        unsafe {
            engine_terminal_scroll(e.0, id, 2, 3);
            assert_eq!(seen(&e, id).screen.scrolled, 3);
            // The latest match first, then those above.
            engine_terminal_find(e.0, id, c("line1").as_ptr(), true, 0);
            let s = seen(&e, id);
            assert_eq!((s.screen.matches, s.screen.current), (11, 10));
            assert!(s.stretches.iter().any(|b| b.kind == 5) && rows(&e, id).contains("line19"));
            engine_terminal_find(e.0, id, c("line1").as_ptr(), true, 1);
            assert_eq!(seen(&e, id).screen.current, 0);
            engine_terminal_find(e.0, id, c("").as_ptr(), true, 0);
            assert_eq!(seen(&e, id).screen.matches, 0);
            assert!(!engine_terminal_key(e.0, id, c("F35").as_ptr(), 0));
        }
        assert!(unsafe { CStr::from_ptr(engine_terminals(e.0)) }.to_str().unwrap().starts_with("1\t0\t0\t"));
        enter(&e, id, "exit");
        until(&e, || read(unsafe { engine_terminals(e.0) }).is_empty());
        assert_eq!(rows(&e, id), "-1");
    }

    #[test]
    fn pasting_asks_when_lines_would_run() {
        let e = Made(engine_new(None), Some(calm()));
        let id = shell(&e, &temp("paste"));
        // `cat` does not ask for pastes in brackets, as the shell can do.
        until(&e, || rows(&e, id).contains("> "));
        enter(&e, id, "cat");
        until(&e, || rows(&e, id).contains("> cat\n"));
        let paste = |text: &str, how: i32| read(unsafe { engine_terminal_paste(e.0, id, c(text).as_ptr(), how) });
        assert_eq!(paste("one", 0), "");
        let risk: Value = serde_json::from_str(&paste("two\nthr\u{200b}ee\n", 0)).unwrap();
        assert!(risk["lines"].as_i64().unwrap() >= 1 && risk["hidden"] == 1, "{risk}");
        assert_eq!(paste("two\nthr\u{200b}ee\n", 2), "");
        until(&e, || rows(&e, id).contains("onetwo\nthree\n"));
    }

    #[test]
    fn a_listener_hears_new_lines_once() {
        let e = Made(engine_new(None), Some(calm()));
        let id = shell(&e, &temp("news"));
        let news = || read(unsafe { engine_terminal_news(e.0, id) });
        until(&e, || rows(&e, id).contains("> "));
        news();
        for n in 0..3 {
            let command = format!("echo a{n}; echo b{n}");
            unsafe { engine_terminal_type(e.0, id, c(&command).as_ptr()) };
            // Somebody who types it sees it before it is sent.
            until(&e, || rows(&e, id).contains(&command));
            enter(&e, id, "");
            until(&e, || rows(&e, id).contains(&format!("b{n}\n> ")));
            assert_eq!(news(), format!("a{n}\nb{n}"));
            assert_eq!(news(), "");
        }
        enter(&e, id, "seq 1 100");
        until(&e, || rows(&e, id).contains("100\n> "));
        let all = news();
        assert!(all.starts_with("81\n") && all.ends_with("\n100"), "{all}");
    }

    #[test]
    fn files_run_where_somebody_trusts_the_folder() {
        let _alone = SHARED.write().unwrap_or_else(|e| e.into_inner());
        frame::engine_keep_apart();
        trust::enforce();
        let folder = temp("run");
        let at = c(folder.to_str().unwrap());
        std::fs::write(folder.join("a.sh"), "echo it ran; exit 3\n").unwrap();
        std::fs::write(folder.join("a.txt"), "no program\n").unwrap();
        let e = Made(engine_new(None), None);
        let run =
            |id: i64| -> Value { serde_json::from_str(&read(unsafe { engine_run(e.0, id, at.as_ptr()) })).unwrap() };
        let text = |name: &str| unsafe { engine_open(e.0, c(folder.join(name).to_str().unwrap()).as_ptr()) };
        assert!(run(-1)["why"].is_string());
        let (a, b, new) = (text("a.sh"), text("a.txt"), unsafe { engine_open(e.0, c("").as_ptr()) });
        assert!(run(a)["why"].as_str().unwrap().contains("Restricted"), "{}", run(a));
        trust::trust(&folder).unwrap();
        assert!(run(b)["why"].is_string() && run(new)["why"].is_string());
        for n in 1..3 {
            assert_eq!(run(a)["id"], n);
            // It stays with what it printed, and the next run takes its place.
            until(&e, || read(unsafe { engine_terminals(e.0) }).starts_with(&format!("{n}\t1\t1\t")));
            assert!(rows(&e, n).contains("it ran"));
            let all = read(unsafe { engine_terminals(e.0) });
            assert!(all.contains("a.sh") && all.contains('3') && all.lines().count() == 1, "{all}");
        }
        assert!(unsafe { engine_may_run(c("x.py").as_ptr()) && !engine_may_run(c("x.png").as_ptr()) });
    }
}
