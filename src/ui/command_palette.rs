//! Centered command palette (Ctrl+K): fuzzy command and live-process launcher.
use crate::app_cmd::AppCommand;
use crate::app_tabs::ActiveTab;
use crate::modules::cpu::model::RawProcessCpuRow;
use crate::modules::cpu::table_state::CpuTableState;
use crate::theme::colors;
use eframe::egui;
use std::sync::{Mutex, OnceLock};
#[path = "command_palette_logic.rs"]
mod logic;
use logic::{build_catalog, ensure_selected, move_selected, visible_indices, PaletteAction};
const INPUT_ID: &str = "command_palette_search";
#[derive(Default)]
struct PaletteState {
    open: bool,
    query: String,
    /// Index into the frozen catalog; stable across filtering and scans.
    selected: Option<usize>,
    just_opened: bool,
    /// Captured once per open so the process order cannot shift under the cursor.
    catalog: Vec<logic::PaletteItem>,
}
static STATE: OnceLock<Mutex<PaletteState>> = OnceLock::new();
fn state() -> &'static Mutex<PaletteState> {
    STATE.get_or_init(|| Mutex::new(PaletteState::default()))
}
fn close_state(state: &mut PaletteState) {
    state.open = false;
    state.just_opened = false;
    state.selected = None;
    state.catalog.clear();
    state.query.clear();
}
/// Toggles visibility, resetting transient state on each open.
pub fn toggle() {
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    if guard.open {
        close_state(&mut guard);
    } else {
        guard.open = true;
        guard.just_opened = true;
        guard.selected = None;
        guard.catalog.clear();
        guard.query.clear();
    }
}

pub fn is_open() -> bool {
    state().lock().unwrap_or_else(|e| e.into_inner()).open
}

/// Closes the palette from outside the render path (for example when the
/// Mini-HUD takes over the window and the palette would otherwise stay hidden).
pub fn close() {
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    close_state(&mut guard);
}
fn execute(
    action: PaletteAction,
    ctx: &egui::Context,
    active_tab: &mut ActiveTab,
    cpu_state: &mut CpuTableState,
    cmds: &mut Vec<AppCommand>,
) {
    match action {
        PaletteAction::Tab(tab) => *active_tab = tab,
        PaletteAction::ToggleMiniHud => {
            crate::platform::hotkey::set_mini_hud_active(
                !crate::platform::hotkey::is_mini_hud_active(),
            );
        }
        PaletteAction::TrimRam => cmds.push(AppCommand::TrimInactiveProcesses),
        PaletteAction::ExportReceipt => {
            let _ = crate::core::blackbox::export_lag_receipt();
        }
        PaletteAction::PickWindow => {
            *active_tab = ActiveTab::Cpu;
            crate::platform::pick_window::arm_pick_window();
        }
        PaletteAction::HideToTray => cmds.push(AppCommand::HideToTray),
        PaletteAction::Exit => {
            crate::app_tray::set_allow_real_close(true);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        PaletteAction::SelectProcess(id) => {
            *active_tab = ActiveTab::Processes;
            crate::core::request_process_scan();
            cpu_state.quick_filter = crate::modules::cpu::table_state::ProcessQuickFilter::All;
            cpu_state.set_view_mode(crate::modules::cpu::table_tree::CpuViewMode::Flat);
            cpu_state.search_query.clear();
            cpu_state.selected_pid = Some(id.pid);
            cpu_state.selected_start_time = Some(id.start_time);
            cpu_state.selected_name = None;
            cpu_state.selected_exe_path = None;
            cpu_state.mark_dirty();
        }
    }
    ctx.request_repaint();
}

/// Renders the palette modal and handles its keyboard navigation. Call every frame.
pub fn render_command_palette(
    ctx: &egui::Context,
    active_tab: &mut ActiveTab,
    cpu_state: &mut CpuTableState,
    cmds: &mut Vec<AppCommand>,
    processes: &[RawProcessCpuRow],
) {
    let holder = state();
    let mut guard = holder.lock().unwrap_or_else(|e| e.into_inner());
    if !guard.open {
        return;
    }

    if guard.just_opened {
        guard.catalog = build_catalog(processes);
        guard.selected = None;
        ctx.memory_mut(|m| m.request_focus(egui::Id::new(INPUT_ID)));
        guard.just_opened = false;
    }
    let visible = visible_indices(&guard.catalog, &guard.query);
    guard.selected = ensure_selected(&visible, guard.selected);

    let (up, down, enter, escape) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if down {
        guard.selected = move_selected(&visible, guard.selected, 1);
    }
    if up {
        guard.selected = move_selected(&visible, guard.selected, -1);
    }
    if escape {
        ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
        });
        close_state(&mut guard);
        return;
    }
    if enter {
        if let Some(idx) = guard.selected {
            let action = guard.catalog[idx].action;
            ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
            });
            close_state(&mut guard);
            execute(action, ctx, active_tab, cpu_state, cmds);
        }
        return;
    }

    let mut query = guard.query.clone();
    let selected = guard.selected;
    let mut pending: Option<PaletteAction> = None;
    let mut selected_response: Option<egui::Response> = None;
    egui::Window::new("Command Palette (Ctrl+K)")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .frame(
            egui::Frame::none()
                .fill(colors::BG_CARD)
                .stroke(egui::Stroke::new(1.0_f32, colors::BORDER))
                .rounding(egui::Rounding::same(colors::CARD_RADIUS))
                .inner_margin(egui::Margin::same(12.0)),
        )
        .show(ctx, |ui| {
            ui.set_min_width(460.0);
            let focused = ui.memory(|m| m.focused() == Some(egui::Id::new(INPUT_ID)));
            egui::Frame::none()
                .fill(colors::BG_WINDOW)
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    if focused { colors::ACCENT_CYAN } else { colors::BORDER },
                ))
                .rounding(egui::Rounding::same(colors::PILL_RADIUS))
                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(">")
                                .monospace()
                                .size(13.0)
                                .color(colors::ACCENT_CYAN),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut query)
                                .id(egui::Id::new(INPUT_ID))
                                .hint_text("Search commands and processes...")
                                .desired_width(400.0),
                        );
                    });
                });
            ui.add_space(6.0);
            if visible.is_empty() {
                ui.label(
                    egui::RichText::new("No matches").size(11.0).color(colors::TEXT_SECONDARY),
                );
            } else {
                egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                    for &idx in visible.iter() {
                        let is_selected = Some(idx) == selected;
                        let label = &guard.catalog[idx].label;
                        let color =
                            if is_selected { colors::ACCENT_CYAN } else { colors::TEXT_PRIMARY };
                        let mut text =
                            egui::RichText::new(label.as_str()).monospace().size(12.0).color(color);
                        if is_selected {
                            text = text.strong();
                        }
                        let mut row_response = None;
                        egui::Frame::none()
                            .fill(if is_selected { colors::ELEVATED } else { colors::BG_WINDOW })
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if is_selected { colors::ACCENT_CYAN } else { colors::BORDER },
                            ))
                            .rounding(egui::Rounding::same(colors::PILL_RADIUS))
                            .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                            .show(ui, |ui| {
                                row_response = Some(ui.selectable_label(is_selected, text));
                            });
                        if let Some(response) = row_response {
                            if is_selected {
                                selected_response = Some(response.clone());
                            }
                            if response.clicked() {
                                pending = Some(guard.catalog[idx].action);
                            }
                        }
                    }
                });
            }
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Up/Down navigate | Enter select | Esc close")
                    .monospace()
                    .size(10.0)
                    .color(colors::TEXT_MUTED),
            );
        });
    if up || down {
        if let Some(response) = selected_response {
            response.scroll_to_me(None);
        }
    }
    guard.query = query;
    if let Some(action) = pending {
        close_state(&mut guard);
        execute(action, ctx, active_tab, cpu_state, cmds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_process_opens_processes_tab_with_the_same_identity() {
        let ctx = egui::Context::default();
        let (mut tab, mut cpu, mut cmds) = (ActiveTab::Cpu, CpuTableState::default(), Vec::new());
        let id = crate::modules::cpu::model::ProcessId::new(4242, 987);
        execute(PaletteAction::SelectProcess(id), &ctx, &mut tab, &mut cpu, &mut cmds);
        assert_eq!((tab, cpu.selected_pid), (ActiveTab::Processes, Some(4242)));
        assert_eq!(cpu.selected_start_time, Some(987), "the pickup keeps the start time");
    }
}
