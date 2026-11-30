//! Shared chart-window helpers. Existing callers keep their own state.

use crate::modules::memory::model::ChartWindow;

/// Canonical windows used by every chart header.
pub const WINDOWS: [ChartWindow; 3] =
    [ChartWindow::OneMin, ChartWindow::FiveMin, ChartWindow::FifteenMin];

/// Seconds for a shared window.
pub fn seconds(window: ChartWindow) -> usize {
    window.seconds() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_match_the_design_windows() {
        assert_eq!(seconds(ChartWindow::OneMin), 60);
        assert_eq!(seconds(ChartWindow::FiveMin), 300);
        assert_eq!(seconds(ChartWindow::FifteenMin), 900);
        assert_eq!(WINDOWS[0], ChartWindow::OneMin);
    }
}
