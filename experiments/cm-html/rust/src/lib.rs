//! The help for HTML in CM, called from Rust, with the functions of `coiman_core::editor::auto_tags` and
//! `coiman_core::language::html_complete`. Those of CM are in `src/library.cm`, as its C header has them. If CM panics, so does the call.

use std::ffi::c_void;
use std::sync::Once;

use coiman_core::editor::auto_tags::{TagMode, Typed};
use coiman_core::language::html_complete::{Flavor, Kind};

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

unsafe extern "C" {
    fn html_matching_tag(mode: i64, text: Text, pos: i64) -> List<i64>;
    fn html_on_type(mode: i64, typed: Text, before: Text, after: Text, quotes: bool, cursor: *mut i64) -> OptionText;
    fn html_suggest(vue: bool, before: Text, back: *mut i64) -> List<Text>;
    fn library_text_free(text: Text);
    fn library_list_String_free(list: List<Text>);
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

fn number(mode: TagMode) -> i64 {
    match mode {
        TagMode::Off => 0,
        TagMode::Html => 1,
        TagMode::Xml => 2,
        TagMode::Jsx => 3,
    }
}

// SAFETY, for all of these: CM copies the texts that it gets, and what it gives is copied and then freed once.

pub fn matching_tag(mode: TagMode, text: &str, pos: usize) -> Option<[(usize, usize); 2]> {
    let list = call(|| unsafe { html_matching_tag(number(mode), given(text), pos as i64) });
    unsafe {
        let n: Vec<usize> = items(&list).iter().map(|n| *n as usize).collect();
        library_list_Int_free(list);
        (!n.is_empty()).then(|| [(n[0], n[1]), (n[2], n[3])])
    }
}

pub fn on_type(mode: TagMode, c: char, before: &str, after: &str, quotes: bool) -> Option<Typed> {
    let (mut cursor, mut one) = (0, [0; 4]);
    let typed = given(c.encode_utf8(&mut one));
    let found = call(|| unsafe { html_on_type(number(mode), typed, given(before), given(after), quotes, &mut cursor) });
    found.some.then(|| unsafe {
        let text = shown(&found.value).to_owned();
        library_text_free(found.value);
        Typed { text, cursor: cursor as usize }
    })
}

/// `html_complete::Suggestion`, but the detail is not a text of the program.
#[derive(Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub label: String,
    pub insert: String,
    pub detail: String,
    pub kind: Kind,
}

/// How many characters back the word starts, and what can take its place.
pub fn suggest(flavor: Flavor, before: &str) -> Option<(usize, Vec<Suggestion>)> {
    let mut back = 0;
    let list = call(|| unsafe { html_suggest(flavor == Flavor::Vue, given(before), &mut back) });
    unsafe {
        let text = |t: &Text| shown(t).to_owned();
        let kind = |t: &Text| match shown(t) {
            "0" => Kind::Element,
            "1" => Kind::Attribute,
            _ => Kind::Value,
        };
        let suggestion =
            |s: &[Text]| Suggestion { label: text(&s[0]), insert: text(&s[1]), detail: text(&s[2]), kind: kind(&s[3]) };
        let copy = items(&list).chunks(4).map(suggestion).collect();
        library_list_String_free(list);
        (back >= 0).then_some((back as usize, copy))
    }
}
