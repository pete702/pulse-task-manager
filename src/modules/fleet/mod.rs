//! Fleets: applications as first-class units, with one outlier and coverage.
pub mod build;
pub mod model;
mod outlier;
mod selftest;
pub mod view;
mod view_action_ui;
pub mod view_actions;
mod view_keys;
mod view_nav;
mod view_row;
pub mod view_state;
mod view_status;
mod view_text;
pub mod view_truth;
mod view_truth_ui;

pub use selftest::run_selftest;

#[cfg(test)]
#[path = "build_tests.rs"]
mod build_tests;
#[cfg(test)]
#[path = "model_tests.rs"]
mod model_tests;
#[cfg(test)]
#[path = "outlier_tests.rs"]
mod outlier_tests;
#[cfg(test)]
#[path = "view_status_tests.rs"]
mod view_status_tests;
#[cfg(test)]
#[path = "view_tests.rs"]
mod view_tests;
#[cfg(test)]
#[path = "view_truth_tests.rs"]
mod view_truth_tests;
