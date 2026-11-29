//! Network module: esports latency verdict plus adapter telemetry.

pub mod cards;
pub mod chart_hud;
pub mod chart_view;
pub mod collector;
pub mod grade;
pub mod history;
pub mod latency_probe;
pub mod latency_probe_handle;
pub mod latency_probe_net;
pub mod model;
pub mod view;

#[cfg(test)]
#[path = "view_tests.rs"]
mod view_tests;
