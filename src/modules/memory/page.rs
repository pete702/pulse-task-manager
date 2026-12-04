//! Memory hardware cockpit: RAM, commit charge, kernel tiles, and history chart.

use eframe::egui;

use crate::app_cmd::AppCommand;
use crate::app_tabs::ActiveTab;
use crate::modules::cpu::table_state::{CpuSortCol, CpuTableState};
use crate::modules::memory::history::MemoryHistory;
use crate::modules::memory::model::MemorySnapshot;
use crate::modules::memory::view;
use crate::theme::{card_frame, colors, load_color};
use crate::ui::primitives::pill_button;

/// Renders the Memory hardware cockpit.
#[allow(clippy::too_many_arguments)]
pub fn render_memory_page(
    ui: &mut egui::Ui,
    mem: &MemorySnapshot,
    history: &mut MemoryHistory,
    _uptime_secs: u64,
    active_tab: &mut ActiveTab,
    cpu_table_state: &mut CpuTableState,
    cmds: &mut Vec<AppCommand>,
) {
    let pct = mem.ram_usage_percent();
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("01 Memory (RAM)")
                    .font(egui::FontId::proportional(14.0))
                    .color(colors::TEXT_PRIMARY),
            );
            ui.separator();
            ui.label(
                egui::RichText::new(format!("{:.1}%", pct))
                    .monospace()
                    .size(13.0)
                    .color(load_color(pct)),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{:.2} / {:.2} GB",
                    mem.ram_used_gib(),
                    mem.ram_total_gib()
                ))
                .monospace()
                .size(11.0)
                .color(colors::TEXT_SECONDARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_button(ui, "Trim inactive").clicked() {
                    cmds.push(AppCommand::TrimInactiveProcesses);
                }
                if crate::app_memory_deep_clean::render_deep_clean_button(
                    ui,
                    crate::platform::handle::is_app_elevated(),
                ) {
                    cmds.push(AppCommand::DeepCleanMemory);
                }
                if pill_button(ui, "View Processes ->")
                    .on_hover_text("Open the master process table")
                    .clicked()
                {
                    cpu_table_state.ensure_sort(CpuSortCol::RamBytes, false);
                    *active_tab = ActiveTab::Processes;
                    crate::core::request_process_scan();
                }
            });
        });
        if let Some(msg) = cpu_table_state.memory_trim_msg.as_deref() {
            ui.label(egui::RichText::new(msg).monospace().size(10.0).color(colors::ACCENT_CYAN));
        }
        if let Some(msg) = cpu_table_state.memory_deep_clean_msg.as_deref() {
            let color = if msg.starts_with(crate::app_memory_deep_clean::DEEP_CLEAN_ABORT_PREFIX)
                || msg.contains("Error:")
            {
                colors::ACCENT_RED
            } else {
                colors::ACCENT_CYAN
            };
            ui.label(egui::RichText::new(msg).monospace().size(10.0).color(color));
        }
        ui.label(
            egui::RichText::new(crate::app_memory_trim::TRIM_TRUTH_NOTE)
                .size(10.0)
                .color(colors::TEXT_SECONDARY),
        );
    });
    ui.add_space(6.0);

    // Two-level cockpit (top cards + full-height chart), no vertical scrollbar.
    view::render_memory_cards(ui, mem, history);
}
