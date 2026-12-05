//! Progress bars, tactical ticks and corner accents.

use eframe::egui::{self, Color32};

use crate::theme::layout;
use crate::theme::tokens::{colors, with_alpha};

pub fn draw_tactical_ticks(ui: &egui::Ui, rect: egui::Rect) {
    if !rect.width().is_finite()
        || !rect.height().is_finite()
        || !(rect.width() > 6.0 && rect.height() > 6.0)
    {
        return;
    }
    let tick = with_alpha(colors::BG_WINDOW, 140);
    for k in 1..20 {
        let x = rect.min.x + rect.width() * (k as f32 / 20.0);
        ui.painter().line_segment(
            [egui::pos2(x, rect.min.y + 2.0), egui::pos2(x, rect.max.y - 2.0)],
            egui::Stroke::new(1.0_f32, tick),
        );
    }
}

pub fn cyber_accent(pct: f32) -> Color32 {
    let p = if pct.is_finite() { pct.clamp(0.0, 100.0) } else { 0.0 };
    if p >= crate::theme::LOAD_WARN_PCT {
        colors::ACCENT_RED
    } else {
        with_alpha(colors::ACCENT_CYAN, 130)
    }
}

pub fn draw_cyber_corner_brackets(ui: &egui::Ui, rect: egui::Rect, color: Color32) {
    if !rect.width().is_finite() || !rect.height().is_finite() {
        return;
    }
    ui.painter().rect_stroke(
        rect,
        egui::Rounding::same(layout::RADIUS_MD),
        egui::Stroke::new(colors::BORDER_WIDTH, with_alpha(color, 76)),
    );
}

/// Slim rounded progress bar for compact metric cards.
pub fn mini_progress(ui: &egui::Ui, rect: egui::Rect, ratio: f32, color: Color32) {
    if rect.width() <= 2.0 || rect.height() <= 2.0 {
        return;
    }
    let r = if ratio.is_finite() { ratio.clamp(0.0, 1.0) } else { 0.0 };
    let painter = ui.painter();
    painter.rect_filled(rect, egui::Rounding::same(3.0_f32), colors::BORDER_SUBTLE);
    if r > 0.0 {
        let filled = egui::Rect::from_min_max(
            rect.min,
            egui::pos2(rect.left() + rect.width() * r, rect.bottom()),
        );
        painter.rect_filled(filled, egui::Rounding::same(3.0_f32), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyber_accent_uses_theme_tokens() {
        assert_eq!(cyber_accent(90.0), colors::ACCENT_RED);
        let normal = cyber_accent(50.0);
        assert_eq!(normal, with_alpha(colors::ACCENT_CYAN, 130));
        assert_eq!(cyber_accent(f32::NAN), normal);
    }
}
