//! Layered TOML settings.
//!
//! Layers, lowest to highest priority:
//! 1. built-in defaults,
//! 2. user settings: `<config dir>/settings.toml`,
//! 3. workspace settings: `<folder>/.coiman/settings.toml` (or `.rust-code`, from before),
//! 4. your own for that folder: `<config dir>/projects/<name>/settings.toml`, which nobody
//!    else gets with the project.
//!
//! Each file may contain `extends = "other.toml"` (relative to the file) to
//! inherit from another file, and `[windows]` / `[macos]` / `[linux]` tables
//! whose contents apply only on that platform.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
#[derive(Default)]
pub struct Settings {
    pub editor: EditorSettings,
    pub workbench: WorkbenchSettings,
    pub files: FilesSettings,
    pub lsp: LspSettings,
    pub terminal: TerminalSettings,
    pub git: GitSettings,
    pub cargo: CargoSettings,
    pub testing: TestingSettings,
    pub history: HistorySettings,
    pub debug: DebugSettings,
    pub plugins: PluginSettings,
    pub python: PythonSettings,
    pub web: WebSettings,
    pub cpp: CppSettings,
    /// More backslash names: `to = "⟶"`. Yours win over the shipped ones.
    pub symbols: std::collections::HashMap<String, String>,
    /// Environment variables for terminals, Run and tasks: `RUST_LOG = "debug"`. A project's
    /// `.coiman/settings.toml` adds to and overrides the user's. `${NAME}` is the variable as
    /// the app was started with it: `PATH = "${PATH};C:/tools"`.
    pub env: std::collections::BTreeMap<String, String>,
    pub workspace: WorkspaceSettings,
    pub packs: PackSettings,
}

impl Settings {
    /// Whether pack `id` (see [`crate::packs`]) is installed.
    pub fn pack_on(&self, id: &str) -> bool {
        crate::packs::is_on(&self.packs.installed, id)
    }
}

/// Which packs of extras are installed (see [`crate::packs`]); a project's own settings can
/// name its own.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct PackSettings {
    /// Pack ids, or `"all"`. New installs start with none; settings from before packs have
    /// every one, so nothing goes missing.
    pub installed: Vec<String>,
}

impl Default for PackSettings {
    fn default() -> Self {
        Self { installed: vec!["all".to_owned()] }
    }
}

/// More than one folder in a window (a project's own setting, in `.coiman/settings.toml`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct WorkspaceSettings {
    /// Folders shown and searched beside the project: relative to it, or whole paths.
    pub folders: Vec<String>,
}

impl WorkspaceSettings {
    /// The folders as paths, those that exist, each once and never the project itself.
    pub fn resolved(&self, root: &Path) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        for f in &self.folders {
            let p = Path::new(f.trim());
            let path = if p.is_absolute() { p.to_path_buf() } else { root.join(p) };
            let path = normalize(&path);
            if path.is_dir() && !out.contains(&path) && path != root {
                out.push(path);
            }
        }
        out
    }
}

/// A VS Code `.code-workspace` file's folders, as paths (relative ones to the file's folder).
pub fn code_workspace_folders(file: &Path, text: &str) -> Result<Vec<PathBuf>, String> {
    let doc: serde_json::Value =
        serde_json::from_str(&crate::appearance::theme::strip_jsonc(text)).map_err(|e| e.to_string())?;
    let base = file.parent().unwrap_or(Path::new("."));
    let folders = doc.get("folders").and_then(|f| f.as_array()).ok_or(crate::t!("no `folders` in it"))?;
    Ok(folders
        .iter()
        .filter_map(|f| f.get("path").and_then(|p| p.as_str()))
        .map(|p| {
            let p = Path::new(p);
            normalize(&if p.is_absolute() { p.to_path_buf() } else { base.join(p) })
        })
        .collect())
}

/// `path` with its `.` and `..` worked out, without asking the disk.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `folder` as the workspace's setting stores it: relative to `root` when it's beside or under
/// it (`../shared`), else whole.
pub fn workspace_folder_entry(root: &Path, folder: &Path) -> String {
    let rel = pathdiff(folder, root);
    rel.map_or_else(|| folder.display().to_string(), |r| r.to_string_lossy().replace('\\', "/"))
}

/// `path` relative to `base`, when they share a root (on another drive there's none).
fn pathdiff(path: &Path, base: &Path) -> Option<PathBuf> {
    let (p, b): (Vec<_>, Vec<_>) = (path.components().collect(), base.components().collect());
    if p.first() != b.first() {
        return None;
    }
    let same = p.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut out = PathBuf::new();
    for _ in same..b.len() {
        out.push("..");
    }
    for c in &p[same..] {
        out.push(c.as_os_str());
    }
    Some(out)
}

/// `value` with each `${NAME}` replaced by `lookup(NAME)` (empty when unset).
pub fn expand_env(value: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(at) = rest.find("${") {
        out.push_str(&rest[..at]);
        match rest[at + 2..].find('}') {
            Some(end) => {
                out.push_str(&lookup(&rest[at + 2..at + 2 + end]).unwrap_or_default());
                rest = &rest[at + 2 + end + 1..];
            }
            None => {
                out.push_str(&rest[at..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct CppSettings {
    /// The folder of the `compile_commands.json` clangd reads, relative to the
    /// project. Empty leaves it to clangd.
    pub compile_commands_dir: String,
    /// In a database of several configurations, the one to read.
    pub config: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct WebSettings {
    /// Which browsers a project promises: "widely", "newly" or a year such as "2023".
    /// Empty: only say what's available, and don't flag anything.
    pub baseline: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct PythonSettings {
    /// An environment's folder or a Python, relative to the folder; empty works it out.
    pub interpreter: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct EditorSettings {
    /// A fixed-width font installed on the system, or a path to a font file.
    /// Empty uses the built-in font.
    pub font_family: String,
    pub font_size: f32,
    pub word_wrap: bool,
    pub indent_guides: bool,
    /// Brighten the indent guide of the block holding the cursor
    /// (`editor.guides.highlightActiveIndentation`).
    pub highlight_active_indentation: bool,
    pub bracket_pair_colorization: bool,
    /// Mark the matching start or end tag when the cursor is in a tag's name.
    pub matching_tags: bool,
    /// A line in the bracket's color from the pair around the cursor to its closer
    /// (`editor.guides.bracketPairs: active`).
    pub bracket_pair_guides: bool,
    /// Format the file with its language server when saving.
    pub format_on_save: bool,
    /// Warn about loops that look endless and memory that looks leaked.
    pub likely_problems: bool,
    /// Check HTML and XML for tags left open, misnested or broken.
    pub markup_problems: bool,
    /// Look for problems in files that aren't open too, when a folder opens and after a save.
    pub problems_in_every_file: bool,
    /// Underline misspelled words in comments, sentences in strings, and written text.
    pub spelling: bool,
    /// The languages words may be in, as in `en, pt-PT`. Empty is English and the interface's.
    pub spelling_languages: String,
    /// Show colors written in a file on themselves (`editor.colorDecorators`).
    pub color_decorators: bool,
    /// Show font names in style sheets in their own font, with a card of samples on hover.
    pub font_previews: bool,
    /// Enter after `/**` above a function writes a Doxygen comment for it.
    pub doc_comment_templates: bool,
    /// Type a tag's end for it in HTML, XML and JSX (`html.autoClosingTags`).
    pub auto_close_tags: bool,
    /// `=` after an attribute's name adds `""` (`html.autoCreateQuotes`).
    pub auto_create_quotes: bool,
    /// Renaming a tag renames its partner (`editor.linkedEditing`, Auto Rename Tag).
    pub rename_tags: bool,
    /// File and folder names while a path is typed in a string (Path Intellisense).
    pub path_completion: bool,
    /// Columns per indent level (`.editorconfig` and detection take priority).
    pub tab_size: usize,
    /// Indent with spaces rather than tabs.
    pub insert_spaces: bool,
    /// Follow how each file is already indented.
    pub detect_indentation: bool,
    /// Type brackets and quotes in pairs.
    pub auto_close_brackets: bool,
    /// Color symbols by what the language server says they are.
    pub semantic_highlighting: bool,
    /// Show inferred types and parameter names in the text.
    pub inlay_hints: bool,
    /// Columns to draw a line after, in languages whose profile names none.
    pub rulers: Vec<usize>,
    /// Show a bar of glyphs for languages whose profile has them.
    pub glyph_bar: bool,
    /// More folders to look for included files in, from the project's folder.
    pub include_paths: Vec<String>,
    /// Color each column of CSV and TSV files in the text.
    pub csv_colors: bool,
    /// Tab grows Emmet abbreviations in HTML and CSS.
    pub emmet: bool,
    /// Show what servers report about a line at its end, such as reference counts.
    pub code_lens: bool,
    /// Glide to the new position when keys move the view, instead of jumping.
    pub smooth_scrolling: bool,
    /// Keep the enclosing function or section at the top while scrolling, as VS Code does.
    pub sticky_scroll: bool,
    /// A small picture of the whole file in place of the scrollbar, as Kate and VS Code have.
    pub minimap: bool,
    /// Draw the code font's ligatures (`->`, `!=`, `=>`), for fonts that have them.
    pub font_ligatures: bool,
    /// Ligatures never drawn, by the characters they join: `["==", "!=", "www"]`.
    pub font_ligatures_off: Vec<String>,
    /// Mark bidi controls and invisible or private use characters, and warn about them.
    pub unicode_warnings: bool,
    pub trim_trailing_whitespace: bool,
    pub insert_final_newline: bool,
    /// Key handling: "default", "vim" (modal, Vim keys) or "helix" (select, then act).
    pub keyboard_mode: String,
    /// The text cursor's shape: "line", "block" or "underline" (`editor.cursorStyle`).
    /// Vim and Helix draw a block in normal mode whatever this says.
    pub cursor_style: String,
    /// The text cursor blinks (`editor.cursorBlinking`). Off, it stays still.
    pub cursor_blink: bool,
    /// Width of the line cursor, or height of the underline, in points: 1 to 6.
    pub cursor_width: f32,
    /// Room added after each character of the code, in points: 0 to 6 (`editor.letterSpacing`).
    pub letter_spacing: f32,
    /// Height of the code's lines, in times the font's own: 1 to 3.
    pub line_spacing: f32,
}

/// Window scale when none is set. At 100% the interface reads small on a 1080p screen.
pub const DEFAULT_ZOOM: f32 = 1.25;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct WorkbenchSettings {
    /// Font size of menus, side bar, tabs and status bar (independent of the editor).
    pub ui_font_size: f32,
    /// Scale of the whole window: text, icons, panels and spacing. 1.0 is 100%.
    pub zoom: f32,
    /// Port of the live preview on this computer; 0 picks a free one.
    pub preview_port: u16,
    /// A theme name from the Color Theme picker, or a path to a VS Code theme `.json`.
    /// Empty: Coiman Dark when the computer is set to dark mode, else Coiman Light.
    pub color_theme: String,
    /// The file icon pack: `material`, `catppuccin`, `vscode-icons`, or one installed from an
    /// extension ("Preferences: File Icon Theme").
    pub icon_theme: String,
    /// The name in the Welcome page's greeting. Empty: the first word of Git's `user.name`,
    /// else the computer account's name; `-` for none.
    pub greeting_name: String,
    /// A picture, or a folder of them, laid faintly over the window. Empty: none.
    pub background_image: String,
    /// Pictures for one part of the window, over the main one.
    pub background_editor: String,
    pub background_sidebar: String,
    pub background_panel: String,
    /// Go through a folder in no order.
    pub background_random: bool,
    /// How strongly it shows, from 0 to 1.
    pub background_opacity: f32,
    /// Over the "window", or only the "editor".
    pub background_area: String,
    /// Seconds between pictures of a folder; 0 keeps the first.
    pub background_interval: u32,
    /// Where this computer is, `38.7, -9.1`, for sunrise and sunset in the schedule.
    pub theme_location: String,
    /// Themes by time of day: `07:00 Coiman Light; sunset Coiman Dark`.
    pub theme_schedule: String,
    /// Panels, tabs and popups change at once instead of moving.
    pub reduced_motion: bool,
    /// Colors for errors, successes, warnings and changes that can be told apart by someone who
    /// confuses "red_green" or "blue_yellow". "standard" keeps the usual ones.
    pub color_vision: String,
    /// Pressing Shift twice opens Search Everywhere.
    pub double_shift: bool,
    /// Search Everywhere's box in the middle of the top bar; off, a magnifier on the right.
    pub search_in_top_bar: bool,
    /// Open Settings as a tab in the editor area instead of a floating window.
    pub settings_in_tab: bool,
    /// Show the Agents window and its tool.
    pub agents_enabled: bool,
    /// Most frames a second while something moves (scrolling output, animations); 0
    /// follows the display. The window draws nothing while nothing changes either way.
    pub max_fps: u32,
    /// The window's layout: "dock" (tools in a dock at the bottom, opening as sheets over the
    /// code), "islands", or "classic" for square panels edge to edge.
    pub ui: String,
    /// How widgets and panels are drawn: "theme" (the color theme's own look), "flat",
    /// "bevel" (square, with raised and sunken edges) or "terminal" (square outlines, the code
    /// font everywhere, glowing text) whatever the theme.
    pub style: String,
    /// Minimize, maximize and close: "style" (drawn as the Style draws, the default),
    /// "windows" (flat, wide), "dots" (three colored dots), "circles" (round buttons),
    /// "boxes" (raised square buttons) or "brackets" (`[_] [#] [X]`).
    pub window_buttons: String,
    /// Which end of the top bar they sit at: "right" or "left" (the default on a Mac).
    pub window_buttons_side: String,
    /// Close turns red under the pointer. Off, it takes the theme's hover color.
    pub close_button_red: bool,
    /// Editor tabs: "layout" (as the layout draws them), "chips" (rounded), "underline" (a line
    /// under the open tab), "square" (boxed, edge to edge) or "slanted" (folder tabs).
    pub tab_style: String,
    /// When there are more tabs than the bar has room for: "scroll" the bar, "shrink" the tabs,
    /// cutting long names, or go on in more "rows".
    pub tabs_fit: String,
    /// Scroll bars: "default" (over the content, shown while scrolling or under the pointer),
    /// "thin" (always shown, thin), "wide" (always shown, wide, beside the content) or
    /// "hidden" (scrolling still works).
    pub scrollbars: String,
    /// Space around rows, buttons and panels: "compact", "normal" or "roomy".
    pub density: String,
    /// The interface's language: "system" (the computer's), "en", "pt-PT", "pt-BR", "es" or
    /// "zh-Hans". Text not translated yet shows in English.
    pub language: String,
    /// The interface's direction: "auto" (from the language: mirrored for Arabic, Hebrew,
    /// Persian, Urdu), "left_to_right" or "right_to_left".
    pub interface_direction: String,
    /// Explorer: show a chain of packages holding only each other as one row, `org.example`.
    pub compact_folders: bool,
    /// Explorer: show `a.test.ts`, `a.js` and `a.css` under `a.ts`.
    pub nest_files: bool,
    /// Explorer: how a folder's entries are ordered (`explorer.sortOrder`): "default"
    /// (folders first), "mixed", "files_first", "type" or "modified".
    pub explorer_sort_order: String,
    /// Larger targets for fingers: "off", "on", or "auto" (on a phone). Off unless asked: an
    /// Android build may size its own workbench.
    pub touch: String,
    /// On a phone or tablet: type with Coiman's own keyboard, made for code, instead of the
    /// system's.
    pub code_keyboard: bool,
    /// Suggestions and corrections of the phone's own keyboard in code, not only in prose.
    pub keyboard_suggestions: bool,
    /// A short vibration for each key of Coiman's own keyboard.
    pub keyboard_vibration: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct FilesSettings {
    /// Restore unsaved changes on the next launch instead of asking on exit.
    pub hot_exit: bool,
    /// Keep the whole text in the config folder while a file is saved, for a save that is stopped
    /// half way.
    pub safe_save: bool,
    /// Save without asking: "off", "after_delay" or "focus_change".
    pub auto_save: String,
    /// How long after the last edit "after_delay" saves.
    pub auto_save_delay_ms: u64,
    /// Line ending for new files: "auto" (CRLF on Windows, LF elsewhere), "lf" or "crlf".
    pub eol: String,
    /// Encoding for new files (VS Code ids: "utf8", "utf8bom", "utf16le", "windows1252", ...).
    pub encoding: String,
    /// `.log` files from this many MiB open in the log view. 0 never does.
    pub log_view_log_mb: u64,
    /// Any file from this many MiB opens in the log view. 0 never does.
    pub log_view_any_mb: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct LspSettings {
    /// Language features from language servers (rust-analyzer for Rust).
    pub enabled: bool,
    /// Path to rust-analyzer; empty finds it on PATH or in ~/.cargo/bin.
    pub rust_analyzer_path: String,
    /// TypeScript's `lib` folder (with `tsserver.js`), or its package folder,
    /// for JavaScript and TypeScript IntelliSense. Empty finds the project's,
    /// npm's global copy, or VS Code's.
    pub typescript_path: String,
    /// Offer to install a missing language server (rust-analyzer, pyright…).
    pub ask_to_install: bool,
    /// How much rust-analyzer may keep in memory: "default", "low" (fewer
    /// cached trees, no warm-up on load) or "minimal" (also no build scripts or
    /// proc macros, so code that depends on them shows false errors).
    pub rust_analyzer_memory: String,
    /// Give rust-analyzer its own build folder inside the target folder, so its
    /// checks don't make cargo wait for the lock. It duplicates build output.
    pub rust_analyzer_separate_target: bool,
    /// Commands for language servers, by language: `python`, `typescript`,
    /// `clangd`, `java`, `csharp`, `go` (and `rust`). A program path,
    /// optionally followed by arguments; empty finds the server itself.
    pub paths: std::collections::BTreeMap<String, String>,
    /// Offer completions as you type, like VS Code's IntelliSense.
    pub completion: bool,
    /// Apply a completion's `additionalTextEdits` (normally an auto-import).
    pub completion_auto_import: bool,
    /// Expand snippet completions and place the cursor at their tab stops.
    pub completion_snippets: bool,
    /// Open completion after the server's trigger characters (`."(::`).
    pub completion_trigger_characters: bool,
    /// Most completion rows to render. Large lists (Tailwind CSS) are capped;
    /// typing narrows them.
    pub completion_max_rows: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct TerminalSettings {
    /// Shell for new terminals, with arguments (e.g. "pwsh -NoLogo"); empty:
    /// PowerShell on Windows, $SHELL elsewhere.
    pub shell: String,
    /// Lines of scrollback kept per terminal.
    pub scrollback: usize,
    /// Font size of the terminal; 0 follows `editor.font_size`.
    pub font_size: f32,
    /// Shells to offer besides those found on the computer: `[[terminal.profiles]]` with
    /// `name` and `command`.
    pub profiles: Vec<crate::terminal::profiles::Profile>,
    /// Start the shells that were open again (in their folders) when Coiman starts.
    pub restore: bool,
    /// Color command lines the shell leaves plain.
    pub highlight_commands: bool,
    /// Ask before pasting lines that would run, or characters that don't show.
    pub ask_before_paste: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct GitSettings {
    /// Source control features (needs `git` on PATH).
    pub enabled: bool,
    /// Show who last changed the cursor line, after its end.
    pub blame_inline: bool,
    /// Ask before committing debug prints, breakpoints and the like.
    pub ask_leftovers: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct CargoSettings {
    /// What rust-analyzer runs on save for errors and warnings: "check" or "clippy".
    pub check_command: String,
    /// Test runner: "auto" (nextest when installed), "cargo" or "nextest".
    pub test_runner: String,
}

/// How tests run.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct TestingSettings {
    /// How many tests (or test files) a runner runs at once: 0 leaves it to the runner
    /// (usually one per CPU), 1 runs them one at a time.
    pub parallel: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct HistorySettings {
    /// Keep a copy of a file every time it is saved or changed outside.
    pub enabled: bool,
    /// Versions kept per file.
    pub max_entries: usize,
    /// Versions older than this are dropped.
    pub max_days: u64,
    /// Larger files are not kept.
    pub max_file_kb: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct DebugSettings {
    /// Path to CodeLLDB (the adapter executable or its extension folder);
    /// empty finds Coiman IDE's own install or VS Code's extension.
    pub codelldb_path: String,
    /// Step into the standard library (`std`, `core`, `alloc`) instead of over it.
    pub step_into_std: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct PluginSettings {
    /// Load installed plugins.
    pub enabled: bool,
    /// Plugin registry: a folder or an http(s)/file URL with a `registry.json`.
    /// Only read when you check it from the Extensions view.
    pub registry: String,
}

impl Default for PluginSettings {
    fn default() -> Self {
        Self { enabled: true, registry: String::new() }
    }
}

impl Default for HistorySettings {
    fn default() -> Self {
        Self { enabled: true, max_entries: 50, max_days: 30, max_file_kb: 5120 }
    }
}

impl Default for CargoSettings {
    fn default() -> Self {
        Self { check_command: "check".to_owned(), test_runner: "auto".to_owned() }
    }
}

impl Default for GitSettings {
    fn default() -> Self {
        Self { enabled: true, blame_inline: true, ask_leftovers: true }
    }
}

impl Default for TerminalSettings {
    fn default() -> Self {
        Self {
            shell: String::new(),
            scrollback: 10_000,
            font_size: 0.0,
            profiles: Vec::new(),
            restore: true,
            highlight_commands: true,
            ask_before_paste: true,
        }
    }
}

impl Default for LspSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            rust_analyzer_path: String::new(),
            typescript_path: String::new(),
            ask_to_install: true,
            rust_analyzer_memory: "default".to_owned(),
            rust_analyzer_separate_target: false,
            paths: std::collections::BTreeMap::new(),
            completion: true,
            completion_auto_import: true,
            completion_snippets: true,
            completion_trigger_characters: true,
            completion_max_rows: 120,
        }
    }
}

impl FilesSettings {
    /// Line ending for new files from `files.eol`.
    pub fn new_file_eol(&self) -> &'static str {
        match self.eol.to_ascii_lowercase().as_str() {
            "lf" => "\n",
            "crlf" => "\r\n",
            _ if cfg!(windows) => "\r\n",
            _ => "\n",
        }
    }
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_family: String::new(),
            font_size: 14.0,
            // A phone is too narrow for most lines.
            word_wrap: cfg!(target_os = "android"),
            indent_guides: true,
            highlight_active_indentation: true,
            bracket_pair_colorization: true,
            matching_tags: true,
            bracket_pair_guides: true,
            format_on_save: false,
            likely_problems: true,
            markup_problems: true,
            problems_in_every_file: false,
            spelling: false,
            spelling_languages: String::new(),
            color_decorators: true,
            font_previews: true,
            doc_comment_templates: true,
            auto_close_tags: true,
            auto_create_quotes: true,
            rename_tags: true,
            path_completion: true,
            tab_size: 4,
            insert_spaces: true,
            detect_indentation: true,
            auto_close_brackets: true,
            semantic_highlighting: true,
            inlay_hints: true,
            emmet: true,
            csv_colors: true,
            rulers: Vec::new(),
            glyph_bar: true,
            include_paths: Vec::new(),
            code_lens: true,
            smooth_scrolling: true,
            sticky_scroll: false,
            minimap: false,
            font_ligatures: true,
            font_ligatures_off: Vec::new(),
            unicode_warnings: true,
            trim_trailing_whitespace: false,
            insert_final_newline: false,
            keyboard_mode: "default".to_owned(),
            cursor_style: "line".to_owned(),
            cursor_blink: false,
            cursor_width: 2.0,
            letter_spacing: 0.0,
            line_spacing: 1.0,
        }
    }
}

impl Default for WorkbenchSettings {
    fn default() -> Self {
        Self {
            ui_font_size: 13.0,
            zoom: DEFAULT_ZOOM,
            preview_port: 0,
            color_theme: String::new(),
            icon_theme: crate::appearance::file_icons::DEFAULT_PACK.to_owned(),
            greeting_name: String::new(),
            background_image: String::new(),
            background_editor: String::new(),
            background_sidebar: String::new(),
            background_panel: String::new(),
            background_random: false,
            theme_location: String::new(),
            background_opacity: 0.1,
            background_area: "window".to_owned(),
            background_interval: 0,
            theme_schedule: String::new(),
            reduced_motion: false,
            color_vision: "standard".to_owned(),
            double_shift: true,
            search_in_top_bar: true,
            settings_in_tab: false,
            agents_enabled: true,
            max_fps: 0,
            ui: "dock".to_owned(),
            style: "theme".to_owned(),
            window_buttons: "style".to_owned(),
            // Where each system puts them.
            window_buttons_side: if cfg!(target_os = "macos") { "left" } else { "right" }.to_owned(),
            close_button_red: true,
            tab_style: "layout".to_owned(),
            tabs_fit: "scroll".to_owned(),
            scrollbars: "default".to_owned(),
            density: "normal".to_owned(),
            language: "system".to_owned(),
            interface_direction: "auto".to_owned(),
            compact_folders: true,
            explorer_sort_order: "default".to_owned(),
            touch: "off".to_owned(),
            code_keyboard: false,
            keyboard_suggestions: false,
            keyboard_vibration: true,
            nest_files: true,
        }
    }
}

impl Default for FilesSettings {
    fn default() -> Self {
        Self {
            log_view_log_mb: 16,
            log_view_any_mb: 128,
            hot_exit: true,
            safe_save: true,
            auto_save: "off".to_owned(),
            auto_save_delay_ms: 1000,
            eol: "auto".to_owned(),
            encoding: "utf8".to_owned(),
        }
    }
}

const PLATFORM_KEYS: [&str; 3] = ["windows", "macos", "linux"];
const MAX_EXTENDS_DEPTH: usize = 8;

fn current_platform() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

static TEST_BASE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// For tests: from here on this process keeps its settings, session and recent files in a
/// temporary folder, never in those of whoever runs the tests.
pub fn keep_config_apart() {
    TEST_BASE.get_or_init(|| std::env::temp_dir().join(format!("coiman-test-config-{}", std::process::id())));
}

fn config_base() -> Option<PathBuf> {
    #[cfg(test)]
    keep_config_apart();
    if let Some(base) = TEST_BASE.get() {
        return Some(base.clone());
    }
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

/// `<config dir>/coiman-ide`, e.g. `%APPDATA%\coiman-ide` on Windows.
pub fn config_dir() -> Option<PathBuf> {
    config_base().map(|b| b.join("coiman-ide"))
}

/// The folder before the rename to Coiman IDE: `<config dir>/rust-code`.
pub fn old_config_dir() -> Option<PathBuf> {
    config_base().map(|b| b.join("rust-code"))
}

/// Brings the settings, plugins, history and downloaded tools from before the rename:
/// the old folder is moved to the new name, once, when there's no new one yet. Returns
/// what happened, for the log.
pub fn adopt_old_config() -> Option<String> {
    let (old, new) = (old_config_dir()?, config_dir()?);
    if new.exists() || !old.is_dir() {
        return None;
    }
    Some(match std::fs::rename(&old, &new) {
        Ok(()) => format!("settings moved from {} to {}", old.display(), new.display()),
        Err(e) => format!("could not move {} to {}: {e}", old.display(), new.display()),
    })
}

/// A project's own folder of settings: `.coiman`, or `.rust-code` from before the rename
/// when that's the one there.
pub fn project_dir(root: &Path) -> PathBuf {
    let new = root.join(".coiman");
    let old = root.join(".rust-code");
    if !new.exists() && old.is_dir() { old } else { new }
}

pub fn user_settings_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("settings.toml"))
}

pub fn user_keybindings_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("keybindings.toml"))
}

pub fn workspace_settings_path(root: &Path) -> PathBuf {
    project_dir(root).join("settings.toml")
}

/// The user's own settings for a project, kept away from it so they are never shared with it.
pub fn own_settings_path(root: &Path) -> Option<PathBuf> {
    let root = crate::project::trust::normalize(root);
    let full = root.to_string_lossy();
    let key = if cfg!(windows) { full.to_lowercase() } else { full.clone().into_owned() };
    // The name is for people; the number tells apart projects of the same name.
    let name: String = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name: String =
        name.chars().map(|c| if c.is_alphanumeric() || "-_".contains(c) { c } else { '-' }).take(40).collect();
    let number = crate::project::history::fnv(key.as_bytes());
    config_dir().map(|d| d.join("projects").join(format!("{name}-{number:016x}")).join("settings.toml"))
}

/// Whose settings to change.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Scope {
    /// The user's, everywhere.
    #[default]
    User,
    /// The open folder's, for everyone who has it.
    Folder,
    /// The user's, in the open folder only.
    OwnForFolder,
}

impl Scope {
    /// The folder's when one is open, else the user's.
    pub fn of_folder(root: Option<&Path>) -> Self {
        if root.is_some() { Self::Folder } else { Self::User }
    }

    /// The file, and what a new one starts with. Without a folder open, it's the user's.
    pub fn file(self, root: Option<&Path>) -> Option<(PathBuf, String)> {
        match (self, root) {
            (Self::Folder, Some(root)) => Some((workspace_settings_path(root), String::new())),
            (Self::OwnForFolder, Some(root)) => {
                let note = format!(
                    "# Your own settings for {}.\n\
                     # They go over the folder's and yours, and stay on this computer.\n",
                    crate::project::trust::normalize(root).display()
                );
                Some((own_settings_path(root)?, note))
            }
            _ => Some((user_settings_path()?, default_file_contents())),
        }
    }
}

/// The project's own keybindings, over the user's: `<folder>/.coiman/keybindings.toml`.
pub fn workspace_keybindings_path(root: &Path) -> PathBuf {
    project_dir(root).join("keybindings.toml")
}

/// Result of loading all layers: the settings plus anything worth telling the user.
pub struct Loaded {
    pub settings: Settings,
    pub problems: Vec<String>,
}

/// Loads and merges defaults, user, workspace and own-for-the-folder settings. Problems (parse
/// errors, unknown keys, bad `extends`) are reported, never fatal: a broken
/// file is skipped and the other layers still apply.
pub fn load(workspace_root: Option<&Path>) -> Loaded {
    let mut problems = Vec::new();
    let mut merged = Table::new();
    // An untrusted folder's settings are ignored: they can name programs to run.
    // The user's own for it are the user's word, and apply all the same.
    let own = workspace_root.and_then(own_settings_path);
    let workspace_root = workspace_root.filter(|r| crate::project::trust::is_trusted(r));
    let files = user_settings_path().into_iter().chain(workspace_root.map(workspace_settings_path)).chain(own);
    for path in files {
        if path.exists() {
            match load_file(&path, 0) {
                Ok(table) => deep_merge(&mut merged, table),
                Err(e) => problems.push(e),
            }
        }
    }
    let (settings, mut more) = from_table(merged);
    problems.append(&mut more);
    Loaded { settings, problems }
}

/// Reads one file, following `extends` and applying its platform table.
fn load_file(path: &Path, depth: usize) -> Result<Table, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut table: Table = text.parse().map_err(|e: toml::de::Error| format!("{}: {}", path.display(), e.message()))?;

    let mut result = Table::new();
    if let Some(parent) = table.remove("extends") {
        let Value::String(rel) = parent else {
            return Err(crate::t!("{path}: `extends` must be a string path", path = path.display()));
        };
        if depth >= MAX_EXTENDS_DEPTH {
            return Err(crate::t!("{path}: `extends` nests too deeply (cycle?)", path = path.display()));
        }
        let parent_path = path.parent().unwrap_or(Path::new(".")).join(rel);
        result = load_file(&parent_path, depth + 1)?;
    }
    let platform = table.remove(current_platform());
    for key in PLATFORM_KEYS {
        table.remove(key);
    }
    deep_merge(&mut result, table);
    if let Some(Value::Table(p)) = platform {
        deep_merge(&mut result, p);
    }
    Ok(result)
}

/// What a settings file says, for who shows it. None if it can't be read as TOML.
pub fn table_of(text: &str) -> Option<Table> {
    text.parse().ok()
}

/// Merges `over` into `base`; nested tables merge, everything else replaces.
fn deep_merge(base: &mut Table, over: Table) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(Value::Table(b)), Value::Table(o)) => deep_merge(b, o),
            (_, v) => {
                base.insert(key, v);
            }
        }
    }
}

/// Turns a merged table into settings, reporting unknown keys and type errors.
fn from_table(table: Table) -> (Settings, Vec<String>) {
    let mut problems = Vec::new();
    let defaults = Value::try_from(Settings::default()).expect("defaults serialize");
    unknown_keys(&Value::Table(table.clone()), &defaults, "", &mut problems);
    match Value::Table(table).try_into::<Settings>() {
        Ok(s) => (s, problems),
        Err(e) => {
            problems.push(format!("settings: {}", e.message()));
            (Settings::default(), problems)
        }
    }
}

/// Settings that running VS Code extensions had: kept by the `vscode-extensions` branch, so a
/// settings file that still has them isn't told they are unknown.
const RETIRED: [&str; 6] = [
    "plugins.vscode_extensions",
    "plugins.vscode_extensions_ok",
    "plugins.marketplace",
    "plugins.marketplace_ok",
    "lsp.extension_servers",
    "lsp.extension_host",
];

fn unknown_keys(value: &Value, known: &Value, prefix: &str, out: &mut Vec<String>) {
    let (Value::Table(t), Value::Table(k)) = (value, known) else { return };
    for (key, v) in t {
        let path = if prefix.is_empty() { key.clone() } else { format!("{prefix}.{key}") };
        match k.get(key) {
            // Named by the user: one entry per language server, per variable.
            Some(_) if matches!(path.as_str(), "lsp.paths" | "env" | "symbols") => {}
            Some(kv) => unknown_keys(v, kv, &path, out),
            None if RETIRED.contains(&path.as_str()) => {}
            None => out.push(format!("Unknown setting `{path}`")),
        }
    }
}

/// Sets `[table] key = value` in TOML text without disturbing comments: replaces
/// (and uncomments) an existing `key = ...` line in that table, or inserts one.
/// `value` must already be a TOML literal (e.g. `"Monokai"`).
pub fn set_value_in_text(text: &str, table: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let header = format!("[{table}]");
    let line = format!("{key} = {value}");
    let mut in_table = false;
    let mut header_at = None;
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim();
        if t.starts_with('[') {
            in_table = t == header;
            if in_table {
                header_at = Some(i);
            }
            continue;
        }
        let uncommented = t.trim_start_matches('#').trim_start();
        if in_table && uncommented.split('=').next().is_some_and(|k| k.trim() == key) && uncommented.contains('=') {
            lines[i] = line;
            return lines.join("\n") + "\n";
        }
    }
    match header_at {
        Some(i) => lines.insert(i + 1, line),
        None => {
            lines.push(String::new());
            lines.push(header);
            lines.push(line);
        }
    }
    lines.join("\n") + "\n"
}

/// Sets a value (a TOML literal), or removes it to fall back on the next layer, in the
/// settings of `scope`. Gives the file that it changed.
pub fn change(
    scope: Scope,
    root: Option<&Path>,
    table: &str,
    key: &str,
    value: Option<&str>,
) -> Result<PathBuf, String> {
    let (path, empty) = scope.file(root).ok_or(crate::t!("No config directory available"))?;
    let text = std::fs::read_to_string(&path).unwrap_or(empty);
    let updated = match value {
        Some(value) => set_value_in_text(&text, table, key, value),
        None => remove_value_in_text(&text, table, key),
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    crate::editor::safe_save::write(&path, updated).map_err(|e| crate::t!("Could not save settings: {e}", e = e))?;
    Ok(path)
}

/// Takes `[table] key = ...` out of a settings file, keeping everything else.
pub fn remove_value_in_text(text: &str, table: &str, key: &str) -> String {
    let header = format!("[{table}]");
    let mut in_table = false;
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_table = t == header;
        }
        if in_table && !t.starts_with('#') && t.split('=').next().is_some_and(|k| k.trim() == key) && t.contains('=') {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Settles, once at start, whether the color theme follows the computer's light or dark
/// mode. A new install (no user settings file before this start) follows it, written as an
/// empty `color_theme`. Settings from before that, with no theme of their own, keep Coiman
/// Dark, the theme they had, so an update changes nothing. A theme the user chose is left
/// alone. Returns what changed, for the log.
pub fn settle_color_theme(new_install: bool) -> Option<String> {
    let path = user_settings_path()?;
    settle_color_theme_in(&path, new_install)
}

fn settle_color_theme_in(path: &Path, new_install: bool) -> Option<String> {
    if path.exists() {
        let table = load_file(path, 0).ok()?;
        if table.get("workbench").and_then(|w| w.get("color_theme")).is_some() {
            return None;
        }
    }
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let (value, what) = if new_install {
        (
            r#""" # empty: light or dark, as the computer is set"#.to_owned(),
            "the color theme follows the system".to_owned(),
        )
    } else {
        let kept = crate::appearance::theme::DEFAULT_THEME;
        (Value::String(kept.to_owned()).to_string(), format!("settings from before: kept the color theme {kept}"))
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match std::fs::write(path, set_value_in_text(&text, "workbench", "color_theme", &value)) {
        Ok(()) => Some(what),
        Err(e) => Some(format!("couldn't write {}: {e}", path.display())),
    }
}

/// Contents for a new user settings file: every setting, commented, with its default.
pub fn default_file_contents() -> String {
    let defaults = toml::to_string_pretty(&Settings::default()).unwrap_or_default();
    let commented: String = defaults
        .lines()
        .map(|l| if l.is_empty() || l.starts_with('[') { format!("{l}\n") } else { format!("# {l}\n") })
        .collect();
    format!(
        "# Coiman IDE user settings. Uncomment a line to change it; save to apply.\n\
         # Workspace settings in <folder>/.coiman/settings.toml override these, and your own\n\
         # for a folder override both.\n\
         # `extends = \"base.toml\"` inherits from another file; [windows]/[macos]/[linux]\n\
         # tables apply only on that platform, e.g. [windows.editor] font_size = 15\n\
         #\n\
         # workbench.color_theme: a name from \"Preferences: Color Theme\" or a path to a\n\
         # VS Code theme .json file. Empty: light or dark, as the computer is set.\n\n{commented}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_variables_set_and_taken_away_in_text() {
        let text = set_value_in_text(
            "[editor]
font_size = 14
",
            "env",
            "RUST_LOG",
            "\"debug\"",
        );
        let text = set_value_in_text(&text, "env", "MODE", "\"test\"");
        let table: Table = toml::from_str(&text).unwrap();
        assert_eq!(table["env"]["RUST_LOG"].as_str(), Some("debug"));
        let text = remove_value_in_text(&text, "env", "RUST_LOG");
        let table: Table = toml::from_str(&text).unwrap();
        assert!(table["env"].get("RUST_LOG").is_none());
        assert_eq!(table["env"]["MODE"].as_str(), Some("test"));
        assert_eq!(table["editor"]["font_size"].as_integer(), Some(14));
    }

    #[test]
    fn color_theme_settled_once_for_new_and_old_settings() {
        let dir = std::env::temp_dir().join(format!("rc-theme-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let theme_of = |path: &Path| {
            let text = std::fs::read_to_string(path).unwrap();
            toml::from_str::<Settings>(&text).unwrap().workbench.color_theme
        };
        // A new install follows the system, and stays that way on the next start.
        let new = dir.join("new/settings.toml");
        assert!(settle_color_theme_in(&new, true).is_some());
        assert_eq!(theme_of(&new), "");
        assert_eq!(settle_color_theme_in(&new, false), None);
        assert_eq!(theme_of(&new), "");
        // Settings from before, with no theme: the old default, Coiman Dark, kept.
        let old = dir.join("old/settings.toml");
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(
            &old,
            "[packs]
installed = []

[workbench]
zoom = 1.5
",
        )
        .unwrap();
        assert!(settle_color_theme_in(&old, false).is_some());
        assert_eq!(theme_of(&old), "Coiman Dark");
        let after: Settings = toml::from_str(&std::fs::read_to_string(&old).unwrap()).unwrap();
        assert_eq!((after.workbench.zoom, after.packs.installed.len()), (1.5, 0));
        // A theme chosen by hand is never touched, nor one a platform table chooses.
        let chosen = dir.join("chosen/settings.toml");
        std::fs::create_dir_all(chosen.parent().unwrap()).unwrap();
        std::fs::write(
            &chosen,
            "[windows.workbench]
color_theme = \"Nord\"
[linux.workbench]
color_theme = \"Nord\"
[macos.workbench]
color_theme = \"Nord\"
",
        )
        .unwrap();
        let before = std::fs::read_to_string(&chosen).unwrap();
        assert_eq!(settle_color_theme_in(&chosen, false), None);
        assert_eq!(std::fs::read_to_string(&chosen).unwrap(), before);
        // A file that doesn't parse is left for the user to fix.
        let broken = dir.join("broken/settings.toml");
        std::fs::create_dir_all(broken.parent().unwrap()).unwrap();
        std::fs::write(
            &broken,
            "[workbench
",
        )
        .unwrap();
        assert_eq!(settle_color_theme_in(&broken, false), None);
        assert_eq!(
            std::fs::read_to_string(&broken).unwrap(),
            "[workbench
"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn workspace_folders() {
        let root = std::env::temp_dir().join(format!("rc-ws-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("app")).unwrap();
        std::fs::create_dir_all(root.join("lib")).unwrap();
        let (app, lib) = (root.join("app"), root.join("lib"));
        let ws = WorkspaceSettings { folders: vec!["../lib".into(), "../lib".into(), "../gone".into(), ".".into()] };
        assert_eq!(ws.resolved(&app), std::slice::from_ref(&lib), "once, existing, not the project");
        assert_eq!(workspace_folder_entry(&app, &lib), "../lib");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn code_workspace_files() {
        let text = r#"{
            // two folders
            "folders": [ { "path": "app" }, { "path": "../shared", "name": "Shared" }, ],
            "settings": {}
        }"#;
        let file = Path::new("/w/proj/my.code-workspace");
        let got = code_workspace_folders(file, text).unwrap();
        assert_eq!(got, [PathBuf::from("/w/proj/app"), PathBuf::from("/w/shared")]);
        assert!(code_workspace_folders(file, "{}").is_err());
    }

    #[test]
    fn env_expands_and_layers() {
        let got = expand_env("${A};x;${MISSING}${B", |n| (n == "A").then(|| "1".to_owned()));
        assert_eq!(got, "1;x;${B");
        let root = std::env::temp_dir().join(format!("rc-env-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".coiman")).unwrap();
        // `[symbols]` names its own keys too.
        std::fs::write(
            root.join(".coiman/settings.toml"),
            "[env]\nRUST_LOG = \"debug\"\nAPP_MODE = \"test\"\n\n[symbols]\nto = \"→\"\n",
        )
        .unwrap();
        let loaded = load(Some(&root));
        assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
        assert_eq!(loaded.settings.env.get("RUST_LOG").map(String::as_str), Some("debug"));
        assert_eq!(loaded.settings.env.get("APP_MODE").map(String::as_str), Some("test"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn your_own_for_a_folder_go_over_the_folders_and_stay_out_of_it() {
        let base = std::env::temp_dir().join(format!("rc-own-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, other) = (base.join("a/my app"), base.join("b/my app"));
        for dir in [&root, &other] {
            std::fs::create_dir_all(dir.join(".coiman")).unwrap();
            std::fs::write(dir.join(".coiman/settings.toml"), "[editor]\ntab_size = 2\nword_wrap = true\n").unwrap();
        }
        let (file, note) = Scope::OwnForFolder.file(Some(&root)).unwrap();
        assert!(!file.starts_with(&root) && file.starts_with(config_dir().unwrap()), "{}", file.display());
        assert!(file.parent().unwrap().file_name().unwrap().to_string_lossy().starts_with("my-app-"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, set_value_in_text(&note, "editor", "tab_size", "8")).unwrap();
        let loaded = load(Some(&root));
        assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
        assert_eq!((loaded.settings.editor.tab_size, loaded.settings.editor.word_wrap), (8, true));
        // Another folder of the same name has its own.
        assert_eq!(load(Some(&other)).settings.editor.tab_size, 2);
        assert_ne!(own_settings_path(&root), own_settings_path(&other));
        // However the folder is written.
        assert_eq!(own_settings_path(&root), own_settings_path(&root.join(".coiman/..")));
        assert_eq!(Scope::OwnForFolder.file(None), Scope::User.file(None));
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn project_settings_folder_old_and_new() {
        let root = std::env::temp_dir().join(format!("rc-project-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        // Nothing yet: the new name.
        assert_eq!(project_dir(&root), root.join(".coiman"));
        // A project from before the rename keeps its folder.
        std::fs::create_dir_all(root.join(".rust-code")).unwrap();
        assert_eq!(project_dir(&root), root.join(".rust-code"));
        assert_eq!(workspace_settings_path(&root), root.join(".rust-code").join("settings.toml"));
        // With both, the new one.
        std::fs::create_dir_all(root.join(".coiman")).unwrap();
        assert_eq!(project_dir(&root), root.join(".coiman"));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn table(s: &str) -> Table {
        s.parse().unwrap()
    }

    #[test]
    fn later_layers_override_and_tables_merge() {
        let mut base = table("[editor]\nfont_size = 12\nword_wrap = true");
        deep_merge(&mut base, table("[editor]\nfont_size = 16"));
        let (s, problems) = from_table(base);
        assert!(problems.is_empty());
        assert_eq!(s.editor.font_size, 16.0);
        assert!(s.editor.word_wrap, "untouched keys survive the merge");
        assert_eq!(s.workbench.ui_font_size, 13.0, "missing keys use defaults");
    }

    #[test]
    fn extends_and_platform_tables() {
        let dir = std::env::temp_dir().join(format!("coiman-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("base.toml"), "[editor]\nfont_size = 11\nword_wrap = true").unwrap();
        let platform = current_platform();
        std::fs::write(
            dir.join("settings.toml"),
            format!("extends = \"base.toml\"\n[editor]\nfont_size = 12\n[{platform}.editor]\nfont_size = 20\n[other_os.editor]\nfont_size = 99"),
        )
        .unwrap();
        let t = load_file(&dir.join("settings.toml"), 0).unwrap();
        let (s, problems) = from_table(t);
        assert_eq!(s.editor.font_size, 20.0, "platform table wins");
        assert!(s.editor.word_wrap, "inherited from base.toml");
        assert_eq!(problems, vec!["Unknown setting `other_os`".to_owned()]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn removes_only_the_named_setting() {
        let text = "# note\n[editor]\nfont_size = 15.0\n# tab_size = 4\ntab_size = 2\n[files]\ntab_size = 9\n";
        assert_eq!(
            remove_value_in_text(text, "editor", "tab_size"),
            "# note\n[editor]\nfont_size = 15.0\n# tab_size = 4\n[files]\ntab_size = 9\n"
        );
        assert_eq!(remove_value_in_text(text, "git", "enabled"), text);
    }

    #[test]
    fn retired_vscode_settings_are_not_unknown() {
        let (s, problems) = from_table(table(
            "[plugins]
vscode_extensions = true
marketplace = true
[lsp]
extension_host = true
extension_servers = true",
        ));
        assert!(problems.is_empty(), "{problems:?}");
        assert!(s.plugins.enabled);
        let (_, problems) = from_table(table(
            "[plugins]
vscode_extension = true",
        ));
        assert_eq!(problems, vec!["Unknown setting `plugins.vscode_extension`".to_owned()]);
    }

    #[test]
    fn completion_settings_have_vscode_defaults() {
        let s = LspSettings::default();
        assert!(s.completion && s.completion_snippets && s.completion_auto_import);
        assert!(s.completion_trigger_characters);
        assert_eq!(s.completion_max_rows, 120);
        assert!(s.typescript_path.is_empty());
        let (_, problems) =
            from_table(table("[lsp]\ncompletion = false\ncompletion_max_rows = 80\ncompletion_snippets = false"));
        assert!(problems.is_empty(), "{problems:?}");
        let (s, problems) = from_table(table("[lsp]\ntypescript_path = \"/opt/typescript/lib\""));
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(s.lsp.typescript_path, "/opt/typescript/lib");
    }

    #[test]
    fn unknown_keys_and_type_errors_are_reported() {
        let (s, problems) = from_table(table("[editor]\nfont_sise = 3"));
        assert_eq!(problems, vec!["Unknown setting `editor.font_sise`".to_owned()]);
        let (with_paths, problems) = from_table(table("[lsp.paths]\ngo = \"my-gopls\""));
        assert!(problems.is_empty(), "server names aren't settings: {problems:?}");
        assert_eq!(with_paths.lsp.paths["go"], "my-gopls");
        assert_eq!(s, Settings::default());
        let (_, problems) = from_table(table("[editor]\nfont_size = \"big\""));
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn extends_cycle_is_an_error_not_a_hang() {
        let dir = std::env::temp_dir().join(format!("coiman-cycle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.toml"), "extends = \"a.toml\"").unwrap();
        assert!(load_file(&dir.join("a.toml"), 0).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn set_value_keeps_comments_and_uncomments() {
        let text = default_file_contents();
        let out = set_value_in_text(&text, "workbench", "color_theme", "\"Monokai\"");
        assert!(out.contains("# Coiman IDE user settings"), "comments survive");
        let (s, problems) = from_table(table(&out));
        assert!(problems.is_empty());
        assert_eq!(s.workbench.color_theme, "Monokai");
        // A file without the table gets one appended.
        let out = set_value_in_text("[editor]\nfont_size = 12\n", "workbench", "color_theme", "\"X\"");
        let (s, _) = from_table(table(&out));
        assert_eq!((s.editor.font_size, s.workbench.color_theme.as_str()), (12.0, "X"));
        // A key with the same name in another table is left alone.
        let out = set_value_in_text("[other]\ncolor_theme = 1\n[workbench]\n", "workbench", "color_theme", "\"Y\"");
        assert!(out.contains("color_theme = 1") && out.contains("color_theme = \"Y\""));
    }

    #[test]
    fn default_file_parses_to_defaults() {
        let (s, problems) = from_table(table(&default_file_contents()));
        assert!(problems.is_empty());
        assert_eq!(s, Settings::default());
    }
}
