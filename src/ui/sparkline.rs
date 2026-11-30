//! Gap-aware sparkline shared by the sidebar and KPI cards.

use eframe::egui::{self, Color32, Rect};

/// Maps a value into the sparkline band using explicit fixed bounds.
pub fn spark_y(value: f32, min: f32, max: f32, top: f32, bottom: f32) -> f32 {
    let v = if value.is_finite() { value.clamp(min, max) } else { min };
    bottom - ((v - min) / (max - min).max(1e-6)) * (bottom - top)
}

/// Clipped gap-aware sparkline: `None` breaks the line instead of compressing time.
/// Percentage rows pass `0.0..100.0`; rate rows pass `0.0..hi.max(1.0)`.
pub fn draw_sparkline(
    ui: &egui::Ui,
    rect: Rect,
    samples: &[Option<f32>],
    color: Color32,
    min: f32,
    max: f32,
) {
    if rect.width() <= 8.0 || rect.height() <= 4.0 || max <= min || samples.len() < 2 {
        return;
    }
    let painter = ui.painter().with_clip_rect(rect);
    let (top, bottom) = (rect.top() + 2.0, rect.bottom() - 2.0);
    let step = rect.width() / (samples.len() - 1) as f32;
    let mut seg: Vec<egui::Pos2> = Vec::new();
    let flush = |seg: &mut Vec<egui::Pos2>| {
        if seg.len() == 1 {
            let p = seg[0];
            seg.insert(0, egui::pos2(p.x - 1.5, p.y));
            seg.push(egui::pos2(p.x + 1.5, p.y));
        }
        if seg.len() >= 2 {
            // Design.md allows a micro area fill of at most 4%.
            let fill = color.gamma_multiply(0.04);
            for pair in seg.windows(2) {
                let area = Rect::from_min_max(
                    egui::pos2(pair[0].x, pair[0].y.min(pair[1].y)),
                    egui::pos2((pair[1].x + 0.8_f32).min(rect.right()), bottom),
                );
                painter.rect_filled(area, egui::Rounding::ZERO, fill);
            }
            painter.add(egui::Shape::line(std::mem::take(seg), egui::Stroke::new(1.5_f32, color)));
        }
        seg.clear();
    };
    for (i, sample) in samples.iter().enumerate() {
        match sample.filter(|v| v.is_finite()) {
            Some(v) => seg
                .push(egui::pos2(rect.left() + i as f32 * step, spark_y(v, min, max, top, bottom))),
            None => flush(&mut seg),
        }
    }
    flush(&mut seg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparkline_uses_fixed_0_to_100_bounds() {
        assert_eq!(spark_y(150.0, 0.0, 100.0, 0.0, 100.0), 0.0);
        assert_eq!(spark_y(-5.0, 0.0, 100.0, 0.0, 100.0), 100.0);
        assert_eq!(spark_y(50.0, 0.0, 100.0, 0.0, 100.0), 50.0);
        assert_eq!(spark_y(f32::NAN, 0.0, 100.0, 0.0, 100.0), 100.0);
        assert_eq!(spark_y(1.0, 0.0, 4.0, 0.0, 100.0), 75.0);
    }
}
