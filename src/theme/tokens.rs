//! Canonical Obsidian Cyan Cockpit design tokens (DESIGN.md is the source of truth).

use eframe::egui::Color32;

/// Color palette. Kept in a module so callers use `theme::colors::*`.
pub mod colors {
    use eframe::egui::Color32;

    /// Main window background: #090D12.
    pub const BG_WINDOW: Color32 = Color32::from_rgb(0x09, 0x0D, 0x12);
    /// Card/module surface: #0F151D.
    pub const BG_CARD: Color32 = Color32::from_rgb(0x0F, 0x15, 0x1D);
    /// Elevated surface and pill fill: #151D28.
    pub const ELEVATED: Color32 = Color32::from_rgb(0x15, 0x1D, 0x28);
    /// Structural stroke: #1E293B.
    pub const BORDER: Color32 = Color32::from_rgb(0x1E, 0x29, 0x3B);
    /// Subtle separator: #151D28.
    pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x15, 0x1D, 0x28);
    /// Hover surface: #262A30 (surface-container-high).
    pub const HOVER: Color32 = Color32::from_rgb(0x26, 0x2A, 0x30);
    /// Active/selected surface: #0E3A4A (cyan-tinted dark fill).
    pub const ACTIVE: Color32 = Color32::from_rgb(0x0E, 0x3A, 0x4A);

    /// Pill/button/input radius: 6px.
    pub const PILL_RADIUS: f32 = 6.0;
    /// Card radius: 8px.
    pub const CARD_RADIUS: f32 = 8.0;
    /// Badge radius: 4px.
    pub const BADGE_RADIUS: f32 = 4.0;
    /// Structural border width: 1px in every state.
    pub const BORDER_WIDTH: f32 = 1.0;

    /// Primary text: #F1F5F9.
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
    /// Secondary text: #94A3B8.
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);
    /// Muted text and units: #64748B.
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x64, 0x74, 0x8B);

    /// Obsidian cyan: #22D3EE.
    pub const ACCENT_CYAN: Color32 = Color32::from_rgb(0x22, 0xD3, 0xEE);
    /// Nominal green: #10B981.
    pub const EMERALD: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
    /// Warning amber: #F59E0B.
    pub const ACCENT_AMBER: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
    /// Critical red: #EF4444.
    pub const ACCENT_RED: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
    /// I/O and commit purple: #A855F7.
    pub const ACCENT_PURPLE: Color32 = Color32::from_rgb(0xA8, 0x55, 0xF7);

    /// Status bar background.
    pub const STATUS_BAR_BG: Color32 = BG_WINDOW;
}

/// Nominal/Three Walls emerald token (kept for existing callers).
pub const OPTIMAL_EMERALD: Color32 = colors::EMERALD;

/// Returns the same color with an explicit alpha channel.
#[inline]
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_tokens_match_design_md() {
        assert_eq!(colors::BG_WINDOW, Color32::from_rgb(0x09, 0x0D, 0x12));
        assert_eq!(colors::BG_CARD, Color32::from_rgb(0x0F, 0x15, 0x1D));
        assert_eq!(colors::BORDER, Color32::from_rgb(0x1E, 0x29, 0x3B));
        assert_eq!(colors::ELEVATED, Color32::from_rgb(0x15, 0x1D, 0x28));
        assert_eq!(colors::ACCENT_CYAN, Color32::from_rgb(0x22, 0xD3, 0xEE));
        assert_eq!(colors::ACCENT_RED, Color32::from_rgb(0xEF, 0x44, 0x44));
        let clear = with_alpha(colors::ACCENT_CYAN, 0);
        assert_eq!(clear.a(), 0);
    }
}
