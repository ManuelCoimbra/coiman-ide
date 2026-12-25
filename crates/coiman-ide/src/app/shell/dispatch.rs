//! Running commands: the command switch, keyboard shortcuts and line edits.

use crate::commands::Command;
use crate::document::Document;
use crate::edit_ops::{self, CaseTransform, Edit, Sel};
use crate::settings;
use crate::ui::editor_view::{ZoomPart, editor_id};
use crate::ui::keymap::Keymap;
use crate::ui::palette::PickerKind;
use crate::ui::theme;
use coiman_core::editor::encoding;
use egui::{Key, Modifiers};

use crate::app::lsp_extra::Hierarchy;
use crate::app::outline::FoldAction;
use crate::app::{CodeApp, PanelTab, SidebarView};
use coiman_core::editor::structure::TextObject;
use coiman_core::editor::tree_edit;

/// The widths the indentation picker offers.
const INDENT_SIZES: [usize; 3] = [2, 4, 8];

/// Clicks and turns of the wheel that run commands.
#[derive(Default)]
pub(crate) struct MouseShortcuts {
    taker: crate::ui::mouse::Taker,
    /// Commands to run, with a saved macro's name and the frames to wait first.
    waiting: Vec<(Command, Option<String>, usize)>,
}

impl CodeApp {
    /// Applies a text edit to the active document and moves its selection.
    /// Runs a line command on the active document as a small, incremental edit.
    pub(crate) fn apply_edit(&mut self, f: impl FnOnce(&str, Sel) -> Option<Edit>) {
        self.apply_line_op(false, f);
    }

    /// Like [`Self::apply_edit`], but with an empty selection the command
    /// applies to the whole document (sort, reverse, remove duplicates).
    pub(crate) fn apply_edit_whole_if_empty(&mut self, f: impl FnOnce(&str, Sel) -> Option<Edit>) {
        self.apply_line_op(true, f);
    }

    pub(crate) fn apply_line_op(&mut self, whole_if_empty: bool, f: impl FnOnce(&str, Sel) -> Option<Edit>) {
        let Some(doc) = self.docs.get_mut(self.active) else { return };
        let whole = whole_if_empty && doc.buffer.primary().is_empty();
        if doc.buffer.apply_line_op(whole, f) {
            doc.reveal = true;
        }
    }

    pub(crate) fn editor_focused(&self, ctx: &egui::Context) -> bool {
        let pane = self.active_pane();
        self.docs.get(self.active).is_some_and(|d| ctx.memory(|m| m.has_focus(editor_id(d.uid, pane))))
    }

    pub(crate) fn run_command(&mut self, ctx: &egui::Context, cmd: Command) {
        coiman_core::applog::info(&format!("command {cmd:?}"));
        let mark = self.macro_mark();
        self.run_command_now(ctx, cmd);
        self.macro_saw_command(cmd, mark);
    }

    /// Runs a command without noting it, as a macro being replayed does.
    pub(crate) fn run_command_now(&mut self, ctx: &egui::Context, cmd: Command) {
        // An extra whose pack isn't installed: say where it is.
        if let Some(id) = cmd.pack()
            && !self.settings.pack_on(id)
        {
            let name = coiman_core::packs::pack(id).map_or(id, |p| p.name);
            self.status = Some(t!("That comes with the {name} pack: install it in the Extensions view", name = name));
            self.show_extensions();
            return;
        }
        // A side view asked for on the Welcome page shows there.
        if matches!(
            cmd,
            Command::ShowSourceControl | Command::ShowTesting | Command::ShowDebug | Command::ShowExtensions
        ) {
            self.welcome_sidebar = true;
        }
        match cmd {
            Command::OpenLog | Command::OpenCrashLog => {
                let Some(dir) = coiman_core::applog::dir() else { return };
                let path = if cmd == Command::OpenLog {
                    coiman_core::applog::log_path(&dir)
                } else {
                    coiman_core::applog::crash_path(&dir)
                };
                if path.exists() {
                    self.open_file(&path);
                } else {
                    self.status = Some(t!("Nothing has been written there yet: no crash so far").to_owned());
                }
            }
            Command::CommandPalette => self.open_palette(">"),
            Command::QuickOpen => self.open_palette(""),
            Command::SearchEverywhere => self.open_everywhere(),
            Command::NewFile => self.new_file(),
            // Coiman's own File Manager chooses, not the system's dialog. On Android the port's
            // picker (the system's) chooses when it gave one: only it grants access to the
            // folders and files picked.
            Command::OpenFile if !android_picker() => {
                self.pick_with_file_manager(crate::app::views::file_manager::PickFor::Files)
            }
            Command::OpenFolder if !android_picker() => {
                self.pick_with_file_manager(crate::app::views::file_manager::PickFor::Folder)
            }
            Command::OpenFile => {
                if let Some(path) = self.file_dialog("open_file").pick_file() {
                    self.dialog_chose("open_file", &path);
                    self.open_file(&path);
                }
            }
            Command::OpenFolder => {
                if let Some(path) = self.file_dialog("open_folder").pick_folder() {
                    self.dialog_chose("open_folder", &path);
                    self.open_folder(path);
                }
            }
            Command::GitClone | Command::GitInit | Command::GitSetAuthor | Command::GitPublishGitHub => {
                self.git_setup_command(ctx, cmd);
            }
            Command::ExplorerFind => {
                self.sidebar_visible = true;
                self.sidebar_view = SidebarView::Explorer;
                self.explorer.open_filter();
            }
            Command::Save => {
                // A project's own formatter owns its files: run it from the project
                // or its VS Code extension instead of asking the language server.
                let owner = self.settings.editor.format_on_save.then(|| self.formatter_owner()).flatten();
                if self.settings.editor.format_on_save && owner.is_some() && self.format_web_document(self.active, true)
                {
                    return;
                }
                // Format first if asked to; the save happens when formatting is done.
                if !(self.settings.editor.format_on_save
                    && owner.is_none()
                    && self.request_format(ctx, self.active, true))
                {
                    self.save_doc(self.active);
                    if let Some(owner) = owner {
                        self.status =
                            Some(t!("Saved without formatting: this project formats with {owner}", owner = owner));
                    }
                }
            }
            Command::SaveAs => {
                self.save_doc_as(self.active);
            }
            Command::SaveAll => {
                for i in 0..self.docs.len() {
                    if self.docs[i].is_dirty() {
                        self.save_doc(i);
                    }
                }
            }
            Command::CloseTab => {
                if !self.close_shown_view_tab() {
                    self.request_close_tab(self.active);
                }
            }
            Command::ToggleSidebar => {
                // On the Welcome page a hidden panel shows; elsewhere it toggles.
                if self.sidebar_visible && !self.sidebar_shown() {
                    self.welcome_sidebar = true;
                } else {
                    self.sidebar_visible = !self.sidebar_visible;
                    self.welcome_sidebar = self.sidebar_visible;
                }
            }
            Command::ToggleTerminal => {
                if self.terminal.detached {
                    self.terminal.focus_requested = true;
                } else {
                    self.toggle_panel(PanelTab::Terminal);
                    self.terminal.focus_requested = self.panel_visible;
                }
                if self.panel_visible && self.panel_tab == PanelTab::Terminal && self.terminal.is_empty() {
                    self.new_terminal(ctx);
                }
            }
            Command::NewTerminal => self.new_terminal(ctx),
            Command::SplitTerminal => self.split_terminal(ctx),
            Command::NewTerminalWithProfile => {
                let names = self.terminal.profiles.iter().map(|p| p.name.clone()).collect();
                self.palette.show_picker(PickerKind::TerminalProfile, names, "", t!("Select a terminal profile"));
            }
            Command::ShowMcpServers => self.show_mcp(),
            Command::KillTerminal => self.terminal.kill_active(),
            Command::ClearTerminal => self.terminal.clear_active(),
            Command::DetachTerminal => {
                if self.terminal.is_empty() {
                    self.new_terminal(ctx);
                }
                self.terminal.detached = true;
                self.terminal.focus_requested = true;
                if self.panel_tab == PanelTab::Terminal {
                    self.panel_visible = false;
                }
            }
            Command::ShowProblems => self.toggle_panel(PanelTab::Problems),
            Command::TriggerSuggest => self.request_completion(None),
            Command::ShowHover => self.show_hover_at_cursor(),
            Command::GoToDefinition => self.request_locations("textDocument/definition", t!("Definitions"), None),
            Command::GoToTypeDefinition => {
                self.request_locations("textDocument/typeDefinition", t!("Type Definitions"), None)
            }
            Command::GoToWorkspaceSymbol => self.open_palette("#"),
            Command::TriggerSignatureHelp => self.request_signature(),
            Command::GoToImplementation => {
                self.request_locations("textDocument/implementation", t!("Implementations"), None);
            }
            Command::FindReferences => self.request_locations("textDocument/references", t!("References"), None),
            Command::ShowIncomingCalls => self.request_hierarchy(Hierarchy::IncomingCalls),
            Command::ShowOutgoingCalls => self.request_hierarchy(Hierarchy::OutgoingCalls),
            Command::ShowSupertypes => self.request_hierarchy(Hierarchy::Supertypes),
            Command::ShowSubtypes => self.request_hierarchy(Hierarchy::Subtypes),
            Command::ShowCodeLens => self.show_code_lens(),
            Command::RenameSymbol => self.start_rename(),
            Command::QuickFix => self.request_code_actions(),
            Command::FormatDocument => {
                if !self.format_web_document(self.active, false)
                    && !self.request_format(ctx, self.active, false)
                    && !self.format_json_active()
                {
                    self.status = Some(t!("No formatter available for this file").to_owned());
                }
            }
            Command::NextProblem | Command::PreviousProblem => self.next_problem(cmd == Command::NextProblem),
            Command::ShowSourceControl => self.show_source_control(),
            Command::LocalHistory => self.history_picker(ctx),
            Command::StartDebugging => self.start_debugging(ctx),
            Command::StopDebugging => self.debug_stop(),
            Command::RestartDebugging => self.debug_restart(ctx),
            Command::StepOver => self.debug_step("next"),
            Command::StepInto => self.debug_step("stepIn"),
            Command::StepOut => self.debug_step("stepOut"),
            Command::PauseDebugging => self.debug_pause(),
            Command::ToggleBreakpoint => self.toggle_breakpoint_at_cursor(),
            Command::ConditionalBreakpoint => self.edit_breakpoint(false),
            Command::AddLogpoint => self.edit_breakpoint(true),
            Command::AttachToProcess => self.attach_to_process(ctx),
            Command::ExportBreakpoints => self.export_breakpoints(),
            Command::ImportBreakpoints => self.import_breakpoints(),
            Command::ShowDebug => {
                self.sidebar_visible = true;
                self.sidebar_view = SidebarView::Debug;
            }
            Command::ShowDebugConsole => self.toggle_panel(PanelTab::DebugConsole),
            Command::ManageWorkspaceTrust => self.toggle_workspace_trust(ctx),
            Command::ShowExtensions => self.show_extensions(),
            Command::CheckPluginUpdates => self.check_registry(ctx),
            Command::InstallPluginFromFolder => self.install_plugin_from_folder(ctx),
            Command::NewPlugin => self.show_new_plugin(),
            Command::StartPluginDevMode => self.start_plugin_dev(ctx),
            Command::StopPluginDevMode => self.stop_plugin_dev(),
            Command::DebugTestAtCursor => match self.test_item_at_cursor() {
                Some((target, item)) => self.debug_test(ctx, target, item),
                None => self.status = Some(t!("No test at the cursor").to_owned()),
            },
            Command::ToggleVimMode => {
                let next = if self.settings.editor.keyboard_mode == "vim" { "default" } else { "vim" };
                match self.write_user_setting(ctx, "editor", "keyboard_mode", &format!("\"{next}\"")) {
                    Ok(()) => self.status = Some(t!("Keyboard mode: {mode}", mode = next)),
                    Err(e) => self.status = Some(e),
                }
            }
            Command::ShowTimeline => {
                self.sidebar_visible = true;
                self.sidebar_view = SidebarView::Explorer;
                self.timeline_open = true;
            }
            Command::Fold => self.fold_command(FoldAction::Fold),
            Command::Unfold => self.fold_command(FoldAction::Unfold),
            Command::ToggleFold => self.fold_command(FoldAction::Toggle),
            Command::FoldAll => self.fold_command(FoldAction::FoldAll),
            Command::UnfoldAll => self.fold_command(FoldAction::UnfoldAll),
            Command::GoToSymbol => self.go_to_symbol(),
            Command::ExpandSelection => self.expand_selection(),
            Command::ShrinkSelection => self.shrink_selection(),
            Command::SelectFunction => self.select_text_object(TextObject::Function),
            Command::SelectFunctionBody => self.select_text_object(TextObject::FunctionBody),
            Command::SelectType => self.select_text_object(TextObject::Type),
            Command::SelectArgument => self.select_text_object(TextObject::Argument),
            Command::SelectComment => self.select_text_object(TextObject::Comment),
            Command::NextFunction | Command::PreviousFunction => self.adjacent_function(cmd == Command::NextFunction),
            Command::RunWithoutDebugging => self.run_selected_config(ctx),
            Command::RunProgram => self.run_program(ctx),
            Command::RunCurrentFile => self.run_current_file(ctx),
            Command::PreviewFontFamily => self.preview_font_at_cursor(ctx),
            Command::SelectRunConfig => self.select_run_config(ctx),
            Command::ChooseRunTarget => self.choose_run_target(),
            Command::OpenLivePreview => self.open_live_preview(ctx),
            Command::OpenPagePreview => self.open_page_preview(ctx),
            Command::ShowLanguageDoctor => self.show_doctor(ctx),
            Command::SetUpLanguages => self.show_setup_page(ctx),
            Command::SendToRepl => self.send_to_repl(ctx),
            Command::ChoosePython => self.choose_python(),
            Command::OpenLanguagesFile => self.open_languages_file(),
            Command::StopLivePreview => self.stop_live_preview(),
            Command::ConstantPreview => self.toggle_constant_preview(ctx),
            Command::OpenRunConfigs => self.open_run_configs(),
            Command::ShowTesting => self.show_testing(ctx),
            Command::TestAtCursor => self.test_at_cursor(ctx),
            Command::TestCurrentFile => {
                // Cargo's own view knows Rust's; the rest run in a terminal.
                let doc = self.docs.get(self.active);
                let other = doc.and_then(|d| d.path.clone().filter(|_| d.extension() != "rs").map(|p| (p, d.text())));
                let plan = other.and_then(|(file, text)| {
                    coiman_core::launch::run::tests_of(&file, &text, self.explorer.root.as_deref())
                });
                match plan {
                    Some(plan) => {
                        for i in 0..self.docs.len() {
                            if self.docs[i].is_dirty() && self.docs[i].path.is_some() {
                                self.save_doc(i);
                            }
                        }
                        self.start_run(ctx, &plan);
                    }
                    None => {
                        // Java, Kotlin and C# go through their build tool's runner, by class.
                        let file = self
                            .docs
                            .get(self.active)
                            .and_then(|d| d.path.clone())
                            .filter(|p| p.extension().is_some_and(|e| e != "rs"));
                        if !file.is_some_and(|f| self.run_file_tests(ctx, &f)) {
                            self.test_current_file(ctx);
                        }
                    }
                }
            }
            Command::TestAll => self.test_all(ctx),
            Command::CancelTests => self.cancel_job(),
            Command::CargoCheck => self.run_cargo_check(ctx, "check"),
            Command::MavenRunGoal => self.maven_goal_picker(None),
            Command::MavenCustomGoal => self.maven_custom_goal(None),
            Command::MavenEffectivePom => self.maven_effective_pom(ctx, None),
            Command::MavenAddDependency => self.maven_add_dependency(None),
            Command::MavenResolveDependencies => self.maven_resolve(ctx, None),
            Command::MavenNewProject => self.maven_new_project(),
            Command::MavenRefresh => self.maven_refresh(ctx),
            Command::ShowMaven => self.show_maven(),
            Command::CargoClippy => self.run_cargo_check(ctx, "clippy"),
            Command::ShowOutput => self.toggle_panel(PanelTab::Output),
            Command::GitCommit => self.git_commit(ctx),
            Command::GitRefresh => self.git_refresh_soon(ctx, 0.0),
            Command::GitCheckout => self.git_checkout(ctx),
            Command::GitCreateBranch => {
                self.palette.show_input(
                    crate::ui::palette::InputKind::NewBranch,
                    "",
                    t!("New branch name, then Enter"),
                );
            }
            Command::GitStageHunk => self.hunk_at_cursor(ctx, true),
            Command::GitRevertHunk => self.hunk_at_cursor(ctx, false),
            Command::GitOpenChanges => {
                if let Some(path) = self.docs.get(self.active).and_then(|d| d.path.clone()) {
                    self.open_diff(ctx, &path, false);
                }
            }
            Command::NextChange | Command::PreviousChange => self.next_change(cmd == Command::NextChange),
            Command::ToggleBlame => {
                let on = !self.settings.git.blame_inline;
                if let Err(e) = self.write_user_setting(ctx, "git", "blame_inline", if on { "true" } else { "false" }) {
                    self.status = Some(e);
                }
            }
            Command::RestartLanguageServer => {
                self.restart_lsp();
                self.status = Some(t!("Restarting language servers…").to_owned());
            }
            Command::ToggleSidebarPosition
            | Command::PanelBottom
            | Command::PanelRight
            | Command::PanelFloat
            | Command::ResetLayout => self.layout_command(cmd),
            Command::OpenFileManager => self.open_file_manager(None),
            Command::ShowExplorer => {
                self.welcome_sidebar = true;
                self.sidebar_visible = true;
                self.sidebar_view = SidebarView::Explorer;
            }
            Command::ShowAgents => {
                if self.agents_available() {
                    self.agents.toggle();
                } else if !self.settings.workbench.agents_enabled {
                    self.status = Some(t!("The Agents window is hidden in Settings").to_owned());
                } else {
                    self.status = Some(t!("Agents needs the Agents pack, from the Extensions view").to_owned());
                }
            }
            Command::ShowSearch => {
                self.welcome_sidebar = true;
                self.sidebar_visible = true;
                self.sidebar_view = SidebarView::Search;
                self.search.focus_requested = true;
            }
            Command::FindInDocumentation => {
                self.welcome_sidebar = true;
                self.sidebar_visible = true;
                self.sidebar_view = SidebarView::Search;
                self.search.query.docs_only = true;
                self.search.focus_requested = true;
            }
            Command::ReplaceInFiles => {
                // From Search Everywhere, what was typed comes along.
                let typed = self.palette.take_everywhere_query();
                self.welcome_sidebar = true;
                self.sidebar_visible = true;
                self.sidebar_view = SidebarView::Search;
                self.search.open_replace(typed);
            }
            Command::Find => {
                self.find.open = true;
                self.find.focus_requested = true;
            }
            Command::Replace => {
                self.find.open = true;
                self.find.show_replace = true;
                self.find.focus_requested = true;
            }
            Command::GoToLine => self.palette.show_with(":"),
            Command::ZoomIn => self.change_zoom(ctx, self.zoom + crate::app::window::ZOOM_STEP),
            Command::ZoomOut => self.change_zoom(ctx, self.zoom - crate::app::window::ZOOM_STEP),
            Command::ResetZoom => self.change_zoom(ctx, coiman_core::settings::DEFAULT_ZOOM),
            Command::CodeZoomIn => self.change_font_zoom(ctx, ZoomPart::Code, self.font_size + 1.0),
            Command::CodeZoomOut => self.change_font_zoom(ctx, ZoomPart::Code, self.font_size - 1.0),
            Command::ResetCodeZoom => {
                let size = coiman_core::settings::EditorSettings::default().font_size;
                self.change_font_zoom(ctx, ZoomPart::Code, size);
            }
            Command::RefreshExplorer => {
                self.explorer.refresh();
                self.finder.mark_stale();
            }
            Command::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),

            Command::ToggleLineComment => {
                let ext = self.docs.get(self.active).map(Document::extension).unwrap_or_default();
                match edit_ops::comment_token(&ext) {
                    Some(token) => self.apply_edit(|t, s| Some(edit_ops::toggle_line_comment(t, s, token))),
                    None => self.status = Some(t!("No line comment syntax for this language").to_owned()),
                }
            }
            Command::MoveLinesUp => self.apply_edit(|t, s| edit_ops::move_lines(t, s, false)),
            Command::MoveLinesDown => self.apply_edit(|t, s| edit_ops::move_lines(t, s, true)),
            Command::CopyLinesUp => self.apply_edit(|t, s| Some(edit_ops::copy_lines(t, s, false))),
            Command::CopyLinesDown => self.apply_edit(|t, s| Some(edit_ops::copy_lines(t, s, true))),
            Command::DeleteLines => self.apply_edit(|t, s| Some(edit_ops::delete_lines(t, s))),
            Command::IndentLines | Command::OutdentLines => {
                let unit = self.docs.get(self.active).map(|d| d.buffer.indent.unit()).unwrap_or_default();
                let outdent = cmd == Command::OutdentLines;
                self.apply_edit(|t, s| Some(edit_ops::indent_lines(t, s, outdent, &unit)));
            }
            Command::SelectNextOccurrence => {
                if let Some(doc) = self.active_doc() {
                    doc.buffer.add_next_occurrence();
                    doc.reveal = true;
                }
            }
            Command::SelectAllOccurrences => {
                if let Some(doc) = self.active_doc() {
                    doc.buffer.select_all_occurrences();
                }
            }
            Command::AddCursorAbove | Command::AddCursorBelow => {
                if let Some(doc) = self.active_doc() {
                    doc.buffer.add_cursor_vertical(cmd == Command::AddCursorBelow);
                    doc.reveal = true;
                }
            }
            Command::ExplorerOpen => self.explorer.open_keyboard_row(true),
            Command::ExplorerOpenPreserveFocus => self.explorer.open_keyboard_row(false),
            Command::ExplorerRename => self.explorer.rename_picked(),
            Command::ExplorerDelete => self.explorer.delete_picked(false),
            Command::ExplorerDeletePermanently => self.explorer.delete_picked(true),
            Command::ExplorerCopy => self.explorer.copy_picked(false),
            Command::ExplorerCut => self.explorer.copy_picked(true),
            Command::ExplorerPaste => self.explorer.paste_here(),
            Command::ExplorerCopyPath => self.explorer.copy_paths(ctx, false),
            Command::ExplorerCopyRelativePath => self.explorer.copy_paths(ctx, true),
            Command::RevealInSystem => {
                let picked = self.explorer.picked_path().filter(|_| crate::ui::explorer::Explorer::has_focus(ctx));
                let open = self.docs.get(self.active).and_then(|d| d.path.clone());
                match picked.or(open) {
                    Some(path) => self.reveal_in_file_manager(&path),
                    None => self.status = Some(t!("Open or pick a file first").to_owned()),
                }
            }
            Command::ExplorerSelectAll => self.explorer.select_all(),
            Command::UndoFileOperation => self.undo_file_operation(ctx, false),
            Command::RedoFileOperation => self.undo_file_operation(ctx, true),
            Command::ShowCanRun => self.show_can_run(ctx),
            Command::JumpToBracket => {
                // Jump to the partner of the bracket next to the cursor.
                if let Some(doc) = self.active_doc() {
                    let head = doc.buffer.primary().head;
                    if let Some((open, close)) = doc.matching_bracket(head, 1_000_000) {
                        let target = if head == open || head == open + 1 { close } else { open };
                        doc.select(target, target);
                    }
                }
            }
            Command::JoinLines => self.apply_edit(edit_ops::join_lines),
            Command::DuplicateSelection => self.apply_edit(|t, s| Some(edit_ops::duplicate_selection(t, s))),
            Command::SortLinesAscending => {
                self.apply_edit_whole_if_empty(|t, s| Some(edit_ops::sort_lines(t, s, false)))
            }
            Command::SortLinesDescending => {
                self.apply_edit_whole_if_empty(|t, s| Some(edit_ops::sort_lines(t, s, true)))
            }
            Command::RemoveDuplicateLines => {
                self.apply_edit_whole_if_empty(|t, s| Some(edit_ops::remove_duplicate_lines(t, s)))
            }
            Command::ReverseLines => self.apply_edit_whole_if_empty(|t, s| Some(edit_ops::reverse_lines(t, s))),
            Command::TransformToUppercase => {
                self.apply_edit(|t, s| Some(edit_ops::transform_case(t, s, CaseTransform::Upper)));
            }
            Command::TransformToLowercase => {
                self.apply_edit(|t, s| Some(edit_ops::transform_case(t, s, CaseTransform::Lower)));
            }
            Command::TransformToTitlecase => {
                self.apply_edit(|t, s| Some(edit_ops::transform_case(t, s, CaseTransform::Title)));
            }

            Command::ToggleWordWrap => self.word_wrap = !self.word_wrap,
            Command::ToggleMaximizedPanel => {
                self.toggle_panel_maximized();
                self.panel_visible = true;
            }
            Command::ToggleSpelling => {
                let on = if self.settings.editor.spelling { "false" } else { "true" };
                if let Err(e) = self.change_setting(ctx, settings::Scope::User, "editor", "spelling", Some(on)) {
                    self.status = Some(e);
                }
            }
            Command::AddWordToDictionary => self.add_word_at_cursor(false),
            Command::AddWordToFolderDictionary => self.add_word_at_cursor(true),
            Command::ToggleMinimap => {
                let on = if self.settings.editor.minimap { "false" } else { "true" };
                if let Err(e) = self.change_setting(ctx, settings::Scope::User, "editor", "minimap", Some(on)) {
                    self.status = Some(e);
                }
            }
            Command::ToggleZenMode => {
                self.zen_mode = !self.zen_mode;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen_mode));
            }
            Command::NextEditor | Command::PreviousEditor => {
                let n = self.docs.len();
                if n > 0 {
                    let step = if cmd == Command::NextEditor { 1 } else { n - 1 };
                    self.active = (self.active + step) % n;
                    self.docs[self.active].request_focus = true;
                }
            }
            Command::OpenUserSettings => self.open_settings(settings::Scope::User),
            Command::OpenSettingsFile => {
                self.open_config_file(settings::user_settings_path(), settings::default_file_contents());
            }
            Command::OpenWorkspaceSettings | Command::OpenOwnFolderSettings => {
                if self.explorer.root.is_some() {
                    let own = cmd == Command::OpenOwnFolderSettings;
                    self.open_settings(if own { settings::Scope::OwnForFolder } else { settings::Scope::Folder });
                } else {
                    self.status = Some(t!("Open a folder to use workspace settings").to_owned());
                }
            }
            Command::OpenKeybindings => self.keys_ui.open = true,
            Command::OpenKeybindingsFile => {
                let contents = Keymap::defaults().default_file_contents();
                self.open_config_file(settings::user_keybindings_path(), contents);
            }
            Command::SelectTheme => {
                if self.themes.is_empty() {
                    self.themes = theme::discover();
                }
                let mut labels: Vec<String> = self.themes.iter().map(|t| t.label.clone()).collect();
                for (i, name) in theme::built_in_names().into_iter().enumerate() {
                    if !labels.iter().any(|l| l == name) {
                        labels.insert(i, name.to_owned());
                    }
                }
                labels.insert(0, theme::FOLLOW_SYSTEM.to_owned());
                let mut current = self.settings.workbench.color_theme.clone();
                if theme::follows_system(&current) {
                    current = theme::FOLLOW_SYSTEM.to_owned();
                }
                self.palette.show_picker(PickerKind::Theme, labels, &current, t!("Select Color Theme"));
            }
            Command::BrowseOpenVsxThemes => self.show_open_vsx(),
            Command::SelectIconTheme => {
                let packs = coiman_core::appearance::file_icons::packs();
                let current = packs
                    .iter()
                    .find(|p| p.0 == coiman_core::appearance::file_icons::current_pack())
                    .map(|p| p.1.clone())
                    .unwrap_or_default();
                let labels = packs.into_iter().map(|p| p.1).collect();
                self.palette.show_picker(PickerKind::IconTheme, labels, &current, t!("Select File Icon Theme"));
            }
            Command::NextHiddenCharacter => self.next_hidden_char(),
            Command::ShowLanguageServers => self.show_lsp_room(),
            Command::SessionStatistics => self.show_session_statistics(),
            Command::ShowFunctionFlow => self.show_function_flow(),
            Command::ShowActivityDiagram => self.show_activity_diagram(),
            Command::ShowSequenceDiagram => self.show_sequence_diagram(ctx),
            Command::ShowDataFlow => self.show_data_flow(),
            Command::ShowRunHistory => self.show_run_history(),
            Command::ReviewSnapshots => self.show_snapshots(),
            Command::GitPush => self.git_remote(ctx, Command::GitPush),
            Command::GitPull => self.git_remote(ctx, Command::GitPull),
            Command::GitFetch => self.git_remote(ctx, Command::GitFetch),
            Command::GitStash => self.git_stash(ctx),
            Command::GitShowHistory => self.git_show_history(),
            Command::GitResolveConflicts => self.show_merge_conflicts(),
            Command::MarkdownPreview => self.toggle_markdown_preview(),
            Command::ToggleSvgPreview => self.toggle_svg_preview(),
            Command::ImportFromVsCode => self.import_from_vscode(),
            Command::VsCodeCompatibility => self.vscode_compatibility(ctx),
            Command::TakeTour => self.start_tour(),
            Command::NewSampleProject => self.new_sample_project(),
            Command::ChooseBackgroundImage => {
                let filter = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];
                let dialog = self.file_dialog("background_picture").add_filter(t!("Pictures"), &filter);
                let dialog = dialog.set_title(t!("Choose a picture for the background"));
                let then = crate::app::views::choose::Then::Background;
                self.choose("background_picture", dialog, crate::hooks::PickKind::File, then);
            }
            Command::ChooseBackgroundFolder => {
                let title = t!("Choose a folder of pictures for the background");
                self.choose_folder("background_folder", title, crate::app::views::choose::Then::Background);
            }
            Command::ClearBackground => self.set_background(ctx, ""),
            Command::ToggleDataTree => self.data_tree.open = !self.data_tree.open,
            Command::EmmetExpand => {
                self.expand_emmet(false);
            }
            Command::PickColor => self.pick_color(),
            Command::ShowLive => self.show_live(),
            Command::CursorInfoBeside => self.at_cursor_toggle_beside(),
            Command::TreeSlurp => self.tree_move(tree_edit::Move::SlurpForward),
            Command::TreeSlurpBack => self.tree_move(tree_edit::Move::SlurpBackward),
            Command::TreeBarf => self.tree_move(tree_edit::Move::BarfForward),
            Command::TreeBarfBack => self.tree_move(tree_edit::Move::BarfBackward),
            Command::TreeRaise => self.tree_move(tree_edit::Move::Raise),
            Command::TreeSplice => self.tree_move(tree_edit::Move::Splice),
            Command::TreeWrapParens => self.tree_wrap("(", ")"),
            Command::TreeWrapBrackets => self.tree_wrap("[", "]"),
            Command::TreeWrapBraces => self.tree_wrap("{", "}"),
            Command::ShowTreeSearch => self.show_tree_search(),
            Command::CheckEveryFile => {
                self.check_every_file(ctx);
                self.panel_visible = true;
                self.panel_tab = PanelTab::Problems;
            }
            Command::RulesCheckProject => self.rules_check_project(ctx),
            Command::RulesFixFile => self.rules_fix_file(),
            Command::RulesFixHere => self.rules_fix_here(),
            Command::ReplRestart => self.restart_repl(),
            Command::ShowCursorInfo => self.show_at_cursor(),
            Command::CursorInfoPause => self.at_cursor_toggle_pause(),
            Command::CursorInfoPin => self.at_cursor_pin(),
            Command::LiveLoadFile => self.live_load_file(),
            Command::ToggleCoverage => self.toggle_coverage(),
            Command::ShowCoverage => self.show_coverage_panel(),
            Command::LoadCoverage => self.pick_coverage_report(ctx),
            Command::ProfileFile => self.profile_current_file(ctx),
            Command::OpenProfile => self.open_profile_file(),
            Command::OpenHexView => self.hex_command(),
            Command::ShowMemory => self.show_memory(None),
            Command::ShowDisassembly => self.show_disassembly(),
            Command::OpenLogView => self.log_view_command(ctx),
            Command::ShowLogView => self.show_log_view(),
            Command::ToggleTableView => self.toggle_table_view(),
            Command::InsertSymbol => self.pick_glyph(),
            Command::InsertEmoji => self.pick_emoji(),
            Command::GoToInclude => self.open_include(),
            Command::AnalyzeStackTrace => self.analyze_stack_trace(),
            Command::ShowCompileInfo => self.show_compile_info(),
            Command::SwitchHeaderSource => self.switch_header_source(),
            Command::ToggleBookmark => self.toggle_bookmark(),
            Command::NextBookmark => self.next_bookmark(true),
            Command::PreviousBookmark => self.next_bookmark(false),
            Command::ListBookmarks => self.list_bookmarks(),
            Command::ShowDbgOutput => self.toggle_panel(PanelTab::Prints),
            Command::RemoveDbgFromFile => self.remove_dbg_here(),
            Command::RemoveDbgFromWorkspace => self.plan_remove_dbg(),
            Command::MacroStart => self.macro_start(),
            Command::MacroStop => self.macro_stop(),
            Command::MacroReplay => self.macro_replay(ctx, coiman_core::editor::macros::Times::Count(1)),
            Command::MacroReplayMany => self.macro_ask_times(),
            Command::MacroSave => self.macro_ask_name(),
            Command::MacroRunSaved => self.macro_pick_saved(),
            Command::MacroEditSaved => self.macro_edit_saved(),
            Command::InsertSnippet => self.pick_snippet(),
            Command::ManageSnippets => self.snippets_ui.show(),
            Command::TerminalFind => {
                if self.terminal.is_empty() {
                    self.status = Some(t!("No terminal is running").to_owned());
                } else {
                    self.panel_visible = true;
                    self.panel_tab = PanelTab::Terminal;
                    self.terminal.open_search();
                }
            }
            Command::SplitEditor => self.split_editor(),
            Command::CloseSplit => self.close_split(),
            Command::ToggleSplitLayout => self.toggle_split_layout(),
            Command::FocusFirstPane => self.focus_pane(false),
            Command::FocusSecondPane => self.focus_pane(true),
            Command::ChangeIndentation => {
                if let Some(doc) = self.docs.get(self.active) {
                    let indent = doc.buffer.indent;
                    let current = if indent.use_tabs {
                        t!("Tab characters").to_owned()
                    } else {
                        t!("Spaces: {size}", size = indent.size)
                    };
                    let mut items = INDENT_SIZES.map(|size| t!("Spaces: {size}", size = size)).to_vec();
                    items.extend([t!("Tab characters").to_owned(), t!("Detect from Content").to_owned()]);
                    self.palette.show_picker(PickerKind::Indentation, items, &current, t!("Select Indentation"));
                }
            }
            Command::OpenRecent => self.show_recent(),
            Command::ClearRecentlyOpened => self.ask_clear_recent(),
            Command::RemoveMissingRecent => self.remove_missing_recent(),
            Command::ChangeLineEnding => {
                if let Some(doc) = self.docs.get(self.active) {
                    let current = doc.line_ending();
                    let items = vec!["LF".to_owned(), "CRLF".to_owned()];
                    self.palette.show_picker(PickerKind::LineEnding, items, current, t!("Select End of Line Sequence"));
                }
            }
            Command::ChangeEncoding => {
                if let Some(doc) = self.docs.get(self.active) {
                    if doc.path.is_some() {
                        let items = vec![t!("Reopen with Encoding").to_owned(), t!("Save with Encoding").to_owned()];
                        self.palette.show_picker(PickerKind::EncodingAction, items, "", t!("Select Action"));
                    } else {
                        self.pick_encoding(PickerKind::SaveWithEncoding);
                    }
                }
            }
            Command::ShowUndoTree => self.show_undo_tree(),
            Command::EarlierText | Command::LaterText => self.go_in_time(cmd == Command::LaterText),
            Command::TabGroupNew
            | Command::TabGroupAdd
            | Command::TabGroupLeave
            | Command::TabGroupRename
            | Command::TabGroupFold
            | Command::TabGroupUngroup
            | Command::TabGroupClose => self.tab_group_command_in_front(ctx, cmd),
            Command::ReopenClosedEditor => {
                if let Some(path) = self.closed_editors.pop() {
                    self.open_file(&path);
                }
            }
        }
    }

    /// Carries out what a Vim command line asked for.
    pub(crate) fn vim_effect(&mut self, ctx: &egui::Context, effect: coiman_core::editor::vim::Effect) {
        use coiman_core::editor::vim::Effect;
        match effect {
            Effect::Save => self.run_command(ctx, Command::Save),
            Effect::Quit { force: true } => self.close_tab(self.active),
            Effect::Quit { force: false } => self.request_close_tab(self.active),
            Effect::SaveQuit => {
                if self.save_doc(self.active) {
                    self.close_tab(self.active);
                }
            }
            Effect::Clipboard(text) => ctx.copy_text(text),
        }
    }

    /// Starts a terminal with the configured shell and shows it.
    pub(crate) fn new_terminal(&mut self, ctx: &egui::Context) {
        let shell = self.settings.terminal.shell.clone();
        self.new_terminal_with(ctx, &shell, None);
    }

    /// Starts the shells of the last session again, in their folders, without showing the
    /// panel for them.
    pub(crate) fn restore_terminals(&mut self, ctx: &egui::Context) {
        let Some(saved) = self.terminals_to_restore.take() else { return };
        if !self.settings.terminal.restore || saved.shells.is_empty() {
            return;
        }
        let (scrollback, env) = (self.settings.terminal.scrollback, self.environment_variables());
        let mut started = 0;
        for shell in &saved.shells {
            let cwd = if shell.cwd.is_dir() { shell.cwd.clone() } else { std::env::current_dir().unwrap_or_default() };
            // Android's own shell is only for an app with no Linux system: one that has got it since
            // starts that one's.
            let old = cfg!(target_os = "android")
                && ["/system/bin/sh", "/bin/sh"].contains(&shell.command.as_str())
                && shell.title.is_none();
            let command = if old { "" } else { shell.command.as_str() };
            match self.terminal.new_tab_in(ctx, command, &env, scrollback, shell.title.clone(), &cwd) {
                Ok(()) => started += 1,
                Err(e) => coiman_core::applog::warn(&format!("couldn't start terminal `{}` again: {e}", shell.command)),
            }
        }
        if started == saved.shells.len() {
            self.terminal.arrange(saved.active, saved.split);
        }
        self.terminal.focus_requested = false;
    }

    /// A second terminal beside the active one, or one terminal again.
    pub(crate) fn split_terminal(&mut self, ctx: &egui::Context) {
        if self.terminal.is_split() {
            self.terminal.unsplit();
            return;
        }
        let before = if self.terminal.is_empty() { None } else { Some(self.terminal.active_index()) };
        self.new_terminal(ctx);
        if let Some(before) = before {
            self.terminal.split_with_previous(before);
        }
    }

    /// A new terminal running `shell` (empty: the default), named `title` when given.
    pub(crate) fn new_terminal_with(&mut self, ctx: &egui::Context, shell: &str, title: Option<String>) {
        let scrollback = self.settings.terminal.scrollback;
        let env = self.environment_variables();
        match self.terminal.new_tab(ctx, shell, &env, scrollback, title) {
            Ok(()) => {
                if !self.terminal.detached {
                    self.panel_visible = true;
                    self.panel_tab = PanelTab::Terminal;
                }
            }
            Err(e) => self.status = Some(t!("Terminal: {e}", e = e)),
        }
    }

    /// Shows the bottom panel on `tab`, or hides it if it already shows `tab`.
    fn toggle_panel(&mut self, tab: PanelTab) {
        if self.panel_visible && self.panel_tab == tab {
            self.panel_visible = false;
        } else {
            self.panel_visible = true;
            self.panel_tab = tab;
        }
    }

    fn open_everywhere(&mut self) {
        self.finder.refresh_if_stale();
        self.palette.show_everywhere(self.explorer.root.clone(), crate::app::settings_ui::searchable());
    }

    pub(crate) fn open_palette(&mut self, prefix: &str) {
        self.finder.refresh_if_stale();
        self.palette.show_with(prefix);
    }

    /// Opens the encoding list for reopening or saving the active file.
    fn pick_encoding(&mut self, kind: PickerKind) {
        let Some(doc) = self.docs.get(self.active) else { return };
        let current = doc.encoding_name();
        let items = encoding::CHOICES.iter().map(|(name, ..)| (*name).to_owned()).collect();
        let placeholder = if kind == PickerKind::ReopenWithEncoding {
            t!("Select File Encoding to Reopen File")
        } else {
            t!("Select File Encoding to Save with")
        };
        self.palette.show_picker(kind, items, &current, placeholder);
    }

    /// Applies an item chosen in a palette picker.
    pub(crate) fn handle_pick(&mut self, ctx: &egui::Context, kind: PickerKind, label: &str) {
        let mark = self.macro_mark();
        self.handle_pick_now(ctx, kind, label);
        self.macro_watch(mark);
    }

    fn handle_pick_now(&mut self, ctx: &egui::Context, kind: PickerKind, label: &str) {
        match kind {
            PickerKind::Theme => self.set_color_theme(ctx, label),
            PickerKind::IconTheme => self.set_icon_theme(ctx, label),
            PickerKind::TerminalProfile => {
                if let Some(profile) = self.terminal.profiles.iter().find(|p| p.name == label).cloned() {
                    self.new_terminal_with(ctx, &profile.command, Some(profile.name));
                }
            }
            PickerKind::CodeAction => self.pick_code_action(label),
            PickerKind::CodeLens => self.pick_code_lens(ctx, label),
            PickerKind::Branch => self.pick_branch(ctx, label),
            PickerKind::TabGroup => self.tab_group_picked(label),
            PickerKind::RunConfig => self.picked_run_config(ctx, label),
            PickerKind::RunMode => self.picked_run_mode(label),
            PickerKind::Python => self.picked_python(ctx, label),
            PickerKind::Glyph => self.picked_glyph(label),
            PickerKind::Emoji => self.picked_emoji(label),
            PickerKind::Symbol => self.picked_symbol(label),
            PickerKind::History => self.picked_history(label),
            PickerKind::RunTarget => self.picked_run_target(ctx, label),
            PickerKind::DebugTarget => self.picked_debug_target(ctx, label),
            PickerKind::AttachProcess => self.picked_attach_process(label),
            PickerKind::AttachDebugger => self.picked_attach_debugger(ctx, label),
            PickerKind::Recent => self.open_recent(label),
            PickerKind::GitHubVisibility => self.git_publish_visibility(ctx, label),
            PickerKind::ClearRecent => {
                if label != t!("Cancel") {
                    self.clear_recent();
                }
            }
            PickerKind::VsCodeImport => self.picked_vscode_import(ctx, label),
            PickerKind::MavenGoal => self.picked_maven_goal(ctx, label),
            PickerKind::MavenFound => self.picked_maven_found(label),
            PickerKind::MavenScope => self.picked_maven_scope(label),
            PickerKind::MavenArchetype => self.picked_maven_archetype(label),
            PickerKind::SampleProject => self.picked_sample(label),
            PickerKind::Indentation => {
                let size = INDENT_SIZES.into_iter().find(|size| label == t!("Spaces: {size}", size = size));
                let tabs = label == t!("Tab characters");
                let mut docs = std::mem::take(&mut self.docs);
                if let Some(doc) = docs.get_mut(self.active) {
                    match (tabs, size) {
                        (true, _) => doc.buffer.indent.use_tabs = true,
                        (_, Some(size)) => {
                            doc.buffer.indent.use_tabs = false;
                            doc.buffer.indent.size = size;
                        }
                        _ => {}
                    }
                    if tabs || size.is_some() {
                        self.indent_chosen.insert(doc.uid, doc.buffer.indent);
                    } else {
                        self.indent_chosen.remove(&doc.uid);
                        self.apply_file_rules(doc);
                    }
                }
                self.docs = docs;
            }
            PickerKind::Bookmark => self.picked_bookmark(label),
            PickerKind::Macro => self.macro_run_label(ctx, label),
            PickerKind::Snippet => self.picked_snippet(label),
            PickerKind::LineEnding => {
                if let Some(doc) = self.active_doc() {
                    doc.set_line_ending(if label == "CRLF" { "\r\n" } else { "\n" });
                }
            }
            PickerKind::EncodingAction => self.pick_encoding(if label == t!("Reopen with Encoding") {
                PickerKind::ReopenWithEncoding
            } else {
                PickerKind::SaveWithEncoding
            }),
            PickerKind::ReopenWithEncoding | PickerKind::SaveWithEncoding => {
                let Some((enc, bom)) = encoding::from_display_name(label) else { return };
                let Some(doc) = self.docs.get_mut(self.active) else { return };
                if kind == PickerKind::ReopenWithEncoding {
                    if let Err(e) = doc.reopen_with_encoding(enc) {
                        self.status = Some(e);
                    }
                } else {
                    let previous = (doc.encoding, doc.bom);
                    (doc.encoding, doc.bom) = (enc, bom);
                    if !self.save_doc(self.active)
                        && let Some(doc) = self.docs.get_mut(self.active)
                    {
                        // Keep the old encoding if saving failed (e.g. unrepresentable characters).
                        (doc.encoding, doc.bom) = previous;
                    }
                }
            }
        }
    }

    /// Takes the clicks and turns of the wheel that are shortcuts, before the window sees them.
    pub(crate) fn take_mouse_shortcuts(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        use crate::ui::mouse::{Place, place_at, place_cursor};
        if raw.viewport_id != egui::ViewportId::ROOT {
            return;
        }
        let capturing = self.keys_ui.capturing();
        if !capturing && (self.pending_close.is_some() || self.palette.open) {
            return;
        }
        let (keymap, keys_ui, waiting) = (&self.keymap, &mut self.keys_ui, &mut self.mouse.waiting);
        self.mouse.taker.take(ctx, &mut raw.events, |stroke, pos, act| {
            if capturing {
                return keys_ui.capture_mouse(stroke, pos);
            }
            let Some(place) = place_at(ctx, pos) else { return false };
            let Some((command, name)) = keymap.at_mouse(stroke, place) else { return false };
            if act {
                // The code is drawn after commands run: the cursor goes there in this frame, and
                // the command acts on it in the next.
                let moves = place == Place::Code && stroke.click.points();
                if moves {
                    place_cursor(ctx, pos);
                }
                waiting.push((command, name, usize::from(moves)));
            }
            true
        });
    }

    /// Runs what the mouse asked for, once its cursor is in place.
    pub(crate) fn run_mouse_shortcuts(&mut self, ctx: &egui::Context) {
        for (command, name, frames) in std::mem::take(&mut self.mouse.waiting) {
            if frames > 0 {
                self.mouse.waiting.push((command, name, frames - 1));
                ctx.request_repaint();
            } else if let Some(name) = name {
                self.macro_run_saved(ctx, &name);
            } else {
                self.run_command(ctx, command);
            }
        }
    }

    pub(crate) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (shift, other, now) = ctx.input(|i| {
            let mods = i.modifiers;
            // Shift's own press arrives as a key too.
            let pressed = i.events.iter().any(|e| match e {
                egui::Event::Key { key, pressed, .. } => *pressed && !matches!(key, Key::ShiftLeft | Key::ShiftRight),
                egui::Event::Text(_) | egui::Event::PointerButton { pressed: true, .. } => true,
                _ => false,
            });
            (mods.shift, pressed || mods.ctrl || mods.alt || mods.command, i.time)
        });
        if self.double_shift.update(shift, other, now) && self.settings.workbench.double_shift {
            coiman_core::applog::info("double Shift");
            self.open_everywhere();
        }
        // Ctrl+Alt+I focuses the Agents chat, like Copilot Chat (Ctrl+L selects lines).
        if self.settings.workbench.agents_enabled
            && ctx.input(|i| i.key_pressed(Key::I) && i.modifiers.matches_exact(Modifiers::CTRL | Modifiers::ALT))
        {
            ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::ALT, Key::I));
            self.agents.focus_chat();
            return;
        }
        if self.zen_mode
            && !self.find.open
            && self.chord.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.run_command(ctx, Command::ToggleZenMode);
            return;
        }
        let editor_focused = self.editor_focused(ctx);
        // Inside a snippet, Tab goes on to its next place.
        if editor_focused && self.chord.is_none() && self.vim.is_none() && !self.completion_open() {
            let forward = ctx.input(|i| i.key_pressed(Key::Tab) && i.modifiers.is_none());
            let back = ctx.input(|i| i.key_pressed(Key::Tab) && i.modifiers == Modifiers::SHIFT);
            if (forward || back) && self.snippet_step(back) {
                let modifiers = if back { Modifiers::SHIFT } else { Modifiers::NONE };
                ctx.input_mut(|i| i.consume_key(modifiers, Key::Tab));
                return;
            }
        }
        // Tab after a snippet's prefix inserts the snippet; modal editing has its own keys.
        if editor_focused
            && self.chord.is_none()
            && self.vim.is_none()
            && ctx.input(|i| i.key_pressed(Key::Tab) && i.modifiers.is_none())
            && self.expand_snippet_prefix()
        {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
            return;
        }
        // Tab after a backslash name makes its symbol.
        self.pasted = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Paste(text) if editor_focused => Some(text.clone()),
                _ => None,
            })
        });
        // Enter ends a name as a space would, and then does what it always does.
        if editor_focused
            && self.vim.is_none()
            && !self.completion_open()
            && ctx.input(|i| i.key_pressed(Key::Enter) && i.modifiers.is_none())
        {
            self.symbol_on_tab();
        }
        if editor_focused
            && self.chord.is_none()
            && self.vim.is_none()
            && !self.completion_open()
            && ctx.input(|i| i.key_pressed(Key::Tab) && i.modifiers.is_none())
            && self.symbol_on_tab()
        {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
            return;
        }
        // Tab after an Emmet abbreviation grows it, unless a completion is on offer.
        if editor_focused
            && self.chord.is_none()
            && self.vim.is_none()
            && self.settings.editor.emmet
            && !self.completion_open()
            && ctx.input(|i| i.key_pressed(Key::Tab) && i.modifiers.is_none())
            && self.expand_emmet(true)
        {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
            return;
        }
        // Tab with a multi-line selection indents the lines instead of replacing them.
        if editor_focused && self.chord.is_none() {
            let multi_line = self.docs.get(self.active).is_some_and(|d| {
                let p = d.buffer.primary();
                d.buffer.char_to_line(p.start()) != d.buffer.char_to_line(p.end())
            });
            if multi_line && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
                self.run_command(ctx, Command::IndentLines);
                return;
            }
        }
        // Shift+Tab takes one indent off the picked lines, the caret's line too.
        if editor_focused
            && self.chord.is_none()
            && !self.completion_open()
            && ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab))
        {
            self.run_command(ctx, Command::OutdentLines);
            return;
        }
        let terminal_focused = self.terminal.has_focus(ctx);
        // While the delete prompt is up, Enter and Escape are its.
        let explorer_focused = crate::ui::explorer::Explorer::has_focus(ctx) && self.delete_pending.is_none();
        // The File Manager's own keys (F2, F5, Delete…) come before the shortcuts while it's in front.
        if !explorer_focused && self.chord.is_none() && self.file_manager_keys(ctx) {
            return;
        }
        match self.keymap.process(ctx, &mut self.chord, editor_focused, terminal_focused, explorer_focused) {
            Some((Command::MacroRunSaved, Some(name))) => self.macro_run_saved(ctx, &name),
            Some((cmd, _)) => self.run_command(ctx, cmd),
            None => {}
        }
    }
}

/// Whether Open File and Open Folder use the port's picker: on Android, when it set one.
fn android_picker() -> bool {
    cfg!(target_os = "android") && crate::hooks::file_picker().is_some()
}

#[cfg(test)]
mod mouse_tests {
    use eframe::egui;

    use crate::app::CodeApp;
    use crate::ui::keymap::Keymap;

    struct Screen {
        ctx: egui::Context,
        app: CodeApp,
        texts: Vec<(String, egui::Rect)>,
    }

    impl Screen {
        fn frames(&mut self, count: usize, mut events: Vec<egui::Event>) {
            for _ in 0..count {
                let mut raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                    events: std::mem::take(&mut events),
                    ..Default::default()
                };
                self.app.take_mouse_shortcuts(&self.ctx, &mut raw);
                let mut output = self.ctx.run_ui(raw, |ui| self.app.draw_frame(ui));
                let texts = output.shapes.iter().filter_map(|s| match &s.shape {
                    egui::epaint::Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect())),
                    _ => None,
                });
                let texts: Vec<_> = texts.collect();
                if !texts.is_empty() {
                    self.texts = texts;
                }
                output.textures_delta.clear();
            }
        }

        fn click(&mut self, pos: egui::Pos2, button: egui::PointerButton, modifiers: egui::Modifiers) {
            for pressed in [true, false] {
                let event = egui::Event::PointerButton { pos, button, pressed, modifiers };
                self.frames(1, vec![egui::Event::PointerMoved(pos), event]);
            }
            self.frames(2, Vec::new());
        }
    }

    #[test]
    fn a_click_runs_its_command_where_it_lands() {
        let file = std::env::temp_dir().join(format!("coiman-mouse-run-{}.toml", std::process::id()));
        let keys = "[[bindings]]\nkey = \"ctrl+middleclick\"\ncommand = \"editor.action.deleteLines\"\n\
                    when = \"editorTextFocus\"\n[[bindings]]\nkey = \"alt+wheeldown\"\n\
                    command = \"editor.action.deleteLines\"\n";
        std::fs::write(&file, keys).unwrap();
        let ctx = egui::Context::default();
        // The first app made on a thread paints no text: one to warm up.
        for _ in 0..2 {
            let mut app = CodeApp::new(None, &ctx);
            app.docs.clear();
            app.add_doc(coiman_core::editor::document::Document::untitled(1));
            app.docs[0].buffer.insert("one\ntwo\nthree\nfour");
            let (keymap, problems) = Keymap::load_layers(&[Some(&file)]);
            assert_eq!(problems, Vec::<String>::new());
            app.keymap = keymap;
            let mut screen = Screen { ctx: ctx.clone(), app, texts: Vec::new() };
            screen.frames(6, Vec::new());
            let Some(two) = screen.texts.iter().find(|t| t.0 == "two").map(|t| t.1) else { continue };
            let (middle, ctrl) = (egui::PointerButton::Middle, egui::Modifiers::COMMAND);
            let text = |s: &Screen| s.app.docs[0].buffer.text();
            screen.click(two.center(), middle, ctrl);
            assert_eq!(text(&screen), "one\nthree\nfour");
            // With nothing held, or outside the code, it does what it always did.
            screen.click(two.center(), middle, egui::Modifiers::NONE);
            screen.click(egui::pos2(600.0, 5.0), middle, ctrl);
            assert_eq!(text(&screen), "one\nthree\nfour");
            // Half a notch isn't a notch, and the wheel leaves the cursor where it is.
            let turn = |y: f32| egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: egui::vec2(0.0, y),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::ALT,
            };
            screen.app.docs[0].buffer.set_single(coiman_core::editor::buffer::Selection::cursor(0));
            screen.frames(2, vec![turn(-0.5)]);
            assert_eq!(text(&screen), "one\nthree\nfour");
            screen.frames(2, vec![turn(-0.5)]);
            assert_eq!(text(&screen), "three\nfour");
            std::fs::remove_file(&file).unwrap();
            return;
        }
        panic!("no text was drawn");
    }
}
