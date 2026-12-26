//! Compiles the components in CM, as C that `scripts/build-cm.py` made of them. So Coiman needs no CM compiler, only the C compiler
//! that its grammars need too.

fn main() {
    println!("cargo::rerun-if-changed=generated/coiman.c");
    let mut build = cc::Build::new();
    // Always optimized. With 3, what GCC makes of the loops over a text takes a third less time than with 2.
    build.file("generated/coiman.c").std("c11").opt_level(3).warnings(false).flag_if_supported("-w");
    // ARM's compilers would else make one step of `a * b + c`, which rounds once and not twice: colors would have other last
    // digits there than on other computers, and than in Rust.
    build.flag_if_supported("-ffp-contract=off");
    let target = |what: &str| std::env::var(format!("CARGO_CFG_TARGET_{what}")).unwrap_or_default();
    if target("FAMILY").contains("unix") {
        // With it, a call that CM gave up frees its memory. CM can't do that on Windows, where that memory stays in use.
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
