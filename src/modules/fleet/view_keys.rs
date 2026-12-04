//! Keyboard handling for the Fleets screen.
//! Pure mapping stays separate from egui state so both are easy to test.
use eframe::egui;

use crate::core::action::model::ActionVerb;
use crate::modules::cpu::table_state::CpuTableState;

use super::model::FleetRow;
use super::view_action_ui::{request_end, run_verb};
use super::view_actions::{action_members, freeze_verb, quiet_verb};
use super::view_state::{
    ordered_keys, selection_fleet_key, step_selection, FleetSelection, FleetsViewState,
};

/// One semantic Fleet action triggered by a single key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FleetKeyAction {
    Step(isize),
    Expand,
    Collapse,
    Toggle,
    Trim,
    Freeze,
    Quiet,
    End,
    FocusSearch,
    Escape,
}

/// Pure key mapping. Arrows, Enter, Delete and Escape work with any modifiers;
/// letter shortcuts only fire as plain keys so Ctrl+F and friends stay global.
pub(crate) fn map_key(key: egui::Key, ctrl: bool, alt: bool) -> Option<FleetKeyAction> {
    match key {
        egui::Key::ArrowUp => Some(FleetKeyAction::Step(-1)),
        egui::Key::ArrowDown => Some(FleetKeyAction::Step(1)),
        egui::Key::ArrowRight => Some(FleetKeyAction::Expand),
        egui::Key::ArrowLeft => Some(FleetKeyAction::Collapse),
        egui::Key::Enter => Some(FleetKeyAction::Toggle),
        egui::Key::Delete => Some(FleetKeyAction::End),
        egui::Key::Escape => Some(FleetKeyAction::Escape),
        egui::Key::T if !ctrl && !alt => Some(FleetKeyAction::Trim),
        egui::Key::F if !ctrl && !alt => Some(FleetKeyAction::Freeze),
        egui::Key::Q if !ctrl && !alt => Some(FleetKeyAction::Quiet),
        egui::Key::Slash if !ctrl && !alt => Some(FleetKeyAction::FocusSearch),
        egui::Key::Questionmark if !ctrl && !alt => Some(FleetKeyAction::FocusSearch),
        _ => None,
    }
}

/// Stable id for the Fleets search field, shared by focus requests and Escape.
pub(crate) fn search_id() -> egui::Id {
    egui::Id::new("fleet_search")
}

fn read_action(ctx: &egui::Context) -> Option<FleetKeyAction> {
    ctx.input(|i| {
        let ctrl = i.modifiers.ctrl || i.modifiers.command;
        let alt = i.modifiers.alt;
        egui::Key::ALL.iter().find_map(|key| {
            if i.key_pressed(*key) {
                map_key(*key, ctrl, alt)
            } else {
                None
            }
        })
    })
}

/// Applies one keyboard action for the active Processes tab.
pub(crate) fn handle_keys(
    ctx: &egui::Context,
    fleets: &[FleetRow],
    state: &mut FleetsViewState,
    cpu_state: &mut CpuTableState,
) {
    let Some(action) = read_action(ctx) else { return };
    if crate::ui::command_palette::is_open() {
        return;
    }
    if ctx.wants_keyboard_input() && action != FleetKeyAction::Escape {
        return;
    }
    match action {
        FleetKeyAction::Escape => {
            if state.search.is_empty() {
                state.selected = None;
            } else {
                state.search.clear();
            }
            let id = search_id();
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        FleetKeyAction::FocusSearch => state.focus_search_next_frame = true,
        FleetKeyAction::Step(delta) => step_fleet(fleets, state, delta),
        FleetKeyAction::Expand => set_expanded(fleets, state, Expansion::Expand),
        FleetKeyAction::Collapse => set_expanded(fleets, state, Expansion::Collapse),
        FleetKeyAction::Toggle => set_expanded(fleets, state, Expansion::Toggle),
        FleetKeyAction::Trim => run_verb(fleets, state, cpu_state, ActionVerb::Trim),
        FleetKeyAction::Freeze => {
            let suspended: Vec<bool> = action_members(fleets, &state.selected, state.scope)
                .iter()
                .map(|m| m.suspended)
                .collect();
            let verb = freeze_verb(&suspended);
            run_verb(fleets, state, cpu_state, verb);
        }
        FleetKeyAction::Quiet => {
            let eco: Vec<Option<bool>> = action_members(fleets, &state.selected, state.scope)
                .iter()
                .map(|m| m.eco)
                .collect();
            let verb = quiet_verb(&eco);
            run_verb(fleets, state, cpu_state, verb);
        }
        FleetKeyAction::End => {
            if !cpu_state.actions_busy() {
                request_end(fleets, state);
            }
        }
    }
}

fn step_fleet(fleets: &[FleetRow], state: &mut FleetsViewState, delta: isize) {
    let keys = ordered_keys(fleets, state.filter, &state.search, state.sort, state.sort_asc);
    let current = selection_fleet_key(fleets, &state.selected).map(FleetSelection::Fleet);
    if let Some(key) = step_selection(&keys, &current, delta) {
        state.selected = Some(FleetSelection::Fleet(key));
    }
}

enum Expansion {
    Expand,
    Collapse,
    Toggle,
}

fn set_expanded(fleets: &[FleetRow], state: &mut FleetsViewState, expansion: Expansion) {
    let Some(key) = selection_fleet_key(fleets, &state.selected) else { return };
    match expansion {
        Expansion::Expand => {
            state.expanded.insert(key);
        }
        Expansion::Collapse => {
            state.expanded.remove(&key);
        }
        Expansion::Toggle => {
            if state.expanded.contains(&key) {
                state.expanded.remove(&key);
            } else {
                state.expanded.insert(key);
            }
        }
    }
}
