//! One shared hover scanner: vertical hairline, snapped dots and a tooltip.

use eframe::egui::{self, Color32, Rect};

use crate::theme::tokens::{colors, with_alpha};
use crate::theme::typography::TextRole;
use crate::ui::chart::style::SCANNER_MAX_PX;

/// One series visible to the scanner. `None` samples become an honest `--`.
pub struct ScannerSeries<'a> {
    pub label: &'a str,
    pub color: Color32,
    pub points: &'a [(f64, Option<f32>)],
    pub visible: bool,
    pub unit: &'a str,
    pub decimals: usize,
}

/// Nearest sample by x, capped by `max_dist` in data units.
pub fn nearest_sample(
    points: &[(f64, Option<f32>)],
    x: f64,
    max_dist: f64,
) -> Option<(f64, Option<f32>)> {
    if points.is_empty() {
        return None;
    }
    let idx = points.partition_point(|(t, _)| *t < x);
    let mut best = idx.checked_sub(1).map(|i| points[i]);
    if let Some(candidate) = points.get(idx) {
        if best.is_none_or(|b| (candidate.0 - x).abs() < (b.0 - x).abs()) {
            best = Some(*candidate);
        }
    }
    best.filter(|(t, _)| (t - x).abs() <= max_dist)
}

/// Formats one scanner value, always preserving a row.
pub fn value_text(value: Option<f32>, unit: &str, decimals: usize) -> String {
    match value.filter(|v| v.is_finite()) {
        Some(v) => format!("{v:.decimals$}{unit}"),
        None => "--".to_owned(),
    }
}

fn fmt_time(ago_min: f64) -> String {
    if ago_min.abs() < 0.01 {
        "now".to_owned()
    } else {
        format!("{ago_min:.1}m ago")
    }
}

/// Draws the scanner and tooltip for the visible series.
pub fn draw_scanner(
    ui: &egui::Ui,
    plot_rect: Rect,
    span_min: f64,
    y_max: f64,
    series: &[ScannerSeries<'_>],
) {
    let Some(pos) = ui.ctx().pointer_hover_pos() else { return };
    if !plot_rect.contains(pos) || span_min <= 0.0 || !y_max.is_finite() || y_max <= 0.0 {
        return;
    }
    // The legend lives in the top 20 px; do not cover it with the scanner.
    if pos.y < plot_rect.top() + 20.0 {
        return;
    }
    let frac = ((pos.x - plot_rect.left()) / plot_rect.width().max(1.0)).clamp(0.0, 1.0) as f64;
    let x = -span_min * (1.0 - frac);
    let max_dist = SCANNER_MAX_PX as f64 / plot_rect.width().max(1.0) as f64 * span_min;
    let visible: Vec<&ScannerSeries<'_>> = series.iter().filter(|s| s.visible).collect();
    if visible.is_empty() {
        return;
    }
    let mut time_x: Option<f64> = None;
    for item in &visible {
        if let Some((t, _)) = nearest_sample(item.points, x, max_dist) {
            time_x = Some(t);
            break;
        }
    }
    let Some(time_x) = time_x else { return };
    let snapped_px = plot_rect.left() + ((time_x + span_min) / span_min) as f32 * plot_rect.width();
    let painter = ui.painter();
    painter.vline(
        snapped_px,
        plot_rect.y_range(),
        egui::Stroke::new(1.0_f32, with_alpha(colors::ACCENT_CYAN, 140)),
    );
    let mut rows: Vec<(String, Color32)> = Vec::new();
    for item in &visible {
        let nearest = nearest_sample(item.points, time_x, max_dist);
        if let Some((t, value)) = nearest {
            if let Some(v) = value.filter(|v| v.is_finite()) {
                let y = plot_rect.bottom()
                    - (v.clamp(0.0, y_max as f32) / y_max as f32) * plot_rect.height();
                let px = plot_rect.left() + ((t + span_min) / span_min) as f32 * plot_rect.width();
                painter.circle_filled(egui::pos2(px, y), 3.5, item.color);
            }
            rows.push((
                format!("{}: {}", item.label, value_text(value, item.unit, item.decimals)),
                item.color,
            ));
        } else {
            rows.push((format!("{}: --", item.label), item.color));
        }
    }
    rows.insert(0, (fmt_time(-time_x), colors::TEXT_PRIMARY));
    let width = 168.0_f32;
    let height = rows.len() as f32 * 15.0 + 8.0;
    let x = (pos.x + 14.0).clamp(
        plot_rect.left() + 4.0,
        (plot_rect.right() - width - 4.0).max(plot_rect.left() + 4.0),
    );
    let y = (pos.y + 14.0).clamp(
        plot_rect.top() + 4.0,
        (plot_rect.bottom() - height - 4.0).max(plot_rect.top() + 4.0),
    );
    let rect = Rect::from_min_size(egui::pos2(x, y), egui::vec2(width, height));
    painter.rect_filled(rect, egui::Rounding::same(4.0), with_alpha(colors::BG_WINDOW, 235));
    painter.rect_stroke(
        rect,
        egui::Rounding::same(4.0),
        egui::Stroke::new(1.0_f32, colors::BORDER),
    );
    for (i, (text, color)) in rows.iter().enumerate() {
        painter.text(
            egui::pos2(x + 7.0, y + 4.0 + i as f32 * 15.0),
            egui::Align2::LEFT_TOP,
            text,
            TextRole::LabelSm.font(),
            *color,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_sample_respects_max_distance_and_missing_values() {
        let points = [(0.0, Some(10.0)), (1.0, None), (2.0, Some(30.0))];
        assert_eq!(nearest_sample(&points, 0.9, 0.2), Some((1.0, None)));
        assert_eq!(nearest_sample(&points, 0.9, 0.05), None);
        assert_eq!(nearest_sample(&points, 1.9, 0.2), Some((2.0, Some(30.0))));
    }

    #[test]
    fn missing_values_render_as_dashes_and_never_zero() {
        assert_eq!(value_text(None, "%", 1), "--");
        assert_eq!(value_text(Some(f32::NAN), "%", 1), "--");
        assert_eq!(value_text(Some(12.34), "%", 1), "12.3%");
    }
}
