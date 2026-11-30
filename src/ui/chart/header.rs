//! Fixed-height chart header with window pills and an extra-controls slot.

use eframe::egui::{self, Color32};

use crate::modules::memory::model::ChartWindow;
use crate::theme::colors;
use crate::theme::typography::TextRole;
use crate::ui::chart::style::HEADER_H;
use crate::ui::chart::window::WINDOWS;
use crate::ui::pill::{state_button, ButtonKind};

/// One right-aligned header chip (GPU STALE, Storage scope, Network mode...).
pub struct HeaderChip {
    pub text: String,
    pub color: Color32,
}

/// Draws a single-line header. Returns true when the window selection changed.
pub fn draw_header(
    ui: &mut egui::Ui,
    title: &str,
    window: &mut ChartWindow,
    extra: &[HeaderChip],
) -> bool {
    let mut changed = false;
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width().max(1.0), HEADER_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(title)
                        .font(TextRole::LabelSm.font())
                        .color(colors::TEXT_SECONDARY),
                )
                .truncate(true),
            );
            ui.add_space(6.0);
            for w in WINDOWS {
                let kind = if *window == w { ButtonKind::Primary } else { ButtonKind::Secondary };
                if state_button(ui, w.label_en(), kind, true).clicked() {
                    *window = w;
                    changed = true;
                }
                ui.add_space(3.0);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for chip in extra.iter().rev() {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&chip.text)
                                .font(TextRole::LabelSm.font())
                                .color(chip.color),
                        )
                        .truncate(true),
                    );
                }
            });
        },
    );
    changed
}
