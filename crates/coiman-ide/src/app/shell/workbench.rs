//! Workbench UI around the editor: menus, side bar, tabs, find bar, status bar and dialogs.

use crate::commands::Command;
use crate::document::{DiskState, Document};
use crate::ui::editor_view;
use crate::ui::explorer::ExplorerAction;
use crate::ui::icons::{self, Icon};
use crate::ui::terminal::Action as TerminalAction;
use crate::ui::theme;
use coiman_core::editor::find;
use coiman_core::project::project_tree::{self, FileRole};
use egui::{Align, Color32, Key, RichText, Sense, Stroke};

use crate::app::editor::tab_groups_ui::{self, TabAction};
use crate::app::shell::tab_fit::{self, Cut, Measure, TabFit};
use crate::app::views::view_tabs::ViewTab;
use crate::app::{CodeApp, FindCache, PanelTab, PendingClose, SidebarView};

/// Points: a window narrower than this (a phone held upright) has no room for every name.
pub(crate) const NARROW: f32 = 480.0;

fn font_for_target(ui: &egui::Ui) -> egui::FontId {
    egui::FontId::proportional(small_size(ui))
}

impl CodeApp {
    /// Bar above the editor when the file changed or vanished on disk.
    pub(crate) fn disk_conflict_bar(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = self.docs.get(self.active) else { return };
        let message = match doc.disk {
            DiskState::InSync => return,
            DiskState::Changed => t!("This file was changed on disk, and you have unsaved changes."),
            DiskState::Deleted => t!("This file was deleted on disk. Save to recreate it."),
        };
        let deleted = doc.disk == DiskState::Deleted;
        let mut action = None;
        egui::Frame::new().fill(theme::colors().hover_bg).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(message).color(theme::colors().modified));
                if !deleted && ui.button(t!("Reload (discard my changes)")).clicked() {
                    action = Some(true);
                }
                if ui.button(if deleted { t!("Close") } else { t!("Keep mine") }).clicked() {
                    action = Some(false);
                }
            });
        });
        match (action, deleted) {
            (Some(true), _) => {
                let doc = &mut self.docs[self.active];
                if let Err(e) = doc.reload_from_disk() {
                    self.status = Some(t!("Reload failed: {e}", e = e));
                }
            }
            (Some(false), true) => self.close_tab(self.active),
            // Keep mine: saving will overwrite the file on disk.
            (Some(false), false) => self.docs[self.active].keep_mine(),
            (None, _) => {}
        }
    }

    /// The window's title bar: menus, the title, and minimize/maximize/close.
    /// Dragging it moves the window; double-clicking maximizes or restores.
    pub(crate) fn title_bar(&mut self, ui: &mut egui::Ui) -> Option<Command> {
        if theme::islands() {
            return self.top_bar(ui);
        }
        const HEIGHT: f32 = 30.0;
        const RUN_BUTTON: f32 = 40.0;
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let bar = egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(ui.max_rect().width(), HEIGHT));
        // The background first, so the menus and buttons drawn on top get their clicks.
        let drag = ui.interact(bar, egui::Id::unique("title_bar_drag"), Sense::click_and_drag());
        if drag.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        ui.set_min_height(HEIGHT);

        let mut cmd = None;
        let (left_room, right_room) = window_buttons_room();
        // Everything but the window buttons goes in here: worked out from the left, and placed
        // from the right when the interface reads from there.
        let inside = bar.with_min_x(bar.min.x + left_room).with_max_x(bar.max.x - right_room);
        let menus_end = ui
            .scope_builder(egui::UiBuilder::new().max_rect(inside), |ui| {
                ui.with_layout(theme::reading_order(), |ui| {
                    ui.add_space(10.0);
                    let (at, _) = theme::text_start(ui.cursor(), 0.0, HEIGHT / 2.0);
                    let aside = if coiman_core::i18n::right_to_left() { -8.0 } else { 8.0 };
                    let logo = egui::Rect::from_center_size(at + egui::vec2(aside, 0.0), egui::vec2(16.0, 16.0));
                    egui::Image::new(&logo_texture(ui.ctx())).paint_at(ui, logo);
                    ui.add_space(24.0);
                    let (c, last) = self.menu_bar(ui);
                    cmd = c;
                    theme::placed(inside, last).max.x
                })
                .inner
            })
            .inner;

        // The title, centered in the window but never over the menus or buttons.
        let pal = theme::colors();
        let font = egui::FontId::proportional(small_size(ui));
        // The UI font has no "●" (unsaved marker in the OS title); use a bullet.
        let title = self.last_title.replace('●', "•");
        let galley = ui.painter().layout_no_wrap(title, font, pal.text_dim);
        let target = self.run_target_label();
        let target_galley = target.map(|t| ui.painter().layout_no_wrap(t, font_for_target(ui), pal.text_dim));
        let target_width = target_galley.as_ref().map_or(0.0, |g| g.size().x.min(180.0) + 28.0);
        let room = egui::Rangef::new(menus_end + 16.0, inside.max.x - RUN_BUTTON - target_width - 16.0);
        if room.span() > 40.0 {
            let clip = theme::placed(inside, egui::Rect::from_x_y_ranges(room, bar.y_range()));
            let width = galley.size().x.min(clip.width());
            let x = theme::within(bar.center().x - width / 2.0, clip.min.x, clip.max.x - width);
            ui.painter().with_clip_rect(clip).galley(
                egui::pos2(x, bar.center().y - galley.size().y / 2.0),
                galley,
                pal.text_dim,
            );
        }

        // Run Program, just before the window buttons.
        let run_rect =
            egui::Rect::from_min_size(egui::pos2(inside.max.x - RUN_BUTTON, bar.min.y), egui::vec2(RUN_BUTTON, HEIGHT));
        // What Run starts, just before it.
        if let Some(galley) = target_galley {
            let rect = egui::Rect::from_min_size(
                egui::pos2(run_rect.min.x - target_width, bar.min.y),
                egui::vec2(target_width, HEIGHT),
            );
            let rect = theme::placed(inside, rect);
            let choose = ui.interact(rect, egui::Id::unique("run_target"), Sense::click());
            if choose.hovered() {
                ui.painter().rect_filled(rect, 0.0, pal.hover_bg);
            }
            let top = rect.center().y - galley.size().y / 2.0;
            let text = egui::Rect::from_min_size(egui::pos2(rect.min.x + 8.0, top), galley.size());
            let text = theme::placed(rect, text).min;
            let clip = egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x - 18.0, rect.max.y));
            ui.painter().with_clip_rect(theme::placed(rect, clip)).galley(text, galley, pal.text_dim);
            let arrow = egui::pos2(rect.max.x - 13.0, rect.center().y);
            let arrow = theme::placed(rect, egui::Rect::from_center_size(arrow, egui::Vec2::ZERO)).center();
            let (x, y) = (arrow.x, arrow.y);
            ui.painter().add(egui::Shape::convex_polygon(
                vec![egui::pos2(x - 3.0, y - 2.0), egui::pos2(x + 3.0, y - 2.0), egui::pos2(x, y + 2.0)],
                pal.text_dim,
                Stroke::NONE,
            ));
            if choose.on_hover_text(t!("Choose what Run starts")).clicked() {
                cmd = Some(Command::ChooseRunTarget);
            }
        }
        let run_rect = theme::placed(inside, run_rect);
        if self.run_button_visible() {
            let run = ui.interact(run_rect, egui::Id::unique("run_program"), Sense::click());
            if run.hovered() {
                ui.painter().rect_filled(run_rect, 0.0, pal.hover_bg);
            }
            let icon = egui::Rect::from_center_size(run_rect.center(), egui::vec2(16.0, 16.0));
            icons::paint(
                ui.painter(),
                icon,
                Icon::Play,
                crate::ui::signal::signal(Color32::from_rgb(0x89, 0xD1, 0x85)),
            );
            if run.on_hover_text(self.run_button_tip()).clicked() {
                cmd = Some(Command::RunProgram);
            }
        }

        window_buttons(ui, bar, maximized);
        cmd
    }

    /// The island layout's bar, as in JetBrains IDEs: everything's menu behind one button,
    /// the project and branch on the left, what runs and the tools on the right.
    fn top_bar(&mut self, ui: &mut egui::Ui) -> Option<Command> {
        const HEIGHT: f32 = 40.0;
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let bar = egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(ui.max_rect().width(), HEIGHT));
        let drag = ui.interact(bar, egui::Id::unique("title_bar_drag"), Sense::click_and_drag());
        if drag.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        ui.set_min_height(HEIGHT);
        let pal = theme::colors();
        let root = self.explorer.root.clone();
        let name = root
            .as_ref()
            .map(|r| r.file_name().map_or_else(|| r.display().to_string(), |n| n.to_string_lossy().into_owned()));
        let badge = name.as_deref().map(project_tree::project_badge);

        // The project's color fading out behind the start of the bar.
        let dockbar = theme::dock();
        if let Some((_, [r, g, b])) = badge.clone().filter(|_| !dockbar) {
            let glow = Color32::from_rgba_unmultiplied(r, g, b, 50);
            let lit = theme::placed(bar, bar.with_max_x((bar.min.x + 460.0).min(bar.max.x)));
            let (start, end) =
                if coiman_core::i18n::right_to_left() { (lit.right(), lit.left()) } else { (lit.left(), lit.right()) };
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(egui::pos2(start, bar.min.y), glow);
            mesh.colored_vertex(egui::pos2(end, bar.min.y), Color32::TRANSPARENT);
            mesh.colored_vertex(egui::pos2(end, bar.max.y), Color32::TRANSPARENT);
            mesh.colored_vertex(egui::pos2(start, bar.max.y), glow);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            ui.painter().add(mesh);
        }

        let mut cmd = None;
        let mut open_folder = None;
        let mut remove_folder = None;
        let (left_room, right_room) = window_buttons_room();
        let inside = bar.with_min_x(bar.min.x + left_room).with_max_x(bar.max.x - right_room);
        ui.scope_builder(egui::UiBuilder::new().max_rect(inside), |ui| {
            ui.with_layout(theme::reading_order(), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.add_space(8.0);
                let menu = if dockbar {
                    crate::app::dock::logo_button(ui)
                } else {
                    tool_button(ui, Icon::Menu, pal.text, t!("Main Menu"))
                };
                egui::Popup::menu(&menu).layout(crate::ui::theme::menu_order()).show(|ui| cmd = self.menus(ui).0);

                let lead = if dockbar { 16.0 } else { 30.0 };
                // On a phone the names give way to the buttons at the other end.
                let narrow = inside.width() < NARROW;
                let room = if narrow { (inside.width() - 250.0).max(40.0) } else { 220.0 };
                let project = text_chip(ui, name.as_deref().unwrap_or(t!("No Folder")), lead, room, |painter, rect| {
                    let (letters, [r, g, b]) = badge.clone().unwrap_or(("?".to_owned(), [0x80, 0x80, 0x80]));
                    if dockbar {
                        painter.circle_filled(rect.center(), 4.0, Color32::from_rgb(r, g, b));
                        return;
                    }
                    painter.rect_filled(rect, 5.0, Color32::from_rgb(r, g, b));
                    let font = egui::FontId::proportional(11.0);
                    painter.text(rect.center(), egui::Align2::CENTER_CENTER, letters, font, Color32::WHITE);
                });
                let project =
                    project.on_hover_text(root.as_ref().map_or_else(String::new, |r| r.display().to_string()));
                // Open while entries are removed; a click outside, or opening one, closes it.
                egui::Popup::menu(&project)
                    .layout(crate::ui::theme::menu_order())
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| {
                        if ui.button(t!("Open Folder...")).clicked() {
                            cmd = Some(Command::OpenFolder);
                            ui.close();
                        }
                        // Recent projects as the bar shows the open one: its badge, its name, a
                        // Git mark for a repository, and an × that takes it off the list. One that
                        // is gone shows struck through, still removable.
                        let others: Vec<_> = self
                            .recent
                            .projects
                            .iter()
                            .filter(|e| Some(&e.path) != root.as_ref())
                            .take(8)
                            .map(|e| (e.path.clone(), e.name(), e.exists(), e.path.join(".git").exists()))
                            .collect();
                        if !others.is_empty() {
                            ui.separator();
                        }
                        // Rows as wide as the longest name needs, not the menu's width.
                        let font = egui::TextStyle::Button.resolve(ui.style());
                        let row_h = ui.spacing().interact_size.y;
                        let badge_w = row_h * 0.8;
                        let longest = others
                            .iter()
                            .map(|(_, name, ..)| {
                                ui.fonts_mut(|f| f.layout_no_wrap(name.clone(), font.clone(), pal.text).size().x)
                            })
                            .fold(0.0_f32, f32::max);
                        let any_git = others.iter().any(|(.., git)| *git);
                        let git_w = if any_git { row_h * 0.75 + 6.0 } else { 0.0 };
                        let cross_w = row_h;
                        let width = 4.0 + badge_w + 8.0 + longest + 10.0 + git_w + cross_w;
                        for (folder, name, there, git) in others {
                            let (rect, row) = ui.allocate_exact_size(egui::vec2(width, row_h), Sense::click());
                            let cross = egui::Rect::from_min_size(
                                egui::pos2(rect.right() - cross_w, rect.top()),
                                egui::vec2(cross_w, row_h),
                            );
                            let cross = theme::placed(rect, cross);
                            let on_cross = row.hover_pos().is_some_and(|p| cross.contains(p));
                            let painter = ui.painter();
                            if row.hovered() {
                                painter.rect_filled(rect, 4.0, pal.hover_bg);
                            }
                            // The badge, in the project's color.
                            let (letters, [r, g, b]) = project_tree::project_badge(&name);
                            let badge = egui::Rect::from_min_size(
                                egui::pos2(rect.left() + 4.0, rect.center().y - badge_w / 2.0),
                                egui::vec2(badge_w, badge_w),
                            );
                            let badge = theme::placed(rect, badge);
                            let fill =
                                if there { Color32::from_rgb(r, g, b) } else { pal.text_dim.gamma_multiply(0.5) };
                            painter.rect_filled(badge, 4.0, fill);
                            let small = egui::FontId::proportional(badge_w * 0.5);
                            painter.text(badge.center(), egui::Align2::CENTER_CENTER, letters, small, Color32::WHITE);
                            // The name.
                            let color = if there { pal.text } else { pal.text_dim };
                            let (at, align) = theme::row_start(rect, 4.0 + badge_w + 8.0);
                            let shown = painter.text(at, align, &name, font.clone(), color);
                            if !there {
                                let y = shown.center().y;
                                painter.line_segment(
                                    [egui::pos2(shown.left(), y), egui::pos2(shown.right(), y)],
                                    (1.0, color),
                                );
                            }
                            // Git, when the project is a repository.
                            if git {
                                let size = row_h * 0.75;
                                let mark = egui::Rect::from_min_size(
                                    egui::pos2(
                                        rect.left() + 4.0 + badge_w + 8.0 + longest + 10.0,
                                        rect.center().y - size / 2.0,
                                    ),
                                    egui::vec2(size, size),
                                );
                                icons::paint(painter, theme::placed(rect, mark), Icon::SourceControl, pal.text_dim);
                            }
                            // The ×, brighter under the pointer.
                            if on_cross {
                                painter.rect_filled(cross.shrink(2.0), 3.0, pal.widget_bg);
                            }
                            let cross_color = if on_cross { pal.text } else { pal.text_dim };
                            painter.text(cross.center(), egui::Align2::CENTER_CENTER, "×", font.clone(), cross_color);
                            let tip = match (there, on_cross) {
                                (_, true) => t!("Remove from Recent").to_owned(),
                                (true, false) => folder.display().to_string(),
                                (false, false) => t!("{folder} (not found)", folder = folder.display()),
                            };
                            let row = row.on_hover_text(tip);
                            if row.clicked() && on_cross {
                                remove_folder = Some(folder.clone());
                            } else if row.clicked() {
                                open_folder = Some(folder.clone());
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui
                            .button(t!("Manage Recent..."))
                            .on_hover_text(t!("Open Recent: remove or clear entries"))
                            .clicked()
                        {
                            cmd = Some(Command::OpenRecent);
                            ui.close();
                        }
                    });

                if let Some(branch) = self.git_branch_label().filter(|_| !narrow) {
                    // The branch mark as tall as the text beside it.
                    let chip = text_chip(ui, &branch, 26.0, 220.0, |painter, rect| {
                        icons::paint(painter, rect.shrink(1.0), Icon::SourceControl, pal.text_dim);
                    });
                    if chip.on_hover_text(t!("Switch branch")).clicked() {
                        cmd = Some(Command::GitCheckout);
                    }
                }

                ui.with_layout(theme::from_the_end(), |ui| {
                    ui.add_space(6.0);
                    let gear = tool_button(ui, Icon::Gear, pal.text, t!("Settings"));
                    self.tour_spot("settings", gear.rect);
                    if gear.clicked() {
                        cmd = Some(Command::OpenUserSettings);
                    }
                    let boxed = self.settings.workbench.search_in_top_bar;
                    if !boxed
                        && tool_button(ui, Icon::Search, pal.text, t!("Search Everywhere (Double Shift)")).clicked()
                    {
                        cmd = Some(Command::SearchEverywhere);
                    }
                    ui.add_space(8.0);
                    let green = crate::ui::signal::signal(Color32::from_rgb(0x57, 0xC0, 0x6A));
                    // With no project and no file there is nothing to run: no Run controls.
                    let runnable = name.is_some() || !self.docs.is_empty();
                    if dockbar && runnable {
                        cmd = cmd.or(self.run_pill(ui, narrow));
                    }
                    let runnable = runnable && !dockbar;
                    // Run stays put whether or not this file can be debugged.
                    if runnable && !self.can_debug() {
                        ui.add_space(36.0);
                    } else if runnable && tool_button(ui, Icon::Bug, green, t!("Debug (F5)")).clicked() {
                        cmd = Some(Command::StartDebugging);
                    }
                    let mut run_spot = None;
                    if runnable && self.run_button_visible() {
                        let run = tool_button(ui, Icon::Play, green, &self.run_button_tip());
                        run_spot = Some(run.rect);
                        if run.clicked() {
                            cmd = Some(Command::RunProgram);
                        }
                    }
                    if runnable {
                        let target = self.run_target_label().unwrap_or_else(|| t!("Current File").to_owned());
                        let chip = text_chip(ui, &target, 0.0, 220.0, |_, _| {});
                        // What runs, and the arrow when a file can run.
                        self.tour_spot("run", run_spot.map_or(chip.rect, |r| r.union(chip.rect)));
                        if chip.on_hover_text(t!("Choose what Run starts")).clicked() {
                            cmd = Some(Command::ChooseRunTarget);
                        }
                    }
                    // The search box, in what's left between the project and Run: centered on
                    // the window when there's room, else in the gap; a magnifier when narrow.
                    if boxed {
                        let free = ui.available_rect_before_wrap();
                        let width = (if dockbar { 300.0_f32 } else { 380.0 }).min(free.width() - 32.0);
                        let radius = if dockbar { 14.0 } else { 7.0 };
                        if width >= 170.0 {
                            let half = width / 2.0 + 16.0;
                            let x = theme::within(bar.center().x, free.left() + half, free.right() - half);
                            let rect =
                                egui::Rect::from_center_size(egui::pos2(x, bar.center().y), egui::vec2(width, 28.0));
                            let resp = ui.interact(rect, egui::Id::unique("top_bar_search"), Sense::click());
                            self.tour_spot("search", rect);
                            let hovered = theme::eased(ui.ctx(), resp.id.with("hover"), resp.hovered());
                            let fill = pal.widget_bg.lerp_to_gamma(pal.hover_bg, hovered);
                            let p = ui.painter();
                            p.rect_filled(rect, radius, fill);
                            p.rect_stroke(rect, radius, egui::Stroke::new(1.0, pal.border), egui::StrokeKind::Inside);
                            let icon = egui::Rect::from_center_size(
                                rect.left_center() + egui::vec2(16.0, 0.0),
                                egui::vec2(15.0, 15.0),
                            );
                            icons::paint(p, icon, Icon::Search, pal.text_dim);
                            let font = egui::TextStyle::Body.resolve(ui.style());
                            let keys = self.keymap.shortcut_text(Command::SearchEverywhere);
                            let keys = if keys.is_empty() { t!("Double Shift").to_owned() } else { keys };
                            let text_rect = rect.with_min_x(rect.left() + 30.0).with_max_x(rect.right() - 8.0);
                            // The long hint and the keys when both fit (a wide font, as the
                            // Terminal style's, may not), else the short hint, then no keys.
                            let small = egui::FontId::proportional(font.size * 0.85);
                            let measure = |text: &str, font: &egui::FontId| {
                                p.layout_no_wrap(text.to_owned(), font.clone(), pal.text_dim).size().x
                            };
                            let keys_width = measure(&keys, &small) + 12.0;
                            let room = text_rect.width() - 2.0;
                            let long = t!("Search files, symbols, commands");
                            let (hint, show_keys) = if measure(long, &font) + keys_width <= room {
                                (long, true)
                            } else if measure(t!("Search"), &font) + keys_width <= room {
                                (t!("Search"), true)
                            } else {
                                (t!("Search"), false)
                            };
                            p.with_clip_rect(text_rect).text(
                                egui::pos2(text_rect.left(), rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                hint,
                                font.clone(),
                                pal.text_dim,
                            );
                            if show_keys {
                                p.text(
                                    rect.right_center() - egui::vec2(10.0, 0.0),
                                    egui::Align2::RIGHT_CENTER,
                                    keys,
                                    small,
                                    pal.text_dim,
                                );
                            }
                            if resp
                                .on_hover_text(t!("Search Everywhere: files, symbols, commands, settings, text"))
                                .clicked()
                            {
                                cmd = Some(Command::SearchEverywhere);
                            }
                        } else if tool_button(ui, Icon::Search, pal.text, t!("Search Everywhere (Double Shift)"))
                            .clicked()
                        {
                            cmd = Some(Command::SearchEverywhere);
                        }
                    }
                });
            });
        });
        if let Some(folder) = open_folder {
            // Through Open Recent's path, which says when a folder is gone.
            self.open_recent(&folder.display().to_string());
        }
        if let Some(folder) = remove_folder {
            self.remove_recent(&folder);
        }
        window_buttons(ui, bar.with_max_y(bar.min.y + HEIGHT), maximized);
        cmd
    }

    /// Resizes the borderless window from its edges and corners.
    pub(crate) fn window_resize_edges(&mut self, ctx: &egui::Context) {
        use egui::viewport::ResizeDirection as Dir;
        const EDGE: f32 = 5.0;
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if maximized || fullscreen {
            return;
        }
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let r = ctx.content_rect();
        let (left, right) = (pos.x - r.min.x < EDGE, r.max.x - pos.x < EDGE);
        let (top, bottom) = (pos.y - r.min.y < EDGE, r.max.y - pos.y < EDGE);
        let dir = match (left, right, top, bottom) {
            (true, _, true, _) => Dir::NorthWest,
            (_, true, true, _) => Dir::NorthEast,
            (true, _, _, true) => Dir::SouthWest,
            (_, true, _, true) => Dir::SouthEast,
            (true, ..) => Dir::West,
            (_, true, ..) => Dir::East,
            (_, _, true, _) => Dir::North,
            (.., true) => Dir::South,
            _ => return,
        };
        let icon = match dir {
            Dir::North | Dir::South => egui::CursorIcon::ResizeVertical,
            Dir::East | Dir::West => egui::CursorIcon::ResizeHorizontal,
            Dir::NorthWest | Dir::SouthEast => egui::CursorIcon::ResizeNwSe,
            Dir::NorthEast | Dir::SouthWest => egui::CursorIcon::ResizeNeSw,
        };
        ctx.set_cursor_icon(icon);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
        }
    }

    /// The menus in a row; also returns the last one's place.
    pub(crate) fn menu_bar(&mut self, ui: &mut egui::Ui) -> (Option<Command>, egui::Rect) {
        if coiman_core::i18n::right_to_left() {
            // egui's own bar always runs from the left.
            egui::containers::menu::menu_style(ui.style_mut());
            return self.menus(ui);
        }
        let mut out = (None, egui::Rect::ZERO);
        egui::MenuBar::new().ui(ui, |ui| out = self.menus(ui));
        out
    }

    /// Each menu, in whatever `ui` lays them out.
    fn menus(&mut self, ui: &mut egui::Ui) -> (Option<Command>, egui::Rect) {
        let mut cmd = None;
        let mut recent_click = None;
        let end;
        let keymap = &self.keymap;
        let cargo_project = self.cargo_project;
        let markdown = self.active_is_markdown();
        let agents = self.agents_available();
        {
            let mut item = |ui: &mut egui::Ui, label: &str, c: Command| {
                let keys = keymap.shortcut_text(c);
                let button = if coiman_core::i18n::right_to_left() {
                    // Its name at the right, its keys at the left.
                    egui::Button::new((RichText::new(keys).weak(), egui::Atom::grow(), label))
                } else {
                    egui::Button::new(label).shortcut_text(keys)
                };
                if ui.add(button).clicked() {
                    cmd = Some(c);
                    // A finger is gone from the screen by now, so the menu itself doesn't see the click.
                    ui.close();
                }
            };
            theme::menu_button(ui, t!("File"), |ui| {
                item(ui, t!("New Text File"), Command::NewFile);
                ui.separator();
                item(ui, t!("Open File..."), Command::OpenFile);
                item(ui, t!("Open Folder..."), Command::OpenFolder);
                theme::menu_button(ui, t!("Open Recent"), |ui| {
                    if let Some(click) = self.recent_menu(ui) {
                        recent_click = Some(click);
                    }
                });
                ui.separator();
                item(ui, t!("Save"), Command::Save);
                item(ui, t!("Save As..."), Command::SaveAs);
                item(ui, t!("Save All"), Command::SaveAll);
                ui.separator();
                theme::menu_button(ui, t!("Preferences"), |ui| {
                    item(ui, t!("Settings"), Command::OpenUserSettings);
                    item(ui, t!("Workspace Settings"), Command::OpenWorkspaceSettings);
                    item(ui, t!("My Settings for This Folder"), Command::OpenOwnFolderSettings);
                    item(ui, t!("Keyboard Shortcuts"), Command::OpenKeybindings);
                    item(ui, t!("Snippets"), Command::ManageSnippets);
                    item(ui, t!("Color Theme"), Command::SelectTheme);
                });
                ui.separator();
                item(ui, t!("Close Editor"), Command::CloseTab);
                item(ui, t!("Reopen Closed Editor"), Command::ReopenClosedEditor);
                item(ui, t!("Exit"), Command::Quit);
            });
            theme::menu_button(ui, t!("Edit"), |ui| {
                item(ui, t!("Undo tree"), Command::ShowUndoTree);
                ui.separator();
                item(ui, t!("Find"), Command::Find);
                item(ui, t!("Find in Files"), Command::ShowSearch);
                ui.separator();
                item(ui, t!("Toggle Line Comment"), Command::ToggleLineComment);
                item(ui, t!("Insert Snippet..."), Command::InsertSnippet);
                item(ui, t!("Insert Emoji or Flag"), Command::InsertEmoji);
                ui.separator();
                item(ui, t!("Rename Symbol"), Command::RenameSymbol);
                item(ui, t!("Quick Fix..."), Command::QuickFix);
                item(ui, t!("Format Document"), Command::FormatDocument);
            });
            theme::menu_button(ui, t!("Selection"), |ui| {
                item(ui, t!("Copy Line Up"), Command::CopyLinesUp);
                item(ui, t!("Copy Line Down"), Command::CopyLinesDown);
                item(ui, t!("Move Line Up"), Command::MoveLinesUp);
                item(ui, t!("Move Line Down"), Command::MoveLinesDown);
                item(ui, t!("Duplicate Selection"), Command::DuplicateSelection);
                ui.separator();
                item(ui, t!("Add Next Occurrence"), Command::SelectNextOccurrence);
                item(ui, t!("Select All Occurrences"), Command::SelectAllOccurrences);
                ui.separator();
                item(ui, t!("Sort Lines Ascending"), Command::SortLinesAscending);
                item(ui, t!("Sort Lines Descending"), Command::SortLinesDescending);
                item(ui, t!("Join Lines"), Command::JoinLines);
                ui.separator();
                item(ui, t!("Expand Selection"), Command::ExpandSelection);
                item(ui, t!("Shrink Selection"), Command::ShrinkSelection);
                item(ui, t!("Select Function"), Command::SelectFunction);
                item(ui, t!("Select Function Body"), Command::SelectFunctionBody);
                item(ui, t!("Select Type"), Command::SelectType);
                item(ui, t!("Select Argument"), Command::SelectArgument);
                item(ui, t!("Select Comment"), Command::SelectComment);
            });
            theme::menu_button(ui, t!("View"), |ui| {
                item(ui, t!("Command Palette..."), Command::CommandPalette);
                ui.separator();
                item(ui, t!("Explorer"), Command::ShowExplorer);
                item(ui, t!("Search"), Command::ShowSearch);
                if agents {
                    item(ui, t!("Agents"), Command::ShowAgents);
                }
                item(ui, t!("Problems"), Command::ShowProblems);
                item(ui, t!("Terminal"), Command::ToggleTerminal);
                item(ui, t!("Toggle Side Bar"), Command::ToggleSidebar);
                item(ui, t!("Zen Mode"), Command::ToggleZenMode);
                ui.separator();
                item(ui, t!("Split Editor"), Command::SplitEditor);
                item(ui, t!("Single Editor"), Command::CloseSplit);
                item(ui, t!("Flip Split Layout"), Command::ToggleSplitLayout);
                item(ui, t!("Word Wrap"), Command::ToggleWordWrap);
                if markdown {
                    item(ui, t!("Markdown Preview"), Command::MarkdownPreview);
                }
                ui.separator();
                item(ui, t!("Fold"), Command::Fold);
                item(ui, t!("Unfold"), Command::Unfold);
                item(ui, t!("Fold All"), Command::FoldAll);
                item(ui, t!("Unfold All"), Command::UnfoldAll);
                ui.separator();
                item(ui, t!("Zoom In"), Command::ZoomIn);
                item(ui, t!("Zoom Out"), Command::ZoomOut);
                item(ui, t!("Reset Zoom"), Command::ResetZoom);
                item(ui, t!("Zoom Code In"), Command::CodeZoomIn);
                item(ui, t!("Zoom Code Out"), Command::CodeZoomOut);
                item(ui, t!("Reset Code Zoom"), Command::ResetCodeZoom);
            });
            theme::menu_button(ui, t!("Go"), |ui| {
                item(ui, t!("Search Everywhere"), Command::SearchEverywhere);
                item(ui, t!("Go to File..."), Command::QuickOpen);
                item(ui, t!("Go to Bracket"), Command::JumpToBracket);
                item(ui, t!("Go to Line..."), Command::GoToLine);
                item(ui, t!("Go to Symbol in Editor..."), Command::GoToSymbol);
                item(ui, t!("Next Function"), Command::NextFunction);
                item(ui, t!("Previous Function"), Command::PreviousFunction);
                ui.separator();
                item(ui, t!("Go to Definition"), Command::GoToDefinition);
                item(ui, t!("Go to Implementations"), Command::GoToImplementation);
                item(ui, t!("Go to Type Definition"), Command::GoToTypeDefinition);
                item(ui, t!("Go to Symbol in Workspace..."), Command::GoToWorkspaceSymbol);
                item(ui, t!("Go to References"), Command::FindReferences);
                item(ui, t!("Show Incoming Calls"), Command::ShowIncomingCalls);
                item(ui, t!("Show Outgoing Calls"), Command::ShowOutgoingCalls);
                item(ui, t!("Show Supertypes"), Command::ShowSupertypes);
                item(ui, t!("Show Subtypes"), Command::ShowSubtypes);
                ui.separator();
                item(ui, t!("Toggle Bookmark"), Command::ToggleBookmark);
                item(ui, t!("Next Bookmark"), Command::NextBookmark);
                item(ui, t!("Previous Bookmark"), Command::PreviousBookmark);
                item(ui, t!("All Bookmarks..."), Command::ListBookmarks);
                ui.separator();
                item(ui, t!("Next Problem"), Command::NextProblem);
                item(ui, t!("Previous Problem"), Command::PreviousProblem);
            });
            theme::menu_button(ui, t!("Terminal"), |ui| {
                item(ui, t!("New Terminal"), Command::NewTerminal);
                item(ui, t!("Toggle Terminal"), Command::ToggleTerminal);
                ui.separator();
                item(ui, t!("Find in Terminal"), Command::TerminalFind);
                item(ui, t!("Clear Terminal"), Command::ClearTerminal);
                item(ui, t!("Kill Terminal"), Command::KillTerminal);
                item(ui, t!("Move Terminal into New Window"), Command::DetachTerminal);
            });
            let run = theme::menu_button(ui, t!("Run"), |ui| {
                if cargo_project {
                    item(ui, t!("Start Debugging"), Command::StartDebugging);
                    item(ui, t!("Stop Debugging"), Command::StopDebugging);
                    item(ui, t!("Restart Debugging"), Command::RestartDebugging);
                    item(ui, t!("Step Over"), Command::StepOver);
                    item(ui, t!("Step Into"), Command::StepInto);
                    item(ui, t!("Step Out"), Command::StepOut);
                    ui.separator();
                    item(ui, t!("Toggle Breakpoint"), Command::ToggleBreakpoint);
                    item(ui, t!("Conditional Breakpoint..."), Command::ConditionalBreakpoint);
                    item(ui, t!("Logpoint..."), Command::AddLogpoint);
                    ui.separator();
                    item(ui, t!("dbg! Output"), Command::ShowDbgOutput);
                    item(ui, t!("Remove dbg! from This File"), Command::RemoveDbgFromFile);
                    item(ui, t!("Remove dbg! from Workspace..."), Command::RemoveDbgFromWorkspace);
                    ui.separator();
                }
                item(ui, t!("Attach to Process..."), Command::AttachToProcess);
                item(ui, t!("Export Breakpoints..."), Command::ExportBreakpoints);
                item(ui, t!("Import Breakpoints..."), Command::ImportBreakpoints);
                ui.separator();
                item(ui, t!("Run Program"), Command::RunProgram);
                item(ui, t!("Run Current File"), Command::RunCurrentFile);
                item(ui, t!("Run Without Debugging"), Command::RunWithoutDebugging);
                item(ui, t!("Choose What Run Starts..."), Command::ChooseRunTarget);
                item(ui, t!("Send Line, Selection or Cell to REPL"), Command::SendToRepl);
                item(ui, t!("Constant Preview"), Command::ConstantPreview);
                item(ui, t!("Open Live Preview"), Command::OpenLivePreview);
                if cfg!(windows) {
                    item(ui, t!("Open Page in the Editor"), Command::OpenPagePreview);
                }
                if self.preview_running() {
                    item(ui, t!("Stop Live Preview"), Command::StopLivePreview);
                }
                item(ui, t!("Select and Run Configuration..."), Command::SelectRunConfig);
                item(ui, t!("Open Configurations"), Command::OpenRunConfigs);
                if cargo_project {
                    ui.separator();
                    item(ui, t!("Run Test at Cursor"), Command::TestAtCursor);
                    item(ui, t!("Run Tests in Current File"), Command::TestCurrentFile);
                    item(ui, t!("Run All Tests"), Command::TestAll);
                    item(ui, t!("Cancel Test Run"), Command::CancelTests);
                    ui.separator();
                    item(ui, t!("Cargo Check"), Command::CargoCheck);
                    item(ui, t!("Cargo Clippy"), Command::CargoClippy);
                }
            });
            end = run.rect;
        }
        if let Some(click) = recent_click {
            self.recent_click(click);
        }
        (cmd, end)
    }

    pub(crate) fn activity_bar(&mut self, ui: &mut egui::Ui) -> Option<Command> {
        let mut cmd = None;
        ui.add_space(6.0);
        let mut icon = |ui: &mut egui::Ui, glyph: Icon, tip: &str, active: bool, c: Command| {
            let color = if active { theme::colors().tab_active_fg } else { theme::colors().text_dim };
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(48.0, 44.0), Sense::click());
            if active && theme::islands() {
                ui.painter().rect_filled(rect.shrink2(egui::vec2(6.0, 2.0)), 8.0, theme::colors().selection);
            } else if active {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())),
                    0.0,
                    theme::colors().accent,
                );
            }
            let color = if resp.hovered() { theme::colors().tab_active_fg } else { color };
            icons::paint(
                ui.painter(),
                egui::Rect::from_center_size(rect.center(), egui::vec2(24.0, 24.0)),
                glyph,
                color,
            );
            // The open tool's icon hides the side bar, as in VS Code; it keeps the tool for
            // the next time it shows.
            if resp.on_hover_text(tip).clicked() {
                // The terminal is a panel, not a side tool: its active state is the panel,
                // so clicking it must not toggle the side bar.
                cmd = Some(if active && !matches!(c, Command::ToggleTerminal | Command::ShowAgents) {
                    Command::ToggleSidebar
                } else {
                    c
                });
            }
        };
        let side = self.sidebar_visible.then_some(self.sidebar_view);
        icon(
            ui,
            Icon::Files,
            t!("Explorer (Ctrl+Shift+E)"),
            side == Some(SidebarView::Explorer),
            Command::ShowExplorer,
        );
        icon(ui, Icon::Search, t!("Search (Ctrl+Shift+F)"), side == Some(SidebarView::Search), Command::ShowSearch);
        let git = side == Some(SidebarView::Git);
        icon(ui, Icon::SourceControl, t!("Source Control (Ctrl+Shift+G)"), git, Command::ShowSourceControl);
        if self.testing_available() {
            let testing = side == Some(SidebarView::Testing);
            icon(ui, Icon::Beaker, t!("Testing"), testing, Command::ShowTesting);
        }
        if self.can_debug() {
            let debugging = side == Some(SidebarView::Debug);
            icon(ui, Icon::Bug, t!("Run and Debug (Ctrl+Shift+D)"), debugging, Command::ShowDebug);
        }
        if self.agents_available() {
            let agents = self.agents.is_open();
            icon(ui, Icon::Agent, t!("Agents"), agents, Command::ShowAgents);
        }
        let terminal = self.panel_visible && self.panel_tab == PanelTab::Terminal;
        icon(ui, Icon::Terminal, t!("Terminal (Ctrl+`)"), terminal, Command::ToggleTerminal);
        cmd
    }

    /// The bottom panel: Problems, References and Terminal tabs.
    pub(crate) fn panel(&mut self, ui: &mut egui::Ui) {
        // The buttons first, at the right; the tabs scroll sideways in what's left, so neither
        // runs over the other however narrow the panel gets.
        let text = ui.text_style_height(&egui::TextStyle::Body);
        let full = ui.available_rect_before_wrap();
        // The terminal's top bar lines up with the terminal text, not the frame's edge.
        let header_pad = if self.panel_tab == PanelTab::Terminal { crate::ui::terminal::HEADER_SIDE_PAD } else { 0.0 };
        let row = egui::Rect::from_min_size(
            full.min + egui::vec2(header_pad, 0.0),
            egui::vec2((full.width() - 2.0 * header_pad).max(80.0), (text + 10.0).max(26.0)),
        );
        // With little width the terminal's own buttons get a row under the tabs.
        let two_rows = self.panel_tab == PanelTab::Terminal && row.width() < NARROW;
        let mut right = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(theme::from_the_end()));
        let (mut action, used) = self.panel_buttons(&mut right, !two_rows);
        // A tab chosen elsewhere (the dock, a command) is brought into sight, once.
        let shown_tab = egui::Id::unique("panel_tab_shown");
        let newly = ui.data_mut(|d| d.get_temp::<PanelTab>(shown_tab) != Some(self.panel_tab));
        let header = |ui: &mut egui::Ui| {
            let mut tabs = vec![
                (PanelTab::Problems, self.problems_tab_label()),
                (PanelTab::References, t!("References").to_owned()),
                (PanelTab::Output, t!("Output").to_owned()),
                (PanelTab::DebugConsole, t!("Debug console").to_owned()),
                (PanelTab::Prints, self.prints_tab_label()),
                (PanelTab::Terminal, t!("Terminal").to_owned()),
            ];
            let can_debug = self.can_debug();
            tabs.retain(|t| match t.0 {
                PanelTab::DebugConsole => can_debug,
                PanelTab::Prints => self.cargo_project,
                _ => true,
            });
            let analysis = self.settings.pack_on(coiman_core::packs::ANALYSIS);
            if self.preview_running() {
                tabs.push((PanelTab::PageConsole, t!("Page").to_owned()));
            }
            if self.at_cursor_tab_shown() {
                tabs.push((PanelTab::AtCursor, t!("At cursor").to_owned()));
            }
            if analysis && self.tree_search_tab_shown() {
                tabs.push((PanelTab::TreeSearch, t!("Tree search").to_owned()));
            }
            if self.live_tab_shown() {
                tabs.push((PanelTab::Live, t!("Live").to_owned()));
            }
            if self.constant_tab_shown() {
                tabs.push((PanelTab::Constant, t!("Preview").to_owned()));
            }
            if self.undo_tree_used {
                tabs.push((PanelTab::UndoTree, t!("Undo tree").to_owned()));
            }
            if analysis && self.has_coverage() {
                tabs.push((PanelTab::Coverage, t!("Coverage").to_owned()));
            }
            if analysis && self.traces.used {
                tabs.push((PanelTab::StackTrace, t!("Stack trace").to_owned()));
            }
            if analysis && self.profiler.used {
                tabs.push((PanelTab::Profile, t!("Profile").to_owned()));
            }
            for (i, p) in self.plugins.panels.iter().enumerate() {
                tabs.push((PanelTab::Plugin(i), p.title.clone()));
            }
            let pills = theme::dock();
            for (tab, label) in tabs {
                let active = self.panel_tab == tab;
                let color = if active { theme::colors().tab_active_fg } else { theme::colors().text_dim };
                let resp = if pills {
                    // In a pill that's lit when chosen, as written: sentence case, and a plugin's
                    // title as it wrote it ("HTTP Client").
                    let fill = if active { theme::colors().accent.gamma_multiply(0.18) } else { Color32::TRANSPARENT };
                    egui::Frame::new()
                        .fill(fill)
                        .corner_radius(10.0)
                        .inner_margin(egui::Margin::symmetric(9, 3))
                        .show(ui, |ui| ui.add(egui::Label::new(RichText::new(label).color(color)).selectable(false)))
                        .response
                        .interact(Sense::click())
                } else {
                    // The flat style's tabs are in capitals, in any language.
                    let label = coiman_core::i18n::capitals(&label);
                    ui.add(egui::Label::new(RichText::new(label).small().color(color)).sense(Sense::click()))
                };
                if active && newly {
                    resp.scroll_to_me(None);
                    ui.data_mut(|d| d.insert_temp(shown_tab, tab));
                }
                if active && !pills {
                    let r = resp.rect;
                    ui.painter().hline(r.x_range(), r.bottom() + 2.0, Stroke::new(1.0, theme::colors().accent));
                }
                if resp.clicked() {
                    self.panel_tab = tab;
                    self.terminal.focus_requested = tab == PanelTab::Terminal;
                }
                ui.add_space(if pills { 0.0 } else { 8.0 });
            }
        };
        let tabs_rect = theme::placed(row, row.with_max_x((row.right() - used - 12.0).max(row.left() + 60.0)));
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(tabs_rect).layout(theme::reading_order()));
        egui::ScrollArea::horizontal()
            .id_salt("panel_tabs")
            .max_width(tabs_rect.width())
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut left, |ui| theme::reading_row(ui, header));
        ui.allocate_rect(row, Sense::hover());
        ui.add_space(4.0);
        if two_rows {
            let under = row.translate(egui::vec2(0.0, row.height() + 4.0));
            let mut under_ui = ui.new_child(egui::UiBuilder::new().max_rect(under).layout(theme::from_the_end()));
            egui::ScrollArea::horizontal()
                .id_salt("terminal_buttons")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(&mut under_ui, |ui| action = action.take().or(self.terminal.header(ui)));
            ui.allocate_rect(under, Sense::hover());
            ui.add_space(4.0);
        }
        // The terminal is a grid of its own, the same in any language.
        if self.panel_tab == PanelTab::Terminal && !self.terminal.detached {
            let font_size = self.terminal_font();
            self.terminal.highlight = self.settings.terminal.highlight_commands;
            self.terminal.ask_paste = self.settings.terminal.ask_before_paste;
            self.terminal.body(ui, font_size);
            self.open_terminal_link();
        } else {
            theme::reading_page(ui, |ui| match self.panel_tab {
                PanelTab::Problems => self.problems_panel(ui),
                PanelTab::References => self.references_panel(ui),
                PanelTab::Output => self.output_panel(ui),
                PanelTab::DebugConsole => self.debug_console(ui),
                PanelTab::Prints => self.prints_panel(ui),
                PanelTab::Plugin(i) => self.plugin_panel(ui, i),
                PanelTab::Terminal if self.terminal.detached => {
                    ui.label(RichText::new(t!("The terminal is in its own window.")).color(theme::colors().text_dim));
                    if ui.button(t!("Move It Back to the Panel")).clicked() {
                        action = Some(TerminalAction::Attach);
                    }
                }
                PanelTab::PageConsole => self.page_console(ui),
                PanelTab::Live => self.live_panel(ui),
                PanelTab::Constant => self.constant_panel(ui),
                PanelTab::TreeSearch => self.tree_search_panel(ui),
                PanelTab::AtCursor => self.at_cursor_panel(ui),
                PanelTab::Coverage => self.coverage_panel(ui),
                PanelTab::UndoTree => self.undo_tree_panel(ui),
                PanelTab::StackTrace => self.stack_trace_panel(ui),
                PanelTab::Profile => self.profile_panel(ui),
                PanelTab::Terminal => {}
            });
        }
        self.terminal_action(ui.ctx(), action);
    }

    /// Closing the panel, and the terminal's own buttons, at the right.
    /// The panel's buttons, at the right; also how wide they came out.
    fn panel_buttons(&mut self, ui: &mut egui::Ui, with_terminal: bool) -> (Option<TerminalAction>, f32) {
        let mut action = None;
        let width = ui
            .with_layout(theme::from_the_end(), |ui| {
                if icons::button(ui, Icon::Close, t!("Close Panel")).clicked() {
                    self.panel_visible = false;
                }
                if let Some(cmd) = self.panel_layout_button(ui) {
                    self.layout_command(cmd);
                }
                // On a phone the panel always has the whole page.
                if !self.layout.saved.panel_floating && !self.upright {
                    let (icon, tip) = if self.panel_maximized {
                        (Icon::Restore, t!("Restore Panel Size"))
                    } else {
                        (Icon::Maximize, t!("Maximize Panel"))
                    };
                    if icons::button(ui, icon, tip).clicked() {
                        self.toggle_panel_maximized();
                    }
                }
                if self.panel_tab == PanelTab::Terminal && with_terminal {
                    ui.add_space(8.0);
                    action = self.terminal.header(ui);
                }
                ui.min_rect().width()
            })
            .inner;
        (action, width)
    }

    pub(crate) fn toggle_panel_maximized(&mut self) {
        self.panel_restoring = self.panel_maximized;
        self.panel_maximized = !self.panel_maximized;
    }

    /// Opens the file Ctrl+clicked in the terminal's output, at its line and column.
    pub(crate) fn open_terminal_link(&mut self) {
        let Some((path, line, col)) = self.terminal.open_request.take() else { return };
        self.open_file(&path);
        if let Some(doc) = self.docs.get_mut(self.active)
            && doc.path.as_deref().is_some_and(|p| coiman_core::project::watcher::same_path(p, &path))
        {
            let line = (line.max(1) as usize - 1).min(doc.buffer.len_lines() - 1);
            let (start, end) = (doc.buffer.line_start(line), doc.buffer.line_end(line));
            let at = (start + (col.max(1) as usize - 1)).min(end);
            doc.select(at, at);
            doc.request_focus = true;
        }
    }

    /// Applies a button from the terminal header.
    pub(crate) fn terminal_action(&mut self, ctx: &egui::Context, action: Option<TerminalAction>) {
        match action {
            Some(TerminalAction::New) => self.new_terminal(ctx),
            Some(TerminalAction::Split) => self.split_terminal(ctx),
            Some(TerminalAction::NewWith(profile)) => self.new_terminal_with(ctx, &profile.command, Some(profile.name)),
            Some(TerminalAction::Kill) => self.terminal.kill_active(),
            Some(TerminalAction::Detach) => self.run_command(ctx, Command::DetachTerminal),
            Some(TerminalAction::Attach) => {
                self.terminal.detached = false;
                self.panel_visible = true;
                self.panel_tab = PanelTab::Terminal;
                self.terminal.focus_requested = true;
            }
            None => {}
        }
    }

    /// The terminal in its own window (when popped out of the panel).
    pub(crate) fn terminal_window(&mut self, ctx: &egui::Context) {
        if !self.terminal.detached {
            return;
        }
        let mut action = None;
        let mut open = true;
        let font_size = self.terminal_font();
        self.terminal.highlight = self.settings.terminal.highlight_commands;
        self.terminal.ask_paste = self.settings.terminal.ask_before_paste;
        let terminal = &mut self.terminal;
        egui::Window::new(RichText::new(t!("Terminal - Coiman IDE")).size(15.0).strong())
            .id(egui::Id::unique("terminal_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size(egui::vec2(900.0, 520.0))
            .default_pos(ctx.content_rect().center() - egui::vec2(450.0, 260.0))
            .frame(
                egui::Frame::window(&ctx.global_style())
                    .fill(theme::colors().editor_bg)
                    .stroke(egui::Stroke::new(1.0, theme::colors().editor_bg))
                    .corner_radius(12.0)
                    .inner_margin(egui::Margin::symmetric(6, 4)),
            )
            .show(ctx, |ui| {
                ui.set_min_size(egui::vec2(420.0, 240.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t!("TERMINAL")).small().color(theme::colors().tab_active_fg));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| action = terminal.header(ui));
                });
                ui.add_space(4.0);
                terminal.body(ui, font_size);
            });
        if !open {
            action = Some(TerminalAction::Attach);
        }
        self.open_terminal_link();
        self.terminal_action(ctx, action);
    }

    pub(crate) fn sidebar(&mut self, ui: &mut egui::Ui) {
        // Read from the right, what stands alone on its line (headings, notes, buttons) starts
        // at the right edge.
        if coiman_core::i18n::right_to_left() {
            ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| self.sidebar_contents(ui));
        } else {
            self.sidebar_contents(ui);
        }
    }

    fn sidebar_contents(&mut self, ui: &mut egui::Ui) {
        // A picture showing in place of the editor is what the explorer marks.
        let active_path = self
            .shown_image()
            .map(std::path::Path::to_path_buf)
            .or_else(|| self.docs.get(self.active).and_then(|d| d.path.clone()));
        match self.sidebar_view {
            SidebarView::Explorer => {
                self.plugin_tree_sections(ui);
                // Open sections share the height, leaving the project tree room: a section
                // dragged taller can't push the others over each other.
                let open_sections = [self.has_maven() && self.maven.open, self.timeline_open, self.outline_open]
                    .iter()
                    .filter(|o| **o)
                    .count();
                let cap = ((ui.available_height() - 160.0) / open_sections.max(1) as f32).max(80.0);
                if self.has_maven() {
                    let open = self.maven.open;
                    let panel =
                        egui::Panel::bottom("maven").resizable(open).frame(egui::Frame::NONE).show_separator_line(true);
                    let panel = if open {
                        panel.default_size(260.0_f32.min(cap)).size_range(80.0..=cap)
                    } else {
                        panel.exact_size(26.0)
                    };
                    panel.show(ui, |ui| {
                        let header = theme::reading_row(ui, |ui| {
                            let size = ui.text_style_height(&egui::TextStyle::Body);
                            let chevron = if open { Icon::ChevronDown } else { icons::chevron_closed() };
                            let a = icons::show(ui, chevron, size, theme::colors().text_dim)
                                .interact(Sense::click())
                                .clicked();
                            let b = ui
                                .add(
                                    egui::Label::new(RichText::new(t!("MAVEN")).small().strong()).sense(Sense::click()),
                                )
                                .clicked();
                            let ctx = ui.ctx().clone();
                            ui.with_layout(theme::from_the_end(), |ui| {
                                self.maven_header_buttons(ui, &ctx);
                            });
                            a || b
                        })
                        .inner;
                        if header {
                            self.maven.open = !self.maven.open;
                        }
                        if open {
                            self.maven_view(ui);
                        }
                    });
                }
                let open = self.timeline_open;
                let panel =
                    egui::Panel::bottom("timeline").resizable(open).frame(egui::Frame::NONE).show_separator_line(true);
                let panel = if open {
                    panel.default_size(180.0_f32.min(cap)).size_range(80.0..=cap)
                } else {
                    panel.exact_size(26.0)
                };
                panel.show(ui, |ui| {
                    let header = theme::reading_row(ui, |ui| {
                        let size = ui.text_style_height(&egui::TextStyle::Body);
                        let chevron = if open { Icon::ChevronDown } else { icons::chevron_closed() };
                        let a =
                            icons::show(ui, chevron, size, theme::colors().text_dim).interact(Sense::click()).clicked();
                        let b = ui
                            .add(egui::Label::new(RichText::new(t!("TIMELINE")).small().strong()).sense(Sense::click()))
                            .clicked();
                        a || b
                    })
                    .inner;
                    if header {
                        self.timeline_open = !self.timeline_open;
                    }
                    if open {
                        self.timeline_view(ui);
                    }
                });
                let open = self.outline_open;
                let panel =
                    egui::Panel::bottom("outline").resizable(open).frame(egui::Frame::NONE).show_separator_line(true);
                let panel = if open {
                    panel.default_size(220.0_f32.min(cap)).size_range(80.0..=cap)
                } else {
                    panel.exact_size(26.0)
                };
                panel.show(ui, |ui| {
                    let header = theme::reading_row(ui, |ui| {
                        let size = ui.text_style_height(&egui::TextStyle::Body);
                        let chevron = if open { Icon::ChevronDown } else { icons::chevron_closed() };
                        let a =
                            icons::show(ui, chevron, size, theme::colors().text_dim).interact(Sense::click()).clicked();
                        let b = ui
                            .add(egui::Label::new(RichText::new(t!("OUTLINE")).small().strong()).sense(Sense::click()))
                            .clicked();
                        a || b
                    })
                    .inner;
                    if header {
                        self.outline_open = !self.outline_open;
                    }
                    if open {
                        self.outline_view(ui);
                    }
                });
                theme::reading_row(ui, |ui| {
                    ui.label(RichText::new(t!("PROJECT")).small().strong());
                    ui.with_layout(theme::from_the_end(), |ui| {
                        if self.explorer.root.is_some() {
                            if icons::button(ui, Icon::CollapseAll, t!("Collapse All")).clicked() {
                                self.explorer.collapse_all();
                            }
                            if let Some(path) = active_path.as_deref()
                                && icons::button(ui, Icon::Locate, t!("Select Opened File")).clicked()
                            {
                                self.explorer.reveal(path);
                            }
                            let find = icons::button(ui, Icon::Search, t!("Filter Files (Ctrl+Alt+F)"));
                            if find.clicked() {
                                if self.explorer.filter_open {
                                    self.explorer.filter_open = false;
                                } else {
                                    self.explorer.open_filter();
                                }
                            }
                            if icons::button(ui, Icon::Refresh, t!("Refresh Explorer")).clicked() {
                                self.explorer.refresh();
                                self.finder.mark_stale();
                            }
                            if icons::button(ui, Icon::Folder, t!("New Folder...")).clicked() {
                                let dir = self.explorer.target_folder();
                                self.start_explorer_action(ui.ctx(), ExplorerAction::NewFolder(dir));
                            }
                            let new = icons::button(ui, Icon::Plus, t!("New..."));
                            let dir = self.explorer.target_folder();
                            egui::Popup::menu(&new)
                                .layout(crate::ui::theme::menu_order())
                                .show(|ui| self.explorer.new_menu(ui, dir));
                        }
                    });
                });
                if self.explorer.root.is_none() && ui.button(t!("Open Folder")).clicked() {
                    self.run_command(ui.ctx(), Command::OpenFolder);
                }
                self.delete_prompt(ui);
                self.explorer.compact = self.settings.workbench.compact_folders;
                self.explorer.nest = self.settings.workbench.nest_files;
                self.explorer.set_sort(crate::ui::explorer::SortOrder::from_setting(
                    &self.settings.workbench.explorer_sort_order,
                ));
                let started = std::time::Instant::now();
                let picked = self.explorer.ui(ui, active_path.as_deref());
                // A slow Explorer is worth knowing about: big folders should draw quickly.
                let took = started.elapsed();
                if took.as_millis() >= 50 {
                    coiman_core::applog::warn(&format!("explorer drew slowly: {} ms", took.as_millis()));
                }
                if let Some((path, to_editor)) = picked {
                    self.open_file(&path);
                    // A single click or Space leaves the keyboard in the Explorer; a double
                    // click or Enter gives it to the editor, even if the file was open.
                    if let Some(doc) = self.active_doc() {
                        doc.request_focus = to_editor;
                    }
                }
                if let Some(action) = self.explorer.action.take() {
                    self.start_explorer_action(ui.ctx(), action);
                }
            }
            SidebarView::Git => self.source_control_view(ui),
            SidebarView::Testing => self.testing_view(ui),
            SidebarView::Debug => self.debug_view(ui),
            SidebarView::Extensions => self.extensions_view(ui),
            SidebarView::Agents => {}
            SidebarView::Search => {
                ui.label(RichText::new(t!("SEARCH")).small().strong());
                let jump = self.search.ui(ui, self.explorer.root.as_deref());
                if std::mem::take(&mut self.search.replace_requested) {
                    self.replace_in_project(ui.input(|i| i.time));
                }
                if let Some(jump) = jump {
                    self.open_file(&jump.path);
                    if let Some(doc) = self.active_doc() {
                        // Select the match itself, not just the line.
                        let line = jump.line.saturating_sub(1).min(doc.buffer.len_lines() - 1);
                        let start = doc.buffer.line_start(line);
                        let end = doc.buffer.line_end(line);
                        doc.select((start + jump.cols.0).min(end), (start + jump.cols.1).min(end));
                    }
                }
            }
        }
    }

    pub(crate) fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let mut select = None;
        let mut close = None;
        let mut tabs = Vec::with_capacity(self.docs.len());
        let mut drag_started = None;
        let mut grab = None;
        let mut group_names = Vec::new();
        let mut group_drag = None;
        let mut action = None;
        let view_tabs = self.view_tabs();
        let view_showing = view_tabs.iter().any(|t| t.2);
        let (mut view_select, mut view_close) = (None, None);
        // The buttons at the right are centred on the bar's height as last drawn: the tabs' own
        // margins (cards in the Dock layout) make it taller than a row of text.
        let drawn = egui::Id::unique("tab_bar_height");
        let guess = ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Body)) + 14.0;
        let bar_height = ui.ctx().data(|d| d.get_temp::<f32>(drawn)).unwrap_or(guess);
        let fit = TabFit::from_setting(&self.settings.workbench.tabs_fit);
        // As last drawn: how many rows there were, and whether some tabs were out of sight.
        let seen = egui::Id::unique("tab_bar_seen");
        let (row_count, hidden) = ui.ctx().data(|d| d.get_temp::<(usize, bool)>(seen)).unwrap_or((1, false));
        let row_height = bar_height / row_count.max(1) as f32;
        let mut buttons_width = if view_showing { 0.0 } else { self.file_buttons_ui(ui, row_height) };
        if hidden {
            let titles = self.docs.iter().map(|d| d.title());
            select = tab_fit::all_tabs_button(ui, titles, self.active, buttons_width, row_height);
            buttons_width += tab_fit::ALL_TABS_WIDTH;
        }
        // The bar's rows (a horizontal scroll area doesn't clip up and down).
        let top = ui.max_rect().top();
        let rows = egui::Rangef::new(top, top + bar_height);
        // What the buttons leave: at the right of them when the interface reads from the right.
        let mut room = ui.available_rect_before_wrap();
        if coiman_core::i18n::right_to_left() {
            room.min.x += buttons_width;
        } else {
            room.max.x -= buttons_width;
        }
        // A tab just brought to the front is scrolled into sight.
        let front = self.docs.get(self.active).map(|d| d.uid);
        let front_seen = egui::Id::unique("tab_in_front");
        let view_seen_id = egui::Id::unique("view_tab_in_front");
        let view_seen: Option<String> = ui.ctx().data(|d| d.get_temp(view_seen_id)).flatten();
        let show_front = ui.ctx().data(|d| d.get_temp::<Option<u64>>(front_seen)) != Some(front);
        ui.ctx().data_mut(|d| d.insert_temp(front_seen, front));
        let rows_of_tabs = fit == TabFit::Rows;
        let mut rows_drawn = 1;
        let scrolled = ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| {
            // The wheel moves along the bar without Shift.
            ui.style_mut().always_scroll_the_only_direction = true;
            egui::ScrollArea::new([!rows_of_tabs, rows_of_tabs])
                .id_salt(("tabs", rows_of_tabs))
                .max_width(room.width().max(80.0))
                .max_height(if rows_of_tabs { row_height * tab_fit::MOST_ROWS } else { f32::INFINITY })
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    // Read from the right, the first tab is at the right.
                    tab_fit::row(ui, rows_of_tabs, |ui| {
                        // The Tabs setting picks the shape; "layout" keeps each layout's own.
                        let shape = theme::chrome().tabs;
                        let cards = match shape {
                            theme::TabStyle::Layout => theme::dock(),
                            theme::TabStyle::Chips => true,
                            _ => false,
                        };
                        let underline = match shape {
                            theme::TabStyle::Layout => theme::islands(),
                            theme::TabStyle::Underline => true,
                            _ => false,
                        };
                        let slanted = shape == theme::TabStyle::Slanted;
                        ui.spacing_mut().item_spacing.x = if cards { 6.0 } else { 0.0 };
                        if cards {
                            ui.add_space(8.0);
                        }
                        let margins = match (cards, slanted) {
                            (true, _) => 24.0,
                            (_, true) => 32.0,
                            _ => 20.0,
                        };
                        let measure = Measure::new(ui, margins, room.width());
                        let cut = if fit == TabFit::Shrink {
                            let shown = self
                                .docs
                                .iter()
                                .enumerate()
                                .filter(|(i, d)| !self.tab_groups.hides(d, *i == self.active));
                            let names: Vec<f32> = shown.map(|(_, d)| measure.text(ui, &d.title())).collect();
                            let groups = self.tab_groups.list.iter().map(|g| measure.text(ui, &g.name) + 28.0);
                            let views = view_tabs.iter().map(|t| measure.tab(measure.text(ui, &t.1), false));
                            measure.cut(&names, groups.chain(views).sum())
                        } else {
                            Cut::default()
                        };
                        // Where the row being filled is up to, when there may be more of them.
                        let mut filled = 0.0;
                        let mut go_on = |ui: &mut egui::Ui, width: f32| {
                            if rows_of_tabs && filled > 0.0 && filled + width > room.width() {
                                ui.end_row();
                                if cards {
                                    ui.add_space(8.0);
                                }
                                filled = 0.0;
                                rows_drawn += 1;
                            }
                            filled += width;
                        };
                        // Painted under the cards once their places are known.
                        let glow = ui.painter().add(egui::Shape::Noop);
                        let mut lit = None;
                        // Each tab is painted on a layer of its own so it can slide: the dragged one
                        // under the pointer, the others over to their new places, as in a browser.
                        // Off the bar, the tab goes back to its place and a card follows the pointer instead.
                        let pointer_x =
                            ui.input(|i| i.pointer.latest_pos()).filter(|p| rows.contains(p.y)).map(|p| p.x);
                        let parent = ui.layer_id();
                        // File tabs live on their own layers; paint their active
                        // marker above those layers, as on the file and view tabs.
                        let marks = ui.ctx().layer_painter(egui::LayerId::new(
                            egui::Order::Foreground,
                            egui::Id::unique("tab_markers"),
                        ));
                        let marks = marks.with_clip_rect(ui.clip_rect());
                        let span = ui.clip_rect().x_range();
                        for (i, doc) in self.docs.iter().enumerate() {
                            let group = doc.tab_group.and_then(|id| self.tab_groups.get(id));
                            let before = i.checked_sub(1).and_then(|i| self.docs[i].tab_group);
                            if let Some(group) = group
                                && before != Some(group.id)
                            {
                                let count = self.docs.iter().filter(|d| d.tab_group == Some(group.id)).count();
                                go_on(ui, measure.text(ui, &group.name) + 28.0);
                                let name = tab_groups_ui::group_name(ui, group, count);
                                if name.clicked() {
                                    action = Some(TabAction::Fold(group.id));
                                }
                                if name.drag_started() {
                                    group_drag = Some(group.id);
                                }
                                action = tab_groups_ui::group_menu(&name, group, doc.uid).or(action.take());
                                group_names.push((group.id, name.rect));
                            }
                            // A folded group's tabs are where its name is, for what is dragged past.
                            if self.tab_groups.hides(doc, i == self.active) {
                                tabs.push(group_names.last().map_or(egui::Rect::NOTHING, |n| n.1));
                                continue;
                            }
                            let title = doc.title();
                            go_on(ui, measure.tab(measure.text(ui, &title), false));
                            let dragged = self.tab_drag == Some(doc.uid);
                            let order = if dragged { egui::Order::Foreground } else { parent.order };
                            // By place, not by file: egui keeps every layer it was given, so one per
                            // file opened would pile up over a long session and slow each frame.
                            let layer = egui::LayerId::new(order, egui::Id::unique(("tab_layer", i)));
                            let active = i == self.active && !view_showing;
                            let pal = theme::colors();
                            let frame = if cards {
                                // A card: lit when it's the file in front, an outline otherwise.
                                let edge = if active { Color32::TRANSPARENT } else { pal.border };
                                // Picked up, a card is solid and lifted, so the ones it passes don't show through.
                                let (fill, edge, shadow) = if dragged {
                                    let bg = theme::tab_bar_bg();
                                    let fill = if active { bg.lerp_to_gamma(pal.accent, 0.18) } else { bg };
                                    let shadow = egui::Shadow {
                                        offset: [0, 2],
                                        blur: 8,
                                        spread: 0,
                                        color: Color32::from_black_alpha(90),
                                    };
                                    (fill, pal.accent, shadow)
                                } else {
                                    (Color32::TRANSPARENT, edge, egui::Shadow::NONE)
                                };
                                egui::Frame::new()
                                    .fill(fill)
                                    .shadow(shadow)
                                    .stroke(Stroke::new(1.0, edge))
                                    .corner_radius(9.0)
                                    .inner_margin(egui::Margin::symmetric(11, 5))
                                    .outer_margin(egui::Margin::symmetric(0, 6))
                            } else if slanted {
                                // The folder shape is painted under it once its place is known.
                                egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 7))
                            } else {
                                let fill = if active { pal.tab_active_bg } else { pal.tab_inactive_bg };
                                egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(10, 7))
                            };
                            let folder = ui.painter().add(egui::Shape::Noop);
                            let resp = ui
                                .scope_builder(egui::UiBuilder::new().layer_id(layer), |ui| {
                                    frame
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let color = if active {
                                                    theme::colors().tab_active_fg
                                                } else {
                                                    theme::colors().text_dim
                                                };
                                                let icon_size = ui.text_style_height(&egui::TextStyle::Body);
                                                let inside = doc.path.as_deref().zip(self.explorer.root.as_deref());
                                                let place = inside.and_then(|(p, r)| p.strip_prefix(r).ok());
                                                let place = place
                                                    .map_or_else(|| doc.title(), |p| p.to_string_lossy().into_owned());
                                                let role = match &doc.path {
                                                    Some(path) => self.explorer.role_of(path, &place),
                                                    None => FileRole::of_name(&place),
                                                };
                                                icons::show_source(ui, &place, role, icon_size);
                                                ui.add_space(4.0);
                                                let name = measure.name(ui, title.clone(), color, cut.name);
                                                let elided = name.elided;
                                                let mut label = ui.add(
                                                    egui::Label::new(name)
                                                        .sense(Sense::click_and_drag())
                                                        .selectable(false),
                                                );
                                                if elided {
                                                    label = label.on_hover_text(&title);
                                                }
                                                if label.clicked() {
                                                    select = Some(i);
                                                }
                                                if label.drag_started() {
                                                    drag_started = Some(doc.uid);
                                                }
                                                if label.middle_clicked() {
                                                    close = Some(i);
                                                }
                                                let (uid, groups) = (doc.uid, &self.tab_groups.list);
                                                let menu = tab_groups_ui::tab_menu(&label, uid, doc.tab_group, groups);
                                                action = menu.or(action.take());
                                                // Very narrow, only the tab in front keeps its ×; a middle
                                                // click or the menu closes the others.
                                                if cut.no_close && !active && !doc.is_dirty() {
                                                    return;
                                                }
                                                // Unsaved: a dot that turns into × on hover, like VS Code.
                                                let size = ui.text_style_height(&egui::TextStyle::Body);
                                                let (rect, resp) =
                                                    ui.allocate_exact_size(egui::vec2(size, size), Sense::click());
                                                let hovered = resp.hovered();
                                                if hovered {
                                                    ui.painter().rect_filled(rect, 3.0, theme::colors().hover_bg);
                                                }
                                                let (glyph, color) = match (doc.is_dirty(), hovered) {
                                                    (true, false) => (Icon::Dot, theme::colors().modified),
                                                    (_, true) => (Icon::Close, theme::colors().tab_active_fg),
                                                    _ => (Icon::Close, theme::colors().text_dim),
                                                };
                                                icons::paint(ui.painter(), rect.shrink(size * 0.12), glyph, color);
                                                if resp.on_hover_text(t!("Close (Ctrl+W)")).clicked() {
                                                    close = Some(i);
                                                }
                                            });
                                        })
                                        .response
                                })
                                .inner;
                            tabs.push(resp.rect);
                            let natural = resp.rect;
                            if i == self.active && show_front {
                                ui.scroll_to_rect(natural, None);
                            }
                            if drag_started == Some(doc.uid) {
                                let from = ui.input(|i| i.pointer.press_origin()).map_or(natural.left(), |p| p.x);
                                grab = Some(from - natural.left());
                            }
                            let ctx = ui.ctx().clone();
                            // Tabs take their new places at once. A separate slide here
                            // trailed the side sheet's animation and looked out of step.
                            let x = match (dragged, pointer_x) {
                                (true, Some(px)) => {
                                    (px - self.tab_grab).clamp(span.min, (span.max - natural.width()).max(span.min))
                                }
                                _ => natural.left(),
                            };
                            let dx = x - natural.left();
                            if layer.order == parent.order {
                                ctx.set_sublayer(parent, layer);
                            }
                            ctx.transform_layer_shapes(
                                layer,
                                egui::emath::TSTransform::from_translation(egui::vec2(dx, 0.0)),
                            );
                            if dx != 0.0 {
                                ctx.request_repaint();
                            }
                            let r = natural.translate(egui::vec2(dx, 0.0));
                            if let Some(group) = group {
                                // In the group's color, on the edge the tab in front doesn't mark.
                                let (across, y) = match (cards, underline) {
                                    // Inside the card, which has 6 of margin below it.
                                    (true, _) => (r.x_range().shrink(11.0), r.bottom() - 8.0),
                                    (_, true) => (r.x_range(), r.top() + 1.0),
                                    _ => (r.x_range(), r.bottom() - 1.5),
                                };
                                // On the tab's own layer: the markers' one is over open menus.
                                let on_tab = ui.ctx().layer_painter(layer).with_clip_rect(ui.clip_rect());
                                on_tab.hline(across, y, Stroke::new(2.0, tab_groups_ui::line_color(group)));
                            }
                            if slanted {
                                ui.painter().set(folder, slanted_tab(r, active));
                                if active {
                                    marks.hline(
                                        r.shrink2(egui::vec2(8.0, 0.0)).x_range(),
                                        r.top() + 3.0,
                                        Stroke::new(2.0, pal.accent),
                                    );
                                }
                            } else if cards {
                                if active {
                                    lit = Some((r, dragged));
                                }
                            } else if active && underline {
                                // The active tab's underline follows the tab immediately.
                                let (left, right) = (r.left(), r.right());
                                let y = r.bottom() - 2.0;
                                let line = egui::Rect::from_x_y_ranges(left + 4.0..=right - 4.0, y..=y + 2.0);
                                marks.rect_filled(line, 1.0, theme::colors().accent);
                            } else if active {
                                marks.hline(r.x_range(), r.top(), Stroke::new(1.0, theme::colors().accent));
                            } else if !underline {
                                ui.painter().vline(r.right(), r.y_range(), Stroke::new(1.0, theme::colors().border));
                            }
                        }
                        for (tab, title, shown) in &view_tabs {
                            go_on(ui, measure.tab(measure.text(ui, title), false));
                            let pal = theme::colors();
                            // Views use the same tab chrome as files, in every style:
                            // a card in Dock, a filled tab in Islands and Classic.
                            let frame = if cards {
                                let fill = if *shown {
                                    theme::tab_bar_bg().lerp_to_gamma(pal.accent, 0.18)
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let edge = if *shown { Color32::TRANSPARENT } else { pal.border };
                                egui::Frame::new()
                                    .fill(fill)
                                    .stroke(Stroke::new(1.0, edge))
                                    .corner_radius(9.0)
                                    .inner_margin(egui::Margin::symmetric(11, 5))
                                    .outer_margin(egui::Margin::symmetric(0, 6))
                            } else if slanted {
                                egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 7))
                            } else {
                                let fill = if *shown { pal.tab_active_bg } else { pal.tab_inactive_bg };
                                egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(10, 7))
                            };
                            let folder = ui.painter().add(egui::Shape::Noop);
                            let settings = matches!(tab, ViewTab::Settings);
                            let resp = frame
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let color = if *shown { pal.tab_active_fg } else { pal.text_dim };
                                        let size = ui.text_style_height(&egui::TextStyle::Body);
                                        if settings {
                                            let (icon_rect, _) =
                                                ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
                                            icons::paint(ui.painter(), icon_rect, Icon::Gear, color);
                                        } else {
                                            icons::show_file(ui, title, size);
                                        }
                                        ui.add_space(4.0);
                                        let label = ui.add(
                                            egui::Label::new(RichText::new(title).color(color))
                                                .sense(Sense::click())
                                                .selectable(false),
                                        );
                                        if label.clicked() {
                                            view_select = Some(tab.clone());
                                        }
                                        if label.middle_clicked() {
                                            view_close = Some(tab.clone());
                                        }
                                        let (rect, resp) =
                                            ui.allocate_exact_size(egui::vec2(size, size), Sense::click());
                                        let hovered = resp.hovered();
                                        if hovered {
                                            ui.painter().rect_filled(rect, 3.0, pal.hover_bg);
                                        }
                                        let glyph = if hovered { pal.tab_active_fg } else { pal.text_dim };
                                        icons::paint(ui.painter(), rect.shrink(size * 0.12), Icon::Close, glyph);
                                        if resp.on_hover_text(t!("Close (Ctrl+W)")).clicked() {
                                            view_close = Some(tab.clone());
                                        }
                                    });
                                })
                                .response;
                            let r = resp.rect;
                            // Past the edge when it opens: the strip goes to it, once.
                            if *shown && view_seen.as_ref() != Some(title) {
                                ui.scroll_to_rect(r, None);
                            }
                            if slanted {
                                ui.painter().set(folder, slanted_tab(r, *shown));
                                if *shown {
                                    marks.hline(
                                        r.shrink2(egui::vec2(8.0, 0.0)).x_range(),
                                        r.top() + 3.0,
                                        Stroke::new(2.0, pal.accent),
                                    );
                                }
                            } else if *shown && cards {
                                lit = Some((r, false));
                            } else if *shown && underline {
                                let y = r.bottom() - 2.0;
                                marks.rect_filled(
                                    egui::Rect::from_x_y_ranges(r.left() + 4.0..=r.right() - 4.0, y..=y + 2.0),
                                    1.0,
                                    pal.accent,
                                );
                            } else if *shown {
                                marks.hline(r.x_range(), r.top(), Stroke::new(1.0, pal.accent));
                            } else if !cards {
                                ui.painter().vline(r.right(), r.y_range(), Stroke::new(1.0, pal.border));
                            }
                        }
                        if let Some((r, _dragged)) = lit {
                            // The glow follows its tab at once, file or Settings alike.
                            let (left, right) = (r.left(), r.right());
                            let at =
                                egui::Rect::from_x_y_ranges(left..=right, r.shrink2(egui::vec2(0.0, 6.0)).y_range());
                            let pal = theme::colors();
                            let shape = egui::epaint::RectShape::new(
                                at,
                                9.0,
                                pal.accent.gamma_multiply(0.18),
                                Stroke::new(1.0, pal.accent.gamma_multiply(0.7)),
                                egui::StrokeKind::Inside,
                            );
                            ui.painter().set(glow, shape);
                        }
                    });
                })
        });
        // Against the room there is without the button, or it would come and go.
        let scrolled = scrolled.inner;
        let spare = if hidden { tab_fit::ALL_TABS_WIDTH } else { 0.0 };
        let over = scrolled.content_size - scrolled.inner_rect.size();
        let hidden = if rows_of_tabs { over.y > 1.0 } else { over.x > spare + 1.0 };
        let in_sight = (rows_drawn as f32).min(tab_fit::MOST_ROWS) as usize;
        if (in_sight, hidden) != (row_count, spare > 0.0) {
            ui.ctx().request_repaint();
        }
        ui.ctx().data_mut(|d| d.insert_temp(seen, (in_sight, hidden)));
        let in_front: Option<String> =
            view_tabs.iter().find(|(.., shown)| *shown).map(|(_, title, _)| title.to_string());
        ui.ctx().data_mut(|d| d.insert_temp(view_seen_id, in_front));
        if let Some(i) = select {
            self.hide_view_tabs();
            self.active = i;
            self.git.diff = None;
        }
        if let Some(tab) = view_close {
            self.close_view_tab(tab);
        } else if let Some(tab) = view_select {
            self.show_view_tab(tab);
        }
        if let Some(i) = close {
            self.request_close_tab(i);
        }
        if let Some(action) = action {
            let ctx = ui.ctx().clone();
            self.tab_action(&ctx, action);
        }
        if let Some(grab) = grab {
            self.tab_grab = grab;
        }
        let height = ui.min_rect().height();
        ui.ctx().data_mut(|d| d.insert_temp(drawn, height));
        self.tab_drag = drag_started.or(self.tab_drag);
        if let Some(uid) = self.tab_drag {
            let bar = ui.min_rect();
            self.drag_tab(ui, uid, &tabs, bar);
        }
        self.group_drag = group_drag.or(self.group_drag);
        if let Some(id) = self.group_drag {
            let bar = ui.min_rect();
            self.drag_tab_group(ui, id, &tabs, &group_names, bar);
        }
    }

    pub(crate) fn breadcrumbs(&mut self, ui: &mut egui::Ui) -> Option<egui::Rect> {
        let symbols = self.breadcrumb_symbols();
        let doc = self.docs.get(self.active)?;
        let text = match (&doc.path, &self.explorer.root) {
            (Some(p), Some(root)) => p
                .strip_prefix(root)
                .unwrap_or(p)
                .components()
                // Skip the root "\" component so absolute paths read "C: › Users › …".
                .filter(|c| !matches!(c, std::path::Component::RootDir))
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("  ›  "),
            (Some(p), None) => p.display().to_string(),
            (None, _) => doc.title(),
        };
        let mut jump = None;
        let mut pick = false;
        // A long path shows its end, and never makes the editor wider than the window.
        let bar = egui::ScrollArea::horizontal()
            .id_salt("breadcrumbs")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .stick_to_right(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    let dim = theme::colors().text_dim;
                    let size = small_size(ui);
                    let file =
                        ui.add(egui::Label::new(RichText::new(text).size(size).color(dim)).sense(Sense::click()));
                    if file.on_hover_text(t!("Go to Symbol in Editor (Ctrl+Shift+O)")).clicked() {
                        pick = true;
                    }
                    for (label, line) in symbols {
                        ui.label(RichText::new("›").size(size).color(dim));
                        let crumb =
                            ui.add(egui::Label::new(RichText::new(label).size(size).color(dim)).sense(Sense::click()));
                        if crumb.clicked() {
                            jump = Some(line);
                        }
                    }
                })
            })
            .inner_rect;
        if let Some(line) = jump {
            self.jump_to_symbol_line(line);
        }
        if pick {
            self.go_to_symbol();
        }
        Some(bar)
    }

    /// The find box's right edge sits just inside the text area: beside the
    /// minimap when it is on, or with a small margin at the editor's right edge
    /// when it is off. It lines up with the file-name row above the editor.
    /// Its top never moves when the replace row opens.
    fn find_overlay_at(editor: egui::Rect, bar: Option<egui::Rect>, minimap: bool) -> egui::Pos2 {
        const MARGIN: f32 = 8.0;
        const ROW: f32 = 40.0;
        let right = editor.right() - if minimap { editor_view::MINIMAP } else { 0.0 } - MARGIN;
        let top = bar.map_or(editor.top() - ROW + 4.0, |bar| bar.center().y - ROW / 2.0);
        egui::pos2(right, top)
    }

    pub(crate) fn find_overlay(&mut self, ctx: &egui::Context) {
        // It searches the file: not over a view (a webview, settings, an extension's page).
        if !self.find.open || self.view_tabs().iter().any(|t| t.2) {
            return;
        }
        let Some(doc) = self.docs.get_mut(self.active) else { return };
        let (uid, version) = (doc.uid, doc.buffer.version());
        let fresh = self
            .find
            .cache
            .as_ref()
            .is_some_and(|c| (c.uid, c.version) == (uid, version) && c.options == self.find.options);
        if !fresh {
            let options = self.find.options.clone();
            let (matches, error) = match find::find_all(&doc.text(), &options, MAX_FIND_MATCHES) {
                Ok(m) => (m, None),
                Err(e) => (Vec::new(), Some(e)),
            };
            self.find.cache = Some(FindCache { uid, version, options, matches, error });
        }
        let matches = self.find.cache.as_ref().map(|c| c.matches.clone()).unwrap_or_default();
        let error = self.find.cache.as_ref().and_then(|c| c.error.clone());
        let sel_start = doc.buffer.primary().start();
        let current = matches.iter().position(|&(s, _)| s >= sel_start);

        let mut go_next = false;
        let mut go_prev = false;
        let mut replace_one = false;
        let mut replace_all = false;
        let screen = ctx.content_rect();
        let editor = self.find.editor_rect.unwrap_or(screen);
        let at = Self::find_overlay_at(editor, self.find.bar_rect, self.settings.editor.minimap);
        let width = self.find.width.unwrap_or(430.0);
        egui::Area::new(egui::Id::unique("find_overlay"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_TOP)
            .default_width(430.0)
            .fixed_pos(at)
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::colors().sidebar_bg)
                    .stroke(Stroke::new(1.0, theme::colors().border))
                    .inner_margin(egui::Margin::symmetric(5, 5))
                    .corner_radius(4.0)
                    .show(ui, |ui| {
                        ui.set_width(width);
                        let first_row = ui.horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                if icons::button(ui, Icon::Close, t!("Close (Escape)")).clicked() {
                                    self.find.open = false;
                                }
                                if icons::button(ui, Icon::ArrowDown, t!("Next Match (Enter)")).clicked() {
                                    go_next = true;
                                }
                                if icons::button(ui, Icon::ArrowUp, t!("Previous Match (Shift+Enter)")).clicked() {
                                    go_prev = true;
                                }
                                let count = if self.find.options.query.is_empty() {
                                    String::new()
                                } else if let Some(e) = &error {
                                    e.clone()
                                } else if matches.is_empty() {
                                    t!("No results").to_owned()
                                } else {
                                    let shown = current.map_or(matches.len(), |c| c + 1);
                                    t!("{shown} of {total}", total = matches.len(), shown = shown)
                                };
                                ui.add(
                                    egui::Label::new(RichText::new(count).small().color(if error.is_some() {
                                        theme::colors().modified
                                    } else {
                                        theme::colors().text_dim
                                    }))
                                    .truncate(),
                                );
                                let toggle = |ui: &mut egui::Ui, on: &mut bool, text: &str, tip: &str| {
                                    if ui
                                        .selectable_label(*on, RichText::new(text).monospace())
                                        .on_hover_text(tip)
                                        .clicked()
                                    {
                                        *on = !*on;
                                    }
                                };
                                toggle(ui, &mut self.find.options.regex, ".*", t!("Use Regular Expression"));
                                toggle(ui, &mut self.find.options.whole_word, "ab", t!("Match Whole Word"));
                                toggle(ui, &mut self.find.options.match_case, "Aa", t!("Match Case"));
                                let edit = ui.add(
                                    egui::TextEdit::singleline(&mut self.find.options.query)
                                        .hint_text(t!("Find"))
                                        .desired_width(180.0),
                                );
                                if self.find.focus_requested {
                                    edit.request_focus();
                                    self.find.focus_requested = false;
                                }
                                if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                    if ui.input(|i| i.modifiers.shift) {
                                        go_prev = true;
                                    } else {
                                        go_next = true;
                                    }
                                    edit.request_focus();
                                }
                                if edit.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                                    self.find.open = false;
                                }
                                let arrow = if self.find.show_replace { Icon::ChevronDown } else { Icon::ChevronRight };
                                if icons::button(ui, arrow, t!("Toggle Replace (Ctrl+H)")).clicked() {
                                    self.find.show_replace = !self.find.show_replace;
                                }
                            })
                            .response
                        });
                        // Keep only the space the controls actually need: the
                        // right edge is anchored, so only the left edge moves.
                        self.find.width = Some(first_row.inner.rect.width().max(120.0));
                        if self.find.show_replace {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    replace_all = ui.button(t!("Replace All")).clicked();
                                    replace_one = ui.button(t!("Replace")).clicked();
                                    let hint = if self.find.options.regex {
                                        t!("Replace ($1 for groups)")
                                    } else {
                                        t!("Replace")
                                    };
                                    let edit = ui.add(
                                        egui::TextEdit::singleline(&mut self.find.replacement)
                                            .hint_text(hint)
                                            .desired_width(180.0),
                                    );
                                    if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                        replace_one = true;
                                        edit.request_focus();
                                    }
                                });
                            });
                        }
                    });
            });
        if replace_all {
            let (options, with) = (self.find.options.clone(), self.find.replacement.clone());
            self.status = Some(match self.docs[self.active].replace_all(&options, &with) {
                Ok(n) => t!("Replaced {n} occurrences", n = n),
                Err(e) => e,
            });
            return;
        }
        if replace_one {
            let (start, end) = {
                let p = doc.buffer.primary();
                (p.start(), p.end())
            };
            if matches.contains(&(start, end)) {
                let found = find::replacements(&doc.text(), &self.find.options, &self.find.replacement);
                if let Some(r) = found.ok().and_then(|f| f.into_iter().find(|r| r.start == start)) {
                    doc.buffer.insert(&r.text);
                    let after = start + r.text.chars().count();
                    let text = doc.text();
                    let next = find::find_all(&text, &self.find.options, MAX_FIND_MATCHES).unwrap_or_default();
                    let target = next.iter().find(|m| m.0 >= after).or(next.first()).copied();
                    if let Some((s, e)) = target {
                        doc.select(s, e);
                    }
                }
                return;
            }
            go_next = true;
        }

        if matches.is_empty() {
            return;
        }
        let target = if go_next {
            let replacing = replace_one && sel_start < matches[matches.len() - 1].0 + 1;
            let found = if replacing { matches.iter().find(|&&(s, _)| s >= sel_start) } else { None };
            Some(found.or(matches.iter().find(|&&(s, _)| s > sel_start)).unwrap_or(&matches[0]))
        } else if go_prev {
            Some(matches.iter().rev().find(|&&(s, _)| s < sel_start).unwrap_or(&matches[matches.len() - 1]))
        } else {
            None
        };
        if let Some(&(s, e)) = target {
            doc.buffer.set_single(crate::buffer::Selection::new(s, e));
            doc.reveal = true;
        }
    }

    /// Draws the status bar. Returns a command when a clickable item was clicked.
    pub(crate) fn status_bar(&mut self, ui: &mut egui::Ui) -> Option<Command> {
        let mut status_cmd = None;
        theme::reading_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let size = small_size(ui);
            let white = |s: String| RichText::new(s).size(size).color(theme::colors().status_fg);
            // The top bar says these in the island layout.
            let classic = !theme::islands();
            if let Some(root) = self.explorer.root.as_ref().filter(|_| classic) {
                let name =
                    root.file_name().map_or_else(|| root.display().to_string(), |n| n.to_string_lossy().into_owned());
                ui.label(white(name));
            }
            if let Some(branch) = self.git_branch_label().filter(|_| classic) {
                let resp = ui
                    .add(egui::Label::new(white(branch)).sense(Sense::click()).selectable(false))
                    .on_hover_text(t!("Switch branch (Git: Checkout to...)"));
                if resp.clicked() {
                    status_cmd = Some(Command::GitCheckout);
                }
            }
            if let Some((text, tip)) = self.macro_label() {
                let resp =
                    ui.add(egui::Label::new(white(text)).sense(Sense::click()).selectable(false)).on_hover_text(tip);
                if resp.clicked() {
                    status_cmd = Some(Command::MacroStop);
                }
            }
            let (errors, warnings) = self.problem_counts();
            let fg = theme::colors().status_fg;
            let problems = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    crate::ui::lsp_ui::severity_icon(ui, 1, fg);
                    ui.label(white(errors.to_string()));
                    ui.add_space(4.0);
                    crate::ui::lsp_ui::severity_icon(ui, 2, fg);
                    ui.label(white(warnings.to_string()));
                })
                .response
                .interact(Sense::click())
                .on_hover_text(t!("Problems (Ctrl+Shift+M)"));
            if problems.clicked() {
                status_cmd = Some(Command::ShowProblems);
            }
            if let Some(text) = self.debug_status() {
                ui.label(white(text));
            }
            if self.restricted_folder().is_some() {
                let resp = ui
                    .add(
                        egui::Label::new(white(t!("Restricted Mode").to_owned()))
                            .sense(Sense::click())
                            .selectable(false),
                    )
                    .on_hover_text(t!("This folder isn't trusted. Click to decide."));
                if resp.clicked() {
                    self.trust_prompt_hidden = false;
                }
            }
            self.plugin_status_items(ui, coiman_core::extensions::plugin::manifest::Alignment::Left, size);
            if let Some(vim) = &self.vim {
                ui.label(white(vim.status()));
            }
            if let Some((text, tip)) = self.live_label() {
                let resp =
                    ui.add(egui::Label::new(white(text)).sense(Sense::click()).selectable(false)).on_hover_text(tip);
                if resp.clicked() {
                    status_cmd = Some(Command::ShowLive);
                }
            }
            if let Some((text, tip)) = self.coverage_label() {
                let resp =
                    ui.add(egui::Label::new(white(text)).sense(Sense::click()).selectable(false)).on_hover_text(tip);
                if resp.clicked() {
                    status_cmd = Some(Command::ShowCoverage);
                }
            }
            if let Some(text) = self.log_label() {
                let resp = ui.add(egui::Label::new(white(text)).sense(Sense::click()).selectable(false));
                if resp.clicked() {
                    status_cmd = Some(Command::ShowLogView);
                }
            }
            if let Some(text) = self.table_label() {
                let resp = ui.add(egui::Label::new(white(text)).sense(Sense::click()).selectable(false));
                if resp.clicked() {
                    status_cmd = Some(Command::ToggleTableView);
                }
            }
            if let Some((text, tip)) = self.cpp_label() {
                let resp =
                    ui.add(egui::Label::new(white(text)).sense(Sense::click()).selectable(false)).on_hover_text(tip);
                if resp.clicked() {
                    status_cmd = Some(Command::ShowCompileInfo);
                }
            }
            if let Some(text) = self.lsp_status_text().filter(|_| !theme::dock()) {
                let resp = ui
                    .add(egui::Label::new(white(text)).sense(Sense::click()).selectable(false))
                    .on_hover_text(t!("Language Servers: state, memory and controls"));
                if resp.clicked() {
                    status_cmd = Some(Command::ShowLanguageServers);
                }
            }
            if let Some(msg) = self.status.as_ref().filter(|_| !theme::dock()) {
                // Long messages, like git's errors, would run into the right side.
                const RIGHT_SIDE: f32 = 440.0;
                let room = (ui.available_width() - RIGHT_SIDE).max(0.0);
                if room > 40.0 {
                    let height = ui.available_height();
                    ui.allocate_ui(egui::vec2(room, height), |ui| {
                        ui.add(egui::Label::new(white(msg.clone())).truncate()).on_hover_text(msg);
                    });
                }
            }
            ui.with_layout(theme::from_the_end(), |ui| {
                // A port's own item (Android's keyboard button) goes furthest right.
                crate::hooks::status_bar_item(ui);
                // What fits, by priority: the right side never runs over the left (in the Dock
                // layout it only has what's right of the dock). The rest drops out, least
                // useful first.
                let fit = self.status_fit(ui, size);
                if self.shown_image().is_some() {
                    ui.label(white(t!("Image").to_owned()));
                } else if let Some(doc) = self.docs.get(self.active) {
                    ui.label(white(doc.language_name().to_owned()));
                    if doc.buffer.read_only {
                        ui.label(white(t!("Read-only").to_owned()))
                            .on_hover_text(t!("Supplied by the language server; changes aren't possible"));
                    }
                    if doc.large {
                        ui.label(white(t!("Large file mode").to_owned()))
                            .on_hover_text(t!("Syntax highlighting and word wrap are off for very large files"));
                    }
                    let clickable = |ui: &mut egui::Ui, text: String, tip: &str| {
                        ui.add(egui::Label::new(white(text)).sense(Sense::click()).selectable(false))
                            .on_hover_text(tip)
                            .clicked()
                    };
                    if fit.contains(&Fit::LineEnding)
                        && clickable(ui, doc.line_ending().to_owned(), t!("Select End of Line Sequence"))
                    {
                        status_cmd = Some(Command::ChangeLineEnding);
                    }
                    if fit.contains(&Fit::Encoding) && clickable(ui, doc.encoding_name(), t!("Select Encoding")) {
                        status_cmd = Some(Command::ChangeEncoding);
                    }
                    let indent = doc.buffer.indent;
                    let label = if indent.use_tabs {
                        t!("Tabs: {size}", size = crate::buffer::tab_width())
                    } else {
                        t!("Spaces: {size}", size = indent.size)
                    };
                    if fit.contains(&Fit::Indent) && clickable(ui, label, t!("Select Indentation")) {
                        status_cmd = Some(Command::ChangeIndentation);
                    }
                    let (line, col) = doc.cursor();
                    let count = doc.buffer.selections().len();
                    let sel = match (count, doc.selection_len()) {
                        (1, 0) => String::new(),
                        (1, n) => t!(" ({n} selected)", n = n),
                        (n, _) => t!(" ({n} selections)", n = n),
                    };
                    if fit.contains(&Fit::Cursor) {
                        ui.label(white(t!("Ln {line}, Col {col}{sel}", line = line, col = col, sel = sel)));
                    }
                }
                if fit.contains(&Fit::Zoom) {
                    let zoom = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.add(
                                egui::Label::new(white(format!("{:.0}%", self.zoom * 100.0)))
                                    .sense(Sense::hover())
                                    .selectable(false),
                            );
                            icons::show(ui, Icon::ZoomIn, size, theme::colors().status_fg);
                        })
                        .response
                        .interact(Sense::click())
                        .on_hover_text(t!("Zoom"));
                    egui::Popup::menu(&zoom)
                        .layout(crate::ui::theme::menu_order())
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| self.zoom_menu(ui));
                }
                if let Some((label, tip)) = self.python_label().filter(|_| fit.contains(&Fit::Python))
                    && ui
                        .add(egui::Label::new(white(label)).sense(Sense::click()).selectable(false))
                        .on_hover_text(tip)
                        .clicked()
                {
                    status_cmd = Some(Command::ChoosePython);
                }
                if let Some(url) = self.dev_url().filter(|_| fit.contains(&Fit::DevUrl))
                    && ui
                        .add(
                            egui::Label::new(white(t!("Open {url}", url = url)))
                                .sense(Sense::click())
                                .selectable(false),
                        )
                        .on_hover_text(t!("Open the dev server in your browser"))
                        .clicked()
                {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                }
                if self.preview_running()
                    && fit.contains(&Fit::Preview)
                    && ui
                        .add(
                            egui::Label::new(white(t!("Live Preview").to_owned()))
                                .sense(Sense::click())
                                .selectable(false),
                        )
                        .on_hover_text(t!("Open the page's console"))
                        .clicked()
                {
                    self.panel_visible = true;
                    self.panel_tab = PanelTab::PageConsole;
                }
                self.plugin_status_items(ui, coiman_core::extensions::plugin::manifest::Alignment::Right, size);
            });
        });
        status_cmd
    }

    /// Which of the status bar's right-hand items fit in the room left, chosen by priority.
    fn status_fit(&self, ui: &egui::Ui, size: f32) -> Vec<Fit> {
        let font = egui::FontId::proportional(size);
        let width = |text: String| ui.fonts_mut(|f| f.layout_no_wrap(text, font.clone(), Color32::WHITE).size().x);
        let gap = ui.spacing().item_spacing.x;
        // The language and the plugins' items are always drawn: count them first.
        let mut used = 0.0;
        let mut items: Vec<(Fit, f32)> = Vec::new();
        if let Some(doc) = self.docs.get(self.active).filter(|_| self.shown_image().is_none()) {
            used += width(doc.language_name().to_owned()) + gap;
            if doc.buffer.read_only {
                used += width(t!("Read-only").to_owned()) + gap;
            }
            if doc.large {
                used += width(t!("Large file mode").to_owned()) + gap;
            }
            let (line, col) = doc.cursor();
            let sel = match (doc.buffer.selections().len(), doc.selection_len()) {
                (1, 0) => String::new(),
                (1, n) => t!(" ({n} selected)", n = n),
                (n, _) => t!(" ({n} selections)", n = n),
            };
            items.push((Fit::Cursor, width(t!("Ln {line}, Col {col}{sel}", line = line, col = col, sel = sel))));
            let indent = doc.buffer.indent;
            items.push((Fit::Indent, width(t!("Spaces: {size}", size = indent.size))));
            items.push((Fit::Encoding, width(doc.encoding_name())));
            items.push((Fit::LineEnding, width(doc.line_ending().to_owned())));
        }
        if let Some((label, _)) = self.python_label() {
            items.insert(1.min(items.len()), (Fit::Python, width(label)));
        }
        items.push((Fit::Zoom, width(format!("{:.0}%", self.zoom * 100.0)) + 4.0 + size));
        if let Some(url) = self.dev_url() {
            items.push((Fit::DevUrl, width(t!("Open {url}", url = url))));
        }
        if self.preview_running() {
            items.push((Fit::Preview, width(t!("Live Preview").to_owned())));
        }
        let room = ui.available_width() - 8.0;
        let mut kept = Vec::new();
        // Strictly by priority: once one doesn't fit, nothing after it shows either.
        for (fit, w) in items {
            if used + w + gap > room {
                break;
            }
            used += w + gap;
            kept.push(fit);
        }
        kept
    }

    pub(crate) fn close_dialog(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.pending_close else {
            return self.close_next_tabs();
        };
        let (message, index) = match pending {
            PendingClose::Tab(i) => {
                let title = self.docs.get(*i).map(Document::title).unwrap_or_default();
                (t!("Do you want to save the changes you made to {title}?", title = title), Some(*i))
            }
            PendingClose::App => {
                let n = self.docs.iter().filter(|d| d.is_dirty()).count();
                (t!("Do you want to save the changes to {n} file(s) before exiting?", n = n), None)
            }
        };

        let mut choice = None;
        egui::Window::new(t!("Unsaved Changes"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                crate::ui::theme::reading_page(ui, |ui| {
                    ui.label(&message);
                    ui.label(
                        RichText::new(t!("Your changes will be lost if you don't save them."))
                            .color(theme::colors().text_dim),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(t!("Save")).clicked() {
                            choice = Some(0);
                        }
                        if ui.button(t!("Don't Save")).clicked() {
                            choice = Some(1);
                        }
                        if ui.button(t!("Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                            choice = Some(2);
                        }
                    });
                })
            });

        match (choice, index) {
            (Some(0), Some(i)) => {
                if self.save_doc(i) {
                    self.close_tab(i);
                } else {
                    self.closing_tabs.clear();
                }
                self.pending_close = None;
            }
            (Some(1), Some(i)) => {
                self.close_tab(i);
                self.pending_close = None;
            }
            (Some(0), None) => {
                let mut all_saved = true;
                for i in 0..self.docs.len() {
                    if self.docs[i].is_dirty() {
                        all_saved &= self.save_doc(i);
                    }
                }
                self.pending_close = None;
                if all_saved {
                    self.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            (Some(1), None) => {
                self.pending_close = None;
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            (Some(_), _) => {
                self.pending_close = None;
                // Not this one: nor the rest of its group.
                self.closing_tabs.clear();
            }
            (None, _) => {}
        }
    }

    pub(crate) fn update_title(&mut self, ctx: &egui::Context) {
        let mut title = String::new();
        if let Some(doc) = self.docs.get(self.active) {
            if doc.is_dirty() {
                title.push_str("● ");
            }
            title.push_str(&doc.title());
            title.push_str(" - ");
        }
        if let Some(root) = &self.explorer.root
            && let Some(name) = root.file_name()
        {
            title.push_str(&name.to_string_lossy());
            title.push_str(" - ");
        }
        title.push_str("Coiman IDE");
        // Sending a viewport command schedules another frame, so only send changes;
        // otherwise the app repaints continuously.
        if title != self.last_title {
            self.last_title = title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WindowButton {
    Minimize,
    Maximize,
    Close,
}

/// Minimize (a dash), maximize (a square) or restore (two squares), close (an ×), `s` from
/// the middle to an end.
fn paint_window_mark(
    painter: &egui::Painter,
    c: egui::Pos2,
    s: f32,
    which: WindowButton,
    maximized: bool,
    stroke: Stroke,
) {
    match which {
        WindowButton::Minimize => {
            painter.hline(egui::Rangef::new(c.x - s, c.x + s), c.y, stroke);
        }
        WindowButton::Maximize if maximized => {
            let d = (s * 0.4).round().max(1.0);
            let front = egui::Rect::from_min_max(egui::pos2(c.x - s, c.y - s + d), egui::pos2(c.x + s - d, c.y + s));
            painter.rect_stroke(front, 0.0, stroke, egui::StrokeKind::Inside);
            painter.line(
                vec![
                    egui::pos2(c.x - s + d, c.y - s + d),
                    egui::pos2(c.x - s + d, c.y - s),
                    egui::pos2(c.x + s, c.y - s),
                    egui::pos2(c.x + s, c.y + s - d),
                    egui::pos2(c.x + s - d, c.y + s - d),
                ],
                stroke,
            );
        }
        WindowButton::Maximize => {
            let r = egui::Rect::from_center_size(c, egui::vec2(2.0 * s, 2.0 * s));
            painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Inside);
        }
        WindowButton::Close => {
            painter.line_segment([egui::pos2(c.x - s, c.y - s), egui::pos2(c.x + s, c.y + s)], stroke);
            painter.line_segment([egui::pos2(c.x - s, c.y + s), egui::pos2(c.x + s, c.y - s)], stroke);
        }
    }
}

/// A folder tab: slanted sides, wider at the foot so neighbors overlap a little.
fn slanted_tab(r: egui::Rect, active: bool) -> egui::Shape {
    let pal = theme::colors();
    let slant = 7.0;
    let points = vec![
        egui::pos2(r.left() - slant * 0.5, r.bottom()),
        egui::pos2(r.left() + slant, r.top() + 2.0),
        egui::pos2(r.right() - slant, r.top() + 2.0),
        egui::pos2(r.right() + slant * 0.5, r.bottom()),
    ];
    let fill = if active { pal.tab_active_bg } else { pal.tab_inactive_bg };
    egui::Shape::convex_polygon(points, fill, Stroke::new(1.0, pal.border))
}

/// Close's red under the pointer.
const CLOSE_RED: Color32 = Color32::from_rgb(0xE8, 0x11, 0x23);

/// Whether the app draws caption buttons: not on Android, where the system owns the window.
const HAS_WINDOW_BUTTONS: bool = !cfg!(target_os = "android");

/// The width of one caption button, and the space kept at each end of the three.
fn window_button_size(look: theme::ButtonLook) -> (f32, f32) {
    use theme::ButtonLook::{Boxes, Brackets, Circles, Dots, Windows};
    match look {
        Windows => (46.0, 0.0),
        Dots => (20.0, 8.0),
        Circles => (30.0, 6.0),
        Boxes => (28.0, 6.0),
        Brackets => (34.0, 4.0),
    }
}

/// The width the caption buttons take at their end of the bar.
fn window_buttons_space() -> f32 {
    if !HAS_WINDOW_BUTTONS {
        return 0.0;
    }
    let (width, pad) = window_button_size(theme::chrome().button_look());
    3.0 * width + 2.0 * pad
}

/// Room kept free at the bar's left and right for the caption buttons.
fn window_buttons_room() -> (f32, f32) {
    let space = window_buttons_space();
    if buttons_on_the_left() { (space, 0.0) } else { (0.0, space) }
}

/// Whether the caption buttons are at the bar's left: where settings put them, mirrored when the
/// interface reads from the right.
fn buttons_on_the_left() -> bool {
    theme::chrome().buttons_left != coiman_core::i18n::right_to_left()
}

/// A color between `a` and `b`, `t` of the way.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Minimize, maximize and close at one end of the bar, drawn as the settings ask. On the
/// left they go close first, as on systems that put them there.
fn window_buttons(ui: &mut egui::Ui, bar: egui::Rect, maximized: bool) {
    use theme::ButtonLook;
    if !HAS_WINDOW_BUTTONS {
        return;
    }
    let ctx = ui.ctx().clone();
    let pal = theme::colors();
    let chrome = theme::chrome();
    let look = chrome.button_look();
    let (width, pad) = window_button_size(look);
    let mut buttons = if chrome.buttons_left {
        [WindowButton::Close, WindowButton::Minimize, WindowButton::Maximize]
    } else {
        [WindowButton::Minimize, WindowButton::Maximize, WindowButton::Close]
    };
    // Mirrored, as the system does for a window that reads from the right: close stays outermost.
    if coiman_core::i18n::right_to_left() {
        buttons.reverse();
    }
    let left = buttons_on_the_left();
    let start = if left { bar.min.x + pad } else { bar.max.x - pad - 3.0 * width };
    let group = egui::Rect::from_min_size(egui::pos2(start, bar.min.y), egui::vec2(3.0 * width, bar.height()));
    let group_hovered = ui.rect_contains_pointer(group);
    let painter = ui.painter().clone();
    for (i, which) in buttons.into_iter().enumerate() {
        let rect =
            egui::Rect::from_min_size(egui::pos2(start + i as f32 * width, bar.min.y), egui::vec2(width, bar.height()));
        let resp = ui.interact(rect, egui::Id::unique(("window_button", which as u8)), Sense::click());
        let close = which == WindowButton::Close;
        let red = close && chrome.close_red;
        let hovered = resp.hovered();
        let c = rect.center();
        match look {
            ButtonLook::Windows => {
                if hovered {
                    painter.rect_filled(rect, 0.0, if red { CLOSE_RED } else { pal.hover_bg });
                }
                let color = if red && hovered { Color32::WHITE } else { pal.text };
                paint_window_mark(&painter, c, 5.0, which, maximized, Stroke::new(1.0, color));
            }
            ButtonLook::Dots => {
                let fill = if !chrome.close_red {
                    if hovered { pal.text } else { pal.text_dim }
                } else {
                    match which {
                        WindowButton::Close => Color32::from_rgb(0xFF, 0x5F, 0x57),
                        WindowButton::Minimize => Color32::from_rgb(0xFE, 0xBC, 0x2E),
                        WindowButton::Maximize => Color32::from_rgb(0x28, 0xC8, 0x40),
                    }
                };
                painter.circle_filled(c, 6.0, fill);
                // The marks show while the pointer is over the three.
                if group_hovered {
                    let mark = Color32::from_rgba_unmultiplied(0, 0, 0, 150);
                    paint_window_mark(&painter, c, 2.5, which, maximized, Stroke::new(1.2, mark));
                }
            }
            ButtonLook::Circles => {
                let fill = if hovered && red {
                    CLOSE_RED
                } else if hovered {
                    pal.text.gamma_multiply(0.25)
                } else {
                    pal.text.gamma_multiply(0.1)
                };
                painter.circle_filled(c, 10.0, fill);
                let color = if red && hovered { Color32::WHITE } else { pal.text };
                paint_window_mark(&painter, c, 3.5, which, maximized, Stroke::new(1.3, color));
            }
            ButtonLook::Boxes => {
                let face = egui::Rect::from_center_size(c, egui::vec2(width - 6.0, 20.0_f32.min(bar.height() - 6.0)));
                let face = egui::Rect::from_min_max(face.min.round(), face.max.round());
                let base = if hovered && red { CLOSE_RED } else { pal.widget_bg };
                let pressed = resp.is_pointer_button_down_on();
                let (light, dark) = (mix(base, Color32::WHITE, 0.35), mix(base, Color32::BLACK, 0.55));
                let (top_left, bottom_right) = if pressed { (dark, light) } else { (light, dark) };
                painter.rect_filled(face, 0.0, if hovered && !red { mix(base, pal.text, 0.12) } else { base });
                let edge = Stroke::new(1.0, top_left);
                painter.hline(face.x_range(), face.top() + 0.5, edge);
                painter.vline(face.left() + 0.5, face.y_range(), edge);
                let edge = Stroke::new(1.0, bottom_right);
                painter.hline(face.x_range(), face.bottom() - 0.5, edge);
                painter.vline(face.right() - 0.5, face.y_range(), edge);
                let color = if red && hovered { Color32::WHITE } else { pal.text };
                let shift = if pressed { egui::vec2(1.0, 1.0) } else { egui::Vec2::ZERO };
                paint_window_mark(&painter, c + shift, 3.5, which, maximized, Stroke::new(1.5, color));
            }
            ButtonLook::Brackets => {
                let mark = match which {
                    WindowButton::Minimize => "[_]",
                    WindowButton::Maximize if maximized => "[=]",
                    WindowButton::Maximize => "[#]",
                    WindowButton::Close => "[X]",
                };
                let color = match (hovered, red) {
                    (true, true) => CLOSE_RED,
                    (true, false) => pal.accent,
                    _ => pal.text,
                };
                let font = egui::FontId::monospace(13.0);
                painter.text(c, egui::Align2::CENTER_CENTER, mark, font, color);
            }
        }
        if resp.clicked() {
            match which {
                WindowButton::Minimize => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                WindowButton::Maximize => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
                WindowButton::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
    }
}

/// An icon button of the top bar.
/// The Coiman IDE icon in the theme's accent, drawn again when the accent changes.
pub(crate) fn logo_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let accent = coiman_core::appearance::theme::current().palette.accent;
    let id = egui::Id::unique(("coiman_logo", accent.r, accent.g, accent.b));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let mut clock = std::time::Instant::now();
    let svg = coiman_core::appearance::logo::svg(accent);
    let image = icons::draw_svg(&svg, 128).unwrap_or_else(|| egui::ColorImage::new([1, 1], vec![Color32::TRANSPARENT]));
    let texture = ctx.load_texture("coiman_logo", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    crate::app::slow_step("drawing the logo", &mut clock);
    texture
}

fn tool_button(ui: &mut egui::Ui, icon: Icon, color: Color32, tip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(32.0, 30.0), Sense::click());
    let hovered = theme::eased(ui.ctx(), response.id.with("hover"), response.hovered());
    if hovered > 0.0 {
        ui.painter().rect_filled(rect, 6.0, theme::colors().hover_bg.gamma_multiply(hovered));
    }
    icons::paint(ui.painter(), egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 18.0)), icon, color);
    response.on_hover_text(tip)
}

/// A name with a drop-down mark, and `lead` wide of something before it, drawn by `paint`.
fn text_chip(
    ui: &mut egui::Ui,
    text: &str,
    lead: f32,
    room: f32,
    paint: impl FnOnce(&egui::Painter, egui::Rect),
) -> egui::Response {
    let pal = theme::colors();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, pal.text);
    let text_width = galley.size().x.min(room);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(8.0 + lead + text_width + 24.0, 30.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 6.0, pal.hover_bg);
    }
    if lead > 0.0 {
        let side = lead - 8.0;
        let at = egui::Rect::from_center_size(
            egui::pos2(rect.min.x + 8.0 + side / 2.0, rect.center().y),
            egui::vec2(side, side),
        );
        paint(ui.painter(), at);
    }
    let left = rect.min.x + 8.0 + lead;
    let clip = rect.with_min_x(left).with_max_x(left + text_width);
    ui.painter().with_clip_rect(clip).galley(
        egui::pos2(left, rect.center().y - galley.size().y / 2.0),
        galley,
        pal.text,
    );
    let (x, y) = (rect.max.x - 12.0, rect.center().y);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![egui::pos2(x - 4.0, y - 2.0), egui::pos2(x + 4.0, y - 2.0), egui::pos2(x, y + 3.0)],
        pal.text_dim,
        Stroke::NONE,
    ));
    response
}

/// The status bar's right-hand items that make way when there's no room.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fit {
    Cursor,
    Python,
    Indent,
    Encoding,
    LineEnding,
    Zoom,
    DevUrl,
    Preview,
}

fn small_size(ui: &egui::Ui) -> f32 {
    egui::TextStyle::Body.resolve(ui.style()).size * 12.0 / 13.0
}

/// All matches of `query` in `text`, as `[start, end)` char index ranges.
/// Most matches the find bar counts and steps through.
const MAX_FIND_MATCHES: usize = 10_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_overlay_sits_inside_the_text_area() {
        let editor = egui::Rect::from_min_max(egui::pos2(100.0, 200.0), egui::pos2(1000.0, 800.0));
        let with_minimap = CodeApp::find_overlay_at(editor, None, true);
        assert_eq!(with_minimap.x, editor.right() - editor_view::MINIMAP - 8.0);
        assert_eq!(with_minimap.y, editor.top() - 36.0);

        let without = CodeApp::find_overlay_at(editor, None, false);
        assert_eq!(without.x, editor.right() - 8.0);
        // Opening the replace row must not move the box up.
        assert_eq!(without.y, with_minimap.y);

        let bar = egui::Rect::from_min_max(egui::pos2(100.0, 176.0), egui::pos2(900.0, 196.0));
        let lined_up = CodeApp::find_overlay_at(editor, Some(bar), false);
        assert_eq!(lined_up.y, bar.center().y - 20.0);
        assert!(lined_up.y > without.y, "the box moves down to the file-name row");
    }

    #[test]
    fn find_overlay_fits_its_controls_and_grows_downwards() {
        let ctx = egui::Context::default();
        let root = std::env::temp_dir().join(format!("coiman-find-overlay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("main.js");
        std::fs::write(&path, "let a = 1;\n").unwrap();
        let doc = crate::document::Document::open(&path).unwrap();
        let mut app = CodeApp::new(None, &ctx);
        app.docs.clear();
        app.docs.push(doc);
        app.active = 0;
        app.find.open = true;
        app.settings.editor.minimap = false;
        let editor = egui::Rect::from_min_max(egui::pos2(100.0, 200.0), egui::pos2(1000.0, 700.0));
        let bar = egui::Rect::from_min_max(egui::pos2(100.0, 176.0), egui::pos2(900.0, 196.0));
        app.find.editor_rect = Some(editor);
        app.find.bar_rect = Some(bar);
        let id = egui::Id::unique("find_overlay");

        let frame = |app: &mut CodeApp| {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(raw, |_ui| app.find_overlay(&ctx));
            output.textures_delta.clear();
        };
        for _ in 0..3 {
            frame(&mut app);
        }
        let closed = ctx.memory(|m| m.area_rect(id)).expect("the find overlay was drawn");
        assert!((closed.right() - (editor.right() - 8.0)).abs() < 1.0, "{closed:?}");
        assert!(closed.width() < 450.0, "no dead space on the left: {closed:?}");
        assert!((closed.top() - (bar.center().y - 20.0)).abs() < 1.0, "{closed:?}");
        let top = closed.top();

        app.find.show_replace = true;
        for _ in 0..3 {
            frame(&mut app);
        }
        let open = ctx.memory(|m| m.area_rect(id)).expect("the replace row was drawn");
        assert!((open.top() - top).abs() < 1.0, "the box does not move up: {top} -> {open:?}");
        assert!(open.height() > closed.height(), "the replace row grows downwards");

        app.find.show_replace = false;
        app.settings.editor.minimap = true;
        for _ in 0..3 {
            frame(&mut app);
        }
        let beside = ctx.memory(|m| m.area_rect(id)).expect("the overlay was drawn beside the minimap");
        assert!((beside.right() - (editor.right() - editor_view::MINIMAP - 8.0)).abs() < 1.0, "{beside:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn panel_separator_lengths_match() {
        // With the Agents extension filling the panel, and with none (its notice instead).
        separator_lengths(true);
        separator_lengths(false);
    }

    /// Right to left puts the activity bar on the right edge, and the side bar beside it.
    #[test]
    fn right_to_left_mirrors_the_window() {
        let bar_x = |right_to_left: bool| {
            coiman_core::i18n::set_direction_on_this_thread(Some(right_to_left));
            let ctx = egui::Context::default();
            let mut app = CodeApp::new(None, &ctx);
            crate::ui::theme::set_islands(&ctx, false);
            crate::ui::theme::set_dock(false);
            app.sidebar_visible = true;
            app.welcome_sidebar = true;
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                ..Default::default()
            };
            let fill = crate::ui::theme::colors().activity_bg;
            let mut bar = None;
            for frame in 0..2 {
                let mut output = ctx.run_ui(raw.clone(), |ui| app.draw_frame(ui));
                if frame == 1 {
                    for clipped in &output.shapes {
                        if let egui::epaint::Shape::Rect(r) = &clipped.shape
                            && r.fill == fill
                            && r.rect.height() > 500.0
                            && r.rect.width() < 60.0
                        {
                            bar = Some(r.rect.center().x);
                        }
                    }
                }
                output.textures_delta.clear();
            }
            let side_right = app.layout.side_right();
            coiman_core::i18n::set_direction_on_this_thread(None);
            (bar.expect("the activity bar is drawn"), side_right)
        };
        let (ltr, ltr_side) = bar_x(false);
        let (rtl, rtl_side) = bar_x(true);
        assert!(ltr < 100.0 && !ltr_side, "left to right: bar at {ltr}");
        assert!(rtl > 1100.0 && rtl_side, "right to left: bar at {rtl}");
    }

    /// Right to left, the first tab is the rightmost, and the explorer's names end at the right.
    #[test]
    fn right_to_left_orders_tabs_and_rows_from_the_right() {
        let places = |right_to_left: bool| {
            coiman_core::i18n::set_direction_on_this_thread(Some(right_to_left));
            let root = std::env::temp_dir().join(format!("coiman-rtl-{}-{right_to_left}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            for name in ["first.rs", "second.rs"] {
                std::fs::write(root.join(name), "fn main() {}\n").unwrap();
            }
            let ctx = egui::Context::default();
            let mut app = CodeApp::new(None, &ctx);
            crate::ui::theme::set_islands(&ctx, false);
            crate::ui::theme::set_dock(false);
            app.explorer.root = Some(root.clone());
            app.sidebar_visible = true;
            app.sidebar_view = SidebarView::Explorer;
            app.docs.clear();
            app.open_file(&root.join("first.rs"));
            app.open_file(&root.join("second.rs"));
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                ..Default::default()
            };
            // Each name's painted spans: (left, right, y).
            let mut spans: Vec<(String, f32, f32, f32)> = Vec::new();
            for _frame in 0..6 {
                let mut output = ctx.run_ui(raw.clone(), |ui| app.draw_frame(ui));
                if !output.shapes.is_empty() {
                    spans.clear();
                    for clipped in &output.shapes {
                        if let egui::epaint::Shape::Text(text) = &clipped.shape {
                            let rect = text.visual_bounding_rect();
                            spans.push((text.galley.text().to_owned(), rect.left(), rect.right(), rect.center().y));
                        }
                    }
                }
                output.textures_delta.clear();
            }
            coiman_core::i18n::set_direction_on_this_thread(None);
            let _ = std::fs::remove_dir_all(&root);
            spans
        };
        // The tabs: the row where both names are painted.
        let tabs = |spans: &[(String, f32, f32, f32)]| {
            let first = spans.iter().filter(|s| s.0 == "first.rs");
            first
                .filter_map(|a| {
                    spans.iter().find(|b| b.0 == "second.rs" && (b.3 - a.3).abs() < 2.0).map(|b| (a.1, b.1))
                })
                .next()
                .unwrap_or_else(|| panic!("both tabs drawn: {spans:?}"))
        };
        // The explorer's root row: the folder's name alone.
        let root_row = |spans: &[(String, f32, f32, f32)], right_to_left: bool| {
            let name = format!("coiman-rtl-{}-{right_to_left}", std::process::id());
            spans
                .iter()
                .filter(|s| s.0 == name && s.3 > 100.0 && s.3 < 700.0)
                .map(|s| (s.1, s.2))
                .next()
                .unwrap_or_else(|| panic!("the root row drawn: {spans:?}"))
        };
        // The first app made on a thread paints no text (its fonts come later): one to warm up.
        let _ = places(false);
        let (ltr, rtl) = (places(false), places(true));
        let (a, b) = tabs(&ltr);
        assert!(a < b, "left to right, the first tab is at the left: {a} {b}");
        let (a, b) = tabs(&rtl);
        assert!(a > b, "right to left, the first tab is at the right: {a} {b}");
        assert!(root_row(&ltr, false).0 < 300.0);
        assert!(root_row(&rtl, true).1 > 900.0, "the side bar is at the right, its rows end there");
    }

    fn separator_lengths(filled: bool) {
        let ctx = egui::Context::default();
        let mut app = CodeApp::new(None, &ctx);
        // The classic layout, set after the app applies its own settings.
        crate::ui::theme::set_islands(&ctx, false);
        crate::ui::theme::set_dock(false);
        app.sidebar_visible = true;
        app.welcome_sidebar = true;
        app.sidebar_view = SidebarView::Explorer;
        app.agents.open = true;
        if filled {
            app.agents.filled_for_test();
        }
        app.settings.workbench.agents_enabled = true;
        app.panel_visible = true;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
            ..Default::default()
        };
        let mut side_line = None;
        let mut agents_line = None;
        for _frame in 0..2 {
            let mut output = ctx.run_ui(raw.clone(), |ui| {
                app.draw_frame(ui);
            });
            if _frame == 1 {
                for clipped in &output.shapes {
                    if let egui::epaint::Shape::LineSegment { points, .. } = &clipped.shape
                        && (points[0].x - points[1].x).abs() < 0.1
                    {
                        // The side bar's edge is the leftmost tall line past the activity bar, the
                        // Agents panel's the rightmost (wherever the layout puts them).
                        let len = (points[0].y - points[1].y).abs();
                        let x = points[0].x;
                        if len > 100.0 && (100.0..600.0).contains(&x) && side_line.is_none_or(|(at, _)| x < at) {
                            side_line = Some((x, len));
                        }
                        if len > 100.0 && x > 600.0 && agents_line.is_none_or(|(at, _)| x > at) {
                            agents_line = Some((x, len));
                        }
                    }
                }
            }
            output.textures_delta.clear();
        }
        let (side_line, agents_line) = (side_line.map(|l| l.1), agents_line.map(|l| l.1));
        let (Some(side), Some(agents)) = (side_line, agents_line) else {
            panic!("both separators are drawn: {side_line:?}, {agents_line:?}");
        };
        // Within a pixel (rounding).
        assert!(
            (side - agents).abs() <= 1.0,
            "Agents separator length must match file explorer separator length (filled: {filled}): {agents} vs {side}"
        );
    }
}
