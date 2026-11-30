//! Clickable chart legend that never hides the last visible series.

use eframe::egui::{self, Color32, Rect};

use crate::theme::tokens::{colors, with_alpha};
use crate::theme::typography::TextRole;

/// One legend row.
pub struct LegendItem<'a> {
    pub id: egui::Id,
    pub label: &'a str,
    pub color: Color32,
    pub visible: bool,
    pub value: Option<String>,
}

/// Pure guard: a hidden series may always be shown, but only one of several
/// visible series may be hidden at a time.
pub fn may_toggle(visible: bool, visible_count: usize) -> bool {
    !visible || visible_count > 1
}

/// Draws pills at the top edge of `plot_rect`; returns true when state changed.
pub fn draw_legend(ui: &mut egui::Ui, plot_rect: Rect, items: &mut [LegendItem<'_>]) -> bool {
    let visible_count = items.iter().filter(|item| item.visible).count();
    let mut x = plot_rect.left() + 8.0;
    let y = plot_rect.top() + 3.0;
    let mut changed = false;
    for item in items {
        let text = item
            .value
            .as_ref()
            .map_or_else(|| item.label.to_owned(), |v| format!("{} {}", item.label, v));
        let galley =
            ui.painter().layout_no_wrap(text, TextRole::LabelSm.font(), Color32::PLACEHOLDER);
        let width = (galley.size().x + 24.0).max(52.0);
        let rect = Rect::from_min_size(egui::pos2(x, y), egui::vec2(width, 16.0));
        let response = ui.interact(rect, item.id, egui::Sense::click());
        let color = if item.visible { item.color } else { colors::TEXT_MUTED };
        let fill = if item.visible { colors::ELEVATED } else { with_alpha(colors::BG_WINDOW, 180) };
        ui.painter().rect_filled(rect, egui::Rounding::same(4.0), fill);
        ui.painter().rect_stroke(
            rect,
            egui::Rounding::same(4.0),
            egui::Stroke::new(1.0_f32, colors::BORDER),
        );
        ui.painter().circle_filled(egui::pos2(rect.left() + 8.0, rect.center().y), 3.0_f32, color);
        ui.painter().galley(
            egui::pos2(rect.left() + 15.0, rect.center().y - galley.size().y * 0.5),
            galley,
            color,
        );
        if response.clicked() && may_toggle(item.visible, visible_count) {
            item.visible = !item.visible;
            changed = true;
        }
        x += width + 4.0;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_visible_series_cannot_be_hidden() {
        assert!(!may_toggle(true, 1));
        assert!(may_toggle(true, 2));
        assert!(may_toggle(false, 0));
        assert!(may_toggle(false, 1));
    }
}
