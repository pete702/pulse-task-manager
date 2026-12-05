//! Fleet status chips: priority layout, bounded overflow and member badges.
//! Rendering only; widths and labels come from the pure `view_row` helpers.
use eframe::egui;

use crate::theme::colors;

use super::model::{FleetMember, FleetRow};
use super::view_row::{chip_width, hidden_status_labels, status_chips, ChipKind, FleetCols};

pub(crate) fn paint_fleet_status(ui: &egui::Ui, rect: egui::Rect, f: &FleetRow, cols: &FleetCols) {
    if !cols.show_status {
        return;
    }
    let mut x = rect.left() + cols.status_x;
    let max_x = x + cols.status_w;
    let (chips, overflow) = status_chips(f, cols.status_w);
    for (label, kind) in &chips {
        let (next, _) = chip(ui, x, rect, label, chip_color(*kind), max_x);
        x = next;
    }
    if overflow == 0 {
        return;
    }
    let (_, response) = chip(ui, x, rect, &format!("+{overflow}"), colors::TEXT_MUTED, max_x);
    let hidden = hidden_status_labels(f, chips.len());
    if let Some(response) = response {
        response.on_hover_text(hidden.join(", "));
    }
}

fn chip_color(kind: ChipKind) -> egui::Color32 {
    match kind {
        ChipKind::Protected => colors::TEXT_SECONDARY,
        ChipKind::Hog | ChipKind::Leak => colors::ACCENT_RED,
        ChipKind::Suspended => colors::ACCENT_AMBER,
        ChipKind::Eco => colors::EMERALD,
    }
}

pub(crate) fn paint_member_status(
    ui: &egui::Ui,
    rect: egui::Rect,
    m: &FleetMember,
    cols: &FleetCols,
) {
    if !cols.show_status {
        return;
    }
    let mut x = rect.left() + cols.status_x;
    let max_x = x + cols.status_w;
    if m.eco == Some(true) {
        let (next, _) = chip(ui, x, rect, "ECO", colors::EMERALD, max_x);
        x = next;
    }
    if m.suspended {
        chip(ui, x, rect, "SUSP", colors::ACCENT_AMBER, max_x);
    }
}

fn chip(
    ui: &egui::Ui,
    x: f32,
    row: egui::Rect,
    text: &str,
    color: egui::Color32,
    max_x: f32,
) -> (f32, Option<egui::Response>) {
    let w = chip_width(text);
    if x + w > max_x {
        return (x, None);
    }
    let r =
        egui::Rect::from_center_size(egui::pos2(x + w * 0.5, row.center().y), egui::vec2(w, 14.0));
    ui.painter().rect_filled(r, egui::Rounding::same(3.0_f32), color.gamma_multiply(0.12));
    ui.painter().rect_stroke(
        r,
        egui::Rounding::same(3.0_f32),
        egui::Stroke::new(1.0_f32, color.gamma_multiply(0.45)),
    );
    ui.painter().text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::monospace(9.0),
        color,
    );
    let id = ui.id().with((r.left().to_bits(), r.top().to_bits(), text));
    let response = ui.interact(r, id, egui::Sense::hover());
    (x + w + 3.0, Some(response))
}
