//! CPU module -- 1920-sample (15m @ 2 Hz) dual-series history, process telemetry, and UI.

pub mod bottleneck_card;
pub mod chart_axis;
pub mod chart_view;
pub mod collector;
pub mod collector_cpu;
pub mod collector_eco;
pub mod core_grid;
pub mod history;
pub mod model;
pub mod page;
pub mod proc_meta;
pub mod quick_filter;
pub mod table_state;
pub mod table_tools;
pub mod table_tree;
pub mod top_cards;
pub mod total_load_card;
