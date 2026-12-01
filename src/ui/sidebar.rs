//! Informative 2-row telemetry sidebar cards for PULSE.
use crate::app_tabs::ActiveTab;
use crate::core::SystemSnapshot;
use crate::modules::cpu::history::CpuHistory;
use crate::modules::memory::history::MemoryHistory;
use crate::theme::colors;
use crate::ui::icons::{self, Icon};
use crate::ui::primitives::draw_sparkline;
use crate::ui::sidebar_badges::{draw_system_badge, draw_tab_badge};
use crate::ui::telemetry_sparks::{self, SparkKind};
use eframe::egui;
use std::sync::{Arc, Mutex};

static STORAGE_LATCH: Mutex<(u64, bool)> = Mutex::new((0, false));
static NETWORK_LATCH: Mutex<(u64, bool)> = Mutex::new((0, false));

pub type SidebarSeries = [Arc<[Option<f32>]>; 6];

/// Percentages use 0..100; rate rows anchor at 0 so a small change cannot zoom.
fn series_bounds(samples: &[Option<f32>], percent: bool) -> (f32, f32) {
    if percent {
        return (0.0, 100.0);
    }
    let peak = samples.iter().flatten().copied().filter(|v| v.is_finite()).fold(0.0_f32, f32::max);
    (0.0, peak.max(1.0))
}

/// Reads the shared 1 Hz spark cache. Nothing is pushed here: rendering never
/// mutates telemetry cadence.
pub fn collect_series(
    cpu: &CpuHistory,
    mem: &MemoryHistory,
    storage: &mut crate::modules::storage::history::StorageHistory,
    network: &mut crate::modules::network::history::NetworkHistory,
    snap: Option<&SystemSnapshot>,
) -> SidebarSeries {
    let snapshot_id = snap.and_then(|s| s.memory.as_ref()).map_or(0, |m| m.snapshot_id);
    telemetry_sparks::refresh(snapshot_id, cpu, mem, storage, network);
    [
        Arc::from([]),
        telemetry_sparks::get(SparkKind::MemoryRam),
        telemetry_sparks::get(SparkKind::CpuTotal),
        telemetry_sparks::get(SparkKind::StorageRw),
        telemetry_sparks::get(SparkKind::NetworkRw),
        telemetry_sparks::get(SparkKind::GpuEngine),
    ]
}

fn next_tab(tab: ActiveTab) -> ActiveTab {
    let tabs = ActiveTab::all_ordered();
    let idx = tabs.iter().position(|t| *t == tab).unwrap_or(0);
    tabs[(idx + 1) % tabs.len()]
}

fn tab_icon(tab: ActiveTab) -> Icon {
    match tab {
        ActiveTab::Processes => Icon::List,
        ActiveTab::Memory => Icon::Memory,
        ActiveTab::Cpu => Icon::Cpu,
        ActiveTab::Storage => Icon::Disk,
        ActiveTab::Network => Icon::Network,
        ActiveTab::System => Icon::Gpu,
    }
}

fn prev_tab(tab: ActiveTab) -> ActiveTab {
    let tabs = ActiveTab::all_ordered();
    let idx = tabs.iter().position(|t| *t == tab).unwrap_or(0);
    tabs[(idx + tabs.len() - 1) % tabs.len()]
}

fn context_line(tab: ActiveTab, snap: Option<&SystemSnapshot>) -> String {
    let Some(snap) = snap else { return "Awaiting telemetry".to_owned() };
    match tab {
        ActiveTab::Processes => {
            let top = snap.cpu.as_ref().and_then(|c| {
                c.raw_processes.iter().max_by(|a, b| a.cpu_usage.total_cmp(&b.cpu_usage))
            });
            let name: String =
                top.map_or_else(|| "--".to_owned(), |p| p.name.chars().take(18).collect());
            format!("Top: {name}")
        }
        ActiveTab::Memory => match &snap.memory {
            Some(m) => format!("{:.1} / {:.1} GiB", m.ram_used_gib(), m.ram_total_gib()),
            None => "-- GiB".to_owned(),
        },
        ActiveTab::Cpu => {
            let peak = snap.cpu.as_ref().map_or(0.0, |c| c.hottest_core_pct);
            format!("Peak: {:.0}%", if peak.is_finite() { peak } else { 0.0 })
        }
        ActiveTab::Storage => {
            format!("R/W: {:.1} MB/s", snap.storage.read_mb_s + snap.storage.write_mb_s)
        }
        ActiveTab::Network => match snap.network.ping_ms {
            Some(ms) => format!("Ping: {:.0} ms", ms),
            None => "Ping: -- ms".to_owned(),
        },
        ActiveTab::System => crate::ui::system_gpu_tab::system_gpu_chart::gpu_context().to_string(),
    }
}

/// Cuts at the last whitespace so the context line never ends mid-word.
fn fit_words(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let cut = max_chars.saturating_sub(3);
    let mut out: String = text.chars().take(cut).collect();
    if let Some(pos) = out.rfind(' ') {
        out.truncate(pos);
    }
    out.push_str("...");
    out
}

pub fn render_sidebar(
    ui: &mut egui::Ui,
    active_tab: &mut ActiveTab,
    latest_snapshot: &Option<Arc<SystemSnapshot>>,
    series: &SidebarSeries,
) {
    ui.vertical(|ui| {
        ui.add_space(8.0);
        let (up, down, confirm) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::Enter),
            )
        });
        let tabs = ActiveTab::all_ordered();
        let mut row_ids: Vec<(ActiveTab, egui::Id)> = Vec::new();
        let mut pending_focus: Option<ActiveTab> = None;
        for (idx, &tab) in tabs.iter().enumerate() {
            let is_active = *active_tab == tab;
            let text_col = if is_active { colors::TEXT_PRIMARY } else { colors::TEXT_SECONDARY };
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(0.0), 68.0),
                egui::Sense::click(),
            );
            let response =
                response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tab.label());
            let hovered = !is_active && response.hovered();
            let fill = if is_active {
                colors::ACTIVE
            } else if hovered {
                colors::HOVER
            } else {
                colors::BG_CARD
            };
            let accent = colors::BORDER;
            let rounding = egui::Rounding::same(colors::CARD_RADIUS);
            let painter = ui.painter();
            painter.rect_filled(rect, rounding, fill);
            painter.rect_stroke(rect, rounding, egui::Stroke::new(1.0_f32, accent));
            if is_active {
                let bar = egui::Rect::from_min_max(
                    rect.left_top(),
                    egui::pos2(rect.left() + 2.0, rect.bottom()),
                );
                painter.rect_filled(bar, rounding, colors::ACCENT_CYAN.gamma_multiply(0.75));
            }
            let row1 = egui::Rect::from_min_max(
                rect.left_top(),
                egui::pos2(rect.right(), rect.top() + 24.0),
            );
            let text_rect = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 12.0, rect.top() + 50.0),
                egui::pos2(rect.right() - 12.0, rect.bottom()),
            );
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(rect.left() + 18.0, row1.center().y),
                egui::vec2(13.0, 13.0),
            );
            icons::paint(painter, icon_rect, tab_icon(tab), text_col, 1.25);
            painter.text(
                egui::pos2(rect.left() + 30.0, row1.center().y),
                egui::Align2::LEFT_CENTER,
                format!("{:02} {}", idx, tab.short_label()),
                egui::FontId::proportional(13.0),
                text_col,
            );
            if tab == ActiveTab::System {
                draw_system_badge(ui, row1);
            } else if let Some(ref snap) = latest_snapshot {
                draw_tab_badge(ui, row1, tab, snap, &STORAGE_LATCH, &NETWORK_LATCH);
            }
            let spark = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 10.0, rect.top() + 30.0),
                egui::pos2(rect.right() - 10.0, rect.top() + 48.0),
            );
            let spark_color = if is_active { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
            if tab != ActiveTab::Processes {
                let samples: &[Option<f32>] = series.get(idx).map_or(&[][..], |v| &v[..]);
                let percent = matches!(tab, ActiveTab::Memory | ActiveTab::Cpu | ActiveTab::System);
                let (min, max) = series_bounds(samples, percent);
                draw_sparkline(ui, spark, samples, spark_color, min, max);
                if tab == ActiveTab::System && !samples.iter().flatten().any(|v| v.is_finite()) {
                    ui.painter().text(
                        spark.center(),
                        egui::Align2::CENTER_CENTER,
                        "--",
                        egui::FontId::monospace(10.0),
                        spark_color,
                    );
                }
            }
            let clipped = painter.with_clip_rect(text_rect);
            let max_chars = ((text_rect.width() / 5.6).floor() as usize).max(8);
            let line = fit_words(&context_line(tab, latest_snapshot.as_deref()), max_chars);
            clipped.text(
                egui::pos2(rect.left() + 12.0, text_rect.center().y),
                egui::Align2::LEFT_CENTER,
                line,
                egui::FontId::proportional(10.5),
                colors::TEXT_MUTED,
            );
            row_ids.push((tab, response.id));
            if response.clicked() {
                *active_tab = tab;
            }
            if response.has_focus() {
                if confirm {
                    *active_tab = tab;
                } else if down {
                    let nt = next_tab(tab);
                    *active_tab = nt;
                    pending_focus = Some(nt);
                } else if up {
                    let pt = prev_tab(tab);
                    *active_tab = pt;
                    pending_focus = Some(pt);
                }
            }
            if pending_focus == Some(tab) {
                response.request_focus();
            }
            ui.add_space(5.0);
        }
        if let Some(target) = pending_focus {
            if let Some((_, id)) = row_ids.iter().find(|(t, _)| *t == target) {
                ui.memory_mut(|m| m.request_focus(*id));
            }
        }
        ui.add_space(6.0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_line_cuts_at_a_word_boundary() {
        assert_eq!(fit_words("Top: OpenCode.exe", 40), "Top: OpenCode.exe");
        let cut = fit_words("Top: VeryLongProcessName.exe", 16);
        assert!(cut.ends_with("..."), "got {cut}");
        assert!(!cut.trim_end_matches('.').ends_with(' '), "no dangling space");
        assert!(cut.chars().count() <= 16);
    }

    #[test]
    fn spark_bounds_anchor_at_zero_and_preserve_gaps() {
        assert_eq!(series_bounds(&[None, Some(1.0), None, Some(3.0)], false), (0.0, 3.0));
        assert_eq!(series_bounds(&[None, Some(1.0)], false), (0.0, 1.0));
        assert_eq!(series_bounds(&[], false), (0.0, 1.0));
        assert_eq!(series_bounds(&[Some(1.0), Some(99.0)], true), (0.0, 100.0));
    }
}
