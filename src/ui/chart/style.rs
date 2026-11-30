//! Shared visual constants for every real-time chart.

use eframe::egui::{self, Stroke};

use crate::theme::tokens::{colors, with_alpha};

/// One unified series stroke width.
pub const SERIES_WIDTH: f32 = 1.5;
/// Micro area fill allowed by DESIGN.md (4%).
pub const FILL_ALPHA: f32 = 0.04;
/// Marker radius for a one-sample segment.
pub const MARKER_RADIUS: f32 = 3.0;
/// Maximum hover distance from the plotted sample, in screen pixels.
pub const SCANNER_MAX_PX: f32 = 24.0;
/// Fixed header height prevents the chart from jumping when controls change.
pub const HEADER_H: f32 = 32.0;
/// Minimum plot height on short windows.
pub const PLOT_MIN_H: f32 = 140.0;

/// Applies the shared plot substrate and hairline grid colors.
pub fn apply_plot_visuals(ui: &mut egui::Ui) {
    let visuals = ui.visuals_mut();
    visuals.extreme_bg_color = colors::BG_WINDOW;
    visuals.widgets.noninteractive.bg_stroke =
        Stroke::new(1.0_f32, with_alpha(colors::BORDER, 140));
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, colors::BORDER);
}
