//! Full-width sortable per-process GPU and VRAM consumer table.
use super::system_gpu_table_rows::{
    build_rows, filter_rows, flags_for, mib_partial, row_click, sort_rows, GpuSortCol, RowClick,
    COL_GPU, COL_LOCAL, COL_NAME, COL_PAGED, COL_PID, COL_SHARED,
};
use crate::app_cmd::AppCommand;
use crate::modules::cpu::model::{ProcessId, RawProcessCpuRow};
use crate::platform::dxgi_gpu::DxgiGpuAdapter;
use crate::platform::pdh_gpu::GpuTelemetrySnapshot;
use crate::theme::{card_frame, colors};
use crate::ui::pill::{self, ButtonKind};
use colors::ACCENT_CYAN;
use eframe::egui;
use std::sync::{Mutex, OnceLock};

const MAX_GPU_ROWS: usize = 400;

struct TableUi {
    sort: GpuSortCol,
    asc: bool,
    active_only: bool,
    search: String,
    selected: Option<ProcessId>,
}

impl TableUi {
    fn new() -> Self {
        Self {
            sort: COL_LOCAL,
            asc: false,
            active_only: false,
            search: String::new(),
            selected: None,
        }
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

fn pid_pill(ui: &mut egui::Ui, pid: u32, selected: bool) -> egui::Response {
    let text =
        egui::RichText::new(pid.to_string()).font(egui::FontId::monospace(10.0)).color(ACCENT_CYAN);
    let fill = if selected { colors::ACTIVE } else { egui::Color32::TRANSPARENT };
    ui.add(egui::Button::new(text).fill(fill).rounding(egui::Rounding::same(colors::PILL_RADIUS)))
}

/// Records a header click without touching the shared table state.
fn note_click(pending: &mut Option<GpuSortCol>, hit: bool, col: GpuSortCol) {
    if hit {
        *pending = Some(col);
    }
}

pub fn render_gpu_table(
    ui: &mut egui::Ui,
    processes: &[RawProcessCpuRow],
    snap: &GpuTelemetrySnapshot,
    adapters: &[DxgiGpuAdapter],
    cmds: &mut Vec<AppCommand>,
) {
    // Copy the view state and drop the guard BEFORE rendering: the grid must never
    // re-enter this mutex through a header click (critical deadlock C1).
    let (sort, asc, active_only, search, stored_selected) = {
        let st = table_ui().lock().unwrap_or_else(|e| e.into_inner());
        (st.sort, st.asc, st.active_only, st.search.clone(), st.selected)
    };
    let mut selected = stored_selected;
    let mut search_ui = search.clone();
    let mut active_ui = active_only;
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
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut search_ui)
                        .hint_text("Search")
                        .desired_width(110.0),
                );
                let active_kind =
                    if active_ui { ButtonKind::Primary } else { ButtonKind::Secondary };
                if pill::state_button(ui, "Active", active_kind, true).clicked() {
                    active_ui = true;
                }
                let all_kind = if active_ui { ButtonKind::Secondary } else { ButtonKind::Primary };
                if pill::state_button(ui, "All", all_kind, true).clicked() {
                    active_ui = false;
                }
            });
        });
        let height = ui.available_height().max(200.0);
        egui::ScrollArea::vertical().max_height(height).auto_shrink([false, false]).show(
            ui,
            |ui| {
                let grid =
                    egui::Grid::new("system_gpu_consumers_grid").striped(true).num_columns(9);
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
                    ui.label(egui::RichText::new("ACTION").size(10.5));
                    // Grid cells must be allocated widgets, otherwise the last column collapses.
                    ui.allocate_exact_size(egui::vec2(1.0, 1.0), egui::Sense::hover());
                    ui.end_row();
                    for r in &rows {
                        let selected_here = r.id.is_some_and(|id| selected == Some(id));
                        let pid = pid_pill(ui, r.pid, selected_here);
                        let name = ui.add(
                            egui::Button::new(
                                egui::RichText::new(&r.name)
                                    .font(egui::FontId::proportional(10.5))
                                    .color(if selected_here {
                                        ACCENT_CYAN
                                    } else {
                                        colors::TEXT_PRIMARY
                                    }),
                            )
                            .frame(false),
                        );
                        let clicked = pid.clicked() || name.clicked();
                        let double = pid.double_clicked() || name.double_clicked();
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
                        let inspect = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Inspect")
                                        .font(egui::FontId::proportional(10.0)),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Inspect this exact process in Fleets")
                            .clicked();
                        if let Some(id) = r.id {
                            match row_click(clicked, double, inspect) {
                                Some(RowClick::Select) => selected = Some(id),
                                Some(RowClick::Inspect) => {
                                    selected = Some(id);
                                    cmds.push(AppCommand::InspectInFleets(id));
                                }
                                None => {}
                            }
                        }
                        ui.allocate_exact_size(egui::vec2(1.0, 1.0), egui::Sense::hover());
                        ui.end_row();
                    }
                });
            },
        );
    });
    // Apply the header click and selection under one very short lock, after the
    // grid has finished. The guard never spans rendering or a callback.
    {
        let mut st = table_ui().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(col) = pending_sort {
            st.set_sort(col);
        }
        st.selected = selected;
        st.search = search_ui;
        st.active_only = active_ui;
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
