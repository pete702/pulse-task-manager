//! Bottom status bar for PULSE, built from Obsidian Cyan rounded pills.

use crate::core::persist;
use crate::core::SystemSnapshot;
use crate::platform::locale::os_locale_short;
use crate::theme::colors;
use crate::theme::typography::TextRole;
use crate::ui::primitives::{pill_badge_tight, pill_button};
use eframe::egui;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

const CPU_ALERT_TIER_PCT: f32 = crate::theme::LOAD_WARN_PCT;

type TextCache = (HashMap<(u8, u64), Arc<str>>, VecDeque<(u8, u64)>);
static TEXT_CACHE: OnceLock<Mutex<TextCache>> = OnceLock::new();

/// Bounded string cache: idle frames reuse the previous formatted line.
fn cached_text(kind: u8, key: u64, make: impl FnOnce() -> String) -> Arc<str> {
    let k = (kind, key);
    {
        let cache = TEXT_CACHE.get_or_init(|| Mutex::new((HashMap::new(), VecDeque::new())));
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(value) = guard.0.get(&k) {
            return Arc::clone(value);
        }
    }
    let value: Arc<str> = Arc::from(make());
    let cache = TEXT_CACHE.get_or_init(|| Mutex::new((HashMap::new(), VecDeque::new())));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if guard.0.len() >= 128 {
        if let Some(old) = guard.1.pop_front() {
            guard.0.remove(&old);
        }
    }
    guard.0.insert(k, Arc::clone(&value));
    guard.1.push_back(k);
    value
}

fn cached_status(active_processes: u32) -> Arc<str> {
    cached_text(1, active_processes as u64, || {
        format!(
            "PULSE v{}  |  User-Mode Telemetry  |  Active Processes: {}",
            env!("CARGO_PKG_VERSION"),
            active_processes
        )
    })
}

fn cached_diag(pulse_ram_mb: Option<f32>, last_ui_ms: f32) -> Arc<str> {
    let ram = pulse_ram_mb.filter(|v| v.is_finite()).map(|v| v.max(0.0));
    let ui_ms = if last_ui_ms.is_finite() { last_ui_ms.max(0.0) } else { 0.0 };
    // Pack both values into one key without collision: the text shows 0.01 ms precision,
    // so the slot must match it exactly, and RAM keeps the high 32 bits.
    let ui_slot = (ui_ms * 100.0).round().min(u32::MAX as f32) as u32 as u64;
    let key = match ram {
        Some(v) => ((v * 10.0).round().max(0.0) as u64).min(u32::MAX as u64) << 32 | ui_slot,
        None => (1u64 << 63) | ui_slot,
    };
    cached_text(3, key, || {
        let ram_text = match ram {
            Some(v) => format!("{v:.1} MB"),
            None => "--".to_owned(),
        };
        format!("PULSE: {ram_text} | UI: {ui_ms:.2} ms | OS: {}", os_locale_short())
    })
}

fn cached_jitter(jitter_ms: u32) -> Arc<str> {
    cached_text(4, jitter_ms as u64, || format!("OS Jitter: {jitter_ms} ms"))
}

fn cached_drops(dropped: u64) -> Arc<str> {
    cached_text(
        5,
        dropped,
        || {
            if dropped > 0 {
                format!("Drops: {dropped}")
            } else {
                String::new()
            }
        },
    )
}

fn measure_text(ui: &egui::Ui, text: &str, font: egui::FontId) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER).size().x
}

fn badge_width(ui: &egui::Ui, text: &str) -> f32 {
    measure_text(ui, text, TextRole::LabelSm.font()) + 12.0
}

fn number_width(ui: &egui::Ui, text: &str) -> f32 {
    measure_text(ui, text, egui::FontId::monospace(10.5)) + 10.0
}

fn button_width(ui: &egui::Ui, text: &str) -> f32 {
    measure_text(ui, text, TextRole::LabelMd.font()) + ui.spacing().button_padding.x * 2.0 + 8.0
}

fn mode_badge(snap: &SystemSnapshot) -> (&'static str, egui::Color32) {
    if let Some(ref mem) = snap.memory {
        if mem.has_heavy_process {
            ("MODE: GAMING / HEAVY APP", colors::ACCENT_RED)
        } else if mem.ram_usage_percent() >= 75.0 {
            ("MODE: WORKSTATION LOAD", colors::ACCENT_AMBER)
        } else {
            ("MODE: DESKTOP IDLE", colors::ACCENT_CYAN)
        }
    } else {
        ("MODE: DESKTOP IDLE", colors::ACCENT_CYAN)
    }
}

/// Numeric pill uses JetBrains Mono; text pills stay in Inter.
fn pill_number(ui: &mut egui::Ui, text: &str, fg: egui::Color32) -> egui::Response {
    egui::Frame::none()
        .fill(colors::BG_CARD)
        .stroke(egui::Stroke::NONE)
        .rounding(egui::Rounding::same(5.0))
        .inner_margin(egui::Margin::symmetric(5.0, 1.0))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(text).font(egui::FontId::monospace(10.5)).color(fg),
                )
                .wrap(false),
            );
        })
        .response
}

fn receipt_tip() -> &'static Mutex<Option<(String, f64)>> {
    static TIP: OnceLock<Mutex<Option<(String, f64)>>> = OnceLock::new();
    TIP.get_or_init(|| Mutex::new(None))
}

/// Fixed-position toast above the status bar: fades out after five seconds.
fn render_toast(ui: &egui::Ui, text: &str) {
    egui::Area::new("status_toast".into())
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-12.0, -34.0))
        .interactable(false)
        .show(ui.ctx(), |ui| {
            egui::Frame::none()
                .fill(colors::ELEVATED)
                .stroke(egui::Stroke::new(1.0_f32, colors::ACCENT_CYAN))
                .rounding(egui::Rounding::same(crate::theme::layout::RADIUS_DEFAULT))
                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.set_max_width(560.0);
                    ui.horizontal(|ui| {
                        let (dot, _) =
                            ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.0_f32, colors::ACCENT_CYAN);
                        ui.add_space(5.0);
                        let label = egui::Label::new(
                            egui::RichText::new(text)
                                .font(egui::FontId::monospace(10.5))
                                .color(colors::TEXT_PRIMARY),
                        )
                        .truncate(true);
                        ui.add(label).on_hover_text(text);
                    });
                });
        });
}

#[path = "status_bar_fit.rs"]
mod status_fit;
use self::status_fit::{fit_items, StatusItem, ITEM_GAP};

/// Renders the bottom status bar as a single row of rounded information pills.
pub fn render_status_bar(
    ui: &mut egui::Ui,
    active_processes: u32,
    snapshot: &Option<Arc<SystemSnapshot>>,
    last_ui_ms: f32,
    dropped_snapshots: u64,
) {
    let bar_w = ui.available_width().max(0.0);
    let mid = bar_w >= 1000.0;
    let roomy = bar_w >= 1150.0;
    let wide = bar_w >= 1480.0;
    let elevated = crate::platform::handle::is_app_elevated();
    let portable = persist::is_portable_mode();
    ui.spacing_mut().item_spacing = egui::vec2(ITEM_GAP, 0.0);

    let latest_verdict = crate::core::blackbox::latest_verdict();
    let holder = receipt_tip();
    let last = holder.lock().unwrap_or_else(|e| e.into_inner()).clone();

    let role = if elevated { "ADMIN" } else { "USER" };
    let mut wanted = vec![
        (StatusItem::Ready, badge_width(ui, "* READY")),
        (StatusItem::Role, badge_width(ui, role)),
    ];
    if portable {
        wanted.push((StatusItem::Portable, badge_width(ui, "PORTABLE")));
    }
    if !elevated {
        let label = if mid { "Restart as Admin" } else { "Admin" };
        wanted.push((StatusItem::AdminAction, button_width(ui, label)));
    }
    if crate::app_tray::admin_restart_failed() {
        wanted.push((StatusItem::AdminRestartFailed, badge_width(ui, "ADMIN RESTART FAILED")));
    }
    if crate::app_tray::tray_icon_failed() {
        wanted.push((StatusItem::TrayIconFailed, badge_width(ui, "TRAY ICON FAILED")));
    }
    if roomy {
        if let Some(ref verdict) = latest_verdict {
            wanted.push((StatusItem::Verdict, badge_width(ui, verdict)));
        }
    }
    wanted.push((StatusItem::LagReceipt, button_width(ui, "Lag-Receipt")));
    if wide {
        let text = cached_status(active_processes);
        wanted.push((StatusItem::Status, badge_width(ui, text.as_ref())));
    }
    if persist::config_write_failed() {
        wanted.push((StatusItem::ConfigWriteFailed, badge_width(ui, "CONFIG WRITE FAILED")));
    }
    if dropped_snapshots > 0 {
        let text = cached_drops(dropped_snapshots);
        wanted.push((StatusItem::Drops, number_width(ui, text.as_ref())));
    }
    if let Some(ref snap) = snapshot {
        if roomy {
            let text = cached_diag(snap.pulse_ram_mb, last_ui_ms);
            wanted.push((StatusItem::Diag, number_width(ui, text.as_ref())));
        }
        if mid {
            let (label, _) = mode_badge(snap);
            wanted.push((StatusItem::Mode, badge_width(ui, label)));
        }
        if snap.cpu.as_ref().is_some_and(|cpu| {
            cpu.total_pct >= CPU_ALERT_TIER_PCT || cpu.single_thread_bottleneck()
        }) {
            wanted.push((StatusItem::CpuAlert, badge_width(ui, "CPU ALERT")));
        }
        if roomy && snap.os_scheduler_jitter_ms > 0 {
            let text = cached_jitter(snap.os_scheduler_jitter_ms);
            wanted.push((StatusItem::Jitter, number_width(ui, text.as_ref())));
        }
    }
    let visible = fit_items(bar_w, &wanted);
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        for item in visible {
            match item {
                StatusItem::Ready => {
                    pill_badge_tight(ui, "* READY", colors::ACCENT_CYAN);
                }
                StatusItem::Role => {
                    let (badge, color) = if elevated {
                        ("ADMIN", colors::ACCENT_CYAN)
                    } else {
                        ("USER", colors::ACCENT_AMBER)
                    };
                    pill_badge_tight(ui, badge, color);
                }
                StatusItem::Portable => {
                    pill_badge_tight(ui, "PORTABLE", colors::ACCENT_CYAN);
                }
                StatusItem::AdminAction => {
                    let label = if mid { "Restart as Admin" } else { "Admin" };
                    if pill_button(ui, label).clicked()
                        && crate::platform::instance::restart_as_admin(portable)
                    {
                        crate::app_tray::set_allow_real_close(true);
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                StatusItem::AdminRestartFailed => {
                    pill_badge_tight(ui, "ADMIN RESTART FAILED", colors::ACCENT_RED);
                }
                StatusItem::TrayIconFailed => {
                    pill_badge_tight(ui, "TRAY ICON FAILED", colors::ACCENT_AMBER)
                        .on_hover_text("Tray icon could not be added after one retry");
                }
                StatusItem::Verdict => {
                    if let Some(ref verdict) = latest_verdict {
                        pill_badge_tight(ui, verdict.as_str(), colors::ACCENT_AMBER)
                            .on_hover_text("Latest stutter verdict (last 60 s)");
                    }
                }
                StatusItem::LagReceipt => {
                    let hint = last
                        .as_ref()
                        .map(|(msg, _)| msg.clone())
                        .or_else(|| latest_verdict.clone())
                        .unwrap_or_else(|| "Export last 60 seconds of blackbox samples".to_owned());
                    if pill_button(ui, "Lag-Receipt").on_hover_text(hint).clicked() {
                        let msg = match crate::core::blackbox::export_lag_receipt() {
                            Ok(path) => format!("Exported: {}", path.display()),
                            Err(err) => format!("Export failed: {err}"),
                        };
                        let now = ui.input(|i| i.time);
                        *holder.lock().unwrap_or_else(|e| e.into_inner()) = Some((msg, now));
                    }
                }
                StatusItem::Status => {
                    pill_badge_tight(
                        ui,
                        cached_status(active_processes).as_ref(),
                        colors::TEXT_SECONDARY,
                    );
                }
                StatusItem::ConfigWriteFailed => {
                    pill_badge_tight(ui, "CONFIG WRITE FAILED", colors::ACCENT_RED);
                }
                StatusItem::Drops => {
                    pill_number(ui, cached_drops(dropped_snapshots).as_ref(), colors::ACCENT_AMBER)
                        .on_hover_text("Snapshots dropped because the channel was full");
                }
                StatusItem::Diag => {
                    if let Some(ref snap) = snapshot {
                        let diag = cached_diag(snap.pulse_ram_mb, last_ui_ms);
                        pill_number(ui, diag.as_ref(), colors::ACCENT_CYAN)
                            .on_hover_text("PULSE working set, UI frame time, and real OS locale");
                    }
                }
                StatusItem::Mode => {
                    if let Some(ref snap) = snapshot {
                        let (label, color) = mode_badge(snap);
                        pill_badge_tight(ui, label, color);
                    }
                }
                StatusItem::CpuAlert => {
                    pill_badge_tight(ui, "CPU ALERT", colors::ACCENT_RED);
                }
                StatusItem::Jitter => {
                    if let Some(ref snap) = snapshot {
                        pill_number(
                            ui,
                            cached_jitter(snap.os_scheduler_jitter_ms).as_ref(),
                            colors::TEXT_SECONDARY,
                        );
                    }
                }
            }
        }
    });
    if let Some((msg, at)) = last {
        let now = ui.input(|i| i.time);
        let age = now - at;
        if (0.0..5.0).contains(&age) {
            render_toast(ui, &msg);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
        } else if age >= 5.0 {
            *holder.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_drops_hides_when_zero() {
        assert_eq!(cached_drops(0).as_ref(), "");
        assert_eq!(cached_drops(5).as_ref(), "Drops: 5");
    }

    #[test]
    fn unknown_self_ram_renders_dashes() {
        let line = cached_diag(None, 1.5);
        assert!(line.contains("PULSE: -- |"), "got {line}");
        let known = cached_diag(Some(12.34), 1.5);
        assert!(known.contains("PULSE: 12.3 MB |"), "got {known}");
    }

    #[test]
    fn cached_diag_text_follows_display_precision() {
        let a = cached_diag(Some(50.0), 7.65);
        let b = cached_diag(Some(50.0), 12.34);
        assert!(a.contains("7.65 ms"), "got {a}");
        assert!(b.contains("12.34 ms"), "got {b}");
        assert_ne!(&*a, &*b, "values in the old coarse bucket must not share text");
    }

    #[test]
    fn cached_text_reuses_identical_entries() {
        let a = cached_text(9, 42, || "value".to_owned());
        let b = cached_text(9, 42, || "other".to_owned());
        assert_eq!(&*a, "value");
        assert_eq!(&*b, "value");
    }
}
