//! Makes C from the rules of the project tree in CM, and compiles it into the program. `CM` names the compiler.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo::rerun-if-changed=../src");
    println!("cargo::rerun-if-env-changed=CM");
    let cm = std::env::var("CM").unwrap_or_else(|_| "cm".to_owned());
    println!("cargo::rerun-if-changed={cm}");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("set by Cargo")).join("library.c");
    let made = Command::new(&cm).args(["emit-c", "--lib", "../src/library.cm", "-o"]).arg(&out).status();
    assert!(made.is_ok_and(|s| s.success()), "`{cm} emit-c --lib` failed: `CM` names the compiler");
    // As `cm build` does, whatever this program is built with. It prefers `clang` too: `gcc` makes this code slower.
    let mut build = cc::Build::new();
    let clang = Command::new("clang").arg("--version").output().is_ok_and(|o| o.status.success());
    if clang && std::env::var_os("CC").is_none() {
        build.compiler("clang");
    }
    build.file(out).std("c11").opt_level(2).warnings(false).compile("library");
    if std::env::var("CARGO_CFG_TARGET_FAMILY").is_ok_and(|f| f == "unix") {
        println!("cargo::rustc-link-lib=m");
    }
}
