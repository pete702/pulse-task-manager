//! Headless and pure tests for the System & GPU dashboard.
use super::*;

#[test]
fn pci_id_is_uppercase_hex() {
    assert_eq!(pci_id(0x10DE, 0x2882), "PCI 10DE:2882");
    assert_eq!(pci_id(0x8086, 0x0007), "PCI 8086:0007");
}

#[test]
fn pill_is_cyan_or_emerald_never_red() {
    assert_eq!(pill_label(false).0, "Discrete GPU");
    assert_eq!(pill_label(false).1, colors::ACCENT_CYAN);
    assert_eq!(pill_label(true).1, OPTIMAL_EMERALD);
}

#[test]
fn upper_columns_are_bounded_and_non_zero() {
    let (left, right) = upper_column_widths(980.0, 8.0);
    assert!(left >= 120.0 && right >= 160.0);
    assert!((left + right - 972.0).abs() < 1.0);
    let (min_left, min_right) = upper_column_widths(0.0, 8.0);
    assert!(min_left > 0.0 && min_right > 0.0);
}

#[test]
fn gpu_tab_headless_render_is_not_blank() {
    let ctx = egui::Context::default();
    let mut input = egui::RawInput::default();
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 800.0));
    input.screen_rect = Some(rect);
    let mut cpu_state = CpuTableState::default();
    let mut cmds = Vec::new();
    let snapshot: Option<Arc<SystemSnapshot>> = None;
    let output = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            render_system_gpu_tab(ui, &snapshot, &mut cpu_state, &mut cmds);
        });
    });
    assert!(output.shapes.len() >= 20, "cockpit collapsed to a blank view");
    let text_pos = |needle: &str| {
        output.shapes.iter().find_map(|cs| match &cs.shape {
            egui::epaint::Shape::Text(t) if t.galley.job.text.contains(needle) => Some(t.pos),
            _ => None,
        })
    };
    let chart = text_pos("GPU & VRAM UTILIZATION HISTORY").expect("chart title missing");
    let table = text_pos("PROCESS GPU & VRAM CONSUMERS").expect("table title missing");
    assert!(chart.y < 760.0, "chart pushed off-screen at y={}", chart.y);
    assert!(table.y < 760.0, "consumers table pushed off-screen at y={}", table.y);
}
