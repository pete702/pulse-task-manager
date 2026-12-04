//! Pure mathematical model for memory telemetry -- zero dependencies on egui/sysinfo.

use std::sync::Arc;

use crate::modules::memory::process_spike::MemorySpikeEvent;

/// One raw process row with stable identity metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RawProcessRow {
    pub pid: u32,
    /// sysinfo start time (Unix seconds); the fallback identity when FILETIME is unknown.
    pub start_time: u64,
    pub name: Arc<str>,
    pub ram_bytes: u64,
    pub delta_bytes_per_sec: i64,
    pub exe_path: Option<Arc<str>>,
    pub creation_time: Option<u64>,
}

/// Incoming process sample: (PID, name, RAM, exe path, sysinfo start time).
pub type ProcessSample = (u32, Arc<str>, u64, Option<Arc<str>>, u64);

/// Time window for chart display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::enum_variant_names)]
pub enum ChartWindow {
    /// 1 minute (60 points at 1s interval).
    #[default]
    OneMin = 60,
    /// 5 minutes (300 points at 1s interval).
    FiveMin = 300,
    /// 15 minutes (900 points at 1s interval).
    FifteenMin = 900,
}

impl ChartWindow {
    #[inline]
    pub fn seconds(self) -> u32 {
        self as u32
    }

    pub fn label_en(self) -> &'static str {
        match self {
            ChartWindow::OneMin => "1m",
            ChartWindow::FiveMin => "5m",
            ChartWindow::FifteenMin => "15m",
        }
    }
}

/// A single snapshot of system memory state. All byte values use `u64`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemorySnapshot {
    pub ram_total_bytes: u64,
    pub ram_used_bytes: u64,
    pub ram_available_bytes: u64,
    pub ram_free_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_free_bytes: u64,

    // Windows kernel metrics (K32GetPerformanceInfo).
    pub commit_total_bytes: u64,
    pub commit_limit_bytes: u64,
    pub kernel_paged_bytes: u64,
    pub kernel_nonpaged_bytes: u64,
    pub system_handles: u32,
    pub system_threads: u32,
    pub system_processes: u32,
    pub ram_cached_bytes_override: u64,
    pub kernel_metrics_valid: bool,

    // Telemetry identity and timing.
    pub snapshot_id: u64,
    pub process_scan_id: u64,
    pub sample_elapsed_secs: f64,
    pub scan_duration_ms: f32,
    pub channel_overflows: u64,

    // Shared raw process rows (zero-copy on fast RAM-only ticks).
    pub processes: Arc<Vec<RawProcessRow>>,
    pub latest_spike: Option<MemorySpikeEvent>,
    pub has_heavy_process: bool,
}

impl MemorySnapshot {
    /// Returns real System Cache; falls back to `available - free` only when the
    /// kernel counters were unreadable. A valid zero cache stays an honest zero.
    #[inline]
    pub fn ram_cached_bytes(&self) -> u64 {
        if self.kernel_metrics_valid || self.ram_cached_bytes_override > 0 {
            self.ram_cached_bytes_override
        } else {
            self.ram_available_bytes.saturating_sub(self.ram_free_bytes)
        }
    }

    /// Physical-RAM split for the 3-segment bar: `(in use, standby/cache, free)`.
    /// The three parts never overlap and never exceed the total.
    #[inline]
    pub fn ram_breakdown_bytes(&self) -> (f64, f64, f64) {
        let total = self.ram_total_bytes as f64;
        if total <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let used = (self.ram_used_bytes as f64).clamp(0.0, total);
        let available = (self.ram_available_bytes as f64).clamp(0.0, total - used);
        let cache = (self.ram_cached_bytes() as f64).clamp(0.0, available);
        let free = (available - cache).max(0.0);
        (used, cache, free)
    }

    /// Returns RAM usage as percentage, clamped to `[0.0, 100.0]`.
    #[inline]
    pub fn ram_usage_percent(&self) -> f32 {
        if self.ram_total_bytes == 0 {
            return 0.0;
        }
        let pct = (self.ram_used_bytes as f64 / self.ram_total_bytes as f64) * 100.0;
        pct.clamp(0.0, 100.0) as f32
    }

    /// Returns Swap usage as percentage, clamped to `[0.0, 100.0]`.
    #[inline]
    pub fn swap_usage_percent(&self) -> f32 {
        if self.swap_total_bytes == 0 {
            return 0.0;
        }
        let pct = (self.swap_used_bytes as f64 / self.swap_total_bytes as f64) * 100.0;
        pct.clamp(0.0, 100.0) as f32
    }

    /// Returns Commit usage as percentage, clamped to `[0.0, 100.0]`.
    #[inline]
    pub fn commit_usage_percent(&self) -> f32 {
        if self.commit_limit_bytes == 0 {
            return 0.0;
        }
        let pct = (self.commit_total_bytes as f64 / self.commit_limit_bytes as f64) * 100.0;
        pct.clamp(0.0, 100.0) as f32
    }

    /// Alias for the Three Walls badge: Commit Charge percentage.
    #[inline]
    pub fn commit_charge_pct(&self) -> f32 {
        self.commit_usage_percent()
    }

    /// True when Commit Charge is meaningful (kernel counters readable, limit known).
    #[inline]
    pub fn commit_metrics_available(&self) -> bool {
        self.kernel_metrics_valid && self.commit_limit_bytes > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: u64 = 1 << 30;

    fn warm(used: u64, available: u64, cached: u64) -> MemorySnapshot {
        MemorySnapshot {
            ram_total_bytes: 16 * G,
            ram_used_bytes: used,
            ram_available_bytes: available,
            ram_cached_bytes_override: cached,
            kernel_metrics_valid: true,
            ..Default::default()
        }
    }

    #[test]
    fn valid_zero_system_cache_is_not_replaced_by_a_fallback() {
        let mut m = MemorySnapshot {
            ram_available_bytes: 8_u64 << 30,
            ram_free_bytes: 2_u64 << 30,
            ..Default::default()
        };
        assert_eq!(m.ram_cached_bytes(), 6_u64 << 30, "fallback without kernel telemetry");
        m.kernel_metrics_valid = true;
        assert_eq!(m.ram_cached_bytes(), 0, "a valid zero SystemCache stays zero");
        m.ram_cached_bytes_override = 1_u64 << 30;
        assert_eq!(m.ram_cached_bytes(), 1_u64 << 30);
    }

    #[test]
    fn ram_breakdown_splits_used_cache_and_free() {
        let (used, cache, free) = warm(7 * G, 9 * G, 8 * G).ram_breakdown_bytes();
        assert_eq!((used, cache, free), (7.0 * G as f64, 8.0 * G as f64, 1.0 * G as f64));
        assert!((used + cache + free - 16.0 * G as f64).abs() < 1.0);
    }

    #[test]
    fn ram_breakdown_never_overlaps_or_exceeds_total() {
        // available claims more than what is left after used.
        let (used, cache, free) = warm(10 * G, 10 * G, 4 * G).ram_breakdown_bytes();
        assert_eq!((used, cache, free), (10.0 * G as f64, 4.0 * G as f64, 2.0 * G as f64));
        // cache larger than the available remainder.
        let (_, cache, free) = warm(10 * G, 6 * G, 9 * G).ram_breakdown_bytes();
        assert_eq!((cache, free), (6.0 * G as f64, 0.0));
        // used above total.
        let m = MemorySnapshot {
            ram_total_bytes: 4 * G,
            ram_used_bytes: 9 * G,
            ram_available_bytes: 9 * G,
            ram_cached_bytes_override: G,
            kernel_metrics_valid: true,
            ..Default::default()
        };
        assert_eq!(m.ram_breakdown_bytes(), (4.0 * G as f64, 0.0, 0.0));
        // unknown total.
        assert_eq!(MemorySnapshot::default().ram_breakdown_bytes(), (0.0, 0.0, 0.0));
    }
}
