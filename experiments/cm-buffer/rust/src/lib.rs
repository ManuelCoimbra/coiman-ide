//! Does with Coiman's buffer what a script says, and prints the state after each step, as `src/main.cm` does with
//! the one in CM.

pub mod cm;

use std::fmt::Write;

use coiman_core::editor::buffer::undo_tree::rows;
use coiman_core::editor::buffer::{Buffer, Selection, SyntaxEdit, char_width};
use coiman_core::editor::vim::{Effect, Flavor, Mode, Vim, parse_keys};

pub fn shown(text: &str) -> String {
    text.replace('\\', "\\s").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

pub fn plain(text: &str) -> String {
    text.replace("\\n", "\n").replace("\\r", "\r").replace("\\t", "\t").replace("\\s", "\\")
}

fn number<T: std::str::FromStr>(text: &str) -> T {
    text.parse().unwrap_or_else(|_| panic!("not a number: {text}"))
}

fn selection(text: &str) -> Selection {
    let (anchor, head) = text.split_once(':').expect("two places");
    Selection::new(number(anchor), number(head))
}

fn list(items: &[usize]) -> String {
    items.iter().map(usize::to_string).collect::<Vec<_>>().join(",")
}

fn state(b: &Buffer) -> String {
    let selections: Vec<String> = b.selections().iter().map(|s| format!("{}:{}", s.anchor, s.head)).collect();
    let main = b.primary();
    format!(
        "v{} {}/{} u{} r{} b{} {} {}:{} {}",
        b.version(),
        b.len_chars(),
        b.len_lines(),
        b.undo_depth(),
        b.redo_depth(),
        b.has_branches(),
        selections.join(","),
        main.anchor,
        main.head,
        shown(&b.text())
    )
}

fn about(b: &Buffer, pos: usize) -> String {
    let line = b.char_to_line(pos);
    let (row, column) = b.line_col(pos);
    format!(
        "{line} {row}:{column} {}-{} {} {} {}",
        b.line_start(line),
        b.line_end(line),
        b.prev_word_boundary(pos),
        b.next_word_boundary(pos),
        shown(&b.line_text(line))
    )
}

fn tree(b: &Buffer) -> String {
    let states = b.undo_states();
    let mut out = Vec::new();
    for (s, r) in states.iter().zip(rows(&states)) {
        let parent = s.parent.map_or(-1, |p| p as i64);
        let mut line = format!(
            "{}<{parent} {} {} [{}] [{}] {} {}",
            s.version,
            s.in_line,
            r.lane,
            list(&r.through),
            list(&r.from_above),
            r.down,
            s.at.is_some()
        );
        if let Some(d) = s.parent.and_then(|p| b.change_between(p, s.version)) {
            write!(line, " {} {}>{}", d.line, shown(&d.removed), shown(&d.added)).expect("a String takes it");
        }
        out.push(line);
    }
    out.join("; ")
}

fn parser_edits(b: &mut Buffer) -> String {
    let edits: Vec<String> = b
        .take_syntax_edits()
        .iter()
        .map(|e| match e {
            SyntaxEdit::Reset => "reset".to_owned(),
            SyntaxEdit::Edit(e) => {
                let (s, o, n) = (e.start_position, e.old_end_position, e.new_end_position);
                format!(
                    "{} {} {} {}:{} {}:{} {}:{}",
                    e.start_byte, e.old_end_byte, e.new_end_byte, s.row, s.column, o.row, o.column, n.row, n.column
                )
            }
        })
        .collect();
    let line = b.take_edited_from_line().map_or(-1, |l| l as i64);
    format!("{line} {}", edits.join("; "))
}

fn said_by(vim: &Vim, effects: &[Effect]) -> String {
    let all: Vec<String> = effects
        .iter()
        .map(|e| match e {
            Effect::Save => "save".to_owned(),
            Effect::Quit { force } => format!("quit {force}"),
            Effect::SaveQuit => "save and quit".to_owned(),
            Effect::Clipboard(text) => format!("copy {}", shown(text)),
        })
        .collect();
    let mode = match vim.mode() {
        Mode::Normal => "normal",
        Mode::Insert => "insert",
        Mode::Visual => "visual",
        Mode::VisualLine => "lines",
        Mode::Select => "select",
        Mode::Command => "command",
    };
    format!("{mode} [{}] {}", shown(&vim.status()), all.join(", "))
}

fn pair(found: Option<(usize, usize)>) -> String {
    found.map_or("none".to_owned(), |(a, b)| format!("{a}:{b}"))
}

/// One buffer, and what a script did with it.
pub struct Runner {
    pub buffer: Buffer,
    pub vim: Vim,
    groups: Vec<coiman_core::editor::buffer::Group>,
}

impl Default for Runner {
    fn default() -> Self {
        Self { buffer: Buffer::new(""), vim: Vim::new(Flavor::Vim), groups: Vec::new() }
    }
}

impl Runner {
    /// Does a step, and gives the line that is printed for it.
    pub fn step(&mut self, line: &str) -> String {
        let f: Vec<&str> = line.split('\t').collect();
        let (b, vim) = (&mut self.buffer, &mut self.vim);
        let mut said = String::new();
        match f[0] {
            "new" => {
                *b = Buffer::new(&plain(f[1]));
                b.track_syntax_edits();
                self.groups.clear();
            }
            "select" => b.set_selections(f[2..].iter().map(|s| selection(s)).collect(), number(f[1])),
            "add" => b.add_selection(selection(f[1])),
            "insert" => b.insert(&plain(f[1])),
            "each" => b.insert_each(&f[1..].iter().map(|t| plain(t)).collect::<Vec<_>>()),
            "back" => b.delete_backward(f[1] == "word"),
            "forward" => b.delete_forward(f[1] == "word"),
            "edits" => {
                let edits = f[2..].chunks(3).map(|e| (number(e[0]), number(e[1]), plain(e[2]))).collect();
                if f[1] == "joined" { b.apply_edits_joined(edits) } else { b.apply_edits(edits) }
            }
            "replace" => b.replace_all(&plain(f[1]), selection(f[2])),
            "endings" => b.convert_line_endings(if f[1] == "\\r\\n" { "\r\n" } else { "\n" }),
            "undo" => said = b.undo().to_string(),
            "redo" => said = b.redo().to_string(),
            "end run" => b.end_undo_run(),
            "begin" => self.groups.push(b.begin_group()),
            "end" => {
                let group = self.groups.pop().expect("a group was begun");
                b.end_group(group);
            }
            "go" => said = format!("{} {}", b.go_to_state(number(f[1])), b.branch_jumps()),
            "time" => said = b.go_in_time(f[1] == "later").to_string(),
            "tabs" => b.indent.use_tabs = f[1] == "true",
            "about" => said = about(b, number(f[1])),
            "tree" => said = tree(b),
            "parser" => said = parser_edits(b),
            "vim" => {
                *vim = Vim::new(if f[1] == "helix" { Flavor::Helix } else { Flavor::Vim });
                vim.autoindent = f[2] == "true";
                vim.reset(b);
            }
            "keys" => {
                let effects: Vec<Effect> =
                    parse_keys(&plain(f[1])).into_iter().flat_map(|k| vim.handle(b, k)).collect();
                said = said_by(vim, &effects);
            }
            "reset" => vim.reset(b),
            "typed" => {
                if vim.mode() == Mode::Insert {
                    b.insert(&plain(f[1]));
                }
                parse_keys(&plain(f[1])).into_iter().for_each(|k| vim.observe(k));
            }
            "hint" => {
                let brackets = f[2..].iter().map(|t| match t.split_once(',') {
                    Some((at, found)) => {
                        let ends = selection(found);
                        (number(at), Some((ends.anchor, ends.head)))
                    }
                    None => (number(t), None),
                });
                vim.set_bracket_hint((number(f[1]), brackets.collect()));
            }
            "no hint" => vim.clear_bracket_hint(),
            "column" => {
                said = format!("{} {}", b.visual_col(number(f[1])), b.pos_at_visual_col(number(f[2]), number(f[3])));
            }
            "across" => b.move_horizontal(f[1] == "true", f[2] == "true", f[3] == "true"),
            "down" => b.move_vertical(number(f[1]), f[2] == "true"),
            "near" => {
                let at = number(f[1]);
                said = format!("{} {}", pair(b.word_at(at)), pair(b.matching_bracket(at, number(f[2]))));
            }
            "widths" => {
                let from: u32 = number(f[1]);
                let chars = (from..from + 4096).filter_map(char::from_u32);
                return chars.map(|c| char_width(c, 0).to_string()).collect();
            }
            "case" => {
                let (mut x, mut v) = (Buffer::new(&plain(f[1])), Vim::new(Flavor::Vim));
                v.reset(&mut x);
                parse_keys(f[2]).into_iter().for_each(|k| drop(v.handle(&mut x, k)));
                return x.text();
            }
            "words" => return Buffer::new(&plain(f[1])).next_word_boundary(0).to_string(),
            step => panic!("not a step: {step}"),
        }
        format!("{} {said} | {}", f[0], state(b))
    }
}
