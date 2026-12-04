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
pub const SIDEBAR_W: f32 = 300.0;
pub const SIDEBAR_W_MED: f32 = 240.0;
pub const SIDEBAR_W_NARROW: f32 = 216.0;
pub const PAGE_MARGIN: f32 = 12.0;

/// Top bar height for the live window; the 60 px design value is for tall 1600+.
pub fn top_bar_h(width: f32, height: f32) -> f32 {
    if height < 800.0 {
        44.0
    } else if width >= 1440.0 {
        56.0
    } else {
        48.0
    }
}

/// Status bar height; keeps 24 px controls uncropped on low laptops.
pub fn status_bar_h(height: f32) -> f32 {
    if height < 800.0 {
        34.0
    } else if height >= 950.0 {
        40.0
    } else {
        38.0
    }
}

/// Clear height inside the status bar after its vertical inner margins.
pub fn status_bar_content_h(bar_h: f32) -> f32 {
    (bar_h - 2.0 * SPACE_XS).max(0.0)
}

/// Compact tab strip height; fixed so its 20 px pills never crop.
pub fn compact_tabs_h() -> f32 {
    38.0
}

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
        Breakpoint::Medium => SIDEBAR_W_MED,
        Breakpoint::Wide => SIDEBAR_W,
    }
}

/// Vertical band for short laptop screens and tall desktops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeightClass {
    Compact,
    Normal,
    Tall,
}

/// Live windows are usually 720-980 px tall, not the 1280 px design canvas.
pub fn height_class(height: f32) -> HeightClass {
    if !height.is_finite() {
        return HeightClass::Normal;
    }
    if height < 800.0 {
        HeightClass::Compact
    } else if height < 950.0 {
        HeightClass::Normal
    } else {
        HeightClass::Tall
    }
}

/// Pages scroll below the tall band so nothing is cut off at the bottom.
pub fn page_scrolls(height: f32) -> bool {
    height.is_finite() && height < 950.0
}

/// Plot height that gives the header and cards room on short screens.
pub fn chart_plot_h(avail_h: f32, screen_h: f32) -> f32 {
    let avail = if avail_h.is_finite() { avail_h.max(0.0) } else { 0.0 };
    let (min, max) = match height_class(screen_h) {
        HeightClass::Compact => (140.0, 200.0),
        HeightClass::Normal => (180.0, 280.0),
        HeightClass::Tall => (200.0, 360.0),
    };
    (avail - 6.0).clamp(min, max)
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
        assert_eq!(sidebar_width(1600.0), 300.0);
        assert_eq!(sidebar_width(1280.0), 240.0);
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

    #[test]
    fn height_bands_match_live_screens() {
        assert_eq!(height_class(719.0), HeightClass::Compact);
        assert_eq!(height_class(720.0), HeightClass::Compact);
        assert_eq!(height_class(800.0), HeightClass::Normal);
        assert_eq!(height_class(949.0), HeightClass::Normal);
        assert_eq!(height_class(950.0), HeightClass::Tall);
        assert_eq!(height_class(1280.0), HeightClass::Tall);
        assert_eq!(height_class(f32::NAN), HeightClass::Normal);
        assert!(page_scrolls(800.0));
        assert!(!page_scrolls(950.0));
        assert!(!page_scrolls(f32::NAN));
    }

    #[test]
    fn status_bar_leaves_room_for_controls() {
        assert_eq!(status_bar_h(700.0), 34.0);
        assert_eq!(status_bar_h(800.0), 38.0);
        assert_eq!(status_bar_h(950.0), 40.0);
        for bar_h in [34.0, 38.0, 40.0] {
            assert!(status_bar_content_h(bar_h) >= 24.0, "bar_h {bar_h}");
        }
    }

    #[test]
    fn compact_tabs_height_is_fixed() {
        assert_eq!(compact_tabs_h(), 38.0);
        assert!(compact_tabs_h() >= 24.0);
    }

    #[test]
    fn chart_height_shrinks_before_the_page_does() {
        assert_eq!(chart_plot_h(1000.0, 1280.0), 360.0);
        assert_eq!(chart_plot_h(1000.0, 900.0), 280.0);
        assert_eq!(chart_plot_h(1000.0, 700.0), 200.0);
        assert!(chart_plot_h(100.0, 700.0) >= 140.0);
        assert!(chart_plot_h(0.0, 1280.0) >= 200.0);
        assert!(chart_plot_h(f32::NAN, 1280.0) >= 200.0);
    }
}
