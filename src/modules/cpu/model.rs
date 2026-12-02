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

/// The single CPU-percent comparator: quantized to tenths so sub-0.1% jitter
/// never reshuffles rows. Both table sorting and grouping tests use this.
pub fn cmp_cpu_pct(a: f32, b: f32) -> std::cmp::Ordering {
    let aa = if a.is_finite() { a } else { 0.0 };
    let bb = if b.is_finite() { b } else { 0.0 };
    ((aa * 10.0).round() as i64).cmp(&((bb * 10.0).round() as i64))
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

/// A single process CPU entry for display and analysis.
/// Pre-formatted fields avoid format! calls during frame rendering.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProcessCpuItem {
    pub pid: u32,
    pub start_time: u64,
    pub creation_time: Option<u64>,
    pub drive_letter: Option<u8>,
    pub name: Arc<str>,
    pub exe_path: Arc<str>,
    pub cpu_pct: f32,     // Normalized 0.0..=100.0 of total system capacity
    pub raw_cpu_pct: f32, // Un-divided raw CPU (100.0 = 1 full logical core)
    pub ram_bytes: u64,
    pub disk_read_mb_s: f32,
    pub disk_write_mb_s: f32,
    pub eco_qos: Option<bool>,
    /// Clone group members disagree on EcoQoS (set by group aggregation only).
    pub eco_mixed: bool,
    /// Projected working-set change over a 10-second window.
    pub ram_delta_10s: i64,
    pub clone_count: usize,
    pub is_cpu_hog: bool,
    /// Any member of this row is frozen by PULSE; resolved once per scan.
    pub suspended: bool,
    pub tree_depth: usize, // indentation depth in Tree view mode

    // Pre-formatted display strings (Arc<str> for zero-copy sharing)
    pub pid_text: Arc<str>,
    pub cpu_text: Arc<str>,
    pub ram_text: Arc<str>,
    pub delta_text: Arc<str>,
    pub clone_text: Arc<str>,
    pub disk_io_text: Arc<str>,

    // Internal tracking for conditional formatting (avoids re-allocation when values unchanged)
    last_fmt_cpu_pct: f32,
    last_fmt_ram_bytes: u64,
    last_fmt_delta: i64,
    last_fmt_process_count: usize,
    last_fmt_io_total: f32,
}

impl ProcessCpuItem {
    pub fn id(&self) -> ProcessId {
        ProcessId::new(self.pid, self.start_time)
    }

    pub fn new(
        pid: u32,
        name: Arc<str>,
        cpu_pct: f32,
        ram_bytes: u64,
        creation_time: Option<u64>,
    ) -> Self {
        let safe_cpu = if cpu_pct.is_finite() { cpu_pct.clamp(0.0, 100.0) } else { 0.0 };
        let cpu_text = Arc::from(format!("{safe_cpu:.1}%"));
        let ram_text = Arc::from(crate::modules::memory::formatters::format_bytes(ram_bytes));
        let pid_text = Arc::from(pid.to_string());
        let delta_text = Arc::from("Stable");
        let clone_text = Arc::from("1x");
        let disk_io_text = Arc::from(crate::util::units::disk_rate(0.0));
        let mut item = Self {
            pid,
            start_time: 0,
            creation_time,
            drive_letter: None,
            name: Arc::clone(&name),
            exe_path: Arc::from(""),
            cpu_pct: safe_cpu,
            raw_cpu_pct: safe_cpu,
            ram_bytes,
            disk_read_mb_s: 0.0,
            disk_write_mb_s: 0.0,
            eco_qos: None,
            eco_mixed: false,
            ram_delta_10s: 0,
            clone_count: 1,
            is_cpu_hog: false,
            suspended: false,
            tree_depth: 0,
            pid_text,
            cpu_text,
            ram_text,
            delta_text,
            clone_text,
            disk_io_text,
            // Initialize tracking fields to force first formatting
            last_fmt_cpu_pct: f32::MAX,
            last_fmt_ram_bytes: u64::MAX,
            last_fmt_delta: i64::MAX,
            last_fmt_process_count: usize::MAX,
            last_fmt_io_total: f32::MAX,
        };
        item.is_cpu_hog = is_process_cpu_hog(item.cpu_pct, item.raw_cpu_pct);
        item
    }
    pub(crate) fn from_raw(raw: &RawProcessCpuRow) -> Self {
        let mut item = Self::new(
            raw.pid,
            Arc::clone(&raw.name),
            raw.cpu_usage,
            raw.ram_bytes,
            raw.creation_time,
        );
        item.start_time = raw.start_time;
        item.drive_letter = raw.drive_letter;
        item.disk_read_mb_s = raw.disk_read_mb_s;
        item.disk_write_mb_s = raw.disk_write_mb_s;
        item.eco_qos = raw.eco_qos;
        item.exe_path = raw.exe_path.clone().unwrap_or_default();
        item.raw_cpu_pct =
            if raw.raw_cpu_usage.is_finite() { raw.raw_cpu_usage.clamp(0.0, 10000.0) } else { 0.0 };
        // Seed fmt trackers so cpu/ram are not reformatted a second time.
        item.last_fmt_cpu_pct = item.cpu_pct;
        item.last_fmt_ram_bytes = item.ram_bytes;
        item.update_formatted();
        item
    }

    /// Updates pre-formatted fields only when underlying numeric values change.
    /// Avoids allocating new `Arc<str>` on every scan for stable processes.
    pub fn update_formatted(&mut self) {
        self.cpu_pct = if self.cpu_pct.is_finite() { self.cpu_pct.clamp(0.0, 100.0) } else { 0.0 };

        // Compare what the UI actually renders (one decimal), not a fixed epsilon:
        // a small move across a rounding boundary must still refresh the text.
        let cpu_changed = (self.cpu_pct * 10.0).round() != (self.last_fmt_cpu_pct * 10.0).round();
        let ram_changed = self.ram_bytes != self.last_fmt_ram_bytes;
        let delta_changed = self.ram_delta_10s != self.last_fmt_delta;
        let count_changed = self.clone_count != self.last_fmt_process_count;

        // pid_text never changes (PID is stable), skip reformatting
        // cpu_text: only if cpu_pct changed
        if cpu_changed {
            self.cpu_text = Arc::from(format!("{:.1}%", self.cpu_pct));
            self.last_fmt_cpu_pct = self.cpu_pct;
        }
        // ram_text: only if ram_bytes changed
        if ram_changed {
            self.ram_text =
                Arc::from(crate::modules::memory::formatters::format_bytes(self.ram_bytes));
            self.last_fmt_ram_bytes = self.ram_bytes;
        }
        // delta_text: only if projected 10-second delta changed
        if delta_changed {
            const SPIKE_BYTES: u64 = 512 * 1024;
            let abs = self.ram_delta_10s.unsigned_abs();
            self.delta_text = if abs < SPIKE_BYTES {
                Arc::from("Stable")
            } else if self.ram_delta_10s > 0 {
                Arc::from(format!("+{}", crate::modules::memory::formatters::format_bytes(abs)))
            } else {
                Arc::from(format!("-{}", crate::modules::memory::formatters::format_bytes(abs)))
            };
            self.last_fmt_delta = self.ram_delta_10s;
        }
        // clone_text: only if process_count changed
        if count_changed {
            self.clone_text = if self.clone_count > 1 {
                Arc::from(format!("{}x", self.clone_count))
            } else {
                Arc::from("1x")
            };
            self.last_fmt_process_count = self.clone_count;
        }
        // disk_io_text: only if the rendered 0.1 MB/s value changed
        let raw_io = self.disk_read_mb_s + self.disk_write_mb_s;
        let io_total = if raw_io.is_finite() { raw_io.max(0.0) } else { 0.0 };
        if (io_total * 10.0).round() != (self.last_fmt_io_total * 10.0).round() {
            self.disk_io_text = Arc::from(crate::util::units::disk_rate(io_total));
            self.last_fmt_io_total = io_total;
        }

        if self.clone_count <= 1 {
            self.is_cpu_hog = is_process_cpu_hog(self.cpu_pct, self.raw_cpu_pct);
        }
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
    /// Returns the raw process rows for table grouping/sorting.
    #[inline]
    pub fn processes_raw(&self) -> &[RawProcessCpuRow] {
        &self.raw_processes
    }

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
