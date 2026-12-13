//! Mouse buttons and the wheel as shortcuts: `key = "ctrl+middleclick"` in `keybindings.toml`.
//!
//! A click that is a shortcut is taken out before anything under the pointer sees it, so the
//! parts of the window that matter say where they are as they're drawn.

use egui::{Context, Event, Id, LayerId, Modifiers, PointerButton, Pos2, Rect};

/// A button pressed, or the wheel turned one notch.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Click {
    Left,
    Middle,
    Right,
    Back,
    Forward,
    WheelUp,
    WheelDown,
}

/// What it's called in the file.
const NAMES: &[(&str, Click)] = &[
    ("click", Click::Left),
    ("middleclick", Click::Middle),
    ("rightclick", Click::Right),
    ("mouseback", Click::Back),
    ("mouseforward", Click::Forward),
    ("wheelup", Click::WheelUp),
    ("wheeldown", Click::WheelDown),
];

impl Click {
    pub fn named(name: &str) -> Option<Self> {
        NAMES.iter().find(|(n, _)| *n == name).map(|n| n.1)
    }

    pub fn file_name(self) -> &'static str {
        NAMES.iter().find(|(_, c)| *c == self).map_or("", |n| n.0)
    }

    pub fn title(self) -> String {
        match self {
            Self::Left => t!("Click"),
            Self::Middle => t!("Middle click"),
            Self::Right => t!("Right click"),
            Self::Back => t!("Back button"),
            Self::Forward => t!("Forward button"),
            Self::WheelUp => t!("Wheel up"),
            Self::WheelDown => t!("Wheel down"),
        }
        .to_string()
    }

    /// Without a key held, these must go on doing what they always do.
    pub fn needs_key(self) -> bool {
        !matches!(self, Self::Middle | Self::Back | Self::Forward)
    }

    /// Whether it points at a place in the code, so the cursor goes there first.
    pub fn points(self) -> bool {
        matches!(self, Self::Left | Self::Middle | Self::Right)
    }
}

impl From<PointerButton> for Click {
    fn from(button: PointerButton) -> Self {
        match button {
            PointerButton::Primary => Self::Left,
            PointerButton::Middle => Self::Middle,
            PointerButton::Secondary => Self::Right,
            PointerButton::Extra1 => Self::Back,
            PointerButton::Extra2 => Self::Forward,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MouseStroke {
    pub modifiers: Modifiers,
    pub click: Click,
}

/// The modifiers as shortcuts have them: Ctrl is `command`.
pub fn plain(held: Modifiers) -> Modifiers {
    let mut plain = Modifiers::NONE;
    if held.command || held.ctrl {
        plain |= Modifiers::COMMAND;
    }
    if held.shift {
        plain |= Modifiers::SHIFT;
    }
    if held.alt {
        plain |= Modifiers::ALT;
    }
    plain
}

/// Part of the window a shortcut can be kept to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Code,
    Explorer,
    Terminal,
    /// Anywhere else in the main window.
    Window,
}

#[derive(Clone)]
struct Spot {
    place: Place,
    layer: LayerId,
    rect: Rect,
    pass: u64,
}

fn spots_id() -> Id {
    Id::unique("mouse_places")
}

/// Says that `rect` is `place` in this frame.
pub fn mark(ui: &egui::Ui, place: Place, rect: Rect) {
    let ctx = ui.ctx();
    if ctx.viewport_id() != egui::ViewportId::ROOT {
        return;
    }
    let pass = ctx.cumulative_pass_nr();
    let spot = Spot { place, layer: ui.layer_id(), rect: rect.intersect(ui.clip_rect()), pass };
    ctx.data_mut(|d| {
        let spots: &mut Vec<Spot> = d.get_temp_mut_or_default(spots_id());
        spots.retain(|s| s.pass + 1 >= pass);
        spots.push(spot);
    });
}

/// What is at `pos`, as last drawn. `None` over a menu or a window.
pub fn place_at(ctx: &Context, pos: Pos2) -> Option<Place> {
    let layer = ctx.layer_id_at(pos)?;
    let spots: Vec<Spot> = ctx.data_mut(|d| d.get_temp(spots_id())).unwrap_or_default();
    let drawn = ctx.cumulative_pass_nr();
    let here = spots.iter().rev().find(|s| s.pass + 1 >= drawn && s.layer == layer && s.rect.contains(pos));
    here.map(|s| s.place).or((layer.order == egui::Order::Background).then_some(Place::Window))
}

/// Asks the code under `pos` to put its cursor there in this frame.
pub fn place_cursor(ctx: &Context, pos: Pos2) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("mouse_cursor"), pos));
}

/// The place asked for, when it's in `rect`.
pub fn take_cursor(ctx: &Context, rect: Rect) -> Option<Pos2> {
    let id = Id::unique("mouse_cursor");
    ctx.data_mut(|d| {
        let pos = d.get_temp::<Pos2>(id).filter(|p| rect.contains(*p))?;
        d.remove::<Pos2>(id);
        Some(pos)
    })
}

/// Takes strokes out of the input.
#[derive(Default)]
pub struct Taker {
    /// Buttons whose press was taken: their release goes too.
    held: Vec<PointerButton>,
    /// Turns of the wheel short of a notch (touchpads send many small ones).
    turned: f32,
}

impl Taker {
    /// Offers each press and turn of the wheel in `events` to `want`, with where it is and
    /// whether to act on it: not yet, for a turn short of a notch. Those it wants are taken out.
    pub fn take(
        &mut self,
        ctx: &Context,
        events: &mut Vec<Event>,
        mut want: impl FnMut(MouseStroke, Pos2, bool) -> bool,
    ) {
        let mut pointer = ctx.input(|i| i.pointer.latest_pos());
        let held = &mut self.held;
        let turned = &mut self.turned;
        events.retain(|event| match event {
            Event::PointerMoved(pos) => {
                pointer = Some(*pos);
                true
            }
            Event::PointerGone => {
                pointer = None;
                true
            }
            Event::PointerButton { pos, button, pressed: true, modifiers } => {
                let taken = want(MouseStroke { modifiers: plain(*modifiers), click: (*button).into() }, *pos, true);
                held.retain(|b| b != button);
                if taken {
                    held.push(*button);
                }
                !taken
            }
            Event::PointerButton { button, pressed: false, .. } => {
                let was = held.len();
                held.retain(|b| b != button);
                held.len() == was
            }
            // On Linux a middle click pastes as well.
            Event::MiddleClickPaste { .. } => !held.contains(&PointerButton::Middle),
            Event::MouseWheel { unit, delta, source, modifiers, .. } => {
                let Some(pos) = pointer else { return true };
                // Shift turns the wheel sideways on some systems.
                let turn = if delta.y == 0.0 { delta.x } else { delta.y };
                if turn == 0.0 {
                    return true;
                }
                let notches = match unit {
                    egui::MouseWheelUnit::Point => turn / 40.0,
                    _ => turn,
                };
                if notches * *turned < 0.0 {
                    *turned = 0.0;
                }
                let click = if turn > 0.0 { Click::WheelUp } else { Click::WheelDown };
                let stroke = MouseStroke { modifiers: plain(*modifiers), click };
                // What glides on after the fingers left is nobody's turn.
                if *source != egui::MouseWheelSource::Momentum {
                    *turned += notches;
                }
                let whole = turned.abs() > 0.99;
                if whole {
                    *turned = 0.0;
                }
                !want(stroke, pos, whole)
            }
            _ => true,
        });
    }
}
