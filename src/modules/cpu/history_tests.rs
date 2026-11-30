//! Tests for the CPU history ring and windowed series (split from history.rs).

use super::*;
#[test]
fn test_cpu_history_push() {
    let mut h = CpuHistory::new();
    h.push(10.0, 20.0, 1.0);
    h.push(20.0, 30.0, 2.0);
    h.push(30.0, 40.0, 3.0);
    assert_eq!(h.len(), 3);
    assert_eq!(h.current_total_percent(), 30.0);
    assert_eq!(h.current_hottest_percent(), 40.0);
    assert_eq!(h.peak_total_percent, 30.0);
    assert_eq!(h.peak_hottest_percent, 40.0);
}
#[test]
fn test_cpu_history_windowed_output() {
    let mut h = CpuHistory::new();
    for i in 0..100 {
        h.push(i as f32 * 0.5, i as f32 * 0.3, i as f64);
    }
    assert!(!h.total_series(CpuChartWindow::OneMin).is_empty());
    assert!(!h.total_series(CpuChartWindow::FiveMin).is_empty());
    assert!(!h.total_series(CpuChartWindow::FifteenMin).is_empty());
}
#[test]
fn test_short_history_starts_at_first_sample() {
    let mut h = CpuHistory::new();
    for i in 0..10 {
        h.push(10.0, 20.0, i as f64 - 9.0);
    }
    let s = h.total_series(CpuChartWindow::OneMin);
    assert_eq!(s.first().map(|p| p[0]), Some(-9.0));
    assert_eq!(s.last().map(|p| p[0]), Some(0.0));
    let mut h2 = CpuHistory::new();
    for i in 0..70 {
        h2.push(i as f32, i as f32, i as f64);
    }
    let s2 = h2.total_series(CpuChartWindow::OneMin);
    assert_eq!(s2.first().map(|p| p[0]), Some(9.0));
    assert_eq!(s2.last().map(|p| p[0]), Some(69.0));
}
#[test]
fn pause_inserts_a_nan_gap_never_zero() {
    let mut h = CpuHistory::new();
    h.push(10.0, 20.0, 1.0);
    h.push(30.0, 40.0, 10.0);
    let s = h.total_series(CpuChartWindow::OneMin);
    assert!(s.iter().any(|p| p[1].is_nan()), "gap marker breaks the line");
    assert!(!s.iter().any(|p| p[1] == 0.0), "no fake 0% baseline");
}

#[test]
fn stale_pre_gap_point_is_not_glued_to_the_cutoff() {
    let mut h = CpuHistory::new();
    for t in (1..=5).chain(200..=210) {
        h.push(10.0, 20.0, t as f64);
    }
    let s = h.total_series(CpuChartWindow::OneMin);
    assert_eq!(s.first().map(|p| p[0]), Some(200.0), "no fake point at the 150s cutoff");
}

#[test]
fn pause_across_the_cutoff_is_not_bridged() {
    let mut h = CpuHistory::new();
    // 18.0 is just before the 1m cutoff (20.0); the next sample is 12 s later.
    h.push(40.0, 40.0, 18.0);
    for i in 30..=80 {
        h.push(70.0, 70.0, i as f64);
    }
    let s = h.total_series(CpuChartWindow::OneMin);
    assert_eq!(s.first().map(|p| p[0]), Some(30.0), "no line across the 12 s gap");
}

#[test]
fn test_duplicate_timestamp_ignored() {
    let mut h = CpuHistory::new();
    h.push(10.0, 20.0, 1.0);
    h.push(99.0, 99.0, 1.0);
    h.push(99.0, 99.0, 0.5);
    assert_eq!(h.len(), 1);
    assert_eq!(h.current_total_percent(), 10.0);
}
#[test]
fn test_peak_total_percent_decays_after_spike_evicted() {
    let mut h = CpuHistory::new();
    h.push(99.0, 50.0, 1.0);
    for i in 2..=(CPU_HISTORY_CAPACITY as i32 + 1) {
        h.push(10.0, 5.0, i as f64);
    }
    assert_eq!(h.len(), CPU_HISTORY_CAPACITY);
    assert_eq!(h.peak_total_percent, 10.0);
}
