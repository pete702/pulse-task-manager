//! Physical-memory composition strip: active, cache and free in one bar.
use crate::modules::memory::model::MemorySnapshot;
use crate::theme::{card_frame, colors, load_color};
use eframe::egui;

const GIB: f64 = 1_073_741_824.0;
const MIB: f64 = 1_048_576.0;

/// One bar segment: name, bytes and color. Segments never overlap.
pub(crate) fn composition_segments(m: &MemorySnapshot) -> [(&'static str, f64, egui::Color32); 3] {
    let (used, cache, free) = m.ram_breakdown_bytes();
    let total = m.ram_total_bytes as f64;
    let used_color =
        if total > 0.0 { load_color((used / total * 100.0) as f32) } else { colors::TEXT_MUTED };
    [
        ("Active WS", used, used_color),
        ("System Cache", cache, colors::ACCENT_PURPLE),
        ("Free", free, colors::BORDER),
    ]
}

pub fn render_memory_composition(ui: &mut egui::Ui, m: &MemorySnapshot) {
    let total = m.ram_total_bytes as f64;
    let segments = composition_segments(m);
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("PHYSICAL MEMORY COMPOSITION")
                    .monospace()
                    .size(9.5)
                    .strong()
                    .color(colors::TEXT_SECONDARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let installed = if total > 0.0 {
                    format!("{:.0} MB INSTALLED", total / MIB)
                } else {
                    "-- INSTALLED".to_owned()
                };
                ui.label(
                    egui::RichText::new(installed).monospace().size(9.5).color(colors::TEXT_MUTED),
                );
            });
        });
        ui.add_space(6.0);
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(80.0), 14.0),
            egui::Sense::hover(),
        );
        response.on_hover_text("Physical RAM split; the parts never overlap.");
        ui.painter().rect_filled(rect, egui::Rounding::same(3.0), colors::BG_WINDOW);
        if total > 0.0 {
            let mut x = rect.left();
            for (_, bytes, color) in segments {
                let w = rect.width() * (bytes / total).clamp(0.0, 1.0) as f32;
                if w > 0.0 {
                    let seg = egui::Rect::from_min_size(
                        egui::pos2(x, rect.top()),
                        egui::vec2(w, rect.height()),
                    );
                    ui.painter().rect_filled(seg, egui::Rounding::same(2.0), color);
                }
                x += w;
            }
        }
        ui.painter().rect_stroke(
            rect,
            egui::Rounding::same(3.0),
            egui::Stroke::new(1.0_f32, colors::BORDER),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (name, bytes, color) in segments {
                legend_item(ui, color, &format!("{name}: {:.1} GB", bytes / GIB));
            }
        });
    });
}

fn legend_item(ui: &mut egui::Ui, color: egui::Color32, text: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.0, color);
    ui.label(egui::RichText::new(text).monospace().size(9.5).color(colors::TEXT_SECONDARY));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composition_segments_fill_the_physical_total() {
        let m = MemorySnapshot {
            ram_total_bytes: 16 << 30,
            ram_used_bytes: 7 << 30,
            ram_available_bytes: 9 << 30,
            ram_cached_bytes_override: 6 << 30,
            kernel_metrics_valid: true,
            ..Default::default()
        };
        let segs = composition_segments(&m);
        let sum: f64 = segs.iter().map(|(_, b, _)| *b).sum();
        assert!((sum - (16_u64 << 30) as f64).abs() < 1.0);
        assert_eq!(segs[0].0, "Active WS");
        assert_eq!(segs[1].0, "System Cache");
        assert_eq!(segs[2].0, "Free");
    }
}
