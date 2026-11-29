//! Puts WebView2Loader.dll (the web engine's loader, Microsoft's, redistributable; see
//! packaging/windows/webview2/NOTICE.txt) beside the program it's built into: on Windows the
//! program imports it, and it isn't part of Windows.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x64",
        // Only x64 comes with Coiman; elsewhere the program doesn't find its loader and says so.
        _ => "none",
    };
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../packaging/windows/webview2")
        .join(arch)
        .join("WebView2Loader.dll");
    println!("cargo:rerun-if-changed={}", source.display());
    if !source.is_file() {
        println!("cargo:warning=WebView2Loader.dll isn't in packaging/windows/webview2: the preview won't start");
        return;
    }
    // OUT_DIR is target/<profile>/build/<crate>-<hash>/out, or .../build/<crate>/<hash>/out since
    // Cargo 1.100: the profile folder holds `build`.
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let build = out.ancestors().find(|p| p.file_name().is_some_and(|n| n == "build"));
    let Some(profile) = build.and_then(|b| b.parent()) else {
        println!("cargo:warning=WebView2Loader.dll wasn't put beside the program: the preview won't start");
        return;
    };
    if let Err(e) = std::fs::copy(&source, profile.join("WebView2Loader.dll")) {
        // It may be in use, by a preview that is open: then it's there already.
        println!("cargo:warning=WebView2Loader.dll: {e}");
    }
}
