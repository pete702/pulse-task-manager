//! Unit tests for the Obsidian HUD theme.

use crate::theme::{self, colors};
use crate::theme_fonts::read_font_bounded;
use eframe::egui;

#[test]
fn test_load_color_cyan_under_60() {
    let color = theme::load_color(59.9);
    assert_eq!(color, colors::ACCENT_CYAN);
    let color = theme::load_color(0.0);
    assert_eq!(color, colors::ACCENT_CYAN);
    let color = theme::load_color(50.0);
    assert_eq!(color, colors::ACCENT_CYAN);
}

#[test]
fn test_load_color_amber_60_to_85() {
    let color = theme::load_color(60.0);
    assert_eq!(color, colors::ACCENT_AMBER);
    let color = theme::load_color(75.0);
    assert_eq!(color, colors::ACCENT_AMBER);
    let color = theme::load_color(84.9);
    assert_eq!(color, colors::ACCENT_AMBER);
}

#[test]
fn test_load_color_red_85_and_above() {
    let color = theme::load_color(85.0);
    assert_eq!(color, colors::ACCENT_RED);
    let color = theme::load_color(95.0);
    assert_eq!(color, colors::ACCENT_RED);
    let color = theme::load_color(100.0);
    assert_eq!(color, colors::ACCENT_RED);
}

#[test]
fn test_load_color_nan_returns_secondary() {
    assert_eq!(theme::load_color(f32::NAN), colors::TEXT_SECONDARY);
    assert_eq!(theme::load_color(f32::INFINITY), colors::TEXT_SECONDARY);
}

#[test]
fn test_card_frame_properties() {
    let frame = theme::card_frame();
    assert_eq!(frame.fill, colors::BG_CARD);
    assert_eq!(frame.stroke.width, colors::BORDER_WIDTH);
    assert_eq!(frame.stroke.color, colors::BORDER);
    assert_eq!(frame.rounding, egui::Rounding::same(crate::theme::layout::RADIUS_MD));
    assert_eq!(frame.inner_margin.left, 12.0);
    assert_eq!(frame.inner_margin.right, 12.0);
    assert_eq!(frame.inner_margin.top, 12.0);
    assert_eq!(frame.inner_margin.bottom, 12.0);
}

#[test]
fn test_status_bar_frame() {
    let frame = theme::status_bar_frame();
    assert_eq!(frame.fill, colors::STATUS_BAR_BG);
    assert_eq!(frame.stroke.width, 1.0);
    assert_eq!(frame.stroke.color, colors::BORDER);
    assert_eq!(frame.rounding, egui::Rounding::same(0.0));
    assert_eq!(frame.inner_margin.left, 12.0);
    assert_eq!(frame.inner_margin.right, 12.0);
    assert_eq!(frame.inner_margin.top, 4.0);
    assert_eq!(frame.inner_margin.bottom, 4.0);
}

#[test]
fn test_configure_theme_disables_selectable_labels() {
    let ctx = egui::Context::default();
    theme::apply_obsidian_theme(&ctx);
    assert!(!ctx.style().interaction.selectable_labels);
    let style = ctx.style();
    assert_eq!(style.text_styles[&egui::TextStyle::Button].family, egui::FontFamily::Proportional);
    assert_eq!(style.text_styles[&egui::TextStyle::Button].size, 12.0);
    for widget in [
        &style.visuals.widgets.inactive,
        &style.visuals.widgets.hovered,
        &style.visuals.widgets.active,
    ] {
        assert_eq!(widget.bg_stroke.width, 1.0_f32);
    }
    assert_eq!(style.visuals.widgets.hovered.fg_stroke.color, egui::Color32::WHITE);
    assert_eq!(style.visuals.widgets.active.fg_stroke.color, egui::Color32::WHITE);
}

#[test]
fn test_interaction_fill_colors_are_distinct() {
    assert_ne!(colors::ELEVATED, colors::HOVER);
    assert_ne!(colors::HOVER, colors::ACTIVE);
    assert_ne!(colors::ELEVATED, colors::ACTIVE);
    assert_ne!(colors::BG_CARD, colors::ELEVATED);
    assert_eq!(colors::ACCENT_CYAN, egui::Color32::from_rgb(0x22, 0xD3, 0xEE));
    assert_eq!(colors::ACCENT_RED, egui::Color32::from_rgb(0xEF, 0x44, 0x44));
}

#[test]
fn canonical_tokens_match_design_md() {
    use crate::theme::tokens::colors as c;
    assert_eq!(c::BG_WINDOW, egui::Color32::from_rgb(0x09, 0x0D, 0x12));
    assert_eq!(c::BG_CARD, egui::Color32::from_rgb(0x0F, 0x15, 0x1D));
    assert_eq!(c::BORDER, egui::Color32::from_rgb(0x1E, 0x29, 0x3B));
    assert_eq!(c::ELEVATED, egui::Color32::from_rgb(0x15, 0x1D, 0x28));
    assert_eq!(c::ACCENT_PURPLE, egui::Color32::from_rgb(0xA8, 0x55, 0xF7));
}

#[test]
fn typography_scale_matches_design_md() {
    use crate::theme::typography::TextRole;
    assert_eq!(TextRole::HeadlineLg.size(), 24.0);
    assert_eq!(TextRole::HeadlineMd.line_height(), 24.0);
    assert_eq!(TextRole::BodyMd.size(), 13.0);
    assert_eq!(TextRole::TelemetryDisplay.size(), 20.0);
    assert_eq!(TextRole::TelemetryUnit.size(), 11.0);
    assert_eq!(TextRole::LabelSm.size(), 10.0);
    assert_eq!(TextRole::HeadlineSm.weight(), 600);
    assert_eq!(TextRole::TelemetryValue.weight(), 500);
}

#[test]
fn scrollbars_use_a_surface_handle_not_the_text_color() {
    let ctx = egui::Context::default();
    theme::apply_obsidian_theme(&ctx);
    let style = ctx.style();
    assert!(!style.spacing.scroll.foreground_color);
    assert!(!style.spacing.scroll.floating);
    assert_eq!(style.spacing.scroll.bar_width, 5.0);
}

#[test]
fn layout_breakpoints_are_stable() {
    use crate::theme::layout::{breakpoint, sidebar_width, Breakpoint};
    assert_eq!(breakpoint(1600.0), Breakpoint::Wide);
    assert_eq!(breakpoint(1280.0), Breakpoint::Medium);
    assert_eq!(breakpoint(860.0), Breakpoint::Compact);
    assert_eq!(sidebar_width(1600.0), 300.0);
    assert_eq!(sidebar_width(1280.0), 240.0);
    assert_eq!(sidebar_width(860.0), 216.0);
}

#[test]
fn test_read_font_bounded_rejects_missing_empty_oversized() {
    let dir = std::env::temp_dir();
    let missing = dir.join("pulse_missing_font.ttf");
    let _ = std::fs::remove_file(&missing);
    assert!(read_font_bounded(&missing).is_none());

    let empty = dir.join("pulse_empty_font.ttf");
    let _ = std::fs::write(&empty, b"");
    assert!(read_font_bounded(&empty).is_none());
    let _ = std::fs::remove_file(&empty);

    // A structurally valid minimal sfnt succeeds.
    let valid = dir.join("pulse_valid_font.ttf");
    let mut sfnt = vec![0u8; 12 + 16];
    sfnt[0..4].copy_from_slice(&[0, 1, 0, 0]);
    sfnt[4..6].copy_from_slice(&1u16.to_be_bytes());
    sfnt[24..28].copy_from_slice(&4u32.to_be_bytes());
    std::fs::write(&valid, &sfnt).expect("write");
    assert!(read_font_bounded(&valid).is_some());
    let _ = std::fs::remove_file(&valid);

    // A readable file with a foreign payload must not reach egui.
    let foreign = dir.join("pulse_foreign_font.ttf");
    std::fs::write(&foreign, b"fontdata").expect("write");
    assert!(read_font_bounded(&foreign).is_none());
    let _ = std::fs::remove_file(&foreign);

    // oversized rejected via metadata length
    let oversized = dir.join("pulse_oversized_font.ttf");
    let f = std::fs::File::create(&oversized).expect("create");
    f.set_len(crate::theme_fonts::MAX_FONT_BYTES + 1).expect("set_len");
    drop(f);
    assert!(read_font_bounded(&oversized).is_none());
    let _ = std::fs::remove_file(&oversized);
}
