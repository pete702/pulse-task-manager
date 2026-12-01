//! Shared series rendering: 1.5px lines, 5% fill and single-point markers.

use eframe::egui::Color32;
use egui_plot::{Line, PlotPoints, PlotUi, Points};

use crate::ui::chart::style::{MARKER_RADIUS, SERIES_WIDTH};

/// How a segment should be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentKind {
    Empty,
    Line,
    Point,
}

/// One sample is a point; several samples form a line.
pub fn segment_kind(seg: &[[f64; 2]]) -> SegmentKind {
    match seg.len() {
        0 => SegmentKind::Empty,
        1 => SegmentKind::Point,
        _ => SegmentKind::Line,
    }
}

/// Fill is only meaningful when a segment spans a visible part of the window.
pub fn should_fill(seg: &[[f64; 2]], span_min: f64) -> bool {
    seg.len() >= 2 && span_min > 0.0 && (seg[seg.len() - 1][0] - seg[0][0]).abs() >= span_min * 0.05
}

/// Adds every finite segment with the shared visual style.
pub fn add_series(
    pu: &mut PlotUi,
    segments: &[Vec<[f64; 2]>],
    color: Color32,
    fill: bool,
    span_min: f64,
) {
    for seg in segments {
        match segment_kind(seg) {
            SegmentKind::Empty => {}
            SegmentKind::Point => {
                pu.points(
                    Points::new(PlotPoints::new(seg.clone())).radius(MARKER_RADIUS).color(color),
                );
            }
            SegmentKind::Line => {
                let mut line =
                    Line::new(PlotPoints::new(seg.clone())).color(color).width(SERIES_WIDTH);
                // `fill` is a y baseline, not an alpha: 0.0 follows the curve down to zero.
                if fill && should_fill(seg, span_min) {
                    line = line.fill(0.0_f32);
                }
                pu.line(line);
            }
        }
    }
}

/// Converts line points into scanner samples, treating NaN as a gap.
pub fn scanner_points(points: &[[f64; 2]]) -> Vec<(f64, Option<f32>)> {
    points.iter().map(|p| (p[0], p[1].is_finite().then_some(p[1] as f32))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_point_is_a_marker_not_an_invisible_line() {
        assert_eq!(segment_kind(&[]), SegmentKind::Empty);
        assert_eq!(segment_kind(&[[0.0, 1.0]]), SegmentKind::Point);
        assert_eq!(segment_kind(&[[0.0, 1.0], [1.0, 2.0]]), SegmentKind::Line);
        let scan = scanner_points(&[[0.0, 1.0], [1.0, f64::NAN]]);
        assert_eq!(scan, vec![(0.0, Some(1.0)), (1.0, None)]);
        assert!(!should_fill(&[[0.0, 1.0]], 1.0));
        assert!(!should_fill(&[[0.0, 1.0], [1.0 / 60.0, 2.0]], 1.0));
        assert!(should_fill(&[[0.0, 1.0], [0.1, 2.0]], 1.0));
    }
}
