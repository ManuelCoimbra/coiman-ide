//! Formulas of the Markdown preview, laid out and drawn on a thread of their own.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;

use crate::app::repaint;
use crate::app::views::svg_preview;

/// Formulas remembered at once (each is a small texture); past it, those not on screen lately go.
const MAX_KEPT: usize = 1000;
/// Seconds a formula out of sight stays, once there are too many.
const STAYS: f64 = 5.0;

/// A formula as drawn. Sizes are in points; `above` and `below` are from the line it's on.
#[derive(Clone)]
pub(crate) struct Drawn {
    pub(crate) texture: egui::TextureHandle,
    pub(crate) width: f32,
    pub(crate) above: f32,
    pub(crate) below: f32,
}

enum State {
    Waiting,
    Ready(Drawn),
    Failed,
}

struct Job {
    key: u64,
    tex: String,
    display: bool,
    size: f32,
    color: [u8; 3],
    ppp: f32,
}

type Picture = (egui::ColorImage, [f32; 3]);
/// Formulas to draw go to the thread; their pictures, or that there is none, come back.
type Worker = (Sender<Job>, Receiver<(u64, Option<Picture>)>);

#[derive(Default)]
pub(crate) struct Formulas {
    kept: HashMap<u64, (State, f64)>,
    worker: Option<Worker>,
}

/// The picture of a formula, and its width, reach above and reach below.
fn draw(job: &Job) -> Option<Picture> {
    let f = coiman_core::language::math::formula(&job.tex, job.display, job.size, job.color).ok()?;
    let (size, pixels, _) = svg_preview::draw_at(&f.svg, job.ppp).ok()?;
    Some((egui::ColorImage::from_rgba_premultiplied(size, &pixels), [f.width, f.above, f.below]))
}

impl Formulas {
    /// Takes in what was drawn since the last frame.
    pub(crate) fn poll(&mut self, ctx: &egui::Context) {
        let Some((_, done)) = &self.worker else { return };
        while let Ok((key, picture)) = done.try_recv() {
            let Some((state, _)) = self.kept.get_mut(&key) else { continue };
            *state = match picture {
                Some((image, [width, above, below])) => {
                    let texture = ctx.load_texture("formula", image, egui::TextureOptions::LINEAR);
                    State::Ready(Drawn { texture, width, above, below })
                }
                None => State::Failed,
            };
        }
        if self.kept.len() > MAX_KEPT {
            let now = ctx.input(|i| i.time);
            self.kept.retain(|_, (_, used)| now - *used < STAYS);
        }
    }

    /// The formula, or `None` while it's being drawn or when it can't be: its text shows then.
    pub(crate) fn get(
        &mut self,
        ctx: &egui::Context,
        tex: &str,
        display: bool,
        size: f32,
        color: egui::Color32,
    ) -> Option<Drawn> {
        let ppp = ctx.pixels_per_point();
        let color = [color.r(), color.g(), color.b()];
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (tex, display, size.to_bits(), color, ppp.to_bits()).hash(&mut hasher);
        let key = hasher.finish();
        let now = ctx.input(|i| i.time);
        if let Some((state, used)) = self.kept.get_mut(&key) {
            *used = now;
            return match state {
                State::Ready(drawn) => Some(drawn.clone()),
                State::Waiting | State::Failed => None,
            };
        }
        let (jobs, _) = self.worker.get_or_insert_with(|| start(ctx));
        let sent = jobs.send(Job { key, tex: tex.to_owned(), display, size, color, ppp }).is_ok();
        self.kept.insert(key, (if sent { State::Waiting } else { State::Failed }, now));
        None
    }
}

/// The thread that draws, until the preview goes.
fn start(ctx: &egui::Context) -> Worker {
    let (tx, jobs) = mpsc::channel::<Job>();
    let (done, rx) = mpsc::channel();
    let wake = repaint(ctx);
    std::thread::spawn(move || {
        while let Ok(job) = jobs.recv() {
            // A formula the engine stumbles on shows as its text, and the others go on.
            let picture = std::panic::catch_unwind(|| draw(&job)).ok().flatten();
            if done.send((job.key, picture)).is_err() {
                break;
            }
            wake();
        }
    });
    (tx, rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_formula_becomes_a_picture_of_its_size() {
        let job = |tex: &str, ppp| Job {
            key: 1,
            tex: tex.to_owned(),
            display: true,
            size: 16.0,
            color: [255, 255, 255],
            ppp,
        };
        let (image, [width, above, below]) = draw(&job(r"\frac{\sqrt{x}}{\sum_i y_i}", 1.5)).unwrap();
        assert!((image.size[0] as f32 - width * 1.5).abs() <= 1.0, "{:?} {width}", image.size);
        assert!((image.size[1] as f32 - (above + below) * 1.5).abs() <= 1.0);
        // Something is drawn, and not everywhere.
        let inked = image.pixels.iter().filter(|p| p.a() > 128).count();
        assert!(inked > 50 && inked < image.pixels.len() / 2, "{inked} of {}", image.pixels.len());
        assert!(draw(&job(r"\frac{", 1.0)).is_none());
    }
}
