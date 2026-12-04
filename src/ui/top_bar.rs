//! Top bar: brand, live readout, health pill and shell actions.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use crate::app_cmd::AppCommand;
use crate::core::SystemSnapshot;
use crate::platform::hotkey;
use crate::platform::locale::os_locale_short;
use crate::theme::colors;
use crate::ui::icons::Icon;
use crate::ui::pill::{state_button_icon, state_icon_button, ButtonKind};
use crate::ui::primitives::{pill_badge, pill_toggle};
use crate::util::format_uptime;
use eframe::egui;

fn cached_version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| format!("v{}", env!("CARGO_PKG_VERSION"))).as_str()
}

/// Per-frame truth timing: UI frame cost and the moment the newest snapshot
/// was accepted. Kept together so the top bar stays within the argument limit.
#[derive(Clone, Copy)]
pub struct TruthClock {
    pub last_ui_ms: f32,
    pub snapshot_at: Option<Instant>,
}

/// PULSE's own working set. A missing or implausible sample renders as "--"
/// instead of replaying a number from an older frame.
fn self_ram_mb(fresh: Option<f32>) -> Option<f32> {
    fresh.filter(|v| v.is_finite() && *v > 0.0 && *v < 1_000_000.0)
}

fn cached_format_uptime(uptime_secs: u64) -> Arc<str> {
    static CACHE: OnceLock<Mutex<(u64, Arc<str>)>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new((0, Arc::from(""))))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if cache.0 != uptime_secs {
        cache.0 = uptime_secs;
        cache.1 = Arc::from(format_uptime(uptime_secs));
    }
    Arc::clone(&cache.1)
}

fn header_action(
    ui: &mut egui::Ui,
    compact: bool,
    icon: Icon,
    label: &str,
    kind: ButtonKind,
    tooltip: &str,
) -> egui::Response {
    if compact {
        state_icon_button(ui, icon, kind, true, tooltip)
    } else {
        state_button_icon(ui, label, kind, true, Some(icon)).on_hover_text(tooltip)
    }
}

/// Renders the 40 px top panel as a row of rounded pills.
pub fn render_top_panel(
    ui: &mut egui::Ui,
    latest_snapshot: &Option<Arc<SystemSnapshot>>,
    clock: TruthClock,
    close_to_tray: &mut bool,
    cmds: &mut Vec<AppCommand>,
) {
    let bar_w = ui.available_width();
    let compact_actions = bar_w < 1100.0;
    let title = "PULSE";
    ui.heading(
        egui::RichText::new(title)
            .font(egui::FontId::proportional(16.0))
            .color(colors::TEXT_PRIMARY),
    );
    ui.add_space(4.0);
    pill_badge(ui, cached_version(), colors::TEXT_SECONDARY);
    if bar_w >= 1100.0 {
        ui.add_space(4.0);
        pill_badge(ui, "PURE USER-MODE", colors::EMERALD);
    }

    let uptime_str = latest_snapshot
        .as_ref()
        .map(|s| cached_format_uptime(s.uptime_secs))
        .unwrap_or_else(|| Arc::from("--"));
    let (cpu_pct, ram_pct) = match latest_snapshot.as_ref().and_then(|s| {
        s.cpu.as_ref().map(|c| (c.total_pct, s.memory.as_ref().map(|m| m.ram_usage_percent())))
    }) {
        Some((cpu, Some(ram))) => {
            let cpu = if cpu.is_finite() { cpu.clamp(0.0, 100.0) } else { 0.0 };
            let ram = if ram.is_finite() { ram.clamp(0.0, 100.0) } else { 0.0 };
            (cpu, ram)
        }
        _ => (0.0, 0.0),
    };
    let ram_mb = self_ram_mb(latest_snapshot.as_ref().and_then(|s| s.pulse_ram_mb));
    let ram_text = ram_mb.map_or_else(|| "--".to_owned(), |v| format!("{v:.1} MB"));
    let slot_w = if bar_w >= 1400.0 { 310.0 } else { 186.0 };
    if bar_w >= 1200.0 {
        let readout = if bar_w >= 1280.0 {
            format!("Uptime {} | CPU {:>3.0}% | RAM {:>3.0}%", uptime_str, cpu_pct, ram_pct)
        } else {
            format!("CPU {:>3.0}% | RAM {:>3.0}%", cpu_pct, ram_pct)
        };
        ui.allocate_ui_with_layout(
            egui::vec2(slot_w, 22.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let label = egui::Label::new(
                    egui::RichText::new(readout)
                        .font(egui::FontId::monospace(12.0))
                        .color(colors::ACCENT_CYAN),
                )
                .wrap(false)
                .truncate(true);
                ui.add(label).on_hover_text(format!(
                    "PULSE: {ram_text} | UI: {:.2} ms | OS: {} | {}: {uptime_str}",
                    clock.last_ui_ms,
                    os_locale_short(),
                    "Uptime"
                ));
            },
        );
    }

    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.allocate_exact_size(egui::vec2(8.0, 1.0), egui::Sense::hover());
        if bar_w >= 720.0 {
            ui.allocate_ui_with_layout(
                egui::vec2(130.0, 22.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| render_health_pill(ui, latest_snapshot, clock.snapshot_at),
            );
        }
        if header_action(ui, compact_actions, Icon::Exit, "Exit", ButtonKind::Ghost, "Exit PULSE")
            .clicked()
        {
            crate::platform::tray::set_allow_real_close(true);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let mut hud_on = hotkey::is_mini_hud_active();
        let hud_kind = if hud_on { ButtonKind::Primary } else { ButtonKind::Secondary };
        if header_action(
            ui,
            compact_actions,
            Icon::MiniHud,
            "Mini-HUD",
            hud_kind,
            "Toggle Mini-HUD",
        )
        .clicked()
        {
            hud_on = !hud_on;
            hotkey::set_mini_hud_active(hud_on);
            ui.ctx().request_repaint();
        }
        let mut hk_on = hotkey::is_global_hotkey_enabled();
        let hk_label = if bar_w >= 1400.0 {
            format!("HK: {}", hotkey::hotkey_status_label())
        } else {
            "HK".to_owned()
        };
        let hk_kind = if hk_on { ButtonKind::Primary } else { ButtonKind::Secondary };
        if header_action(
            ui,
            compact_actions,
            Icon::Keyboard,
            &hk_label,
            hk_kind,
            hotkey::HOTKEY_TOOLTIP,
        )
        .clicked()
        {
            hk_on = !hk_on;
            hotkey::set_global_hotkey_enabled(hk_on);
            if hotkey::request_rebind() {
                crate::core::persist::save_hotkey_enabled(hk_on);
            } else {
                // No tray message thread: keep the label in sync with the real registration.
                hotkey::set_global_hotkey_enabled(!hk_on);
            }
            ui.ctx().request_repaint();
        }
        if header_action(
            ui,
            compact_actions,
            Icon::Tray,
            "Tray",
            ButtonKind::Secondary,
            "Hide to tray",
        )
        .clicked()
        {
            cmds.push(AppCommand::HideToTray);
        }
        if header_action(
            ui,
            compact_actions,
            Icon::Palette,
            "Ctrl+K",
            ButtonKind::Secondary,
            "Open Command Palette (Ctrl+K)",
        )
        .clicked()
        {
            crate::ui::command_palette::toggle();
        }
        let tray_label = if bar_w >= 1100.0 { "Tray on X" } else { "Tray X" };
        let _ = pill_toggle(ui, tray_label, close_to_tray)
            .on_hover_text("Close button hides PULSE to the system tray");
    });
}

fn render_health_pill(
    ui: &mut egui::Ui,
    snapshot: &Option<Arc<SystemSnapshot>>,
    snapshot_at: Option<Instant>,
) {
    let Some(snapshot) = snapshot else { return };
    use crate::ui::three_walls::WallState;
    let wall = crate::ui::three_walls::evaluate(snapshot);
    let bottleneck = snapshot.cpu.as_ref().is_some_and(|c| c.single_thread_bottleneck());
    let (storage_low, storage_summary) =
        crate::modules::storage::model::low_space_alert(&snapshot.storage.volumes);
    let net_bad = matches!(
        snapshot.network.grade,
        crate::modules::network::model::ConnectionGrade::Offline
            | crate::modules::network::model::ConnectionGrade::PacketLoss
    );
    let (text, color) = match wall {
        WallState::MemoryWall => ("MEMORY WALL", colors::ACCENT_RED),
        _ if storage_low => ("STORAGE LOW", colors::ACCENT_RED),
        _ if net_bad => ("NO NETWORK", colors::ACCENT_RED),
        WallState::Elevated => ("HEALTH: ELEVATED", colors::ACCENT_AMBER),
        WallState::Unconfirmed => ("HEALTH: INIT", colors::TEXT_SECONDARY),
        WallState::Optimal if bottleneck => ("BOTTLENECK", colors::ACCENT_AMBER),
        WallState::Optimal => ("HEALTH: NOMINAL", colors::EMERALD),
    };
    let response = pill_badge(ui, text, color);
    if response.hovered() {
        let mut tooltip = snapshot.memory.as_ref().map_or_else(
            || "Awaiting memory telemetry".to_owned(),
            |m| {
                let cpu = snapshot.cpu.as_ref().map_or(0.0, |c| c.total_pct);
                let cpu = if cpu.is_finite() { cpu.clamp(0.0, 100.0) } else { 0.0 };
                let hot = snapshot.cpu.as_ref().map_or(0.0, |c| c.hottest_core_pct);
                let hot = if hot.is_finite() { hot.clamp(0.0, 100.0) } else { 0.0 };
                format!(
                    "Three Walls: {}\nRAM: {:.1}% Commit: {:.1}%\nCPU: {:.1}% Hottest: {:.1}%",
                    wall.label(),
                    m.ram_usage_percent(),
                    m.commit_charge_pct(),
                    cpu,
                    hot
                )
            },
        );
        if storage_low && !storage_summary.is_empty() {
            tooltip.push('\n');
            tooltip.push_str(&storage_summary);
        }
        // Snapshot age is its own truth: GPU/PDH staleness is reported separately.
        tooltip.push('\n');
        tooltip.push_str("Snapshot age: ");
        tooltip.push_str(&crate::ui::snapshot_age::snapshot_age_text(Instant::now(), snapshot_at));
        response.on_hover_text(tooltip);
    }
}

#[cfg(test)]
mod tests {
    use super::self_ram_mb;

    #[test]
    fn self_ram_sample_is_honest_about_missing_values() {
        assert_eq!(self_ram_mb(Some(42.5)), Some(42.5));
        assert_eq!(self_ram_mb(None), None, "no fresh sample must not replay an old one");
        assert_eq!(self_ram_mb(Some(f32::NAN)), None);
        assert_eq!(self_ram_mb(Some(f32::INFINITY)), None);
        assert_eq!(self_ram_mb(Some(0.0)), None);
        assert_eq!(self_ram_mb(Some(-1.0)), None);
        assert_eq!(self_ram_mb(Some(1_000_000.0)), None);
    }
}
