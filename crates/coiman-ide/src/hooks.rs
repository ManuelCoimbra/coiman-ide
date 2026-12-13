//! Hooks for a port of Coiman to another platform (the Android build), so it can add to the
//! window without editing Coiman's source. Each is set once, before the app is created; only the
//! first call counts, and it says whether it did. The desktop sets none.
//!
//! The rest of what a port needs is in `coiman_core`: `platform` (running programs another way)
//! and `selection` (where the selected text is, for a platform text bar).

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Draws something of the port's own.
pub type UiHook = Box<dyn Fn(&mut egui::Ui) + Send + Sync>;

/// Called when something happens.
pub type Notify = Box<dyn Fn() + Send + Sync>;

/// The part of the window that nothing of the system's covers, in pixels: left, top, right, bottom.
pub type ClearArea = Box<dyn Fn() -> Option<[i32; 4]> + Send + Sync>;

/// Connects to the screen that programs draw their windows on: what it sends, and where to send.
pub type ScreenConnection = Box<dyn Fn() -> Option<(Box<dyn Read + Send>, Box<dyn Write + Send>)> + Send + Sync>;

static SCREEN: OnceLock<ScreenConnection> = OnceLock::new();
static CLEAR_AREA: OnceLock<ClearArea> = OnceLock::new();
static STATUS_BAR: OnceLock<UiHook> = OnceLock::new();
static TEXT_TAPPED: OnceLock<Notify> = OnceLock::new();

/// Adds a widget at the right end of the status bar (on Android, the soft keyboard's button).
/// It's drawn right to left, so it's the item furthest right.
pub fn set_status_bar_item(draw: UiHook) -> bool {
    STATUS_BAR.set(draw).is_ok()
}

/// Called when the editor or a terminal is clicked or tapped to type in (on Android, to bring
/// the soft keyboard back).
pub fn set_text_tapped(notify: Notify) -> bool {
    TEXT_TAPPED.set(notify).is_ok()
}

/// What a file dialog asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickKind {
    /// A file to open.
    #[default]
    File,
    /// A folder to open.
    Folder,
    /// Where to save a file.
    Save,
}

/// A file dialog's request, for a port's picker.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PickRequest {
    pub kind: PickKind,
    /// The dialog's title.
    pub title: Option<String>,
    /// The folder it opens in.
    pub directory: Option<PathBuf>,
    /// The name a save starts with.
    pub file_name: Option<String>,
    /// Kinds of file to show: a name and its extensions (`*` for all).
    pub filters: Vec<(String, Vec<String>)>,
}

/// Answers a file dialog: the path chosen, or `None` when cancelled. It waits for the answer.
pub type FilePicker = Box<dyn Fn(&PickRequest) -> Option<PathBuf> + Send + Sync>;

static FILE_PICKER: OnceLock<FilePicker> = OnceLock::new();

/// Shows the port's own file dialogs in place of the system's (on Android, the system's
/// document picker). Android has no other.
pub fn set_file_picker(picker: FilePicker) -> bool {
    FILE_PICKER.set(picker).is_ok()
}

/// The port's file picker, if it set one.
pub(crate) fn file_picker() -> Option<&'static FilePicker> {
    FILE_PICKER.get()
}

/// Draws the port's status bar item, if it set one.
pub(crate) fn status_bar_item(ui: &mut egui::Ui) {
    if let Some(draw) = STATUS_BAR.get() {
        draw(ui);
    }
}

/// Says which part of the window to draw in, asked before each frame: on Android, what the status
/// and navigation bars and the keyboard leave free. The port asks for a frame when it changes.
pub fn set_clear_area(area: ClearArea) -> bool {
    CLEAR_AREA.set(area).is_ok()
}

/// Gives Coiman a screen to show in a tab: where programs with windows draw when the system has no
/// place for them (on Android, a virtual one, spoken to as `coiman_core::screen` does). Asked for
/// again and again on a thread of its own while there is none.
pub fn set_screen(connect: ScreenConnection) -> bool {
    SCREEN.set(connect).is_ok()
}

pub(crate) fn has_screen() -> bool {
    SCREEN.get().is_some()
}

pub(crate) fn screen() -> Option<(Box<dyn Read + Send>, Box<dyn Write + Send>)> {
    SCREEN.get()?()
}

/// The system's clipboard, where egui knows none (Android): what is on it, and to put text there.
pub struct Clipboard {
    pub get: Box<dyn Fn() -> String + Send + Sync>,
    pub set: Box<dyn Fn(&str) + Send + Sync>,
}

static CLIPBOARD: OnceLock<Clipboard> = OnceLock::new();
static PASTE: AtomicBool = AtomicBool::new(false);

pub fn set_clipboard(clipboard: Clipboard) -> bool {
    CLIPBOARD.set(clipboard).is_ok()
}

/// Pastes into what has the keyboard, as Ctrl+V would.
pub(crate) fn paste(ctx: &egui::Context) {
    if CLIPBOARD.get().is_some() {
        PASTE.store(true, Ordering::Relaxed);
        ctx.request_repaint();
    } else {
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
    }
}

/// Pasting takes the text from the port's clipboard.
pub(crate) fn pasted(events: &mut Vec<egui::Event>) {
    let Some(clipboard) = CLIPBOARD.get() else { return };
    if PASTE.swap(false, Ordering::Relaxed) {
        events.push(egui::Event::Paste(String::new()));
    }
    for event in events {
        if let egui::Event::Paste(text) = event {
            *text = (clipboard.get)();
        }
    }
}

/// What was copied in this frame goes on the port's clipboard.
pub(crate) fn copied(ctx: &egui::Context) {
    let Some(clipboard) = CLIPBOARD.get() else { return };
    ctx.output(|o| {
        for command in &o.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                (clipboard.set)(text);
            }
        }
    });
}

/// Whether this is a phone or a tablet, with a keyboard on its screen.
pub(crate) fn has_clear_area() -> bool {
    CLEAR_AREA.get().is_some()
}

/// What the system covers of a window this big (in points), at each side.
pub(crate) fn covered(window: egui::Vec2, pixels_per_point: f32) -> Option<egui::SafeAreaInsets> {
    covered_by(CLEAR_AREA.get()?()?, window, pixels_per_point)
}

fn covered_by(area: [i32; 4], window: egui::Vec2, pixels_per_point: f32) -> Option<egui::SafeAreaInsets> {
    let [left, top, right, bottom] = area.map(|v| v as f32 / pixels_per_point);
    // Nothing yet, or from before the phone was turned.
    if right - left < 1.0 || bottom - top < 1.0 || left > window.x || top > window.y {
        return None;
    }
    Some(egui::SafeAreaInsets(egui::epaint::MarginF32 {
        left: left.max(0.0),
        right: (window.x - right).max(0.0),
        top: top.max(0.0),
        bottom: (window.y - bottom).max(0.0),
    }))
}

/// Tells the port the text was clicked to type in.
pub(crate) fn text_tapped() {
    #[cfg(test)]
    taps::HERE.with(|n| n.set(n.get() + 1));
    if let Some(notify) = TEXT_TAPPED.get() {
        notify();
    }
}

/// [`text_tapped`] calls on this thread, for tests that run beside each other.
#[cfg(test)]
#[allow(clippy::missing_const_for_thread_local, reason = "it is const: the lint misfires on it")]
pub(crate) mod taps {
    thread_local! {
        pub(crate) static HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn what_the_system_covers_is_left_free() {
        // A phone of 1080 x 2400 pixels, 3 to a point, with its bars and then its keyboard.
        let window = egui::vec2(360.0, 800.0);
        let at = |area| covered_by(area, window, 3.0).map(|s| (s.0.left, s.0.top, s.0.right, s.0.bottom));
        assert_eq!(at([0, 90, 1080, 2271]), Some((0.0, 30.0, 0.0, 43.0)));
        assert_eq!(at([0, 90, 1080, 1500]), Some((0.0, 30.0, 0.0, 300.0)));
        assert_eq!(at([0, 0, 1080, 2400]), Some((0.0, 0.0, 0.0, 0.0)));
        assert_eq!(at([0, 0, 0, 0]), None, "not known yet");
        assert_eq!(at([0, 90, 2400, 1080]), Some((0.0, 30.0, 0.0, 440.0)), "turned: never past the window");
    }

    #[test]
    fn hooks_are_set_once_and_called() {
        static TAPS: AtomicUsize = AtomicUsize::new(0);
        static DRAWN: AtomicUsize = AtomicUsize::new(0);
        assert!(set_text_tapped(Box::new(|| {
            TAPS.fetch_add(1, Ordering::Relaxed);
        })));
        assert!(!set_text_tapped(Box::new(|| {})), "a second one is refused");
        text_tapped();
        // Other tests may tap the editor meanwhile: at least this one counted.
        assert!(TAPS.load(Ordering::Relaxed) >= 1);

        assert!(set_status_bar_item(Box::new(|_ui| {
            DRAWN.fetch_add(1, Ordering::Relaxed);
        })));
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), status_bar_item);
        out.textures_delta.clear();
        assert!(DRAWN.load(Ordering::Relaxed) >= 1);
    }
}
