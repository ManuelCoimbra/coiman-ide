//! Simple syntax colors in CM, called from Rust, with the function of `coiman_core::language::light_syntax`. That of CM is in
//! `src/library.cm`, as its C header has it. If CM panics, so does the call.

use std::ffi::c_void;
use std::sync::Once;

use coiman_core::language::light_syntax::{Kind, Token};

#[repr(C)]
struct Text {
    ptr: *const u8,
    len: i64,
    owner: *mut c_void,
}

#[repr(C)]
struct Numbers {
    ptr: *const i64,
    len: i64,
    owner: *mut c_void,
}

unsafe extern "C" {
    fn color_tokens(extension: Text, text: Text) -> Numbers;
    fn library_text_free(text: Text);
    fn library_list_Int_free(list: Numbers);
    fn library_catch_panics();
    fn library_take_panic() -> Text;
}

fn given(text: &str) -> Text {
    Text { ptr: text.as_ptr(), len: text.len() as i64, owner: std::ptr::null_mut() }
}

/// SAFETY: `ptr` has `len` of them, from CM, and they are not freed yet.
unsafe fn items<'a, T>(ptr: *const T, len: i64) -> &'a [T] {
    if len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(ptr, len as usize) } }
}

pub fn tokens(extension: &str, text: &str) -> Vec<Token> {
    static CATCH: Once = Once::new();
    // SAFETY: it needs nothing.
    CATCH.call_once(|| unsafe { library_catch_panics() });
    // SAFETY: CM copies the texts that it gets, and what it gives is copied and then freed once.
    unsafe {
        let list = color_tokens(given(extension), given(text));
        let panic = library_take_panic();
        let message = String::from_utf8_lossy(items(panic.ptr, panic.len)).into_owned();
        library_text_free(panic);
        assert!(message.is_empty(), "{message}");
        const KINDS: [Kind; 5] = [Kind::Comment, Kind::Text, Kind::Number, Kind::Keyword, Kind::Operator];
        let token = |n: &[i64]| Token {
            line: n[0] as usize,
            start: n[1] as usize,
            end: n[2] as usize,
            kind: KINDS[n[3] as usize],
        };
        let copy = items(list.ptr, list.len).chunks(4).map(token).collect();
        library_list_Int_free(list);
        copy
    }
}
