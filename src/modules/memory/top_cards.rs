//! Memory KPI tier: four NAHLIAD-style cards derived only from real counters.
use crate::app_persist::MIN_WINDOW_WIDTH;
use crate::modules::memory::formatters::format_bytes;
use crate::modules::memory::history::MemoryHistory;
use crate::modules::memory::model::MemorySnapshot;
use crate::theme::{card_frame, colors, load_color};
use crate::ui::primitives::status_chip;
use eframe::egui;

const GIB: f64 = 1_073_741_824.0;
const TOP_CARDS_SIDEBAR_OFFSET: f32 = 40.0;
const FOUR_ACROSS_MIN_W: f32 = 900.0;

/// Four-card KPI tier. Two-by-two when the cockpit is narrow.
pub fn render_memory_top_cards(ui: &mut egui::Ui, m: &MemorySnapshot, _h: &MemoryHistory) {
    let avail = ui.available_width();
    if avail < FOUR_ACROSS_MIN_W.max(MIN_WINDOW_WIDTH - TOP_CARDS_SIDEBAR_OFFSET) {
        ui.columns(2, |c| {
            card_in_use(&mut c[0], m);
            card_cache(&mut c[1], m);
        });
        ui.add_space(8.0);
        ui.columns(2, |c| {
            card_free(&mut c[0], m);
            card_commit(&mut c[1], m);
        });
    } else {
        ui.columns(4, |c| {
            card_in_use(&mut c[0], m);
            card_cache(&mut c[1], m);
            card_free(&mut c[2], m);
            card_commit(&mut c[3], m);
        });
    }
}

fn card_in_use(ui: &mut egui::Ui, m: &MemorySnapshot) {
    let p = percent(m.ram_used_bytes, m.ram_total_bytes);
    let color = p.map_or(colors::TEXT_MUTED, load_color);
    kpi_card(
        ui,
        "IN USE (RAM)",
        &format!("ACTIVE {}", percent_text(p)),
        color,
        &format!("{:.1}", m.ram_used_gib()),
        &format!("/ {:.1} GB", m.ram_total_gib()),
        "Physical RAM + working sets",
        color,
        "Physical memory currently in use across all processes.",
    );
}

fn card_cache(ui: &mut egui::Ui, m: &MemorySnapshot) {
    let p = percent(m.ram_cached_bytes(), m.ram_total_bytes);
    let color = colors::ACCENT_PURPLE;
    kpi_card(
        ui,
        "SYSTEM CACHE",
        &format!("CACHE {}", percent_text(p)),
        color,
        &format!("{:.1}", m.ram_cached_gib()),
        "GB Cached",
        "File cache; may differ from standby",
        color,
        cached_memory_tooltip(),
    );
}

fn card_free(ui: &mut egui::Ui, m: &MemorySnapshot) {
    let p = percent(m.ram_free_bytes, m.ram_total_bytes);
    let color = colors::EMERALD;
    let subtitle = format!("Free pages: {:.1} GB", m.ram_free_bytes as f64 / GIB);
    kpi_card(
        ui,
        "FREE HARDWARE RAM",
        &format!("FREE {}", percent_text(p)),
        color,
        &format!("{:.1}", m.ram_available_gib()),
        "GB Available",
        &subtitle,
        color,
        "Available = free pages + reclaimable cache. Free is strictly unallocated.",
    );
}

fn card_commit(ui: &mut egui::Ui, m: &MemorySnapshot) {
    let p = m.commit_metrics_available().then(|| m.commit_usage_percent());
    let swap = percent(m.swap_used_bytes, m.swap_total_bytes);
    let color = p.map_or(colors::TEXT_MUTED, load_color);
    let value = if m.commit_metrics_available() {
        format!("{:.1}", m.commit_total_gib())
    } else {
        "--".to_owned()
    };
    let unit = if m.commit_metrics_available() {
        format!("/ {:.1} GB", m.commit_limit_gib())
    } else {
        "--".to_owned()
    };
    let subtitle = if m.commit_metrics_available() {
        "Virtual commit (RAM + pagefile)"
    } else {
        "Kernel commit counters unavailable"
    };
    kpi_card(
        ui,
        "COMMIT & PAGING",
        &format!("SWAP {}", percent_text(swap)),
        colors::ACCENT_AMBER,
        &value,
        &unit,
        subtitle,
        color,
        "Commit Charge is virtual memory; the badge shows pagefile usage.",
    );
}

#[allow(clippy::too_many_arguments)]
fn kpi_card(
    ui: &mut egui::Ui,
    title: &str,
    badge: &str,
    badge_color: egui::Color32,
    value: &str,
    unit: &str,
    subtitle: &str,
    accent: egui::Color32,
    hover: &str,
) {
    let resp = card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(title)
                        .monospace()
                        .size(9.5)
                        .strong()
                        .color(colors::TEXT_SECONDARY),
                )
                .wrap(false),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                status_chip(ui, badge, badge_color);
            });
        });
        ui.add_space(7.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(value).monospace().size(25.0).strong().color(accent));
            if !unit.is_empty() {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(unit)
                            .monospace()
                            .size(10.5)
                            .color(colors::TEXT_SECONDARY),
                    )
                    .wrap(false),
                );
            }
        });
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new(subtitle)
                    .font(egui::FontId::proportional(10.0))
                    .color(colors::TEXT_SECONDARY),
            )
            .wrap(false)
            .truncate(true),
        );
    });
    resp.response.on_hover_text(hover);
}

fn percent(part: u64, total: u64) -> Option<f32> {
    if total == 0 {
        None
    } else {
        Some(((part as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32)
    }
}

fn percent_text(p: Option<f32>) -> String {
    p.map_or_else(|| "--".to_owned(), |p| format!("{p:.1}%"))
}

pub(crate) fn cached_memory_tooltip() -> &'static str {
    "OS file cache (SystemCache) -- may differ from Task Manager"
}

/// Commit / Kernel Pools / Available Commit readouts; gaps when K32 metrics failed.
pub(crate) fn commit_metrics_texts(m: &MemorySnapshot) -> (String, String, String) {
    if !m.kernel_metrics_valid {
        return ("--".to_owned(), "--".to_owned(), "--".to_owned());
    }
    (
        format!("{:.2} / {:.2} GB", m.commit_total_gib(), m.commit_limit_gib()),
        format!(
            "{:.2} GB ({:.0}/{:.0}M)",
            m.kernel_total_mib() / 1024.0,
            m.kernel_paged_mib(),
            m.kernel_nonpaged_mib()
        ),
        format_bytes(m.commit_limit_bytes.saturating_sub(m.commit_total_bytes)),
    )
}

/// Process/thread/handle counts; dashes when the kernel counters were unreadable.
pub(crate) fn system_counts_text(m: &MemorySnapshot) -> String {
    let prefix = "OS Activity";
    if !m.kernel_metrics_valid {
        return format!("{prefix}: -- processes | -- threads | -- handles");
    }
    format!(
        "{prefix}: {}",
        crate::modules::memory::formatters::os_activity(
            m.system_processes,
            m.system_threads,
            m.system_handles,
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_memory_tooltip_text() {
        assert_eq!(
            cached_memory_tooltip(),
            "OS file cache (SystemCache) -- may differ from Task Manager"
        );
    }

    #[test]
    fn invalid_kernel_metrics_render_dashes_not_zeros() {
        let mut m = MemorySnapshot {
            commit_total_bytes: 4 << 30,
            commit_limit_bytes: 8 << 30,
            system_processes: 200,
            ..Default::default()
        };
        let (commit, pools, avail) = commit_metrics_texts(&m);
        assert_eq!((commit.as_str(), pools.as_str(), avail.as_str()), ("--", "--", "--"));
        assert_eq!(system_counts_text(&m), "OS Activity: -- processes | -- threads | -- handles");
        m.kernel_metrics_valid = true;
        let (commit, pools, avail) = commit_metrics_texts(&m);
        assert!(commit.ends_with("GB") && pools.contains("GB") && avail.ends_with("GB"));
        assert_eq!(system_counts_text(&m), "OS Activity: 200 processes | 0 threads | 0 handles");
    }

    #[test]
    fn percent_is_missing_without_a_total() {
        assert_eq!(percent(1, 0), None);
        assert_eq!(percent_text(None), "--");
        assert_eq!(percent_text(Some(45.52)), "45.5%");
        assert_eq!(percent(1, 4), Some(25.0));
    }
}
