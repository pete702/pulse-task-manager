//! Memory module for PULSE: RAM/swap collector, HUD view, chart, and safety helpers.

pub mod chart_axis;
pub mod chart_view;
pub mod collector;
pub mod composition;
pub mod constants;
pub mod delta_tracker;
#[cfg(test)]
pub mod delta_tracker_tests;
pub mod diagnostics;
pub mod formatters;
pub mod history;
#[cfg(test)]
pub mod history_tests;
pub mod leak_detector;
pub mod memory_table;
pub mod model;
pub mod model_conversions;
pub mod page;
pub mod process_spike;
pub mod top_cards;
pub mod view;

pub use crate::platform::handle::query_creation_time_by_pid;

#[cfg(test)]
mod chart_tests;
