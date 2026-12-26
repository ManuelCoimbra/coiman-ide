//! Compiles the components in CM, as C that `scripts/build-cm.py` made of them. So Coiman needs no CM compiler, only the C compiler
//! that its grammars need too.

fn main() {
    println!("cargo::rerun-if-changed=generated/coiman.c");
    let mut build = cc::Build::new();
    build.file("generated/coiman.c").std("c11").opt_level(2).warnings(false).flag_if_supported("-w");
    let target = |what: &str| std::env::var(format!("CARGO_CFG_TARGET_{what}")).unwrap_or_default();
    if target("OS") == "macos" || (target("OS") == "linux" && target("ENV") == "gnu") {
        // With it, a call that CM gave up frees its memory. Elsewhere that memory stays in use: CM can't do it on Windows, and
        // programs in Rust for Android are linked without a function that it needs.
        build.flag_if_supported("-fexceptions");
    }
    if target("ENV") == "msvc" {
        // The text in it is UTF-8, not in the computer's own code page.
        build.flag("/utf-8");
    }
    build.compile("coiman_cm");
    if target("FAMILY").contains("unix") {
        println!("cargo::rustc-link-lib=m");
    }
}
