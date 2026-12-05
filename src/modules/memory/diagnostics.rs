//! Pool and cache diagnostics column next to the memory consumer table.
use crate::modules::memory::leak_detector;
use crate::modules::memory::model::MemorySnapshot;
use crate::modules::memory::top_cards::{commit_metrics_texts, system_counts_text};
use crate::theme::{card_frame, colors};
use crate::ui::primitives::status_chip;
use eframe::egui;

const MIB: f64 = 1_048_576.0;

pub(crate) fn diagnostics_status(m: &MemorySnapshot) -> (&'static str, egui::Color32) {
    if m.kernel_metrics_valid {
        ("STABLE", colors::EMERALD)
    } else {
        ("NO DATA", colors::TEXT_MUTED)
    }
}

pub(crate) fn pool_text(bytes: u64, valid: bool) -> String {
    if valid {
        format!("{:.0} MB", bytes as f64 / MIB)
    } else {
        "--".to_owned()
    }
}

pub fn render_memory_diagnostics(ui: &mut egui::Ui, m: &MemorySnapshot) {
    let (status, color) = diagnostics_status(m);
    let (commit_text, pools_text, avail_text) = commit_metrics_texts(m);
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("POOL & CACHE DIAGNOSTICS")
                    .monospace()
                    .size(9.5)
                    .strong()
                    .color(colors::TEXT_SECONDARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                status_chip(ui, status, color);
            });
        });
        ui.add_space(6.0);
        egui::Grid::new("memory_diag_grid").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
            tile(
                ui,
                "PAGED POOL",
                &pool_text(m.kernel_paged_bytes, m.kernel_metrics_valid),
                colors::ACCENT_CYAN,
                "Can be flushed to pagefile",
            );
            tile(
                ui,
                "NON-PAGED POOL",
                &pool_text(m.kernel_nonpaged_bytes, m.kernel_metrics_valid),
                colors::ACCENT_AMBER,
                "Resident physical RAM",
            );
            ui.end_row();
            tile(
                ui,
                "SYSTEM CACHE",
                &format!("{:.1} GB", m.ram_cached_gib()),
                colors::ACCENT_PURPLE,
                "File mapping and MFT cache",
            );
            tile(ui, "PAGING RATE", "--", colors::TEXT_MUTED, "Not queried");
            ui.end_row();
            tile(ui, "COMMIT / LIMIT", &commit_text, colors::ACCENT_PURPLE, "RAM + pagefile");
            tile(ui, "AVAILABLE COMMIT", &avail_text, colors::TEXT_PRIMARY, "Before OOM");
            ui.end_row();
        });
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(format!("TOTAL KERNEL POOLS: {pools_text}"))
                .monospace()
                .size(9.0)
                .color(colors::TEXT_MUTED),
        );
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        dimm_row(ui, "DIMM SLOT TOPOLOGY", "--");
        dimm_row(ui, "MEMORY SPEED", "--");
        dimm_row(ui, "VOLTAGE & TIMINGS", "--");
        ui.label(
            egui::RichText::new("SMBIOS memory modules are not queried.")
                .font(egui::FontId::proportional(9.5))
                .color(colors::TEXT_MUTED),
        );
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        let leak = leak_detector::get_top_leak();
        let (leak_text, leak_color) = match leak {
            Some((pid, mb_per_min)) => {
                (format!("Leak: {mb_per_min} MB/min (pid {pid})"), colors::ACCENT_RED)
            }
            None => ("Zero kernel pool leaks detected".to_owned(), colors::EMERALD),
        };
        ui.label(egui::RichText::new(leak_text).monospace().size(9.5).color(leak_color));
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(system_counts_text(m))
                .monospace()
                .size(9.0)
                .color(colors::TEXT_MUTED),
        );
    });
}

fn tile(ui: &mut egui::Ui, caption: &str, value: &str, color: egui::Color32, note: &str) {
    let resp = ui
        .vertical(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(caption)
                        .monospace()
                        .size(9.0)
                        .color(colors::TEXT_SECONDARY),
                )
                .wrap(false),
            );
            ui.add(
                egui::Label::new(
                    egui::RichText::new(value).monospace().size(13.0).strong().color(color),
                )
                .wrap(false),
            );
        })
        .response;
    resp.on_hover_text(note);
}

fn dimm_row(ui: &mut egui::Ui, caption: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(caption)
                .font(egui::FontId::proportional(9.5))
                .color(colors::TEXT_SECONDARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).monospace().size(10.0).color(colors::TEXT_PRIMARY));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_dash_when_kernel_counters_fail() {
        let m = MemorySnapshot::default();
        assert_eq!(diagnostics_status(&m).0, "NO DATA");
        assert_eq!(pool_text(4 << 20, false), "--");
        assert_eq!(pool_text(4 << 20, true), "4 MB");
        let mut ok = MemorySnapshot { kernel_metrics_valid: true, ..Default::default() };
        assert_eq!(diagnostics_status(&ok).0, "STABLE");
        ok.ram_cached_bytes_override = 2 << 30;
        assert!((ok.ram_cached_gib() - 2.0).abs() < f64::EPSILON);
    }
}
