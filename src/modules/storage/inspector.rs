//! Bottom: full-width top process disk activity.
use super::view_helpers::truncate;
use crate::app_cmd::AppCommand;
use crate::modules::cpu::model::{ProcessId, RawProcessCpuRow};
use crate::modules::memory::formatters::format_bytes;
use crate::modules::storage::inspector_group::{
    cached_consumers, consumer_click, filter_on, last_scan, ConsumerClick,
};
use crate::modules::storage::model::{DiskVolumeInfo, StorageSnapshot};
use crate::modules::storage::physical_disk::drive_letter;
use crate::theme::{card_frame, colors};
use eframe::egui;
use std::sync::Arc;
/// Full-width activity across 100% of the pane at all times.
pub fn render_selection_split(
    ui: &mut egui::Ui,
    snap: &StorageSnapshot,
    raw_processes: &[RawProcessCpuRow],
    scan_id: u64,
    selected: &Option<Arc<str>>,
    selected_pid: &mut Option<ProcessId>,
    cmds: &mut Vec<AppCommand>,
) {
    let vol = snap.volumes.iter().find(|v| selected.as_ref() == Some(&v.mount_point)).cloned();
    let disk_volumes: Vec<DiskVolumeInfo> = match vol.as_ref() {
        Some(v) if !v.physical_disks.is_empty() => {
            snap.volumes.iter().filter(|x| x.physical_disks == v.physical_disks).cloned().collect()
        }
        Some(v) => vec![v.clone()],
        None => Vec::new(),
    };
    let letters = disk_letters(&disk_volumes);
    render_activity_card(ui, raw_processes, &letters, scan_id, selected, selected_pid, cmds);
}
fn disk_letters(volumes: &[DiskVolumeInfo]) -> Vec<char> {
    let mut out: Vec<char> = Vec::new();
    for v in volumes {
        if let Some(letter) = drive_letter(&v.mount_point) {
            if !out.contains(&letter) {
                out.push(letter);
            }
        }
    }
    out
}
#[allow(clippy::too_many_arguments)]
fn render_activity_card(
    ui: &mut egui::Ui,
    raw: &[RawProcessCpuRow],
    letters: &[char],
    scan_id: u64,
    selected: &Option<Arc<str>>,
    selected_pid: &mut Option<ProcessId>,
    cmds: &mut Vec<AppCommand>,
) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height((ui.available_height() - 4.0).max(150.0));
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("TOP PROCESS DISK ACTIVITY")
                    .monospace()
                    .size(12.0)
                    .color(colors::TEXT_PRIMARY),
            )
            .on_hover_text(
                "Process Logical I/O: per-process OS file/cache activity. Physical Disk I/O: hardware device throughput.",
            );
            if selected.is_some() && !letters.is_empty() {
                let scope: Vec<String> = letters.iter().map(|c| format!("{c}:")).collect();
                let filter = *filter_on().lock().unwrap_or_else(|e| e.into_inner());
                let matched = if filter {
                    raw.iter()
                        .filter(|r| {
                            r.drive_letter.map(|b| letters.contains(&(b as char))).unwrap_or(false)
                        })
                        .count()
                } else {
                    raw.len()
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if filter {
                        ui.label(
                            egui::RichText::new(format!("{matched} of {} procs", raw.len()))
                                .monospace()
                                .size(10.0)
                                .color(colors::ACCENT_CYAN),
                        );
                    }
                    let on_label = format!("On {}", scope.join(","));
                    let on_color =
                        if filter { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
                    if ui
                        .add(egui::Button::new(
                            egui::RichText::new(on_label).monospace().size(10.0).color(on_color),
                        ))
                        .clicked()
                    {
                        *filter_on().lock().unwrap_or_else(|e| e.into_inner()) = !filter;
                    }
                    let all_color =
                        if filter { colors::TEXT_SECONDARY } else { colors::ACCENT_CYAN };
                    if ui
                        .add(egui::Button::new(
                            egui::RichText::new("All Drives")
                                .monospace()
                                .size(10.0)
                                .color(all_color),
                        ))
                        .clicked()
                    {
                        *filter_on().lock().unwrap_or_else(|e| e.into_inner()) = false;
                    }
                });
            }
        });
        ui.add_space(4.0);
        let filter_on_flag = *filter_on().lock().unwrap_or_else(|e| e.into_inner());
        let active: Option<&[char]> = if filter_on_flag && selected.is_some() && !letters.is_empty()
        {
            Some(letters)
        } else {
            None
        };
        render_consumers(ui, raw, scan_id, active, selected_pid, cmds);
    });
}
fn draw_table_row(
    ui: &mut egui::Ui,
    widths: [f32; 5],
    cells: [(&str, egui::Color32); 5],
    is_header: bool,
    selected: bool,
) -> (egui::Response, bool) {
    let mut inspect = false;
    let response = ui
        .horizontal(|ui| {
            if selected {
                let rect = egui::Rect::from_min_size(
                    ui.cursor().min,
                    egui::vec2(ui.available_width(), 18.0),
                );
                ui.painter().rect_filled(rect, egui::Rounding::same(0.0_f32), colors::ACTIVE);
            }
            ui.style_mut().spacing.item_spacing.x = 8.0;
            for (i, ((text, col), col_w)) in cells.iter().zip(widths.iter()).enumerate() {
                let layout = if i == 0 || i == 4 {
                    egui::Layout::left_to_right(egui::Align::Center)
                } else {
                    egui::Layout::right_to_left(egui::Align::Center)
                };
                ui.allocate_ui_with_layout(egui::vec2(*col_w, 18.0), layout, |ui| {
                    ui.set_min_width(*col_w);
                    ui.set_max_width(*col_w);
                    let sz = if is_header { 10.0 } else { 11.0 };
                    if i == 4 && !is_header {
                        let button = egui::Button::new(
                            egui::RichText::new("Inspect").monospace().size(10.0),
                        )
                        .frame(false);
                        if ui.add(button).on_hover_text("Inspect in Fleets").clicked() {
                            inspect = true;
                        }
                    } else {
                        ui.label(egui::RichText::new(*text).monospace().size(sz).color(*col));
                    }
                });
            }
        })
        .response;
    let response = if is_header { response } else { response.interact(egui::Sense::click()) };
    (response, inspect)
}
fn render_consumers(
    ui: &mut egui::Ui,
    raw: &[RawProcessCpuRow],
    scan_id: u64,
    filter: Option<&[char]>,
    selected_pid: &mut Option<ProcessId>,
    cmds: &mut Vec<AppCommand>,
) {
    ui.set_min_height(150.0);
    // Keyed by the real monotonic scan id: a recycled slice pointer can no longer alias.
    let top = cached_consumers(scan_id, raw, filter);
    let active = top.iter().any(|g| g.total >= 0.05);
    if !active {
        let ago = last_scan()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(-1.0);
        let ago_txt = if ago < 0.0 { "just now".to_owned() } else { format!("{ago:.0}s ago") };
        let empty = format!(
            "No active process disk I/O (>= 0.05 MB/s). Last scan: {ago_txt} (monitoring {} processes)",
            raw.len()
        );
        ui.label(egui::RichText::new(empty).monospace().size(11.0).color(colors::TEXT_SECONDARY));
        return;
    }
    let row_w = ui.available_width().max(320.0);
    let w_read = 88.0;
    let w_write = 88.0;
    let w_ram = 92.0;
    let w_act = 66.0;
    let w_proc = (row_w - w_read - w_write - w_ram - w_act - 32.0).max(140.0);
    let widths = [w_proc, w_read, w_write, w_ram, w_act];
    let _ = draw_table_row(
        ui,
        widths,
        [
            ("PROCESS", colors::TEXT_SECONDARY),
            ("READ MB/s", colors::TEXT_SECONDARY),
            ("WRITE MB/s", colors::TEXT_SECONDARY),
            ("RAM", colors::TEXT_SECONDARY),
            ("ACTION", colors::TEXT_SECONDARY),
        ],
        true,
        false,
    );
    let (sep, _) =
        ui.allocate_exact_size(egui::vec2(row_w, 1.0), egui::Sense::focusable_noninteractive());
    ui.painter().rect_filled(sep, 0.0, crate::theme::colors::BORDER_SUBTLE);
    ui.add_space(4.0);
    for g in top.iter() {
        let label = if g.count > 1 { format!("{} (x{})", g.name, g.count) } else { g.name.clone() };
        let badge = g.drive.map(|d| format!(" {d}:")).unwrap_or_default();
        let short = truncate(&format!("{label}{badge}"), 38);
        let read_s = format!("{:.1}", g.read);
        let write_s = format!("{:.1}", g.write);
        let ram_s = format_bytes(g.ram_bytes);
        let is_selected = *selected_pid == Some(g.id);
        let (response, inspect) = draw_table_row(
            ui,
            widths,
            [
                (short.as_str(), colors::TEXT_PRIMARY),
                (read_s.as_str(), colors::ACCENT_CYAN),
                (write_s.as_str(), colors::ACCENT_AMBER),
                (ram_s.as_str(), colors::TEXT_SECONDARY),
                ("", colors::TEXT_SECONDARY),
            ],
            false,
            is_selected,
        );
        match consumer_click(response.clicked(), response.double_clicked(), inspect) {
            Some(ConsumerClick::Select) => *selected_pid = Some(g.id),
            Some(ConsumerClick::Inspect) => {
                *selected_pid = Some(g.id);
                cmds.push(AppCommand::InspectInFleets(g.id));
            }
            None => {}
        }
    }
}
