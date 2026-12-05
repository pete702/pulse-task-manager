//! Outlier rules: priority, thresholds, ties and the no-culprit case.
use std::sync::Arc;

use crate::modules::cpu::model::ProcessId;

use super::model::{
    FleetMember, OutlierKind, OUTLIER_CPU_FLEET_MIN_PCT, OUTLIER_DISK_FLEET_MIN_MB_S,
    OUTLIER_GROWTH_MIN_BYTES_PER_SEC,
};
use super::outlier::select_outliers;

const MB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MB;

fn member(pid: u32, cpu: f32, ram: u64, delta: i64, disk: f32, leak: Option<u32>) -> FleetMember {
    FleetMember {
        id: ProcessId::new(pid, u64::from(pid)),
        pid,
        name: Arc::from(format!("p{pid}.exe")),
        cpu_pct: cpu,
        raw_cpu_pct: cpu,
        ram_bytes: ram,
        delta_bytes_per_sec: delta,
        disk_read_mb_s: disk,
        disk_write_mb_s: 0.0,
        gpu_pct: None,
        eco: None,
        suspended: false,
        is_hog: false,
        leak_rate: leak,
        creation_time: Some(1000 + u64::from(pid)),
        exe_path: None,
        user: None,
        parent_pid: None,
        protected: false,
    }
}

#[test]
fn one_member_never_has_an_outlier() {
    let rows = [member(1, 90.0, GIB, 0, 10.0, Some(9))];
    assert!(select_outliers(&rows, 90.0, GIB, 10.0).is_empty());
}

#[test]
fn leak_outranks_a_larger_ram_share() {
    let rows = [member(1, 0.0, 900 * MB, 0, 0.0, Some(2)), member(2, 0.0, 100 * MB, 0, 0.0, None)];
    let out = select_outliers(&rows, 0.0, GIB, 0.0);
    assert_eq!(out[0].kind, OutlierKind::Leak);
    assert_eq!(out[0].member.pid, 1);
}

#[test]
fn growth_needs_absolute_floor_and_share() {
    let growing =
        [member(1, 0.0, 0, 8 * MB as i64, 0.0, None), member(2, 0.0, 0, 2 * MB as i64, 0.0, None)];
    let out = select_outliers(&growing, 0.0, 0, 0.0);
    assert_eq!(out[0].kind, OutlierKind::Growth);
    assert_eq!(out[0].member.pid, 1);

    let below_floor = [
        member(1, 0.0, 0, OUTLIER_GROWTH_MIN_BYTES_PER_SEC - 1, 0.0, None),
        member(2, 0.0, 0, 0, 0.0, None),
    ];
    assert!(select_outliers(&below_floor, 0.0, 0, 0.0).is_empty());

    let below_share =
        [member(1, 0.0, 0, 6 * MB as i64, 0.0, None), member(2, 0.0, 0, 4 * MB as i64, 0.0, None)];
    assert!(select_outliers(&below_share, 0.0, 0, 0.0).is_empty());
}

#[test]
fn ram_needs_a_large_enough_fleet_and_share() {
    let rows = [member(1, 0.0, 200 * MB, 0, 0.0, None), member(2, 0.0, 100 * MB, 0, 0.0, None)];
    assert_eq!(select_outliers(&rows, 0.0, 300 * MB, 0.0)[0].kind, OutlierKind::Ram);
    let tiny = [member(1, 0.0, 200, 0, 0.0, None), member(2, 0.0, 100, 0, 0.0, None)];
    assert!(select_outliers(&tiny, 0.0, 300, 0.0).is_empty());
    let shared = [member(1, 0.0, 50 * MB, 0, 0.0, None), member(2, 0.0, 50 * MB, 0, 0.0, None)];
    assert!(select_outliers(&shared, 0.0, 100 * MB, 0.0).is_empty());
}

#[test]
fn cpu_needs_a_busy_fleet_and_share() {
    let rows = [member(1, 7.0, 0, 0, 0.0, None), member(2, 3.0, 0, 0, 0.0, None)];
    assert_eq!(select_outliers(&rows, 10.0, 0, 0.0)[0].kind, OutlierKind::Cpu);
    assert!(select_outliers(&rows, OUTLIER_CPU_FLEET_MIN_PCT - 0.1, 0, 0.0).is_empty());
    let shared = [member(1, 5.0, 0, 0, 0.0, None), member(2, 5.0, 0, 0, 0.0, None)];
    assert!(select_outliers(&shared, 10.0, 0, 0.0).is_empty());
}

#[test]
fn disk_needs_a_busy_fleet_and_share() {
    let rows = [member(1, 0.0, 0, 0, 0.7, None), member(2, 0.0, 0, 0, 0.3, None)];
    assert_eq!(select_outliers(&rows, 0.0, 0, 1.0)[0].kind, OutlierKind::Disk);
    assert!(select_outliers(&rows, 0.0, 0, OUTLIER_DISK_FLEET_MIN_MB_S - 0.01).is_empty());
    let shared = [member(1, 0.0, 0, 0, 0.5, None), member(2, 0.0, 0, 0, 0.5, None)];
    assert!(select_outliers(&shared, 0.0, 0, 1.0).is_empty());
}

#[test]
fn priority_order_is_leak_growth_ram_cpu_disk_and_top_two_survive() {
    let rows = [
        member(1, 0.0, 0, 0, 0.0, Some(2)),
        member(2, 0.0, 0, 3 * MB as i64, 0.0, None),
        member(3, 0.0, 800 * MB, 0, 0.0, None),
        member(4, 7.0, 0, 0, 0.0, None),
        member(5, 0.0, 0, 0, 0.7, None),
    ];
    let out = select_outliers(&rows, 10.0, GIB, 1.0);
    assert_eq!(out.len(), 2, "the UI may show !2");
    assert_eq!(out[0].kind, OutlierKind::Leak);
    assert_eq!(out[1].kind, OutlierKind::Growth);
    assert_eq!((out[0].member.pid, out[1].member.pid), (1, 2));
}

#[test]
fn equal_candidates_tie_break_by_pid() {
    let rows = [member(8, 0.0, 0, 0, 0.0, Some(2)), member(3, 0.0, 0, 0, 0.0, Some(2))];
    let out = select_outliers(&rows, 0.0, 0, 0.0);
    assert_eq!((out[0].member.pid, out[1].member.pid), (3, 8));
}

#[test]
fn balanced_fleet_has_no_invented_culprit() {
    let rows = [member(1, 2.5, 50 * MB, 0, 0.25, None), member(2, 2.5, 50 * MB, 0, 0.25, None)];
    assert!(select_outliers(&rows, 5.0, 100 * MB, 0.5).is_empty());
}
