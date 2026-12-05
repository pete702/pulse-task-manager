//! Fleet action bar: scope pills, verbs, result strip and the End modal.
//! All actions go through the existing owned ActionService via CpuTableState.
use eframe::egui;

use crate::core::action::model::{ActionScope, ActionTarget, ActionVerb};
use crate::modules::cpu::table_state::CpuTableState;
use crate::theme::colors;
use crate::ui::pill::{self, ButtonKind};

use super::model::FleetRow;
use super::view_actions::{
    action_members, action_targets, disabled_reason, end_modal_action, freeze_verb,
    members_all_protected, outcome_line, quiet_verb, report_line, request_for, request_scope,
    EndModalAction, FleetScope,
};
use super::view_state::{end_snapshot, FleetsViewState};

/// Enough rows to keep the detail list bounded without hiding scroll content.
const DETAILS_MAX_HEIGHT: f32 = 144.0;

pub fn render_action_bar(
    ui: &mut egui::Ui,
    fleets: &[FleetRow],
    state: &mut FleetsViewState,
    cpu_state: &mut CpuTableState,
) {
    render_scope_row(ui, fleets, state);
    ui.add_space(2.0);
    render_buttons(ui, fleets, state, cpu_state);
    render_result_strip(ui, state, cpu_state);
    let ctx = ui.ctx().clone();
    render_end_modal(&ctx, state, cpu_state);
}

fn render_scope_row(ui: &mut egui::Ui, fleets: &[FleetRow], state: &mut FleetsViewState) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("[").color(colors::TEXT_MUTED));
        for (label, scope) in [
            ("Fleet", FleetScope::Fleet),
            ("Outlier", FleetScope::Outlier),
            ("Member", FleetScope::Member),
        ] {
            let scope_targets = action_targets(fleets, &state.selected, scope);
            let scope_members = action_members(fleets, &state.selected, scope);
            let enabled = scope == FleetScope::Fleet || !scope_targets.is_empty();
            let kind =
                if state.scope == scope { ButtonKind::Primary } else { ButtonKind::Secondary };
            let mut response = pill::state_button(ui, label, kind, enabled);
            if !enabled {
                let reason = disabled_reason(
                    scope,
                    &scope_targets,
                    false,
                    members_all_protected(&scope_members),
                );
                if let Some(reason) = reason {
                    response = response.on_hover_text(reason);
                }
            }
            if enabled && response.clicked() {
                state.scope = scope;
            }
            if scope != FleetScope::Member {
                ui.label(egui::RichText::new("|").color(colors::TEXT_MUTED));
            }
        }
        ui.label(egui::RichText::new("]").color(colors::TEXT_MUTED));
    });
}

fn render_buttons(
    ui: &mut egui::Ui,
    fleets: &[FleetRow],
    state: &mut FleetsViewState,
    cpu_state: &mut CpuTableState,
) {
    let targets = action_targets(fleets, &state.selected, state.scope);
    let members = action_members(fleets, &state.selected, state.scope);
    let suspended: Vec<bool> = members.iter().map(|m| m.suspended).collect();
    let eco: Vec<Option<bool>> = members.iter().map(|m| m.eco).collect();
    let freeze = freeze_verb(&suspended);
    let quiet = quiet_verb(&eco);
    let busy = cpu_state.actions_busy();
    let reason = disabled_reason(state.scope, &targets, busy, members_all_protected(&members));
    let can_act = reason.is_none();
    ui.horizontal_wrapped(|ui| {
        let mut trim = pill::state_button(ui, "Trim", ButtonKind::Secondary, can_act);
        if let Some(text) = reason {
            trim = trim.on_hover_text(text);
        }
        if trim.clicked() {
            run_verb(fleets, state, cpu_state, ActionVerb::Trim);
        }
        let mut freeze_button =
            pill::state_button(ui, freeze.label(), ButtonKind::Secondary, can_act);
        if let Some(text) = reason {
            freeze_button = freeze_button.on_hover_text(text);
        }
        if freeze_button.clicked() {
            run_verb(fleets, state, cpu_state, freeze);
        }
        let mut quiet_button =
            pill::state_button(ui, quiet.label(), ButtonKind::Secondary, can_act);
        if let Some(text) = reason {
            quiet_button = quiet_button.on_hover_text(text);
        }
        if quiet_button.clicked() {
            run_verb(fleets, state, cpu_state, quiet);
        }
        let mut end = pill::state_button(ui, "End", ButtonKind::Danger, can_act);
        if let Some(text) = reason {
            end = end.on_hover_text(text);
        }
        if end.clicked() {
            request_end(fleets, state);
        }
    });
}

/// Single submit path shared by the action bar buttons and the keyboard.
/// Recomputes targets from the current scope and silently does nothing when
/// the scope has no targets or the action service is busy.
pub(crate) fn run_verb(
    fleets: &[FleetRow],
    state: &FleetsViewState,
    cpu_state: &mut CpuTableState,
    verb: ActionVerb,
) {
    let targets = action_targets(fleets, &state.selected, state.scope);
    let members = action_members(fleets, &state.selected, state.scope);
    let all_protected = members_all_protected(&members);
    if disabled_reason(state.scope, &targets, cpu_state.actions_busy(), all_protected).is_some() {
        return;
    }
    let prev_eco = if matches!(verb, ActionVerb::Quiet | ActionVerb::Unquiet) {
        members.iter().map(|m| m.eco).collect()
    } else {
        Vec::new()
    };
    let Some(scope) = request_scope(fleets, &state.selected, state.scope) else { return };
    submit(verb, scope, targets, prev_eco, cpu_state);
}

/// Opens the End confirmation for the current scope when it has targets.
pub(crate) fn request_end(fleets: &[FleetRow], state: &mut FleetsViewState) {
    let targets = action_targets(fleets, &state.selected, state.scope);
    let members = action_members(fleets, &state.selected, state.scope);
    let Some(scope) = request_scope(fleets, &state.selected, state.scope) else { return };
    if !targets.is_empty() && !members_all_protected(&members) {
        state.pending_end = Some(end_snapshot(state.scope, scope, targets));
    }
}

fn submit(
    verb: ActionVerb,
    scope: ActionScope,
    targets: Vec<ActionTarget>,
    prev_eco: Vec<Option<bool>>,
    cpu_state: &mut CpuTableState,
) {
    cpu_state.submit_action_request(request_for(verb, scope, targets, prev_eco));
}

fn render_result_strip(
    ui: &mut egui::Ui,
    state: &mut FleetsViewState,
    cpu_state: &mut CpuTableState,
) {
    let busy = cpu_state.actions_busy();
    let report = cpu_state.last_action_report.clone();
    let last_text = if busy {
        Some("Working...".to_owned())
    } else if let Some(report) = &report {
        Some(report_line(report))
    } else {
        cpu_state.last_action_msg.as_ref().map(|(message, _)| format!("Last: {message}"))
    };
    ui.horizontal(|ui| {
        if let Some(text) = &last_text {
            let color = if busy { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
            ui.label(egui::RichText::new(text).monospace().size(10.0).color(color));
        }
        if report.is_some() {
            let mut details = pill::state_button(ui, "Details", ButtonKind::Ghost, true);
            if state.details_open {
                details = details.on_hover_text("Hide per-process outcomes");
            }
            if details.clicked() {
                state.details_open = !state.details_open;
            }
        }
        if cpu_state.action_undo_available() {
            let mut undo = pill::state_button(ui, "Undo", ButtonKind::Secondary, !busy);
            if busy {
                undo = undo.on_hover_text("Working...");
            }
            if undo.clicked() {
                let _ = cpu_state.undo_last_action();
            }
        }
    });
    if !state.details_open {
        return;
    }
    let Some(report) = report else {
        return;
    };
    egui::ScrollArea::vertical().max_height(DETAILS_MAX_HEIGHT).auto_shrink([false, true]).show(
        ui,
        |ui| {
            for outcome in &report.outcomes {
                let text = outcome_line(outcome);
                ui.label(
                    egui::RichText::new(text).monospace().size(10.0).color(colors::TEXT_SECONDARY),
                );
            }
        },
    );
}

fn render_end_modal(
    ctx: &egui::Context,
    state: &mut FleetsViewState,
    cpu_state: &mut CpuTableState,
) {
    let Some(snapshot) = state.pending_end.clone() else {
        return;
    };
    // Consume Escape here so the Fleets keyboard handler does not also clear
    // the selection during the frame that closes the confirmation.
    let escape = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let mut confirm = false;
    let mut cancel = false;
    egui::Window::new("End these processes?")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label(format!("Scope: {}", snapshot.scope_label()));
            ui.label(format!("{} process(es)", snapshot.targets.len()));
            ui.add_space(4.0);
            for target in snapshot.targets.iter().take(5) {
                ui.label(format!("{} (pid {})", target.name, target.pid));
            }
            if snapshot.targets.len() > 5 {
                ui.label(format!("and {} more", snapshot.targets.len() - 5));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("End").clicked() {
                    confirm = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    match end_modal_action(confirm, cancel, escape) {
        EndModalAction::Submit => {
            submit(ActionVerb::End, snapshot.action_scope, snapshot.targets, Vec::new(), cpu_state);
            state.pending_end = None;
        }
        EndModalAction::Close => state.pending_end = None,
        EndModalAction::Stay => {}
    }
}
