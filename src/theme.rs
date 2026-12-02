//! "Obsidian Cyan Cockpit" design system facade.
//! Tokens, typography, layout and shared frames live in `theme/*`.

use eframe::egui;

pub mod components;
pub mod layout;
pub mod tokens;
pub mod typography;

pub use components::{card_frame, status_bar_frame};
pub use tokens::{colors, OPTIMAL_EMERALD};

/// Shared load thresholds for colors, charts and alarms.
pub const LOAD_ELEVATED_PCT: f32 = 70.0;
pub const LOAD_WARN_PCT: f32 = 85.0;

/// Dashed warning line shared by the CPU, Memory and Storage plots.
#[inline]
pub fn threshold_line_color() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(255, 42, 84, 110)
}

/// Traffic-light load color: <60% cyan, 60-85% amber, >=85% red.
#[inline]
pub fn load_color(percent: f32) -> egui::Color32 {
    if !percent.is_finite() {
        return colors::TEXT_SECONDARY;
    }
    if percent < 60.0 {
        colors::ACCENT_CYAN
    } else if percent < LOAD_WARN_PCT {
        colors::ACCENT_AMBER
    } else {
        colors::ACCENT_RED
    }
}

/// Applies the canonical Obsidian Cyan Cockpit theme.
pub fn apply_obsidian_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    style.visuals.dark_mode = true;
    style.visuals.window_fill = colors::BG_WINDOW;
    style.visuals.panel_fill = colors::BG_CARD;
    style.visuals.extreme_bg_color = colors::BG_WINDOW;
    style.visuals.faint_bg_color = colors::ELEVATED;
    style.visuals.code_bg_color = colors::BG_CARD;
    style.visuals.window_stroke = egui::Stroke::new(colors::BORDER_WIDTH, colors::BORDER);
    style.visuals.window_rounding = egui::Rounding::same(layout::RADIUS_MD);

    let noninteractive = &mut style.visuals.widgets.noninteractive;
    noninteractive.bg_fill = colors::BG_CARD;
    noninteractive.bg_stroke = egui::Stroke::new(colors::BORDER_WIDTH, colors::BORDER);
    noninteractive.rounding = egui::Rounding::same(layout::RADIUS_DEFAULT);
    noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, colors::TEXT_PRIMARY);

    let inactive = &mut style.visuals.widgets.inactive;
    inactive.bg_fill = colors::ELEVATED;
    inactive.bg_stroke = egui::Stroke::new(colors::BORDER_WIDTH, colors::BORDER);
    inactive.rounding = egui::Rounding::same(layout::RADIUS_DEFAULT);
    inactive.fg_stroke = egui::Stroke::new(1.0_f32, colors::TEXT_PRIMARY);

    let hovered = &mut style.visuals.widgets.hovered;
    hovered.bg_fill = colors::HOVER;
    hovered.bg_stroke = egui::Stroke::new(colors::BORDER_WIDTH, colors::ACCENT_CYAN);
    hovered.rounding = egui::Rounding::same(layout::RADIUS_DEFAULT);
    hovered.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);

    let active = &mut style.visuals.widgets.active;
    active.bg_fill = colors::ACTIVE;
    active.bg_stroke = egui::Stroke::new(colors::BORDER_WIDTH, colors::ACCENT_CYAN);
    active.rounding = egui::Rounding::same(layout::RADIUS_DEFAULT);
    active.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);

    style.visuals.selection.bg_fill = colors::ELEVATED;
    style.visuals.selection.stroke = egui::Stroke::new(colors::BORDER_WIDTH, colors::ACCENT_CYAN);

    style
        .text_styles
        .insert(egui::TextStyle::Monospace, typography::TextRole::TelemetryValue.font());
    style.text_styles.insert(egui::TextStyle::Body, typography::TextRole::BodyMd.font());
    style.text_styles.insert(egui::TextStyle::Button, typography::TextRole::LabelMd.font());
    style.text_styles.insert(egui::TextStyle::Small, typography::TextRole::TelemetryUnit.font());
    style.text_styles.insert(egui::TextStyle::Heading, typography::TextRole::HeadlineMd.font());

    let mut scroll = style.spacing.scroll;
    scroll.floating = false;
    scroll.bar_width = 5.0;
    scroll.bar_inner_margin = 2.0;
    scroll.bar_outer_margin = 0.0;
    // Solid bars must use the surface fill, not the text color.
    scroll.foreground_color = false;
    style.spacing.scroll = scroll;
    style.interaction.selectable_labels = false;

    ctx.set_style(style);
    typography::validate_roles();
}

pub use crate::theme_fonts::setup_fonts;

#[cfg(test)]
#[path = "theme_tests.rs"]
mod theme_tests;
