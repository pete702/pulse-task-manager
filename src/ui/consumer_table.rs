//! Compact top-consumer table shared by the Memory and Processor tabs.

use std::sync::Arc;

use eframe::egui;

use crate::modules::cpu::model::{ProcessId, RawProcessCpuRow};
use crate::modules::memory::model::RawProcessRow;
use crate::theme::{card_frame, colors};

const MAX_ROWS: usize = 10;
const BODY_MAX_H: f32 = 94.0;
const ROW_H: f32 = 18.0;
const GAP: f32 = 10.0;
const INSPECT_LABEL: &str = "Inspect";
const GIB: f64 = 1_073_741_824.0;
const MIB: f64 = 1_048_576.0;

/// One rendered consumer row. `cells` has the same length as the column list.
pub struct ConsumerRow {
    pub id: ProcessId,
    pub pid: u32,
    pub name: Arc<str>,
    pub cells: Vec<String>,
}

/// Selection state owned by a tab so a repaint keeps the highlighted row.
#[derive(Clone, Copy, Debug, Default)]
pub struct ConsumerTableState {
    pub selected: Option<ProcessId>,
}

/// Memory consumer delta column header. The value is
/// `delta_bytes_per_sec` rendered in MB/s, so the unit and the number agree.
pub const DELTA_HEADER: &str = "DELTA/s";

/// Binary GiB with one decimal; a real zero is not hidden.
pub fn gib_text(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / GIB)
}

/// Signed delta rate in binary MB/s. Zero never carries a sign.
pub fn delta_text(delta_bytes_per_sec: i64) -> String {
    let mb = delta_bytes_per_sec as f64 / MIB;
    let rounded = (mb * 10.0).round() / 10.0;
    if rounded > 0.0 {
        format!("+{rounded:.1} MB/s")
    } else if rounded < 0.0 {
        format!("{rounded:.1} MB/s")
    } else {
        "0.0 MB/s".to_owned()
    }
}

/// One-decimal single-core percentage. Non-finite samples are missing, not zero.
pub fn percent_text(value: f32) -> String {
    if value.is_finite() {
        format!("{value:.1}%")
    } else {
        "--".to_owned()
    }
}

fn cpu_sort_key(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        f32::NEG_INFINITY
    }
}

fn memory_row(p: &RawProcessRow) -> ConsumerRow {
    ConsumerRow {
        id: ProcessId::new(p.pid, p.start_time),
        pid: p.pid,
        name: Arc::clone(&p.name),
        cells: vec![
            p.pid.to_string(),
            p.name.to_string(),
            gib_text(p.ram_bytes),
            delta_text(p.delta_bytes_per_sec),
        ],
    }
}

fn cpu_row(p: &RawProcessCpuRow) -> ConsumerRow {
    ConsumerRow {
        id: p.id(),
        pid: p.pid,
        name: Arc::clone(&p.name),
        cells: vec![
            p.pid.to_string(),
            p.name.to_string(),
            percent_text(p.raw_cpu_usage),
            gib_text(p.ram_bytes),
        ],
    }
}

/// Top ten by resident RAM; ties break by name then PID for a stable table.
pub fn build_memory_rows(processes: &[RawProcessRow]) -> Vec<ConsumerRow> {
    let mut sorted: Vec<&RawProcessRow> = processes.iter().collect();
    sorted.sort_by(|a, b| {
        b.ram_bytes
            .cmp(&a.ram_bytes)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    sorted.into_iter().take(MAX_ROWS).map(memory_row).collect()
}

/// Top ten by raw single-core CPU; ties break by name then PID.
pub fn build_cpu_rows(processes: &[RawProcessCpuRow]) -> Vec<ConsumerRow> {
    let mut sorted: Vec<&RawProcessCpuRow> = processes.iter().collect();
    sorted.sort_by(|a, b| {
        cpu_sort_key(b.raw_cpu_usage)
            .total_cmp(&cpu_sort_key(a.raw_cpu_usage))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    sorted.into_iter().take(MAX_ROWS).map(cpu_row).collect()
}

struct Layout {
    width: f32,
    name_x: f32,
    name_w: f32,
    metric_x: Vec<f32>,
    inspect_x: f32,
    inspect_w: f32,
}

fn measure(ui: &egui::Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), egui::FontId::monospace(10.0), colors::TEXT_PRIMARY)
        .size()
        .x
}

impl Layout {
    fn new(ui: &egui::Ui, columns: &[&str], rows: &[ConsumerRow]) -> Self {
        let width = ui.available_width().max(80.0);
        let pid_header = columns.first().copied().unwrap_or("");
        let pid_w = rows
            .iter()
            .map(|r| measure(ui, &r.pid.to_string()))
            .fold(measure(ui, pid_header), f32::max)
            + GAP;
        let metric_widths: Vec<f32> = (2..columns.len())
            .map(|i| {
                let mut w = measure(ui, columns[i]);
                for row in rows {
                    if let Some(cell) = row.cells.get(i) {
                        w = w.max(measure(ui, cell));
                    }
                }
                w + GAP
            })
            .collect();
        let inspect_w = measure(ui, INSPECT_LABEL) + GAP + 4.0;
        let fixed = pid_w + metric_widths.iter().sum::<f32>() + inspect_w;
        let name_w = (width - fixed).max(0.0);
        let mut x = pid_w;
        let name_x = x;
        x += name_w;
        let metric_x = metric_widths
            .iter()
            .map(|w| {
                let at = x;
                x += w;
                at
            })
            .collect();
        let inspect_x = x;
        Self { width, name_x, name_w, metric_x, inspect_x, inspect_w }
    }
}

fn draw_header(ui: &mut egui::Ui, layout: &Layout, columns: &[&str]) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(layout.width, 16.0), egui::Sense::hover());
    let font = egui::FontId::monospace(10.0);
    let color = colors::TEXT_SECONDARY;
    let y = rect.center().y;
    let label = |x: f32, text: &str| {
        ui.painter().text(
            egui::pos2(rect.left() + x, y),
            egui::Align2::LEFT_CENTER,
            text,
            font.clone(),
            color,
        );
    };
    if let Some(text) = columns.first() {
        label(0.0, text);
    }
    if let Some(text) = columns.get(1) {
        label(layout.name_x, text);
    }
    for (i, x) in layout.metric_x.iter().enumerate() {
        if let Some(text) = columns.get(i + 2) {
            label(*x, text);
        }
    }
    label(layout.inspect_x, INSPECT_LABEL);
    let sep = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.bottom()),
        egui::pos2(rect.right(), rect.bottom() + 1.0),
    );
    ui.painter().rect_filled(sep, 0.0, colors::BORDER_SUBTLE);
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

#[derive(Clone, Copy)]
enum RowAction {
    Select,
    Inspect,
}

fn draw_row(
    ui: &mut egui::Ui,
    layout: &Layout,
    row: &ConsumerRow,
    striped: bool,
    selected: bool,
) -> Option<RowAction> {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(layout.width, ROW_H), egui::Sense::click());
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
    let mono = egui::FontId::monospace(10.0);
    let primary = if selected { colors::ACCENT_CYAN } else { colors::TEXT_PRIMARY };
    ui.painter().text(
        egui::pos2(rect.left(), y),
        egui::Align2::LEFT_CENTER,
        row.pid.to_string(),
        mono.clone(),
        primary,
    );
    if layout.name_w > 8.0 {
        let font = egui::FontId::proportional(10.5);
        let name = fit_text(ui, row.name.as_ref(), font.clone(), layout.name_w - GAP);
        ui.painter().text(
            egui::pos2(rect.left() + layout.name_x, y),
            egui::Align2::LEFT_CENTER,
            name,
            font,
            primary,
        );
    }
    let metric_color = if selected { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
    for (i, x) in layout.metric_x.iter().enumerate() {
        if let Some(cell) = row.cells.get(i + 2) {
            ui.painter().text(
                egui::pos2(rect.left() + *x, y),
                egui::Align2::LEFT_CENTER,
                cell,
                mono.clone(),
                metric_color,
            );
        }
    }
    let inspect_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + layout.inspect_x, rect.top()),
        egui::vec2(layout.inspect_w, rect.height()),
    );
    let inspect_id = ui.id().with(("consumer_inspect", row.id.pid, row.id.start_time));
    let inspect = ui
        .interact(inspect_rect, inspect_id, egui::Sense::click())
        .on_hover_text("Inspect this exact process in Fleets");
    let inspect_color =
        if inspect.hovered() { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
    ui.painter().text(
        egui::pos2(inspect_rect.left(), y),
        egui::Align2::LEFT_CENTER,
        INSPECT_LABEL,
        egui::FontId::proportional(10.0),
        inspect_color,
    );
    if inspect.clicked() || response.double_clicked() {
        Some(RowAction::Inspect)
    } else if response.clicked() {
        Some(RowAction::Select)
    } else {
        None
    }
}

/// Single click selects; a double click or the Inspect button returns the exact identity.
pub fn render(
    ui: &mut egui::Ui,
    title: &str,
    columns: &[&str],
    rows: &[ConsumerRow],
    state: &mut ConsumerTableState,
) -> Option<ProcessId> {
    let mut picked = None;
    card_frame().show(ui, |ui| {
        ui.label(
            egui::RichText::new(title)
                .font(egui::FontId::proportional(12.0))
                .color(colors::TEXT_PRIMARY),
        );
        ui.add_space(2.0);
        let layout = Layout::new(ui, columns, rows);
        draw_header(ui, &layout, columns);
        ui.add_space(1.0);
        if rows.is_empty() {
            ui.label(
                egui::RichText::new("No consumers")
                    .font(egui::FontId::monospace(10.5))
                    .color(colors::TEXT_SECONDARY),
            );
            return;
        }
        egui::ScrollArea::vertical().max_height(BODY_MAX_H).auto_shrink([false, true]).show(
            ui,
            |ui| {
                for (index, row) in rows.iter().enumerate() {
                    let selected = state.selected == Some(row.id);
                    match draw_row(ui, &layout, row, index % 2 == 1, selected) {
                        Some(RowAction::Select) => state.selected = Some(row.id),
                        Some(RowAction::Inspect) => {
                            state.selected = Some(row.id);
                            picked = Some(row.id);
                        }
                        None => {}
                    }
                }
            },
        );
    });
    picked
}

#[cfg(test)]
#[path = "consumer_table_tests.rs"]
mod tests;
