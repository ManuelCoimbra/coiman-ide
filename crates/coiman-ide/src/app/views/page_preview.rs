//! A page in the editor: the live preview's page beside the code, drawn by the system's web
//! engine in a program of its own (`coiman-preview`, see its source for what a page may reach:
//! only this computer). That program's window has no frame and stays above ours, over the room
//! kept for it here; it hides when a menu, dialog or popup of ours would be under it.

use std::path::PathBuf;

#[cfg(windows)]
use std::io::{BufRead, Write};
#[cfg(windows)]
use std::process::{Child, ChildStdin, Stdio};
#[cfg(windows)]
use std::sync::mpsc::{self, Receiver};

use eframe::egui::{self, RichText};

use crate::app::CodeApp;
use crate::ui::theme;

#[derive(Default)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) struct PagePreview {
    /// The room beside the code is kept for the page.
    pub(crate) open: bool,
    url: String,
    title: String,
    /// What went wrong, or the last thing the page was kept from reaching.
    note: Option<String>,
    /// What the window was last told: its place, and whether it shows.
    told: Option<(i32, i32, u32, u32)>,
    shown: bool,
    ready: bool,
    #[cfg(windows)]
    helper: Option<Helper>,
    /// When the preview was closed, while its program waits to be used again.
    #[cfg(windows)]
    parked: Option<std::time::Instant>,
    /// What of ours hid it, for the log.
    covered_by: Option<egui::Rect>,
    /// Our window, for the page's to stay above.
    pub(crate) window: Option<isize>,
}

/// How long a closed preview's program waits, hidden and on a blank page. Starting the system's
/// web engine takes half a second to over a second; a waiting one shows a page at once.
#[cfg(windows)]
const PARKED_FOR: std::time::Duration = std::time::Duration::from_secs(5 * 60);

#[cfg(windows)]
struct Helper {
    /// Here until it is let go.
    child: Option<Child>,
    input: ChildStdin,
    lines: Receiver<String>,
}

#[cfg(windows)]
impl Drop for Helper {
    fn drop(&mut self) {
        let _ = writeln!(self.input, "quit");
        // It ends by itself, removing its profile folder; ended here only if it doesn't.
        let Some(mut child) = self.child.take() else { return };
        std::thread::spawn(move || {
            for _ in 0..100 {
                if !matches!(child.try_wait(), Ok(None)) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let _ = child.kill();
            let _ = child.wait();
        });
    }
}

/// `coiman-preview`, beside this program.
#[cfg_attr(not(windows), allow(dead_code))]
fn program() -> Option<PathBuf> {
    let name = if cfg!(windows) { "coiman-preview.exe" } else { "coiman-preview" };
    let here = std::env::current_exe().ok()?.parent()?.join(name);
    here.is_file().then_some(here)
}

/// What to say when `coiman-preview` isn't beside this program. Built from source, only the
/// workspace's default member (the IDE) is built, so it says how to build the preview too.
#[cfg_attr(not(windows), allow(dead_code))]
fn missing_note() -> String {
    let built_here = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent()?.parent().map(|p| p.ends_with("target")))
        .unwrap_or(false);
    if built_here {
        let profile = if cfg!(debug_assertions) { "" } else { " --release" };
        t!(
            "The page preview isn't built: run `cargo build{profile} -p coiman-preview`, then Try again",
            profile = profile
        )
    } else {
        t!("The page preview isn't beside Coiman IDE (coiman-preview.exe): reinstalling Coiman puts it back").to_owned()
    }
}

impl PagePreview {
    #[cfg(windows)]
    fn start(&mut self, ctx: &egui::Context) {
        self.ready = false;
        self.shown = false;
        self.told = None;
        let Some(exe) = program() else {
            self.note = Some(missing_note());
            return;
        };
        let mut command = coiman_core::language::lsp::discovery::quiet_command(&exe);
        command.arg("--owner").arg(self.window.unwrap_or(0).to_string()).arg("--url").arg(&self.url);
        let child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        match child {
            Ok(mut child) => {
                let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return };
                let (tx, lines) = mpsc::channel();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    for line in std::io::BufReader::new(output).lines() {
                        let Ok(line) = line else { break };
                        if tx.send(line).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                });
                self.helper = Some(Helper { child: Some(child), input, lines });
                self.note = None;
            }
            Err(e) => self.note = Some(t!("Could not start the page preview: {e}", e = e)),
        }
    }

    #[cfg(windows)]
    fn tell(&mut self, line: &str) {
        if let Some(h) = &mut self.helper
            && writeln!(h.input, "{line}").is_err()
        {
            self.helper = None;
            self.ready = false;
        }
    }

    /// What the page's program said since: whether it ended.
    #[cfg(windows)]
    fn hear(&mut self) {
        let Some(h) = &mut self.helper else { return };
        let mut lines = Vec::new();
        while let Ok(line) = h.lines.try_recv() {
            lines.push(line);
        }
        let ended = h.child.as_mut().is_none_or(|c| matches!(c.try_wait(), Ok(Some(_)) | Err(_)));
        for line in lines {
            let (word, rest) = line.split_once(' ').unwrap_or((&line, ""));
            match word {
                "ready" => {
                    self.ready = true;
                    self.told = None;
                }
                "title" => self.title = rest.to_owned(),
                "loaded" => self.note = None,
                "blocked" => {
                    self.note =
                        Some(t!("Kept from reaching {rest} (a page here reaches only this computer)", rest = rest));
                }
                "error" => self.note = Some(rest.to_owned()),
                _ => {}
            }
        }
        if ended {
            self.helper = None;
            self.ready = false;
            self.shown = false;
            self.told = None;
            if self.open && self.note.is_none() {
                self.note = Some(t!("The page preview ended").to_owned());
            }
        }
    }

    /// Its window over the room `rect` of ours, or hidden.
    #[cfg(windows)]
    fn place(&mut self, ctx: &egui::Context, rect: Option<egui::Rect>) {
        if !self.ready {
            return;
        }
        let (Some(rect), Some(origin)) = (rect, ctx.input(|i| i.viewport().inner_rect)) else {
            if self.shown {
                self.shown = false;
                self.tell("hide");
            }
            return;
        };
        let ppp = ctx.pixels_per_point();
        let x = ((origin.min.x + rect.min.x) * ppp).round() as i32;
        let y = ((origin.min.y + rect.min.y) * ppp).round() as i32;
        let (w, h) = ((rect.width() * ppp).round().max(1.0) as u32, (rect.height() * ppp).round().max(1.0) as u32);
        if self.told != Some((x, y, w, h)) {
            self.told = Some((x, y, w, h));
            self.tell(&format!("rect {x} {y} {w} {h}"));
        }
        if !self.shown {
            self.shown = true;
            self.tell("show");
        }
    }
}

/// Something of ours (a dialog, menu or sheet) mostly over `rect`, if there is: its place.
/// Tooltips and what hovers at the caret don't count: hiding for each would flicker.
fn covered(ctx: &egui::Context, rect: egui::Rect) -> Option<egui::Rect> {
    ctx.memory(|m| {
        m.areas().visible_layer_ids().into_iter().find_map(|layer| {
            if !matches!(layer.order, egui::Order::Middle | egui::Order::Foreground) {
                return None;
            }
            let area = m.area_rect(layer.id)?;
            let over = area.intersect(rect);
            let share = |part: egui::Rect, whole: egui::Rect| {
                if part.is_positive() && whole.is_positive() { part.area() / whole.area() } else { 0.0 }
            };
            // Over a good part of the page, or with its own middle over it.
            let blocks = share(over, rect) > 0.04 || (share(over, area) > 0.5 && rect.contains(area.center()));
            blocks.then_some(area)
        })
    })
}

impl CodeApp {
    /// Preview: Open in the Editor: the live preview's page in a panel beside the code.
    pub(crate) fn open_page_preview(&mut self, ctx: &egui::Context) {
        if !cfg!(windows) {
            self.open_live_preview(ctx);
            self.status =
                Some(t!("The page preview in the editor is for Windows for now: opened in your browser").to_owned());
            return;
        }
        let Some(url) = self.live_preview_url(ctx) else { return };
        self.page_preview.open = true;
        self.page_preview.url = url;
        self.page_preview.title.clear();
        #[cfg(windows)]
        {
            self.page_preview.parked = None;
            // One already running shows the new address.
            if self.page_preview.helper.is_some() && self.page_preview.ready {
                let line = format!("url {}", self.page_preview.url);
                self.page_preview.tell(&line);
            } else if self.page_preview.helper.is_none() {
                self.page_preview.start(ctx);
            }
        }
    }

    pub(crate) fn close_page_preview(&mut self) {
        self.page_preview.open = false;
        self.page_preview.note = None;
        #[cfg(windows)]
        {
            self.page_preview.title.clear();
            if self.page_preview.helper.is_some() && self.page_preview.ready {
                self.page_preview.tell("hide");
                self.page_preview.tell("url about:blank");
                self.page_preview.parked = Some(std::time::Instant::now());
            } else {
                self.page_preview.helper = None;
                self.page_preview.ready = false;
            }
            self.page_preview.shown = false;
            self.page_preview.told = None;
        }
    }

    /// The page panel, on the right of the editor.
    pub(crate) fn page_preview_ui(&mut self, ui: &mut egui::Ui) {
        #[cfg(windows)]
        self.page_preview.hear();
        if !self.page_preview.open {
            #[cfg(windows)]
            {
                let ctx = ui.ctx().clone();
                self.page_preview.place(&ctx, None);
                if let Some(since) = self.page_preview.parked {
                    let left = PARKED_FOR.saturating_sub(since.elapsed());
                    if left.is_zero() {
                        self.page_preview.parked = None;
                        self.page_preview.helper = None;
                        self.page_preview.ready = false;
                    } else {
                        ctx.request_repaint_after(left);
                    }
                }
            }
            return;
        }
        let pal = theme::colors();
        let half = ui.available_width() / 2.0;
        let ctx = ui.ctx().clone();
        let mut area = None;
        #[cfg_attr(not(windows), allow(unused_mut))]
        let (mut reload, mut browser, mut tools, mut close, mut start) = (false, false, false, false, false);
        egui::Panel::right("page_preview")
            .resizable(true)
            .default_size(half)
            .size_range(240.0..=(half * 2.0 - 200.0).max(240.0))
            .frame(egui::Frame::new().fill(pal.editor_bg))
            .show(ui, |ui| {
                ui.add_space(4.0);
                crate::ui::theme::reading_row(ui, |ui| {
                    ui.add_space(8.0);
                    let title = &self.page_preview.title;
                    ui.label(RichText::new(if title.is_empty() { t!("Page") } else { title }).strong())
                        .on_hover_text(&self.page_preview.url);
                    ui.with_layout(crate::ui::theme::from_the_end(), |ui| {
                        ui.add_space(6.0);
                        close = ui.small_button(t!("Close")).clicked();
                        browser = ui
                            .small_button(t!("Open in Browser"))
                            .on_hover_text(t!("The same page in your own browser"))
                            .clicked();
                        tools = ui
                            .small_button(t!("Inspect"))
                            .on_hover_text(t!("The page's elements, styles, console, network and more (F12)"))
                            .clicked();
                        reload = ui.small_button(t!("Reload")).clicked();
                    });
                });
                if let Some(note) = self.page_preview.note.clone() {
                    crate::ui::theme::reading_row_wrapped(ui, |ui| {
                        ui.add_space(8.0);
                        ui.label(RichText::new(note).small().color(pal.modified));
                        #[cfg(windows)]
                        if self.page_preview.helper.is_none() && ui.small_button(t!("Try again")).clicked() {
                            start = true;
                        }
                    });
                }
                let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
                area = Some(rect);
                #[cfg(windows)]
                if self.page_preview.helper.is_some() && !self.page_preview.ready {
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    let middle = egui::Align2::CENTER_CENTER;
                    ui.painter().text(rect.center(), middle, t!("Loading…"), font, pal.text_dim);
                }
            });
        // Not while one of our own windows or menus lies over it, or ours is minimized.
        let minimized = ctx.input(|i| i.viewport().minimized).unwrap_or(false);
        let over = area.and_then(|r| covered(&ctx, r));
        // Only the change: what slides in would be a line a frame.
        if over.is_some() != self.page_preview.covered_by.is_some() {
            coiman_core::applog::info(&format!("page preview covered by {over:?}"));
            self.page_preview.covered_by = over;
        }
        let area = area.filter(|_| !minimized && !self.palette.open && over.is_none());
        #[cfg(windows)]
        {
            self.page_preview.place(&ctx, area);
            if reload {
                self.page_preview.tell("reload");
            }
            if tools {
                self.page_preview.tell("devtools");
            }
            if start {
                self.page_preview.start(&ctx);
            }
        }
        #[cfg(not(windows))]
        let _ = (reload, tools, start, area);
        if browser {
            ctx.open_url(egui::OpenUrl::new_tab(&self.page_preview.url));
        }
        if close {
            self.close_page_preview();
        }
    }
}
