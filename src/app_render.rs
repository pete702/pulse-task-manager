//! PULSE rendering helpers -- split from app.rs for modularity and line limits.

use std::sync::Arc;

use eframe::egui;

use crate::app_cmd::AppCommand;
use crate::app_tabs::ActiveTab;
use crate::core::SystemSnapshot;
use crate::modules::cpu::history::CpuHistory;
use crate::modules::cpu::page::{self as cpu_page, CpuSubView};
use crate::modules::cpu::table_state::CpuTableState;
use crate::modules::fleet::model::FleetRow;
use crate::modules::fleet::view as fleet_view;
use crate::modules::fleet::view_state::FleetsViewState;
use crate::modules::fleet::view_truth::TruthClock as FleetTruthClock;
use crate::modules::memory::history::MemoryHistory;
use crate::modules::memory::page::{self as mem_page};
use crate::theme::layout;
use crate::ui::top_bar::TruthClock;
use crate::ui::{chrome, sidebar};

fn s_cpu_scan_id(snap: &SystemSnapshot) -> u64 {
    snap.cpu
        .as_ref()
        .map(|c| c.process_scan_id)
        .or_else(|| snap.memory.as_ref().map(|m| m.process_scan_id))
        .unwrap_or(0)
}

#[allow(clippy::too_many_arguments)]
pub fn render_central_panel(
    ui: &mut egui::Ui,
    active_tab: &mut ActiveTab,
    cpu_sub_view: &mut CpuSubView,
    cpu_table_state: &mut CpuTableState,
    memory_history: &mut MemoryHistory,
    cpu_history: &mut CpuHistory,
    storage_state: &mut crate::modules::storage::view::StorageViewState,
    network_state: &mut crate::modules::network::view::NetworkViewState,
    fleets: &Option<Arc<[FleetRow]>>,
    fleets_view: &mut FleetsViewState,
    snapshot: &Option<Arc<SystemSnapshot>>,
    uptime_secs: u64,
    _telemetry_paused: &mut bool,
    fleet_clock: FleetTruthClock,
    cmds: &mut Vec<AppCommand>,
) {
    ui.add_space(4.0);
    match *active_tab {
        ActiveTab::Processes => {
            fleet_view::render_mode_toggle(ui, fleets_view);
            ui.add_space(4.0);
            if !fleets_view.show_table {
                let rows: &[FleetRow] = fleets.as_deref().unwrap_or(&[]);
                return fleet_view::render_fleets(
                    ui,
                    rows,
                    fleets_view,
                    cpu_table_state,
                    fleet_clock,
                );
            }
            let pair = snapshot.as_deref().and_then(|s| s.cpu.as_ref().map(|c| (s, c)));
            let Some((snap, cpu)) = pair else { return render_awaiting(ui) };
            let id = s_cpu_scan_id(snap);
            cpu_page::render_processes_page(ui, cpu, cpu_table_state, id);
        }
        ActiveTab::Memory => {
            let mem = snapshot.as_deref().and_then(|s| s.memory.as_ref());
            let Some(mem) = mem else { return render_awaiting(ui) };
            mem_page::render_memory_page(
                ui,
                mem,
                memory_history,
                uptime_secs,
                active_tab,
                cpu_table_state,
                cmds,
            );
        }
        ActiveTab::Cpu => {
            let pair = snapshot.as_deref().and_then(|s| s.cpu.as_ref().map(|c| (s, c)));
            let Some((snap, cpu)) = pair else { return render_awaiting(ui) };
            let gen = s_cpu_scan_id(snap);
            cpu_page::render_cpu_page(
                ui,
                cpu,
                cpu_history,
                cpu_sub_view,
                cpu_table_state,
                uptime_secs,
                active_tab,
                gen,
            );
        }
        ActiveTab::Storage => {
            let Some(snap) = snapshot.as_deref() else { return render_awaiting(ui) };
            let raw = snap.cpu.as_ref().map(|c| c.raw_processes.as_ref()).unwrap_or(&[]);
            crate::modules::storage::view::render_storage_tab(
                ui,
                &snap.storage,
                raw,
                s_cpu_scan_id(snap),
                storage_state,
            );
        }
        ActiveTab::Network => {
            let Some(snap) = snapshot.as_deref() else { return render_awaiting(ui) };
            crate::modules::network::view::render_network_tab(ui, &snap.network, network_state);
        }
        ActiveTab::System => {
            crate::ui::system_gpu_tab::render_system_gpu_tab(ui, snapshot, cpu_table_state, cmds);
        }
    }
}

fn render_awaiting(ui: &mut egui::Ui) {
    ui.label(
        egui::RichText::new("Telemetry core active. Awaiting memory model...")
            .size(14.0)
            .color(crate::theme::colors::TEXT_SECONDARY),
    );
}

pub fn render_top_panel(
    ui: &mut egui::Ui,
    snapshot: &Option<Arc<SystemSnapshot>>,
    clock: TruthClock,
    telemetry_paused: bool,
    sidebar_hidden: &mut bool,
    close_to_tray: &mut bool,
    cmds: &mut Vec<AppCommand>,
) {
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.add_space(6.0);
        if chrome::render_sidebar_toggle(ui, sidebar_hidden) {
            ctx_repaint(ui);
        }
        ui.add_space(2.0);
        let label = if telemetry_paused { "Resume" } else { "Pause" };
        let pause_icon = if telemetry_paused {
            crate::ui::icons::Icon::Play
        } else {
            crate::ui::icons::Icon::Pause
        };
        if crate::ui::pill::state_button_icon(
            ui,
            label,
            crate::ui::pill::ButtonKind::Secondary,
            true,
            Some(pause_icon),
        )
        .clicked()
        {
            cmds.push(AppCommand::TogglePause);
        }
        ui.add_space(6.0);
        chrome::render_top_panel(ui, snapshot, clock, close_to_tray, cmds);
    });
}

fn ctx_repaint(ui: &egui::Ui) {
    ui.ctx().request_repaint();
}

pub fn render_sidebar(
    ui: &mut egui::Ui,
    active_tab: &mut ActiveTab,
    snapshot: &Option<Arc<SystemSnapshot>>,
    cmds: &mut Vec<AppCommand>,
    series: &sidebar::SidebarSeries,
) {
    let old = *active_tab;
    sidebar::render_sidebar(ui, active_tab, snapshot, series);
    if *active_tab != old {
        cmds.push(AppCommand::SetTab(*active_tab));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_chrome(
    ctx: &egui::Context,
    active_tab: &mut ActiveTab,
    cpu_sub_view: &mut CpuSubView,
    cpu_table_state: &mut CpuTableState,
    memory_history: &mut MemoryHistory,
    cpu_history: &mut CpuHistory,
    storage_state: &mut crate::modules::storage::view::StorageViewState,
    network_state: &mut crate::modules::network::view::NetworkViewState,
    fleets: &Option<Arc<[FleetRow]>>,
    fleets_view: &mut FleetsViewState,
    snapshot: &Option<Arc<SystemSnapshot>>,
    uptime_secs: u64,
    telemetry_paused: &mut bool,
    sidebar_hidden: &mut bool,
    close_to_tray: &mut bool,
    clock: TruthClock,
    fleet_clock: FleetTruthClock,
    active_processes: u32,
    cmds: &mut Vec<AppCommand>,
) {
    crate::core::blackbox::observe(snapshot.as_deref());
    let palette_processes: &[crate::modules::cpu::model::RawProcessCpuRow] = snapshot
        .as_ref()
        .and_then(|s| s.cpu.as_ref())
        .map(|c| c.raw_processes.as_ref())
        .unwrap_or(&[]);
    crate::modules::cpu::table_tools::poll_pick_into_table(
        cpu_table_state,
        palette_processes,
        cmds,
    );
    crate::modules::cpu::table_tools::handle_dropped_files(ctx, cpu_table_state, cmds);
    let mini_hud_active = crate::platform::hotkey::is_mini_hud_active();
    crate::ui::mini_hud::sync_viewport(ctx, mini_hud_active);
    if mini_hud_active {
        crate::ui::command_palette::close();
        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(egui::Margin::same(4.0)))
            .show(ctx, |ui| {
                crate::ui::mini_hud::render_mini_hud(ui, snapshot, cmds, clock.last_ui_ms)
            });
        crate::modules::cpu::table_tools::render_pick_mode_feedback(ctx);
        return;
    }
    let ctrl_k = ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::K));
    if ctrl_k {
        crate::ui::command_palette::toggle();
        ctx.request_repaint();
    }
    crate::ui::command_palette::render_command_palette(
        ctx,
        active_tab,
        cpu_table_state,
        cmds,
        palette_processes,
    );
    let screen = ctx.screen_rect();
    let top_h = layout::top_bar_h(screen.width(), screen.height());
    let status_h = layout::status_bar_h(screen.height());
    let status_content_h = layout::status_bar_content_h(status_h);
    egui::TopBottomPanel::top("top_header").exact_height(top_h).show(ctx, |ui| {
        render_top_panel(
            ui,
            snapshot,
            clock,
            *telemetry_paused,
            sidebar_hidden,
            close_to_tray,
            cmds,
        )
    });
    if *sidebar_hidden {
        egui::TopBottomPanel::top("compact_tabs")
            .exact_height(layout::compact_tabs_h())
            .show(ctx, |ui| chrome::render_compact_tabs(ui, active_tab, cmds));
    }
    egui::TopBottomPanel::bottom("bottom_status_bar")
        .exact_height(status_h)
        .frame(crate::theme::status_bar_frame())
        .show(ctx, |ui| {
            ui.set_min_height(status_content_h);
            chrome::render_status_bar(
                ui,
                active_processes,
                snapshot,
                clock.last_ui_ms,
                crate::core::worker_io::dropped_snapshots(),
            )
        });
    if !*sidebar_hidden {
        let series = sidebar::collect_series(
            cpu_history,
            memory_history,
            &mut storage_state.history,
            &mut network_state.history,
            snapshot.as_deref(),
        );
        egui::SidePanel::left("left_sidebar")
            .resizable(false)
            .exact_width(layout::sidebar_width(screen.width()))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| render_sidebar(ui, active_tab, snapshot, cmds, &series));
            });
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::none().inner_margin(egui::Margin {
            left: layout::PAGE_MARGIN,
            right: layout::PAGE_MARGIN,
            top: 6.0,
            bottom: 6.0,
        }))
        .show(ctx, |ui| {
            ui.set_clip_rect(ui.max_rect());
            let tight = layout::page_scrolls(ui.ctx().screen_rect().height());
            let mut page = |ui: &mut egui::Ui| {
                render_central_panel(
                    ui,
                    active_tab,
                    cpu_sub_view,
                    cpu_table_state,
                    memory_history,
                    cpu_history,
                    storage_state,
                    network_state,
                    fleets,
                    fleets_view,
                    snapshot,
                    uptime_secs,
                    telemetry_paused,
                    fleet_clock,
                    cmds,
                );
            };
            if tight {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| page(ui));
            } else {
                page(ui);
            }
        });
    crate::modules::cpu::table_tools::render_pick_mode_feedback(ctx);
}
