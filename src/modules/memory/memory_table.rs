//! Memory consumer table in the NAHLIAD column set.
//! Working set is real; private/shared/paged pool stay `--` because the
//! process query does not expose them.
use eframe::egui;

use crate::modules::cpu::model::ProcessId;
use crate::modules::memory::model::RawProcessRow;
use crate::theme::{card_frame, colors};
use crate::ui::consumer_table::ConsumerTableState;
use crate::ui::primitives::status_chip;

const MAX_ROWS: usize = 10;
const ROW_H: f32 = 22.0;
const HEADER_H: f32 = 18.0;
const MIB: f64 = 1_048_576.0;
const GIB: f64 = 1_073_741_824.0;

struct Cols {
    width: f32,
    name_x: f32,
    name_w: f32,
    ws_x: f32,
    ws_w: f32,
    private_x: f32,
    private_w: f32,
    shared_x: f32,
    shared_w: f32,
    paged_x: f32,
    paged_w: f32,
    action_x: f32,
    action_w: f32,
}

impl Cols {
    fn new(ui: &egui::Ui) -> Self {
        let width = ui.available_width().max(120.0);
        let pid_w = 42.0;
        let ws_w = 88.0;
        let private_w = 62.0;
        let shared_w = 62.0;
        let paged_w = 84.0;
        let action_w = 56.0;
        let name_x = pid_w;
        let name_w = (width - (pid_w + ws_w + private_w + shared_w + paged_w + action_w)).max(40.0);
        let ws_x = name_x + name_w;
        let private_x = ws_x + ws_w;
        let shared_x = private_x + private_w;
        let paged_x = shared_x + shared_w;
        let action_x = paged_x + paged_w;
        Self {
            width,
            name_x,
            name_w,
            ws_x,
            ws_w,
            private_x,
            private_w,
            shared_x,
            shared_w,
            paged_x,
            paged_w,
            action_x,
            action_w,
        }
    }
}

/// Indices of the top memory workloads, ties broken by name then PID.
pub(crate) fn top_memory_rows(processes: &[RawProcessRow], limit: usize) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..processes.len()).collect();
    idx.sort_by(|&a, &b| {
        processes[b]
            .ram_bytes
            .cmp(&processes[a].ram_bytes)
            .then_with(|| processes[a].name.cmp(&processes[b].name))
            .then_with(|| processes[a].pid.cmp(&processes[b].pid))
    });
    idx.truncate(limit);
    idx
}

pub(crate) fn working_set_mb(bytes: u64) -> String {
    format!("{:.0} MB", bytes as f64 / MIB)
}

fn row_id(p: &RawProcessRow) -> ProcessId {
    ProcessId::new(p.pid, p.start_time)
}

fn gib(bytes: u64) -> f64 {
    bytes as f64 / GIB
}

pub fn render_memory_consumers(
    ui: &mut egui::Ui,
    processes: &[RawProcessRow],
    state: &mut ConsumerTableState,
) -> Option<ProcessId> {
    let mut picked = None;
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("TOP MEMORY CONSUMER PROCESSES")
                    .monospace()
                    .size(10.0)
                    .strong()
                    .color(colors::TEXT_PRIMARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let n = top_memory_rows(processes, MAX_ROWS).len();
                status_chip(ui, &format!("{n} WORKLOADS"), colors::TEXT_SECONDARY);
            });
        });
        ui.add_space(4.0);
        let cols = Cols::new(ui);
        draw_header(ui, &cols);
        let rows = top_memory_rows(processes, MAX_ROWS);
        if rows.is_empty() {
            ui.label(
                egui::RichText::new("No consumers")
                    .font(egui::FontId::monospace(10.5))
                    .color(colors::TEXT_SECONDARY),
            );
            return;
        }
        egui::ScrollArea::vertical().max_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
            for (pos, &idx) in rows.iter().enumerate() {
                let id = row_id(&processes[idx]);
                let selected = state.selected == Some(id);
                match draw_row(ui, &cols, &processes[idx], pos % 2 == 1, selected) {
                    Some(RowAction::Select) => state.selected = Some(id),
                    Some(RowAction::Inspect) => {
                        state.selected = Some(id);
                        picked = Some(id);
                    }
                    None => {}
                }
            }
        });
        let sum: u64 = rows.iter().map(|&i| processes[i].ram_bytes).sum();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("Displaying top {} memory workloads", rows.len()))
                    .monospace()
                    .size(9.0)
                    .color(colors::TEXT_MUTED),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("Working set sum: {:.1} GB", gib(sum)))
                        .monospace()
                        .size(9.0)
                        .color(colors::ACCENT_CYAN),
                );
            });
        });
        ui.label(
            egui::RichText::new(
                "Private / shared / paged pool: -- (not exposed by the process query)",
            )
            .monospace()
            .size(8.5)
            .color(colors::TEXT_MUTED),
        );
    });
    picked
}

fn draw_header(ui: &mut egui::Ui, c: &Cols) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(c.width, HEADER_H), egui::Sense::hover());
    let font = egui::FontId::monospace(9.0);
    let color = colors::TEXT_SECONDARY;
    let y = rect.center().y;
    let left = |x: f32, text: &str| {
        ui.painter().text(
            egui::pos2(rect.left() + x, y),
            egui::Align2::LEFT_CENTER,
            text,
            font.clone(),
            color,
        );
    };
    let right = |x: f32, text: &str| {
        ui.painter().text(
            egui::pos2(rect.left() + x, y),
            egui::Align2::RIGHT_CENTER,
            text,
            font.clone(),
            color,
        );
    };
    left(0.0, "PID");
    left(c.name_x, "PROCESS NAME");
    right(c.ws_x + c.ws_w, "WORKING SET");
    right(c.private_x + c.private_w, "PRIVATE");
    right(c.shared_x + c.shared_w, "SHARED");
    right(c.paged_x + c.paged_w, "PAGED POOL");
    right(c.action_x + c.action_w, "ACTION");
    let sep = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.bottom()),
        egui::pos2(rect.right(), rect.bottom() + 1.0),
    );
    ui.painter().rect_filled(sep, 0.0, colors::BORDER_SUBTLE);
}

#[derive(Clone, Copy)]
enum RowAction {
    Select,
    Inspect,
}

fn draw_row(
    ui: &mut egui::Ui,
    c: &Cols,
    row: &RawProcessRow,
    striped: bool,
    selected: bool,
) -> Option<RowAction> {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(c.width, ROW_H), egui::Sense::click());
    let fill = if selected {
        colors::ACTIVE
    } else if response.hovered() {
        colors::HOVER
    } else if striped {
        colors::ELEVATED
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    let y = rect.center().y;
    let mono = egui::FontId::monospace(9.5);
    let primary = if selected { colors::ACCENT_CYAN } else { colors::TEXT_PRIMARY };
    ui.painter().text(
        egui::pos2(rect.left(), y),
        egui::Align2::LEFT_CENTER,
        row.pid.to_string(),
        mono.clone(),
        colors::TEXT_SECONDARY,
    );
    if c.name_w > 8.0 {
        let font = egui::FontId::proportional(10.5);
        let name = fit_text(ui, row.name.as_ref(), font.clone(), c.name_w - 8.0);
        ui.painter().text(
            egui::pos2(rect.left() + c.name_x, y),
            egui::Align2::LEFT_CENTER,
            name,
            font,
            primary,
        );
    }
    let right = |x: f32, text: &str, color: egui::Color32| {
        ui.painter().text(
            egui::pos2(rect.left() + x, y),
            egui::Align2::RIGHT_CENTER,
            text,
            mono.clone(),
            color,
        );
    };
    right(c.ws_x + c.ws_w, &working_set_mb(row.ram_bytes), colors::TEXT_PRIMARY);
    right(c.private_x + c.private_w, "--", colors::TEXT_MUTED);
    right(c.shared_x + c.shared_w, "--", colors::TEXT_MUTED);
    right(c.paged_x + c.paged_w, "--", colors::TEXT_MUTED);
    let action = egui::Rect::from_min_size(
        egui::pos2(rect.left() + c.action_x, rect.top()),
        egui::vec2(c.action_w, rect.height()),
    );
    let id = ui.id().with(("memory_inspect", row.pid, row.start_time));
    let inspect = ui
        .interact(action, id, egui::Sense::click())
        .on_hover_text("Inspect this exact process in Fleets");
    let action_color = if inspect.hovered() { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
    ui.painter().text(
        egui::pos2(action.right(), y),
        egui::Align2::RIGHT_CENTER,
        "Inspect",
        egui::FontId::proportional(9.5),
        action_color,
    );
    if inspect.clicked() || response.double_clicked() {
        Some(RowAction::Inspect)
    } else if response.clicked() {
        Some(RowAction::Select)
    } else {
        None
    }
}

fn fit_text(ui: &egui::Ui, text: &str, font: egui::FontId, max_w: f32) -> String {
    if max_w <= 0.0 {
        return String::new();
    }
    let fits = |value: &str| {
        ui.painter().layout_no_wrap(value.to_owned(), font.clone(), egui::Color32::WHITE).size().x
            <= max_w
    };
    if fits(text) {
        return text.to_owned();
    }
    let mut out: String = text.chars().collect();
    while !out.is_empty() {
        out.pop();
        let candidate = format!("{out}~");
        if fits(&candidate) {
            return candidate;
        }
    }
    "~".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn row(pid: u32, name: &str, bytes: u64) -> RawProcessRow {
        RawProcessRow {
            pid,
            start_time: 1,
            name: Arc::from(name),
            ram_bytes: bytes,
            ..Default::default()
        }
    }

    #[test]
    fn rows_sort_by_working_set_with_stable_ties() {
        let rows = vec![row(1, "b", 10), row(2, "a", 30), row(3, "c", 10)];
        let idx = top_memory_rows(&rows, 2);
        assert_eq!(idx, vec![1, 0]);
        assert_eq!(working_set_mb(1_048_576), "1 MB");
        assert_eq!(working_set_mb(0), "0 MB");
    }
}
