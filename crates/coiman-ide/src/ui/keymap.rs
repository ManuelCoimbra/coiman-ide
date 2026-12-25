//! Keyboard shortcuts as data: built-in VS Code defaults plus the user's
//! `keybindings.toml`, using VS Code command IDs.
//!
//! ```toml
//! [[bindings]]
//! key = "ctrl+shift+d"
//! command = "editor.action.duplicateSelection"
//! when = "editorTextFocus"        # optional: only while the editor has focus
//!
//! [[bindings]]                     # "-" removes a default binding
//! key = "ctrl+d"                   # (omit `key` to remove all of its bindings)
//! command = "-editor.action.addSelectionToNextFindMatch"
//!
//! [[bindings]]                     # a saved macro, by its name
//! key = "ctrl+alt+1"
//! command = "macros.runSaved"
//! name = "Quote line"
//!
//! [[bindings]]                     # the mouse: click, middleclick, rightclick, mouseback,
//! key = "ctrl+middleclick"         # mouseforward, wheelup, wheeldown
//! command = "editor.action.revealDefinition"
//! ```

use std::path::Path;

use egui::{Key, KeyboardShortcut, Modifiers};
use serde::Deserialize;

use crate::commands::{Command, command_from_id, command_id, runs_in_terminal};
use crate::ui::mouse::{Click, MouseStroke, Place};

/// VS Code's default keybindings on Windows for the commands we have.
/// `true` = only while the editor has focus (`editorTextFocus`).
const DEFAULTS: &[(&str, Command, bool)] = &[
    ("ctrl+shift+p", Command::CommandPalette, false),
    ("f1", Command::CommandPalette, false),
    ("ctrl+p", Command::QuickOpen, false),
    ("ctrl+n", Command::NewFile, false),
    ("ctrl+o", Command::OpenFile, false),
    ("ctrl+k ctrl+o", Command::OpenFolder, false),
    ("ctrl+r", Command::OpenRecent, false),
    ("ctrl+alt+k", Command::ToggleBookmark, true),
    ("ctrl+alt+f", Command::ExplorerFind, false),
    ("ctrl+alt+l", Command::NextBookmark, true),
    ("ctrl+alt+j", Command::PreviousBookmark, true),
    ("ctrl+k v", Command::MarkdownPreview, false),
    ("alt+o", Command::SwitchHeaderSource, true),
    ("ctrl+s", Command::Save, false),
    ("ctrl+shift+s", Command::SaveAs, false),
    ("ctrl+k s", Command::SaveAll, false),
    ("ctrl+w", Command::CloseTab, false),
    ("ctrl+f4", Command::CloseTab, false),
    ("ctrl+b", Command::ToggleSidebar, false),
    ("ctrl+`", Command::ToggleTerminal, false),
    ("ctrl+shift+e", Command::ShowExplorer, false),
    ("ctrl+shift+f", Command::ShowSearch, false),
    ("ctrl+shift+h", Command::ReplaceInFiles, false),
    ("ctrl+f", Command::Find, false),
    ("ctrl+h", Command::Replace, false),
    ("ctrl+g", Command::GoToLine, false),
    ("ctrl+=", Command::ZoomIn, false),
    ("ctrl+plus", Command::ZoomIn, false),
    ("ctrl+-", Command::ZoomOut, false),
    ("ctrl+0", Command::ResetZoom, false),
    ("ctrl+shift+=", Command::CodeZoomIn, false),
    ("ctrl+shift+plus", Command::CodeZoomIn, false),
    ("ctrl+shift+-", Command::CodeZoomOut, false),
    ("ctrl+shift+0", Command::ResetCodeZoom, false),
    ("ctrl+\\", Command::SplitEditor, false),
    ("ctrl+1", Command::FocusFirstPane, false),
    ("ctrl+2", Command::FocusSecondPane, false),
    ("shift+alt+0", Command::ToggleSplitLayout, false),
    ("ctrl+shift+t", Command::ReopenClosedEditor, false),
    ("alt+z", Command::ToggleWordWrap, false),
    ("ctrl+k z", Command::ToggleZenMode, false),
    ("ctrl+tab", Command::NextEditor, false),
    ("ctrl+shift+tab", Command::PreviousEditor, false),
    ("ctrl+pagedown", Command::NextEditor, false),
    ("ctrl+pageup", Command::PreviousEditor, false),
    ("ctrl+,", Command::OpenUserSettings, false),
    ("ctrl+k ctrl+s", Command::OpenKeybindings, false),
    ("ctrl+k ctrl+t", Command::SelectTheme, false),
    ("ctrl+/", Command::ToggleLineComment, true),
    ("alt+up", Command::MoveLinesUp, true),
    ("alt+down", Command::MoveLinesDown, true),
    ("shift+alt+up", Command::CopyLinesUp, true),
    ("shift+alt+down", Command::CopyLinesDown, true),
    ("ctrl+shift+k", Command::DeleteLines, true),
    ("ctrl+shift+i", Command::InsertEmoji, true),
    ("ctrl+]", Command::IndentLines, true),
    ("ctrl+[", Command::OutdentLines, true),
    ("shift+tab", Command::OutdentLines, true),
    ("ctrl+d", Command::SelectNextOccurrence, true),
    ("ctrl+shift+l", Command::SelectAllOccurrences, true),
    ("ctrl+alt+right", Command::TreeSlurp, true),
    ("ctrl+alt+left", Command::TreeBarf, true),
    ("ctrl+shift+alt+left", Command::TreeSlurpBack, true),
    ("ctrl+shift+alt+right", Command::TreeBarfBack, true),
    ("shift+alt+r", Command::TreeRaise, true),
    ("shift+alt+s", Command::TreeSplice, true),
    ("shift+alt+w", Command::TreeWrapParens, true),
    ("ctrl+alt+up", Command::AddCursorAbove, true),
    ("ctrl+alt+down", Command::AddCursorBelow, true),
    ("ctrl+shift+\\", Command::JumpToBracket, true),
    ("ctrl+space", Command::TriggerSuggest, true),
    ("ctrl+k ctrl+i", Command::ShowHover, true),
    ("f12", Command::GoToDefinition, true),
    ("ctrl+f12", Command::GoToImplementation, true),
    ("ctrl+t", Command::GoToWorkspaceSymbol, false),
    ("ctrl+shift+space", Command::TriggerSignatureHelp, true),
    ("shift+f12", Command::FindReferences, true),
    ("shift+alt+h", Command::ShowIncomingCalls, true),
    ("f2", Command::RenameSymbol, true),
    ("ctrl+.", Command::QuickFix, true),
    ("shift+alt+f", Command::FormatDocument, true),
    ("ctrl+shift+m", Command::ShowProblems, false),
    ("f8", Command::NextProblem, false),
    ("shift+f8", Command::PreviousProblem, false),
    ("ctrl+shift+`", Command::NewTerminal, false),
    ("ctrl+shift+5", Command::SplitTerminal, false),
    ("ctrl+shift+g", Command::ShowSourceControl, false),
    ("ctrl+k ctrl+alt+s", Command::GitStageHunk, true),
    ("ctrl+k ctrl+r", Command::GitRevertHunk, true),
    ("alt+f5", Command::NextChange, true),
    ("shift+alt+f5", Command::PreviousChange, true),
    ("ctrl+f5", Command::RunWithoutDebugging, false),
    ("shift+f10", Command::RunProgram, false),
    ("ctrl+shift+f10", Command::RunCurrentFile, false),
    ("ctrl+enter", Command::SendToRepl, true),
    ("ctrl+; c", Command::TestAtCursor, false),
    ("ctrl+; f", Command::TestCurrentFile, false),
    ("ctrl+; a", Command::TestAll, false),
    ("ctrl+shift+u", Command::ShowOutput, false),
    ("ctrl+shift+[", Command::Fold, true),
    ("ctrl+shift+]", Command::Unfold, true),
    ("ctrl+k ctrl+l", Command::ToggleFold, true),
    ("ctrl+k ctrl+0", Command::FoldAll, true),
    ("ctrl+k ctrl+j", Command::UnfoldAll, true),
    ("ctrl+shift+o", Command::GoToSymbol, false),
    ("shift+alt+right", Command::ExpandSelection, true),
    ("shift+alt+left", Command::ShrinkSelection, true),
    ("f5", Command::StartDebugging, false),
    ("shift+f5", Command::StopDebugging, false),
    ("ctrl+shift+f5", Command::RestartDebugging, false),
    ("f10", Command::StepOver, false),
    ("f11", Command::StepInto, false),
    ("shift+f11", Command::StepOut, false),
    ("f6", Command::PauseDebugging, false),
    ("f9", Command::ToggleBreakpoint, true),
    ("ctrl+shift+d", Command::ShowDebug, false),
    ("ctrl+shift+y", Command::ShowDebugConsole, false),
    ("ctrl+shift+x", Command::ShowExtensions, false),
    ("ctrl+; ctrl+c", Command::DebugTestAtCursor, false),
];

/// VS Code's Explorer keys on Windows: only while the Explorer has the keyboard
/// (`filesExplorerFocus`).
const EXPLORER_DEFAULTS: &[(&str, Command)] = &[
    ("enter", Command::ExplorerOpen),
    ("space", Command::ExplorerOpenPreserveFocus),
    ("f2", Command::ExplorerRename),
    ("delete", Command::ExplorerDelete),
    ("shift+delete", Command::ExplorerDeletePermanently),
    ("ctrl+c", Command::ExplorerCopy),
    ("ctrl+x", Command::ExplorerCut),
    ("ctrl+v", Command::ExplorerPaste),
    ("shift+alt+c", Command::ExplorerCopyPath),
    ("shift+alt+r", Command::RevealInSystem),
    ("ctrl+k ctrl+shift+alt+c", Command::ExplorerCopyRelativePath),
    ("ctrl+a", Command::ExplorerSelectAll),
    ("ctrl+z", Command::UndoFileOperation),
    ("ctrl+y", Command::RedoFileOperation),
    ("ctrl+shift+z", Command::RedoFileOperation),
];

/// Takes `shortcut` from this frame's input. Copy, cut and paste arrive as their own
/// events rather than keys (and Windows sends Shift+Delete as Cut), so those match too.
fn consume_stroke(input: &mut egui::InputState, shortcut: &KeyboardShortcut) -> bool {
    if input.consume_shortcut(shortcut) {
        return true;
    }
    let m = shortcut.modifiers;
    let ctrl_only = (m.ctrl || m.command) && !m.alt && !m.shift;
    let shift_only = m.shift && !m.ctrl && !m.command && !m.alt;
    let held = input.modifiers;
    let wanted = |e: &egui::Event| match e {
        egui::Event::Copy => ctrl_only && matches!(shortcut.logical_key, egui::Key::C | egui::Key::Insert),
        egui::Event::Cut if held.shift && !held.ctrl => shift_only && shortcut.logical_key == egui::Key::Delete,
        egui::Event::Cut => ctrl_only && shortcut.logical_key == egui::Key::X,
        egui::Event::Paste(_) => {
            (ctrl_only && shortcut.logical_key == egui::Key::V)
                || (shift_only && shortcut.logical_key == egui::Key::Insert)
        }
        _ => false,
    };
    let Some(at) = input.events.iter().position(wanted) else { return false };
    input.events.remove(at);
    true
}

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    /// One stroke, or two for a chord like `Ctrl+K Ctrl+O`. None for the mouse.
    pub keys: Vec<KeyboardShortcut>,
    pub mouse: Option<MouseStroke>,
    pub command: Command,
    pub editor_only: bool,
    /// Only while the Explorer has the keyboard (`filesExplorerFocus`).
    pub explorer_only: bool,
    /// The saved macro this runs, for `macros.runSaved`.
    pub name: Option<String>,
}

impl Binding {
    fn text(&self) -> String {
        self.mouse.map_or_else(|| format_keys(&self.keys), format_mouse)
    }
}

#[derive(Clone, Debug)]
pub struct Keymap {
    /// In priority order, lowest first (later bindings win, like VS Code).
    bindings: Vec<Binding>,
    /// Indices into `bindings` in matching order: more modifiers first (egui's
    /// matching ignores extra Shift), then higher priority first.
    order: Vec<usize>,
}

#[derive(Deserialize)]
struct UserFile {
    #[serde(default)]
    bindings: Vec<UserBinding>,
}

#[derive(Deserialize)]
struct UserBinding {
    key: Option<String>,
    command: String,
    when: Option<String>,
    name: Option<String>,
}

impl Keymap {
    pub fn defaults() -> Self {
        let bindings = DEFAULTS
            .iter()
            .map(|(k, c, e)| Binding {
                keys: parse_keys(k).expect("valid default key"),
                mouse: None,
                command: *c,
                editor_only: *e,
                explorer_only: false,
                name: None,
            })
            .chain(EXPLORER_DEFAULTS.iter().map(|(k, c)| Binding {
                keys: parse_keys(k).expect("valid default key"),
                mouse: None,
                command: *c,
                editor_only: false,
                explorer_only: true,
                name: None,
            }))
            .collect();
        Self::from_bindings(bindings)
    }

    fn from_bindings(bindings: Vec<Binding>) -> Self {
        let mut order: Vec<usize> = (0..bindings.len()).filter(|&i| !bindings[i].keys.is_empty()).collect();
        let weight = |b: &Binding| {
            let m = b.keys[0].modifiers;
            usize::from(m.command || m.ctrl) + usize::from(m.alt) + usize::from(m.shift)
        };
        order.sort_by(|&a, &b| weight(&bindings[b]).cmp(&weight(&bindings[a])).then(b.cmp(&a)));
        Self { bindings, order }
    }

    /// Defaults, then each keybindings file in turn (the user's, then the project's): a later
    /// file's bindings win, and its `-command` entries remove earlier ones.
    pub fn load_layers(paths: &[Option<&Path>]) -> (Self, Vec<String>) {
        let mut problems = Vec::new();
        let mut bindings = Self::defaults().bindings;
        for path in paths.iter().flatten().filter(|p| p.exists()) {
            apply_file(path, &mut bindings, &mut problems);
        }
        (Self::from_bindings(bindings), problems)
    }

    /// Shortcut shown in menus and the palette (the highest-priority binding).
    pub fn shortcut_text(&self, cmd: Command) -> String {
        let own = || self.bindings.iter().rev().filter(|b| b.command == cmd && b.name.is_none());
        let keys = own().find(|b| b.mouse.is_none());
        keys.or_else(|| own().next()).map(|b| b.text()).unwrap_or_default()
    }

    /// Its keys, then what the mouse does for it.
    pub fn all_text(&self, cmd: Command) -> String {
        let mouse = self.bindings.iter().filter(|b| b.command == cmd && b.name.is_none() && b.mouse.is_some());
        let mut texts = vec![self.shortcut_text(cmd)];
        texts.extend(mouse.map(Binding::text));
        texts.dedup();
        texts.join(", ")
    }

    /// What `stroke` runs at `place`: the last binding that applies there.
    pub fn at_mouse(&self, stroke: MouseStroke, place: Place) -> Option<(Command, Option<String>)> {
        let here = |b: &&Binding| {
            b.mouse == Some(stroke)
                && (!b.editor_only || place == Place::Code)
                && (!b.explorer_only || place == Place::Explorer)
                && (place != Place::Terminal || runs_in_terminal(b.command))
        };
        self.bindings.iter().rev().find(here).map(|b| (b.command, b.name.clone()))
    }

    pub fn is_editor_only(&self, cmd: Command) -> bool {
        self.bindings.iter().rev().find(|b| b.command == cmd).is_some_and(|b| b.editor_only)
    }

    pub fn is_explorer_only(&self, cmd: Command) -> bool {
        self.bindings.iter().rev().find(|b| b.command == cmd).is_some_and(|b| b.explorer_only)
    }

    /// Commands these exact keys run.
    pub fn commands_using(&self, keys: &[KeyboardShortcut]) -> Vec<Command> {
        self.bindings.iter().filter(|b| b.mouse.is_none() && b.keys == keys).map(|b| b.command).collect()
    }

    /// Commands this click or turn of the wheel runs.
    pub fn commands_at_mouse(&self, stroke: MouseStroke) -> Vec<Command> {
        self.bindings.iter().filter(|b| b.mouse == Some(stroke)).map(|b| b.command).collect()
    }

    /// Consumes a matching shortcut from this frame's input. `chord` holds the
    /// first stroke of a two-stroke binding between frames. A saved macro's binding
    /// gives its name too.
    pub fn process(
        &self,
        ctx: &egui::Context,
        chord: &mut Option<KeyboardShortcut>,
        editor_focused: bool,
        terminal_focused: bool,
        explorer_focused: bool,
    ) -> Option<(Command, Option<String>)> {
        let applies = |b: &Binding| {
            (!b.editor_only || editor_focused)
                && (!b.explorer_only || explorer_focused)
                && (!terminal_focused || runs_in_terminal(b.command))
        };
        if let Some(first) = *chord {
            // Wait across idle frames; resolve on the next real key press.
            // Modifiers arrive as keys too, and most people press Ctrl again.
            let key_pressed = ctx.input(|i| {
                i.events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: true, .. } if !is_modifier(*key)))
            });
            if !key_pressed {
                return None;
            }
            *chord = None;
            for &i in &self.order {
                let b = &self.bindings[i];
                if b.keys.len() == 2
                    && b.keys[0] == first
                    && applies(b)
                    && ctx.input_mut(|inp| consume_stroke(inp, &b.keys[1]))
                {
                    // The second stroke may also have produced text (e.g. "z"); drop it.
                    ctx.input_mut(|inp| inp.events.retain(|e| !matches!(e, egui::Event::Text(_))));
                    return Some((b.command, b.name.clone()));
                }
            }
            return None;
        }
        for &i in &self.order {
            let b = &self.bindings[i];
            // Alt held isn't that shortcut: Ctrl+Alt is how some keyboards type @ and {.
            let alt_differs = !b.keys[0].modifiers.alt && ctx.input(|i| i.modifiers.alt);
            if applies(b) && !alt_differs && ctx.input_mut(|inp| consume_stroke(inp, &b.keys[0])) {
                if b.keys.len() == 1 {
                    // Alt combinations can also produce text (Shift+Alt+F types "F" on
                    // Windows); it must not reach the editor.
                    let m = b.keys[0].modifiers;
                    if m.alt || m.command || m.ctrl {
                        ctx.input_mut(|inp| inp.events.retain(|e| !matches!(e, egui::Event::Text(_))));
                    }
                    return Some((b.command, b.name.clone()));
                }
                *chord = Some(b.keys[0]);
                return None;
            }
        }
        None
    }

    /// File contents for a new keybindings file, listing the defaults as comments.
    pub fn default_file_contents(&self) -> String {
        let mut out = String::from(
            "# Coiman IDE keybindings (VS Code command IDs). Save to apply.\n\
             # Add a binding:\n\
             #   [[bindings]]\n\
             #   key = \"ctrl+shift+d\"\n\
             #   command = \"editor.action.duplicateSelection\"\n\
             #   when = \"editorTextFocus\"   # optional\n\
             # The mouse too, with or without keys held: click, middleclick, rightclick,
             # mouseback, mouseforward, wheelup, wheeldown (key = \"ctrl+middleclick\")
             # Remove a default: command = \"-editor.action.addSelectionToNextFindMatch\"\n\
             #\n\
             # Defaults:\n",
        );
        for b in &self.bindings {
            let when = if b.editor_only {
                "  (editorTextFocus)"
            } else if b.explorer_only {
                "  (filesExplorerFocus)"
            } else {
                ""
            };
            out.push_str(&format!("#   {:<18} {}{when}\n", format_keys(&b.keys), command_id(b.command)));
        }
        out
    }
}

pub fn is_modifier(key: egui::Key) -> bool {
    use egui::Key as K;
    matches!(
        key,
        K::ControlLeft
            | K::ControlRight
            | K::AltLeft
            | K::AltRight
            | K::ShiftLeft
            | K::ShiftRight
            | K::SuperLeft
            | K::SuperRight
    )
}

/// A change to one command's keys in the keybindings file.
pub enum BindingChange {
    /// Replaces its keys, or what the mouse does for it: the other stays.
    Set { keys: String, editor_only: bool, explorer_only: bool },
    /// Leaves it with no keys.
    Remove,
    /// Back to its default keys.
    Reset,
}

/// The keybindings file with `change` made for command `id`. Comments at the
/// top stay; bindings are rewritten, so comments among them don't.
pub fn set_binding_in_text(text: &str, id: &str, change: &BindingChange) -> Result<String, String> {
    use toml::{Table, Value};
    let mut file: Table = toml::from_str(text).map_err(|e| format!("keybindings: {}", e.message()))?;
    let mut bindings = match file.remove("bindings") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };
    let removal = format!("-{id}");
    let is_mouse = |b: &Value| b.get("key").and_then(Value::as_str).is_some_and(|k| parse_mouse(k).is_some());
    // A saved macro's key isn't its command's.
    let ours = |b: &Value| {
        b.get("name").is_none() && b.get("command").and_then(Value::as_str).is_some_and(|c| c == id || c == removal)
    };
    let for_mouse = matches!(change, BindingChange::Set { keys, .. } if parse_mouse(keys).is_some());
    let (old, others): (Vec<_>, Vec<_>) = bindings.into_iter().partition(ours);
    bindings = others;
    if for_mouse {
        // Its keys stay as they are.
        bindings.extend(old.iter().filter(|b| !is_mouse(b)).cloned());
    }
    let binding = |pairs: &[(&str, &str)]| {
        Value::Table(pairs.iter().map(|(k, v)| ((*k).to_owned(), Value::String((*v).to_owned()))).collect())
    };
    match change {
        BindingChange::Reset => {}
        BindingChange::Remove => bindings.push(binding(&[("command", &removal)])),
        BindingChange::Set { keys, editor_only, explorer_only } => {
            if !for_mouse {
                bindings.push(binding(&[("command", &removal)]));
            }
            let mut pairs = vec![("key", keys.as_str()), ("command", id)];
            if *editor_only {
                pairs.push(("when", "editorTextFocus"));
            } else if *explorer_only {
                pairs.push(("when", "filesExplorerFocus"));
            }
            bindings.push(binding(&pairs));
            if !for_mouse {
                // After the removal, which would take them too.
                bindings.extend(old.into_iter().filter(is_mouse));
            }
        }
    }
    if !bindings.is_empty() {
        file.insert("bindings".to_owned(), Value::Array(bindings));
    }
    let body = toml::to_string(&file).map_err(|e| format!("keybindings: {e}"))?;
    let comments: String =
        text.lines().take_while(|l| l.starts_with('#') || l.is_empty()).map(|l| format!("{l}\n")).collect();
    Ok(format!("{comments}{body}"))
}

/// One keybindings file's bindings onto `bindings`. Problems are noted, not fatal.
fn apply_file(path: &Path, bindings: &mut Vec<Binding>, problems: &mut Vec<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            problems.push(format!("{}: {e}", path.display()));
            return;
        }
    };
    let file: UserFile = match toml::from_str(&text) {
        Ok(f) => f,
        Err(e) => {
            problems.push(format!("{}: {}", path.display(), e.message()));
            return;
        }
    };
    for b in file.bindings {
        let mouse = match b.key.as_deref().and_then(parse_mouse).transpose() {
            Ok(m) => m,
            Err(e) => {
                problems.push(format!("keybindings: {e}"));
                continue;
            }
        };
        let keys = b.key.as_deref().filter(|_| mouse.is_none()).map(parse_keys).transpose();
        let keys = match keys {
            Ok(_) if mouse.is_some() => Some(Vec::new()),
            Ok(k) => k,
            Err(e) => {
                problems.push(format!("keybindings: {e}"));
                continue;
            }
        };
        if let Some(id) = b.command.strip_prefix('-') {
            let Some(cmd) = command_from_id(id) else {
                problems.push(format!("keybindings: unknown command `{id}`"));
                continue;
            };
            let same = |x: &Binding| keys.as_ref().is_none_or(|k| *k == x.keys && mouse == x.mouse);
            bindings.retain(|x| !(x.command == cmd && x.name == b.name && same(x)));
            continue;
        }
        let Some(cmd) = command_from_id(&b.command) else {
            problems.push(format!("keybindings: unknown command `{}`", b.command));
            continue;
        };
        let Some(keys) = keys else {
            problems.push(format!("keybindings: `{}` needs a `key`", b.command));
            continue;
        };
        let (editor_only, explorer_only) = match b.when.as_deref() {
            None | Some("") => (false, false),
            Some("editorTextFocus" | "editorFocus") => (true, false),
            Some("filesExplorerFocus" | "explorerViewletFocus" | "explorerFocus") => (false, true),
            Some(other) => {
                problems.push(format!(
                    "keybindings: unsupported `when` clause `{other}` (use editorTextFocus or filesExplorerFocus)"
                ));
                (true, false)
            }
        };
        let name = b.name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty());
        if name.is_some() && cmd != Command::MacroRunSaved {
            problems.push(format!("keybindings: `{}` takes no `name`", b.command));
            continue;
        }
        // A macro edits the text, so its key is the editor's.
        let editor_only = editor_only || name.is_some();
        let explorer_only = explorer_only && name.is_none();
        bindings.push(Binding { keys, mouse, command: cmd, editor_only, explorer_only, name });
    }
}

/// Parses "ctrl+middleclick". `None` when it isn't the mouse.
pub fn parse_mouse(s: &str) -> Option<Result<MouseStroke, String>> {
    let lower = s.trim().to_lowercase();
    let (held, name) = lower.rsplit_once('+').map_or(("", lower.as_str()), |(h, n)| (h, n));
    let click = Click::named(name)?;
    let mut modifiers = Modifiers::NONE;
    for part in held.split('+').filter(|p| !p.is_empty()) {
        match modifier_named(part) {
            Some(m) => modifiers |= m,
            None => return Some(Err(format!("`{s}`: `{part}` isn't Ctrl, Shift or Alt"))),
        }
    }
    if modifiers.is_none() && click.needs_key() {
        return Some(Err(format!("`{s}` needs Ctrl, Shift or Alt")));
    }
    Some(Ok(MouseStroke { modifiers, click }))
}

/// As written in the file: "ctrl+middleclick".
pub fn mouse_for_file(stroke: MouseStroke) -> String {
    let m = stroke.modifiers;
    let held = [(m.command || m.ctrl, "ctrl+"), (m.shift, "shift+"), (m.alt, "alt+")];
    held.iter().filter(|h| h.0).map(|h| h.1).collect::<String>() + stroke.click.file_name()
}

/// "Ctrl+Middle click", in the interface's language.
pub fn format_mouse(stroke: MouseStroke) -> String {
    format_held(stroke.modifiers, cfg!(target_os = "macos")) + &stroke.click.title()
}

fn modifier_named(name: &str) -> Option<Modifiers> {
    Some(match name {
        "ctrl" | "cmd" | "meta" => Modifiers::COMMAND,
        "shift" => Modifiers::SHIFT,
        "alt" | "option" => Modifiers::ALT,
        _ => return None,
    })
}

/// Parses "ctrl+shift+k" or a chord "ctrl+k ctrl+o".
pub fn parse_keys(s: &str) -> Result<Vec<KeyboardShortcut>, String> {
    let strokes: Vec<KeyboardShortcut> = s.split_whitespace().map(parse_stroke).collect::<Result<_, _>>()?;
    if strokes.is_empty() || strokes.len() > 2 {
        return Err(format!("`{s}`: expected one key or a two-key chord"));
    }
    Ok(strokes)
}

fn parse_stroke(s: &str) -> Result<KeyboardShortcut, String> {
    let mut mods = Modifiers::NONE;
    let mut key = None;
    // Split on '+' but allow "+" itself as the key ("ctrl++").
    let lower = s.to_lowercase();
    let mut parts: Vec<&str> = lower.split('+').collect();
    if lower.ends_with("++") {
        parts.truncate(parts.len() - 2);
        parts.push("plus");
    }
    for part in parts {
        if let Some(m) = modifier_named(part) {
            mods |= m;
            continue;
        }
        if key.is_some() {
            return Err(format!("`{s}`: more than one key"));
        }
        key = Some(key_from_name(part).ok_or_else(|| format!("`{s}`: unknown key `{part}`"))?);
    }
    let key = key.ok_or_else(|| format!("`{s}`: missing key"))?;
    Ok(KeyboardShortcut::new(mods, key))
}

fn key_from_name(name: &str) -> Option<Key> {
    Some(match name {
        "`" | "backtick" => Key::Backtick,
        "/" | "slash" => Key::Slash,
        "\\" | "backslash" => Key::Backslash,
        "[" => Key::OpenBracket,
        "]" => Key::CloseBracket,
        "=" | "equal" => Key::Equals,
        "-" | "minus" => Key::Minus,
        "plus" => Key::Plus,
        ";" => Key::Semicolon,
        "'" => Key::Quote,
        "," => Key::Comma,
        "." => Key::Period,
        "up" => Key::ArrowUp,
        "down" => Key::ArrowDown,
        "left" => Key::ArrowLeft,
        "right" => Key::ArrowRight,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "home" => Key::Home,
        "end" => Key::End,
        "tab" => Key::Tab,
        "enter" => Key::Enter,
        "escape" | "esc" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" => Key::Delete,
        "insert" => Key::Insert,
        "space" => Key::Space,
        other => {
            // Letters, digits and F-keys use egui's own names ("A", "1", "F5").
            let mut chars = other.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphabetic() => Key::from_name(&c.to_ascii_uppercase().to_string())?,
                (Some(c), None) if c.is_ascii_digit() => Key::from_name(&c.to_string())?,
                _ if other.starts_with('f') => Key::from_name(&other.to_uppercase())?,
                _ => return None,
            }
        }
    })
}

/// "Ctrl+Shift+K", or "Ctrl+K Ctrl+O" for chords. On a Mac, "Cmd+Shift+K" and "Option+".
pub fn format_keys(keys: &[KeyboardShortcut]) -> String {
    format_keys_on(keys, cfg!(target_os = "macos"))
}

/// The keys as named on a Mac (`mac`) or elsewhere.
pub fn format_keys_on(keys: &[KeyboardShortcut], mac: bool) -> String {
    keys.iter().map(|k| format_stroke(k, mac)).collect::<Vec<_>>().join(" ")
}

fn format_held(modifiers: Modifiers, mac: bool) -> String {
    let mut s = String::new();
    if modifiers.command || modifiers.ctrl {
        s.push_str(if mac { "Cmd+" } else { "Ctrl+" });
    }
    if modifiers.shift {
        s.push_str("Shift+");
    }
    if modifiers.alt {
        s.push_str(if mac { "Option+" } else { "Alt+" });
    }
    s
}

fn format_stroke(k: &KeyboardShortcut, mac: bool) -> String {
    let mut s = format_held(k.modifiers, mac);
    let name = match k.logical_key {
        Key::Backtick => "`".to_owned(),
        Key::Slash => "/".to_owned(),
        Key::Backslash => "\\".to_owned(),
        Key::OpenBracket => "[".to_owned(),
        Key::CloseBracket => "]".to_owned(),
        Key::Equals => "=".to_owned(),
        Key::Minus => "-".to_owned(),
        Key::Plus => "+".to_owned(),
        Key::Comma => ",".to_owned(),
        Key::ArrowUp => "Up".to_owned(),
        Key::ArrowDown => "Down".to_owned(),
        Key::ArrowLeft => "Left".to_owned(),
        Key::ArrowRight => "Right".to_owned(),
        other => other.name().to_owned(),
    };
    s.push_str(&name);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shortcut as this system names it: `Cmd` and `Option` on a Mac.
    fn named(keys: &str) -> String {
        if cfg!(target_os = "macos") {
            keys.replace("Ctrl+", "Cmd+").replace("Alt+", "Option+")
        } else {
            keys.to_owned()
        }
    }

    #[test]
    fn editing_the_keybindings_file_round_trips() {
        let dir = std::env::temp_dir().join(format!("coiman-keys-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("keybindings.toml");
        let id = command_id(Command::DeleteLines);
        let load = |text: &str| {
            std::fs::write(&path, text).unwrap();
            let (km, problems) = Keymap::load_layers(&[Some(&path)]);
            assert_eq!(problems, Vec::<String>::new());
            km
        };

        let header = Keymap::defaults().default_file_contents();
        let set = BindingChange::Set { keys: "Ctrl+K Ctrl+Y".to_owned(), editor_only: true, explorer_only: false };
        let text = set_binding_in_text(&header, id, &set).unwrap();
        assert!(text.starts_with("# Coiman IDE keybindings"));
        let km = load(&text);
        assert_eq!(km.shortcut_text(Command::DeleteLines), named("Ctrl+K Ctrl+Y"));
        assert!(km.is_editor_only(Command::DeleteLines));
        assert_eq!(km.commands_using(&parse_keys("ctrl+shift+k").unwrap()), Vec::new());
        assert_eq!(km.commands_using(&parse_keys("ctrl+k ctrl+y").unwrap()), [Command::DeleteLines]);

        // Changing again replaces, and other commands' bindings stay.
        let other = BindingChange::Set { keys: "F7".to_owned(), editor_only: false, explorer_only: false };
        let text = set_binding_in_text(&text, command_id(Command::JoinLines), &other).unwrap();
        let again = BindingChange::Set { keys: "F6".to_owned(), editor_only: true, explorer_only: false };
        let text = set_binding_in_text(&text, id, &again).unwrap();
        let km = load(&text);
        assert_eq!(km.shortcut_text(Command::DeleteLines), named("F6"));
        assert_eq!(km.shortcut_text(Command::JoinLines), named("F7"));

        let text = set_binding_in_text(&text, id, &BindingChange::Remove).unwrap();
        assert_eq!(load(&text).shortcut_text(Command::DeleteLines), named(""));
        let text = set_binding_in_text(&text, id, &BindingChange::Reset).unwrap();
        assert_eq!(load(&text).shortcut_text(Command::DeleteLines), named("Ctrl+Shift+K"));

        // A broken file is reported, not overwritten.
        assert!(set_binding_in_text("[[[", id, &BindingChange::Reset).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_mouse_runs_commands_where_they_belong() {
        let path = std::env::temp_dir().join(format!("coiman-mouse-keys-{}.toml", std::process::id()));
        let text = r#"
[[bindings]]
key = "ctrl+middleclick"
command = "editor.action.revealDefinition"
when = "editorTextFocus"

[[bindings]]
key = "mouseback"
command = "workbench.action.previousEditor"

[[bindings]]
key = "mouseforward"
command = "editor.action.deleteLines"

[[bindings]]
key = "click"
command = "workbench.action.previousEditor"

[[bindings]]
key = "ctrl+k+wheelup"
command = "workbench.action.previousEditor"
"#;
        std::fs::write(&path, text).unwrap();
        let load = || Keymap::load_layers(&[Some(&path)]);
        let (km, problems) = load();
        assert_eq!(
            problems,
            [
                "keybindings: `click` needs Ctrl, Shift or Alt",
                "keybindings: `ctrl+k+wheelup`: `k` isn't Ctrl, Shift or Alt"
            ]
        );
        let stroke = |s: &str| parse_mouse(s).unwrap().unwrap();
        let at = |km: &Keymap, s: &str, place| km.at_mouse(stroke(s), place).map(|c| c.0);
        assert_eq!(at(&km, "ctrl+middleclick", Place::Code), Some(Command::GoToDefinition));
        assert_eq!(at(&km, "ctrl+middleclick", Place::Window), None);
        assert_eq!(at(&km, "middleclick", Place::Code), None);
        assert_eq!(at(&km, "mouseback", Place::Explorer), Some(Command::PreviousEditor));
        // Over the terminal, only what its keys may run too.
        assert_eq!(at(&km, "mouseback", Place::Terminal), Some(Command::PreviousEditor));
        assert_eq!(at(&km, "mouseforward", Place::Terminal), None);
        // Menus go on showing the keys; the window lists both.
        assert_eq!(km.shortcut_text(Command::GoToDefinition), "F12");
        assert_eq!(km.all_text(Command::GoToDefinition), named("F12, Ctrl+Middle click"));

        // New keys leave the mouse, and the mouse leaves the keys.
        let set = |keys: &str| BindingChange::Set { keys: keys.to_owned(), editor_only: true, explorer_only: false };
        let id = command_id(Command::GoToDefinition);
        let text = set_binding_in_text("", id, &set("F7")).unwrap();
        let text = set_binding_in_text(&text, id, &set("alt+rightclick")).unwrap();
        std::fs::write(&path, &text).unwrap();
        assert_eq!(load().0.all_text(Command::GoToDefinition), named("F7, Alt+Right click"));
        let text = set_binding_in_text(&text, id, &set("F6")).unwrap();
        let text = set_binding_in_text(&text, id, &set(&mouse_for_file(stroke("shift+wheeldown")))).unwrap();
        std::fs::write(&path, &text).unwrap();
        assert_eq!(load().0.all_text(Command::GoToDefinition), "F6, Shift+Wheel down");
        std::fs::write(&path, set_binding_in_text(&text, id, &BindingChange::Remove).unwrap()).unwrap();
        assert_eq!(load().0.all_text(Command::GoToDefinition), "");
        std::fs::remove_file(&path).unwrap();
    }

    /// A saved macro runs by its name, from the editor only, and the Keyboard Shortcuts
    /// window's changes to the command leave it.
    #[test]
    fn a_key_runs_a_saved_macro_by_name() {
        let path = std::env::temp_dir().join(format!("coiman-macro-keys-{}.toml", std::process::id()));
        let text = r#"
[[bindings]]
key = "ctrl+alt+1"
command = "macros.runSaved"
name = "Quote line"

[[bindings]]
key = "f7"
command = "macros.runSaved"

[[bindings]]
key = "f6"
command = "editor.action.deleteLines"
name = "x"
"#;
        std::fs::write(&path, text).unwrap();
        let (km, problems) = Keymap::load_layers(&[Some(&path)]);
        assert_eq!(problems, ["keybindings: `editor.action.deleteLines` takes no `name`"]);
        assert_eq!(km.shortcut_text(Command::MacroRunSaved), named("F7"));
        let ctx = egui::Context::default();
        let press = |editor: bool| {
            let modifiers = Modifiers::COMMAND | Modifiers::ALT;
            let key = egui::Event::Key { key: Key::Num1, physical_key: None, pressed: true, repeat: false, modifiers };
            let events = vec![egui::Event::ModifiersChanged(modifiers), key];
            ctx.begin_pass(egui::RawInput { events, max_texture_side: Some(4096), ..Default::default() });
            let found = km.process(&ctx, &mut None, editor, false, false);
            ctx.end_pass().textures_delta.clear();
            found
        };
        assert_eq!(press(true), Some((Command::MacroRunSaved, Some("Quote line".to_owned()))));
        assert_eq!(press(false), None);
        let text = set_binding_in_text(text, "macros.runSaved", &BindingChange::Remove).unwrap();
        assert!(text.contains("Quote line") && !text.contains("f7"), "{text}");
        std::fs::write(&path, &text).unwrap();
        assert_eq!(Keymap::load_layers(&[Some(&path)]).0.shortcut_text(Command::MacroRunSaved), named(""));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_chord_survives_pressing_ctrl_again() {
        let km = Keymap::defaults();
        let ctx = egui::Context::default();
        let mut chord = None;
        let mut press = |key, modifiers| {
            let event = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
            let max_texture_side = Some(4096);
            ctx.begin_pass(egui::RawInput { events: vec![event], max_texture_side, ..Default::default() });
            let command = km.process(&ctx, &mut chord, true, false, false).map(|(c, _)| c);
            ctx.end_pass().textures_delta.clear();
            command
        };
        assert_eq!(press(Key::K, Modifiers::COMMAND), None);
        assert_eq!(press(Key::V, Modifiers::NONE), Some(Command::MarkdownPreview));
        assert_eq!(press(Key::K, Modifiers::COMMAND), None);
        assert_eq!(press(Key::ControlLeft, Modifiers::COMMAND), None);
        assert_eq!(press(Key::R, Modifiers::COMMAND), Some(Command::GitRevertHunk));
        // Any other key still ends the chord.
        assert_eq!(press(Key::K, Modifiers::COMMAND), None);
        assert_eq!(press(Key::A, Modifiers::NONE), None);
        assert_eq!(press(Key::R, Modifiers::COMMAND), Some(Command::OpenRecent));
    }

    #[test]
    fn explorer_keys_work_only_in_the_explorer() {
        let km = Keymap::defaults();
        let ctx = egui::Context::default();
        let mut chord = None;
        let mut send = |event: egui::Event, modifiers: Modifiers, editor: bool, explorer: bool| {
            let max_texture_side = Some(4096);
            let events = vec![egui::Event::ModifiersChanged(modifiers), event];
            ctx.begin_pass(egui::RawInput { events, max_texture_side, ..Default::default() });
            let command = km.process(&ctx, &mut chord, editor, false, explorer).map(|(c, _)| c);
            ctx.end_pass().textures_delta.clear();
            command
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let shifted = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::SHIFT,
        };
        // F2 renames a symbol in the editor and a file in the Explorer.
        assert_eq!(send(key(Key::F2), Modifiers::NONE, true, false), Some(Command::RenameSymbol));
        assert_eq!(send(key(Key::F2), Modifiers::NONE, false, true), Some(Command::ExplorerRename));
        assert_eq!(send(key(Key::Delete), Modifiers::NONE, false, true), Some(Command::ExplorerDelete));
        assert_eq!(send(key(Key::Delete), Modifiers::NONE, true, false), None, "the editor deletes text itself");
        assert_eq!(send(shifted(Key::Delete), Modifiers::SHIFT, false, true), Some(Command::ExplorerDeletePermanently));
        // Clipboard keys arrive as their own events; Windows sends Shift+Delete as Cut.
        assert_eq!(send(egui::Event::Copy, Modifiers::COMMAND, false, true), Some(Command::ExplorerCopy));
        assert_eq!(send(egui::Event::Cut, Modifiers::COMMAND, false, true), Some(Command::ExplorerCut));
        assert_eq!(send(egui::Event::Cut, Modifiers::SHIFT, false, true), Some(Command::ExplorerDeletePermanently));
        assert_eq!(send(egui::Event::Paste("x".into()), Modifiers::COMMAND, false, true), Some(Command::ExplorerPaste));
        // In the editor they're left to the editor.
        assert_eq!(send(egui::Event::Copy, Modifiers::COMMAND, true, false), None);
        assert_eq!(send(egui::Event::Paste("x".into()), Modifiers::COMMAND, true, false), None);
    }

    #[test]
    fn every_command_has_an_id_and_round_trips() {
        for (cmd, id) in crate::commands::COMMAND_IDS {
            assert_eq!(command_from_id(id), Some(*cmd));
        }
        for (cmd, _) in crate::commands::COMMANDS {
            assert!(!command_id(*cmd).is_empty(), "{cmd:?} has no VS Code id");
        }
        // Keybindings saved before the rename still find their commands.
        assert_eq!(command_from_id("rustCode.openLog"), Some(Command::OpenLog));
        assert_eq!(command_from_id("rustcode.showLive"), Some(Command::ShowLive));
        assert_eq!(command_from_id("rust-code.dbg.show"), Some(Command::ShowDbgOutput));
        assert_eq!(command_from_id("rustCode.noSuchThing"), None);
    }

    #[test]
    fn parses_and_formats_keys() {
        let format_keys = |k: &[KeyboardShortcut]| format_keys_on(k, false);
        assert_eq!(format_keys(&parse_keys("ctrl+shift+k").unwrap()), "Ctrl+Shift+K");
        assert_eq!(format_keys(&parse_keys("ctrl+k ctrl+o").unwrap()), "Ctrl+K Ctrl+O");
        assert_eq!(format_keys(&parse_keys("shift+alt+down").unwrap()), "Shift+Alt+Down");
        assert_eq!(format_keys(&parse_keys("ctrl+`").unwrap()), "Ctrl+`");
        assert_eq!(format_keys(&parse_keys("ctrl+0").unwrap()), "Ctrl+0");
        assert_eq!(format_keys(&parse_keys("F5").unwrap()), "F5");
        assert_eq!(format_keys(&parse_keys("ctrl++").unwrap()), "Ctrl++");
        // A Mac names them its own way, and reads its names back.
        assert_eq!(format_keys_on(&parse_keys("ctrl+shift+k").unwrap(), true), "Cmd+Shift+K");
        assert_eq!(format_keys_on(&parse_keys("cmd+option+down").unwrap(), true), "Cmd+Option+Down");
        assert!(parse_keys("ctrl+nope").is_err());
        assert!(parse_keys("a b c").is_err());
    }

    #[test]
    fn defaults_are_valid_and_shown() {
        let km = Keymap::defaults();
        assert_eq!(km.shortcut_text(Command::DeleteLines), named("Ctrl+Shift+K"));
        assert_eq!(km.shortcut_text(Command::OpenFolder), named("Ctrl+K Ctrl+O"));
    }

    #[test]
    fn more_modifiers_are_matched_first() {
        let km = Keymap::defaults();
        let first_ctrl_k =
            km.order.iter().position(|&i| km.bindings[i].keys[0] == parse_keys("ctrl+k").unwrap()[0]).unwrap();
        let ctrl_shift_k = km.order.iter().position(|&i| km.bindings[i].command == Command::DeleteLines).unwrap();
        assert!(ctrl_shift_k < first_ctrl_k);
    }

    #[test]
    fn user_file_adds_overrides_and_removes() {
        let dir = std::env::temp_dir().join(format!("coiman-keys-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("keybindings.toml");
        std::fs::write(
            &path,
            r#"
            [[bindings]]
            key = "ctrl+shift+d"
            command = "editor.action.duplicateSelection"
            when = "editorTextFocus"

            [[bindings]]
            key = "ctrl+alt+k"
            command = "editor.action.deleteLines"

            [[bindings]]
            command = "-editor.action.addSelectionToNextFindMatch"

            [[bindings]]
            key = "ctrl+q"
            command = "no.such.command"
            "#,
        )
        .unwrap();
        let (km, problems) = Keymap::load_layers(&[Some(&path)]);
        assert_eq!(km.shortcut_text(Command::DuplicateSelection), named("Ctrl+Shift+D"));
        assert_eq!(km.shortcut_text(Command::DeleteLines), named("Ctrl+Alt+K"), "user binding wins for display");
        assert_eq!(km.shortcut_text(Command::SelectNextOccurrence), named(""), "removed");
        assert_eq!(problems, vec!["keybindings: unknown command `no.such.command`".to_owned()]);

        // A project's file over the user's: its binding wins, and it can take one away.
        let project = dir.join("project.toml");
        std::fs::write(
            &project,
            r#"
            [[bindings]]
            key = "ctrl+alt+j"
            command = "editor.action.deleteLines"

            [[bindings]]
            command = "-editor.action.duplicateSelection"
            "#,
        )
        .unwrap();
        let (km, problems) = Keymap::load_layers(&[Some(&path), Some(&project)]);
        assert_eq!(km.shortcut_text(Command::DeleteLines), named("Ctrl+Alt+J"), "the project's binding wins");
        assert_eq!(km.shortcut_text(Command::DuplicateSelection), named(""), "the project took it away");
        assert_eq!(problems.len(), 1, "{problems:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
