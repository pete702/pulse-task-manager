//! Fleet build tests: grouping, joins, aggregates and coverage.
use std::sync::Arc;

use crate::modules::cpu::model::RawProcessCpuRow;
use crate::modules::memory::model::RawProcessRow;
use crate::platform::pdh_gpu::GpuTelemetrySnapshot;
use crate::platform::pdh_gpu_counters::ProcessGpuTelemetry;

use super::build::{build_fleets, FleetInput};
use super::model::{fleet_all_protected, FleetRow};

fn cpu(
    pid: u32,
    name: &str,
    exe: Option<&str>,
    user: Option<&str>,
    cpu: f32,
    ram: u64,
) -> RawProcessCpuRow {
    RawProcessCpuRow {
        pid,
        name: Arc::from(name),
        cpu_usage: cpu,
        raw_cpu_usage: cpu,
        ram_bytes: ram,
        disk_read_mb_s: 0.0,
        disk_write_mb_s: 0.0,
        exe_path: exe.map(Arc::from),
        creation_time: Some(1000 + u64::from(pid)),
        start_time: u64::from(pid),
        user: user.map(Arc::from),
        ..Default::default()
    }
}

fn row_disk(mut row: RawProcessCpuRow, read: f32, write: f32) -> RawProcessCpuRow {
    row.disk_read_mb_s = read;
    row.disk_write_mb_s = write;
    row
}

fn mem(pid: u32, start_time: u64, delta: i64) -> RawProcessRow {
    RawProcessRow {
        pid,
        start_time,
        name: Arc::from("synthetic"),
        delta_bytes_per_sec: delta,
        creation_time: Some(1000 + u64::from(pid)),
        ..Default::default()
    }
}

fn build(cpu_rows: &[RawProcessCpuRow], memory: &[RawProcessRow]) -> Arc<[FleetRow]> {
    build_with(cpu_rows, memory, None, &[], &[])
}

fn build_with(
    cpu_rows: &[RawProcessCpuRow],
    memory: &[RawProcessRow],
    gpu: Option<&GpuTelemetrySnapshot>,
    leaks: &[(u32, u64, u32)],
    suspended: &[(u32, u64)],
) -> Arc<[FleetRow]> {
    build_fleets(&FleetInput { cpu: cpu_rows, memory, gpu, leaks, suspended })
}

#[test]
fn same_path_groups_across_case_and_separators() {
    let rows = [
        cpu(10, "Game.exe", Some(r"C:\Games\Game.exe"), Some("player"), 10.0, 100),
        cpu(11, "GAME.EXE", Some("c:/games/game.exe"), Some("player"), 5.0, 100),
    ];
    let fleets = build(&rows, &[]);
    assert_eq!(fleets.len(), 1, "one executable is one fleet");
    assert_eq!(fleets[0].count, 2);
    assert_eq!(fleets[0].display_name.as_ref(), "Game");
}

#[test]
fn same_name_on_different_paths_stays_separate() {
    let rows = [
        cpu(20, "svchost.exe", Some(r"C:\Windows\svchost.exe"), Some("SYSTEM"), 1.0, 10),
        cpu(21, "svchost.exe", Some(r"D:\Tools\svchost.exe"), Some("SYSTEM"), 1.0, 10),
    ];
    let fleets = build(&rows, &[]);
    assert_eq!(fleets.len(), 2, "paths must not merge by name only");
    assert!(fleets.iter().all(|f| f.display_name.as_ref() == "svchost"));
}

#[test]
fn different_user_is_a_different_fleet() {
    let rows = [
        cpu(30, "app.exe", Some(r"C:\App\app.exe"), Some("alice"), 1.0, 10),
        cpu(31, "app.exe", Some(r"C:\App\app.exe"), Some("bob"), 1.0, 10),
    ];
    assert_eq!(build(&rows, &[]).len(), 2);
}

#[test]
fn unknown_path_falls_back_to_name_and_user() {
    let rows = [
        cpu(40, "Tool.exe", None, Some("alice"), 1.0, 10),
        cpu(41, "tool.exe", None, Some("alice"), 1.0, 10),
    ];
    assert_eq!(build(&rows, &[]).len(), 1);
    let rows = [
        cpu(40, "Tool.exe", None, Some("alice"), 1.0, 10),
        cpu(41, "tool.exe", None, Some("bob"), 1.0, 10),
    ];
    assert_eq!(build(&rows, &[]).len(), 2);
}

#[test]
fn pid_zero_and_four_are_never_rendered() {
    let rows = [
        cpu(0, "System", None, None, 1.0, 10),
        cpu(4, "System", None, None, 1.0, 10),
        cpu(44, "app.exe", Some(r"C:\App\app.exe"), None, 1.0, 10),
    ];
    let fleets = build(&rows, &[]);
    assert_eq!(fleets.len(), 1);
    assert_eq!(fleets[0].members[0].pid, 44);
}

#[test]
fn pid_reuse_does_not_borrow_the_old_memory_delta() {
    let rows = [cpu(50, "app.exe", Some(r"C:\App\app.exe"), None, 1.0, 10)];
    let old = [mem(50, 1, 999_999)];
    assert_eq!(build(&rows, &old)[0].members[0].delta_bytes_per_sec, 0);
    let current = [mem(50, 50, 5)];
    assert_eq!(build(&rows, &current)[0].members[0].delta_bytes_per_sec, 5);
}

#[test]
fn gpu_uses_the_highest_luid_and_reports_coverage() {
    let rows = [
        cpu(60, "app.exe", Some(r"C:\App\app.exe"), None, 1.0, 10),
        cpu(61, "app.exe", Some(r"C:\App\app.exe"), None, 1.0, 10),
    ];
    let mut gpu = GpuTelemetrySnapshot::default();
    gpu.processes.insert(
        (60, 1),
        ProcessGpuTelemetry { pid: 60, gpu_pct: Some(10.0), ..Default::default() },
    );
    gpu.processes.insert(
        (60, 2),
        ProcessGpuTelemetry { pid: 60, gpu_pct: Some(40.0), ..Default::default() },
    );
    let fleets = build_with(&rows, &[], Some(&gpu), &[], &[]);
    assert_eq!(fleets[0].gpu_pct, Some(40.0), "max engine, not sum across LUIDs");
    assert_eq!(fleets[0].coverage.gpu_measured, 1, "only one member has GPU counters");
}

#[test]
fn leak_and_suspend_join_the_exact_identity() {
    let rows = [cpu(70, "app.exe", Some(r"C:\App\app.exe"), None, 1.0, 10)];
    let identity = crate::util::process_identity(70, Some(1070));
    let fleets = build_with(&rows, &[], None, &[(70, identity, 4)], &[(70, 1070)]);
    assert_eq!(fleets[0].members[0].leak_rate, Some(4));
    assert!(fleets[0].members[0].suspended);
    assert_eq!(fleets[0].leak_count, 1);
    assert_eq!(fleets[0].suspended_count, 1);

    let wrong_identity = crate::util::process_identity(70, Some(999));
    let fleets = build_with(&rows, &[], None, &[(70, wrong_identity, 4)], &[(70, 999)]);
    assert_eq!(fleets[0].members[0].leak_rate, None);
    assert!(!fleets[0].members[0].suspended);
}

#[test]
fn aggregates_and_status_counts_are_sums_and_maxima() {
    let rows = [
        row_disk(cpu(80, "app.exe", Some(r"C:\App\app.exe"), None, 25.0, 300), 1.0, 0.0),
        row_disk(cpu(81, "app.exe", Some(r"C:\App\app.exe"), None, 5.0, 100), 0.5, 0.0),
        row_disk(cpu(82, "app.exe", Some(r"C:\App\app.exe"), None, 2.0, 100), 0.0, 0.0),
    ];
    let mut rows = rows;
    rows[0].eco_qos = Some(true);
    rows[1].eco_qos = Some(false);
    let fleets = build(&rows, &[]);
    let fleet = &fleets[0];
    assert_eq!(fleet.cpu_pct, 32.0);
    assert_eq!(fleet.ram_bytes, 500);
    assert_eq!(fleet.disk_read_mb_s, 1.5);
    assert!(fleet.eco && fleet.eco_mixed);
    assert_eq!(fleet.hog_count, 1, "only the 10% member crosses the hog threshold");
    assert_eq!(fleet.coverage.total, 3);
    assert_eq!((fleet.coverage.cpu_measured, fleet.coverage.ram_measured), (3, 3));
}

#[test]
fn fleets_are_sorted_by_cpu_then_display_name() {
    let rows = [
        cpu(90, "beta.exe", Some(r"C:\Beta\beta.exe"), None, 5.0, 10),
        cpu(91, "alpha.exe", Some(r"C:\Alpha\alpha.exe"), None, 5.0, 10),
        cpu(92, "hot.exe", Some(r"C:\Hot\hot.exe"), None, 9.0, 10),
    ];
    let fleets = build(&rows, &[]);
    let names: Vec<&str> = fleets.iter().map(|f| f.display_name.as_ref()).collect();
    assert_eq!(names, vec!["hot", "alpha", "beta"]);
}

#[test]
fn empty_input_builds_no_fleets() {
    assert!(build(&[], &[]).is_empty());
}

#[test]
fn protected_names_produce_a_fully_protected_fleet() {
    let rows = [
        cpu(100, "svchost.exe", None, None, 1.0, 10),
        cpu(101, "svchost.exe", None, None, 2.0, 10),
        cpu(200, "csrss.exe", None, None, 1.0, 10),
    ];
    let fleets = build(&rows, &[]);
    assert_eq!(fleets.len(), 2);
    for fleet in fleets.iter() {
        assert_eq!(fleet.protected_count, fleet.count);
        assert_eq!(fleet.members.iter().filter(|m| m.protected).count(), fleet.count);
        assert!(fleet_all_protected(fleet));
    }
}

#[test]
fn a_normal_app_fleet_is_not_protected() {
    let rows = [
        cpu(300, "notepad.exe", Some(r"C:\Apps\notepad.exe"), None, 1.0, 10),
        cpu(301, "notepad.exe", Some(r"C:\Apps\notepad.exe"), None, 1.0, 10),
    ];
    let fleets = build(&rows, &[]);
    assert_eq!(fleets[0].protected_count, 0);
    assert!(fleets[0].members.iter().all(|m| !m.protected));
    assert!(!fleet_all_protected(&fleets[0]));
}

#[test]
fn a_mixed_fleet_is_not_all_protected() {
    let protected_pid = std::process::id();
    let normal_pid = protected_pid.saturating_add(1).max(5);
    let rows = [
        cpu(protected_pid, "app.exe", Some(r"C:\Apps\app.exe"), None, 1.0, 10),
        cpu(normal_pid, "app.exe", Some(r"C:\Apps\app.exe"), None, 1.0, 10),
    ];
    let fleets = build(&rows, &[]);
    assert_eq!(fleets.len(), 1);
    assert_eq!(fleets[0].count, 2);
    assert_eq!(fleets[0].protected_count, 1);
    assert!(!fleet_all_protected(&fleets[0]));
}
