//! Unified process table body with sortable headers, bars, and row actions.
use crate::modules::cpu::model::{ProcessCpuItem, RawProcessCpuRow};
use crate::modules::cpu::table_body_hover::{copy_summary, hover_text};
use crate::modules::cpu::table_cols::{
    col_widths, compute_col_x, draw_separators, truncate_name, visible_cols, ColWidths, COL_CLONES,
    COL_CPU, COL_DELTA, COL_DISK, COL_ECO, COL_NAME, COL_PID, COL_RAM, COL_STATUS,
};
use crate::modules::cpu::table_menu::{render_sort_button, show_row_menu};
use crate::modules::cpu::table_state::{CpuSortCol, CpuTableState};
use crate::modules::cpu::table_tree::{tree_indent, CpuViewMode};
use crate::theme::colors;
use crate::ui::table_kit;
use eframe::egui;

const DELTA_ALERT_BYTES: i64 = 50 * 1024 * 1024;
const EMERALD: egui::Color32 = egui::Color32::from_rgb(0x00, 0xE0, 0x80);

#[derive(Clone, Copy)]
struct Hdr {
    label: &'static str,
    sort: Option<CpuSortCol>,
}

const HDR: [Hdr; 9] = [
    Hdr { label: "PID", sort: Some(CpuSortCol::Pid) },
    Hdr { label: "PROCESS NAME", sort: Some(CpuSortCol::Name) },
    Hdr { label: "STATUS", sort: None },
    Hdr { label: "CLONES", sort: Some(CpuSortCol::CloneCount) },
    Hdr { label: "CPU %", sort: Some(CpuSortCol::CpuPct) },
    Hdr { label: "MEMORY (RAM)", sort: Some(CpuSortCol::RamBytes) },
    Hdr { label: "10s DELTA", sort: Some(CpuSortCol::Delta) },
    Hdr { label: "DISK I/O", sort: Some(CpuSortCol::DiskIo) },
    Hdr { label: "ECO", sort: Some(CpuSortCol::Eco) },
];

fn cell_r(col_x: &ColWidths, col_w: &ColWidths, i: usize, top: f32, bot: f32) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(col_x[i] + 6.0, top),
        egui::pos2(col_x[i] + col_w[i] - 6.0, bot),
    )
}

fn txt(ui: &egui::Ui, r: egui::Rect, s: &str, c: egui::Color32) {
    ui.painter().with_clip_rect(r).text(
        r.left_center(),
        egui::Align2::LEFT_CENTER,
        s,
        egui::FontId::monospace(11.0),
        c,
    );
}

/// Small rounded chip used by the STATUS column; returns the next free x.
fn chip(ui: &egui::Ui, x: f32, row: egui::Rect, text: &str, color: egui::Color32) -> f32 {
    let w = text.chars().count() as f32 * 6.0 + 8.0;
    if x + w > row.right() {
        return x;
    }
    let r = egui::Rect::from_min_max(
        egui::pos2(x, row.center().y - 7.0),
        egui::pos2(x + w, row.center().y + 7.0),
    );
    let painter = ui.painter();
    painter.rect_filled(r, egui::Rounding::same(3.0_f32), color.gamma_multiply(0.16));
    painter.text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::monospace(9.0),
        color,
    );
    x + w + 3.0
}

/// HOG / LEAK / SUSP badges, at most three per row.
fn draw_status_badges(
    ui: &egui::Ui,
    rect: egui::Rect,
    item: &ProcessCpuItem,
    suspended: bool,
    leak_mb_per_min: Option<u32>,
) {
    let mut x = rect.left();
    if item.is_cpu_hog {
        x = chip(ui, x, rect, "HOG", colors::ACCENT_RED);
    }
    if leak_mb_per_min.is_some() {
        x = chip(ui, x, rect, "LEAK", colors::ACCENT_RED);
    }
    if suspended {
        chip(ui, x, rect, "SUSP", colors::ACCENT_AMBER);
    }
}

/// Renders the full-width virtualized process table.
pub fn render_virtualized_table(
    ui: &mut egui::Ui,
    rows: &[ProcessCpuItem],
    raw_rows: &[RawProcessCpuRow],
    state: &mut CpuTableState,
    height: f32,
) {
    let prev_selectable = ui.style().interaction.selectable_labels;
    ui.style_mut().interaction.selectable_labels = false;
    let row_h = if state.comfort_density { 28.0 } else { 22.0 };
    let max_body = (ui.available_height() - 48.0).max(60.0);
    let scroll_h = height.min(max_body);
    let raw_avail = ui.available_width();
    let vis = visible_cols(raw_avail);
    let mut widths = col_widths(ui, raw_avail);
    let fitted_w: f32 = widths.iter().sum();
    let (header_rect, _) = ui.allocate_exact_size(egui::vec2(fitted_w, 24.0), egui::Sense::hover());
    let col_x = compute_col_x(header_rect.left(), &widths);
    for (i, hdr) in HDR.iter().enumerate() {
        if !vis[i] {
            continue;
        }
        let hr = cell_r(&col_x, &widths, i, header_rect.top(), header_rect.bottom());
        let mut hui = ui.child_ui(hr, egui::Layout::left_to_right(egui::Align::Center));
        match hdr.sort {
            Some(sc) => {
                let resp =
                    render_sort_button(&mut hui, hdr.label, state.sort_col == sc, state.sort_asc);
                if resp.clicked() {
                    state.set_sort(sc);
                }
                if sc == CpuSortCol::Delta {
                    resp.on_hover_text(delta_tooltip_text());
                } else if sc == CpuSortCol::Eco {
                    resp.on_hover_text("EcoQoS: power-throttled background work");
                }
            }
            None => {
                hui.add(
                    egui::Label::new(
                        egui::RichText::new(hdr.label)
                            .font(egui::FontId::monospace(10.0))
                            .color(colors::TEXT_SECONDARY),
                    )
                    .selectable(false),
                );
            }
        }
    }
    let tbl_r = egui::Rect::from_min_max(
        header_rect.min,
        egui::pos2(header_rect.right(), header_rect.bottom() + scroll_h),
    );
    let max_ram =
        rows.iter().map(|r| r.ram_bytes).max().unwrap_or(512 * 1024 * 1024).max(512 * 1024 * 1024)
            as f32;
    let mut menu_open = false;
    egui::ScrollArea::vertical().max_height(scroll_h).auto_shrink([false, false]).show_rows(
        ui,
        row_h,
        rows.len(),
        |ui, row_range| {
            for idx in row_range {
                let item = &rows[idx];
                let selected = state.selected_pid == Some(item.pid);
                let (rr, resp) =
                    ui.allocate_exact_size(egui::vec2(fitted_w, row_h), egui::Sense::click());
                table_kit::paint_row_highlight(ui, rr, selected, resp.hovered(), idx % 2 == 1);
                if resp.clicked() || resp.secondary_clicked() {
                    state.selected_pid = Some(item.pid);
                    state.selected_start_time = Some(item.start_time);
                    state.selected_name = Some(item.name.to_string());
                    state.selected_exe_path =
                        (!item.exe_path.is_empty()).then(|| item.exe_path.to_string());
                }
                let top = rr.top();
                let bot = rr.bottom();
                let suspended = crate::platform::suspend::is_process_suspended(
                    item.pid,
                    item.creation_time.unwrap_or(0),
                );
                let c0 = cell_r(&col_x, &widths, COL_PID, top, bot);
                let cc = if selected { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
                txt(ui, c0, &item.pid_text, cc);

                let c1 = cell_r(&col_x, &widths, COL_NAME, top, bot);
                let nm = if state.view_mode == CpuViewMode::Tree && item.tree_depth > 0 {
                    format!("{}{}", tree_indent(item.tree_depth), item.name)
                } else {
                    item.name.to_string()
                };
                let shown = truncate_name(&nm, widths[COL_NAME]);
                let nc = if suspended {
                    colors::ACCENT_AMBER
                } else if selected {
                    colors::ACCENT_CYAN
                } else {
                    colors::TEXT_PRIMARY
                };
                txt(ui, c1, &shown, nc);

                if vis[COL_STATUS] {
                    let c_status = cell_r(&col_x, &widths, COL_STATUS, top, bot);
                    let leak = crate::modules::memory::leak_detector::get_process_leak_mb_per_min(
                        item.pid,
                        item.start_time,
                    );
                    draw_status_badges(ui, c_status, item, suspended, leak);
                }

                if vis[COL_CLONES] {
                    let c2 = cell_r(&col_x, &widths, COL_CLONES, top, bot);
                    let ccc = if item.clone_count > 1 {
                        colors::ACCENT_CYAN
                    } else {
                        colors::TEXT_SECONDARY
                    };
                    txt(ui, c2, &item.clone_text, ccc);
                }

                let c3 = cell_r(&col_x, &widths, COL_CPU, top, bot);
                if item.cpu_pct >= 0.5 {
                    table_kit::draw_cell_usage_bar(ui, c3, item.cpu_pct / 100.0, item.is_cpu_hog);
                }
                let cpu_c = if item.cpu_pct >= 35.0 {
                    colors::ACCENT_AMBER
                } else if item.cpu_pct >= 10.0 {
                    colors::ACCENT_CYAN
                } else if item.cpu_pct >= 0.1 {
                    colors::TEXT_PRIMARY
                } else {
                    egui::Color32::from_rgb(92, 104, 122)
                };
                txt(ui, c3, &item.cpu_text, cpu_c);

                let bw = (widths[COL_RAM] - 14.0).max(20.0);
                let ram_bar = egui::Rect::from_min_max(
                    egui::pos2(col_x[COL_RAM] + 6.0, top),
                    egui::pos2(col_x[COL_RAM] + 6.0 + bw, bot),
                );
                let ratio = (item.ram_bytes as f32 / max_ram).clamp(0.0, 1.0);
                if ratio * 100.0 >= 0.5 {
                    table_kit::draw_cell_usage_bar(ui, ram_bar, ratio, false);
                }
                let c4 = cell_r(&col_x, &widths, COL_RAM, top, bot);
                txt(ui, c4, &item.ram_text, colors::TEXT_PRIMARY);

                if vis[COL_DELTA] {
                    let c5 = cell_r(&col_x, &widths, COL_DELTA, top, bot);
                    let stable = item.ram_delta_10s.abs() < 512 * 1024;
                    let dc = if stable {
                        colors::TEXT_SECONDARY
                    } else if item.ram_delta_10s < 0 {
                        EMERALD
                    } else if item.ram_delta_10s >= DELTA_ALERT_BYTES {
                        colors::ACCENT_RED
                    } else {
                        colors::ACCENT_AMBER
                    };
                    txt(ui, c5, &item.delta_text, dc);
                }

                if vis[COL_DISK] {
                    let c6 = cell_r(&col_x, &widths, COL_DISK, top, bot);
                    let total_io = item.disk_read_mb_s + item.disk_write_mb_s;
                    let ic = if total_io >= 20.0 {
                        colors::ACCENT_AMBER
                    } else if total_io >= 0.1 {
                        colors::ACCENT_CYAN
                    } else {
                        egui::Color32::from_rgb(92, 104, 122)
                    };
                    txt(ui, c6, &item.disk_io_text, ic);
                }

                if vis[COL_ECO] {
                    let c7 = cell_r(&col_x, &widths, COL_ECO, top, bot);
                    let (label, color) = if item.eco_mixed {
                        ("MIX", colors::ACCENT_AMBER)
                    } else {
                        match item.eco_qos {
                            Some(true) => ("ECO", colors::EMERALD),
                            Some(false) | None => ("--", colors::TEXT_MUTED),
                        }
                    };
                    txt(ui, c7, label, color);
                }

                let hov = resp.hovered();
                // A right-click opens the menu later in this frame, so count it as open.
                menu_open |= resp.secondary_clicked() || resp.context_menu_opened();
                let resp = if hov { resp.on_hover_text(hover_text(item, raw_rows)) } else { resp };
                resp.on_hover_cursor(egui::CursorIcon::Default).context_menu(|ui| {
                    show_row_menu(ui, item, raw_rows, state);
                });
            }
        },
    );
    if !menu_open {
        crate::modules::cpu::table_menu_snapshot::clear_menu_snapshot(ui.ctx());
    }
    if ui.ctx().input(|i| i.key_pressed(egui::Key::C) && i.modifiers.ctrl)
        && !ui.ctx().wants_keyboard_input()
    {
        // Same predicate as the toolbar: a Pick Window selection has no start_time.
        let selected = rows.iter().find(|r| {
            state.selected_pid == Some(r.pid)
                && state.selected_start_time.is_none_or(|st| st == r.start_time)
        });
        if let Some(item) = selected {
            ui.ctx().copy_text(copy_summary(item, raw_rows));
        }
    }
    draw_separators(ui, tbl_r, &mut widths, rows);
    ui.style_mut().interaction.selectable_labels = prev_selectable;
}

/// Concise tooltip/label for the 10-second RAM delta column.
pub fn delta_tooltip_text() -> &'static str {
    "10s RAM delta -- projected (est.)"
}

#[cfg(test)]
mod tests {
    use super::delta_tooltip_text;

    #[test]
    fn delta_tooltip_text_is_stable() {
        assert_eq!(delta_tooltip_text(), "10s RAM delta -- projected (est.)");
    }
}
