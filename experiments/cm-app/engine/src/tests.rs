//! The functions as C calls them, with what CM would never give too.

use super::*;

struct Made(*mut Engine);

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
    let folder = std::env::temp_dir().join(format!("cm-app-engine-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    std::fs::write(&path, text).unwrap();
    let engine = Made(engine_new(None));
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
    let e = Made(engine_new(None));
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
