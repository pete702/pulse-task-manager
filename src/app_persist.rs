//! Persisted state and Mini-HUD window geometry helpers for PulseApp.
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::app::PulseApp;
use crate::core::persist;

pub use crate::core::persist::MIN_WINDOW_WIDTH;

pub const MINI_HUD_WIDTH: f32 = crate::theme::layout::MINI_HUD_W;
pub const MINI_HUD_HEIGHT: f32 = crate::theme::layout::MINI_HUD_H;
const SIZE_TOLERANCE: f32 = 4.0;
const LEGACY_HUD_HEIGHT: f32 = 104.0;
/// A window size must stay unchanged this long before it is written to the config.
pub(crate) const SIZE_SETTLE_MS: u64 = 250;
/// Exit still accepts a shorter-lived size, but not the single maximize-animation frame.
const EXIT_SETTLE_MS: u64 = 100;
const DEFAULT_WIDTH: f32 = 1180.0;
const DEFAULT_HEIGHT: f32 = 760.0;

#[derive(Default)]
struct Geometry {
    normal_size: Option<egui::Vec2>,
    normal_pos: Option<egui::Pos2>,
    was_active: bool,
    was_maximized: bool,
    followup: u8,
}

static GEOMETRY: OnceLock<Mutex<Geometry>> = OnceLock::new();

fn geometry() -> &'static Mutex<Geometry> {
    GEOMETRY.get_or_init(|| Mutex::new(Geometry::default()))
}

/// HUD/strip dimensions are transient and must never overwrite the normal window size.
pub fn should_persist_window_size(mini_hud_active: bool, width: f32, height: f32) -> bool {
    if mini_hud_active || !width.is_finite() || !height.is_finite() {
        return false;
    }
    let strip_height = (height - MINI_HUD_HEIGHT).abs() <= SIZE_TOLERANCE
        || (height - LEGACY_HUD_HEIGHT).abs() <= SIZE_TOLERANCE;
    !((width - MINI_HUD_WIDTH).abs() <= SIZE_TOLERANCE && strip_height)
}

/// A size is committed only after it stopped changing, so the single frame where
/// a maximize animation resized the window before the flag flipped cannot leak
/// screen-sized bounds into the config.
pub(crate) fn size_is_settled(since: Instant, now: Instant) -> bool {
    now.saturating_duration_since(since) >= Duration::from_millis(SIZE_SETTLE_MS)
}

fn size_is_settled_on_exit(since: Instant, now: Instant) -> bool {
    now.saturating_duration_since(since) >= Duration::from_millis(EXIT_SETTLE_MS)
}

pub fn restored_normal_size(saved: Option<egui::Vec2>) -> egui::Vec2 {
    match saved {
        Some(v) if v.is_finite() && v.x > 0.0 && v.y > 0.0 => v,
        _ => egui::vec2(DEFAULT_WIDTH, DEFAULT_HEIGHT),
    }
}

/// Seeds the normal window size before the first HUD entry, so a maximized
/// window can return to its saved size instead of the 1180x760 fallback.
pub(crate) fn seed_normal_size(size: egui::Vec2) {
    if !size.is_finite() || size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    let mut g = geometry().lock().unwrap_or_else(|e| e.into_inner());
    if g.normal_size.is_none() {
        g.normal_size = Some(size);
    }
}

fn kept_size(max: bool, new: Option<egui::Vec2>, old: Option<egui::Vec2>) -> Option<egui::Vec2> {
    if max {
        old
    } else {
        new.or(old)
    }
}

/// Only a completed exit (follow-ups finished, main view active again) may clear the flag.
pub(crate) fn may_clear_max(followup: u8, active: bool) -> bool {
    followup == 0 && !active
}

/// The main window owns the maximize flag; HUD entry/exit follow-ups must not
/// overwrite it with the transient HUD window state.
fn tracks_native_maximized(active: bool, followup: u8) -> bool {
    !active && followup == 0
}

fn restore_commands(ctx: &egui::Context, g: &Geometry) {
    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
    ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(860.0, 560.0)));
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(restored_normal_size(g.normal_size)));
    if g.was_maximized {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
    } else if let Some(pos) = g.normal_pos {
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
    }
}

pub fn sync_viewport(ctx: &egui::Context, active: bool) {
    let mut g = geometry().lock().unwrap_or_else(|e| e.into_inner());
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if active != g.was_active {
        if active {
            g.was_maximized = maximized;
            let inner = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
            g.normal_size = kept_size(maximized, inner, g.normal_size);
            if !maximized {
                g.normal_pos = ctx.input(|i| i.viewport().outer_rect.map(|r| r.left_top()));
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(
                MINI_HUD_WIDTH,
                MINI_HUD_HEIGHT,
            )));
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop,
            ));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                MINI_HUD_WIDTH,
                MINI_HUD_HEIGHT,
            )));
        } else {
            restore_commands(ctx, &g);
        }
        g.followup = 2;
    } else if g.followup > 0 {
        if active {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                MINI_HUD_WIDTH,
                MINI_HUD_HEIGHT,
            )));
        } else {
            restore_commands(ctx, &g);
        }
        g.followup -= 1;
        // Entering the HUD must not consume the maximized flag: keep it until the main view returns.
        if may_clear_max(g.followup, active) {
            g.was_maximized = false;
        }
    } else if tracks_native_maximized(active, g.followup) {
        // Steady main view: remember native maximize changes so the next launch restores them.
        g.was_maximized = maximized;
    }
    g.was_active = active;
}

impl PulseApp {
    pub(crate) fn apply_persisted(&mut self, s: &persist::PersistedState) {
        self.active_tab = persist::active_tab_from_index(s.active_tab);
        self.prev_active_tab = self.active_tab;
        self.cpu_table_state.set_group_clones(s.group_clones);
        self.cpu_table_state.comfort_density = !s.compact_rows;
        self.cpu_table_state.sort_col = s.sort_col;
        self.cpu_table_state.sort_asc = s.sort_asc;
        self.cpu_table_state.quick_filter =
            crate::modules::cpu::table_state::ProcessQuickFilter::from_u8(s.process_quick_filter);
        crate::platform::hotkey::set_global_hotkey_enabled(s.global_hotkey_enabled);
        self.sidebar_hidden = s.sidebar_hidden;
        self.close_to_tray = s.close_to_tray;
        self.memory_history.chart_window = persist::chart_window_from_secs(s.mem_window_secs);
        self.cpu_history.chart_window = persist::chart_window_from_secs(s.cpu_window_secs);
        self.cpu_history.set_show_core_grid(s.cpu_show_grid);
        self.last_viewport_size = Some(egui::Vec2::new(s.win_w, s.win_h));
        seed_normal_size(egui::vec2(s.win_w, s.win_h));
        {
            let mut g = geometry().lock().unwrap_or_else(|e| e.into_inner());
            g.was_maximized = s.maximized;
        }
        self.storage_view_state.set_window_secs(s.storage_window_secs as usize);
        self.network_view_state.set_window_secs(s.network_window_secs as usize);
        self.network_view_state.set_chart_mode_value(s.network_chart_mode);
        crate::modules::network::latency_probe::set_probe_enabled(s.network_probe_enabled);
        crate::modules::cpu::table_cols::set_persisted_col_widths(s.cpu_col_widths);
        self.last_saved = s.clone();
    }

    pub(crate) fn collect_persisted(&self) -> persist::PersistedState {
        let win = self.last_viewport_size.unwrap_or(egui::Vec2::new(DEFAULT_WIDTH, DEFAULT_HEIGHT));
        let wx = if win.x.is_finite() { win.x } else { DEFAULT_WIDTH };
        let wy = if win.y.is_finite() { win.y } else { DEFAULT_HEIGHT };
        persist::PersistedState {
            active_tab: persist::active_tab_index(self.active_tab),
            group_clones: self.cpu_table_state.group_clones,
            compact_rows: !self.cpu_table_state.comfort_density,
            sort_col: self.cpu_table_state.sort_col,
            sort_asc: self.cpu_table_state.sort_asc,
            cpu_show_grid: self.cpu_history.show_core_grid(),
            mem_window_secs: persist::secs_from_chart_window(self.memory_history.chart_window),
            cpu_window_secs: persist::secs_from_chart_window(self.cpu_history.chart_window),
            storage_window_secs: self.storage_view_state.window_secs() as u64,
            network_window_secs: self.network_view_state.window_secs() as u64,
            network_chart_mode: self.network_view_state.chart_mode_value(),
            network_probe_enabled: crate::modules::network::latency_probe::probe_enabled(),
            process_quick_filter: self.cpu_table_state.quick_filter.to_u8(),
            global_hotkey_enabled: crate::platform::hotkey::is_global_hotkey_enabled(),
            sidebar_hidden: self.sidebar_hidden,
            close_to_tray: self.close_to_tray,
            cpu_col_widths: crate::modules::cpu::table_cols::get_persisted_col_widths(),
            win_w: (wx.clamp(MIN_WINDOW_WIDTH, 3840.0) * 10.0).round() / 10.0,
            win_h: (wy.clamp(560.0, 2160.0) * 10.0).round() / 10.0,
            maximized: geometry().lock().unwrap_or_else(|e| e.into_inner()).was_maximized,
        }
    }

    /// Drains the async writer first so a queued old write cannot win on exit.
    pub(crate) fn save_state_on_exit(&mut self) {
        if let Some((size, since)) = self.size_candidate {
            if size_is_settled_on_exit(since, Instant::now()) {
                self.last_viewport_size = Some(size);
            }
        }
        persist::join_save_worker();
        persist::flush_staged_state();
        self.save_state_if_needed(true);
    }

    pub(crate) fn save_state_if_needed(&mut self, force: bool) {
        if !force && self.pointer_down {
            return;
        }
        let cur = self.collect_persisted();
        if force {
            if cur != self.last_saved || persist::config_write_failed() {
                persist::save_now(&cur);
                self.last_saved = cur;
            }
            self.dirty_since = None;
            self.dirty_state_snapshot = None;
            return;
        }
        if cur == self.last_saved {
            // A revert while a newer write is still in flight must queue A so it lands last.
            if persist::write_settled() || persist::save_if_due(&cur) {
                persist::clear_staged_state();
                self.dirty_state_snapshot = None;
                self.dirty_since = None;
            }
            return;
        }
        if self.dirty_state_snapshot.as_ref() != Some(&cur) {
            persist::stage_state(&cur);
            self.dirty_state_snapshot = Some(cur.clone());
            self.dirty_since = Some(Instant::now());
            return;
        }
        if self.dirty_since.is_none() {
            if persist::write_settled() {
                if persist::config_write_failed() {
                    self.dirty_since = Some(Instant::now());
                } else {
                    self.last_saved = cur;
                    self.dirty_state_snapshot = None;
                }
            }
            return;
        }
        let due = self.dirty_since.is_some_and(|t| t.elapsed() >= Duration::from_millis(500));
        if due && persist::save_if_due(&cur) {
            self.dirty_since = None;
        }
    }
}

/// Applies a paused snapshot only when it is strictly newer by id and not older by uptime.
pub(crate) fn should_apply_pending(
    pending_uptime: u64,
    pending_id: Option<u64>,
    latest_uptime: Option<u64>,
    latest_id: Option<u64>,
) -> bool {
    let Some(latest) = latest_uptime else { return true };
    pending_uptime >= latest && matches!((pending_id, latest_id), (Some(p), Some(l)) if p > l)
}

#[cfg(test)]
#[path = "app_persist_tests.rs"]
mod tests;
