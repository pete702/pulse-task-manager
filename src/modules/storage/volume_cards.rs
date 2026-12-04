//! Physical disk cards grouped by Disk N for `[03] Storage`.
use crate::modules::memory::formatters::format_bytes;
use crate::modules::storage::model::{
    group_physical_disks, span_label, DiskVolumeInfo, PhysicalDiskGroup,
};
use crate::theme::{card_frame, colors};
use eframe::egui;
use std::sync::Arc;
const LC: egui::Align2 = egui::Align2::LEFT_CENTER;
const RC: egui::Align2 = egui::Align2::RIGHT_CENTER;
/// Minimum width (px) to render volume cards in a two-column layout.
const VOLUME_CARD_PAIR_MIN_WIDTH: f32 = 440.0;
/// Width (px) below which a partition row uses the compact caption.
const VOLUME_CARD_NARROW_WIDTH: f32 = 220.0;
fn pt(
    p: &egui::Painter,
    pos: egui::Pos2,
    a: egui::Align2,
    s: impl std::fmt::Display,
    sz: f32,
    c: egui::Color32,
) {
    p.text(pos, a, s, egui::FontId::monospace(sz), c);
}

fn bar_color(vol: &DiskVolumeInfo) -> egui::Color32 {
    if vol.used_pct >= 90.0 || vol.is_critical_space {
        colors::ACCENT_RED
    } else if vol.used_pct >= 80.0 {
        colors::ACCENT_AMBER
    } else {
        colors::ACCENT_CYAN
    }
}

fn or_unknown(value: Option<&str>) -> &str {
    match value {
        Some(text) if !text.trim().is_empty() => text,
        _ => "--",
    }
}

/// One truth line of derived activity. Unknown slots are `--`, never 0.
pub fn activity_line(
    active_pct: Option<f32>,
    latency_ms: Option<f32>,
    bus: Option<&str>,
    model: Option<&str>,
) -> String {
    let active = match active_pct {
        Some(pct) if pct.is_finite() => format!("ACTIVE {:.0}%", pct.clamp(0.0, 100.0)),
        _ => "ACTIVE --".to_owned(),
    };
    let latency = match latency_ms {
        Some(ms) if ms.is_finite() => format!("{:.1} ms", ms.max(0.0)),
        _ => "--".to_owned(),
    };
    format!("{active} - {latency} - {} - {}", or_unknown(bus), or_unknown(model))
}

fn truncate_chars(text: &str, budget: usize) -> String {
    if text.chars().count() <= budget {
        return text.to_owned();
    }
    if budget == 0 {
        return String::new();
    }
    let mut out: String = text.chars().take(budget - 1).collect();
    out.push('~');
    out
}

fn render_activity(ui: &mut egui::Ui, vol: &DiskVolumeInfo) {
    let line =
        activity_line(vol.active_pct, vol.latency_ms, vol.bus.as_deref(), vol.model.as_deref());
    let width = ui.available_width().max(60.0);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, 12.0), egui::Sense::focusable_noninteractive());
    let budget = ((rect.width() / 6.0).floor() as usize).max(1);
    let shown = truncate_chars(&line, budget);
    pt(ui.painter(), rect.left_center(), LC, shown, 9.5, colors::TEXT_SECONDARY);
}
fn total_gib(volumes: &[DiskVolumeInfo]) -> u64 {
    volumes.iter().map(|v| v.total_bytes).sum::<u64>() / (1024 * 1024 * 1024)
}
fn disk_title(group: &PhysicalDiskGroup) -> String {
    let gib = total_gib(&group.volumes);
    match group.disk_indices.len() {
        0 => {
            let m = group.volumes.first().map(|v| v.mount_point.as_ref()).unwrap_or("?");
            format!("VOLUME [{}] ({gib}G)", m.trim_end_matches('\\'))
        }
        1 => {
            let d = group.disk_indices[0];
            let badge = group.kind.badge();
            if badge == "DISK" {
                format!("DISK {d} ({gib}G)")
            } else {
                format!("DISK {d} {badge} ({gib}G)")
            }
        }
        _ => {
            // Never claim SSD/HDD for a span: the media may differ per member.
            format!("{} ({gib}G)", span_label(&group.disk_indices).to_ascii_uppercase())
        }
    }
}
/// Full-width clickable ALL selector showing global throughput.
pub fn render_all_selector(
    ui: &mut egui::Ui,
    read: f32,
    write: f32,
    selected_mount: &mut Option<Arc<str>>,
) {
    let active = selected_mount.is_none();
    let frame = if active {
        card_frame()
            .stroke(egui::Stroke::new(2.0_f32, colors::ACCENT_CYAN))
            .inner_margin(egui::Margin::symmetric(8.0, 4.0))
    } else {
        card_frame().inner_margin(egui::Margin::symmetric(8.0, 4.0))
    };
    let speed_col = if read + write > 0.05 { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        let w = ui.available_width().max(120.0);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 16.0), egui::Sense::click());
        let p = ui.painter();
        let spd = format!("R: {read:.1} | W: {write:.1} MB/s");
        pt(p, rect.left_center(), LC, "ALL STORAGE DISKS", 11.0, colors::TEXT_PRIMARY);
        pt(p, rect.right_center(), RC, spd, 10.0, speed_col);
        if resp.clicked() {
            *selected_mount = None;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    });
}
/// Renders physical disks as a single vertical master column.
pub fn render_volume_cards(
    ui: &mut egui::Ui,
    volumes: &[DiskVolumeInfo],
    selected_mount: &mut Option<Arc<str>>,
) {
    if volumes.is_empty() {
        card_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                egui::RichText::new("No volumes detected")
                    .monospace()
                    .size(12.0)
                    .color(colors::TEXT_SECONDARY),
            );
        });
        return;
    }
    let groups = group_physical_disks(volumes);
    if ui.available_width() >= VOLUME_CARD_PAIR_MIN_WIDTH {
        for pair in groups.chunks(2) {
            ui.columns(2, |cols| {
                render_disk_card(&mut cols[0], &pair[0], selected_mount);
                if let Some(second) = pair.get(1) {
                    render_disk_card(&mut cols[1], second, selected_mount);
                }
            });
            ui.add_space(4.0);
        }
    } else {
        for group in &groups {
            render_disk_card(ui, group, selected_mount);
            ui.add_space(4.0);
        }
    }
}
fn render_disk_card(
    ui: &mut egui::Ui,
    group: &PhysicalDiskGroup,
    selected_mount: &mut Option<Arc<str>>,
) {
    let is_selected =
        selected_mount.as_ref().is_some_and(|s| group.volumes.iter().any(|v| &v.mount_point == s));
    let frame = if is_selected {
        card_frame()
            .stroke(egui::Stroke::new(2.0_f32, colors::ACCENT_CYAN))
            .inner_margin(egui::Margin::symmetric(8.0, 4.0))
    } else {
        card_frame().inner_margin(egui::Margin::symmetric(8.0, 4.0))
    };
    let active = group.read_mb_s + group.write_mb_s > 0.05;
    let speed_col = if active { colors::ACCENT_CYAN } else { colors::TEXT_SECONDARY };
    let title = disk_title(group);
    let first_mount = group.volumes.first().map(|v| Arc::clone(&v.mount_point));
    frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        let w = ui.available_width().max(120.0);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 16.0), egui::Sense::click());
        let p = ui.painter();
        let spd = format!("R:{:.1} W:{:.1} MB/s", group.read_mb_s, group.write_mb_s);
        pt(p, rect.left_center(), LC, title.clone(), 11.0, colors::TEXT_PRIMARY);
        pt(p, rect.right_center(), RC, spd, 10.5, speed_col);
        if resp.clicked() {
            if let Some(first) = first_mount.as_ref() {
                if selected_mount.as_ref() == Some(first) {
                    *selected_mount = None;
                } else {
                    *selected_mount = Some(Arc::clone(first));
                }
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        for vol in &group.volumes {
            render_partition(ui, vol, selected_mount);
            ui.add_space(2.0);
        }
    });
}
fn render_partition(
    ui: &mut egui::Ui,
    vol: &DiskVolumeInfo,
    selected_mount: &mut Option<Arc<str>>,
) {
    let is_sel = selected_mount.as_ref() == Some(&vol.mount_point);
    let free_gib = vol.available_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let used_gib =
        vol.total_bytes.saturating_sub(vol.available_bytes) as f64 / (1024.0 * 1024.0 * 1024.0);
    let total_gib = vol.total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let narrow = ui.available_width() < VOLUME_CARD_NARROW_WIDTH;
    let pct_s = format!("{:.0}%", vol.used_pct);
    let cap_s = if narrow {
        format!("{used_gib:.1}/{total_gib:.1}G - ")
    } else {
        format!("{used_gib:.1}/{total_gib:.1}G (Free {free_gib:.1}G) ")
    };
    let bc = bar_color(vol);
    let left = format!("{} {}", vol.mount_point.trim_end_matches('\\'), vol.fs_type);
    let col = if is_sel { colors::ACCENT_CYAN } else { colors::TEXT_PRIMARY };
    let used = vol.total_bytes.saturating_sub(vol.available_bytes);
    let mut tip = format!(
        "Used {} / Total {} - Free {} - {}",
        format_bytes(used),
        format_bytes(vol.total_bytes),
        format_bytes(vol.available_bytes),
        vol.fs_type
    );
    if vol.physical_disks.len() > 1 {
        tip.push_str(&format!(
            "\nspans {} physical disks; per-disk split unavailable",
            vol.physical_disks.len()
        ));
    }
    let w = ui.available_width().max(120.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 15.0), egui::Sense::click());
    let p = ui.painter();
    pt(p, rect.left_center(), LC, left, 11.0, col);
    pt(p, rect.right_center(), RC, pct_s.clone(), 10.0, bc);
    let cap_x = rect.right() - (pct_s.len() as f32) * 6.5 - 2.0;
    pt(p, egui::pos2(cap_x, rect.center().y), RC, cap_s, 10.0, colors::TEXT_SECONDARY);
    let clicked = resp.clicked();
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        resp.on_hover_text(tip);
    }
    if clicked {
        if is_sel {
            *selected_mount = None;
        } else {
            *selected_mount = Some(Arc::clone(&vol.mount_point));
        }
    }
    render_bar(ui, vol);
    render_activity(ui, vol);
}
fn render_bar(ui: &mut egui::Ui, vol: &DiskVolumeInfo) {
    let pct = vol.used_pct.clamp(0.0, 100.0) / 100.0;
    let bar_w = ui.available_width().max(60.0);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(bar_w, 3.0), egui::Sense::focusable_noninteractive());
    ui.painter().rect_filled(rect, 1.5, colors::BORDER);
    if pct > 0.0 {
        let fill = rect.width() * pct;
        let filled =
            egui::Rect::from_min_max(rect.min, egui::Pos2::new(rect.min.x + fill, rect.max.y));
        ui.painter().rect_filled(filled, 2.0, bar_color(vol));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::storage::model::DiskMediaKind;

    #[test]
    fn unknown_activity_uses_dashes_for_every_slot() {
        assert_eq!(activity_line(None, None, None, None), "ACTIVE -- - -- - -- - --");
        assert_eq!(
            activity_line(Some(f32::NAN), Some(f32::INFINITY), Some("  "), Some("")),
            "ACTIVE -- - -- - -- - --"
        );
    }

    #[test]
    fn known_activity_formats_like_the_plan() {
        assert_eq!(
            activity_line(Some(12.0), Some(3.44), Some("NVMe"), Some("Samsung SSD 990 PRO")),
            "ACTIVE 12% - 3.4 ms - NVMe - Samsung SSD 990 PRO"
        );
    }

    #[test]
    fn active_percent_is_clamped() {
        assert!(activity_line(Some(150.0), None, None, None).starts_with("ACTIVE 100%"));
        assert!(activity_line(Some(-4.0), None, None, None).starts_with("ACTIVE 0%"));
    }

    #[test]
    fn truncation_never_panics_on_short_budgets() {
        assert_eq!(truncate_chars("abcdef", 0), "");
        assert_eq!(truncate_chars("abcdef", 1), "~");
        assert_eq!(truncate_chars("abcdef", 3), "ab~");
        assert_eq!(truncate_chars("abc", 3), "abc");
    }

    #[test]
    fn spanned_title_has_no_media_badge() {
        let gb = 1024 * 1024 * 1024u64;
        let vol = DiskVolumeInfo::new(
            Arc::from("L:\\"),
            Arc::from("L"),
            Arc::from("NTFS"),
            DiskMediaKind::Ssd,
            465 * gb,
            100 * gb,
        );
        let group = PhysicalDiskGroup {
            disk_indices: Arc::from(vec![0u32, 1]),
            kind: DiskMediaKind::Ssd,
            read_mb_s: 0.0,
            write_mb_s: 0.0,
            volumes: vec![vol],
        };
        assert_eq!(disk_title(&group), "DISK 0+1 (465G)");
    }
}
