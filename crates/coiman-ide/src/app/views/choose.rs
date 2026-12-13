//! Choosing a file, a folder or where to save, in Coiman's own File Manager rather than the
//! system's dialog. The File Manager shows what is asked above its folders; the answer comes
//! back a frame later, and `Then` says what goes on with it. On Android a port's picker answers
//! instead, when it gave one: only it grants access to what is picked there.

use std::path::{Path, PathBuf};

use eframe::egui;

use crate::app::CodeApp;
use crate::app::views::file_manager::PickFor;
use crate::hooks::PickKind;
use crate::ui::file_dialog::FileDialog;

/// What goes on once something is chosen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Then {
    /// Git: Clone: this URL into the folder chosen.
    Clone(String),
    /// Maven: New Project: this artifactId, made in the folder chosen.
    MavenProject(String),
    /// Help: New Sample Project: this sample, made in the folder chosen.
    Sample(usize),
    /// Explorer: Add Folder to Workspace.
    WorkspaceFolder,
    /// Plugins: Install from Folder.
    PluginFolder,
    /// The New Plugin form's folder.
    NewPluginParent,
    /// Import from VS Code: a .vsix file, or an extension's folder.
    Vsix,
    VsCodeFolder,
    /// Save As for the document with this uid.
    SaveAs(u64),
    /// A class diagram's SVG, to write.
    GraphSvg(String),
    BreakpointsExport,
    BreakpointsImport,
    CoverageReport,
    Profile,
    Hex,
    Log,
    /// The window's background: a picture, or a folder of them.
    Background,
    /// A setting that is a path.
    Setting {
        scope: coiman_core::settings::Scope,
        table: &'static str,
        key: &'static str,
    },
}

/// A choice the File Manager is asked for.
#[derive(Clone, Debug)]
pub(crate) struct Choice {
    pub(crate) pick: PickKind,
    pub(crate) title: String,
    /// For a save: the file's name, which can be changed.
    pub(crate) name: String,
    /// The extensions a file must have; none: any file.
    pub(crate) extensions: Vec<String>,
    /// Under which name the folder chosen in is remembered for next time.
    pub(crate) kind: String,
    pub(crate) then: Then,
    /// The file picked whose name the save took, so it is taken once and can then be edited.
    pub(crate) named_from: Option<PathBuf>,
}

impl Choice {
    fn new(kind: &str, dialog: FileDialog, pick: PickKind, then: Then) -> Self {
        let request = dialog.into_request(pick);
        let title = request.title.unwrap_or_else(|| {
            match pick {
                PickKind::File => t!("Choose a file"),
                PickKind::Folder => t!("Choose a folder"),
                PickKind::Save => t!("Choose where to save"),
            }
            .to_owned()
        });
        let extensions =
            request.filters.into_iter().flat_map(|(_, e)| e).filter(|e| e != "*").map(|e| e.to_lowercase()).collect();
        let name = request.file_name.unwrap_or_default();
        Self { pick, title, name, extensions, kind: kind.to_owned(), then, named_from: None }
    }

    /// The file has one of the extensions asked for (any file when none was).
    pub(crate) fn fits(&self, path: &Path) -> bool {
        self.extensions.is_empty()
            || path.extension().is_some_and(|e| self.extensions.contains(&e.to_string_lossy().to_lowercase()))
    }

    /// What a file must be, to say why one doesn't fit.
    pub(crate) fn wants(&self) -> String {
        let list: Vec<String> = self.extensions.iter().map(|e| format!(".{e}")).collect();
        t!("Choose a {list} file", list = list.join(t!(" or ")))
    }
}

/// A name a file can be saved under here: not empty, not a path, nothing Windows refuses.
pub(crate) fn valid_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
}

impl CodeApp {
    /// Asks for a file, a folder or where to save (`pick`), as `dialog` describes it, then does
    /// `then` with the answer. `kind` names where the last choice was made, to start there.
    pub(crate) fn choose(&mut self, kind: &str, dialog: FileDialog, pick: PickKind, then: Then) {
        if crate::hooks::file_picker().is_some() {
            if let Some(path) = dialog.show(pick) {
                self.dialog_chose(kind, &path);
                self.file_manager.chosen.push((then, path));
            }
            return;
        }
        let choice = Choice::new(kind, dialog.clone(), pick, then);
        let start = dialog.into_request(pick).directory;
        self.file_manager.choice = Some(choice);
        self.file_manager.to_open = Some((start, Some(PickFor::Choose)));
    }

    /// A folder to choose, starting where `kind` last chose.
    pub(crate) fn choose_folder(&mut self, kind: &str, title: &str, then: Then) {
        let dialog = self.file_dialog(kind).set_title(title);
        self.choose(kind, dialog, PickKind::Folder, then);
    }

    /// What was chosen since the last frame goes on.
    pub(crate) fn pump_chosen(&mut self, ctx: &egui::Context) {
        for (then, path) in std::mem::take(&mut self.file_manager.chosen) {
            self.chosen(ctx, then, path);
        }
    }

    fn chosen(&mut self, ctx: &egui::Context, then: Then, path: PathBuf) {
        match then {
            Then::Clone(url) => self.git_clone_into(ctx, url, path),
            Then::MavenProject(artifact) => self.maven_new_in(ctx, artifact, path),
            Then::Sample(index) => self.sample_in(index, &path),
            Then::WorkspaceFolder => self.add_workspace_folder(&path),
            Then::PluginFolder => self.install_plugin_from(&path),
            Then::NewPluginParent => self.new_plugin_parent(&path),
            Then::Vsix => self.import_vsix(ctx, &path),
            Then::VsCodeFolder => self.import_extension(ctx, &path),
            Then::SaveAs(uid) => {
                if let Some(index) = self.docs.iter().position(|d| d.uid == uid) {
                    self.save_doc_to(index, path);
                } else {
                    self.status = Some(t!("Not saved: the file was closed meanwhile").to_owned());
                }
            }
            Then::GraphSvg(svg) => {
                self.status = Some(match std::fs::write(&path, svg) {
                    Ok(()) => format!("Saved {}", path.display()),
                    Err(e) => t!("Couldn't save {path}: {e}", path = path.display(), e = e),
                });
            }
            Then::BreakpointsExport => self.export_breakpoints_to(&path),
            Then::BreakpointsImport => self.import_breakpoints_from(&path),
            Then::CoverageReport => self.coverage_report_from(ctx, path),
            Then::Profile => self.open_profile_from(&path),
            Then::Hex => self.hex_open(path),
            Then::Log => self.open_log_view(ctx, &path),
            Then::Background => self.set_background(ctx, &path.to_string_lossy()),
            Then::Setting { scope, table, key } => {
                let value = toml::Value::String(path.to_string_lossy().into_owned()).to_string();
                if let Err(e) = self.change_setting(ctx, scope, table, key, Some(&value)) {
                    self.status = Some(e);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_takes_what_the_dialog_asked() {
        let dialog = FileDialog::new().set_title("Pick").set_file_name("a.svg").add_filter("SVG", &["SVG", "*"]);
        let c = Choice::new("svg", dialog, PickKind::Save, Then::GraphSvg(String::new()));
        assert_eq!((c.title.as_str(), c.name.as_str()), ("Pick", "a.svg"));
        assert_eq!(c.extensions, ["svg"], "lower case, and * means any");
        assert!(c.fits(Path::new("x.Svg")) && !c.fits(Path::new("x.png")));
        assert_eq!(c.wants(), "Choose a .svg file");
        let any = Choice::new("f", FileDialog::new(), PickKind::File, Then::Hex);
        assert!(any.fits(Path::new("anything")));
        assert_eq!(any.title, "Choose a file");
    }

    #[test]
    fn names_a_file_can_have() {
        assert!(valid_name("notes.txt") && valid_name(" a b "));
        for bad in ["", " ", "..", "a/b", "a\\b", "c:", "x?", "t\u{7}"] {
            assert!(!valid_name(bad), "{bad:?}");
        }
    }
}
