//! Shared frames for the Obsidian Cyan Cockpit.

use eframe::egui;

use crate::theme::layout;
use crate::theme::tokens::colors;

/// Card/module frame: #0F151D fill, 1px #1E293B stroke, 8px radius, 12px padding.
pub fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(colors::BG_CARD)
        .stroke(egui::Stroke::new(colors::BORDER_WIDTH, colors::BORDER))
        .rounding(egui::Rounding::same(layout::RADIUS_MD))
        .inner_margin(egui::Margin::same(layout::SPACE_LG))
}

/// Status bar frame: canvas fill, top hairline, no rounding.
pub fn status_bar_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(colors::STATUS_BAR_BG)
        .stroke(egui::Stroke::new(colors::BORDER_WIDTH, colors::BORDER))
        .rounding(egui::Rounding::ZERO)
        .inner_margin(egui::Margin::symmetric(layout::SPACE_LG, layout::SPACE_XS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_and_input_frames_use_structural_tokens() {
        let card = card_frame();
        assert_eq!(card.fill, colors::BG_CARD);
        assert_eq!(card.stroke.color, colors::BORDER);
        assert_eq!(card.stroke.width, 1.0);
        assert_eq!(card.rounding, egui::Rounding::same(layout::RADIUS_MD));
        assert_eq!(card.inner_margin.left, layout::SPACE_LG);
    }
}
