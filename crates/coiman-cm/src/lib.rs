//! The components of Coiman that are written in CM, as functions for Rust. The CM code is in `cm/`, and `generated/coiman.c` is
//! the C that is made of it.
//!
//! The rest of Coiman calls these through a function of its own that also has a version in Rust, for when one of these fails.

use std::ffi::c_void;
use std::sync::Once;

/// Text in the way of CM's C interface: `cm_text` there.
#[repr(C)]
struct Text {
    ptr: *const u8,
    len: i64,
    owner: *mut c_void,
}

/// `cm_option_String` there.
#[repr(C)]
struct OptionText {
    some: bool,
    value: Text,
}

unsafe extern "C" {
    fn coiman_emmet_expand(before: Text, syntax: i64, on_tab: bool, length: *mut i64) -> OptionText;
    fn coiman_text_free(text: Text);
    fn coiman_catch_panics();
    fn coiman_take_panic() -> Text;
}

fn given(text: &str) -> Text {
    Text { ptr: text.as_ptr(), len: text.len() as i64, owner: std::ptr::null_mut() }
}

/// Copies text that CM made, and gives it back.
fn taken(text: Text) -> String {
    let copy = if text.ptr.is_null() || text.len <= 0 {
        String::new()
    } else {
        // SAFETY: CM gives `len` bytes at `ptr`, which are there until `coiman_text_free`.
        let bytes = unsafe { std::slice::from_raw_parts(text.ptr, text.len as usize) };
        String::from_utf8_lossy(bytes).into_owned()
    };
    // SAFETY: CM made it, and nothing uses it after this.
    unsafe { coiman_text_free(text) };
    copy
}

/// Calls CM. If the code there panics, the error is its message and the place in the CM code.
fn call<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    static CATCH: Once = Once::new();
    // SAFETY: it needs nothing. Without it a panic in CM would end Coiman.
    CATCH.call_once(|| unsafe { coiman_catch_panics() });
    let found = f();
    // SAFETY: it needs nothing, and tells about this thread only.
    let panic = taken(unsafe { coiman_take_panic() });
    // After a panic `found` is empty, so there is nothing to free.
    if panic.is_empty() { Ok(found) } else { Err(panic) }
}

/// What kind of file an abbreviation is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmmetSyntax {
    Html = 0,
    Jsx = 1,
    Css = 2,
}

/// How many characters before the cursor Emmet replaces, and the snippet that takes their place. `None` if there is no
/// abbreviation there.
pub fn emmet_expand(before: &str, syntax: EmmetSyntax, on_tab: bool) -> Result<Option<(usize, String)>, String> {
    let mut length = 0;
    // SAFETY: CM copies the text, and writes at most one number to `length` before it returns.
    let found = call(|| unsafe { coiman_emmet_expand(given(before), syntax as i64, on_tab, &mut length) })?;
    let body = taken(found.value);
    Ok(found.some.then_some((length as usize, body)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_in_cm_is_an_error_and_the_next_call_works() {
        let mut length = 0;
        // SAFETY: as in `emmet_expand`. There is no such syntax, so CM looks past the end of a list.
        let failed = call(|| unsafe { coiman_emmet_expand(given("p"), 9, true, &mut length) });
        let why = failed.err().expect("an error");
        assert!(why.contains("coiman.cm"), "{why}");
        assert_eq!(emmet_expand("p", EmmetSyntax::Html, true), Ok(Some((1, "<p>${1}</p>".to_owned()))));
    }
}
