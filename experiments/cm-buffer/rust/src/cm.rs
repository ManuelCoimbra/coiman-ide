//! The buffer in CM, called from Rust. The functions are those of `src/textbuffer.cm`, as its C header has them.

use std::ffi::c_void;
use std::sync::Once;

#[repr(C)]
struct Text {
    ptr: *const u8,
    len: i64,
    owner: *mut c_void,
}

/// One side of a selection and the other, in characters.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub anchor: i64,
    pub head: i64,
}

#[repr(C)]
struct Edit {
    start: i64,
    end: i64,
    text: *const u8,
    len: i64,
}

#[repr(C)]
struct Buffer {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn buffer_new(text: Text) -> *mut Buffer;
    fn buffer_copy(b: *const Buffer) -> *mut Buffer;
    fn buffer_version(b: *const Buffer) -> i64;
    fn buffer_len_chars(b: *const Buffer) -> i64;
    fn buffer_len_lines(b: *const Buffer) -> i64;
    fn buffer_text(b: *const Buffer) -> Text;
    fn buffer_char_to_line(b: *const Buffer, pos: i64) -> i64;
    fn buffer_line_end(b: *const Buffer, line: i64) -> i64;
    fn buffer_line_text(b: *const Buffer, line: i64) -> Text;
    fn buffer_word_after(b: *const Buffer, pos: i64) -> i64;
    fn buffer_selection(b: *const Buffer) -> Range;
    fn buffer_set_selections(b: *mut Buffer, ranges: *const Range, count: i64, primary: i64);
    fn buffer_insert(b: *mut Buffer, text: Text);
    fn buffer_delete_backward(b: *mut Buffer, word: bool);
    fn buffer_delete_forward(b: *mut Buffer, word: bool);
    fn buffer_apply_edits(b: *mut Buffer, edits: *const Edit, count: i64);
    fn buffer_undo(b: *mut Buffer) -> bool;
    fn buffer_redo(b: *mut Buffer) -> bool;
    fn buffer_track_syntax_edits(b: *mut Buffer);
    fn buffer_take_syntax_edits(b: *mut Buffer) -> i64;
    #[allow(non_snake_case)]
    fn Buffer_free(b: *mut Buffer);
    fn textbuffer_text_free(text: Text);
    fn textbuffer_catch_panics();
    fn textbuffer_take_panic() -> Text;
}

/// `text` for the length of a call: CM copies it.
fn given(text: &str) -> Text {
    Text { ptr: text.as_ptr(), len: text.len() as i64, owner: std::ptr::null_mut() }
}

/// Text that CM made, as a `&str` without a copy.
pub struct CmText(Text);

impl std::ops::Deref for CmText {
    type Target = str;
    fn deref(&self) -> &str {
        if self.0.len == 0 {
            return "";
        }
        // SAFETY: text of CM is always UTF-8, and lives until `textbuffer_text_free`.
        unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(self.0.ptr, self.0.len as usize)) }
    }
}

impl Drop for CmText {
    fn drop(&mut self) {
        let text = Text { ptr: self.0.ptr, len: self.0.len, owner: self.0.owner };
        // SAFETY: CM made it, and nothing uses it after this.
        unsafe { textbuffer_text_free(text) }
    }
}

/// CM panicked in a call: a mistake in the buffer, or a place that is not in the text. Has the message and where it was.
#[derive(Debug, Clone, PartialEq)]
pub struct CmPanic(pub String);

impl std::fmt::Display for CmPanic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CM panicked: {}", self.0)
    }
}

impl std::error::Error for CmPanic {}

/// The panic of the last call in this thread, if it had one.
fn panicked() -> Option<CmPanic> {
    // SAFETY: it needs nothing, and gives text that is ours.
    let message = CmText(unsafe { textbuffer_take_panic() });
    (!message.is_empty()).then(|| CmPanic(message.to_string()))
}

/// What a call gave, unless CM panicked in it: then it is a zero that means nothing.
fn checked<T>(call: impl FnOnce() -> T) -> Result<T, CmPanic> {
    let result = call();
    panicked().map_or(Ok(result), Err)
}

/// A buffer in CM. After a panic in a call with `&mut self` every other call is an error too, because the buffer may be half
/// changed. A copy from before is still good.
pub struct CmBuffer(*mut Buffer);

// SAFETY: CM counts what values share with atomic operations, so another thread may go on with a buffer.
unsafe impl Send for CmBuffer {}

// SAFETY of all calls: `self.0` comes from `buffer_new` and is freed only in `drop`; `&mut self` keeps others away from
// a change; what is given is there for the length of the call, and CM keeps none of it.
impl CmBuffer {
    pub fn new(text: &str) -> Result<Self, CmPanic> {
        static CATCH: Once = Once::new();
        CATCH.call_once(|| unsafe { textbuffer_catch_panics() });
        checked(|| unsafe { buffer_new(given(text)) }).map(Self)
    }
    /// The same text and undo steps, to go on with if a later change panics.
    pub fn copy(&self) -> Result<Self, CmPanic> {
        checked(|| unsafe { buffer_copy(self.0) }).map(Self)
    }
    pub fn version(&self) -> Result<i64, CmPanic> {
        checked(|| unsafe { buffer_version(self.0) })
    }
    pub fn len_chars(&self) -> Result<usize, CmPanic> {
        checked(|| unsafe { buffer_len_chars(self.0) }).map(|n| n as usize)
    }
    pub fn len_lines(&self) -> Result<usize, CmPanic> {
        checked(|| unsafe { buffer_len_lines(self.0) }).map(|n| n as usize)
    }
    pub fn text(&self) -> Result<CmText, CmPanic> {
        checked(|| unsafe { buffer_text(self.0) }).map(CmText)
    }
    pub fn char_to_line(&self, pos: usize) -> Result<usize, CmPanic> {
        checked(|| unsafe { buffer_char_to_line(self.0, pos as i64) }).map(|n| n as usize)
    }
    pub fn line_end(&self, line: usize) -> Result<usize, CmPanic> {
        checked(|| unsafe { buffer_line_end(self.0, line as i64) }).map(|n| n as usize)
    }
    pub fn line_text(&self, line: usize) -> Result<CmText, CmPanic> {
        checked(|| unsafe { buffer_line_text(self.0, line as i64) }).map(CmText)
    }
    pub fn word_after(&self, pos: usize) -> Result<usize, CmPanic> {
        checked(|| unsafe { buffer_word_after(self.0, pos as i64) }).map(|n| n as usize)
    }
    pub fn selection(&self) -> Result<Range, CmPanic> {
        checked(|| unsafe { buffer_selection(self.0) })
    }
    pub fn set_selections(&mut self, ranges: &[Range], primary: usize) -> Result<(), CmPanic> {
        checked(|| unsafe { buffer_set_selections(self.0, ranges.as_ptr(), ranges.len() as i64, primary as i64) })
    }
    pub fn insert(&mut self, text: &str) -> Result<(), CmPanic> {
        checked(|| unsafe { buffer_insert(self.0, given(text)) })
    }
    pub fn delete_backward(&mut self, word: bool) -> Result<(), CmPanic> {
        checked(|| unsafe { buffer_delete_backward(self.0, word) })
    }
    pub fn delete_forward(&mut self, word: bool) -> Result<(), CmPanic> {
        checked(|| unsafe { buffer_delete_forward(self.0, word) })
    }
    pub fn apply_edits(&mut self, edits: &[(usize, usize, String)]) -> Result<(), CmPanic> {
        let edit = |(start, end, text): &(usize, usize, String)| Edit {
            start: *start as i64,
            end: *end as i64,
            text: text.as_ptr(),
            len: text.len() as i64,
        };
        let edits: Vec<Edit> = edits.iter().map(edit).collect();
        checked(|| unsafe { buffer_apply_edits(self.0, edits.as_ptr(), edits.len() as i64) })
    }
    pub fn undo(&mut self) -> Result<bool, CmPanic> {
        checked(|| unsafe { buffer_undo(self.0) })
    }
    pub fn redo(&mut self) -> Result<bool, CmPanic> {
        checked(|| unsafe { buffer_redo(self.0) })
    }
    pub fn track_syntax_edits(&mut self) -> Result<(), CmPanic> {
        checked(|| unsafe { buffer_track_syntax_edits(self.0) })
    }
    /// How many there were.
    pub fn take_syntax_edits(&mut self) -> Result<usize, CmPanic> {
        checked(|| unsafe { buffer_take_syntax_edits(self.0) }).map(|n| n as usize)
    }
}

impl Drop for CmBuffer {
    fn drop(&mut self) {
        // SAFETY: nothing uses it after this.
        unsafe { Buffer_free(self.0) }
        // A later call must not take its panic for its own.
        panicked();
    }
}
