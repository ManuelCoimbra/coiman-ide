//! Emojis and flags by name, for `Insert Emoji or Flag`: in English and Portuguese, with
//! the skin tone that was chosen and the ones used last.

use std::path::PathBuf;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const TABLE: &str = include_str!("../../data/emojis.tsv");

/// Recent ones kept.
const RECENT: usize = 24;

/// The skin tones to choose from. The first is the emoji's own yellow.
pub const TONES: [&str; 6] = ["", "🏻", "🏼", "🏽", "🏾", "🏿"];

/// An emoji or a country's flag.
#[derive(Debug)]
pub struct Named {
    text: &'static str,
    /// Comes in skin tones.
    toned: bool,
    /// A country's code.
    pub code: &'static str,
    english: &'static str,
    /// As in Portugal.
    portuguese: &'static str,
    /// As in Brazil, if that is another name.
    brazilian: &'static str,
    /// What to find it by, in lower case and without accents.
    words: &'static str,
}

impl Named {
    /// Its name, in the interface's language if there is one.
    pub fn name(&self) -> &'static str {
        self.name_in(crate::i18n::language())
    }

    fn name_in(&self, language: &str) -> &'static str {
        let named = match language {
            "pt-BR" if !self.brazilian.is_empty() => self.brazilian,
            l if l.starts_with("pt") => self.portuguese,
            _ => self.english,
        };
        if named.is_empty() { self.english } else { named }
    }

    /// The text to insert, in `tone`.
    pub fn spelled(&self, tone: &str) -> String {
        if !self.toned || tone.is_empty() {
            return self.text.to_owned();
        }
        let mut out = String::new();
        let mut toned = false;
        for (i, c) in self.text.chars().enumerate() {
            // The tone takes the place of the mark that asks for the emoji.
            if !(c == '\u{FE0F}' && toned) {
                out.push(c);
            }
            // Between two people, hands have no tone of their own.
            toned = table().tone_bases.contains(c) && !(c == '🤝' && i > 0);
            if toned {
                out.push_str(tone);
            }
        }
        out
    }

    /// How well it fits what was typed: `whole`, and its words. None when it doesn't.
    fn fit(&self, whole: &str, terms: &[&str]) -> Option<u32> {
        let names = [plain(self.english), plain(self.portuguese), plain(self.brazilian)];
        let mut score = if names.iter().any(|n| n == whole) {
            50
        } else if names.iter().any(|n| n.starts_with(whole)) {
            20
        } else {
            0
        };
        // A name that is on screen goes before one in the other language.
        if plain(self.name()).starts_with(whole) {
            score += 10;
        }
        for term in terms {
            score += if self.code.eq_ignore_ascii_case(term) {
                30
            } else if self.words.split(' ').any(|w| w == *term) {
                5
            } else if self.words.split(' ').any(|w| w.starts_with(term)) {
                2
            } else {
                return None;
            };
            if names.iter().any(|n| n.split(' ').any(|w| w == *term)) {
                score += 5;
            }
        }
        Some(score)
    }
}

struct Table {
    tone_bases: &'static str,
    all: Vec<Named>,
}

fn table() -> &'static Table {
    static PARSED: OnceLock<Table> = OnceLock::new();
    PARSED.get_or_init(|| {
        let mut table = Table { tone_bases: "", all: Vec::new() };
        for line in TABLE.lines().filter(|l| !l.starts_with('#')) {
            match line.split('\t').collect::<Vec<_>>()[..] {
                ["tones", bases] => table.tone_bases = bases,
                [text, toned, code, english, portuguese, brazilian, words] => {
                    table.all.push(Named { text, toned: toned == "1", code, english, portuguese, brazilian, words });
                }
                _ => {}
            }
        }
        table
    })
}

/// In lower case and without the accents of names in the table, as its words are.
fn plain(text: &str) -> String {
    let without = |c: char| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        c => c,
    };
    crate::i18n::folded(text).chars().map(without).collect()
}

/// What was chosen before, kept in `<config dir>/emojis.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choices {
    /// One of [`TONES`].
    pub tone: String,
    /// The last ones inserted, newest first, without their tone.
    recent: Vec<String>,
}

impl Choices {
    pub fn load() -> Self {
        let mut read: Self = path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        if !TONES.contains(&read.tone.as_str()) {
            read.tone.clear();
        }
        read
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = path() else { return Ok(()) };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self).unwrap_or_default())
    }

    /// The next skin tone, or the one before.
    pub fn turn_tone(&mut self, back: bool) {
        let at = TONES.iter().position(|t| *t == self.tone).unwrap_or(0);
        self.tone = TONES[(at + if back { TONES.len() - 1 } else { 1 }) % TONES.len()].to_owned();
    }

    /// Puts `inserted` first among the recent ones.
    pub fn used(&mut self, inserted: &str) {
        let Some(named) = table().all.iter().find(|n| n.spelled(&self.tone) == inserted) else { return };
        self.recent.retain(|r| r != named.text);
        self.recent.insert(0, named.text.to_owned());
        self.recent.truncate(RECENT);
    }

    /// Those that fit `query`, best first. All of them for an empty one, after the recent ones.
    pub fn search(&self, query: &str) -> Vec<&'static Named> {
        let all = &table().all;
        let recency = |n: &Named| self.recent.iter().position(|r| r == n.text).unwrap_or(RECENT);
        let whole = plain(query.trim());
        if whole.is_empty() {
            let mut found: Vec<&Named> = all.iter().collect();
            found.sort_by_key(|n| recency(n));
            return found;
        }
        // One that is pasted finds itself, in any tone.
        let bare: String = whole.chars().filter(|&c| c != '\u{FE0F}' && !super::emoji::is_tone(c)).collect();
        if let Some(itself) = all.iter().find(|n| n.text.replace('\u{FE0F}', "") == bare) {
            return vec![itself];
        }
        let terms: Vec<&str> = whole.split([' ', ',', ':', '(', ')']).filter(|t| !t.is_empty()).collect();
        let mut found: Vec<(u32, &Named)> = all.iter().filter_map(|n| Some((n.fit(&whole, &terms)?, n))).collect();
        found.sort_by_key(|(score, n)| (std::cmp::Reverse(*score), recency(n)));
        found.into_iter().map(|(_, n)| n).collect()
    }
}

/// The start of what `before`, a line up to the cursor, asks for with a colon, as in `:rock` or
/// `:thumbs_up`, in characters, and the name in it. The colon starts a word and two letters follow.
pub fn asked_by_colon(before: &str) -> Option<(usize, String)> {
    let (rest, name) = before.rsplit_once(':')?;
    let starts_word = rest.chars().next_back().is_none_or(|c| c.is_whitespace() || "([{\"'*_".contains(c));
    let mut letters = name.chars();
    let fits = letters.next().is_some_and(char::is_alphabetic)
        && letters.next().is_some_and(|c| c.is_alphanumeric() || c == '_')
        && letters.all(|c| c.is_alphanumeric() || c == '_' || c == '-');
    (starts_word && fits).then(|| (rest.chars().count(), name.replace(['_', '-'], " ")))
}

fn path() -> Option<PathBuf> {
    crate::settings::config_dir().map(|d| d.join("emojis.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(choices: &Choices, query: &str) -> String {
        choices.search(query).first().map(|n| n.spelled(&choices.tone)).unwrap_or_default()
    }

    #[test]
    fn found_by_name_in_english_and_portuguese() {
        let choices = Choices::default();
        for (query, text) in [
            ("rocket", "🚀"),
            ("foguete", "🚀"),
            ("foguetão", "🚀"),
            ("polônia", "🇵🇱"),
            ("polónia", "🇵🇱"),
            ("Guatemala", "🇬🇹"),
            ("gt", "🇬🇹"),
            ("japão", "🇯🇵"),
            ("JAPAO", "🇯🇵"),
            ("thumbs up", "👍"),
            ("red heart", "❤\u{FE0F}"),
            ("👍🏽", "👍"),
        ] {
            assert_eq!(first(&choices, query), text, "{query}");
        }
        let names: Vec<_> = choices.search("bra").iter().take(2).map(|n| n.name()).collect();
        assert_eq!(names, ["brain", "Brazil"], "before braço, whose name isn't shown");
        assert!(choices.search("qqqq").is_empty());
        assert!(choices.search("scotland").is_empty(), "the editor marks what regions' flags are made of");
    }

    #[test]
    fn portugal_and_brazil_have_their_own_names() {
        let names = |query: &str| {
            let found = Choices::default().search(query)[0];
            ["pt-PT", "pt-BR", "es"].map(|language| found.name_in(language))
        };
        assert_eq!(names("vn"), ["Vietname", "Vietnã", "Vietnam"]);
        assert_eq!(names("jp"), ["Japão", "Japão", "Japan"]);
    }

    #[test]
    fn a_colon_asks_for_a_name() {
        let asked = |before: &str| asked_by_colon(before).map(|(at, name)| format!("{at} {name}"));
        assert_eq!(asked("Olá :foguete").as_deref(), Some("4 foguete"));
        assert_eq!(asked(":thumbs_up").as_deref(), Some("0 thumbs up"));
        assert_eq!(asked("(:gt").as_deref(), Some("1 gt"));
        for none in ["", ":", ":r", "see:rocket", "std::ro", "at 10:30", " :30", ": rocket", ":rocket launch", ":-)"] {
            assert_eq!(asked(none), None, "{none}");
        }
    }

    #[test]
    fn tones_go_where_unicode_has_them() {
        let tone = |query: &str| first(&Choices { tone: "🏽".to_owned(), ..Choices::default() }, query);
        assert_eq!(tone("👍"), "👍🏽");
        assert_eq!(tone("👩\u{200D}🚀"), "👩🏽\u{200D}🚀");
        assert_eq!(tone("☝\u{FE0F}"), "☝🏽");
        assert_eq!(tone("🕵\u{FE0F}\u{200D}♀\u{FE0F}"), "🕵🏽\u{200D}♀\u{FE0F}");
        assert_eq!(tone("🧑\u{200D}🤝\u{200D}🧑"), "🧑🏽\u{200D}🤝\u{200D}🧑🏽");
        assert_eq!(tone("🚀"), "🚀");
        assert_eq!(tone("🇬🇹"), "🇬🇹");
    }

    #[test]
    fn recent_ones_come_first_in_the_tone_of_now() {
        let mut choices = Choices { tone: "🏿".to_owned(), ..Choices::default() };
        choices.used("👍🏿");
        choices.used("🚀");
        choices.used("👍🏿");
        choices.used("not an emoji");
        choices.turn_tone(false);
        assert_eq!(choices.tone, "");
        choices.turn_tone(true);
        choices.turn_tone(true);
        assert_eq!(choices.tone, "🏾");
        let all = choices.search("");
        assert_eq!(all[..2].iter().map(|n| n.spelled(&choices.tone)).collect::<Vec<_>>(), ["👍🏾", "🚀"]);
        assert_eq!(all.len(), table().all.len());
        for n in 0..40 {
            choices.used(&all[n + 200].spelled(&choices.tone));
        }
        assert_eq!(choices.recent.len(), RECENT);
    }

    /// Each is one picture in the editor, in every tone.
    #[test]
    fn each_is_one_picture() {
        assert!(table().all.len() > 1_900);
        for named in &table().all {
            for tone in TONES {
                let text = named.spelled(tone);
                assert_eq!(super::super::emoji::picture_len(text.chars()), text.chars().count(), "{text}");
            }
        }
    }
}
