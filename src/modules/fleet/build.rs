//! Builds fleet rows from one snapshot. Pure: no egui, no sysinfo, no Win32.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::modules::cpu::model::{is_process_cpu_hog, ProcessId, RawProcessCpuRow};
use crate::modules::memory::model::RawProcessRow;
use crate::platform::pdh_gpu::GpuTelemetrySnapshot;

use super::model::{FleetCoverage, FleetKey, FleetMember, FleetRow, Outlier};
use super::outlier::select_outliers;

/// Everything the fleet builder needs, borrowed from one snapshot.
pub struct FleetInput<'a> {
    pub cpu: &'a [RawProcessCpuRow],
    pub memory: &'a [RawProcessRow],
    pub gpu: Option<&'a GpuTelemetrySnapshot>,
    pub leaks: &'a [(u32, u64, u32)],
    pub suspended: &'a [(u32, u64)],
}

fn rate(v: f32) -> f32 {
    if v.is_finite() {
        v.max(0.0)
    } else {
        0.0
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Case-insensitive `.exe` strip; the last four bytes are ASCII when present.
fn strip_exe(name: &str) -> &str {
    let bytes = name.as_bytes();
    if bytes.len() > 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".exe") {
        &name[..name.len() - 4]
    } else {
        name
    }
}

fn normalize_path(path: &str) -> Arc<str> {
    Arc::from(path.trim().replace('/', "\\").to_lowercase())
}

/// Builds the grouping key. A known path wins; the name fallback is only used
/// when the executable path is genuinely unknown.
pub fn fleet_key(row: &RawProcessCpuRow) -> FleetKey {
    let exe_path =
        row.exe_path.as_deref().map(str::trim).filter(|p| !p.is_empty()).map(normalize_path);
    let name_lower = match exe_path.as_deref() {
        Some(path) => Arc::from(strip_exe(file_name(path)).to_lowercase()),
        None => Arc::from(strip_exe(row.name.as_ref()).to_lowercase()),
    };
    let user = row.user.as_deref().map(str::trim).filter(|u| !u.is_empty()).map(Arc::from);
    FleetKey { exe_path, name_lower, user }
}

fn display_name_for(key: &FleetKey, members: &[FleetMember]) -> Arc<str> {
    let Some(first) = members.first() else { return Arc::clone(&key.name_lower) };
    let source = first
        .exe_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .unwrap_or(first.name.as_ref());
    Arc::from(strip_exe(file_name(source)))
}

fn gpu_by_pid(gpu: Option<&GpuTelemetrySnapshot>) -> HashMap<u32, f32> {
    let mut out: HashMap<u32, f32> = HashMap::new();
    let Some(gpu) = gpu else { return out };
    for row in gpu.processes.values() {
        if let Some(pct) = row.gpu_pct {
            let slot = out.entry(row.pid).or_insert(pct);
            *slot = slot.max(pct);
        }
    }
    out
}

/// Groups CPU rows by executable/user, joins memory, GPU, leak and suspend
/// state, then computes aggregates, coverage and the fleet outlier.
pub fn build_fleets(input: &FleetInput<'_>) -> Arc<[FleetRow]> {
    let memory: HashMap<(u32, u64), &RawProcessRow> =
        input.memory.iter().map(|r| ((r.pid, r.start_time), r)).collect();
    let gpu = gpu_by_pid(input.gpu);
    let leaks: HashMap<(u32, u64), u32> =
        input.leaks.iter().map(|&(pid, id, mb)| ((pid, id), mb)).collect();
    let suspended: HashSet<(u32, u64)> = input.suspended.iter().copied().collect();

    let mut groups: HashMap<FleetKey, Vec<FleetMember>> = HashMap::new();
    for row in input.cpu {
        if row.pid <= 4 || row.name.trim().is_empty() {
            continue;
        }
        let key = fleet_key(row);
        let mem = memory.get(&(row.pid, row.start_time)).copied();
        let identity = crate::util::process_identity(row.start_time, row.creation_time);
        let protected = crate::platform::handle::verify_pid_safety_gate_ex(
            row.pid,
            row.name.as_ref(),
            row.exe_path.as_deref(),
        )
        .is_err();
        let member = FleetMember {
            id: ProcessId::new(row.pid, row.start_time),
            pid: row.pid,
            name: Arc::clone(&row.name),
            cpu_pct: rate(row.cpu_usage),
            raw_cpu_pct: rate(row.raw_cpu_usage),
            ram_bytes: row.ram_bytes,
            delta_bytes_per_sec: mem.map_or(0, |m| m.delta_bytes_per_sec),
            disk_read_mb_s: rate(row.disk_read_mb_s),
            disk_write_mb_s: rate(row.disk_write_mb_s),
            gpu_pct: gpu.get(&row.pid).copied(),
            eco: row.eco_qos,
            suspended: row.creation_time.is_some_and(|ct| suspended.contains(&(row.pid, ct))),
            is_hog: is_process_cpu_hog(row.cpu_usage, row.raw_cpu_usage),
            leak_rate: leaks.get(&(row.pid, identity)).copied(),
            creation_time: row.creation_time,
            exe_path: row.exe_path.clone(),
            user: row.user.clone(),
            parent_pid: row.parent_pid,
            protected,
        };
        groups.entry(key).or_default().push(member);
    }

    let mut fleets: Vec<FleetRow> = Vec::with_capacity(groups.len());
    for (key, mut members) in groups {
        members.sort_by(|a, b| {
            b.cpu_pct
                .total_cmp(&a.cpu_pct)
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.pid.cmp(&b.pid))
        });
        let count = members.len();
        let cpu_pct: f32 = members.iter().map(|m| m.cpu_pct).sum();
        let ram_bytes = members.iter().fold(0u64, |acc, m| acc.saturating_add(m.ram_bytes));
        let disk_read_mb_s: f32 = members.iter().map(|m| m.disk_read_mb_s).sum();
        let disk_write_mb_s: f32 = members.iter().map(|m| m.disk_write_mb_s).sum();
        let gpu_pct = members.iter().filter_map(|m| m.gpu_pct).max_by(f32::total_cmp);
        let eco = members.iter().any(|m| m.eco == Some(true));
        let eco_mixed = eco && members.iter().any(|m| m.eco == Some(false));
        let outlier_slice: Arc<[Outlier]> =
            select_outliers(&members, cpu_pct, ram_bytes, disk_read_mb_s + disk_write_mb_s);
        let total = count.min(u16::MAX as usize) as u16;
        let gpu_measured =
            members.iter().filter(|m| m.gpu_pct.is_some()).count().min(u16::MAX as usize) as u16;
        fleets.push(FleetRow {
            display_name: display_name_for(&key, &members),
            key,
            count,
            cpu_pct,
            ram_bytes,
            disk_read_mb_s,
            disk_write_mb_s,
            gpu_pct,
            eco,
            eco_mixed,
            hog_count: members.iter().filter(|m| m.is_hog).count(),
            leak_count: members.iter().filter(|m| m.leak_rate.is_some()).count(),
            suspended_count: members.iter().filter(|m| m.suspended).count(),
            protected_count: members.iter().filter(|m| m.protected).count(),
            outliers: outlier_slice,
            members: Arc::from(members),
            coverage: FleetCoverage {
                cpu_measured: total,
                ram_measured: total,
                disk_measured: total,
                gpu_measured,
                total,
            },
        });
    }
    fleets.sort_by(|a, b| {
        b.cpu_pct
            .total_cmp(&a.cpu_pct)
            .then_with(|| a.display_name.cmp(&b.display_name))
            .then_with(|| a.key.name_lower.cmp(&b.key.name_lower))
            .then_with(|| a.key.exe_path.cmp(&b.key.exe_path))
    });
    Arc::from(fleets)
}
