//! Dual-series LTTB chart for CPU telemetry (1m / 5m / 15m).

use crate::modules::cpu::chart_axis::{selected_window, set_window};
use crate::modules::cpu::history::CpuHistory;
use crate::theme::colors;
use crate::ui::chart::{
    add_series, draw_header, draw_legend, draw_percent_y, draw_scanner, draw_time_x,
    scanner_points, LegendItem, ScannerSeries,
};
use crate::ui::chart_scale::{
    anchored, convert_to_minutes_ago, lock_time_chart_bounds, x_grid_spacer, PERCENT_Y_GRID,
};
use crate::ui::primitives::{cyber_accent, draw_cyber_corner_brackets};
use eframe::egui;
use egui_plot::{HLine, LineStyle, Plot};
use std::sync::Arc;

/// Renders the CPU dual-series telemetry chart.
pub fn render_cpu_chart(ui: &mut egui::Ui, h: &mut CpuHistory) {
    let mut selected = selected_window(ui.ctx());
    let peak_pct = h.current_hottest_percent();
    let resp = ui.vertical(|ui| {
        ui.add_space(6.0);
        if draw_header(ui, "CPU LOAD HISTORY", &mut selected, &[]) {
            set_window(ui.ctx(), selected);
        }
        h.chart_window = selected;

        let now = h.latest_timestamp();
        let span = selected.seconds() as f64 / 60.0;
        let total_series: Arc<Vec<[f64; 2]>> = h.total_series(selected);
        let peak_series: Arc<Vec<[f64; 2]>> = h.hottest_series(selected);
        let total_raw = anchored(convert_to_minutes_ago(&total_series, now));
        let peak_raw = anchored(convert_to_minutes_ago(&peak_series, now));
        let total_scan = scanner_points(&total_raw);
        let peak_scan = scanner_points(&peak_raw);

        let total_id = egui::Id::new("cpu_chart_show_total");
        let peak_id = egui::Id::new("cpu_chart_show_peak");
        let mut show_total: bool =
            ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(total_id, || true));
        let mut show_peak: bool =
            ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(peak_id, || true));

        let screen_h = ui.ctx().screen_rect().height();
        let plot_height = crate::theme::layout::chart_plot_h(ui.available_height(), screen_h);
        let plot_width = ui.available_width().max(120.0);
        let plot_response = ui
            .scope(|ui| {
                crate::ui::chart::apply_plot_visuals(ui);
                Plot::new("cpu_load_plot")
                    .width(plot_width)
                    .height(plot_height)
                    .show_axes([false, false])
                    .show_x(false)
                    .show_y(false)
                    .show_grid([true, true])
                    .show_background(true)
                    .auto_bounds(egui::Vec2b::new(false, false))
                    .y_grid_spacer(move |_| PERCENT_Y_GRID.to_vec())
                    .x_grid_spacer(move |input| x_grid_spacer(span, &input))
                    .include_x(-span)
                    .include_x(0.0)
                    .include_y(0.0)
                    .include_y(100.0)
                    .allow_scroll(false)
                    .allow_zoom(false)
                    .allow_drag(false)
                    .allow_boxed_zoom(false)
                    .show(ui, |pu| {
                        lock_time_chart_bounds(pu, selected.seconds() as usize, 100.0);
                        pu.hline(
                            HLine::new(crate::theme::LOAD_WARN_PCT)
                                .color(crate::theme::threshold_line_color())
                                .style(LineStyle::Dashed { length: 6.0 }),
                        );
                        if show_total {
                            add_series(
                                pu,
                                std::slice::from_ref(&total_raw),
                                colors::ACCENT_CYAN,
                                true,
                                span,
                            );
                        }
                        if show_peak {
                            add_series(
                                pu,
                                std::slice::from_ref(&peak_raw),
                                colors::ACCENT_AMBER,
                                false,
                                span,
                            );
                        }
                    })
            })
            .inner;
        let plot_rect = *plot_response.transform.frame();
        if plot_response.response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
        }
        draw_percent_y(ui, plot_rect);
        draw_time_x(ui, plot_rect, selected.seconds() as usize);

        let mut legend = [
            LegendItem {
                id: total_id,
                label: "Total CPU %",
                color: colors::ACCENT_CYAN,
                visible: show_total,
                value: None,
            },
            LegendItem {
                id: peak_id,
                label: "Peak Thread %",
                color: colors::ACCENT_AMBER,
                visible: show_peak,
                value: None,
            },
        ];
        if draw_legend(ui, plot_rect, &mut legend) {
            show_total = legend[0].visible;
            show_peak = legend[1].visible;
            ui.ctx().data_mut(|d| {
                d.insert_temp(total_id, show_total);
                d.insert_temp(peak_id, show_peak);
            });
        }
        let scan = [
            ScannerSeries {
                label: "Total",
                color: colors::ACCENT_CYAN,
                points: &total_scan,
                visible: show_total,
                unit: "%",
                decimals: 1,
            },
            ScannerSeries {
                label: "Peak",
                color: colors::ACCENT_AMBER,
                points: &peak_scan,
                visible: show_peak,
                unit: "%",
                decimals: 1,
            },
        ];
        draw_scanner(ui, plot_rect, span, 100.0, &scan);
    });
    draw_cyber_corner_brackets(ui, resp.response.rect, cyber_accent(peak_pct));
}
