//! What a terminal's line discipline does, for a program with no terminal behind it (a port's
//! program on pipes, such as a Run on Android): typed keys are shown and kept until Enter, then
//! sent as a line; Backspace takes back a character; Ctrl+C stops the program and Ctrl+D ends
//! its input. And what it prints moves to the left edge at each new line.

/// The line being typed, before Enter sends it.
#[derive(Default)]
pub struct Cooked {
    line: String,
    /// Bytes of a character not yet whole (UTF-8 split across writes).
    partial: Vec<u8>,
    /// In an escape sequence (an arrow key, say), dropped: the program can't move a cursor in a
    /// line it hasn't been sent.
    escape: Escape,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Escape {
    #[default]
    None,
    /// After ESC.
    Started,
    /// After `ESC [` or `ESC O`: until the final letter.
    Sequence,
}

/// What some typed bytes do.
#[derive(Debug, Default, PartialEq)]
pub struct Typed {
    /// Shown in the terminal, as the terminal would have shown it.
    pub echo: Vec<u8>,
    /// Sent to the program: whole lines.
    pub send: Vec<u8>,
    /// Ctrl+C: stop the program.
    pub interrupt: bool,
    /// Ctrl+D on an empty line: its input ends.
    pub end: bool,
}

impl Cooked {
    pub fn typed(&mut self, bytes: &[u8]) -> Typed {
        let mut out = Typed::default();
        for &b in bytes {
            match self.escape {
                Escape::Started => {
                    self.escape = if b == b'[' || b == b'O' { Escape::Sequence } else { Escape::None };
                    continue;
                }
                Escape::Sequence => {
                    if (0x40..=0x7e).contains(&b) {
                        self.escape = Escape::None;
                    }
                    continue;
                }
                Escape::None => {}
            }
            match b {
                0x1b => self.escape = Escape::Started,
                b'\r' | b'\n' => {
                    out.echo.extend_from_slice(b"\r\n");
                    out.send.extend_from_slice(self.line.as_bytes());
                    out.send.push(b'\n');
                    self.line.clear();
                }
                0x7f | 0x08 => {
                    if self.line.pop().is_some() {
                        out.echo.extend_from_slice(b"\x08 \x08");
                    }
                }
                0x03 => {
                    out.echo.extend_from_slice(b"^C\r\n");
                    self.line.clear();
                    out.interrupt = true;
                }
                0x04 => {
                    if self.line.is_empty() {
                        out.end = true;
                    } else {
                        // As a terminal does: what is typed goes, without a new line.
                        out.send.extend_from_slice(self.line.as_bytes());
                        self.line.clear();
                    }
                }
                b'\t' => {
                    self.line.push('\t');
                    out.echo.push(b'\t');
                }
                // Other control keys mean nothing to a line.
                0x00..=0x1f => {}
                _ => {
                    self.partial.push(b);
                    match std::str::from_utf8(&self.partial) {
                        Ok(s) => {
                            self.line.push_str(s);
                            out.echo.extend_from_slice(&self.partial);
                            self.partial.clear();
                        }
                        // Not whole yet; more than 4 bytes is never a character.
                        Err(e) if e.error_len().is_none() && self.partial.len() < 4 => {}
                        Err(_) => self.partial.clear(),
                    }
                }
            }
        }
        out
    }
}

/// `bytes` printed by a program with no terminal: each `\n` not after a `\r` gets one, so the
/// next line starts at the left edge. `after_cr` carries whether the last byte was `\r`.
pub fn new_lines(bytes: &[u8], after_cr: &mut bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + bytes.len() / 16);
    for &b in bytes {
        if b == b'\n' && !*after_cr {
            out.push(b'\r');
        }
        out.push(b);
        *after_cr = b == b'\r';
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_goes_on_enter_as_typed() {
        let mut c = Cooked::default();
        let t = c.typed(b"Ana");
        assert_eq!(t.echo, b"Ana");
        assert!(t.send.is_empty(), "nothing before Enter");
        let t = c.typed(b"x\x7f\r");
        assert_eq!(t.echo, b"x\x08 \x08\r\n");
        assert_eq!(t.send, b"Ana\n");
        // Backspace on nothing shows nothing.
        assert_eq!(c.typed(b"\x7f").echo, b"");
    }

    #[test]
    fn keys_a_line_cant_use() {
        let mut c = Cooked::default();
        // Arrows and the like, whole or split across writes, are dropped.
        assert_eq!(c.typed(b"a\x1b[D\x1b").echo, b"a");
        assert_eq!(c.typed(b"[1;5Cb\x1bOA").echo, b"b");
        assert_eq!(c.typed(b"\r").send, b"ab\n");
        let t = c.typed(b"half\x03");
        assert!(t.interrupt && t.send.is_empty());
        assert!(c.typed(b"\x04").end, "Ctrl+D on an empty line");
        let t = c.typed(b"no\x04");
        assert_eq!((t.send.as_slice(), t.end), (&b"no"[..], false));
    }

    #[test]
    fn characters_split_across_writes() {
        let mut c = Cooked::default();
        let e = "é".as_bytes();
        assert_eq!(c.typed(&e[..1]).echo, b"");
        assert_eq!(c.typed(&e[1..]).echo, e);
        c.typed(b"\x7f");
        assert_eq!(c.typed(b"\r").send, b"\n", "Backspace takes the whole character");
    }

    #[test]
    fn each_new_line_starts_at_the_left() {
        let mut cr = false;
        assert_eq!(new_lines(b"a\nb\r\nc\r", &mut cr), b"a\r\nb\r\nc\r");
        assert_eq!(new_lines(b"\nd\n", &mut cr), b"\nd\r\n", "the \\r came in the write before");
    }
}
