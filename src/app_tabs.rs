//! Tab definitions for PULSE application.

use crate::modules::cpu::table_state::CpuTableState;
use crate::modules::fleet::view_state::FleetsViewState;
use eframe::egui;

/// Active tab in the left sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    /// Master unified process table tab.
    Processes,
    /// Memory tab.
    Memory,
    /// CPU tab.
    Cpu,
    /// Storage tab.
    Storage,
    /// Network tab.
    Network,
    /// System tab.
    System,
}

impl ActiveTab {
    /// Returns the hardware tabs. The master Processes tab is prepended by the sidebar.
    pub const fn all() -> &'static [ActiveTab] {
        &[
            ActiveTab::Memory,
            ActiveTab::Cpu,
            ActiveTab::Storage,
            ActiveTab::Network,
            ActiveTab::System,
        ]
    }

    /// All six tabs in display order (used by the compact tab bar).
    pub fn all_ordered() -> Vec<ActiveTab> {
        std::iter::once(ActiveTab::Processes).chain(Self::all().iter().copied()).collect()
    }

    /// Clean ASCII label without navigation brackets.
    pub fn short_label(self) -> &'static str {
        match self {
            ActiveTab::Processes => "Processes",
            ActiveTab::Memory => "Memory",
            ActiveTab::Cpu => "Processor",
            ActiveTab::Storage => "Storage",
            ActiveTab::Network => "Network",
            ActiveTab::System => "System & GPU",
        }
    }

    /// Button label for the tab.
    pub fn label(self) -> &'static str {
        match self {
            ActiveTab::Processes => "Processes",
            ActiveTab::Memory => "Memory (RAM)",
            ActiveTab::Cpu => "Processor (CPU)",
            ActiveTab::Storage => "Storage",
            ActiveTab::Network => "Network",
            ActiveTab::System => "System & GPU",
        }
    }
}

/// Handles global hotkeys for the application.
/// Returns true if a hotkey was handled and the UI should repaint immediately.
pub fn handle_global_hotkeys(
    ctx: &egui::Context,
    active_tab: &mut ActiveTab,
    cpu_table_state: &mut CpuTableState,
    fleets_view: &mut FleetsViewState,
    pause_toggle: &mut bool,
) -> bool {
    let (ctrl_f, ctrl_z, num_idx, f5, f10) = ctx.input(|i| {
        let ctrl = i.modifiers.ctrl;
        let keys = [
            egui::Key::Num1,
            egui::Key::Num2,
            egui::Key::Num3,
            egui::Key::Num4,
            egui::Key::Num5,
            egui::Key::Num6,
        ];
        let num_idx = if ctrl { keys.iter().position(|k| i.key_pressed(*k)) } else { None };
        let f5 = i.key_pressed(egui::Key::F5);
        let f10 = i.key_pressed(egui::Key::F10);
        (ctrl && i.key_pressed(egui::Key::F), ctrl && i.key_pressed(egui::Key::Z), num_idx, f5, f10)
    });
    let mut handled = false;
    if f5 {
        crate::core::request_process_scan();
        handled = true;
    }
    if f10 {
        *pause_toggle = true;
        handled = true;
    }
    // Ctrl+F: focus the Fleets search in the master Processes tab.
    if ctrl_f {
        *active_tab = ActiveTab::Processes;
        fleets_view.focus_search_next_frame = true;
        ctx.request_repaint();
        handled = true;
    }
    // Ctrl+Z: undo the most recent reversible action while no text field is focused.
    if ctrl_z && !ctx.wants_keyboard_input() {
        let _ = cpu_table_state.undo_last_action();
        ctx.request_repaint();
        handled = true;
    }
    // Ctrl+1..Ctrl+6: switch tabs quickly
    if let Some(idx) = num_idx {
        let tabs = [
            ActiveTab::Processes,
            ActiveTab::Memory,
            ActiveTab::Cpu,
            ActiveTab::Storage,
            ActiveTab::Network,
            ActiveTab::System,
        ];
        *active_tab = tabs[idx];
        ctx.request_repaint();
        handled = true;
    }
    handled
}

/// Ctrl+B toggles the sidebar; Ctrl+Tab / Ctrl+Shift+Tab cycle tabs.
/// Ignored while a text field wants keyboard input.
pub fn handle_navigation_hotkeys(
    ctx: &egui::Context,
    active_tab: &mut ActiveTab,
    sidebar_hidden: &mut bool,
) -> bool {
    if ctx.wants_keyboard_input() {
        return false;
    }
    let (ctrl, shift, toggle, tab_key) = ctx.input(|i| {
        (
            i.modifiers.ctrl,
            i.modifiers.shift,
            i.key_pressed(egui::Key::B),
            i.key_pressed(egui::Key::Tab),
        )
    });
    let mut handled = false;
    if ctrl && toggle {
        *sidebar_hidden = !*sidebar_hidden;
        handled = true;
    }
    if ctrl && tab_key {
        let order = ActiveTab::all_ordered();
        let idx = order.iter().position(|t| *t == *active_tab).unwrap_or(0);
        let step = if shift { order.len() - 1 } else { 1 };
        *active_tab = order[(idx + step) % order.len()];
        handled = true;
    }
    handled
}
