//! Network chart on the shared chart layer: traffic, latency and split.
use crate::modules::network::view::{ChartMode, NetworkViewState};
use crate::theme::colors;
use crate::ui::chart::{
    add_series, draw_header, draw_legend, draw_scanner, draw_time_x, draw_value_y, from_secs,
    scanner_points, seconds, LegendItem, ScannerSeries,
};
use crate::ui::chart_scale::{clean_4_axis_max, lock_time_chart_bounds, x_grid_spacer};
use crate::ui::pill::{state_button, ButtonKind};
use crate::ui::primitives::{cyber_accent, draw_cyber_corner_brackets};
use eframe::egui;
use egui_plot::{GridMark, Plot};
use std::sync::Arc;

fn render_header(ui: &mut egui::Ui, title: &str, window_secs: usize, state: &mut NetworkViewState) {
    let mut window = from_secs(window_secs);
    if draw_header(ui, title, &mut window, &[]) {
        state.set_window_secs(seconds(window));
    }
}

fn render_mode_bar(
    ui: &mut egui::Ui,
    current: ChartMode,
    scope: Option<&str>,
    state: &mut NetworkViewState,
) {
    ui.horizontal(|ui| {
        for (label, mode) in [
            ("Traffic", ChartMode::Traffic),
            ("Latency", ChartMode::Latency),
            ("Split", ChartMode::Split),
        ] {
            let kind = if current == mode { ButtonKind::Primary } else { ButtonKind::Secondary };
            if state_button(ui, label, kind, true).clicked() {
                state.set_mode(mode);
            }
        }
        if current != ChartMode::Latency {
            if let Some(name) = scope {
                ui.label(
                    egui::RichText::new(format!("SCOPE: {name}"))
                        .font(crate::theme::typography::TextRole::LabelSm.font())
                        .color(colors::TEXT_SECONDARY),
                );
                if state_button(ui, "Show All", ButtonKind::Ghost, true).clicked() {
                    state.set_scope_all();
                }
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_plot(
    ui: &mut egui::Ui,
    first: &Arc<Vec<[f64; 2]>>,
    second: &Arc<Vec<[f64; 2]>>,
    window_secs: usize,
    latency: bool,
) {
    let span_min = window_secs as f64 / 60.0;
    let peak = first
        .iter()
        .chain(second.iter())
        .map(|p| if p[1].is_finite() { p[1].max(0.0) } else { 0.0 })
        .fold(0.0f64, f64::max);
    let ceiling = clean_4_axis_max(peak, if latency { 4.0 } else { 1.0 });
    let step = ceiling / 4.0;
    let (n1, n2, unit) = if latency { ("Ping", "Jitter", "ms") } else { ("RX", "TX", "Mbps") };
    let first_scan = scanner_points(first);
    let second_scan = scanner_points(second);
    let first_id = egui::Id::new(("network_chart_show_first", latency));
    let second_id = egui::Id::new(("network_chart_show_second", latency));
    let mut show_first: bool =
        ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(first_id, || true));
    let mut show_second: bool =
        ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(second_id, || true));
    let y_grid =
        (0..=4).map(|i| GridMark { value: step * i as f64, step_size: step }).collect::<Vec<_>>();
    let resp = ui
        .scope(|ui| {
            crate::ui::chart::apply_plot_visuals(ui);
            Plot::new(("network_io_plot", latency))
                .width(ui.available_width().max(200.0))
                .height((ui.available_height() * 0.44).clamp(140.0, 220.0))
                .show_axes([false, false])
                .show_x(false)
                .show_y(false)
                .show_grid([true, true])
                .show_background(true)
                .auto_bounds(egui::Vec2b::new(false, false))
                .y_grid_spacer(move |_| y_grid.clone())
                .x_grid_spacer(move |input| x_grid_spacer(span_min, &input))
                .include_x(-span_min)
                .include_x(0.0)
                .include_y(0.0)
                .include_y(ceiling)
                .allow_scroll(false)
                .allow_zoom(false)
                .allow_drag(false)
                .allow_boxed_zoom(false)
                .show(ui, |pu| {
                    lock_time_chart_bounds(pu, window_secs, ceiling);
                    if show_first {
                        add_series(
                            pu,
                            std::slice::from_ref(&**first),
                            colors::ACCENT_CYAN,
                            true,
                            span_min,
                        );
                    }
                    if show_second {
                        add_series(
                            pu,
                            std::slice::from_ref(&**second),
                            colors::ACCENT_AMBER,
                            false,
                            span_min,
                        );
                    }
                })
        })
        .inner;
    let rect = *resp.transform.frame();
    if resp.response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
    }
    draw_value_y(ui, rect, ceiling, unit);
    draw_time_x(ui, rect, window_secs);
    let mut items = [
        LegendItem {
            id: first_id,
            label: n1,
            color: colors::ACCENT_CYAN,
            visible: show_first,
            value: None,
        },
        LegendItem {
            id: second_id,
            label: n2,
            color: colors::ACCENT_AMBER,
            visible: show_second,
            value: None,
        },
    ];
    if draw_legend(ui, rect, &mut items) {
        show_first = items[0].visible;
        show_second = items[1].visible;
        ui.ctx().data_mut(|d| {
            d.insert_temp(first_id, show_first);
            d.insert_temp(second_id, show_second);
        });
    }
    let scan = [
        ScannerSeries {
            label: n1,
            color: colors::ACCENT_CYAN,
            points: &first_scan,
            visible: show_first,
            unit: if latency { " ms" } else { " Mbps" },
            decimals: 1,
        },
        ScannerSeries {
            label: n2,
            color: colors::ACCENT_AMBER,
            points: &second_scan,
            visible: show_second,
            unit: if latency { " ms" } else { " Mbps" },
            decimals: 1,
        },
    ];
    draw_scanner(ui, rect, span_min, ceiling, &scan);
}

pub fn render_network_chart(
    ui: &mut egui::Ui,
    first: &Arc<Vec<[f64; 2]>>,
    second: &Arc<Vec<[f64; 2]>>,
    window_secs: usize,
    latency: bool,
    scope: Option<&str>,
    state: &mut NetworkViewState,
) {
    let mode = if latency { ChartMode::Latency } else { ChartMode::Traffic };
    let peak_now = second.last().map(|p| p[1]).unwrap_or(0.0);
    let title = if latency { "NETWORK LATENCY" } else { "NETWORK TRAFFIC" };
    let resp = crate::theme::card_frame().show(ui, |ui| {
        render_header(ui, title, window_secs, state);
        render_mode_bar(ui, mode, scope, state);
        ui.add_space(4.0);
        draw_plot(ui, first, second, window_secs, latency);
    });
    draw_cyber_corner_brackets(
        ui,
        resp.response.rect,
        cyber_accent(peak_now.clamp(0.0, 100.0) as f32),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn render_network_split(
    ui: &mut egui::Ui,
    t_first: &Arc<Vec<[f64; 2]>>,
    t_second: &Arc<Vec<[f64; 2]>>,
    l_first: &Arc<Vec<[f64; 2]>>,
    l_second: &Arc<Vec<[f64; 2]>>,
    window_secs: usize,
    scope: Option<&str>,
    state: &mut NetworkViewState,
) {
    let resp = crate::theme::card_frame().show(ui, |ui| {
        render_header(ui, "NETWORK SPLIT", window_secs, state);
        render_mode_bar(ui, ChartMode::Split, scope, state);
        ui.add_space(4.0);
        if ui.available_width() >= 720.0 {
            ui.columns(2, |cols| {
                draw_plot(&mut cols[0], t_first, t_second, window_secs, false);
                draw_plot(&mut cols[1], l_first, l_second, window_secs, true);
            });
        } else {
            draw_plot(ui, t_first, t_second, window_secs, false);
            ui.add_space(4.0);
            draw_plot(ui, l_first, l_second, window_secs, true);
        }
    });
    draw_cyber_corner_brackets(ui, resp.response.rect, cyber_accent(100.0));
}

#[cfg(test)]
#[path = "chart_view_tests.rs"]
mod tests;
