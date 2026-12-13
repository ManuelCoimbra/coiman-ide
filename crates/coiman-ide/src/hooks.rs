//! Hooks for a port of Coiman to another platform (the Android build), so it can add to the
//! window without editing Coiman's source. Each is set once, before the app is created; only the
//! first call counts, and it says whether it did. The desktop sets none.
//!
//! The rest of what a port needs is in `coiman_core`: `platform` (running programs another way)
//! and `selection` (where the selected text is, for a platform text bar).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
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

/// Called for each key pressed on Coiman's own keyboard: on Android, a short vibration.
pub fn set_key_tick(tick: Notify) -> bool {
    KEY_TICK.set(tick).is_ok()
}

static KEY_TICK: OnceLock<Notify> = OnceLock::new();

pub(crate) fn key_tick() {
    if let Some(tick) = KEY_TICK.get() {
        tick();
    }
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

static HARD_KEYBOARD: AtomicBool = AtomicBool::new(false);

/// Whether a keyboard with real keys is attached (a tablet's cover): Coiman then shows none of
/// its own. The port says it whenever it changes.
pub fn set_hard_keyboard(attached: bool) {
    HARD_KEYBOARD.store(attached, Ordering::Relaxed);
}

pub(crate) fn hard_keyboard() -> bool {
    HARD_KEYBOARD.load(Ordering::Relaxed)
}

/// The words of the port's notification while programs run: what it is about, and its button.
pub fn jobs_words() -> [&'static str; 2] {
    [t!("Programs running"), t!("Stop")]
}

/// Says whether the theme is dark, at the start and when it changes: on Android, for the color of
/// the status bar's text, which stands on Coiman's page.
pub fn set_theme_told(tell: Box<dyn Fn(bool) + Send + Sync>) -> bool {
    THEME_TOLD.set(tell).is_ok()
}

static THEME_TOLD: OnceLock<Box<dyn Fn(bool) + Send + Sync>> = OnceLock::new();

pub(crate) fn tell_theme(dark: bool) {
    // 0: not told yet.
    static TOLD: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    let now = 1 + u8::from(dark);
    if let Some(tell) = THEME_TOLD.get()
        && TOLD.swap(now, Ordering::Relaxed) != now
    {
        tell(dark);
    }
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
    // egui-winit drops a hardware keyboard's Ctrl+V while its own clipboard, kept for want of
    // the system's, is empty. What it says then is never used (see `pasted`).
    static FILLED: AtomicBool = AtomicBool::new(false);
    if !FILLED.swap(true, Ordering::Relaxed) {
        ctx.copy_text(" ".to_owned());
    }
}

/// Told the recent projects' folders.
pub type RecentTold = Box<dyn Fn(&[PathBuf]) + Send + Sync>;

/// Files that aren't Coiman's own, on a system that keeps each app to its own folder (Android).
pub struct Outside {
    /// The storage there is. Asked at each frame of the File Manager.
    pub storage: Box<dyn Fn() -> Storage + Send + Sync>,
    /// Asks the user for access to it.
    pub allow: Notify,
    /// Shows the system's own file chooser. What is chosen comes through [`outside_news`].
    pub choose: Notify,
    /// Told of each file saved: one that came from another app is given back to it.
    pub saved: Box<dyn Fn(&Path) + Send + Sync>,
    /// Told the recent projects, the last first: they go on the app's icon (a long press on it).
    pub recent: RecentTold,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Storage {
    #[default]
    NotAllowed,
    /// Each with its name (the device's, a memory card).
    Allowed(Vec<(String, PathBuf)>),
}

/// What comes from outside, at any time.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// A file to open: another app gave it, or it was chosen.
    Opened(PathBuf),
    /// A recent project was chosen on the app's icon.
    Project(PathBuf),
    /// One couldn't be had.
    Failed(String),
    /// A saved file couldn't be given back to its app. Coiman's copy is saved.
    NotGivenBack(String),
}

static OUTSIDE: OnceLock<Outside> = OnceLock::new();
static NEWS: std::sync::Mutex<Vec<News>> = std::sync::Mutex::new(Vec::new());

/// Gives Coiman a way to files outside the app's own folder.
pub fn set_outside(outside: Outside) -> bool {
    OUTSIDE.set(outside).is_ok()
}

pub(crate) fn outside() -> Option<&'static Outside> {
    OUTSIDE.get()
}

/// Takes news from outside, from any thread, also before the window is there. The port asks for
/// a frame.
pub fn outside_news(news: News) {
    NEWS.lock().unwrap_or_else(|e| e.into_inner()).push(news);
}

pub(crate) fn take_news() -> Vec<News> {
    std::mem::take(&mut *NEWS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// What takes text now, told to the port's keyboard.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Typing {
    /// Which field; 0 when none takes text.
    pub field: i64,
    pub kind: TypingKind,
    /// The line around the cursor and the cursor's place in it, in UTF-16 units, where known.
    pub line: Option<(String, usize)>,
    /// The last change of the keyboard's taken in, as [`typed`] numbered it.
    pub seen: i32,
    /// Call the keyboard up though it was called before: it was put away by hand.
    pub again: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TypingKind {
    /// No suggestions: they would "correct" names.
    #[default]
    Code,
    Prose,
    Terminal,
}

type Keyboard = Box<dyn Fn(&Typing) + Send + Sync>;
static KEYBOARD: OnceLock<Keyboard> = OnceLock::new();
static TYPED: std::sync::Mutex<Vec<Typed>> = std::sync::Mutex::new(Vec::new());
static SEEN: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// A change made with the port's keyboard, in characters: from the cursor go `to` on (back, when
/// negative), delete the `delete` before it, type `text`, and go `then` on.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    /// Counts up by one with each change.
    pub change: i32,
    pub to: i32,
    pub delete: i32,
    pub text: String,
    pub then: i32,
}

/// Gives Coiman a keyboard that finishes words (Android's, through its input connection): told
/// what takes text each time that changes, it answers through [`typed`].
pub fn set_keyboard(tell: Keyboard) -> bool {
    KEYBOARD.set(tell).is_ok()
}

pub(crate) fn keyboard() -> Option<&'static Keyboard> {
    KEYBOARD.get()
}

/// Takes a change from the keyboard, from any thread. The port asks for a frame.
pub fn typed(change: Typed) {
    TYPED.lock().unwrap_or_else(|e| e.into_inner()).push(change);
}

pub(crate) fn typed_seen() -> i32 {
    SEEN.load(Ordering::Relaxed)
}

/// Puts the keyboard's changes among the frame's events, as the typing they stand for.
pub(crate) fn take_typed(events: &mut Vec<egui::Event>) {
    for change in std::mem::take(&mut *TYPED.lock().unwrap_or_else(|e| e.into_inner())) {
        SEEN.store(change.change, Ordering::Relaxed);
        as_events(&change, events);
    }
}

fn press(key: egui::Key, times: i32, events: &mut Vec<egui::Event>) {
    for _ in 0..times.max(0) {
        for pressed in [true, false] {
            let modifiers = egui::Modifiers::NONE;
            events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        }
    }
}

fn as_events(change: &Typed, events: &mut Vec<egui::Event>) {
    use egui::Key;
    press(if change.to < 0 { Key::ArrowLeft } else { Key::ArrowRight }, change.to.abs(), events);
    press(Key::Backspace, change.delete, events);
    if change.text == "\n" {
        press(Key::Enter, 1, events);
    } else if change.text.contains('\n') {
        // From the keyboard's clipboard, or spoken: as it is, with no indent added.
        events.push(egui::Event::Ime(egui::ImeEvent::Commit(change.text.clone())));
    } else if !change.text.is_empty() {
        events.push(egui::Event::Text(change.text.clone()));
    }
    press(if change.then < 0 { Key::ArrowLeft } else { Key::ArrowRight }, change.then.abs(), events);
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
    fn the_keyboards_changes_are_typing() {
        // "teh" finished as "the", with the cursor after it.
        let change = Typed { change: 1, to: 0, delete: 2, text: "he".into(), then: 0 };
        let mut events = Vec::new();
        as_events(&change, &mut events);
        let keys = |e: &[egui::Event], k: egui::Key| {
            e.iter().filter(|e| matches!(e, egui::Event::Key { key, pressed: true, .. } if *key == k)).count()
        };
        assert_eq!((keys(&events, egui::Key::Backspace), events.len()), (2, 5));
        assert!(matches!(&events[4], egui::Event::Text(t) if t == "he"));
        // A word before the cursor changed, the cursor back where it was; then Enter.
        events.clear();
        as_events(&Typed { to: -3, delete: 1, text: "\u{e1}".into(), then: 3, ..change.clone() }, &mut events);
        assert_eq!((keys(&events, egui::Key::ArrowLeft), keys(&events, egui::Key::ArrowRight)), (3, 3));
        events.clear();
        as_events(&Typed { delete: 0, text: "\n".into(), ..change }, &mut events);
        assert_eq!((keys(&events, egui::Key::Enter), events.len()), (1, 2));
    }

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
