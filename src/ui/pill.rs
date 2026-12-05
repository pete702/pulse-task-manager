//! Pills, badges, toggles and the shared 1px-border state button.

use eframe::egui::{self, Color32};

use crate::theme::layout;
use crate::theme::tokens::{colors, with_alpha};
use crate::theme::typography::{self, TextRole};
use crate::ui::icons;

/// Visual role for [`state_button`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// Small soft tinted chip with centered Inter text and no harsh border.
pub fn pill_badge(ui: &mut egui::Ui, text: &str, fg: Color32) -> egui::Response {
    egui::Frame::none()
        .fill(fg.gamma_multiply(0.13))
        .stroke(egui::Stroke::NONE)
        .rounding(egui::Rounding::same(layout::RADIUS_DEFAULT))
        .inner_margin(egui::Margin::symmetric(layout::SPACE_MD, layout::SPACE_XS))
        .show(ui, |ui| {
            let rich = egui::RichText::new(text).font(TextRole::LabelMd.font()).color(fg);
            ui.add(egui::Label::new(rich).wrap(false));
        })
        .response
}

/// Tighter chip used in the 28-32px status bar; quiet surface, colored text only.
pub fn pill_badge_tight(ui: &mut egui::Ui, text: &str, fg: Color32) -> egui::Response {
    egui::Frame::none()
        .fill(colors::BG_CARD)
        .stroke(egui::Stroke::NONE)
        .rounding(egui::Rounding::same(4.0_f32))
        .inner_margin(egui::Margin::symmetric(6.0, 1.0))
        .show(ui, |ui| {
            let rich = egui::RichText::new(text).font(TextRole::LabelSm.font()).color(fg);
            ui.add(egui::Label::new(rich).wrap(false));
        })
        .response
}

/// Rounded clickable pill used for header and footer actions.
pub fn pill_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    pill_button_colored(ui, label, colors::TEXT_PRIMARY)
}

/// Colored variant used for active navigation pills.
pub fn pill_button_colored(ui: &mut egui::Ui, label: &str, color: Color32) -> egui::Response {
    let button =
        egui::Button::new(egui::RichText::new(label).font(TextRole::LabelMd.font()).color(color))
            .rounding(egui::Rounding::same(layout::RADIUS_DEFAULT));
    ui.add(button).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Exact-sized clickable pill: emerald dot when on, muted dot when off.
pub fn pill_toggle(ui: &mut egui::Ui, label: &str, value: &mut bool) -> egui::Response {
    let text_col = if *value { colors::TEXT_PRIMARY } else { colors::TEXT_SECONDARY };
    let font = TextRole::LabelMd.font();
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, text_col);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(28.0 + galley.size().x, 22.0), egui::Sense::click());
    let (fill, border) = if response.is_pointer_button_down_on() {
        (colors::ACTIVE, colors::ACCENT_CYAN)
    } else if response.hovered() {
        (colors::HOVER, colors::ACCENT_CYAN)
    } else if *value {
        (colors::ELEVATED, colors::BORDER)
    } else {
        (colors::BG_CARD, colors::BORDER)
    };
    let p = ui.painter();
    let r = egui::Rounding::same(layout::RADIUS_DEFAULT);
    p.rect_filled(rect, r, fill);
    p.rect_stroke(rect, r, egui::Stroke::new(colors::BORDER_WIDTH, border));
    let dot = if *value { colors::EMERALD } else { colors::TEXT_MUTED };
    p.circle_filled(egui::pos2(rect.left() + 11.0, rect.center().y), 3.0_f32, dot);
    p.galley(
        egui::pos2(rect.left() + 19.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text_col,
    );
    if response.clicked() {
        *value = !*value;
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Draws a semantic status dot without any literal Unicode glyph.
pub fn draw_status_dot(ui: &egui::Ui, center: egui::Pos2, color: Color32) {
    ui.painter().circle_filled(center, 3.0_f32, color);
}

/// Bordered status pill with a leading dot, as in the NAHLIAD mocks.
pub fn status_chip(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let font = egui::FontId::monospace(9.5);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(galley.size().x + 26.0, 18.0), egui::Sense::hover());
    let rounding = egui::Rounding::same(9.0_f32);
    ui.painter().rect_filled(rect, rounding, color.gamma_multiply(0.10));
    ui.painter().rect_stroke(
        rect,
        rounding,
        egui::Stroke::new(1.0_f32, color.gamma_multiply(0.45)),
    );
    ui.painter().circle_filled(egui::pos2(rect.left() + 9.0, rect.center().y), 2.5, color);
    ui.painter().galley(
        egui::pos2(rect.left() + 15.0, rect.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
    response
}

fn button_colors(
    kind: ButtonKind,
    hovered: bool,
    pressed: bool,
    enabled: bool,
) -> (Color32, Color32, Color32) {
    if !enabled {
        return (colors::BG_CARD, colors::BORDER, colors::TEXT_MUTED);
    }
    match kind {
        ButtonKind::Primary => (
            if pressed { colors::ACCENT_CYAN.gamma_multiply(0.85) } else { colors::ACCENT_CYAN },
            colors::ACCENT_CYAN,
            colors::BG_WINDOW,
        ),
        ButtonKind::Secondary => (
            if pressed {
                colors::ACTIVE
            } else if hovered {
                colors::HOVER
            } else {
                colors::ELEVATED
            },
            if hovered || pressed { colors::ACCENT_CYAN } else { colors::BORDER },
            colors::TEXT_PRIMARY,
        ),
        ButtonKind::Ghost => (
            if hovered { colors::ELEVATED } else { Color32::TRANSPARENT },
            if hovered { colors::ACCENT_CYAN } else { colors::BORDER },
            if hovered { colors::TEXT_PRIMARY } else { colors::TEXT_SECONDARY },
        ),
        ButtonKind::Danger => (
            if hovered { with_alpha(colors::ACCENT_RED, 28) } else { colors::BG_CARD },
            colors::ACCENT_RED,
            colors::ACCENT_RED,
        ),
    }
}

/// Shared button with an explicit 1px border in every enabled/disabled state.
pub fn state_button(
    ui: &mut egui::Ui,
    label: &str,
    kind: ButtonKind,
    enabled: bool,
) -> egui::Response {
    state_button_icon(ui, label, kind, enabled, None)
}

/// Compact icon-only button for narrow headers.
pub fn state_icon_button(
    ui: &mut egui::Ui,
    icon: icons::Icon,
    kind: ButtonKind,
    enabled: bool,
    tooltip: &str,
) -> egui::Response {
    state_button_icon(ui, "", kind, enabled, Some(icon)).on_hover_text(tooltip)
}

/// Same as [`state_button`] with an optional vector icon before the label.
pub fn state_button_icon(
    ui: &mut egui::Ui,
    label: &str,
    kind: ButtonKind,
    enabled: bool,
    icon: Option<icons::Icon>,
) -> egui::Response {
    let font = typography::TextRole::LabelMd.font();
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let pad = layout::SPACE_MD;
    let icon_w = if icon.is_some() { 14.0 + layout::SPACE_SM } else { 0.0 };
    let size = egui::vec2(galley.size().x + pad * 2.0 + icon_w, 24.0);
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let (fill, border, fg) =
        button_colors(kind, response.hovered(), response.is_pointer_button_down_on(), enabled);
    let painter = ui.painter();
    let rounding = egui::Rounding::same(layout::RADIUS_DEFAULT);
    painter.rect_filled(rect, rounding, fill);
    painter.rect_stroke(rect, rounding, egui::Stroke::new(colors::BORDER_WIDTH, border));
    let mut text_x = rect.left() + pad;
    if let Some(icon) = icon {
        debug_assert!(icons::Icon::ALL.contains(&icon));
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(text_x + 7.0, rect.center().y),
            egui::vec2(14.0, 14.0),
        );
        icons::paint(painter, icon_rect, icon, fg, 1.25);
        text_x += icon_w;
    }
    painter.galley(egui::pos2(text_x, rect.center().y - galley.size().y * 0.5), galley, fg);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_and_disabled_states_keep_a_visible_border() {
        let (fill, stroke, fg) = button_colors(ButtonKind::Primary, false, false, true);
        assert_eq!(fill, colors::ACCENT_CYAN);
        assert_eq!(stroke, colors::ACCENT_CYAN);
        assert_eq!(fg, colors::BG_WINDOW);
        let (_, stroke, fg) = button_colors(ButtonKind::Primary, false, false, false);
        assert_eq!(stroke, colors::BORDER);
        assert_eq!(fg, colors::TEXT_MUTED);
        let (fill, stroke, _) = button_colors(ButtonKind::Ghost, false, false, true);
        assert_eq!(fill, Color32::TRANSPARENT);
        assert_eq!(stroke, colors::BORDER);
    }

    #[test]
    fn hover_uses_the_cyan_border_for_secondary_and_ghost() {
        assert_eq!(button_colors(ButtonKind::Secondary, true, false, true).1, colors::ACCENT_CYAN);
        assert_eq!(button_colors(ButtonKind::Ghost, true, false, true).1, colors::ACCENT_CYAN);
        assert_eq!(button_colors(ButtonKind::Danger, true, false, true).1, colors::ACCENT_RED);
    }
}
