//! Color themes. Built in: Coiman Dark and Coiman Light (the icon's colors), Olive Console
//! (olive panels with raised and sunken edges, as game menus and consoles of the early 2000s
//! looked), Green Terminal and Amber Terminal (a phosphor screen's one color on black) and VS
//! Code's "Dark Modern"; any VS Code color theme (`.json`, comments and trailing commas allowed,
//! `include` chains followed) can be loaded for workbench colors and token colors.
//! Installed VS Code themes are discovered for the Color Theme picker.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use serde_json::{Map, Value};

/// Workbench and editor colors, generic over the color type so a UI can
/// convert them once (see [`Palette::map`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette<C = Color> {
    pub dark: bool,
    /// How widgets and frames are drawn, beyond their colors.
    pub style: Style,
    pub editor_bg: C,
    pub editor_fg: C,
    pub sidebar_bg: C,
    pub activity_bg: C,
    pub tab_active_bg: C,
    pub tab_inactive_bg: C,
    pub tab_active_fg: C,
    pub tab_inactive_fg: C,
    pub accent: C,
    pub status_bg: C,
    pub status_fg: C,
    pub border: C,
    pub text: C,
    pub text_dim: C,
    pub line_number: C,
    pub line_number_active: C,
    pub modified: C,
    /// Semantic diff colors, used by agent edit previews.
    pub added: C,
    pub removed: C,
    pub selection: C,
    pub cursor: C,
    pub indent_guide: C,
    /// The indent guide of the block holding the cursor.
    pub indent_guide_active: C,
    pub current_line: C,
    pub bracket_match: C,
    pub rainbow: [C; 3],
    /// A closing bracket with nothing to close, or the wrong kind.
    pub bracket_unexpected: C,
    pub widget_bg: C,
    pub hover_bg: C,
}

impl<C: Copy> Palette<C> {
    /// The same palette with every color converted by `f`.
    pub fn map<D>(&self, f: impl Fn(C) -> D) -> Palette<D> {
        Palette {
            dark: self.dark,
            style: self.style,
            editor_bg: f(self.editor_bg),
            editor_fg: f(self.editor_fg),
            sidebar_bg: f(self.sidebar_bg),
            activity_bg: f(self.activity_bg),
            tab_active_bg: f(self.tab_active_bg),
            tab_inactive_bg: f(self.tab_inactive_bg),
            tab_active_fg: f(self.tab_active_fg),
            tab_inactive_fg: f(self.tab_inactive_fg),
            accent: f(self.accent),
            status_bg: f(self.status_bg),
            status_fg: f(self.status_fg),
            border: f(self.border),
            text: f(self.text),
            text_dim: f(self.text_dim),
            line_number: f(self.line_number),
            line_number_active: f(self.line_number_active),
            modified: f(self.modified),
            added: f(self.added),
            removed: f(self.removed),
            selection: f(self.selection),
            cursor: f(self.cursor),
            indent_guide: f(self.indent_guide),
            indent_guide_active: f(self.indent_guide_active),
            current_line: f(self.current_line),
            bracket_match: f(self.bracket_match),
            rainbow: self.rainbow.map(&f),
            bracket_unexpected: f(self.bracket_unexpected),
            widget_bg: f(self.widget_bg),
            hover_bg: f(self.hover_bg),
        }
    }
}

impl Palette<Color> {
    /// The same theme for the island layout: panels share the editor's color, and stand
    /// on a canvas a little darker, which also takes the bars around them.
    pub fn islands(&self) -> Self {
        let shade = |c: Color, by: f32| {
            let channel = |v: u8| (f32::from(v) * (1.0 - by)).round() as u8;
            Color { r: channel(c.r), g: channel(c.g), b: channel(c.b), a: c.a }
        };
        let canvas = shade(self.editor_bg, if self.dark { 0.3 } else { 0.07 });
        Self {
            sidebar_bg: self.editor_bg,
            activity_bg: canvas,
            status_bg: canvas,
            status_fg: self.text_dim,
            tab_active_bg: self.editor_bg,
            tab_inactive_bg: self.editor_bg,
            ..*self
        }
    }
}

/// An sRGB color with unmultiplied alpha (UI-toolkit independent).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const WHITE: Color = Color::from_rgb(255, 255, 255);

    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// How a theme draws widgets and frames, beyond their colors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Style {
    /// Flat fills and thin lines, as VS Code.
    #[default]
    Flat,
    /// Square corners and 1-pixel edges: buttons and windows raised (light above and left,
    /// dark below and right), text fields and pressed buttons sunken, separators etched.
    Bevel,
    /// A phosphor screen: square outlines, one fixed-width font for everything, text with a
    /// faint halo, and faint lines across the window.
    Terminal,
}

const fn rgb(hex: u32) -> Color {
    Color::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const DARK: Palette = Palette {
    dark: true,
    style: Style::Flat,
    editor_bg: rgb(0x1f1f1f),
    editor_fg: rgb(0xcccccc),
    sidebar_bg: rgb(0x181818),
    activity_bg: rgb(0x181818),
    tab_active_bg: rgb(0x1f1f1f),
    tab_inactive_bg: rgb(0x181818),
    tab_active_fg: rgb(0xffffff),
    tab_inactive_fg: rgb(0x9d9d9d),
    accent: rgb(0x0078d4),
    status_bg: rgb(0x007acc),
    status_fg: rgb(0xffffff),
    border: rgb(0x2b2b2b),
    text: rgb(0xcccccc),
    text_dim: rgb(0x858585),
    line_number: rgb(0x6e7681),
    line_number_active: rgb(0xcccccc),
    modified: rgb(0xe2c08d),
    added: rgb(0x81b1ff),
    removed: rgb(0xf14c4c),
    selection: rgb(0x264f78),
    cursor: rgb(0xaeafad),
    indent_guide: rgb(0x404040),
    indent_guide_active: rgb(0x707070),
    current_line: rgb(0x282828),
    bracket_match: rgb(0x888888),
    rainbow: [rgb(0xffd700), rgb(0xda70d6), rgb(0x179fff)],
    bracket_unexpected: rgb(0xff1212),
    widget_bg: rgb(0x313131),
    hover_bg: rgb(0x2a2d2e),
};

/// Coiman Dark: the icon's colors. Its navy behind everything, its electric blue for
/// what's picked, focused or pointed at, and text a blue-tinted white.
const COIMAN: Palette = Palette {
    dark: true,
    style: Style::Flat,
    editor_bg: rgb(0x0f1a33),
    editor_fg: rgb(0xd5def0),
    sidebar_bg: rgb(0x0c1630),
    activity_bg: rgb(0x0a1328),
    tab_active_bg: rgb(0x0f1a33),
    tab_inactive_bg: rgb(0x0c1630),
    tab_active_fg: rgb(0xffffff),
    tab_inactive_fg: rgb(0x8a9bbf),
    accent: rgb(0x2f8cff),
    status_bg: rgb(0x2f8cff),
    status_fg: rgb(0xffffff),
    border: rgb(0x1d2b4d),
    text: rgb(0xd5def0),
    text_dim: rgb(0x8090b4),
    line_number: rgb(0x4b5c82),
    line_number_active: rgb(0xd5def0),
    modified: rgb(0xf2c46d),
    added: rgb(0x8bd5a0),
    removed: rgb(0xff7b72),
    selection: rgb(0x1f4b91),
    cursor: rgb(0x5aa9ff),
    indent_guide: rgb(0x1f2c4a),
    indent_guide_active: rgb(0x3b5382),
    current_line: rgb(0x14213f),
    bracket_match: rgb(0x4f6a9a),
    rainbow: [rgb(0xffd54a), rgb(0xc792ea), rgb(0x5aa9ff)],
    bracket_unexpected: rgb(0xff4d4d),
    widget_bg: rgb(0x16233f),
    hover_bg: rgb(0x1a2a4c),
};

/// Coiman Light: the icon's blue on white, with its navy for text, so a computer in light
/// mode gets the same family of colors as one in dark mode.
const COIMAN_LIGHT: Palette = Palette {
    dark: false,
    style: Style::Flat,
    editor_bg: rgb(0xffffff),
    editor_fg: rgb(0x1b2540),
    sidebar_bg: rgb(0xf3f6fc),
    activity_bg: rgb(0xe9eef8),
    tab_active_bg: rgb(0xffffff),
    tab_inactive_bg: rgb(0xf3f6fc),
    tab_active_fg: rgb(0x0f1a33),
    tab_inactive_fg: rgb(0x5c6b8a),
    accent: rgb(0x1f6fe0),
    status_bg: rgb(0x1f6fe0),
    status_fg: rgb(0xffffff),
    border: rgb(0xdbe2ee),
    text: rgb(0x1b2540),
    text_dim: rgb(0x5c6b8a),
    line_number: rgb(0x8a97b3),
    line_number_active: rgb(0x0f1a33),
    modified: rgb(0x9a6700),
    added: rgb(0x2e7d32),
    removed: rgb(0xc62828),
    selection: rgb(0xcfe2ff),
    cursor: rgb(0x1f6fe0),
    indent_guide: rgb(0xdde4f0),
    indent_guide_active: rgb(0x9fb0d0),
    current_line: rgb(0xf0f4fb),
    bracket_match: rgb(0xc3d0e6),
    rainbow: [rgb(0x0431fa), rgb(0x319331), rgb(0x7b3814)],
    bracket_unexpected: rgb(0xe51400),
    widget_bg: rgb(0xffffff),
    hover_bg: rgb(0xe8effa),
};

/// The theme for a computer in dark mode, when none is chosen; also what settings from
/// before the window followed the system keep.
pub const DEFAULT_THEME: &str = "Coiman Dark";
/// The theme for a computer in light mode (or one that can't tell), when none is chosen.
pub const DEFAULT_LIGHT_THEME: &str = "Coiman Light";
/// The Color Theme picker's entry for following the system: it saves an empty name.
pub const FOLLOW_SYSTEM: &str = "Follow system (light or dark)";

/// The themes built in, by name: (name, theme).
pub fn built_in_names() -> [&'static str; 6] {
    ["Coiman Dark", "Coiman Light", "Olive Console", "Green Terminal", "Amber Terminal", "Dark Modern"]
}

/// True when `name`, from the `workbench.color_theme` setting, leaves the theme to the
/// system's light or dark mode: it's empty, or the picker's entry for that.
pub fn follows_system(name: &str) -> bool {
    name.trim().is_empty() || name.trim().eq_ignore_ascii_case(FOLLOW_SYSTEM)
}

/// The theme `name` means: itself, or when it follows the system, Coiman Dark or Coiman
/// Light by the system's mode (light when that isn't known).
pub fn effective_name(name: &str, system_dark: Option<bool>) -> &str {
    match (follows_system(name), system_dark) {
        (false, _) => name,
        (true, Some(true)) => DEFAULT_THEME,
        (true, _) => DEFAULT_LIGHT_THEME,
    }
}

/// Coiman Dark: Dark Modern's code colors on the icon's navy and blue.
pub fn coiman() -> Theme {
    Theme { name: "Coiman Dark".to_owned(), palette: COIMAN, ..builtin() }
}

/// Coiman Light: Light Modern's code colors on the icon's blue and white.
pub fn coiman_light() -> Theme {
    Theme {
        name: "Coiman Light".to_owned(),
        palette: COIMAN_LIGHT,
        rules: token_rules(LIGHT_RULES),
        semantic: semantic_rules(LIGHT_SEMANTIC),
    }
}

/// Olive Console: olive-green panels, khaki text and a mustard accent, with raised and sunken
/// edges, as game menus and developer consoles of the early 2000s looked.
pub fn olive_console() -> Theme {
    Theme {
        name: "Olive Console".to_owned(),
        palette: OLIVE,
        rules: token_rules(OLIVE_RULES),
        semantic: semantic_rules(OLIVE_SEMANTIC),
    }
}

const OLIVE: Palette = Palette {
    dark: true,
    style: Style::Bevel,
    editor_bg: rgb(0x3e4637),
    editor_fg: rgb(0xd8ded3),
    sidebar_bg: rgb(0x4c5844),
    activity_bg: rgb(0x454f3e),
    tab_active_bg: rgb(0x4c5844),
    tab_inactive_bg: rgb(0x3e4637),
    tab_active_fg: rgb(0xd8ded3),
    tab_inactive_fg: rgb(0xa0aa95),
    accent: rgb(0xc4b550),
    status_bg: rgb(0x4c5844),
    status_fg: rgb(0xd8ded3),
    border: rgb(0x292e23),
    text: rgb(0xd8ded3),
    text_dim: rgb(0xa0aa95),
    line_number: rgb(0x8a967d),
    line_number_active: rgb(0xc4b550),
    modified: rgb(0xc4b550),
    added: rgb(0x9cc46a),
    removed: rgb(0xd8725a),
    selection: rgb(0x6b6528),
    cursor: rgb(0xc4b550),
    indent_guide: rgb(0x4f5a46),
    indent_guide_active: rgb(0x7d8a70),
    current_line: rgb(0x444d3d),
    bracket_match: rgb(0x5e6b52),
    rainbow: [rgb(0xc4b550), rgb(0x9cc46a), rgb(0xd39b5b)],
    bracket_unexpected: rgb(0xe0603a),
    widget_bg: rgb(0x4c5844),
    hover_bg: rgb(0x5a6650),
};

/// Olive Console's code colors: khaki, sage and mustard on olive.
const OLIVE_RULES: &[(&str, u32, bool)] = &[
    ("comment", 0x8e9a82, false),
    ("string", 0xd6c27a, false),
    ("constant.numeric", 0xe0a96d, false),
    ("constant.language", 0xe0a96d, false),
    ("constant.character.escape", 0xd39b5b, false),
    ("keyword", 0xa9c97f, false),
    ("keyword.control", 0xc4b550, false),
    ("keyword.operator", 0xd8ded3, false),
    ("storage", 0xa9c97f, false),
    ("storage.type", 0xa9c97f, false),
    ("entity.name.function", 0xeee2a8, false),
    ("support.function", 0xeee2a8, false),
    ("entity.name.type", 0x9fc7b0, false),
    ("support.type", 0x9fc7b0, false),
    ("entity.name.tag", 0xa9c97f, false),
    ("entity.other.attribute-name", 0xd6c27a, false),
    ("variable", 0xd8ded3, false),
    ("variable.language", 0xa9c97f, false),
    ("variable.other.constant", 0xe0a96d, false),
    ("support.type.property-name", 0xc9d3bd, false),
    ("markup.heading", 0xc4b550, false),
    ("markup.inline.raw", 0xd6c27a, false),
    ("markup.underline.link", 0xc4b550, false),
    ("punctuation.definition.tag", 0x8e9a82, false),
];

/// Olive Console's semantic colors: kinds of type told apart in sage and pale greens.
const OLIVE_SEMANTIC: &[(&str, Option<u32>, bool)] = &[
    ("class", Some(0x9fc7b0), false),
    ("struct", Some(0xb5d199), false),
    ("interface", Some(0xc3d6ab), false),
    ("enum", Some(0xc3d6ab), false),
    ("typeParameter", Some(0xc3d6ab), false),
    ("enumMember", Some(0xe0a96d), false),
    ("variable.readonly", Some(0xe0a96d), false),
    ("property.readonly", Some(0xe0a96d), false),
    ("*.deprecated", None, true),
];

/// The colors of a phosphor screen, from dim to bright, with red kept for errors.
struct Phosphor {
    black: u32,
    shade: u32,
    deep: u32,
    low: u32,
    dim: u32,
    mid: u32,
    text: u32,
    warm: u32,
    bright: u32,
    white: u32,
    red: u32,
}

const GREEN_TERMINAL: Phosphor = Phosphor {
    black: 0x070c08,
    shade: 0x0a110b,
    deep: 0x0f1a10,
    low: 0x123d1e,
    dim: 0x1f6b35,
    mid: 0x2f9a4c,
    text: 0x41e06a,
    warm: 0xb8ff6a,
    bright: 0x7dff9b,
    white: 0xd0ffd8,
    red: 0xff5f56,
};

const AMBER_TERMINAL: Phosphor = Phosphor {
    black: 0x0c0803,
    shade: 0x120c04,
    deep: 0x1a1207,
    low: 0x3a280c,
    dim: 0x6b4a16,
    mid: 0x9a6a1f,
    text: 0xf0a830,
    warm: 0xffe08a,
    bright: 0xffd27a,
    white: 0xfff0c8,
    red: 0xff6a4a,
};

/// A phosphor screen's theme: one color in shades on black, in the Terminal style.
fn terminal(name: &str, c: &Phosphor) -> Theme {
    let palette = Palette {
        dark: true,
        style: Style::Terminal,
        editor_bg: rgb(c.shade),
        editor_fg: rgb(c.text),
        sidebar_bg: rgb(c.shade),
        activity_bg: rgb(c.black),
        tab_active_bg: rgb(c.deep),
        tab_inactive_bg: rgb(c.shade),
        tab_active_fg: rgb(c.bright),
        tab_inactive_fg: rgb(c.mid),
        accent: rgb(c.bright),
        status_bg: rgb(c.shade),
        status_fg: rgb(c.text),
        border: rgb(c.dim),
        text: rgb(c.text),
        text_dim: rgb(c.mid),
        line_number: rgb(c.dim),
        line_number_active: rgb(c.bright),
        modified: rgb(c.warm),
        added: rgb(c.bright),
        removed: rgb(c.red),
        selection: rgb(c.low),
        cursor: rgb(c.bright),
        indent_guide: rgb(c.deep),
        indent_guide_active: rgb(c.dim),
        current_line: rgb(c.deep),
        bracket_match: rgb(c.low),
        rainbow: [rgb(c.bright), rgb(c.text), rgb(c.warm)],
        bracket_unexpected: rgb(c.red),
        widget_bg: rgb(c.shade),
        hover_bg: rgb(c.low),
    };
    // Code told apart by brightness, as a one-color screen can.
    let rules: Vec<(&str, u32, bool)> = vec![
        ("comment", c.mid, true),
        ("string", c.warm, false),
        ("constant.numeric", c.white, false),
        ("constant.language", c.white, false),
        ("constant.character.escape", c.warm, false),
        ("keyword", c.bright, false),
        ("keyword.control", c.bright, false),
        ("keyword.operator", c.text, false),
        ("storage", c.bright, false),
        ("storage.type", c.bright, false),
        ("entity.name.function", c.white, false),
        ("support.function", c.white, false),
        ("entity.name.type", c.warm, false),
        ("support.type", c.warm, false),
        ("entity.name.tag", c.bright, false),
        ("entity.other.attribute-name", c.warm, false),
        ("variable", c.text, false),
        ("variable.language", c.bright, false),
        ("variable.other.constant", c.white, false),
        ("support.type.property-name", c.text, false),
        ("markup.heading", c.bright, false),
        ("markup.inline.raw", c.warm, false),
        ("markup.underline.link", c.white, false),
        ("punctuation.definition.tag", c.mid, false),
    ];
    let semantic: Vec<(&str, Option<u32>, bool)> = vec![
        ("class", Some(c.warm), false),
        ("struct", Some(c.warm), false),
        ("interface", Some(c.warm), false),
        ("enum", Some(c.warm), false),
        ("typeParameter", Some(c.warm), false),
        ("enumMember", Some(c.white), false),
        ("variable.readonly", Some(c.white), false),
        ("property.readonly", Some(c.white), false),
        ("*.deprecated", None, true),
    ];
    Theme { name: name.to_owned(), palette, rules: token_rules(&rules), semantic: semantic_rules(&semantic) }
}

const LIGHT: Palette = Palette {
    dark: false,
    style: Style::Flat,
    editor_bg: rgb(0xffffff),
    editor_fg: rgb(0x3b3b3b),
    sidebar_bg: rgb(0xf8f8f8),
    activity_bg: rgb(0xf8f8f8),
    tab_active_bg: rgb(0xffffff),
    tab_inactive_bg: rgb(0xf8f8f8),
    tab_active_fg: rgb(0x3b3b3b),
    tab_inactive_fg: rgb(0x868686),
    accent: rgb(0x005fb8),
    status_bg: rgb(0x007acc),
    status_fg: rgb(0xffffff),
    border: rgb(0xe5e5e5),
    text: rgb(0x3b3b3b),
    text_dim: rgb(0x767676),
    line_number: rgb(0x6e7681),
    line_number_active: rgb(0x171184),
    modified: rgb(0x895503),
    added: rgb(0x2e7d32),
    removed: rgb(0xc62828),
    selection: rgb(0xadd6ff),
    cursor: rgb(0x000000),
    indent_guide: rgb(0xd3d3d3),
    indent_guide_active: rgb(0x939393),
    current_line: rgb(0xeeeeee),
    bracket_match: rgb(0xb9b9b9),
    rainbow: [rgb(0x0431fa), rgb(0x319331), rgb(0x7b3814)],
    bracket_unexpected: rgb(0xff1212),
    widget_bg: rgb(0xffffff),
    hover_bg: rgb(0xf2f2f2),
};

/// One `tokenColors` rule: a TextMate scope (no selectors) and its style.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenRule {
    pub scope: String,
    pub color: Option<Color>,
    pub italic: bool,
    pub bold: bool,
}

pub struct Theme {
    pub name: String,
    pub palette: Palette,
    /// In file order; later rules win ties, as in VS Code.
    pub rules: Vec<TokenRule>,
    /// VS Code's `semanticTokenColors`: selectors such as `class`, `*.deprecated` or
    /// `variable.readonly`, with what they look like.
    pub semantic: Vec<SemanticRule>,
}

/// One `semanticTokenColors` entry.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticRule {
    /// The token type, or `*` for any.
    pub token_type: String,
    /// Modifiers the token must all have.
    pub modifiers: Vec<String>,
    pub color: Option<Color>,
    pub italic: Option<bool>,
    pub strike: Option<bool>,
}

/// How a semantic token looks: color, italic and struck through.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SemanticStyle {
    pub color: Option<Color>,
    pub italic: bool,
    pub strike: bool,
}

impl SemanticRule {
    /// From a selector like `class.declaration:typescript` and its value.
    pub fn parse(selector: &str, value: &Value) -> Option<Self> {
        let selector = selector.split(':').next()?.trim();
        let mut parts = selector.split('.');
        let token_type = parts.next()?.to_owned();
        let modifiers = parts.map(str::to_owned).collect();
        let (color, italic, strike) = match value {
            Value::String(c) => (parse_color(c), None, None),
            Value::Object(o) => {
                let color = o.get("foreground").and_then(Value::as_str).and_then(parse_color);
                let flag = |k: &str| o.get(k).and_then(Value::as_bool);
                let style = o.get("fontStyle").and_then(Value::as_str);
                let italic = flag("italic").or_else(|| style.map(|s| s.contains("italic")));
                let strike = flag("strikethrough").or_else(|| style.map(|s| s.contains("strikethrough")));
                (color, italic, strike)
            }
            _ => return None,
        };
        Some(Self { token_type, modifiers, color, italic, strike })
    }
}

/// How a token of `token_type` with `modifiers` looks under the theme's semantic rules,
/// VS Code's way: each of color, italic and strikethrough from the most specific rule
/// that sets it (more modifiers, then a named type over `*`, then the later rule).
pub fn semantic_style(theme: &Theme, token_type: &str, modifiers: &[&str]) -> SemanticStyle {
    let mut best: [Option<(usize, usize)>; 3] = [None; 3];
    for (i, rule) in theme.semantic.iter().enumerate() {
        let type_ok = rule.token_type == "*" || rule.token_type == token_type;
        if !type_ok || !rule.modifiers.iter().all(|m| modifiers.contains(&m.as_str())) {
            continue;
        }
        let score = rule.modifiers.len() * 2 + usize::from(rule.token_type != "*");
        let sets = [rule.color.is_some(), rule.italic.is_some(), rule.strike.is_some()];
        for (slot, set) in best.iter_mut().zip(sets) {
            if set && slot.is_none_or(|(s, _)| score >= s) {
                *slot = Some((score, i));
            }
        }
    }
    let rule = |slot: Option<(usize, usize)>| slot.map(|(_, i)| &theme.semantic[i]);
    SemanticStyle {
        color: rule(best[0]).and_then(|r| r.color),
        italic: rule(best[1]).and_then(|r| r.italic).unwrap_or(false),
        strike: rule(best[2]).and_then(|r| r.strike).unwrap_or(false),
    }
}

/// Dark+ token colors (the syntax colors behind "Dark Modern").
const BUILTIN_RULES: &[(&str, u32, bool)] = &[
    ("comment", 0x6a9955, false),
    ("string", 0xce9178, false),
    ("constant.numeric", 0xb5cea8, false),
    ("constant.language", 0x569cd6, false),
    ("constant.character.escape", 0xd7ba7d, false),
    ("keyword", 0x569cd6, false),
    ("keyword.control", 0xc586c0, false),
    ("keyword.operator", 0xd4d4d4, false),
    ("storage", 0x569cd6, false),
    ("storage.type", 0x569cd6, false),
    ("entity.name.function", 0xdcdcaa, false),
    ("support.function", 0xdcdcaa, false),
    ("entity.name.type", 0x4ec9b0, false),
    ("support.type", 0x4ec9b0, false),
    ("entity.name.tag", 0x569cd6, false),
    ("entity.other.attribute-name", 0x9cdcfe, false),
    ("variable", 0x9cdcfe, false),
    ("variable.language", 0x569cd6, false),
    ("variable.other.constant", 0x4fc1ff, false),
    ("support.type.property-name", 0x9cdcfe, false),
    ("markup.heading", 0x569cd6, false),
    ("markup.inline.raw", 0xce9178, false),
    ("markup.underline.link", 0x3794ff, false),
    ("punctuation.definition.tag", 0x808080, false),
];

/// Semantic colors behind "Dark Modern", as Visual Studio 2022 tells kinds of type apart:
/// classes teal, structs green, interfaces, enums and type parameters pale green,
/// constants and enum members light blue. Deprecated code is struck through everywhere.
const BUILTIN_SEMANTIC: &[(&str, Option<u32>, bool)] = &[
    ("class", Some(0x4ec9b0), false),
    ("struct", Some(0x86c691), false),
    ("interface", Some(0xb8d7a3), false),
    ("enum", Some(0xb8d7a3), false),
    ("typeParameter", Some(0xb8d7a3), false),
    ("enumMember", Some(0x4fc1ff), false),
    ("variable.readonly", Some(0x4fc1ff), false),
    ("property.readonly", Some(0x4fc1ff), false),
    ("*.deprecated", None, true),
];

/// Light+ token colors (the syntax colors behind "Light Modern").
const LIGHT_RULES: &[(&str, u32, bool)] = &[
    ("comment", 0x008000, false),
    ("string", 0xa31515, false),
    ("constant.numeric", 0x098658, false),
    ("constant.language", 0x0000ff, false),
    ("constant.character.escape", 0xee0000, false),
    ("keyword", 0x0000ff, false),
    ("keyword.control", 0xaf00db, false),
    ("keyword.operator", 0x000000, false),
    ("storage", 0x0000ff, false),
    ("storage.type", 0x0000ff, false),
    ("entity.name.function", 0x795e26, false),
    ("support.function", 0x795e26, false),
    ("entity.name.type", 0x267f99, false),
    ("support.type", 0x267f99, false),
    ("entity.name.tag", 0x800000, false),
    ("entity.other.attribute-name", 0xe50000, false),
    ("variable", 0x001080, false),
    ("variable.language", 0x0000ff, false),
    ("variable.other.constant", 0x0070c1, false),
    ("support.type.property-name", 0x0451a5, false),
    ("markup.heading", 0x800000, false),
    ("markup.inline.raw", 0x800000, false),
    ("markup.underline.link", 0x0070c1, false),
    ("punctuation.definition.tag", 0x800000, false),
];

/// The semantic colors of Coiman Light: kinds of type told apart as in Coiman Dark,
/// in shades that read on white.
const LIGHT_SEMANTIC: &[(&str, Option<u32>, bool)] = &[
    ("class", Some(0x267f99), false),
    ("struct", Some(0x2b7a3d), false),
    ("interface", Some(0x3f7f5f), false),
    ("enum", Some(0x3f7f5f), false),
    ("typeParameter", Some(0x3f7f5f), false),
    ("enumMember", Some(0x0070c1), false),
    ("variable.readonly", Some(0x0070c1), false),
    ("property.readonly", Some(0x0070c1), false),
    ("*.deprecated", None, true),
];

fn token_rules(table: &[(&str, u32, bool)]) -> Vec<TokenRule> {
    table
        .iter()
        .map(|&(scope, c, italic)| TokenRule { scope: scope.to_owned(), color: Some(rgb(c)), italic, bold: false })
        .collect()
}

fn semantic_rules(table: &[(&str, Option<u32>, bool)]) -> Vec<SemanticRule> {
    table
        .iter()
        .filter_map(|&(selector, color, strike)| {
            let value = match color {
                Some(c) => serde_json::json!({ "foreground": format!("#{c:06x}") }),
                None => serde_json::json!({ "strikethrough": strike }),
            };
            SemanticRule::parse(selector, &value)
        })
        .collect()
}

pub fn builtin() -> Theme {
    Theme {
        name: "Dark Modern".to_owned(),
        palette: DARK,
        rules: token_rules(BUILTIN_RULES),
        semantic: semantic_rules(BUILTIN_SEMANTIC),
    }
}

// ----- current theme -----------------------------------------------------------------

static CURRENT: RwLock<Option<Arc<Theme>>> = RwLock::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn current() -> Arc<Theme> {
    if let Some(t) = CURRENT.read().ok().and_then(|g| g.clone()) {
        return t;
    }
    let t = Arc::new(builtin());
    if let Ok(mut g) = CURRENT.write() {
        g.get_or_insert_with(|| t.clone());
    }
    t
}

/// Bumped on every theme change, so highlight caches can invalidate.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// Makes `theme` the current theme for highlighting.
pub fn set_current(theme: Theme) {
    if let Ok(mut g) = CURRENT.write() {
        *g = Some(Arc::new(theme));
    }
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

// ----- token styles ------------------------------------------------------------------

/// TextMate scopes to try, in order, for a tree-sitter capture name.
fn scopes_for_capture(capture: &str) -> &'static [&'static str] {
    match capture {
        "comment" => &["comment"],
        "comment.documentation" => &["comment.block.documentation", "comment"],
        "string.special.key" => {
            &["support.type.property-name.json", "support.type.property-name", "variable.other.property"]
        }
        "string.escape" | "escape" => &["constant.character.escape"],
        "string" | "string.special" | "character" => &["string"],
        "number" => &["constant.numeric"],
        "boolean" => &["constant.language.boolean", "constant.language"],
        "keyword" => &["keyword", "storage.type", "storage"],
        "function" | "function.method" => &["entity.name.function", "support.function"],
        "function.macro" => &["entity.name.function.macro", "support.function", "entity.name.function"],
        "type" | "type.builtin" => &["entity.name.type", "support.type", "storage.type"],
        // Kinds of type, each falling back to types in general.
        "type.class" => &["entity.name.type.class", "support.class", "entity.name.class"],
        "type.struct" => &["entity.name.type.struct", "storage.type.struct"],
        "type.interface" => &["entity.name.type.interface", "entity.other.inherited-class"],
        "type.enum" => &["entity.name.type.enum"],
        "type.parameter" => &["entity.name.type.parameter"],
        "constant.enum" => &["variable.other.enummember", "variable.other.constant", "constant"],
        "constructor" => &["entity.name.type", "entity.name.function"],
        "variable" => &["variable"],
        "variable.parameter" => &["variable.parameter", "variable"],
        "variable.builtin" => &["variable.language"],
        "property" => &["variable.other.property", "support.type.property-name", "variable"],
        "constant" => &["variable.other.constant", "constant"],
        "constant.builtin" => &["constant.language"],
        "attribute" => &["entity.other.attribute-name", "meta.attribute"],
        "operator" => &["keyword.operator"],
        "punctuation.special" => &["punctuation.definition", "punctuation"],
        "text.title" => &["markup.heading", "entity.name.section"],
        "text.literal" => &["markup.inline.raw", "markup.raw"],
        "text.uri" | "text.reference" => &["markup.underline.link"],
        "tag" => &["entity.name.tag"],
        _ => &[],
    }
}

/// Best rule for a token scope: the most specific rule scope that is the token
/// scope or a dot-prefix of it; later rules win ties.
fn match_scope<'a>(rules: &'a [TokenRule], scope: &str) -> Option<&'a TokenRule> {
    let mut best: Option<(usize, &TokenRule)> = None;
    for r in rules {
        let matches =
            scope == r.scope || (scope.starts_with(&r.scope) && scope.as_bytes().get(r.scope.len()) == Some(&b'.'));
        if matches && r.color.is_some() {
            let score = r.scope.split('.').count();
            if best.is_none_or(|(s, _)| score >= s) {
                best = Some((score, r));
            }
        }
    }
    best.map(|(_, r)| r)
}

/// Color and italic flag for a tree-sitter capture under `theme`.
pub fn capture_style(theme: &Theme, capture: &str) -> Option<(Color, bool)> {
    // Fall back through the dotted capture name ("function.method" -> "function").
    let mut name = capture;
    loop {
        for scope in scopes_for_capture(name) {
            if let Some(r) = match_scope(&theme.rules, scope) {
                return r.color.map(|c| (c, r.italic));
            }
        }
        name = &name[..name.rfind('.')?];
    }
}

/// The theme's token rules as a syntect theme (for non-tree-sitter languages).
pub fn syntect_theme(theme: &Theme) -> syntect::highlighting::Theme {
    use std::str::FromStr;
    use syntect::highlighting::{
        Color as SynColor, FontStyle, ScopeSelectors, StyleModifier, ThemeItem, ThemeSettings,
    };
    let c = |c: Color| SynColor { r: c.r, g: c.g, b: c.b, a: c.a };
    let scopes = theme
        .rules
        .iter()
        .filter_map(|r| {
            let mut font = FontStyle::empty();
            if r.italic {
                font |= FontStyle::ITALIC;
            }
            if r.bold {
                font |= FontStyle::BOLD;
            }
            Some(ThemeItem {
                scope: ScopeSelectors::from_str(&r.scope).ok()?,
                style: StyleModifier { foreground: r.color.map(c), background: None, font_style: Some(font) },
            })
        })
        .collect();
    syntect::highlighting::Theme {
        name: Some(theme.name.clone()),
        author: None,
        settings: ThemeSettings {
            foreground: Some(c(theme.palette.editor_fg)),
            background: Some(c(theme.palette.editor_bg)),
            ..Default::default()
        },
        scopes,
    }
}

// ----- VS Code theme files -----------------------------------------------------------

/// Removes `//` and `/* */` comments and trailing commas, outside strings.
pub fn strip_jsonc(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut in_string = false;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match (c, chars.get(i + 1)) {
            ('"', _) => {
                in_string = true;
                out.push(c);
                i += 1;
            }
            ('/', Some('/')) => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            ('/', Some('*')) => {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            (',', _) => {
                // Drop the comma if only whitespace/comments lead to a closing bracket.
                let mut j = i + 1;
                loop {
                    while j < chars.len() && chars[j].is_whitespace() {
                        j += 1;
                    }
                    match (chars.get(j), chars.get(j + 1)) {
                        (Some('/'), Some('/')) => {
                            while j < chars.len() && chars[j] != '\n' {
                                j += 1;
                            }
                        }
                        (Some('/'), Some('*')) => {
                            j += 2;
                            while j + 1 < chars.len() && !(chars[j] == '*' && chars[j + 1] == '/') {
                                j += 1;
                            }
                            j += 2;
                        }
                        _ => break,
                    }
                }
                if !matches!(chars.get(j), Some('}' | ']')) {
                    out.push(c);
                }
                i += 1;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// "#rgb", "#rgba", "#rrggbb" or "#rrggbbaa".
fn parse_color(s: &str) -> Option<Color> {
    let hex = s.strip_prefix('#')?;
    let digits: Vec<u8> = hex.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
    let (r, g, b, a) = match digits.len() {
        3 => (digits[0] * 17, digits[1] * 17, digits[2] * 17, 255),
        4 => (digits[0] * 17, digits[1] * 17, digits[2] * 17, digits[3] * 17),
        6 => (digits[0] * 16 + digits[1], digits[2] * 16 + digits[3], digits[4] * 16 + digits[5], 255),
        8 => (
            digits[0] * 16 + digits[1],
            digits[2] * 16 + digits[3],
            digits[4] * 16 + digits[5],
            digits[6] * 16 + digits[7],
        ),
        _ => return None,
    };
    Some(Color::from_rgba(r, g, b, a))
}

/// Whether a color is far enough from the background to be seen as an accent.
fn stands_out(c: Color, bg: Color) -> bool {
    let d = |a: u8, b: u8| (a as i32 - b as i32).abs();
    d(c.r, bg.r) + d(c.g, bg.g) + d(c.b, bg.b) >= 90
}

#[derive(Default)]
struct RawTheme {
    name: Option<String>,
    kind: Option<String>,
    colors: Map<String, Value>,
    token_colors: Vec<Value>,
    semantic: Map<String, Value>,
}

/// Themes that come with Coiman, from MIT-licensed extensions on open-vsx.org (see
/// `data/themes/LICENSES.md`): (label, uiTheme, file, text).
pub const BUNDLED: &[(&str, &str, &str, &str)] = include!("../../data/themes/bundled.rs");
/// Paths of bundled themes start with this, then the file's name.
const BUNDLED_PREFIX: &str = "bundled:";

fn read_theme_file(path: &Path, depth: usize) -> Result<RawTheme, String> {
    if depth > 8 {
        return Err(crate::t!("{path}: `include` nests too deeply", path = path.display()));
    }
    let bundled = path
        .to_str()
        .and_then(|p| p.strip_prefix(BUNDLED_PREFIX))
        .and_then(|file| BUNDLED.iter().find(|b| b.2 == file))
        .map(|b| b.3.to_owned());
    let text = match bundled {
        Some(text) => text,
        None => std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?,
    };
    let json: Value = serde_json::from_str(&strip_jsonc(&text)).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut raw = match json.get("include").and_then(Value::as_str) {
        Some(inc) => read_theme_file(&path.parent().unwrap_or(Path::new(".")).join(inc), depth + 1)?,
        None => RawTheme::default(),
    };
    if let Some(n) = json.get("name").and_then(Value::as_str) {
        raw.name = Some(n.to_owned());
    }
    if let Some(t) = json.get("type").and_then(Value::as_str) {
        raw.kind = Some(t.to_owned());
    }
    if let Some(Value::Object(colors)) = json.get("colors") {
        for (k, v) in colors {
            raw.colors.insert(k.clone(), v.clone());
        }
    }
    if let Some(Value::Array(tokens)) = json.get("tokenColors") {
        raw.token_colors.extend(tokens.iter().cloned());
    }
    if let Some(Value::Object(semantic)) = json.get("semanticTokenColors") {
        for (k, v) in semantic {
            raw.semantic.insert(k.clone(), v.clone());
        }
    }
    Ok(raw)
}

/// Loads a VS Code color theme. `ui_theme` is the manifest's "vs"/"vs-dark"/"hc-black"
/// hint, used when the file has no `type`.
pub fn load_vscode_theme(path: &Path, ui_theme: Option<&str>) -> Result<Theme, String> {
    let raw = read_theme_file(path, 0)?;
    let kind = raw.kind.as_deref().or(ui_theme).unwrap_or("dark");
    let dark = !matches!(kind, "light" | "vs" | "hc-light");
    let base = if dark { DARK } else { LIGHT };
    let col = |keys: &[&str], fallback: Color| {
        keys.iter().find_map(|k| raw.colors.get(*k).and_then(Value::as_str).and_then(parse_color)).unwrap_or(fallback)
    };

    let editor_bg = col(&["editor.background"], base.editor_bg);
    let editor_fg = col(&["editor.foreground", "foreground"], base.editor_fg);
    let mut rainbow = base.rainbow;
    for (i, r) in rainbow.iter_mut().enumerate() {
        *r = col(&[&format!("editorBracketHighlight.foreground{}", i + 1)], *r);
    }
    let palette = Palette {
        dark,
        style: Style::Flat,
        editor_bg,
        editor_fg,
        sidebar_bg: col(&["sideBar.background"], editor_bg),
        activity_bg: col(&["activityBar.background", "sideBar.background"], base.activity_bg),
        tab_active_bg: col(&["tab.activeBackground"], editor_bg),
        tab_inactive_bg: col(&["tab.inactiveBackground", "editorGroupHeader.tabsBackground"], base.tab_inactive_bg),
        tab_active_fg: col(&["tab.activeForeground"], base.tab_active_fg),
        tab_inactive_fg: col(&["tab.inactiveForeground"], base.tab_inactive_fg),
        // The first that stands out from the background: some themes (Nord) give focusBorder
        // almost the editor's own color, and what's drawn in the accent would vanish.
        accent: ["focusBorder", "activityBar.activeBorder", "button.background", "textLink.foreground"]
            .iter()
            .filter_map(|k| raw.colors.get(*k).and_then(Value::as_str).and_then(parse_color))
            .find(|c| c.a >= 128 && stands_out(*c, editor_bg))
            .unwrap_or(base.accent),
        status_bg: col(&["statusBar.background"], base.status_bg),
        status_fg: col(&["statusBar.foreground"], base.status_fg),
        border: col(&["sideBar.border", "panel.border", "editorGroup.border"], base.border),
        text: col(&["foreground", "sideBar.foreground", "editor.foreground"], base.text),
        text_dim: col(&["descriptionForeground", "tab.inactiveForeground"], base.text_dim),
        line_number: col(&["editorLineNumber.foreground"], base.line_number),
        line_number_active: col(&["editorLineNumber.activeForeground"], editor_fg),
        modified: col(&["gitDecoration.modifiedResourceForeground"], base.modified),
        added: col(&["gitDecoration.addedResourceForeground", "diffEditor.insertedTextForeground"], base.added),
        removed: col(&["gitDecoration.deletedResourceForeground", "diffEditor.removedTextForeground"], base.removed),
        selection: col(&["editor.selectionBackground"], base.selection),
        cursor: col(&["editorCursor.foreground"], editor_fg),
        indent_guide: col(&["editorIndentGuide.background1", "editorIndentGuide.background"], base.indent_guide),
        indent_guide_active: col(
            &["editorIndentGuide.activeBackground1", "editorIndentGuide.activeBackground"],
            base.indent_guide_active,
        ),
        current_line: col(&["editor.lineHighlightBorder", "editor.lineHighlightBackground"], base.current_line),
        bracket_match: col(&["editorBracketMatch.border"], base.bracket_match),
        rainbow,
        bracket_unexpected: col(&["editorBracketHighlight.unexpectedBracket.foreground"], base.bracket_unexpected),
        widget_bg: col(&["input.background", "dropdown.background"], base.widget_bg),
        hover_bg: col(&["list.hoverBackground"], base.hover_bg),
    };

    let mut rules = Vec::new();
    for tc in &raw.token_colors {
        let settings = tc.get("settings");
        let color = settings.and_then(|s| s.get("foreground")).and_then(Value::as_str).and_then(parse_color);
        let font = settings.and_then(|s| s.get("fontStyle")).and_then(Value::as_str).unwrap_or("");
        let scopes: Vec<String> = match tc.get("scope") {
            Some(Value::String(s)) => s.split(',').map(|x| x.trim().to_owned()).collect(),
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(|x| x.trim().to_owned()).collect(),
            _ => continue, // A scope-less entry sets default colors, already covered by `colors`.
        };
        for scope in scopes.into_iter().filter(|s| !s.is_empty()) {
            rules.push(TokenRule { scope, color, italic: font.contains("italic"), bold: font.contains("bold") });
        }
    }
    let name =
        raw.name.unwrap_or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
    let semantic = raw.semantic.iter().filter_map(|(selector, value)| SemanticRule::parse(selector, value)).collect();
    Ok(Theme { name, palette, rules, semantic })
}

/// A theme offered in the Color Theme picker.
#[derive(Clone, Debug)]
pub struct ThemeEntry {
    pub label: String,
    pub path: PathBuf,
    pub ui_theme: Option<String>,
}

/// VS Code's bundled extensions folder (newest install) and the user's extensions.
pub(crate) fn vscode_extension_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let install = PathBuf::from(local).join("Programs").join("Microsoft VS Code");
        let newest = std::fs::read_dir(&install).ok().and_then(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| e.path().join("resources").join("app").join("extensions"))
                .filter(|p| p.is_dir())
                .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
        });
        dirs.extend(newest.or_else(|| Some(install.join("resources").join("app").join("extensions"))));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        dirs.push(PathBuf::from(home).join(".vscode").join("extensions"));
    }
    dirs
}

/// Themes from installed VS Code (bundled + user extensions) and
/// `<config dir>/themes/*.json`, deduplicated by label.
pub fn discover() -> Vec<ThemeEntry> {
    let mut out: Vec<ThemeEntry> = Vec::new();
    for ext_root in vscode_extension_dirs() {
        let Ok(rd) = std::fs::read_dir(&ext_root) else { continue };
        for ext in rd.filter_map(Result::ok).map(|e| e.path()) {
            out.extend(themes_in_extension(&ext));
        }
    }
    out.extend(BUNDLED.iter().map(|(label, ui, file, _)| ThemeEntry {
        label: (*label).to_owned(),
        path: PathBuf::from(format!("{BUNDLED_PREFIX}{file}")),
        ui_theme: Some((*ui).to_owned()),
    }));
    if let Some(dir) = crate::settings::config_dir().map(|d| d.join("themes"))
        && let Ok(rd) = std::fs::read_dir(dir)
    {
        for p in rd.filter_map(Result::ok).map(|e| e.path()) {
            if p.extension().is_some_and(|e| e == "json") {
                let label = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                out.push(ThemeEntry { label, path: p, ui_theme: None });
            }
        }
    }
    out.sort_by_key(|a| a.label.to_lowercase());
    out.dedup_by(|a, b| a.label == b.label);
    out
}

fn themes_in_extension(ext: &Path) -> Vec<ThemeEntry> {
    let read_json =
        |p: PathBuf| std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(&strip_jsonc(&t)).ok());
    let Some(pkg) = read_json(ext.join("package.json")) else { return Vec::new() };
    let Some(themes) = pkg.pointer("/contributes/themes").and_then(Value::as_array) else { return Vec::new() };
    let nls = read_json(ext.join("package.nls.json"));
    themes
        .iter()
        .filter_map(|t| {
            let path = ext.join(t.get("path")?.as_str()?);
            let id = t.get("id").and_then(Value::as_str);
            let mut label = t.get("label").and_then(Value::as_str).map(str::to_owned);
            // "%key%" labels are localized through package.nls.json.
            if let Some(key) = label.as_deref().and_then(|l| l.strip_prefix('%')).and_then(|l| l.strip_suffix('%')) {
                label = nls
                    .as_ref()
                    .and_then(|n| n.get(key))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or(id.map(str::to_owned));
            }
            let label = label.or(id.map(str::to_owned))?;
            Some(ThemeEntry { label, path, ui_theme: t.get("uiTheme").and_then(Value::as_str).map(str::to_owned) })
        })
        .collect()
}

/// Resolves the `workbench.color_theme` setting: a picker label, or a path to a
/// theme file. Falls back to the built-in theme with an error message.
pub fn resolve(name: &str, available: &[ThemeEntry]) -> (Theme, Option<String>) {
    if let Some(e) = available.iter().find(|e| e.label.eq_ignore_ascii_case(name)) {
        return match load_vscode_theme(&e.path, e.ui_theme.as_deref()) {
            Ok(mut t) => {
                t.name = e.label.clone();
                (t, None)
            }
            Err(err) => (builtin(), Some(err)),
        };
    }
    let path = Path::new(name);
    if path.extension().is_some_and(|e| e == "json") {
        return match load_vscode_theme(path, None) {
            Ok(t) => (t, None),
            Err(err) => (builtin(), Some(err)),
        };
    }
    if name.eq_ignore_ascii_case("Coiman Dark") {
        return (coiman(), None);
    }
    if name.eq_ignore_ascii_case("Coiman Light") {
        return (coiman_light(), None);
    }
    if name.eq_ignore_ascii_case("Olive Console") {
        return (olive_console(), None);
    }
    if name.eq_ignore_ascii_case("Green Terminal") {
        return (terminal("Green Terminal", &GREEN_TERMINAL), None);
    }
    if name.eq_ignore_ascii_case("Amber Terminal") {
        return (terminal("Amber Terminal", &AMBER_TERMINAL), None);
    }
    let error = (!name.eq_ignore_ascii_case("Dark Modern")).then(|| format!("Color theme `{name}` not found"));
    (builtin(), error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_theme_loads() {
        assert!(BUNDLED.len() >= 30);
        let all = discover();
        for (label, ..) in BUNDLED {
            let (theme, error) = resolve(label, &all);
            assert_eq!(error, None, "{label}");
            assert_eq!(&theme.name, label);
            assert!(!theme.rules.is_empty(), "{label} has no code colors");
        }
        // Nord's focusBorder is nearly its background: the accent is its frost blue instead.
        let nord = resolve("Nord", &all).0;
        assert!(stands_out(nord.palette.accent, nord.palette.editor_bg), "{:?}", nord.palette.accent);
        for (label, ..) in BUNDLED {
            let t = resolve(label, &all).0;
            assert!(stands_out(t.palette.accent, t.palette.editor_bg), "{label}: accent hidden");
        }
        let latte = resolve("Catppuccin Latte", &all).0;
        assert!(!latte.palette.dark && resolve("Tokyo Night", &all).0.palette.dark);
    }

    #[test]
    fn semantic_rules_pick_the_most_specific() {
        let rule = |selector: &str, value: serde_json::Value| SemanticRule::parse(selector, &value).unwrap();
        let theme = Theme {
            name: "t".into(),
            palette: DARK,
            rules: Vec::new(),
            semantic: vec![
                rule("*.deprecated", serde_json::json!({ "strikethrough": true })),
                rule("class", serde_json::json!("#112233")),
                rule("class.declaration:typescript", serde_json::json!({ "foreground": "#445566", "italic": true })),
                rule("variable.readonly", serde_json::json!("#778899")),
            ],
        };
        let class = semantic_style(&theme, "class", &[]);
        assert_eq!(class.color, Some(rgb(0x112233)));
        let declared = semantic_style(&theme, "class", &["declaration", "deprecated"]);
        assert_eq!(declared.color, Some(rgb(0x445566)));
        assert!(declared.italic && declared.strike);
        assert_eq!(semantic_style(&theme, "variable", &["readonly"]).color, Some(rgb(0x778899)));
        assert_eq!(semantic_style(&theme, "variable", &[]), SemanticStyle::default());
        // Dark Modern tells kinds of type apart.
        let builtin = builtin();
        let interface = semantic_style(&builtin, "interface", &[]).color;
        assert!(interface.is_some() && interface != semantic_style(&builtin, "class", &[]).color);
        assert!(semantic_style(&builtin, "function", &["deprecated"]).strike);
    }

    #[test]
    fn no_theme_chosen_follows_the_system() {
        for name in ["", "  ", FOLLOW_SYSTEM, "follow system (light or dark)"] {
            assert!(follows_system(name), "{name:?}");
            assert_eq!(effective_name(name, Some(true)), "Coiman Dark");
            assert_eq!(effective_name(name, Some(false)), "Coiman Light");
            assert_eq!(effective_name(name, None), "Coiman Light", "light when the system can't tell");
        }
        assert_eq!(effective_name("Nord", Some(false)), "Nord");
        assert_eq!(effective_name("Coiman Dark", Some(false)), "Coiman Dark");
        let (light, error) = resolve("coiman light", &[]);
        assert_eq!((light.name.as_str(), error), ("Coiman Light", None));
        assert!(!light.palette.dark && resolve(DEFAULT_THEME, &[]).0.palette.dark);
        assert!(stands_out(light.palette.accent, light.palette.editor_bg));
        assert!(!light.rules.is_empty() && !light.semantic.is_empty());
        let builtin_names = built_in_names();
        assert!(builtin_names.contains(&DEFAULT_THEME) && builtin_names.contains(&DEFAULT_LIGHT_THEME));
    }

    #[test]
    fn olive_console_has_raised_edges_and_readable_colors() {
        let (olive, error) = resolve("olive console", &[]);
        assert_eq!((olive.name.as_str(), error), ("Olive Console", None));
        let p = olive.palette;
        assert!(p.dark && p.style == Style::Bevel);
        assert!(stands_out(p.accent, p.editor_bg) && stands_out(p.text, p.sidebar_bg));
        assert!(stands_out(p.editor_fg, p.selection), "text stays readable when selected");
        assert!(built_in_names().contains(&"Olive Console"));
        assert_eq!(resolve(DEFAULT_THEME, &[]).0.palette.style, Style::Flat);
    }

    #[test]
    fn terminal_themes_are_one_color_and_readable() {
        for name in ["Green Terminal", "Amber Terminal"] {
            let (t, error) = resolve(&name.to_lowercase(), &[]);
            assert_eq!((t.name.as_str(), error), (name, None));
            let p = t.palette;
            assert!(p.dark && p.style == Style::Terminal);
            assert!(stands_out(p.text, p.editor_bg) && stands_out(p.accent, p.editor_bg));
            assert!(stands_out(p.text_dim, p.editor_bg) && stands_out(p.editor_fg, p.selection));
            assert!(stands_out(p.removed, p.editor_bg), "errors still show");
            assert!(t.rules.iter().any(|r| r.scope == "comment" && r.italic));
            assert!(built_in_names().contains(&name));
        }
    }

    #[test]
    fn islands_stand_on_a_darker_canvas_in_any_theme() {
        let all = [
            resolve("Dark Modern", &[]).0.palette,
            resolve("Light Modern", &[]).0.palette,
            resolve("Coiman Dark", &[]).0.palette,
            resolve("Coiman Light", &[]).0.palette,
        ];
        let sum = |c: Color| u32::from(c.r) + u32::from(c.g) + u32::from(c.b);
        for palette in all {
            let islands = palette.islands();
            assert_eq!(islands.sidebar_bg, palette.editor_bg);
            assert_eq!(islands.tab_inactive_bg, palette.editor_bg);
            assert!(sum(islands.activity_bg) < sum(palette.editor_bg));
            assert_eq!(islands.status_bg, islands.activity_bg);
            assert_eq!(islands.status_fg, palette.text_dim);
            assert_eq!(islands.editor_fg, palette.editor_fg);
        }
    }

    #[test]
    fn coiman_dark_is_the_icons_colors() {
        let (theme, error) = resolve("coiman dark", &[]);
        assert_eq!(error, None);
        assert_eq!(theme.name, "Coiman Dark");
        assert_eq!(theme.palette.accent, rgb(0x2f8cff), "the icon's electric blue");
        assert_eq!(theme.palette.editor_bg, rgb(0x0f1a33), "its navy");
        // Code colors as Dark Modern's.
        assert_eq!(theme.rules.len(), builtin().rules.len());
        // Text stands out from its background.
        let sum = |c: Color| u32::from(c.r) + u32::from(c.g) + u32::from(c.b);
        assert!(sum(theme.palette.text) > sum(theme.palette.editor_bg) + 350);
    }

    #[test]
    fn jsonc_comments_and_trailing_commas() {
        let src = r#"{ // comment
            "a": "x // not a comment", /* block */
            "b": [1, 2,],
        }"#;
        let v: Value = serde_json::from_str(&strip_jsonc(src)).unwrap();
        assert_eq!(v["a"], "x // not a comment");
        assert_eq!(v["b"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn colors_in_all_hex_forms() {
        assert_eq!(parse_color("#fff"), Some(Color::WHITE));
        assert_eq!(parse_color("#1e1e1e"), Some(rgb(0x1e1e1e)));
        assert_eq!(parse_color("#00000000"), Some(Color::from_rgba(0, 0, 0, 0)));
        assert_eq!(parse_color("red"), None);
    }

    #[test]
    fn most_specific_scope_wins() {
        let t = builtin();
        assert_eq!(match_scope(&t.rules, "keyword.operator.rust").unwrap().color, Some(rgb(0xd4d4d4)));
        assert_eq!(match_scope(&t.rules, "keyword.other").unwrap().color, Some(rgb(0x569cd6)));
        assert!(match_scope(&t.rules, "keywordish").is_none());
        assert_eq!(capture_style(&t, "function.method"), Some((rgb(0xdcdcaa), false)));
        assert_eq!(capture_style(&t, "string.special.key"), Some((rgb(0x9cdcfe), false)));
    }

    #[test]
    fn vscode_theme_with_include_and_light_type() {
        let dir = std::env::temp_dir().join(format!("coiman-theme-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("base.json"),
            r##"{ "colors": { "editor.background": "#ffffff", "editor.foreground": "#111111" },
                 "tokenColors": [ { "scope": "comment", "settings": { "foreground": "#008000", "fontStyle": "italic" } } ] }"##,
        )
        .unwrap();
        std::fs::write(
            dir.join("child.json"),
            r##"{ "name": "Child", "type": "light", "include": "./base.json",
                 // child overrides background, adds a keyword rule
                 "colors": { "editor.background": "#fafafa", },
                 "tokenColors": [ { "scope": ["keyword", "storage"], "settings": { "foreground": "#0000ff" } } ] }"##,
        )
        .unwrap();
        let t = load_vscode_theme(&dir.join("child.json"), None).unwrap();
        assert_eq!(t.name, "Child");
        assert!(!t.palette.dark);
        assert_eq!(t.palette.editor_bg, rgb(0xfafafa));
        assert_eq!(t.palette.editor_fg, rgb(0x111111), "inherited from include");
        assert_eq!(capture_style(&t, "comment"), Some((rgb(0x008000), true)));
        assert_eq!(capture_style(&t, "keyword"), Some((rgb(0x0000ff), false)));
        assert!(!syntect_theme(&t).scopes.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn installed_vscode_themes_load_when_present() {
        // Only meaningful on a machine with VS Code; passes trivially otherwise.
        for e in discover().iter().take(30) {
            let r = load_vscode_theme(&e.path, e.ui_theme.as_deref());
            assert!(r.is_ok(), "{}: {:?}", e.label, r.err());
        }
    }
}
