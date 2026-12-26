//! The same names and texts for the rules of the project tree in CM and in Rust, `project/project_tree.rs` and
//! `is_test_file` of `appearance/file_icons.rs` in `crates/coiman-core/src`: both must give the same.

use coiman_core::appearance::file_icons;
use coiman_core::project::project_tree::{self as rust, FileRole, FolderKind};

/// In CM. Not the functions of those files, which would hide a panic there: they go on in Rust. The kinds are compared by
/// their places.
mod cm {
    use super::*;

    pub fn folder_kind_beside(path: &str, children: &[(&str, bool)], beside: bool) -> usize {
        coiman_cm::tree_folder_kind(path, children, beside).unwrap()
    }

    pub fn role_of_name(path: &str) -> FileRole {
        FileRole::try_from(coiman_cm::tree_role_of_name(path).unwrap()).unwrap()
    }

    pub fn role_of(path: &str, source: &str) -> FileRole {
        let file = std::path::Path::new(path);
        let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let extension = file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let starts = !coiman_core::launch::run::program_lines(file, source).is_empty();
        FileRole::try_from(coiman_cm::tree_role(path, &stem, &extension, source, starts).unwrap()).unwrap()
    }

    pub fn nested_files(names: &[&str]) -> std::collections::HashMap<String, String> {
        coiman_cm::tree_nested_files(names).unwrap().into_iter().collect()
    }
}

/// The order that `folder_kind_beside` in CM counts in.
const KINDS: [FolderKind; 7] = [
    FolderKind::Plain,
    FolderKind::Package,
    FolderKind::Excluded,
    FolderKind::Source,
    FolderKind::Resources,
    FolderKind::Test,
    FolderKind::TestResources,
];

struct Random(u64);

impl Random {
    fn new() -> Self {
        Self(0x9E37_79B9_7F4A_7C15 + std::env::var("SEED").map_or(0, |s| s.parse::<u64>().expect("SEED is a number")))
    }

    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    fn one<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }
}

const SOURCES: [&str; 2] =
    [include_str!("../src/project/project_tree.rs"), include_str!("../src/appearance/file_icons.rs")];

/// Every text in quotes of the Rust files: the names that they know, and what their tests read.
fn texts() -> Vec<String> {
    let mut out = Vec::new();
    for source in SOURCES {
        for text in source.replace("\\\"", "\u{1}").split('"') {
            out.push(text.replace("\\n", "\n").replace("\\\\", "\\").replace('\u{1}', "\""));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Everything that takes a name or a path alone. Gives how often there was something.
fn same_name(name: &str) -> [usize; 4] {
    assert_eq!(coiman_cm::tree_is_test_folder(name).unwrap(), rust::is_test_folder_in_rust(name), "{name:?}");
    assert_eq!(coiman_cm::tree_is_module_file(name).unwrap(), rust::is_module_file_in_rust(name), "{name:?}");
    assert_eq!(coiman_cm::tree_is_root_package(name).unwrap(), rust::is_root_package_in_rust(name), "{name:?}");
    assert_eq!(coiman_cm::tree_hides_extension(name).unwrap(), rust::hides_extension_in_rust(name), "{name:?}");
    assert_eq!(coiman_cm::tree_project_badge(name).unwrap(), rust::project_badge_in_rust(name), "{name:?}");
    assert_eq!(coiman_cm::tree_is_test_file(name).unwrap(), file_icons::is_test_file_in_rust(name), "{name:?}");
    let role = FileRole::of_name_in_rust(name);
    // What the app calls turns the places of kinds into kinds.
    assert_eq!(FileRole::of_name(name), role, "{name:?}");
    assert_eq!(cm::role_of_name(name), role, "{name:?}");
    let page = rust::web_page_in_rust(name);
    assert_eq!(rust::web_page(name), page, "{name:?}");
    let kinds = [false, true].map(|beside| {
        let kind = rust::folder_kind_beside_in_rust(name, &[], beside);
        assert_eq!(KINDS[cm::folder_kind_beside(name, &[], beside)], kind, "{name:?} {beside}");
        kind
    });
    [role.class.is_some(), page.is_some(), kinds[1] != FolderKind::Plain, role.test].map(usize::from)
}

fn same_text(name: &str, text: &str) -> [usize; 3] {
    let role = FileRole::of_in_rust(name, text);
    assert_eq!(cm::role_of(name, text), role, "{name:?} {text:?}");
    [role.class.is_some(), role.runs, role.test].map(usize::from)
}

#[test]
fn what_coiman_has() {
    alone!();
    let texts = texts();
    for (at, text) in texts.iter().enumerate() {
        same_name(text);
        for folder in ["", "src/", "tests/", "a/pages/", "src/main/", "src\\test\\java\\"] {
            same_name(&format!("{folder}{text}"));
            same_name(&format!("{folder}{}", text.to_uppercase()));
            same_name(&format!("{folder}Test{text}"));
        }
        // Four of the names each, all of them in turn.
        for name in NAMES.iter().cycle().skip(at % NAMES.len()).step_by(5).take(4) {
            for ending in ENDINGS {
                same_text(&format!("{name}.{ending}"), text);
            }
        }
    }
    let all: Vec<&str> = texts.iter().map(String::as_str).collect();
    assert_eq!(cm::nested_files(&all), rust::nested_files_in_rust(&all));
}

#[test]
fn templates() {
    alone!();
    for template in rust::TEMPLATES {
        for name in ["", "a", "Card", "a.test.ts", "{folder}", "x{name}", "é日本", "package.json"] {
            for folder in [
                "",
                "a",
                "src/main/java",
                "src/main/java/org/demo",
                "x\\src\\test\\kotlin\\a",
                "src/main/go//b/",
                "a;b/c",
                "src/main/scala/a;b",
            ] {
                let text = coiman_cm::tree_template_text(template.label, name, folder).unwrap();
                assert_eq!(text, template.text_in_rust(name, folder), "{} {name:?} {folder:?}", template.label);
            }
        }
    }
    assert!(coiman_cm::tree_template_text("Nothing", "a", "b").is_err());
}

/// Comments over many lines, other spaces, and what only looks like the words that matter.
#[test]
fn lines_of_all_kinds() {
    alone!();
    let lines = [
        "/* class User",
        "*/",
        "class User */",
        "/* x */ class User",
        "/*/",
        "\u{a0}/* x",
        "cls User",
        "class\u{a0}User",
        "é class User {",
        "\tclass\u{b}User",
        "clazs User",
        "enam User; enum User",
        "class",
        "User",
        "import a.b.User;",
        "record User(int a)\r",
        "# é */",
        "typedef struct User User;",
        "x @interface User",
        "  @Test ",
        "  [Fact]\u{a0}",
    ];
    let mut random = Random::new();
    let mut found = 0;
    for _ in 0..40_000 {
        let text: Vec<&str> = (0..1 + random.below(6)).map(|_| random.one(&lines)).collect();
        let ending = random.one(&["java", "cs", "rs", "kt", "c", "go"]);
        found += same_text(&format!("User.{ending}"), &text.join("\n"))[0];
    }
    assert!(found > 5_000, "{found}");
}

const NAMES: [&str; 16] = [
    "User2",
    "x-test",
    "A",
    "a",
    "user",
    "User",
    "user_store",
    "Card",
    "index",
    "page",
    "+page",
    "useAuth",
    "É",
    "a.module",
    "x.test",
    "TestA",
];
const ENDINGS: [&str; 29] = [
    "less", "java", "kt", "scala", "groovy", "cs", "rs", "go", "swift", "c", "h", "hpp", "ts", "js", "tsx", "jsx",
    "vue", "svelte", "css", "scss", "py", "rb", "php", "dart", "ex", "map", "d.ts", "txt", "JAVA",
];
const FOLDERS: [&str; 34] = [
    "src",
    "main",
    "test",
    "java",
    "kotlin",
    "go",
    "commonMain",
    "androidTest",
    "resources",
    "Resources",
    "app",
    "pages",
    "routes",
    "(x)",
    "[id]",
    ":id",
    "api",
    "blog",
    "target",
    "build",
    "bin",
    "obj",
    "lib",
    "tests",
    "App.Tests",
    "foo_spec",
    "testdata",
    "fixtures",
    "org",
    "é",
    "İ",
    "",
    "public",
    "components",
];

/// Paths of folders and files that projects have, in any order.
#[test]
fn random_paths() {
    alone!();
    let mut random = Random::new();
    let mut sum = [0; 4];
    for _ in 0..60_000 {
        let mut path = String::new();
        for _ in 0..random.below(6) {
            path += random.one(&FOLDERS);
            path += random.one(&["/", "/", "/", "\\", "//"]);
        }
        match random.below(4) {
            // A page of a web framework, or nearly one.
            3 => {
                path += random.one(&["app/", "pages/", "routes/", "src\\app\\", "routes/pages/"]);
                path += random.one(&["", "", "blog/", "(x)/", "[id]/", ":id/", "api/", "_a/", "test/"]);
                path += random
                    .one(&["page", "route", "+page", "+server", "index", "about", "api", "_app", "a.b", "(y)", "[id]"]);
                path += random.one(&[".tsx", ".js", ".vue", ".svelte", ".mdx", ".css", ".TS", ""]);
            }
            0 => {}
            1 => path += random.one(&FOLDERS),
            _ => path += &format!("{}.{}", random.one(&NAMES), random.one(&ENDINGS)),
        }
        for (all, one) in sum.iter_mut().zip(same_name(&path)) {
            *all += one;
        }
        let children: Vec<(String, bool)> = (0..random.below(5))
            .map(|_| match random.below(4) {
                0 => (random.one(&FOLDERS).to_owned(), random.below(3) > 0),
                1 => ("__init__.py".to_owned(), random.below(3) == 0),
                2 => (format!("{}_test.go", random.one(&NAMES)), random.below(6) == 0),
                _ => (format!("{}.{}", random.one(&NAMES), random.one(&ENDINGS)), random.below(6) == 0),
            })
            .collect();
        let children: Vec<(&str, bool)> = children.iter().map(|c| (c.0.as_str(), c.1)).collect();
        let beside = random.below(2) == 0;
        let want = rust::folder_kind_beside_in_rust(&path, &children, beside);
        assert_eq!(rust::folder_kind_beside(&path, &children, beside), want);
        assert_eq!(KINDS[cm::folder_kind_beside(&path, &children, beside)], want, "{path:?} {children:?} {beside}");
    }
    assert!(sum.iter().all(|n| *n > 2_000), "{sum:?}");
}

const WORDS: [&str; 74] = [
    "class",
    "class",
    "class",
    "struct",
    "union",
    "enum",
    "interface",
    "protocol",
    "@interface",
    "record",
    "object",
    "defmodule",
    "module",
    "trait",
    "mixin",
    "type",
    "abstract",
    "annotation",
    "typedef",
    "public",
    "data",
    "A",
    "A",
    "a",
    "User",
    "user",
    "UserStore",
    "user_store",
    "Card",
    "É",
    "A<T>",
    "User:",
    "A{",
    "{",
    "}",
    "struct{",
    "interface{",
    "=",
    "//",
    "/*",
    "*/",
    "*",
    "#",
    "--",
    ";",
    "@Test",
    "@Test(x)",
    "@ParameterizedTest",
    "[Fact]",
    "[Test]",
    "[Test]x",
    "TEST(A,",
    "TEST_F(",
    "BOOST_AUTO_TEST_CASE(a)",
    "XCTestCase",
    "package:test/a",
    "RSpec.describe",
    "Minitest::Test",
    "extends",
    "TestCase",
    "use",
    "ExUnit.Case",
    "unittest.TestCase",
    "fn",
    "main()",
    "fun main()",
    "app.listen(3)",
    "<html>",
    "void main(",
    "\u{a0}",
    "\u{85}",
    "日本",
    "package main",
    "int main() {}",
];

/// Words of many languages in any order, as the text of files of all kinds.
#[test]
fn random_texts() {
    alone!();
    let mut random = Random::new();
    let mut sum = [0; 3];
    for _ in 0..120_000 {
        let mut text = String::new();
        let short = random.one(&NAMES);
        if random.below(3) == 0 {
            // Something with the name of the file.
            let keyword = random.one(&["type", "type", "class", "struct", "enum", "interface", "trait", "record"]);
            let after = random.one(&[
                "",
                " {",
                " struct",
                " struct{",
                " struct {",
                " interface",
                " interface{",
                " func()",
                "<T>",
            ]);
            text = format!("{}{keyword} {short}{after}\n", random.one(&["", "", "pub ", "typedef ", "enum "]));
        }
        for _ in 0..random.below(14) {
            text += random.one(&WORDS);
            text += random.one(&[" ", " ", " ", " ", "\n", "\n  ", "\r\n", "\t"]);
        }
        let folder = random.one(&["", "", "", "pages/", "test/", "src/routes/"]);
        let ending = if random.below(8) == 0 { "go" } else { random.one(&ENDINGS) };
        let name = format!("{folder}{short}.{ending}");
        for (all, one) in sum.iter_mut().zip(same_text(&name, &text)) {
            *all += one;
        }
    }
    assert!(sum.iter().all(|n| *n > 2_000), "{sum:?}");
}

/// Folders of files whose names go with each other.
#[test]
fn random_folders() {
    alone!();
    let mut random = Random::new();
    let mut sum = 0;
    for _ in 0..20_000 {
        let names: Vec<String> = (0..random.below(16))
            .map(|_| {
                let middle = random.one(&["", "", "", ".test", ".spec", ".min", ".d", ".module", ".js", ".css"]);
                let ending = random
                    .one(&["ts", "tsx", "js", "jsx", "map", "css", "scss", "sass", "less", "vue", "svelte", "html"]);
                format!("{}{middle}.{ending}", random.one(&["a", "a", "a", "b", ""]))
            })
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let want = rust::nested_files_in_rust(&names);
        sum += want.len();
        assert_eq!(cm::nested_files(&names), want, "{names:?}");
    }
    assert!(sum > 20_000, "{sum}");
}
