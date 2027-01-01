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
    let parts: Vec<&str> = spans.iter().map(|s| &lines[s.line as usize][s.start as usize..s.end as usize]).collect();
    for part in ["// é😀 x", "let", "\"ç\"", "// 1", "fn"] {
        assert!(parts.contains(&part), "{part}: {parts:?}");
    }
    // Lines are cut between letters, and so are their colors.
    for longest in 0..20 {
        let (text, spans, _) = shown(&e, id, 0, 2, longest);
        let lines: Vec<&str> = text.split('\n').collect();
        assert!(lines.iter().all(|l| l.len() <= longest as usize));
        for s in &spans {
            assert!(lines[s.line as usize].get(s.start as usize..s.end as usize).is_some(), "{longest}: {s:?}");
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
        let mark = |line, start, end, kind, more| Mark { line, start, end, kind, more };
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
        assert_eq!(shown(&e, id, 1, 1, 2000).2, [mark(1, 0, 0, 0, true)]);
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
        for what in -2..30 {
            engine_do(e.0, id, what, true, 3);
        }
        // Documents that are not there, no longer there, and no engine.
        engine_close(e.0, id);
        for (engine, id) in [(e.0, id), (e.0, -1), (e.0, 99), (e.0, i64::MIN), (std::ptr::null_mut(), 0)] {
            engine_type(engine, id, c("x").as_ptr());
            engine_paste(engine, id, std::ptr::null());
            engine_do(engine, id, 0, false, 0);
            engine_point(engine, id, 0, 0, 0);
            engine_next(engine, id, true);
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
