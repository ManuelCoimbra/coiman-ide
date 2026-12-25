//! Settings, keybindings and color theme: loading, applying and saving.

use crate::document::Document;
use crate::settings;
use crate::ui::keymap::Keymap;
use crate::ui::{signal, theme};
use coiman_core::appearance::motion;
use coiman_core::language::lsp::registry;
use coiman_core::project::trust;
use std::path::{Path, PathBuf};

use crate::app::CodeApp;
use coiman_core::settings::Scope;

/// Emojis and the flags of countries and regions, in color: Flags Revamp without its text
/// (assets/fonts/FlagsRevamp-OFL.txt is its license).
pub(crate) fn picture_font() -> std::sync::Arc<egui::FontData> {
    static FONT: std::sync::OnceLock<std::sync::Arc<egui::FontData>> = std::sync::OnceLock::new();
    let bytes = include_bytes!("../../../../../assets/fonts/FlagsRevampPictures.ttf");
    FONT.get_or_init(|| std::sync::Arc::new(egui::FontData::from_static(bytes))).clone()
}

impl CodeApp {
    /// Opens a settings/keybindings file, creating it with `initial` contents first.
    pub(crate) fn open_config_file(&mut self, path: Option<PathBuf>, initial: String) {
        let Some(path) = path else {
            self.status = Some(t!("No config directory available").to_owned());
            return;
        };
        if !path.exists() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Err(e) = std::fs::write(&path, initial) {
                self.status = Some(t!("Could not create {path}: {e}", path = path.display(), e = e));
                return;
            }
        }
        self.open_file(&path);
    }

    pub(crate) fn is_config_file(&self, path: &Path) -> bool {
        let mut files: Vec<PathBuf> =
            [settings::user_settings_path(), settings::user_keybindings_path(), registry::user_file()]
                .into_iter()
                .flatten()
                .collect();
        if let Some(root) = &self.explorer.root {
            files.push(settings::workspace_settings_path(root));
            files.extend(settings::own_settings_path(root));
            files.push(settings::workspace_keybindings_path(root));
        }
        files.iter().any(|f| f == path)
    }

    /// The folder in Restricted Mode for what's on screen: the open folder,
    /// else the active file's folder.
    pub(crate) fn restricted_folder(&self) -> Option<PathBuf> {
        // A server's read-only document is no one's folder to trust.
        let active = self.docs.get(self.active).filter(|d| !d.buffer.read_only).and_then(|d| d.path.as_deref());
        let folder = self.explorer.root.clone().or_else(|| active.and_then(Path::parent).map(Path::to_path_buf))?;
        (!trust::is_trusted(&folder)).then_some(folder)
    }

    /// Whether something may run in `dir`; says why not in the status bar.
    pub(crate) fn allowed_to_run(&mut self, dir: &Path) -> bool {
        let allowed = trust::is_trusted(dir);
        if !allowed {
            self.trust_prompt_hidden = false;
            self.status = Some(t!("Restricted Mode: trust this folder to run things in it").to_owned());
        }
        allowed
    }

    /// Follows the system's wish for less motion, read again whenever the window comes back to
    /// the front: that's when it can have changed.
    pub(crate) fn pump_motion(&mut self, ctx: &egui::Context) {
        let front = ctx.input(|i| i.focused);
        if front && !self.was_in_front {
            motion::read_again(crate::app::repaint(ctx));
        }
        self.was_in_front = front;
        let still = self.settings.workbench.reduced_motion || motion::system_reduces();
        if still != theme::still(ctx) {
            theme::set_motion(ctx, still);
        }
    }

    /// Bar shown while the folder is in Restricted Mode.
    pub(crate) fn trust_bar(&mut self, ui: &mut egui::Ui) {
        if self.trust_prompt_hidden {
            return;
        }
        let Some(folder) = self.restricted_folder() else { return };
        let (mut choice, mut look) = (None, false);
        egui::Frame::new().fill(theme::colors().hover_bg).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let short = self.upright;
            let words = |ui: &mut egui::Ui| {
                let name = folder.file_name().map_or_else(|| folder.display().to_string(), |n| n.to_string_lossy().into_owned());
                if short {
                    ui.label(t!("Do you trust the authors of \"{name}\"? Until then nothing in it runs.", name = name));
                    return;
                }
                ui.label(t!(
                    "Restricted Mode: do you trust the authors of \"{name}\"? Trusting lets its settings, language servers, Git, builds, run configurations and debugging run, and they can run code on your computer. Until then you can read and edit its files.",
                    name = name
                ))
                .on_hover_text(folder.display().to_string());
            };
            let mut buttons = |ui: &mut egui::Ui| {
                if ui.button(t!("See What It Can Run")).clicked() {
                    look = true;
                }
                if ui.button(t!("Trust Folder")).clicked() {
                    choice = Some(true);
                }
                if ui.button(t!("Stay Restricted")).clicked() {
                    choice = Some(false);
                }
            };
            if coiman_core::i18n::right_to_left() {
                // On lines of their own: text that wraps mid-row does so from the left.
                theme::reading_column(ui, |ui| {
                    words(ui);
                    theme::reading_row_wrapped(ui, buttons);
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    words(ui);
                    buttons(ui);
                });
            }
        });
        match choice {
            Some(true) => self.set_workspace_trust(ui.ctx(), &folder, true),
            Some(false) => self.trust_prompt_hidden = true,
            None => {}
        }
        if look {
            self.show_can_run(ui.ctx());
        }
    }

    /// Workspaces: Trust or Restrict This Folder.
    pub(crate) fn toggle_workspace_trust(&mut self, ctx: &egui::Context) {
        let active = self.docs.get(self.active).and_then(|d| d.path.as_deref());
        let folder = self.explorer.root.clone().or_else(|| active.and_then(Path::parent).map(Path::to_path_buf));
        let Some(folder) = folder else {
            self.status = Some(t!("Open a folder first").to_owned());
            return;
        };
        let trust_it = !trust::is_trusted(&folder);
        self.set_workspace_trust(ctx, &folder, trust_it);
    }

    pub(crate) fn set_workspace_trust(&mut self, ctx: &egui::Context, folder: &Path, trusted: bool) {
        let result = if trusted { trust::trust(folder) } else { trust::revoke(folder) };
        if let Err(e) = result {
            self.status = Some(t!("Could not save trust: {e}", e = e));
            return;
        }
        self.trust_prompt_hidden = false;
        let name =
            folder.file_name().map_or_else(|| folder.display().to_string(), |n| n.to_string_lossy().into_owned());
        self.status = Some(format!("{name} is {}", if trusted { "trusted" } else { "restricted" }));
        // Stops what was running; what is allowed starts again on the next frame.
        self.restart_lsp();
        self.settings_reload = true;
        // The lookup failed, or may no longer be allowed: do it again.
        self.git.discovered_for = None;
        self.git_refresh_soon(ctx, 0.0);
    }

    /// Uses a font for code. Loading it takes a moment, so it happens off to the side.
    fn apply_font_family(&mut self, ctx: &egui::Context, first: bool, family: &str) {
        self.font_load = None;
        if family.trim().is_empty() {
            self.editor_font = None;
            if !first {
                self.install_fonts(ctx);
            }
            return;
        }
        let (family, wake) = (family.trim().to_owned(), crate::app::repaint(ctx));
        let (tx, rx) = std::sync::mpsc::channel();
        self.font_load = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(coiman_core::appearance::fonts::load(&family));
            wake();
        });
    }

    pub(crate) fn pump_font_load(&mut self, ctx: &egui::Context) {
        let Some(result) = self.font_load.as_ref().and_then(|rx| rx.try_recv().ok()) else { return };
        self.font_load = None;
        match result {
            Ok((bytes, index)) => {
                let mut font = egui::FontData::from_owned(bytes);
                font.index = index;
                self.editor_font = Some(std::sync::Arc::new(font));
                self.install_fonts(ctx);
            }
            Err(e) => self.status = Some(e),
        }
    }

    pub(crate) fn install_fonts(&self, ctx: &egui::Context) {
        const EDITOR: &str = "editor font";
        const PICTURES: &str = "emojis and flags";
        let mut fonts = egui::FontDefinitions::default();
        crate::ui::ligatures::set_off(&self.settings.editor.font_ligatures_off);
        if let Some(font) = &self.editor_font {
            fonts.font_data.insert(EDITOR.to_owned(), font.clone());
            // The built-in fonts stay behind it for characters it lacks.
            fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, EDITOR.to_owned());
        }
        // Before the built-in emoji fonts, which are black and white, and stay for signs such as ▶.
        fonts.font_data.insert(PICTURES.to_owned(), picture_font());
        for names in fonts.families.values_mut() {
            let at = names.iter().position(|n| n.contains("moji")).unwrap_or(names.len());
            names.insert(at, PICTURES.to_owned());
        }
        // Last, for what neither the code font nor the built-in ones have. In Chinese, the Chinese
        // font comes before the Japanese one.
        let mut fallbacks: Vec<_> = self.fallback_fonts.iter().collect();
        if coiman_core::i18n::language().starts_with("zh") {
            fallbacks.sort_by_key(|(name, _)| name != "hanzi fallback");
        }
        for (name, font) in fallbacks {
            fonts.font_data.insert(name.clone(), font.clone());
            for family in [egui::FontFamily::Monospace, egui::FontFamily::Proportional] {
                fonts.families.entry(family).or_default().push(name.clone());
            }
        }
        // The Terminal style writes everything in the code font.
        if crate::ui::theme::style() == crate::ui::theme::Style::Terminal {
            let code = fonts.families.get(&egui::FontFamily::Monospace).cloned().unwrap_or_default();
            fonts.families.insert(egui::FontFamily::Proportional, code);
        }
        ctx.set_fonts(fonts);
    }

    /// Reloads settings, keybindings and the color theme, applying what changed.
    pub(crate) fn reload_settings(&mut self, ctx: &egui::Context) {
        use crate::app::slow_step;
        let mut clock = std::time::Instant::now();
        let loaded = settings::load(self.explorer.root.as_deref());
        slow_step("reading settings", &mut clock);
        let workspace_keys = self.explorer.root.as_deref().map(settings::workspace_keybindings_path);
        let (keymap, key_problems) =
            Keymap::load_layers(&[settings::user_keybindings_path().as_deref(), workspace_keys.as_deref()]);
        let mut problems = loaded.problems;
        problems.extend(key_problems);
        let (language_problem, languages_changed) = registry::reload();
        slow_step("reading keybindings and languages", &mut clock);
        problems.extend(language_problem);
        let first = !self.settings_applied;
        let old = std::mem::replace(&mut self.settings, loaded.settings);
        let new = self.settings.clone();
        self.apply_safe_save();
        // The workspace's other folders: shown, indexed and searched beside the project.
        let extra = self.explorer.root.as_deref().map(|r| new.workspace.resolved(r)).unwrap_or_default();
        self.explorer.set_extra_roots(extra.clone());
        self.search.extra_roots = extra.clone();
        self.finder.set_extra(extra);
        crate::buffer::set_tab_width(new.editor.tab_size);
        // Servers read these when they start.
        if !first
            && (old.lsp.rust_analyzer_memory != new.lsp.rust_analyzer_memory
                || old.lsp.rust_analyzer_separate_target != new.lsp.rust_analyzer_separate_target)
        {
            self.restart_rust_analyzer();
        }
        crate::ui::ligatures::set_off(&new.editor.font_ligatures_off);
        if !first && old.cpp != new.cpp {
            self.restart_clangd();
        }
        coiman_core::launch::environment::set_chosen(&new.python.interpreter);
        // Servers come from these.
        if !first && languages_changed {
            self.restart_lsp();
        }
        // Indentation and save rules may have changed.
        let mut docs = std::mem::take(&mut self.docs);
        for doc in &mut docs {
            self.apply_file_rules(doc);
        }
        self.docs = docs;
        if first || new.editor.font_family != old.editor.font_family {
            self.apply_font_family(ctx, first, &new.editor.font_family);
        }
        slow_step("loading fonts", &mut clock);
        if first || new.editor.font_size != old.editor.font_size {
            self.font_size = new.editor.font_size.clamp(6.0, 72.0);
        }
        if first || new.terminal.profiles != old.terminal.profiles {
            self.terminal.profiles = coiman_core::terminal::profiles::all(&new.terminal.profiles);
        }
        if first || new.terminal.font_size != old.terminal.font_size {
            self.terminal_font_size = new.terminal.font_size.clamp(0.0, 72.0);
        }
        if first || new.editor.word_wrap != old.editor.word_wrap {
            self.word_wrap = new.editor.word_wrap;
        }
        if first || new.workbench.ui != old.workbench.ui {
            theme::set_dock(new.workbench.ui == "dock");
            theme::set_islands(ctx, new.workbench.ui != "classic");
        }
        if first || new.workbench.style != old.workbench.style {
            theme::set_style_override(
                ctx,
                match new.workbench.style.trim() {
                    "flat" => Some(theme::Style::Flat),
                    "bevel" => Some(theme::Style::Bevel),
                    "terminal" => Some(theme::Style::Terminal),
                    _ => None,
                },
            );
        }
        if first || new.workbench.color_theme != old.workbench.color_theme {
            let name = self.theme_setting(ctx);
            // The built-in theme needs no scan of installed VS Code themes.
            let built_in = theme::built_in_names().iter().any(|n| name.eq_ignore_ascii_case(n));
            if self.themes.is_empty() && !built_in {
                self.themes = theme::discover();
            }
            let (t, err) = theme::resolve(&name, &self.themes);
            theme::set(ctx, t);
            // Catppuccin's icons follow its flavor.
            coiman_core::appearance::file_icons::set_color_theme(&name);
            problems.extend(err);
        }
        slow_step("loading the color theme", &mut clock);
        if (first || new.workbench.icon_theme != old.workbench.icon_theme)
            && let Err(e) = coiman_core::appearance::file_icons::set_pack(new.workbench.icon_theme.trim())
        {
            problems.push(e);
        }
        theme::set_touch(match new.workbench.touch.trim() {
            "on" => true,
            "off" => false,
            _ => self.phone.android,
        });
        theme::set_chrome(theme::Chrome::from_settings(&new.workbench));
        let language = coiman_core::i18n::language();
        // Unit tests expect English, whatever the computer's language.
        if !cfg!(test) {
            coiman_core::i18n::set_language(&new.workbench.language);
            coiman_core::i18n::set_direction(&new.workbench.interface_direction);
        }
        if coiman_core::i18n::language() != language && !self.fallback_fonts.is_empty() {
            self.install_fonts(ctx);
        }
        theme::apply_style(ctx, new.workbench.ui_font_size);
        theme::set_motion(ctx, new.workbench.reduced_motion || motion::system_reduces());
        signal::set_vision(signal::Vision::from_setting(&new.workbench.color_vision));
        if first || new.workbench.zoom != old.workbench.zoom {
            self.set_zoom(ctx, new.workbench.zoom);
        }
        if first || new.editor.keyboard_mode != old.editor.keyboard_mode {
            use coiman_core::editor::vim::{Flavor, Vim};
            self.vim = match new.editor.keyboard_mode.as_str() {
                "vim" => Some(Vim::new(Flavor::Vim)),
                "helix" => Some(Vim::new(Flavor::Helix)),
                "default" => None,
                other => {
                    problems
                        .push(t!("editor.keyboard_mode: unknown mode `{other}` (default, vim, helix)", other = other));
                    None
                }
            };
            self.vim_doc = None;
        }
        self.keymap = keymap;
        self.settings_applied = true;
        if !problems.is_empty() {
            self.status = Some(t!("Settings: {problems}", problems = problems.join("; ")));
        }
    }

    /// Sets `[table] key = value` (a TOML literal) in the user settings file,
    /// keeping its comments, and applies it.
    pub(crate) fn write_user_setting(
        &mut self,
        ctx: &egui::Context,
        table: &str,
        key: &str,
        value: &str,
    ) -> Result<(), String> {
        self.change_setting(ctx, Scope::User, table, key, Some(value))
    }

    /// Sets a value (a TOML literal), or removes it to fall back on the next
    /// layer, in the settings of `scope`, and applies it.
    pub(crate) fn change_setting(
        &mut self,
        ctx: &egui::Context,
        scope: Scope,
        table: &str,
        key: &str,
        value: Option<&str>,
    ) -> Result<(), String> {
        let file = scope.file(self.explorer.root.as_deref());
        let (path, empty) = file.ok_or(t!("No config directory available"))?;
        let text = std::fs::read_to_string(&path).unwrap_or(empty);
        let updated = match value {
            Some(value) => settings::set_value_in_text(&text, table, key, value),
            None => settings::remove_value_in_text(&text, table, key),
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        coiman_core::editor::safe_save::write(&path, updated).map_err(|e| t!("Could not save settings: {e}", e = e))?;
        // An open, unmodified tab of the file would otherwise show stale text
        // (and saving it would undo the change).
        if let Some(i) = self.docs.iter().position(|d| d.path.as_deref() == Some(path.as_path()) && !d.is_dirty())
            && let Ok(fresh) = Document::open(&path)
        {
            let uid = self.docs[i].uid;
            self.docs[i] = fresh;
            self.docs[i].uid = uid;
        }
        self.reload_settings(ctx);
        Ok(())
    }

    /// Saves the background image into the user settings file and applies it.
    pub(crate) fn set_background(&mut self, ctx: &egui::Context, source: &str) {
        let value = toml::Value::String(source.to_owned()).to_string();
        if let Err(e) = self.write_user_setting(ctx, "workbench", "background_image", &value) {
            self.status = Some(e);
        }
    }

    /// Saves the picked theme into the user settings file and applies it.
    /// Saves the icon pack chosen by its label.
    pub(crate) fn set_icon_theme(&mut self, ctx: &egui::Context, label: &str) {
        let packs = coiman_core::appearance::file_icons::packs();
        let Some((id, _)) = packs.iter().find(|p| p.1 == label) else { return };
        let value = toml::Value::String(id.clone()).to_string();
        if let Err(e) = self.write_user_setting(ctx, "workbench", "icon_theme", &value) {
            self.status = Some(e);
        }
    }

    /// In the color theme picker, a theme the pointer rests on for a second is shown, without
    /// being chosen; leaving the picker without choosing brings the chosen theme back.
    pub(crate) fn preview_theme(&mut self, ctx: &egui::Context) {
        let lingering = self
            .palette
            .lingering(ctx, 0.5)
            .and_then(|(kind, label)| (kind == crate::ui::palette::PickerKind::Theme).then(|| label.to_owned()));
        if let Some(label) = lingering {
            if self.theme_preview.as_deref() != Some(label.as_str()) {
                if self.themes.is_empty() {
                    self.themes = theme::discover();
                }
                let name = self.theme_meant(ctx, &label);
                let (t, _) = theme::resolve(&name, &self.themes);
                theme::set(ctx, t);
                self.theme_preview = Some(label);
            }
        } else if self.theme_preview.is_some() && !self.palette.open {
            self.theme_preview = None;
            let name = self.theme_setting(ctx);
            let (t, _) = theme::resolve(&name, &self.themes);
            theme::set(ctx, t);
        }
    }

    pub(crate) fn set_color_theme(&mut self, ctx: &egui::Context, label: &str) {
        self.theme_preview = None;
        // Following the system is saved as no theme.
        let label = if theme::follows_system(label) { "" } else { label };
        let value = toml::Value::String(label.to_owned()).to_string();
        match self.write_user_setting(ctx, "workbench", "color_theme", &value) {
            Ok(()) if self.settings.workbench.color_theme != label => {
                self.status = Some(t!("Theme saved, but workspace settings override it").to_owned());
            }
            Ok(()) => {}
            Err(e) => self.status = Some(e),
        }
    }
}
