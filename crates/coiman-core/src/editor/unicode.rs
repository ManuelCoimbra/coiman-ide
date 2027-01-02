//! Finds characters that change how code reads without showing up: bidi
//! controls (Trojan Source), invisible characters and Private Use Area
//! characters (GlassWorm hid its payload in these).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bidi,
    Invisible,
    PrivateUse,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Bidi => "bidirectional control",
            Kind::Invisible => "invisible character",
            Kind::PrivateUse => "private use character",
        }
    }
}

/// Whether any letter in it is read from the right, so that its places do not simply go from left to right.
pub fn has_rtl(text: impl IntoIterator<Item = char>) -> bool {
    text.into_iter().any(|c| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x1_0800..=0x1_0FFF | 0x1_E800..=0x1_EFFF))
}

/// What `c` is, whatever surrounds it.
pub(crate) fn always(c: char) -> Option<Kind> {
    match c {
        '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' => Some(Kind::Bidi),
        '\u{034F}'
        | '\u{115F}'
        | '\u{1160}'
        | '\u{17B4}'
        | '\u{17B5}'
        | '\u{180E}'
        | '\u{200B}'
        | '\u{2028}'
        | '\u{2029}'
        | '\u{2060}'..='\u{2064}'
        | '\u{3164}'
        | '\u{FEFF}'
        | '\u{FFA0}'
        | '\u{E0000}'..='\u{E007F}'
        | '\u{E0100}'..='\u{E01EF}' => Some(Kind::Invisible),
        '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{FFFFD}' | '\u{100000}'..='\u{10FFFD}' => Some(Kind::PrivateUse),
        _ => None,
    }
}

/// What `c` is when only ASCII surrounds it. These do real work in emoji and
/// in Arabic, Persian and Indic text, so they count only in plain code.
fn beside_ascii(c: char) -> Option<Kind> {
    match c {
        '\u{061C}' | '\u{200E}' | '\u{200F}' => Some(Kind::Bidi),
        '\u{00AD}' | '\u{200C}' | '\u{200D}' => Some(Kind::Invisible),
        _ => None,
    }
}

/// A variation selector where it can't be choosing how the character before it looks: after
/// plain text, or after another one. GlassWorm hid its payload in rows of them.
fn stray_selector(chars: &[char], i: usize) -> bool {
    if !('\u{FE00}'..='\u{FE0F}').contains(&chars[i]) {
        return false;
    }
    match i.checked_sub(1).map(|p| chars[p]) {
        None => true,
        // A keycap: 1, the selector, the enclosing square.
        Some('0'..='9' | '#' | '*') => chars.get(i + 1) != Some(&'\u{20E3}'),
        Some(c) => c.is_ascii() || ('\u{FE00}'..='\u{FE0F}').contains(&c),
    }
}

/// The suspicious characters of one line: (char column, character, kind).
pub fn scan_line(line: &str) -> Vec<(usize, char, Kind)> {
    let mut found = Vec::new();
    if line.is_ascii() {
        return found;
    }
    let chars: Vec<char> = line.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let plain = |n: Option<&char>| n.is_none_or(char::is_ascii);
        let kind = always(c).or_else(|| {
            let around = plain(i.checked_sub(1).and_then(|p| chars.get(p))) && plain(chars.get(i + 1));
            beside_ascii(c).filter(|_| around)
        });
        let kind = kind.or_else(|| stray_selector(&chars, i).then_some(Kind::Invisible));
        if let Some(kind) = kind {
            found.push((i, c, kind));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_from_the_right_are_found() {
        assert!(has_rtl("ab א".chars()) && has_rtl("سلام".chars()) && !has_rtl("ação 世界".chars()));
    }

    fn kinds(line: &str) -> Vec<(usize, Kind)> {
        scan_line(line).into_iter().map(|(i, _, k)| (i, k)).collect()
    }

    #[test]
    fn finds_what_hides() {
        assert_eq!(kinds("if a\u{202E} {"), [(4, Kind::Bidi)]);
        assert_eq!(kinds("é\u{2066}"), [(1, Kind::Bidi)]);
        assert_eq!(kinds("a\u{200B}b"), [(1, Kind::Invisible)]);
        assert_eq!(kinds("x\u{E0101}"), [(1, Kind::Invisible)]);
        assert_eq!(kinds("\u{E000}\u{10FFFD}"), [(0, Kind::PrivateUse), (1, Kind::PrivateUse)]);
        assert_eq!(kinds("a\u{200D}b"), [(1, Kind::Invisible)]);
        assert_eq!(kinds("a\u{200F}"), [(1, Kind::Bidi)]);
    }

    #[test]
    fn variation_selectors() {
        assert_eq!(kinds("a\u{FE01}"), [(1, Kind::Invisible)]);
        assert_eq!(kinds("\u{FE0F}x").len(), 1);
        assert_eq!(kinds("❤\u{FE0F}\u{FE03}\u{FE0A}").len(), 2, "a row of them");
        assert_eq!(kinds("1\u{FE0F}").len(), 1);
        // Emoji, keycaps, and a Han character's chosen form.
        assert!(kinds("❤\u{FE0F} 1\u{FE0F}\u{20E3} #\u{FE0F}\u{20E3} 漢\u{FE00} ☎\u{FE0E}").is_empty());
    }

    #[test]
    fn leaves_real_text_alone() {
        assert!(kinds("plain ascii\r\n").is_empty());
        assert!(kinds("olá, 日本語, Привет").is_empty());
        // Emoji sequences and Persian joiners.
        assert!(kinds("👩\u{200D}💻 ❤\u{FE0F}").is_empty());
        assert!(kinds("می\u{200C}خواهم").is_empty());
        assert!(kinds("שלום\u{200F}").is_empty());
    }
}
