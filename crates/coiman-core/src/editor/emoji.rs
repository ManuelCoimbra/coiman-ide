//! Emoji and flags that are several characters and one picture: 👍🏽, 👩‍🚀, ❤️, 1️⃣, 🇵🇹.
//! They take the columns of one, and the cursor steps over them whole.

const JOINER: char = '\u{200D}';
const AS_EMOJI: char = '\u{FE0F}';
const KEYCAP: char = '\u{20E3}';
/// More than Unicode's longest emoji has (10 characters).
const LONGEST: usize = 24;

/// Whether `c` can begin an emoji, or follow a joiner in one. Some signs of these blocks are no
/// emoji, but nothing is joined to those.
pub fn is_emoji(c: char) -> bool {
    matches!(c as u32,
        0xA9 | 0xAE | 0x203C | 0x2049 | 0x2122 | 0x2139 | 0x2190..=0x21FF | 0x2300..=0x23FF | 0x24C2
        | 0x25A0..=0x27BF | 0x2900..=0x297F | 0x2B00..=0x2BFF | 0x3030 | 0x303D | 0x3297 | 0x3299
        | 0x1F000..=0x1F1E5 | 0x1F200..=0x1FAFF)
}

/// Whether `c` is one of the letters that make a country's flag, two by two.
pub fn is_flag_letter(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&c)
}

/// Whether `c` gives the emoji before it a skin tone.
pub fn is_tone(c: char) -> bool {
    ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)
}

fn is_keycap_base(c: char) -> bool {
    matches!(c, '0'..='9' | '#' | '*')
}

/// How many of `chars`, from the first on, make one picture. 1 for all other text.
pub fn picture_len(chars: impl Iterator<Item = char>) -> usize {
    let mut chars = chars.peekable();
    let Some(first) = chars.next() else { return 0 };
    if is_flag_letter(first) {
        return 1 + usize::from(chars.peek().is_some_and(|&c| is_flag_letter(c)));
    }
    if is_keycap_base(first) {
        let selector = usize::from(chars.next_if_eq(&AS_EMOJI).is_some());
        return if chars.peek() == Some(&KEYCAP) { 2 + selector } else { 1 };
    }
    if !is_emoji(first) {
        return 1;
    }
    let mut len = 1;
    while let Some(c) = chars.next() {
        if c == AS_EMOJI || is_tone(c) {
            len += 1;
        } else if c == JOINER && chars.next_if(|&n| is_emoji(n)).is_some() {
            len += 2;
        } else {
            break;
        }
    }
    len
}

/// Where the picture that has the characters on both sides of `pos` starts and ends.
/// `None` where nothing is cut in two.
pub fn picture_around(text: ropey::RopeSlice<'_>, pos: usize) -> Option<(usize, usize)> {
    let part =
        |c: char| c == JOINER || c == AS_EMOJI || c == KEYCAP || is_flag_letter(c) || is_emoji(c) || is_keycap_base(c);
    if pos == 0 || pos >= text.len_chars() || !part(text.char(pos)) || text.char(pos).is_ascii() {
        return None;
    }
    // Flags are counted from the first letter of their row, others from a little before.
    let mut start = pos;
    let mut before = text.chars_at(pos);
    while let Some(c) = before.prev().filter(|&c| part(c)) {
        if pos - start >= LONGEST && !is_flag_letter(c) {
            break;
        }
        start -= 1;
    }
    while start < pos {
        let end = start + picture_len(text.chars_at(start));
        if end > pos {
            return Some((start, end));
        }
        start = end;
    }
    None
}

/// Counts columns along a line, a character at a time.
#[derive(Clone, Copy, Default)]
pub struct Columns {
    pub col: usize,
    /// The cells of the picture being read.
    picture: Option<usize>,
    joined: bool,
    keycap_base: bool,
}

impl Columns {
    pub fn at(col: usize) -> Self {
        Self { col, ..Self::default() }
    }

    /// The cells `c` adds, which starts at column `self.col`; that moves on.
    pub fn add(&mut self, c: char) -> usize {
        let joined = std::mem::take(&mut self.joined);
        let keycap_base = std::mem::replace(&mut self.keycap_base, is_keycap_base(c));
        // A picture is two cells wide, whatever it is made of.
        let grown = self.picture.map(|cells| 2_usize.saturating_sub(cells));
        let cells = match grown {
            _ if c.is_ascii() => {
                self.picture = None;
                super::buffer::char_width(c, self.col)
            }
            Some(_) if c == JOINER => {
                self.joined = true;
                0
            }
            Some(more) if c == AS_EMOJI || is_tone(c) || (joined && is_emoji(c)) => {
                self.picture = self.picture.max(Some(2));
                more
            }
            _ if keycap_base && c == AS_EMOJI => {
                self.keycap_base = true;
                0
            }
            _ if keycap_base && c == KEYCAP => 1,
            _ => {
                let cells = super::buffer::char_width(c, self.col);
                self.picture = is_emoji(c).then_some(cells);
                cells
            }
        };
        self.col += cells;
        cells
    }

    /// Whether the character added last belongs to the picture of the one before.
    pub fn continues(before: Self, c: char) -> bool {
        (before.picture.is_some() && (c == JOINER || c == AS_EMOJI || is_tone(c) || (before.joined && is_emoji(c))))
            || (before.keycap_base && (c == AS_EMOJI || c == KEYCAP))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE_PICTURE: [&str; 13] = [
        "😀",
        "👍🏽",
        "👩\u{200D}🚀",
        "👩🏽\u{200D}🚀",
        "❤\u{FE0F}",
        "❤\u{FE0F}\u{200D}🔥",
        "🏃🏾\u{200D}♀\u{FE0F}",
        "1\u{FE0F}\u{20E3}",
        "👩🏻\u{200D}❤\u{FE0F}\u{200D}💋\u{200D}👨🏿",
        "🏳\u{FE0F}\u{200D}🌈",
        "🇵🇹",
        "☝🏿",
        "©\u{FE0F}",
    ];

    #[test]
    fn a_picture_takes_two_columns() {
        for text in ONE_PICTURE {
            assert_eq!(picture_len(text.chars()), text.chars().count(), "{text}");
            assert_eq!(super::super::buffer::visual_width(text.chars()), 2, "{text}");
            let twice = format!("a{text}{text}b");
            assert_eq!(super::super::buffer::visual_width(twice.chars()), 6, "{twice}");
        }
    }

    #[test]
    fn other_text_keeps_its_columns() {
        for (text, cells) in
            [("▶ x", 3), ("1#", 2), ("日本", 4), ("e\u{301}", 1), ("👍👍", 4), ("می\u{200C}خ", 3), ("❤x", 2)]
        {
            assert_eq!(super::super::buffer::visual_width(text.chars()), cells, "{text}");
        }
        assert_eq!(picture_len("12".chars()), 1);
        assert_eq!(picture_len("👍👍".chars()), 1);
        assert_eq!(picture_len("👩\u{200D}x".chars()), 1);
        assert_eq!(picture_len("".chars()), 0);
    }

    #[test]
    fn finds_the_picture_that_a_position_cuts() {
        for text in ONE_PICTURE {
            let len = text.chars().count();
            let rope = ropey::Rope::from_str(&format!("1{text}{text}1x"));
            for pos in 0..=rope.len_chars() {
                let inside = [1, 1 + len].into_iter().find(|&s| s < pos && pos < s + len).map(|s| (s, s + len));
                assert_eq!(picture_around(rope.slice(..), pos), inside, "{text} at {pos}");
            }
        }
        // The third letter begins the second flag, however long the row.
        let flags = ropey::Rope::from_str(&"🇵🇹".repeat(40));
        assert_eq!(picture_around(flags.slice(..), 61), Some((60, 62)));
        assert_eq!(picture_around(flags.slice(..), 60), None);
    }
}
