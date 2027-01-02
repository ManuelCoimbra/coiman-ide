//! What is on a terminal's screen and above it: whole lines, text to search, the colors of
//! command lines, the xterm palette, and what its tab is called.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::highlight::{command_at, spans};
use super::pty::Session;
use super::pty::alacritty_terminal::grid::Dimensions;
use super::pty::alacritty_terminal::index::{Column, Line};
use super::pty::alacritty_terminal::term::TermMode;
use super::pty::alacritty_terminal::term::cell::Flags;
use super::pty::alacritty_terminal::vte::ansi::{Color as CellColor, NamedColor};
use super::termfind::Row;
use crate::appearance::theme::{Color, Theme, capture_style};

const SPACERS: Flags = Flags::WIDE_CHAR_SPACER.union(Flags::LEADING_WIDE_CHAR_SPACER);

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

/// The xterm 256-color palette, on a light or a dark background.
pub fn indexed(i: u8, light: bool) -> Color {
    match i {
        // White text would not be seen on a light theme: grey, as other editors have it.
        7 if light => Color::from_rgb(0x55, 0x55, 0x55),
        15 if light => Color::from_rgb(0x76, 0x76, 0x76),
        0..16 => {
            let (r, g, b) = ANSI[i as usize];
            Color::from_rgb(r, g, b)
        }
        16..232 => {
            let i = i - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color::from_rgb(level(i / 36), level((i / 6) % 6), level(i % 6))
        }
        _ => {
            let v = 8 + (i - 232) * 10;
            Color::from_rgb(v, v, v)
        }
    }
}

/// "1: powershell": a title that is a program path shows just its name. `exited` is set once the
/// program ended, with its exit code if known.
pub fn tab_label(index: usize, title: &str, exited: Option<Option<u32>>) -> String {
    let program = !title.contains(' ') || title.to_lowercase().ends_with(".exe");
    let title = if title.contains(['\\', '/']) && program {
        Path::new(title).file_stem().map_or(title.to_owned(), |s| s.to_string_lossy().into_owned())
    } else {
        title.to_owned()
    };
    let short: String = title.chars().take(24).collect();
    let ellipsis = if short.len() < title.len() { "…" } else { "" };
    let status = match exited {
        Some(Some(code)) => format!(" (exit {code})"),
        Some(None) => " (ended)".to_owned(),
        None => String::new(),
    };
    format!("{}: {short}{ellipsis}{status}", index + 1)
}

/// The text of the logical line that row `line` belongs to, joining wrapped
/// rows, with the first row it starts on.
pub fn logical_line(session: &Session, line: i32) -> (i32, String) {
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
        text.extend(cells.filter(|c| !c.flags.intersects(SPACERS)).map(|c| if c.c == '\0' { ' ' } else { c.c }));
        if !wraps(row) || row + 1 >= end {
            break;
        }
        row += 1;
    }
    (start, text)
}

/// The last `rows` rows of a terminal's text as the program printed it, one string per line.
pub fn output_lines(session: &Session, rows: i32) -> Vec<String> {
    let (top, end, columns) = {
        let term = session.term();
        let grid = term.grid();
        (-(grid.history_size() as i32), grid.screen_lines() as i32, grid.columns())
    };
    let mut lines = Vec::new();
    let mut row = top.max(end - rows);
    while row < end {
        let (_, text) = logical_line(session, row);
        // Each row of a wrapped line holds `columns` characters or fewer.
        row += (text.chars().count().saturating_sub(1) / columns.max(1)) as i32 + 1;
        lines.push(text.trim_end().to_owned());
    }
    lines
}

/// All the terminal's text, scrollback included, as searchable rows, and the line of the first.
pub fn searchable_rows(session: &Session) -> (Vec<Row>, i32) {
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
                .filter(|(_, cell)| !cell.flags.intersects(SPACERS))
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

/// The row the line at the cursor starts on and its text, unless a program of the whole screen
/// runs.
pub fn typed_row(session: &Session) -> Option<(i32, String)> {
    let cursor = {
        let term = session.term();
        if term.mode().contains(TermMode::ALT_SCREEN) {
            return None;
        }
        term.grid().cursor.point.line.0
    };
    let (row, text) = logical_line(session, cursor);
    Some((row, text.trim_end().to_owned()))
}

/// Command lines whose colors are kept, per terminal.
const SENT_LIMIT: usize = 200;

/// The command lines sent from a shell: the row each started on, counted from the first of the
/// scrollback, and its text, so they keep their colors.
#[derive(Default)]
pub struct Sent(Vec<(i64, String)>);

impl Sent {
    /// Remembers the command line about to be sent.
    pub fn keep(&mut self, session: &Session) {
        let Some((row, text)) = typed_row(session) else { return };
        let at = session.term().grid().history_size() as i64 + i64::from(row);
        self.0.retain(|(a, _)| *a != at);
        self.0.push((at, text));
        if self.0.len() > SENT_LIMIT {
            self.0.remove(0);
        }
    }

    /// Whether this is the text of one.
    pub fn has(&self, line: &str) -> bool {
        self.0.iter().any(|(_, text)| text == line)
    }

    /// The colors of the command lines in view, by cell: the one being typed, and those sent
    /// whose rows still show them.
    pub fn colors(&self, session: &Session, theme: &Theme) -> HashMap<(i32, usize), Color> {
        let mut found = HashMap::new();
        let Some((typed, _)) = typed_row(session) else { return found };
        let (history, screen, offset) = {
            let term = session.term();
            let grid = term.grid();
            (grid.history_size() as i64, grid.screen_lines() as i64, grid.display_offset() as i64)
        };
        color_line(session, theme, typed, None, &mut found);
        for (at, text) in &self.0 {
            let row = at - history;
            // In view, or a wrapped line reaching into it.
            if row >= -history && row > -offset - screen && row < screen - offset && row != i64::from(typed) {
                color_line(session, theme, row as i32, Some(text), &mut found);
            }
        }
        found
    }
}

/// Adds the colors of the command on the line starting on `row`: none when the line isn't
/// `expected`, has no shell's prompt, or the shell colors it itself.
fn color_line(
    session: &Session,
    theme: &Theme,
    row: i32,
    expected: Option<&str>,
    found: &mut HashMap<(i32, usize), Color>,
) {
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
            if !cell.flags.intersects(SPACERS) {
                let plain = cell.fg == CellColor::Named(NamedColor::Foreground)
                    && !cell.flags.intersects(Flags::DIM | Flags::INVERSE | Flags::HIDDEN);
                cells.push(((line, c), plain || cell.c == ' ' || cell.c == '\0'));
            }
        }
        line += 1;
    }
    if cells.iter().take(wanted).skip(from).any(|(_, plain)| !plain) {
        return;
    }
    for span in spans(&command, shell) {
        let Some((color, _)) = capture_style(theme, span.part.capture()) else { continue };
        for (at, _) in cells.iter().take(from + span.end).skip(from + span.start) {
            found.insert(*at, color);
        }
    }
}

/// A file named in the output, as a path that exists: absolute, or from the terminal's folder or
/// the project's.
pub fn existing_file(file: &str, cwd: &Path, project: &Path) -> Option<PathBuf> {
    let path = Path::new(file);
    // A remote folder's mirror: paths there stand for files here.
    let remote =
        crate::project::remote_folder::RemoteFolder::of_mirror(project).and_then(|r| r.local_path(project, file));
    let candidates = if let Some(local) = remote {
        vec![local]
    } else if path.is_absolute() {
        vec![path.to_path_buf()]
    } else {
        vec![cwd.join(path), project.join(path)]
    };
    candidates.into_iter().find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_covers_cube_and_grays() {
        assert_eq!(indexed(16, false), Color::from_rgb(0, 0, 0));
        assert_eq!(indexed(231, false), Color::from_rgb(255, 255, 255));
        assert_eq!(indexed(232, false), Color::from_rgb(8, 8, 8));
        assert_ne!(indexed(15, true), indexed(15, false));
    }

    #[test]
    fn a_tab_says_its_program_and_how_it_ended() {
        assert_eq!(tab_label(0, "/usr/bin/bash", None), "1: bash");
        assert_eq!(tab_label(1, "Run: a/b.py", Some(Some(3))), "2: Run: a/b.py (exit 3)");
        assert_eq!(tab_label(2, "a title that is much too long", Some(None)), "3: a title that is much too… (ended)");
    }
}
