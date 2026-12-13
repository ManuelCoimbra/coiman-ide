//! Touch screens in the editor: a finger dragged over the text scrolls it, as in any phone app;
//! holding it still for a moment starts a selection, which the finger then drags; a tap puts
//! the cursor there. Two fingers tapped undo, three redo. A mouse keeps selecting by dragging.

/// How long a finger stays still before the press selects, in seconds (Android's own default).
pub const LONG_PRESS: f64 = 0.5;
/// How far a finger moves, in points, before the press is a scroll and not a tap.
pub const SLOP: f32 = 8.0;
/// Below this speed, in points a second, a fling stops.
pub const FLING_STOP: f32 = 30.0;
/// How much of a fling's speed is left after one second.
pub const FLING_KEEP: f32 = 0.05;

/// Where the finger's press is in deciding what it does.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// No finger is down on the text.
    #[default]
    Idle,
    /// Down, not yet moved nor held long enough to say.
    Waiting,
    /// Moved: the text follows the finger.
    Scrolling,
    /// Held: the finger drags a selection.
    Selecting,
}

/// What the editor does this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Nothing to the text (still deciding, or the press ended).
    Nothing,
    /// Move the text with the finger.
    Scroll,
    /// A tap: the cursor goes where it landed.
    PlaceCursor,
    /// A long press: select the word under the finger.
    StartSelecting,
    /// Drag the selection's end to the finger.
    ExtendSelection,
    /// The press ended after scrolling: let the text glide on.
    Fling,
}

/// The finger as seen this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    /// A finger is down.
    pub down: bool,
    /// It went down and came up within this frame (a quick tap).
    pub tapped: bool,
    /// How far it is from where it went down, in points.
    pub moved: f32,
    /// How long it has been down, in seconds.
    pub held: f64,
}

impl Gesture {
    /// The next state, and what to do, for a press already begun on the text (or a tap).
    pub fn step(self, f: Frame) -> (Gesture, Action) {
        use Action as A;
        use Gesture as G;
        match (self, f.down) {
            (G::Idle, false) if f.tapped => (G::Idle, A::PlaceCursor),
            (G::Idle, false) => (G::Idle, A::Nothing),
            (G::Idle, true) | (G::Waiting, true) if f.moved > SLOP => (G::Scrolling, A::Scroll),
            (G::Idle, true) | (G::Waiting, true) if f.held >= LONG_PRESS => (G::Selecting, A::StartSelecting),
            (G::Idle, true) | (G::Waiting, true) => (G::Waiting, A::Nothing),
            (G::Waiting, false) => (G::Idle, A::PlaceCursor),
            (G::Scrolling, true) => (G::Scrolling, A::Scroll),
            (G::Scrolling, false) => (G::Idle, A::Fling),
            (G::Selecting, true) => (G::Selecting, A::ExtendSelection),
            (G::Selecting, false) => (G::Idle, A::Nothing),
        }
    }
}

/// How long a tap of several fingers may take, in seconds, and how far one may slide.
const TAP: f64 = 0.35;
const TAP_SLOP: f32 = 16.0;

/// Several fingers on the text at once, which may be a tap of them all.
#[derive(Default)]
pub struct Fingers {
    down: std::collections::HashMap<u64, egui::Pos2>,
    most: usize,
    moved: bool,
    since: f64,
}

impl Fingers {
    /// Whether more than one finger is in it: then none of them scrolls or places the cursor.
    pub fn several(&self) -> bool {
        self.most > 1
    }

    /// Takes a finger's event. Answers with how many fingers tapped, once they are all up.
    pub fn take(&mut self, event: &egui::Event, text: egui::Rect, now: f64) -> Option<usize> {
        let egui::Event::Touch { id, phase, pos, .. } = event else { return None };
        match phase {
            egui::TouchPhase::Start => {
                if !text.contains(*pos) {
                    return None;
                }
                if self.down.is_empty() {
                    *self = Self { since: now, ..Self::default() };
                }
                self.down.insert(id.0, *pos);
                self.most = self.most.max(self.down.len());
                None
            }
            egui::TouchPhase::Move => {
                self.moved |= self.down.get(&id.0).is_some_and(|from| from.distance(*pos) > TAP_SLOP);
                None
            }
            egui::TouchPhase::End | egui::TouchPhase::Cancel => {
                self.down.remove(&id.0)?;
                self.moved |= *phase == egui::TouchPhase::Cancel;
                if !self.down.is_empty() {
                    return None;
                }
                let (most, tapped) = (self.most, !self.moved && now - self.since < TAP);
                (tapped && most > 1).then_some(most)
            }
        }
    }

    /// Forgets the fingers once they are all up.
    pub fn rest(&mut self) {
        if self.down.is_empty() {
            self.most = 0;
        }
    }
}

/// A fling's speed after `dt` seconds, or zero once it is slow enough to stop.
pub fn slow_down(speed: egui::Vec2, dt: f32) -> egui::Vec2 {
    let next = speed * FLING_KEEP.powf(dt);
    if next.length() < FLING_STOP { egui::Vec2::ZERO } else { next }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(frames: &[Frame]) -> Vec<Action> {
        let mut g = Gesture::Idle;
        frames
            .iter()
            .map(|f| {
                let (next, a) = g.step(*f);
                g = next;
                a
            })
            .collect()
    }

    fn down(moved: f32, held: f64) -> Frame {
        Frame { down: true, moved, held, ..Frame::default() }
    }

    const UP: Frame = Frame { down: false, tapped: false, moved: 0.0, held: 0.0 };

    #[test]
    fn a_drag_scrolls_and_never_selects() {
        let acts = run(&[down(0.0, 0.0), down(4.0, 0.05), down(30.0, 0.1), down(200.0, 0.9), UP]);
        assert_eq!(acts, [Action::Nothing, Action::Nothing, Action::Scroll, Action::Scroll, Action::Fling]);
    }

    #[test]
    fn holding_still_selects_then_the_finger_drags_it() {
        let acts = run(&[down(0.0, 0.0), down(2.0, 0.3), down(3.0, LONG_PRESS), down(60.0, 0.8), UP]);
        assert_eq!(
            acts,
            [Action::Nothing, Action::Nothing, Action::StartSelecting, Action::ExtendSelection, Action::Nothing]
        );
    }

    #[test]
    fn a_tap_places_the_cursor() {
        assert_eq!(run(&[down(0.0, 0.0), down(1.0, 0.1), UP]), [Action::Nothing, Action::Nothing, Action::PlaceCursor]);
        // Down and up within one frame.
        assert_eq!(run(&[Frame { tapped: true, ..UP }]), [Action::PlaceCursor]);
    }

    #[test]
    fn two_fingers_tapped_are_told_from_a_pinch() {
        use egui::{Event, TouchDeviceId, TouchId, TouchPhase, pos2};
        let text = egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(300.0, 300.0));
        let finger = |id, phase, x: f32| Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(id),
            phase,
            pos: pos2(x, 100.0),
            force: None,
        };
        use TouchPhase::{End, Move, Start};
        let run = |events: &[(Event, f64)]| {
            let mut fingers = Fingers::default();
            events.iter().filter_map(|(e, at)| fingers.take(e, text, *at)).collect::<Vec<_>>()
        };
        let (a, b) = (finger(1, Start, 50.0), finger(2, Start, 150.0));
        let up = |at| [(finger(1, End, 52.0), at), (finger(2, End, 150.0), at + 0.02)];
        let tap = [vec![(a.clone(), 0.0), (b.clone(), 0.03)], up(0.15).to_vec()].concat();
        assert_eq!(run(&tap), [2]);
        let pinch =
            [vec![(a.clone(), 0.0), (b.clone(), 0.0), (finger(2, Move, 190.0), 0.1)], up(0.2).to_vec()].concat();
        assert!(run(&pinch).is_empty());
        let held = [vec![(a.clone(), 0.0), (b, 0.0)], up(2.0).to_vec()].concat();
        assert!(run(&held).is_empty());
        assert!(run(&[(a, 0.0), (finger(1, End, 50.0), 0.1)]).is_empty(), "one finger places the cursor");
    }

    #[test]
    fn a_small_wobble_is_still_a_tap() {
        let acts = run(&[down(0.0, 0.0), down(SLOP - 1.0, 0.2), UP]);
        assert_eq!(acts.last(), Some(&Action::PlaceCursor));
    }

    #[test]
    fn a_fling_slows_down_and_stops() {
        let mut v = egui::vec2(0.0, 2000.0);
        let mut frames = 0;
        while v != egui::Vec2::ZERO {
            let next = slow_down(v, 1.0 / 60.0);
            assert!(next.length() < v.length());
            v = next;
            frames += 1;
            assert!(frames < 600, "still moving after 10 s");
        }
        assert!(frames > 30, "stopped too soon: {frames} frames");
    }
}
