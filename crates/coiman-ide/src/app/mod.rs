//! Main application state and the per-frame loop. The behaviour is split by
//! area into submodules that each add methods to [`CodeApp`].

mod agents;
mod editor;
pub(crate) mod extensions;
mod language;
mod launch;
mod project;
mod shell;
#[cfg(test)]
mod soak;
mod views;

// Each file stays reachable as `crate::app::<file>`.
use editor::{
    at_cursor, autosave, bookmarks, color_preview, font_preview, hidden, history, light_colors, likely, markup,
    outline, snippets_ui, split, tag_rename, tree_tools, web,
};
use extensions::plugins;
use language::{cpp, doctor, environment, every_file, lsp, lsp_extra, lsp_room, setup_page};
use launch::{cargo, coverage, debug, live, maven, prints, profiler, repl, test_panel, traces};
use project::{git, git_setup};
use shell::{
    dock, file_buttons, frames, keys_ui, layout, look, phone_keys, recent_ui, settings_ui, tool_rails, tour, window,
    workbench,
};
use views::{bytes_view, constant, image_view, logs, md_preview, preview, svg_preview, tables};

#[cfg(test)]
pub(crate) use shell::config::picture_font;

use std::path::PathBuf;

use egui::KeyboardShortcut;

use crate::document::Document;
use crate::finder::FileFinder;
use crate::session;
use crate::settings::Settings;
use crate::syntax::SyntaxWorker;
use crate::ui::editor_view;
use crate::ui::explorer::Explorer;
use crate::ui::keymap::Keymap;
use crate::ui::palette::{InputKind, Palette, PaletteResult};
use crate::ui::search_panel::SearchPanel;
use crate::ui::terminal::{Terminals, strip_verbatim};
use crate::ui::theme;
use crate::watcher::FileWatcher;

const DEFAULT_FONT_SIZE: f32 = 14.0;
/// Seconds between crash-recovery session backups.
const BACKUP_INTERVAL: f64 = 1.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SidebarView {
    Explorer,
    Search,
    Git,
    Testing,
    Debug,
    Extensions,
    Agents,
}

/// Tabs of the bottom panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PanelTab {
    Problems,
    References,
    Output,
    DebugConsole,
    Prints,
    Terminal,
    /// What the live preview's page printed.
    PageConsole,
    /// A running system.
    Live,
    /// A program kept running as it's edited.
    Constant,
    /// Searching by syntax tree.
    TreeSearch,
    /// What's known where the cursor is.
    AtCursor,
    /// Files by how much of them ran.
    Coverage,
    /// Every text a file has had, by what it was made from.
    UndoTree,
    /// Stack Trace: Analyze.
    StackTrace,
    /// Where a profiled program's time went.
    Profile,
    /// A panel contributed by a plugin (index into its panels).
    Plugin(usize),
}

enum PendingClose {
    Tab(usize),
    App,
}

/// Find-bar matches and the inputs they were computed for.
struct FindCache {
    uid: u64,
    version: u64,
    options: coiman_core::editor::find::FindOptions,
    matches: Vec<(usize, usize)>,
    /// The regular expression doesn't compile.
    error: Option<String>,
}

#[derive(Default)]
struct FindBar {
    open: bool,
    options: coiman_core::editor::find::FindOptions,
    show_replace: bool,
    replacement: String,
    focus_requested: bool,
    editor_rect: Option<egui::Rect>,
    bar_rect: Option<egui::Rect>,
    width: Option<f32>,
    /// Matches for (doc uid, buffer version, query, match case), recomputed only on change.
    cache: Option<FindCache>,
}

pub struct CodeApp {
    docs: Vec<Document>,
    active: usize,
    next_uid: u64,
    untitled_counter: usize,

    explorer: Explorer,
    search: SearchPanel,
    terminal: Terminals,
    palette: Palette,
    find: FindBar,
    /// Editor view state (scroll, wrap layout, IME) per document uid.
    views: std::collections::HashMap<u64, editor_view::ViewState>,
    /// Quick Open index of the open folder.
    finder: FileFinder,
    /// Reports changes made to files by other programs.
    watcher: FileWatcher,

    sidebar_visible: bool,
    /// In the Dock layout, the side tool is pinned beside the code instead of floating over it.
    sheet_pinned: bool,
    sidebar_view: SidebarView,
    rails: tool_rails::ToolRails,
    /// Where the side bar and panel are, and their sizes.
    layout: layout::Layout,
    /// Android and Termux, when running on a phone.
    phone: coiman_core::mobile::Phone,
    run_history: launch::history::RunHistory,
    snapshots: launch::snapshots::Snapshots,
    /// Active time per project, for the session statistics.
    activity: shell::activity::Tracker,
    /// Remote: Open SSH Folder's form and its downloads and uploads.
    /// Docker: Show Containers and Images.
    /// Android: Devices and Logcat.
    /// A Jupyter notebook open as its cells.
    notebook: views::notebook_ui::NotebookView,
    /// Agents: MCP Servers.
    mcp: extensions::mcp_ui::McpView,
    /// Build: Analyze Binary Size.
    /// GLSL problems from the driver, and Preview: Shader.
    shader: views::shader_ui::ShaderUi,
    /// Serial: Open Monitor.
    /// HTTP Client: `.http` requests and their responses.
    /// OpenAPI: a spec's endpoints and models.
    /// Git Tools: history search, submodules, hooks, ignore rules.
    double_shift: crate::ui::palette::DoubleShift,
    look: look::Look,
    /// What the log last said about what's on screen, and last status.
    logged_ui: String,
    /// Whether the window's text is in the code font, as the Terminal style wants.
    mono_ui: bool,
    logged_status: Option<String>,
    /// The Agents view: OpenCode on this computer.
    agents: agents::AgentsUi,
    /// Bottom panel (Problems, References, Terminal).
    panel_visible: bool,
    panel_tab: PanelTab,
    font_size: f32,
    /// Scale of the whole window, ahead of the settings file while `zoom_save` is due.
    zoom: f32,
    /// Terminal font size; 0 follows `font_size`.
    terminal_font_size: f32,
    zoom_save: Option<std::time::Instant>,
    word_wrap: bool,
    zen_mode: bool,
    /// Paths of closed editors, most recent last, for Reopen Closed Editor.
    closed_editors: Vec<PathBuf>,
    /// The second editor pane, when split.
    split: Option<split::Split>,
    /// Tab being dragged.
    tab_drag: Option<u64>,
    /// Where on the dragged tab it was picked up, from its left edge.
    tab_grab: f32,
    /// Tabs kept together under a name and a color.
    tab_groups: coiman_core::editor::tab_groups::TabGroups,
    /// The undo tree was asked for.
    undo_tree_used: bool,
    /// The file and text last shown in it, to keep the row in sight when they change.
    undo_tree_seen: (u64, u64),
    /// The group being dragged by its name.
    group_drag: Option<u32>,
    /// The tab a group's name is being asked for.
    group_asked: Option<u64>,
    /// Tabs of a group being closed, still to close.
    closing_tabs: std::collections::VecDeque<u64>,
    bookmarks: bookmarks::BookmarkState,
    prints: prints::Prints,
    preview: preview::Preview,
    doctor: doctor::Doctor,
    setup_page: setup_page::SetupPage,
    repls: repl::Repls,
    environment: environment::Environment,
    snippets_ui: snippets_ui::SnippetsUi,
    md_preview: md_preview::MdPreview,
    page_preview: views::page_preview::PagePreview,
    data_tree: file_buttons::DataTree,
    web: web::Web,
    live: live::Live,
    constant: constant::Constant,
    likely: likely::Likely,
    spelling: editor::spelling_ui::Spelling,
    /// Files shared with other programs.
    pub(crate) shared: crate::app::views::os_drops::Shared,
    /// Saves stopped half way, to ask about.
    pub(crate) interrupted_saves: Vec<coiman_core::editor::safe_save::Interrupted>,
    /// Work on files stopped half way, to ask about.
    pub(crate) stopped_work: crate::app::editor::interrupted::StoppedWork,
    /// A diagram being made.
    pub(crate) drawing: Option<crate::app::shell::flow_view::Drawing>,
    font_preview: font_preview::FontPreview,
    color_preview: color_preview::ColorPreview,
    images: image_view::Viewer,
    app_window: views::app_window::AppWindow,
    file_manager: views::file_manager::FileManager,
    /// The Properties window, for a file or folder.
    properties: Option<views::properties::Properties>,
    markup: markup::Markup,
    /// The window had the keyboard in the last frame.
    was_in_front: bool,
    every_file: every_file::EveryFile,
    light_colors: light_colors::LightColors,
    svg_preview: svg_preview::SvgPreview,
    macros: crate::app::editor::macros::Macros,
    snippet_stops: Option<snippets_ui::SnippetStops>,
    tree_tools: tree_tools::TreeTools,
    at_cursor: at_cursor::AtCursor,
    coverage: coverage::Coverage,
    bytes: bytes_view::BytesState,
    logs: logs::Logs,
    /// A file that asked for the log view, on its way there.
    log_to_open: Option<std::path::PathBuf>,
    /// The editor's right-click menu, while open.
    editor_menu: Option<editor::context_menu::EditorMenu>,
    /// The panel fills the room the editor had (the terminal full size), until restored.
    panel_maximized: bool,
    /// The phone's keyboard covers the bottom of the window.
    keyboard_up: bool,
    /// A phone held upright: panels take the whole page.
    upright: bool,
    /// Held upright, whether the side bar was open in the frame before, and the file shown: one
    /// page at a time, and the newest wins.
    upright_page: (bool, Option<u64>),
    /// The font size a pinch has reached, between whole steps.
    pinched: Option<f32>,
    /// The keys it lacks, above it.
    phone_keys: phone_keys::PhoneKeys,
    open_vsx: extensions::open_vsx::OpenVsxUi,
    /// A color theme shown for a moment from the theme picker, by label.
    theme_preview: Option<String>,
    merge_conflicts: project::merge_conflicts_ui::MergeConflictsUi,
    /// The shells to start again, from the last session.
    terminals_to_restore: Option<coiman_core::project::session::SavedTerminals>,
    /// Just restored: the panel goes back to its saved size (egui would keep the big one).
    panel_restoring: bool,
    /// What's being pasted this frame, for what follows the editor.
    pasted: Option<String>,
    tests: test_panel::Tests,
    tables: tables::Tables,
    traces: traces::Traces,
    profiler: profiler::Profiler,
    cpp: cpp::Cpp,
    auto_save: autosave::AutoSave,
    /// A font being loaded in the background: what it is, or why it can't be.
    font_load: Option<std::sync::mpsc::Receiver<coiman_core::appearance::fonts::Loaded>>,
    /// The chosen font for code, behind which the built-in fonts stay.
    editor_font: Option<std::sync::Arc<egui::FontData>>,
    /// Behind them all, for symbols, once a file has called for it.
    /// System fonts behind the built-in ones, by what they cover.
    fallback_fonts: Vec<(String, std::sync::Arc<egui::FontData>)>,
    fallback_load: Option<std::sync::mpsc::Receiver<Vec<coiman_core::appearance::fonts::Fallback>>>,
    fallback_started: bool,
    settings_ui: settings_ui::SettingsUi,
    keys_ui: keys_ui::KeysUi,
    window: Option<coiman_core::project::session::WindowState>,
    window_fitted: bool,
    /// Indentation picked from the status bar, by document.
    indent_chosen: std::collections::HashMap<u64, crate::buffer::Indent>,
    /// Whether the open folder or active file belongs to a Cargo project.
    cargo_project: bool,
    /// What `cargo_project` was worked out for, and when to check again.
    cargo_project_for: (Option<PathBuf>, f64),
    hidden: hidden::HiddenChars,
    /// Folders for Open Recent, newest first.
    /// Recently opened projects and files.
    recent: coiman_core::project::recent::Recent,
    /// Where each file dialog was last left.
    dialog_dirs: coiman_core::project::dialog_dirs::DialogDirs,
    /// Git's setup: installed, the author, remotes, clone and publish.
    git_setup: git_setup::GitSetup,
    maven: maven::MavenState,
    tag_watch: Option<tag_rename::TagWatch>,
    tour: tour::Tour,
    frames: frames::Frames,
    /// The side panel was asked for while the Welcome page shows (it's hidden there).
    welcome_sidebar: bool,
    /// The VS Code compatibility report being written: its file and how many extensions.
    vscode_report: Option<std::sync::mpsc::Receiver<Result<(PathBuf, usize), String>>>,

    pending_close: Option<PendingClose>,
    allow_close: bool,
    /// First stroke of a pending two-key chord (e.g. Ctrl+K).
    chord: Option<KeyboardShortcut>,
    settings: Settings,
    keymap: Keymap,
    mouse: crate::app::shell::dispatch::MouseShortcuts,
    /// Themes found for the Color Theme picker (scanned on first use).
    themes: Vec<theme::ThemeEntry>,
    /// Reload settings at the start of the next frame (a config file was saved).
    settings_reload: bool,
    /// Whether settings have been applied once (first load applies everything).
    settings_applied: bool,
    status: Option<String>,
    /// Last session JSON written, to skip unchanged backups.
    last_session_json: String,
    last_backup_time: f64,
    /// Window title last sent to the OS.
    last_title: String,
    /// Set by `--measure-startup`: process start, time the window was ready,
    /// and where to write the timings.
    pub(crate) startup_probe: Option<(std::time::Instant, std::time::Duration, PathBuf)>,
    /// When the program started, until its first frame is logged.
    pub(crate) first_frame_from: Option<std::time::Instant>,
    /// When the first frame's last logged step ended (see `first_step`).
    first_frame_step: Option<std::time::Instant>,
    /// Whether the window was checked against the screen once the screen's size was known.
    fitted_to_screen: bool,
    pub(crate) pending_session: Option<coiman_core::project::session::Session>,
    pub(crate) pending_docs: std::collections::VecDeque<coiman_core::editor::document::Document>,
    pub(crate) pending_active: usize,
    pub(crate) active_view: Option<crate::app::views::view_tabs::ActiveView>,
    pub(crate) agents_pinned: bool,
    /// Background tree-sitter parser, started on the first frame.
    syntax: Option<SyntaxWorker>,
    /// Language servers and the state of their features.
    lsp: lsp::LspState,
    /// Git status, gutter, blame, diff and Source Control state.
    git: git::GitState,
    /// Run configurations, tests and cargo check results.
    cargo: cargo::CargoState,
    /// Labels and lines offered by Go to Symbol.
    symbol_pick: Vec<(String, usize)>,
    /// Selections to return to with Shrink Selection.
    selection_stack: outline::SelectionStack,
    /// Whether the Outline section of the Explorer is open.
    outline_open: bool,
    /// Local history: versions of files kept on save.
    history: history::HistoryState,
    /// Whether the Timeline section of the Explorer is open.
    timeline_open: bool,
    /// Vim or Helix key handling (`editor.keyboard_mode`), and the document it last saw.
    vim: Option<coiman_core::editor::vim::Vim>,
    vim_doc: Option<u64>,
    /// Debugger sessions, breakpoints, watches.
    debug: debug::DebugState,
    /// Installed plugins and what they contribute.
    plugins: plugins::PluginState,
    /// "Stay Restricted" was chosen: no bar until something needs trust again.
    trust_prompt_hidden: bool,
    /// The palette just closed: give the editor focus unless something else took it.
    refocus_after_palette: bool,
    /// Where the Explorer's next new file, folder or rename applies.
    path_target: Option<PathBuf>,
    /// The kind of file New is making there.
    path_template: Option<usize>,
    /// Asking before moving this to the Recycle Bin.
    /// Files and folders to delete once confirmed, and whether for good.
    delete_pending: Option<(Vec<PathBuf>, bool)>,
    /// A deletion running in the background: the paths and what failed, when it ends.
    deleting: Option<std::sync::mpsc::Receiver<(Vec<PathBuf>, String)>>,
    file_undo: crate::app::editor::undo_files::UndoFiles,
    can_run: Option<crate::app::project::can_run_ui::CanRun>,
}
impl CodeApp {
    pub fn new(start_path: Option<PathBuf>, ctx: &egui::Context) -> Self {
        #[cfg(test)]
        coiman_core::settings::keep_config_apart();
        // Before anything reads a folder's settings or runs a tool for it.
        coiman_core::project::trust::enforce();
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let mut app = Self {
            docs: Vec::new(),
            active: 0,
            next_uid: 1,
            untitled_counter: 0,
            explorer: Explorer::default(),
            search: SearchPanel::default(),
            terminal: Terminals::new(cwd),
            palette: Palette::default(),
            find: FindBar::default(),
            views: std::collections::HashMap::new(),
            finder: FileFinder::new(repaint(ctx)),
            watcher: FileWatcher::new(repaint(ctx)),
            sidebar_visible: true,
            sheet_pinned: false,
            sidebar_view: SidebarView::Explorer,
            rails: tool_rails::ToolRails::new(),
            layout: layout::Layout::default(),
            phone: coiman_core::mobile::phone().clone(),
            run_history: Default::default(),
            snapshots: Default::default(),
            activity: Default::default(),
            notebook: Default::default(),
            mcp: Default::default(),
            shader: Default::default(),
            double_shift: Default::default(),
            look: Default::default(),
            logged_ui: String::new(),
            mono_ui: false,
            logged_status: None,
            agents: Default::default(),
            panel_visible: false,
            panel_tab: PanelTab::Terminal,
            font_size: DEFAULT_FONT_SIZE,
            zoom: coiman_core::settings::DEFAULT_ZOOM,
            terminal_font_size: 0.0,
            zoom_save: None,
            word_wrap: false,
            zen_mode: false,
            closed_editors: Vec::new(),
            split: None,
            tab_drag: None,
            tab_grab: 0.0,
            tab_groups: Default::default(),
            undo_tree_used: false,
            undo_tree_seen: (0, 0),
            group_drag: None,
            group_asked: None,
            closing_tabs: Default::default(),
            bookmarks: Default::default(),
            prints: Default::default(),
            preview: Default::default(),
            doctor: Default::default(),
            setup_page: Default::default(),
            repls: Default::default(),
            environment: Default::default(),
            snippets_ui: Default::default(),
            md_preview: Default::default(),
            page_preview: Default::default(),
            data_tree: Default::default(),
            web: Default::default(),
            live: Default::default(),
            constant: Default::default(),
            likely: Default::default(),
            spelling: Default::default(),
            drawing: None,
            interrupted_saves: Vec::new(),
            stopped_work: Default::default(),
            shared: Default::default(),
            font_preview: Default::default(),
            color_preview: Default::default(),
            images: Default::default(),
            app_window: Default::default(),
            file_manager: Default::default(),
            properties: None,
            markup: Default::default(),
            was_in_front: false,
            every_file: Default::default(),
            light_colors: Default::default(),
            svg_preview: Default::default(),
            macros: Default::default(),
            snippet_stops: None,
            tree_tools: Default::default(),
            at_cursor: Default::default(),
            coverage: Default::default(),
            bytes: Default::default(),
            logs: Default::default(),
            log_to_open: None,
            editor_menu: None,
            panel_maximized: false,
            keyboard_up: false,
            upright: false,
            upright_page: (false, None),
            pinched: None,
            phone_keys: Default::default(),
            open_vsx: Default::default(),
            theme_preview: None,
            merge_conflicts: Default::default(),
            terminals_to_restore: None,
            panel_restoring: false,
            pasted: None,
            tests: Default::default(),
            tables: Default::default(),
            traces: Default::default(),
            profiler: Default::default(),
            cpp: Default::default(),
            auto_save: Default::default(),
            font_load: None,
            editor_font: None,
            fallback_fonts: Vec::new(),
            fallback_load: None,
            fallback_started: false,
            settings_ui: Default::default(),
            keys_ui: Default::default(),
            window: None,
            window_fitted: false,
            indent_chosen: Default::default(),
            cargo_project: false,
            cargo_project_for: (None, 0.0),
            hidden: Default::default(),
            recent: coiman_core::project::recent::load(),
            dialog_dirs: coiman_core::project::dialog_dirs::load(),
            git_setup: git_setup::GitSetup::default(),
            maven: maven::MavenState::default(),
            tag_watch: None,
            tour: tour::Tour::default(),
            frames: frames::Frames::default(),
            welcome_sidebar: false,
            vscode_report: None,
            pending_close: None,
            allow_close: false,
            chord: None,
            settings: Settings::default(),
            keymap: Keymap::defaults(),
            mouse: Default::default(),
            themes: Vec::new(),
            settings_reload: false,
            settings_applied: false,
            status: None,
            last_session_json: String::new(),
            last_backup_time: 0.0,
            last_title: String::new(),
            startup_probe: None,
            first_frame_from: None,
            first_frame_step: None,
            fitted_to_screen: false,
            pending_session: None,
            pending_docs: std::collections::VecDeque::new(),
            pending_active: 0,
            active_view: None,
            agents_pinned: false,
            syntax: None,
            lsp: lsp::LspState::default(),
            git: git::GitState::default(),
            cargo: cargo::CargoState::default(),
            symbol_pick: Vec::new(),
            selection_stack: None,
            outline_open: true,
            history: history::HistoryState::default(),
            timeline_open: false,
            vim: None,
            vim_doc: None,
            debug: debug::DebugState::default(),
            plugins: plugins::PluginState::default(),
            trust_prompt_hidden: false,
            refocus_after_palette: false,
            path_target: None,
            path_template: None,
            delete_pending: None,
            deleting: None,
            file_undo: Default::default(),
            can_run: None,
        };
        // Always restore the previous session first so unsaved work is never
        // dropped; a path given on the command line then opens on top of it.
        let mut clock = std::time::Instant::now();
        // Tests share a config folder and run at once: one mustn't open the tabs another saved.
        if !cfg!(test)
            && let Some(saved) = session::load()
        {
            app.window = saved.window;
            app.cargo.run_pins = saved.run_pins.clone();
            app.restore_session(saved);
        }
        if crate::hooks::has_clear_area() {
            ctx.add_plugin(phone_keys::SteadyKeyboard);
        }
        slow_step("restoring the session", &mut clock);
        if let Some(path) = start_path {
            let path = path.canonicalize().map(strip_verbatim).unwrap_or(path);
            if path.is_dir() {
                app.open_folder(path);
            } else {
                app.open_file(&path);
            }
        }
        slow_step("opening the folder or file asked for", &mut clock);
        app.reload_settings(ctx);
        slow_step("applying the settings", &mut clock);
        app.find_interrupted_saves();
        app.find_stopped_work();
        app
    }
}

impl eframe::App for CodeApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        let window = raw_input.screen_rect.map_or_else(|| ctx.viewport_rect().size(), |r| r.size());
        if let Some(covered) = crate::hooks::covered(window, ctx.pixels_per_point()) {
            // No bar of the system's is this tall: the keyboard is up.
            self.keyboard_up = covered.0.bottom > 150.0;
            raw_input.safe_area_insets = Some(covered);
            crate::hooks::take_typed(&mut raw_input.events);
            self.phone_keys.input(&mut raw_input.events, raw_input.time.unwrap_or_default());
            self.keyboard_up |= self.phone_keys.own_up();
            self.upright = window.x - covered.0.left - covered.0.right < workbench::NARROW;
            self.back_button(ctx, &mut raw_input.events);
            crate::hooks::pasted(&mut raw_input.events);
        }
        // Android may end an app that isn't in front at any time, and lets it draw no more.
        if raw_input.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(false))) {
            self.save_session();
        }
        self.files_paste_key(ctx, raw_input);
        self.take_mouse_shortcuts(ctx, raw_input);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let started = std::time::Instant::now();
        #[cfg(windows)]
        if self.page_preview.window.is_none() {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = _frame.window_handle()
                && let RawWindowHandle::Win32(w) = handle.as_raw()
            {
                self.page_preview.window = Some(w.hwnd.get());
            }
        }
        self.frame_started(ui.ctx());
        self.hear_from_outside();
        self.draw_frame(ui);
        self.which_keyboard(ui.ctx());
        self.tell_keyboard(ui.ctx());
        crate::hooks::tell_theme(theme::colors().dark);
        crate::hooks::copied(ui.ctx());
        self.frame_ended(started);
    }
}

// ----- editor widget -----------------------------------------------------------

impl CodeApp {
    /// One frame of the window.
    fn draw_frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // Its clock starts here.
        self.first_step("");
        self.app_window_frame(&ctx);
        let mono = crate::ui::theme::style() == crate::ui::theme::Style::Terminal;
        if mono != self.mono_ui {
            self.mono_ui = mono;
            self.install_fonts(&ctx);
        }
        self.pinch(&ctx);
        self.handle_close_request(&ctx);
        self.share_files(&ctx);
        if let Some((tab, files)) = self.terminal.dropped.take() {
            self.type_paths(tab, &files);
        }
        if std::mem::take(&mut self.settings_reload) {
            self.reload_settings(&ctx);
        }
        self.track_window(&ctx);
        if self.settings.pack_on(coiman_core::packs::ANALYSIS) {
            self.track_activity(&ctx);
        }
        self.pump_environment(&ctx);
        self.pump_run_configs(&ctx);
        self.pump_run_problems(&ctx);
        self.pump_preview(&ctx);
        self.check_baseline();
        self.pump_cpp(&ctx);
        self.pump_repl(&ctx);
        self.pump_run_preview(&ctx);
        self.pump_zoom(&ctx);
        self.pump_bookmarks();
        self.first_step("reading what changed");
        self.pump_prints(&ctx);
        self.pump_auto_save(&ctx);
        self.pump_font_load(&ctx);
        self.pump_symbol_font(&ctx);
        self.refresh_cargo_project(&ctx);
        self.pump_tests(&ctx);
        self.pump_live(&ctx);
        self.pump_constant(&ctx);
        self.pump_motion(&ctx);
        self.pump_likely(&ctx);
        self.pump_spelling(&ctx);
        self.pump_drawing();
        self.pump_markup(&ctx);
        self.pump_shaders(&ctx);
        self.pump_bulb(&ctx);
        self.pump_tree_tools(&ctx);
        self.pump_at_cursor(&ctx);
        self.pump_coverage(&ctx);
        self.periodic_backup(&ctx);
        self.pump_syntax(&ctx);
        self.first_step("checking files");
        self.pump_watcher(&ctx);
        self.pump_lsp(&ctx);
        self.pump_every_file(&ctx);
        self.pump_tag_rename();
        self.pump_git(&ctx);
        self.first_step("language servers and Git");
        self.pump_cargo(&ctx);
        self.pump_stale_problems();
        self.pump_maven(&ctx);
        self.pump_vscode_report();
        self.pump_debug(&ctx);
        self.pump_plugins(&ctx);
        self.first_step("running and extensions");
        // The last terminal's shell exited: close the panel, as VS Code does.
        if self.terminal.pump(&ctx) {
            if self.panel_tab == PanelTab::Terminal {
                self.panel_visible = false;
            }
            self.terminal.detached = false;
        }
        self.pump_macro(&ctx);
        crate::ui::theme::settle_window_icon(&ctx);
        if self.pending_close.is_none() && !self.palette.open && !self.keys_ui.capturing() {
            let mark = self.macro_mark();
            if self.editor_focused(&ctx) {
                self.lsp_keys(&ctx);
            }
            self.handle_shortcuts(&ctx);
            self.macro_watch(mark);
            self.run_mouse_shortcuts(&ctx);
        }

        let mut cmd = None;
        let mut trust_island = None;

        let zen = self.zen_mode;
        self.window_resize_edges(&ctx);
        self.place_tools();
        self.pump_theme_schedule(&ctx);
        self.pump_system_theme(&ctx);
        self.pump_background(&ctx);
        self.log_what_changed(&ctx);
        self.first_step("the theme");
        // What islands stand on.
        ui.painter().rect_filled(ui.max_rect(), 0.0, theme::colors().activity_bg);
        // Everything else keeps clear of a phone's bars and keyboard: egui itself does that only for
        // what floats.
        let clear = ctx.content_rect().intersect(ui.max_rect());
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(clear));
        let ui = &mut page;
        // The title bar stays in Zen mode: it holds the window buttons.
        egui::Panel::top("title_bar").frame(egui::Frame::new().fill(theme::colors().activity_bg)).show(ui, |ui| {
            cmd = cmd.or(self.title_bar(ui));
        });
        if !self.trust_prompt_hidden && self.restricted_folder().is_some() {
            let gaps = theme::island_gaps(true, true, false, true);
            let bar = egui::Panel::top("trust_bar")
                .frame(egui::Frame::NONE.outer_margin(gaps))
                .show_separator_line(!theme::islands())
                .show(ui, |ui| self.trust_bar(ui));
            trust_island = Some(bar.response.rect - gaps);
        }
        self.first_step("the title bar");
        let dock = theme::dock();
        // The phone's keyboard leaves half the screen: the dock makes way for the code.
        let strip = dock && !self.keyboard_up;
        // The dock strip spaces itself from what's above: no gap of their own below them, or
        // the dock sits off the middle of the space it seems to have.
        let gap_below = !(strip && !zen);
        if self.keyboard_up {
            egui::Panel::bottom("phone_keys")
                .exact_size(self.phone_keys.height(ui.max_rect().height()))
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::colors().activity_bg))
                .show(ui, |ui| self.phone_keys.show(ui));
        } else {
            self.phone_keys.hide();
        }
        // Zen mode hides all workbench chrome around the editor.
        if !zen && strip {
            egui::Panel::bottom("dock_strip")
                .exact_size(dock::STRIP_HEIGHT)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::colors().activity_bg))
                .show(ui, |ui| {
                    cmd = cmd.or(self.dock_strip(ui));
                });
        } else if !zen && !dock {
            let status = egui::Panel::bottom("status_bar")
                .frame(egui::Frame::new().fill(theme::colors().status_bg).inner_margin(egui::Margin::symmetric(8, 2)))
                .show_separator_line(false)
                .show(ui, |ui| {
                    cmd = cmd.or(self.status_bar(ui));
                });
            self.tour_spot("status", status.response.rect);

            let rail_frame = egui::Frame::new().fill(theme::colors().activity_bg);
            if theme::islands() {
                shell::layout::edge_panel(false, "tool_rail_left")
                    .exact_size(44.0)
                    .resizable(false)
                    .frame(rail_frame)
                    .show(ui, |ui| {
                        cmd = cmd.or(self.tool_rail(ui, false));
                    });
                let right_w = if self.right_rail_used() { 44.0 } else { 10.0 };
                shell::layout::edge_panel(true, "tool_rail_right")
                    .exact_size(right_w)
                    .resizable(false)
                    .frame(rail_frame)
                    .show(ui, |ui| {
                        cmd = cmd.or(self.tool_rail(ui, true));
                    });
            } else {
                shell::layout::edge_panel(false, "activity_bar")
                    .exact_size(48.0)
                    .resizable(false)
                    .frame(rail_frame)
                    .show(ui, |ui| {
                        cmd = cmd.or(self.activity_bar(ui));
                    });
            }
        }

        self.first_step("the dock or status bar");
        let classic = !theme::islands();
        let mut islands: Vec<egui::Rect> = trust_island.into_iter().collect();
        let (mut sides, mut panels) = (Vec::new(), Vec::new());
        // The Welcome page stands alone, unless the side panel is asked for there.
        if !self.docs.is_empty() {
            self.welcome_sidebar = false;
        }
        if self.upright {
            self.one_page();
        }
        let left_open = self.sidebar_shown() && !zen;
        // In the Dock layout an unpinned tool floats over the code instead (after the editor).
        let floating = dock && (!self.sheet_pinned || self.upright);
        if !left_open && !floating {
            // Slides away, with what it was showing.
            let gaps = dock_edges(theme::island_gaps(false, true, false, gap_below), dock, true);
            let inner = if classic { egui::Margin::symmetric(8, 6) } else { egui::Margin::symmetric(10, 8) };
            let side = self
                .layout
                .side_panel("side_bar")
                .default_size(self.layout.side_width())
                .resizable(true)
                .show_separator_line(classic)
                .frame(theme::island_frame(theme::colors().sidebar_bg, inner, gaps))
                .show_collapsible(ui, &mut false, |ui| self.sidebar(ui));
            let place = side.map(|side| side.response.rect - gaps);
            sides.extend(place);
            islands.extend(place);
        }
        if left_open && !floating {
            // Never let the side bar take more than half the window, whatever it contains.
            let max_side = (ui.available_width() * 0.5).max(200.0);
            let gaps = dock_edges(theme::island_gaps(false, true, false, gap_below), dock, true);
            let inner = if classic { egui::Margin::symmetric(8, 6) } else { egui::Margin::symmetric(10, 8) };
            let max_h = ui.available_height();
            let side = self
                .layout
                .side_panel("side_bar")
                .default_size(self.layout.side_width())
                .size_range(160.0..=max_side)
                .resizable(true)
                .show_separator_line(classic)
                .frame(theme::island_frame(theme::colors().sidebar_bg, inner, gaps))
                .show_collapsible(ui, &mut true, |ui| {
                    ui.set_max_height(max_h);
                    self.sidebar(ui);
                });
            if let Some(side) = &side {
                self.layout.saw_side(&ctx, side.response.rect.width());
            }
            let place = side.map(|side| side.response.rect - gaps);
            if let Some(place) = place.filter(|_| dock)
                && self.pin_chip(&ctx, place, true)
            {
                self.sheet_pinned = false;
            }
            sides.extend(place);
            islands.extend(place);
        }

        self.first_step("the side bar");
        self.agents_prepare();
        // In the Dock layout an unpinned Agents window floats over the code instead (agents_sheet).
        let agents_right = self.agents.is_open()
            && self.settings.workbench.agents_enabled
            && !agents_float(dock, zen, self.agents_pinned);
        if agents_right {
            let agents_id = self.layout.id("agents_panel");
            let agents_maximized = self.agents.maximized;
            let mut agents_panel = shell::layout::edge_panel(true, agents_id)
                .default_size(430.0)
                .size_range(360.0..=980.0)
                .resizable(!agents_maximized);
            if agents_maximized {
                agents_panel = agents_panel.exact_size(ui.available_width().max(200.0));
            }
            let max_h = ui.available_height();
            let frame = if classic {
                egui::Frame::new().fill(theme::colors().sidebar_bg).inner_margin(egui::Margin::symmetric(8, 6))
            } else {
                let gaps = theme::island_gaps(false, false, false, gap_below);
                theme::island_frame(theme::colors().sidebar_bg, egui::Margin::symmetric(10, 8), gaps)
            };
            agents_panel.show_separator_line(classic).frame(frame).show(ui, |ui| {
                ui.set_max_height(max_h);
                self.agents.panel(ui);
            });
            if let Some(path) = self.agents.open_request.take() {
                self.open_file(&path);
            }
            if let Some(path) = self.agents.diff_request.take() {
                self.open_diff(&ctx, &path, false);
            }
            if std::mem::take(&mut self.agents.requests_mcp) {
                self.show_mcp();
            }
            if self.agents.requests_settings {
                self.agents.requests_settings = false;
                self.run_command(&ctx, crate::commands::Command::OpenUserSettings);
            }
        }

        self.first_step("the Agents panel");
        let right_view = self.rails.right_view.filter(|_| !zen && !classic && !dock && !agents_right);
        if right_view.is_some() {
            self.rails.right_last = right_view;
        }
        if let Some(view) = self.rails.right_last.filter(|_| !classic && !dock && !agents_right) {
            let gaps = theme::island_gaps(false, false, false, gap_below);
            let max_side = (ui.available_width() * 0.5).max(200.0);
            let shown = std::mem::replace(&mut self.sidebar_view, view);
            let side = shell::layout::edge_panel(true, "right_bar")
                .default_size(300.0)
                .size_range(160.0..=max_side)
                .resizable(true)
                .show_separator_line(false)
                .frame(theme::island_frame(theme::colors().sidebar_bg, egui::Margin::symmetric(10, 8), gaps))
                .show_collapsible(ui, &mut right_view.is_some(), |ui| self.sidebar(ui));
            // Unless what's in it asked for something else meanwhile.
            if self.sidebar_view == view {
                self.sidebar_view = shown;
            }
            let place = side.map(|side| side.response.rect - gaps);
            sides.extend(place);
            islands.extend(place);
        }
        let panel_floating = self.layout.saved.panel_floating;
        let panel_right = self.rails.panel_right && !panel_floating;
        // A terminal doesn't slide: each step would resize it, and the program in it would redraw.
        let panel_slides = self.panel_tab != PanelTab::Terminal;
        let panel_open = self.panel_visible && !zen;
        // A maximized panel fills the editor's room: no strip of tabs or editor is left.
        let panel_maximized = (self.panel_maximized || self.upright) && panel_open;
        let panel_docked = !panel_floating;
        // Set by the panel's button, drawn inside the panel: it applies from the next frame.
        let restoring = std::mem::take(&mut self.panel_restoring);
        if panel_docked && panel_right && (panel_open || panel_slides) {
            let gaps = theme::island_gaps(false, false, false, gap_below);
            let max_side = (ui.available_width() * 0.7).max(200.0);
            let frame = if self.panel_tab == PanelTab::Terminal {
                dock::terminal_frame(panel_maximized)
            } else if panel_maximized {
                egui::Frame::new().fill(theme::colors().editor_bg).inner_margin(egui::Margin::symmetric(12, 6))
            } else if dock {
                dock::panel_frame()
            } else {
                theme::island_frame(theme::colors().editor_bg, egui::Margin::symmetric(12, 6), gaps)
            };
            let panel = shell::layout::edge_panel(true, self.layout.id("panel_right"))
                .default_size(self.layout.panel_width())
                .size_range(200.0..=max_side)
                .resizable(true)
                .show_separator_line(classic)
                .frame(frame);
            // Maximized: the whole width.
            let panel = if panel_maximized {
                panel.exact_size(ui.available_width().max(200.0))
            } else if restoring {
                panel.exact_size(self.layout.panel_width())
            } else {
                panel
            };
            // Its button may restore it during this frame: the big size isn't the one to keep.
            let was_maximized = panel_maximized;
            let panel = panel.show_collapsible(ui, &mut { panel_open }, |ui| self.panel(ui));
            if let Some(panel) = panel.as_ref().filter(|_| panel_open && !was_maximized && !self.panel_maximized) {
                self.layout.saw_panel(&ctx, panel.response.rect.size(), true);
            }
            let place = panel.map(|panel| {
                panel.response.rect
                    - if panel_maximized || self.panel_tab == PanelTab::Terminal { egui::Margin::ZERO } else { gaps }
            });
            panels.extend(place);
            islands.extend(place);
        }
        if panel_docked && !panel_right && (panel_open || panel_slides) {
            let gaps = if dock {
                egui::Margin { left: 8, right: 8, top: 6, bottom: 0 }
            } else {
                theme::island_gaps(false, true, true, true)
            };
            let frame = if self.panel_tab == PanelTab::Terminal {
                dock::terminal_frame(panel_maximized)
            } else if panel_maximized {
                egui::Frame::new().fill(theme::colors().editor_bg).inner_margin(egui::Margin::symmetric(12, 6))
            } else if dock {
                dock::panel_frame()
            } else {
                theme::island_frame(theme::colors().editor_bg, egui::Margin::symmetric(12, 6), gaps)
            };
            let panel = egui::Panel::bottom(self.layout.id("panel"))
                .default_size(self.layout.panel_height())
                .size_range(120.0..=f32::INFINITY)
                .resizable(true)
                .show_separator_line(classic)
                .frame(frame);
            // Maximized: the whole height, up to the title bar.
            let panel = if panel_maximized {
                panel.exact_size(ui.available_height().max(120.0))
            } else if restoring {
                panel.exact_size(self.layout.panel_height())
            } else {
                panel
            };
            // Its button may restore it during this frame: the big size isn't the one to keep.
            let was_maximized = panel_maximized;
            let panel = panel.show_collapsible(ui, &mut { panel_open }, |ui| self.panel(ui));
            if let Some(panel) = panel.as_ref().filter(|_| panel_open && !was_maximized && !self.panel_maximized) {
                self.layout.saw_panel(&ctx, panel.response.rect.size(), false);
            }
            let place = panel.map(|panel| {
                panel.response.rect
                    - if panel_maximized || self.panel_tab == PanelTab::Terminal { egui::Margin::ZERO } else { gaps }
            });
            panels.extend(place);
            islands.extend(place);
        }

        self.first_step("the panels");
        // In the Dock layout nothing stands to the editor's left (no tool rail) unless the side
        // bar does: then it keeps the window's edge itself.
        let side_in_layout = left_open && !floating;
        let gaps = theme::island_gaps(zen, true, false, gap_below && !(self.panel_visible && !zen && !panel_right));
        let gaps = if zen { gaps } else { dock_edges(gaps, dock, !side_in_layout) };
        let frame = theme::island_frame(theme::colors().editor_bg, egui::Margin::ZERO, gaps);
        // Under a panel that fills the page there's no room for it: only its corners would show.
        let frame = if panel_maximized { egui::Frame::NONE } else { frame };
        if let Some(r) = self.tour.step.map(|_| ui.available_rect_before_wrap()) {
            self.tour_spot("editor", r.shrink(8.0));
        }
        let central = egui::CentralPanel::no_frame().frame(frame).show(ui, |ui| {
            self.app_window_beside(ui);
            if self.showing_settings_tab() {
                egui::Frame::new().fill(theme::tab_bar_bg()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.tab_bar(ui);
                });
                self.settings_tab_view(ui);
                return;
            }
            if self.docs.is_empty() {
                if self.git.diff.is_some() {
                    self.diff_view(ui);
                    return;
                }
                if let Some(path) = self.log_to_open.take() {
                    self.open_log_view(ui.ctx(), &path);
                }
                if !self.view_tabs().is_empty() {
                    egui::Frame::new().fill(theme::tab_bar_bg()).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        self.tab_bar(ui);
                    });
                }
                if self.log_view(ui)
                    || self.bytes_view(ui)
                    || self.image_view(ui)
                    || self.app_window_view(ui)
                    || self.file_manager_view(ui)
                {
                    return;
                }
                cmd = cmd.or(self.welcome(ui));
                return;
            }
            egui::Frame::new().fill(theme::tab_bar_bg()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.tab_bar(ui);
            });
            // These speak of the file behind, not of a view showing over it.
            let view_showing = self.view_tabs().iter().any(|t| t.2);
            // The find box sits on the file-name row, at the editor's right edge.
            self.find.bar_rect = if !zen && !view_showing { self.breadcrumbs(ui) } else { None };
            self.disk_conflict_bar(ui);
            self.hidden_bar(ui);
            self.lock_bar(ui);
            if !view_showing {
                self.lsp_offer_bar(ui);
                self.glyph_bar(ui);
            }
            let opts = editor_view::Options {
                font_size: self.font_size,
                spacing: editor_view::Spacing::from_settings(&self.settings.editor),
                word_wrap: self.word_wrap,
                indent_guides: self.settings.editor.indent_guides,
                rainbow_brackets: self.settings.editor.bracket_pair_colorization,
                active_indent_guide: self.settings.editor.highlight_active_indentation,
                matching_tags: self.settings.editor.matching_tags,
                bracket_pair_guides: self.settings.editor.bracket_pair_guides,
                block_cursor: false,
                caret: editor_view::Caret::from_settings(&self.settings.editor),
                smooth_scrolling: self.settings.editor.smooth_scrolling,
                sticky_scroll: self.settings.editor.sticky_scroll,
                minimap: self.settings.editor.minimap,
                // A joined sign has no room between its letters.
                ligatures: self.settings.editor.font_ligatures && self.settings.editor.letter_spacing <= 0.0,
                pane: 0,
                active: true,
            };
            if self.git.diff.is_some() {
                self.diff_view(ui);
                return;
            }
            if let Some(path) = self.log_to_open.take() {
                self.open_log_view(ui.ctx(), &path);
            }
            if self.log_view(ui)
                || self.bytes_view(ui)
                || self.image_view(ui)
                || self.app_window_view(ui)
                || self.file_manager_view(ui)
                || self.table_view(ui)
            {
                return;
            }
            self.markdown_preview(ui);
            self.page_preview_ui(ui);
            self.data_tree_ui(ui);
            self.svg_preview_ui(ui);
            self.at_cursor_side(ui);
            let (active_rect, other_rect) = self.split_rects(ui);
            self.find.editor_rect = Some(active_rect);
            let mut active_ui = ui.new_child(egui::UiBuilder::new().max_rect(active_rect));
            let pane = self.active_pane();
            let mut deco = self.decorations(self.active);
            self.font_names_decorate(&ctx, self.active, &mut deco);
            deco.bulb = self.bulb_at(self.active);
            // Text typed this frame (the editor reads events without consuming them).
            let typed: String = ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| if let egui::Event::Text(t) = e { Some(t.as_str()) } else { None })
                    .collect()
            });
            if let Some(doc) = self.docs.get_mut(self.active) {
                // Switching files starts Vim afresh in normal mode on the new cursor.
                if let Some(vim) = &mut self.vim
                    && self.vim_doc != Some(doc.uid)
                {
                    vim.reset(&mut doc.buffer);
                    self.vim_doc = Some(doc.uid);
                }
                let block_cursor = self.vim.as_ref().is_some_and(coiman_core::editor::vim::Vim::block_cursor);
                let was_typing = self.vim.as_ref().is_none_or(|v| v.mode() == coiman_core::editor::vim::Mode::Insert);
                // Columns mean nothing once lines wrap.
                let wrap = opts.word_wrap && !doc.large && deco.dim_columns.is_empty();
                let opts = editor_view::Options { word_wrap: wrap, block_cursor, pane, ..opts };
                let view = self.views.entry(doc.uid).or_default();
                view.recorder = self.macros.recorder.take();
                let mut out = editor_view::show(&mut active_ui, doc, view, opts, &deco, self.vim.as_mut());
                self.macros.recorder = view.recorder.take();
                for effect in std::mem::take(&mut out.vim_effects) {
                    self.vim_effect(&ctx, effect);
                }
                if let Some((line, pos)) = out.change_click {
                    self.open_hunk_popup(line, pos);
                }
                if let Some(line) = out.run_click {
                    self.run_test_at_line(&ctx, line);
                }
                if let Some(at) = out.context_click {
                    self.open_editor_menu(at);
                }
                if out.bulb_click {
                    self.request_code_actions();
                }
                if let Some((line, into)) = out.lens_click {
                    self.click_code_lens(&ctx, line, into);
                }
                if let Some(line) = out.breakpoint_click.filter(|_| self.can_debug()) {
                    self.toggle_breakpoint(line);
                }
                // Vim commands arrive as text too; only insert-mode typing drives completion.
                let typing =
                    was_typing && self.vim.as_ref().is_none_or(|v| v.mode() == coiman_core::editor::vim::Mode::Insert);
                if !typing {
                    self.close_completion();
                }
                let bar = out.touch_bar;
                self.after_editor(&ctx, out, if typing { &typed } else { "" });
                self.touch_bar_ui(&ctx, bar, active_ui.max_rect());
            }
            if let Some(rect) = other_rect {
                self.other_pane(ui, rect, opts);
            }
        });
        self.first_step("the editor");
        if floating && !zen {
            self.side_sheet(&ctx, central.response.rect - gaps, left_open);
        }
        if agents_float(dock, zen, self.agents_pinned) {
            self.agents_sheet(&ctx, central.response.rect - gaps);
        }
        if panel_floating && panel_open {
            self.panel_window(&ctx, central.response.rect - gaps);
        }
        let places = look::Places { editor: central.response.rect - gaps, sides, panels };
        self.paint_background(&ctx, &places);
        if !classic {
            // Under a panel that fills the page there's nothing of it to round.
            if !panel_maximized {
                islands.push(central.response.rect - gaps);
            }
            theme::round_island_corners(&ctx, &islands);
        }
        self.first_step("the background");
        let mark = self.macro_mark();
        self.lsp_popups(&ctx);
        self.macro_watch(mark);
        self.font_preview_ui(&ctx);
        self.lsp_room(&ctx);
        self.run_history_window(&ctx);
        self.snapshots_window(&ctx);
        self.new_plugin_window(&ctx);
        self.notebook_window(&ctx);
        self.mcp_window(&ctx);
        self.properties_window(&ctx);
        self.plugin_pick_window(&ctx);
        self.plugin_graph_window(&ctx);
        self.open_vsx_window(&ctx);
        self.merge_conflicts_window(&ctx);
        self.doctor_window(&ctx);
        self.setup_page_window(&ctx);
        self.settings_window(&ctx);
        self.git_sign_in_window(&ctx);
        self.keys_window(&ctx);
        self.snippets_window(&ctx);
        self.web_windows(&ctx);
        self.cpp_window(&ctx);
        self.prints_window(&ctx);
        self.git_popups(&ctx);
        self.editor_menu_ui(&ctx);
        self.terminal_window(&ctx);
        self.find_overlay(&ctx);
        self.pump_session();

        self.first_step("the windows");
        if self.palette.open {
            self.palette.plugin_commands = self.plugin_commands();
            self.palette.packs_off =
                coiman_core::packs::PACKS.iter().map(|p| p.id).filter(|id| !self.settings.pack_on(id)).collect();
            self.palette.unavailable =
                if self.agents_available() { Vec::new() } else { vec![crate::commands::Command::ShowAgents] };
            if !coiman_core::platform::SMALL {
                self.palette.unavailable.push(crate::commands::Command::SetUpLanguages);
            }
            self.palette.hidden_commands = if self.cargo_project {
                &[]
            } else if self.can_debug() {
                cargo::TESTING_ONLY
            } else {
                cargo::CARGO_ONLY
            };
        }
        self.pump_workspace_symbols();
        self.pump_chosen(&ctx);
        if std::mem::take(&mut self.refocus_after_palette)
            && ctx.memory(|m| m.focused().is_none())
            && let Some(doc) = self.docs.get_mut(self.active)
        {
            doc.request_focus = true;
            ctx.request_repaint();
        }
        let palette_was_open = self.palette.open;
        let picked = self.palette.ui(&ctx, &mut self.finder, &self.keymap);
        match picked {
            Some(PaletteResult::OpenFile(path)) => self.open_file(&path),
            Some(PaletteResult::OpenAt(path, line, cols)) => {
                self.open_file(&path);
                if let Some(doc) = self.active_doc() {
                    let line = line.saturating_sub(1).min(doc.buffer.len_lines() - 1);
                    let (start, end) = (doc.buffer.line_start(line), doc.buffer.line_end(line));
                    doc.select((start + cols.0).min(end), (start + cols.1).min(end));
                }
            }
            Some(PaletteResult::OpenSetting(label)) => self.show_setting(&label),
            Some(PaletteResult::Run(c)) => cmd = Some(c),
            Some(PaletteResult::WorkspaceSymbol(i)) => self.picked_workspace_symbol(i),
            Some(PaletteResult::RunPlugin(key)) => self.run_plugin_command(&key),
            Some(PaletteResult::Picked(kind, label)) => {
                // What's chosen applies from the settings; the preview needn't be undone.
                if kind == crate::ui::palette::PickerKind::Theme {
                    self.theme_preview = None;
                }
                self.handle_pick(&ctx, kind, &label)
            }
            Some(PaletteResult::Remove(crate::ui::palette::PickerKind::Recent, label)) => {
                self.remove_recent(std::path::Path::new(&label))
            }
            Some(PaletteResult::Remove(..)) => {}
            Some(PaletteResult::Input(InputKind::Rename, name)) => self.finish_rename(&name),
            Some(PaletteResult::Input(InputKind::NewFile, name)) => self.finish_new_path(&name, false),
            Some(PaletteResult::Input(InputKind::NewFolder, name)) => self.finish_new_path(&name, true),
            Some(PaletteResult::Input(InputKind::RenamePath, name)) => self.finish_rename_path(&name),
            Some(PaletteResult::Input(InputKind::TabGroupNew, name)) => self.tab_group_named(true, &name),
            Some(PaletteResult::Input(InputKind::TabGroupRename, name)) => self.tab_group_named(false, &name),
            Some(PaletteResult::Input(InputKind::NewBranch, name)) => self.switch_branch(&ctx, name, true),
            Some(PaletteResult::Input(InputKind::CloneUrl, url)) => self.git_clone_to(&ctx, &url),
            Some(PaletteResult::Input(InputKind::GitHubName, name)) => self.git_publish_named(&name),
            Some(PaletteResult::Input(InputKind::BreakpointCondition, text)) => {
                self.finish_breakpoint_edit(false, &text)
            }
            Some(PaletteResult::Input(InputKind::Logpoint, text)) => self.finish_breakpoint_edit(true, &text),
            Some(PaletteResult::Input(InputKind::MavenGoal, text)) => self.maven_goal_typed(&ctx, &text),
            Some(PaletteResult::Input(InputKind::MavenSearch, text)) => self.maven_search(&ctx, &text),
            Some(PaletteResult::Input(InputKind::MavenGroupId, text)) => self.maven_group_typed(&text),
            Some(PaletteResult::Input(InputKind::MavenArtifactId, text)) => self.maven_artifact_typed(&ctx, &text),
            Some(PaletteResult::Input(InputKind::MacroTimes, text)) => self.macro_times_typed(&ctx, &text),
            Some(PaletteResult::Input(InputKind::MacroName, name)) => self.macro_save_as(&name),
            Some(PaletteResult::GoToLine(line)) if line > 0 => {
                if let Some(doc) = self.active_doc() {
                    doc.goto_line(line);
                }
            }
            _ => {}
        }

        self.first_step("the palette");
        self.preview_theme(&ctx);
        self.recolor_semantic_tokens();
        self.restore_terminals(&ctx);
        self.close_dialog(&ctx);
        self.run_refusal_ui(&ctx);
        self.interrupted_saves_ui(&ctx);
        self.stopped_work_ui(&ctx);
        self.can_run_window(&ctx);
        self.terminal.paste_prompt(&ctx);
        self.first_step("restoring");
        self.take_file_drops(&ctx);
        cmd = cmd.or(self.tour_ui(&ctx));

        if let Some(c) = cmd {
            self.run_command(&ctx, c);
        }
        // After the command, which may have opened the palette again as a picker.
        if palette_was_open && !self.palette.open {
            ctx.memory_mut(|m| m.stop_text_input());
            self.refocus_after_palette = true;
            ctx.request_repaint();
        }
        self.first_step("commands");
        self.update_title(&ctx);
        self.fit_to_screen(&ctx);
        self.first_step("the window's title");
        if let Some(started) = self.first_frame_from.take() {
            coiman_core::applog::info(&format!("startup: first frame after {} ms", started.elapsed().as_millis()));
        }
        if let Some((started, window_ready, file)) = self.startup_probe.take() {
            // "<ms until window ready> <ms until first frame>"
            let _ = std::fs::write(file, format!("{} {}", window_ready.as_millis(), started.elapsed().as_millis()));
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl CodeApp {
    /// Logs what of the first frame took long, up to here since the last call. Nothing later.
    fn first_step(&mut self, what: &str) {
        if self.first_frame_from.is_some() {
            let clock = self.first_frame_step.get_or_insert_with(std::time::Instant::now);
            slow_step(what, clock);
        }
    }

    /// A window opened larger than the screen (the default size, or one saved on a bigger
    /// screen) is maximized instead of running off its edges. Checked once, as soon as the
    /// screen's size is known.
    fn fit_to_screen(&mut self, ctx: &egui::Context) {
        if self.fitted_to_screen {
            return;
        }
        let (screen, window, maximized) =
            ctx.input(|i| (i.viewport().monitor_size, i.viewport().inner_rect, i.viewport().maximized));
        let (Some(screen), Some(window)) = (screen, window) else { return };
        self.fitted_to_screen = true;
        if maximized != Some(true) && larger_than(window.size(), screen) {
            coiman_core::applog::info("the window was larger than the screen: maximized");
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
    }
}

/// Whether a window of `size` runs past a screen of `screen`, either way.
fn larger_than(size: egui::Vec2, screen: egui::Vec2) -> bool {
    screen.x > 0.0 && screen.y > 0.0 && (size.x > screen.x || size.y > screen.y)
}

/// Logs a step of starting that took 50 ms or more, so a slow start shows where.
pub(crate) fn slow_step(what: &str, clock: &mut std::time::Instant) {
    let took = clock.elapsed();
    if took.as_millis() >= 50 {
        coiman_core::applog::info(&format!("startup: {what} took {} ms", took.as_millis()));
    }
    *clock = std::time::Instant::now();
}

/// A callback that wakes the UI from a background thread.
fn repaint(ctx: &egui::Context) -> impl Fn() + Send + Sync + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}

/// In the Dock layout, an island keeps the gap the docked panel keeps from the window's sides:
/// on its right, and on its left when it's the first thing there (`at_left`). There's no tool
/// rail on the left to keep it.
fn dock_edges(gaps: egui::Margin, dock: bool, at_left: bool) -> egui::Margin {
    if !dock || !theme::islands() {
        return gaps;
    }
    const EDGE: i8 = 8;
    egui::Margin { left: if at_left { EDGE } else { gaps.left }, right: EDGE, ..gaps }
}

/// How wide a new Agents window opens. The reference's 820px was too wide for
/// most screens: 2.2x smaller leaves room for the code beside it.
pub(crate) const AGENTS_DEFAULT_WIDTH: f32 = 820.0 / 2.2;

/// In the Dock layout the Agents window floats over the code unless it is pinned.
#[allow(dead_code)]
fn agents_float(dock: bool, zen: bool, pinned: bool) -> bool {
    dock && !zen && !pinned
}

#[cfg(test)]
mod screen_tests {
    use super::larger_than;
    use egui::vec2;

    /// Too wide or too tall counts; a fitting window, or an unknown screen, doesn't.
    #[test]
    fn a_window_past_the_screen_is_found() {
        assert!(larger_than(vec2(1280.0, 800.0), vec2(1024.0, 768.0)));
        assert!(larger_than(vec2(1000.0, 800.0), vec2(1024.0, 768.0)));
        assert!(!larger_than(vec2(1280.0, 800.0), vec2(1920.0, 1080.0)));
        assert!(!larger_than(vec2(1280.0, 800.0), vec2(0.0, 0.0)));
    }
}
