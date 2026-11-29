//! What is pasted into a terminal: made safe to send, and said when it could do more than it
//! seems to (lines that run as they arrive, characters that don't show).

use crate::editor::unicode;

/// Why a paste is asked about first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Risk {
    /// Lines that would run as they're pasted; 0 when the program waits for Enter.
    pub lines: usize,
    /// Characters that don't show, or act on the terminal.
    pub hidden: usize,
}

/// Characters that act on a terminal rather than show.
fn acts(c: char) -> bool {
    c.is_control() && !matches!(c, '\t' | '\r' | '\n')
}

/// `text` as it's sent: lines end as Enter does, and nothing in it acts on the terminal (an
/// escape could end the paste early, so that the rest counts as typed).
pub fn clean(text: &str) -> String {
    text.replace("\r\n", "\r").replace('\n', "\r").chars().filter(|&c| !acts(c)).collect()
}

/// What to ask about, if anything. `waits`: the program takes a paste as one piece
/// (bracketed paste), so its lines don't run by themselves.
pub fn risk(text: &str, waits: bool) -> Option<Risk> {
    let lines = text.replace("\r\n", "\n").replace('\r', "\n");
    let hidden =
        lines.lines().map(|l| unicode::scan_line(l).len()).sum::<usize>() + text.chars().filter(|&c| acts(c)).count();
    let lines = if !waits && lines.contains('\n') { lines.lines().count() } else { 0 };
    (lines > 0 || hidden > 0).then_some(Risk { lines, hidden })
}

/// `text` without the characters that don't show.
pub fn without_hidden(text: &str) -> String {
    text.split_inclusive('\n')
        .map(|line| {
            let hidden: Vec<usize> = unicode::scan_line(line).into_iter().map(|(i, _, _)| i).collect();
            line.chars()
                .enumerate()
                .filter(|(i, c)| !hidden.contains(i) && !acts(*c))
                .map(|(_, c)| c)
                .collect::<String>()
        })
        .collect()
}

/// The first `max` lines as they are, with what doesn't show written out.
pub fn shown(text: &str, max: usize) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = Vec::new();
    for line in text.lines().take(max) {
        let hidden: Vec<usize> = unicode::scan_line(line).into_iter().map(|(i, _, _)| i).collect();
        let mut said = String::new();
        for (i, c) in line.chars().enumerate().take(300) {
            if hidden.contains(&i) || acts(c) {
                said.push_str(&format!("⟨U+{:04X}⟩", c as u32));
            } else {
                said.push(c);
            }
        }
        if line.chars().count() > 300 {
            said.push('…');
        }
        out.push(said);
    }
    let more = text.lines().count().saturating_sub(max);
    if more > 0 {
        out.push(format!("… {more} more {}", if more == 1 { "line" } else { "lines" }));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_about() {
        assert_eq!(risk("git status", false), None);
        assert_eq!(risk("one\ntwo", true), None, "it waits for Enter");
        assert_eq!(risk("one\r\ntwo\r\n", false), Some(Risk { lines: 2, hidden: 0 }));
        assert_eq!(risk("rm x\n", false), Some(Risk { lines: 1, hidden: 0 }), "its Enter would run it");
        assert_eq!(risk("ls \u{202E}x", true), Some(Risk { lines: 0, hidden: 1 }));
        assert_eq!(risk("olá 日本 ❤\u{FE0F}", false), None);
    }

    #[test]
    fn an_escape_cannot_end_the_paste() {
        assert_eq!(clean("a\x1b[201~rm -rf x\n\tb\x07"), "a[201~rm -rf x\r\tb");
        assert_eq!(risk("a\x1b[201~b", true), Some(Risk { lines: 0, hidden: 1 }));
        assert_eq!(shown("a\x1b[201~", 5), "a⟨U+001B⟩[201~");
        assert_eq!(without_hidden("a\x1b\u{200B}b\nc\u{202E}d"), "ab\ncd");
        assert_eq!(shown("1\n2\n3\n4", 2), "1\n2\n… 2 more lines");
        assert_eq!(clean(""), "");
    }
}
