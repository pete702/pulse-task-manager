//! CPU collector tests.

use super::{
    apply_pending_eco, creation_probe_budget, pid_contains, should_advance_disk_baseline,
    CpuCollector,
};
use crate::modules::cpu::model::RawProcessCpuRow;
use crate::modules::cpu::table_sort::contains_ci;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Serializes tests that share the process-global `ORIG_PRIORITY` map.
static PRIO_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn prio_guard() -> std::sync::MutexGuard<'static, ()> {
    PRIO_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn eco_row(pid: u32, start: u64, eco: Option<bool>) -> RawProcessCpuRow {
    RawProcessCpuRow { pid, start_time: start, eco_qos: eco, ..Default::default() }
}

#[test]
fn pending_eco_primes_the_probe_cache_so_it_does_not_roll_back() {
    let now = Instant::now();
    let key = (42, 100);
    let mut collector = CpuCollector::new();
    collector.eco_cache.insert(key, (false, now - Duration::from_secs(200)));
    let mut pending = HashMap::new();
    pending.insert(key, Some(true));
    let mut rows = vec![eco_row(42, 100, Some(false))];
    apply_pending_eco(&mut rows, &mut collector.eco_cache, &pending, now);
    assert_eq!(rows[0].eco_qos, Some(true));
    assert_eq!(collector.eco_cache.get(&key).map(|v| v.0), Some(true));

    // The next scan has no pending entry; the fresh cache keeps the action.
    rows[0].eco_qos = None;
    crate::modules::cpu::collector_eco::fill_eco_qos(
        &mut rows,
        &mut collector.eco_cache,
        &mut collector.eco_cursor,
    );
    assert_eq!(rows[0].eco_qos, Some(true), "a successful action must not revert");
}

#[test]
fn pending_unknown_clears_the_stale_eco_badge() {
    let now = Instant::now();
    let key = (43, 100);
    let mut cache = HashMap::new();
    cache.insert(key, (true, now));
    let mut pending = HashMap::new();
    pending.insert(key, None);
    let mut rows = vec![eco_row(43, 100, Some(true))];
    apply_pending_eco(&mut rows, &mut cache, &pending, now);
    assert_eq!(rows[0].eco_qos, None);
    assert!(!cache.contains_key(&key), "unknown state drops the cached value");
}

#[test]
fn disk_rates_from_prev_first_sample_none() {
    assert_eq!(CpuCollector::disk_rates_from_prev(None, 1_000_000, 2_000_000, 1.0), (0.0, 0.0));
}
#[test]
fn disk_rates_from_prev_second_sample_finite() {
    let (r, w) = CpuCollector::disk_rates_from_prev(Some((0, 0)), 1_048_576, 2_097_152, 1.0);
    assert!((r - 1.0).abs() < 1e-6);
    assert!((w - 2.0).abs() < 1e-6);
}
#[test]
fn disk_rates_from_prev_counter_rollback_zeroes() {
    assert_eq!(CpuCollector::disk_rates_from_prev(Some((500, 500)), 100, 100, 1.0), (0.0, 0.0));
}
#[test]
fn short_skip_keeps_the_cumulative_disk_baseline() {
    // A sub-0.2 s tick must keep the previous byte baseline (only a brand-new PID is primed).
    assert!(!should_advance_disk_baseline(true, true));
    assert!(should_advance_disk_baseline(true, false));
    assert!(should_advance_disk_baseline(false, true));
}
#[test]
fn disk_rate_uses_production_helper() {
    assert_eq!(CpuCollector::disk_rate(200, 100, 1.0), 100);
    assert_eq!(CpuCollector::disk_rate(100, 200, 1.0), 0);
    assert_eq!(CpuCollector::disk_rate(200, 100, 0.0), 0);
    assert_eq!(CpuCollector::disk_rate(1_000_000, 0, 2.0), 500_000);
}
#[test]
fn contains_ci_ascii_and_unicode() {
    assert!(contains_ci("Chrome.exe", "chrome"));
    assert!(contains_ci("CHROME.EXE", "chrome"));
    assert!(!contains_ci("chrome.exe", "edge"));
    assert!(contains_ci("", ""));
    let upper = "\u{041f}\u{0440}\u{043e}\u{0446}\u{0435}\u{0441}";
    let lower = "\u{043f}\u{0440}\u{043e}\u{0446}\u{0435}\u{0441}";
    assert!(contains_ci(upper, lower));
    assert!(contains_ci(lower, upper));
    assert!(!contains_ci(lower, "other"));
}
#[test]
fn is_process_cpu_hog_core_saturation_distinct_values() {
    use crate::modules::cpu::model::is_process_cpu_hog;
    assert!(is_process_cpu_hog(3.6, 100.0));
    assert!(!is_process_cpu_hog(3.6, 3.6));
}

#[test]
fn creation_probe_budget_cold_and_warm() {
    assert_eq!(creation_probe_budget(0), 256);
    assert_eq!(creation_probe_budget(31), 256);
    assert_eq!(creation_probe_budget(32), 128);
    assert_eq!(creation_probe_budget(100), 128);
}

#[test]
fn pid_contains_edges() {
    assert!(pid_contains(0, "0"));
    assert!(pid_contains(99999, "999"));
    assert!(!pid_contains(12, "123"));
    assert!(!pid_contains(100, "9"));
    assert!(!pid_contains(99999, ""));
    assert!(!pid_contains(1234, "12a"));
}

mod qos_action {
    #[cfg(target_os = "windows")]
    use crate::platform::qos::target_for;
    use crate::platform::qos::{
        build_throttling_masks, is_system_process, open_process_file_location,
        resolve_restore_priority, ORIG_PRIORITY,
    };
    use std::collections::{HashMap, VecDeque};
    use std::sync::Mutex;

    #[test]
    fn test_is_system_process_and_masks() {
        assert!(is_system_process("System") && is_system_process("svchost.exe"));
        assert!(!is_system_process("chrome.exe"));
        let (on_c, on_s) = build_throttling_masks(true);
        let (off_c, off_s) = build_throttling_masks(false);
        assert!(on_c != 0 && on_s != 0 && off_c != 0 && off_s == 0);
    }
    #[cfg(target_os = "windows")]
    #[test]
    fn test_target_for_rejects_none_on_windows() {
        assert!(target_for(123, "app.exe", None, None).is_none());
        assert!(target_for(123, "app.exe", Some(42), None).is_some());
    }
    #[test]
    fn open_location_rejects_system_pid_4() {
        assert!(open_process_file_location(4, "System", None, None).is_err());
    }
    #[test]
    fn priority_restore_and_fifo_eviction() {
        let _guard = super::prio_guard();
        let key = (999_001u32, 777u64);
        let slot = ORIG_PRIORITY.get_or_init(|| Mutex::new((HashMap::new(), VecDeque::new())));
        {
            let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
            let (map, order) = &mut *g;
            crate::util::remove_capped_fifo(map, order, &key);
        }
        assert!(resolve_restore_priority(key).is_err());
        {
            let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
            let (map, order) = &mut *g;
            crate::util::insert_capped_fifo(map, order, 512, key, 0x20u32);
        }
        assert_eq!(resolve_restore_priority(key).unwrap(), 0x20);
        {
            let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
            let (map, order) = &mut *g;
            crate::util::remove_capped_fifo(map, order, &key);
            map.clear();
            order.clear();
            for i in 0..513u32 {
                crate::util::insert_capped_fifo(map, order, 512, (10_000 + i, 1), i);
            }
            assert!(!map.contains_key(&(10_000, 1)) && map.contains_key(&(10_001, 1)));
            map.clear();
            order.clear();
        }
    }
}

#[cfg(windows)]
#[test]
fn live_eco_qos_enable_and_restore_roundtrip() {
    use crate::platform::handle::SafeHandle;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use windows_sys::Win32::System::Threading::{GetPriorityClass, IDLE_PRIORITY_CLASS};

    #[allow(unsafe_code)]
    fn query_prio(pid: u32) -> u32 {
        let handle = SafeHandle::open_process(pid).expect("open child for priority query");
        unsafe { GetPriorityClass(handle.as_raw()) }
    }

    struct ChildGuard(std::process::Child);
    impl Drop for ChildGuard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    let child = Command::new("ping")
        .args(["-n", "30", "127.0.0.1"])
        .creation_flags(0x08000000)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn ping child");
    let guard = ChildGuard(child);
    let pid = guard.0.id();
    let _prio_guard = prio_guard();
    let initial_prio = query_prio(pid);
    assert_ne!(initial_prio, 0);
    let ct = crate::modules::memory::query_creation_time_by_pid(pid).expect("child creation time");
    let exe = crate::modules::memory::query_process_exe_path(pid);
    crate::platform::qos::set_process_eco_qos(pid, "ping.exe", Some(ct), exe.clone(), true)
        .expect("enable EcoQoS on child");
    assert_eq!(crate::platform::qos::is_process_eco_qos(pid), Some(true));
    assert_eq!(query_prio(pid), IDLE_PRIORITY_CLASS);
    crate::platform::qos::set_process_eco_qos(pid, "ping.exe", Some(ct), exe, false)
        .expect("disable EcoQoS and restore priority on child");
    assert_eq!(crate::platform::qos::is_process_eco_qos(pid), Some(false));
    assert_eq!(query_prio(pid), initial_prio);
}
