//! Headless self-test for the fleet model. No UI, no pixels.
use std::sync::Arc;

use crate::modules::cpu::model::RawProcessCpuRow;
use crate::modules::memory::model::RawProcessRow;

use super::build::{build_fleets, FleetInput};
use super::model::OutlierKind;

fn cpu_row(
    pid: u32,
    name: &str,
    path: &str,
    user: &str,
    cpu: f32,
    ram: u64,
    disk: f32,
) -> RawProcessCpuRow {
    RawProcessCpuRow {
        pid,
        name: Arc::from(name),
        cpu_usage: cpu,
        raw_cpu_usage: cpu,
        ram_bytes: ram,
        disk_read_mb_s: disk,
        disk_write_mb_s: 0.0,
        exe_path: Some(Arc::from(path)),
        creation_time: Some(1000 + u64::from(pid)),
        start_time: u64::from(pid),
        parent_pid: Some(1),
        user: Some(Arc::from(user)),
        ..Default::default()
    }
}

fn memory_row(pid: u32, start_time: u64, ram: u64) -> RawProcessRow {
    RawProcessRow {
        pid,
        start_time,
        name: Arc::from("synthetic"),
        ram_bytes: ram,
        creation_time: Some(1000 + u64::from(pid)),
        ..Default::default()
    }
}

/// Builds a synthetic snapshot and checks grouping, coverage and outlier rules.
pub fn run_selftest() -> Result<(), String> {
    let cpu = vec![
        cpu_row(10, "game.exe", r"C:\Games\game.exe", "player", 30.0, 3u64 << 30, 2.0),
        cpu_row(11, "game.exe", r"C:\Games\game.exe", "player", 5.0, 300u64 << 20, 0.1),
        cpu_row(12, "game.exe", r"C:\Games\game.exe", "player", 2.0, 200u64 << 20, 0.0),
        cpu_row(
            20,
            "svchost.exe",
            r"C:\Windows\System32\svchost.exe",
            "SYSTEM",
            1.0,
            100 << 20,
            0.05,
        ),
        cpu_row(21, "svchost.exe", r"D:\Tools\svchost.exe", "SYSTEM", 1.0, 100 << 20, 0.05),
    ];
    let memory: Vec<RawProcessRow> =
        cpu.iter().map(|r| memory_row(r.pid, r.start_time, r.ram_bytes)).collect();
    let leaks = crate::modules::memory::leak_detector::leak_rates();
    let fleets = build_fleets(&FleetInput {
        cpu: &cpu,
        memory: &memory,
        gpu: None,
        leaks: &leaks,
        suspended: &[],
    });
    if fleets.len() != 3 {
        return Err(format!("fleet selftest: expected 3 fleets, got {}", fleets.len()));
    }
    let game = fleets
        .iter()
        .find(|f| f.display_name.as_ref() == "game")
        .ok_or_else(|| "fleet selftest: game fleet missing".to_string())?;
    if game.count != 3 || game.members.len() != 3 {
        return Err("fleet selftest: game fleet must contain 3 members".to_string());
    }
    if game.coverage.total != 3
        || game.coverage.cpu_measured != 3
        || game.coverage.ram_measured != 3
        || game.coverage.disk_measured != 3
        || game.coverage.gpu_measured != 0
    {
        return Err("fleet selftest: coverage counts are wrong".to_string());
    }
    if game.hog_count != 1 || game.leak_count != 0 || game.suspended_count != 0 {
        return Err("fleet selftest: status counts are wrong".to_string());
    }
    if game.eco || game.eco_mixed || game.gpu_pct.is_some() || game.disk_read_mb_s < 2.0 {
        return Err("fleet selftest: aggregates are wrong".to_string());
    }
    if game.key.user.as_deref() != Some("player") || game.key.exe_path.is_none() {
        return Err("fleet selftest: grouping key lost the path or user".to_string());
    }
    let heavy = game
        .members
        .iter()
        .find(|m| m.pid == 10)
        .ok_or_else(|| "fleet selftest: heavy member missing".to_string())?;
    if heavy.parent_pid != Some(1) || heavy.user.as_deref() != Some("player") {
        return Err("fleet selftest: member metadata was not carried".to_string());
    }
    let outlier =
        game.outliers.first().ok_or_else(|| "fleet selftest: game outlier missing".to_string())?;
    if outlier.kind != OutlierKind::Ram || outlier.member.pid != 10 {
        return Err("fleet selftest: the RAM outlier is not the heavy member".to_string());
    }
    if outlier.share < 0.85 || outlier.value <= 0.0 || outlier.reason.is_empty() {
        return Err("fleet selftest: outlier evidence is incomplete".to_string());
    }
    let svchost = fleets.iter().filter(|f| f.display_name.as_ref() == "svchost").count();
    if svchost != 2 {
        return Err("fleet selftest: same name on two paths must stay two fleets".to_string());
    }
    if fleets.iter().any(|f| f.count == 1 && !f.outliers.is_empty()) {
        return Err("fleet selftest: a one-member fleet must not invent an outlier".to_string());
    }
    let started = std::time::Instant::now();
    let many: Vec<RawProcessCpuRow> = (0..200u32)
        .map(|i| {
            cpu_row(
                1000 + i,
                "synthetic.exe",
                &format!(r"C:\Apps\app{}.exe", i % 4),
                "user",
                1.0,
                10 * 1024 * 1024,
                0.0,
            )
        })
        .collect();
    let many_memory: Vec<RawProcessRow> =
        many.iter().map(|r| memory_row(r.pid, r.start_time, r.ram_bytes)).collect();
    let many_fleets = build_fleets(&FleetInput {
        cpu: &many,
        memory: &many_memory,
        gpu: None,
        leaks: &[],
        suspended: &[],
    });
    if many_fleets.len() != 4 {
        return Err(format!(
            "fleet selftest: expected 4 synthetic fleets, got {}",
            many_fleets.len()
        ));
    }
    println!(
        "[SelfTest] Fleet model: 200 rows built in {:.2} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}
