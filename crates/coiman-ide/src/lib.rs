//! Coiman IDE — a lightweight VS Code–style editor built with egui.
//!
//! The desktop program (`main.rs`) only calls [`run_desktop`]. A port to another platform (the
//! Android build) uses the rest: it creates a [`CodeApp`] in its own eframe shell, hands it files
//! with [`open_file`] and [`open_folder`], and fits itself in with the [`hooks`] here and in
//! `coiman_core::platform` and `coiman_core::selection`, without editing Coiman's source.

// t! and tn!: interface text in the chosen language (coiman_core::i18n).
#[macro_use]
extern crate coiman_core;

mod app;
pub mod hooks;
mod ui;

pub use app::CodeApp;

use std::path::{Path, PathBuf};

/// Opens a file in the editor, as File > Open does.
pub fn open_file(app: &mut CodeApp, path: &Path) {
    app.open_file(path);
}

/// Opens a project folder, as File > Open Folder does.
pub fn open_folder(app: &mut CodeApp, path: PathBuf) {
    app.open_folder(path);
}

/// The current theme's colors, for a port's own widgets to match.
pub fn theme_colors() -> coiman_core::appearance::theme::Palette<egui::Color32> {
    ui::theme::colors()
}

// Core modules, re-exported so `crate::buffer::...` paths keep working.
pub(crate) use coiman_core::{
    editor::buffer, editor::commands, editor::document, editor::edit_ops, language::syntax, project::finder,
    project::session, project::watcher, settings,
};

/// The icon the window starts with. On Windows none: eframe would set it over the one in the
/// theme's accent (`theme::set`), which comes before the first frame.
fn first_icon() -> egui::IconData {
    if cfg!(windows) { egui::IconData::default() } else { app_icon() }
}

/// The window's icon (title bar, taskbar, Alt+Tab), from the icon's 256-pixel picture.
fn app_icon() -> egui::IconData {
    let png = include_bytes!("../../../assets/icon/coiman-256.png");
    match image::load_from_memory(png) {
        Ok(img) => {
            let rgba = img.into_rgba8();
            let (width, height) = rgba.dimensions();
            egui::IconData { rgba: rgba.into_raw(), width, height }
        }
        Err(_) => egui::IconData::default(),
    }
}

/// Under Wayland the taskbar shows the icon of the launcher file named after the app id. Run
/// from the tar.gz, an AppImage or a build there is none, so one is written to
/// `~/.local/share` (see `coiman_core::desktop_entry`). Packages bring their own.
#[cfg(target_os = "linux")]
fn launcher_entry() {
    use coiman_core::desktop_entry::{self, DataDirs, Icons};
    if std::env::var_os("FLATPAK_ID").is_some() || std::env::var_os("SNAP").is_some() {
        return;
    }
    // An AppImage runs from a temporary mount; the launcher has to start the AppImage itself.
    let program = match std::env::var_os("APPIMAGE") {
        Some(image) => PathBuf::from(image),
        None => match std::env::current_exe() {
            Ok(exe) => exe,
            Err(_) => return,
        },
    };
    let Some(dirs) = DataDirs::from_env() else { return };
    let icons = Icons {
        png: &[
            (48, include_bytes!("../../../assets/icon/coiman-48.png")),
            (128, include_bytes!("../../../assets/icon/coiman-128.png")),
            (256, include_bytes!("../../../assets/icon/coiman-256.png")),
        ],
        svg: include_bytes!("../../../assets/icon/coiman.svg"),
    };
    match desktop_entry::ensure(&dirs, &program, &icons) {
        Ok(true) => {
            coiman_core::applog::info(&format!("wrote the launcher entry for {}", program.display()));
            // KDE reads launchers from its cache; have it notice the new one.
            for tool in ["kbuildsycoca6", "kbuildsycoca5"] {
                if std::process::Command::new(tool)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .is_ok()
                {
                    break;
                }
            }
        }
        Ok(false) => {}
        Err(e) => coiman_core::applog::warn(&format!("couldn't write the launcher entry: {e}")),
    }
}

/// Opened from the Finder or the Dock, a Mac program gets only `/usr/bin:/bin:/usr/sbin:/sbin`,
/// so Homebrew's tools, cargo and the rest go missing. The login shell's PATH has them: it goes
/// first, then whatever the program was given that it lacks. Three seconds at most.
#[cfg(target_os = "macos")]
fn login_shell_path() -> Option<std::ffi::OsString> {
    use std::process::{Command, Stdio};
    let shell = std::env::var_os("SHELL").filter(|s| !s.is_empty()).unwrap_or_else(|| "/bin/zsh".into());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let out = Command::new(shell)
            .args(["-l", "-c", "printf %s \"$PATH\""])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        let _ = tx.send(out);
    });
    let out = rx.recv_timeout(std::time::Duration::from_secs(3)).ok()?.ok()?;
    let login = String::from_utf8(out.stdout).ok().filter(|p| out.status.success() && p.contains('/'))?;
    let mut dirs: Vec<std::path::PathBuf> = std::env::split_paths(&login).collect();
    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    std::env::join_paths(dirs).ok()
}

/// Runs the desktop app: reads the command line, opens the window, and returns when it closes.
pub fn run_desktop() -> eframe::Result {
    let started = std::time::Instant::now();
    // MinGW installed but not on PATH (the usual for a course's setup): add its folder,
    // so Run's make finds gcc, and gdb and the programs it debugs find their DLLs.
    let mingw = coiman_core::build::c_build::mingw_dir_off_path();
    if let Some(dir) = &mingw
        && let Some(path) = coiman_core::build::c_build::path_with(&std::env::var_os("PATH").unwrap_or_default(), dir)
    {
        // SAFETY: first thing in main, before any thread starts.
        unsafe { std::env::set_var("PATH", path) };
    }
    #[cfg(target_os = "macos")]
    let login_path = login_shell_path();
    #[cfg(target_os = "macos")]
    if let Some(path) = &login_path {
        // SAFETY: first thing in main, before any thread but the finished shell's starts.
        unsafe { std::env::set_var("PATH", path) };
    }
    let adopted = coiman_core::settings::adopt_old_config();
    let new_install = coiman_core::settings::user_settings_path().is_some_and(|p| !p.exists());
    app::extensions::plugins::packs::first_run_packs();
    let theme = coiman_core::settings::settle_color_theme(new_install);
    coiman_core::applog::start();
    for what in adopted.into_iter().chain(theme) {
        coiman_core::applog::info(&what);
    }
    #[cfg(target_os = "macos")]
    if login_path.is_some() {
        coiman_core::applog::info("PATH taken from the login shell");
    }
    if let Some(dir) = mingw {
        coiman_core::applog::info(&format!("MinGW not on PATH: added {}", dir.display()));
    }
    // Proves the crash log in the real app.
    let test_panic = std::env::var("COIMAN_TEST_PANIC").ok();
    if test_panic.as_deref() == Some("main") {
        panic!("COIMAN_TEST_PANIC was set to main");
    }
    if test_panic.is_some() {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(2));
            panic!("COIMAN_TEST_PANIC was set");
        });
    }
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("--version" | "-V")) {
        println!("coiman-ide {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    // `--measure-startup <file>`: write the time to the first frame to <file>
    // and exit (used by scripts/bench.ps1). `--measure-typing <file>` goes on until a typed
    // letter is on the screen (used by scripts/startup.py).
    let startup_probe = match args.first().map(String::as_str) {
        Some(option @ ("--measure-startup" | "--measure-typing")) if args.len() >= 2 => {
            let typing = option == "--measure-typing";
            let file = PathBuf::from(args.remove(1));
            args.remove(0);
            Some((typing, file))
        }
        _ => None,
    };
    // Optional argument: a folder (opened in the explorer) or a file.
    let start_path = args.first().map(PathBuf::from);

    #[cfg(target_os = "linux")]
    launcher_entry();
    let saved_window = session::load().and_then(|s| s.window);
    let size = saved_window.map_or([1280.0, 800.0], |w| [w.width, w.height]);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Coiman IDE")
            // What Linux desktops match against the launcher (its StartupWMClass) and the
            // Wayland app id, so the window gets the launcher's icon and grouping.
            .with_app_id(coiman_core::desktop_entry::app_id(std::env::var("SNAP_INSTANCE_NAME").ok().as_deref()))
            .with_icon(std::sync::Arc::new(first_icon()))
            .with_inner_size(size)
            .with_maximized(saved_window.is_some_and(|w| w.maximized))
            .with_min_inner_size([640.0, 400.0])
            // The app draws its own title bar (menus, title, window buttons).
            .with_decorations(false),
        ..Default::default()
    };

    let result = eframe::run_native(
        "Coiman IDE",
        options,
        Box::new(move |cc| {
            // Time until here is window + GPU context creation inside eframe.
            let window_ready = started.elapsed();
            let mut app = app::CodeApp::new(start_path, &cc.egui_ctx);
            // How long starting took, step by step, for a slow start to be told apart.
            coiman_core::applog::info(&format!(
                "startup: window ready after {} ms, app ready after {} ms",
                window_ready.as_millis(),
                started.elapsed().as_millis()
            ));
            app.first_frame_from = Some(started);
            app.startup_probe = startup_probe.map(|(typing, out)| app::startup::Probe {
                started,
                window_ready,
                out,
                typing,
                first_frame: None,
                typed: 0,
                done: false,
            });
            Ok(Box::new(app))
        }),
    );
    coiman_core::language::lsp::wait_for_stopped();
    coiman_core::applog::close();
    result
}
