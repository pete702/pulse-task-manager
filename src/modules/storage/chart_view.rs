use crate::modules::storage::collector::IO_SPIKE_THRESHOLD_MB_S;
use crate::theme::colors;
use crate::ui::chart::{
    add_series, draw_header, draw_legend, draw_scanner, draw_time_x, draw_value_y, from_secs,
    scanner_points, seconds, HeaderChip, LegendItem, ScannerSeries,
};
use crate::ui::chart_scale::x_grid_spacer;
pub(crate) use crate::ui::chart_scale::{clean_4_axis_max, lock_time_chart_bounds};
use crate::ui::pill::{state_button, ButtonKind};
use crate::ui::primitives::{cyber_accent, draw_cyber_corner_brackets};
use eframe::egui;
use egui_plot::{GridMark, HLine, LineStyle, Plot};
use std::sync::Arc;

fn san(v: f64) -> f64 {
    if v.is_finite() {
        v.max(0.0)
    } else {
        0.0
    }
}

pub(crate) fn stepped_ceiling(
    r: &Arc<Vec<[f64; 2]>>,
    w: &Arc<Vec<[f64; 2]>>,
    sr: bool,
    sw: bool,
) -> f64 {
    let peak = r
        .iter()
        .filter(|_| sr)
        .chain(w.iter().filter(|_| sw))
        .fold(0.0_f64, |a, p| a.max(san(p[1])));
    clean_4_axis_max(peak, 1.0)
}

#[allow(clippy::too_many_arguments)]
pub fn render_storage_chart(
    ui: &mut egui::Ui,
    read: &Arc<Vec<[f64; 2]>>,
    write: &Arc<Vec<[f64; 2]>>,
    window_secs: usize,
    scope: Option<&str>,
    show_read: bool,
    show_write: bool,
    state: &mut crate::modules::storage::view::StorageViewState,
) {
    let lr = read.last().map(|p| san(p[1]) as f32).unwrap_or(0.0);
    let lw = write.last().map(|p| san(p[1]) as f32).unwrap_or(0.0);
    let mut window = from_secs(window_secs);
    let mut show_read = show_read;
    let mut show_write = show_write;
    let resp = crate::theme::card_frame().show(ui, |ui| {
        let mut extra = Vec::new();
        if let Some(scope) = scope {
            extra
                .push(HeaderChip { text: format!("SCOPE {scope}"), color: colors::TEXT_SECONDARY });
        }
        if draw_header(ui, "DISK THROUGHPUT", &mut window, &extra) {
            state.set_window_secs(seconds(window));
        }
        if scope.is_some() {
            ui.horizontal(|ui| {
                if state_button(ui, "Clear scope", ButtonKind::Ghost, true).clicked() {
                    state.clear_selected();
                }
            });
        }
        ui.add_space(4.0);
        let window_secs = seconds(window);
        let span = window_secs as f64 / 60.0;
        let ceil = stepped_ceiling(read, write, show_read, show_write);
        let step = ceil / 4.0;
        let read_scan = scanner_points(read);
        let write_scan = scanner_points(write);
        let read_id = egui::Id::new("storage_chart_show_read");
        let write_id = egui::Id::new("storage_chart_show_write");
        let plot_resp = ui
            .scope(|ui| {
                crate::ui::chart::apply_plot_visuals(ui);
                Plot::new("storage_io_plot")
                    .width(ui.available_width().max(200.0))
                    .height(220.0)
                    .show_axes([false, false])
                    .show_x(false)
                    .show_y(false)
                    .show_grid([true, true])
                    .show_background(true)
                    .auto_bounds(egui::Vec2b::new(false, false))
                    .y_grid_spacer(move |_| {
                        (0..=4)
                            .map(|i| GridMark { value: step * i as f64, step_size: step })
                            .collect()
                    })
                    .x_grid_spacer(move |input| x_grid_spacer(span, &input))
                    .include_x(-span)
                    .include_x(0.0)
                    .include_y(0.0)
                    .include_y(ceil)
                    .allow_scroll(false)
                    .allow_zoom(false)
                    .allow_drag(false)
                    .allow_boxed_zoom(false)
                    .show(ui, |pu| {
                        lock_time_chart_bounds(pu, window_secs, ceil);
                        pu.hline(
                            HLine::new(IO_SPIKE_THRESHOLD_MB_S)
                                .color(egui::Color32::from_rgba_unmultiplied(255, 42, 84, 110))
                                .style(LineStyle::Dashed { length: 6.0 }),
                        );
                        if show_read {
                            add_series(
                                pu,
                                std::slice::from_ref(&**read),
                                colors::ACCENT_CYAN,
                                true,
                                span,
                            );
                        }
                        if show_write {
                            add_series(
                                pu,
                                std::slice::from_ref(&**write),
                                colors::ACCENT_AMBER,
                                false,
                                span,
                            );
                        }
                    })
            })
            .inner;
        let rect = *plot_resp.transform.frame();
        if plot_resp.response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
        }
        draw_value_y(ui, rect, ceil, "MB/s");
        draw_time_x(ui, rect, window_secs);
        let mut legend = [
            LegendItem {
                id: read_id,
                label: "Read",
                color: colors::ACCENT_CYAN,
                visible: show_read,
                value: None,
            },
            LegendItem {
                id: write_id,
                label: "Write",
                color: colors::ACCENT_AMBER,
                visible: show_write,
                value: None,
            },
        ];
        if draw_legend(ui, rect, &mut legend) {
            show_read = legend[0].visible;
            show_write = legend[1].visible;
            state.set_show_read(show_read);
            state.set_show_write(show_write);
        }
        let scan = [
            ScannerSeries {
                label: "Read",
                color: colors::ACCENT_CYAN,
                points: &read_scan,
                visible: show_read,
                unit: " MB/s",
                decimals: 1,
            },
            ScannerSeries {
                label: "Write",
                color: colors::ACCENT_AMBER,
                points: &write_scan,
                visible: show_write,
                unit: " MB/s",
                decimals: 1,
            },
        ];
        draw_scanner(ui, rect, span, ceil, &scan);
    });
    draw_cyber_corner_brackets(ui, resp.response.rect, cyber_accent((lr + lw).clamp(0.0, 100.0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_peak_enabled_only() {
        let r = Arc::new(vec![[0.0, 10.0], [-1.0, 900.0]]);
        let w = Arc::new(vec![[0.0, 5.0], [-1.0, 20.0]]);
        let both = stepped_ceiling(&r, &w, true, true);
        let ro = stepped_ceiling(&r, &w, true, false);
        let wo = stepped_ceiling(&r, &w, false, true);
        assert!(both >= ro && both >= wo && ro >= wo);
        assert_eq!(
            stepped_ceiling(
                &Arc::new(vec![[0.0, f64::NAN]]),
                &Arc::new(vec![[0.0, 0.0]]),
                true,
                false
            ),
            1.0
        );
    }

    #[test]
    fn clean_4_axis_max_300mb_scales_to_360() {
        assert_eq!(clean_4_axis_max(300.0, 1.0), 360.0);
        assert_eq!(360.0 % 4.0, 0.0);
        assert_eq!(clean_4_axis_max(300.0, 1.0) / 4.0, 90.0);
    }
}
