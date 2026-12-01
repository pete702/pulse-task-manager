//! Shared cockpit grid math and compact segmented control.
use eframe::egui;

use crate::ui::pill::{state_button, ButtonKind};

/// Equal columns that fit, clamped to `1..=max_cols`.
pub fn columns(avail_w: f32, min_w: f32, max_cols: usize) -> usize {
    let w = if avail_w.is_finite() { avail_w.max(0.0) } else { 0.0 };
    let min = if min_w.is_finite() { min_w.max(40.0) } else { 40.0 };
    let max = max_cols.max(1) as f32;
    (((w + 8.0) / min).floor()).clamp(1.0, max) as usize
}

/// Width of one tile when `cols` tiles and `gap` gutters share `avail_w`.
pub fn column_width(avail_w: f32, cols: usize, gap: f32) -> f32 {
    let cols = cols.max(1);
    let gap = if gap.is_finite() { gap.max(0.0) } else { 0.0 };
    let w = if avail_w.is_finite() { avail_w.max(0.0) } else { 0.0 };
    ((w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(1.0)
}

/// Segmented control on the shared 1px state buttons; returns the clicked index.
pub fn segmented(ui: &mut egui::Ui, items: &[(&str, bool)]) -> Option<usize> {
    let mut clicked = None;
    for (idx, (label, active)) in items.iter().enumerate() {
        let kind = if *active { ButtonKind::Primary } else { ButtonKind::Secondary };
        if state_button(ui, label, kind, true).clicked() {
            clicked = Some(idx);
        }
        ui.add_space(4.0);
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::{column_width, columns};

    #[test]
    fn column_count_follows_content_width() {
        assert_eq!(columns(620.0, 136.0, 10), 4);
        assert_eq!(columns(1000.0, 136.0, 10), 7);
        assert_eq!(columns(1320.0, 136.0, 10), 9);
        assert_eq!(columns(1900.0, 136.0, 10), 10);
        assert_eq!(columns(100.0, 136.0, 10), 1);
        assert_eq!(columns(f32::NAN, 136.0, 10), 1);
        assert_eq!(columns(5000.0, 0.0, 2), 2);
    }

    #[test]
    fn column_width_keeps_exact_sum() {
        let w = column_width(1000.0, 7, 6.0);
        assert!((w * 7.0 + 6.0 * 6.0 - 1000.0).abs() < 0.01);
        assert_eq!(column_width(100.0, 0, 8.0), 100.0);
        assert!(column_width(f32::NAN, 4, 8.0) >= 1.0);
        assert!(column_width(10.0, 4, 8.0) >= 1.0);
    }
}
