//! Cockpit graphic primitives facade.
//! Implementations live in `pill.rs`, `sparkline.rs` and `progress.rs`.

pub use crate::ui::pill::{
    draw_status_dot, pill_badge, pill_badge_tight, pill_button, pill_toggle, status_chip,
};
pub use crate::ui::progress::{
    cyber_accent, draw_cyber_corner_brackets, draw_tactical_ticks, mini_progress,
};
pub use crate::ui::sparkline::draw_sparkline;
