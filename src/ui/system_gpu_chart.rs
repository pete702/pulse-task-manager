//! Live GPU & VRAM utilization history driven by the 1 Hz worker.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

use crate::modules::memory::model::ChartWindow;
use crate::platform::dxgi_gpu::DxgiGpuAdapter;
use crate::platform::pdh_gpu::GpuTelemetrySnapshot;
use crate::theme::colors;
use crate::ui::chart::{self, HeaderChip, LegendItem, ScannerSeries};
use crate::ui::chart_scale::lock_time_chart_bounds;
use eframe::egui;

#[path = "system_gpu_chart_data.rs"]
mod data;
use data::header_texts;

const CAP: usize = 1024;

#[derive(Clone, Copy)]
struct GpuPoint {
    t: f64,
    /// Adapter LUID this reading belongs to; samples from different scopes never mix.
    scope: Option<u64>,
    vram_pct: Option<f32>,
    gpu_pct: Option<f32>,
}

struct ChartState {
    points: VecDeque<GpuPoint>,
    last_key: Option<(u64, u64)>,
    badge: Arc<str>,
    context: Arc<str>,
}

static CHART: OnceLock<Mutex<ChartState>> = OnceLock::new();

fn chart_state() -> &'static Mutex<ChartState> {
    CHART.get_or_init(|| {
        Mutex::new(ChartState {
            points: VecDeque::with_capacity(CAP),
            last_key: None,
            badge: Arc::from("GPU"),
            context: Arc::from("VRAM: awaiting | GPU Engine: --"),
        })
    })
}

pub fn gpu_badge() -> Arc<str> {
    Arc::clone(&chart_state().lock().unwrap_or_else(|e| e.into_inner()).badge)
}

pub fn gpu_context() -> Arc<str> {
    Arc::clone(&chart_state().lock().unwrap_or_else(|e| e.into_inner()).context)
}

/// Total GPU engine utilization for the active adapter; None when PDH has no
/// engine row for that exact adapter. Never falls back to a global max: that
/// would silently mix adapters between frames.
pub fn total_gpu_pct(snap: &GpuTelemetrySnapshot, adapters: &[DxgiGpuAdapter]) -> Option<f32> {
    if snap.stale {
        return None;
    }
    let luid = active_luid(adapters)?;
    snap.engine_pct_by_luid.get(&luid).copied().map(|v| v.clamp(0.0, 100.0))
}

fn recent_series(limit: usize, pick: fn(&GpuPoint) -> Option<f32>) -> Vec<Option<f32>> {
    let st = chart_state().lock().unwrap_or_else(|e| e.into_inner());
    let Some(scope) = st.points.back().map(|p| p.scope) else { return Vec::new() };
    let mut out: Vec<Option<f32>> =
        st.points.iter().rev().take_while(|p| p.scope == scope).take(limit).map(pick).collect();
    out.reverse();
    out
}

/// Last GPU engine percentages as an Option tail: missing samples stay gaps.
pub fn recent_gpu_series(limit: usize) -> Vec<Option<f32>> {
    recent_series(limit, |p| p.gpu_pct)
}

/// Last VRAM percentages as an Option tail; mirrors the engine series shape.
pub fn recent_vram_series(limit: usize) -> Vec<Option<f32>> {
    recent_series(limit, |p| p.vram_pct)
}

/// Usage bytes for one exact adapter LUID; each field is `None` when that PDH
/// counter was unreadable, so a missing Shared is never a fake zero.
pub fn adapter_usage(snap: &GpuTelemetrySnapshot, luid: u64) -> Option<(Option<u64>, Option<u64>)> {
    if snap.stale {
        return None;
    }
    snap.adapters.get(&luid).map(|t| {
        (
            t.dedicated_valid.then_some(t.dedicated_used_bytes),
            t.shared_valid.then_some(t.shared_used_bytes),
        )
    })
}

/// Adapter that owns the real VRAM budget: the largest dedicated limit on hybrids.
pub fn vram_adapter(adapters: &[DxgiGpuAdapter]) -> Option<&DxgiGpuAdapter> {
    adapters.iter().filter(|a| a.dedicated_limit_bytes > 0).max_by_key(|a| a.dedicated_limit_bytes)
}

/// One active adapter for the card, chart and header.
pub fn active_luid(adapters: &[DxgiGpuAdapter]) -> Option<u64> {
    vram_adapter(adapters).or_else(|| adapters.first()).map(|a| a.luid)
}

/// Dedicated VRAM percentage for the active adapter; `--` when its telemetry is missing.
pub fn vram_usage_percent(snap: &GpuTelemetrySnapshot, adapters: &[DxgiGpuAdapter]) -> Option<f32> {
    let a = vram_adapter(adapters).or_else(|| adapters.first())?;
    if a.dedicated_limit_bytes == 0 {
        return None;
    }
    let (used, _) = adapter_usage(snap, a.luid)?;
    let used = used?;
    Some((used as f64 / a.dedicated_limit_bytes as f64 * 100.0).clamp(0.0, 100.0) as f32)
}

fn sample_key(now_secs: f64, snapshot_id: u64) -> (u64, u64) {
    ((now_secs.max(0.0) * 1000.0) as u64, snapshot_id)
}

/// Records one point per worker tick; dedups by sample time + snapshot sequence.
/// The time base is the same active-time clock used by the CPU/Memory/Storage charts.
pub fn push_sample(
    now_secs: f64,
    snapshot_id: u64,
    scope: Option<u64>,
    gpu_pct: Option<f32>,
    vram_pct: Option<f32>,
) {
    let key = sample_key(now_secs, snapshot_id);
    let mut st = chart_state().lock().unwrap_or_else(|e| e.into_inner());
    if st.last_key == Some(key) {
        return;
    }
    st.last_key = Some(key);
    if st.points.len() == CAP {
        st.points.pop_front();
    }
    st.points.push_back(GpuPoint { t: now_secs, scope, vram_pct, gpu_pct });
    st.badge = vram_pct
        .map_or_else(|| Arc::from("GPU"), |v| Arc::from(format!("{}% VRAM", v.round() as u32)));
    st.context = match (vram_pct, gpu_pct) {
        (Some(v), Some(g)) => Arc::from(format!("VRAM: {v:.0}% | GPU Engine: {g:.0}%")),
        (Some(v), None) => Arc::from(format!("VRAM: {v:.0}% | GPU Engine: --")),
        (None, Some(g)) => Arc::from(format!("VRAM: -- | GPU Engine: {g:.0}%")),
        (None, None) => Arc::from("VRAM: awaiting | GPU Engine: --"),
    };
}

fn window_id() -> egui::Id {
    egui::Id::new("pulse_gpu_chart_window")
}

fn selected_window(ctx: &egui::Context) -> ChartWindow {
    let mut w = ChartWindow::OneMin;
    ctx.data_mut(|d| w = *d.get_temp_mut_or_insert_with(window_id(), || ChartWindow::OneMin));
    w
}

pub fn render_gpu_chart(
    ui: &mut egui::Ui,
    adapters: &[DxgiGpuAdapter],
    snap: &GpuTelemetrySnapshot,
    now_secs: f64,
) {
    let has_vram = vram_adapter(adapters).is_some();
    let vram_now = vram_usage_percent(snap, adapters);
    let gpu_now = total_gpu_pct(snap, adapters);
    let rows: Vec<data::GpuRow> = {
        let st = chart_state().lock().unwrap_or_else(|e| e.into_inner());
        // Keep only the current adapter's samples; old global-max or previous-adapter
        // points must never be stitched into the same line.
        let scope = active_luid(adapters).or_else(|| st.points.back().and_then(|p| p.scope));
        st.points
            .iter()
            .filter(|p| scope.is_some_and(|s| p.scope == Some(s)))
            .map(|p| ((now_secs - p.t).max(0.0), p.vram_pct, p.gpu_pct))
            .collect()
    };
    let mut window = selected_window(ui.ctx());
    let span_min = window.seconds() as f64 / 60.0;
    let engine_segments = data::segments(&rows, span_min, true);
    let vram_segments = data::segments(&rows, span_min, false);
    let engine_points = data::series_points(&rows, span_min, true);
    let vram_points = data::series_points(&rows, span_min, false);
    let engine_id = egui::Id::new("gpu_chart_show_engine");
    let vram_id = egui::Id::new("gpu_chart_show_vram");
    let mut show_engine: bool =
        ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(engine_id, || true));
    let mut show_vram: bool =
        ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(vram_id, || true));
    let (v, g) = header_texts(snap.stale, vram_now, gpu_now, has_vram);
    let suffix = if snap.stale { " | STALE" } else { "" };
    let chip_color = if snap.stale { colors::ACCENT_AMBER } else { colors::TEXT_SECONDARY };
    let chip = HeaderChip { text: format!("{v} | {g}{suffix}"), color: chip_color };
    crate::theme::card_frame().show(ui, |ui| {
        let window_changed =
            chart::draw_header(ui, "GPU & VRAM UTILIZATION HISTORY", &mut window, &[chip]);
        ui.add_space(4.0);
        let plot_h = (ui.available_height() - 4.0).max(chart::PLOT_MIN_H);
        let plot_response = ui
            .scope(|ui| {
                chart::apply_plot_visuals(ui);
                egui_plot::Plot::new("gpu_vram_history_plot")
                    .width(ui.available_width().max(160.0))
                    .height(plot_h)
                    .show_axes([false, false])
                    .show_grid([true, true])
                    .show_background(true)
                    .show_x(false)
                    .show_y(false)
                    .auto_bounds(egui::Vec2b::new(false, false))
                    .y_grid_spacer(|_| crate::ui::chart_scale::PERCENT_Y_GRID.to_vec())
                    .x_grid_spacer(move |input| {
                        crate::ui::chart_scale::x_grid_spacer(span_min, &input)
                    })
                    .include_x(-span_min)
                    .include_x(0.0)
                    .include_y(0.0)
                    .include_y(100.0)
                    .allow_boxed_zoom(false)
                    .show(ui, |pu| {
                        lock_time_chart_bounds(
                            pu,
                            crate::ui::chart::window::seconds(window),
                            100.0,
                        );
                        if show_vram {
                            chart::add_series(
                                pu,
                                &vram_segments,
                                colors::ACCENT_CYAN,
                                true,
                                span_min,
                            );
                        }
                        if show_engine {
                            chart::add_series(
                                pu,
                                &engine_segments,
                                colors::ACCENT_PURPLE,
                                true,
                                span_min,
                            );
                        }
                    })
            })
            .inner;
        let frame = *plot_response.transform.frame();
        chart::draw_percent_y(ui, frame);
        chart::draw_time_x(ui, frame, crate::ui::chart::window::seconds(window));
        let mut legend_items = [
            LegendItem {
                id: vram_id,
                label: "VRAM",
                color: colors::ACCENT_CYAN,
                visible: show_vram,
                value: None,
            },
            LegendItem {
                id: engine_id,
                label: "GPU Engine",
                color: colors::ACCENT_PURPLE,
                visible: show_engine,
                value: None,
            },
        ];
        if chart::draw_legend(ui, frame, &mut legend_items) {
            show_vram = legend_items[0].visible;
            show_engine = legend_items[1].visible;
            ui.ctx().data_mut(|d| {
                d.insert_temp(vram_id, show_vram);
                d.insert_temp(engine_id, show_engine);
            });
        }
        let scanner_series = [
            ScannerSeries {
                label: "VRAM",
                color: colors::ACCENT_CYAN,
                points: &vram_points,
                visible: show_vram,
                unit: "%",
                decimals: 1,
            },
            ScannerSeries {
                label: "GPU Engine",
                color: colors::ACCENT_PURPLE,
                points: &engine_points,
                visible: show_engine,
                unit: "%",
                decimals: 1,
            },
        ];
        chart::draw_scanner(ui, frame, span_min, 100.0, &scanner_series);
        if window_changed {
            ui.ctx().data_mut(|d| d.insert_temp(window_id(), window));
        }
    });
}

#[cfg(test)]
#[path = "system_gpu_chart_tests.rs"]
mod tests;
