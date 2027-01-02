//! Terminals, and programs that are started in them. What is pressed where is for the program in CM; what that sends, what the screen shows and
//! how a file is run are the rules of Coiman.

use std::collections::HashMap;
use std::ffi::{CString, c_char};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use coiman_core::appearance::theme::{self, Color};
use coiman_core::editor::commands::{command_from_id, runs_in_terminal};
use coiman_core::launch::environment::{self, PythonEnv};
use coiman_core::launch::matchers::{file_ref_at, url_at};
use coiman_core::launch::run::{self, Outcome, RunPlan};
use coiman_core::project::trust;
use coiman_core::settings::{Settings, expand_env};
use coiman_core::t;
use coiman_core::terminal::input::{Mods, key_bytes, mouse_mods, mouse_sequence, send_paste};
use coiman_core::terminal::pty::alacritty_terminal::grid::{Dimensions, Scroll};
use coiman_core::terminal::pty::alacritty_terminal::index::{Column, Line, Point, Side};
use coiman_core::terminal::pty::alacritty_terminal::selection::{Selection, SelectionType};
use coiman_core::terminal::pty::alacritty_terminal::term::TermMode;
use coiman_core::terminal::pty::alacritty_terminal::term::cell::Flags;
use coiman_core::terminal::pty::alacritty_terminal::term::color::Colors;
use coiman_core::terminal::pty::alacritty_terminal::vte::ansi::{Color as CellColor, CursorShape, NamedColor};
use coiman_core::terminal::pty::{Notice, Session, Size, default_shell};
use coiman_core::terminal::screen::{self, Sent, existing_file, logical_line, searchable_rows, tab_label};
use coiman_core::terminal::{paste, profiles, termfind};
use serde_json::{Value, json};

use crate::frame::{folder_of, lend};
use crate::{Engine, Span, c_text, given, number, with};

/// How long after finding in a terminal it is looked through again, as it prints on.
const SEARCH_REFRESH: Duration = Duration::from_millis(300);
/// So many matches are kept at most.
const SEARCH_LIMIT: usize = 5000;
/// What a screen reader gets to hear of much output at once.
const SAID_LINES: usize = 20;

#[derive(Default)]
pub struct Terminals {
    tabs: Vec<Tab>,
    last: i64,
    /// The list changed since it was asked for.
    changed: bool,
    /// What a program wants on the clipboard.
    copied: Option<String>,
    /// The programs that somebody can choose from, of the last run.
    plans: Vec<RunPlan>,
    drawn: Drawn,
}

struct Tab {
    id: i64,
    session: Session,
    /// The name that a program gave it, or that of the run.
    title: Option<String>,
    /// A program that was run, whose output stays once it ended. A shell goes then.
    task: bool,
    exited: Option<Option<u32>>,
    cwd: PathBuf,
    /// How many rows are kept above the screen.
    scrollback: usize,
    sent: Sent,
    /// How often there was output, counted by the thread that reads it.
    output: Arc<AtomicU64>,
    search: Search,
    said: Said,
}

#[derive(Default)]
struct Search {
    query: String,
    match_case: bool,
    /// The cells of each match, as line and column.
    matches: Vec<Vec<(i32, usize)>>,
    current: usize,
    /// At which output it was looked through, and when.
    of: Option<(u64, Instant)>,
}

/// What a screen reader was told: up to which row, counted from the first of the scrollback, and the last lines, for when that is full and rows
/// have other numbers.
#[derive(Default)]
struct Said {
    /// Somebody listens.
    on: bool,
    row: i64,
    last: Vec<String>,
}

/// What is drawn without gaps: it starts in a cell, and its text is a line of `Screen::text`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub row: i32,
    pub column: i32,
}

/// Cells with something behind (0), below (1) or through (2) their letters, or that are selected (3), a match (4) or the match that somebody is
/// at (5).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub row: i32,
    pub start: i32,
    pub end: i32,
    pub kind: i32,
    pub color: u32,
}

/// What a terminal shows.
#[repr(C)]
#[derive(Debug)]
pub struct Screen {
    pub text: *const c_char,
    pub pieces: *const Piece,
    pub piece_count: i64,
    /// The colors of the pieces. `row` is the number of the piece.
    pub spans: *const Span,
    pub span_count: i64,
    pub stretches: *const Stretch,
    pub stretch_count: i64,
    pub columns: i32,
    pub rows: i32,
    /// How many rows there are above the screen, and how many of them it is scrolled up.
    pub history: i64,
    pub scrolled: i64,
    /// Where the cursor is, which can be below what is shown, its form (`cursor`), and what is in its cell.
    pub cursor_row: i32,
    pub cursor_column: i32,
    pub cursor: i32,
    pub cursor_color: u32,
    pub under: *const c_char,
    /// The program wants to know what the mouse does.
    pub takes_mouse: bool,
    pub selected: bool,
    pub matches: i64,
    pub current: i64,
    /// It has to be looked through again in a while.
    pub again: bool,
    /// The program has the whole screen, without lines above it.
    pub full: bool,
    /// Another number once there was more output.
    pub output: i64,
}

mod cursor {
    pub const HIDDEN: i32 = 0;
    pub const BEAM: i32 = 1;
    pub const UNDERLINE: i32 = 2;
    pub const BLOCK: i32 = 3;
}

/// What was given to CM last, which it reads before the next call.
#[derive(Default)]
struct Drawn {
    text: CString,
    under: CString,
    pieces: Vec<Piece>,
    spans: Vec<Span>,
    stretches: Vec<Stretch>,
}

impl Terminals {
    fn get(&mut self, id: i64) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn add(
        &mut self,
        session: Session,
        title: Option<String>,
        task: bool,
        cwd: PathBuf,
        scrollback: usize,
        output: Arc<AtomicU64>,
    ) -> i64 {
        self.last += 1;
        self.changed = true;
        self.tabs.push(Tab {
            id: self.last,
            session,
            title,
            task,
            exited: None,
            cwd,
            scrollback,
            sent: Sent::default(),
            output,
            search: Search::default(),
            said: Said::default(),
        });
        self.last
    }

    /// Takes what programs told, and lets shells go that ended.
    fn poll(&mut self) {
        for tab in &mut self.tabs {
            for notice in tab.session.poll() {
                match notice {
                    // A run keeps its own name.
                    Notice::Title(title) if !tab.task => tab.title = Some(title),
                    Notice::ResetTitle if !tab.task => tab.title = None,
                    Notice::Clipboard(text) => {
                        self.copied = Some(text);
                        continue;
                    }
                    Notice::Exited(code) => tab.exited = Some(code),
                    _ => continue,
                }
                self.changed = true;
            }
        }
        let before = self.tabs.len();
        self.tabs.retain(|t| t.task || !t.session.has_exited());
        self.changed |= self.tabs.len() != before;
    }
}

/// The variables of a program that is started from here: those of the project's Python, and `[env]` of the settings.
fn variables(settings: &Settings, start: &Path, root: Option<&Path>) -> Vec<(String, String)> {
    let mut all = environment::resolve(start, root).as_ref().map(PythonEnv::variables).unwrap_or_default();
    for (name, value) in &settings.env {
        let value = expand_env(value, |n| {
            all.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone()).or_else(|| std::env::var(n).ok())
        });
        all.retain(|(k, _)| k != name);
        all.push((name.clone(), value));
    }
    all
}

impl Engine {
    /// Counts the output of a terminal, and wakes the window for it.
    fn listen(&self) -> (Arc<AtomicU64>, impl Fn() + Send + Sync + 'static) {
        let (count, wake) = (Arc::new(AtomicU64::new(1)), self.wake);
        let counted = count.clone();
        (count, move || {
            counted.fetch_add(1, Ordering::Relaxed);
            if let Some(wake) = wake {
                wake();
            }
        })
    }

    fn start_shell(&mut self, shell: &str, cwd: &Path, root: Option<&Path>) -> Result<i64, String> {
        let settings = self.frame.all_settings();
        let usual = || if cfg!(target_os = "android") { "/system/bin/sh".to_owned() } else { default_shell() };
        let shell = [shell, settings.terminal.shell.as_str()]
            .into_iter()
            .find(|s| !s.trim().is_empty())
            .map_or_else(usual, str::to_owned);
        let env = variables(settings, cwd, root);
        let (output, wake) = self.listen();
        let (size, scrollback) = (Size { columns: 80, lines: 24 }, settings.terminal.scrollback);
        let session = Session::spawn(&shell, cwd, &env, size, scrollback, wake)?;
        Ok(self.terminals.add(session, None, false, cwd.to_path_buf(), scrollback, output))
    }

    fn start_run(&mut self, plan: &RunPlan, root: Option<&Path>) -> Result<i64, String> {
        if !trust::is_trusted(&plan.cwd) {
            return Err(t!("Restricted Mode: trust this folder to run things in it").to_owned());
        }
        let (program, args) = run::shell(&plan.command);
        let settings = self.frame.all_settings();
        // A progress bar that is drawn again and again would leave its pieces in the output.
        let mut env = vec![("CARGO_TERM_PROGRESS_WHEN".to_owned(), "never".to_owned())];
        env.extend(variables(settings, &plan.cwd, root));
        let (output, wake) = self.listen();
        let (size, scrollback) = (Size { columns: 80, lines: 24 }, settings.terminal.scrollback);
        let session = Session::spawn_args(&program, &args, &plan.cwd, &env, size, scrollback, wake)
            .map_err(|e| t!("Could not run {title}: {e}", title = plan.title, e = e))?;
        // Each run takes the place of the last one, if that is over.
        let runs = |t: &Tab| t.task && t.exited.is_some();
        self.terminals.tabs.retain(|t| !runs(t));
        let title = t!("Run: {title}", title = plan.title);
        Ok(self.terminals.add(session, Some(title), true, plan.cwd.clone(), scrollback, output))
    }

    fn ran(&mut self, plan: &RunPlan, root: Option<&Path>) -> Value {
        match self.start_run(plan, root) {
            Ok(id) => json!({ "id": id }),
            Err(why) => json!({ "why": why }),
        }
    }
}

/// The color of a cell: what the program chose itself, or that of the theme.
fn resolve(color: CellColor, colors: &Colors, p: &theme::Palette) -> Color {
    let light = !p.dark;
    let own = |i: usize| colors[i].map(|c| Color::from_rgb(c.r, c.g, c.b));
    match color {
        CellColor::Spec(c) => Color::from_rgb(c.r, c.g, c.b),
        CellColor::Indexed(i) => own(i as usize).unwrap_or_else(|| screen::indexed(i, light)),
        CellColor::Named(n) => own(n as usize).unwrap_or_else(|| match n {
            NamedColor::Foreground | NamedColor::BrightForeground => p.editor_fg,
            NamedColor::DimForeground => dim(p.editor_fg),
            NamedColor::Background => p.editor_bg,
            NamedColor::Cursor => p.cursor,
            n if (n as usize) < 16 => screen::indexed(n as u8, light),
            n => dim(screen::indexed((n as usize - NamedColor::DimBlack as usize) as u8, light)),
        }),
    }
}

fn dim(c: Color) -> Color {
    Color::from_rgba(c.r, c.g, c.b, (f32::from(c.a) * 0.7) as u8)
}

impl Search {
    /// Looks through a terminal if something is new there. Says whether that has to wait.
    fn refresh(&mut self, session: &Session, output: u64) -> bool {
        if self.query.is_empty() {
            return false;
        }
        match self.of {
            Some((of, _)) if of == output => return false,
            Some((_, at)) if at.elapsed() < SEARCH_REFRESH => return true,
            _ => {}
        }
        let (rows, top) = searchable_rows(session);
        let found = termfind::find(&rows, &self.query, self.match_case, SEARCH_LIMIT);
        let place = |(row, column): (usize, usize)| (row as i32 + top, column);
        self.matches = found.into_iter().map(|m| m.into_iter().map(place).collect()).collect();
        self.current = self.current.min(self.matches.len().saturating_sub(1));
        self.of = Some((output, Instant::now()));
        false
    }

    /// Scrolls to the match that somebody is at.
    fn reveal(&self, session: &Session) {
        let Some(&(line, _)) = self.matches.get(self.current).and_then(|m| m.first()) else { return };
        let mut term = session.term();
        let (offset, rows) = (term.grid().display_offset() as i32, term.grid().screen_lines() as i32);
        if line < -offset || line >= rows - offset {
            let to = (rows / 2 - line).clamp(0, term.grid().history_size() as i32);
            term.scroll_display(Scroll::Delta(to - offset));
        }
    }
}

impl Drawn {
    /// Draws the cells of a terminal: runs of plain letters in one piece, and all others for themselves, so that nothing leaves its column.
    fn draw(&mut self, tab: &mut Tab, highlight: bool) -> Screen {
        let theme = theme::current();
        let p = &theme.palette;
        let again = tab.search.refresh(&tab.session, tab.output.load(Ordering::Relaxed));
        let parts: HashMap<(i32, usize), Color> = if highlight && !tab.task && tab.exited.is_none() {
            tab.sent.colors(&tab.session, &theme)
        } else {
            HashMap::new()
        };
        self.pieces.clear();
        self.spans.clear();
        self.stretches.clear();
        let mut text = String::new();
        let term = tab.session.term();
        let content = term.renderable_content();
        let (colors, offset, selection) = (content.colors, content.display_offset as i32, content.selection);
        // Where the piece that is being written began in `text`, and the cell that it goes on in.
        // Blanks are written once something follows them.
        let (mut began, mut next, mut blanks) = (0, None, 0);
        for shown in content.display_iter {
            let (point, cell) = (shown.point, &shown.cell);
            if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let (row, column) = (point.line.0 + offset, point.column.0 as i32);
            let (mut front, mut back) = (resolve(cell.fg, colors, p), resolve(cell.bg, colors, p));
            if let Some(part) = parts.get(&(point.line.0, point.column.0)) {
                front = *part;
            }
            if cell.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut front, &mut back);
            }
            if cell.flags.contains(Flags::DIM) {
                front = dim(front);
            }
            let wide = cell.flags.contains(Flags::WIDE_CHAR);
            let end = column + if wide { 2 } else { 1 };
            if selection.is_some_and(|s| s.contains(point)) {
                self.stretch(row, column, end, 3, 0);
            } else if back != p.editor_bg {
                self.stretch(row, column, end, 0, number(back));
            }
            if cell.flags.intersects(Flags::ALL_UNDERLINES) {
                self.stretch(row, column, end, 1, number(front));
            }
            if cell.flags.contains(Flags::STRIKEOUT) {
                self.stretch(row, column, end, 2, number(front));
            }
            let empty = matches!(cell.c, ' ' | '\0') || cell.flags.contains(Flags::HIDDEN);
            let c = if empty || cell.c.is_control() { ' ' } else { cell.c };
            let plain = c.is_ascii() && !wide && cell.zerowidth().is_none();
            if empty {
                if next == Some((row, column)) {
                    (next, blanks) = (Some((row, column + 1)), blanks + 1);
                }
                continue;
            }
            if next == Some((row, column)) && plain {
                text.extend(std::iter::repeat_n(' ', blanks));
            } else {
                if !self.pieces.is_empty() {
                    text.push('\n');
                }
                self.pieces.push(Piece { row, column });
                began = text.len();
            }
            let start = (text.len() - began) as i32;
            text.push(c);
            text.extend(cell.zerowidth().into_iter().flatten());
            (next, blanks) = (plain.then_some((row, column + 1)), 0);
            let (piece, color, end) = (self.pieces.len() as i32 - 1, number(front), (text.len() - began) as i32);
            match self.spans.last_mut() {
                Some(s) if s.row == piece && s.color == color => s.end = end,
                _ => self.spans.push(Span { row: piece, start, end, color }),
            }
        }
        let grid = term.grid();
        let rows = grid.screen_lines() as i32;
        for (i, found) in tab.search.matches.iter().enumerate() {
            let kind = if i == tab.search.current { 5 } else { 4 };
            for &(line, column) in found.iter().filter(|(line, _)| (0..rows).contains(&(line + offset))) {
                self.stretch(line + offset, column as i32, column as i32 + 1, kind, 0);
            }
        }
        let at = content.cursor.point;
        let form = match content.cursor.shape {
            _ if !content.mode.contains(TermMode::SHOW_CURSOR) || tab.exited.is_some() => cursor::HIDDEN,
            CursorShape::Hidden => cursor::HIDDEN,
            CursorShape::Beam => cursor::BEAM,
            CursorShape::Underline => cursor::UNDERLINE,
            _ => cursor::BLOCK,
        };
        let under = grid[at].c;
        self.under = c_text(if under.is_control() { String::new() } else { under.to_string() });
        self.text = c_text(text);
        Screen {
            text: self.text.as_ptr(),
            pieces: self.pieces.as_ptr(),
            piece_count: self.pieces.len() as i64,
            spans: self.spans.as_ptr(),
            span_count: self.spans.len() as i64,
            stretches: self.stretches.as_ptr(),
            stretch_count: self.stretches.len() as i64,
            columns: grid.columns() as i32,
            rows,
            history: grid.history_size() as i64,
            scrolled: i64::from(offset),
            cursor_row: at.line.0 + offset,
            cursor_column: at.column.0 as i32,
            cursor: form,
            cursor_color: number(resolve(CellColor::Named(NamedColor::Cursor), colors, p)),
            under: self.under.as_ptr(),
            takes_mouse: content.mode.intersects(TermMode::MOUSE_MODE),
            selected: selection.is_some(),
            matches: tab.search.matches.len() as i64,
            current: tab.search.current as i64,
            again,
            full: content.mode.contains(TermMode::ALT_SCREEN),
            output: tab.output.load(Ordering::Relaxed) as i64,
        }
    }

    fn stretch(&mut self, row: i32, start: i32, end: i32, kind: i32, color: u32) {
        // Kinds take turns in a cell that has several, so the last of the same one is a few back.
        let same = |s: &&mut Stretch| (s.row, s.end, s.kind, s.color) == (row, start, kind, color);
        match self.stretches.iter_mut().rev().take(4).find(same) {
            Some(s) => s.end = end,
            None => self.stretches.push(Stretch { row, start, end, kind, color }),
        }
    }
}

impl Tab {
    fn mode(&self) -> TermMode {
        *self.session.term().mode()
    }

    /// The program got something: what it says to that is below, and nothing is selected any more.
    fn answered(&self) {
        let mut term = self.session.term();
        term.scroll_display(Scroll::Bottom);
        term.selection = None;
    }

    /// The place of a cell of the window.
    fn point(&self, column: i32, row: i32) -> Point {
        let size = self.session.size();
        let offset = self.session.term().grid().display_offset() as i32;
        let column = column.clamp(0, size.columns as i32 - 1) as usize;
        Point::new(Line(row.clamp(0, size.lines as i32 - 1) - offset), Column(column))
    }

    /// The lines that are complete since this was asked last, or all once the program ended, for somebody who listens. What they typed themselves
    /// is not among them.
    fn news(&mut self) -> Vec<String> {
        self.said.on = true;
        if self.mode().contains(TermMode::ALT_SCREEN) {
            return Vec::new();
        }
        let (history, full, cursor, columns) = {
            let term = self.session.term();
            let grid = term.grid();
            let history = grid.history_size();
            (
                history as i64,
                self.said.row > 0 && history >= self.scrollback,
                grid.cursor.point.line.0,
                grid.columns().max(1),
            )
        };
        let (typed, _) = logical_line(&self.session, cursor);
        let end = if self.exited.is_some() { cursor + 1 } else { typed };
        let from = if full { end - SAID_LINES as i32 * 2 } else { (self.said.row - history) as i32 };
        let mut row = from.max(-(history as i32)).max(end - SAID_LINES as i32 * 4);
        let mut lines = Vec::new();
        while row < end {
            let (_, text) = logical_line(&self.session, row);
            row += (text.chars().count().saturating_sub(1) / columns) as i32 + 1;
            lines.push(text.trim_end().to_owned());
        }
        if full {
            // Rows do not count any more, so the lines that were said last are looked for.
            let last = &self.said.last;
            let at = (0..lines.len()).rev().find(|&i| !last.is_empty() && lines[..=i].ends_with(last));
            lines.drain(..at.map_or(0, |i| i + 1));
        }
        self.said.row = history + i64::from(end);
        self.said.last.extend(lines.iter().cloned());
        self.said.last.drain(..self.said.last.len().saturating_sub(3));
        lines.retain(|l| !l.is_empty() && !self.sent.has(l));
        lines.drain(..lines.len().saturating_sub(SAID_LINES));
        lines
    }
}

/// Takes what programs told. Says whether the list of terminals is another one (1), and whether something is for the clipboard (2).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_poll(engine: *mut Engine) -> i32 {
    unsafe {
        with(engine, 0, |e| {
            e.terminals.poll();
            let changed = std::mem::take(&mut e.terminals.changed);
            i32::from(changed) | if e.terminals.copied.is_some() { 2 } else { 0 }
        })
    }
}

/// The terminals, a line for each: its number, whether it ended, whether it is a run, and its name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminals(engine: *mut Engine) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let one = |(i, t): (usize, &Tab)| {
                let label = tab_label(i, t.title.as_deref().unwrap_or(&t.session.name), t.exited);
                let label = label.replace(|c: char| c.is_control(), " ");
                format!("{}\t{}\t{}\t{label}", t.id, i32::from(t.exited.is_some()), i32::from(t.task))
            };
            lend(e.terminals.tabs.iter().enumerate().map(one).collect::<Vec<_>>().join("\n"))
        })
    }
}

/// What a program wants on the clipboard.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_copied(engine: *mut Engine) -> *const c_char {
    unsafe { with(engine, c"".as_ptr(), |e| lend(e.terminals.copied.take().unwrap_or_default())) }
}

/// The shells that there are, a line for each: its name, and how it is started.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_profiles(engine: *mut Engine) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let all = profiles::all(&e.frame.all_settings().terminal.profiles);
            lend(all.iter().map(|p| format!("{}\t{}", p.name, p.command)).collect::<Vec<_>>().join("\n"))
        })
    }
}

/// Starts a shell in the folder, or that of the settings if `shell` is empty. Gives its number, or -1.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_start(
    engine: *mut Engine,
    folder: *const c_char,
    shell: *const c_char,
) -> i64 {
    unsafe {
        with(engine, -1, |e| {
            let root = folder_of(folder);
            let cwd = root.clone().or_else(std::env::home_dir).unwrap_or_else(|| PathBuf::from("."));
            match e.start_shell(&given(shell), &cwd, root.as_deref()) {
                Ok(id) => id,
                Err(why) => {
                    e.error = c_text(t!("Terminal: {e}", e = why));
                    -1
                }
            }
        })
    }
}

/// Runs the program of a text that is saved, or the project of a folder if `id` is below 0. Gives JSON: the `id` of the terminal, `why` it was
/// not run, or what there is to `choose` from for `engine_run_choice`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_run(engine: *mut Engine, id: i64, folder: *const c_char) -> *const c_char {
    unsafe {
        with(engine, c"{}".as_ptr(), |e| {
            let root = folder_of(folder);
            let text = e.doc(id).map(|d| (d.path.clone(), d.buffer.rope().to_string()));
            let outcome = match (text, &root) {
                (Some((Some(file), text)), _) => run::plan(&file, &text, root.as_deref()),
                (Some(_), _) => Err(t!("Save this file first").to_owned()),
                (None, Some(dir)) if dir.join("Cargo.toml").exists() => {
                    run::plan(&dir.join("Cargo.toml"), "", root.as_deref())
                }
                _ => Err(t!("Open a file to run").to_owned()),
            };
            let told = match outcome {
                Ok(Outcome::Run(plan)) => e.ran(&plan, root.as_deref()),
                Ok(Outcome::Choose(plans)) => {
                    let titles = plans.iter().map(|p| p.title.clone()).collect::<Vec<_>>();
                    e.terminals.plans = plans;
                    json!({ "choose": titles })
                }
                Err(why) => json!({ "why": why }),
            };
            lend(told.to_string())
        })
    }
}

/// Runs one of the programs that `engine_run` gave to choose from.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_run_choice(engine: *mut Engine, i: i64, folder: *const c_char) -> *const c_char {
    unsafe {
        with(engine, c"{}".as_ptr(), |e| {
            let Some(plan) = usize::try_from(i).ok().and_then(|i| e.terminals.plans.get(i).cloned()) else {
                return c"{}".as_ptr();
            };
            lend(e.ran(&plan, folder_of(folder).as_deref()).to_string())
        })
    }
}

/// Whether the keys of a command count while the keyboard is in a terminal. All others are for the program there.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_runs_in_terminal(command: *const c_char) -> bool {
    std::panic::catch_unwind(|| command_from_id(&unsafe { given(command) }).is_some_and(runs_in_terminal))
        .unwrap_or(false)
}

/// Whether a file with this name can be one that runs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_may_run(path: *const c_char) -> bool {
    std::panic::catch_unwind(|| run::may_run(Path::new(&*unsafe { given(path) }))).unwrap_or(false)
}

/// Ends a terminal and what runs in it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_close(engine: *mut Engine, id: i64) {
    unsafe {
        with(engine, (), |e| {
            e.terminals.tabs.retain(|t| t.id != id);
            e.terminals.changed = true;
        })
    }
}

/// Forgets what is above the screen, and lets the program draw that anew.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_clear(engine: *mut Engine, id: i64) {
    unsafe {
        with(engine, (), |e| {
            let Some(tab) = e.terminals.get(id) else { return };
            tab.session.term().grid_mut().clear_history();
            tab.session.write(b"\x0c");
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_resize(engine: *mut Engine, id: i64, columns: i64, rows: i64) {
    unsafe {
        with(engine, (), |e| {
            let Some(tab) = e.terminals.get(id) else { return };
            let size = Size { columns: columns.clamp(2, 1000) as usize, lines: rows.clamp(1, 1000) as usize };
            if tab.session.size() != size {
                tab.session.resize(size);
                // Lines are wrapped elsewhere now.
                tab.search.of = None;
            }
        })
    }
}

/// Shift (1), Alt (2) and Ctrl or the Command key (4).
fn mods_of(keys: i32) -> Mods {
    Mods { shift: keys & 1 != 0, alt: keys & 2 != 0, ctrl: keys & 4 != 0 }
}

/// Sends a key, and says whether there is something to send for it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_key(engine: *mut Engine, id: i64, name: *const c_char, keys: i32) -> bool {
    unsafe {
        with(engine, false, |e| {
            let highlight = e.frame.all_settings().terminal.highlight_commands;
            let Some(tab) = e.terminals.get(id) else { return false };
            let app_cursor = tab.mode().contains(TermMode::APP_CURSOR);
            let name = given(name);
            let Some(bytes) = key_bytes(&name, mods_of(keys), app_cursor) else { return false };
            // A screen reader does not say the line again that was just typed.
            if name == "Enter" && keys == 0 && !tab.task && tab.exited.is_none() && (highlight || tab.said.on) {
                tab.sent.keep(&tab.session);
            }
            tab.session.write(&bytes);
            tab.answered();
            true
        })
    }
}

/// Sends what was typed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_type(engine: *mut Engine, id: i64, text: *const c_char) {
    unsafe {
        with(engine, (), |e| {
            let Some(tab) = e.terminals.get(id) else { return };
            tab.session.write(given(text).as_bytes());
            tab.answered();
        })
    }
}

/// Sends what is pasted: if nothing speaks against it (0), in any case (1), or without what does not show (2). If something does, it gives JSON:
/// how many `lines` would run, how many `hidden` characters there are, and how it looks with those written out.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_paste(
    engine: *mut Engine,
    id: i64,
    text: *const c_char,
    how: i32,
) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let ask = e.frame.all_settings().terminal.ask_before_paste && how == 0;
            let Some(tab) = e.terminals.get(id) else { return c"".as_ptr() };
            let text = given(text);
            // A program of the whole screen takes it as a text to edit.
            let waits = tab.mode().intersects(TermMode::BRACKETED_PASTE | TermMode::ALT_SCREEN);
            if let Some(risk) = paste::risk(&text, waits).filter(|_| ask) {
                let shown = paste::shown(&text, 40);
                return lend(json!({ "lines": risk.lines, "hidden": risk.hidden, "shown": shown }).to_string());
            }
            if how == 2 {
                send_paste(&tab.session, &paste::without_hidden(&text));
            } else {
                send_paste(&tab.session, &text);
            }
            tab.answered();
            c"".as_ptr()
        })
    }
}

/// Tells the program about the mouse in a cell, if it wants to know. `button` is the left one (0), that in the middle (1), the right one (2), none
/// (3), or the wheel up (64) or down (65). With `moves` it did not go down or up, but the pointer moved.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_mouse(
    engine: *mut Engine,
    id: i64,
    button: i32,
    down: bool,
    moves: bool,
    keys: i32,
    column: i64,
    row: i64,
) {
    unsafe {
        with(engine, (), |e| {
            let Some(tab) = e.terminals.get(id) else { return };
            let (mode, size) = (tab.mode(), tab.session.size());
            let wanted =
                if button == 3 { TermMode::MOUSE_MOTION } else { TermMode::MOUSE_MOTION | TermMode::MOUSE_DRAG };
            if moves && !mode.intersects(wanted) {
                return;
            }
            let column = column.clamp(0, size.columns as i64 - 1) as u16 + 1;
            let row = row.clamp(0, size.lines as i64 - 1) as u16 + 1;
            let code = button as u8 | mouse_mods(mods_of(keys));
            if let Some(bytes) = mouse_sequence(code, column, row, down, moves, mode) {
                tab.session.write(&bytes);
            }
        })
    }
}

/// Scrolls up by `amount` rows (0), which is arrow keys for a program of the whole screen, by so many pages (1), or so that `amount` rows
/// are below the window (2).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_scroll(engine: *mut Engine, id: i64, how: i32, amount: i64) {
    unsafe {
        with(engine, (), |e| {
            let Some(tab) = e.terminals.get(id) else { return };
            let amount = amount.clamp(-1_000_000, 1_000_000) as i32;
            if how == 0 && tab.mode().contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
                let key = if amount > 0 { "\x1b[A" } else { "\x1b[B" };
                tab.session.write(key.repeat(amount.unsigned_abs().min(200) as usize).as_bytes());
                return;
            }
            let mut term = tab.session.term();
            let by = match how {
                1 => amount * term.grid().screen_lines() as i32,
                2 => amount - term.grid().display_offset() as i32,
                _ => amount,
            };
            term.scroll_display(Scroll::Delta(by));
        })
    }
}

/// Selects from a cell on (0), the word (1) or the line (2) there, up to there (3), all (4), or nothing (5). `right` tells the right half of a cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_select(
    engine: *mut Engine,
    id: i64,
    how: i32,
    column: i64,
    row: i64,
    right: bool,
) {
    unsafe {
        with(engine, (), |e| {
            let Some(tab) = e.terminals.get(id) else { return };
            let (point, side) = (tab.point(column as i32, row as i32), if right { Side::Right } else { Side::Left });
            let mut term = tab.session.term();
            match how {
                0 => term.selection = Some(Selection::new(SelectionType::Simple, point, side)),
                1 => term.selection = Some(Selection::new(SelectionType::Semantic, point, side)),
                2 => term.selection = Some(Selection::new(SelectionType::Lines, point, side)),
                3 => {
                    if let Some(s) = &mut term.selection {
                        s.update(point, side);
                    }
                }
                4 => {
                    let (first, last) = (term.grid().topmost_line(), term.grid().bottommost_line());
                    let mut all = Selection::new(SelectionType::Simple, Point::new(first, Column(0)), Side::Left);
                    all.update(Point::new(last, term.grid().last_column()), Side::Right);
                    term.selection = Some(all);
                }
                _ => term.selection = None,
            }
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_selected(engine: *mut Engine, id: i64) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let Some(tab) = e.terminals.get(id) else { return c"".as_ptr() };
            let text = tab.session.term().selection_to_string().unwrap_or_default();
            lend(text)
        })
    }
}

/// Where the text in a cell leads, as JSON: a `url`, or a `file` with its `line` and `column` from 1, and the `cells` of a file, each with its
/// column and its row in the window. Empty if it leads nowhere.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_link(
    engine: *mut Engine,
    id: i64,
    column: i64,
    row: i64,
    folder: *const c_char,
) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let Some(tab) = e.terminals.get(id) else { return c"".as_ptr() };
            let point = tab.point(column as i32, row as i32);
            let columns = tab.session.size().columns;
            let offset = tab.session.term().grid().display_offset() as i32;
            let (start, text) = logical_line(&tab.session, point.line.0);
            let at = (point.line.0 - start) as usize * columns + point.column.0;
            if let Some(url) = url_at(&text, at) {
                return lend(json!({ "url": url }).to_string());
            }
            let root = folder_of(folder).unwrap_or_else(|| tab.cwd.clone());
            let found = file_ref_at(&text, at).and_then(|f| Some((existing_file(&f.file, &tab.cwd, &root)?, f)));
            let Some((file, f)) = found else { return c"".as_ptr() };
            let cells =
                (f.start..f.end).map(|c| (c % columns, start + (c / columns) as i32 + offset)).collect::<Vec<_>>();
            lend(json!({ "file": file, "line": f.line, "column": f.col, "cells": cells }).to_string())
        })
    }
}

/// Looks for a text in all that a terminal printed, from the latest match on, or goes to the next match below (1) or above (-1). An empty text ends
/// that.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_find(
    engine: *mut Engine,
    id: i64,
    query: *const c_char,
    match_case: bool,
    step: i32,
) {
    unsafe {
        with(engine, (), |e| {
            let Some(tab) = e.terminals.get(id) else { return };
            let query = given(query);
            let (search, output) = (&mut tab.search, tab.output.load(Ordering::Relaxed));
            if search.query != *query || search.match_case != match_case {
                *search = Search { query: query.into_owned(), match_case, ..Search::default() };
                search.refresh(&tab.session, output);
                search.current = search.matches.len().saturating_sub(1);
            } else if step == 0 {
                return;
            } else if !search.matches.is_empty() {
                let count = search.matches.len();
                search.current = (search.current + if step > 0 { 1 } else { count - 1 }) % count;
            }
            search.reveal(&tab.session);
        })
    }
}

/// What a terminal shows. Says whether there is such a one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_show(engine: *mut Engine, id: i64, out: *mut Screen) -> bool {
    unsafe {
        with(engine, false, |e| {
            let highlight = e.frame.all_settings().terminal.highlight_commands;
            let Terminals { tabs, drawn, .. } = &mut e.terminals;
            let Some(tab) = tabs.iter_mut().find(|t| t.id == id) else { return false };
            out.write(drawn.draw(tab, highlight));
            true
        })
    }
}

/// The rows that a terminal shows, for a screen reader: in the first line the byte where the cursor is, or -1 if it is not in sight, and then each
/// row.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_rows(engine: *mut Engine, id: i64) -> *const c_char {
    unsafe {
        with(engine, c"-1".as_ptr(), |e| {
            let Some(tab) = e.terminals.get(id) else { return c"-1".as_ptr() };
            let term = tab.session.term();
            let grid = term.grid();
            let (offset, at) = (grid.display_offset() as i32, grid.cursor.point);
            let (mut text, mut cursor) = (String::new(), -1);
            for row in 0..grid.screen_lines() as i32 {
                let line = Line(row - offset);
                let begins = text.len();
                for column in 0..grid.columns() {
                    let cell = &grid[line][Column(column)];
                    if line == at.line && column == at.column.0 {
                        cursor = text.len() as i64;
                    }
                    if !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                        text.push(if cell.c.is_control() { ' ' } else { cell.c });
                    }
                }
                // The empty cells behind the cursor are none of the text.
                let shown = begins + text[begins..].trim_end().len();
                text.truncate(if line == at.line { shown.max(cursor as usize) } else { shown });
                text.push('\n');
            }
            text.pop();
            lend(format!("{cursor}\n{text}"))
        })
    }
}

/// What was printed since the last time, for somebody who listens.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_terminal_news(engine: *mut Engine, id: i64) -> *const c_char {
    unsafe { with(engine, c"".as_ptr(), |e| lend(e.terminals.get(id).map(Tab::news).unwrap_or_default().join("\n"))) }
}
