//! What the frame around the texts needs of Coiman: settings, themes, words in other languages, the names of commands, files of the
//! project, and fonts. All of it is data for the program in CM, which decides what to do with it.

use std::cell::RefCell;
use std::ffi::{CString, c_char};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use coiman_core::appearance::theme::{self, ThemeEntry};
use coiman_core::appearance::{file_icons, fonts, system_look};
use coiman_core::editor::buffer::{Buffer, set_tab_width};
use coiman_core::editor::commands::{COMMANDS, Command, command_from_id, command_id};
use coiman_core::editor::edit_ops::{self, CaseTransform};
use coiman_core::i18n;
use coiman_core::project::finder::{FileFinder, rank};
use coiman_core::project::trust;
use coiman_core::settings::{self, EditorSettings, Scope, Settings};
use serde_json::{Value, json};

use crate::rows::Rows;
use crate::{Engine, c_text, given, number, with};

pub struct Frame {
    settings: Settings,
    /// Those of VS Code and its extensions too, once somebody needs them.
    themes: Vec<ThemeEntry>,
    finder: FileFinder,
    fonts: Option<Receiver<Value>>,
}

impl Frame {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self { settings: Settings::default(), themes: Vec::new(), finder: FileFinder::new(wake), fonts: None }
    }

    pub fn settings(&self) -> &EditorSettings {
        &self.settings.editor
    }

    pub fn all_settings(&self) -> &Settings {
        &self.settings
    }

    /// There are other files now.
    pub fn files_changed(&mut self) {
        self.finder.mark_stale();
    }

    /// Shows a theme by its name, or the one for a dark or a light system if the name is empty.
    fn use_theme(&mut self, name: &str) -> Option<String> {
        // That can start a program to ask, so only if it matters.
        let dark = if theme::follows_system(name) { system_look::os_prefers_dark() } else { None };
        let name = theme::effective_name(name, dark);
        // The built-in ones need no look at all extensions of VS Code.
        if self.themes.is_empty() && !theme::built_in_names().iter().any(|n| name.eq_ignore_ascii_case(n)) {
            self.themes = theme::discover();
        }
        if theme::current().name == name {
            return None;
        }
        let (chosen, why) = theme::resolve(name, &self.themes);
        file_icons::set_color_theme(&chosen.name);
        theme::set_current(chosen);
        why
    }
}

/// Keeps a text for C until the next call of the same thread.
pub fn lend(text: String) -> *const c_char {
    thread_local!(static LENT: RefCell<CString> = RefCell::default());
    LENT.with_borrow_mut(|lent| {
        *lent = c_text(text);
        lent.as_ptr()
    })
}

fn look() -> Value {
    let (t, c) = (theme::current(), number);
    let p = &t.palette;
    json!({
        "name": t.name, "dark": p.dark, "back": c(p.editor_bg), "text": c(p.editor_fg), "side": c(p.sidebar_bg), "line": c(p.border),
        "weak": c(p.text_dim), "number": c(p.line_number), "current": c(p.current_line), "selected": c(p.selection),
        "found": c(p.bracket_match), "accent": c(p.accent), "front": c(p.text), "widget": c(p.widget_bg), "over": c(p.hover_bg),
        "status": c(p.status_bg), "on_status": c(p.status_fg), "tab": c(p.tab_active_bg), "tabs": c(p.tab_inactive_bg),
        "on_tab": c(p.tab_active_fg), "on_tabs": c(p.tab_inactive_fg), "error": c(p.removed), "modified": c(p.modified),
        "added": c(p.added),
    })
}

/// # Safety
/// As in `given`. None if it is empty.
pub unsafe fn folder_of(text: *const c_char) -> Option<PathBuf> {
    let text = unsafe { given(text) };
    if text.is_empty() { None } else { std::path::absolute(&*text).ok() }
}

fn read_table(path: Option<PathBuf>) -> Value {
    let text = path.and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    coiman_core::settings::table_of(&text).and_then(|t| serde_json::to_value(t).ok()).unwrap_or_else(|| json!({}))
}

fn shown(path: Option<PathBuf>) -> String {
    path.map(|p| p.display().to_string()).unwrap_or_default()
}

const fn scope_of(number: i32) -> Scope {
    match number {
        1 => Scope::Folder,
        2 => Scope::OwnForFolder,
        _ => Scope::User,
    }
}

/// For tests: settings are in a temporary folder from now on, and not in that of whoever runs them.
#[unsafe(no_mangle)]
pub extern "C" fn engine_keep_apart() {
    settings::keep_config_apart();
}

/// Reads the settings for a folder, or for none if it is empty, and uses their theme and language. Gives
/// JSON: the values, what each file says itself, where the files are, and what is wrong.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_settings(engine: *mut Engine, folder: *const c_char) -> *const c_char {
    unsafe {
        with(engine, c"{}".as_ptr(), |e| {
            let root = folder_of(folder);
            let root = root.as_deref();
            // A folder's own settings can name programs, so they count only where somebody trusts it.
            trust::enforce();
            let mut loaded = settings::load(root);
            let s = loaded.settings;
            i18n::set_language(&s.workbench.language);
            i18n::set_direction(&s.workbench.interface_direction);
            loaded.problems.extend(e.frame.use_theme(&s.workbench.color_theme));
            if s.workbench.icon_theme != e.frame.settings.workbench.icon_theme {
                loaded.problems.extend(file_icons::set_pack(s.workbench.icon_theme.trim()).err());
            }
            let tabs = s.editor.tab_size != e.frame.settings.editor.tab_size;
            set_tab_width(s.editor.tab_size);
            for o in e.open.iter_mut().flatten() {
                o.doc.apply_rules(&s.editor);
                if tabs {
                    // Where wrapped lines break is another place now.
                    o.rows = Rows::new(&o.doc.buffer);
                    o.asked = false;
                }
            }
            e.forget_colors();
            for id in 0..e.open.len() {
                e.ask_folds(id);
            }
            let all = json!({
                "values": serde_json::to_value(&s).unwrap_or_default(),
                "user": read_table(settings::user_settings_path()),
                "folder": read_table(root.map(settings::workspace_settings_path)),
                "own": read_table(root.and_then(settings::own_settings_path)),
                "user_file": shown(settings::user_settings_path()),
                "folder_file": shown(root.map(settings::workspace_settings_path)),
                "own_file": shown(root.and_then(settings::own_settings_path)),
                "user_keys": shown(settings::user_keybindings_path()),
                "folder_keys": shown(root.map(settings::workspace_keybindings_path)),
                "trusted": root.is_none_or(trust::is_trusted),
                "problems": loaded.problems,
                "language": i18n::language(),
                "from_right": i18n::right_to_left(),
                "look": look(),
            });
            e.frame.settings = s;
            lend(all.to_string())
        })
    }
}

/// Writes a setting into a file: that of the person (0), that of the folder (1), or that of the person for the folder (2). `value` is as
/// TOML has it. If it is empty, the setting is taken out.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_set(
    engine: *mut Engine,
    folder: *const c_char,
    scope: i32,
    table: *const c_char,
    key: *const c_char,
    value: *const c_char,
) -> bool {
    unsafe {
        with(engine, false, |e| {
            let value = given(value);
            let value = Some(&*value).filter(|v| !v.is_empty());
            let done =
                settings::change(scope_of(scope), folder_of(folder).as_deref(), &given(table), &given(key), value);
            if let Err(why) = &done {
                e.error = c_text(why.clone());
            }
            done.is_ok()
        })
    }
}

/// What a new file of settings (0) says, or why there is no such file.
#[unsafe(no_mangle)]
pub extern "C" fn engine_new_settings() -> *const c_char {
    lend(settings::default_file_contents())
}

/// Lets the language servers and the folder's own settings in, and remembers that somebody trusts it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_trust_folder(engine: *mut Engine, folder: *const c_char) -> bool {
    unsafe {
        with(engine, false, |e| {
            let done = folder_of(folder).map_or(Ok(()), |f| trust::trust(&f));
            if let Err(why) = &done {
                e.error = c_text(why.clone());
            }
            done.is_ok()
        })
    }
}

/// Shows a theme without keeping it, or the one of the settings if `name` is empty. Gives its colors as JSON.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_look(engine: *mut Engine, name: *const c_char) -> *const c_char {
    unsafe {
        with(engine, c"{}".as_ptr(), |e| {
            let name = given(name);
            let name = if name.is_empty() { e.frame.settings.workbench.color_theme.clone() } else { name.into_owned() };
            if let Some(why) = e.frame.use_theme(&name) {
                e.error = c_text(why);
            }
            e.forget_colors();
            lend(look().to_string())
        })
    }
}

/// The names of all themes, one in each line.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_themes(engine: *mut Engine) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            if e.frame.themes.is_empty() {
                e.frame.themes = theme::discover();
            }
            let mut names: Vec<String> = e.frame.themes.iter().map(|t| t.label.clone()).collect();
            for (i, name) in theme::built_in_names().into_iter().enumerate() {
                if !names.iter().any(|n| n == name) {
                    names.insert(i, name.to_owned());
                }
            }
            lend(names.join("\n"))
        })
    }
}

/// A text of the interface in its language, or as it is if nobody translated it.
///
/// # Safety
/// `text` is null or ends with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_word(text: *const c_char) -> *const c_char {
    lend(i18n::tr(&unsafe { given(text) }).to_owned())
}

/// The languages that there are: the code and the name of each, with a tab between them.
#[unsafe(no_mangle)]
pub extern "C" fn engine_languages() -> *const c_char {
    lend(i18n::LANGUAGES.iter().map(|l| format!("{}\t{}", l.code, l.name)).collect::<Vec<_>>().join("\n"))
}

/// All commands of Coiman: the id that files of keys have for each and its title, with a tab between them.
#[unsafe(no_mangle)]
pub extern "C" fn engine_commands() -> *const c_char {
    lend(COMMANDS.iter().map(|(c, title)| format!("{}\t{title}", command_id(*c))).collect::<Vec<_>>().join("\n"))
}

/// The id that a command has today, for one that a file can also have by an old name. Empty if there is none.
///
/// # Safety
/// As in `engine_word`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_command(id: *const c_char) -> *const c_char {
    lend(command_from_id(&unsafe { given(id) }).map(command_id).unwrap_or_default().to_owned())
}

fn places(indices: impl IntoIterator<Item = usize>, of: &str) -> String {
    // Bytes, as CM has them.
    let bytes: Vec<usize> = of.char_indices().map(|(at, _)| at).collect();
    indices.into_iter().filter_map(|i| bytes.get(i)).map(|b| format!(" {b}")).collect()
}

/// Which of the lines of `names` fit to what somebody typed, the best first: the number of each, and the places of the letters that fit.
///
/// # Safety
/// As in `engine_word`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_rank(names: *const c_char, query: *const c_char) -> *const c_char {
    let (names, query) = unsafe { (given(names), given(query)) };
    let names: Vec<&str> = names.split('\n').collect();
    let found = rank(names.iter().copied(), &query);
    lend(found.into_iter().map(|(i, at)| format!("{i}{}", places(at, names[i]))).collect::<Vec<_>>().join("\n"))
}

/// Which files of a folder fit to what somebody typed, as in `engine_rank`, with the path in front: `src/main.rs\t4 5`. The first line is
/// `1` while there can be more, for which the window is woken. Files that Git leaves out are not there.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_files(
    engine: *mut Engine,
    folder: *const c_char,
    query: *const c_char,
    most: i64,
    again: bool,
) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let finder = &mut e.frame.finder;
            if again {
                finder.mark_stale();
            }
            finder.set_root(folder_of(folder));
            finder.refresh_if_stale();
            finder.set_query(&given(query));
            let found = finder.results(u32::try_from(most).unwrap_or(0));
            let mut out = if finder.is_scanning() { "1" } else { "0" }.to_owned();
            for f in found {
                out += &format!("\n{}\t{}", f.rel, places(f.indices.into_iter().map(|i| i as usize), &f.rel).trim());
            }
            lend(out)
        })
    }
}

/// Looks for the fonts of the system in a thread, and for the file of one if `family` is not empty. See `engine_fonts_found`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_fonts(engine: *mut Engine, family: *const c_char) {
    unsafe {
        with(engine, (), |e| {
            let (family, wake) = (given(family).trim().to_owned(), e.wake);
            let (tell, found) = channel();
            e.frame.fonts = Some(found);
            std::thread::spawn(move || {
                let all = fonts::installed();
                let face = if Path::new(&family).is_file() {
                    Some((family, 0))
                } else {
                    fonts::pick_face(&all, &family).map(|f| (f.path.display().to_string(), f.index))
                };
                let _ = tell.send(json!({ "file": face, "families": fonts::monospace_families(&all) }));
                if let Some(wake) = wake {
                    wake();
                }
            });
        });
    }
}

/// What `engine_fonts` found, once, as JSON: the file with the font and its place in it, and the families for code. Empty until then.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_fonts_found(engine: *mut Engine) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let found = e.frame.fonts.as_ref().and_then(|f| f.try_recv().ok());
            if found.is_some() {
                e.frame.fonts = None;
            }
            lend(found.map(|f| f.to_string()).unwrap_or_default())
        })
    }
}

/// Changes lines or what is selected, as the command with this id does in Coiman. Says whether there is such a one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_edit(engine: *mut Engine, id: i64, command: *const c_char) -> bool {
    unsafe {
        with(engine, false, |e| {
            let Some(command) = command_from_id(&given(command)) else { return false };
            let Some(o) = e.get(id) else { return false };
            let done = if command == Command::JumpToBracket {
                let head = o.doc.buffer.primary().head;
                if let Some((open, close)) = o.doc.matching_bracket(head, 1_000_000) {
                    let to = if head == open || head == open + 1 { close } else { open };
                    o.doc.select(to, to);
                }
                true
            } else {
                edit(&mut o.doc.buffer, &o.doc.path.as_deref().map(extension).unwrap_or_default(), command)
            };
            e.sync(id);
            done
        })
    }
}

fn extension(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn edit(b: &mut Buffer, extension: &str, command: Command) -> bool {
    use edit_ops as ops;
    let unit = b.indent.unit();
    // These take the whole text if nothing is selected.
    let whole = b.primary().is_empty();
    match command {
        Command::ToggleLineComment => {
            if let Some(token) = ops::comment_token(extension) {
                b.apply_line_op(false, |t, s| Some(ops::toggle_line_comment(t, s, token)));
            }
            true
        }
        Command::SelectAllOccurrences => {
            b.select_all_occurrences();
            true
        }
        Command::MoveLinesUp => b.apply_line_op(false, |t, s| ops::move_lines(t, s, false)) || true,
        Command::MoveLinesDown => b.apply_line_op(false, |t, s| ops::move_lines(t, s, true)) || true,
        Command::CopyLinesUp => b.apply_line_op(false, |t, s| Some(ops::copy_lines(t, s, false))),
        Command::CopyLinesDown => b.apply_line_op(false, |t, s| Some(ops::copy_lines(t, s, true))),
        Command::DeleteLines => b.apply_line_op(false, |t, s| Some(ops::delete_lines(t, s))),
        Command::IndentLines => b.apply_line_op(false, |t, s| Some(ops::indent_lines(t, s, false, &unit))),
        Command::OutdentLines => b.apply_line_op(false, |t, s| Some(ops::indent_lines(t, s, true, &unit))),
        Command::JoinLines => b.apply_line_op(false, ops::join_lines) || true,
        Command::DuplicateSelection => b.apply_line_op(false, |t, s| Some(ops::duplicate_selection(t, s))),
        Command::SortLinesAscending => b.apply_line_op(whole, |t, s| Some(ops::sort_lines(t, s, false))),
        Command::SortLinesDescending => b.apply_line_op(whole, |t, s| Some(ops::sort_lines(t, s, true))),
        Command::RemoveDuplicateLines => b.apply_line_op(whole, |t, s| Some(ops::remove_duplicate_lines(t, s))),
        Command::ReverseLines => b.apply_line_op(whole, |t, s| Some(ops::reverse_lines(t, s))),
        Command::TransformToUppercase => {
            b.apply_line_op(false, |t, s| Some(ops::transform_case(t, s, CaseTransform::Upper)))
        }
        Command::TransformToLowercase => {
            b.apply_line_op(false, |t, s| Some(ops::transform_case(t, s, CaseTransform::Lower)))
        }
        Command::TransformToTitlecase => {
            b.apply_line_op(false, |t, s| Some(ops::transform_case(t, s, CaseTransform::Title)))
        }
        _ => false,
    }
}

/// All problems of a text, with the character 1 between them: the line, the byte in it, the number of the kind and what is said, with
/// tabs between them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn engine_all_problems(engine: *mut Engine, id: i64) -> *const c_char {
    unsafe {
        with(engine, c"".as_ptr(), |e| {
            let text = e.get(id).map(|o| {
                let b = &o.doc.buffer;
                let all = o.help.problems.iter().map(|p| {
                    let pos = p.start.min(b.len_chars());
                    let line = b.char_to_line(pos);
                    format!("{line}\t{}\t{}\t{}", crate::byte_in_line(b, line, pos), p.severity, p.message.trim())
                });
                all.collect::<Vec<_>>().join("\u{1}")
            });
            lend(text.unwrap_or_default())
        })
    }
}
