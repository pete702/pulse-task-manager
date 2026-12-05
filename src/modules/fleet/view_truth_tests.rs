//! Tests for the pure per-metric truth model. No egui windows are opened.
use std::sync::Arc;

use crate::modules::cpu::model::ProcessId;

use super::model::{FleetCoverage, FleetKey, FleetMember, FleetRow, Outlier};
use super::view_truth::{
    age_text, fleet_truth, member_truth, metric_label, truth_lines, TruthClock, TruthMetric,
    NOTE_CPU, NOTE_DISK, NOTE_GPU, NOTE_RAM, SOURCE_CPU, SOURCE_DISK, SOURCE_GPU, SOURCE_RAM,
    UNAVAILABLE,
};

const CLOCK: TruthClock = TruthClock { snapshot_age_secs: Some(12.0), gpu_stale: false };

fn key(name: &str) -> FleetKey {
    FleetKey { exe_path: None, name_lower: Arc::from(name), user: None }
}

fn member(pid: u32, cpu: f32, ram: u64, gpu: Option<f32>) -> FleetMember {
    FleetMember {
        id: ProcessId::new(pid, 1),
        pid,
        name: Arc::from("app.exe"),
        cpu_pct: cpu,
        raw_cpu_pct: cpu,
        ram_bytes: ram,
        delta_bytes_per_sec: 0,
        disk_read_mb_s: 1.0,
        disk_write_mb_s: 2.0,
        gpu_pct: gpu,
        eco: None,
        suspended: false,
        is_hog: false,
        leak_rate: None,
        creation_time: None,
        exe_path: None,
        user: None,
        parent_pid: None,
        protected: false,
    }
}

fn row(cpu: f32, ram: u64, gpu: Option<f32>, coverage: FleetCoverage) -> FleetRow {
    let outliers: Arc<[Outlier]> = Arc::from(Vec::new());
    let members: Arc<[FleetMember]> = Arc::from(Vec::new());
    FleetRow {
        key: key("app"),
        display_name: Arc::from("app"),
        count: coverage.total as usize,
        cpu_pct: cpu,
        ram_bytes: ram,
        disk_read_mb_s: 1.0,
        disk_write_mb_s: 2.0,
        gpu_pct: gpu,
        eco: false,
        eco_mixed: false,
        hog_count: 0,
        leak_count: 0,
        suspended_count: 0,
        protected_count: 0,
        outliers,
        members,
        coverage,
    }
}

fn full() -> FleetRow {
    row(
        42.0,
        4_200_000_000,
        Some(12.3),
        FleetCoverage {
            cpu_measured: 3,
            ram_measured: 3,
            disk_measured: 3,
            gpu_measured: 3,
            total: 3,
        },
    )
}

#[test]
fn every_metric_names_its_source_and_note() {
    let f = full();
    let cases = [
        (TruthMetric::Cpu, SOURCE_CPU, NOTE_CPU),
        (TruthMetric::Ram, SOURCE_RAM, NOTE_RAM),
        (TruthMetric::Disk, SOURCE_DISK, NOTE_DISK),
        (TruthMetric::Gpu, SOURCE_GPU, NOTE_GPU),
    ];
    for (metric, source, note) in cases {
        let info = fleet_truth(&f, metric, CLOCK);
        assert_eq!(info.source, source);
        assert_eq!(info.note, note);
        assert!(info.title.starts_with(metric_label(metric)));
    }
}

#[test]
fn zero_coverage_is_dash_and_unavailable_not_zero() {
    let f = row(42.0, 1 << 30, Some(50.0), FleetCoverage::default());
    let info = fleet_truth(&f, TruthMetric::Cpu, CLOCK);
    assert_eq!(info.title, "CPU --");
    assert_eq!(info.covered, 0);
    assert!(!info.stale, "zero coverage is unavailable, not a PDH stale flag");
    let lines = truth_lines(&info);
    assert!(lines.iter().any(|line| line == UNAVAILABLE));
}

#[test]
fn partial_coverage_keeps_value_and_adds_star() {
    let cov = FleetCoverage { cpu_measured: 1, total: 3, ..FleetCoverage::default() };
    let f = row(42.0, 0, None, cov);
    let info = fleet_truth(&f, TruthMetric::Cpu, CLOCK);
    assert_eq!(info.title, "CPU 42.0% *");
    assert_eq!(info.covered, 1);
    assert_eq!(info.total, 3);
    assert!(!info.stale);
}

#[test]
fn gpu_none_is_dash_never_a_fake_zero() {
    let cov = FleetCoverage { gpu_measured: 0, total: 3, ..FleetCoverage::default() };
    let f = row(0.0, 0, None, cov);
    let info = fleet_truth(&f, TruthMetric::Gpu, CLOCK);
    assert_eq!(info.title, "GPU --");
    assert_eq!(info.covered, 0);
    assert!(truth_lines(&info).iter().any(|line| line == UNAVAILABLE));
}

#[test]
fn gpu_stale_is_its_own_truth_apart_from_snapshot_age() {
    let clock = TruthClock { snapshot_age_secs: Some(12.0), gpu_stale: true };
    let info = fleet_truth(&full(), TruthMetric::Gpu, clock);
    assert!(info.stale);
    let lines = truth_lines(&info);
    assert!(lines.iter().any(|line| line == "STALE"));
    assert!(lines.iter().any(|line| line == "Age: 12 s (snapshot); PDH stale"));
}

#[test]
fn gpu_fresh_uses_snapshot_age_without_inventing_pdh_age() {
    let info = fleet_truth(&full(), TruthMetric::Gpu, CLOCK);
    assert!(!info.stale);
    let lines = truth_lines(&info);
    assert!(!lines.iter().any(|line| line == "STALE"));
    assert!(lines.iter().any(|line| line == "Age: 12 s (snapshot); PDH fresh"));
}

#[test]
fn member_scope_is_the_member_pid() {
    let f = full();
    let m = member(12345, 7.5, 2 << 20, Some(3.0));
    let info = member_truth(&f, &m, TruthMetric::Gpu, CLOCK);
    assert_eq!(info.scope, "member 12345");
    assert_eq!(info.covered, 1);
    assert_eq!(info.total, 1);
    assert_eq!(info.title, "GPU 3.0%");
}

#[test]
fn fleet_scope_line_follows_the_metric_aggregation() {
    let f = full();
    let summed = "fleet sum of 3 processes";
    for metric in [TruthMetric::Cpu, TruthMetric::Ram, TruthMetric::Disk] {
        assert_eq!(fleet_truth(&f, metric, CLOCK).scope, summed);
    }
    let gpu = fleet_truth(&f, TruthMetric::Gpu, CLOCK);
    assert_eq!(gpu.scope, "fleet max of 3 processes");
    let m = member(12345, 1.0, 0, Some(1.0));
    assert_eq!(member_truth(&f, &m, TruthMetric::Gpu, CLOCK).scope, "member 12345");
}

#[test]
fn member_missing_values_are_dash() {
    let f = full();
    let m = member(7, f32::NAN, 0, None);
    let cpu = member_truth(&f, &m, TruthMetric::Cpu, CLOCK);
    assert_eq!(cpu.title, "CPU --");
    assert_eq!(cpu.covered, 0);
    let gpu = member_truth(&f, &m, TruthMetric::Gpu, CLOCK);
    assert_eq!(gpu.title, "GPU --");
    assert!(truth_lines(&gpu).iter().any(|line| line == UNAVAILABLE));
}

#[test]
fn age_formatting_is_honest() {
    assert_eq!(age_text(None), "--");
    assert_eq!(age_text(Some(f32::NAN)), "--");
    assert_eq!(age_text(Some(-1.0)), "--");
    assert_eq!(age_text(Some(0.0)), "<1 s");
    assert_eq!(age_text(Some(0.42)), "<1 s");
    assert_eq!(age_text(Some(12.9)), "12 s");
    assert_eq!(age_text(Some(125.0)), "2m 05s");
}

#[test]
fn truth_lines_always_carry_the_required_sections() {
    let lines = truth_lines(&fleet_truth(&full(), TruthMetric::Ram, CLOCK));
    assert_eq!(lines.first().map(String::as_str), Some("RAM 3.9 GB"));
    for prefix in ["Source:", "Age:", "Scope:", "Coverage:", "Note:"] {
        assert!(lines.iter().any(|line| line.starts_with(prefix)), "missing {prefix}");
    }
}
