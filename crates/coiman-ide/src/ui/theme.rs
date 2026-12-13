//! The current color theme as egui colors and visuals. Theme data, VS Code
//! import and token matching live in `coiman_core::appearance::theme`.

use std::sync::atomic::{AtomicBool, Ordering};

pub use coiman_core::appearance::theme::*;
use egui::{Color32, CornerRadius, Margin, Rect, Stroke, Visuals};

/// Workbench colors as egui colors.
pub type Palette = coiman_core::appearance::theme::Palette<Color32>;

/// Converts a core color to an egui color.
pub fn c32(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// The gap around islands, and how round they are.
const GAP: i8 = 6;
const RADIUS: u8 = 10;
const MOTION_SECONDS: f32 = 0.14;

static ISLANDS: AtomicBool = AtomicBool::new(true);

/// In tests, the layout is each test's own: every app a test makes applies the default settings,
/// and tests run side by side, so a shared one changed under the tests that look at it.
#[cfg(test)]
#[allow(clippy::missing_const_for_thread_local, reason = "it is const: the lint misfires on it")]
mod here {
    use std::cell::Cell;
    thread_local! {
        pub(super) static ISLANDS: Cell<Option<bool>> = const { Cell::new(None) };
        pub(super) static DOCK: Cell<Option<bool>> = const { Cell::new(None) };
    }
}

/// `value` held between two edges; at the first one when they cross, as in a window with too little
/// room (a tall keyboard on a tablet), where `clamp` would end Coiman.
pub fn within(value: f32, from: f32, to: f32) -> f32 {
    value.min(to).max(from)
}

/// In a scrolling page: scrolls to the field being typed in when the room changes. A keyboard that
/// comes up covers the lower half of the page, where the tapped field may be; out of sight, it
/// would also let go of the keyboard.
pub fn keep_typed_in_sight(ui: &egui::Ui) {
    #[derive(Clone, Copy)]
    struct Room {
        height: f32,
        changed: f64,
        /// How far down the field the tap was, for one taller than the room.
        tapped: f32,
    }
    let id = ui.scope_id().with("room");
    let (height, now) = (ui.clip_rect().height(), ui.input(|i| i.time));
    let start = Room { height, changed: f64::NEG_INFINITY, tapped: 0.0 };
    let mut room = ui.data(|d| d.get_temp::<Room>(id)).unwrap_or(start);
    let typed = ui.memory(|m| m.focused()).and_then(|f| ui.ctx().read_response(f));
    let field = typed.filter(|r| r.layer_id == ui.layer_id()).map(|r| r.rect);
    if (height - room.height).abs() > 1.0 {
        // Android's keyboard slides in: the room changes over some frames.
        if now - room.changed > 0.5 {
            let at = ui.input(|i| i.pointer.latest_pos()).filter(|p| field.is_some_and(|f| f.contains(*p)));
            room.tapped = at.zip(field).map_or(0.0, |(p, f)| p.y - f.top());
        }
        (room.height, room.changed) = (height, now);
    }
    ui.data_mut(|d| d.insert_temp(id, room));
    if let Some(field) = field.filter(|_| now - room.changed <= 0.5) {
        let line = if field.height() < height * 0.6 {
            field
        } else {
            egui::Rect::from_x_y_ranges(field.x_range(), egui::Rangef::point(field.top() + room.tapped).expand(12.0))
        };
        ui.scroll_to_rect(line.expand(12.0), None);
        ui.ctx().request_repaint();
    }
}

/// A row laid out in reading order: from the left, or from the right when the interface reads
/// from the right.
pub fn reading_row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    if !coiman_core::i18n::right_to_left() {
        return ui.horizontal(add);
    }
    // As `horizontal` does: one row's height to start with, not all that is left, or the row is
    // centred in the whole panel.
    let start = egui::vec2(ui.available_size_before_wrap().x, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(start, reading_order(), add)
}

/// Like [`reading_row`], going on to the next line when the row is full.
pub fn reading_row_wrapped<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    if !coiman_core::i18n::right_to_left() {
        return ui.horizontal_wrapped(add);
    }
    let start = egui::vec2(ui.available_size_before_wrap().x, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(start, reading_order().with_main_wrap(true), add)
}

/// A menu, or inside a menu, the button of a smaller one: its arrow points the way it's read.
pub fn menu_button<R>(ui: &mut egui::Ui, text: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::Response {
    use egui::containers::menu::{SubMenuButton, is_in_menu};
    if coiman_core::i18n::right_to_left() && is_in_menu(ui) {
        let name = (egui::RichText::new("‹").weak(), egui::Atom::grow(), text);
        SubMenuButton::from_button(egui::Button::new(name)).ui(ui, |ui| ui.with_layout(menu_order(), add)).0
    } else {
        ui.menu_button(text, add).response
    }
}

/// Where `inner`, placed by hand from the left of `outer`, goes: there, or the same distance
/// from the right when the interface reads from the right.
pub fn placed(outer: egui::Rect, inner: egui::Rect) -> egui::Rect {
    if coiman_core::i18n::right_to_left() {
        let left = outer.left() + outer.right() - inner.right();
        egui::Rect::from_min_size(egui::pos2(left, inner.top()), inner.size())
    } else {
        inner
    }
}

/// Where text drawn by hand starts, `inset` from the start of `rect` and `down` from its top.
pub fn text_start(rect: egui::Rect, inset: f32, down: f32) -> (egui::Pos2, egui::Align2) {
    if coiman_core::i18n::right_to_left() {
        (egui::pos2(rect.right() - inset, rect.top() + down), egui::Align2::RIGHT_TOP)
    } else {
        (egui::pos2(rect.left() + inset, rect.top() + down), egui::Align2::LEFT_TOP)
    }
}

/// The side text starts at, for a field.
pub fn reading_start() -> egui::Align2 {
    if coiman_core::i18n::right_to_left() { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER }
}

/// The layout of a row in reading order.
pub fn reading_order() -> egui::Layout {
    if coiman_core::i18n::right_to_left() {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    }
}

/// A column whose lines start at the side the interface reads from.
pub fn reading_column<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    if coiman_core::i18n::right_to_left() {
        ui.with_layout(egui::Layout::top_down(egui::Align::Max), add)
    } else {
        ui.vertical(add)
    }
}

/// A dialog's or a panel's contents. Read from the right, its lines start at the right, and so
/// do the rows in it: `ui.horizontal` follows the column it's in.
pub fn reading_page<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if coiman_core::i18n::right_to_left() {
        ui.with_layout(egui::Layout::top_down(egui::Align::Max), add).inner
    } else {
        add(ui)
    }
}

/// Code, and what a program wrote, inside a panel: from the left in any language.
pub fn code_page<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if coiman_core::i18n::right_to_left() {
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), add).inner
    } else {
        add(ui)
    }
}

/// Lays out the text of a field that holds code: each line from the left, whatever its first
/// letter, as the editor does.
pub fn code_layouter(
    font: egui::FontId,
) -> impl FnMut(&egui::Ui, &dyn egui::TextBuffer, f32) -> std::sync::Arc<egui::Galley> {
    move |ui, text, width| {
        let color = ui.visuals().override_text_color.unwrap_or(ui.visuals().widgets.inactive.text_color());
        let mut job = egui::text::LayoutJob::simple(text.as_str().to_owned(), font.clone(), color, width);
        job.left_to_right = true;
        job.keep_trailing_whitespace = true;
        ui.fonts_mut(|f| f.layout_job(job))
    }
}

/// A row starting at its top, whichever side it's read from.
pub fn row_from(right: bool) -> egui::Layout {
    if right { egui::Layout::right_to_left(egui::Align::TOP) } else { egui::Layout::left_to_right(egui::Align::TOP) }
}

/// The layout of a column whose lines start at the side the interface reads from.
pub fn column_order() -> egui::Layout {
    egui::Layout::top_down(if coiman_core::i18n::right_to_left() { egui::Align::Max } else { egui::Align::Min })
}

/// The layout of a menu's items.
pub fn menu_order() -> egui::Layout {
    let start = if coiman_core::i18n::right_to_left() { egui::Align::Max } else { egui::Align::Min };
    egui::Layout::top_down_justified(start)
}

/// The menu of a right click.
pub fn context_menu(on: &egui::Response, add: impl FnOnce(&mut egui::Ui)) {
    egui::Popup::context_menu(on).layout(menu_order()).show(add);
}

/// The layout of a row filled from its end: buttons that take their width before a box that
/// fills the rest.
pub fn from_the_end() -> egui::Layout {
    if coiman_core::i18n::right_to_left() {
        egui::Layout::left_to_right(egui::Align::Center)
    } else {
        egui::Layout::right_to_left(egui::Align::Center)
    }
}

/// Where text starts in a row, `inset` from its start: from the left, or from the right when
/// the interface reads from the right; with the alignment to draw it with.
pub fn row_start(rect: egui::Rect, inset: f32) -> (egui::Pos2, egui::Align2) {
    if coiman_core::i18n::right_to_left() {
        (egui::pos2(rect.right() - inset, rect.center().y), egui::Align2::RIGHT_CENTER)
    } else {
        (egui::pos2(rect.left() + inset, rect.center().y), egui::Align2::LEFT_CENTER)
    }
}

pub fn islands() -> bool {
    #[cfg(test)]
    if let Some(on) = here::ISLANDS.with(std::cell::Cell::get) {
        return on;
    }
    ISLANDS.load(Ordering::Relaxed)
}

static DOCK: AtomicBool = AtomicBool::new(true);

static TOUCH: AtomicBool = AtomicBool::new(false);

/// How minimize, maximize and close are drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonLook {
    /// Flat and wide, as on Windows.
    Windows,
    /// Three colored dots.
    Dots,
    /// Round buttons with a mark in each.
    Circles,
    /// Raised square buttons.
    Boxes,
    /// `[_] [□] [X]` in the code font.
    Brackets,
}

/// How editor tabs are drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabStyle {
    /// As the layout draws them.
    Layout,
    Chips,
    Underline,
    Square,
    Slanted,
}

/// How scroll bars are drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scrollbars {
    /// Over the content, shown while scrolling or under the pointer.
    Default,
    Thin,
    Wide,
    Hidden,
}

/// Space around rows, buttons and panels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Density {
    Compact,
    Normal,
    Roomy,
}

/// The workbench's parts drawn as settings ask: window buttons, tabs, scroll bars, spacing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Chrome {
    /// `None` draws them as the Style does.
    pub buttons: Option<ButtonLook>,
    pub buttons_left: bool,
    pub close_red: bool,
    pub tabs: TabStyle,
    pub scrollbars: Scrollbars,
    pub density: Density,
}

impl Chrome {
    pub const DEFAULT: Self = Self {
        buttons: None,
        buttons_left: cfg!(target_os = "macos"),
        close_red: true,
        tabs: TabStyle::Layout,
        scrollbars: Scrollbars::Default,
        density: Density::Normal,
    };

    pub fn from_settings(s: &coiman_core::settings::WorkbenchSettings) -> Self {
        Self {
            buttons: match s.window_buttons.trim() {
                "windows" => Some(ButtonLook::Windows),
                "dots" => Some(ButtonLook::Dots),
                "circles" => Some(ButtonLook::Circles),
                "boxes" => Some(ButtonLook::Boxes),
                "brackets" => Some(ButtonLook::Brackets),
                _ => None,
            },
            buttons_left: s.window_buttons_side.trim() == "left",
            close_red: s.close_button_red,
            tabs: match s.tab_style.trim() {
                "chips" => TabStyle::Chips,
                "underline" => TabStyle::Underline,
                "square" => TabStyle::Square,
                "slanted" => TabStyle::Slanted,
                _ => TabStyle::Layout,
            },
            scrollbars: match s.scrollbars.trim() {
                "thin" => Scrollbars::Thin,
                "wide" => Scrollbars::Wide,
                "hidden" => Scrollbars::Hidden,
                _ => Scrollbars::Default,
            },
            density: match s.density.trim() {
                "compact" => Density::Compact,
                "roomy" => Density::Roomy,
                _ => Density::Normal,
            },
        }
    }

    /// The window buttons' look: the setting's, else the Style's.
    pub fn button_look(&self) -> ButtonLook {
        self.buttons.unwrap_or(match style() {
            Style::Bevel => ButtonLook::Boxes,
            Style::Terminal => ButtonLook::Brackets,
            // A Mac's own: three colored dots.
            Style::Flat if cfg!(target_os = "macos") => ButtonLook::Dots,
            Style::Flat => ButtonLook::Windows,
        })
    }
}

/// A list row's height in lines of text, by density.
pub fn row_lines() -> f32 {
    density_lines(chrome().density)
}

fn density_lines(density: Density) -> f32 {
    match density {
        Density::Compact => 1.4,
        Density::Normal => 1.7,
        Density::Roomy => 2.1,
    }
}

static CHROME: std::sync::RwLock<Chrome> = std::sync::RwLock::new(Chrome::DEFAULT);

/// The workbench parts' settings (see [`Chrome`]).
pub fn chrome() -> Chrome {
    *CHROME.read().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Takes new workbench part settings; `apply_style` puts spacing and scroll bars in place.
pub fn set_chrome(chrome: Chrome) {
    *CHROME.write().unwrap_or_else(std::sync::PoisonError::into_inner) = chrome;
}

/// Larger targets for fingers (`workbench.touch`, on by itself on a phone).
pub fn touch() -> bool {
    TOUCH.load(Ordering::Relaxed)
}

pub fn set_touch(on: bool) {
    TOUCH.store(on, Ordering::Relaxed);
}

/// The Dock layout: tools in a dock at the bottom, opening as sheets over the code.
pub fn dock() -> bool {
    #[cfg(test)]
    if let Some(on) = here::DOCK.with(std::cell::Cell::get) {
        return on;
    }
    DOCK.load(Ordering::Relaxed)
}

/// What's behind the open files: cards stand on the editor's own color in the Dock layout.
pub fn tab_bar_bg() -> Color32 {
    if dock() { colors().editor_bg } else { colors().tab_inactive_bg }
}

pub fn set_dock(on: bool) {
    #[cfg(test)]
    here::DOCK.with(|here| here.set(Some(on)));
    #[cfg(not(test))]
    DOCK.store(on, Ordering::Relaxed);
}

/// Chooses between the island layout and the classic one, and restyles egui.
pub fn set_islands(ctx: &egui::Context, on: bool) {
    #[cfg(test)]
    here::ISLANDS.with(|here| here.set(Some(on)));
    #[cfg(not(test))]
    ISLANDS.store(on, Ordering::Relaxed);
    apply_visuals(ctx, &colors());
}

/// `workbench.style`: 0 follows the theme, 1 flat, 2 bevelled, 3 terminal.
static STYLE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Draws every theme in one style, or (`None`) each in its own, and restyles egui.
pub fn set_style_override(ctx: &egui::Context, style: Option<Style>) {
    let code = match style {
        None => 0,
        Some(Style::Flat) => 1,
        Some(Style::Bevel) => 2,
        Some(Style::Terminal) => 3,
    };
    STYLE.store(code, Ordering::Relaxed);
    apply_visuals(ctx, &colors());
}

/// The style the window is drawn in: the setting's, else the theme's.
pub fn style() -> Style {
    match STYLE.load(Ordering::Relaxed) {
        1 => Style::Flat,
        2 => Style::Bevel,
        3 => Style::Terminal,
        _ => current().palette.style,
    }
}

/// True when the window is drawn bevelled: square corners, raised and sunken edges.
pub fn bevelled() -> bool {
    style() == Style::Bevel
}

/// Colors of the current theme.
pub fn colors() -> Palette {
    let mut palette = current().palette;
    palette.style = style();
    let mut colors = if islands() { palette.islands().map(c32) } else { palette.map(c32) };
    if let Some([removed, added, modified]) = super::signal::changes(colors.dark) {
        (colors.removed, colors.added, colors.modified) = (removed, added, modified);
    }
    colors
}

/// Makes `theme` current and restyles egui.
pub fn set(ctx: &egui::Context, theme: Theme) {
    set_current(theme);
    apply_visuals(ctx, &colors());
    set_window_icon(ctx);
}

/// The window's icon takes the theme's accent, as the logo in the window does.
fn set_window_icon(ctx: &egui::Context) {
    let accent = current().palette.accent;
    let mut clock = std::time::Instant::now();
    if let Some(icon) = crate::ui::icons::window_icon(accent) {
        crate::app::slow_step("drawing the window's icon", &mut clock);
        #[cfg(windows)]
        crate::ui::icons::set_taskbar_icon(&icon);
        crate::app::slow_step("the taskbar's icon", &mut clock);
        ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(icon))));
    }
}

/// Each frame: sets the window's icon again once the window has been on screen for a moment.
/// Windows' taskbar asks for it as the window appears, while the app is still starting, and
/// asks again only when it's set.
pub fn settle_window_icon(ctx: &egui::Context) {
    static TIMES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    const AT: [f64; 2] = [0.5, 3.0];
    let done = TIMES.load(Ordering::Relaxed);
    let Some(&at) = AT.get(done).filter(|_| cfg!(windows)) else { return };
    let now = ctx.input(|i| i.time);
    if now >= at {
        TIMES.store(done + 1, Ordering::Relaxed);
        set_window_icon(ctx);
    }
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(0.5));
}

/// How long panels, tabs and popups take to change: not at all with reduced motion.
pub fn set_motion(ctx: &egui::Context, reduced: bool) {
    let seconds = if reduced { 0.0 } else { MOTION_SECONDS };
    ctx.all_styles_mut(|style| {
        style.animation_time = seconds;
        style.scroll_animation =
            if reduced { egui::style::ScrollAnimation::none() } else { egui::style::ScrollAnimation::default() };
    });
}

/// Whether things change at once, without moving there.
pub fn still(ctx: &egui::Context) -> bool {
    ctx.global_style().animation_time == 0.0
}

/// How long a small control takes to answer a press: a switch, a button that dips.
pub fn press_time(ctx: &egui::Context) -> f32 {
    if still(ctx) { 0.0 } else { 0.12 }
}

/// Something is going on: a turning ring, or three dots that stay still with reduced motion.
pub fn busy(ui: &mut egui::Ui) -> egui::Response {
    if !still(ui.ctx()) {
        return ui.spinner();
    }
    let (rect, response) =
        ui.allocate_exact_size(egui::Vec2::splat(ui.spacing().interact_size.y), egui::Sense::hover());
    let color = colors().text_dim;
    for step in [-1.0, 0.0, 1.0] {
        let at = rect.center() + egui::vec2(step * rect.width() * 0.28, 0.0);
        ui.painter().circle_filled(at, rect.width() * 0.08, color);
    }
    response
}

/// A value that glides to `target`, a little slower than a fade so the eye can follow it.
/// Jumps with reduced motion.
pub fn glide(ctx: &egui::Context, id: egui::Id, target: f32) -> f32 {
    let time = ctx.global_style().animation_time * 1.6;
    ctx.animate_value_with_time(id, target, time)
}

/// From 0 to 1 as `on` turns true, and back, over the current motion time.
pub fn eased(ctx: &egui::Context, id: egui::Id, on: bool) -> f32 {
    ctx.animate_bool(id, on)
}

/// Where a tool window of this width first opens: centered, clear of the top bar and its
/// window buttons.
pub fn window_spot(ctx: &egui::Context, width: f32) -> egui::Pos2 {
    let room = ctx.content_rect();
    egui::pos2(room.center().x - width / 2.0, room.top() + 60.0)
}

/// The gaps an island keeps on these sides, or none in the classic layout.
pub fn island_gaps(left: bool, right: bool, top: bool, bottom: bool) -> Margin {
    if !islands() {
        return Margin::ZERO;
    }
    let gap = |on: bool| if on { GAP } else { 0 };
    Margin { left: gap(left), right: gap(right), top: gap(top), bottom: gap(bottom) }
}

/// A panel's frame: filled and rounded inside its gaps.
pub fn island_frame(fill: Color32, inner: Margin, gaps: Margin) -> egui::Frame {
    let frame = egui::Frame::new().fill(fill).inner_margin(inner);
    if bevelled() {
        // Square, standing out from the canvas.
        let edge = Stroke::new(1.0, crate::ui::look::WINDOW);
        return if islands() { frame.outer_margin(gaps).stroke(edge) } else { frame };
    }
    if islands() { frame.outer_margin(gaps).corner_radius(CornerRadius::same(RADIUS)) } else { frame }
}

/// Rounds off what panels drew square, right to the corners of their islands: tab bars and
/// editors don't know they're in one.
pub fn round_island_corners(ctx: &egui::Context, islands: &[Rect]) {
    round_island_corners_sides(ctx, islands, true, true);
}

/// The same rounding, for an island that meets another one on a side: that
/// side stays square, so there is a clean seam instead of a cut-out corner.
pub fn round_island_corners_sides(ctx: &egui::Context, islands: &[Rect], left: bool, right: bool) {
    if bevelled() {
        return;
    }
    let id = egui::LayerId::new(egui::Order::Background, egui::Id::unique("island_corners"));
    let painter = ctx.layer_painter(id);
    let canvas = colors().activity_bg;
    let radius = f32::from(RADIUS);
    let mut mesh = egui::Mesh::default();
    for rect in islands {
        let corners = [
            (rect.left_top(), 1.0, 1.0, left),
            (rect.right_top(), -1.0, 1.0, right),
            (rect.left_bottom(), 1.0, -1.0, left),
            (rect.right_bottom(), -1.0, -1.0, right),
        ];
        for (corner, x, y, on) in corners {
            if !on {
                continue;
            }
            let center = corner + egui::vec2(x, y) * radius;
            let apex = mesh.vertices.len() as u32;
            mesh.colored_vertex(corner, canvas);
            const STEPS: u32 = 8;
            for step in 0..=STEPS {
                let angle = step as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
                mesh.colored_vertex(center - egui::vec2(x * angle.cos(), y * angle.sin()) * radius, canvas);
                if step > 0 {
                    mesh.add_triangle(apex, apex + step, apex + step + 1);
                }
            }
        }
    }
    painter.add(mesh);
}

fn apply_visuals(ctx: &egui::Context, p: &Palette) {
    let mut visuals = if p.dark { Visuals::dark() } else { Visuals::light() };
    visuals.panel_fill = p.sidebar_bg;
    visuals.window_fill = p.sidebar_bg;
    visuals.extreme_bg_color = p.editor_bg;
    visuals.faint_bg_color = p.hover_bg;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = p.selection;
    visuals.selection.stroke = Stroke::new(1.0, p.text);
    visuals.hyperlink_color = p.accent;
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.window_corner_radius = CornerRadius::same(if islands() { RADIUS } else { 6 });

    let w = &mut visuals.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.inactive.weak_bg_fill = Color32::TRANSPARENT;
    w.inactive.bg_fill = p.widget_bg;
    w.hovered.weak_bg_fill = p.hover_bg;
    w.hovered.bg_fill = p.hover_bg;
    w.hovered.bg_stroke = Stroke::NONE;
    w.active.weak_bg_fill = p.hover_bg;
    w.active.bg_fill = p.hover_bg;
    w.open.weak_bg_fill = p.hover_bg;
    if islands() {
        visuals.menu_corner_radius = CornerRadius::same(8);
        for widget in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            widget.corner_radius = CornerRadius::same(5);
        }
    }
    let bevel = p.style == Style::Bevel;
    if bevel {
        // Square corners and marked edges, which `bevel` draws raised, sunken or etched.
        use crate::ui::look::{ETCHED, RAISED, SUNKEN, WINDOW};
        w.noninteractive.bg_stroke = Stroke::new(1.0, ETCHED);
        w.inactive.bg_stroke = Stroke::new(1.0, RAISED);
        w.hovered.bg_stroke = Stroke::new(1.0, RAISED);
        w.active.bg_stroke = Stroke::new(1.0, SUNKEN);
        w.open.bg_stroke = Stroke::new(1.0, SUNKEN);
        visuals.window_stroke = Stroke::new(1.0, WINDOW);
        visuals.window_corner_radius = CornerRadius::ZERO;
        visuals.menu_corner_radius = CornerRadius::ZERO;
        visuals.window_shadow = egui::Shadow::NONE;
        visuals.popup_shadow = egui::Shadow::NONE;
        for widget in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            widget.corner_radius = CornerRadius::ZERO;
        }
    }
    // Text fields get the editor's color off by one step in blue, which no other widget has,
    // so the bevel can sink exactly them.
    let field = {
        let [r, g, b, _] = p.editor_bg.to_array();
        Color32::from_rgb(r, g, if b == 255 { 254 } else { b + 1 })
    };
    if bevel {
        visuals.text_edit_bg_color = Some(field);
    }
    let terminal = p.style == Style::Terminal;
    if terminal {
        // Square outlines in the dim shade, lit up in the bright one under the pointer.
        let (dim, lit) = (Stroke::new(1.0, p.border), Stroke::new(1.0, p.accent));
        w.noninteractive.bg_stroke = dim;
        w.inactive.bg_stroke = dim;
        w.hovered.bg_stroke = lit;
        w.active.bg_stroke = lit;
        w.open.bg_stroke = lit;
        visuals.window_stroke = dim;
        visuals.window_corner_radius = CornerRadius::ZERO;
        visuals.menu_corner_radius = CornerRadius::ZERO;
        visuals.window_shadow = egui::Shadow::NONE;
        visuals.popup_shadow = egui::Shadow::NONE;
        for widget in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            widget.corner_radius = CornerRadius::ZERO;
        }
    }
    let look = if bevel {
        Some(crate::ui::look::Look {
            edges: Some(crate::ui::look::Edges {
                light: p.sidebar_bg.lerp_to_gamma(Color32::WHITE, 0.3),
                dark: p.border.lerp_to_gamma(Color32::BLACK, 0.35),
                field,
                border: p.border,
            }),
            glow: false,
            scanlines: None,
        })
    } else if terminal {
        Some(crate::ui::look::Look { edges: None, glow: true, scanlines: Some(Color32::from_black_alpha(46)) })
    } else {
        None
    };
    crate::ui::look::set(ctx, look);
    // egui keeps a style for light mode and one for dark, and picks by the system's mode:
    // both get the same look, or a change there would bring back egui's own colors.
    ctx.all_styles_mut(|style| style.visuals = visuals.clone());
}

/// Spacing and the workbench (non-editor) font size.
pub fn apply_style(ctx: &egui::Context, ui_font_size: f32) {
    use egui::{FontId, TextStyle};
    let size = ui_font_size.clamp(8.0, 32.0);
    ctx.all_styles_mut(|style| {
        // The calm layout breathes a little more.
        let roomy = islands();
        style.spacing.item_spacing = if roomy { egui::vec2(8.0, 4.0) } else { egui::vec2(6.0, 3.0) };
        style.spacing.button_padding = if roomy { egui::vec2(8.0, 3.0) } else { egui::vec2(6.0, 2.0) };
        style.spacing.interact_size.y = 20.0;
        let chrome = chrome();
        match chrome.density {
            Density::Compact => {
                style.spacing.item_spacing = egui::vec2(4.0, 1.0);
                style.spacing.button_padding = egui::vec2(4.0, 1.0);
                style.spacing.interact_size.y = 16.0;
            }
            Density::Roomy => {
                style.spacing.item_spacing = egui::vec2(10.0, 7.0);
                style.spacing.button_padding = egui::vec2(10.0, 5.0);
                style.spacing.interact_size.y = 24.0;
            }
            Density::Normal => {}
        }
        style.spacing.scroll = match chrome.scrollbars {
            Scrollbars::Default => egui::style::ScrollStyle::floating(),
            Scrollbars::Thin => egui::style::ScrollStyle {
                bar_width: 6.0,
                floating_allocated_width: 4.0,
                ..egui::style::ScrollStyle::thin()
            },
            Scrollbars::Wide => egui::style::ScrollStyle {
                bar_width: 12.0,
                dormant_handle_opacity: 0.6,
                dormant_background_opacity: 0.3,
                ..egui::style::ScrollStyle::solid()
            },
            Scrollbars::Hidden => egui::style::ScrollStyle {
                bar_width: 0.0,
                floating_width: 0.0,
                active_background_opacity: 0.0,
                interact_background_opacity: 0.0,
                active_handle_opacity: 0.0,
                interact_handle_opacity: 0.0,
                ..egui::style::ScrollStyle::floating()
            },
        };
        if touch() {
            // A fingertip is wider than a pointer: rows, buttons and scroll bars grow.
            style.spacing.item_spacing = egui::vec2(10.0, 8.0);
            style.spacing.button_padding = egui::vec2(12.0, 8.0);
            style.spacing.interact_size.y = 36.0;
            style.spacing.scroll.bar_width = 14.0;
        }
        style.text_styles = [
            (TextStyle::Small, FontId::proportional(size * 0.8)),
            (TextStyle::Body, FontId::proportional(size)),
            (TextStyle::Button, FontId::proportional(size)),
            (TextStyle::Heading, FontId::proportional(size * 1.4)),
            (TextStyle::Monospace, FontId::monospace(size)),
        ]
        .into();
    });
    // Keep egui's own Ctrl+=/- window zoom off: the app handles those keys and saves the result.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
}

#[cfg(test)]
mod motion_tests {
    /// With reduced motion, waiting doesn't turn: nothing asks for another frame.
    #[test]
    fn waiting_stays_still_with_reduced_motion() {
        let frames_asked = |reduced: bool| {
            let ctx = egui::Context::default();
            super::set_motion(&ctx, reduced);
            assert_eq!((super::still(&ctx), super::press_time(&ctx) == 0.0), (reduced, reduced));
            let mut soon = false;
            for _ in 0..6 {
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    super::busy(ui);
                });
                out.textures_delta.clear();
                soon = out.viewport_output.values().any(|v| v.repaint_delay.is_zero());
            }
            soon
        };
        assert!(frames_asked(false));
        assert!(!frames_asked(true));
    }
}

#[cfg(test)]
mod chrome_tests {
    use super::*;
    use coiman_core::settings::WorkbenchSettings;

    /// The defaults keep today's window; each word picks its part, and unknown words fall back.
    #[test]
    fn chrome_reads_the_settings() {
        assert_eq!(Chrome::from_settings(&WorkbenchSettings::default()), Chrome::DEFAULT);
        let s = WorkbenchSettings {
            window_buttons: "dots".to_owned(),
            window_buttons_side: "left".to_owned(),
            close_button_red: false,
            tab_style: "slanted".to_owned(),
            scrollbars: "hidden".to_owned(),
            density: "compact".to_owned(),
            ..WorkbenchSettings::default()
        };
        let c = Chrome::from_settings(&s);
        assert_eq!(c.buttons, Some(ButtonLook::Dots));
        assert!(c.buttons_left && !c.close_red);
        assert_eq!((c.tabs, c.scrollbars, c.density), (TabStyle::Slanted, Scrollbars::Hidden, Density::Compact));
        let odd = WorkbenchSettings { window_buttons: "huge".to_owned(), density: "x".to_owned(), ..s };
        let c = Chrome::from_settings(&odd);
        assert_eq!((c.buttons, c.density), (None, Density::Normal));
    }

    /// Density changes list rows, compact shortest.
    #[test]
    fn density_sets_row_height() {
        let normal = density_lines(Density::Normal);
        assert!(density_lines(Density::Compact) < normal && density_lines(Density::Roomy) > normal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_placed_by_hand_mirrors_in_its_box() {
        let outer = egui::Rect::from_min_max(egui::pos2(100.0, 0.0), egui::pos2(300.0, 50.0));
        let inner = egui::Rect::from_min_size(egui::pos2(110.0, 5.0), egui::vec2(20.0, 10.0));
        coiman_core::i18n::set_direction_on_this_thread(Some(false));
        assert_eq!(placed(outer, inner), inner);
        assert_eq!(text_start(outer, 10.0, 5.0), (inner.min, egui::Align2::LEFT_TOP));
        coiman_core::i18n::set_direction_on_this_thread(Some(true));
        let mirrored = placed(outer, inner);
        assert_eq!(mirrored.right_top(), egui::pos2(290.0, 5.0));
        assert_eq!(mirrored.size(), inner.size());
        assert_eq!(placed(outer, mirrored), inner);
        assert_eq!(text_start(outer, 10.0, 5.0), (mirrored.right_top(), egui::Align2::RIGHT_TOP));
        coiman_core::i18n::set_direction_on_this_thread(None);
    }
}
