//! OS memory collector for PULSE: gathers real RAM/Swap metrics via sysinfo
//! and Windows kernel metrics via K32GetPerformanceInfo.

use std::sync::Arc;

use sysinfo::{ProcessRefreshKind, System};

use crate::modules::memory::constants::MAX_DISPLAY_RAM_BYTES;
use crate::modules::memory::delta_tracker::ProcessDeltaTracker;
use crate::modules::memory::model::{MemorySnapshot, ProcessSample, RawProcessRow};
use crate::modules::memory::process_spike::MemorySpikeEvent;
#[cfg(target_os = "windows")]
use crate::platform::win32_api::{collect_windows_kernel_metrics, KernelMetrics};

/// Collects current system memory state into a `MemorySnapshot`.
/// `scan_duration_ms` is left at the default here; the worker loop stamps it
/// once with the full telemetry tick duration so the metric stays honest.
#[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
pub fn collect_memory(sys: &mut System) -> MemorySnapshot {
    sys.refresh_memory();

    let mut snap = MemorySnapshot {
        ram_total_bytes: sys.total_memory(),
        ram_used_bytes: sys.used_memory(),
        ram_available_bytes: sys.available_memory(),
        ram_free_bytes: sys.free_memory(),
        swap_total_bytes: sys.total_swap(),
        swap_used_bytes: sys.used_swap(),
        swap_free_bytes: sys.free_swap(),
        ..Default::default()
    };

    #[cfg(target_os = "windows")]
    {
        let kernel_metrics: KernelMetrics = collect_windows_kernel_metrics();
        snap.commit_total_bytes = kernel_metrics.commit_total_bytes;
        snap.commit_limit_bytes = kernel_metrics.commit_limit_bytes;
        snap.kernel_paged_bytes = kernel_metrics.kernel_paged_bytes;
        snap.kernel_nonpaged_bytes = kernel_metrics.kernel_nonpaged_bytes;
        snap.system_handles = kernel_metrics.system_handles;
        snap.system_threads = kernel_metrics.system_threads;
        snap.system_processes = kernel_metrics.system_processes;
        // Valid kernel telemetry wins even when SystemCache is a legitimate zero.
        snap.ram_cached_bytes_override = kernel_metrics.system_cache_bytes;
        snap.kernel_metrics_valid = kernel_metrics.is_valid;
    }

    snap
}

/// Collects process memory information for the process list view.
///
/// When `refresh_processes` is `false`, sysinfo process iteration is skipped
/// completely and an empty row vector is returned.
///
/// Reuses `sys.processes()` when called after `collect_process_cpu` on the
/// same worker tick (the CPU pass already refreshed with
/// `.with_memory().with_cpu().with_disk_usage().with_exe(UpdateKind::OnlyIfNotSet)`);
/// falls back to refreshing memory only when the process list is empty.
/// Result of a process memory collection pass.
#[derive(Debug, Default)]
pub struct ProcessMemoryResult {
    pub processes: Vec<RawProcessRow>,
    pub spike: Option<MemorySpikeEvent>,
    pub has_heavy_process: bool,
}

pub fn collect_process_memory(
    sys: &mut System,
    total_ram: u64,
    current_ram_pct: f32,
    delta_tracker: &mut ProcessDeltaTracker,
    refresh_processes: bool,
    assume_refreshed: bool,
) -> ProcessMemoryResult {
    if !refresh_processes {
        return ProcessMemoryResult {
            processes: Vec::new(),
            spike: None,
            has_heavy_process: false,
        };
    }

    // Explicit refresh precondition: only refresh when the caller did not already
    // refresh sysinfo on this tick (no content-guessing via is_empty()).
    if !assume_refreshed {
        sys.refresh_processes_specifics(ProcessRefreshKind::new().with_memory().without_exe());
    }

    let processes: Vec<ProcessSample> = sys
        .processes()
        .iter()
        .map(|(pid, process)| {
            let ram = process.memory().min(MAX_DISPLAY_RAM_BYTES);
            // exe_path will be None since we use without_exe()
            // It will be resolved on-demand via query_process_exe_path when needed
            let exe_path: Option<Arc<str>> = None;
            (
                pid.as_u32(),
                crate::util::intern_name(process.name()),
                ram,
                exe_path,
                process.start_time(),
            )
        })
        .collect();

    const HEAVY_THRESHOLD: u64 = 2560_u64 << 20; // 2.5 GiB
    let has_heavy_process = processes.iter().any(|(_, _, ram, _, _)| *ram >= HEAVY_THRESHOLD);
    let processes_with_delta = delta_tracker.track(&processes);
    // Leak history uses the exact FILETIME identity when it is known, so a PID
    // reused inside the same Unix second cannot inherit another process's slope.
    let leak_input: Vec<(u32, u64, u64)> = processes_with_delta
        .iter()
        .map(|r| (r.pid, crate::util::process_identity(r.start_time, r.creation_time), r.ram_bytes))
        .collect();
    crate::modules::memory::leak_detector::record_memory_snapshot(&leak_input);
    let spike = crate::modules::memory::process_spike::detect_memory_spike(
        &processes_with_delta,
        total_ram,
        current_ram_pct,
    );
    ProcessMemoryResult { processes: processes_with_delta, spike, has_heavy_process }
}
