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
fn test_process_cpu_item_formatting() {
    let mut item = ProcessCpuItem::new(1234, Arc::from("test.exe"), 15.0, 1024 * 1024 * 100, None);
    assert_eq!(item.cpu_text.as_ref(), "15.0%");
    assert_eq!(item.ram_text.as_ref(), "100.00 MB");
    assert_eq!(item.pid_text.as_ref(), "1234");
    assert_eq!(item.clone_text.as_ref(), "1x");
    assert!(!item.is_cpu_hog);
    item.update_formatted();
    assert_eq!(item.cpu_text.as_ref(), "15.0%");
    item.cpu_pct = 50.0;
    item.update_formatted();
    assert_eq!(item.cpu_text.as_ref(), "50.0%");
    assert!(item.is_cpu_hog);
    item.ram_bytes = 1024 * 1024 * 200;
    item.update_formatted();
    assert_eq!(item.ram_text.as_ref(), "200.00 MB");
    item.clone_count = 5;
    item.update_formatted();
    assert_eq!(item.clone_text.as_ref(), "5x");
}
#[test]
fn item_clamps_nonfinite_cpu() {
    for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -5.0] {
        let item = ProcessCpuItem::new(1, Arc::from("a.exe"), v, 1024, None);
        assert!(item.cpu_pct >= 0.0 && item.cpu_pct <= 100.0, "v={v}");
    }
    let nan = ProcessCpuItem::new(1, Arc::from("a.exe"), f32::NAN, 1024, None);
    assert_eq!(nan.cpu_pct, 0.0);
    assert_eq!(nan.cpu_text.as_ref(), "0.0%");
    let neg = ProcessCpuItem::new(1, Arc::from("a.exe"), -5.0, 1024, None);
    assert_eq!(neg.cpu_pct, 0.0);
    let raw = RawProcessCpuRow {
        pid: 2,
        name: Arc::from("b.exe"),
        cpu_usage: f32::INFINITY,
        raw_cpu_usage: 0.0,
        ram_bytes: 2048,
        disk_read_mb_s: 0.0,
        disk_write_mb_s: 0.0,
        eco_qos: None,
        exe_path: None,
        drive_letter: None,
        creation_time: None,
        start_time: 0,
        parent_pid: None,
        command_line: None,
        user: None,
    };
    let item = ProcessCpuItem::from_raw(&raw);
    assert_eq!(item.cpu_pct, 0.0);
    assert_eq!(item.cpu_text.as_ref(), "0.0%");
    let raw2 = RawProcessCpuRow { cpu_usage: 150.0, raw_cpu_usage: 150.0, ..raw.clone() };
    let item2 = ProcessCpuItem::from_raw(&raw2);
    assert_eq!(item2.cpu_pct, 100.0);
    assert_eq!(item2.cpu_text.as_ref(), "100.0%");
}

#[test]
fn test_is_process_cpu_hog() {
    assert!(is_process_cpu_hog(20.0, 10.0));
    assert!(is_process_cpu_hog(3.6, 90.0));
    assert!(!is_process_cpu_hog(3.6, 80.0));
    assert!(!is_process_cpu_hog(10.0, 10.0));
}

#[test]
fn test_update_formatted_ignores_small_jitter() {
    let mut item = ProcessCpuItem::new(1, Arc::from("a.exe"), 10.0, 1024, None);
    item.update_formatted();
    let before = Arc::clone(&item.cpu_text);
    item.cpu_pct = 10.04;
    item.update_formatted();
    assert_eq!(item.cpu_text, before);
    item.cpu_pct = 10.10;
    item.update_formatted();
    assert_ne!(item.cpu_text.as_ref(), before.as_ref());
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
    let item = ProcessCpuItem::default();
    assert_eq!(item.id(), ProcessId::new(0, 0));
}

#[test]
fn formatted_cpu_refreshes_when_a_small_move_crosses_the_rounding_boundary() {
    let mut item = ProcessCpuItem::new(1, Arc::from("a.exe"), 10.0, 1024, None);
    item.cpu_pct = 10.06;
    item.update_formatted();
    assert_eq!(item.cpu_text.as_ref(), "10.1%");
    // 10.049 is only 0.011 away from the previous sample, but the rendered value
    // is 10.0%, so a fixed 0.05 epsilon would leave the stale label on screen.
    item.cpu_pct = 10.049;
    item.update_formatted();
    assert_eq!(item.cpu_text.as_ref(), "10.0%");
}

#[test]
fn formatted_disk_io_refreshes_across_the_same_boundary() {
    let mut item = ProcessCpuItem::new(1, Arc::from("a.exe"), 10.0, 1024, None);
    item.disk_read_mb_s = 0.06;
    item.update_formatted();
    assert_eq!(item.disk_io_text.as_ref(), "0.1 MB/s");
    item.disk_read_mb_s = 0.049;
    item.update_formatted();
    assert_eq!(item.disk_io_text.as_ref(), "0.0 MB/s");
}
