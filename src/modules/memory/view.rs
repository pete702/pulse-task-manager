//! Memory HUD cards for PULSE -- 2-level cockpit matching the Processor tab.
use std::sync::{Mutex, OnceLock};

use eframe::egui;

use crate::app_cmd::AppCommand;
use crate::modules::memory::chart_view;
use crate::modules::memory::history::MemoryHistory;
use crate::modules::memory::model::MemorySnapshot;
use crate::modules::memory::top_cards::render_memory_top_cards;
use crate::ui::consumer_table::{self, ConsumerTableState};

const MEMORY_COLUMNS: &[&str] = &["PID", "NAME", "RAM", consumer_table::DELTA_HEADER];

static MEMORY_CONSUMER: OnceLock<Mutex<ConsumerTableState>> = OnceLock::new();

fn memory_consumer() -> &'static Mutex<ConsumerTableState> {
    MEMORY_CONSUMER.get_or_init(|| Mutex::new(ConsumerTableState::default()))
}

pub fn render_memory_cards(
    ui: &mut egui::Ui,
    mem: &MemorySnapshot,
    history: &mut MemoryHistory,
    cmds: &mut Vec<AppCommand>,
) {
    render_memory_top_cards(ui, mem, history);
    ui.add_space(10.0);

    let rows = consumer_table::build_memory_rows(&mem.processes);
    let mut state = *memory_consumer().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(id) =
        consumer_table::render(ui, "TOP MEMORY CONSUMERS", MEMORY_COLUMNS, &rows, &mut state)
    {
        cmds.push(AppCommand::InspectInFleets(id));
    }
    memory_consumer().lock().unwrap_or_else(|e| e.into_inner()).selected = state.selected;

    ui.add_space(10.0);
    chart_view::render_memory_chart(ui, history, mem);
}
