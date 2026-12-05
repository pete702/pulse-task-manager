//! Pure tests for the shared consumer-table row model and formatters.

use super::*;

fn mem(pid: u32, start: u64, name: &str, ram: u64, delta: i64) -> RawProcessRow {
    RawProcessRow {
        pid,
        start_time: start,
        name: Arc::from(name),
        ram_bytes: ram,
        delta_bytes_per_sec: delta,
        ..Default::default()
    }
}

fn cpu(pid: u32, start: u64, name: &str, raw: f32, ram: u64) -> RawProcessCpuRow {
    RawProcessCpuRow {
        pid,
        start_time: start,
        name: Arc::from(name),
        raw_cpu_usage: raw,
        ram_bytes: ram,
        ..Default::default()
    }
}

#[test]
fn memory_rows_are_top_ten_by_ram_and_keep_exact_identity() {
    let rows: Vec<_> = (1..=12u32)
        .map(|i| mem(i, 100 + i as u64, &format!("p{i:02}.exe"), i as u64 * 1_073_741_824, 0))
        .collect();
    let out = build_memory_rows(&rows);
    assert_eq!(out.len(), MAX_ROWS);
    assert_eq!(out[0].pid, 12);
    assert_eq!(out[9].pid, 3);
    assert_eq!(out[0].id, ProcessId::new(12, 112));
    assert_eq!(out[0].cells[2], "12.0 GiB");
}

#[test]
fn memory_ties_sort_by_name_then_pid() {
    let rows = vec![
        mem(30, 1, "b.exe", 100, 0),
        mem(20, 2, "a.exe", 100, 0),
        mem(10, 3, "a.exe", 100, 0),
        mem(40, 4, "c.exe", 200, 0),
    ];
    let order: Vec<u32> = build_memory_rows(&rows).iter().map(|r| r.pid).collect();
    assert_eq!(order, vec![40, 10, 20, 30]);
}

#[test]
fn memory_row_cells_use_gib_and_signed_delta() {
    let out = build_memory_rows(&[mem(7, 8, "x.exe", 1_073_741_824, -419_430)]);
    let expected =
        ["7".to_owned(), "x.exe".to_owned(), "1.0 GiB".to_owned(), "-0.4 MB/s".to_owned()];
    assert_eq!(out[0].cells, expected);
}

#[test]
fn cpu_rows_are_top_ten_by_raw_cpu_and_keep_exact_identity() {
    let rows: Vec<_> =
        (1..=12u32).map(|i| cpu(i, 200 + i as u64, &format!("p{i:02}.exe"), i as f32, 0)).collect();
    let out = build_cpu_rows(&rows);
    assert_eq!(out.len(), MAX_ROWS);
    assert_eq!(out[0].pid, 12);
    assert_eq!(out[9].pid, 3);
    assert_eq!(out[0].id, ProcessId::new(12, 212));
    assert_eq!(out[0].cells[2], "12.0%");
}

#[test]
fn cpu_ties_sort_by_name_then_pid() {
    let rows = vec![
        cpu(30, 1, "b.exe", 5.0, 0),
        cpu(20, 2, "a.exe", 5.0, 0),
        cpu(10, 3, "a.exe", 5.0, 0),
        cpu(40, 4, "c.exe", 9.0, 0),
    ];
    let order: Vec<u32> = build_cpu_rows(&rows).iter().map(|r| r.pid).collect();
    assert_eq!(order, vec![40, 10, 20, 30]);
}

#[test]
fn cpu_non_finite_values_are_dashes() {
    let rows =
        vec![cpu(1, 1, "nan.exe", f32::NAN, 1 << 30), cpu(2, 2, "inf.exe", f32::INFINITY, 0)];
    let out = build_cpu_rows(&rows);
    assert!(out.iter().all(|r| r.cells[2] == "--"));
}

#[test]
fn empty_lists_build_no_rows() {
    assert!(build_memory_rows(&[]).is_empty());
    assert!(build_cpu_rows(&[]).is_empty());
}

#[test]
fn gib_units_are_binary_with_one_decimal() {
    assert_eq!(gib_text(0), "0.0 GiB");
    assert_eq!(gib_text(1_073_741_824), "1.0 GiB");
    assert_eq!(gib_text(1_610_612_736), "1.5 GiB");
}

#[test]
fn delta_carries_sign_and_binary_megabytes_per_second() {
    assert_eq!(delta_text(0), "0.0 MB/s");
    assert_eq!(delta_text(1_258_291), "+1.2 MB/s");
    assert_eq!(delta_text(-419_430), "-0.4 MB/s");
    assert_eq!(delta_text(1_048_576), "+1.0 MB/s");
    assert_eq!(DELTA_HEADER, "DELTA/s");
}

#[test]
fn percent_is_one_decimal_or_dash() {
    assert_eq!(percent_text(12.44), "12.4%");
    assert_eq!(percent_text(f32::NAN), "--");
    assert_eq!(percent_text(f32::INFINITY), "--");
}
