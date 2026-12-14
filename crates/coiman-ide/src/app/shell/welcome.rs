//! The Welcome page: Coiman IDE's own, not a list of links. A greeting with the icon, four
//! tiles to start from (a folder, a clone, a sample project, a new file), recent projects
//! as cards with their badges, and the keys worth knowing.

use coiman_core::project::project_tree::project_badge;
use eframe::egui;
use egui::{Align2, Color32, RichText, Sense};

use crate::app::CodeApp;
use crate::app::recent_ui::RecentClick;
use crate::commands::Command;
use crate::ui::icons::{self, Icon};
use crate::ui::theme;

const WIDTH: f32 = 860.0;

/// "Good morning" and the like, by the clock here.
fn greeting() -> &'static str {
    let hour = coiman_core::appearance::theme_schedule::minute_now() / 60;
    match hour {
        5..=11 => t!("Good morning"),
        12..=17 => t!("Good afternoon"),
        _ => t!("Good evening"),
    }
}

/// Who the greeting is for: `setting` when set (`-` for no one), else the first word of
/// Git's `user.name`, else the account's name. Git is asked once, in the background: the first
/// time it runs after a while it can take over a second. No name until it has answered.
fn greeted(setting: &str, ctx: &egui::Context) -> Option<String> {
    match setting.trim() {
        "-" => return None,
        "" => {}
        name => return Some(name.to_owned()),
    }
    static FOUND: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    static ASKED: std::sync::Once = std::sync::Once::new();
    ASKED.call_once(|| {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let git = coiman_core::language::lsp::servers::which("git").and_then(|git| {
                coiman_core::language::lsp::discovery::quiet_command(&git)
                    .args(["config", "--get", "user.name"])
                    .stdin(std::process::Stdio::null())
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            });
            let account = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).ok();
            let _ = FOUND.set(first_name(git.as_deref()).or_else(|| first_name(account.as_deref())));
            ctx.request_repaint();
        });
    });
    FOUND.get().cloned().flatten()
}

/// The first word of a name, with a capital: "manuel.pereira" and "Manuel Pereira" give "Manuel".
fn first_name(name: Option<&str>) -> Option<String> {
    let word = name?.split(|c: char| c.is_whitespace() || c == '.' || c == '_').find(|w| !w.is_empty())?;
    let mut chars = word.chars();
    let first = chars.next()?;
    Some(first.to_uppercase().chain(chars).collect())
}

fn tile_height(width: f32) -> f32 {
    if width < 200.0 { 124.0 } else { 108.0 }
}

/// A tile: an icon, what it does, a line on it, and its keys. Returns whether it was clicked.
fn tile(ui: &mut egui::Ui, width: f32, icon: Icon, title: &str, line: &str, keys: &str) -> bool {
    let pal = theme::colors();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, tile_height(width)), Sense::click());
    let hover = theme::eased(ui.ctx(), resp.id.with("hover"), resp.hovered());
    let p = ui.painter();
    p.rect_filled(rect, 12.0, pal.widget_bg.lerp_to_gamma(pal.hover_bg, hover));
    let edge = pal.border.lerp_to_gamma(pal.accent, hover);
    p.rect_stroke(rect, 12.0, egui::Stroke::new(1.0 + hover, edge), egui::StrokeKind::Inside);
    // The icon on a round tile of the accent color.
    let spot = egui::Rect::from_min_size(rect.min + egui::vec2(16.0, 16.0), egui::vec2(34.0, 34.0));
    let spot = theme::placed(rect, spot);
    p.rect_filled(spot, 9.0, pal.accent.gamma_multiply(0.18 + 0.12 * hover));
    icons::paint(p, spot.shrink(7.0), icon, pal.accent);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let (at, align) = theme::text_start(rect, 16.0, 64.0);
    p.text(at, align, title, egui::FontId::proportional(font.size * 1.1), pal.text);
    let small = egui::FontId::proportional(font.size * 0.85);
    let clip = rect.shrink2(egui::vec2(16.0, 0.0));
    let (at, align) = theme::text_start(rect, 16.0, 84.0);
    // A narrow tile breaks its line in two rather than cutting it.
    let text = p.layout(line.to_owned(), small.clone(), pal.text_dim, clip.width());
    let first = text.rows.first().map_or(0.0, |row| row.height());
    let spot = align.anchor_size(at, egui::vec2(text.size().x, first));
    p.with_clip_rect(clip).galley(spot.min, text, pal.text_dim);
    if !keys.is_empty() {
        let (at, align) = if coiman_core::i18n::right_to_left() {
            (rect.left_top() + egui::vec2(14.0, 16.0), Align2::LEFT_TOP)
        } else {
            (rect.right_top() + egui::vec2(-14.0, 16.0), Align2::RIGHT_TOP)
        };
        p.text(at, align, keys, small, pal.text_dim);
    }
    resp.clicked()
}

impl CodeApp {
    /// Whether the side panel shows: as set, but not on the Welcome page unless asked for
    /// there.
    pub(crate) fn sidebar_shown(&self) -> bool {
        self.sidebar_visible && (!self.docs.is_empty() || self.welcome_sidebar)
    }

    pub(crate) fn welcome(&mut self, ui: &mut egui::Ui) -> Option<Command> {
        let mut cmd = None;
        let mut recent_click = None;
        let pal = theme::colors();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let width = WIDTH.min(ui.available_width() - 48.0);
            let side = ((ui.available_width() - width) / 2.0).max(24.0);
            ui.add_space((ui.available_height() * 0.12).clamp(40.0, 140.0));
            theme::reading_row(ui, |ui| {
                ui.add_space(side);
                theme::reading_column(ui, |ui| {
                    ui.set_width(width);
                    // The greeting, with the icon.
                    theme::reading_row(ui, |ui| {
                        let logo = crate::app::workbench::logo_texture(ui.ctx());
                        ui.add(egui::Image::new(&logo).fit_to_exact_size(egui::vec2(64.0, 64.0)));
                        ui.add_space(14.0);
                        theme::reading_column(ui, |ui| {
                            ui.add_space(6.0);
                            let hello = match greeted(&self.settings.workbench.greeting_name, ui.ctx()) {
                                Some(name) => t!("{greeting}, {name}.", greeting = greeting(), name = name),
                                None => format!("{}.", greeting()),
                            };
                            ui.label(RichText::new(hello).size(30.0).strong().color(pal.text));
                            ui.label(
                                RichText::new(t!("Coiman IDE. Open a project, or start one."))
                                    .size(15.0)
                                    .color(pal.text_dim),
                            );
                        });
                    });
                    // First time here: the tour, offered.
                    if !crate::app::tour::seen() {
                        ui.add_space(18.0);
                        let font = egui::FontId::proportional(15.0);
                        let offer = t!("New here? A two-minute tour shows where everything is.");
                        let rtl = coiman_core::i18n::right_to_left();
                        let take = t!("Take the tour  →");
                        let take = if rtl { take.replace('→', "←") } else { take.to_owned() };
                        let lay = |ui: &egui::Ui, text: String, color, wrap| {
                            ui.painter().layout(text, font.clone(), color, wrap)
                        };
                        let link = lay(ui, take, pal.accent, f32::INFINITY);
                        // In a row when both fit; on a phone, the link goes under the offer.
                        let whole = lay(ui, offer.to_owned(), pal.text, f32::INFINITY);
                        let beside = whole.size().x + link.size().x + 60.0 <= width;
                        let text = if beside { whole } else { lay(ui, offer.to_owned(), pal.text, width - 36.0) };
                        let height = if beside { 52.0 } else { text.size().y + link.size().y + 36.0 };
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
                        let hover = theme::eased(ui.ctx(), resp.id.with("hover"), resp.hovered());
                        let p = ui.painter();
                        p.rect_filled(rect, 12.0, pal.accent.gamma_multiply(0.14 + 0.08 * hover));
                        p.rect_stroke(rect, 12.0, egui::Stroke::new(1.0, pal.accent), egui::StrokeKind::Inside);
                        let inner = rect.shrink2(egui::vec2(18.0, 0.0));
                        let x = |w: f32, start: bool| if start != rtl { inner.left() } else { inner.right() - w };
                        let y = |h: f32, top: f32| if beside { rect.center().y - h / 2.0 } else { top };
                        let at = egui::pos2(x(text.size().x, true), y(text.size().y, rect.top() + 12.0));
                        let under = y(link.size().y, rect.bottom() - 12.0 - link.size().y);
                        let link_at = egui::pos2(x(link.size().x, !beside), under);
                        p.galley(at, text, pal.text);
                        p.galley(link_at, link, pal.accent);
                        if resp.clicked() {
                            cmd = Some(Command::TakeTour);
                        }
                    }
                    // Where to start.
                    ui.add_space(26.0);
                    ui.label(RichText::new(t!("START")).small().strong().color(pal.text_dim));
                    ui.add_space(8.0);
                    let gap = 12.0;
                    // A phone, or a narrow window: two in a row.
                    let in_row = if width < 600.0 { 2 } else { 4 };
                    let tile_w = (width - (in_row - 1) as f32 * gap) / in_row as f32;
                    // With no room beside the icon, the shortcut is left out.
                    let keys = |c| if tile_w < 190.0 { String::new() } else { self.keymap.shortcut_text(c) };
                    let tiles = [
                        (
                            Icon::FolderOpen,
                            t!("Open Folder"),
                            t!("A project on this device"),
                            keys(Command::OpenFolder),
                            Command::OpenFolder,
                        ),
                        (
                            Icon::SourceControl,
                            t!("Clone"),
                            t!("A repository, from its URL"),
                            keys(Command::GitClone),
                            Command::GitClone,
                        ),
                        (
                            Icon::Play,
                            t!("Sample Project"),
                            t!("Python, C, Java, JS or Rust"),
                            String::new(),
                            Command::NewSampleProject,
                        ),
                        (
                            Icon::Plus,
                            t!("New File"),
                            t!("Write now, save it later"),
                            keys(Command::NewFile),
                            Command::NewFile,
                        ),
                    ];
                    for (i, row) in tiles.chunks(in_row).enumerate() {
                        if i > 0 {
                            ui.add_space(gap);
                        }
                        theme::reading_row(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for (icon, title, line, k, c) in row {
                                if tile(ui, tile_w, *icon, title, line, k) {
                                    cmd = Some(*c);
                                }
                            }
                        });
                    }
                    // Recent projects, as cards.
                    if !self.recent.projects.is_empty() {
                        ui.add_space(26.0);
                        theme::reading_row(ui, |ui| {
                            ui.label(RichText::new(t!("RECENT PROJECTS")).small().strong().color(pal.text_dim));
                            ui.with_layout(theme::from_the_end(), |ui| {
                                if ui.link(RichText::new(t!("Clear...")).small()).clicked() {
                                    recent_click = Some(RecentClick::Clear);
                                }
                                if ui.link(RichText::new(t!("All...")).small()).clicked() {
                                    recent_click = Some(RecentClick::More);
                                }
                            });
                        });
                        ui.add_space(8.0);
                        let in_row = if width < 420.0 {
                            1
                        } else if width < 600.0 {
                            2
                        } else {
                            3
                        };
                        let card_w = (width - (in_row - 1) as f32 * gap) / in_row as f32;
                        let projects: Vec<_> = self.recent.projects.iter().take(6).cloned().collect();
                        for row in projects.chunks(in_row) {
                            theme::reading_row(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for entry in row {
                                    if let Some(click) = project_card(ui, card_w, entry) {
                                        recent_click = Some(click);
                                    }
                                }
                            });
                            ui.add_space(gap);
                        }
                    }
                    // Recent files, in a line each.
                    if !self.recent.files.is_empty() {
                        ui.add_space(14.0);
                        ui.label(RichText::new(t!("RECENT FILES")).small().strong().color(pal.text_dim));
                        ui.add_space(4.0);
                        for entry in self.recent.files.iter().take(5) {
                            theme::reading_row(ui, |ui| {
                                icons::show_file(ui, &entry.name(), 15.0);
                                let link = ui.link(entry.name()).on_hover_text(entry.path.display().to_string());
                                if link.clicked() {
                                    recent_click = Some(RecentClick::Open(entry.path.clone()));
                                }
                                let folder = entry.path.parent().map(|p| p.display().to_string()).unwrap_or_default();
                                ui.add(egui::Label::new(RichText::new(folder).small().color(pal.text_dim)).truncate());
                            });
                        }
                    }
                    // The keys worth knowing.
                    ui.add_space(28.0);
                    ui.separator();
                    ui.add_space(6.0);
                    theme::reading_row_wrapped(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 18.0;
                        for (what, c, fallback) in [
                            (t!("Search anything"), Command::SearchEverywhere, t!("Double Shift")),
                            (t!("Every command"), Command::CommandPalette, ""),
                            (t!("Go to file"), Command::QuickOpen, ""),
                            (t!("Terminal"), Command::ToggleTerminal, ""),
                            (t!("Run this file"), Command::RunCurrentFile, ""),
                        ] {
                            let k = self.keymap.shortcut_text(c);
                            let k = if k.is_empty() { fallback.to_owned() } else { k };
                            let r = ui.add(
                                egui::Label::new(
                                    RichText::new(t!("{what}  {k}", what = what, k = k)).small().color(pal.text_dim),
                                )
                                .sense(Sense::click()),
                            );
                            if r.on_hover_text(t!("Click to do it")).clicked() {
                                cmd = Some(c);
                            }
                        }
                        if ui.link(RichText::new(t!("Take the tour")).small()).clicked() {
                            cmd = Some(Command::TakeTour);
                        }
                    });
                    ui.add_space(30.0);
                });
            });
        });
        if let Some(click) = recent_click {
            self.recent_click(click);
        }
        cmd
    }
}

/// A recent project's card: its badge, name, folder and a Git mark; × removes it.
fn project_card(ui: &mut egui::Ui, width: f32, entry: &coiman_core::project::recent::Entry) -> Option<RecentClick> {
    let pal = theme::colors();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 62.0), Sense::click());
    let hover = theme::eased(ui.ctx(), resp.id.with("hover"), resp.hovered());
    let there = entry.exists();
    let p = ui.painter();
    p.rect_filled(rect, 10.0, pal.widget_bg.lerp_to_gamma(pal.hover_bg, hover));
    p.rect_stroke(
        rect,
        10.0,
        egui::Stroke::new(1.0, pal.border.lerp_to_gamma(pal.accent, hover)),
        egui::StrokeKind::Inside,
    );
    let name = entry.name();
    let (letters, [r, g, b]) = project_badge(&name);
    let badge = egui::Rect::from_min_size(rect.min + egui::vec2(12.0, 13.0), egui::vec2(36.0, 36.0));
    let text_x = badge.right() + 12.0;
    let clip = theme::placed(rect, rect.with_min_x(text_x).with_max_x(rect.right() - 30.0));
    let badge = theme::placed(rect, badge);
    let color = if there { Color32::from_rgb(r, g, b) } else { pal.text_dim };
    p.rect_filled(badge, 8.0, color);
    p.text(badge.center(), Align2::CENTER_CENTER, letters, egui::FontId::proportional(14.0), Color32::WHITE);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let name_color = if there { pal.text } else { pal.text_dim };
    let (at, align) = theme::text_start(clip, 0.0, 14.0);
    p.with_clip_rect(clip).text(at, align, &name, font.clone(), name_color);
    let folder = entry.path.parent().map(|f| f.display().to_string()).unwrap_or_default();
    let note = if there { folder } else { t!("not found · {folder}", folder = folder) };
    let small = egui::FontId::proportional(font.size * 0.8);
    let (at, align) = theme::text_start(clip, 0.0, 35.0);
    p.with_clip_rect(clip).text(at, align, note, small, pal.text_dim);
    if entry.path.join(".git").exists() {
        let mark =
            egui::Rect::from_min_size(egui::pos2(rect.right() - 26.0, rect.top() + 10.0), egui::vec2(14.0, 14.0));
        icons::paint(p, theme::placed(rect, mark), Icon::SourceControl, pal.text_dim);
    }
    // The × shows on hover, in the bottom corner at the row's end.
    let cross =
        egui::Rect::from_min_size(egui::pos2(rect.right() - 28.0, rect.bottom() - 28.0), egui::vec2(20.0, 20.0));
    let cross = theme::placed(rect, cross);
    let on_cross = hover > 0.5 && ui.ctx().pointer_hover_pos().is_some_and(|pos| cross.contains(pos));
    if hover > 0.0 {
        let c = if on_cross { pal.text } else { pal.text_dim.gamma_multiply(hover) };
        p.text(cross.center(), Align2::CENTER_CENTER, "×", egui::FontId::proportional(15.0), c);
    }
    let resp = resp.on_hover_text(entry.path.display().to_string());
    if resp.clicked() {
        return Some(if on_cross {
            RecentClick::Remove(entry.path.clone())
        } else {
            RecentClick::Open(entry.path.clone())
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_for_the_greeting() {
        assert_eq!(first_name(Some("Manuel Pereira")).as_deref(), Some("Manuel"));
        assert_eq!(first_name(Some("manuel.pereira")).as_deref(), Some("Manuel"));
        assert_eq!(first_name(Some("  ")), None);
        let ctx = egui::Context::default();
        assert_eq!(greeted("-", &ctx), None);
        assert_eq!(greeted("Ana", &ctx).as_deref(), Some("Ana"));
    }
}
