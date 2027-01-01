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

/// `cm_list_String`, `cm_list_Int` and `cm_list_Float` there.
#[repr(C)]
struct List<T> {
    ptr: *const T,
    len: i64,
    owner: *mut c_void,
}

/// `cm_option_String` there.
#[repr(C)]
struct OptionText {
    some: bool,
    value: Text,
}

/// `cm_option_Int` there.
#[repr(C)]
struct OptionInt {
    some: bool,
    value: i64,
}

/// `Field` there: a cell on a line.
#[repr(C)]
struct Field {
    line: u32,
    start: u32,
    end: u32,
    column: u32,
}

/// `Table` there, which only CM looks into.
#[repr(C)]
struct Handle {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn coiman_emmet_expand(before: Text, syntax: i64, on_tab: bool, length: *mut i64) -> OptionText;
    fn coiman_table_parse(text: Text, delimiter: i64, about: *mut i64) -> *mut Handle;
    fn coiman_table_text(t: *const Handle) -> Text;
    fn coiman_table_line_of(t: *const Handle, record: i64) -> OptionInt;
    fn coiman_table_cells(t: *const Handle, record: i64) -> List<Text>;
    fn coiman_table_cell_range(t: *const Handle, record: i64, column: i64, place: *mut i64) -> bool;
    fn coiman_table_first_row_is_header(t: *const Handle) -> bool;
    fn coiman_table_column_widths(t: *const Handle) -> List<i64>;
    fn coiman_table_view(t: *const Handle, first: i64, filter: Text, column: i64, descending: bool) -> List<u32>;
    fn coiman_table_detect_delimiter(text: Text, extension: Text) -> i64;
    fn coiman_table_quote_cell(value: Text, delimiter: i64) -> Text;
    fn coiman_table_colored_fields(text: Text, delimiter: i64) -> List<Field>;
    fn coiman_trace_frame(line: Text) -> List<OptionText>;
    fn coiman_trace_repair(text: Text, repaired: *mut i64) -> List<Text>;
    fn coiman_list_option_String_free(list: List<OptionText>);
    fn coiman_html_matching_tag(mode: i64, text: Text, pos: i64) -> List<i64>;
    fn coiman_html_on_type(
        mode: i64,
        typed: Text,
        before: Text,
        after: Text,
        quotes: bool,
        cursor: *mut i64,
    ) -> OptionText;
    fn coiman_html_suggest(vue: bool, before: Text, back: *mut i64) -> List<Text>;
    fn coiman_tree_is_test_folder(name: Text) -> bool;
    fn coiman_tree_is_module_file(name: Text) -> bool;
    fn coiman_tree_is_root_package(path: Text) -> bool;
    fn coiman_tree_is_test_file(path: Text) -> bool;
    fn coiman_tree_folder_kind(path: Text, names: List<Text>, is_folder: List<i64>, beside_manifest: bool) -> i64;
    fn coiman_tree_role_of_name(path: Text) -> i64;
    fn coiman_tree_role(path: Text, stem: Text, extension: Text, text: Text, starts: bool) -> i64;
    fn coiman_tree_web_page(path: Text, kind: *mut i64) -> OptionText;
    fn coiman_tree_nested_files(names: List<Text>) -> List<Text>;
    fn coiman_tree_hides_extension(name: Text) -> bool;
    fn coiman_tree_project_badge(name: Text, color: *mut i64) -> Text;
    fn coiman_tree_template_text(label: Text, stem: Text, folder: Text) -> Text;
    fn coiman_light_tokens(extension: Text, text: Text) -> List<i64>;
    fn coiman_dbg_values() -> *mut Handle;
    fn coiman_dbg_feed(values: *mut Handle, line: Text) -> bool;
    fn coiman_dbg_found(values: *const Handle) -> List<i64>;
    fn coiman_dbg_remove(text: Text, skipped: *mut i64) -> List<Text>;
    #[allow(non_snake_case)]
    fn Values_free(values: *mut Handle);
    #[allow(non_snake_case)]
    fn Table_free(t: *mut Handle);
    fn coiman_list_UInt32_free(list: List<u32>);
    fn coiman_list_Field_free(list: List<Field>);
    fn coiman_css_colors(text: Text) -> List<f64>;
    fn coiman_css_colors_for(extension: Text, text: Text) -> List<f64>;
    fn coiman_css_color_at(text: Text, pos: i64) -> List<f64>;
    fn coiman_css_counterpart(text: Text, pos: i64) -> List<f64>;
    fn coiman_css_color_lines(text: Text) -> List<i64>;
    fn coiman_css_specificity(selector: Text) -> List<i64>;
    fn coiman_css_selector(text: Text, pos: i64, page: bool) -> OptionText;
    fn coiman_css_families_at(extension: Text, text: Text, pos: i64, place: *mut i64) -> List<Text>;
    fn coiman_css_font_names(extension: Text, text: Text) -> Text;
    fn coiman_css_write(r: f64, g: f64, b: f64, alpha: f64, format: i64) -> Text;
    fn coiman_css_gamut(r: f64, g: f64, b: f64) -> i64;
    fn coiman_css_oklch(r: f64, g: f64, b: f64, out: *mut f64);
    fn coiman_css_from_oklch(l: f64, c: f64, h: f64, out: *mut f64);
    fn coiman_css_contrast(r: f64, g: f64, b: f64, alpha: f64, on_r: f64, on_g: f64, on_b: f64) -> f64;
    fn coiman_text_free(text: Text);
    fn coiman_list_String_free(list: List<Text>);
    fn coiman_list_Int_free(list: List<i64>);
    fn coiman_list_Float_free(list: List<f64>);
    fn coiman_catch_panics();
    fn coiman_take_panic() -> Text;
}

fn given(text: &str) -> Text {
    Text { ptr: text.as_ptr(), len: text.len() as i64, owner: std::ptr::null_mut() }
}

/// A copy of text that CM made.
///
/// SAFETY: `text` is from CM, and not given back yet.
unsafe fn copy(text: &Text) -> String {
    if text.ptr.is_null() || text.len <= 0 {
        return String::new();
    }
    // SAFETY: CM gives `len` bytes at `ptr`.
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(text.ptr, text.len as usize) }).into_owned()
}

/// Copies text that CM made, and gives it back.
fn taken(text: Text) -> String {
    // SAFETY: CM made it, and nothing uses it after this.
    unsafe {
        let copy = copy(&text);
        coiman_text_free(text);
        copy
    }
}

/// The items of a list that CM made.
///
/// SAFETY: `list` is from CM, and not given back as long as the items are used.
unsafe fn items<T>(list: &List<T>) -> &[T] {
    if list.ptr.is_null() || list.len <= 0 {
        return &[];
    }
    // SAFETY: CM gives `len` items at `ptr`.
    unsafe { std::slice::from_raw_parts(list.ptr, list.len as usize) }
}

fn floats(f: impl FnOnce() -> List<f64>) -> Result<Vec<f64>, String> {
    let list = call(f)?;
    // SAFETY: CM made it, and nothing uses it after this.
    unsafe {
        let copy = items(&list).to_vec();
        coiman_list_Float_free(list);
        Ok(copy)
    }
}

fn ints(f: impl FnOnce() -> List<i64>) -> Result<Vec<i64>, String> {
    let list = call(f)?;
    // SAFETY: as in `floats`.
    unsafe {
        let copy = items(&list).to_vec();
        coiman_list_Int_free(list);
        Ok(copy)
    }
}

fn texts(f: impl FnOnce() -> List<Text>) -> Result<Vec<String>, String> {
    let list = call(f)?;
    // SAFETY: as in `floats`. The list gives back its texts too.
    unsafe {
        let copy = items(&list).iter().map(|text| copy(text)).collect();
        coiman_list_String_free(list);
        Ok(copy)
    }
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

/// A color, as `coiman_core::language::css::Color` has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CssColor {
    pub rgb: [f64; 3],
    pub alpha: f64,
    /// How it is written: its place in `FORMATS` of `cm/css_color.cm`.
    pub format: usize,
}

/// A color in a text, with the characters where it starts and ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CssFound {
    pub start: usize,
    pub end: usize,
    pub color: CssColor,
}

fn css_color(n: &[f64]) -> CssColor {
    CssColor { rgb: [n[0], n[1], n[2]], alpha: n[3], format: n[4] as usize }
}

fn css_found(f: impl FnOnce() -> List<f64>) -> Result<Vec<CssFound>, String> {
    let found = |n: &[f64]| CssFound { start: n[0] as usize, end: n[1] as usize, color: css_color(&n[2..]) };
    Ok(floats(f)?.as_chunks::<7>().0.iter().map(|n| found(n)).collect())
}

// SAFETY, for all of these: CM copies the texts that it gets.

/// Every color of a style sheet, or of a page.
pub fn css_colors(text: &str) -> Result<Vec<CssFound>, String> {
    css_found(|| unsafe { coiman_css_colors(given(text)) })
}

/// Every color in a file of this type, where it means one.
pub fn css_colors_for(extension: &str, text: &str) -> Result<Vec<CssFound>, String> {
    css_found(|| unsafe { coiman_css_colors_for(given(extension), given(text)) })
}

pub fn css_color_at(text: &str, pos: usize) -> Result<Option<CssFound>, String> {
    Ok(css_found(|| unsafe { coiman_css_color_at(given(text), pos as i64) })?.pop())
}

/// What the color at `pos` is seen against.
pub fn css_counterpart(text: &str, pos: usize) -> Result<Option<CssColor>, String> {
    let n = floats(|| unsafe { coiman_css_counterpart(given(text), pos as i64) })?;
    Ok((n.len() == 5).then(|| css_color(&n)))
}

/// The first color of each line that has one, as bytes.
pub fn css_color_lines(text: &str) -> Result<Vec<(usize, [u8; 4])>, String> {
    let n = ints(|| unsafe { coiman_css_color_lines(given(text)) })?;
    Ok(n.as_chunks::<5>().0.iter().map(|n| (n[0] as usize, [n[1] as u8, n[2] as u8, n[3] as u8, n[4] as u8])).collect())
}

/// How many ids, classes and elements a selector has.
pub fn css_specificity(selector: &str) -> Result<(u32, u32, u32), String> {
    let n = ints(|| unsafe { coiman_css_specificity(given(selector)) })?;
    Ok((n[0] as u32, n[1] as u32, n[2] as u32))
}

/// The selector at `pos`, in a style sheet or in a `<style>` of a page.
pub fn css_selector(text: &str, pos: usize, page: bool) -> Result<Option<String>, String> {
    let found = call(|| unsafe { coiman_css_selector(given(text), pos as i64, page) })?;
    let selector = taken(found.value);
    Ok(found.some.then_some(selector))
}

/// The font families of the list at `pos`, and where it starts and ends.
pub fn css_families_at(extension: &str, text: &str, pos: usize) -> Result<Option<(usize, usize, Vec<String>)>, String> {
    let mut place = [0_i64; 2];
    let families =
        texts(|| unsafe { coiman_css_families_at(given(extension), given(text), pos as i64, place.as_mut_ptr()) })?;
    Ok((!families.is_empty()).then_some((place[0] as usize, place[1] as usize, families)))
}

/// Every font family in a file: where it starts and ends, and its name.
pub fn css_font_names(extension: &str, text: &str) -> Result<Vec<(usize, usize, String)>, String> {
    let found = taken(call(|| unsafe { coiman_css_font_names(given(extension), given(text)) })?);
    let line = |line: &str| {
        let mut parts = line.splitn(3, ' ');
        Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.to_owned()))
    };
    // A name has no end of line in it: its words are joined with spaces.
    found.split_terminator('\n').map(|l| line(l).ok_or_else(|| format!("CM wrote {l:?}"))).collect()
}

/// A color as CSS, in its format.
pub fn css_write(color: CssColor) -> Result<String, String> {
    let CssColor { rgb: [r, g, b], alpha, format } = color;
    Ok(taken(call(|| unsafe { coiman_css_write(r, g, b, alpha, format as i64) })?))
}

/// The smallest gamut that holds a color: 0 for sRGB, 1 for Display P3, 2 for more.
pub fn css_gamut([r, g, b]: [f64; 3]) -> Result<i64, String> {
    call(|| unsafe { coiman_css_gamut(r, g, b) })
}

/// Lightness, chroma and hue.
pub fn css_oklch([r, g, b]: [f64; 3]) -> Result<[f64; 3], String> {
    let mut lch = [0.0; 3];
    call(|| unsafe { coiman_css_oklch(r, g, b, lch.as_mut_ptr()) })?;
    Ok(lch)
}

/// The channels in sRGB of a lightness, chroma and hue.
pub fn css_from_oklch([l, c, h]: [f64; 3]) -> Result<[f64; 3], String> {
    let mut rgb = [0.0; 3];
    call(|| unsafe { coiman_css_from_oklch(l, c, h, rgb.as_mut_ptr()) })?;
    Ok(rgb)
}

/// WCAG's contrast ratio of a color laid over an opaque one.
pub fn css_contrast([r, g, b]: [f64; 3], alpha: f64, [on_r, on_g, on_b]: [f64; 3]) -> Result<f64, String> {
    call(|| unsafe { coiman_css_contrast(r, g, b, alpha, on_r, on_g, on_b) })
}

/// A CSV file that CM has read, with `coiman_core::data::table::Table` around it.
#[derive(Debug)]
pub struct Table {
    handle: *mut Handle,
    pub records: usize,
    pub columns: usize,
    pub uneven: usize,
    pub unclosed_quote: bool,
}

// SAFETY: nothing in CM changes a table once it is read, and CM counts references for all threads.
unsafe impl Send for Table {}
unsafe impl Sync for Table {}

impl Drop for Table {
    fn drop(&mut self) {
        // SAFETY: CM made it, and nothing uses it after this.
        unsafe { Table_free(self.handle) }
    }
}

/// A line's number, and its fields as (first char, last char, column).
pub type ColoredLine = (usize, Vec<(usize, usize, usize)>);

// SAFETY, for all of these: `self.handle` is there until `drop`, and CM copies the texts that it gets.
impl Table {
    pub fn parse(text: &str, delimiter: u8) -> Result<Self, String> {
        let mut about = [0_i64; 4];
        let handle = call(|| unsafe { coiman_table_parse(given(text), delimiter.into(), about.as_mut_ptr()) })?;
        let [records, columns, uneven, unclosed] = about.map(|n| n as usize);
        Ok(Self { handle, records, columns, uneven, unclosed_quote: unclosed == 1 })
    }

    /// A copy of the file's text.
    pub fn text(&self) -> Result<String, String> {
        Ok(taken(call(|| unsafe { coiman_table_text(self.handle) })?))
    }

    pub fn line_of(&self, record: usize) -> Result<Option<usize>, String> {
        let line = call(|| unsafe { coiman_table_line_of(self.handle, record as i64) })?;
        Ok(line.some.then_some(line.value as usize))
    }

    pub fn cells(&self, record: usize) -> Result<Vec<String>, String> {
        texts(|| unsafe { coiman_table_cells(self.handle, record as i64) })
    }

    pub fn cell_range(&self, record: usize, column: usize) -> Result<Option<(usize, usize)>, String> {
        let mut place = [0_i64; 2];
        let found =
            call(|| unsafe { coiman_table_cell_range(self.handle, record as i64, column as i64, place.as_mut_ptr()) })?;
        Ok(found.then_some((place[0] as usize, place[1] as usize)))
    }

    pub fn first_row_is_header(&self) -> Result<bool, String> {
        call(|| unsafe { coiman_table_first_row_is_header(self.handle) })
    }

    pub fn column_widths(&self) -> Result<Vec<usize>, String> {
        Ok(ints(|| unsafe { coiman_table_column_widths(self.handle) })?.into_iter().map(|w| w as usize).collect())
    }

    pub fn view(&self, first: usize, filter: &str, sort: Option<(usize, bool)>) -> Result<Vec<u32>, String> {
        let (column, descending) = sort.map_or((-1, false), |(column, descending)| (column as i64, descending));
        let list = call(|| unsafe { coiman_table_view(self.handle, first as i64, given(filter), column, descending) })?;
        // SAFETY: as in `floats`.
        unsafe {
            let copy = items(&list).to_vec();
            coiman_list_UInt32_free(list);
            Ok(copy)
        }
    }
}

/// The delimiter that splits the first lines of a file most evenly.
pub fn table_detect_delimiter(text: &str, extension: &str) -> Result<u8, String> {
    Ok(call(|| unsafe { coiman_table_detect_delimiter(given(text), given(extension)) })? as u8)
}

/// A value as it is written in a cell.
pub fn table_quote_cell(value: &str, delimiter: u8) -> Result<String, String> {
    Ok(taken(call(|| unsafe { coiman_table_quote_cell(given(value), delimiter.into()) })?))
}

/// Each line's fields, for coloring.
pub fn table_colored_fields(text: &str, delimiter: u8) -> Result<Vec<ColoredLine>, String> {
    let list = call(|| unsafe { coiman_table_colored_fields(given(text), delimiter.into()) })?;
    // SAFETY: as in `floats`.
    unsafe {
        let field = |f: &Field| (f.start as usize, f.end as usize, f.column as usize);
        let lines = items(&list).chunk_by(|a, b| a.line == b.line);
        let copy = lines.map(|line| (line[0].line as usize, line.iter().map(field).collect())).collect();
        coiman_list_Field_free(list);
        Ok(copy)
    }
}

/// `coiman_core::launch::stacktrace::Frame`, with the language as a text of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceFrame {
    pub language: String,
    pub symbol: Option<String>,
    pub file: String,
    pub folder_hint: Option<String>,
    pub line: u32,
    pub column: Option<u32>,
}

/// The frame a line of a trace names, if any.
pub fn trace_frame(line: &str) -> Result<Option<TraceFrame>, String> {
    let list = call(|| unsafe { coiman_trace_frame(given(line)) })?;
    // SAFETY: as in `floats`. The list gives back its texts too.
    let parts: Vec<Option<String>> = unsafe {
        let copy = items(&list).iter().map(|part| part.some.then(|| copy(&part.value))).collect();
        coiman_list_option_String_free(list);
        copy
    };
    if parts.is_empty() {
        return Ok(None);
    }
    let frame = || {
        let [language, symbol, file, folder_hint, line, column] = <[_; 6]>::try_from(parts).ok()?;
        let column = match column {
            Some(column) => Some(column.parse().ok()?),
            None => None,
        };
        Some(TraceFrame { language: language?, symbol, file: file?, folder_hint, line: line?.parse().ok()?, column })
    };
    frame().map(Some).ok_or_else(|| "a frame without what it needs".to_owned())
}

/// The lines of a trace as it was printed, and how many were put together or apart for that.
pub fn trace_repair(text: &str) -> Result<(Vec<String>, usize), String> {
    let mut repaired = 0;
    let lines = texts(|| unsafe { coiman_trace_repair(given(text), &mut repaired) })?;
    Ok((lines, repaired as usize))
}

/// The kinds of markup there are, as `MODES` in `cm/coiman.cm` has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HtmlMode {
    Off = 0,
    Html = 1,
    Xml = 2,
    Jsx = 3,
}

/// The name of the tag at char `pos` and its partner's, as char ranges, the opening one first.
pub fn html_matching_tag(mode: HtmlMode, text: &str, pos: usize) -> Result<Option<[(usize, usize); 2]>, String> {
    let places = ints(|| unsafe { coiman_html_matching_tag(mode as i64, given(text), pos as i64) })?;
    match places[..] {
        [] => Ok(None),
        [a, b, c, d] => Ok(Some([(a as usize, b as usize), (c as usize, d as usize)])),
        _ => Err(format!("{} places for two tags", places.len())),
    }
}

/// What typing `c` becomes, if more than `c`, and after how many of its chars the cursor is.
pub fn html_on_type(
    mode: HtmlMode,
    c: char,
    before: &str,
    after: &str,
    quotes: bool,
) -> Result<Option<(String, usize)>, String> {
    let (mut cursor, mut utf8) = (0, [0; 4]);
    let typed = given(c.encode_utf8(&mut utf8));
    let found =
        call(|| unsafe { coiman_html_on_type(mode as i64, typed, given(before), given(after), quotes, &mut cursor) })?;
    Ok(found.some.then(|| (taken(found.value), cursor as usize)))
}

/// A suggestion: its label, what goes in, the detail, and the kind: 0 for an element, 1 for an attribute, 2 for a value.
pub type HtmlSuggestion = (String, String, String, u8);

/// How many chars back the word starts, and what can take its place.
pub fn html_suggest(vue: bool, before: &str) -> Result<Option<(usize, Vec<HtmlSuggestion>)>, String> {
    let mut back = 0;
    let found = texts(|| unsafe { coiman_html_suggest(vue, given(before), &mut back) })?;
    if back < 0 {
        return Ok(None);
    }
    let (mut parts, mut items) = (found.into_iter(), Vec::new());
    while let (Some(label), Some(insert), Some(detail), Some(kind)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    {
        items.push((label, insert, detail, kind.parse().map_err(|_| format!("no kind is {kind}"))?));
    }
    Ok(Some((back as usize, items)))
}

/// A list for CM, which copies it. It must not outlive `items`.
fn list<T>(items: &[T]) -> List<T> {
    List { ptr: items.as_ptr(), len: items.len() as i64, owner: std::ptr::null_mut() }
}

pub fn tree_is_test_folder(name: &str) -> Result<bool, String> {
    call(|| unsafe { coiman_tree_is_test_folder(given(name)) })
}

pub fn tree_is_module_file(name: &str) -> Result<bool, String> {
    call(|| unsafe { coiman_tree_is_module_file(given(name)) })
}

pub fn tree_is_root_package(path: &str) -> Result<bool, String> {
    call(|| unsafe { coiman_tree_is_root_package(given(path)) })
}

pub fn tree_is_test_file(path: &str) -> Result<bool, String> {
    call(|| unsafe { coiman_tree_is_test_file(given(path)) })
}

pub fn tree_hides_extension(name: &str) -> Result<bool, String> {
    call(|| unsafe { coiman_tree_hides_extension(given(name)) })
}

/// The place of the folder's kind in `FOLDER_KINDS` of `cm/coiman.cm`. `children` says of each whether it is a folder.
pub fn tree_folder_kind(path: &str, children: &[(&str, bool)], beside_manifest: bool) -> Result<usize, String> {
    let names: Vec<Text> = children.iter().map(|c| given(c.0)).collect();
    let folders: Vec<i64> = children.iter().map(|c| i64::from(c.1)).collect();
    let kind = call(|| unsafe { coiman_tree_folder_kind(given(path), list(&names), list(&folders), beside_manifest) })?;
    Ok(kind as usize)
}

/// What a file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeRole {
    /// The place in `CLASS_KINDS` of `cm/coiman.cm`.
    pub class: Option<usize>,
    pub runs: bool,
    pub test: bool,
}

impl TreeRole {
    fn of(number: i64) -> Self {
        let class = (number & 255) as usize;
        Self { class: (class != 255).then_some(class), runs: number & 256 != 0, test: number & 512 != 0 }
    }
}

/// By its path alone.
pub fn tree_role_of_name(path: &str) -> Result<TreeRole, String> {
    call(|| unsafe { coiman_tree_role_of_name(given(path)) }).map(TreeRole::of)
}

/// By its path and text. `starts` says whether a program starts in the text.
pub fn tree_role(path: &str, stem: &str, extension: &str, text: &str, starts: bool) -> Result<TreeRole, String> {
    call(|| unsafe { coiman_tree_role(given(path), given(stem), given(extension), given(text), starts) })
        .map(TreeRole::of)
}

/// The place of its kind in `CLASS_KINDS`, and its address if that takes no values.
pub fn tree_web_page(path: &str) -> Result<Option<(usize, Option<String>)>, String> {
    let mut kind = -1;
    let found = call(|| unsafe { coiman_tree_web_page(given(path), &mut kind) })?;
    let address = found.some.then(|| taken(found.value));
    Ok((kind >= 0).then_some((kind as usize, address)))
}

/// Of each file that belongs under another: its name, and that of the other.
pub fn tree_nested_files(names: &[&str]) -> Result<Vec<(String, String)>, String> {
    let names: Vec<Text> = names.iter().map(|n| given(n)).collect();
    let mut found = texts(|| unsafe { coiman_tree_nested_files(list(&names)) })?.into_iter();
    let mut pairs = Vec::new();
    while let (Some(name), Some(top)) = (found.next(), found.next()) {
        pairs.push((name, top));
    }
    Ok(pairs)
}

/// The letters and the color.
pub fn tree_project_badge(name: &str) -> Result<(String, [u8; 3]), String> {
    let mut color = 0;
    let letters = call(|| unsafe { coiman_tree_project_badge(given(name), &mut color) })?;
    Ok((taken(letters), [(color >> 16) as u8, (color >> 8) as u8, color as u8]))
}

pub fn tree_template_text(label: &str, stem: &str, folder: &str) -> Result<String, String> {
    call(|| unsafe { coiman_tree_template_text(given(label), given(stem), given(folder)) }).map(taken)
}

/// Simple syntax colors: of each part with one its line, from which char to which, and the place of its kind in `KINDS` of
/// `light_syntax.rs`.
pub fn light_tokens(extension: &str, text: &str) -> Result<Vec<[usize; 4]>, String> {
    let list = call(|| unsafe { coiman_light_tokens(given(extension), given(text)) })?;
    // SAFETY: as in `floats`.
    unsafe {
        let copy = items(&list).as_chunks::<4>().0.iter().map(|part| part.map(|n| n as usize)).collect();
        coiman_list_Int_free(list);
        Ok(copy)
    }
}

/// Finds `dbg!` output, line by line.
#[derive(Debug)]
pub struct DbgValues {
    handle: *mut Handle,
    /// After a panic nobody knows what CM left there, so it is not used and not freed.
    broken: bool,
    /// All lines, each with a line feed after it. CM gives places in this.
    text: String,
}

/// The file, the line, the column, the expression and the value.
pub type DbgValue<'a> = (&'a str, usize, usize, &'a str, &'a str);

/// Of each edit where it starts and ends, in chars, and what goes there; and how many calls are left alone.
pub type DbgRemoval = (Vec<(usize, usize, String)>, usize);

impl Drop for DbgValues {
    fn drop(&mut self) {
        if !self.broken {
            // SAFETY: CM made it, and nothing uses it after this.
            unsafe { Values_free(self.handle) }
        }
    }
}

impl DbgValues {
    pub fn new() -> Result<Self, String> {
        let handle = call(|| unsafe { coiman_dbg_values() })?;
        Ok(Self { handle, broken: false, text: String::new() })
    }

    /// The lines so far, each with a line feed after it.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the next line may go on with a value.
    pub fn feed(&mut self, line: &str) -> Result<bool, String> {
        self.text.push_str(line);
        self.text.push('\n');
        if self.broken {
            return Err("CM failed before".to_owned());
        }
        let open = call(|| unsafe { coiman_dbg_feed(self.handle, given(line)) });
        self.broken = open.is_err();
        open
    }

    pub fn found(&self) -> Result<Vec<DbgValue<'_>>, String> {
        if self.broken {
            return Err("CM failed before".to_owned());
        }
        let places = ints(|| unsafe { coiman_dbg_found(self.handle) })?;
        let part = |from: i64, to: i64| self.text.get(from as usize..to as usize);
        let values = places
            .as_chunks::<8>()
            .0
            .iter()
            .map(|p| Some((part(p[2], p[3])?, p[0] as usize, p[1] as usize, part(p[4], p[5])?, part(p[6], p[7])?)));
        values.collect::<Option<_>>().ok_or_else(|| "a place outside the text".to_owned())
    }
}

fn number(text: &str) -> Result<usize, String> {
    text.parse().map_err(|_| format!("no number is {text}"))
}

/// What it takes to take the `dbg!` calls out of a text.
pub fn dbg_remove(text: &str) -> Result<DbgRemoval, String> {
    let mut skipped = 0;
    let mut parts = texts(|| unsafe { coiman_dbg_remove(given(text), &mut skipped) })?.into_iter();
    let mut edits = Vec::with_capacity(parts.len() / 3);
    while let (Some(start), Some(end), Some(new)) = (parts.next(), parts.next(), parts.next()) {
        edits.push((number(&start)?, number(&end)?, new));
    }
    Ok((edits, skipped as usize))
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
