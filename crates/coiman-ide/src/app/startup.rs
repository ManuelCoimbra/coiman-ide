//! What `--measure-startup` and `--measure-typing` find out: how long it takes until the first
//! frame is there, and until the first typed letter is on the screen.
//!
//! The second asks what a person notices. A window can be there and still not take what is
//! typed, because tabs are being restored or a large folder is being read. So it types a letter
//! in every frame after the first, until one is in the file that was open last time, and then
//! takes them all back. Nothing is saved, neither the files nor the session.
//!
//! The window counts as the one that has the keyboard: when the system gives it is not Coiman's
//! to say, and a screen without a window manager never does.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::CodeApp;

/// Typing that has no effect for this long is given up.
const GIVE_UP: Duration = Duration::from_secs(60);

/// A start that is measured.
pub(crate) struct Probe {
    /// When the program started.
    pub started: Instant,
    /// How long the window took, with its connection to the graphics card.
    pub window_ready: Duration,
    /// Where the numbers go.
    pub out: PathBuf,
    /// Whether to go on until a typed letter shows.
    pub typing: bool,
    pub first_frame: Option<Duration>,
    /// How many letters were typed.
    pub typed: u64,
    pub done: bool,
}

impl CodeApp {
    /// Whether the program was started to measure typing: then nothing may be saved.
    pub(crate) fn measures_typing(&self) -> bool {
        self.startup_probe.as_ref().is_some_and(|p| p.typing)
    }

    /// Before a frame: the one before it is on the screen by now. Types a letter, or ends when
    /// one was there.
    pub(crate) fn probe_types(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let Some(probe) = self.startup_probe.as_ref().filter(|p| p.typing && !p.done) else { return };
        let (started, first_frame, typed) = (probe.started, probe.first_frame, probe.typed);
        input.focused = true;
        let restored = self.pending_session.is_none() && self.pending_docs.is_empty();
        let shown = restored && self.docs.get(self.active).is_some_and(|d| d.buffer.undo_depth() > 0);
        if shown || started.elapsed() > GIVE_UP {
            let after = shown.then(|| started.elapsed());
            self.probe_ends(ctx, after, typed);
            return;
        }
        // Nobody types into a window that isn't there yet.
        if first_frame.is_some() {
            // Without files from last time, a person would begin with a new one.
            if restored && self.docs.is_empty() {
                self.new_file();
            }
            input.events.push(egui::Event::Text("x".to_owned()));
            if let Some(probe) = &mut self.startup_probe {
                probe.typed += 1;
            }
        }
        ctx.request_repaint();
    }

    /// After the first frame was made.
    pub(crate) fn probe_first_frame(&mut self, ctx: &egui::Context) {
        let Some(probe) = &mut self.startup_probe else { return };
        if probe.first_frame.is_some() {
            return;
        }
        let first = probe.started.elapsed();
        probe.first_frame = Some(first);
        if !probe.typing {
            // "<ms until window ready> <ms until first frame>"
            let _ = std::fs::write(&probe.out, format!("{} {}", probe.window_ready.as_millis(), first.as_millis()));
            self.startup_probe = None;
            self.close_measured(ctx);
        }
    }

    /// Writes "<ms until window ready> <ms until first frame> <ms until a letter showed>
    /// <letters that went nowhere> <letters in other files>", and only the first two if none showed.
    fn probe_ends(&mut self, ctx: &egui::Context, after: Option<Duration>, typed: u64) {
        let (mut landed, mut elsewhere) = (0, 0);
        for (i, doc) in self.docs.iter_mut().enumerate() {
            let mut letters = 0;
            let length = doc.buffer.len_chars();
            while doc.buffer.undo() {}
            letters += length.saturating_sub(doc.buffer.len_chars()) as u64;
            landed += letters;
            if i != self.active {
                elsewhere += letters;
            }
        }
        let Some(probe) = &mut self.startup_probe else { return };
        probe.done = true;
        let first = probe.first_frame.unwrap_or_default().as_millis();
        let mut line = format!("{} {first}", probe.window_ready.as_millis());
        if let Some(after) = after {
            line += &format!(" {} {} {elsewhere}", after.as_millis(), typed.saturating_sub(landed));
        }
        coiman_core::applog::info(&format!("measured: {line}"));
        let _ = std::fs::write(&probe.out, line);
        self.close_measured(ctx);
    }

    fn close_measured(&mut self, ctx: &egui::Context) {
        self.allow_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}
