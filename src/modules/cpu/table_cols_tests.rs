//! CPU column engine tests (companion of table_cols).
use super::*;

fn check(w: &ColWidths, avail: f32) {
    let vis = visible_cols(avail);
    let target = avail.max(visible_min_sum(&vis));
    for i in 0..COL_COUNT {
        if vis[i] {
            assert!(w[i] >= MIN_COL_W[i] - 0.001, "col {i} below min");
        } else {
            assert_eq!(w[i], 0.0, "hidden col {i} must collapse");
        }
    }
    assert!((w.iter().sum::<f32>() - target).abs() < 0.05, "sum mismatch at {avail}");
}

#[test]
fn engine_invariants() {
    for avail in [620.0_f32, 860.0, 1000.0, 1320.0, 1920.0] {
        let mut w = default_widths(avail);
        fit_column_widths(&mut w, avail);
        check(&w, avail);
    }
    let mut w = default_widths(1000.0);
    for (i, dx) in [(0, 20.0), (1, 30.0), (3, -25.0), (5, 40.0), (2, -50.0), (1, -25.0)] {
        apply_drag(&mut w, i, dx);
        check(&w, 1000.0);
    }
    let x = compute_col_x(100.0, &w);
    assert!(x[0] == 100.0);
    for i in 0..(COL_COUNT - 1) {
        assert!((x[i + 1] - (x[i] + w[i])).abs() < 0.001);
    }
    assert_eq!(truncate_name("abc", 260.0).as_ref(), "abc");
}

#[test]
fn narrow_widths_hide_optional_columns() {
    let vis = visible_cols(620.0);
    assert!(vis[COL_PID] && vis[COL_NAME] && vis[COL_CLONES] && vis[COL_CPU] && vis[COL_RAM]);
    assert!(!vis[COL_STATUS] && !vis[COL_DELTA] && !vis[COL_DISK] && !vis[COL_ECO]);
    let vis = visible_cols(1000.0);
    assert!(vis[COL_STATUS] && vis[COL_DELTA] && vis[COL_DISK]);
    assert!(!vis[COL_ECO]);
    let vis = visible_cols(1320.0);
    assert!(vis.iter().all(|v| *v));
    let mut w = default_widths(620.0);
    fit_column_widths(&mut w, 620.0);
    check(&w, 620.0);
    assert!(w[COL_NAME] > 200.0, "name should absorb the hidden-column space");
}

#[test]
fn drag_separator_1_left_gives_to_immediate_neighbor() {
    let mut w = default_widths(620.0);
    fit_column_widths(&mut w, 620.0);
    let before = w;
    apply_drag(&mut w, 1, -40.0);
    let freed = (before[COL_PID] - w[COL_PID]) + (before[COL_NAME] - w[COL_NAME]);
    let next = w.iter().enumerate().skip(2).find(|(_, v)| **v > 0.0).map(|(i, _)| i).unwrap();
    assert!((w[next] - before[next] - freed).abs() < 0.01);
}

#[test]
fn width_clamp_and_narrow_truncate() {
    assert_eq!(truncate_name("hello", 10.0).as_ref(), "...");
    assert_eq!(truncate_name("hello", 0.0).as_ref(), "...");
    assert_eq!(truncate_name("hello", 13.9).as_ref(), "...");
}

#[test]
fn drag_keeps_the_last_valid_pointer_position() {
    assert_eq!(drag_dx(Some(120.0), None, 100.0), Some(20.0));
    assert_eq!(drag_dx(None, Some(130.0), 100.0), Some(30.0), "reuse the last valid px");
    assert_eq!(drag_dx(None, None, 100.0), None, "no valid px means no snap-back");
    assert_eq!(drag_dx(Some(f32::NAN), Some(140.0), 100.0), Some(40.0));
    assert_eq!(drag_dx(Some(f32::INFINITY), None, 100.0), None);
}

#[test]
fn column_slugs_stay_unique_and_resolve() {
    assert_eq!(COL_SLUGS.len(), COL_COUNT);
    assert_eq!(col_from_slug("name"), Some(COL_NAME));
    assert_eq!(col_from_slug(" eco "), Some(COL_ECO));
    assert_eq!(col_from_slug("future"), None);
}

#[test]
fn every_column_drag_preserves_the_total_width() {
    for avail in [860.0_f32, 1280.0, 1600.0] {
        let base = default_widths(avail);
        let total: f32 = base.iter().sum();
        for i in 0..COL_COUNT {
            if base[i] <= 0.0 {
                continue;
            }
            for dx in [40.0_f32, -40.0] {
                let mut w = base;
                apply_drag(&mut w, i, dx);
                assert!(
                    (w.iter().sum::<f32>() - total).abs() <= 1.0,
                    "col {i} dx {dx} at {avail} changed the total"
                );
                assert!(w.iter().all(|x| *x >= 0.0), "col {i} went negative");
            }
        }
    }
}

#[test]
fn autofit_never_goes_below_the_minimum_widths() {
    let mut w = default_widths(1280.0);
    let rows = vec![ProcessCpuItem::new(
        1,
        std::sync::Arc::from("a-very-long-process-name-with-many-characters.exe"),
        1.0,
        4096,
        None,
    )];
    for i in 0..COL_COUNT {
        autofit_widths(&mut w, i, &rows);
    }
    for i in 0..COL_COUNT {
        if w[i] > 0.0 {
            assert!(w[i] >= MIN_COL_W[i], "col {i} below its minimum");
        }
    }
}
