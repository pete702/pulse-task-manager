//! Tests for CPU model.
use super::*;
#[test]
fn bottleneck_total_85_triggers() {
    let snap = CpuSnapshot { total_pct: 85.0, hottest_core_pct: 10.0, ..Default::default() };
    assert!(snap.single_thread_bottleneck());
}
#[test]
fn bottleneck_hottest_85_triggers() {
    let snap = CpuSnapshot { total_pct: 10.0, hottest_core_pct: 85.0, ..Default::default() };
    assert!(snap.single_thread_bottleneck());
}
#[test]
fn bottleneck_below_85_false() {
    let snap = CpuSnapshot { total_pct: 10.0, hottest_core_pct: 84.9, ..Default::default() };
    assert!(!snap.single_thread_bottleneck());
}
#[test]
fn test_hottest_core_detection() {
    let mut snap = CpuSnapshot {
        per_core_pct: Arc::from(vec![10.0, 95.0, 45.0, 30.0].into_boxed_slice()),
        ..Default::default()
    };
    let (idx, val) =
        snap.per_core_pct.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap_or((0, &0.0));
    assert_eq!(idx, 1);
    assert_eq!(*val, 95.0);
    snap.hottest_core_idx = idx;
    snap.hottest_core_pct = *val;
    assert_eq!(snap.hottest_core_idx, 1);
    assert_eq!(snap.hottest_core_pct, 95.0);
}

#[test]
fn test_is_process_cpu_hog() {
    assert!(is_process_cpu_hog(20.0, 10.0));
    assert!(is_process_cpu_hog(3.6, 90.0));
    assert!(!is_process_cpu_hog(3.6, 80.0));
    assert!(!is_process_cpu_hog(10.0, 10.0));
}

#[test]
fn process_identity_pairs_pid_with_start_time() {
    let row = RawProcessCpuRow { pid: 77, start_time: 1234, ..Default::default() };
    assert_eq!(row.id(), ProcessId::new(77, 1234));
    assert_ne!(
        ProcessId::new(77, 111),
        ProcessId::new(77, 222),
        "a reused PID must not compare equal to the original process"
    );
}
