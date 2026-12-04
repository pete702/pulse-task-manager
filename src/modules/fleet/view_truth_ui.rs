//! Clickable metric truth popovers. The only egui part of the truth feature;
//! all numbers and wording come from the pure `view_truth` module.
use eframe::egui;

use crate::theme::colors;

use super::model::{FleetMember, FleetRow};
use super::view_row::FleetCols;
use super::view_state::FleetsViewState;
use super::view_truth::{
    fleet_truth, member_truth, truth_lines, TruthClock, TruthInfo, TruthMetric, TruthOwner,
};

fn cells(cols: &FleetCols) -> [(TruthMetric, f32, f32, bool); 4] {
    [
        (TruthMetric::Cpu, cols.cpu_x, cols.cpu_w, true),
        (TruthMetric::Ram, cols.ram_x, cols.ram_w, true),
        (TruthMetric::Disk, cols.disk_x, cols.disk_w, cols.show_disk),
        (TruthMetric::Gpu, cols.gpu_x, cols.gpu_w, cols.show_gpu),
    ]
}

fn cell_rect(row: egui::Rect, x: f32, w: f32) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(row.left() + x, row.top()),
        egui::pos2(row.left() + x + w, row.bottom()),
    )
}

/// Returns true when a metric cell consumed the click, so the caller can skip
/// row selection for that frame.
pub(crate) fn fleet_metric_click(
    ui: &egui::Ui,
    row: egui::Rect,
    f: &FleetRow,
    state: &mut FleetsViewState,
    cols: &FleetCols,
) -> bool {
    for (metric, x, w, shown) in cells(cols) {
        if !shown {
            continue;
        }
        let id = ui.id().with(("fleet_truth", &f.key, metric as u8));
        if ui.interact(cell_rect(row, x, w), id, egui::Sense::click()).clicked() {
            state.truth = Some((TruthOwner::Fleet(f.key.clone()), metric));
            return true;
        }
    }
    false
}

pub(crate) fn member_metric_click(
    ui: &egui::Ui,
    row: egui::Rect,
    m: &FleetMember,
    state: &mut FleetsViewState,
    cols: &FleetCols,
) -> bool {
    for (metric, x, w, shown) in cells(cols) {
        if !shown {
            continue;
        }
        let id = ui.id().with(("member_truth", &m.id, metric as u8));
        if ui.interact(cell_rect(row, x, w), id, egui::Sense::click()).clicked() {
            state.truth = Some((TruthOwner::Member(m.id), metric));
            return true;
        }
    }
    false
}

fn resolve(
    fleets: &[FleetRow],
    owner: &TruthOwner,
    metric: TruthMetric,
    clock: TruthClock,
) -> Option<TruthInfo> {
    match owner {
        TruthOwner::Fleet(key) => {
            fleets.iter().find(|f| &f.key == key).map(|f| fleet_truth(f, metric, clock))
        }
        TruthOwner::Member(id) => fleets.iter().find_map(|f| {
            f.members.iter().find(|m| &m.id == id).map(|m| member_truth(f, m, metric, clock))
        }),
    }
}

/// Draws the popover for `state.truth`. A target that disappeared closes
/// silently; the window never blocks the rest of the UI.
pub fn render_truth_popover(
    ctx: &egui::Context,
    fleets: &[FleetRow],
    state: &mut FleetsViewState,
    clock: TruthClock,
) {
    let Some((owner, metric)) = state.truth.clone() else {
        return;
    };
    let Some(info) = resolve(fleets, &owner, metric, clock) else {
        state.truth = None;
        return;
    };
    let pos = ctx
        .pointer_latest_pos()
        .unwrap_or_else(|| ctx.screen_rect().left_top() + egui::vec2(24.0, 80.0));
    let lines = truth_lines(&info);
    let mut close = false;
    egui::Window::new("fleet_truth_popover")
        .id(egui::Id::new("fleet_truth_popover"))
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .movable(false)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            ui.set_max_width(380.0);
            let Some((title, rest)) = lines.split_first() else {
                return;
            };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(title).strong().color(colors::TEXT_PRIMARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("[x]").clicked() {
                        close = true;
                    }
                });
            });
            for line in rest {
                let color =
                    if line == "STALE" { colors::ACCENT_AMBER } else { colors::TEXT_SECONDARY };
                ui.label(egui::RichText::new(line).color(color));
            }
        });
    if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.truth = None;
    }
}
