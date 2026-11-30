//! Shared series rendering: 1.5px lines, 4% fill and single-point markers.

use eframe::egui::Color32;
use egui_plot::{Line, PlotPoints, PlotUi, Points};

use crate::ui::chart::style::{FILL_ALPHA, MARKER_RADIUS, SERIES_WIDTH};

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

/// Adds every finite segment with the shared visual style.
pub fn add_series(pu: &mut PlotUi, segments: &[Vec<[f64; 2]>], color: Color32, fill: bool) {
    let fill_alpha = if fill { FILL_ALPHA } else { 0.0 };
    for seg in segments {
        match segment_kind(seg) {
            SegmentKind::Empty => {}
            SegmentKind::Point => {
                pu.points(
                    Points::new(PlotPoints::new(seg.clone())).radius(MARKER_RADIUS).color(color),
                );
            }
            SegmentKind::Line => {
                pu.line(
                    Line::new(PlotPoints::new(seg.clone()))
                        .color(color)
                        .width(SERIES_WIDTH)
                        .fill(fill_alpha),
                );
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
    }
}
