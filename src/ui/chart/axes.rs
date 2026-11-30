//! Shared in-canvas axes: percentage Y labels and time X labels.

use eframe::egui::{self, Color32, Rect};

use crate::theme::tokens::{colors, with_alpha};
use crate::theme::typography::TextRole;
use crate::ui::chart_scale::{format_tick_label, format_y_tick, x_axis_ticks};

fn draw_label_bg(
    painter: &egui::Painter,
    pos: egui::Pos2,
    align: egui::Align2,
    text: &str,
    color: Color32,
) {
    let galley = painter.layout_no_wrap(text.to_owned(), TextRole::LabelSm.font(), color);
    let rect = align.anchor_rect(Rect::from_min_size(pos, galley.size()));
    painter.rect_filled(
        rect.expand2(egui::vec2(3.0, 1.0)),
        egui::Rounding::same(2.0),
        with_alpha(colors::BG_WINDOW, 220),
    );
    painter.galley(rect.min, galley, color);
}

/// Draws 100/75/50/25 percent labels on the right edge.
pub fn draw_percent_y(ui: &egui::Ui, plot_rect: Rect) {
    let painter = ui.painter();
    let color = with_alpha(colors::TEXT_SECONDARY, 135);
    draw_label_bg(
        painter,
        egui::pos2(plot_rect.right() - 6.0, plot_rect.top() + 3.0),
        egui::Align2::RIGHT_TOP,
        "100%",
        color,
    );
    for (pct, label) in [(75.0, "75%"), (50.0, "50%"), (25.0, "25%")] {
        let y = plot_rect.bottom() - (pct / 100.0) * plot_rect.height();
        draw_label_bg(
            painter,
            egui::pos2(plot_rect.right() - 6.0, y - 2.0),
            egui::Align2::RIGHT_CENTER,
            label,
            color,
        );
    }
}

/// Draws dynamic value labels (MB/s, Mbps, ms) on the right edge.
pub fn draw_value_y(ui: &egui::Ui, plot_rect: Rect, ceiling: f64, unit: &str) {
    if ceiling <= 0.0 || !ceiling.is_finite() {
        return;
    }
    let painter = ui.painter();
    let color = with_alpha(colors::TEXT_SECONDARY, 135);
    draw_label_bg(
        painter,
        egui::pos2(plot_rect.right() - 6.0, plot_rect.top() + 3.0),
        egui::Align2::RIGHT_TOP,
        &format_y_tick(ceiling, ceiling, unit),
        color,
    );
    for pct in [0.75, 0.5, 0.25] {
        let y = plot_rect.bottom() - (pct as f32) * plot_rect.height();
        draw_label_bg(
            painter,
            egui::pos2(plot_rect.right() - 6.0, y - 2.0),
            egui::Align2::RIGHT_CENTER,
            &format_y_tick(ceiling * pct, ceiling, ""),
            color,
        );
    }
}

/// Draws sparse time labels along the bottom edge.
pub fn draw_time_x(ui: &egui::Ui, plot_rect: Rect, window_secs: usize) {
    if window_secs == 0 {
        return;
    }
    let painter = ui.painter();
    let color = with_alpha(colors::TEXT_SECONDARY, 165);
    let ticks = x_axis_ticks(window_secs);
    let window_min = window_secs as f64 / 60.0;
    let y = plot_rect.bottom() - 5.0;
    let count = ticks.len();
    for (idx, tick) in ticks.iter().enumerate() {
        let x = plot_rect.right() - (*tick as f32 / window_min as f32) * plot_rect.width();
        let label = format_tick_label(window_secs, *tick);
        let (align, x_adj) = if idx == 0 {
            (egui::Align2::LEFT_BOTTOM, plot_rect.left() + 8.0)
        } else if idx + 1 == count {
            (egui::Align2::RIGHT_BOTTOM, plot_rect.right() - 8.0)
        } else {
            (egui::Align2::CENTER_BOTTOM, x)
        };
        draw_label_bg(painter, egui::pos2(x_adj, y), align, &label, color);
    }
}
