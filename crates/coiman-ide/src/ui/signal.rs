//! Colors that mean something: wrong, right, take care, and for information. For people who
//! don't tell red from green, or blue from yellow, each is swapped for one they can tell from
//! the others (`workbench.color_vision`). The sets were found by simulating how each kind of
//! color blindness sees them; the test below does so again.

use std::sync::atomic::{AtomicU8, Ordering};

use egui::Color32;

/// Which colors are told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vision {
    Standard,
    /// Red and green look alike (protanopia and deuteranopia).
    RedGreen,
    /// Blue and yellow look alike (tritanopia).
    BlueYellow,
}

impl Vision {
    pub fn from_setting(word: &str) -> Self {
        match word.trim() {
            "red_green" => Self::RedGreen,
            "blue_yellow" => Self::BlueYellow,
            _ => Self::Standard,
        }
    }
}

static VISION: AtomicU8 = AtomicU8::new(0);

pub fn set_vision(vision: Vision) {
    VISION.store(vision as u8, Ordering::Relaxed);
}

pub fn vision() -> Vision {
    match VISION.load(Ordering::Relaxed) {
        1 => Vision::RedGreen,
        2 => Vision::BlueYellow,
        _ => Vision::Standard,
    }
}

/// What a color says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meaning {
    Bad,
    Good,
    Care,
    Info,
}

/// The colors the interface and Coiman's extensions use for each meaning.
const USED: [(Meaning, &[u32]); 4] = [
    (Meaning::Bad, &[0xF14C4C, 0xE5484D, 0xE5534B, 0xF85149, 0xE56B5D, 0xC53030]),
    (Meaning::Good, &[0x89D185, 0x73C991, 0x57C06A, 0x4EC96A, 0x4CB86A, 0x2EA043, 0x6BC27A]),
    (Meaning::Care, &[0xCCA700, 0xE2C08D, 0xE2B93C]),
    (Meaning::Info, &[0x3794FF, 0x4FC1FF, 0x0078D4]),
];

const fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// The color of a meaning for `vision`, on a dark or a light theme; `None` keeps the usual one.
fn swapped(meaning: Meaning, vision: Vision, dark: bool) -> Option<Color32> {
    // Bad, good, care, info.
    let set = match (vision, dark) {
        (Vision::Standard, _) => return None,
        (Vision::RedGreen, true) => [0xD37E5B, 0xB4C7FD, 0xF8FE1A, 0xC26CFE],
        (Vision::RedGreen, false) => [0xA85A06, 0x034DFB, 0x47360D, 0x240949],
        (Vision::BlueYellow, true) => [0xFD6048, 0x18FF61, 0xECC41C, 0x858ED5],
        (Vision::BlueYellow, false) => [0xDB0104, 0x058027, 0x672D04, 0x7B11ED],
    };
    Some(hex(set[meaning as usize]))
}

/// A meaning's color, or `usual` when all colors are told apart.
pub fn of(meaning: Meaning, usual: Color32) -> Color32 {
    match vision() {
        Vision::Standard => usual,
        vision => swapped(meaning, vision, super::theme::colors().dark).unwrap_or(usual),
    }
}

/// Removed, added and changed lines, when the theme's own colors for them must be swapped.
pub fn changes(dark: bool) -> Option<[Color32; 3]> {
    let vision = vision();
    Some([
        swapped(Meaning::Bad, vision, dark)?,
        swapped(Meaning::Good, vision, dark)?,
        swapped(Meaning::Care, vision, dark)?,
    ])
}

/// `color` as it should be shown: one that means something may be swapped, any other stays.
pub fn signal(color: Color32) -> Color32 {
    if vision() == Vision::Standard {
        return color;
    }
    let meaning = USED.iter().find(|(_, used)| used.iter().any(|c| hex(*c) == color)).map(|(m, _)| *m);
    meaning.map_or(color, |m| of(m, color))
}

/// The same, see-through: for what lies behind text.
pub fn faint(color: Color32, alpha: u8) -> Color32 {
    let [r, g, b, _] = signal(color).to_array();
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

/// The terminal's red, green and yellow (1 to 3, and 9 to 11 bright): what test runs and
/// `git diff` speak in.
pub fn ansi(index: u8, color: Color32) -> Color32 {
    match index {
        1 | 9 => of(Meaning::Bad, color),
        2 | 10 => of(Meaning::Good, color),
        3 | 11 => of(Meaning::Care, color),
        _ => color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Matrix = [[f64; 3]; 3];
    // Machado, Oliveira and Fernandes 2009, at full severity.
    const PROTAN: Matrix =
        [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]];
    const DEUTAN: Matrix =
        [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]];
    const TRITAN: Matrix =
        [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]];
    const EVERY_COLOR: Matrix = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    fn linear(c: Color32) -> [f64; 3] {
        [c.r(), c.g(), c.b()].map(|v| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        })
    }

    /// CIE Lab of a color as seen through `eyes`.
    fn seen(c: Color32, eyes: &Matrix) -> [f64; 3] {
        let l = linear(c);
        let [r, g, b] = eyes.map(|row| row.iter().zip(l).map(|(a, b)| a * b).sum::<f64>().clamp(0.0, 1.0));
        let f = |t: f64| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
        let x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047);
        let y = f(0.2126 * r + 0.7152 * g + 0.0722 * b);
        let z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
        [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
    }

    fn apart(a: Color32, b: Color32, eyes: &Matrix) -> f64 {
        seen(a, eyes).iter().zip(seen(b, eyes)).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt()
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let light = |c| linear(c).iter().zip([0.2126, 0.7152, 0.0722]).map(|(v, w)| v * w).sum::<f64>();
        let (a, b): (f64, f64) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Each set, as the people it's for see it: every color is apart from the others and from
    /// plain text, wrong from right most of all, and it reads on the background.
    #[test]
    fn the_sets_are_told_apart_by_who_they_are_for() {
        let meanings = [Meaning::Bad, Meaning::Good, Meaning::Care, Meaning::Info];
        for (vision, eyes) in [
            (Vision::RedGreen, [&PROTAN, &DEUTAN, &EVERY_COLOR].as_slice()),
            (Vision::BlueYellow, &[&TRITAN, &EVERY_COLOR]),
        ] {
            for dark in [true, false] {
                let (ground, text) = if dark { (hex(0x1E1E1E), hex(0xD4D4D4)) } else { (hex(0xFFFFFF), hex(0x1E1E1E)) };
                let set = meanings.map(|m| swapped(m, vision, dark).unwrap());
                for (i, a) in set.iter().enumerate() {
                    assert!(contrast(*a, ground) >= 4.5, "{vision:?} {:?} on its ground", meanings[i]);
                    for eyes in eyes {
                        assert!(apart(*a, text, eyes) > 25.0, "{vision:?} {:?} looks like text", meanings[i]);
                        for b in &set[i + 1..] {
                            assert!(apart(*a, *b, eyes) > 25.0, "{vision:?} dark {dark}: {a:?} and {b:?}");
                        }
                        assert!(apart(set[0], set[1], eyes) > 50.0, "{vision:?}: wrong and right");
                    }
                }
            }
        }
        // What this is for: the usual red and green, for someone who doesn't see green.
        assert!(apart(hex(0xF14C4C), hex(0x73C991), &DEUTAN) < 30.0);
    }

    #[test]
    fn only_colors_that_mean_something_are_swapped() {
        assert_eq!(Vision::from_setting("red_green"), Vision::RedGreen);
        assert_eq!(Vision::from_setting("?"), Vision::Standard);
        for (meaning, used) in USED {
            for c in used {
                let found = USED.iter().filter(|(_, all)| all.contains(c)).count();
                assert_eq!(found, 1, "{c:06X} means {meaning:?} and something else");
            }
        }
        assert_eq!(swapped(Meaning::Bad, Vision::Standard, true), None);
    }
}
