//! The CSS of Coiman in CM, called from Rust, with the functions of `coiman_core::language::css`. Those of CM are in
//! `src/library.cm`, as its C header has them. If CM panics, so does the call.

use std::ffi::c_void;
use std::sync::Once;

use coiman_core::language::css::{Color, FontList, Format, FoundColor, Gamut};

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
    fn css_colors(text: Text) -> List<f64>;
    fn css_colors_for(extension: Text, text: Text) -> List<f64>;
    fn css_color_at(text: Text, pos: i64) -> List<f64>;
    fn css_counterpart(text: Text, pos: i64) -> List<f64>;
    fn css_color_lines(text: Text) -> List<i64>;
    fn css_write(r: f64, g: f64, b: f64, alpha: f64, format: i64) -> Text;
    fn css_bytes(r: f64, g: f64, b: f64, alpha: f64) -> List<i64>;
    fn css_oklch(r: f64, g: f64, b: f64) -> List<f64>;
    fn css_from_oklch(l: f64, c: f64, h: f64) -> List<f64>;
    fn css_contrast(r: f64, g: f64, b: f64, alpha: f64, other_r: f64, other_g: f64, other_b: f64) -> f64;
    fn css_readable_on(r: i64, g: i64, b: i64) -> i64;
    fn css_specificity(selector: Text) -> List<i64>;
    fn css_selector(text: Text, pos: i64, page: bool) -> OptionText;
    fn css_families(value: Text) -> List<Text>;
    fn css_families_at(extension: Text, text: Text, pos: i64, place: *mut i64) -> List<Text>;
    fn css_font_names(extension: Text, text: Text) -> List<Text>;
    fn library_text_free(text: Text);
    fn library_list_String_free(list: List<Text>);
    fn library_list_Int_free(list: List<i64>);
    fn library_list_Float_free(list: List<f64>);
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

// SAFETY, for all of these: CM copies the texts that it gets, and what it gives is copied and then freed once.

fn texts(f: impl FnOnce() -> List<Text>) -> Vec<String> {
    let list = call(f);
    unsafe {
        let copy = items(&list).iter().map(|t| shown(t).to_owned()).collect();
        library_list_String_free(list);
        copy
    }
}

fn whole(f: impl FnOnce() -> List<i64>) -> Vec<i64> {
    let list = call(f);
    unsafe {
        let copy = items(&list).to_vec();
        library_list_Int_free(list);
        copy
    }
}

fn numbers(f: impl FnOnce() -> List<f64>) -> Vec<f64> {
    let list = call(f);
    unsafe {
        let copy = items(&list).to_vec();
        library_list_Float_free(list);
        copy
    }
}

/// In the order of `FORMATS` in `src/color.cm`.
pub const FORMATS: [Format; 12] = [
    Format::Hex,
    Format::Rgb(true),
    Format::Rgb(false),
    Format::Hsl(true),
    Format::Hsl(false),
    Format::Hwb,
    Format::Lab,
    Format::Lch,
    Format::Oklab,
    Format::Oklch,
    Format::DisplayP3,
    Format::SrgbFunction,
];

fn color(n: &[f64]) -> Color {
    Color { rgb: [n[0], n[1], n[2]], alpha: n[3], format: FORMATS[n[4] as usize] }
}

fn found(n: Vec<f64>) -> Vec<FoundColor> {
    n.chunks(7).map(|n| FoundColor { start: n[0] as usize, end: n[1] as usize, color: color(&n[2..]) }).collect()
}

fn bytes(n: &[i64]) -> [u8; 4] {
    [n[0] as u8, n[1] as u8, n[2] as u8, n[3] as u8]
}

pub fn colors(text: &str) -> Vec<FoundColor> {
    found(numbers(|| unsafe { css_colors(given(text)) }))
}

pub fn colors_for(extension: &str, text: &str) -> Vec<FoundColor> {
    found(numbers(|| unsafe { css_colors_for(given(extension), given(text)) }))
}

pub fn color_at(text: &str, pos: usize) -> Option<FoundColor> {
    found(numbers(|| unsafe { css_color_at(given(text), pos as i64) })).pop()
}

pub fn counterpart(text: &str, pos: usize) -> Option<Color> {
    let n = numbers(|| unsafe { css_counterpart(given(text), pos as i64) });
    (!n.is_empty()).then(|| color(&n))
}

pub fn color_lines(text: &str) -> Vec<(usize, [u8; 4])> {
    whole(|| unsafe { css_color_lines(given(text)) }).chunks(5).map(|n| (n[0] as usize, bytes(&n[1..]))).collect()
}

pub fn to_css(c: &Color) -> String {
    let format = FORMATS.iter().position(|f| *f == c.format).expect("all are in the list");
    let text = call(|| unsafe { css_write(c.rgb[0], c.rgb[1], c.rgb[2], c.alpha, format as i64) });
    unsafe {
        let copy = shown(&text).to_owned();
        library_text_free(text);
        copy
    }
}

pub fn srgb8_and_gamut(c: &Color) -> ([u8; 4], Gamut) {
    let n = whole(|| unsafe { css_bytes(c.rgb[0], c.rgb[1], c.rgb[2], c.alpha) });
    (bytes(&n), [Gamut::Srgb, Gamut::DisplayP3, Gamut::Wider][n[4] as usize])
}

pub fn oklch(c: &Color) -> [f64; 3] {
    let n = numbers(|| unsafe { css_oklch(c.rgb[0], c.rgb[1], c.rgb[2]) });
    [n[0], n[1], n[2]]
}

pub fn from_oklch(lch: [f64; 3]) -> [f64; 3] {
    let n = numbers(|| unsafe { css_from_oklch(lch[0], lch[1], lch[2]) });
    [n[0], n[1], n[2]]
}

pub fn contrast(c: &Color, background: &Color) -> f64 {
    let ([r, g, b], [x, y, z]) = (c.rgb, background.rgb);
    call(|| unsafe { css_contrast(r, g, b, c.alpha, x, y, z) })
}

pub fn readable_on([r, g, b]: [u8; 3]) -> [u8; 3] {
    [call(|| unsafe { css_readable_on(r.into(), g.into(), b.into()) }) as u8; 3]
}

pub fn specificity(selector: &str) -> (u32, u32, u32) {
    let n = whole(|| unsafe { css_specificity(given(selector)) });
    (n[0] as u32, n[1] as u32, n[2] as u32)
}

fn selector(text: &str, pos: usize, page: bool) -> Option<String> {
    let found = call(|| unsafe { css_selector(given(text), pos as i64, page) });
    found.some.then(|| unsafe {
        let copy = shown(&found.value).to_owned();
        library_text_free(found.value);
        copy
    })
}

pub fn selector_at(text: &str, pos: usize) -> Option<String> {
    selector(text, pos, false)
}

pub fn selector_in_page(text: &str, pos: usize) -> Option<String> {
    selector(text, pos, true)
}

pub fn parse_font_families(value: &str) -> Vec<String> {
    texts(|| unsafe { css_families(given(value)) })
}

pub fn font_families_at(extension: &str, text: &str, pos: usize) -> Option<FontList> {
    let mut place = [0_i64; 2];
    let families = texts(|| unsafe { css_families_at(given(extension), given(text), pos as i64, place.as_mut_ptr()) });
    (!families.is_empty()).then(|| FontList { start: place[0] as usize, end: place[1] as usize, families })
}

pub fn font_names(extension: &str, text: &str) -> Vec<(usize, usize, String)> {
    let mut found = texts(|| unsafe { css_font_names(given(extension), given(text)) }).into_iter();
    let mut out = Vec::new();
    while let (Some(start), Some(end), Some(family)) = (found.next(), found.next(), found.next()) {
        let number = |n: String| n.parse().expect("CM writes a number");
        out.push((number(start), number(end), family));
    }
    out
}
