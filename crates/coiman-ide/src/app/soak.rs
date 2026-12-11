//! The soak test: the whole window, drawn frame after frame for as long as asked, while files
//! are opened, typed in, undone, saved, searched and closed and panels are shown. It catches
//! what only shows after hours: memory that grows, frames that get slower, a panic.
//!
//! It's ignored by `cargo test`. Run it with its own config folder, so nothing of yours is
//! touched, and watch the process's memory from outside (`scripts/soak.ps1` does both):
//!
//! ```text
//! SOAK_MINUTES=120 cargo test -p coiman-ide --lib soak -- --ignored --nocapture
//! ```

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use coiman_core::editor::commands::Command;
use egui::{Event, Key, Modifiers, Pos2, Rect, Vec2};

use super::CodeApp;

/// The project it works in: a copy of coiman-core's sources, so saving changes nothing real.
fn project() -> PathBuf {
    let to = std::env::temp_dir().join(format!("coiman-soak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&to);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../coiman-core/src"), &to.join("src"));
    to
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
}

#[test]
#[ignore = "runs for SOAK_MINUTES (default 1): scripts/soak.ps1"]
fn soak() {
    let minutes: f64 = std::env::var("SOAK_MINUTES").ok().and_then(|m| m.parse().ok()).unwrap_or(1.0);
    let config = coiman_core::settings::config_dir().expect("a config folder");
    assert!(
        config.to_string_lossy().contains("soak"),
        "run it with APPDATA (or XDG_CONFIG_HOME) set to a folder of its own: {}",
        config.display()
    );
    let root = project();
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    files.sort();
    let bytes =
        |files: &[PathBuf]| files.iter().filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum::<u64>();
    let bytes_at_start = bytes(&files);

    let ctx = egui::Context::default();
    let mut app = CodeApp::new(Some(root.clone()), &ctx);
    let frame = |app: &mut CodeApp, events: Vec<Event>| {
        let screen = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 1000.0)));
        let input = egui::RawInput { events, screen_rect: screen, focused: true, ..Default::default() };
        let started = Instant::now();
        let mut output = ctx.run_ui(input, |ui| {
            app.frame_started(ui.ctx());
            app.draw_frame(ui);
            app.frame_ended(started);
        });
        output.textures_delta.clear();
        started.elapsed()
    };

    let end = Instant::now() + Duration::from_secs_f64(minutes * 60.0);
    let begun = Instant::now();
    let (mut round, mut frames, mut slowest) = (0usize, 0usize, Duration::ZERO);
    let mut window = (Duration::ZERO, 0u32);
    let mut next_report = Instant::now();
    let ctrl = Modifiers::COMMAND;
    while Instant::now() < end {
        let file = &files[round % files.len()];
        app.open_file(file);
        let mut run = |app: &mut CodeApp, events: Vec<Event>| {
            let took = frame(app, events);
            frames += 1;
            slowest = slowest.max(took);
            window.0 += took;
            window.1 += 1;
        };
        run(&mut app, vec![]);
        // Type a line at the end of the file, then take it back.
        run(&mut app, vec![key(Key::End, ctrl), key(Key::Enter, Modifiers::NONE)]);
        for word in ["// soak ", "round ", &round.to_string()] {
            run(&mut app, vec![Event::Text(word.to_owned())]);
        }
        for _ in 0..4 {
            run(&mut app, vec![key(Key::Z, ctrl)]);
        }
        // Scroll through it.
        for _ in 0..5 {
            run(&mut app, vec![key(Key::PageDown, Modifiers::NONE)]);
        }
        run(&mut app, vec![key(Key::Home, ctrl)]);
        // Find a word in it.
        run(&mut app, vec![key(Key::F, ctrl)]);
        run(&mut app, vec![Event::Text("fn".to_owned())]);
        run(&mut app, vec![key(Key::Enter, Modifiers::NONE)]);
        run(&mut app, vec![key(Key::Escape, Modifiers::NONE)]);
        // Panels, every few rounds; a save; and tabs closed so a few stay open.
        match round % 6 {
            0 => app.run_command(&ctx, Command::ShowProblems),
            2 => app.run_command(&ctx, Command::ShowOutput),
            4 => app.run_command(&ctx, Command::Save),
            _ => {}
        }
        run(&mut app, vec![]);
        // Back to three open files every eight rounds, so what stays open doesn't grow.
        if round % 8 == 7 {
            for _ in 0..20 {
                if app.docs.len() <= 3 {
                    break;
                }
                app.run_command(&ctx, Command::CloseTab);
                run(&mut app, vec![]);
            }
            assert!(app.docs.len() <= 3, "{} files stay open after closing", app.docs.len());
        }
        round += 1;
        if Instant::now() >= next_report {
            let average = window.0.checked_div(window.1).unwrap_or_default();
            println!(
                "soak {:>6.1} min: {round} rounds, {frames} frames, {} open, frame {:.1} ms on average, slowest {:.0} ms, files {:+} bytes, {} layers, {} stored",
                begun.elapsed().as_secs_f64() / 60.0,
                app.docs.len(),
                average.as_secs_f64() * 1000.0,
                slowest.as_secs_f64() * 1000.0,
                bytes(&files) as i64 - bytes_at_start as i64,
                ctx.memory(|m| m.layer_ids().count()),
                ctx.data(|d| d.len()),
            );
            window = (Duration::ZERO, 0);
            next_report = Instant::now() + Duration::from_secs(60);
        }
    }
    println!("soak done: {round} rounds, {frames} frames in {minutes} min");
    assert!(round > 0);
    // Each round takes back what it typed, so what was saved is what was there.
    let grown = bytes(&files) as i64 - bytes_at_start as i64;
    println!("soak files: {grown:+} bytes against the start");
    let _ = std::fs::remove_dir_all(&root);
}
