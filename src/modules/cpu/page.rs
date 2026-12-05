//! CPU hardware cockpit: charts, per-core grid, and the master Processes entry.

use crate::app_tabs::ActiveTab;
use crate::modules::cpu::chart_view::render_cpu_chart;
use crate::modules::cpu::core_grid::render_core_grid;
use crate::modules::cpu::history::CpuHistory;
use crate::modules::cpu::model::CpuSnapshot;
use crate::modules::cpu::top_cards::render_cpu_cards_row;
use crate::theme::{card_frame, colors, load_color};
use crate::ui::primitives::pill_button;
use eframe::egui;

/// Renders the CPU hardware cockpit.
pub fn render_cpu_page(
    ui: &mut egui::Ui,
    cpu: &CpuSnapshot,
    history: &mut CpuHistory,
    _uptime_secs: u64,
    active_tab: &mut ActiveTab,
    _scan_generation: u64,
) {
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("02 Processor (CPU)")
                    .font(egui::FontId::proportional(14.0))
                    .color(colors::TEXT_PRIMARY),
            );
            ui.label(
                egui::RichText::new(format!("{:.1}%", cpu.total_pct))
                    .monospace()
                    .size(13.0)
                    .color(load_color(cpu.total_pct)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill_button(ui, "View Processes ->")
                    .on_hover_text("Open the master process table")
                    .clicked()
                {
                    *active_tab = ActiveTab::Processes;
                    crate::core::request_process_scan();
                }
            });
        });
    });
    ui.add_space(6.0);
    render_overview(ui, cpu, history);
}

fn render_overview(ui: &mut egui::Ui, cpu: &CpuSnapshot, history: &mut CpuHistory) {
    render_cpu_cards_row(ui, cpu);
    ui.add_space(6.0);

    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            let grid_on = history.show_core_grid();
            let items = [("Live History Chart", !grid_on), ("Per-Core Grid", grid_on)];
            if let Some(idx) = crate::ui::grid::segmented(ui, &items) {
                history.set_show_core_grid(idx == 1);
            }
        });
        ui.add_space(6.0);
        if history.show_core_grid() {
            render_core_grid(ui, cpu);
        } else {
            render_cpu_chart(ui, history);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_cpu_history_grid_toggle() {
        let mut h = CpuHistory::new();
        assert!(!h.show_core_grid());
        h.set_show_core_grid(true);
        assert!(h.show_core_grid());
        h.set_show_core_grid(false);
        assert!(!h.show_core_grid());
    }
}
