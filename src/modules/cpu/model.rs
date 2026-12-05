//! Pure mathematical model for CPU telemetry -- zero dependencies on egui/sysinfo.

use std::sync::Arc;

/// CPU hog threshold percentage. Processes using >= this % of total system capacity are flagged as hogs.
pub const CPU_HOG_THRESHOLD_PCT: f32 = 20.0;

/// Raw per-process CPU percentage at which a single core is saturated.
pub const SINGLE_CORE_HOG_RAW_PCT: f32 = 85.0;

/// Pure helper: a process is a CPU hog if normalized total CPU is high
/// or a single logical core is saturated.
pub fn is_process_cpu_hog(norm_cpu_pct: f32, raw_cpu_pct: f32) -> bool {
    norm_cpu_pct >= CPU_HOG_THRESHOLD_PCT || raw_cpu_pct >= SINGLE_CORE_HOG_RAW_PCT
}

/// One raw process row with stable identity metadata and CPU-specific fields.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawProcessCpuRow {
    pub pid: u32,
    pub name: Arc<str>,
    pub cpu_usage: f32,     // Normalized 0.0..=100.0 of total system capacity
    pub raw_cpu_usage: f32, // Un-divided process.cpu_usage() (100.0 = 1 full logical core)
    pub ram_bytes: u64,
    pub disk_read_mb_s: f32,
    pub disk_write_mb_s: f32,
    pub eco_qos: Option<bool>,
    pub exe_path: Option<Arc<str>>,
    pub drive_letter: Option<u8>,
    pub creation_time: Option<u64>,
    pub start_time: u64,                // sysinfo start_time (Unix seconds)
    pub parent_pid: Option<u32>,        // parent process id for tree view
    pub command_line: Option<Arc<str>>, // lazily cached on hover/copy
    pub user: Option<Arc<str>>,         // lazily cached on hover/copy
}

/// Stable process identity. The OS reuses PIDs, so a bare PID can silently
/// point at another process after a scan; the start-time pair cannot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProcessId {
    pub pid: u32,
    pub start_time: u64,
}

impl ProcessId {
    pub fn new(pid: u32, start_time: u64) -> Self {
        Self { pid, start_time }
    }
}

impl RawProcessCpuRow {
    pub fn id(&self) -> ProcessId {
        ProcessId::new(self.pid, self.start_time)
    }
}

/// A single snapshot of system CPU state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CpuSnapshot {
    pub total_pct: f32,           // 0.0..=100.0
    pub per_core_pct: Arc<[f32]>, // Live usage 0.0..=100.0 for each logical processor
    pub hottest_core_idx: usize,  // Index of hottest core
    pub hottest_core_pct: f32,    // Highest utilization among all logical threads
    pub frequency_mhz: u64,       // Live current clock speed in MHz (Turbo/SpeedShift)
    pub base_mhz: u64,            // Nominal base clock speed in MHz
    /// False when the live clock query failed and `frequency_mhz` is the base fallback.
    pub live_clock_valid: bool,
    pub logical_cores: usize, // Number of logical processors
    pub brand: Arc<str>,      // CPU model name cached once
    pub raw_processes: Arc<[RawProcessCpuRow]>, // Raw rows for table grouping/sorting
    pub process_count: usize, // Total processes in the latest scan (stable between scans)
    pub process_scan_id: u64,
}

impl CpuSnapshot {
    /// True when one logical thread or total compute load is saturated.
    #[inline]
    pub fn single_thread_bottleneck(&self) -> bool {
        self.hottest_core_pct >= crate::theme::LOAD_WARN_PCT
            || self.total_pct >= crate::theme::LOAD_WARN_PCT
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
