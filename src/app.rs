//! PULSE main application state: UI, telemetry handling, tabs.
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::app_render::render_chrome;
pub(crate) use crate::app_tray::should_use_fast_process_cadence;
use crate::core::persist;
use crate::core::worker_policy::ScanMode;
use crate::core::{spawn_telemetry_worker_with_wakeup, SystemSnapshot, Wakeup};
use crate::modules::cpu::history::CpuHistory;
use crate::modules::cpu::table_state::CpuTableState;
use crate::modules::fleet::build::{build_fleets, FleetInput};
use crate::modules::fleet::model::FleetRow;
use crate::modules::fleet::view_state::FleetsViewState;
use crate::modules::memory::history::MemoryHistory;
use crate::modules::network::latency_probe::LatencyProbe;
use crate::modules::network::view::NetworkViewState;
use crate::modules::storage::view::StorageViewState;
use crate::ui::snapshot_age::snapshot_age_secs;

pub struct PulseApp {
    pub(crate) snapshot_rx: mpsc::Receiver<Arc<SystemSnapshot>>,
    pub(crate) latest_snapshot: Option<Arc<SystemSnapshot>>,
    /// When `latest_snapshot` was last accepted as genuinely new.
    pub(crate) latest_snapshot_at: Option<Instant>,
    pub(crate) active_tab: crate::app_tabs::ActiveTab,
    pub(crate) prev_active_tab: crate::app_tabs::ActiveTab,
    pub(crate) cpu_table_state: CpuTableState,
    pub(crate) last_ui_ms: f32,
    pub(crate) memory_history: MemoryHistory,
    pub(crate) cpu_history: CpuHistory,
    pub(crate) latency_probe: LatencyProbe,
    pub(crate) storage_view_state: StorageViewState,
    pub(crate) network_view_state: NetworkViewState,
    pub(crate) fleets: Option<Arc<[FleetRow]>>,
    pub(crate) fleets_scan_id: u64,
    pub(crate) fleets_view: FleetsViewState,
    /// Exact process to reveal on the Fleets screen, consumed by the next render.
    pub(crate) fleet_focus: Option<crate::modules::cpu::model::ProcessId>,
    /// Tab the user came from, so Fleets can offer a Back control.
    pub(crate) fleet_back_tab: Option<crate::app_tabs::ActiveTab>,
    pub(crate) was_minimized: bool,
    pub(crate) startup_frames: u8,
    pub(crate) telemetry_paused: bool,
    pub(crate) close_to_tray: bool,
    pub(crate) sidebar_hidden: bool,
    pub(crate) paused_pending_snapshot: Option<Arc<SystemSnapshot>>,
    pub(crate) worker: crate::core::TelemetryWorker,
    pub(crate) last_viewport_size: Option<egui::Vec2>,
    /// A resize candidate plus the moment it first appeared; only settled sizes are persisted.
    pub(crate) size_candidate: Option<(egui::Vec2, Instant)>,
    pub(crate) last_saved: persist::PersistedState,
    pub(crate) dirty_since: Option<Instant>,
    pub(crate) dirty_state_snapshot: Option<persist::PersistedState>,
    pub(crate) pointer_down: bool,
    pub(crate) last_self_trim: Instant,
    pub(crate) memory_trim_pending: Option<Vec<crate::core::action::model::ActionTarget>>,
    #[cfg(target_os = "windows")]
    pub(crate) main_hwnd: isize,
    pub(crate) tray: Option<crate::platform::tray::TrayGuard>,
    #[cfg(target_os = "windows")]
    pub(crate) tray_rx: Option<std::sync::mpsc::Receiver<crate::platform::tray::TrayAction>>,
    pub(crate) tray_tooltip_last: Instant,
}

/// Derives the worker's process scan cadence from existing UI state. A paused
/// stream wins over visibility, a hidden/minimized window wins over the tab,
/// and the fast active cadence requires both a process view and window focus.
pub(crate) fn scan_mode_for(
    tab: crate::app_tabs::ActiveTab,
    focused: bool,
    minimized: bool,
    tray_hidden: bool,
    paused: bool,
) -> ScanMode {
    if paused {
        return ScanMode::Paused;
    }
    if minimized || tray_hidden {
        return ScanMode::Tray;
    }
    if focused && should_use_fast_process_cadence(tab) {
        ScanMode::Active
    } else {
        ScanMode::Background
    }
}

/// Periodic repaint cadence for a hidden window. Tray-hidden relies on real
/// events only (tray menu, hotkey, tab/command, data arrival), so it never
/// schedules a periodic repaint. A taskbar-minimized window still refreshes on
/// a rare interval. A visible window returns `None`; worker wakeups and input
/// keep it current.
pub(crate) fn repaint_delay(tray_hidden: bool, minimized: bool) -> Option<Duration> {
    match (tray_hidden, minimized) {
        (true, _) => None,
        (false, true) => Some(Duration::from_secs(5)),
        (false, false) => None,
    }
}

/// Leaving the Fleets tab drops the Back target. The Back control clears it
/// itself, so this only matters for a normal sidebar or hotkey tab switch.
pub(crate) fn clear_back_when_leaving_fleets(
    tab: crate::app_tabs::ActiveTab,
    back: &mut Option<crate::app_tabs::ActiveTab>,
) {
    if tab != crate::app_tabs::ActiveTab::Processes {
        *back = None;
    }
}

impl PulseApp {
    pub fn with_worker_and_state(
        worker: crate::core::TelemetryWorker,
        snapshot_rx: mpsc::Receiver<Arc<SystemSnapshot>>,
        saved: persist::PersistedState,
    ) -> Self {
        let mut app = Self {
            snapshot_rx,
            latest_snapshot: None,
            latest_snapshot_at: None,
            active_tab: crate::app_tabs::ActiveTab::Processes,
            prev_active_tab: crate::app_tabs::ActiveTab::Processes,
            cpu_table_state: CpuTableState::default(),
            last_ui_ms: 0.0,
            memory_history: MemoryHistory::new(),
            cpu_history: CpuHistory::new(),
            latency_probe: LatencyProbe::new(),
            storage_view_state: StorageViewState::new(),
            network_view_state: NetworkViewState::new(),
            fleets: None,
            fleets_scan_id: 0,
            fleets_view: FleetsViewState::default(),
            fleet_focus: None,
            fleet_back_tab: None,
            was_minimized: false,
            startup_frames: 0,
            telemetry_paused: false,
            close_to_tray: false,
            sidebar_hidden: false,
            paused_pending_snapshot: None,
            worker,
            last_viewport_size: None,
            size_candidate: None,
            last_saved: persist::PersistedState::default(),
            dirty_since: None,
            dirty_state_snapshot: None,
            pointer_down: false,
            last_self_trim: Instant::now(),
            memory_trim_pending: None,
            #[cfg(target_os = "windows")]
            main_hwnd: 0,
            tray: None,
            #[cfg(target_os = "windows")]
            tray_rx: None,
            tray_tooltip_last: Instant::now(),
        };
        app.apply_persisted(&saved);
        app
    }
    pub fn new_with_saved(ctx: &egui::Context, saved: persist::PersistedState) -> Self {
        let ui_ctx = ctx.clone();
        let wakeup: Wakeup = Arc::new(move || ui_ctx.request_repaint());
        let (worker, snapshot_rx) = spawn_telemetry_worker_with_wakeup(wakeup);
        let app = Self::with_worker_and_state(worker, snapshot_rx, saved);
        crate::modules::memory::chart_view::set_window(ctx, app.memory_history.chart_window);
        crate::modules::cpu::chart_axis::set_window(ctx, app.cpu_history.chart_window);
        app
    }

    /// Rebuilds the pure fleet model once per process scan. A missing CPU or
    /// memory slice is an empty input, never a panic.
    fn refresh_fleets(&mut self) {
        let Some(snapshot) = self.latest_snapshot.clone() else { return };
        let scan_id = snapshot.memory.as_ref().map_or(0, |m| m.process_scan_id);
        if scan_id == self.fleets_scan_id {
            return;
        }
        let cpu: &[crate::modules::cpu::model::RawProcessCpuRow] =
            snapshot.cpu.as_ref().map_or(&[], |c| c.raw_processes.as_ref());
        let memory: &[crate::modules::memory::model::RawProcessRow] =
            snapshot.memory.as_ref().map_or(&[], |m| m.processes.as_ref());
        let leaks = crate::modules::memory::leak_detector::leak_rates();
        let suspended = crate::platform::suspend::suspended_pairs();
        let fleets = build_fleets(&FleetInput {
            cpu,
            memory,
            gpu: snapshot.gpu.as_ref(),
            leaks: &leaks,
            suspended: &suspended,
        });
        self.fleets = Some(fleets);
        self.fleets_scan_id = scan_id;
    }
}

impl eframe::App for PulseApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let frame_start = Instant::now();
        self.startup_frames = self.startup_frames.saturating_add(1);
        if self.startup_frames <= 3 {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
        crate::app_tray::update(self, ctx);
        let is_minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let tray_hidden = crate::core::worker_policy::is_tray_hidden();
        self.worker.set_minimized(is_minimized);
        self.worker.set_paused(self.telemetry_paused);
        self.worker.set_scan_mode(scan_mode_for(
            self.active_tab,
            focused,
            is_minimized,
            tray_hidden,
            self.telemetry_paused,
        ));
        let just_minimized = is_minimized && !self.was_minimized;
        self.was_minimized = is_minimized;
        crate::app_trim::maybe_self_trim(
            &mut self.last_self_trim,
            self.startup_frames as u32,
            just_minimized,
            is_minimized,
        );
        if tray_hidden || is_minimized {
            // Tray-hidden windows are event-driven; only a taskbar-minimized
            // window gets a rare periodic repaint.
            let _ = self.poll_snapshots();
            self.refresh_fleets();
            self.cpu_table_state.poll_menu_action();
            if let Some(delay) = repaint_delay(tray_hidden, is_minimized) {
                ctx.request_repaint_after(delay);
            }
            return;
        }
        let mut pause_requested = false;
        if crate::app_tabs::handle_global_hotkeys(
            ctx,
            &mut self.active_tab,
            &mut self.cpu_table_state,
            &mut self.fleets_view,
            &mut pause_requested,
        ) || crate::app_tabs::handle_navigation_hotkeys(
            ctx,
            &mut self.active_tab,
            &mut self.sidebar_hidden,
        ) {
            ctx.request_repaint();
        }
        if pause_requested {
            self.toggle_pause();
            ctx.request_repaint();
        }
        self.worker.set_scan_mode(scan_mode_for(
            self.active_tab,
            focused,
            is_minimized,
            tray_hidden,
            self.telemetry_paused,
        ));
        let ingested = self.poll_snapshots();
        self.refresh_fleets();
        self.cpu_table_state.poll_menu_action();
        if ingested {
            ctx.request_repaint();
        }
        crate::modules::network::latency_probe::set_fast_probe_mode(
            self.active_tab == crate::app_tabs::ActiveTab::Network && !self.telemetry_paused,
        );
        if self.active_tab == crate::app_tabs::ActiveTab::Processes
            && self.prev_active_tab != crate::app_tabs::ActiveTab::Processes
        {
            self.apply_command(crate::app_cmd::AppCommand::RequestProcessScan);
        }
        if self.active_tab == crate::app_tabs::ActiveTab::Storage
            && self.prev_active_tab != crate::app_tabs::ActiveTab::Storage
        {
            crate::modules::storage::collector::request_storage_refresh();
        }
        self.prev_active_tab = self.active_tab;
        let _ = &self.latency_probe;
        // A maximized window reports screen-sized bounds; keeping them would
        // overwrite the normal size that an unmaximized relaunch should use.
        // The maximize flag can lag the resize event by one frame, so a size is
        // committed only after it has stayed stable for a short settle window.
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if let Some(rect) = ctx.input(|i| i.viewport().inner_rect.or(i.viewport().outer_rect)) {
            let size = rect.size();
            if maximized
                || !crate::ui::mini_hud::should_persist_window_size(
                    crate::platform::hotkey::is_mini_hud_active(),
                    size.x,
                    size.y,
                )
            {
                self.size_candidate = None;
            } else {
                let since = match self.size_candidate {
                    Some((known, since)) if known == size => since,
                    _ => Instant::now(),
                };
                self.size_candidate = Some((size, since));
                if crate::app_persist::size_is_settled(since, Instant::now()) {
                    self.last_viewport_size = Some(size);
                }
            }
        }
        let latest_snapshot = self.latest_snapshot.clone();
        let active_processes = latest_snapshot
            .as_ref()
            .map(|s| {
                let cpu_n = s.cpu.as_ref().map(|c| c.process_count).unwrap_or(0);
                let mem_n = s.memory.as_ref().map(|m| m.processes.len()).unwrap_or(0);
                u32::try_from(cpu_n.max(mem_n)).unwrap_or(u32::MAX)
            })
            .unwrap_or(0);
        let uptime = latest_snapshot.as_ref().map(|s| s.uptime_secs).unwrap_or(0);
        let truth_clock = crate::ui::top_bar::TruthClock {
            last_ui_ms: self.last_ui_ms,
            snapshot_at: self.latest_snapshot_at,
        };
        let fleet_clock = crate::modules::fleet::view_truth::TruthClock {
            snapshot_age_secs: snapshot_age_secs(Instant::now(), self.latest_snapshot_at),
            gpu_stale: latest_snapshot
                .as_ref()
                .and_then(|s| s.gpu.as_ref())
                .is_some_and(|g| g.stale),
        };
        let mut cmds = Vec::new();
        render_chrome(
            ctx,
            &mut self.active_tab,
            &mut self.cpu_table_state,
            &mut self.memory_history,
            &mut self.cpu_history,
            &mut self.storage_view_state,
            &mut self.network_view_state,
            &self.fleets,
            &mut self.fleets_view,
            &mut self.fleet_focus,
            &mut self.fleet_back_tab,
            &latest_snapshot,
            uptime,
            &mut self.telemetry_paused,
            &mut self.sidebar_hidden,
            &mut self.close_to_tray,
            truth_clock,
            fleet_clock,
            active_processes,
            &mut cmds,
        );
        for cmd in cmds {
            self.apply_command(cmd);
        }
        clear_back_when_leaving_fleets(self.active_tab, &mut self.fleet_back_tab);
        if let Some(decision) =
            crate::app_memory_trim::render_confirm_modal(ctx, &self.memory_trim_pending)
        {
            match decision {
                crate::app_memory_trim::MemoryTrimDecision::Confirm => {
                    if let Some(targets) = self.memory_trim_pending.take() {
                        self.submit_memory_trim(targets);
                    }
                }
                crate::app_memory_trim::MemoryTrimDecision::Cancel => {
                    self.memory_trim_pending = None;
                }
            }
        }
        if let Some(decision) = crate::app_memory_deep_clean::render_deep_clean_modal(
            ctx,
            &mut self.cpu_table_state.memory_deep_clean_pending,
        ) {
            match decision {
                crate::app_memory_deep_clean::DeepCleanDecision::Confirm => {
                    if let Some(confirm) = self.cpu_table_state.memory_deep_clean_pending.take() {
                        crate::app_memory_deep_clean::submit_deep_clean(
                            &mut self.cpu_table_state,
                            confirm,
                        );
                    }
                }
                crate::app_memory_deep_clean::DeepCleanDecision::Cancel => {
                    self.cpu_table_state.memory_deep_clean_pending = None;
                }
            }
        }
        self.last_ui_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        self.pointer_down = ctx.input(|i| i.pointer.any_down());
        self.save_state_if_needed(false);
        ctx.request_repaint_after(std::time::Duration::from_millis(if focused {
            2000
        } else {
            5000
        }));
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Drain the action worker first: an in-flight Suspend must finish and
        // register its target before cleanup resumes frozen processes.
        self.cpu_table_state.shutdown_actions();
        self.save_state_on_exit();
        let (resumed, failed) = crate::platform::suspend::resume_all_suspended();
        if failed > 0 {
            eprintln!("pulse: exit resume (resumed={resumed}, failed={failed})");
        }
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod app_tests;
