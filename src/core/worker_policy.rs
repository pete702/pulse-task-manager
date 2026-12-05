//! Worker polling policy constants for PULSE telemetry.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static TRAY_HIDDEN: AtomicBool = AtomicBool::new(false);

/// Marks the window as tray-hidden (used by the Windows tray shell; state is testable anywhere).
#[cfg(any(target_os = "windows", test))]
pub fn set_tray_hidden(hidden: bool) {
    TRAY_HIDDEN.store(hidden, Ordering::SeqCst);
}

pub fn is_tray_hidden() -> bool {
    TRAY_HIDDEN.load(Ordering::SeqCst)
}

/// Worker tick interval when UI is visible (1 second).
pub const WORKER_INTERVAL_VISIBLE: Duration = Duration::from_millis(1000);

/// Worker tick interval when UI is minimized (2 second telemetry).
pub const WORKER_INTERVAL_MINIMIZED: Duration = Duration::from_millis(2000);

pub fn worker_tick_interval(minimized: bool) -> Duration {
    if minimized {
        WORKER_INTERVAL_MINIMIZED
    } else {
        WORKER_INTERVAL_VISIBLE
    }
}

/// Telemetry slows for both a minimized window and a tray-hidden one: `ScanMode::Tray`
/// covers both, so the tick interval must not look at the minimized flag alone.
pub fn telemetry_slowdown(is_minimized: bool, tray_hidden: bool) -> bool {
    is_minimized || tray_hidden
}

/// Process cadence selected from the UI state. One cadence tick is one second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanMode {
    /// Master process view is visible and the window is focused.
    Active,
    /// Window is visible but another tab is active or focus belongs elsewhere.
    Background,
    /// Window is minimized or hidden in the tray.
    Tray,
    /// Global telemetry is paused; only an explicit request may scan.
    Paused,
}

/// Active process scan interval (1 second).
pub const ACTIVE_SCAN_INTERVAL: Duration = Duration::from_secs(1);

/// Background process scan interval (3 seconds).
pub const BACKGROUND_SCAN_INTERVAL: Duration = Duration::from_secs(3);

/// Tray process scan interval (5 seconds).
pub const TRAY_SCAN_INTERVAL: Duration = Duration::from_secs(5);

/// Slow-scan guard interval (2 seconds).
pub const SLOW_SCAN_INTERVAL: Duration = Duration::from_secs(2);

/// Slow-scan guard window (10 seconds).
pub const SLOW_SCAN_HOLD: Duration = Duration::from_secs(10);

/// A process scan longer than this arms the slow-scan guard.
pub const SLOW_SCAN_THRESHOLD_MS: f32 = 250.0;

impl ScanMode {
    /// Compact representation used by the worker's atomic mode cell.
    pub const fn as_u8(self) -> u8 {
        match self {
            ScanMode::Active => 0,
            ScanMode::Background => 1,
            ScanMode::Tray => 2,
            ScanMode::Paused => 3,
        }
    }

    /// Decodes the worker's atomic mode cell; unknown values fall back to Background.
    pub const fn from_u8(value: u8) -> Self {
        match value {
            0 => ScanMode::Active,
            2 => ScanMode::Tray,
            3 => ScanMode::Paused,
            _ => ScanMode::Background,
        }
    }

    /// Process scan interval for this mode; `None` means no scheduled scan.
    pub const fn interval(self) -> Option<Duration> {
        match self {
            ScanMode::Active => Some(ACTIVE_SCAN_INTERVAL),
            ScanMode::Background => Some(BACKGROUND_SCAN_INTERVAL),
            ScanMode::Tray => Some(TRAY_SCAN_INTERVAL),
            ScanMode::Paused => None,
        }
    }

    /// Interval in one-second cadence ticks.
    pub const fn interval_ticks(self) -> Option<u64> {
        match self.interval() {
            Some(interval) => Some(interval.as_secs()),
            None => None,
        }
    }
}

/// RAM usage threshold that triggers the high-pressure banner.
pub const HIGH_RAM_PRESSURE_PCT: f32 = 85.0;

/// Runs a scan only when the interval has elapsed. Force and the first tick bypass cadence;
/// a paused mode still honours force requests but never schedules scans on its own.
fn should_scan_with_interval(
    interval_ticks: Option<u64>,
    ticks_since_scan: u64,
    force_request: bool,
    is_first_tick: bool,
) -> bool {
    if force_request {
        return true;
    }
    let Some(interval) = interval_ticks else {
        return false;
    };
    if is_first_tick {
        return true;
    }
    ticks_since_scan > 0 && ticks_since_scan >= interval
}

/// Cadence gate for full process scans.
pub fn should_scan_processes(
    mode: ScanMode,
    ticks_since_scan: u64,
    force_request: bool,
    is_first_tick: bool,
) -> bool {
    should_scan_with_interval(mode.interval_ticks(), ticks_since_scan, force_request, is_first_tick)
}

/// Tracks the post-slow-scan guard. While armed, the process interval is at least two seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanGuard {
    slow_until_tick: u64,
}

impl ScanGuard {
    /// Arms the guard when the completed scan took longer than the threshold.
    pub fn observe(&mut self, now_tick: u64, scan_duration_ms: f32) {
        if scan_duration_ms > SLOW_SCAN_THRESHOLD_MS {
            self.slow_until_tick = now_tick.saturating_add(SLOW_SCAN_HOLD.as_secs());
        }
    }

    /// True while the guard still requires a slower process interval.
    pub fn is_slow(&self, now_tick: u64) -> bool {
        now_tick < self.slow_until_tick
    }

    /// Effective interval after applying the slow-scan guard.
    pub fn interval_ticks(&self, mode: ScanMode, now_tick: u64) -> Option<u64> {
        let base = mode.interval_ticks()?;
        if self.is_slow(now_tick) {
            Some(base.max(SLOW_SCAN_INTERVAL.as_secs()))
        } else {
            Some(base)
        }
    }

    /// Guarded cadence gate. Force and first-tick semantics match `should_scan_processes`.
    pub fn should_scan(
        &self,
        mode: ScanMode,
        ticks_since_scan: u64,
        force_request: bool,
        is_first_tick: bool,
        now_tick: u64,
    ) -> bool {
        if self.is_slow(now_tick) {
            should_scan_with_interval(
                self.interval_ticks(mode, now_tick),
                ticks_since_scan,
                force_request,
                is_first_tick,
            )
        } else {
            should_scan_processes(mode, ticks_since_scan, force_request, is_first_tick)
        }
    }
}

/// CPU totals must be re-collected for a forced scan; a plain wake can reuse the
/// previous sample without pretending it is fresh.
pub fn should_collect_cpu(due: bool, force_request: bool, has_last: bool) -> bool {
    due || force_request || !has_last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimized_interval_is_slower_than_visible() {
        assert_eq!(WORKER_INTERVAL_VISIBLE, Duration::from_millis(1000));
        assert_eq!(WORKER_INTERVAL_MINIMIZED, Duration::from_millis(2000));
        assert_eq!(worker_tick_interval(false), WORKER_INTERVAL_VISIBLE);
        assert_eq!(worker_tick_interval(true), WORKER_INTERVAL_MINIMIZED);
    }

    #[test]
    fn tray_hidden_also_slows_telemetry_without_minimizing() {
        assert!(!telemetry_slowdown(false, false));
        assert!(telemetry_slowdown(true, false));
        assert!(telemetry_slowdown(false, true), "tray-hidden is not minimized but must slow");
        assert!(telemetry_slowdown(true, true));
    }

    #[test]
    fn tray_hidden_flag_roundtrips() {
        set_tray_hidden(true);
        assert!(is_tray_hidden());
        set_tray_hidden(false);
        assert!(!is_tray_hidden());
    }

    #[test]
    fn mode_intervals_are_exact() {
        assert_eq!(ScanMode::Active.interval(), Some(Duration::from_secs(1)));
        assert_eq!(ScanMode::Background.interval(), Some(Duration::from_secs(3)));
        assert_eq!(ScanMode::Tray.interval(), Some(Duration::from_secs(5)));
        assert_eq!(ScanMode::Paused.interval(), None);
        assert_eq!(ScanMode::Active.interval_ticks(), Some(1));
        assert_eq!(ScanMode::Background.interval_ticks(), Some(3));
        assert_eq!(ScanMode::Tray.interval_ticks(), Some(5));
        assert_eq!(ScanMode::Paused.interval_ticks(), None);
    }

    #[test]
    fn cadence_respects_each_mode_interval() {
        assert!(!should_scan_processes(ScanMode::Active, 0, false, false));
        assert!(should_scan_processes(ScanMode::Active, 1, false, false));
        assert!(!should_scan_processes(ScanMode::Background, 2, false, false));
        assert!(should_scan_processes(ScanMode::Background, 3, false, false));
        assert!(!should_scan_processes(ScanMode::Tray, 4, false, false));
        assert!(should_scan_processes(ScanMode::Tray, 5, false, false));
    }

    #[test]
    fn first_tick_and_force_bypass_cadence() {
        for mode in [ScanMode::Active, ScanMode::Background, ScanMode::Tray] {
            assert!(should_scan_processes(mode, 0, false, true), "{mode:?} first tick");
            assert!(should_scan_processes(mode, 0, true, false), "{mode:?} force");
        }
        assert!(!should_scan_processes(ScanMode::Paused, 0, false, true));
        assert!(should_scan_processes(ScanMode::Paused, 0, true, false));
    }

    #[test]
    fn paused_mode_never_scans_on_its_own() {
        for ticks in [0, 1, 3, 5, 60] {
            assert!(!should_scan_processes(ScanMode::Paused, ticks, false, false));
        }
        assert!(!should_scan_processes(ScanMode::Paused, 0, false, true));
    }

    #[test]
    fn slow_scan_guard_uses_two_seconds_for_ten_seconds() {
        let mut guard = ScanGuard::default();
        guard.observe(0, 251.0);
        assert!(guard.is_slow(0));
        assert!(guard.is_slow(9));
        assert!(!guard.is_slow(10));
        assert_eq!(guard.interval_ticks(ScanMode::Active, 9), Some(2));
        assert!(!guard.should_scan(ScanMode::Active, 1, false, false, 9));
        assert!(guard.should_scan(ScanMode::Active, 2, false, false, 9));
        assert_eq!(guard.interval_ticks(ScanMode::Active, 10), Some(1));
        assert!(guard.should_scan(ScanMode::Active, 1, false, false, 10));
    }

    #[test]
    fn slow_scan_guard_ignores_fast_and_borderline_scans() {
        let mut guard = ScanGuard::default();
        guard.observe(0, 250.0);
        assert!(!guard.is_slow(0));
        guard.observe(0, 100.0);
        assert!(!guard.is_slow(0));
        assert_eq!(guard.interval_ticks(ScanMode::Active, 0), Some(1));
    }

    #[test]
    fn forced_scans_collect_fresh_cpu() {
        assert!(should_collect_cpu(false, true, true), "force must not reuse the old sample");
        assert!(!should_collect_cpu(false, false, true), "a plain wake reuses the last sample");
        assert!(should_collect_cpu(true, false, true), "the normal cadence collects");
        assert!(should_collect_cpu(false, false, false), "the first sample is always collected");
    }
}
