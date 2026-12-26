//! The Settings window: every setting as a control, saved to the settings file
//! when changed. The file stays the source of truth and can still be edited.

use coiman_core::settings::Scope;
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver};

use eframe::egui::{self, Align, RichText};
use toml::Value;

use coiman_core::i18n::folded;

use crate::app::CodeApp;
use crate::commands::Command;
use crate::settings::Settings;
use crate::ui::theme;

enum Kind {
    Toggle,
    Whole(i64, i64),
    Decimal(f64, f64),
    Choice(&'static [(&'static str, &'static str)]),
    Text(&'static str),
    /// A picture's or folder's path, to type or to choose.
    Picture(&'static str),
    /// Nothing to set: a button that runs a command.
    Button(&'static str, Command),
    Font,
    /// The color theme: its name at the right, and the picker behind it.
    Theme,
    /// The `[env]` table: a variable to a row, each to change or take away, and one to add.
    Env,
}

struct Row {
    table: &'static str,
    key: &'static str,
    label: &'static str,
    help: &'static str,
    kind: Kind,
}

const fn row(table: &'static str, key: &'static str, label: &'static str, help: &'static str, kind: Kind) -> Row {
    Row { table, key, label, help, kind }
}

const LINE_ENDINGS: &[(&str, &str)] = &[("auto", "Automatic (CRLF on Windows)"), ("lf", "LF"), ("crlf", "CRLF")];
const ENCODINGS: &[(&str, &str)] =
    &[("utf8", "UTF-8"), ("utf8bom", "UTF-8 with BOM"), ("utf16le", "UTF-16 LE"), ("windows1252", "Windows 1252")];

/// "system", English, and each translation by its own name.
const LANGUAGE_CHOICES: &[(&str, &str)] = &[
    ("system", "Same as the system"),
    ("en", "English"),
    ("pt-PT", "Português (Portugal)"),
    ("pt-BR", "Português (Brasil)"),
    ("es", "Español"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("it", "Italiano"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("cs", "Čeština"),
    ("uk", "Українська"),
    ("sv", "Svenska"),
    ("tr", "Türkçe"),
    ("id", "Bahasa Indonesia"),
    ("zh-Hans", "简体中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("ru", "Русский"),
    ("hi", "हिन्दी"),
    ("he", "עברית"),
    ("ar-arz", "العربية (مصر)"),
    ("ar-ary", "العربية (المغرب)"),
    ("ar-apc", "العربية (بلاد الشام)"),
    ("ur", "اردو"),
];

/// The flag shown beside a language. Levantine Arabic is spoken across several countries: its own is a
/// proposal by u/AhmedMaherI (used with permission), not an official flag, at a private code point of the flag font.
fn language_flag(code: &str) -> Option<&'static str> {
    Some(match code {
        "en" => "🇺🇸",
        "pt-PT" => "🇵🇹",
        "pt-BR" => "🇧🇷",
        "es" => "🇪🇸",
        "fr" => "🇫🇷",
        "de" => "🇩🇪",
        "it" => "🇮🇹",
        "nl" => "🇳🇱",
        "pl" => "🇵🇱",
        "cs" => "🇨🇿",
        "uk" => "🇺🇦",
        "sv" => "🇸🇪",
        "tr" => "🇹🇷",
        "id" => "🇮🇩",
        "zh-Hans" => "🇨🇳",
        "ja" => "🇯🇵",
        "ko" => "🇰🇷",
        "ru" => "🇷🇺",
        "hi" => "🇮🇳",
        "he" => "🇮🇱",
        "ar-arz" => "🇪🇬",
        "ar-ary" => "🇲🇦",
        "ar-apc" => "\u{10f000}",
        "ur" => "🇵🇰",
        _ => return None,
    })
}

/// A choice's name, with a flag before it when it is a language.
fn choice_name(key: &str, value: &str, name: &'static str) -> String {
    let flag = if key == "language" { language_flag(value) } else { None };
    // The mark keeps the flag first, on the side the interface reads from, whichever way the name goes.
    let side = if coiman_core::i18n::right_to_left() { '\u{200f}' } else { '\u{200e}' };
    flag.map_or_else(|| t!(name).to_owned(), |flag| format!("{side}{flag}  {}", t!(name)))
}

const SECTIONS: &[(&str, &[Row])] = &[
    (
        "Editor",
        &[
            row("editor", "font_family", "Font", "Fixed-width fonts installed on this device.", Kind::Font),
            row("editor", "font_size", "Font size", "Size of the code.", Kind::Decimal(6.0, 72.0)),
            row(
                "editor",
                "tab_size",
                "Tab size",
                "Columns per indent level, and how wide tabs display.",
                Kind::Whole(1, 16),
            ),
            row("editor", "insert_spaces", "Indent with spaces", "Otherwise with tabs.", Kind::Toggle),
            row(
                "editor",
                "detect_indentation",
                "Detect indentation",
                "Follow how each file is already indented.",
                Kind::Toggle,
            ),
            row("editor", "word_wrap", "Word wrap", "Wrap long lines at the window's edge.", Kind::Toggle),
            row(
                "editor",
                "auto_close_brackets",
                "Auto-close brackets",
                "Type brackets and quotes in pairs.",
                Kind::Toggle,
            ),
            row("editor", "indent_guides", "Indent guides", "Lines showing indentation levels.", Kind::Toggle),
            row(
                "editor",
                "highlight_active_indentation",
                "Active indent guide",
                "Brighten the indent guide of the block the cursor is in.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "bracket_pair_colorization",
                "Rainbow brackets",
                "Color brackets by how deeply they nest, and closing brackets that close nothing in red.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "bracket_pair_guides",
                "Bracket pair guide",
                "A line in the bracket's color down the pair the cursor is in, from opener to closer.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "matching_tags",
                "Matching tags",
                "Mark the start and end tag of the element whose tag name the cursor is in.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "semantic_highlighting",
                "Semantic highlighting",
                "Color symbols by what the language server says they are.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "inlay_hints",
                "Inlay hints",
                "Show inferred types and parameter names in the text.",
                Kind::Toggle,
            ),
            row("editor", "code_lens", "Code lens", "Show what servers report about a line at its end.", Kind::Toggle),
            row(
                "editor",
                "smooth_scrolling",
                "Smooth scrolling",
                "Glide when the wheel or keys move the text. Off, it jumps at once, as VS Code does by default.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "font_ligatures",
                "Font ligatures",
                "Draw `->`, `!=`, `=>` as the code font joins them, for fonts that have ligatures (Fira Code, JetBrains Mono, Cascadia Code).",
                Kind::Toggle,
            ),
            row(
                "editor",
                "sticky_scroll",
                "Sticky scroll",
                "Keep the enclosing function or section at the top while scrolling.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "minimap",
                "Minimap",
                "A small picture of the whole file in place of the scrollbar. Click or drag it to move.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "unicode_warnings",
                "Hidden character warnings",
                "Mark bidi controls and invisible or private use characters.",
                Kind::Toggle,
            ),
            row("editor", "glyph_bar", "Glyph bar", "Characters to click, for languages with their own.", Kind::Toggle),
            row("editor", "csv_colors", "CSV column colors", "Color each column of CSV and TSV files.", Kind::Toggle),
            row("editor", "emmet", "Emmet", "Tab grows abbreviations in HTML and CSS.", Kind::Toggle),
            row(
                "editor",
                "color_decorators",
                "Colors on themselves",
                "Show #ff0000, rgb(...) and color names on their own color, in black or white text.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "doc_comment_templates",
                "Doc comment templates",
                "Enter after /** above a function writes its Doxygen comment: @brief, @param, @return.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "font_previews",
                "Fonts in themselves",
                "Font names in style sheets drawn in their own font, with samples on hover.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "auto_close_tags",
                "Close tags as you type",
                "In HTML, XML and JSX: > adds the end tag, and </ finishes the open one.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "rename_tags",
                "Rename tags in pairs",
                "Typing in a tag's name changes its partner's too.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "path_completion",
                "Complete paths",
                "File and folder names while a path is typed in a string.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "auto_create_quotes",
                "Quotes after =",
                "In HTML and XML: = after an attribute's name adds \"\".",
                Kind::Toggle,
            ),
            row(
                "editor",
                "markup_problems",
                "Check HTML and XML",
                "Tags left open, closed in the wrong order or broken, while you type.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "problems_in_every_file",
                "Problems in every file",
                "Checks closed files too, when a folder opens and after a save. Starts the language servers they need.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "spelling",
                "Spelling",
                "Dots under misspelled words in comments, sentences in strings, and text.",
                Kind::Toggle,
            ),
            row(
                "editor",
                "spelling_languages",
                "Spelling languages",
                "English comes with Coiman, others from your system. Empty is English and the interface's language.",
                Kind::Text("en, pt-PT"),
            ),
            row(
                "editor",
                "format_on_save",
                "Format on save",
                "Format with the language server when saving.",
                Kind::Toggle,
            ),
            row("editor", "trim_trailing_whitespace", "Trim trailing whitespace", "When saving.", Kind::Toggle),
            row("editor", "insert_final_newline", "Insert final newline", "When saving.", Kind::Toggle),
            row(
                "editor",
                "keyboard_mode",
                "Keyboard mode",
                "Modal editing, if you want it.",
                Kind::Choice(&[("default", "Default"), ("vim", "Vim"), ("helix", "Helix")]),
            ),
            row(
                "editor",
                "cursor_style",
                "Cursor shape",
                "A line between characters, a block on one, or a line under it. Vim and Helix use a block in normal mode.",
                Kind::Choice(&[("line", "Line"), ("block", "Block"), ("underline", "Underline")]),
            ),
            row("editor", "cursor_blink", "Cursor blinks", "Off, it stays still.", Kind::Toggle),
            row(
                "editor",
                "cursor_width",
                "Cursor width",
                "Of the line, or the height of the underline, from 1 to 6.",
                Kind::Decimal(1.0, 6.0),
            ),
            row(
                "editor",
                "letter_spacing",
                "Letter spacing",
                "Room added after each character of the code, from 0 to 6.",
                Kind::Decimal(0.0, 6.0),
            ),
            row(
                "editor",
                "line_spacing",
                "Line spacing",
                "Height of the code's lines, from 1 (the font's own) to 3 times.",
                Kind::Decimal(1.0, 3.0),
            ),
        ],
    ),
    (
        "Look",
        &[
            row(
                "workbench",
                "language",
                "Language",
                "The language of menus, buttons and messages. Text not translated yet shows in English.",
                Kind::Choice(LANGUAGE_CHOICES),
            ),
            row(
                "workbench",
                "interface_direction",
                "Direction",
                "Right to left puts the side bar, rails and panels on the other side, as Arabic and Hebrew read. Automatic follows the language.",
                Kind::Choice(&[
                    ("auto", "Automatic"),
                    ("left_to_right", "Left to right"),
                    ("right_to_left", "Right to left"),
                ]),
            ),
            row("workbench", "color_theme", "Color theme", "The colors of the whole window and the code.", Kind::Theme),
            row(
                "workbench",
                "settings_in_tab",
                "Open Settings in a tab",
                "Show Settings in the editor area instead of a floating window.",
                Kind::Toggle,
            ),
            row("workbench", "agents_enabled", "Agents window", "Show the Agents window and its icon.", Kind::Toggle),
            row(
                "workbench",
                "import_vscode",
                "Import from VS Code",
                "Themes, icon themes, snippets and language names from an extension. Its code doesn't come across.",
                Kind::Button("Import...", Command::ImportFromVsCode),
            ),
            row(
                "workbench",
                "theme_schedule",
                "Theme schedule",
                "Themes by time of day, by their names. sunrise and sunset need a location.",
                Kind::Text("07:00 Coiman Light; sunset Coiman Dark"),
            ),
            row(
                "workbench",
                "theme_location",
                "Location for sunrise and sunset",
                "Latitude, longitude, as you type it here. It's only used on this device.",
                Kind::Text("38.7, -9.1"),
            ),
            row(
                "workbench",
                "greeting_name",
                "Name in the greeting",
                "Who the Welcome page greets. Empty: the first word of your Git name, else your account's. - for no one.",
                Kind::Text("Manuel"),
            ),
            row(
                "workbench",
                "background_image",
                "Background image",
                "A picture, or a folder of them to go through.",
                Kind::Picture("C:\\Pictures\\backdrop.png"),
            ),
            row(
                "workbench",
                "background_editor",
                "Background of the editor",
                "Its own picture, over the main one.",
                Kind::Picture(""),
            ),
            row(
                "workbench",
                "background_sidebar",
                "Background of the side bars",
                "Their own picture, over the main one.",
                Kind::Picture(""),
            ),
            row(
                "workbench",
                "background_panel",
                "Background of the panel",
                "Its own picture, over the main one.",
                Kind::Picture(""),
            ),
            row(
                "workbench",
                "background_random",
                "Background in random order",
                "Go through a folder in no order.",
                Kind::Toggle,
            ),
            row("workbench", "background_opacity", "Background strength", "From 0 to 1.", Kind::Decimal(0.0, 1.0)),
            row(
                "workbench",
                "background_area",
                "Background covers",
                "The whole window, or only the editor.",
                Kind::Choice(&[("window", "Window"), ("editor", "Editor")]),
            ),
            row(
                "workbench",
                "background_interval",
                "Background rotation",
                "Seconds between the pictures of a folder. 0 keeps the first.",
                Kind::Whole(0, 86_400),
            ),
            row(
                "workbench",
                "reduced_motion",
                "Reduced motion",
                "Panels, tabs and popups change at once instead of moving. Also on while your system asks for less motion.",
                Kind::Toggle,
            ),
            row(
                "workbench",
                "color_vision",
                "Color blindness",
                "Errors, successes, warnings and changed lines in colors you can tell apart.",
                Kind::Choice(&[
                    ("standard", "Usual colors"),
                    ("red_green", "Red and green look alike"),
                    ("blue_yellow", "Blue and yellow look alike"),
                ]),
            ),
            row(
                "workbench",
                "double_shift",
                "Double Shift",
                "Pressing Shift twice opens Search Everywhere.",
                Kind::Toggle,
            ),
            row(
                "workbench",
                "max_fps",
                "Frame rate limit",
                "Most frames a second while something moves, below a fast display's rate to save power. 0 follows the display.",
                Kind::Whole(0, 1000),
            ),
            row(
                "workbench",
                "search_in_top_bar",
                "Search in the top bar",
                "A search box in the middle of the top bar; off, a magnifier on the right.",
                Kind::Toggle,
            ),
            row(
                "workbench",
                "ui",
                "Layout",
                "Rounded islands with gaps between them, or the classic square panels.",
                Kind::Choice(&[("dock", "Dock"), ("islands", "Islands"), ("classic", "Classic")]),
            ),
            row(
                "workbench",
                "style",
                "Style",
                "The theme's own look, flat, bevelled (raised and sunken edges) or terminal (one font, glowing text).",
                Kind::Choice(&[
                    ("theme", "From the theme"),
                    ("flat", "Flat"),
                    ("bevel", "Bevelled"),
                    ("terminal", "Terminal"),
                ]),
            ),
            row(
                "workbench",
                "window_buttons",
                "Window buttons",
                "How minimize, maximize and close look. From the style: flat, raised boxes, or [_] [#] [X].",
                Kind::Choice(&[
                    ("style", "From the style"),
                    ("windows", "Flat"),
                    ("dots", "Dots"),
                    ("circles", "Circles"),
                    ("boxes", "Boxes"),
                    ("brackets", "Brackets"),
                ]),
            ),
            row(
                "workbench",
                "window_buttons_side",
                "Window buttons side",
                "Which end of the top bar they sit at.",
                Kind::Choice(&[("right", "Right"), ("left", "Left")]),
            ),
            row(
                "workbench",
                "close_button_red",
                "Red close button",
                "Close turns red under the pointer, and dots are colored. Off, they take the theme's colors.",
                Kind::Toggle,
            ),
            row(
                "workbench",
                "tab_style",
                "Tabs",
                "The shape of the editor's tabs.",
                Kind::Choice(&[
                    ("layout", "From the layout"),
                    ("chips", "Chips"),
                    ("underline", "Underline"),
                    ("square", "Square"),
                    ("slanted", "Slanted"),
                ]),
            ),
            row(
                "workbench",
                "tabs_fit",
                "When tabs don't fit",
                "Scroll the bar, make the tabs narrower, or go on in more rows.",
                Kind::Choice(&[("scroll", "Scroll"), ("shrink", "Narrower tabs"), ("rows", "More rows")]),
            ),
            row(
                "workbench",
                "scrollbars",
                "Scroll bars",
                "Default shows them while scrolling or under the pointer. Hidden still scrolls.",
                Kind::Choice(&[("default", "Default"), ("thin", "Thin"), ("wide", "Wide"), ("hidden", "Hidden")]),
            ),
            row(
                "workbench",
                "density",
                "Density",
                "Space around rows, buttons and lists.",
                Kind::Choice(&[("compact", "Compact"), ("normal", "Normal"), ("roomy", "Roomy")]),
            ),
            row("workbench", "zoom", "Zoom", "Scale of the whole window. 1.25 is 125%.", Kind::Decimal(0.5, 3.0)),
            row(
                "workbench",
                "icon_theme",
                "File icons",
                "Material (the default), Catppuccin, vscode-icons, or a pack from Open VSX or VS Code.",
                Kind::Button("Choose...", Command::SelectIconTheme),
            ),
            row(
                "workbench",
                "open_vsx",
                "More themes",
                "Color and icon themes from open-vsx.org, fetched with curl. Only their themes are taken.",
                Kind::Button("Browse Open VSX...", Command::BrowseOpenVsxThemes),
            ),
            row(
                "workbench",
                "touch",
                "Touch sizes",
                "Larger buttons, rows and scroll bars for fingers. Auto turns them on on a phone.",
                Kind::Choice(&[("off", "Off"), ("on", "On"), ("auto", "Auto")]),
            ),
            row(
                "workbench",
                "code_keyboard",
                "Code keyboard",
                "On a phone or tablet, type with Coiman's own keyboard: brackets and symbols have their own keys.",
                Kind::Toggle,
            ),
            row(
                "workbench",
                "keyboard_suggestions",
                "Keyboard suggestions in code",
                "On a phone or tablet, the system's keyboard suggests and corrects words in code too, not only in text.",
                Kind::Toggle,
            ),
            row(
                "workbench",
                "keyboard_vibration",
                "Keyboard vibration",
                "A short vibration for each key of the code keyboard, where the device's own settings allow it.",
                Kind::Toggle,
            ),
            row(
                "workbench",
                "ui_font_size",
                "Interface font size",
                "Menus, side bar, tabs and status bar.",
                Kind::Decimal(8.0, 32.0),
            ),
            row(
                "workbench",
                "nest_files",
                "Nest files",
                "In the Explorer, show a file's tests, styles and what's built from it under it.",
                Kind::Toggle,
            ),
            row(
                "workbench",
                "explorer_sort_order",
                "Sort order",
                "How the Explorer orders a folder: folders first, mixed, files first, by type or by date modified.",
                Kind::Choice(crate::ui::explorer::SortOrder::CHOICES),
            ),
            row(
                "workbench",
                "compact_folders",
                "Compact packages",
                "In the Explorer, show packages holding only one package as one row, like org.example.",
                Kind::Toggle,
            ),
        ],
    ),
    (
        "Files",
        &[
            row(
                "files",
                "hot_exit",
                "Restore unsaved changes",
                "Bring them back on the next launch instead of asking on exit.",
                Kind::Toggle,
            ),
            row(
                "files",
                "safe_save",
                "Keep a copy while saving",
                "In the config folder, gone once the file is whole: a save stopped half way (a crash, a lost drive) is offered back.",
                Kind::Toggle,
            ),
            row(
                "files",
                "auto_save",
                "Auto save",
                "Save without asking, after you stop typing or when you leave the file or window.",
                Kind::Choice(&[("off", "Off"), ("after_delay", "After a delay"), ("focus_change", "On focus change")]),
            ),
            row(
                "files",
                "auto_save_delay_ms",
                "Auto save delay (ms)",
                "For \"After a delay\".",
                Kind::Whole(100, 60_000),
            ),
            row("files", "eol", "Line ending for new files", "", Kind::Choice(LINE_ENDINGS)),
            row("files", "encoding", "Encoding for new files", "", Kind::Choice(ENCODINGS)),
        ],
    ),
    (
        "Terminal",
        &[
            row(
                "terminal",
                "shell",
                "Shell",
                "Program and arguments. Empty uses the system's default.",
                Kind::Text("pwsh -NoLogo"),
            ),
            row("terminal", "scrollback", "Scrollback", "Lines kept per terminal.", Kind::Whole(100, 1_000_000)),
            row(
                "env",
                "",
                "Environment variables",
                "For terminals, Run and tasks. ${NAME} is the variable as Coiman started with it: PATH = ${PATH};C:/tools. With This folder chosen above, the project's own.",
                Kind::Env,
            ),
            row("terminal", "font_size", "Font size", "0 follows the code's size.", Kind::Decimal(0.0, 72.0)),
            row(
                "terminal",
                "restore",
                "Reopen terminals",
                "Start the shells that were open again, in their folders, when Coiman starts.",
                Kind::Toggle,
            ),
            row(
                "terminal",
                "ask_before_paste",
                "Ask before risky pastes",
                "Lines that would run as they're pasted, and characters that don't show.",
                Kind::Toggle,
            ),
            row(
                "terminal",
                "highlight_commands",
                "Color commands",
                "Color what is typed in a shell that leaves it plain. Colors of the shell's own are kept.",
                Kind::Toggle,
            ),
            row(
                "terminal",
                "profiles",
                "Profiles",
                "The shells found here, plus any [[terminal.profiles]] with a name and a command.",
                Kind::Button("New Terminal With Profile...", Command::NewTerminalWithProfile),
            ),
        ],
    ),
    (
        "Language servers",
        &[
            row(
                "lsp",
                "set_up_languages",
                "Set up languages",
                "Java, Python, C++ and others: what each downloads, the room it takes, and how to remove it.",
                Kind::Button("Choose...", Command::SetUpLanguages),
            ),
            row("lsp", "enabled", "Language servers", "Errors, completion, hover and go to definition.", Kind::Toggle),
            row(
                "lsp",
                "ask_to_install",
                "Offer to install",
                "Offer to install a missing language server.",
                Kind::Toggle,
            ),
            row("lsp", "completion", "IntelliSense", "Offer completions as you type, like VS Code.", Kind::Toggle),
            row(
                "lsp",
                "completion_trigger_characters",
                "Trigger characters",
                "Open completion after characters the server asks for, such as '.' and ':'.",
                Kind::Toggle,
            ),
            row(
                "lsp",
                "completion_snippets",
                "Snippets",
                "Expand snippet completions and place the cursor at their tab stops.",
                Kind::Toggle,
            ),
            row(
                "lsp",
                "completion_auto_import",
                "Auto imports",
                "Apply a completion's additional edits, normally the import it needs.",
                Kind::Toggle,
            ),
            row(
                "lsp",
                "completion_max_rows",
                "Completion rows",
                "Most completion rows to show. Large lists, such as Tailwind CSS, are capped.",
                Kind::Whole(12, 240),
            ),
            row("lsp.paths", "python", "Python server", "Program and arguments. Empty finds it.", Kind::Text("")),
            row(
                "lsp",
                "typescript_path",
                "TypeScript folder",
                "The folder with `tsserver.js`, or the typescript package. Empty finds the project's, npm's, or VS Code's.",
                Kind::Text(""),
            ),
            row(
                "lsp.paths",
                "typescript",
                "TypeScript server",
                "Program and arguments. Empty finds it.",
                Kind::Text(""),
            ),
            row("lsp.paths", "clangd", "C and C++ server", "Program and arguments. Empty finds it.", Kind::Text("")),
            row("lsp.paths", "java", "Java server", "Program and arguments. Empty finds it.", Kind::Text("")),
            row("lsp.paths", "csharp", "C# server", "Program and arguments. Empty finds it.", Kind::Text("")),
            row("lsp.paths", "go", "Go server", "Program and arguments. Empty finds it.", Kind::Text("")),
            row(
                "cpp",
                "compile_commands_dir",
                "C and C++ database folder",
                "Where compile_commands.json is, from the project. Empty leaves it to clangd.",
                Kind::Text(""),
            ),
            row(
                "cpp",
                "config",
                "C and C++ configuration",
                "In a database of several, such as Ninja Multi-Config's: Debug, Release...",
                Kind::Text(""),
            ),
            row(
                "web",
                "baseline",
                "Baseline target",
                "widely, newly or a year such as 2023. Flags web features below it. Empty flags nothing.",
                Kind::Text(""),
            ),
        ],
    ),
    (
        "Rust",
        &[
            row(
                "lsp",
                "rust_analyzer_path",
                "rust-analyzer path",
                "Empty finds it on PATH or in ~/.cargo/bin.",
                Kind::Text(""),
            ),
            row(
                "lsp",
                "rust_analyzer_memory",
                "rust-analyzer memory",
                "Minimal also skips build scripts and proc macros, so code depending on them shows false errors.",
                Kind::Choice(&[("default", "Default"), ("low", "Low"), ("minimal", "Minimal")]),
            ),
            row(
                "lsp",
                "rust_analyzer_separate_target",
                "rust-analyzer's own build folder",
                "Cargo no longer waits for its checks, but build output is duplicated.",
                Kind::Toggle,
            ),
            row(
                "cargo",
                "check_command",
                "Check on save",
                "",
                Kind::Choice(&[("check", "cargo check"), ("clippy", "cargo clippy")]),
            ),
            row(
                "cargo",
                "test_runner",
                "Test runner",
                "",
                Kind::Choice(&[
                    ("auto", "Automatic (nextest when installed)"),
                    ("cargo", "cargo test"),
                    ("nextest", "nextest"),
                ]),
            ),
            row(
                "testing",
                "parallel",
                "Tests at once",
                "For every test runner that can be told. 0 leaves it to the runner (usually one per CPU); 1 runs them one at a time.",
                Kind::Whole(0, 256),
            ),
            row(
                "debug",
                "codelldb_path",
                "CodeLLDB path",
                "Empty finds Coiman IDE's own install or VS Code's extension.",
                Kind::Text(""),
            ),
            row("debug", "step_into_std", "Step into the standard library", "Instead of over it.", Kind::Toggle),
        ],
    ),
    (
        "Git",
        &[
            row("git", "enabled", "Source control", "Needs git on PATH.", Kind::Toggle),
            row("git", "blame_inline", "Inline blame", "Show who last changed the cursor line.", Kind::Toggle),
            row(
                "git",
                "ask_leftovers",
                "Ask about leftovers",
                "Debug prints, breakpoints in the code, tests run alone and conflict markers, before a commit.",
                Kind::Toggle,
            ),
        ],
    ),
    (
        "Local history",
        &[
            row(
                "history",
                "enabled",
                "Keep local history",
                "A copy of a file each time it is saved or changed outside.",
                Kind::Toggle,
            ),
            row("history", "max_entries", "Versions per file", "", Kind::Whole(1, 10_000)),
            row("history", "max_days", "Days to keep", "", Kind::Whole(1, 3650)),
            row("history", "max_file_kb", "Largest file (KB)", "Larger files aren't kept.", Kind::Whole(1, 1_048_576)),
        ],
    ),
    (
        "Plugins",
        &[
            row("plugins", "enabled", "Load plugins", "Load installed native plugins.", Kind::Toggle),
            row(
                "plugins",
                "registry",
                "Registry",
                "A folder or an http(s)/file URL with a registry.json.",
                Kind::Text(""),
            ),
        ],
    ),
];

/// Whose settings to change: yours, the folder's, or yours for this folder.
fn scope_choice(ui: &mut egui::Ui, scope: &mut Scope, has_folder: bool, trusted: bool) {
    ui.selectable_value(scope, Scope::User, t!("User"));
    // Plain widgets, not a group of their own: each takes the next line when it doesn't fit.
    let choose = |ui: &mut egui::Ui, scope: &mut Scope, on: bool, value: Scope, text: &str| {
        let button = egui::Button::selectable(*scope == value, text);
        let response = ui.add_enabled(on, button);
        if response.clicked() {
            *scope = value;
        }
        response
    };
    choose(ui, scope, has_folder && trusted, Scope::Folder, t!("This folder"))
        .on_hover_text(t!("Kept in the folder, for everyone who has it"))
        .on_disabled_hover_text(t!("Open a trusted folder to change its settings"));
    choose(ui, scope, has_folder, Scope::OwnForFolder, t!("This folder, only me"))
        .on_hover_text(t!("Kept with your settings on this computer, over the folder's"))
        .on_disabled_hover_text(t!("Open a folder first"));
}

#[derive(Default)]
pub(crate) struct SettingsUi {
    pub(crate) open: bool,
    /// Show in the editor area as a tab instead of a floating window.
    pub(crate) tab: bool,
    filter: String,
    /// Whose settings are changed.
    pub(crate) scope: Scope,
    /// Text being typed and numbers being dragged, saved when finished.
    texts: HashMap<&'static str, String>,
    numbers: HashMap<&'static str, f64>,
    /// Fixed-width fonts, once looked up.
    fonts: Vec<String>,
    fonts_loading: Option<Receiver<Vec<String>>>,
    fonts_loaded: bool,
    /// A section picked in the row of sections, to scroll to.
    jump: Option<&'static str>,
    /// Environment variables: values being typed, by name, and the one being added.
    env_texts: HashMap<String, String>,
    env_new: (String, String),
}

/// An on/off switch. Returns whether it was flipped.
fn switch(ui: &mut egui::Ui, on: &mut bool) -> bool {
    let pal = theme::colors();
    let size = egui::vec2(36.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool_with_time(resp.id.with("switch"), *on, theme::press_time(ui.ctx()));
    let track = pal.widget_bg.lerp_to_gamma(pal.accent, t);
    let p = ui.painter();
    p.rect_filled(rect, 10.0, track);
    p.rect_stroke(rect, 10.0, egui::Stroke::new(1.0, pal.border), egui::StrokeKind::Inside);
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    let knob = if resp.hovered() { egui::Color32::WHITE } else { pal.text };
    p.circle_filled(egui::pos2(x, rect.center().y), 7.0, knob);
    resp.clicked()
}

/// A section's rows sit on this card.
fn card() -> egui::Frame {
    let pal = theme::colors();
    egui::Frame::new()
        .fill(pal.sidebar_bg)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .corner_radius(12.0)
        .inner_margin(egui::Margin::symmetric(16, 10))
}

/// A section's title: small, in the accent color, above its card.
fn section_title(ui: &mut egui::Ui, title: &str) -> egui::Response {
    ui.add_space(6.0);
    let text = RichText::new(t!(title)).size(14.0).strong().color(theme::colors().accent);
    let resp = ui.label(text);
    ui.add_space(2.0);
    resp
}

enum Action {
    Set(&'static str, &'static str, String),
    /// An environment variable set to a value, or (`None`) taken away.
    Env(String, Option<String>),
    Reset(&'static str, &'static str),
    Theme,
    Run(Command),
    /// Choose a picture, or with `true` a folder, for this setting.
    ChoosePath(&'static str, &'static str, bool),
    OpenFile,
    KeyboardShortcuts,
}

fn lookup<'a>(root: &'a Value, table: &str, key: &str) -> Option<&'a Value> {
    table.split('.').try_fold(root, |v, part| v.get(part))?.get(key)
}

fn literal(value: Value) -> String {
    value.to_string()
}

/// A choice as the Color theme row shows one: the value and ▾ at the row's right edge, its
/// options in a menu below. (A drop-down box of fixed width left the value off the edge
/// the other settings line up on.)
fn choice_menu(ui: &mut egui::Ui, shown: &str, options: impl FnOnce(&mut egui::Ui)) {
    // A long choice breaks in two on a narrow screen instead of widening the window.
    let button = ui.add(egui::Button::new(t!("{shown}  ▾", shown = shown)).wrap());
    egui::Popup::menu(&button).layout(crate::ui::theme::menu_order()).show(|ui| {
        ui.set_min_width(220.0);
        egui::ScrollArea::vertical().max_height(320.0).show(ui, options);
    });
}

/// Draws the control for one setting.
fn control(ui: &mut egui::Ui, state: &mut SettingsUi, row: &Row, value: Option<&Value>, out: &mut Option<Action>) {
    let (table, key) = (row.table, row.key);
    match row.kind {
        Kind::Toggle => {
            let mut on = value.and_then(Value::as_bool).unwrap_or(false);
            if switch(ui, &mut on) {
                *out = Some(Action::Set(table, key, literal(Value::Boolean(on))));
            }
        }
        Kind::Choice(options) => {
            let current = value.and_then(Value::as_str).unwrap_or("");
            let found = options.iter().find(|o| o.0 == current);
            let shown = found.map_or_else(|| current.to_owned(), |o| choice_name(key, o.0, o.1));
            choice_menu(ui, &shown, |ui| {
                for (v, name) in options {
                    if ui.selectable_label(*v == current, choice_name(key, v, name)).clicked() {
                        *out = Some(Action::Set(table, key, literal(Value::String((*v).to_owned()))));
                    }
                }
            });
        }
        Kind::Button(label, command) => {
            if ui.button(t!(label)).clicked() {
                *out = Some(Action::Run(command));
            }
        }
        Kind::Text(hint) | Kind::Picture(hint) => {
            // Laid out from the right: these end up after the path.
            if matches!(row.kind, Kind::Picture(_)) {
                if ui.button(t!("Folder...")).clicked() {
                    *out = Some(Action::ChoosePath(table, key, true));
                }
                if ui.button(t!("File...")).clicked() {
                    *out = Some(Action::ChoosePath(table, key, false));
                }
            }
            // A narrow screen: the path gets what the buttons leave.
            let room = ui.available_width().clamp(60.0, 260.0);
            let saved = value.and_then(Value::as_str).unwrap_or("");
            let text = state.texts.entry(key).or_insert_with(|| saved.to_owned());
            let edit = ui.add(egui::TextEdit::singleline(text).hint_text(t!(hint)).desired_width(room));
            if edit.lost_focus() {
                if text != saved {
                    *out = Some(Action::Set(table, key, literal(Value::String(text.clone()))));
                }
                state.texts.remove(key);
            } else if !edit.has_focus() {
                // Not being edited: follow the file.
                saved.clone_into(text);
            }
        }
        Kind::Env => {
            let vars: Vec<(String, String)> = value
                .and_then(Value::as_table)
                .map(|t| t.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_owned())).collect())
                .unwrap_or_default();
            // Name, value and a button in a row, narrower on a phone.
            let name_w = (ui.available_width() * 0.3).min(140.0);
            let value_w = (ui.available_width() - name_w - 90.0).clamp(60.0, 320.0);
            ui.vertical(|ui| {
                for (name, saved) in &vars {
                    ui.horizontal(|ui| {
                        ui.add_sized([name_w, 20.0], egui::Label::new(RichText::new(name).monospace()).truncate());
                        let text = state.env_texts.entry(name.clone()).or_insert_with(|| saved.clone());
                        let edit = ui.add(egui::TextEdit::singleline(text).desired_width(value_w));
                        if edit.lost_focus() {
                            if text != saved {
                                *out = Some(Action::Env(name.clone(), Some(text.clone())));
                            }
                            state.env_texts.remove(name);
                        } else if !edit.has_focus() {
                            saved.clone_into(text);
                        }
                        if ui.small_button("×").on_hover_text(t!("Take {name} away", name = name)).clicked() {
                            *out = Some(Action::Env(name.clone(), None));
                        }
                    });
                }
                ui.horizontal(|ui| {
                    let (name, val) = &mut state.env_new;
                    let valid = !name.is_empty()
                        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                        && !name.starts_with(|c: char| c.is_ascii_digit());
                    ui.add(egui::TextEdit::singleline(name).hint_text(t!("NAME")).desired_width(name_w));
                    ui.add(egui::TextEdit::singleline(val).hint_text(t!("value")).desired_width(value_w));
                    if ui.add_enabled(valid, egui::Button::new(t!("Add"))).clicked() {
                        *out = Some(Action::Env(name.clone(), Some(val.clone())));
                        name.clear();
                        val.clear();
                    }
                });
            });
        }
        Kind::Font => {
            let current = value.and_then(Value::as_str).unwrap_or("");
            let shown = if current.is_empty() { t!("Built-in") } else { current };
            choice_menu(ui, shown, |ui| {
                if ui.selectable_label(current.is_empty(), t!("Built-in")).clicked() {
                    *out = Some(Action::Set(table, key, literal(Value::String(String::new()))));
                }
                for name in &state.fonts {
                    if ui.selectable_label(name == current, name).clicked() {
                        *out = Some(Action::Set(table, key, literal(Value::String(name.clone()))));
                    }
                }
                if state.fonts_loading.is_some() {
                    ui.label(t!("Looking for fonts…"));
                }
            });
        }
        Kind::Theme => {
            let current = value.and_then(Value::as_str).unwrap_or("");
            let shown = if theme::follows_system(current) { theme::FOLLOW_SYSTEM } else { current };
            let label = format!("{shown}  ▾");
            if ui.add(egui::Button::new(label).wrap()).clicked() {
                *out = Some(Action::Theme);
            }
        }
        Kind::Whole(low, high) => {
            let saved = value.and_then(Value::as_integer).unwrap_or(0) as f64;
            if let Some(v) = number(ui, state, key, saved, low as f64, high as f64, 0) {
                *out = Some(Action::Set(table, key, literal(Value::Integer(v.round() as i64))));
            }
        }
        Kind::Decimal(low, high) => {
            let saved = value.and_then(Value::as_float).unwrap_or(0.0);
            if let Some(v) = number(ui, state, key, saved, low, high, 1) {
                *out = Some(Action::Set(table, key, literal(Value::Float(v))));
            }
        }
    }
}

/// A number field. Gives the value when the user finishes changing it.
fn number(
    ui: &mut egui::Ui,
    state: &mut SettingsUi,
    key: &'static str,
    saved: f64,
    low: f64,
    high: f64,
    decimals: usize,
) -> Option<f64> {
    let mut value = state.numbers.get(key).copied().unwrap_or(saved);
    let field = ui.add(egui::DragValue::new(&mut value).range(low..=high).fixed_decimals(decimals).speed(0.2));
    if field.changed() {
        state.numbers.insert(key, value);
    }
    if field.drag_stopped() || field.lost_focus() {
        return state.numbers.remove(key).filter(|v| *v != saved);
    }
    None
}

/// Every setting, as (label, section), for Search Everywhere.
pub(crate) fn searchable() -> Vec<(String, String)> {
    let rows = SECTIONS.iter().flat_map(|(title, rows)| rows.iter().map(move |r| (r.label, *title)));
    rows.map(|(label, title)| (t!(label).to_owned(), t!(title).to_owned())).collect()
}

impl CodeApp {
    /// Whether Settings exists as an editor tab.
    pub(crate) fn settings_tab_open(&self) -> bool {
        self.settings_ui.open && self.settings_ui.tab
    }

    /// Whether Settings is the tab currently in front.
    pub(crate) fn showing_settings_tab(&self) -> bool {
        self.settings_tab_open() && matches!(self.active_view, Some(crate::app::views::view_tabs::ActiveView::Settings))
    }

    pub(crate) fn open_settings_tab(&mut self) {
        self.settings_ui.scope = Scope::User;
        self.settings_ui.tab = true;
        self.settings_ui.open = true;
        self.active_view = Some(crate::app::views::view_tabs::ActiveView::Settings);
    }

    pub(crate) fn close_settings_tab(&mut self) {
        self.settings_ui.tab = false;
        self.settings_ui.open = false;
        if matches!(self.active_view, Some(crate::app::views::view_tabs::ActiveView::Settings)) {
            self.active_view = None;
        }
    }

    /// Opens Settings, the user's or this folder's, shared or not: in its window, or as the tab in front.
    pub(crate) fn open_settings(&mut self, scope: Scope) {
        if self.settings.workbench.settings_in_tab {
            self.show_view_tab(crate::app::views::view_tabs::ViewTab::Settings);
        } else {
            self.settings_ui.tab = false;
            self.settings_ui.open = true;
        }
        self.settings_ui.scope = scope;
    }

    /// Opens Settings on one setting.
    pub(crate) fn show_setting(&mut self, label: &str) {
        self.settings_ui.filter = label.to_owned();
        self.open_settings(Scope::User);
    }

    pub(crate) fn settings_tab_view(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let current = Value::try_from(&self.settings).unwrap_or(Value::Boolean(false));
        let defaults = Value::try_from(Settings::default()).unwrap_or(Value::Boolean(false));
        let (has_folder, trusted) = (self.explorer.root.is_some(), self.restricted_folder().is_none());
        if !has_folder || (!trusted && self.settings_ui.scope == Scope::Folder) {
            self.settings_ui.scope = Scope::User;
        }
        let mut action = None;
        let state = &mut self.settings_ui;
        if !state.fonts_loaded {
            state.fonts_loaded = true;
            let (tx, rx) = mpsc::channel();
            state.fonts_loading = Some(rx);
            let wake = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(coiman_core::appearance::fonts::monospace_families(
                    &coiman_core::appearance::fonts::installed(),
                ));
                wake.request_repaint();
            });
        }
        if let Some(fonts) = state.fonts_loading.as_ref().and_then(|rx| rx.try_recv().ok()) {
            state.fonts = fonts;
            state.fonts_loading = None;
        }

        let pal = theme::colors();
        let frame = egui::Frame::new().fill(pal.editor_bg).inner_margin(egui::Margin::symmetric(18, 12));
        frame.show(ui, |ui| {
            theme::reading_row_wrapped(ui, |ui| {
                let search_w = (ui.available_width() - 280.0).clamp(140.0, 300.0);
                ui.add(
                    egui::TextEdit::singleline(&mut state.filter)
                        .hint_text(t!("Search settings"))
                        .desired_width(search_w)
                        .align(theme::reading_start()),
                );
                scope_choice(ui, &mut state.scope, has_folder, trusted);
                if ui.button(t!("Keyboard Shortcuts")).clicked() {
                    action = Some(Action::KeyboardShortcuts);
                }
                if ui.button(t!("Edit as File")).clicked() {
                    action = Some(Action::OpenFile);
                }
            });
            ui.add_space(6.0);
            let filter = folded(&state.filter);
            let matches = |r: &Row| {
                if r.key == "set_up_languages" && !coiman_core::platform::SMALL {
                    return false;
                }
                filter.is_empty()
                    || folded(r.label).contains(&filter)
                    || folded(r.help).contains(&filter)
                    || folded(t!(r.label)).contains(&filter)
                    || folded(t!(r.help)).contains(&filter)
                    || r.key.contains(&filter)
            };
            theme::reading_row_wrapped(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                for (title, _) in SECTIONS {
                    let selected = state.jump == Some(title);
                    if ui.selectable_label(selected, t!(title)).clicked() {
                        state.jump = Some(title);
                    }
                }
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                theme::keep_typed_in_sight(ui);
                for (title, rows) in SECTIONS {
                    let rows: Vec<&Row> = rows.iter().filter(|r| matches(r)).collect();
                    if rows.is_empty() {
                        continue;
                    }
                    let heading = theme::reading_column(ui, |ui| section_title(ui, title)).inner;
                    if state.jump == Some(title) {
                        heading.scroll_to_me(Some(Align::TOP));
                        state.jump = None;
                    }
                    card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for row in rows {
                            let value = lookup(&current, row.table, row.key);
                            let changed = value != lookup(&defaults, row.table, row.key);
                            theme::reading_row(ui, |ui| {
                                theme::reading_column(ui, |ui| {
                                    // A width of its own: lines that start at the right need an edge to
                                    // start from, and long help must leave the option its room.
                                    let all = ui.available_width();
                                    ui.set_width((all - 600.0).max(all / 2.0));
                                    ui.label(RichText::new(t!(row.label)).strong());
                                    ui.label(RichText::new(t!(row.help)).small().color(pal.text_dim));
                                });
                                ui.with_layout(theme::from_the_end(), |ui| {
                                    ui.add_space(12.0);
                                    control(ui, state, row, value, &mut action);
                                    if changed && ui.small_button(t!("Reset")).clicked() {
                                        action = Some(Action::Reset(row.table, row.key));
                                    }
                                });
                            });
                            ui.add_space(4.0);
                        }
                    });
                    ui.add_space(8.0);
                }
            });
        });

        let scope = self.settings_ui.scope;
        let result = match action {
            Some(Action::Set(table, key, value)) => self.change_setting(&ctx, scope, table, key, Some(&value)),
            Some(Action::Env(name, value)) => {
                let value = value.map(|v| literal(Value::String(v)));
                self.change_setting(&ctx, scope, "env", &name, value.as_deref())
            }
            Some(Action::Reset(table, key)) => self.change_setting(&ctx, scope, table, key, None),
            Some(Action::ChoosePath(table, key, folder)) => {
                let kind = format!("setting_{table}_{key}");
                let dialog = self.file_dialog(&kind);
                let (dialog, pick) = if folder {
                    (dialog.set_title(t!("Choose a folder")), crate::hooks::PickKind::Folder)
                } else {
                    let pictures = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];
                    (
                        dialog.add_filter(t!("Pictures"), &pictures).set_title(t!("Choose a picture")),
                        crate::hooks::PickKind::File,
                    )
                };
                self.choose(&kind, dialog, pick, crate::app::views::choose::Then::Setting { scope, table, key });
                Ok(())
            }
            Some(Action::Run(command)) => {
                self.run_command(&ctx, command);
                Ok(())
            }
            Some(Action::Theme) => {
                self.run_command(&ctx, Command::SelectTheme);
                Ok(())
            }
            Some(Action::KeyboardShortcuts) => {
                self.keys_ui.open = true;
                Ok(())
            }
            Some(Action::OpenFile) => {
                let file = scope.file(self.explorer.root.as_deref());
                let (path, contents) = file.map_or((None, String::new()), |(p, c)| (Some(p), c));
                self.open_config_file(path, contents);
                self.close_settings_tab();
                Ok(())
            }
            None => Ok(()),
        };
        if let Err(e) = result {
            self.status = Some(e);
        }
    }

    pub(crate) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_ui.open || self.settings_ui.tab {
            return;
        }
        let current = Value::try_from(&self.settings).unwrap_or(Value::Boolean(false));
        let defaults = Value::try_from(Settings::default()).unwrap_or(Value::Boolean(false));
        let (has_folder, trusted) = (self.explorer.root.is_some(), self.restricted_folder().is_none());
        if !has_folder || (!trusted && self.settings_ui.scope == Scope::Folder) {
            self.settings_ui.scope = Scope::User;
        }
        let mut open = !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut action = None;
        let state = &mut self.settings_ui;
        if !state.fonts_loaded {
            state.fonts_loaded = true;
            let (tx, rx) = mpsc::channel();
            state.fonts_loading = Some(rx);
            let wake = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(coiman_core::appearance::fonts::monospace_families(
                    &coiman_core::appearance::fonts::installed(),
                ));
                wake.request_repaint();
            });
        }
        if let Some(fonts) = state.fonts_loading.as_ref().and_then(|rx| rx.try_recv().ok()) {
            state.fonts = fonts;
            state.fonts_loading = None;
        }
        // As wide as its rows need, and most of the window's height. A new id, so a size saved before doesn't stay.
        let room = ctx.content_rect().size();
        // Narrow screens (a phone, a small window) get nearly all the width. The size follows
        // the window each frame, so shrinking the window never leaves Settings cut off.
        // The content's width: the frame adds its margins (18 each side) and the gap to the edge.
        let width = if room.x < 700.0 { room.x - 52.0 } else { (room.x * 0.8).min(860.0) };
        let size = egui::vec2(width.max(200.0), window_height(room.y));
        let narrow = size.x < 600.0;
        let pal = theme::colors();
        egui::Window::new(RichText::new(t!("Settings")).size(17.0).strong())
            // egui keeps a window as wide as its content was, so a new width is a new window.
            .id(egui::Id::unique(("settings_window_fitted", size.x.round() as i32)))
            .open(&mut open)
            .collapsible(false)
            .frame(
                egui::Frame::window(&ctx.global_style())
                    .fill(pal.editor_bg)
                    .corner_radius(16.0)
                    .stroke(egui::Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::symmetric(18, 12)),
            )
            .fixed_size(size)
            .default_pos(ctx.content_rect().center() - size / 2.0)
            .constrain(true)
            .show(ctx, |ui| {
                // Its first frame lays out unbounded, and egui keeps a window as wide as its
                // content was: hold the content to the size wanted.
                ui.set_max_width(size.x - 36.0);
                theme::reading_row_wrapped(ui, |ui| {
                    let search_w = (ui.available_width() - 16.0).clamp(120.0, 240.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut state.filter)
                            .hint_text(t!("Search settings"))
                            .desired_width(search_w)
                            .align(theme::reading_start()),
                    );
                    scope_choice(ui, &mut state.scope, has_folder, trusted);
                    if ui.button(t!("Keyboard Shortcuts")).clicked() {
                        action = Some(Action::KeyboardShortcuts);
                    }
                    if ui.button(t!("Edit as File")).clicked() {
                        action = Some(Action::OpenFile);
                    }
                });
                let filter = folded(&state.filter);
                let matches = |r: &Row| {
                    filter.is_empty()
                        || folded(r.label).contains(&filter)
                        || folded(r.help).contains(&filter)
                        || folded(t!(r.label)).contains(&filter)
                        || folded(t!(r.help)).contains(&filter)
                        || r.key.contains(&filter)
                };
                ui.add_space(6.0);
                theme::reading_row_wrapped(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for (title, rows) in SECTIONS {
                        // With a tall keyboard up, the rows get the little room there is.
                        if room.y < LOW_ROOM || !rows.iter().any(matches) {
                            continue;
                        }
                        let picked = state.jump == Some(*title);
                        let fill = if picked { pal.accent.gamma_multiply(0.18) } else { egui::Color32::TRANSPARENT };
                        // Sized before it's placed, so the row wraps whole chips (a frame
                        // laid out in place would squeeze its word onto many lines).
                        let font = egui::TextStyle::Body.resolve(ui.style());
                        let galley = ui.painter().layout_no_wrap(t!(title).to_owned(), font, pal.text);
                        let (rect, resp) =
                            ui.allocate_exact_size(galley.size() + egui::vec2(20.0, 6.0), egui::Sense::click());
                        let fill = if resp.hovered() && !picked { pal.hover_bg } else { fill };
                        ui.painter().rect(
                            rect,
                            11.0,
                            fill,
                            egui::Stroke::new(1.0, pal.border),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, pal.text);
                        if resp.clicked() {
                            state.jump = Some(*title);
                        }
                    }
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    theme::keep_typed_in_sight(ui);
                    // Larger than the rest of the workbench: this is a page for reading.
                    let style = ui.style_mut();
                    for (text, scale) in [
                        (egui::TextStyle::Body, 1.25),
                        (egui::TextStyle::Button, 1.25),
                        (egui::TextStyle::Monospace, 1.25),
                        (egui::TextStyle::Heading, 1.2),
                    ] {
                        if let Some(font) = style.text_styles.get_mut(&text) {
                            font.size *= scale;
                        }
                    }
                    style.spacing.interact_size.y *= 1.3;
                    style.spacing.icon_width *= 1.3;
                    style.spacing.icon_width_inner *= 1.3;
                    let help_size = ui.text_style_height(&egui::TextStyle::Body) * 0.82;
                    for (title, rows) in SECTIONS {
                        if !rows.iter().any(matches) {
                            continue;
                        }
                        let heading = theme::reading_column(ui, |ui| section_title(ui, title)).inner;
                        if state.jump == Some(*title) {
                            heading.scroll_to_me(Some(egui::Align::TOP));
                            state.jump = None;
                        }
                        let shown: Vec<&Row> = rows.iter().filter(|r| matches(r)).collect();
                        card().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for (n, row) in shown.iter().enumerate() {
                                if n > 0 {
                                    let y = ui.cursor().top() - 4.0;
                                    let x = ui.max_rect().x_range();
                                    ui.painter().hline(x, y, egui::Stroke::new(1.0, pal.border.gamma_multiply(0.6)));
                                }
                                let env = matches!(row.kind, Kind::Env);
                                // The env row shows the whole table; it has no default to go back to.
                                let value = if env { current.get("env") } else { lookup(&current, row.table, row.key) };
                                let default = lookup(&defaults, row.table, row.key);
                                let changed = !env
                                    && match (value, default) {
                                        (Some(v), Some(d)) => v != d,
                                        (Some(v), None) => v.as_str() != Some(""),
                                        _ => false,
                                    };
                                let words = |ui: &mut egui::Ui| {
                                    ui.label(t!(row.label));
                                    if !row.help.is_empty() {
                                        let help =
                                            RichText::new(t!(row.help)).size(help_size).color(theme::colors().text_dim);
                                        ui.add(egui::Label::new(help).wrap());
                                    }
                                };
                                // Narrow (a phone, a small window): the option goes under its words;
                                // so does the env editor, a list wider than a column.
                                if narrow || env {
                                    words(ui);
                                    theme::reading_row_wrapped(ui, |ui| {
                                        control(ui, state, row, value, &mut action);
                                        if changed && ui.small_button(t!("Reset")).clicked() {
                                            action = Some(Action::Reset(row.table, row.key));
                                        }
                                    });
                                } else {
                                    theme::reading_row(ui, |ui| {
                                        theme::reading_column(ui, |ui| {
                                            ui.set_width((ui.available_width() - 320.0).max(200.0));
                                            words(ui);
                                        });
                                        // At the far edge, so options line up down the page.
                                        ui.with_layout(theme::from_the_end(), |ui| {
                                            ui.add_space(12.0);
                                            control(ui, state, row, value, &mut action);
                                            if changed && ui.small_button(t!("Reset")).clicked() {
                                                action = Some(Action::Reset(row.table, row.key));
                                            }
                                        });
                                    });
                                }
                                ui.add_space(8.0);
                            }
                        });
                        ui.add_space(14.0);
                    }
                });
            });
        self.settings_ui.open = open;
        let scope = self.settings_ui.scope;
        let result = match action {
            Some(Action::Set(table, key, value)) => self.change_setting(ctx, scope, table, key, Some(&value)),
            Some(Action::Env(name, value)) => {
                let value = value.map(|v| literal(Value::String(v)));
                self.change_setting(ctx, scope, "env", &name, value.as_deref())
            }
            Some(Action::Reset(table, key)) => self.change_setting(ctx, scope, table, key, None),
            Some(Action::ChoosePath(table, key, folder)) => {
                let kind = format!("setting_{table}_{key}");
                let dialog = self.file_dialog(&kind);
                let (dialog, pick) = if folder {
                    (dialog.set_title(t!("Choose a folder")), crate::hooks::PickKind::Folder)
                } else {
                    let pictures = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];
                    (
                        dialog.add_filter(t!("Pictures"), &pictures).set_title(t!("Choose a picture")),
                        crate::hooks::PickKind::File,
                    )
                };
                self.choose(&kind, dialog, pick, crate::app::views::choose::Then::Setting { scope, table, key });
                Ok(())
            }
            Some(Action::Run(command)) => {
                self.run_command(ctx, command);
                Ok(())
            }
            Some(Action::Theme) => {
                self.run_command(ctx, Command::SelectTheme);
                Ok(())
            }
            Some(Action::KeyboardShortcuts) => {
                self.keys_ui.open = true;
                Ok(())
            }
            Some(Action::OpenFile) => {
                let file = scope.file(self.explorer.root.as_deref());
                let (path, contents) = file.map_or((None, String::new()), |(p, c)| (Some(p), c));
                self.open_config_file(path, contents);
                self.settings_ui.open = false;
                self.settings_ui.tab = false;
                Ok(())
            }
            None => Ok(()),
        };
        if let Err(e) = result {
            self.status = Some(e);
        }
    }
}

/// Under this much height, Settings leaves out what isn't a setting.
const LOW_ROOM: f32 = 360.0;

/// The Settings window's height in a room this high: most of it, all but the title's when low.
fn window_height(room: f32) -> f32 {
    (room * 0.86).min(room - 80.0).max(80.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_have_a_flag_drawn_in_color() {
        let ctx = egui::Context::default();
        CodeApp::new(None, &ctx).install_fonts(&ctx);
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        for (code, name) in LANGUAGE_CHOICES.iter().filter(|l| l.0 != "system") {
            let flag = language_flag(code).unwrap_or_else(|| panic!("{name} has no flag"));
            for font in [egui::FontId::proportional(14.0), egui::FontId::monospace(14.0)] {
                let row = ctx.fonts_mut(|f| f.layout_no_wrap(flag.to_owned(), font, egui::Color32::WHITE));
                let drawn: Vec<_> = row.rows[0].glyphs.iter().filter(|g| !g.uv_rect.is_nothing()).collect();
                assert!(drawn.len() == 1 && drawn[0].is_color, "{name}: {} glyphs", drawn.len());
            }
        }
    }

    #[test]
    fn settings_open_in_any_room() {
        for room in 0..1200 {
            let height = window_height(room as f32);
            assert!(height >= 80.0 && (height <= room as f32 || room < 80), "{room}: {height}");
        }
        assert_eq!(theme::within(5.0, 10.0, 0.0), 10.0);
    }

    #[test]
    fn a_keyboard_coming_up_leaves_the_typed_field_in_sight() {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut frame = |height: f32, time: f64, focus: bool| {
            let (mut field, mut seen) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, height));
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    theme::keep_typed_in_sight(ui);
                    seen = ui.clip_rect();
                    ui.add_space(500.0);
                    let edit = ui.text_edit_singleline(&mut text);
                    if focus {
                        edit.request_focus();
                    }
                    field = edit.rect;
                    ui.add_space(40.0);
                });
            });
            out.textures_delta.clear();
            (field, seen)
        };
        for n in 0..5 {
            frame(700.0, f64::from(n) * 0.016, n == 1);
        }
        for n in 5..60 {
            frame(220.0, f64::from(n) * 0.016, false);
        }
        let (field, seen) = frame(220.0, 1.0, false);
        assert!(seen.contains_rect(field), "{field:?} in {seen:?}");
    }
}

#[cfg(test)]
mod fit_tests {
    use super::*;

    /// The window itself stays on a phone's screen, whatever is in it.
    #[test]
    fn the_window_fits_a_phone() {
        let ctx = egui::Context::default();
        let mut app = CodeApp::new(None, &ctx);
        app.settings.env.insert("JAVA_HOME".to_owned(), "/a/long/path/to/a/java/kit".to_owned());
        app.settings_ui.open = true;
        app.settings_ui.tab = false;
        // The longest words a button here shows.
        app.settings.workbench.color_theme = theme::FOLLOW_SYSTEM.to_owned();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360.0, 800.0));
        for _ in 0..4 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| app.settings_window(ui.ctx()));
            out.textures_delta.clear();
        }
        let id = egui::Id::unique(("settings_window_fitted", 308));
        let window = ctx.memory(|m| m.area_rect(id)).expect("the window is shown");
        // The content's 308 and the frame around it.
        assert!(window.width() <= 308.0 + 40.0, "the window is {} wide", window.width());
    }

    /// No setting is wider than a phone: one that is stretches the whole window off the screen.
    #[test]
    fn every_setting_fits_a_phone() {
        const WIDTH: f32 = 300.0;
        let mut settings = Settings::default();
        settings.env.insert("JAVA_HOME".to_owned(), "/a/long/path/to/a/java/kit".to_owned());
        let values = Value::try_from(&settings).unwrap();
        let ctx = egui::Context::default();
        let mut state = SettingsUi::default();
        for (_, rows) in SECTIONS {
            for row in *rows {
                let env = matches!(row.kind, Kind::Env);
                let value = if env { values.get("env") } else { lookup(&values, row.table, row.key) };
                let mut width = 0.0;
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    ui.scope(|ui| {
                        ui.set_max_width(WIDTH);
                        theme::reading_row(ui, |ui| control(ui, &mut state, row, value, &mut None));
                        width = ui.min_rect().width();
                    });
                });
                out.textures_delta.clear();
                assert!(width <= WIDTH + 0.5, "{} is {width} wide", row.label);
            }
        }
    }
}
