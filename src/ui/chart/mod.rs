//! Shared chart presentation layer: frame, axes, legend, scanner, style.
//! Data preparation and gap semantics stay in each chart module.

pub mod axes;
pub mod header;
pub mod legend;
pub mod scanner;
pub mod series;
pub mod style;
pub mod window;

pub use axes::{draw_percent_y, draw_time_x, draw_value_y};
pub use header::{draw_header, HeaderChip};
pub use legend::{draw_legend, LegendItem};
pub use scanner::{draw_scanner, ScannerSeries};
pub use series::{add_series, scanner_points};
pub use style::{apply_plot_visuals, PLOT_MIN_H};
pub use window::{from_secs, seconds};
