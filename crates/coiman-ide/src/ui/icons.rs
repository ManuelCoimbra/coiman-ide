//! Coiman IDE's own line icons, inspired by VS Code's codicons and drawn as
//! vector shapes, so they look sharp at any size and need no icon font.

use coiman_core::project::project_tree::{ClassKind, FileRole};
use std::collections::HashMap;

use coiman_core::appearance::file_icons;
use egui::{Color32, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, epaint::CubicBezierShape};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Files,
    Search,
    SourceControl,
    Terminal,
    Folder,
    FolderOpen,
    Alert,
    Lines,
    Menu,
    Gear,
    CollapseAll,
    Locate,
    ChevronRight,
    /// A closed folder's chevron when the interface reads from the right.
    ChevronLeft,
    ChevronDown,
    Refresh,
    ArrowUp,
    ArrowDown,
    Close,
    /// Unsaved-changes dot.
    Dot,
    Plus,
    Minus,
    /// Discard / revert (an undo arrow).
    Discard,
    ZoomIn,
    /// Run (a right-pointing triangle).
    Play,
    Stop,
    Check,
    /// A test flask, for the Testing view.
    Beaker,
    /// Skipped/ignored test.
    Skip,
    Bug,
    Pause,
    StepOver,
    StepInto,
    StepOut,
    /// Plugins (four blocks, one lifted out).
    Extensions,
    Trash,
    /// A light bulb: quick fixes are on offer.
    Bulb,
    /// A pin: keeps something where it is.
    Pin,
    /// A box cut in two side by side: split.
    SplitRight,
    /// Corners pointing out: fill the room.
    Maximize,
    /// Corners pointing in: back to the size before.
    Restore,
    /// A four-point spark: the Agents view.
    Agent,
    /// An arrow pointing left: back.
    ArrowLeft,
    ArrowRight,
    /// An arrow pointing right: send.
    Send,
    /// Two overlapping squares: copy.
    Copy,
}

/// Icon-sized painter helpers: coordinates are fractions of the icon box.
struct Pen<'a> {
    painter: &'a egui::Painter,
    rect: Rect,
    stroke: Stroke,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + Vec2::new(x * self.rect.width(), y * self.rect.height())
    }

    fn line(&self, points: &[(f32, f32)]) {
        let pts: Vec<Pos2> = points.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter.add(Shape::line(pts, self.stroke));
    }

    fn closed(&self, points: &[(f32, f32)]) {
        let pts: Vec<Pos2> = points.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter.add(Shape::closed_line(pts, self.stroke));
    }

    fn circle(&self, x: f32, y: f32, r: f32) {
        self.painter.circle_stroke(self.p(x, y), r * self.rect.width(), self.stroke);
    }

    fn arc(&self, cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Pos2 {
        let steps = 20;
        let pts: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let a = from + (to - from) * i as f32 / steps as f32;
                self.p(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        let end = *pts.last().expect("steps > 0");
        self.painter.add(Shape::line(pts, self.stroke));
        end
    }
}

/// Paints `icon` inside `rect` in `color`.
/// The chevron of something closed: pointing the way the interface reads.
pub fn chevron_closed() -> Icon {
    if coiman_core::i18n::right_to_left() { Icon::ChevronLeft } else { Icon::ChevronRight }
}

pub fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let width = (rect.width() / 14.0).clamp(1.0, 2.0);
    let pen = Pen { painter, rect, stroke: Stroke::new(width, color) };
    use std::f32::consts::PI;
    match icon {
        Icon::Files => {
            // Two pages, the front one with a folded corner.
            pen.line(&[(0.36, 0.2), (0.36, 0.08), (0.7, 0.08), (0.88, 0.26), (0.88, 0.76), (0.76, 0.76)]);
            pen.closed(&[(0.14, 0.24), (0.5, 0.24), (0.68, 0.42), (0.68, 0.92), (0.14, 0.92)]);
            pen.line(&[(0.5, 0.24), (0.5, 0.42), (0.68, 0.42)]);
        }
        Icon::Search => {
            pen.circle(0.58, 0.4, 0.27);
            pen.line(&[(0.38, 0.6), (0.1, 0.88)]);
        }
        Icon::SourceControl => {
            pen.circle(0.3, 0.18, 0.1);
            pen.circle(0.3, 0.82, 0.1);
            pen.circle(0.72, 0.32, 0.1);
            pen.line(&[(0.3, 0.28), (0.3, 0.72)]);
            let curve = CubicBezierShape::from_points_stroke(
                [pen.p(0.72, 0.42), pen.p(0.72, 0.62), pen.p(0.3, 0.5), pen.p(0.3, 0.72)],
                false,
                Color32::TRANSPARENT,
                pen.stroke,
            );
            painter.add(curve);
        }
        Icon::Terminal => {
            painter.rect_stroke(
                Rect::from_min_max(pen.p(0.06, 0.16), pen.p(0.94, 0.84)),
                rect.width() * 0.08,
                pen.stroke,
                egui::StrokeKind::Middle,
            );
            pen.line(&[(0.24, 0.36), (0.4, 0.5), (0.24, 0.64)]);
            pen.line(&[(0.48, 0.66), (0.74, 0.66)]);
        }
        Icon::Folder => {
            pen.closed(&[(0.06, 0.2), (0.38, 0.2), (0.48, 0.32), (0.94, 0.32), (0.94, 0.84), (0.06, 0.84)]);
        }
        Icon::FolderOpen => {
            pen.line(&[(0.18, 0.84), (0.06, 0.84), (0.06, 0.2), (0.38, 0.2), (0.48, 0.32), (0.82, 0.32), (0.82, 0.46)]);
            pen.closed(&[(0.18, 0.46), (0.98, 0.46), (0.84, 0.84), (0.04, 0.84)]);
        }
        Icon::Alert => {
            pen.closed(&[(0.5, 0.12), (0.92, 0.86), (0.08, 0.86)]);
            pen.line(&[(0.5, 0.4), (0.5, 0.62)]);
            pen.line(&[(0.5, 0.71), (0.5, 0.74)]);
        }
        Icon::Lines => {
            for (y, end) in [(0.2, 0.86), (0.4, 0.6), (0.6, 0.86), (0.8, 0.5)] {
                pen.line(&[(0.14, y), (end, y)]);
            }
        }
        Icon::Menu => {
            for y in [0.25, 0.5, 0.75] {
                pen.line(&[(0.14, y), (0.86, y)]);
            }
        }
        Icon::Gear => {
            pen.circle(0.5, 0.5, 0.16);
            pen.circle(0.5, 0.5, 0.31);
            for tooth in 0..8 {
                let angle = tooth as f32 * PI / 4.0;
                let (x, y) = (angle.cos(), angle.sin());
                pen.line(&[(0.5 + 0.31 * x, 0.5 + 0.31 * y), (0.5 + 0.44 * x, 0.5 + 0.44 * y)]);
            }
        }
        Icon::CollapseAll => {
            pen.closed(&[(0.3, 0.1), (0.9, 0.1), (0.9, 0.7), (0.3, 0.7)]);
            pen.line(&[(0.1, 0.3), (0.1, 0.9), (0.7, 0.9)]);
            pen.line(&[(0.45, 0.4), (0.75, 0.4)]);
        }
        Icon::Locate => {
            pen.circle(0.5, 0.5, 0.28);
            pen.line(&[(0.5, 0.06), (0.5, 0.3)]);
            pen.line(&[(0.5, 0.7), (0.5, 0.94)]);
            pen.line(&[(0.06, 0.5), (0.3, 0.5)]);
            pen.line(&[(0.7, 0.5), (0.94, 0.5)]);
        }
        Icon::ChevronRight => pen.line(&[(0.38, 0.24), (0.64, 0.5), (0.38, 0.76)]),
        Icon::ChevronLeft => pen.line(&[(0.62, 0.24), (0.36, 0.5), (0.62, 0.76)]),
        Icon::ChevronDown => pen.line(&[(0.24, 0.38), (0.5, 0.64), (0.76, 0.38)]),
        Icon::Refresh => {
            let end = pen.arc(0.5, 0.52, 0.32, -0.35 * PI, 1.35 * PI);
            let _ = end;
            // Arrowhead at the start of the arc (top right).
            pen.line(&[(0.62, 0.1), (0.76, 0.24), (0.58, 0.32)]);
        }
        Icon::ArrowUp => {
            pen.line(&[(0.5, 0.86), (0.5, 0.16)]);
            pen.line(&[(0.22, 0.42), (0.5, 0.14), (0.78, 0.42)]);
        }
        Icon::ArrowDown => {
            pen.line(&[(0.5, 0.14), (0.5, 0.84)]);
            pen.line(&[(0.22, 0.58), (0.5, 0.86), (0.78, 0.58)]);
        }
        Icon::Close => {
            pen.line(&[(0.24, 0.24), (0.76, 0.76)]);
            pen.line(&[(0.76, 0.24), (0.24, 0.76)]);
        }
        Icon::Dot => {
            painter.circle_filled(rect.center(), rect.width() * 0.22, color);
        }
        Icon::Plus => {
            pen.line(&[(0.5, 0.18), (0.5, 0.82)]);
            pen.line(&[(0.18, 0.5), (0.82, 0.5)]);
        }
        Icon::Minus => pen.line(&[(0.18, 0.5), (0.82, 0.5)]),
        Icon::Discard => {
            // An arrow curling back to the left.
            pen.arc(0.52, 0.56, 0.3, -0.5 * PI, 0.75 * PI);
            pen.line(&[(0.36, 0.1), (0.52, 0.26), (0.36, 0.42)]);
        }
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![pen.p(0.28, 0.16), pen.p(0.84, 0.5), pen.p(0.28, 0.84)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Stop => {
            painter.rect_filled(Rect::from_min_max(pen.p(0.24, 0.24), pen.p(0.76, 0.76)), 1.0, color);
        }
        Icon::Check => pen.line(&[(0.16, 0.52), (0.4, 0.76), (0.86, 0.26)]),
        Icon::Beaker => {
            pen.line(&[(0.38, 0.08), (0.38, 0.4), (0.12, 0.86), (0.88, 0.86), (0.62, 0.4), (0.62, 0.08)]);
            pen.line(&[(0.3, 0.08), (0.7, 0.08)]);
            pen.line(&[(0.24, 0.64), (0.76, 0.64)]);
        }
        Icon::Skip => {
            pen.circle(0.5, 0.5, 0.3);
            pen.line(&[(0.29, 0.71), (0.71, 0.29)]);
        }
        Icon::Extensions => {
            pen.closed(&[(0.1, 0.42), (0.38, 0.42), (0.38, 0.7), (0.1, 0.7)]);
            pen.closed(&[(0.1, 0.7), (0.38, 0.7), (0.38, 0.94), (0.1, 0.94)]);
            pen.closed(&[(0.38, 0.7), (0.66, 0.7), (0.66, 0.94), (0.38, 0.94)]);
            pen.closed(&[(0.56, 0.1), (0.86, 0.1), (0.86, 0.4), (0.56, 0.4)]);
        }
        Icon::Trash => {
            pen.line(&[(0.16, 0.24), (0.84, 0.24)]);
            pen.line(&[(0.4, 0.24), (0.4, 0.12), (0.6, 0.12), (0.6, 0.24)]);
            pen.closed(&[(0.24, 0.24), (0.3, 0.9), (0.7, 0.9), (0.76, 0.24)]);
            pen.line(&[(0.43, 0.38), (0.43, 0.76)]);
            pen.line(&[(0.57, 0.38), (0.57, 0.76)]);
        }
        Icon::Bulb => {
            pen.arc(0.5, 0.38, 0.27, PI * 0.8, PI * 2.2);
            pen.line(&[(0.28, 0.54), (0.38, 0.72), (0.62, 0.72), (0.72, 0.54)]);
            pen.line(&[(0.4, 0.86), (0.6, 0.86)]);
        }
        Icon::Bug => {
            pen.circle(0.5, 0.58, 0.24);
            pen.circle(0.5, 0.26, 0.1);
            pen.line(&[(0.5, 0.36), (0.5, 0.82)]);
            for y in [0.46, 0.62, 0.78] {
                pen.line(&[(0.26, y), (0.1, y - 0.06)]);
                pen.line(&[(0.74, y), (0.9, y - 0.06)]);
            }
        }
        Icon::SplitRight => {
            pen.closed(&[(0.14, 0.2), (0.86, 0.2), (0.86, 0.8), (0.14, 0.8)]);
            pen.line(&[(0.5, 0.2), (0.5, 0.8)]);
        }
        Icon::Maximize => {
            pen.line(&[(0.18, 0.4), (0.18, 0.18), (0.4, 0.18)]);
            pen.line(&[(0.6, 0.18), (0.82, 0.18), (0.82, 0.4)]);
            pen.line(&[(0.82, 0.6), (0.82, 0.82), (0.6, 0.82)]);
            pen.line(&[(0.4, 0.82), (0.18, 0.82), (0.18, 0.6)]);
        }
        Icon::Restore => {
            pen.line(&[(0.18, 0.4), (0.4, 0.4), (0.4, 0.18)]);
            pen.line(&[(0.6, 0.18), (0.6, 0.4), (0.82, 0.4)]);
            pen.line(&[(0.82, 0.6), (0.6, 0.6), (0.6, 0.82)]);
            pen.line(&[(0.4, 0.82), (0.4, 0.6), (0.18, 0.6)]);
        }
        Icon::Agent => {
            // A four-point spark: the agent's mark.
            pen.closed(&[
                (0.5, 0.08),
                (0.6, 0.4),
                (0.92, 0.5),
                (0.6, 0.6),
                (0.5, 0.92),
                (0.4, 0.6),
                (0.08, 0.5),
                (0.4, 0.4),
            ]);
        }
        Icon::ArrowLeft => {
            pen.line(&[(0.85, 0.5), (0.2, 0.5)]);
            pen.line(&[(0.45, 0.28), (0.2, 0.5), (0.45, 0.72)]);
        }
        Icon::ArrowRight => {
            pen.line(&[(0.15, 0.5), (0.8, 0.5)]);
            pen.line(&[(0.55, 0.28), (0.8, 0.5), (0.55, 0.72)]);
        }
        Icon::Send => {
            pen.line(&[(0.15, 0.5), (0.85, 0.5)]);
            pen.line(&[(0.58, 0.28), (0.85, 0.5), (0.58, 0.72)]);
        }
        Icon::Copy => {
            pen.closed(&[(0.38, 0.14), (0.84, 0.14), (0.84, 0.6), (0.38, 0.6), (0.38, 0.14)]);
            pen.closed(&[(0.16, 0.4), (0.16, 0.86), (0.62, 0.86), (0.62, 0.4), (0.16, 0.4)]);
        }
        Icon::Pin => {
            pen.closed(&[(0.36, 0.12), (0.64, 0.12), (0.6, 0.42), (0.74, 0.58), (0.26, 0.58), (0.4, 0.42)]);
            pen.line(&[(0.5, 0.58), (0.5, 0.9)]);
        }
        Icon::Pause => {
            painter.rect_filled(Rect::from_min_max(pen.p(0.26, 0.2), pen.p(0.42, 0.8)), 1.0, color);
            painter.rect_filled(Rect::from_min_max(pen.p(0.58, 0.2), pen.p(0.74, 0.8)), 1.0, color);
        }
        Icon::StepOver => {
            pen.arc(0.5, 0.52, 0.32, std::f32::consts::PI, 2.0 * std::f32::consts::PI);
            pen.line(&[(0.66, 0.42), (0.82, 0.54), (0.94, 0.38)]);
            painter.circle_filled(pen.p(0.5, 0.84), rect.width() * 0.08, color);
        }
        Icon::StepInto => {
            pen.line(&[(0.5, 0.1), (0.5, 0.6)]);
            pen.line(&[(0.3, 0.42), (0.5, 0.62), (0.7, 0.42)]);
            painter.circle_filled(pen.p(0.5, 0.84), rect.width() * 0.08, color);
        }
        Icon::StepOut => {
            pen.line(&[(0.5, 0.64), (0.5, 0.12)]);
            pen.line(&[(0.3, 0.32), (0.5, 0.12), (0.7, 0.32)]);
            painter.circle_filled(pen.p(0.5, 0.84), rect.width() * 0.08, color);
        }
        Icon::ZoomIn => {
            pen.circle(0.42, 0.42, 0.28);
            pen.line(&[(0.62, 0.62), (0.9, 0.9)]);
            pen.line(&[(0.42, 0.3), (0.42, 0.54)]);
            pen.line(&[(0.3, 0.42), (0.54, 0.42)]);
        }
    }
}

/// An icon of `size` points in the layout.
pub fn show(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint(ui.painter(), rect, icon, color);
    response
}

/// A small frameless icon button with a hover highlight.
pub fn button(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    let size = ui.text_style_height(&egui::TextStyle::Body) + 2.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let visuals = ui.style().interact(&response);
    if response.hovered() {
        ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
    }
    paint(ui.painter(), rect.shrink(size * 0.15), icon, visuals.text_color());
    response.on_hover_text(tooltip)
}

thread_local! {
    /// Icons drawn so far, by name and size in pixels.
    static FILE_ICONS: std::cell::RefCell<HashMap<(&'static str, u32), Option<egui::TextureHandle>>> =
        std::cell::RefCell::new(HashMap::new());
}

/// The window's own icon (taskbar, Alt+Tab) in the theme's accent. Wayland has no way for a
/// window to change it, so there it stays the launcher's.
pub(crate) fn window_icon(accent: coiman_core::appearance::theme::Color) -> Option<egui::IconData> {
    let image = draw_svg(&coiman_core::appearance::logo::svg(accent), 256)?;
    let rgba = image.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
    Some(egui::IconData { rgba, width: 256, height: 256 })
}

/// Windows' taskbar and Alt+Tab show a window's big icon, which egui leaves as the program's
/// own: this sets it on this thread's top windows (the main one, a popped-out terminal).
/// Windows 11's taskbar shows the program's icon whatever the window's is, so each window also
/// gets Coiman's app id and this icon as the one to relaunch with (as browsers do for
/// profiles); a pin made from the running window keeps it. A shortcut pinned before keeps the
/// icon it was pinned with.
#[cfg(windows)]
pub(crate) fn set_taskbar_icon(icon: &egui::IconData) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateIconFromResourceEx(
            bits: *const u8,
            size: u32,
            icon: i32,
            ver: u32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> isize;
        fn EnumThreadWindows(thread: u32, callback: extern "system" fn(isize, isize) -> i32, param: isize) -> i32;
        fn GetWindow(hwnd: isize, cmd: u32) -> isize;
        fn SendMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }
    extern "system" fn collect(hwnd: isize, param: isize) -> i32 {
        const GW_OWNER: u32 = 4;
        // SAFETY: `param` is the Vec below, alive for the whole enumeration.
        let found = unsafe { &mut *(param as *mut Vec<isize>) };
        // SAFETY: a plain query on a window handle Windows gave us.
        if unsafe { GetWindow(hwnd, GW_OWNER) } == 0 {
            found.push(hwnd);
        }
        1
    }
    // Windows reads a PNG as an icon resource.
    let mut png = Vec::new();
    let Some(image) = image::RgbaImage::from_raw(icon.width, icon.height, icon.rgba.clone()) else { return };
    if image.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).is_err() {
        return;
    }
    const LR_DEFAULTCOLOR: u32 = 0;
    // SAFETY: the PNG's bytes and their length; Windows copies what it needs.
    let hicon =
        unsafe { CreateIconFromResourceEx(png.as_ptr(), png.len() as u32, 1, 0x0003_0000, 0, 0, LR_DEFAULTCOLOR) };
    if hicon == 0 {
        return;
    }
    let mut windows: Vec<isize> = Vec::new();
    // SAFETY: the callback only pushes into `windows`, which outlives the call.
    unsafe { EnumThreadWindows(GetCurrentThreadId(), collect, &mut windows as *mut Vec<isize> as isize) };
    const WM_SETICON: u32 = 0x0080;
    const ICON_BIG: usize = 1;
    let ico = taskbar_ico(&png);
    for hwnd in windows {
        // SAFETY: a message to our own window with an icon handle that stays alive.
        unsafe { SendMessageW(hwnd, WM_SETICON, ICON_BIG, hicon) };
        if let Some(ico) = &ico {
            relaunch_with(hwnd, ico);
        }
    }
    if let Some(ico) = ico {
        // Away from the window's thread: shortcuts are files, and COM wants its own thread.
        let _ = std::thread::Builder::new().name("shortcut icons".into()).spawn(move || update_shortcuts(&ico));
    }
}

/// Where Windows keeps the user's shortcuts that show Coiman's icon when it isn't running:
/// the pinned taskbar buttons and the Start menu (with one level of folders).
#[cfg(windows)]
fn shortcut_files() -> Vec<std::path::PathBuf> {
    let Some(roaming) = std::env::var_os("APPDATA").map(std::path::PathBuf::from) else { return Vec::new() };
    let pinned =
        roaming.join("Microsoft").join("Internet Explorer").join("Quick Launch").join("User Pinned").join("TaskBar");
    let start = roaming.join("Microsoft").join("Windows").join("Start Menu").join("Programs");
    let links = |dir: &std::path::Path| -> Vec<std::path::PathBuf> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")))
            .collect()
    };
    let mut out = links(&pinned);
    out.extend(links(&start));
    for folder in std::fs::read_dir(&start).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()) {
        if folder.is_dir() {
            out.extend(links(&folder));
        }
    }
    out
}

/// Gives the user's shortcuts to this program (a pinned taskbar button, the Start menu)
/// Coiman's app id, so the running window joins a pinned button instead of getting one of its
/// own, and the accent's icon: a copy of `icon` beside the program. Windows 11's taskbar draws
/// a pinned button blank when its icon is a file in the config folder, though everything else
/// shows it; beside the program it shows. Where the program's folder can't be written (an
/// install for every user), the shortcuts keep the program's own icon. A shortcut whose icon
/// someone chose is left with it, and so are shortcuts to other programs or to another copy of
/// Coiman. The taskbar draws a pinned button again on the shell's "file types changed" notice.
#[cfg(windows)]
fn update_shortcuts(icon: &std::path::Path) {
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    #[repr(C)]
    struct PropertyKey {
        fmtid: Guid,
        pid: u32,
    }
    #[repr(C)]
    struct PropVariant {
        vt: u16,
        reserved: [u16; 3],
        text: *const u16,
        rest: usize,
    }
    /// A COM object: its first field is its table of functions.
    #[repr(C)]
    struct Object<V> {
        vtbl: *const V,
    }
    #[repr(C)]
    struct Unknown {
        query_interface:
            unsafe extern "system" fn(*mut Object<Unknown>, *const Guid, *mut *mut core::ffi::c_void) -> i32,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut Object<Unknown>) -> u32,
    }
    /// IShellLinkW, up to SetIconLocation.
    #[repr(C)]
    struct ShellLink {
        unknown: Unknown,
        get_path: unsafe extern "system" fn(*mut Object<ShellLink>, *mut u16, i32, *mut u8, u32) -> i32,
        get_id_list: usize,
        set_id_list: usize,
        get_description: usize,
        set_description: usize,
        get_working_directory: usize,
        set_working_directory: usize,
        get_arguments: usize,
        set_arguments: usize,
        get_hotkey: usize,
        set_hotkey: usize,
        get_show_cmd: usize,
        set_show_cmd: usize,
        get_icon_location: unsafe extern "system" fn(*mut Object<ShellLink>, *mut u16, i32, *mut i32) -> i32,
        set_icon_location: unsafe extern "system" fn(*mut Object<ShellLink>, *const u16, i32) -> i32,
    }
    /// IPersistFile, up to Save.
    #[repr(C)]
    struct PersistFile {
        unknown: Unknown,
        get_class_id: usize,
        is_dirty: usize,
        load: unsafe extern "system" fn(*mut Object<PersistFile>, *const u16, u32) -> i32,
        save: unsafe extern "system" fn(*mut Object<PersistFile>, *const u16, i32) -> i32,
    }
    /// IPropertyStore, up to Commit.
    #[repr(C)]
    struct PropertyStore {
        unknown: Unknown,
        get_count: usize,
        get_at: usize,
        get_value: unsafe extern "system" fn(*mut Object<PropertyStore>, *const PropertyKey, *mut PropVariant) -> i32,
        set_value: unsafe extern "system" fn(*mut Object<PropertyStore>, *const PropertyKey, *const PropVariant) -> i32,
        commit: unsafe extern "system" fn(*mut Object<PropertyStore>) -> i32,
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *const core::ffi::c_void, flags: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            clsid: *const Guid,
            outer: *mut core::ffi::c_void,
            context: u32,
            iid: *const Guid,
            out: *mut *mut core::ffi::c_void,
        ) -> i32;
        fn PropVariantClear(value: *mut PropVariant) -> i32;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHChangeNotify(event: i32, flags: u32, item1: *const u16, item2: *const core::ffi::c_void);
    }
    const C: [u8; 8] = [0xC0, 0, 0, 0, 0, 0, 0, 0x46];
    const CLSID_SHELL_LINK: Guid = Guid(0x0002_1401, 0, 0, C);
    const IID_SHELL_LINK: Guid = Guid(0x0002_14F9, 0, 0, C);
    const IID_PERSIST_FILE: Guid = Guid(0x0000_010B, 0, 0, C);
    const IID_PROPERTY_STORE: Guid =
        Guid(0x886D_8EEB, 0x8CF2, 0x4446, [0x8D, 0x02, 0xCD, 0xBA, 0x1D, 0xBD, 0xCF, 0x99]);
    // PKEY_AppUserModel_ID.
    let app_id_key = PropertyKey {
        fmtid: Guid(0x9F4C_2855, 0x9F79, 0x4B39, [0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3]),
        pid: 5,
    };
    let wide = |s: &std::ffi::OsStr| {
        use std::os::windows::ffi::OsStrExt;
        s.encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>()
    };
    let text = |buf: &[u16]| String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())]);
    let same = |a: &std::path::Path, b: &std::path::Path| match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    let Ok(exe) = std::env::current_exe() else { return };
    let config_dir = icon.parent().map(|d| d.display().to_string().to_lowercase()).unwrap_or_default();
    let beside =
        exe.parent().zip(icon.file_name()).map(|(dir, name)| dir.join(format!("coiman-{}", name.to_string_lossy())));
    // The copy beside the program, older ones removed; else the program's own icon.
    let wanted = beside
        .filter(|copy| copy.exists() || std::fs::copy(icon, copy).is_ok())
        .inspect(|copy| {
            let dir = copy.parent().map(std::fs::read_dir);
            for old in dir.into_iter().flatten().flatten().filter_map(Result::ok).map(|e| e.path()) {
                let name = old.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                if old != *copy && name.starts_with("coiman-icon-") && name.ends_with(".ico") {
                    let _ = std::fs::remove_file(old);
                }
            }
        })
        .unwrap_or_else(|| exe.clone());
    let wanted_text = wanted.display().to_string();
    let wanted_wide = wide(wanted.as_os_str());
    let exe_text = exe.display().to_string().to_lowercase();
    let exe_dir = exe.parent().map(|d| d.display().to_string().to_lowercase()).unwrap_or_default();
    // Icons Coiman set or the program's own: those it may change. Any other was someone's choice.
    let ours_icon = |current: &str| {
        let current = current.to_lowercase();
        let file = std::path::Path::new(&current).file_name().map(|n| n.to_string_lossy().into_owned());
        current.is_empty()
            || current == exe_text
            || (!config_dir.is_empty() && current.starts_with(&config_dir))
            || (current.starts_with(&exe_dir) && file.is_some_and(|f| f.starts_with("coiman-icon-")))
    };
    let app_id = wide(std::ffi::OsStr::new(WINDOWS_APP_ID));
    // SAFETY: COM on this thread only, each object released before CoUninitialize; buffers
    // and strings outlive the calls that use them.
    unsafe {
        if CoInitializeEx(std::ptr::null(), 0x2) < 0 {
            return;
        }
        let mut any = false;
        for file in shortcut_files() {
            let mut link: *mut Object<ShellLink> = std::ptr::null_mut();
            let made = CoCreateInstance(
                &CLSID_SHELL_LINK,
                std::ptr::null_mut(),
                1,
                &IID_SHELL_LINK,
                &mut link as *mut _ as *mut *mut core::ffi::c_void,
            );
            if made < 0 || link.is_null() {
                continue;
            }
            let links = &*(*link).vtbl;
            let mut persist: *mut Object<PersistFile> = std::ptr::null_mut();
            let as_unknown = link as *mut Object<Unknown>;
            let path = wide(file.as_os_str());
            if (links.unknown.query_interface)(as_unknown, &IID_PERSIST_FILE, &mut persist as *mut _ as *mut _) >= 0
                && !persist.is_null()
            {
                let files = &*(*persist).vtbl;
                let mut target = [0u16; 1024];
                let mut current = [0u16; 1024];
                let mut index = 0;
                // STGM_READWRITE: a shortcut opened only to read keeps its properties as they are.
                let ours = (files.load)(persist, path.as_ptr(), 0x2) >= 0
                    && (links.get_path)(link, target.as_mut_ptr(), target.len() as i32, std::ptr::null_mut(), 0) >= 0
                    && same(std::path::Path::new(&text(&target)), &exe);
                if ours {
                    (links.get_icon_location)(link, current.as_mut_ptr(), current.len() as i32, &mut index);
                    let current = text(&current);
                    let mut changed = !current.eq_ignore_ascii_case(&wanted_text) && ours_icon(&current);
                    if changed {
                        (links.set_icon_location)(link, wanted_wide.as_ptr(), 0);
                    }
                    let mut store: *mut Object<PropertyStore> = std::ptr::null_mut();
                    if (links.unknown.query_interface)(as_unknown, &IID_PROPERTY_STORE, &mut store as *mut _ as *mut _)
                        >= 0
                        && !store.is_null()
                    {
                        let stores = &*(*store).vtbl;
                        let mut value = PropVariant { vt: 0, reserved: [0; 3], text: std::ptr::null(), rest: 0 };
                        let has_id = (stores.get_value)(store, &app_id_key, &mut value) >= 0
                            && value.vt == 31
                            && !value.text.is_null()
                            && {
                                let len = (0..).take_while(|&i| *value.text.add(i) != 0).count();
                                std::slice::from_raw_parts(value.text, len) == &app_id[..app_id.len() - 1]
                            };
                        PropVariantClear(&mut value);
                        if !has_id {
                            let id = PropVariant { vt: 31, reserved: [0; 3], text: app_id.as_ptr(), rest: 0 };
                            (stores.set_value)(store, &app_id_key, &id);
                            (stores.commit)(store);
                            changed = true;
                        }
                        (stores.unknown.release)(store as *mut Object<Unknown>);
                    }
                    if changed && (files.save)(persist, std::ptr::null(), 1) >= 0 {
                        any = true;
                    }
                }
                (files.unknown.release)(persist as *mut Object<Unknown>);
            }
            (links.unknown.release)(as_unknown);
        }
        if any {
            // SHCNE_ASSOCCHANGED: the taskbar reads its pinned icons again at once. It ignores
            // SHCNE_UPDATEITEM on the shortcut until Explorer restarts.
            SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null());
        }
        CoUninitialize();
    }
}

/// The app id Coiman's windows and its installer's shortcuts share, so a pinned shortcut and
/// the running window are one taskbar button.
#[cfg(windows)]
pub(crate) const WINDOWS_APP_ID: &str = "Coiman.IDE";

/// Writes the icon as an `.ico` file (one PNG picture) in the config folder, named after its
/// picture so Windows, which keeps icons by file, sees a new one when the accent changes.
/// Older ones are removed.
#[cfg(windows)]
fn taskbar_ico(png: &[u8]) -> Option<std::path::PathBuf> {
    use std::hash::{Hash, Hasher};
    let dir = coiman_core::settings::config_dir()?.join("taskbar");
    std::fs::create_dir_all(&dir).ok()?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    png.hash(&mut hasher);
    // `sizes-`: the multi-size file, not the PNG-only one an older Coiman wrote for the same picture.
    let path = dir.join(format!("icon-sizes-{:016x}.ico", hasher.finish()));
    if !path.exists() {
        std::fs::write(&path, ico_file(png)?).ok()?;
    }
    for old in std::fs::read_dir(&dir).ok()?.filter_map(Result::ok).map(|e| e.path()) {
        if old != path && old.extension().is_some_and(|e| e == "ico") {
            let _ = std::fs::remove_file(old);
        }
    }
    Some(path)
}

/// An `.ico` file as programs' own are: the picture at 16, 24, 32 and 48 pixels as bitmaps, and
/// at 256 as the PNG. The taskbar draws a pinned shortcut's icon from the small bitmaps; one
/// holding only a PNG shows as a blank page there.
#[cfg(windows)]
fn ico_file(png: &[u8]) -> Option<Vec<u8>> {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.into_rgba8();
    let mut images: Vec<(u32, Vec<u8>)> = Vec::new();
    for size in [16u32, 24, 32, 48] {
        let small = image::imageops::resize(&picture, size, size, image::imageops::FilterType::Lanczos3);
        // BITMAPINFOHEADER (twice the height: the colors, then the mask), rows from the bottom
        // in BGRA, then a mask of zeros (the alpha says what shows).
        let mask_row = size.div_ceil(32) * 4;
        let mut bmp = Vec::new();
        for value in [40, size, size * 2] {
            bmp.extend_from_slice(&value.to_le_bytes());
        }
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&32u16.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&(size * size * 4 + mask_row * size).to_le_bytes());
        bmp.extend_from_slice(&[0; 16]);
        for y in (0..size).rev() {
            for x in 0..size {
                let [r, g, b, a] = small.get_pixel(x, y).0;
                bmp.extend_from_slice(&[b, g, r, a]);
            }
        }
        bmp.resize(bmp.len() + (mask_row * size) as usize, 0);
        images.push((size, bmp));
    }
    images.push((256, png.to_vec()));
    let mut ico = vec![0, 0, 1, 0];
    ico.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, data) in &images {
        // ICONDIRENTRY: width and height (0 for 256), no palette, 1 plane, 32 bits.
        let side = if *size >= 256 { 0 } else { *size as u8 };
        ico.extend_from_slice(&[side, side, 0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in images {
        ico.extend(data);
    }
    Some(ico)
}

/// Gives a window Coiman's app id, with `icon` and this program as what the taskbar shows and
/// relaunches it with.
#[cfg(windows)]
fn relaunch_with(hwnd: isize, icon: &std::path::Path) {
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    #[repr(C)]
    struct PropertyKey {
        fmtid: Guid,
        pid: u32,
    }
    /// A PROPVARIANT holding a string (VT_LPWSTR): its type, three reserved words, the pointer.
    #[repr(C)]
    struct PropVariant {
        vt: u16,
        reserved: [u16; 3],
        text: *const u16,
        rest: usize,
    }
    #[repr(C)]
    struct Store {
        vtbl: *const StoreVtbl,
    }
    #[repr(C)]
    struct StoreVtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut Store) -> u32,
        get_count: usize,
        get_at: usize,
        get_value: usize,
        set_value: unsafe extern "system" fn(*mut Store, *const PropertyKey, *const PropVariant) -> i32,
        commit: unsafe extern "system" fn(*mut Store) -> i32,
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetPropertyStoreForWindow(hwnd: isize, riid: *const Guid, store: *mut *mut Store) -> i32;
    }
    const IID_IPROPERTYSTORE: Guid =
        Guid(0x886D_8EEB, 0x8CF2, 0x4446, [0x8D, 0x02, 0xCD, 0xBA, 0x1D, 0xBD, 0xCF, 0x99]);
    // PKEY_AppUserModel_*: RelaunchCommand 2, RelaunchIconResource 3, RelaunchDisplayNameResource 4, ID 5.
    let key = |pid| PropertyKey {
        fmtid: Guid(0x9F4C_2855, 0x9F79, 0x4B39, [0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3]),
        pid,
    };
    let Ok(exe) = std::env::current_exe() else { return };
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let values = [
        (2, wide(&format!("\"{}\"", exe.display()))),
        (3, wide(&format!("{},0", icon.display()))),
        (4, wide("Coiman IDE")),
        (5, wide(WINDOWS_APP_ID)),
    ];
    let mut store: *mut Store = std::ptr::null_mut();
    // SAFETY: our own window; on success `store` is a live IPropertyStore we release below.
    if unsafe { SHGetPropertyStoreForWindow(hwnd, &IID_IPROPERTYSTORE, &mut store) } < 0 || store.is_null() {
        return;
    }
    // SAFETY: the store's own functions on it; SetValue copies the value, whose text lives
    // in `values` until after the calls.
    unsafe {
        let vtbl = &*(*store).vtbl;
        for (pid, text) in &values {
            let value = PropVariant { vt: 31, reserved: [0; 3], text: text.as_ptr(), rest: 0 };
            (vtbl.set_value)(store, &key(*pid), &value);
        }
        (vtbl.commit)(store);
        (vtbl.release)(store);
    }
}

/// Draws an icon's SVG at this many pixels square.
pub(crate) fn draw_svg(svg: &str, pixels: u32) -> Option<egui::ColorImage> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let size = tree.size();
    let scale = pixels as f32 / size.width().max(size.height());
    let mut pixmap = tiny_skia::Pixmap::new(pixels, pixels)?;
    let (x, y) = ((pixels as f32 - size.width() * scale) / 2.0, (pixels as f32 - size.height() * scale) / 2.0);
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale).post_translate(x, y), &mut pixmap.as_mut());
    Some(egui::ColorImage::from_rgba_premultiplied([pixels as usize; 2], pixmap.data()))
}

/// A picture icon (PNG and the like) scaled to `pixels` square, its sides kept in proportion.
fn draw_picture(bytes: &[u8], pixels: u32) -> Option<egui::ColorImage> {
    let picture = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (w, h) = picture.dimensions();
    let scale = pixels as f32 / w.max(h).max(1) as f32;
    let (sw, sh) = (((w as f32 * scale).round() as u32).max(1), ((h as f32 * scale).round() as u32).max(1));
    let small = image::imageops::resize(&picture, sw, sh, image::imageops::FilterType::Triangle);
    let mut square = image::RgbaImage::new(pixels, pixels);
    image::imageops::overlay(&mut square, &small, ((pixels - sw) / 2).into(), ((pixels - sh) / 2).into());
    Some(egui::ColorImage::from_rgba_unmultiplied([pixels as usize; 2], square.as_raw()))
}

fn file_icon_texture(ctx: &egui::Context, icon: &'static str, pixels: u32) -> Option<egui::TextureHandle> {
    static DRAWN_FOR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static TEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    // Another pack: its icons share names with the last one's.
    let generation = file_icons::generation();
    // Another text color: icons in `currentColor` take it.
    let text = u32::from_le_bytes(crate::ui::theme::colors().text.to_array());
    let pack_changed = DRAWN_FOR.swap(generation, std::sync::atomic::Ordering::Relaxed) != generation;
    if TEXT.swap(text, std::sync::atomic::Ordering::Relaxed) != text || pack_changed {
        FILE_ICONS.with_borrow_mut(HashMap::clear);
    }
    FILE_ICONS.with_borrow_mut(|cache| {
        cache
            .entry((icon, pixels))
            .or_insert_with(|| {
                let svg = file_icons::svg(icon)?;
                let image = match file_icons::picture(svg) {
                    Some(bytes) => draw_picture(&bytes, pixels)?,
                    // As in VS Code, an icon in `currentColor` takes the theme's text color.
                    None if svg.contains("currentColor") => {
                        let text = crate::ui::theme::colors().text;
                        let hex = format!("#{:02x}{:02x}{:02x}", text.r(), text.g(), text.b());
                        draw_svg(&svg.replace("currentColor", &hex), pixels)?
                    }
                    None => draw_svg(svg, pixels)?,
                };
                let name = format!("file_icon_{generation}_{text:08x}_{icon}_{pixels}");
                Some(ctx.load_texture(name, image, egui::TextureOptions::LINEAR))
            })
            .clone()
    })
}

/// Draws the icon for a file. `path` may be just its name; relative to the project, it
/// also tells a file in a test folder. Tests get a flask, except where their icon says so.
pub fn paint_file(painter: &egui::Painter, rect: Rect, path: &str) {
    paint_source(painter, rect, path, FileRole::of_name(path));
}

/// Draws a file's icon as JetBrains IDEs do once they've read it: its type in a ring if
/// it's one, with a mark where a program starts or tests are kept.
pub fn paint_source(painter: &egui::Painter, rect: Rect, path: &str, role: FileRole) {
    if let Some(kind) = role.class {
        paint_class(painter, rect, kind);
    } else {
        paint_theme_icon(painter, rect, path);
    }
    let own_flask = role.class.is_none() && file_icons::icon_for(path, false).starts_with("test");
    if role.test && !own_flask {
        paint_test_mark(painter, rect);
    } else if role.runs {
        paint_run_mark(painter, rect);
    }
}

fn paint_class(painter: &egui::Painter, rect: Rect, kind: ClassKind) {
    let (letter, color) = match kind {
        ClassKind::Class => ("C", Color32::from_rgb(0x54, 0x8A, 0xF7)),
        ClassKind::Struct => ("S", Color32::from_rgb(0x3F, 0xA8, 0xC4)),
        ClassKind::Abstract => ("A", Color32::from_rgb(0x7F, 0x9A, 0xC9)),
        ClassKind::Interface => ("I", Color32::from_rgb(0x57, 0x96, 0x5C)),
        ClassKind::Enum => ("E", Color32::from_rgb(0xB1, 0x89, 0xF5)),
        ClassKind::Record => ("R", Color32::from_rgb(0x54, 0x8A, 0xF7)),
        ClassKind::Annotation => ("@", Color32::from_rgb(0xC7, 0x7D, 0xBB)),
        ClassKind::Object => ("O", Color32::from_rgb(0xD0, 0x8F, 0x3E)),
        ClassKind::Trait => ("T", Color32::from_rgb(0x57, 0x96, 0x5C)),
        ClassKind::Component => ("<>", Color32::from_rgb(0x3F, 0xB5, 0xC4)),
        ClassKind::Hook => ("H", Color32::from_rgb(0xC9, 0xA0, 0x3C)),
        ClassKind::Page => ("P", Color32::from_rgb(0x57, 0xB0, 0x6A)),
        ClassKind::Route => ("R", Color32::from_rgb(0xD0, 0x8F, 0x3E)),
        ClassKind::CssModule => ("M", Color32::from_rgb(0x9C, 0x6F, 0xD0)),
    };
    paint_ring(painter, rect, letter, color);
}

/// A letter in a ring: what kind of thing a name is, in the tree and in completion.
pub fn paint_ring(painter: &egui::Painter, rect: Rect, letter: &str, color: Color32) {
    let radius = rect.width() * 0.46;
    painter.circle(rect.center(), radius, color.gamma_multiply(0.18), Stroke::new(1.2, color));
    let font = egui::FontId::proportional(rect.width() * if letter.len() > 1 { 0.5 } else { 0.7 });
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        letter,
        font,
        color.lerp_to_gamma(crate::ui::theme::colors().text, 0.45),
    );
}

/// Whether the color theme is a light one, for packs with icons for each.
fn light_theme() -> bool {
    let pal = crate::ui::theme::colors();
    pal.editor_bg.r() as u32 + pal.editor_bg.g() as u32 + pal.editor_bg.b() as u32 > 384
}

/// Draws one of the pack's icons; false when it has no such icon or it doesn't draw.
fn paint_packed(painter: &egui::Painter, rect: Rect, icon: &'static str) -> bool {
    let ctx = painter.ctx().clone();
    let pixels = (rect.width() * ctx.pixels_per_point()).round().max(1.0) as u32;
    let Some(texture) = file_icon_texture(&ctx, icon, pixels) else { return false };
    let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(texture.id(), rect, whole, Color32::WHITE);
    true
}

fn paint_theme_icon(painter: &egui::Painter, rect: Rect, path: &str) {
    paint_packed(painter, rect, file_icons::icon_for(path, light_theme()));
}

/// Draws a folder's icon from the icon pack: by its name, open or closed, or the project's
/// root. Returns false, drawing nothing, when the pack has none: the caller draws its own.
pub fn paint_pack_folder(painter: &egui::Painter, rect: Rect, name: &str, open: bool, root: bool) -> bool {
    file_icons::folder_icon_for(name, open, root, light_theme()).is_some_and(|icon| paint_packed(painter, rect, icon))
}

/// A folder's icon: the pack's, or else Coiman's own outline in `color`.
pub fn paint_folder(painter: &egui::Painter, rect: Rect, name: &str, open: bool, color: Color32) {
    if !paint_pack_folder(painter, rect, name, open, false) {
        paint(painter, rect, if open { Icon::FolderOpen } else { Icon::Folder }, color);
    }
}

/// A green triangle at an icon's corner: a program starts here.
fn paint_run_mark(painter: &egui::Painter, rect: Rect) {
    let size = rect.width() * 0.48;
    let mark = Rect::from_center_size(rect.right_bottom() - Vec2::splat(size * 0.3), Vec2::splat(size));
    painter.circle_filled(mark.center(), size * 0.56, crate::ui::theme::colors().editor_bg);
    let at = |x: f32, y: f32| mark.min + Vec2::new(x, y) * size;
    let points = vec![at(0.22, 0.08), at(0.92, 0.5), at(0.22, 0.92)];
    painter.add(egui::Shape::convex_polygon(
        points,
        crate::ui::signal::signal(Color32::from_rgb(0x57, 0xC0, 0x6A)),
        Stroke::NONE,
    ));
}

/// A flask at an icon's corner: this holds tests.
pub fn paint_test_mark(painter: &egui::Painter, rect: Rect) {
    let size = rect.width() * 0.62;
    let flask = Rect::from_center_size(rect.right_bottom() - Vec2::splat(size * 0.3), Vec2::splat(size));
    painter.circle_filled(flask.center(), size * 0.56, crate::ui::theme::colors().editor_bg);
    paint(painter, flask, Icon::Beaker, crate::ui::signal::signal(Color32::from_rgb(0x73, 0xC9, 0x91)));
}

/// A file icon allocated in a layout, knowing what the file is.
pub fn show_source(ui: &mut Ui, path: &str, role: FileRole, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_source(ui.painter(), rect, path, role);
    response
}

/// A file icon allocated in a layout.
pub fn show_file(ui: &mut Ui, name: &str, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_file(ui.painter(), rect, name);
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_packed_icon_draws() {
        let mut count = 0;
        for (name, svg) in file_icons::all_svgs() {
            let image = draw_svg(svg, 16).unwrap_or_else(|| panic!("{name} didn't draw"));
            assert!(image.pixels.iter().any(|p| p.a() > 0), "{name} is empty");
            count += 1;
        }
        assert!(count > 500, "{count}");
    }
}
