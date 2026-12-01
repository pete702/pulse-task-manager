//! CPU Total Processor Load card.

use crate::modules::cpu::model::CpuSnapshot;
use crate::theme::{card_frame, colors};
use crate::ui::primitives::{cyber_accent, draw_cyber_corner_brackets};
use eframe::egui;

/// Live clock readout: a failed live query must never pose as a live value.
fn live_clock_text(live_valid: bool, mhz: u64) -> String {
    if live_valid {
        format!("{:.2} GHz", mhz as f64 / 1000.0)
    } else {
        "Base fallback".to_owned()
    }
}

/// Renders the Total Processor Load card.
pub fn render_total_load_card(ui: &mut egui::Ui, cpu: &CpuSnapshot) {
    let total_pct = cpu.total_pct;
    let resp = card_frame().show(ui, |ui| {
        ui.vertical(|ui| {
            // Header: title on its own line, brand below with ellipsis so long
            // Xeon strings never collide with the title on narrow windows.
            ui.add(
                egui::Label::new(
                    egui::RichText::new("Total Processor Load")
                        .font(egui::FontId::proportional(13.5))
                        .color(colors::TEXT_PRIMARY),
                )
                .wrap(false),
            );
            if !cpu.brand.is_empty() {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(cpu.brand.as_ref())
                            .font(egui::FontId::proportional(10.0))
                            .color(colors::TEXT_SECONDARY),
                    )
                    .wrap(false)
                    .truncate(true),
                );
            }
            ui.add_space(6.0);

            // Primary metric: Total CPU % + precision bar
            let total_pct = cpu.total_pct;
            let color = crate::theme::load_color(total_pct);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{total_pct:.1}%"))
                        .monospace()
                        .size(28.0)
                        .color(color),
                );
            });
            ui.add_space(4.0);

            // Precision bar (smooth continuous)
            let bar_w = ui.available_width().max(80.0);
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(bar_w, 16.0), egui::Sense::hover());
            resp.on_hover_text("Total system CPU utilization across all logical threads. 100% = all threads saturated.");
            super::top_cards::draw_precision_bar_with_threshold(
                ui,
                rect,
                total_pct / 100.0,
                0.85,
            );
            ui.add_space(8.0);

            // Bottom row: 3 mini-tiles via Grid with no-wrap labels
            egui::Grid::new("cpu_total_grid")
                .num_columns(3)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    // LIVE CLOCK
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("Live Clock")
                                    .font(egui::FontId::proportional(11.0))
                                    .color(colors::TEXT_SECONDARY),
                            )
                            .wrap(false),
                        );
                        let live_text = live_clock_text(cpu.live_clock_valid, cpu.frequency_mhz);
                        let live_tip = if cpu.live_clock_valid {
                            format!("{} MHz (live)", cpu.frequency_mhz)
                        } else {
                            format!("{} MHz base clock (live query unavailable)", cpu.frequency_mhz)
                        };
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(live_text)
                                    .monospace()
                                    .size(12.0)
                                    .color(colors::ACCENT_CYAN),
                            )
                            .wrap(false),
                        )
                        .on_hover_text(live_tip);
                    });
                    // BASE CLOCK
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("Base Clock")
                                    .font(egui::FontId::proportional(11.0))
                                    .color(colors::TEXT_SECONDARY),
                            )
                            .wrap(false),
                        );
                        let base_ghz = cpu.base_mhz as f64 / 1000.0;
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("{base_ghz:.2} GHz"))
                                    .monospace()
                                    .size(12.0)
                                    .color(colors::TEXT_PRIMARY),
                            )
                            .wrap(false),
                        )
                        .on_hover_text(format!("{} MHz (base)", cpu.base_mhz));
                    });
                    // LOGICAL CORES / PROCS
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("Logical Cores / Procs")
                                    .font(egui::FontId::proportional(11.0))
                                    .color(colors::TEXT_SECONDARY),
                            )
                            .wrap(false),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "{} / {}",
                                    cpu.logical_cores, cpu.process_count
                                ))
                                .monospace()
                                .size(12.0)
                                .color(colors::TEXT_PRIMARY),
                            )
                            .wrap(false),
                        )
                        .on_hover_text(format!(
                            "{} logical cores / {} processes",
                            cpu.logical_cores, cpu.process_count
                        ));
                    });
                    ui.end_row();
                });
        });
    });
    draw_cyber_corner_brackets(ui, resp.response.rect, cyber_accent(total_pct));
}

#[cfg(test)]
mod tests {
    use super::live_clock_text;

    #[test]
    fn live_clock_fallback_is_labelled_honestly() {
        assert_eq!(live_clock_text(true, 4850), "4.85 GHz");
        assert_eq!(live_clock_text(false, 3600), "Base fallback");
    }
}
