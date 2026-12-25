//! Emmet in CM, called from Rust. The functions are those of `src/library.cm`, as its C header has them.

use std::ffi::c_void;
use std::sync::Once;

use coiman_core::editor::emmet::{Expansion, Syntax};

#[repr(C)]
struct Text {
    ptr: *const u8,
    len: i64,
    owner: *mut c_void,
}

#[repr(C)]
struct OptionText {
    some: bool,
    value: Text,
}

unsafe extern "C" {
    fn emmet_expand(before: Text, syntax: i64, on_tab: bool, length: *mut i64) -> OptionText;
    fn library_text_free(text: Text);
    fn library_catch_panics();
    fn library_take_panic() -> Text;
}

/// Copies text that CM made, and gives it back.
fn taken(text: Text) -> String {
    let copy = if text.len == 0 {
        String::new()
    } else {
        // SAFETY: text of CM is always UTF-8, and is there until `library_text_free`.
        unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(text.ptr, text.len as usize)) }.to_owned()
    };
    // SAFETY: CM made it, and nothing uses it after this.
    unsafe { library_text_free(text) };
    copy
}

/// What `coiman_core::editor::emmet::expand` does, but in CM. If CM panics, the error is its message and the place.
pub fn expand(before: &str, syntax: Syntax, on_tab: bool) -> Result<Option<Expansion>, String> {
    static CATCH: Once = Once::new();
    // SAFETY: it needs nothing.
    CATCH.call_once(|| unsafe { library_catch_panics() });
    let syntax = match syntax {
        Syntax::Html => 0,
        Syntax::Jsx => 1,
        Syntax::Css => 2,
    };
    let given = Text { ptr: before.as_ptr(), len: before.len() as i64, owner: std::ptr::null_mut() };
    let mut length = 0;
    // SAFETY: CM copies the text, and writes one number to `length` before it returns.
    let (found, panic) = unsafe { (emmet_expand(given, syntax, on_tab, &mut length), library_take_panic()) };
    let (body, panic) = (taken(found.value), taken(panic));
    if !panic.is_empty() {
        return Err(panic);
    }
    Ok(found.some.then_some(Expansion { length: length as usize, body }))
}
