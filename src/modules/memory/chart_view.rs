//! Multi-horizon memory chart on the shared chart layer.
use crate::modules::memory::chart_axis::{window_minutes, window_seconds};
use crate::modules::memory::history::MemoryHistory;
use crate::modules::memory::model::{ChartWindow, MemorySnapshot};
use crate::modules::memory::process_spike::SpikeCulpritBasis;
use crate::theme::colors;
use crate::ui::chart::{
    add_series, draw_header, draw_legend, draw_percent_y, draw_scanner, draw_time_x,
    scanner_points, HeaderChip, LegendItem, ScannerSeries,
};
use crate::ui::chart_scale::{
    anchored, convert_to_minutes_ago, lock_time_chart_bounds, x_grid_spacer, PERCENT_Y_GRID,
};
use crate::ui::primitives::{cyber_accent, draw_cyber_corner_brackets};
use eframe::egui;
use egui_plot::{HLine, LineStyle, Plot};
use std::sync::Arc;

type AnchoredSeries = Arc<(u64, Vec<[f64; 2]>, Vec<[f64; 2]>)>;

/// Minutes-ago RAM + Commit/Swap series, rebuilt only when the history revision changes.
fn anchored_series(
    ui: &egui::Ui,
    h: &mut MemoryHistory,
    window: ChartWindow,
    has_commit: bool,
) -> AnchoredSeries {
    let id = egui::Id::new(("mem_chart_series", window.seconds(), has_commit));
    let revision = h.revision;
    if let Some(cached) = ui.ctx().data(|d| d.get_temp::<AnchoredSeries>(id)) {
        if cached.0 == revision {
            return cached;
        }
    }
    let now = h.latest_timestamp();
    let ram = anchored(convert_to_minutes_ago(&h.ram_series(window), now));
    let purple = if has_commit {
        anchored(convert_to_minutes_ago(&h.commit_series(window), now))
    } else {
        anchored(convert_to_minutes_ago(&h.swap_series(window), now))
    };
    let out: AnchoredSeries = Arc::new((revision, ram, purple));
    ui.ctx().data_mut(|d| d.insert_temp(id, Arc::clone(&out)));
    out
}

fn window_id() -> egui::Id {
    egui::Id::new("pulse_memory_chart_window")
}

pub fn selected_window(ctx: &egui::Context) -> ChartWindow {
    let mut window = ChartWindow::FiveMin;
    ctx.data_mut(|d| window = *d.get_temp_mut_or_insert_with(window_id(), || ChartWindow::FiveMin));
    window
}

pub fn set_window(ctx: &egui::Context, window: ChartWindow) {
    ctx.data_mut(|d| d.insert_temp(window_id(), window));
}

pub fn render_memory_chart(ui: &mut egui::Ui, h: &mut MemoryHistory, s: &MemorySnapshot) {
    let mut selected = selected_window(ui.ctx());
    let ram_pct = h.current_ram_percent();
    let resp = crate::theme::card_frame().show(ui, |ui| {
        ui.vertical(|ui| {
            let ram = h.current_ram_percent();
            let commit_now = s.commit_metrics_available().then(|| s.commit_usage_percent());
            let swap = s.swap_usage_percent();
            let has_commit = h.has_commit_data() || commit_now.is_some();
            let spike_text = s.latest_spike.as_ref().map(|e| match &e.culprit {
                Some(c) => {
                    let basis = match c.basis {
                        SpikeCulpritBasis::Growth => "",
                        SpikeCulpritBasis::Flat => "flat: ",
                        SpikeCulpritBasis::Resident => "resident: ",
                        SpikeCulpritBasis::Unknown => "",
                    };
                    format!(
                        "{basis}{} @ {:.0}% ({} MB)",
                        c.name,
                        e.peak_ram_pct,
                        c.ram_bytes / 1024 / 1024
                    )
                }
                None => format!("attribution -- @ {:.0}%", e.peak_ram_pct),
            });
            let leak_note =
                crate::modules::memory::leak_detector::get_top_leak().map(|(pid, mb)| {
                    format!(
                        "{} (pid {})",
                        crate::modules::memory::leak_detector::format_leak_badge(mb),
                        pid
                    )
                });
            let note = match (spike_text, leak_note) {
                (Some(spike), Some(leak)) => Some(format!("{spike} | {leak}")),
                (Some(spike), None) => Some(spike),
                (None, Some(leak)) => Some(leak),
                (None, None) => None,
            };
            let narrow = ui.available_width() < 800.0;
            let mut extra = Vec::new();
            if !narrow {
                let (label, value) = if has_commit {
                    let text = commit_now.map_or_else(|| "--".to_owned(), |c| format!("{c:.1}%"));
                    ("COMMIT", text)
                } else {
                    ("SWAP", format!("{swap:.1}%"))
                };
                extra.push(HeaderChip {
                    text: format!("RAM {ram:.1}% | {label} {value}"),
                    color: colors::TEXT_SECONDARY,
                });
            }
            let note_text =
                note.clone().unwrap_or_else(|| "BLACKBOX: ARMED (85% trigger)".to_owned());
            let note_color = if note.is_some() { colors::ACCENT_RED } else { colors::EMERALD };
            extra.push(HeaderChip { text: note_text, color: note_color });
            if draw_header(ui, "REAL-TIME MEMORY TRAJECTORY & PRESSURE", &mut selected, &extra) {
                set_window(ui.ctx(), selected);
            }
            ui.add_space(6.0);
            h.chart_window = selected;

            let span = window_minutes(selected);
            let series = anchored_series(ui, h, selected, has_commit);
            let ram_raw: &Vec<[f64; 2]> = &series.1;
            let purple_raw: &Vec<[f64; 2]> = &series.2;
            let ram_scan = scanner_points(ram_raw);
            let purple_scan = scanner_points(purple_raw);

            let screen_h = ui.ctx().screen_rect().height();
            // Fixed trajectory height: the mock keeps it compact so the
            // composition strip and diagnostics stay on screen.
            let plot_height = crate::theme::layout::chart_plot_h(246.0, screen_h);
            let plot_width = ui.available_width().max(120.0);
            let ram_id = egui::Id::new("mem_chart_show_ram");
            let commit_id = egui::Id::new("mem_chart_show_commit");
            let mut show_ram: bool =
                ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(ram_id, || true));
            let mut show_commit: bool =
                ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(commit_id, || true));
            let plot_response = ui
                .scope(|ui| {
                    crate::ui::chart::apply_plot_visuals(ui);
                    Plot::new("memory_load_plot")
                        .width(plot_width)
                        .height(plot_height)
                        .show_background(true)
                        .show_axes([false, false])
                        .show_grid([true, true])
                        .show_x(false)
                        .show_y(false)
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
                            lock_time_chart_bounds(pu, window_seconds(selected), 100.0);
                            pu.hline(
                                HLine::new(crate::theme::LOAD_WARN_PCT)
                                    .color(crate::theme::threshold_line_color())
                                    .style(LineStyle::Dashed { length: 6.0 }),
                            );
                            if show_ram {
                                add_series(
                                    pu,
                                    std::slice::from_ref(ram_raw),
                                    colors::ACCENT_CYAN,
                                    true,
                                    span,
                                );
                            }
                            if show_commit {
                                add_series(
                                    pu,
                                    std::slice::from_ref(purple_raw),
                                    colors::ACCENT_PURPLE,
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
            draw_time_x(ui, plot_rect, window_seconds(selected));
            let commit_label = if has_commit { "Commit %" } else { "Swap %" };
            let mut legend = [
                LegendItem {
                    id: ram_id,
                    label: "RAM %",
                    color: colors::ACCENT_CYAN,
                    visible: show_ram,
                    value: None,
                },
                LegendItem {
                    id: commit_id,
                    label: commit_label,
                    color: colors::ACCENT_PURPLE,
                    visible: show_commit,
                    value: None,
                },
            ];
            if draw_legend(ui, plot_rect, &mut legend) {
                show_ram = legend[0].visible;
                show_commit = legend[1].visible;
                ui.ctx().data_mut(|d| {
                    d.insert_temp(ram_id, show_ram);
                    d.insert_temp(commit_id, show_commit);
                });
            }
            let scan = [
                ScannerSeries {
                    label: "RAM",
                    color: colors::ACCENT_CYAN,
                    points: &ram_scan,
                    visible: show_ram,
                    unit: "%",
                    decimals: 1,
                },
                ScannerSeries {
                    label: if has_commit { "Commit" } else { "Swap" },
                    color: colors::ACCENT_PURPLE,
                    points: &purple_scan,
                    visible: show_commit,
                    unit: "%",
                    decimals: 1,
                },
            ];
            draw_scanner(ui, plot_rect, span, 100.0, &scan);
        });
    });
    draw_cyber_corner_brackets(ui, resp.response.rect, cyber_accent(ram_pct));
}
