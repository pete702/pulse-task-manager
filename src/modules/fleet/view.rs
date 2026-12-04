//! Read-only Fleets screen: fleet rows, member rows and the temporary table switch.
//! Rendering only; all selection, filter and sort logic lives in `view_state`.
use eframe::egui;

use crate::modules::cpu::table_state::CpuTableState;
use crate::theme::colors;
use crate::theme::typography::TextRole;
use crate::ui::pill::{self, ButtonKind};

use super::model::{FleetMember, FleetRow};
use super::view_action_ui::render_action_bar;
use super::view_row::{
    coverage_text, gib_text, member_disk_text, member_name_text, outlier_chip, pct_text, rate_text,
    FleetCols,
};
use super::view_state::{
    matches_filter, search_match, sort_fleets, FleetFilter, FleetSelection, FleetSortCol,
    FleetsViewState, SearchMatch,
};
use super::view_truth::TruthClock;

/// `[ Fleets | Table ]` pills. The switch is temporary until the fleet screen
/// reaches parity with the old PID table.
pub fn render_mode_toggle(ui: &mut egui::Ui, state: &mut FleetsViewState) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("[").color(colors::TEXT_MUTED));
        let fleets_kind =
            if state.show_table { ButtonKind::Secondary } else { ButtonKind::Primary };
        if pill::state_button(ui, "Fleets", fleets_kind, true).clicked() {
            state.show_table = false;
        }
        ui.label(egui::RichText::new("|").color(colors::TEXT_MUTED));
        let table_kind = if state.show_table { ButtonKind::Primary } else { ButtonKind::Secondary };
        if pill::state_button(ui, "Table", table_kind, true).clicked() {
            state.show_table = true;
        }
        ui.label(egui::RichText::new("]").color(colors::TEXT_MUTED));
    });
}

/// Header, filters, action bar and the vertically scrolling fleet list.
pub fn render_fleets(
    ui: &mut egui::Ui,
    fleets: &[FleetRow],
    state: &mut FleetsViewState,
    cpu_state: &mut CpuTableState,
    clock: TruthClock,
) {
    render_controls(ui, fleets, state);
    ui.add_space(4.0);
    render_action_bar(ui, fleets, state, cpu_state);
    ui.add_space(4.0);
    let mut sorted = fleets.to_vec();
    sort_fleets(&mut sorted, state.sort, state.sort_asc);
    let visible: Vec<&FleetRow> =
        sorted.iter().filter(|f| matches_filter(f, state.filter, &state.search)).collect();
    let mut expanded = state.expanded.clone();
    if !state.search.trim().is_empty() {
        for f in &sorted {
            if search_match(f, &state.search) == SearchMatch::Member {
                expanded.insert(f.key.clone());
            }
        }
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let cols = FleetCols::new(ui.available_width());
        render_column_header(ui, &cols, state);
        if visible.is_empty() {
            ui.add_space(12.0);
            ui.label(egui::RichText::new("No fleets").color(colors::TEXT_MUTED));
            return;
        }
        let fleet_h = if state.compact { 24.0 } else { 30.0 };
        let member_h = if state.compact { 20.0 } else { 24.0 };
        for f in visible {
            let is_expanded = expanded.contains(&f.key);
            draw_fleet_row(ui, f, state, &cols, fleet_h, is_expanded);
            if is_expanded {
                for m in f.members.iter() {
                    draw_member_row(ui, f, m, state, &cols, member_h);
                }
            }
        }
    });
    super::view_truth_ui::render_truth_popover(ui.ctx(), fleets, state, clock);
}

fn render_controls(ui: &mut egui::Ui, fleets: &[FleetRow], state: &mut FleetsViewState) {
    let apps = fleets.len();
    let processes: usize = fleets.iter().map(|f| f.count).sum();
    ui.horizontal(|ui| {
        let title = format!("FLEETS  {apps} apps - {processes} processes");
        ui.label(
            egui::RichText::new(title)
                .font(TextRole::HeadlineSm.font())
                .color(colors::TEXT_PRIMARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let _ = pill::pill_toggle(ui, "Compact", &mut state.compact);
            ui.add_space(8.0);
            let pills = [
                ("Outliers", FleetFilter::Outliers),
                ("Active", FleetFilter::Active),
                ("All", FleetFilter::All),
            ];
            for (label, filter) in pills {
                let kind = if state.filter == filter {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                };
                if pill::state_button(ui, label, kind, true).clicked() {
                    state.filter = filter;
                }
            }
            ui.add_space(8.0);
            ui.add(
                egui::TextEdit::singleline(&mut state.search)
                    .hint_text("Search")
                    .desired_width(180.0),
            );
        });
    });
}

fn set_sort(state: &mut FleetsViewState, col: FleetSortCol) {
    if state.sort == col {
        state.sort_asc = !state.sort_asc;
    } else {
        state.sort = col;
        state.sort_asc = col == FleetSortCol::App;
    }
}

fn render_column_header(ui: &mut egui::Ui, cols: &FleetCols, state: &mut FleetsViewState) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(cols.width, 22.0), egui::Sense::hover());
    let font = egui::FontId::monospace(10.0);
    let items = [
        ("APP", Some(FleetSortCol::App), cols.name_x, cols.name_w, true),
        ("CPU", Some(FleetSortCol::Cpu), cols.cpu_x, cols.cpu_w, true),
        ("RAM", Some(FleetSortCol::Ram), cols.ram_x, cols.ram_w, true),
        ("DISK", Some(FleetSortCol::Disk), cols.disk_x, cols.disk_w, cols.show_disk),
        ("GPU", None, cols.gpu_x, cols.gpu_w, cols.show_gpu),
        ("STATUS", None, cols.status_x, cols.status_w, cols.show_status),
        ("", None, cols.out_x, cols.out_w, true),
    ];
    for (label, sort, x, w, shown) in items {
        if !shown || (label == "APP" && cols.name_w < 24.0) {
            continue;
        }
        let cell = egui::Rect::from_min_max(
            egui::pos2(rect.left() + x, rect.top()),
            egui::pos2(rect.left() + x + w, rect.bottom()),
        );
        let selected = sort.is_some_and(|col| state.sort == col);
        if let Some(col) = sort {
            let id = ui.id().with(("fleet_sort", label));
            if ui.interact(cell, id, egui::Sense::click()).clicked() {
                set_sort(state, col);
            }
        }
        let color = if selected { colors::ACCENT_CYAN } else { colors::TEXT_MUTED };
        let arrow = if selected {
            if state.sort_asc {
                " ^"
            } else {
                " v"
            }
        } else {
            ""
        };
        let text = format!("{label}{arrow}");
        let (align, tx) = if label == "APP" {
            (egui::Align2::LEFT_CENTER, rect.left() + x)
        } else {
            (egui::Align2::RIGHT_CENTER, rect.left() + x + w - 4.0)
        };
        ui.painter().text(egui::pos2(tx, rect.center().y), align, text, font.clone(), color);
    }
}

fn draw_fleet_row(
    ui: &mut egui::Ui,
    f: &FleetRow,
    state: &mut FleetsViewState,
    cols: &FleetCols,
    row_h: f32,
    expanded: bool,
) {
    let size = egui::vec2(cols.width, row_h);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let selected = matches!(&state.selected, Some(FleetSelection::Fleet(k)) if k == &f.key);
    let fill = if selected {
        colors::ACTIVE
    } else if response.hovered() {
        colors::HOVER
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, egui::Rounding::same(0.0_f32), fill);
    let y = rect.center().y;
    let chev = egui::Rect::from_min_max(
        egui::pos2(rect.left() + cols.chev_x, rect.top()),
        egui::pos2(rect.left() + cols.chev_x + cols.chev_w, rect.bottom()),
    );
    ui.painter().text(
        chev.center(),
        egui::Align2::CENTER_CENTER,
        if expanded { "v" } else { ">" },
        egui::FontId::monospace(10.0),
        colors::TEXT_SECONDARY,
    );
    let name_font = egui::FontId::proportional(if state.compact { 11.0 } else { 12.0 });
    if cols.name_w > 8.0 {
        let label = format!("{} [{}]", f.display_name, f.count);
        let label = truncate(ui, &label, name_font.clone(), cols.name_w - 6.0);
        ui.painter().text(
            egui::pos2(rect.left() + cols.name_x, y),
            egui::Align2::LEFT_CENTER,
            label,
            name_font,
            colors::TEXT_PRIMARY,
        );
    }
    paint_fleet_numbers(ui, rect, f, cols);
    if super::view_truth_ui::fleet_metric_click(ui, rect, f, state, cols) {
        return;
    }
    paint_fleet_status(ui, rect, f, cols);
    if let Some(chip) = outlier_chip(f) {
        ui.painter().text(
            egui::pos2(rect.left() + cols.out_x + cols.out_w - 4.0, y),
            egui::Align2::RIGHT_CENTER,
            chip,
            egui::FontId::monospace(10.0),
            colors::ACCENT_AMBER,
        );
    }
    if !response.clicked() {
        return;
    }
    let on_chevron = response.interact_pointer_pos().is_some_and(|p| chev.contains(p));
    if on_chevron {
        if expanded {
            state.expanded.remove(&f.key);
        } else {
            state.expanded.insert(f.key.clone());
        }
    } else {
        state.selected = Some(FleetSelection::Fleet(f.key.clone()));
    }
}

fn draw_member_row(
    ui: &mut egui::Ui,
    f: &FleetRow,
    m: &FleetMember,
    state: &mut FleetsViewState,
    cols: &FleetCols,
    row_h: f32,
) {
    let size = egui::vec2(cols.width, row_h);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let selected = matches!(&state.selected, Some(FleetSelection::Member(id)) if id == &m.id);
    let fill = if selected {
        colors::ACTIVE
    } else if response.hovered() {
        colors::HOVER
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, egui::Rounding::same(0.0_f32), fill);
    let y = rect.center().y;
    let is_outlier = f.outliers.iter().any(|o| o.member == m.id);
    if is_outlier {
        let border = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top()),
            egui::pos2(rect.left() + 2.0, rect.bottom()),
        );
        ui.painter().rect_filled(border, egui::Rounding::same(0.0_f32), colors::ACCENT_AMBER);
        ui.painter().text(
            egui::pos2(rect.left() + 5.0, y),
            egui::Align2::LEFT_CENTER,
            "!",
            egui::FontId::monospace(10.0),
            colors::ACCENT_AMBER,
        );
    }
    ui.painter().text(
        egui::pos2(rect.left() + cols.name_x, y),
        egui::Align2::LEFT_CENTER,
        m.pid.to_string(),
        egui::FontId::monospace(10.0),
        colors::TEXT_MUTED,
    );
    if let Some(name) = member_name_text(f, m) {
        let x = rect.left() + cols.name_x + 48.0;
        let max_w = rect.left() + cols.name_x + cols.name_w - 4.0 - x;
        if max_w > 8.0 {
            let name = truncate(ui, &name, egui::FontId::proportional(10.0), max_w);
            ui.painter().text(
                egui::pos2(x, y),
                egui::Align2::LEFT_CENTER,
                name,
                egui::FontId::proportional(10.0),
                colors::TEXT_SECONDARY,
            );
        }
    }
    paint_member_numbers(ui, rect, m, cols);
    if super::view_truth_ui::member_metric_click(ui, rect, m, state, cols) {
        return;
    }
    paint_member_status(ui, rect, m, cols);
    if response.clicked() {
        state.selected = Some(FleetSelection::Member(m.id));
    }
}

fn paint_fleet_numbers(ui: &egui::Ui, rect: egui::Rect, f: &FleetRow, cols: &FleetCols) {
    let font = egui::FontId::monospace(11.0);
    let y = rect.center().y;
    let cpu = coverage_text(f.coverage.cpu_measured, f.coverage.total, || pct_text(f.cpu_pct));
    paint_right(ui, rect.left() + cols.cpu_x, cols.cpu_w, y, &cpu, font.clone());
    let ram = coverage_text(f.coverage.ram_measured, f.coverage.total, || gib_text(f.ram_bytes));
    paint_right(ui, rect.left() + cols.ram_x, cols.ram_w, y, &ram, font.clone());
    if cols.show_disk {
        let disk = coverage_text(f.coverage.disk_measured, f.coverage.total, || {
            rate_text(f.disk_read_mb_s, f.disk_write_mb_s)
        });
        paint_right(ui, rect.left() + cols.disk_x, cols.disk_w, y, &disk, font.clone());
    }
    if cols.show_gpu {
        let gpu = match f.gpu_pct {
            Some(v) => coverage_text(f.coverage.gpu_measured, f.coverage.total, || pct_text(v)),
            None => "--".to_owned(),
        };
        paint_right(ui, rect.left() + cols.gpu_x, cols.gpu_w, y, &gpu, font);
    }
}

fn paint_member_numbers(ui: &egui::Ui, rect: egui::Rect, m: &FleetMember, cols: &FleetCols) {
    let font = egui::FontId::monospace(10.0);
    let y = rect.center().y;
    paint_right(ui, rect.left() + cols.cpu_x, cols.cpu_w, y, &pct_text(m.cpu_pct), font.clone());
    paint_right(ui, rect.left() + cols.ram_x, cols.ram_w, y, &gib_text(m.ram_bytes), font.clone());
    if cols.show_disk {
        let disk = member_disk_text(m);
        paint_right(ui, rect.left() + cols.disk_x, cols.disk_w, y, &disk, font.clone());
    }
    if cols.show_gpu {
        let gpu = m.gpu_pct.map_or_else(|| "--".to_owned(), pct_text);
        paint_right(ui, rect.left() + cols.gpu_x, cols.gpu_w, y, &gpu, font);
    }
}

fn paint_fleet_status(ui: &egui::Ui, rect: egui::Rect, f: &FleetRow, cols: &FleetCols) {
    if !cols.show_status {
        return;
    }
    let mut x = rect.left() + cols.status_x;
    let max_x = x + cols.status_w;
    if f.hog_count > 0 {
        x = chip(ui, x, rect, &format!("HOG {}", f.hog_count), colors::ACCENT_RED, max_x);
    }
    if f.leak_count > 0 {
        x = chip(ui, x, rect, &format!("LEAK {}", f.leak_count), colors::ACCENT_RED, max_x);
    }
    if f.suspended_count > 0 {
        x = chip(ui, x, rect, &format!("SUSP {}", f.suspended_count), colors::ACCENT_AMBER, max_x);
    }
    if f.eco {
        let eco_count = f.members.iter().filter(|m| m.eco == Some(true)).count();
        chip(ui, x, rect, &format!("ECO {eco_count}"), colors::EMERALD, max_x);
    }
}

fn paint_member_status(ui: &egui::Ui, rect: egui::Rect, m: &FleetMember, cols: &FleetCols) {
    if !cols.show_status {
        return;
    }
    let mut x = rect.left() + cols.status_x;
    let max_x = x + cols.status_w;
    if m.eco == Some(true) {
        x = chip(ui, x, rect, "ECO", colors::EMERALD, max_x);
    }
    if m.suspended {
        chip(ui, x, rect, "SUSP", colors::ACCENT_AMBER, max_x);
    }
}

fn paint_right(ui: &egui::Ui, x: f32, w: f32, y: f32, text: &str, font: egui::FontId) {
    ui.painter().text(
        egui::pos2(x + w - 4.0, y),
        egui::Align2::RIGHT_CENTER,
        text,
        font,
        colors::TEXT_PRIMARY,
    );
}

fn chip(
    ui: &egui::Ui,
    x: f32,
    row: egui::Rect,
    text: &str,
    color: egui::Color32,
    max_x: f32,
) -> f32 {
    let w = text.chars().count() as f32 * 5.5 + 8.0;
    if x + w > max_x {
        return x;
    }
    let r =
        egui::Rect::from_center_size(egui::pos2(x + w * 0.5, row.center().y), egui::vec2(w, 14.0));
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

fn truncate(ui: &egui::Ui, text: &str, font: egui::FontId, max_w: f32) -> String {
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
