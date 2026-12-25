//! Stack traces and `dbg!` in CM, called from Rust, with the functions of `coiman_core::launch::{stacktrace, dbgout}` that only read
//! text. Those of CM are in `src/library.cm`, as its C header has them. If CM panics, so does the call.

use std::ffi::c_void;
use std::sync::Once;

use coiman_core::launch::dbgout::{Entry, Removal};

#[repr(C)]
struct Text {
    ptr: *const u8,
    len: i64,
    owner: *mut c_void,
}

#[repr(C)]
struct List<T> {
    ptr: *const T,
    len: i64,
    owner: *mut c_void,
}

#[repr(C)]
struct OptionText {
    some: bool,
    value: Text,
}

#[repr(C)]
struct Handle {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn trace_frame(line: Text) -> List<OptionText>;
    fn trace_repair(text: Text, repaired: *mut i64) -> List<Text>;
    fn values_new() -> *mut Handle;
    fn values_feed(values: *mut Handle, line: Text);
    fn values_open(values: *const Handle) -> bool;
    fn values_found(values: *const Handle) -> List<Text>;
    fn dbg_remove(text: Text) -> *mut Handle;
    fn removal_skipped(r: *const Handle) -> i64;
    fn removal_places(r: *const Handle) -> List<i64>;
    fn removal_texts(r: *const Handle) -> List<Text>;
    #[allow(non_snake_case)]
    fn Values_free(values: *mut Handle);
    #[allow(non_snake_case)]
    fn Removal_free(r: *mut Handle);
    fn library_text_free(text: Text);
    fn library_list_String_free(list: List<Text>);
    fn library_list_option_String_free(list: List<OptionText>);
    fn library_list_Int_free(list: List<i64>);
    fn library_catch_panics();
    fn library_take_panic() -> Text;
}

fn given(text: &str) -> Text {
    Text { ptr: text.as_ptr(), len: text.len() as i64, owner: std::ptr::null_mut() }
}

/// SAFETY: `text` is from CM, and not freed yet.
unsafe fn shown(text: &Text) -> &str {
    if text.len == 0 {
        return "";
    }
    unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(text.ptr, text.len as usize)) }
}

/// SAFETY: `list` is from CM, and not freed yet.
unsafe fn items<T>(list: &List<T>) -> &[T] {
    if list.len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(list.ptr, list.len as usize) } }
}

/// Calls CM.
fn call<T>(f: impl FnOnce() -> T) -> T {
    static CATCH: Once = Once::new();
    // SAFETY: it needs nothing.
    CATCH.call_once(|| unsafe { library_catch_panics() });
    let found = f();
    // SAFETY: the text is copied before it is freed, once.
    let panic = unsafe {
        let text = library_take_panic();
        let copy = shown(&text).to_owned();
        library_text_free(text);
        copy
    };
    assert!(panic.is_empty(), "{panic}");
    found
}

/// SAFETY: `list` is from CM, and not freed yet. This frees it.
unsafe fn texts(list: List<Text>) -> Vec<String> {
    unsafe {
        let copy = items(&list).iter().map(|t| shown(t).to_owned()).collect();
        library_list_String_free(list);
        copy
    }
}

// SAFETY, for all of these: CM copies the texts that it gets, and what it gives is copied and then freed once.

/// `stacktrace::Frame`, but the language is not a text of the program.
#[derive(Debug, PartialEq, Eq)]
pub struct Frame {
    pub language: String,
    pub symbol: Option<String>,
    pub file: String,
    pub folder_hint: Option<String>,
    pub line: u32,
    pub column: Option<u32>,
}

pub fn parse_frame(line: &str) -> Option<Frame> {
    let list = call(|| unsafe { trace_frame(given(line)) });
    let copy: Vec<Option<String>> = unsafe {
        let copy = items(&list).iter().map(|t| t.some.then(|| shown(&t.value).to_owned())).collect();
        library_list_option_String_free(list);
        copy
    };
    let [language, symbol, file, folder_hint, line, column] = <[_; 6]>::try_from(copy).ok()?;
    Some(Frame {
        language: language?,
        symbol,
        file: file?,
        folder_hint,
        line: line?.parse().ok()?,
        column: column.and_then(|c| c.parse().ok()),
    })
}

pub fn repair(text: &str) -> (Vec<String>, usize) {
    let mut repaired = 0;
    let lines = call(|| unsafe { trace_repair(given(text), &mut repaired) });
    (unsafe { texts(lines) }, repaired as usize)
}

pub struct Parser(*mut Handle);

impl Default for Parser {
    fn default() -> Self {
        Self(call(|| unsafe { values_new() }))
    }
}

impl Drop for Parser {
    fn drop(&mut self) {
        // SAFETY: CM made it, and nothing uses it after this.
        unsafe { Values_free(self.0) }
    }
}

impl Parser {
    pub fn in_value(&self) -> bool {
        call(|| unsafe { values_open(self.0) })
    }

    pub fn feed(&mut self, line: &str) {
        call(|| unsafe { values_feed(self.0, given(line)) });
    }

    pub fn finish(self) -> Vec<Entry> {
        let mut found = unsafe { texts(call(|| values_found(self.0))) }.into_iter();
        let mut entries = Vec::with_capacity(found.len() / 5);
        while let (Some(file), Some(line), Some(column), Some(expr), Some(value)) =
            (found.next(), found.next(), found.next(), found.next(), found.next())
        {
            let number = |n: String| n.parse().expect("CM writes a number");
            entries.push(Entry { file, line: number(line), column: number(column), expr, value });
        }
        entries
    }
}

pub fn remove(text: &str) -> Removal {
    let r = call(|| unsafe { dbg_remove(given(text)) });
    unsafe {
        let skipped = removal_skipped(r) as usize;
        let list = call(|| removal_places(r));
        let places = items(&list).to_vec();
        library_list_Int_free(list);
        let new = texts(call(|| removal_texts(r)));
        Removal_free(r);
        let edits = places.chunks(2).zip(new).map(|(p, t)| (p[0] as usize, p[1] as usize, t)).collect();
        Removal { edits, skipped }
    }
}
