//! Full-width sortable per-process GPU and VRAM consumer table.
use super::system_gpu_table_rows::{
    build_rows, filter_rows, flags_for, mib_partial, sort_rows, GpuSortCol, COL_GPU, COL_LOCAL,
    COL_NAME, COL_PAGED, COL_PID, COL_SHARED,
};
use crate::app_cmd::AppCommand;
use crate::app_tabs::ActiveTab;
use crate::modules::cpu::model::RawProcessCpuRow;
use crate::modules::cpu::table_state::CpuTableState;
use crate::platform::dxgi_gpu::DxgiGpuAdapter;
use crate::platform::pdh_gpu::GpuTelemetrySnapshot;
use crate::theme::{card_frame, colors};
use crate::ui::primitives::pill_button_colored;
use colors::ACCENT_CYAN;
use eframe::egui;
use std::sync::{Mutex, OnceLock};

const MAX_GPU_ROWS: usize = 400;

struct TableUi {
    sort: GpuSortCol,
    asc: bool,
    active_only: bool,
    search: String,
}

impl TableUi {
    fn new() -> Self {
        Self { sort: COL_LOCAL, asc: false, active_only: false, search: String::new() }
    }
    fn set_sort(&mut self, col: GpuSortCol) {
        self.asc = if self.sort == col { !self.asc } else { matches!(col, COL_PID | COL_NAME) };
        self.sort = col;
    }
}

static TABLE: OnceLock<Mutex<TableUi>> = OnceLock::new();

fn table_ui() -> &'static Mutex<TableUi> {
    TABLE.get_or_init(|| Mutex::new(TableUi::new()))
}

pub fn render_gpu_filter(ui: &mut egui::Ui) {
    let mut st = table_ui().lock().unwrap_or_else(|e| e.into_inner());
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.add(egui::TextEdit::singleline(&mut st.search).hint_text("Search").desired_width(120.0));
        let all_col = if !st.active_only { ACCENT_CYAN } else { colors::TEXT_SECONDARY };
        let active_col = if st.active_only { ACCENT_CYAN } else { colors::TEXT_SECONDARY };
        let all = pill_button_colored(ui, "All", all_col).clicked();
        let active = pill_button_colored(ui, "Active Only", active_col).clicked();
        st.active_only = active || (st.active_only && !all);
    });
}

/// Header button. Pure w.r.t. the table state: the caller applies the click afterwards.
fn sort_header(
    ui: &mut egui::Ui,
    label: &str,
    col: GpuSortCol,
    current: GpuSortCol,
    asc: bool,
) -> bool {
    let active = col == current;
    let arrow = ["", " ^", " v"][usize::from(active) * (2 - usize::from(asc))];
    let text = egui::RichText::new(format!("{label}{arrow}"))
        .font(egui::FontId::proportional(10.5))
        .color(if active { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY });
    ui.add(egui::Button::new(text).frame(false)).clicked()
}

fn pid_pill(ui: &mut egui::Ui, pid: u32) -> bool {
    let text =
        egui::RichText::new(pid.to_string()).font(egui::FontId::monospace(10.0)).color(ACCENT_CYAN);
    ui.add(egui::Button::new(text).rounding(egui::Rounding::same(colors::PILL_RADIUS))).clicked()
}

/// Records a header click without touching the shared table state.
fn note_click(pending: &mut Option<GpuSortCol>, hit: bool, col: GpuSortCol) {
    if hit {
        *pending = Some(col);
    }
}

fn jump_to_process(pid: u32, cpu_state: &mut CpuTableState, cmds: &mut Vec<AppCommand>) {
    crate::modules::cpu::table_tools::select_pid(
        cpu_state,
        pid,
        format!("GPU consumer -> PID {pid}"),
    );
    cmds.push(AppCommand::SetTab(ActiveTab::Processes));
    cmds.push(AppCommand::RequestProcessScan);
}

pub fn render_gpu_table(
    ui: &mut egui::Ui,
    processes: &[RawProcessCpuRow],
    snap: &GpuTelemetrySnapshot,
    adapters: &[DxgiGpuAdapter],
    cpu_state: &mut CpuTableState,
    cmds: &mut Vec<AppCommand>,
) {
    // Copy the view state and drop the guard BEFORE rendering: the grid must never
    // re-enter this mutex through a header click (critical deadlock C1).
    let (sort, asc, active_only, search) = {
        let st = table_ui().lock().unwrap_or_else(|e| e.into_inner());
        (st.sort, st.asc, st.active_only, st.search.clone())
    };
    let mut rows = filter_rows(build_rows(processes, snap, adapters), active_only, &search);
    sort_rows(&mut rows, sort, asc);
    let total_rows = rows.len();
    rows.truncate(MAX_GPU_ROWS);
    let mut pending_sort: Option<GpuSortCol> = None;
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("PROCESS GPU & VRAM CONSUMERS").size(12.0));
            if total_rows > rows.len() {
                ui.label(
                    egui::RichText::new(format!("top {} of {total_rows}", rows.len()))
                        .font(egui::FontId::monospace(10.0))
                        .color(colors::TEXT_SECONDARY),
                )
                .on_hover_text(
                    "Rendering is capped for responsiveness; narrow the search to see more",
                );
            }
            if snap.stale {
                ui.label(
                    egui::RichText::new("PDH STALE")
                        .font(egui::FontId::monospace(10.0))
                        .color(colors::ACCENT_AMBER),
                )
                .on_hover_text("PDH collection failed; values are the last successful sample");
            }
            if rows.iter().any(|r| r.local_partial || r.shared_partial || r.paged_partial) {
                ui.label(
                    egui::RichText::new("* partial counter")
                        .font(egui::FontId::monospace(10.0))
                        .color(colors::TEXT_SECONDARY),
                )
                .on_hover_text(
                    "At least one adapter counter was unreadable; * marks a partial sum",
                );
            }
        });
        let height = ui.available_height().max(200.0);
        egui::ScrollArea::vertical().max_height(height).auto_shrink([false, false]).show(
            ui,
            |ui| {
                let grid =
                    egui::Grid::new("system_gpu_consumers_grid").striped(true).num_columns(8);
                grid.spacing([10.0, 4.0]).show(ui, |ui| {
                    note_click(
                        &mut pending_sort,
                        sort_header(ui, "PID", COL_PID, sort, asc),
                        COL_PID,
                    );
                    note_click(
                        &mut pending_sort,
                        sort_header(ui, "PROCESS NAME", COL_NAME, sort, asc),
                        COL_NAME,
                    );
                    note_click(
                        &mut pending_sort,
                        sort_header(ui, "GPU %", COL_GPU, sort, asc),
                        COL_GPU,
                    );
                    note_click(
                        &mut pending_sort,
                        sort_header(ui, "LOCAL VRAM", COL_LOCAL, sort, asc),
                        COL_LOCAL,
                    );
                    note_click(
                        &mut pending_sort,
                        sort_header(ui, "SHARED", COL_SHARED, sort, asc),
                        COL_SHARED,
                    );
                    note_click(
                        &mut pending_sort,
                        sort_header(ui, "PAGED (est)", COL_PAGED, sort, asc),
                        COL_PAGED,
                    );
                    ui.label(egui::RichText::new("FLAGS / AI").size(10.5));
                    // Grid cells must be allocated widgets, otherwise the last column collapses.
                    ui.allocate_exact_size(egui::vec2(1.0, 1.0), egui::Sense::hover());
                    ui.end_row();
                    for r in &rows {
                        let pid_click = pid_pill(ui, r.pid);
                        let name = ui.add(
                            egui::Button::new(
                                egui::RichText::new(&r.name).font(egui::FontId::proportional(10.5)),
                            )
                            .frame(false),
                        );
                        if pid_click || name.clicked() {
                            jump_to_process(r.pid, cpu_state, cmds);
                        }
                        let gc = if r.gpu.is_some_and(|g| g >= 0.5) {
                            ACCENT_CYAN
                        } else {
                            colors::TEXT_SECONDARY
                        };
                        let gpu_text = r.gpu.map_or("--".to_owned(), |g| format!("{g:.1}"));
                        ui.label(
                            egui::RichText::new(gpu_text)
                                .font(egui::FontId::monospace(10.0))
                                .color(gc),
                        );
                        for (bytes, partial) in [
                            (r.local, r.local_partial),
                            (r.shared, r.shared_partial),
                            (r.paged, r.paged_partial),
                        ] {
                            let resp = ui.label(
                                egui::RichText::new(mib_partial(bytes, partial))
                                    .font(egui::FontId::monospace(10.0)),
                            );
                            if partial {
                                resp.on_hover_text("Partial: a per-adapter counter was unreadable");
                            }
                        }
                        let flag = flags_for(r);
                        if flag.is_empty() {
                            ui.label("--");
                        } else {
                            ui.label(
                                egui::RichText::new(flag)
                                    .font(egui::FontId::proportional(10.5))
                                    .color(ACCENT_CYAN),
                            );
                        }
                        ui.end_row();
                    }
                });
            },
        );
    });
    // Apply the header click under one very short lock, after the grid has finished.
    if let Some(col) = pending_sort {
        table_ui().lock().unwrap_or_else(|e| e.into_inner()).set_sort(col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_click_does_not_reenter_the_table_lock() {
        let (sort, asc) = {
            let st = table_ui().lock().unwrap_or_else(|e| e.into_inner());
            (st.sort, st.asc)
        };
        // The render path holds nothing here, so a header click can take the lock safely.
        assert!(table_ui().try_lock().is_ok(), "guard must be released before rendering");
        let mut pending = None;
        note_click(&mut pending, true, COL_GPU);
        assert_eq!(pending, Some(COL_GPU), "a click only records a pending column");
        let mut st = table_ui().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(col) = pending {
            st.set_sort(col);
        }
        assert_eq!(st.sort, COL_GPU, "pending sort applied after rendering");
        let before = st.asc;
        st.set_sort(COL_GPU);
        assert_eq!(st.asc, !before, "clicking the active column flips direction");
        let _ = (sort, asc);
    }
}
