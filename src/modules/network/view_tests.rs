//! Network view tests: chart mode/window state and probe KPI masking.
use super::view::{probe_kpis, ChartMode, NetworkViewState};
use crate::modules::network::model::{ConnectionGrade, NetworkSnapshot};

#[test]
fn chart_mode_roundtrip_and_window_seconds() {
    let mut st = NetworkViewState::new();
    assert_eq!(st.chart_mode_value(), 0);
    st.set_chart_mode_value(2);
    assert_eq!(st.mode, ChartMode::Split);
    assert_eq!(st.chart_mode_value(), 2);
    st.set_chart_mode_value(1);
    assert_eq!(st.chart_mode_value(), 1);
    st.set_chart_mode_value(9);
    assert_eq!(st.mode, ChartMode::Traffic, "unknown values fall back to Traffic");
    st.set_window_secs(900);
    assert_eq!(st.window_secs(), 900);
    assert_eq!(st.window_secs, 900);
}

#[test]
fn scope_reset_clears_selection() {
    let mut st = NetworkViewState::new();
    st.selected = Some(std::sync::Arc::from("Eth0"));
    st.set_scope_all();
    assert_eq!(st.selected, None);
}

#[test]
fn disabled_probe_hides_latency_kpis() {
    let mut snap =
        NetworkSnapshot { ping_ms: Some(21.0), jitter_ms: Some(2.5), ..Default::default() };
    snap.probe_enabled = true;
    assert_eq!(probe_kpis(&snap), (Some(21.0), Some(2.5)));
    snap.probe_enabled = false;
    assert_eq!(probe_kpis(&snap), (None, None), "disabled probes must render --");
    // The grade is intentionally left to the caller, which maps it to ProbeDisabled.
    assert_ne!(snap.grade, ConnectionGrade::TournamentReady);
}
