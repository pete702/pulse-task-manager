//! Tests for the pure Fleets view state and formatting helpers.
use std::sync::Arc;

use crate::modules::cpu::model::ProcessId;

use super::model::{FleetCoverage, FleetKey, FleetMember, FleetRow, Outlier, OutlierKind};
use super::view_actions::FleetScope;
use super::view_row::{
    coverage_text, gib_text, member_disk_text, outlier_chip, pct_text, rate_text,
};
use super::view_state::{
    fleet_has_outlier, fleet_is_active, matches_filter, search_match, sort_fleets, FleetFilter,
    FleetSortCol, FleetsViewState, SearchMatch,
};

fn member(pid: u32, name: &str, cpu: f32, ram: u64, gpu: Option<f32>) -> FleetMember {
    FleetMember {
        id: ProcessId::new(pid, 1),
        pid,
        name: Arc::from(name),
        cpu_pct: cpu,
        raw_cpu_pct: cpu,
        ram_bytes: ram,
        delta_bytes_per_sec: 0,
        disk_read_mb_s: 0.0,
        disk_write_mb_s: 0.0,
        gpu_pct: gpu,
        eco: None,
        suspended: false,
        is_hog: false,
        leak_rate: None,
        creation_time: None,
        exe_path: None,
        user: None,
        parent_pid: None,
    }
}

fn outlier(pid: u32) -> Outlier {
    Outlier {
        member: ProcessId::new(pid, 1),
        kind: OutlierKind::Cpu,
        share: 0.8,
        value: 50.0,
        reason: Arc::from("cpu share"),
    }
}

fn fleet(
    name: &str,
    members: Vec<FleetMember>,
    gpu: Option<f32>,
    outliers: Vec<Outlier>,
) -> FleetRow {
    let count = members.len();
    let total = count.min(u16::MAX as usize) as u16;
    let cpu_pct: f32 = members.iter().map(|m| m.cpu_pct).sum();
    let ram_bytes = members.iter().fold(0u64, |acc, m| acc.saturating_add(m.ram_bytes));
    let disk_read_mb_s: f32 = members.iter().map(|m| m.disk_read_mb_s).sum();
    let disk_write_mb_s: f32 = members.iter().map(|m| m.disk_write_mb_s).sum();
    let gpu_measured =
        members.iter().filter(|m| m.gpu_pct.is_some()).count().min(u16::MAX as usize) as u16;
    FleetRow {
        key: FleetKey { exe_path: None, name_lower: Arc::from(name.to_lowercase()), user: None },
        display_name: Arc::from(name),
        count,
        cpu_pct,
        ram_bytes,
        disk_read_mb_s,
        disk_write_mb_s,
        gpu_pct: gpu,
        eco: false,
        eco_mixed: false,
        hog_count: 0,
        leak_count: 0,
        suspended_count: 0,
        outliers: Arc::from(outliers),
        members: Arc::from(members),
        coverage: FleetCoverage {
            cpu_measured: total,
            ram_measured: total,
            disk_measured: total,
            gpu_measured,
            total,
        },
    }
}

#[test]
fn defaults_keep_the_read_only_screen_compact_and_fleet_first() {
    let state = FleetsViewState::default();
    assert_eq!(state.sort, FleetSortCol::Cpu);
    assert!(!state.sort_asc);
    assert_eq!(state.filter, FleetFilter::All);
    assert!(state.search.is_empty());
    assert!(state.compact);
    assert!(!state.show_table);
    assert!(state.expanded.is_empty());
    assert!(state.selected.is_none());
    assert_eq!(state.scope, FleetScope::Fleet);
    assert!(!state.details_open);
    assert!(state.pending_end.is_none());
}

#[test]
fn all_active_and_outlier_filters_select_the_right_fleets() {
    let active = fleet("busy", vec![member(1, "busy.exe", 2.0, 0, None)], None, vec![]);
    let idle = fleet("idle", vec![member(2, "idle.exe", 0.1, 0, None)], None, vec![]);
    let bad =
        fleet("culprit", vec![member(3, "culprit.exe", 0.0, 0, None)], None, vec![outlier(3)]);
    assert!(matches_filter(&active, FleetFilter::All, ""));
    assert!(matches_filter(&idle, FleetFilter::All, ""));
    assert!(matches_filter(&active, FleetFilter::Active, ""));
    assert!(!matches_filter(&idle, FleetFilter::Active, ""));
    assert!(matches_filter(&bad, FleetFilter::Outliers, ""));
    assert!(!matches_filter(&active, FleetFilter::Outliers, ""));
    assert!(!matches_filter(&active, FleetFilter::All, "zzz"));
}

#[test]
fn activity_uses_cpu_disk_and_optional_gpu_thresholds() {
    let cpu = fleet("cpu", vec![member(1, "cpu.exe", 1.0, 0, None)], None, vec![]);
    let mut disk = fleet("disk", vec![member(2, "disk.exe", 0.0, 0, None)], None, vec![]);
    disk.disk_read_mb_s = 0.05;
    let gpu = fleet("gpu", vec![member(3, "gpu.exe", 0.0, 0, Some(0.5))], Some(0.5), vec![]);
    let idle_gpu =
        fleet("idle-gpu", vec![member(4, "idle.exe", 0.0, 0, Some(0.4))], Some(0.4), vec![]);
    assert!(fleet_is_active(&cpu));
    assert!(fleet_is_active(&disk));
    assert!(fleet_is_active(&gpu));
    assert!(!fleet_is_active(&idle_gpu));
    assert!(!fleet_has_outlier(&cpu));
}

#[test]
fn search_prefers_the_fleet_name_then_member_names_case_insensitively() {
    let f = fleet("Notepad", vec![member(1, "Notepad.exe", 0.0, 0, None)], None, vec![]);
    let g = fleet("chrome", vec![member(2, "Renderer.exe", 0.0, 0, None)], None, vec![]);
    assert_eq!(search_match(&f, "notepad"), SearchMatch::Fleet);
    assert_eq!(search_match(&g, "render"), SearchMatch::Member);
    assert_eq!(search_match(&g, "zzz"), SearchMatch::None);
    assert_eq!(search_match(&g, "  "), SearchMatch::None);
}

#[test]
fn sort_ties_use_name_then_first_member_pid() {
    let beta = fleet("beta", vec![member(7, "beta.exe", 5.0, 0, None)], None, vec![]);
    let alpha_20 = fleet("alpha", vec![member(20, "alpha.exe", 5.0, 0, None)], None, vec![]);
    let alpha_10 = fleet("alpha", vec![member(10, "alpha.exe", 5.0, 0, None)], None, vec![]);
    let mut rows = vec![beta, alpha_20, alpha_10];
    sort_fleets(&mut rows, FleetSortCol::Cpu, false);
    let names: Vec<&str> = rows.iter().map(|f| f.key.name_lower.as_ref()).collect();
    assert_eq!(names, vec!["alpha", "alpha", "beta"]);
    assert_eq!(rows[0].members[0].pid, 10);
    assert_eq!(rows[1].members[0].pid, 20);
}

#[test]
fn disk_sort_uses_read_plus_write() {
    let mut read = fleet("read", vec![member(1, "read.exe", 0.0, 0, None)], None, vec![]);
    read.disk_read_mb_s = 10.0;
    let mut write = fleet("write", vec![member(2, "write.exe", 0.0, 0, None)], None, vec![]);
    write.disk_write_mb_s = 5.0;
    let mut rows = vec![write, read];
    sort_fleets(&mut rows, FleetSortCol::Disk, false);
    assert_eq!(rows[0].display_name.as_ref(), "read");
}

#[test]
fn gpu_none_sorts_after_some_in_both_directions() {
    let sampled = fleet("same", vec![member(1, "same.exe", 1.0, 0, Some(9.0))], Some(9.0), vec![]);
    let missing = fleet("same", vec![member(1, "same.exe", 1.0, 0, None)], None, vec![]);
    let mut rows = vec![missing.clone(), sampled.clone()];
    sort_fleets(&mut rows, FleetSortCol::Cpu, false);
    assert_eq!(rows[0].gpu_pct, Some(9.0));
    assert_eq!(rows[1].gpu_pct, None);
    let mut rows = vec![missing, sampled];
    sort_fleets(&mut rows, FleetSortCol::Cpu, true);
    assert_eq!(rows[0].gpu_pct, Some(9.0));
    assert_eq!(rows[1].gpu_pct, None);
}

#[test]
fn coverage_never_turns_missing_samples_into_zero() {
    assert_eq!(coverage_text(0, 4, || "1.0%".to_owned()), "--");
    assert_eq!(coverage_text(2, 4, || "1.0%".to_owned()), "1.0% *");
    assert_eq!(coverage_text(4, 4, || "1.0%".to_owned()), "1.0%");
    assert_eq!(coverage_text(0, 0, || "unused".to_owned()), "--");
}

#[test]
fn metric_text_formatters_are_honest_about_non_finite_values() {
    assert_eq!(pct_text(18.4), "18.4%");
    assert_eq!(pct_text(f32::NAN), "--");
    assert_eq!(pct_text(f32::INFINITY), "--");
    assert_eq!(gib_text(4 * 1024 * 1024 * 1024), "4.0 GB");
    assert_eq!(rate_text(3.1, 0.4), "3.1+0.4 MB/s");
    assert_eq!(rate_text(f32::NAN, 0.4), "--");
    assert_eq!(rate_text(3.1, f32::INFINITY), "--");
}

#[test]
fn outlier_chip_and_member_disk_text_use_the_same_compact_style() {
    let plain = fleet("plain", vec![member(1, "plain.exe", 0.0, 0, None)], None, vec![]);
    assert_eq!(outlier_chip(&plain), None);
    let one = fleet("one", vec![member(2, "one.exe", 0.0, 0, None)], None, vec![outlier(2)]);
    assert_eq!(outlier_chip(&one), Some("!1".to_owned()));
    let two =
        fleet("two", vec![member(3, "two.exe", 0.0, 0, None)], None, vec![outlier(3), outlier(4)]);
    assert_eq!(outlier_chip(&two), Some("!2".to_owned()));
    let mut m = member(5, "disk.exe", 0.0, 0, None);
    m.disk_read_mb_s = 3.1;
    m.disk_write_mb_s = 0.4;
    assert_eq!(member_disk_text(&m), "3.1+0.4 MB/s");
}
