//! Memory cockpit: KPI tier, trajectory, composition, consumers and diagnostics.
use std::sync::{Mutex, OnceLock};

use eframe::egui;

use crate::app_cmd::AppCommand;
use crate::modules::memory::model::MemorySnapshot;
use crate::modules::memory::top_cards::render_memory_top_cards;
use crate::modules::memory::{chart_view, composition, diagnostics, history, memory_table};
use crate::ui::consumer_table::ConsumerTableState;

const SIDE_BY_SIDE_MIN_W: f32 = 900.0;
const TABLE_SHARE: f32 = 0.66;

static MEMORY_CONSUMER: OnceLock<Mutex<ConsumerTableState>> = OnceLock::new();

fn memory_consumer() -> &'static Mutex<ConsumerTableState> {
    MEMORY_CONSUMER.get_or_init(|| Mutex::new(ConsumerTableState::default()))
}

pub fn render_memory_cards(
    ui: &mut egui::Ui,
    mem: &MemorySnapshot,
    history: &mut history::MemoryHistory,
    cmds: &mut Vec<AppCommand>,
) {
    render_memory_top_cards(ui, mem, history);
    ui.add_space(8.0);
    chart_view::render_memory_chart(ui, history, mem);
    ui.add_space(8.0);
    composition::render_memory_composition(ui, mem);
    ui.add_space(8.0);

    let mut state = *memory_consumer().lock().unwrap_or_else(|e| e.into_inner());
    let width = ui.available_width();
    if width >= SIDE_BY_SIDE_MIN_W {
        let table_w = (width * TABLE_SHARE).floor();
        let right_w = (width - table_w - 8.0).max(240.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(table_w);
                render_table(ui, mem, &mut state, cmds);
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_width(right_w);
                diagnostics::render_memory_diagnostics(ui, mem);
            });
        });
    } else {
        render_table(ui, mem, &mut state, cmds);
        ui.add_space(8.0);
        diagnostics::render_memory_diagnostics(ui, mem);
    }
    memory_consumer().lock().unwrap_or_else(|e| e.into_inner()).selected = state.selected;
}

fn render_table(
    ui: &mut egui::Ui,
    mem: &MemorySnapshot,
    state: &mut ConsumerTableState,
    cmds: &mut Vec<AppCommand>,
) {
    if let Some(id) = memory_table::render_memory_consumers(ui, &mem.processes, state) {
        cmds.push(AppCommand::InspectInFleets(id));
    }
}
