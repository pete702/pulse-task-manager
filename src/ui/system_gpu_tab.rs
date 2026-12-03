//! Live [05] System & GPU dashboard: compact bar + 2-column cockpit + consumers.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui;

use crate::app_cmd::AppCommand;
use crate::core::SystemSnapshot;
use crate::modules::cpu::model::RawProcessCpuRow;
use crate::modules::cpu::table_state::CpuTableState;
use crate::platform::dxgi_gpu::DxgiGpuAdapter;
use crate::platform::pdh_gpu::GpuTelemetrySnapshot;
use crate::theme::{card_frame, colors, OPTIMAL_EMERALD};
use crate::ui::system_services_view::{
    render_compact_bar, render_services_view, render_startup_view, SystemViewMode,
};

#[path = "system_gpu_chart.rs"]
pub mod system_gpu_chart;
#[path = "system_gpu_table.rs"]
pub mod system_gpu_table;
#[path = "system_gpu_table_rows.rs"]
pub mod system_gpu_table_rows;

pub use system_gpu_chart::gpu_badge;

const UPPER_H: f32 = 265.0;
const MIB: f64 = 1_048_576.0;
static ADAPTERS: OnceLock<Mutex<Vec<DxgiGpuAdapter>>> = OnceLock::new();
static DXGI_STARTED: AtomicBool = AtomicBool::new(false);

fn adapters_slot() -> &'static Mutex<Vec<DxgiGpuAdapter>> {
    ADAPTERS.get_or_init(|| Mutex::new(Vec::new()))
}

fn spawn_adapter_refresh() -> bool {
    std::thread::Builder::new()
        .name("pulse-dxgi-adapters".into())
        .spawn(|| loop {
            let list = crate::platform::dxgi_gpu::query_dxgi_gpus();
            *adapters_slot().lock().unwrap_or_else(|e| e.into_inner()) = list;
            std::thread::sleep(std::time::Duration::from_secs(2));
        })
        .is_ok()
}

/// Starts the DXGI thread exactly once; a failed spawn re-arms the flag for a later retry.
fn ensure_adapter_thread() {
    if DXGI_STARTED.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return;
    }
    if !spawn_adapter_refresh() {
        DXGI_STARTED.store(false, Ordering::Release);
    }
}

/// Latest DXGI adapter limits; refreshed off the UI thread.
pub fn background_adapters() -> Vec<DxgiGpuAdapter> {
    ensure_adapter_thread();
    adapters_slot().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Uppercase `Vendor:Device` PCI identifier, e.g. `PCI 10DE:2882`.
fn pci_id(vendor: u32, device: u32) -> String {
    format!("PCI {:04X}:{:04X}", vendor, device)
}

/// One non-red classification pill for the adapter card.
fn pill_label(integrated: bool) -> (&'static str, egui::Color32) {
    if integrated {
        ("Integrated", OPTIMAL_EMERALD)
    } else {
        ("Discrete GPU", colors::ACCENT_CYAN)
    }
}

/// Rectangular bar with a >= 4 px fill whenever usage is non-zero.
/// Missing usage renders only the `-- / --` caption, never a fake zero.
fn solid_bar(ui: &mut egui::Ui, label: &str, used: Option<u64>, limit: u64) {
    let text = match used {
        Some(u) if limit > 0 => {
            format!("{label}: {:.1} / {:.1} MB", u as f64 / MIB, limit as f64 / MIB)
        }
        _ => format!("{label}: -- / --"),
    };
    let rich =
        egui::RichText::new(text).font(egui::FontId::monospace(10.0)).color(colors::TEXT_SECONDARY);
    ui.label(rich);
    let Some(used) = used.filter(|_| limit > 0) else { return };
    let w = ui.available_width().max(80.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 10.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, egui::Rounding::same(0.0), colors::BORDER_SUBTLE);
    if used > 0 {
        let fraction = (used as f64 / limit as f64).clamp(0.0, 1.0) as f32;
        let width = (rect.width() * fraction).max(4.0).min(rect.width());
        let fill = egui::Rect::from_min_size(rect.min, egui::vec2(width, rect.height()));
        ui.painter().rect_filled(fill, egui::Rounding::same(0.0), colors::ACCENT_CYAN);
    }
}

fn render_adapter_card(
    ui: &mut egui::Ui,
    adapters: &[DxgiGpuAdapter],
    snap: &GpuTelemetrySnapshot,
    raw: &[RawProcessCpuRow],
) {
    card_frame().show(ui, |ui| {
        ui.set_min_height(UPPER_H - 18.0);
        crate::ui::primitives::pill_badge(ui, "GPU & VRAM", colors::ACCENT_CYAN);
        let Some(a) = system_gpu_chart::vram_adapter(adapters).or_else(|| adapters.first()) else {
            ui.label(
                egui::RichText::new("No hardware GPU adapter reported")
                    .color(colors::TEXT_SECONDARY),
            );
            return;
        };
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(&a.name)
                    .font(egui::FontId::monospace(13.0))
                    .strong()
                    .color(colors::TEXT_PRIMARY),
            );
            let (pill, color) = pill_label(a.integrated);
            egui::Frame::none()
                .fill(color.gamma_multiply(0.16))
                .rounding(egui::Rounding::same(4.0))
                .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(pill)
                            .font(egui::FontId::monospace(10.0))
                            .strong()
                            .color(color),
                    );
                });
        });
        ui.label(
            egui::RichText::new(format!(
                "LUID 0x{:016X} | {}",
                a.luid,
                pci_id(a.vendor_id, a.device_id)
            ))
            .font(egui::FontId::monospace(10.0))
            .color(colors::TEXT_SECONDARY),
        );
        ui.add_space(4.0);
        if snap.stale {
            ui.label(
                egui::RichText::new("STALE - WAITING FOR PDH")
                    .font(egui::FontId::monospace(10.0))
                    .color(colors::ACCENT_AMBER),
            )
            .on_hover_text("The last PDH sample failed; frozen numbers are shown as --");
        }
        // Usage is scoped to this adapter's exact LUID; an unreadable counter shows `--`.
        let (dedicated, shared) =
            system_gpu_chart::adapter_usage(snap, a.luid).unwrap_or((None, None));
        solid_bar(ui, "DEDICATED VRAM", dedicated, a.dedicated_limit_bytes);
        solid_bar(ui, "SHARED RAM", shared, a.shared_limit_bytes);
        let engine = system_gpu_chart::total_gpu_pct(snap, adapters)
            .map_or_else(|| "GPU ENGINE: --".to_owned(), |g| format!("GPU ENGINE: {g:.1}%"));
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(engine)
                .font(egui::FontId::monospace(10.0))
                .color(colors::ACCENT_CYAN),
        );
        let top = if snap.stale {
            None
        } else {
            snap.processes
                .values()
                .filter(|p| p.luid == Some(a.luid) && p.local_bytes > 0)
                .max_by_key(|p| p.local_bytes)
        };
        if let Some(top) = top {
            let name =
                raw.iter().find(|p| p.pid == top.pid).map(|p| p.name.as_ref()).unwrap_or("unknown");
            ui.label(
                egui::RichText::new(format!(
                    "TOP VRAM: {name} ({:.1} MB)",
                    top.local_bytes as f64 / MIB
                ))
                .font(egui::FontId::monospace(10.0))
                .color(colors::TEXT_SECONDARY),
            );
        }
    });
}

/// Pure upper-row split: bounded, non-zero widths for both cockpit columns.
fn upper_column_widths(available: f32, gap: f32) -> (f32, f32) {
    let usable = (available - gap).max(240.0);
    let left = (usable * 0.42).clamp(usable * 0.30, usable * 0.55);
    (left.max(120.0), (usable - left).max(160.0))
}

/// Renders the live System tab with GPU cockpit and two read-only diagnostic views.
pub fn render_system_gpu_tab(
    ui: &mut egui::Ui,
    snapshot: &Option<Arc<SystemSnapshot>>,
    cpu_state: &mut CpuTableState,
    cmds: &mut Vec<AppCommand>,
) {
    let mode = render_compact_bar(ui);
    match mode {
        SystemViewMode::GpuVram => {
            let adapters = background_adapters();
            let snap = snapshot.as_ref().and_then(|s| s.gpu.clone()).unwrap_or_default();
            // Same active-time base as the CPU/Memory/Storage charts, so F10 pause
            // and tray-hide compress time identically on every page.
            let chart_now = snapshot
                .as_ref()
                .and_then(|s| s.memory.as_ref().map(|m| m.sample_elapsed_secs))
                .unwrap_or_else(|| snapshot.as_ref().map_or(0.0, |s| s.uptime_secs as f64));
            let (left, right) =
                upper_column_widths(ui.available_width(), ui.spacing().item_spacing.x);
            // Force top_down: allocate_ui inside horizontal inherits the row layout.
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left, UPPER_H),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| render_adapter_card(ui, &adapters, &snap, raw_processes(snapshot)),
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(right, UPPER_H),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| system_gpu_chart::render_gpu_chart(ui, &adapters, &snap, chart_now),
                );
            });
            ui.add_space(6.0);
            system_gpu_table::render_gpu_table(
                ui,
                raw_processes(snapshot),
                &snap,
                &adapters,
                cpu_state,
                cmds,
            );
        }
        SystemViewMode::Services => render_services_view(ui, cpu_state, cmds),
        SystemViewMode::Startup => render_startup_view(ui),
    }
}

fn raw_processes(snapshot: &Option<Arc<SystemSnapshot>>) -> &[RawProcessCpuRow] {
    snapshot.as_ref().and_then(|s| s.cpu.as_ref()).map(|c| c.raw_processes.as_ref()).unwrap_or(&[])
}
#[cfg(test)]
#[path = "system_gpu_tab_tests.rs"]
mod tests;
