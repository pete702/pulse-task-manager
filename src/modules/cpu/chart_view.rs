//! Dual-series LTTB chart for CPU telemetry (1m / 5m / 15m).
//! Mirrors memory/chart_view.rs architecture 1:1.

use crate::modules::cpu::chart_axis::selected_window;
use crate::modules::cpu::chart_hud::*;
use crate::modules::cpu::history::CpuHistory;
use crate::theme::colors;
use crate::ui::chart::style::{FILL_ALPHA, SERIES_WIDTH};
use crate::ui::chart_scale::{
    anchored, convert_to_minutes_ago, lock_time_chart_bounds, x_grid_spacer, PERCENT_Y_GRID,
};
use crate::ui::primitives::{cyber_accent, draw_cyber_corner_brackets};
use eframe::egui;
use egui_plot::{HLine, Line, LineStyle, Plot, PlotPoints};
use std::sync::Arc;

/// Renders the CPU dual-series telemetry chart.
/// Time window selector is rendered in page.rs header to avoid duplication.
pub fn render_cpu_chart(ui: &mut egui::Ui, h: &mut CpuHistory) {
    let selected = selected_window(ui.ctx());
    h.chart_window = selected;
    let peak_pct = h.current_hottest_percent();
    let resp = ui.vertical(|ui| {
        ui.add_space(6.0);

        let now = h.latest_timestamp();
        let span = h.chart_window.seconds() as f64 / 60.0;

        // Reads the LTTB-cached Arc slice and converts timestamps to relative minutes for the active window.
        let total_series: Arc<Vec<[f64; 2]>> = h.total_series(selected);
        let peak_series: Arc<Vec<[f64; 2]>> = h.hottest_series(selected);

        // Convert timestamps to minutes-ago and anchor to right edge
        let total_raw = anchored(convert_to_minutes_ago(&total_series, now));
        let peak_raw = anchored(convert_to_minutes_ago(&peak_series, now));

        // Handle empty series (startup)
        const ONE_SEC_MIN: f64 = 1.0 / 60.0;
        let total_points = if total_raw.is_empty() {
            PlotPoints::new(vec![[-ONE_SEC_MIN, 0.0], [0.0, 0.0]])
        } else {
            PlotPoints::new(total_raw.clone())
        };
        let peak_points = if peak_raw.is_empty() {
            PlotPoints::new(vec![[-ONE_SEC_MIN, 0.0], [0.0, 0.0]])
        } else {
            PlotPoints::new(peak_raw.clone())
        };

        let plot_height = ui.available_height().clamp(200.0, 340.0);
        let plot_width = ui.available_width().max(120.0);

        // Read toggle states BEFORE plot.show()
        let total_id = egui::Id::new("cpu_chart_show_total");
        let peak_id = egui::Id::new("cpu_chart_show_peak");
        let show_total: bool =
            ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(total_id, || true));
        let show_peak: bool =
            ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(peak_id, || true));

        let plot_response = Plot::new("cpu_load_plot")
            .width(plot_width)
            .height(plot_height)
            .show_axes([false, false])
            .show_grid([true, true])
            .show_x(false)
            .show_y(false)
            .auto_bounds(egui::Vec2b::new(false, false))
            .y_grid_spacer(move |_| PERCENT_Y_GRID.to_vec())
            .x_grid_spacer(move |input| x_grid_spacer(span, &input))
            .include_x(-span)
            .include_x(0.0)
            .include_y(crate::ui::chart_kit::baseline_y())
            .include_y(100.0)
            .allow_scroll(false)
            .allow_zoom(false)
            .allow_drag(false)
            .allow_boxed_zoom(false)
            .label_formatter(|name, value| {
                let ago = -value.x;
                let when =
                    if ago.abs() < 0.05 { "now".to_owned() } else { format!("{:.1}m ago", ago) };
                if name.is_empty() {
                    format!("{}: {:.1}%", when, value.y)
                } else {
                    format!("{}\n{}: {:.1}%", name, when, value.y)
                }
            })
            .show(ui, |pu| {
                lock_time_chart_bounds(pu, selected.seconds() as usize, 100.0);
                pu.hline(
                    HLine::new(85.0)
                        .color(egui::Color32::from_rgba_unmultiplied(255, 42, 84, 110))
                        .style(LineStyle::Dashed { length: 6.0 }),
                );

                if show_total {
                    pu.line(
                        Line::new(total_points)
                            .name("Total CPU %")
                            .color(colors::ACCENT_CYAN)
                            .width(SERIES_WIDTH)
                            .fill(FILL_ALPHA),
                    );
                }
                if show_peak {
                    pu.line(
                        Line::new(peak_points)
                            .name("Peak Thread %")
                            .color(colors::ACCENT_AMBER)
                            .width(SERIES_WIDTH),
                    );
                }
            });

        // Draw in-canvas HUD axis labels using the plot's frame rect
        let plot_rect = *plot_response.transform.frame();
        if plot_response.response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
        }
        draw_y_axis_hud_labels(ui, plot_rect);
        draw_x_axis_hud_labels(ui, plot_rect, selected);

        draw_hud_scanner(ui, plot_rect, span, &total_raw, &peak_raw, show_total, show_peak);
        // Draw interactive horizontal legend on top of the plot
        let (new_show_total, new_show_peak) = draw_hud_legend(ui, plot_rect);

        // Persist toggle states if changed
        if new_show_total != show_total {
            ui.ctx().data_mut(|d| d.insert_temp(total_id, new_show_total));
        }
        if new_show_peak != show_peak {
            ui.ctx().data_mut(|d| d.insert_temp(peak_id, new_show_peak));
        }
    });
    draw_cyber_corner_brackets(ui, resp.response.rect, cyber_accent(peak_pct));
}
