//! Coiman IDE as an Android app: the system starts the native Activity, which calls
//! [`android_main`]; that opens the same editor the desktop has, in the phone's window.
//!
//! Coiman opens and edits files in its own storage (step 1 of `docs/ANDROID-APP.md`), and its
//! terminal runs a shell: the APK's own Linux system when it carries one (step 4, unpacked into
//! `files/usr` on the first start), else Android's `/system/bin/sh`.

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
    let unpacked = app.internal_data_path().and_then(|dir| system(&app, &dir));
    coiman_core::applog::start();
    coiman_core::applog::info("started on Android");
    if let Some(line) = unpacked {
        coiman_core::applog::info(&line);
    }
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

/// The APK's Linux system, when it carries one: unpacked into `files/usr` the first time, then
/// its shell and programs are what the terminal and Run start. Without one, Android's shell.
/// Says what an unpacking did, for the log (which isn't started yet: nothing else runs here).
#[cfg(target_os = "android")]
fn system(app: &AndroidApp, home: &std::path::Path) -> Option<String> {
    use coiman_core::terminal::bootstrap;
    // `files/usr`, beside `HOME` (`files`): the folder the system was built for.
    let prefix = home.join("usr");
    let mut said = None;
    if !bootstrap::installed(&prefix)
        && let Some(asset) = app.asset_manager().open(c"bootstrap-aarch64.zip")
    {
        let mut asset = asset;
        let started = std::time::Instant::now();
        let result = match asset.buffer() {
            Ok(bytes) => bootstrap::install(std::io::Cursor::new(bytes), &prefix, &mut |target, at| {
                std::os::unix::fs::symlink(target, at)
            }),
            Err(e) => Err(e.to_string()),
        };
        said = Some(match result {
            Ok(done) => format!(
                "unpacked the Linux system: {} files, {} links in {:.1} s",
                done.files,
                done.links,
                started.elapsed().as_secs_f64()
            ),
            Err(e) => format!("the Linux system wasn't unpacked: {e}"),
        });
    }
    let vars = if bootstrap::installed(&prefix) {
        bootstrap::environment(&prefix, home)
    } else {
        vec![("SHELL".to_owned(), "/system/bin/sh".to_owned())]
    };
    for (name, value) in vars {
        // SAFETY: before the log and the window start any thread.
        unsafe { std::env::set_var(name, value) };
    }
    let _ = std::fs::create_dir_all(prefix.join("tmp"));
    said
}
