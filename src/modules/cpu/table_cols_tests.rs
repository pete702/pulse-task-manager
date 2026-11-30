//! CPU column engine tests (companion of table_cols).
use super::*;

fn check(w: &[f32; 7], avail: f32) {
    for i in 0..7 {
        assert!(w[i] >= MIN_COL_W[i] - 0.001, "col {i} below min");
    }
    assert!((w.iter().sum::<f32>() - avail.max(MIN_SUM)).abs() < 0.05);
}

fn assert_width_clamp_and_narrow_truncate() {
    for avail in [601.0_f32, 860.0, 1200.0, 1920.0] {
        let mut w = default_widths(avail);
        fit_column_widths(&mut w, avail);
        let sum: f32 = w.iter().sum();
        assert!((sum - avail.max(MIN_SUM)).abs() < 0.1);
        for i in 0..7 {
            assert!(w[i] >= MIN_COL_W[i] - 0.001);
        }
    }
    assert_eq!(truncate_name("hello", 10.0).as_ref(), "...");
    assert_eq!(truncate_name("hello", 0.0).as_ref(), "...");
    assert_eq!(truncate_name("hello", 13.9).as_ref(), "...");
}

#[test]
fn engine_invariants() {
    let mut w = default_widths(860.0);
    fit_column_widths(&mut w, 860.0);
    check(&w, 860.0);
    let mut w = default_widths(1920.0);
    fit_column_widths(&mut w, 1920.0);
    check(&w, 1920.0);
    let mut w = default_widths(1000.0);
    for (i, dx) in [(0, 20.0), (1, 30.0), (3, -25.0), (5, 40.0), (2, -50.0), (1, -25.0)] {
        apply_drag(&mut w, i, dx);
        check(&w, 1000.0);
    }
    let mut w = default_widths(860.0);
    fit_column_widths(&mut w, 1200.0);
    check(&w, 1200.0);
    let x = compute_col_x(100.0, &w);
    assert!(x[0] == 100.0);
    for i in 0..6 {
        assert!((x[i + 1] - (x[i] + w[i])).abs() < 0.001);
    }
    let (before0, before1, before2) = (w[0], w[1], w[2]);
    let before_rest = [w[3], w[4], w[5], w[6]];
    apply_drag(&mut w, 1, -40.0);
    let freed = (before0 - w[0]) + (before1 - w[1]);
    assert_eq!([w[3], w[4], w[5], w[6]], before_rest);
    assert!((w[2] - before2 - freed).abs() < 0.01);
    assert_eq!(truncate_name("abc", 260.0).as_ref(), "abc");
}

#[test]
fn drag_separator_1_left_gives_to_immediate_neighbor() {
    let mut w = default_widths(1000.0);
    fit_column_widths(&mut w, 1000.0);
    let before = w;
    apply_drag(&mut w, 1, -40.0);
    let freed = (before[0] - w[0]) + (before[1] - w[1]);
    assert!((w[2] - before[2] - freed).abs() < 0.01);
    assert_eq!([w[3], w[4], w[5], w[6]], [before[3], before[4], before[5], before[6]]);
}

#[test]
fn width_clamp_and_narrow_truncate() {
    assert_width_clamp_and_narrow_truncate();
}

#[test]
fn drag_keeps_the_last_valid_pointer_position() {
    assert_eq!(drag_dx(Some(120.0), None, 100.0), Some(20.0));
    assert_eq!(drag_dx(None, Some(130.0), 100.0), Some(30.0), "reuse the last valid px");
    assert_eq!(drag_dx(None, None, 100.0), None, "no valid px means no snap-back");
    assert_eq!(drag_dx(Some(f32::NAN), Some(140.0), 100.0), Some(40.0));
    assert_eq!(drag_dx(Some(f32::INFINITY), None, 100.0), None);
}
