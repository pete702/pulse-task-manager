//! Unit tests for dt-normalised process memory deltas.

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::modules::memory::delta_tracker::ProcessDeltaTracker;
    use crate::modules::memory::model::ProcessSample;
    use std::time::{Duration, Instant};

    fn row(pid: u32, name: &str, ram: u64) -> ProcessSample {
        (pid, Arc::from(name), ram, None, 1_000 + pid as u64)
    }

    fn row_started(pid: u32, name: &str, ram: u64, start: u64) -> ProcessSample {
        (pid, Arc::from(name), ram, None, start)
    }

    #[test]
    fn test_first_tick_has_zero_delta() {
        let t0 = Instant::now();
        let mut tracker = ProcessDeltaTracker::new();
        let out = tracker.track_at(
            &[row(100, "chrome.exe", 1_000_000_000), row(200, "game.exe", 3_000_000_000)],
            t0,
        );
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].delta_bytes_per_sec, 0);
        assert_eq!(out[1].delta_bytes_per_sec, 0);
    }

    #[test]
    fn test_delta_normalised_by_elapsed_time() {
        let t0 = Instant::now();
        let mut tracker = ProcessDeltaTracker::new();
        tracker.track_at(&[row(100, "chrome.exe", 1_000_000_000)], t0);
        let out =
            tracker.track_at(&[row(100, "chrome.exe", 1_050_000_000)], t0 + Duration::from_secs(2));
        assert_eq!(out[0].delta_bytes_per_sec, 25_000_000);
    }

    #[test]
    fn test_delta_is_clamped_when_samples_are_too_close() {
        let t0 = Instant::now();
        let mut tracker = ProcessDeltaTracker::new();
        tracker.track_at(&[row(100, "chrome.exe", 1_000_000_000)], t0);
        let out = tracker
            .track_at(&[row(100, "chrome.exe", 1_050_000_000)], t0 + Duration::from_millis(1));
        assert_eq!(out[0].delta_bytes_per_sec, 0);
    }

    #[test]
    fn test_shrinking_process_has_negative_rate() {
        let t0 = Instant::now();
        let mut tracker = ProcessDeltaTracker::new();
        tracker.track_at(&[row(100, "chrome.exe", 1_050_000_000)], t0);
        let out =
            tracker.track_at(&[row(100, "chrome.exe", 1_020_000_000)], t0 + Duration::from_secs(2));
        assert_eq!(out[0].delta_bytes_per_sec, -15_000_000);
    }

    #[test]
    fn test_new_process_has_zero_delta() {
        let t0 = Instant::now();
        let mut tracker = ProcessDeltaTracker::new();
        tracker.track_at(&[row(100, "chrome.exe", 1_000_000_000)], t0);
        let out = tracker.track_at(
            &[row(100, "chrome.exe", 1_000_000_000), row(200, "game.exe", 3_000_000_000)],
            t0 + Duration::from_secs(1),
        );
        assert_eq!(out.iter().find(|p| p.pid == 200).unwrap().delta_bytes_per_sec, 0);
    }

    #[test]
    fn test_stale_pid_is_forgotten_and_reappears_with_zero_delta() {
        let t0 = Instant::now();
        let mut tracker = ProcessDeltaTracker::new();
        tracker.track_at(
            &[row(100, "chrome.exe", 1_000_000_000), row(200, "game.exe", 3_000_000_000)],
            t0,
        );
        tracker.track_at(&[row(100, "chrome.exe", 1_000_000_000)], t0 + Duration::from_secs(1));
        let out = tracker.track_at(
            &[row(100, "chrome.exe", 1_000_000_000), row(200, "game.exe", 3_000_000_000)],
            t0 + Duration::from_secs(2),
        );
        assert_eq!(out.iter().find(|p| p.pid == 200).unwrap().delta_bytes_per_sec, 0);
    }

    #[test]
    fn test_reused_pid_with_new_start_time_has_zero_delta() {
        let t0 = Instant::now();
        let mut tracker = ProcessDeltaTracker::new();
        tracker.track_at(&[row_started(100, "chrome.exe", 1_000_000_000, 5_000)], t0);
        let out = tracker.track_at(
            &[row_started(100, "chrome.exe", 9_000_000_000, 9_000)],
            t0 + Duration::from_secs(1),
        );
        assert_eq!(out[0].delta_bytes_per_sec, 0, "PID reuse must not inherit stale deltas");
    }

    #[test]
    fn creation_probe_budget_cold_and_warm() {
        use crate::modules::memory::delta_tracker::creation_probe_budget;
        assert_eq!(creation_probe_budget(0), 256);
        assert_eq!(creation_probe_budget(31), 256);
        assert_eq!(creation_probe_budget(32), 128);
    }

    #[test]
    fn short_interval_projects_non_zero_delta() {
        let t0 = Instant::now();
        let mut tracker = ProcessDeltaTracker::new();
        tracker.track_at(&[row(100, "chrome.exe", 1_000_000_000)], t0);
        let out = tracker
            .track_at(&[row(100, "chrome.exe", 1_050_000_000)], t0 + Duration::from_millis(500));
        assert_ne!(out[0].delta_bytes_per_sec, 0);
    }

    #[test]
    fn short_interval_rate_is_plain_delta_over_dt() {
        let t0 = Instant::now();
        let mut tracker = ProcessDeltaTracker::new();
        tracker.track_at(&[row(100, "chrome.exe", 1_000_000_000)], t0);
        let out = tracker
            .track_at(&[row(100, "chrome.exe", 1_050_000_000)], t0 + Duration::from_millis(500));
        assert_eq!(out[0].delta_bytes_per_sec, 100_000_000, "50 MB / 0.5 s without extra scaling");
    }

    #[test]
    fn cached_memory_tooltip_text() {
        use crate::modules::memory::top_cards::cached_memory_tooltip;
        assert_eq!(
            cached_memory_tooltip(),
            "OS file cache (SystemCache) -- may differ from Task Manager"
        );
    }
}
