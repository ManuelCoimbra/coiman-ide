//! Integrated terminal: tabs of shells running in pseudo-terminals (ConPTY on
//! Windows), drawn as a character grid with colors, cursor, selection and
//! scrollback. The panel can also move into its own window.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use coiman_core::editor::emoji;
use coiman_core::launch::dbgout::{Entry, Parser};
use coiman_core::terminal::paste;
use coiman_core::terminal::pty::alacritty_terminal::grid::{Dimensions, Scroll};
use coiman_core::terminal::pty::alacritty_terminal::index::{Column, Line, Point, Side};
use coiman_core::terminal::pty::alacritty_terminal::selection::{Selection, SelectionType};
use coiman_core::terminal::pty::alacritty_terminal::term::TermMode;
use coiman_core::terminal::pty::alacritty_terminal::term::cell::Flags;
use coiman_core::terminal::pty::alacritty_terminal::term::color::Colors;
use coiman_core::terminal::pty::alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};
use coiman_core::terminal::pty::{Notice, Session, Size, default_shell};
use coiman_core::terminal::termfind::{self, Row};
use egui::{Color32, Event, EventFilter, FontId, Key, Modifiers, Pos2, Rect, Sense, Stroke, Vec2};

use crate::ui::theme;

const SCROLLBAR: f32 = 10.0;
/// Extra space in the terminal's top bar so its contents line up with the terminal text.
pub(crate) const HEADER_SIDE_PAD: f32 = 14.0;
/// Seconds between finding again while output arrives.
const SEARCH_REFRESH: f64 = 0.3;
/// Matches kept at most.
const SEARCH_LIMIT: usize = 5000;

/// VS Code's default ANSI colors (Dark+): black, red, green, yellow, blue,
/// magenta, cyan, white, then the bright variants.
const ANSI: [(u8, u8, u8); 16] = [
    (0x00, 0x00, 0x00),
    (0xCD, 0x31, 0x31),
    (0x0D, 0xBC, 0x79),
    (0xE5, 0xE5, 0x10),
    (0x24, 0x72, 0xC8),
    (0xBC, 0x3F, 0xBC),
    (0x11, 0xA8, 0xCD),
    (0xE5, 0xE5, 0xE5),
    (0x66, 0x66, 0x66),
    (0xF1, 0x4C, 0x4C),
    (0x23, 0xD1, 0x8B),
    (0xF5, 0xF5, 0x43),
    (0x3B, 0x8E, 0xEA),
    (0xD6, 0x70, 0xD6),
    (0x29, 0xB8, 0xDB),
    (0xE5, 0xE5, 0xE5),
];

struct Tab {
    id: u64,
    session: Session,
    /// Title set by the program (OSC 0/2), if any.
    title: Option<String>,
    /// Scroll wheel movement not yet turned into whole lines.
    scroll_rest: f32,
    /// A finger pressed the text; a long press made it select instead of scroll.
    finger_down: bool,
    finger_selects: bool,
    /// How fast the text glides on after a finger let go, in points a second.
    fling: f32,
    /// A run configuration: the tab stays open after the program ends.
    task: bool,
    /// Set when the program ended (with its exit code, if known).
    exited: Option<Option<u32>>,
    /// Read this tab's output for problems.
    scan: Option<Scan>,
    /// The pointer button held while the program asked for mouse reporting.
    mouse_button: Option<egui::PointerButton>,
    started: std::time::Instant,
    /// The folder it started in: where its output's relative file names are looked up.
    cwd: PathBuf,
    /// The shell's command line, for a shell (not a program run in a tab).
    command: Option<String>,
    /// Command lines sent: the row each started on (as [`Terminals::output_mark`] counts) and
    /// its text, so they keep their colors.
    sent: Vec<(i64, String)>,
}

/// How to look for problems in a tab's output.
struct Scan {
    cwd: PathBuf,
    matcher: Option<coiman_core::launch::matchers::Regex>,
    /// The program ended and its output has been read for the last time.
    done: bool,
}

/// One tab's output, ready to look through.
pub struct ScanOutput<'a> {
    pub id: u64,
    pub cwd: &'a Path,
    pub matcher: Option<&'a coiman_core::launch::matchers::Regex>,
    pub lines: Vec<String>,
    /// The program has ended.
    pub ended: bool,
    /// The tab's name: a run configuration's, or the program's.
    pub title: String,
    /// How it ended, when it has: its exit code if known.
    pub exit: Option<u32>,
    /// Seconds since it started.
    pub seconds: f32,
}

impl Tab {
    /// "1: powershell": a title that is a program path shows just its name.
    fn label(&self, index: usize) -> String {
        let title = self.title.as_deref().unwrap_or(&self.session.name);
        let program = !title.contains(' ') || title.to_lowercase().ends_with(".exe");
        let title = if title.contains(['\\', '/']) && program {
            Path::new(title).file_stem().map_or(title.to_owned(), |s| s.to_string_lossy().into_owned())
        } else {
            title.to_owned()
        };
        let short: String = title.chars().take(24).collect();
        let ellipsis = if short.len() < title.len() { "…" } else { "" };
        let status = match self.exited {
            Some(Some(code)) => format!(" (exit {code})"),
            Some(None) => " (ended)".to_owned(),
            None => String::new(),
        };
        format!("{}: {short}{ellipsis}{status}", index + 1)
    }

    fn focus_id(&self) -> egui::Id {
        egui::Id::unique(("terminal", self.id))
    }
}

/// A program to run in its own terminal tab.
pub struct Task<'a> {
    pub title: &'a str,
    pub program: &'a str,
    pub args: &'a [String],
    pub env: &'a [(String, String)],
    pub cwd: &'a Path,
    /// Read its output for problems: `Some(None)` by the built-in patterns.
    pub scan: Option<Option<coiman_core::launch::matchers::Regex>>,
}

/// What the terminal header asks the app to do.
pub enum Action {
    New,
    /// A new terminal beside the active one, or back to one.
    Split,
    /// A new terminal with this profile.
    NewWith(coiman_core::terminal::profiles::Profile),
    Kill,
    Detach,
    Attach,
}

pub struct Terminals {
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    cwd: PathBuf,
    pub focus_requested: bool,
    /// A program was started to run (Run, a task): when its tab takes the focus, the port is
    /// told as if it was tapped, so a phone's keyboard types into it and not into the editor.
    keyboard_for_run: bool,
    /// The terminal shown beside the active one, by id.
    split: Option<u64>,
    /// Shells offered by the ▾ beside +: found and the user's.
    pub profiles: Vec<coiman_core::terminal::profiles::Profile>,
    /// A file and place (1-based line and column) Ctrl+clicked in the output, for the app
    /// to open.
    pub open_request: Option<(PathBuf, u32, u32)>,
    /// Shown in its own window instead of the bottom panel.
    pub detached: bool,
    search: Option<Search>,
    /// Commands sent with Enter in a shell, for extensions; caught only while
    /// `catch_commands` is set (an extension listens).
    pub entered: Vec<LineAtCursor>,
    pub catch_commands: bool,
    /// Ctrl+Space in a shell, for extensions; taken from the shell only while `suggest_key`
    /// is set.
    pub suggest: Option<LineAtCursor>,
    pub suggest_key: bool,
    /// Color command lines the shell leaves plain.
    pub highlight: bool,
    /// Files dropped on a terminal from the Explorer, to type the paths of.
    pub dropped: Option<(u64, Vec<PathBuf>)>,
    /// Ask before risky pastes, and the one being asked about, for its tab.
    pub ask_paste: bool,
    held_paste: Option<(u64, String, paste::Risk)>,
}

/// The command line being typed in a shell, as the screen shows it.
pub struct LineAtCursor {
    pub tab: u64,
    /// What comes after the prompt, up to the cursor.
    pub typed: String,
    /// The folder the prompt names, else the one the shell started in.
    pub dir: PathBuf,
    /// Below the cursor, on the screen.
    pub at: Pos2,
}

/// Find in the terminal: the bar's state and what it found.
#[derive(Default)]
struct Search {
    query: String,
    match_case: bool,
    focus: bool,
    /// Each match's cells, as (line, column), top to bottom.
    matches: Vec<Vec<(i32, usize)>>,
    current: usize,
    /// What `matches` was worked out for: query, case, tab.
    made_for: Option<(String, bool, u64)>,
    next_refresh: f64,
    reveal: bool,
}

impl Terminals {
    pub fn new(cwd: PathBuf) -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            cwd,
            focus_requested: false,
            keyboard_for_run: false,
            split: None,
            profiles: Vec::new(),
            open_request: None,
            detached: false,
            search: None,
            entered: Vec::new(),
            catch_commands: false,
            suggest: None,
            suggest_key: false,
            highlight: true,
            dropped: None,
            ask_paste: true,
            held_paste: None,
        }
    }

    /// The command line in the active shell, when it shows a prompt.
    pub fn line_at_cursor(&self) -> Option<LineAtCursor> {
        let tab = self.tabs.get(self.active).filter(|t| !t.task && t.exited.is_none())?;
        line_at_cursor(tab, None)
    }

    /// Shows the find bar, ready for typing.
    pub fn open_search(&mut self) {
        self.search.get_or_insert_default().focus = true;
    }

    /// Folder new terminals start in.
    pub fn set_cwd(&mut self, cwd: &Path) {
        self.cwd = cwd.to_path_buf();
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// Starts a new shell (`shell` empty: the platform default) and shows it.
    pub fn new_tab(
        &mut self,
        ctx: &egui::Context,
        shell: &str,
        env: &[(String, String)],
        scrollback: usize,
        title: Option<String>,
    ) -> Result<(), String> {
        let cwd = self.cwd.clone();
        self.new_tab_in(ctx, shell, env, scrollback, title, &cwd)
    }

    /// Like [`Terminals::new_tab`], in folder `cwd`.
    pub fn new_tab_in(
        &mut self,
        ctx: &egui::Context,
        shell: &str,
        env: &[(String, String)],
        scrollback: usize,
        title: Option<String>,
        cwd: &Path,
    ) -> Result<(), String> {
        let shell = if shell.trim().is_empty() { default_shell() } else { shell.to_owned() };
        let ctx = ctx.clone();
        let size = Size { columns: 80, lines: 24 };
        let session = Session::spawn(&shell, cwd, env, size, scrollback, move || ctx.request_repaint())?;
        self.push(session, title, false, cwd.to_path_buf(), Some(shell));
        Ok(())
    }

    /// Runs a program (a run configuration) in a new tab named after it.
    /// The tab stays open after it ends so its output can be read.
    pub fn run_task(&mut self, ctx: &egui::Context, task: Task, scrollback: usize) -> Result<(), String> {
        let ctx = ctx.clone();
        let size = Size { columns: 80, lines: 24 };
        let session = Session::spawn_args(task.program, task.args, task.cwd, task.env, size, scrollback, move || {
            ctx.request_repaint()
        })?;
        let scan = task.scan.map(|matcher| Scan { cwd: task.cwd.to_path_buf(), matcher, done: false });
        self.push(session, Some(task.title.to_owned()), true, task.cwd.to_path_buf(), None);
        if let Some(tab) = self.tabs.last_mut() {
            tab.scan = scan;
        }
        self.keyboard_for_run = true;
        Ok(())
    }

    /// The running tab with this title.
    pub fn running_tab(&self, title: &str) -> Option<u64> {
        self.tabs.iter().find(|t| t.exited.is_none() && t.title.as_deref() == Some(title)).map(|t| t.id)
    }

    /// Types into a tab as if at the keyboard.
    pub fn type_into(&self, id: u64, text: &str) {
        if let Some(tab) = self.tabs.iter().find(|t| t.id == id) {
            tab.session.write(text.as_bytes());
        }
    }

    pub fn show_tab(&mut self, id: u64) {
        if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
            self.active = i;
        }
    }

    /// Where a tab's output has got to, for [`Self::output_since`].
    pub fn output_mark(&self, id: u64) -> i64 {
        let Some(tab) = self.tabs.iter().find(|t| t.id == id) else { return 0 };
        let term = tab.session.term();
        let grid = term.grid();
        grid.history_size() as i64 + i64::from(grid.cursor.point.line.0)
    }

    /// The lines a tab has printed since `mark`, or `None` if it's gone.
    pub fn output_since(&self, id: u64, mark: i64) -> Option<Vec<String>> {
        let tab = self.tabs.iter().find(|t| t.id == id)?;
        let (history, cursor) = {
            let term = tab.session.term();
            let grid = term.grid();
            (grid.history_size() as i64, i64::from(grid.cursor.point.line.0))
        };
        let mut lines = Vec::new();
        let mut row = (mark - history) as i32;
        while i64::from(row) <= cursor {
            let (_, text) = logical_line(&tab.session, row);
            let columns = tab.session.term().grid().columns().max(1);
            row += (text.chars().count().saturating_sub(1) / columns) as i32 + 1;
            lines.push(text.trim_end().to_owned());
        }
        Some(lines)
    }

    /// Closes finished tabs whose title starts with `prefix`.
    pub fn close_finished(&mut self, prefix: &str) {
        let keep = |t: &Tab| !(t.exited.is_some() && t.title.as_deref().is_some_and(|n| n.starts_with(prefix)));
        self.tabs.retain(keep);
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
    }

    /// Closes the finished tab with exactly this title, and no other.
    pub fn close_finished_named(&mut self, title: &str) {
        let keep = |t: &Tab| !(t.exited.is_some() && t.title.as_deref() == Some(title));
        self.tabs.retain(keep);
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
    }

    /// Ends the tab with this title, running or not. Says whether there was one.
    pub fn stop_named(&mut self, title: &str) -> bool {
        let before = self.tabs.len();
        self.tabs.retain(|t| t.title.as_deref() != Some(title));
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
        self.tabs.len() != before
    }

    fn push(&mut self, session: Session, title: Option<String>, task: bool, cwd: PathBuf, command: Option<String>) {
        self.tabs.push(Tab {
            cwd,
            command,
            id: self.next_id,
            session,
            title,
            scroll_rest: 0.0,
            finger_down: false,
            finger_selects: false,
            fling: 0.0,
            task,
            exited: None,
            scan: None,
            mouse_button: None,
            started: std::time::Instant::now(),
            sent: Vec::new(),
        });
        self.next_id += 1;
        self.active = self.tabs.len() - 1;
        self.focus_requested = true;
    }

    pub fn kill_active(&mut self) {
        if self.active < self.tabs.len() {
            self.tabs.remove(self.active);
            self.active = self.active.min(self.tabs.len().saturating_sub(1));
        }
    }

    /// Clears the screen and scrollback of the active terminal.
    pub fn clear_active(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.session.term().grid_mut().clear_history();
            // Ctrl+L: the shell redraws its prompt on a clean screen.
            tab.session.write(b"\x0c");
        }
    }

    /// Whether the active terminal has keyboard focus.
    pub fn has_focus(&self, ctx: &egui::Context) -> bool {
        self.tabs.get(self.active).is_some_and(|t| ctx.memory(|m| m.has_focus(t.focus_id())))
    }

    /// What `dbg!` printed in every tab, scrollback included. Only rows that can
    /// start an entry are read in full, so this stays cheap with long histories.
    pub fn dbg_entries(&self) -> Vec<Entry> {
        let mut found = Vec::new();
        for tab in &self.tabs {
            let term = tab.session.term();
            let grid = term.grid();
            let columns = grid.columns();
            let wraps = |line: i32| grid[Line(line)][Column(columns - 1)].flags.contains(Flags::WRAPLINE);
            let end = grid.screen_lines() as i32;
            let mut parser = Parser::default();
            let mut line = -(grid.history_size() as i32);
            while line < end {
                if !parser.in_value() && grid[Line(line)][Column(0)].c != '[' {
                    while wraps(line) && line + 1 < end {
                        line += 1;
                    }
                    line += 1;
                    continue;
                }
                let mut text = String::new();
                loop {
                    let row = &grid[Line(line)];
                    let cells = (0..columns).map(|c| &row[Column(c)]);
                    let shown = cells
                        .filter(|c| !c.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER));
                    text.extend(shown.map(|c| if c.c == '\0' { ' ' } else { c.c }));
                    if !wraps(line) || line + 1 >= end {
                        break;
                    }
                    line += 1;
                }
                parser.feed(text.trim_end());
                line += 1;
            }
            found.extend(parser.finish());
        }
        found
    }

    /// Tabs whose output may have changed since the last call, and which tabs
    /// have output to look through at all.
    pub fn scan_outputs(&mut self) -> (Vec<ScanOutput<'_>>, Vec<u64>) {
        let live = self.tabs.iter().filter(|t| t.scan.is_some()).map(|t| t.id).collect();
        let mut outputs = Vec::new();
        for tab in &mut self.tabs {
            let ended = tab.exited.is_some();
            let Some(scan) = tab.scan.as_mut().filter(|s| !s.done) else { continue };
            scan.done = ended;
            let lines = output_lines(&tab.session);
            let title = tab.title.clone().unwrap_or_else(|| tab.session.name.clone());
            let (exit, seconds) = (tab.exited.flatten(), tab.started.elapsed().as_secs_f32());
            let Some(scan) = tab.scan.as_ref() else { continue };
            outputs.push(ScanOutput {
                id: tab.id,
                cwd: &scan.cwd,
                matcher: scan.matcher.as_ref(),
                lines,
                ended,
                title,
                exit,
                seconds,
            });
        }
        (outputs, live)
    }

    /// Handles what the sessions reported. Returns true if the last terminal
    /// just closed (its shell exited).
    pub fn pump(&mut self, ctx: &egui::Context) -> bool {
        let before = self.tabs.len();
        for tab in &mut self.tabs {
            for notice in tab.session.poll() {
                match notice {
                    // A task keeps its configuration's name.
                    Notice::Title(t) if !tab.task => tab.title = Some(t),
                    Notice::ResetTitle if !tab.task => tab.title = None,
                    Notice::Clipboard(text) => ctx.copy_text(text),
                    Notice::Exited(code) => tab.exited = Some(code),
                    _ => {}
                }
            }
        }
        // Like VS Code, a terminal closes when its shell exits.
        let active_id = self.tabs.get(self.active).map(|t| t.id);
        let typing = self.has_focus(ctx);
        self.tabs.retain(|t| t.task || !t.session.has_exited());
        // Typing goes on in the one that comes in its place.
        self.focus_requested |= typing && !self.tabs.iter().any(|t| Some(t.id) == active_id);
        self.active = active_id.and_then(|id| self.tabs.iter().position(|t| t.id == id)).unwrap_or(0);
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
        before > 0 && self.tabs.is_empty()
    }

    /// Terminal tabs and buttons, for the right side of the panel header.
    pub fn header(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut action = None;
        let small = |s: &str| egui::RichText::new(s).small();
        if self.detached {
            if ui
                .small_button(small(t!("Move to Panel")))
                .on_hover_text(t!("Move the terminal back into the panel"))
                .clicked()
            {
                action = Some(Action::Attach);
            }
        // Android gives an app one window.
        } else if !cfg!(target_os = "android")
            && ui
                .small_button(small(t!("Pop Out")))
                .on_hover_text(t!("Move the terminal into its own window"))
                .clicked()
        {
            action = Some(Action::Detach);
        }
        if ui.small_button(small(t!("Kill"))).on_hover_text(t!("Kill the active terminal")).clicked() {
            action = Some(Action::Kill);
        }
        if crate::ui::icons::button(ui, crate::ui::icons::Icon::Search, t!("Find (Ctrl+F)")).clicked() {
            self.open_search();
        }
        let (icon, tip) = if self.split.is_some() {
            (crate::ui::icons::Icon::Restore, t!("Show One Terminal"))
        } else {
            (crate::ui::icons::Icon::SplitRight, t!("Split Terminal (Ctrl+Shift+5)"))
        };
        if crate::ui::icons::button(ui, icon, tip).clicked() {
            action = Some(Action::Split);
        }
        // Right to left: the ▾ of profiles, then the + it belongs to.
        let more = crate::ui::icons::button(ui, crate::ui::icons::Icon::ChevronDown, t!("New Terminal With Profile"));
        egui::Popup::menu(&more).layout(crate::ui::theme::menu_order()).show(|ui| {
            for profile in &self.profiles {
                if ui.button(&profile.name).on_hover_text(&profile.command).clicked() {
                    action = Some(Action::NewWith(profile.clone()));
                }
            }
        });
        if crate::ui::icons::button(ui, crate::ui::icons::Icon::Plus, t!("New Terminal (Ctrl+Shift+`)")).clicked() {
            action = Some(Action::New);
        }
        // Right-to-left layout: list tabs last-first so they read left to right.
        for i in (0..self.tabs.len()).rev() {
            let selected = i == self.active || self.split == Some(self.tabs[i].id);
            if ui.selectable_label(selected, small(&self.tabs[i].label(i))).clicked() {
                self.active = i;
                self.focus_requested = true;
            }
        }
        action
    }

    /// Draws the active terminal in all remaining space and handles its input.
    pub fn body(&mut self, ui: &mut egui::Ui, font_size: f32) {
        let focus_requested = std::mem::take(&mut self.focus_requested);
        if self.tabs.is_empty() {
            ui.label(
                egui::RichText::new(t!("No terminal is running. Press + to start one."))
                    .color(theme::colors().text_dim),
            );
            return;
        }
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        // Split: the active terminal and the other beside it, the older on the left.
        let other = self.split.and_then(|id| self.tabs.iter().position(|t| t.id == id)).filter(|&i| i != self.active);
        if self.split.is_some() && other.is_none() {
            self.split = None;
        }
        match other {
            Some(other) => {
                let (left, right) = if other < self.active { (other, self.active) } else { (self.active, other) };
                let half = (rect.width() - SPLIT_GAP) / 2.0;
                let a = Rect::from_min_size(rect.min, egui::vec2(half, rect.height()));
                let b = Rect::from_min_max(Pos2::new(a.right() + SPLIT_GAP, rect.top()), rect.max);
                let x = a.right() + SPLIT_GAP / 2.0;
                ui.painter().vline(x, rect.y_range(), Stroke::new(1.0, theme::colors().border));
                self.pane(ui, left, a, font_size, focus_requested && left == self.active, true);
                self.pane(ui, right, b, font_size, focus_requested && right == self.active, true);
            }
            None => self.pane(ui, self.active, rect, font_size, focus_requested, false),
        }
    }

    /// Asks about a risky paste.
    pub fn paste_prompt(&mut self, ctx: &egui::Context) {
        let Some((tab, text, risk)) = &self.held_paste else { return };
        let mut choice = None;
        egui::Window::new(t!("Paste this?"))
            .id(egui::Id::unique("terminal_paste"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(640.0);
                if risk.lines > 0 {
                    ui.label(tn!(
                        "{n} line runs as soon as it is pasted.",
                        "{n} lines run as soon as it is pasted.",
                        risk.lines
                    ));
                }
                if risk.hidden > 0 {
                    ui.colored_label(
                        theme::colors().modified,
                        t!("Characters that don't show, written out below: {n}.", n = risk.hidden),
                    );
                }
                egui::ScrollArea::both().max_height(260.0).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(paste::shown(text, 40)).monospace()).extend());
                });
                ui.horizontal(|ui| {
                    if ui.button(t!("Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        choice = Some(None);
                    }
                    if risk.hidden > 0 && ui.button(t!("Paste Without Them")).clicked() {
                        choice = Some(Some(paste::without_hidden(text)));
                    }
                    if ui.button(t!("Paste")).clicked() {
                        choice = Some(Some(text.clone()));
                    }
                });
            });
        let Some(choice) = choice else { return };
        if let Some(text) = choice
            && let Some(tab) = self.tabs.iter().find(|t| t.id == *tab)
        {
            send_paste(&tab.session, &text);
        }
        self.held_paste = None;
        self.focus_requested = true;
    }

    /// One terminal drawn in `rect`, taking its keys when focused. In a split, a click on it
    /// makes it the active one.
    fn pane(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        rect: Rect,
        font_size: f32,
        focus_requested: bool,
        split: bool,
    ) {
        let keyboard_for_run = focus_requested && std::mem::take(&mut self.keyboard_for_run);
        let Some(tab) = self.tabs.get_mut(index) else { return };
        let id = tab.focus_id();
        let response = ui.interact(rect, id, Sense::click_and_drag());
        // A finger that scrolls doesn't bring the phone's keyboard up.
        let finger = ui.input(|i| i.any_touches());
        if focus_requested || response.clicked() || (response.drag_started() && !finger) {
            response.request_focus();
            if !focus_requested || keyboard_for_run {
                crate::hooks::text_tapped();
            }
        }
        let focused = response.has_focus();
        if focused && index != self.active {
            self.active = index;
        }
        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true },
                );
            });
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        // Files dropped here are typed as their paths, from the Explorer or another program.
        super::os_files::spot(ui.ctx(), rect, super::os_files::Spot::Terminal(tab.id));
        if let Some(files) = response.dnd_release_payload::<super::explorer::DraggedFiles>() {
            self.dropped = Some((tab.id, files.0.clone()));
        }

        let font = FontId::monospace(font_size);
        let row_h = ui.fonts_mut(|f| f.row_height(&font));
        let char_w = ui.fonts_mut(|f| f.glyph_width(&font, '0'));
        // Same space on both sides: the scrollbar's strip counts on the left too, or the
        // text sits closer to the left edge than to the right one.
        const SIDE_PAD: f32 = 4.0;
        let text_rect = Rect::from_min_max(
            rect.min + Vec2::new(SIDE_PAD + SCROLLBAR, 0.0),
            Pos2::new(rect.right() - SIDE_PAD - SCROLLBAR, rect.bottom()),
        );
        let columns = ((text_rect.width() / char_w).floor() as usize).max(2);
        let lines = ((text_rect.height() / row_h).floor() as usize).max(1);
        tab.session.resize(Size { columns, lines });

        let grid = Grid { rect: text_rect, char_w, row_h };
        if focused {
            if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
                self.search.get_or_insert_default().focus = true;
            }
            if self.suggest_key && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Space)) {
                self.suggest = line_at_cursor(tab, Some(&grid));
            }
            let enter = ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.is_none());
            if enter && self.highlight {
                keep_sent(tab);
            }
            if enter
                && self.catch_commands
                && !tab.task
                && !tab.session.term().mode().contains(TermMode::ALT_SCREEN)
                && let Some(line) = line_at_cursor(tab, None)
                && !line.typed.trim().is_empty()
            {
                self.entered.push(line);
            }
            if let Some((text, risk)) = handle_keys(ui, &tab.session, self.ask_paste) {
                self.held_paste = Some((tab.id, text, risk));
            }
        }
        let project = self.cwd.clone();
        if let Some(open) = handle_mouse(ui, tab, &response, &grid, &project) {
            self.open_request = Some(open);
        }
        let parts = if self.highlight { command_colors(tab) } else { HashMap::new() };
        paint(ui, &tab.session, &grid, &font, focused, rect, &parts);
        if focused {
            publish_selection(ui, id, &tab.session);
            publish_ime(ui, &tab.session, &grid, rect);
        }
        underline_link(ui, tab, &response, &grid, &project);
        // In a split the one with the keyboard is marked.
        if split && focused {
            ui.painter().rect_stroke(
                rect,
                2.0,
                Stroke::new(1.0, theme::colors().accent.gamma_multiply(0.6)),
                egui::StrokeKind::Inside,
            );
        }
        if index == self.active
            && let Some(search) = &mut self.search
            && !search_bar(ui, tab, search, &grid, rect)
        {
            self.search = None;
            self.focus_requested = true;
        }
    }

    /// Starts showing the newest terminal beside the one that was active: a split.
    pub fn split_with_previous(&mut self, previous: usize) {
        if let Some(tab) = self.tabs.get(previous)
            && previous != self.active
        {
            self.split = Some(tab.id);
        }
    }

    /// The shells still running, to start again next time.
    pub fn saved(&self) -> coiman_core::project::session::SavedTerminals {
        use coiman_core::project::session::{SavedShell, SavedTerminals};
        let shells: Vec<(usize, SavedShell)> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| t.exited.is_none())
            .filter_map(|(i, t)| {
                let command = t.command.clone()?;
                Some((i, SavedShell { command, cwd: t.cwd.clone(), title: t.title.clone() }))
            })
            .collect();
        let position = |index: usize| shells.iter().position(|(i, _)| *i == index);
        let split = self.split.and_then(|id| self.tabs.iter().position(|t| t.id == id)).and_then(position);
        SavedTerminals {
            active: position(self.active).unwrap_or(0),
            split,
            shells: shells.into_iter().map(|(_, s)| s).collect(),
        }
    }

    /// Makes the `active`-th terminal active and shows the `split`-th beside it, after
    /// starting saved shells.
    pub fn arrange(&mut self, active: usize, split: Option<usize>) {
        if active < self.tabs.len() {
            self.active = active;
        }
        self.split = split.filter(|&s| s != self.active).and_then(|s| self.tabs.get(s)).map(|t| t.id);
    }

    /// Which terminal is active, by position.
    pub fn active_index(&self) -> usize {
        self.active
    }

    /// Shows one terminal again.
    pub fn unsplit(&mut self) {
        self.split = None;
    }

    pub fn is_split(&self) -> bool {
        self.split.is_some()
    }
}

/// Space between two terminals side by side.
const SPLIT_GAP: f32 = 9.0;

/// Screen geometry of the character grid.
struct Grid {
    rect: Rect,
    char_w: f32,
    row_h: f32,
}

impl Grid {
    /// Grid cell (and which half of it) under a screen position.
    fn point_at(&self, p: Pos2, display_offset: usize, size: Size) -> (Point, Side) {
        let x = ((p.x - self.rect.left()) / self.char_w).max(0.0);
        let col = (x.floor() as usize).min(size.columns - 1);
        let row = (((p.y - self.rect.top()) / self.row_h).floor().max(0.0) as usize).min(size.lines - 1);
        let side = if x.fract() < 0.5 { Side::Left } else { Side::Right };
        (Point::new(Line(row as i32 - display_offset as i32), Column(col)), side)
    }
}

/// Rows of a tab's output looked through for problems, newest kept.
const SCANNED_ROWS: i32 = 5000;

/// The text of the logical line that row `line` belongs to, joining wrapped
/// rows, with the first row it starts on.
fn logical_line(session: &Session, line: i32) -> (i32, String) {
    let term = session.term();
    let grid = term.grid();
    let columns = grid.columns();
    let top = -(grid.history_size() as i32);
    let end = grid.screen_lines() as i32;
    let wraps = |row: i32| grid[Line(row)][Column(columns - 1)].flags.contains(Flags::WRAPLINE);
    let mut start = line;
    while start > top && wraps(start - 1) {
        start -= 1;
    }
    let mut text = String::new();
    let mut row = start;
    loop {
        let cells = (0..columns).map(|c| &grid[Line(row)][Column(c)]);
        let shown = cells.filter(|c| !c.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER));
        text.extend(shown.map(|c| if c.c == '\0' { ' ' } else { c.c }));
        if !wraps(row) || row + 1 >= end {
            break;
        }
        row += 1;
    }
    (start, text)
}

/// The text on the cursor's line up to the cursor (a wrapped line taken whole).
fn before_cursor(session: &Session) -> (String, i32, usize) {
    let (line, col, columns) = {
        let term = session.term();
        let c = term.grid().cursor.point;
        (c.line.0, c.column.0, term.grid().columns())
    };
    let (start, text) = logical_line(session, line);
    let offset = (line - start) as usize * columns + col;
    (text.chars().take(offset).collect(), line, col)
}

/// What is typed after a shell's prompt, if one shows on the cursor's line.
fn line_at_cursor(tab: &Tab, grid: Option<&Grid>) -> Option<LineAtCursor> {
    use coiman_core::terminal::history::{prompt_dir, strip_prompt};
    let (text, line, col) = before_cursor(&tab.session);
    let (prompt, typed) = strip_prompt(&text)?;
    let home = std::env::home_dir();
    let dir = prompt_dir(&prompt, home.as_deref()).filter(|d| d.is_dir()).unwrap_or_else(|| tab.cwd.clone());
    let at =
        grid.map_or(Pos2::ZERO, |g| g.rect.min + Vec2::new(col as f32 * g.char_w, (line.max(0) + 1) as f32 * g.row_h));
    Some(LineAtCursor { tab: tab.id, typed, dir, at })
}

/// Command lines whose colors are kept, per terminal.
const SENT_LIMIT: usize = 200;

/// Remembers the command line about to be sent, for its colors.
fn keep_sent(tab: &mut Tab) {
    let Some((row, text)) = typed_row(tab) else { return };
    let at = tab.session.term().grid().history_size() as i64 + i64::from(row);
    tab.sent.retain(|(a, _)| *a != at);
    tab.sent.push((at, text));
    if tab.sent.len() > SENT_LIMIT {
        tab.sent.remove(0);
    }
}

/// The row the line at the cursor starts on and its text, in a shell not running a program
/// of the whole screen.
fn typed_row(tab: &Tab) -> Option<(i32, String)> {
    if tab.task || tab.exited.is_some() {
        return None;
    }
    let cursor = {
        let term = tab.session.term();
        if term.mode().contains(TermMode::ALT_SCREEN) {
            return None;
        }
        term.grid().cursor.point.line.0
    };
    let (row, text) = logical_line(&tab.session, cursor);
    Some((row, text.trim_end().to_owned()))
}

/// The colors of the command lines in view, by cell: the one being typed, and those sent whose
/// rows still show them.
fn command_colors(tab: &Tab) -> HashMap<(i32, usize), Color32> {
    let mut found = HashMap::new();
    let Some((typed, _)) = typed_row(tab) else { return found };
    let (history, screen, offset) = {
        let term = tab.session.term();
        let grid = term.grid();
        (grid.history_size() as i64, grid.screen_lines() as i64, grid.display_offset() as i64)
    };
    color_line(&tab.session, typed, None, &mut found);
    for (at, text) in &tab.sent {
        let row = at - history;
        // In view, or a wrapped line reaching into it.
        if row >= -history && row > -offset - screen && row < screen - offset && row != i64::from(typed) {
            color_line(&tab.session, row as i32, Some(text), &mut found);
        }
    }
    found
}

/// Adds the colors of the command on the line starting on `row`: none when the line isn't
/// `expected`, has no shell's prompt, or the shell colors it itself.
fn color_line(session: &Session, row: i32, expected: Option<&str>, found: &mut HashMap<(i32, usize), Color32>) {
    use coiman_core::terminal::highlight::{command_at, spans};
    let (start, text) = logical_line(session, row);
    let text = text.trim_end();
    if start != row || expected.is_some_and(|e| e != text) {
        return;
    }
    let Some((from, shell)) = command_at(text) else { return };
    let command: String = text.chars().skip(from).collect();
    if command.trim().is_empty() {
        return;
    }
    // Each character's cell, and whether the shell left it plain.
    let term = session.term();
    let grid = term.grid();
    let wanted = text.chars().count();
    let mut cells = Vec::new();
    let mut line = row;
    while cells.len() < wanted && line < grid.screen_lines() as i32 {
        for c in 0..grid.columns() {
            let cell = &grid[Line(line)][Column(c)];
            if !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                let plain = cell.fg == Color::Named(NamedColor::Foreground)
                    && !cell.flags.intersects(Flags::DIM | Flags::INVERSE | Flags::HIDDEN);
                cells.push(((line, c), plain || cell.c == ' ' || cell.c == '\0'));
            }
        }
        line += 1;
    }
    if cells.iter().take(wanted).skip(from).any(|(_, plain)| !plain) {
        return;
    }
    let theme = theme::current();
    for span in spans(&command, shell) {
        let Some((color, _)) = theme::capture_style(&theme, span.part.capture()) else { continue };
        for (at, _) in cells.iter().take(from + span.end).skip(from + span.start) {
            found.insert(*at, theme::c32(color));
        }
    }
}

/// A tab's text as the program printed it, one string per line.
fn output_lines(session: &Session) -> Vec<String> {
    let (top, end, columns) = {
        let term = session.term();
        let grid = term.grid();
        (-(grid.history_size() as i32), grid.screen_lines() as i32, grid.columns())
    };
    let mut lines = Vec::new();
    let mut row = top.max(end - SCANNED_ROWS);
    while row < end {
        let (_, text) = logical_line(session, row);
        // Each row of a wrapped line holds `columns` characters or fewer.
        row += (text.chars().count().saturating_sub(1) / columns.max(1)) as i32 + 1;
        lines.push(text.trim_end().to_owned());
    }
    lines
}

/// All the terminal's text, scrollback included, as searchable rows.
fn searchable_rows(session: &Session) -> (Vec<Row>, i32) {
    let term = session.term();
    let grid = term.grid();
    let top = -(grid.history_size() as i32);
    let columns = grid.columns();
    let rows = (top..grid.screen_lines() as i32)
        .map(|line| {
            let row = &grid[Line(line)];
            let mut chars: Vec<(char, usize)> = (0..columns)
                .map(|c| &row[Column(c)])
                .enumerate()
                .filter(|(_, cell)| !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER))
                .map(|(c, cell)| (if cell.c == '\0' { ' ' } else { cell.c }, c))
                .collect();
            let wraps = row[Column(columns - 1)].flags.contains(Flags::WRAPLINE);
            if !wraps {
                while chars.last().is_some_and(|c| c.0 == ' ') {
                    chars.pop();
                }
            }
            Row { chars, wraps }
        })
        .collect();
    (rows, top)
}

/// Finds again when the query changed, and now and then as output arrives.
fn refresh_search(ui: &egui::Ui, tab: &Tab, search: &mut Search) {
    let now = ui.input(|i| i.time);
    let wanted = (search.query.clone(), search.match_case, tab.id);
    let changed = search.made_for.as_ref() != Some(&wanted);
    if !changed && now < search.next_refresh {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(search.next_refresh - now));
        return;
    }
    search.next_refresh = now + SEARCH_REFRESH;
    let (rows, top) = searchable_rows(&tab.session);
    search.matches = termfind::find(&rows, &search.query, search.match_case, SEARCH_LIMIT)
        .into_iter()
        .map(|m| m.into_iter().map(|(row, col)| (row as i32 + top, col)).collect())
        .collect();
    if changed {
        // Start from the latest output.
        search.current = search.matches.len().saturating_sub(1);
        search.reveal = true;
    }
    search.current = search.current.min(search.matches.len().saturating_sub(1));
    search.made_for = Some(wanted);
}

/// Draws the find bar and the matches. Returns false when it should close.
fn search_bar(ui: &mut egui::Ui, tab: &Tab, search: &mut Search, grid: &Grid, rect: Rect) -> bool {
    refresh_search(ui, tab, search);
    let pal = theme::colors();
    if search.reveal {
        search.reveal = false;
        if let Some(&(line, _)) = search.matches.get(search.current).and_then(|m| m.first()) {
            let mut term = tab.session.term();
            let (offset, screen) = (term.grid().display_offset() as i32, term.grid().screen_lines() as i32);
            let visible = -offset <= line && line < screen - offset;
            if !visible {
                let target = (screen / 2 - line).clamp(0, term.grid().history_size() as i32);
                term.scroll_display(Scroll::Delta(target - offset));
            }
        }
    }
    let offset = tab.session.term().grid().display_offset() as i32;
    let painter = ui.painter_at(rect);
    for (i, found) in search.matches.iter().enumerate() {
        for &(line, col) in found {
            let row = line + offset;
            if row < 0 || row as f32 * grid.row_h > grid.rect.height() {
                continue;
            }
            let at = grid.rect.min + Vec2::new(col as f32 * grid.char_w, row as f32 * grid.row_h);
            let color = if i == search.current {
                Color32::from_rgba_unmultiplied(0xFF, 0x96, 0x32, 110)
            } else {
                Color32::from_rgba_unmultiplied(0xFF, 0xD7, 0x00, 60)
            };
            painter.rect_filled(Rect::from_min_size(at, Vec2::new(grid.char_w, grid.row_h)), 0.0, color);
        }
    }

    let mut keep = true;
    let width = 380.0_f32.min(rect.width() - 20.0);
    let bar = Rect::from_min_size(Pos2::new(rect.right() - width - 16.0, rect.top() + 2.0), Vec2::new(width, 28.0));
    let mut child =
        ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let mut step: Option<bool> = None;
    egui::Frame::new().fill(pal.sidebar_bg).inner_margin(4.0).corner_radius(4.0).show(&mut child, |ui| {
        ui.set_width(width - 8.0);
        ui.horizontal(|ui| {
            let edit = ui.add(egui::TextEdit::singleline(&mut search.query).hint_text(t!("Find")).desired_width(150.0));
            if std::mem::take(&mut search.focus) {
                edit.request_focus();
            }
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if enter {
                step = Some(!ui.input(|i| i.modifiers.shift));
                edit.request_focus();
            }
            if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                keep = false;
            }
            ui.toggle_value(&mut search.match_case, t!("Aa")).on_hover_text(t!("Match case"));
            let count = match search.matches.len() {
                0 if search.query.is_empty() => String::new(),
                0 => t!("No results").to_owned(),
                n => format!("{}/{n}", search.current + 1),
            };
            ui.label(egui::RichText::new(count).small().color(pal.text_dim));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(t!("Close")).clicked() {
                    keep = false;
                }
                if ui.small_button(t!("Next")).clicked() {
                    step = Some(true);
                }
                if ui.small_button(t!("Prev")).clicked() {
                    step = Some(false);
                }
            });
        });
    });
    let n = search.matches.len();
    if let Some(forward) = step.filter(|_| n > 0) {
        search.current = if forward { (search.current + 1) % n } else { (search.current + n - 1) % n };
        search.reveal = true;
    }
    keep
}

/// The bytes a key press sends to the program, or `None` if it sends nothing.
fn key_bytes(key: Key, mods: Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    let ctrl = mods.ctrl || mods.command;
    let modifier = 1 + u8::from(mods.shift) + 2 * u8::from(mods.alt) + 4 * u8::from(ctrl);
    let cursor_key = |letter: char| -> Vec<u8> {
        if modifier > 1 {
            format!("\x1b[1;{modifier}{letter}").into_bytes()
        } else if app_cursor {
            format!("\x1bO{letter}").into_bytes()
        } else {
            format!("\x1b[{letter}").into_bytes()
        }
    };
    let tilde = |n: u8| -> Vec<u8> {
        if modifier > 1 { format!("\x1b[{n};{modifier}~").into_bytes() } else { format!("\x1b[{n}~").into_bytes() }
    };
    let bytes = match key {
        Key::Enter => b"\r".to_vec(),
        Key::Backspace if ctrl => b"\x08".to_vec(),
        Key::Backspace => b"\x7f".to_vec(),
        Key::Tab if mods.shift => b"\x1b[Z".to_vec(),
        Key::Tab => b"\t".to_vec(),
        Key::Escape => b"\x1b".to_vec(),
        Key::ArrowUp => cursor_key('A'),
        Key::ArrowDown => cursor_key('B'),
        Key::ArrowRight => cursor_key('C'),
        Key::ArrowLeft => cursor_key('D'),
        Key::Home => cursor_key('H'),
        Key::End => cursor_key('F'),
        Key::Insert => tilde(2),
        Key::Delete => tilde(3),
        Key::PageUp => tilde(5),
        Key::PageDown => tilde(6),
        Key::F1 => b"\x1bOP".to_vec(),
        Key::F2 => b"\x1bOQ".to_vec(),
        Key::F3 => b"\x1bOR".to_vec(),
        Key::F4 => b"\x1bOS".to_vec(),
        Key::F5 => tilde(15),
        Key::F6 => tilde(17),
        Key::F7 => tilde(18),
        Key::F8 => tilde(19),
        Key::F9 => tilde(20),
        Key::F10 => tilde(21),
        Key::F11 => tilde(23),
        Key::F12 => tilde(24),
        Key::Space if ctrl => vec![0],
        Key::OpenBracket if ctrl => vec![0x1b],
        Key::Backslash if ctrl => vec![0x1c],
        Key::CloseBracket if ctrl => vec![0x1d],
        _ => {
            // Ctrl+letter: control characters (Ctrl+A = 1 …); Alt+letter: ESC prefix.
            let name = key.name();
            let letter = name.chars().next().filter(|c| name.len() == 1 && c.is_ascii_alphabetic())?;
            if ctrl {
                vec![letter.to_ascii_uppercase() as u8 - b'A' + 1]
            } else if mods.alt {
                let c = if mods.shift { letter.to_ascii_uppercase() } else { letter.to_ascii_lowercase() };
                vec![0x1b, c as u8]
            } else {
                return None;
            }
        }
    };
    // Alt+Enter, Alt+Backspace send ESC first, like xterm.
    if mods.alt && !ctrl && matches!(key, Key::Enter | Key::Backspace) {
        return Some([b"\x1b".as_slice(), &bytes].concat());
    }
    Some(bytes)
}

fn send_paste(session: &Session, text: &str) {
    let text = paste::clean(text);
    if session.term().mode().contains(TermMode::BRACKETED_PASTE) {
        session.write(format!("\x1b[200~{text}\x1b[201~").as_bytes());
    } else {
        session.write(text.as_bytes());
    }
}

/// Sends this frame's keys; returns a paste to ask about first.
fn handle_keys(ui: &mut egui::Ui, session: &Session, ask_paste: bool) -> Option<(String, paste::Risk)> {
    let mut held = None;
    let events = ui.input(|i| i.events.clone());
    let mode = *session.term().mode();
    let mut sent = false;
    let mut alt_text = false;
    for event in events {
        match event {
            Event::Text(text) if !alt_text => {
                session.write(text.as_bytes());
                sent = true;
            }
            // What an input method (or a phone's keyboard) composed.
            Event::Ime(egui::ImeEvent::Commit(text)) if !text.is_empty() => {
                session.write(text.as_bytes());
                sent = true;
            }
            Event::Paste(text) => {
                // A program of the whole screen takes it as text to edit.
                let waits = mode.intersects(TermMode::BRACKETED_PASTE | TermMode::ALT_SCREEN);
                match paste::risk(&text, waits).filter(|_| ask_paste) {
                    Some(risk) => held = Some((text, risk)),
                    None => {
                        send_paste(session, &text);
                        sent = true;
                    }
                }
            }
            // Ctrl+C copies when text is selected, otherwise interrupts.
            Event::Copy => {
                let selected = session.term().selection_to_string().filter(|s| !s.is_empty());
                match selected {
                    Some(text) => {
                        ui.ctx().copy_text(text);
                        session.term().selection = None;
                    }
                    None => {
                        session.write(b"\x03");
                        sent = true;
                    }
                }
            }
            Event::Cut => {
                session.write(b"\x18");
                sent = true;
            }
            Event::Key { key, pressed: true, modifiers, .. } => {
                let ctrl = modifiers.ctrl || modifiers.command;
                // Copy/cut/paste arrive as their own events.
                if ctrl && matches!(key, Key::C | Key::X | Key::V) || modifiers.shift && key == Key::Insert {
                    continue;
                }
                if modifiers.shift && matches!(key, Key::PageUp | Key::PageDown) {
                    let mut term = session.term();
                    term.scroll_display(if key == Key::PageUp { Scroll::PageUp } else { Scroll::PageDown });
                    continue;
                }
                if let Some(bytes) = key_bytes(key, modifiers, mode.contains(TermMode::APP_CURSOR)) {
                    session.write(&bytes);
                    sent = true;
                    // Alt+letter may also produce a text event; it was already sent.
                    alt_text |= modifiers.alt && !ctrl;
                }
            }
            _ => {}
        }
    }
    if sent {
        let mut term = session.term();
        term.scroll_display(Scroll::Bottom);
        term.selection = None;
    }
    held
}

/// The 1-based screen cell under `p`, clamped to the terminal.
fn mouse_cell(grid: &Grid, p: Pos2, size: Size) -> (u16, u16) {
    let col = ((p.x - grid.rect.left()) / grid.char_w).floor() as i32 + 1;
    let row = ((p.y - grid.rect.top()) / grid.row_h).floor() as i32 + 1;
    (col.clamp(1, size.columns as i32) as u16, row.clamp(1, size.lines as i32) as u16)
}

/// The X10 modifier bits (shift, meta, ctrl).
fn mouse_mods(mods: Modifiers) -> u8 {
    let mut bits = 0;
    if mods.shift {
        bits |= 4;
    }
    if mods.alt {
        bits |= 8;
    }
    if mods.ctrl || mods.command {
        bits |= 16;
    }
    bits
}

/// The X10 mouse button byte, with the modifier bits.
fn mouse_code(button: egui::PointerButton, mods: Modifiers) -> u8 {
    let base = match button {
        egui::PointerButton::Primary => 0,
        egui::PointerButton::Middle => 1,
        egui::PointerButton::Secondary => 2,
        egui::PointerButton::Extra1 => 8,
        egui::PointerButton::Extra2 => 9,
    };
    base | mouse_mods(mods)
}

fn mouse_sequence(code: u8, col: u16, row: u16, pressed: bool, motion: bool, mode: TermMode) -> Option<Vec<u8>> {
    if !mode.intersects(TermMode::MOUSE_MODE) {
        return None;
    }
    let code = code | if motion { 32 } else { 0 };
    if mode.contains(TermMode::SGR_MOUSE) {
        let end = if pressed { 'M' } else { 'm' };
        return Some(format!("\x1b[<{code};{col};{row}{end}").into_bytes());
    }
    if mode.contains(TermMode::UTF8_MOUSE) {
        let code = if pressed { code } else { 3 };
        let mut out = String::from("\x1b[");
        for n in [u32::from(code), u32::from(col), u32::from(row)] {
            out.push(char::from_u32(n).unwrap_or('?'));
            out.push(';');
        }
        out.pop();
        out.push('M');
        return Some(out.into_bytes());
    }
    let code = if pressed { code } else { 3 };
    Some(format!("\x1b[{code};{col};{row}M").into_bytes())
}

/// Forwards the pointer to a program that asked for mouse reporting.
fn send_mouse_events(ui: &mut egui::Ui, tab: &mut Tab, grid: &Grid, size: Size, mode: TermMode) {
    let events = ui.input(|i| i.events.clone());
    for event in events {
        match event {
            Event::PointerButton { pos, button, pressed, modifiers } => {
                if pressed {
                    if !grid.rect.contains(pos) {
                        continue;
                    }
                    let (col, row) = mouse_cell(grid, pos, size);
                    if let Some(bytes) = mouse_sequence(mouse_code(button, modifiers), col, row, true, false, mode) {
                        tab.session.write(&bytes);
                        tab.mouse_button = Some(button);
                    }
                } else {
                    let button = tab.mouse_button.take().unwrap_or(button);
                    let (col, row) = mouse_cell(grid, pos, size);
                    if let Some(bytes) = mouse_sequence(mouse_code(button, modifiers), col, row, false, false, mode) {
                        tab.session.write(&bytes);
                    }
                }
            }
            Event::PointerMoved(pos) => {
                let inside = grid.rect.contains(pos);
                let mods = ui.input(|i| i.modifiers);
                let (col, row) = mouse_cell(grid, pos, size);
                if let Some(button) = tab.mouse_button {
                    if (mode.contains(TermMode::MOUSE_DRAG) || mode.contains(TermMode::MOUSE_MOTION))
                        && let Some(bytes) = mouse_sequence(mouse_code(button, mods), col, row, true, true, mode)
                    {
                        tab.session.write(&bytes);
                    }
                } else if inside
                    && mode.contains(TermMode::MOUSE_MOTION)
                    && let Some(bytes) = mouse_sequence(3, col, row, true, true, mode)
                {
                    tab.session.write(&bytes);
                }
            }
            Event::MouseWheel { delta, modifiers, .. } => {
                let Some(pos) = ui.input(|i| i.pointer.hover_pos()) else { continue };
                if !grid.rect.contains(pos) || delta.y == 0.0 {
                    continue;
                }
                let (col, row) = mouse_cell(grid, pos, size);
                let wheel = if delta.y > 0.0 { 64 } else { 65 };
                if let Some(bytes) = mouse_sequence(wheel | mouse_mods(modifiers), col, row, true, false, mode) {
                    tab.session.write(&bytes);
                }
                ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
            }
            _ => {}
        }
    }
}

/// A file named in the output, as a path that exists: absolute, or from the tab's folder or
/// the project's.
fn existing_file(file: &str, tab_cwd: &Path, project: &Path) -> Option<PathBuf> {
    let path = Path::new(file);
    // A remote folder's mirror: paths there stand for files here.
    let remote =
        coiman_core::project::remote_folder::RemoteFolder::of_mirror(project).and_then(|r| r.local_path(project, file));
    let candidates = if let Some(local) = remote {
        vec![local]
    } else if path.is_absolute() {
        vec![path.to_path_buf()]
    } else {
        vec![tab_cwd.join(path), project.join(path)]
    };
    candidates.into_iter().find(|p| p.is_file())
}

/// The file reference under the pointer, with Ctrl held: its place on screen (line, first
/// and last column of the logical line) and where it leads.
fn link_under(ui: &egui::Ui, tab: &Tab, grid: &Grid, project: &Path) -> Option<(i32, usize, usize, PathBuf, u32, u32)> {
    if !ui.input(|i| i.modifiers.command) {
        return None;
    }
    let p = ui.input(|i| i.pointer.hover_pos())?;
    if !grid.rect.contains(p) {
        return None;
    }
    let size = tab.session.size();
    let offset = tab.session.term().grid().display_offset();
    let (point, _) = grid.point_at(p, offset, size);
    let (start, text) = logical_line(&tab.session, point.line.0);
    let col = (point.line.0 - start) as usize * size.columns + point.column.0;
    let found = coiman_core::launch::matchers::file_ref_at(&text, col)?;
    let path = existing_file(&found.file, &tab.cwd, project)?;
    Some((start, found.start, found.end, path, found.line, found.col))
}

/// Underlines the file reference under the pointer while Ctrl is held, with a hand.
fn underline_link(ui: &mut egui::Ui, tab: &Tab, response: &egui::Response, grid: &Grid, project: &Path) {
    if !response.hovered() {
        return;
    }
    let Some((start, from, to, ..)) = link_under(ui, tab, grid, project) else { return };
    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    let size = tab.session.size();
    let offset = tab.session.term().grid().display_offset() as i32;
    let color = theme::colors().accent;
    for c in from..to {
        let row = start + (c / size.columns) as i32 + offset;
        let x = grid.rect.left() + (c % size.columns) as f32 * grid.char_w;
        let y = grid.rect.top() + (row as f32 + 1.0) * grid.row_h - 1.0;
        ui.painter().line_segment([Pos2::new(x, y), Pos2::new(x + grid.char_w, y)], Stroke::new(1.0, color));
    }
}

/// How far a finger moves the terminal's text this frame, gliding on after it lets go.
fn finger_scroll(ui: &egui::Ui, tab: &mut Tab, response: &egui::Response) -> f32 {
    let (finger, pressed, speed, dt) =
        ui.input(|i| (i.any_touches(), i.pointer.primary_pressed(), i.pointer.velocity().y, i.stable_dt));
    if pressed {
        tab.fling = 0.0;
        tab.finger_selects = false;
        tab.finger_down = finger && response.contains_pointer();
    }
    if tab.finger_down && !tab.finger_selects {
        if response.drag_stopped() {
            tab.fling = speed;
        } else if response.dragged() {
            return response.drag_delta().y;
        }
    }
    if tab.fling == 0.0 {
        return 0.0;
    }
    let moved = tab.fling * dt;
    tab.fling = super::touch::slow_down(Vec2::new(0.0, tab.fling), dt).y;
    ui.ctx().request_repaint();
    moved
}

/// Returns a file and place to open when one was Ctrl+clicked.
fn handle_mouse(
    ui: &mut egui::Ui,
    tab: &mut Tab,
    response: &egui::Response,
    grid: &Grid,
    project: &Path,
) -> Option<(PathBuf, u32, u32)> {
    super::mouse::mark(ui, super::mouse::Place::Terminal, response.rect);
    let size = tab.session.size();
    let mode = *tab.session.term().mode();
    if !mode.intersects(TermMode::MOUSE_MODE) {
        tab.mouse_button = None;
    }
    // A program that asked for mouse reporting gets the pointer, not a selection.
    // Shift still selects, as in xterm, unless a reported drag is already running.
    let shift_selects = ui.input(|i| i.modifiers.shift) && tab.mouse_button.is_none();
    if mode.intersects(TermMode::MOUSE_MODE) && !shift_selects {
        send_mouse_events(ui, tab, grid, size, mode);
        return None;
    }
    // Wheel: scroll back through history, or send arrow keys to full-screen
    // programs (less, vim) that use the alternate screen.
    let by_finger = finger_scroll(ui, tab, response);
    if response.hovered() || by_finger != 0.0 {
        crate::ui::editor_view::ZoomPart::Terminal.mark_hovered(ui.ctx());
        let dy = ui.input(|i| i.smooth_scroll_delta.y) + by_finger;
        if dy != 0.0 {
            ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
            tab.scroll_rest += dy / grid.row_h;
            let lines = tab.scroll_rest.trunc() as i32;
            tab.scroll_rest -= lines as f32;
            if lines != 0 {
                let mode = *tab.session.term().mode();
                if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
                    let key = if lines > 0 { b"\x1b[A" } else { b"\x1b[B" };
                    for _ in 0..lines.unsigned_abs() {
                        tab.session.write(key);
                    }
                } else {
                    tab.session.term().scroll_display(Scroll::Delta(lines));
                }
            }
        }
    }

    let p = ui.input(|i| i.pointer.interact_pos())?;
    let offset = tab.session.term().grid().display_offset();
    let (point, side) = grid.point_at(p, offset, size);
    // Ctrl+click opens the web address or the file named under the pointer.
    if response.clicked() && ui.input(|i| i.modifiers.command) {
        let (start, text) = logical_line(&tab.session, point.line.0);
        let col = (point.line.0 - start) as usize * size.columns + point.column.0;
        if let Some(url) = coiman_core::launch::matchers::url_at(&text, col) {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            return None;
        }
        if let Some((.., path, line, column)) = link_under(ui, tab, grid, project) {
            return Some((path, line, column));
        }
    }
    if response.long_touched() {
        // A long press selects the word; the finger moving on takes in more.
        tab.finger_selects = true;
        tab.session.term().selection = Some(Selection::new(SelectionType::Semantic, point, side));
        return None;
    }
    if response.secondary_clicked() {
        // Right-click copies the selection, like Windows Terminal.
        let text = tab.session.term().selection_to_string().filter(|s| !s.is_empty());
        if let Some(text) = text {
            ui.ctx().copy_text(text);
            tab.session.term().selection = None;
        }
        return None;
    }
    let finger = ui.input(|i| i.any_touches());
    if finger && !tab.finger_selects && (response.drag_started() || response.dragged()) {
        return None;
    }
    let mut term = tab.session.term();
    if response.triple_clicked() {
        term.selection = Some(Selection::new(SelectionType::Lines, point, side));
    } else if response.double_clicked() {
        term.selection = Some(Selection::new(SelectionType::Semantic, point, side));
    } else if response.drag_started() && !finger {
        term.selection = Some(Selection::new(SelectionType::Simple, point, side));
    } else if response.dragged() {
        if let Some(sel) = &mut term.selection {
            sel.update(point, side);
        }
        if p.y < grid.rect.top() || p.y > grid.rect.bottom() {
            term.scroll_display(Scroll::Delta(if p.y < grid.rect.top() { 1 } else { -1 }));
            ui.ctx().request_repaint();
        }
    } else if response.clicked() {
        term.selection = None;
    }
    None
}

/// Resolves a cell color: the program's palette overrides, else the theme.
fn resolve(color: Color, colors: &Colors) -> Color32 {
    let pal = theme::colors();
    let rgb = |c: Rgb| Color32::from_rgb(c.r, c.g, c.b);
    match color {
        Color::Spec(c) => rgb(c),
        Color::Indexed(i) => colors[i as usize].map_or_else(|| indexed(i), rgb),
        Color::Named(n) => match colors[n as usize] {
            Some(c) => rgb(c),
            None => match n {
                NamedColor::Foreground | NamedColor::BrightForeground => pal.text,
                NamedColor::DimForeground => pal.text.gamma_multiply(0.7),
                NamedColor::Background => pal.editor_bg,
                NamedColor::Cursor => pal.cursor,
                n if (n as usize) < 16 => indexed(n as u8),
                // Dim colors.
                n => indexed((n as usize - NamedColor::DimBlack as usize) as u8).gamma_multiply(0.7),
            },
        },
    }
}

/// The theme's terminal has a light background.
fn on_light() -> bool {
    theme::colors().editor_bg.intensity() > 0.5
}

/// The xterm 256-color palette.
fn indexed(i: u8) -> Color32 {
    match i {
        0..16 => {
            let (r, g, b) = match i {
                // White text would not be seen on a light theme: grey, as other editors have it.
                7 if on_light() => (0x55, 0x55, 0x55),
                15 if on_light() => (0x76, 0x76, 0x76),
                _ => ANSI[i as usize],
            };
            crate::ui::signal::ansi(i, Color32::from_rgb(r, g, b))
        }
        16..232 => {
            let i = i - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color32::from_rgb(level(i / 36), level((i / 6) % 6), level(i % 6))
        }
        _ => {
            let v = 8 + (i - 232) * 10;
            Color32::from_rgb(v, v, v)
        }
    }
}

/// An emoji or a flag on the grid, of one character or several.
struct Picture {
    line: i32,
    col: usize,
    cells: usize,
    text: String,
    color: Color32,
}

impl Picture {
    /// Whether `c`, in the next cell, is a part of it: what follows a joiner, a skin tone, or
    /// a flag's second letter.
    fn goes_on_with(&self, c: char) -> bool {
        !c.is_ascii() && emoji::picture_len(self.text.chars().chain([c])) == self.text.chars().count() + 1
    }

    fn is_at(&self, (line, col): (i32, usize)) -> bool {
        self.line == line && (self.col..self.col + self.cells).contains(&col)
    }
}

/// Whether the cell with `c`, and `marks` that take no cell, starts a picture.
fn is_picture(c: char, marks: &[char], wide: bool) -> bool {
    emoji::is_flag_letter(c)
        || (emoji::is_emoji(c) && (wide || marks.contains(&'\u{FE0F}')))
        || (c.is_ascii() && marks.contains(&'\u{20E3}'))
}

fn paint(
    ui: &mut egui::Ui,
    session: &Session,
    grid: &Grid,
    font: &FontId,
    focused: bool,
    rect: Rect,
    parts: &HashMap<(i32, usize), Color32>,
) {
    let pal = theme::colors();
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, pal.editor_bg);
    let term = session.term();
    let content = term.renderable_content();
    let offset = content.display_offset;
    let colors = content.colors;
    let selection = content.selection;
    let origin = grid.rect.min;
    let cell_pos = |line: i32, col: usize| {
        Pos2::new(origin.x + col as f32 * grid.char_w, origin.y + (line + offset as i32) as f32 * grid.row_h)
    };
    let draw_text = |text: String, pos: Pos2, color: Color32, italic: bool| {
        let mut job = egui::text::LayoutJob::single_section(
            text,
            egui::TextFormat { font_id: font.clone(), color, italics: italic, ..Default::default() },
        );
        job.wrap.max_width = f32::INFINITY;
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        painter.galley(pos, galley, color);
    };

    // Emojis and flags, a picture of one character or more, in two cells. `free` is whether the
    // cell after it is: programs often count one for a sign such as a heart.
    let draw_picture = |picture: &Picture, free: bool| {
        let cells = if free { 2 } else { picture.cells.min(2) };
        let galley = ui.fonts_mut(|f| {
            let (font, _) = crate::ui::editor_view::fit_picture(&picture.text, font, grid.char_w * cells as f32, f);
            f.layout_no_wrap(picture.text.clone(), font, picture.color)
        });
        let down = (grid.row_h - galley.size().y) / 2.0;
        painter.galley(cell_pos(picture.line, picture.col) + Vec2::new(0.0, down), galley, picture.color);
    };
    // The one being read, which the next cells may add to.
    let mut picture: Option<Picture> = None;
    // The one that the cursor is on.
    let mut under_cursor: Option<Picture> = None;
    let cursor_at = (content.cursor.point.line.0, content.cursor.point.column.0);

    // Runs of same-styled ASCII text are drawn together; other characters
    // (wide, symbols) are placed one by one so the grid never drifts.
    let mut run = String::new();
    let mut run_start: Option<(i32, usize, Color32, bool)> = None;
    let flush = |run: &mut String, start: &mut Option<(i32, usize, Color32, bool)>| {
        if let Some((line, col, color, italic)) = start.take()
            && !run.is_empty()
        {
            draw_text(std::mem::take(run), cell_pos(line, col), color, italic);
        }
        run.clear();
    };

    for indexed_cell in content.display_iter {
        let point = indexed_cell.point;
        let cell = &indexed_cell.cell;
        if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
            continue;
        }
        let (mut fg, mut bg) = (resolve(cell.fg, colors), resolve(cell.bg, colors));
        if let Some(&part) = parts.get(&(point.line.0, point.column.0)) {
            fg = part;
        }
        if cell.flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut fg, &mut bg);
        }
        if cell.flags.contains(Flags::DIM) {
            fg = fg.gamma_multiply(0.7);
        }
        if cell.flags.contains(Flags::HIDDEN) {
            fg = bg;
        }
        let selected = selection.is_some_and(|s| s.contains(point));
        let wide = cell.flags.contains(Flags::WIDE_CHAR);
        let pos = cell_pos(point.line.0, point.column.0);
        let cell_rect = Rect::from_min_size(pos, Vec2::new(grid.char_w * if wide { 2.0 } else { 1.0 }, grid.row_h));
        if selected {
            painter.rect_filled(cell_rect, 0.0, pal.selection);
        } else if bg != pal.editor_bg {
            painter.rect_filled(cell_rect, 0.0, bg);
        }
        if cell.flags.contains(Flags::UNDERLINE) {
            painter.hline(cell_rect.x_range(), cell_rect.bottom() - 1.5, Stroke::new(1.0, fg));
        }
        if cell.flags.contains(Flags::STRIKEOUT) {
            painter.hline(cell_rect.x_range(), cell_rect.center().y, Stroke::new(1.0, fg));
        }

        let c = cell.c;
        let italic = cell.flags.contains(Flags::ITALIC);
        let plain = c.is_ascii() && !wide;
        let continues = run_start.is_some_and(|(line, col, color, it)| {
            line == point.line.0 && col + run.len() == point.column.0 && color == fg && it == italic
        });
        if !continues || !plain {
            flush(&mut run, &mut run_start);
        }
        let marks = cell.zerowidth().unwrap_or_default();
        let width = if wide { 2 } else { 1 };
        if let Some(mut before) = picture.take() {
            let next = before.line == point.line.0 && before.col + before.cells == point.column.0;
            if next && before.goes_on_with(c) {
                before.text.push(c);
                before.text.extend(marks);
                before.cells += width;
                picture = Some(before);
                continue;
            }
            draw_picture(&before, next && matches!(c, ' ' | '\0'));
            if before.is_at(cursor_at) {
                under_cursor = Some(before);
            }
        }
        if is_picture(c, marks, wide) {
            let text = std::iter::once(c).chain(marks.iter().copied()).collect();
            picture = Some(Picture { line: point.line.0, col: point.column.0, cells: width, text, color: fg });
            continue;
        }
        if c == ' ' || c == '\0' {
            continue;
        }
        if plain {
            if run_start.is_none() {
                run_start = Some((point.line.0, point.column.0, fg, italic));
            }
            run.push(c);
        } else {
            draw_text(c.to_string(), pos, fg, italic);
        }
    }
    flush(&mut run, &mut run_start);
    if let Some(last) = picture {
        draw_picture(&last, false);
        if last.is_at(cursor_at) {
            under_cursor = Some(last);
        }
    }

    // Cursor.
    let cursor = content.cursor;
    if content.mode.contains(TermMode::SHOW_CURSOR) && cursor.shape != CursorShape::Hidden {
        let pos = cell_pos(cursor.point.line.0, cursor.point.column.0);
        let cell = Rect::from_min_size(pos, Vec2::new(grid.char_w, grid.row_h));
        if grid.rect.intersects(cell) {
            let color = colors[NamedColor::Cursor as usize].map_or(pal.cursor, |c| Color32::from_rgb(c.r, c.g, c.b));
            match (cursor.shape, focused) {
                (CursorShape::Beam, _) => {
                    painter.rect_filled(Rect::from_min_size(pos, Vec2::new(2.0, grid.row_h)), 0.0, color);
                }
                (CursorShape::Underline, _) => {
                    let bar = Rect::from_min_size(Pos2::new(pos.x, cell.bottom() - 2.0), Vec2::new(grid.char_w, 2.0));
                    painter.rect_filled(bar, 0.0, color);
                }
                (CursorShape::Block, true) => {
                    painter.rect_filled(cell, 0.0, color);
                    let c = term.grid()[cursor.point].c;
                    if let Some(picture) = &under_cursor {
                        draw_picture(picture, false);
                    } else if c != ' ' && c != '\0' {
                        draw_text(c.to_string(), pos, pal.editor_bg, false);
                    }
                }
                _ => {
                    painter.rect_stroke(cell, 0.0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
                }
            }
        }
    }

    // Scrollbar thumb when there is history.
    let history = term.grid().history_size();
    if history > 0 {
        let screen = term.grid().screen_lines() as f32;
        let total = history as f32 + screen;
        let track = Rect::from_min_max(Pos2::new(rect.right() - SCROLLBAR, rect.top()), rect.max);
        let h = (screen / total * track.height()).max(20.0);
        let t = 1.0 - offset as f32 / history as f32;
        let top = track.top() + t * (track.height() - h);
        let thumb = Color32::from_rgba_unmultiplied(0x79, 0x79, 0x79, 0x66);
        let bar = Rect::from_min_size(Pos2::new(track.left() + 2.0, top), Vec2::new(SCROLLBAR - 4.0, h));
        painter.rect_filled(bar, 3.0, thumb);
    }
}

/// Removes the `\\?\` prefix that `canonicalize` adds on Windows.
pub fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => p,
    }
}

/// Where the terminal's cursor is, for an input method or a phone's keyboard to follow.
fn publish_ime(ui: &egui::Ui, session: &Session, grid: &Grid, rect: Rect) {
    let (line, column, offset) = {
        let term = session.term();
        let content = term.renderable_content();
        (content.cursor.point.line.0, content.cursor.point.column.0, content.display_offset)
    };
    let pos = Pos2::new(
        grid.rect.left() + column as f32 * grid.char_w,
        grid.rect.top() + (line + offset as i32) as f32 * grid.row_h,
    );
    let cursor_rect = Rect::from_min_size(pos, Vec2::new(grid.char_w, grid.row_h));
    let to_global = ui.ctx().layer_transform_to_global(ui.layer_id()).unwrap_or_default();
    ui.output_mut(|o| {
        o.ime = Some(egui::output::IMEOutput {
            purpose: egui::IMEPurpose::Terminal,
            rect: to_global * rect,
            cursor_rect: to_global * cursor_rect,
            should_interrupt_composition: false,
        });
    });
}

/// Whether the terminal has a selection, for a platform text bar (see `coiman_core::selection`):
/// the bar goes by the pointer, where a selection is made. On Android the bar also looks for a
/// `TextEdit`'s selection under the terminal's id, so a one-character stand-in is stored there.
fn publish_selection(ui: &egui::Ui, id: egui::Id, session: &Session) {
    let selected = session.term().selection.is_some();
    let at = ui.input(|i| i.pointer.interact_pos());
    coiman_core::selection::set(at.filter(|_| selected).map(|p| [p.x - 1.0, p.y - 10.0, p.x + 1.0, p.y + 10.0]));
    if cfg!(target_os = "android") {
        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        let end = usize::from(selected);
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(end),
        )));
        state.store(ui.ctx(), id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A paste given to a real shell's terminal, through the same frames the app draws.
    #[test]
    fn a_risky_paste_is_held() {
        let ctx = egui::Context::default();
        let mut t = Terminals::new(std::env::temp_dir());
        t.new_tab(&ctx, if cfg!(windows) { "cmd.exe" } else { "/bin/sh" }, &[], 100, None).unwrap();
        let frame = |t: &mut Terminals, events: Vec<Event>| {
            let screen = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0)));
            let input = egui::RawInput { events, screen_rect: screen, focused: true, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                t.body(ui, 14.0);
                t.paste_prompt(ui.ctx());
            });
            output.textures_delta.clear();
        };
        frame(&mut t, vec![]);
        frame(&mut t, vec![]);
        frame(&mut t, vec![Event::Paste("rem one".into())]);
        assert!(t.held_paste.is_none(), "one line waits for Enter");
        frame(&mut t, vec![Event::Paste("rem \u{202E}two".into())]);
        assert!(t.held_paste.as_ref().is_some_and(|h| h.2.hidden == 1));
        // Drawn, and given up with Escape.
        frame(&mut t, vec![]);
        let key = Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&mut t, vec![key]);
        assert!(t.held_paste.is_none());
        t.ask_paste = false;
        frame(&mut t, vec![Event::Paste("rem \u{202E}three".into())]);
        assert!(t.held_paste.is_none(), "not asked when turned off");
    }

    /// Issue #2: after Run, the phone's keyboard types into the program, so the port is told
    /// once, as for a tap; a shell opened by hand isn't, and nor are later frames.
    #[test]
    fn run_brings_up_the_keyboard_once() {
        let taps = || crate::hooks::taps::HERE.with(std::cell::Cell::get);
        let ctx = egui::Context::default();
        let mut t = Terminals::new(std::env::temp_dir());
        let frame = |t: &mut Terminals| {
            let screen = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0)));
            let input = egui::RawInput { screen_rect: screen, focused: true, ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| t.body(ui, 14.0));
            output.textures_delta.clear();
        };
        let shell = if cfg!(windows) { "cmd.exe" } else { "/bin/sh" };
        t.new_tab(&ctx, shell, &[], 100, None).unwrap();
        t.focus_requested = true;
        frame(&mut t);
        assert_eq!(taps(), 0, "a shell opened by hand waits for a tap");

        let args: Vec<String> =
            if cfg!(windows) { vec!["/c".into(), "pause".into()] } else { vec!["-c".into(), "read x".into()] };
        let cwd = std::env::temp_dir();
        let task = Task { title: "Run", program: shell, args: &args, env: &[], cwd: &cwd, scan: None };
        t.run_task(&ctx, task, 100).unwrap();
        t.focus_requested = true;
        frame(&mut t);
        assert_eq!(taps(), 1, "Run tells the port, as a tap would");
        t.focus_requested = true;
        frame(&mut t);
        frame(&mut t);
        assert_eq!(taps(), 1, "once");
    }

    #[test]
    fn keys_map_to_terminal_sequences() {
        let none = Modifiers::NONE;
        assert_eq!(key_bytes(Key::Enter, none, false).unwrap(), b"\r");
        assert_eq!(key_bytes(Key::ArrowUp, none, false).unwrap(), b"\x1b[A");
        assert_eq!(key_bytes(Key::ArrowUp, none, true).unwrap(), b"\x1bOA");
        assert_eq!(key_bytes(Key::ArrowLeft, Modifiers::CTRL, false).unwrap(), b"\x1b[1;5D");
        assert_eq!(key_bytes(Key::C, Modifiers::CTRL, false).unwrap(), vec![3]);
        assert_eq!(key_bytes(Key::B, Modifiers::ALT, false).unwrap(), vec![0x1b, b'b']);
        assert_eq!(key_bytes(Key::Delete, none, false).unwrap(), b"\x1b[3~");
        assert_eq!(key_bytes(Key::F5, none, false).unwrap(), b"\x1b[15~");
        assert!(key_bytes(Key::A, none, false).is_none());
    }

    #[test]
    fn mouse_reporting_matches_xterm() {
        let sgr = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        assert_eq!(mouse_sequence(0, 3, 5, true, false, sgr).unwrap(), b"\x1b[<0;3;5M");
        assert_eq!(mouse_sequence(0, 3, 5, false, false, sgr).unwrap(), b"\x1b[<0;3;5m");
        assert_eq!(mouse_sequence(0, 3, 5, true, true, sgr).unwrap(), b"\x1b[<32;3;5M");

        let plain = TermMode::MOUSE_REPORT_CLICK;
        assert_eq!(mouse_sequence(0, 3, 5, true, false, plain).unwrap(), b"\x1b[0;3;5M");
        assert_eq!(mouse_sequence(0, 3, 5, false, false, plain).unwrap(), b"\x1b[3;3;5M");

        let mods = Modifiers::SHIFT | Modifiers::ALT | Modifiers::CTRL;
        assert_eq!(mouse_code(egui::PointerButton::Primary, mods), 0b11100);
        assert_eq!(mouse_sequence(64, 3, 5, true, false, sgr).unwrap(), b"\x1b[<64;3;5M");
    }

    #[test]
    fn palette_covers_cube_and_grays() {
        assert_eq!(indexed(16), Color32::from_rgb(0, 0, 0));
        assert_eq!(indexed(231), Color32::from_rgb(255, 255, 255));
        assert_eq!(indexed(232), Color32::from_rgb(8, 8, 8));
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    /// The cells of a line make pictures the way the text does.
    #[test]
    fn cells_join_into_pictures() {
        let picture = |text: &str| Picture { line: 0, col: 0, cells: 2, text: text.to_owned(), color: Color32::WHITE };
        for (text, next) in [("👍", '🏽'), ("👩\u{200D}", '🚀'), ("👩🏽\u{200D}", '🚀'), ("🇵", '🇹')]
        {
            assert!(picture(text).goes_on_with(next), "{text} {next}");
        }
        for (text, next) in [("👍", '👍'), ("🇵🇹", '🇧'), ("👩\u{200D}", 'x'), ("👍", '日'), ("👍", ' ')]
        {
            assert!(!picture(text).goes_on_with(next), "{text} {next}");
        }
        assert!(is_picture('😀', &[], true) && is_picture('❤', &['\u{FE0F}'], false) && is_picture('🇵', &[], false));
        assert!(is_picture('1', &['\u{FE0F}', '\u{20E3}'], false));
        assert!(!is_picture('❤', &[], false) && !is_picture('日', &[], true) && !is_picture('1', &[], false));
    }
}
