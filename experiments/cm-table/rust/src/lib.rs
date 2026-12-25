//! The table reader in CM, called from Rust, with the functions of `coiman_core::data::table`. Those of CM are in
//! `src/library.cm`, as its C header has them. If CM panics, so does the call.

use std::ffi::c_void;
use std::sync::Once;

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
struct OptionInt {
    some: bool,
    value: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Field {
    start: i64,
    end: i64,
    column: i64,
}

#[repr(C)]
struct Handle {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn table_parse(text: Text, delimiter: i64) -> *mut Handle;
    fn table_records(t: *const Handle) -> i64;
    fn table_columns(t: *const Handle) -> i64;
    fn table_uneven(t: *const Handle) -> i64;
    fn table_unclosed_quote(t: *const Handle) -> bool;
    fn table_line_of(t: *const Handle, record: i64) -> OptionInt;
    fn table_cells(t: *const Handle, record: i64) -> List<Text>;
    fn table_cell_range(t: *const Handle, record: i64, column: i64, place: *mut i64) -> bool;
    fn table_first_row_is_header(t: *const Handle) -> bool;
    fn table_column_widths(t: *const Handle) -> List<i64>;
    fn table_view(t: *const Handle, first: i64, filter: Text, column: i64, descending: bool) -> List<u32>;
    fn table_detect_delimiter(text: Text, extension: Text) -> i64;
    fn table_quote_cell(value: Text, delimiter: i64) -> Text;
    fn table_colored_fields(text: Text, delimiter: i64) -> List<List<Field>>;
    fn table_field_ranges(line: Text, delimiter: i64) -> List<Field>;
    #[allow(non_snake_case)]
    fn Table_free(t: *mut Handle);
    fn library_text_free(text: Text);
    fn library_list_String_free(list: List<Text>);
    fn library_list_Int_free(list: List<i64>);
    fn library_list_UInt32_free(list: List<u32>);
    fn library_list_Field_free(list: List<Field>);
    fn library_list_list_Field_free(list: List<List<Field>>);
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

pub struct Table(*mut Handle);

// SAFETY: only one thread has it at a time, and CM counts references for all threads.
unsafe impl Send for Table {}

impl Drop for Table {
    fn drop(&mut self) {
        // SAFETY: CM made it, and nothing uses it after this.
        unsafe { Table_free(self.0) }
    }
}

// SAFETY, for all of these: `self.0` is there until `drop`, CM copies the texts that it gets, and what it gives is copied and then
// freed once.
impl Table {
    pub fn parse(text: &str, delimiter: u8) -> Self {
        Self(call(|| unsafe { table_parse(given(text), delimiter.into()) }))
    }

    pub fn records(&self) -> usize {
        call(|| unsafe { table_records(self.0) }) as usize
    }

    pub fn columns(&self) -> usize {
        call(|| unsafe { table_columns(self.0) }) as usize
    }

    pub fn uneven(&self) -> usize {
        call(|| unsafe { table_uneven(self.0) }) as usize
    }

    pub fn unclosed_quote(&self) -> bool {
        call(|| unsafe { table_unclosed_quote(self.0) })
    }

    pub fn line_of(&self, record: usize) -> Option<usize> {
        let line = call(|| unsafe { table_line_of(self.0, record as i64) });
        line.some.then_some(line.value as usize)
    }

    pub fn cells(&self, record: usize) -> Vec<String> {
        let list = call(|| unsafe { table_cells(self.0, record as i64) });
        unsafe {
            let copy = items(&list).iter().map(|t| shown(t).to_owned()).collect();
            library_list_String_free(list);
            copy
        }
    }

    pub fn cell_range(&self, record: usize, column: usize) -> Option<(usize, usize)> {
        let mut place = [0; 2];
        let found = call(|| unsafe { table_cell_range(self.0, record as i64, column as i64, place.as_mut_ptr()) });
        found.then_some((place[0] as usize, place[1] as usize))
    }

    pub fn first_row_is_header(&self) -> bool {
        call(|| unsafe { table_first_row_is_header(self.0) })
    }

    pub fn column_widths(&self) -> Vec<usize> {
        let list = call(|| unsafe { table_column_widths(self.0) });
        unsafe {
            let copy = items(&list).iter().map(|w| *w as usize).collect();
            library_list_Int_free(list);
            copy
        }
    }

    pub fn view(&self, first: usize, filter: &str, sort: Option<(usize, bool)>) -> Vec<u32> {
        let (column, descending) = sort.map_or((-1, false), |(c, d)| (c as i64, d));
        let list = call(|| unsafe { table_view(self.0, first as i64, given(filter), column, descending) });
        unsafe {
            let copy = items(&list).to_vec();
            library_list_UInt32_free(list);
            copy
        }
    }
}

pub fn detect_delimiter(text: &str, extension: &str) -> u8 {
    call(|| unsafe { table_detect_delimiter(given(text), given(extension)) }) as u8
}

pub fn quote_cell(value: &str, delimiter: u8) -> String {
    let text = call(|| unsafe { table_quote_cell(given(value), delimiter.into()) });
    unsafe {
        let copy = shown(&text).to_owned();
        library_text_free(text);
        copy
    }
}

pub fn colored_fields(text: &str, delimiter: u8) -> Vec<(usize, Vec<(usize, usize, usize)>)> {
    let list = call(|| unsafe { table_colored_fields(given(text), delimiter.into()) });
    let field = |f: &Field| (f.start as usize, f.end as usize, f.column as usize);
    unsafe {
        let copy = items(&list).iter().map(|l| items(l).iter().map(field).collect()).enumerate().collect();
        library_list_list_Field_free(list);
        copy
    }
}

pub fn field_ranges(line: &str, delimiter: u8) -> Vec<(usize, usize)> {
    let list = call(|| unsafe { table_field_ranges(given(line), delimiter.into()) });
    unsafe {
        let copy = items(&list).iter().map(|f| (f.start as usize, f.end as usize)).collect();
        library_list_Field_free(list);
        copy
    }
}
