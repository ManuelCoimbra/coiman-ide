//! Coiman IDE as an Android app: the system starts the native Activity, which calls
//! [`android_main`]; that opens the same editor the desktop has, in the phone's window.
//!
//! Step 1 of `docs/ANDROID-APP.md`: Coiman opens and edits files in its own storage. Programs
//! (Run, Git, the terminal) come with the Termux bridge in a later step.

#[cfg(target_os = "android")]
use winit::platform::android::activity::AndroidApp;

/// Where the system starts the app.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    // Settings, the session and the log go in the app's own folder: Android sets no HOME.
    if let Some(dir) = app.internal_data_path() {
        let projects = dir.join("projects");
        let _ = std::fs::create_dir_all(&projects);
        // SAFETY: first thing in the app, before any thread starts.
        unsafe {
            std::env::set_var("HOME", &dir);
            std::env::set_var("XDG_CONFIG_HOME", dir.join("config"));
            std::env::set_var("TMPDIR", dir.join("tmp"));
        }
        let _ = std::fs::create_dir_all(dir.join("tmp"));
    }
    coiman_core::applog::start();
    coiman_core::applog::info("started on Android");
    let start = std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join("projects"));
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    let result = eframe::run_native(
        "Coiman IDE",
        options,
        Box::new(move |cc| Ok(Box::new(coiman_ide::CodeApp::new(start, &cc.egui_ctx)))),
    );
    if let Err(e) = result {
        coiman_core::applog::warn(&format!("the window closed with an error: {e}"));
    }
    coiman_core::applog::close();
}
