//! Network history tests (companion of network/history).
use super::*;

#[test]
fn none_ping_never_becomes_zero() {
    let mut h = NetworkHistory::new();
    h.push(0.0, 1.0, 1.0, None, None);
    h.push(1.0, 2.0, 2.0, Some(20.0), Some(2.0));
    h.push(2.0, 3.0, 3.0, None, None);
    assert_eq!(h.len(), 3);
    let (ping, jitter) = h.latency_series(60);
    assert!(ping.iter().any(|p| p[1] == 20.0));
    assert!(ping.iter().any(|p| p[1].is_nan()));
    assert!(ping.iter().all(|p| p[1] != 0.0));
    assert_eq!(ping.len(), jitter.len());
    assert!(jitter.iter().any(|p| p[1].is_nan()));
}

#[test]
fn per_adapter_series_is_separate() {
    let mut h = NetworkHistory::new();
    for i in 0..5u32 {
        h.push(i as f64, 10.0, 5.0, Some(10.0), Some(1.0));
        h.push_adapter("Eth", i as f64, i as f32, (i * 2) as f32);
        h.push_adapter("Wifi", i as f64, 100.0, 0.0);
    }
    let (rx, tx) = h.traffic_series_scoped(Some("Eth"), 60);
    assert_eq!(rx.len(), 5);
    assert_eq!(rx[4][1], 4.0);
    assert_eq!(tx[4][1], 8.0);
    let (rx2, _) = h.traffic_series_scoped(Some("Wifi"), 60);
    assert_eq!(rx2[4][1], 100.0);
    let (all_rx, _) = h.traffic_series_scoped(None, 60);
    assert_eq!(all_rx.len(), 5);
    assert_eq!(all_rx[4][1], 10.0);
}

#[test]
fn long_latency_gaps_use_nan_not_zero() {
    let mut h = NetworkHistory::new();
    h.push(0.0, 1.0, 1.0, Some(20.0), Some(2.0));
    // 10 s gap: beyond the 4.5 s anchoring threshold.
    h.push(10.0, 1.0, 1.0, Some(30.0), Some(3.0));
    let (ping, jitter) = h.latency_series(60);
    assert!(ping.iter().any(|p| p[1].is_nan()), "latency gaps must be NaN, never 0");
    assert!(jitter.iter().any(|p| p[1].is_nan()));
    assert!(ping.iter().all(|p| p[1] != 0.0), "a zero would draw a fake flat line");
    // Traffic keeps its zero anchors so the area fill stays anchored at the axis.
    let (rx, _) = h.traffic_series_scoped(None, 60);
    assert!(rx.iter().any(|p| p[1] == 0.0), "traffic gaps remain 0.0 anchors");
}

#[test]
fn per_adapter_cap_evicts_oldest_only() {
    let mut h = NetworkHistory::new();
    (0..33u32).for_each(|i| h.push_adapter(&format!("a{i}"), i as f64, 1.0, 1.0));
    assert!(h.per_adapter.len() == 32 && !h.per_adapter.contains_key("a0"));
    assert!(h.per_adapter.contains_key("a1") && h.per_adapter.contains_key("a32"));
}

#[test]
fn spark_and_chart_windows_keep_both_traffic_series_cached() {
    let mut h = NetworkHistory::new();
    for i in 0..10u32 {
        h.push(i as f64, 1.0, 2.0, Some(10.0), Some(1.0));
    }
    let (rx60, _) = h.traffic_series_scoped(None, 60);
    let (rx300, _) = h.traffic_series_scoped(None, 300);
    let (rx60_again, _) = h.traffic_series_scoped(None, 60);
    let (rx300_again, _) = h.traffic_series_scoped(None, 300);
    assert!(Arc::ptr_eq(&rx60, &rx60_again), "60 s sparkline stays cached");
    assert!(Arc::ptr_eq(&rx300, &rx300_again), "300 s chart stays cached");
}

#[test]
fn pause_across_the_latency_cutoff_is_not_bridged() {
    let mut h = NetworkHistory::new();
    h.push(18.0, 1.0, 1.0, Some(20.0), Some(2.0));
    for i in 30..=80 {
        h.push(i as f64, 1.0, 1.0, Some(30.0), Some(2.0));
    }
    let (ping, _) = h.latency_series(60);
    assert_eq!(ping[0][1], 30.0, "the stale pre-window RTT is not glued to the cutoff");
    assert!(ping[0][0] > -1.0);
}

#[test]
fn pause_across_the_traffic_cutoff_is_not_bridged() {
    let mut h = NetworkHistory::new();
    h.push(18.0, 999.0, 999.0, None, None);
    for i in 30..=80 {
        h.push(i as f64, 7.0, 7.0, None, None);
    }
    let (rx, tx) = h.traffic_series_scoped(None, 60);
    assert_eq!((rx[0][1], tx[0][1]), (7.0, 7.0));
    assert!(rx[0][0] > -1.0);
}
