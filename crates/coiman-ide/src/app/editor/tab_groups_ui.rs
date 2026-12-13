//! Tab groups in the tab bar: their names, the menus of a right click, and dragging them.

use coiman_core::editor::tab_groups::{GroupColor, TabGroup, span};
use coiman_core::i18n::tr;
use eframe::egui::{self, Color32, Rect, Sense, Stroke};

use crate::app::{CodeApp, PendingClose};
use crate::commands::{COMMANDS, Command};
use crate::ui::palette::{InputKind, PickerKind};
use crate::ui::theme;

/// What a menu in the tab bar asked for.
pub(crate) enum TabAction {
    /// A command, for this tab.
    Run(Command, u64),
    Add(u64, u32),
    Color(u32, GroupColor),
    Fold(u32),
}

fn color(of: GroupColor) -> Color32 {
    let [r, g, b] = of.rgb();
    Color32::from_rgb(r, g, b)
}

pub(crate) fn line_color(group: &TabGroup) -> Color32 {
    color(group.color)
}

/// What a group is called in a list: its name, or its color when it has none.
fn called(group: &TabGroup) -> &str {
    if group.name.is_empty() { tr(group.color.name()) } else { &group.name }
}

/// A command's title without its "Tabs: ", for menus that are about tabs already.
fn short(cmd: Command) -> &'static str {
    let title: &'static str = COMMANDS.iter().find(|(c, _)| *c == cmd).map_or("", |(_, title)| title);
    let title = tr(title);
    let rest = title.split_once(':').or_else(|| title.split_once('：')).map_or(title, |(_, rest)| rest);
    rest.trim_start()
}

/// A group's name in the tab bar: filled with its color. Folded, it says how many tabs it holds.
pub(crate) fn group_name(ui: &mut egui::Ui, group: &TabGroup, tabs: usize) -> egui::Response {
    let fill = color(group.color);
    let [r, g, b] = coiman_core::language::css::readable_on(group.color.rgb());
    let text = match (group.name.is_empty(), group.collapsed) {
        (true, true) => tabs.to_string(),
        (false, true) => format!("{}  {tabs}", group.name),
        _ => group.name.clone(),
    };
    let font = egui::TextStyle::Body.resolve(ui.style());
    let height = ui.text_style_height(&egui::TextStyle::Body);
    let galley = ui.painter().layout_no_wrap(text, font, Color32::from_rgb(r, g, b));
    // Without a name and open, it is a dot, as wide as a finger or pointer needs.
    let dot = galley.size().x < 1.0;
    let size = if dot { egui::vec2(height, height + 4.0) } else { galley.size() + egui::vec2(16.0, 4.0) };
    let gap = if theme::dock() { 0.0 } else { 6.0 };
    ui.add_space(gap);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    ui.add_space(gap);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, called(group)));
    if dot {
        ui.painter().circle_filled(rect.center(), height * 0.32, fill);
    } else {
        ui.painter().rect_filled(rect, 6.0, fill);
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, Color32::PLACEHOLDER);
    }
    if resp.hovered() {
        ui.painter().rect_stroke(rect, 6.0, Stroke::new(1.0, theme::colors().text), egui::StrokeKind::Outside);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// The menu of a right click on a tab.
pub(crate) fn tab_menu(on: &egui::Response, uid: u64, group: Option<u32>, groups: &[TabGroup]) -> Option<TabAction> {
    let mut action = None;
    theme::context_menu(on, |ui| {
        if ui.button(short(Command::TabGroupNew)).clicked() {
            action = Some(TabAction::Run(Command::TabGroupNew, uid));
        }
        let others: Vec<_> = groups.iter().filter(|g| Some(g.id) != group).collect();
        if !others.is_empty() {
            theme::menu_button(ui, short(Command::TabGroupAdd).trim_end_matches(['.', '…']), |ui| {
                for other in others {
                    if color_row(ui, other.color, called(other), false) {
                        action = Some(TabAction::Add(uid, other.id));
                    }
                }
            });
        }
        if group.is_some() && ui.button(short(Command::TabGroupLeave)).clicked() {
            action = Some(TabAction::Run(Command::TabGroupLeave, uid));
        }
        ui.separator();
        if ui.button(t!("Close Editor")).clicked() {
            action = Some(TabAction::Run(Command::CloseTab, uid));
        }
    });
    action
}

/// The menu of a right click on a group's name. `uid` is one of its tabs.
pub(crate) fn group_menu(on: &egui::Response, group: &TabGroup, uid: u64) -> Option<TabAction> {
    let mut action = None;
    theme::context_menu(on, |ui| {
        if ui.button(short(Command::TabGroupRename)).clicked() {
            action = Some(TabAction::Run(Command::TabGroupRename, uid));
        }
        theme::menu_button(ui, t!("Color"), |ui| {
            for choice in GroupColor::ALL {
                if color_row(ui, choice, tr(choice.name()), choice == group.color) {
                    action = Some(TabAction::Color(group.id, choice));
                }
            }
        });
        if ui.button(short(Command::TabGroupFold)).clicked() {
            action = Some(TabAction::Fold(group.id));
        }
        ui.separator();
        for cmd in [Command::TabGroupUngroup, Command::TabGroupClose] {
            if ui.button(short(cmd)).clicked() {
                action = Some(TabAction::Run(cmd, uid));
            }
        }
    });
    action
}

/// A menu's row with a color's dot before the name: never the color alone.
fn color_row(ui: &mut egui::Ui, of: GroupColor, name: &str, chosen: bool) -> bool {
    let dot = egui::RichText::new("●").color(color(of));
    ui.add(egui::Button::new((dot, name)).selected(chosen)).clicked()
}

impl CodeApp {
    /// Does something to the tabs that may move them, with the same one in front after.
    pub(crate) fn with_tabs<R>(
        &mut self,
        change: impl FnOnce(
            &mut coiman_core::editor::tab_groups::TabGroups,
            &mut Vec<coiman_core::editor::document::Document>,
        ) -> R,
    ) -> R {
        let front = self.docs.get(self.active).map(|d| d.uid);
        let done = change(&mut self.tab_groups, &mut self.docs);
        if let Some(i) = self.docs.iter().position(|d| Some(d.uid) == front) {
            self.active = i;
        }
        done
    }

    /// Once the saved tabs are all back: their groups as they should be.
    pub(crate) fn tidy_tab_groups(&mut self) {
        self.with_tabs(|groups, docs| groups.tidy(docs));
    }

    pub(crate) fn tab_action(&mut self, ctx: &egui::Context, action: TabAction) {
        match action {
            TabAction::Run(Command::CloseTab, uid) => {
                if let Some(i) = self.docs.iter().position(|d| d.uid == uid) {
                    self.request_close_tab(i);
                }
            }
            TabAction::Run(cmd, uid) => self.tab_group_command(ctx, cmd, uid),
            TabAction::Add(uid, id) => self.with_tabs(|groups, docs| groups.add(docs, uid, id)),
            TabAction::Color(id, color) => {
                if let Some(group) = self.tab_groups.get_mut(id) {
                    group.color = color;
                }
            }
            TabAction::Fold(id) => self.fold_tab_group(id),
        }
    }

    pub(crate) fn fold_tab_group(&mut self, id: u32) {
        if let Some(group) = self.tab_groups.get_mut(id) {
            group.collapsed = !group.collapsed;
        }
    }

    /// One of the Tabs commands, for the tab in front.
    pub(crate) fn tab_group_command_in_front(&mut self, ctx: &egui::Context, cmd: Command) {
        match self.docs.get(self.active).map(|d| d.uid) {
            Some(uid) => self.tab_group_command(ctx, cmd, uid),
            None => self.status = Some(t!("Open a file first").to_owned()),
        }
    }

    fn tab_group_command(&mut self, _ctx: &egui::Context, cmd: Command, uid: u64) {
        let group = self.docs.iter().find(|d| d.uid == uid).and_then(|d| d.tab_group);
        let name_prompt = t!("The group's name, or none, then Enter");
        match (cmd, group) {
            (Command::TabGroupNew, _) => {
                self.group_asked = Some(uid);
                self.palette.show_input(InputKind::TabGroupNew, "", name_prompt);
            }
            (Command::TabGroupAdd, _) => {
                let others = self.tab_groups.list.iter().filter(|g| Some(g.id) != group);
                let names: Vec<String> = others.map(|g| called(g).to_owned()).collect();
                if names.is_empty() {
                    return self.tab_group_command(_ctx, Command::TabGroupNew, uid);
                }
                self.group_asked = Some(uid);
                self.palette.show_picker(PickerKind::TabGroup, names, "", t!("Select the group to add this tab to"));
            }
            (_, None) => self.status = Some(t!("This tab isn't in a group").to_owned()),
            (Command::TabGroupLeave, _) => self.with_tabs(|groups, docs| groups.leave(docs, uid)),
            (Command::TabGroupRename, Some(id)) => {
                let name = self.tab_groups.get(id).map(|g| g.name.clone()).unwrap_or_default();
                self.group_asked = Some(uid);
                self.palette.show_input(InputKind::TabGroupRename, &name, name_prompt);
            }
            (Command::TabGroupFold, Some(id)) => self.fold_tab_group(id),
            (Command::TabGroupUngroup, Some(id)) => self.tab_groups.ungroup(&mut self.docs, id),
            (Command::TabGroupClose, Some(id)) => {
                self.closing_tabs = self.docs.iter().filter(|d| d.tab_group == Some(id)).map(|d| d.uid).collect();
                self.close_next_tabs();
            }
            _ => {}
        }
    }

    pub(crate) fn tab_group_named(&mut self, new: bool, name: &str) {
        let Some(uid) = self.group_asked.take() else { return };
        if new {
            self.with_tabs(|groups, docs| groups.create(docs, uid, name));
        } else if let Some(id) = self.docs.iter().find(|d| d.uid == uid).and_then(|d| d.tab_group)
            && let Some(group) = self.tab_groups.get_mut(id)
        {
            group.name = name.trim().to_owned();
        }
    }

    pub(crate) fn tab_group_picked(&mut self, label: &str) {
        let Some(uid) = self.group_asked.take() else { return };
        let own = self.docs.iter().find(|d| d.uid == uid).and_then(|d| d.tab_group);
        let picked = self.tab_groups.list.iter().find(|g| Some(g.id) != own && called(g) == label).map(|g| g.id);
        if let Some(id) = picked {
            self.with_tabs(|groups, docs| groups.add(docs, uid, id));
        }
    }

    /// Closes the tabs of a group being closed, stopping at one with unsaved changes to ask.
    pub(crate) fn close_next_tabs(&mut self) {
        if self.closing_tabs.is_empty() {
            return;
        }
        while self.pending_close.is_none()
            && let Some(uid) = self.closing_tabs.pop_front()
        {
            if let Some(i) = self.docs.iter().position(|d| d.uid == uid) {
                self.request_close_tab(i);
                if matches!(self.pending_close, Some(PendingClose::Tab(_))) {
                    // Seen while it's asked about.
                    self.hide_view_tabs();
                    self.active = i;
                }
            }
        }
    }

    /// Follows a group being dragged by its name: past the middle of what's next to it, a tab
    /// or another group, they change places.
    pub(crate) fn drag_tab_group(&mut self, ui: &egui::Ui, id: u32, tabs: &[Rect], names: &[(u32, Rect)], bar: Rect) {
        let Some(p) = ui.input(|i| i.pointer.latest_pos()) else { return };
        if !ui.input(|i| i.pointer.primary_down()) {
            self.group_drag = None;
            return;
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if !bar.y_range().contains(p.y) {
            return;
        }
        // A group's room in the bar: its name and the tabs of it in sight.
        let room = |id: u32| {
            let name = names.iter().find(|n| n.0 == id)?.1;
            let own = span(&self.docs, id)?;
            Some(tabs.get(own)?.iter().fold(name, |all, r| all.union(*r)))
        };
        let beside = |i: usize| {
            let doc = self.docs.get(i)?;
            match doc.tab_group {
                Some(other) => room(other),
                None => tabs.get(i).copied(),
            }
        };
        let (Some(own), Some(at)) = (span(&self.docs, id), room(id)) else { return };
        let passes = |r: Rect| match at.y_range().contains(p.y) && r.y_range().contains(p.y) {
            true if r.center().x > at.center().x => p.x > r.center().x,
            true => p.x < r.center().x,
            // In another row of tabs.
            false => r.contains(p),
        };
        if beside(own.end).is_some_and(passes) {
            self.with_tabs(|groups, docs| groups.step_group(docs, id, true));
        } else if own.start > 0 && beside(own.start - 1).is_some_and(passes) {
            self.with_tabs(|groups, docs| groups.step_group(docs, id, false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Screen {
        ctx: egui::Context,
        app: CodeApp,
        root: std::path::PathBuf,
        texts: Vec<(String, Rect)>,
    }

    impl Screen {
        /// Files `a.rs` to `d.rs` open, the last in front.
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("coiman-tab-groups-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let ctx = egui::Context::default();
            let mut app = CodeApp::new(None, &ctx);
            theme::set_islands(&ctx, false);
            theme::set_dock(false);
            app.docs.clear();
            app.sidebar_visible = false;
            for file in ["a.rs", "b.rs", "c.rs", "d.rs"] {
                std::fs::write(root.join(file), "fn main() {}\n").unwrap();
                app.open_file(&root.join(file));
            }
            let mut screen = Self { ctx, app, root, texts: Vec::new() };
            screen.frames(6, Vec::new());
            screen
        }

        fn frames(&mut self, count: usize, mut events: Vec<egui::Event>) {
            for _ in 0..count {
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                    events: std::mem::take(&mut events),
                    ..Default::default()
                };
                let mut output = self.ctx.run_ui(raw, |ui| self.app.draw_frame(ui));
                let texts = output.shapes.iter().filter_map(|s| match &s.shape {
                    egui::epaint::Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect())),
                    _ => None,
                });
                let texts: Vec<_> = texts.collect();
                if !texts.is_empty() {
                    self.texts = texts;
                }
                output.textures_delta.clear();
            }
        }

        /// A text in the tab bar.
        fn find(&self, text: &str) -> Option<Rect> {
            self.texts.iter().find(|t| t.0 == text && (25.0..180.0).contains(&t.1.center().y)).map(|t| t.1)
        }

        fn at(&self, text: &str) -> egui::Pos2 {
            self.find(text).unwrap_or_else(|| panic!("{text} in {:?}", self.texts)).center()
        }

        fn press(&mut self, pos: egui::Pos2, pressed: bool) {
            let button = egui::PointerButton::Primary;
            let event = egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
            self.frames(1, vec![egui::Event::PointerMoved(pos), event]);
        }

        fn order(&self) -> String {
            let tab = |d: &coiman_core::editor::document::Document| {
                format!(
                    "{}{}",
                    d.title().trim_end_matches(".rs"),
                    d.tab_group.map(|g| g.to_string()).unwrap_or_default()
                )
            };
            self.app.docs.iter().map(tab).collect::<Vec<_>>().join(" ")
        }

        /// Puts `a` and `b` in a group called "api".
        fn group(&mut self) -> u32 {
            let (a, b) = (self.app.docs[0].uid, self.app.docs[1].uid);
            self.app.group_asked = Some(a);
            self.app.tab_group_named(true, "api");
            let id = self.app.tab_groups.list[0].id;
            self.app.tab_action(&self.ctx.clone(), TabAction::Add(b, id));
            self.frames(3, Vec::new());
            id
        }
    }

    impl Drop for Screen {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// What tests open and save stays out of the recent list and session of whoever runs them.
    #[test]
    fn tests_have_a_config_folder_of_their_own() {
        let screen = Screen::new("config");
        let dir = coiman_core::settings::config_dir().unwrap();
        assert!(dir.starts_with(std::env::temp_dir()), "{}", dir.display());
        assert_eq!(screen.order(), "a b c d");
    }

    #[test]
    fn more_tabs_than_fit_scroll_shrink_or_take_more_rows() {
        drop(Screen::new("fit-warm"));
        let mut screen = Screen::new("fit");
        let names: Vec<String> = (10..22).map(|n| format!("quite_long_name_{n}.rs")).collect();
        for name in &names {
            std::fs::write(screen.root.join(name), "").unwrap();
            let path = screen.root.join(name);
            screen.app.open_file(&path);
        }
        let in_sight = |s: &Screen, name: &str| s.find(name).is_some_and(|r| r.left() > 0.0 && r.right() < 1200.0);

        // Scrolling: the file in front is brought into sight, last or first.
        screen.frames(40, Vec::new());
        assert!(in_sight(&screen, "quite_long_name_21.rs") && !in_sight(&screen, "a.rs"), "{:?}", screen.texts);
        screen.app.active = 0;
        screen.frames(40, Vec::new());
        assert!(in_sight(&screen, "a.rs") && !in_sight(&screen, "quite_long_name_21.rs"), "{:?}", screen.texts);

        // Narrower: every one, in one row.
        screen.app.settings.workbench.tabs_fit = "shrink".to_owned();
        screen.frames(20, Vec::new());
        let row = screen.at("a.rs").y;
        for name in &names {
            assert!(in_sight(&screen, name), "{name} in {:?}", screen.texts);
            assert!((screen.at(name).y - row).abs() < 3.0);
        }

        // More rows: every name whole, and dragging reaches another row.
        screen.app.settings.workbench.tabs_fit = "rows".to_owned();
        screen.frames(20, Vec::new());
        let wide = screen.find("quite_long_name_10.rs").unwrap().width();
        assert!(wide > 100.0, "whole: {wide}");
        assert!(names.iter().take(12).all(|n| in_sight(&screen, n)), "{:?}", screen.texts);
        let (from, to) = (screen.at("a.rs"), screen.at("quite_long_name_19.rs"));
        assert!(to.y > from.y + 20.0);
        screen.press(from, true);
        screen.frames(1, vec![egui::Event::PointerMoved(from + egui::vec2(12.0, 0.0))]);
        screen.frames(60, vec![egui::Event::PointerMoved(to)]);
        screen.press(to, false);
        screen.frames(3, Vec::new());
        let at = screen.app.docs.iter().position(|d| d.title() == "a.rs").unwrap();
        assert!(at > 8, "{}", screen.order());
    }

    #[test]
    fn a_click_on_the_name_folds_the_group_and_back() {
        // The first app made on a thread paints no text (its fonts come later): one to warm up.
        drop(Screen::new("fold-warm"));
        let mut screen = Screen::new("fold");
        screen.group();
        assert!(screen.at("api").x < screen.at("a.rs").x, "the name is before its tabs");
        assert_eq!(screen.app.docs[screen.app.active].title(), "d.rs", "the tab in front stays there");
        let name = screen.at("api");
        screen.press(name, true);
        screen.press(name, false);
        screen.frames(3, Vec::new());
        assert!(screen.app.tab_groups.list[0].collapsed);
        assert!(screen.find("a.rs").is_none() && screen.find("b.rs").is_none(), "{:?}", screen.texts);
        // The tab in front is in sight even so.
        screen.app.active = 1;
        screen.frames(3, Vec::new());
        assert!(screen.find("a.rs").is_none() && screen.find("b.rs").is_some());
        let name = screen.at("api  2");
        screen.frames(60, Vec::new());
        screen.press(name, true);
        screen.press(name, false);
        screen.frames(3, Vec::new());
        assert!(screen.find("a.rs").is_some());
    }

    #[test]
    fn a_group_and_a_tab_are_dragged_along_the_bar() {
        drop(Screen::new("drag-warm"));
        let mut screen = Screen::new("drag");
        let id = screen.group();
        assert_eq!(screen.order(), format!("a{id} b{id} c d"));
        let drag = |screen: &mut Screen, from: &str, to: egui::Pos2| {
            let start = screen.at(from);
            screen.press(start, true);
            for step in 1..=12 {
                let pos = start + (to - start) * (step as f32 / 12.0);
                screen.frames(1, vec![egui::Event::PointerMoved(pos)]);
            }
            screen.press(to, false);
            screen.frames(20, Vec::new());
        };
        // The group by its name, past both others.
        let end = screen.at("d.rs") + egui::vec2(30.0, 0.0);
        drag(&mut screen, "api", end);
        assert_eq!(screen.order(), format!("c d a{id} b{id}"));
        // A tab in among the group's.
        let between = screen.at("a.rs");
        drag(&mut screen, "d.rs", between);
        assert_eq!(screen.order(), format!("c a{id} d{id} b{id}"));
        assert!(screen.app.tab_drag.is_none() && screen.app.group_drag.is_none());
    }

    #[test]
    fn closing_a_group_asks_for_unsaved_tabs_and_stops_at_cancel() {
        let mut screen = Screen::new("close");
        let id = screen.group();
        screen.app.docs[1].buffer.insert("changed");
        let uid = screen.app.docs[0].uid;
        screen.app.tab_action(&screen.ctx.clone(), TabAction::Run(Command::TabGroupClose, uid));
        assert_eq!(screen.order(), format!("b{id} c d"));
        assert!(matches!(screen.app.pending_close, Some(PendingClose::Tab(0))));
        assert_eq!(screen.app.active, 0, "the one asked about is seen");
        // Saved or not, closing it ends the group.
        screen.app.pending_close = None;
        screen.app.close_tab(0);
        assert!(screen.app.tab_groups.list.is_empty());
    }
}
