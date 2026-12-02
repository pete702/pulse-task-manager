//! Dense four-card KPI strip for the Processes page.
use crate::modules::cpu::model::{CpuSnapshot, ProcessCpuItem};
use crate::theme::colors;
use crate::ui::grid;
use crate::ui::primitives::pill_badge;
use eframe::egui;

const CARD_H: f32 = 118.0;
const CARD_MIN_W: f32 = 230.0;
const CARD_GAP: f32 = 10.0;

struct Kpi {
    title: &'static str,
    badge: String,
    badge_color: egui::Color32,
    value: String,
    unit: &'static str,
    ratio: f32,
    bar_color: egui::Color32,
    left: String,
    right: String,
}

fn gib(bytes: u64) -> f32 {
    bytes as f32 / 1_073_741_824.0
}

fn build_kpis(cpu: &CpuSnapshot, rows: &[ProcessCpuItem]) -> [Kpi; 4] {
    let active = cpu.process_count.max(rows.len());
    let total_io: f32 = rows.iter().map(|r| r.disk_read_mb_s + r.disk_write_mb_s).sum();
    let read: f32 = rows.iter().map(|r| r.disk_read_mb_s).sum();
    let write: f32 = rows.iter().map(|r| r.disk_write_mb_s).sum();
    let ws_sum: u64 = rows.iter().map(|r| r.ram_bytes).sum();
    let top_ws = rows.iter().max_by_key(|r| r.ram_bytes);
    let top_io = rows.iter().max_by(|a, b| {
        (a.disk_read_mb_s + a.disk_write_mb_s).total_cmp(&(b.disk_read_mb_s + b.disk_write_mb_s))
    });
    let hog = rows.iter().filter(|r| r.is_cpu_hog).count();
    let eco = rows.iter().filter(|r| r.eco_qos == Some(true)).count();
    let susp = rows.iter().filter(|r| r.suspended).count();

    let ws_ratio = top_ws
        .map(|r| if ws_sum == 0 { 0.0 } else { r.ram_bytes as f32 / ws_sum as f32 })
        .unwrap_or(0.0);
    let io_ratio =
        top_io
            .map(|r| {
                if total_io <= 0.0 {
                    0.0
                } else {
                    (r.disk_read_mb_s + r.disk_write_mb_s) / total_io
                }
            })
            .unwrap_or(0.0);
    let flag_ratio = if rows.is_empty() { 0.0 } else { hog as f32 / rows.len() as f32 };

    let cpu_color = crate::theme::load_color(cpu.total_pct);
    [
        Kpi {
            title: "ACTIVE PROCESS LOAD",
            badge: if cpu.total_pct >= crate::theme::LOAD_WARN_PCT {
                "HIGH".to_owned()
            } else if cpu.total_pct >= 60.0 {
                "ELEVATED".to_owned()
            } else {
                "NOMINAL".to_owned()
            },
            badge_color: cpu_color,
            value: format!("{:.1}", cpu.total_pct),
            unit: "% CPU",
            ratio: (cpu.total_pct / 100.0).clamp(0.0, 1.0),
            bar_color: cpu_color,
            left: format!("{active} active"),
            right: format!("hottest {:.1}%", cpu.hottest_core_pct),
        },
        Kpi {
            title: "RAM WORKING SET",
            badge: format!("{} PROCS", rows.len()),
            badge_color: colors::TEXT_SECONDARY,
            value: format!("{:.1}", gib(ws_sum)),
            unit: "GB WS",
            ratio: ws_ratio.clamp(0.0, 1.0),
            bar_color: colors::ACCENT_PURPLE,
            left: top_ws.map_or_else(|| "no rows".to_owned(), |r| format!("top: {}", r.name)),
            right: format!("{:.0}% of WS", ws_ratio * 100.0),
        },
        Kpi {
            title: "DISK I/O THROUGHPUT",
            badge: if total_io >= 20.0 {
                "HOT".to_owned()
            } else if total_io >= 0.1 {
                "ACTIVE".to_owned()
            } else {
                "IDLE".to_owned()
            },
            badge_color: if total_io >= 20.0 { colors::ACCENT_AMBER } else { colors::ACCENT_CYAN },
            value: format!("{total_io:.1}"),
            unit: "MB/s AGG",
            ratio: io_ratio.clamp(0.0, 1.0),
            bar_color: colors::ACCENT_CYAN,
            left: top_io.map_or_else(|| "R 0.0 / W 0.0".to_owned(), |r| format!("top: {}", r.name)),
            right: format!("R {read:.1} / W {write:.1}"),
        },
        Kpi {
            title: "PROCESS FLAGS & ECO",
            badge: if hog > 0 { "WATCH".to_owned() } else { "STABLE".to_owned() },
            badge_color: if hog > 0 { colors::ACCENT_AMBER } else { colors::EMERALD },
            value: format!("{hog}"),
            unit: "HOG",
            ratio: flag_ratio.clamp(0.0, 1.0),
            bar_color: if hog > 0 { colors::ACCENT_RED } else { colors::EMERALD },
            left: format!("EcoQoS: {eco}"),
            right: format!("Suspended: {susp}"),
        },
    ]
}

fn draw_card(ui: &mut egui::Ui, k: &Kpi) {
    egui::Frame::none()
        .fill(colors::BG_CARD)
        .stroke(egui::Stroke::new(1.0_f32, colors::BORDER))
        .rounding(egui::Rounding::same(colors::CARD_RADIUS))
        .inner_margin(egui::Margin::same(10.0))
        .show(ui, |ui| {
            ui.set_min_height(CARD_H - 20.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(k.title)
                            .font(egui::FontId::monospace(9.5))
                            .color(colors::TEXT_SECONDARY),
                    )
                    .truncate(true),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill_badge(ui, &k.badge, k.badge_color);
                });
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&k.value)
                        .font(egui::FontId::monospace(22.0))
                        .color(k.badge_color),
                );
                ui.label(
                    egui::RichText::new(k.unit)
                        .font(egui::FontId::monospace(9.5))
                        .color(colors::TEXT_MUTED),
                );
            });
            ui.add_space(5.0);
            let (bar, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
            ui.painter().rect_filled(bar, egui::Rounding::same(2.0), colors::BORDER);
            if k.ratio > 0.0 {
                let filled = egui::Rect::from_min_max(
                    bar.min,
                    egui::pos2(bar.left() + bar.width() * k.ratio, bar.bottom()),
                );
                ui.painter().rect_filled(filled, egui::Rounding::same(2.0), k.bar_color);
            }
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&k.left)
                            .font(egui::FontId::monospace(9.0))
                            .color(colors::TEXT_MUTED),
                    )
                    .truncate(true),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&k.right)
                                .font(egui::FontId::monospace(9.0))
                                .color(colors::TEXT_MUTED),
                        )
                        .truncate(true),
                    );
                });
            });
        });
}

/// Four dense KPI cards: 4 columns, then 2, then 1.
pub fn render_process_kpis(ui: &mut egui::Ui, cpu: &CpuSnapshot, rows: &[ProcessCpuItem]) {
    let avail = ui.available_width();
    let cols = grid::columns(avail, CARD_MIN_W, 4);
    let cell_w = grid::column_width(avail, cols, CARD_GAP);
    let cards = build_kpis(cpu, rows);
    egui::Grid::new("process_kpi_grid").num_columns(cols).spacing([CARD_GAP, CARD_GAP]).show(
        ui,
        |ui| {
            for (idx, card) in cards.iter().enumerate() {
                ui.allocate_ui_with_layout(
                    egui::vec2(cell_w, CARD_H),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| draw_card(ui, card),
                );
                if (idx + 1) % cols == 0 {
                    ui.end_row();
                }
            }
            if !cards.len().is_multiple_of(cols) {
                ui.end_row();
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::{gib, CARD_H};

    #[test]
    fn kpi_geometry_is_dense() {
        assert!((110.0..=130.0).contains(&CARD_H));
        assert!((gib(1_073_741_824) - 1.0).abs() < 0.001);
    }
}
