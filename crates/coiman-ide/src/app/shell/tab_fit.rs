//! More editor tabs than the bar has room for: it scrolls, the tabs get narrower, or they go
//! on in more rows (`workbench.tabs_fit`). While some are out of sight, a button at the end
//! of the bar lists them all.

use std::sync::Arc;

use egui::{Color32, FontId, Galley, Sense};

use crate::ui::icons::{self, Icon};
use crate::ui::theme;

/// Rows of tabs shown at once; more of them scroll.
pub(crate) const MOST_ROWS: f32 = 4.0;
/// The room the button listing all tabs takes.
pub(crate) const ALL_TABS_WIDTH: f32 = 30.0;
/// A name is never cut to less than this, in points.
const SHORTEST: f32 = 30.0;
/// With names cut to less than this, tabs give up their × too.
const NO_CLOSE: f32 = 56.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TabFit {
    Scroll,
    Shrink,
    Rows,
}

impl TabFit {
    pub(crate) fn from_setting(text: &str) -> Self {
        match text.trim() {
            "shrink" => TabFit::Shrink,
            "rows" => TabFit::Rows,
            _ => TabFit::Scroll,
        }
    }
}

/// What tabs give up so that all fit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cut {
    /// The widest a name may be.
    pub(crate) name: f32,
    /// Only the tab in front, and unsaved ones, have a button at their end.
    pub(crate) no_close: bool,
}

impl Default for Cut {
    fn default() -> Self {
        Self { name: f32::INFINITY, no_close: false }
    }
}

/// How wide things in the bar are.
pub(crate) struct Measure {
    font: FontId,
    /// Around the name of a tab: margins, icon, × and the gaps between.
    around: f32,
    /// The × and its gap.
    close: f32,
    room: f32,
}

impl Measure {
    /// `margins` are the tab's own, left and right together.
    pub(crate) fn new(ui: &egui::Ui, margins: f32, room: f32) -> Self {
        let size = ui.text_style_height(&egui::TextStyle::Body);
        let gap = ui.spacing().item_spacing.x;
        let close = size + gap;
        let around = margins + size + 4.0 + gap + close + gap;
        Self { font: egui::TextStyle::Body.resolve(ui.style()), around, close, room }
    }

    pub(crate) fn text(&self, ui: &egui::Ui, text: &str) -> f32 {
        ui.painter().layout_no_wrap(text.to_owned(), self.font.clone(), Color32::PLACEHOLDER).size().x
    }

    /// A whole tab with a name this wide.
    pub(crate) fn tab(&self, name: f32, no_close: bool) -> f32 {
        self.around + name - if no_close { self.close } else { 0.0 }
    }

    /// What to cut so that tabs with names this wide fit, beside `taken` by other things.
    pub(crate) fn cut(&self, names: &[f32], taken: f32) -> Cut {
        // A little is left over, for rounding.
        let room = self.room - taken - 12.0;
        let left = |no_close: bool| room - names.len() as f32 * self.tab(0.0, no_close);
        let name = share(names, left(false));
        if name >= NO_CLOSE {
            Cut { name, no_close: false }
        } else {
            Cut { name: share(names, left(true)), no_close: true }
        }
    }

    /// A tab's name, cut if it's wider than `most`.
    pub(crate) fn name(&self, ui: &egui::Ui, text: String, color: Color32, most: f32) -> Arc<Galley> {
        let mut job = egui::text::LayoutJob::simple_singleline(text, self.font.clone(), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(most);
        // The dots would take the place of half the letters there's room for.
        if most < NO_CLOSE {
            job.wrap.overflow_character = None;
        }
        ui.painter().layout_job(job)
    }
}

/// The widest each of `names` may be for all to fit in `room`: short ones stay whole and
/// leave what they don't use to the long ones.
fn share(names: &[f32], room: f32) -> f32 {
    let mut sorted = names.to_vec();
    sorted.sort_by(f32::total_cmp);
    let mut left = room;
    for (i, name) in sorted.iter().enumerate() {
        let each = left / (sorted.len() - i) as f32;
        if *name > each {
            return each.max(SHORTEST);
        }
        left -= name;
    }
    f32::INFINITY
}

/// One row, or one that goes on in the next.
pub(crate) fn row<R>(ui: &mut egui::Ui, more: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if more {
        ui.spacing_mut().item_spacing.y = 0.0;
        theme::reading_row_wrapped(ui, add).inner
    } else {
        theme::reading_row(ui, add).inner
    }
}

/// The button listing every tab, `after` the others at the end of the bar. The tab picked.
pub(crate) fn all_tabs_button(
    ui: &mut egui::Ui,
    titles: impl Iterator<Item = String>,
    active: usize,
    after: f32,
    height: f32,
) -> Option<usize> {
    let bar = ui.max_rect();
    let side = (height - 10.0).clamp(18.0, 26.0);
    let at = egui::pos2(bar.right() - after - side - 2.0, ui.cursor().top() + (height - side) / 2.0);
    let rect = theme::placed(bar, egui::Rect::from_min_size(at, egui::Vec2::splat(side)));
    let response = ui.interact(rect, ui.scope_id().with("all_tabs"), Sense::click());
    let pal = theme::colors();
    if response.hovered() {
        ui.painter().rect_filled(rect, 5.0, pal.hover_bg);
    }
    icons::paint(ui.painter(), rect.shrink(side * 0.2), Icon::ChevronDown, pal.text_dim);
    let name = t!("All open tabs");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let response = response.on_hover_text(name);
    let mut picked = None;
    egui::Popup::menu(&response).layout(theme::menu_order()).show(|ui| {
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for (i, title) in titles.enumerate() {
                if ui.selectable_label(i == active, title).clicked() {
                    picked = Some(i);
                    ui.close();
                }
            }
        });
    });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_are_cut_and_short_ones_kept() {
        assert_eq!(share(&[50.0, 100.0], 150.0), f32::INFINITY, "all fit");
        // 30 stays whole; the rest is shared by the other two.
        assert_eq!(share(&[200.0, 30.0, 300.0], 190.0), 80.0);
        assert_eq!(share(&[200.0; 10], 100.0), SHORTEST, "no less than can be read");
        assert_eq!(share(&[], 100.0), f32::INFINITY);
    }
}
