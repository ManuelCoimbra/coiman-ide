//! The rules of the project tree in CM, called from Rust, with the functions of `coiman_core::project::project_tree`. Those of CM
//! are in `src/library.cm`, as its C header has them. If CM panics, so does the call.

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;
use std::sync::Once;

use coiman_core::launch::run::program_lines;
use coiman_core::project::project_tree::{ClassKind, FileRole, FolderKind};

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
    fn tree_is_test_folder(name: Text) -> bool;
    fn tree_is_module_file(name: Text) -> bool;
    fn tree_is_root_package(path: Text) -> bool;
    fn tree_folder_kind(path: Text, names: List<Text>, is_folder: List<i64>, beside_manifest: bool) -> i64;
    fn tree_role_of_name(path: Text) -> i64;
    fn tree_role(path: Text, stem: Text, extension: Text, text: Text, starts: bool) -> i64;
    fn tree_web_page(path: Text, kind: *mut i64) -> OptionText;
    fn tree_nested_files(names: List<Text>) -> List<Text>;
    fn tree_hides_extension(name: Text) -> bool;
    fn tree_project_badge(name: Text, color: *mut i64) -> Text;
    fn tree_templates() -> List<Text>;
    fn tree_template_stem(template: i64, name: Text) -> Text;
    fn tree_template_file(template: i64, typed: Text) -> Text;
    fn tree_template_text(template: i64, stem: Text, folder: Text) -> Text;
    fn library_text_free(text: Text);
    fn library_list_String_free(list: List<Text>);
    fn library_catch_panics();
    fn library_take_panic() -> Text;
}

fn list<T>(items: &[T]) -> List<T> {
    List { ptr: items.as_ptr(), len: items.len() as i64, owner: std::ptr::null_mut() }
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

/// SAFETY: `text` is from CM. It is freed here.
unsafe fn taken(text: Text) -> String {
    unsafe {
        let copy = shown(&text).to_owned();
        library_text_free(text);
        copy
    }
}

/// SAFETY: `list` is from CM. It is freed here.
unsafe fn taken_list(list: List<Text>) -> Vec<String> {
    unsafe {
        let copy = items(&list).iter().map(|t| shown(t).to_owned()).collect();
        library_list_String_free(list);
        copy
    }
}

const FOLDER_KINDS: [FolderKind; 7] = [
    FolderKind::Plain,
    FolderKind::Package,
    FolderKind::Excluded,
    FolderKind::Source,
    FolderKind::Resources,
    FolderKind::Test,
    FolderKind::TestResources,
];

const CLASS_KINDS: [ClassKind; 14] = [
    ClassKind::Class,
    ClassKind::Struct,
    ClassKind::Abstract,
    ClassKind::Interface,
    ClassKind::Enum,
    ClassKind::Record,
    ClassKind::Annotation,
    ClassKind::Object,
    ClassKind::Trait,
    ClassKind::Component,
    ClassKind::Hook,
    ClassKind::Page,
    ClassKind::Route,
    ClassKind::CssModule,
];

fn role(number: i64) -> FileRole {
    let class = CLASS_KINDS.get((number & 255) as usize).copied();
    FileRole { class, runs: number & 256 != 0, test: number & 512 != 0 }
}

// SAFETY, for all of these: CM copies the texts and lists that it gets, and what it gives is copied and then freed once.

pub fn is_test_folder(name: &str) -> bool {
    call(|| unsafe { tree_is_test_folder(given(name)) })
}

pub fn is_module_file(name: &str) -> bool {
    call(|| unsafe { tree_is_module_file(given(name)) })
}

pub fn is_root_package(relative: &str) -> bool {
    call(|| unsafe { tree_is_root_package(given(relative)) })
}

pub fn hides_extension(name: &str) -> bool {
    call(|| unsafe { tree_hides_extension(given(name)) })
}

pub fn folder_kind_beside(relative: &str, children: &[(&str, bool)], beside_manifest: bool) -> FolderKind {
    let names: Vec<Text> = children.iter().map(|c| given(c.0)).collect();
    let folders: Vec<i64> = children.iter().map(|c| i64::from(c.1)).collect();
    let kind = call(|| unsafe { tree_folder_kind(given(relative), list(&names), list(&folders), beside_manifest) });
    FOLDER_KINDS[kind as usize]
}

/// `FileRole::of_name`.
pub fn role_of_name(relative: &str) -> FileRole {
    role(call(|| unsafe { tree_role_of_name(given(relative)) }))
}

/// `FileRole::of`. What a path is made of depends on the system, and where programs start on syntax trees: both stay in Rust.
pub fn role_of(relative: &str, source: &str) -> FileRole {
    let path = Path::new(relative);
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let starts = !program_lines(path, source).is_empty();
    role_with(relative, &stem, &extension, source, starts)
}

/// The part of it that is in CM.
pub fn role_with(relative: &str, stem: &str, extension: &str, source: &str, starts: bool) -> FileRole {
    role(call(|| unsafe { tree_role(given(relative), given(stem), given(extension), given(source), starts) }))
}

pub fn web_page(relative: &str) -> Option<(ClassKind, Option<String>)> {
    let mut kind = 0;
    let found = call(|| unsafe { tree_web_page(given(relative), &mut kind) });
    let address = found.some.then(|| unsafe { taken(found.value) });
    (kind >= 0).then(|| (CLASS_KINDS[kind as usize], address))
}

pub fn nested_files(names: &[&str]) -> HashMap<String, String> {
    let names: Vec<Text> = names.iter().map(|n| given(n)).collect();
    let pairs = unsafe { taken_list(call(|| tree_nested_files(list(&names)))) };
    pairs.chunks(2).map(|p| (p[0].clone(), p[1].clone())).collect()
}

pub fn project_badge(name: &str) -> (String, [u8; 3]) {
    let mut color = 0;
    let letters = unsafe { taken(call(|| tree_project_badge(given(name), &mut color))) };
    (letters, [(color >> 16) as u8, (color >> 8) as u8, color as u8])
}

/// Of each template: its label, what it needs, its extension, and its name if it always has the same.
pub fn templates() -> Vec<[String; 4]> {
    let all = unsafe { taken_list(call(|| tree_templates())) };
    all.chunks(4).map(|t| std::array::from_fn(|i| t[i].clone())).collect()
}

pub fn template_stem(template: usize, name: &str) -> String {
    unsafe { taken(call(|| tree_template_stem(template as i64, given(name)))) }
}

pub fn template_file(template: usize, typed: &str) -> String {
    unsafe { taken(call(|| tree_template_file(template as i64, given(typed)))) }
}

pub fn template_text(template: usize, stem: &str, folder: &str) -> String {
    unsafe { taken(call(|| tree_template_text(template as i64, given(stem), given(folder)))) }
}
