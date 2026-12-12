//! Importing themes, snippets and languages from VS Code extensions.

use std::path::Path;

use coiman_core::editor::commands::Command;
use coiman_core::extensions::vscode_compat;
use coiman_core::extensions::vscode_import::{self, Contents};

use crate::app::{CodeApp, repaint};
use crate::ui::palette::PickerKind;

const CHOOSE_VSIX: &str = tx!("Choose a .vsix file...");
const CHOOSE_FOLDER: &str = tx!("Choose an extension folder...");

impl CodeApp {
    /// Offers VS Code's installed extensions that hold data, and a file or folder.
    pub(crate) fn import_from_vscode(&mut self) {
        let found = vscode_import::installed();
        let mut labels = vec![t!(CHOOSE_VSIX).to_owned(), t!(CHOOSE_FOLDER).to_owned()];
        labels.extend(found.iter().map(|(_, c)| format!("{}: {}", c.name, c.describe())));
        self.palette.show_picker(
            PickerKind::VsCodeImport,
            labels,
            "",
            t!("Import from VS Code: themes, snippets, languages"),
        );
    }

    pub(crate) fn picked_vscode_import(&mut self, ctx: &egui::Context, label: &str) {
        match label {
            _ if label == t!(CHOOSE_VSIX) => {
                let dialog = self.file_dialog("vsix").add_filter(t!("VS Code extension"), &["vsix"]);
                let dialog = dialog.set_title(t!("Choose a VS Code extension (.vsix)"));
                self.choose("vsix", dialog, crate::hooks::PickKind::File, crate::app::views::choose::Then::Vsix);
            }
            _ if label == t!(CHOOSE_FOLDER) => {
                let title = t!("Choose a VS Code extension's folder");
                self.choose_folder("vscode_extension_folder", title, crate::app::views::choose::Then::VsCodeFolder);
            }
            _ => {
                let labels = vscode_import::installed();
                let found = labels.into_iter().find(|(_, c)| format!("{}: {}", c.name, c.describe()) == label);
                if let Some((dir, _)) = found {
                    self.import_extension(ctx, &dir);
                }
            }
        }
    }

    /// A .vsix chosen: unpacked to a folder of its own, imported, the folder removed.
    pub(crate) fn import_vsix(&mut self, ctx: &egui::Context, file: &Path) {
        {
            {
                let temp = std::env::temp_dir().join(format!("coiman-vsix-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&temp);
                let result = vscode_import::unpack_vsix(file, &temp);
                match result {
                    Ok(folder) => self.import_extension(ctx, &folder),
                    Err(why) => self.status = Some(why),
                }
                let _ = std::fs::remove_dir_all(&temp);
            }
        }
    }

    /// Extensions: VS Code Compatibility Report — every installed extension, what works
    /// here and why the rest can't, as a Markdown page.
    pub(crate) fn vscode_compatibility(&mut self, ctx: &egui::Context) {
        let Some(file) = coiman_core::settings::config_dir().map(|d| d.join("vscode-compatibility.md")) else {
            self.status = Some(t!("No config folder to write the report to").to_owned());
            return;
        };
        self.status = Some(t!("Reading VS Code's extensions...").to_owned());
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = repaint(ctx);
        std::thread::spawn(move || {
            let reports = vscode_compat::installed();
            let text = vscode_compat::markdown(&reports);
            let result = std::fs::write(&file, text).map(|()| (file, reports.len())).map_err(|e| e.to_string());
            let _ = tx.send(result);
            wake();
        });
        self.vscode_report = Some(rx);
    }

    pub(crate) fn pump_vscode_report(&mut self) {
        let Some(rx) = &self.vscode_report else { return };
        let Ok(result) = rx.try_recv() else { return };
        self.vscode_report = None;
        match result {
            Ok((_, 0)) => self.status = Some(t!("No VS Code extensions found (in ~/.vscode/extensions)").to_owned()),
            Ok((file, n)) => {
                // Read again if it was open from last time.
                if let Some(i) = self.doc_index_by_path(&file) {
                    let _ = self.docs[i].reload_from_disk();
                    self.active = i;
                } else {
                    self.open_file(&file);
                }
                if !self.md_preview.open {
                    self.toggle_markdown_preview();
                }
                self.status = Some(t!("VS Code compatibility: {count} extensions", count = n));
            }
            Err(e) => self.status = Some(t!("Couldn't write the report: {e}", e = e)),
        }
    }

    pub(crate) fn import_extension(&mut self, ctx: &egui::Context, dir: &Path) {
        let contents: Contents = match vscode_import::read(dir) {
            Ok(contents) => contents,
            Err(why) => {
                self.status = Some(why);
                return;
            }
        };
        let name = contents.name.clone();
        if !contents.is_useful() {
            // Why, from what its code needs, and what does it here instead.
            self.status = Some(match vscode_compat::examine(dir) {
                Ok(report) => report.summary(),
                Err(_) => t!("{name} has nothing to import", name = name),
            });
            return;
        }
        let (has_code, grammars) = (contents.has_code, contents.grammars);
        let report = has_code.then(|| vscode_compat::examine(dir).ok()).flatten();
        match vscode_import::install(contents) {
            Ok(done) => {
                let mut left = Vec::new();
                if grammars > 0 {
                    left.push(t!("its text colors"));
                }
                if has_code {
                    left.push(t!("its code"));
                }
                let mut left =
                    if left.is_empty() { String::new() } else { t!("; not {what}", what = left.join(t!(" or "))) };
                if let Some(
                    vscode_compat::Verdict::NeedsVsCode(Some(instead)) | vscode_compat::Verdict::BuiltIn(instead),
                ) = report.as_ref().map(|r| &r.verdict)
                {
                    left.push_str(&t!(" (here: {instead})", instead = instead));
                }
                if let Some(why) = done.skipped.first() {
                    left.push_str(&t!("; skipped {why}", why = why));
                }
                self.status = Some(t!(
                    "Imported from {name}: {themes} themes, {icon_packs} icon themes, {snippets} snippets, {languages} languages{left}",
                    name = name,
                    themes = done.themes,
                    icon_packs = done.icon_packs.len(),
                    snippets = done.snippets,
                    languages = done.languages,
                    left = left
                ));
                self.themes.clear();
                self.settings_reload = true;
                if done.themes > 0 {
                    self.run_command(ctx, Command::SelectTheme);
                } else if !done.icon_packs.is_empty() {
                    self.run_command(ctx, Command::SelectIconTheme);
                }
            }
            Err(why) => self.status = Some(t!("Couldn't import {name}: {why}", name = name, why = why)),
        }
    }
}
