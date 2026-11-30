//! Layout constants and pure responsive breakpoint helpers.

/// 4px base spacing scale.
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 6.0;
pub const SPACE_MD: f32 = 8.0;
pub const SPACE_LG: f32 = 12.0;

/// Radii from DESIGN.md.
pub const RADIUS_DEFAULT: f32 = 6.0;
pub const RADIUS_MD: f32 = 8.0;

/// Shell dimensions.
pub const TOP_BAR_H: f32 = 40.0;
pub const STATUS_BAR_H: f32 = 28.0;
pub const SIDEBAR_W: f32 = 256.0;
pub const SIDEBAR_W_NARROW: f32 = 216.0;
pub const PAGE_MARGIN: f32 = 12.0;

/// Mini-HUD geometry.
pub const MINI_HUD_W: f32 = 330.0;
pub const MINI_HUD_H: f32 = 124.0;
pub const MINI_HUD_CARD_GAP: f32 = 6.0;

/// Three responsive bands from the design plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breakpoint {
    Compact,
    Medium,
    Wide,
}

/// Wide at 1440+, medium from 1024, compact below.
pub const fn breakpoint(width: f32) -> Breakpoint {
    if width >= 1440.0 {
        Breakpoint::Wide
    } else if width >= 1024.0 {
        Breakpoint::Medium
    } else {
        Breakpoint::Compact
    }
}

/// Sidebar shrinks only below the first breakpoint.
pub const fn sidebar_width(width: f32) -> f32 {
    match breakpoint(width) {
        Breakpoint::Compact => SIDEBAR_W_NARROW,
        Breakpoint::Medium | Breakpoint::Wide => SIDEBAR_W,
    }
}

/// Three equal Mini-HUD cards with two fixed gaps.
pub const fn mini_hud_card_width(available: f32, gap: f32) -> f32 {
    let usable = available - gap * 2.0;
    if usable <= 0.0 {
        0.0
    } else {
        usable / 3.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakpoints_match_the_plan() {
        assert_eq!(breakpoint(1600.0), Breakpoint::Wide);
        assert_eq!(breakpoint(1440.0), Breakpoint::Wide);
        assert_eq!(breakpoint(1280.0), Breakpoint::Medium);
        assert_eq!(breakpoint(1024.0), Breakpoint::Medium);
        assert_eq!(breakpoint(860.0), Breakpoint::Compact);
        assert_eq!(sidebar_width(1600.0), 256.0);
        assert_eq!(sidebar_width(860.0), 216.0);
    }

    #[test]
    fn mini_hud_cards_fit_exactly() {
        let gap = MINI_HUD_CARD_GAP;
        let card = mini_hud_card_width(MINI_HUD_W - 16.0, gap);
        assert!(card > 0.0);
        assert!((card * 3.0 + gap * 2.0 - (MINI_HUD_W - 16.0)).abs() < 0.001);
        assert_eq!(mini_hud_card_width(4.0, 6.0), 0.0);
    }
}
