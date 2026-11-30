//! Storage history tests (companion of storage/history).
use super::*;

#[test]
fn history_push_and_window() {
    let mut h = StorageHistory::new();
    assert!(h.is_empty());
    for i in 0..5u32 {
        h.push(i as f64, i as f32, (i * 10) as f32);
    }
    assert_eq!(h.len(), 5);
    let (r, w) = h.series_points(60);
    assert_eq!(r.len(), 5);
    assert_eq!(w.len(), 5);
    assert_eq!(r[0][1], 0.0);
    assert_eq!(r[4][1], 4.0);
    assert_eq!(r[4][0], 0.0);
    assert!(r[0][0] < r[4][0]);
    let (r2, _) = h.series_points(2);
    assert_eq!(r2.len(), 3);
    assert_eq!(r2[0][1], 2.0);
    let (re, _) = StorageHistory::new().series_points(60);
    assert!(re.is_empty());
    let (r3, _) = h.series_points(60);
    assert_eq!(r3.len(), 5);
    assert_eq!(r3[0][1], 0.0);
}

#[test]
fn history_evicts_oldest_past_capacity() {
    let mut h = StorageHistory::new();
    for i in 0..1925u32 {
        h.push(i as f64, i as f32, 1.0);
    }
    assert_eq!(h.len(), 1920);
    let (r, _) = h.series_points(2000);
    assert_eq!(r.len(), 920);
    assert_eq!(r.last().unwrap()[1], 1924.0);
}

#[test]
fn per_disk_series_is_separate() {
    let mut h = StorageHistory::new();
    for i in 0..5u32 {
        h.push(i as f64, 10.0, 5.0);
        h.push_disk(0, i as f64, i as f32, (i * 2) as f32);
        h.push_disk(1, i as f64, 100.0, 0.0);
    }
    let (r, w) = h.series_points_scoped(Some(0), 60);
    assert_eq!(r.len(), 5);
    assert_eq!(r[4][1], 4.0);
    assert_eq!(w[4][1], 8.0);
    let (r1, _) = h.series_points_scoped(Some(1), 60);
    assert_eq!(r1[4][1], 100.0);
    let (all, _) = h.series_points_scoped(None, 60);
    assert_eq!(all[4][1], 10.0);
    let (missing, _) = h.series_points_scoped(Some(7), 60);
    assert!(missing.is_empty());
}

#[test]
fn gap_anchor_inserts_zero_points() {
    let mut h = StorageHistory::new();
    h.push(0.0, 5.0, 1.0);
    h.push(10.0, 7.0, 2.0);
    let (r, w) = h.series_points(60);
    assert_eq!(r.len(), 4);
    assert_eq!(w.len(), 4);
    assert_eq!(r[1][1], 0.0);
    assert_eq!(r[2][1], 0.0);
    assert_eq!(w[1][1], 0.0);
    assert_eq!(w[2][1], 0.0);
}

#[test]
fn window_scoped_peak_uses_max_not_sum() {
    let mut h = StorageHistory::new();
    for i in 0..10u32 {
        h.push(i as f64, 300.0, 300.0);
    }
    assert_eq!(h.window_peak_scoped(None, 60), 300.0);
    assert_eq!(h.window_peak_scoped(None, 300), 300.0);
    assert_eq!(h.window_peak_scoped(None, 900), 300.0);
    h.push(100.0, 500.0, 100.0);
    assert_eq!(h.window_peak_scoped(None, 5), 500.0);
    assert_eq!(h.window_peak_scoped(None, 60), 500.0);
}

#[test]
fn per_disk_cap_evicts_earliest() {
    let mut h = StorageHistory::new();
    (0..33u32).for_each(|i| h.push_disk(i, i as f64, 1.0, 1.0));
    assert!(h.per_disk.len() == 32 && !h.per_disk.contains_key(&0));
    assert!(h.per_disk.contains_key(&1) && h.per_disk.contains_key(&32));
}

#[test]
fn spark_and_chart_windows_keep_both_cached() {
    let mut h = StorageHistory::new();
    for i in 0..10u32 {
        h.push(i as f64, 1.0, 2.0);
    }
    let (r60, _) = h.series_points_scoped(None, 60);
    let (r300, _) = h.series_points_scoped(None, 300);
    let (r60_again, _) = h.series_points_scoped(None, 60);
    let (r300_again, _) = h.series_points_scoped(None, 300);
    assert!(Arc::ptr_eq(&r60, &r60_again), "60 s sparkline stays cached");
    assert!(Arc::ptr_eq(&r300, &r300_again), "300 s chart stays cached");
}

#[test]
fn pause_across_the_cutoff_is_not_bridged() {
    let mut h = StorageHistory::new();
    h.push(18.0, 999.0, 999.0);
    for i in 30..=80 {
        h.push(i as f64, 7.0, 7.0);
    }
    let (r, _) = h.series_points(60);
    assert_eq!(r[0][1], 7.0, "the stale pre-window sample is not glued to the cutoff");
    assert!(r[0][0] > -1.0);
}
