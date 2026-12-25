//! Macros in the workbench: recording what's done in the editor, replaying it a slice of a
//! frame at a time, and the saved ones. Vim and Helix modes have their own.

use std::time::{Duration, Instant};

use coiman_core::editor::macro_file::{self, Saved};
use coiman_core::editor::macros::{self, Mark, Player, Recorder, Step, Times, Turn, Why};
use coiman_core::project::trust;
use eframe::egui::{self, Event, Key};

use crate::app::CodeApp;
use crate::buffer::Buffer;
use crate::commands::{COMMANDS, Command};
use crate::ui::palette::{InputKind, PickerKind};

/// How long one slice of a replay may hold a frame up.
const SLICE: Duration = Duration::from_millis(8);

/// A macro being replayed on the document `uid`.
struct Replay {
    uid: u64,
    player: Player,
    /// How the last slice left the document: anything else means someone else changed it.
    left: Mark,
}

#[derive(Default)]
pub(crate) struct Macros {
    pub(crate) recorder: Option<Recorder>,
    /// The document recorded in last.
    uid: u64,
    /// The macro to replay: the last recorded, or the last saved one run.
    last: Vec<Step>,
    replay: Option<Replay>,
    /// A command ran since the mark was taken, and was looked at.
    saw: bool,
}

/// Where a document stood, to see what changed it.
pub(crate) type DocMark = Option<(u64, Mark)>;

/// Commands that only open a list or a window: what's chosen there is recorded, or isn't an edit.
fn only_opens(cmd: Command) -> bool {
    matches!(
        cmd,
        Command::CommandPalette
            | Command::QuickOpen
            | Command::SearchEverywhere
            | Command::InsertSnippet
            | Command::InsertSymbol
            | Command::InsertEmoji
            | Command::TriggerSuggest
            | Command::ShowHover
    )
}

/// Takes steps until one needs a command run, the macro ends or `until` has come.
fn advance(player: &mut Player, b: &mut Buffer, until: Instant) -> Option<Turn> {
    loop {
        match player.turn(b) {
            Turn::Went if Instant::now() >= until => return None,
            Turn::Went => {}
            turn => return Some(turn),
        }
    }
}

impl CodeApp {
    pub(crate) fn macro_start(&mut self) {
        if self.vim.is_some() {
            self.status = Some(t!("Vim and Helix modes record macros of their own (q and Q)").to_owned());
            return;
        }
        if self.macros.recorder.is_some() || self.macros.replay.is_some() {
            self.status = Some(t!("A macro is being recorded or replayed already").to_owned());
            return;
        }
        let Some(doc) = self.docs.get_mut(self.active) else {
            self.status = Some(t!("Open a file to record a macro in it").to_owned());
            return;
        };
        self.macros.recorder = Some(Recorder::start(&mut doc.buffer));
        self.macros.uid = doc.uid;
        doc.request_focus = true;
        // An unfinished snippet's places aren't part of the macro.
        self.snippet_stops = None;
        self.status = Some(t!("Recording a macro: Macro: Stop Recording ends it").to_owned());
    }

    /// Ends the recording, or the replay.
    pub(crate) fn macro_stop(&mut self) {
        if self.macros.replay.is_some() {
            self.macro_end(&Why::Cancelled);
            return;
        }
        let Some(recorder) = self.macros.recorder.take() else {
            self.status = Some(t!("No macro is being recorded").to_owned());
            return;
        };
        let (steps, said) = recorder.finish();
        if !steps.is_empty() {
            self.macros.last = steps;
        }
        self.status = Some(said);
    }

    pub(crate) fn macro_replay(&mut self, ctx: &egui::Context, times: Times) {
        if self.macros.last.is_empty() {
            self.status = Some(t!("No macro has been recorded yet").to_owned());
            return;
        }
        let steps = std::mem::take(&mut self.macros.last);
        self.macro_run(ctx, &steps, times);
        self.macros.last = steps;
    }

    fn macro_run(&mut self, ctx: &egui::Context, steps: &[Step], times: Times) {
        if self.vim.is_some() {
            self.status = Some(t!("Macros are for the plain editor: Vim and Helix modes have their own").to_owned());
            return;
        }
        if self.macros.recorder.is_some() {
            self.status = Some(t!("Stop recording before replaying a macro").to_owned());
            return;
        }
        if self.macros.replay.is_some() {
            self.status = Some(t!("A macro is being replayed already").to_owned());
            return;
        }
        self.close_completion();
        let Some(doc) = self.docs.get_mut(self.active) else {
            self.status = Some(t!("Open a file to replay a macro in it").to_owned());
            return;
        };
        if doc.buffer.read_only {
            self.status = Some(t!("This document is read-only").to_owned());
            return;
        }
        doc.request_focus = true;
        let player = Player::new(steps, times, &mut doc.buffer);
        self.macros.replay = Some(Replay { uid: doc.uid, player, left: Mark::new(&doc.buffer) });
        self.macro_slice(ctx);
    }

    /// Replays for a moment, and asks for another frame when there's more.
    fn macro_slice(&mut self, ctx: &egui::Context) {
        let until = Instant::now() + SLICE;
        // Nothing here renames a tag's partner or goes to a snippet's next place.
        self.tag_watch = None;
        self.snippet_stops = None;
        loop {
            let Some(mut replay) = self.macros.replay.take() else { return };
            let Some(doc) = self.docs.get_mut(self.active).filter(|d| d.uid == replay.uid) else {
                self.macros.replay = Some(replay);
                self.macro_end(&Why::Cancelled);
                return;
            };
            let turn = advance(&mut replay.player, &mut doc.buffer, until);
            let turn = match turn {
                Some(Turn::Run(cmd)) => {
                    self.run_command_now(ctx, cmd);
                    let doc = self.docs.get_mut(self.active).filter(|d| d.uid == replay.uid);
                    Some(doc.map_or(Turn::Ended(Why::Cancelled), |d| replay.player.ran(&d.buffer)))
                }
                turn => turn,
            };
            if let Some(doc) = self.docs.get_mut(self.active).filter(|d| d.uid == replay.uid) {
                replay.left = Mark::new(&doc.buffer);
                doc.reveal = true;
            }
            self.macros.replay = Some(replay);
            match turn {
                Some(Turn::Ended(why)) => {
                    self.macro_end(&why);
                    return;
                }
                Some(_) if Instant::now() < until => {}
                _ => {
                    ctx.request_repaint();
                    return;
                }
            }
        }
    }

    fn macro_end(&mut self, why: &Why) {
        let Some(replay) = self.macros.replay.take() else { return };
        // Its document may have been closed.
        if let Some(doc) = self.docs.iter_mut().find(|d| d.uid == replay.uid) {
            self.status = Some(replay.player.finish(&mut doc.buffer, why));
            doc.reveal = true;
        }
    }

    /// Each frame, before its keys: goes on with a replay, or ends what can't go on.
    pub(crate) fn pump_macro(&mut self, ctx: &egui::Context) {
        if let Some(recorder) = &mut self.macros.recorder {
            let uid = self.docs.get(self.active).map_or(0, |d| d.uid);
            if uid != self.macros.uid {
                self.macros.uid = uid;
                recorder.leave_out("going to another file");
            }
            if recorder.full() || self.vim.is_some() || self.docs.is_empty() {
                self.macro_stop();
            }
        }
        let Some(replay) = &self.macros.replay else { return };
        let doc = self.docs.get(self.active).filter(|d| d.uid == replay.uid);
        let as_left = doc.is_some_and(|d| !replay.left.changed(&d.buffer));
        // Keys wait for the replay to end; Escape ends it.
        let mut escape = false;
        if self.editor_focused(ctx) {
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    escape |= matches!(e, Event::Key { key: Key::Escape, pressed: true, .. });
                    !matches!(
                        e,
                        Event::Key { .. } | Event::Text(_) | Event::Paste(_) | Event::Copy | Event::Cut | Event::Ime(_)
                    )
                });
            });
        }
        if escape || !as_left {
            self.macro_end(&Why::Cancelled);
        } else {
            self.macro_slice(ctx);
        }
    }

    /// Where the active document stands, while recording.
    pub(crate) fn macro_mark(&mut self) -> DocMark {
        self.macros.recorder.as_ref()?;
        self.macros.saw = false;
        self.docs.get(self.active).map(|d| (d.uid, Mark::new(&d.buffer)))
    }

    /// Records what the app did itself since `mark`: a completion, a snippet, an abbreviation.
    pub(crate) fn macro_watch(&mut self, mark: DocMark) {
        let (Some((uid, mark)), Some(recorder)) = (mark, &mut self.macros.recorder) else { return };
        if std::mem::take(&mut self.macros.saw) {
            return;
        }
        if let Some(doc) = self.docs.get(self.active).filter(|d| d.uid == uid) {
            recorder.watch(&mark, &doc.buffer);
        }
    }

    /// Records a command that ran, if macros record it.
    pub(crate) fn macro_saw_command(&mut self, cmd: Command, mark: DocMark) {
        let Some(recorder) = &mut self.macros.recorder else { return };
        self.macros.saw = true;
        if macros::is_macro_command(cmd) || only_opens(cmd) {
            return;
        }
        if macros::recordable(cmd) {
            let doc = self.docs.get(self.active);
            let acted = mark.zip(doc).is_some_and(|((uid, m), d)| d.uid == uid && m.changed(&d.buffer));
            recorder.command(cmd, acted);
        } else {
            recorder.leave_out(COMMANDS.iter().find(|(c, _)| *c == cmd).map_or("a command", |(_, title)| title));
        }
    }

    /// The sign in the status bar, and what it says when pointed at.
    pub(crate) fn macro_label(&self) -> Option<(String, &'static str)> {
        if self.macros.replay.is_some() {
            return Some((t!("Replaying macro").to_owned(), t!("Click or press Escape to stop")));
        }
        self.macros.recorder.as_ref().map(|_| (t!("● Recording macro").to_owned(), t!("Click to stop recording")))
    }

    // ----- counts and names ----------------------------------------------------------

    pub(crate) fn macro_ask_times(&mut self) {
        if self.macros.last.is_empty() {
            self.status = Some(t!("No macro has been recorded yet").to_owned());
            return;
        }
        self.palette.show_input(
            InputKind::MacroTimes,
            "",
            t!("How many times, or end to go on to the end of the file, then Enter"),
        );
    }

    pub(crate) fn macro_times_typed(&mut self, ctx: &egui::Context, text: &str) {
        match Times::parse(text) {
            Ok(times) => self.macro_replay(ctx, times),
            Err(e) => self.status = Some(e),
        }
    }

    pub(crate) fn macro_ask_name(&mut self) {
        if self.macros.last.is_empty() {
            self.status = Some(t!("No macro has been recorded yet").to_owned());
            return;
        }
        self.palette.show_input(
            InputKind::MacroName,
            "",
            t!("The macro's name, then Enter (one of that name is replaced)"),
        );
    }

    pub(crate) fn macro_save_as(&mut self, name: &str) {
        let Some(path) = macro_file::file_path() else {
            self.status = Some(t!("No config directory available").to_owned());
            return;
        };
        self.status = Some(match macro_file::save(&path, name, &self.macros.last) {
            Ok(()) => t!("Saved the macro {name}: Macro: Run Saved runs it", name = name),
            Err(e) => e,
        });
    }

    /// Yours, and the project's when its folder is trusted. What's wrong goes to the status bar.
    fn saved_macros(&mut self) -> Vec<Saved> {
        let root = self.explorer.root.as_deref().filter(|r| trust::is_trusted(r));
        let project = root.map(macro_file::project_path);
        let (list, problems) = macro_file::load(macro_file::file_path().as_deref(), project.as_deref());
        if !problems.is_empty() {
            self.status = Some(problems.join("; "));
        }
        list
    }

    pub(crate) fn macro_pick_saved(&mut self) {
        let list = self.saved_macros();
        if list.is_empty() {
            if self.macro_file_fine() {
                self.status = Some(t!("No macros saved yet: record one, then Macro: Save...").to_owned());
            }
            return;
        }
        let labels = list.iter().map(Saved::label).collect();
        self.palette.show_picker(PickerKind::Macro, labels, "", t!("Run a saved macro"));
    }

    /// Whether reading the saved macros found nothing wrong.
    fn macro_file_fine(&self) -> bool {
        let root = self.explorer.root.as_deref().filter(|r| trust::is_trusted(r));
        let project = root.map(macro_file::project_path);
        macro_file::load(macro_file::file_path().as_deref(), project.as_deref()).1.is_empty()
    }

    pub(crate) fn macro_run_label(&mut self, ctx: &egui::Context, label: &str) {
        if let Some(found) = self.saved_macros().into_iter().find(|m| m.label() == label) {
            self.macro_run_found(ctx, found);
        }
    }

    /// Runs a saved macro by its name, for a key. Yours wins over the project's.
    pub(crate) fn macro_run_saved(&mut self, ctx: &egui::Context, name: &str) {
        self.status = None;
        match self.saved_macros().into_iter().find(|m| m.name == name) {
            Some(found) => self.macro_run_found(ctx, found),
            None => {
                let why = self.status.take().map(|e| format!(" ({e})")).unwrap_or_default();
                self.status = Some(t!("No saved macro is called {name}{why}", name = name, why = why));
            }
        }
    }

    fn macro_run_found(&mut self, ctx: &egui::Context, found: Saved) {
        self.macro_run(ctx, &found.steps, Times::Count(1));
        if self.macros.recorder.is_none() {
            self.macros.last = found.steps;
        }
    }

    pub(crate) fn macro_edit_saved(&mut self) {
        self.open_config_file(macro_file::file_path(), macro_file::HEADER.to_owned());
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::buffer::Selection;
    use crate::document::Document;
    use crate::ui::editor_view::{self, Decorations, Options, ViewState};
    use eframe::egui::{Modifiers, Pos2, Rect, Vec2};

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    fn text(t: &str) -> Event {
        Event::Text(t.to_owned())
    }

    /// Draws the editor with `events` as a frame's input.
    fn frame(ctx: &egui::Context, doc: &mut Document, view: &mut ViewState, events: Vec<Event>) {
        let time = ctx.input(|i| i.time) + 1.0 / 60.0;
        frame_at(ctx, doc, view, events, time);
    }

    /// The editor alone, for one frame.
    pub(in crate::app::editor) fn frame_at(
        ctx: &egui::Context,
        doc: &mut Document,
        view: &mut ViewState,
        events: Vec<Event>,
        time: f64,
    ) -> editor_view::Output {
        let screen = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0)));
        let input =
            egui::RawInput { events, screen_rect: screen, time: Some(time), focused: true, ..Default::default() };
        let mut out = None;
        let mut output = ctx.run_ui(input, |ui| {
            let opts = Options {
                font_size: 14.0,
                spacing: Default::default(),
                word_wrap: false,
                indent_guides: false,
                active_indent_guide: false,
                rainbow_brackets: false,
                matching_tags: false,
                bracket_pair_guides: false,
                block_cursor: false,
                caret: Default::default(),
                smooth_scrolling: false,
                sticky_scroll: false,
                minimap: false,
                ligatures: false,
                pane: 0,
                active: true,
            };
            out = Some(editor_view::show(ui, doc, view, opts, &Decorations::default(), None));
        });
        output.textures_delta.clear();
        out.expect("drawn")
    }

    fn run(doc: &mut Document, steps: &[Step], times: Times) -> Why {
        let mut player = Player::new(steps, times, &mut doc.buffer);
        let later = Instant::now() + Duration::from_secs(60);
        let Some(Turn::Ended(why)) = advance(&mut player, &mut doc.buffer, later) else { panic!("it goes on") };
        player.finish(&mut doc.buffer, &why);
        why
    }

    /// Keys drawn through the editor are recorded, act as they always do, and replay the same.
    #[test]
    fn keys_in_the_editor_are_recorded_and_replayed() {
        let ctx = egui::Context::default();
        let mut doc = Document::untitled_with(1, "one\ntwo\nthree\n");
        doc.request_focus = true;
        let mut view = ViewState::default();
        frame(&ctx, &mut doc, &mut view, vec![]);
        frame(&ctx, &mut doc, &mut view, vec![text("z")]);
        view.recorder = Some(Recorder::start(&mut doc.buffer));
        let none = Modifiers::NONE;
        frame(&ctx, &mut doc, &mut view, vec![key(Key::Backspace, none), key(Key::End, none)]);
        frame(&ctx, &mut doc, &mut view, vec![text("("), text("x"), text(")")]);
        // Select it and cut it, put it at the line's start.
        frame(&ctx, &mut doc, &mut view, vec![key(Key::ArrowLeft, Modifiers::SHIFT); 3]);
        frame(&ctx, &mut doc, &mut view, vec![Event::Cut]);
        frame(&ctx, &mut doc, &mut view, vec![key(Key::Home, none), Event::Paste("(x)".into())]);
        frame(&ctx, &mut doc, &mut view, vec![key(Key::ArrowDown, none), key(Key::Home, none)]);
        // A key that isn't the editor's is nobody's step.
        frame(&ctx, &mut doc, &mut view, vec![key(Key::F7, none)]);
        assert_eq!(doc.buffer.text(), "(x)one\ntwo\nthree\n");
        let (steps, said) = view.recorder.take().unwrap().finish();
        let lines: Vec<String> = steps.iter().map(macros::step_text).collect();
        assert_eq!(
            lines,
            ["backspace", "end", "type \"(x)\"", "left select x3", "cut", "home", "paste", "down", "home"]
        );
        assert!(!said.contains("Left out"), "{said}");

        // Not recording: keys do what they did, and nothing is kept.
        frame(&ctx, &mut doc, &mut view, vec![text("z")]);
        assert_eq!(doc.buffer.text(), "(x)one\nztwo\nthree\n");
        assert_eq!(run(&mut doc, &steps, Times::Count(1)), Why::Done);
        assert_eq!(doc.buffer.text(), "(x)one\n(x)two\nthree\n");
        doc.buffer.undo();
        assert_eq!(doc.buffer.text(), "(x)one\nztwo\nthree\n");
    }

    #[test]
    fn a_click_is_said_and_not_recorded() {
        let ctx = egui::Context::default();
        let mut doc = Document::untitled_with(1, "one\ntwo\nthree\n");
        doc.request_focus = true;
        let mut view = ViewState::default();
        frame(&ctx, &mut doc, &mut view, vec![]);
        frame(&ctx, &mut doc, &mut view, vec![]);
        view.recorder = Some(Recorder::start(&mut doc.buffer));
        let pos = Pos2::new(300.0, 24.0);
        let button = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, &mut doc, &mut view, vec![Event::PointerMoved(pos)]);
        frame(&ctx, &mut doc, &mut view, vec![button(true)]);
        frame(&ctx, &mut doc, &mut view, vec![button(false)]);
        assert_ne!(doc.buffer.primary(), Selection::cursor(0), "the click moved the cursor");
        let (steps, said) = view.recorder.take().unwrap().finish();
        assert_eq!((steps.len(), said.as_str()), (0, "Nothing was recorded. Left out: mouse clicks"));
    }

    /// A long replay gives the frame back, and goes on from there.
    #[test]
    fn a_replay_comes_in_slices() {
        let mut doc = Document::untitled_with(1, "");
        let steps = [Step::Type("abc".into())];
        let mut player = Player::new(&steps, Times::Count(100), &mut doc.buffer);
        let mut slices = 1;
        while advance(&mut player, &mut doc.buffer, Instant::now()).is_none() {
            slices += 1;
        }
        assert!(slices > 100);
        assert_eq!(player.finish(&mut doc.buffer, &Why::Done), "Macro replayed 100 times");
        assert_eq!(doc.buffer.len_chars(), 300);
        doc.buffer.undo();
        assert_eq!(doc.buffer.len_chars(), 0);
    }
}
