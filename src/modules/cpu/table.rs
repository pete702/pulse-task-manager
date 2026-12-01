//! Virtualized CPU process table with search, clone grouping, sorting, and actions.
use crate::modules::cpu::model::{CpuSnapshot, ProcessCpuItem, RawProcessCpuRow};
use crate::modules::cpu::table_body::render_virtualized_table;
use crate::modules::cpu::table_menu::{action_button, GroupTarget};
use crate::modules::cpu::table_state::CpuTableState;
use crate::modules::cpu::table_tree::CpuViewMode;
use crate::platform::handle::is_app_elevated;
use crate::platform::qos::trim_process_working_set;
use crate::theme::{card_frame, colors};
use crate::ui::icons::{self, Icon};
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
static PURGE_RUNNING: AtomicBool = AtomicBool::new(false);
struct PurgeGuard;
impl Drop for PurgeGuard {
    fn drop(&mut self) {
        PURGE_RUNNING.store(false, Ordering::SeqCst);
    }
}
pub fn render_cpu_table(
    ui: &mut egui::Ui,
    cpu_snapshot: &CpuSnapshot,
    state: &mut CpuTableState,
    scan_generation: u64,
) {
    state.poll_menu_action();
    state.rebuild_if_needed(scan_generation, cpu_snapshot.processes_raw());
    let rows = state.cached_rows().unwrap_or_default();
    let total_processes = cpu_snapshot.process_count;
    let shown_rows = rows.len();
    let raw_rows = cpu_snapshot.processes_raw();
    crate::modules::cpu::process_kpis::render_process_kpis(ui, cpu_snapshot, &rows);
    ui.add_space(8.0);
    card_frame().show(ui, |ui| {
        ui.vertical(|ui| {
            render_toolbar(ui, total_processes, shown_rows, state, &rows, raw_rows);
            ui.add_space(6.0);
            if rows.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        egui::RichText::new("No processes match filter")
                            .monospace()
                            .size(12.0)
                            .color(colors::TEXT_SECONDARY),
                    );
                });
            } else {
                let height = (ui.available_height() - 4.0).max(120.0);
                render_virtualized_table(ui, &rows, raw_rows, state, height);
            }
        });
    });
}
fn badge(ui: &mut egui::Ui) {
    let elevated = is_app_elevated();
    let (text, color) =
        if elevated { ("ADMIN", colors::ACCENT_CYAN) } else { ("USER", colors::TEXT_SECONDARY) };
    ui.label(egui::RichText::new(text).monospace().size(11.0).color(color));
}
fn filter_field(ui: &mut egui::Ui, state: &mut CpuTableState, fw: f32) {
    let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(13.0, 18.0), egui::Sense::hover());
    icons::paint(ui.painter(), icon_rect, Icon::Search, colors::TEXT_MUTED, 1.25);
    let filter = ui.add(
        egui::TextEdit::singleline(&mut state.search_query)
            .id(egui::Id::new("cpu_search_filter"))
            .hint_text("Filter process...")
            .desired_width(fw),
    );
    if state.focus_search_next_frame {
        filter.request_focus();
        state.focus_search_next_frame = false;
    }
    if filter.changed() {
        state.mark_dirty();
    }
}
fn clear_btn(ui: &mut egui::Ui, state: &mut CpuTableState) {
    if ui
        .add_enabled(
            !state.search_query.is_empty(),
            egui::Button::new(egui::RichText::new("Clear").monospace().size(11.0)),
        )
        .clicked()
    {
        state.clear_search();
    }
}
fn group_density(ui: &mut egui::Ui, state: &mut CpuTableState) {
    for (mode, label) in
        [(CpuViewMode::Flat, "Flat"), (CpuViewMode::Clones, "Clones"), (CpuViewMode::Tree, "Tree")]
    {
        let active = state.view_mode == mode;
        let color = if active { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
        if action_button(ui, true, label, color).clicked() {
            state.set_view_mode(mode);
        }
    }
    super::table_tools::render_pick_button(ui);
    let label = if state.comfort_density { "Comfort" } else { "Compact" };
    if action_button(ui, true, label, colors::TEXT_SECONDARY).clicked() {
        state.comfort_density = !state.comfort_density;
    }
}
fn do_purge(raw_rows: &[RawProcessCpuRow], state: &mut CpuTableState) -> bool {
    if PURGE_RUNNING.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return false;
    }
    // The guard travels with the job: it resets the flag on completion, panic, or a dropped
    // job, so PURGE_RUNNING can never stay stuck after a worker disconnect.
    let guard = PurgeGuard;
    let mut heavy: Vec<RawProcessCpuRow> =
        raw_rows.iter().filter(|r| r.ram_bytes >= 10 * 1024 * 1024).cloned().collect();
    heavy.sort_by_key(|a| std::cmp::Reverse(a.ram_bytes));
    heavy.truncate(64);
    let total = heavy.len();
    let targets: Vec<GroupTarget> = heavy
        .iter()
        .map(|r| GroupTarget {
            pid: r.pid,
            name: r.name.to_string(),
            start_time: r.start_time,
            creation_time: r.creation_time,
            exe_path: r.exe_path.as_deref().map(str::to_owned),
        })
        .collect();
    state.spawn_menu_action(move || {
        let _guard = guard;
        let mut ok = 0;
        for t in targets {
            if trim_process_working_set(t.pid, &t.name, t.creation_time, t.exe_path).is_ok() {
                ok += 1;
            }
        }
        (format!("Purged RAM ({ok}/{total} processes)"), None, Vec::new())
    })
}
fn right_controls(
    ui: &mut egui::Ui,
    total: usize,
    shown: usize,
    raw_rows: &[RawProcessCpuRow],
    state: &mut CpuTableState,
) {
    let purge_ok = !state.paused && state.action_rx.is_none() && !raw_rows.is_empty();
    if action_button(ui, purge_ok, "Purge RAM", colors::ACCENT_CYAN).clicked() {
        do_purge(raw_rows, state);
    }
    ui.add_space(8.0);
    let pause_label = if state.paused { "Resume" } else { "Freeze" };
    if ui
        .button(pause_label)
        .on_hover_text(
            "Freeze only table row order/updates while live charts and background telemetry continue (unlike F10, which pauses global telemetry).",
        )
        .clicked()
    {
        state.toggle_pause();
    }
    ui.add_space(8.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!("{} / {} rows", shown, total))
                .monospace()
                .size(11.0)
                .color(colors::TEXT_SECONDARY),
        )
        .wrap(false),
    );
}
fn render_toolbar(
    ui: &mut egui::Ui,
    total: usize,
    shown: usize,
    state: &mut CpuTableState,
    rows: &[ProcessCpuItem],
    raw_rows: &[RawProcessCpuRow],
) {
    let selected_row = state.selected_pid.and_then(|pid| {
        rows.iter().find(|row| {
            row.pid == pid && state.selected_start_time.is_none_or(|st| row.start_time == st)
        })
    });
    let avail_w = ui.available_width();
    if avail_w >= 1500.0 {
        ui.horizontal(|ui| {
            let right_w = 300.0;
            let left_w = (avail_w - right_w - 8.0).max(240.0);
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, 0.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let fw = (avail_w * 0.22).clamp(140.0, 180.0);
                    badge(ui);
                    ui.add_space(8.0);
                    filter_field(ui, state, fw);
                    crate::modules::cpu::quick_filter::render_quick_filters(ui, state);
                    clear_btn(ui, state);
                    group_density(ui, state);
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, 0.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    let purge_ok =
                        !state.paused && state.action_rx.is_none() && !raw_rows.is_empty();
                    if action_button(ui, purge_ok, "Purge RAM", colors::ACCENT_CYAN)
                        .clicked()
                    {
                        do_purge(raw_rows, state);
                    }
                    ui.add_space(8.0);
                    let pause_label = if state.paused { "Resume" } else { "Freeze" };
                    if ui
                        .button(pause_label)
                        .on_hover_text(
                            "Freeze only table row order/updates while live charts and background telemetry continue (unlike F10, which pauses global telemetry).",
                        )
                        .clicked()
                    {
                        state.toggle_pause();
                    }
                    ui.add_space(8.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!("{} / {} rows", shown, total))
                                .monospace()
                                .size(11.0)
                                .color(colors::TEXT_SECONDARY),
                        )
                        .wrap(false),
                    );
                },
            );
        });
    } else {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let fw = (avail_w * 0.30).clamp(140.0, 180.0);
                badge(ui);
                ui.add_space(8.0);
                filter_field(ui, state, fw);
                clear_btn(ui, state);
            });
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                crate::modules::cpu::quick_filter::render_quick_filters(ui, state);
            });
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                group_density(ui, state);
                ui.add_space(8.0);
                right_controls(ui, total, shown, raw_rows, state);
            });
        });
    }
    crate::modules::cpu::table_menu_actions::render_bottom_action_bar(
        ui,
        selected_row,
        raw_rows,
        state,
    );
}
