//! Shared chart-window helpers. Existing callers keep their own state.

use crate::modules::memory::model::ChartWindow;

/// Canonical windows used by every chart header.
pub const WINDOWS: [ChartWindow; 3] =
    [ChartWindow::OneMin, ChartWindow::FiveMin, ChartWindow::FifteenMin];

/// Converts persisted seconds (storage/network) to the shared window.
pub fn from_secs(secs: usize) -> ChartWindow {
    match secs {
        900 => ChartWindow::FifteenMin,
        300 => ChartWindow::FiveMin,
        _ => ChartWindow::OneMin,
    }
}

/// Seconds for a shared window.
pub fn seconds(window: ChartWindow) -> usize {
    window.seconds() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_round_trip_without_persist_changes() {
        for window in WINDOWS {
            assert_eq!(from_secs(seconds(window)), window);
        }
        assert_eq!(from_secs(0), ChartWindow::OneMin);
        assert_eq!(from_secs(60), ChartWindow::OneMin);
        assert_eq!(from_secs(300), ChartWindow::FiveMin);
        assert_eq!(from_secs(900), ChartWindow::FifteenMin);
    }
}
