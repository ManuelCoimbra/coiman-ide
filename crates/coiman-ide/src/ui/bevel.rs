//! Raised and sunken edges for themes in the Bevel style (`Style::Bevel`).
//!
//! egui draws a widget's border as one stroke of one color. For a bevel, the theme gives
//! widgets marker colors as their border ([`RAISED`], [`SUNKEN`], [`ETCHED`]), and just
//! before a frame goes to the screen each marked box is redrawn with a light edge above and
//! to the left and a dark one below and to the right (the other way round when sunken). A
//! marked line becomes an etched groove: dark with light beside it. Text fields, filled with
//! their own color ([`Edges::field`]), are sunken whatever their marker says. A marker left over on a shape
//! this doesn't redraw is all but transparent, so it never shows as a stray color.
//!
//! Coiman's own panels, cards and dock are drawn without markers, so while the bevel is on
//! every box is made square, a box outlined in the theme's border color gets raised edges
//! too, and a line in that color is etched.

use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind};

/// Marker for a raised edge: buttons, windows, menus.
pub const RAISED: Color32 = Color32::from_rgba_premultiplied(1, 0, 1, 1);
/// Marker for a sunken edge: a pressed button, an open menu button.
pub const SUNKEN: Color32 = Color32::from_rgba_premultiplied(0, 1, 1, 1);
/// Marker for an etched edge: separators and group frames.
pub const ETCHED: Color32 = Color32::from_rgba_premultiplied(1, 1, 0, 1);
/// Marker for a window or menu: raised whatever it's filled with.
pub const WINDOW: Color32 = Color32::from_rgba_premultiplied(1, 1, 1, 2);

static ON: AtomicBool = AtomicBool::new(false);
static INSTALLED: AtomicBool = AtomicBool::new(false);
static EDGES: RwLock<Edges> = RwLock::new(Edges {
    light: Color32::WHITE,
    dark: Color32::BLACK,
    field: Color32::TRANSPARENT,
    border: Color32::TRANSPARENT,
});

/// The colors of the edges, the fill that marks a text field, and the theme's border color,
/// which outlines Coiman's own cards and panels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edges {
    pub light: Color32,
    pub dark: Color32,
    pub field: Color32,
    pub border: Color32,
}

/// Turns the edges on (with these colors) or off, and hooks them into `ctx` the first time.
pub fn set(ctx: &egui::Context, edges: Option<Edges>) {
    if let Some(edges) = edges {
        *EDGES.write().unwrap_or_else(std::sync::PoisonError::into_inner) = edges;
    }
    ON.store(edges.is_some(), Ordering::Relaxed);
    if edges.is_some() && !INSTALLED.swap(true, Ordering::Relaxed) {
        ctx.add_plugin(Bevels);
    }
}

struct Bevels;

impl egui::Plugin for Bevels {
    fn debug_name(&self) -> &'static str {
        "bevels"
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        if !ON.load(Ordering::Relaxed) {
            return;
        }
        let edges = *EDGES.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        let ppp = output.pixels_per_point;
        for clipped in &mut output.shapes {
            redraw(&mut clipped.shape, &edges, ppp);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Raised,
    Window,
    Sunken,
    Etched,
}

fn kind(color: Color32, edges: &Edges) -> Option<Kind> {
    match color {
        RAISED => Some(Kind::Raised),
        WINDOW => Some(Kind::Window),
        SUNKEN => Some(Kind::Sunken),
        ETCHED => Some(Kind::Etched),
        c if c == edges.border && c != Color32::TRANSPARENT => Some(Kind::Raised),
        _ => None,
    }
}

/// Squares every box in `shape` (and the shapes it holds), and replaces marked boxes and
/// lines with bevelled ones.
pub(crate) fn redraw(shape: &mut Shape, edges: &Edges, ppp: f32) {
    match shape {
        Shape::Vec(shapes) => {
            for s in shapes {
                redraw(s, edges, ppp);
            }
        }
        Shape::Rect(r) => {
            r.corner_radius = CornerRadius::ZERO;
            let Some(kind) = kind(r.stroke.color, edges) else { return };
            let width = r.stroke.width;
            let outer = match r.stroke_kind {
                StrokeKind::Inside => r.rect,
                StrokeKind::Middle => r.rect.expand(width / 2.0),
                StrokeKind::Outside => r.rect.expand(width),
            };
            let mut body = r.clone();
            body.stroke = Stroke::NONE;
            let sunken = match kind {
                Kind::Window => false,
                Kind::Raised => r.fill == edges.field && r.fill != Color32::TRANSPARENT,
                Kind::Sunken | Kind::Etched => true,
            };
            let (high, low) = if sunken { (edges.dark, edges.light) } else { (edges.light, edges.dark) };
            let mut out = vec![Shape::Rect(body)];
            if width > 0.0 && outer.is_positive() {
                out.extend(box_edges(outer, high, low, ppp));
            }
            *shape = Shape::Vec(out);
        }
        Shape::LineSegment { points, stroke } => {
            if kind(stroke.color, edges).is_none() {
                return;
            }
            *shape = Shape::Vec(groove(*points, edges, ppp));
        }
        _ => {}
    }
}

/// One point, in whole pixels.
fn thickness(ppp: f32) -> f32 {
    ppp.round().max(1.0) / ppp
}

fn snap(v: f32, ppp: f32) -> f32 {
    (v * ppp).round() / ppp
}

/// The four edges of `rect`: `high` along the top and left, `low` along the bottom and right.
fn box_edges(rect: Rect, high: Color32, low: Color32, ppp: f32) -> [Shape; 4] {
    let px = thickness(ppp);
    let (l, t, r, b) =
        (snap(rect.left(), ppp), snap(rect.top(), ppp), snap(rect.right(), ppp), snap(rect.bottom(), ppp));
    let strip = |min: Pos2, max: Pos2, c: Color32| Shape::rect_filled(Rect::from_min_max(min, max), 0.0, c);
    [
        strip(Pos2::new(l, t), Pos2::new(r, t + px), high),
        strip(Pos2::new(l, t), Pos2::new(l + px, b), high),
        strip(Pos2::new(l, b - px), Pos2::new(r, b), low),
        strip(Pos2::new(r - px, t), Pos2::new(r, b), low),
    ]
}

/// An etched line: dark, with a light line just below it (or right of it, standing up).
fn groove(points: [Pos2; 2], edges: &Edges, ppp: f32) -> Vec<Shape> {
    let px = thickness(ppp);
    let [a, b] = points;
    let strip = |min: Pos2, max: Pos2, c: Color32| Shape::rect_filled(Rect::from_two_pos(min, max), 0.0, c);
    if (a.y - b.y).abs() <= (a.x - b.x).abs() {
        let y = snap(a.y, ppp);
        let (x0, x1) = (snap(a.x.min(b.x), ppp), snap(a.x.max(b.x), ppp));
        vec![
            strip(Pos2::new(x0, y - px), Pos2::new(x1, y), edges.dark),
            strip(Pos2::new(x0, y), Pos2::new(x1, y + px), edges.light),
        ]
    } else {
        let x = snap(a.x, ppp);
        let (y0, y1) = (snap(a.y.min(b.y), ppp), snap(a.y.max(b.y), ppp));
        vec![
            strip(Pos2::new(x - px, y0), Pos2::new(x, y1), edges.dark),
            strip(Pos2::new(x, y0), Pos2::new(x + px, y1), edges.light),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGES: Edges = Edges {
        light: Color32::from_rgb(200, 200, 200),
        dark: Color32::from_rgb(20, 20, 20),
        field: Color32::from_rgb(60, 70, 55),
        border: Color32::from_rgb(40, 45, 35),
    };

    fn strips(shape: &Shape) -> Vec<(Rect, Color32)> {
        let Shape::Vec(parts) = shape else { panic!("not redrawn: {shape:?}") };
        parts
            .iter()
            .skip(1)
            .map(|s| match s {
                Shape::Rect(r) => (r.rect, r.fill),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn a_raised_box_is_light_above_and_dark_below() {
        let rect = Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::new(50.0, 30.0));
        let mut shape = Shape::rect_stroke(rect, 0.0, Stroke::new(1.0, RAISED), StrokeKind::Inside);
        redraw(&mut shape, &EDGES, 1.0);
        let edges = strips(&shape);
        assert_eq!(edges.len(), 4);
        let top = edges.iter().find(|(r, _)| r.top() == 10.0 && r.height() == 1.0).unwrap();
        let bottom = edges.iter().find(|(r, _)| r.bottom() == 30.0 && r.height() == 1.0).unwrap();
        assert_eq!((top.1, bottom.1), (EDGES.light, EDGES.dark));
    }

    #[test]
    fn pressed_buttons_and_text_fields_are_sunken() {
        let rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(20.0, 20.0));
        let mut pressed = Shape::rect_stroke(rect, 0.0, Stroke::new(1.0, SUNKEN), StrokeKind::Inside);
        let mut field = Shape::Rect(egui::epaint::RectShape::new(
            rect,
            0.0,
            EDGES.field,
            Stroke::new(1.0, RAISED),
            StrokeKind::Inside,
        ));
        for shape in [&mut pressed, &mut field] {
            redraw(shape, &EDGES, 1.0);
            let top = strips(shape).into_iter().find(|(r, _)| r.top() == 0.0 && r.height() == 1.0).unwrap();
            assert_eq!(top.1, EDGES.dark);
        }
    }

    #[test]
    fn menus_are_raised_whatever_their_fill() {
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(30.0, 30.0));
        let mut menu = Shape::Rect(egui::epaint::RectShape::new(
            rect,
            0.0,
            EDGES.field,
            Stroke::new(1.0, WINDOW),
            StrokeKind::Inside,
        ));
        redraw(&mut menu, &EDGES, 1.0);
        let top = strips(&menu).into_iter().find(|(r, _)| r.top() == 0.0 && r.height() == 1.0).unwrap();
        assert_eq!(top.1, EDGES.light);
    }

    #[test]
    fn separators_are_etched_and_other_shapes_are_left_alone() {
        let mut line = Shape::line_segment([Pos2::new(0.0, 5.0), Pos2::new(40.0, 5.0)], Stroke::new(1.0, ETCHED));
        redraw(&mut line, &EDGES, 2.0);
        let Shape::Vec(parts) = &line else { panic!() };
        assert_eq!(parts.len(), 2);
        let plain = Stroke::new(1.0, Color32::RED);
        let mut other = Shape::line_segment([Pos2::ZERO, Pos2::new(5.0, 5.0)], plain);
        let before = other.clone();
        redraw(&mut other, &EDGES, 1.0);
        assert_eq!(other, before);
    }

    #[test]
    fn rounded_boxes_are_squared_and_coimans_own_cards_raised() {
        let rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(20.0, 20.0));
        let mut plain = Shape::rect_filled(rect, 6.0, Color32::RED);
        redraw(&mut plain, &EDGES, 1.0);
        let Shape::Rect(r) = &plain else { panic!() };
        assert_eq!(r.corner_radius, CornerRadius::ZERO);
        let mut card = Shape::rect_stroke(rect, 8.0, Stroke::new(1.0, EDGES.border), StrokeKind::Inside);
        redraw(&mut card, &EDGES, 1.0);
        let top = strips(&card).into_iter().find(|(r, _)| r.top() == 0.0 && r.height() == 1.0).unwrap();
        assert_eq!(top.1, EDGES.light);
    }
}
