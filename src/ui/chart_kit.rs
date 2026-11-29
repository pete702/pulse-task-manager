//! Shared chart helpers for PULSE telemetry plots.

/// Finds the point nearest to `hover_x` using binary search (O(log N)).
pub fn find_nearest_point(points: &[[f64; 2]], hover_x: f64, max_dist: f64) -> Option<[f64; 2]> {
    if points.is_empty() {
        return None;
    }
    let idx = points.partition_point(|p| p[0] < hover_x);
    let mut best: Option<[f64; 2]> = None;
    if idx > 0 {
        best = Some(points[idx - 1]);
    }
    if idx < points.len() {
        let candidate = points[idx];
        if best.is_none_or(|p| (candidate[0] - hover_x).abs() < (p[0] - hover_x).abs()) {
            best = Some(candidate);
        }
    }
    best.filter(|p| (p[0] - hover_x).abs() <= max_dist)
}

/// Y at `x`, linearly interpolated between bracketing samples; None across a gap.
pub fn interpolated_y(points: &[[f64; 2]], x: f64) -> Option<f64> {
    let idx = points.partition_point(|p| p[0] < x);
    if let Some(p) = points.get(idx) {
        if p[0] == x {
            return p[1].is_finite().then_some(p[1]);
        }
    }
    let a = idx.checked_sub(1).and_then(|i| points.get(i))?;
    let b = points.get(idx)?;
    if !(a[1].is_finite() && b[1].is_finite()) || b[0] <= a[0] {
        return None;
    }
    let t = ((x - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
    Some(a[1] + (b[1] - a[1]) * t)
}

/// Returns the index of the point nearest to `hover_x`.
pub fn find_nearest_index(points: &[[f64; 2]], hover_x: f64) -> Option<usize> {
    if points.is_empty() {
        return None;
    }
    let idx = points.partition_point(|p| p[0] < hover_x);
    let mut best = if idx > 0 { Some(idx - 1) } else { None };
    if idx < points.len()
        && best.is_none_or(|i| (points[idx][0] - hover_x).abs() < (points[i][0] - hover_x).abs())
    {
        best = Some(idx);
    }
    best
}

/// Unified plot baseline (y_min = 0.0).
pub fn baseline_y() -> f64 {
    0.0
}

/// Unified dark chart container styling.
pub fn chart_frame() -> eframe::egui::Frame {
    crate::theme::card_frame()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nearest_point_basic() {
        let pts = [[0.0, 1.0], [1.0, 2.0], [2.0, 3.0]];
        assert_eq!(find_nearest_point(&pts, 1.2, 10.0), Some([1.0, 2.0]));
    }
    #[test]
    fn nearest_point_empty() {
        let pts: [[f64; 2]; 0] = [];
        assert_eq!(find_nearest_point(&pts, 0.0, 10.0), None);
    }
    #[test]
    fn nearest_point_max_dist() {
        let pts = [[0.0, 1.0], [10.0, 2.0]];
        assert_eq!(find_nearest_point(&pts, 5.0, 1.0), None);
    }

    #[test]
    fn interpolated_y_sits_on_the_segment_and_never_bridges_gaps() {
        let pts = [[0.0, 10.0], [2.0, 30.0]];
        assert_eq!(interpolated_y(&pts, 1.0), Some(20.0));
        assert_eq!(interpolated_y(&pts, 2.0), Some(30.0));
        let gap = [[0.0, 10.0], [1.0, f64::NAN], [2.0, 30.0]];
        assert_eq!(interpolated_y(&gap, 0.5), None);
        assert_eq!(interpolated_y(&gap, 1.0), None);
        assert_eq!(interpolated_y(&[], 0.0), None);
    }
}
