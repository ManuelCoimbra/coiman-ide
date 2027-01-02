//! What keys and the pointer send to a program in a terminal, as xterm does it.

use super::paste;
use super::pty::Session;
use super::pty::alacritty_terminal::term::TermMode;

/// The modifier keys held with a key or a button. On macOS the Command key counts as Ctrl.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

/// The bytes a key press sends to the program, or `None` if it sends nothing. Keys have the
/// names of egui (`Up`, `OpenBracket`, `F5`, `A`), or a sign its own (`[`).
pub fn key_bytes(key: &str, mods: Mods, app_cursor: bool) -> Option<Vec<u8>> {
    let Mods { shift, alt, ctrl } = mods;
    let modifier = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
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
        "Enter" => b"\r".to_vec(),
        "Backspace" if ctrl => b"\x08".to_vec(),
        "Backspace" => b"\x7f".to_vec(),
        "Tab" if shift => b"\x1b[Z".to_vec(),
        "Tab" => b"\t".to_vec(),
        "Escape" => b"\x1b".to_vec(),
        "Up" => cursor_key('A'),
        "Down" => cursor_key('B'),
        "Right" => cursor_key('C'),
        "Left" => cursor_key('D'),
        "Home" => cursor_key('H'),
        "End" => cursor_key('F'),
        "Insert" => tilde(2),
        "Delete" => tilde(3),
        "PageUp" => tilde(5),
        "PageDown" => tilde(6),
        "F1" => b"\x1bOP".to_vec(),
        "F2" => b"\x1bOQ".to_vec(),
        "F3" => b"\x1bOR".to_vec(),
        "F4" => b"\x1bOS".to_vec(),
        "F5" => tilde(15),
        "F6" => tilde(17),
        "F7" => tilde(18),
        "F8" => tilde(19),
        "F9" => tilde(20),
        "F10" => tilde(21),
        "F11" => tilde(23),
        "F12" => tilde(24),
        "Space" if ctrl => vec![0],
        "OpenBracket" | "[" if ctrl => vec![0x1b],
        "Backslash" | "\\" if ctrl => vec![0x1c],
        "CloseBracket" | "]" if ctrl => vec![0x1d],
        _ => {
            // Ctrl+letter: control characters (Ctrl+A = 1 …); Alt+letter: ESC prefix.
            let letter = key.chars().next().filter(|c| key.len() == 1 && c.is_ascii_alphabetic())?;
            if ctrl {
                vec![letter.to_ascii_uppercase() as u8 - b'A' + 1]
            } else if alt {
                let c = if shift { letter.to_ascii_uppercase() } else { letter.to_ascii_lowercase() };
                vec![0x1b, c as u8]
            } else {
                return None;
            }
        }
    };
    // Alt+Enter, Alt+Backspace send ESC first, like xterm.
    if alt && !ctrl && matches!(key, "Enter" | "Backspace") {
        return Some([b"\x1b".as_slice(), &bytes].concat());
    }
    Some(bytes)
}

/// Sends a paste, made safe, as one piece if the program takes it so.
pub fn send_paste(session: &Session, text: &str) {
    let text = paste::clean(text);
    if session.term().mode().contains(TermMode::BRACKETED_PASTE) {
        session.write(format!("\x1b[200~{text}\x1b[201~").as_bytes());
    } else {
        session.write(text.as_bytes());
    }
}

/// The X10 modifier bits (shift, meta, ctrl).
pub fn mouse_mods(mods: Mods) -> u8 {
    (4 * u8::from(mods.shift)) | (8 * u8::from(mods.alt)) | (16 * u8::from(mods.ctrl))
}

/// What a button or a move of the pointer over the 1-based cell sends, if the program asked for
/// it. `code` is the X10 button byte (left 0, middle 1, right 2, none 3, wheel 64 and 65) with
/// the modifier bits.
pub fn mouse_sequence(code: u8, col: u16, row: u16, pressed: bool, motion: bool, mode: TermMode) -> Option<Vec<u8>> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_map_to_terminal_sequences() {
        let none = Mods::default();
        let ctrl = Mods { ctrl: true, ..none };
        let alt = Mods { alt: true, ..none };
        assert_eq!(key_bytes("Enter", none, false).unwrap(), b"\r");
        assert_eq!(key_bytes("Up", none, false).unwrap(), b"\x1b[A");
        assert_eq!(key_bytes("Up", none, true).unwrap(), b"\x1bOA");
        assert_eq!(key_bytes("Left", ctrl, false).unwrap(), b"\x1b[1;5D");
        assert_eq!(key_bytes("C", ctrl, false).unwrap(), vec![3]);
        assert_eq!(key_bytes("[", ctrl, false).unwrap(), key_bytes("OpenBracket", ctrl, false).unwrap());
        assert_eq!(key_bytes("B", alt, false).unwrap(), vec![0x1b, b'b']);
        assert_eq!(key_bytes("Enter", alt, false).unwrap(), b"\x1b\r");
        assert_eq!(key_bytes("Delete", none, false).unwrap(), b"\x1b[3~");
        assert_eq!(key_bytes("F5", none, false).unwrap(), b"\x1b[15~");
        assert!(key_bytes("A", none, false).is_none());
    }

    #[test]
    fn mouse_reporting_matches_xterm() {
        let sgr = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        assert_eq!(mouse_sequence(0, 3, 5, true, false, sgr).unwrap(), b"\x1b[<0;3;5M");
        assert_eq!(mouse_sequence(0, 3, 5, false, false, sgr).unwrap(), b"\x1b[<0;3;5m");
        assert_eq!(mouse_sequence(0, 3, 5, true, true, sgr).unwrap(), b"\x1b[<32;3;5M");
        assert_eq!(mouse_sequence(64, 3, 5, true, false, sgr).unwrap(), b"\x1b[<64;3;5M");

        let plain = TermMode::MOUSE_REPORT_CLICK;
        assert_eq!(mouse_sequence(0, 3, 5, true, false, plain).unwrap(), b"\x1b[0;3;5M");
        assert_eq!(mouse_sequence(0, 3, 5, false, false, plain).unwrap(), b"\x1b[3;3;5M");
        assert_eq!(mouse_mods(Mods { shift: true, alt: true, ctrl: true }), 0b11100);
    }
}
