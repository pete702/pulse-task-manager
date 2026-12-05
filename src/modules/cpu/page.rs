//! CPU hardware cockpit: charts, per-core grid, and the master Processes entry.

use std::sync::{Mutex, OnceLock};

use eframe::egui;

use crate::app_cmd::AppCommand;
use crate::app_tabs::ActiveTab;
use crate::modules::cpu::chart_view::render_cpu_chart;
use crate::modules::cpu::core_grid::render_core_grid;
use crate::modules::cpu::history::CpuHistory;
use crate::modules::cpu::model::CpuSnapshot;
use crate::modules::cpu::top_cards::render_cpu_cards_row;
use crate::theme::{card_frame, colors, load_color};
use crate::ui::consumer_table::{self, ConsumerTableState};
use crate::ui::primitives::pill_button;

const CPU_COLUMNS: &[&str] = &["PID", "NAME", "CPU", "RAM"];

static CPU_CONSUMER: OnceLock<Mutex<ConsumerTableState>> = OnceLock::new();

fn cpu_consumer() -> &'static Mutex<ConsumerTableState> {
    CPU_CONSUMER.get_or_init(|| Mutex::new(ConsumerTableState::default()))
}

/// Renders the CPU hardware cockpit.
pub fn render_cpu_page(
    ui: &mut egui::Ui,
    cpu: &CpuSnapshot,
    history: &mut CpuHistory,
    _uptime_secs: u64,
    active_tab: &mut ActiveTab,
    _scan_generation: u64,
    cmds: &mut Vec<AppCommand>,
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
    render_overview(ui, cpu, history, cmds);
}

fn render_overview(
    ui: &mut egui::Ui,
    cpu: &CpuSnapshot,
    history: &mut CpuHistory,
    cmds: &mut Vec<AppCommand>,
) {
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

    ui.add_space(6.0);
    let rows = consumer_table::build_cpu_rows(&cpu.raw_processes);
    let mut state = *cpu_consumer().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(id) =
        consumer_table::render(ui, "TOP CPU CONSUMERS", CPU_COLUMNS, &rows, &mut state)
    {
        cmds.push(AppCommand::InspectInFleets(id));
    }
    cpu_consumer().lock().unwrap_or_else(|e| e.into_inner()).selected = state.selected;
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
