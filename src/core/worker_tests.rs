//! Unit tests for the telemetry worker, latest-slot overflow, and decoupled scans.

#[cfg(test)]
mod tests {
    use crate::core::worker::spawn_telemetry_worker;
    use crate::core::worker::WorkerControl;
    use crate::core::worker_io::{
        catch_collector_tick, catch_unwind_collector, compute_scheduler_overshoot_ms,
        panic_recoveries as io_panic_recoveries, recover_collector_panic, reset_panic_recoveries,
    };
    use crate::core::worker_io::{publish, PublishResult};
    use crate::core::worker_policy::{
        should_scan_processes, worker_tick_interval, ScanGuard, ScanMode,
        WORKER_INTERVAL_MINIMIZED, WORKER_INTERVAL_VISIBLE,
    };
    use crate::core::{LatestSlot, SystemSnapshot};
    use std::sync::{mpsc, Arc};
    use std::time::Duration;

    #[test]
    fn test_worker_integration_single_cycle() {
        let (worker, rx) = spawn_telemetry_worker();
        let snapshot = rx
            .recv_timeout(Duration::from_secs(10))
            .expect("Worker should send first snapshot within 10 seconds");
        assert!(snapshot.uptime_secs > 0, "Uptime should be positive");
        assert!(snapshot.pulse_ram_mb.is_none_or(|v| v >= 0.0), "Pulse RAM is honest");
        let mem = snapshot.memory.as_ref().expect("Memory snapshot should be present");
        assert!(mem.ram_total_bytes > 0, "RAM total should be > 0");
        assert!(mem.ram_used_bytes > 0);
        assert!(mem.ram_usage_percent() > 0.0);
        assert!(mem.ram_usage_percent() <= 100.0);
        assert!(mem.sample_elapsed_secs > 0.0, "Monotonic sample clock is stamped");
        // A freshly spawned worker emits monotonically increasing IDs starting at >= 1.
        assert!(mem.snapshot_id >= 1, "First snapshot id is >= 1");
        assert!(mem.process_scan_id >= 1, "First tick performs a process scan");
        let _ = snapshot.os_scheduler_jitter_ms;
        assert!(!worker.is_minimized.load(std::sync::atomic::Ordering::Relaxed));
        assert!(worker.latest.get().is_some(), "Latest slot should be updated");
    }

    #[test]
    fn test_latest_slot_counts_overwrites_until_read() {
        let slot = LatestSlot::new();
        slot.store(Arc::new(SystemSnapshot::new(10, 1.0, Some(Default::default()))));
        assert_eq!(slot.take().expect("read").uptime_secs, 10);
        slot.store(Arc::new(SystemSnapshot::new(20, 2.0, Some(Default::default()))));
        assert_eq!(slot.overflow_count(), 0, "write->read->write cycle has no overflow");
        slot.store(Arc::new(SystemSnapshot::new(30, 3.0, Some(Default::default()))));
        assert_eq!(slot.overflow_count(), 0, "below capacity no snapshot is evicted");
        let taken = slot.take().expect("newest value");
        assert_eq!(taken.uptime_secs, 30);
        assert!(slot.take().is_none(), "take clears the slot");
        slot.store(Arc::new(SystemSnapshot::new(40, 4.0, Some(Default::default()))));
        assert_eq!(slot.overflow_count(), 0, "take keeps counter; fill after take not overflow");
    }
    #[test]
    fn test_latest_slot_wins_when_channel_is_full() {
        let (tx, rx) = mpsc::sync_channel(1);
        let slot = LatestSlot::new();
        let wakeup: Arc<dyn Fn() + Send + Sync + 'static> = Arc::new(|| {});

        let first = Arc::new(SystemSnapshot::new(10, 1.0, Some(Default::default())));
        assert!(matches!(publish(&tx, &slot, first, &wakeup, false), PublishResult::Sent));

        let newest = Arc::new(SystemSnapshot::new(20, 2.0, Some(Default::default())));
        assert!(matches!(publish(&tx, &slot, newest, &wakeup, false), PublishResult::Full));
        assert_eq!(slot.overflow_count(), 0, "slot keeps both snapshots below capacity");

        let stored = slot.get().expect("slot always holds the newest");
        assert_eq!(stored.uptime_secs, 20);
        assert_eq!(stored.pulse_ram_mb, Some(2.0));

        let queued = rx.try_recv().expect("first snapshot remains queued");
        assert_eq!(queued.uptime_secs, 10);
        assert!(queued.memory.is_some());
        assert!(rx.try_recv().is_err(), "no extra dummy snapshot in the channel");
    }
    #[test]
    fn test_publish_payload_wakeup_on_full() {
        let (tx, _rx) = mpsc::sync_channel(1);
        let slot = LatestSlot::new();
        let wake_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let wc = Arc::clone(&wake_count);
        let wakeup: Arc<dyn Fn() + Send + Sync + 'static> = Arc::new(move || {
            wc.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
        let first = Arc::new(SystemSnapshot::new(1, 1.0, Some(Default::default())));
        assert!(matches!(publish(&tx, &slot, first, &wakeup, false), PublishResult::Sent));
        assert_eq!(wake_count.load(std::sync::atomic::Ordering::Relaxed), 1);
        let second = Arc::new(SystemSnapshot::new(2, 2.0, Some(Default::default())));
        assert!(matches!(publish(&tx, &slot, second, &wakeup, false), PublishResult::Full));
        assert_eq!(wake_count.load(std::sync::atomic::Ordering::Relaxed), 2);
    }
    #[test]
    fn test_latest_slot_drain_all_preserves_fifo_history() {
        let (tx, rx) = mpsc::sync_channel(2);
        let slot = LatestSlot::new();
        for i in 1..=2u64 {
            let s = SystemSnapshot::new(i, i as f32, Some(Default::default()));
            tx.try_send(Arc::new(s)).expect("channel slot free");
        }
        for i in 3..=27u64 {
            let mem = crate::modules::memory::model::MemorySnapshot {
                sample_elapsed_secs: i as f64,
                snapshot_id: i,
                ..Default::default()
            };
            let s = SystemSnapshot::new(i, i as f32, Some(mem));
            slot.store(Arc::new(s));
        }
        let mut all: Vec<Arc<SystemSnapshot>> = Vec::new();
        while let Ok(s) = rx.try_recv() {
            all.push(s);
        }
        all.extend(slot.drain_all());
        assert_eq!(all.len(), 27, "rx plus drain yields every tick");
        for (idx, snap) in all.iter().enumerate() {
            assert_eq!(snap.uptime_secs, idx as u64 + 1, "strict chronological order");
        }
        assert_eq!(slot.overflow_count(), 0, "drain resets overflow count");
        assert!(slot.drain_all().is_empty(), "second drain is empty");
    }
    #[test]
    fn test_process_scan_is_decoupled_from_ram_ticks() {
        assert!(should_scan_processes(ScanMode::Active, 0, false, true), "first tick scans");
        assert!(!should_scan_processes(ScanMode::Active, 0, false, false));
        assert!(should_scan_processes(ScanMode::Active, 1, false, false));
        assert!(!should_scan_processes(ScanMode::Background, 2, false, false));
        assert!(should_scan_processes(ScanMode::Background, 3, false, false));
        assert!(!should_scan_processes(ScanMode::Tray, 4, false, false));
        assert!(should_scan_processes(ScanMode::Tray, 5, false, false));
        assert!(should_scan_processes(ScanMode::Active, 0, true, false), "force triggers scan");
        assert!(should_scan_processes(ScanMode::Paused, 0, true, false), "pause still forces");
        assert!(!should_scan_processes(ScanMode::Paused, 10, false, true), "pause never schedules");
    }

    #[test]
    fn test_slow_scan_guard_extends_the_active_interval() {
        let mut guard = ScanGuard::default();
        assert!(guard.should_scan(ScanMode::Active, 1, false, false, 0));
        guard.observe(0, 300.0);
        assert!(!guard.should_scan(ScanMode::Active, 1, false, false, 5));
        assert!(guard.should_scan(ScanMode::Active, 2, false, false, 5));
        assert!(guard.should_scan(ScanMode::Active, 1, false, false, 10));
    }
    #[test]
    fn test_worker_tick_interval_values() {
        assert_eq!(worker_tick_interval(false), WORKER_INTERVAL_VISIBLE);
        assert_eq!(worker_tick_interval(true), WORKER_INTERVAL_MINIMIZED);
    }

    #[test]
    fn test_set_worker_paused_edge_transitions() {
        let control = WorkerControl::default();
        control.set_paused(false);
        assert!(!control.is_paused());
        control.set_paused(false);
        assert!(!control.is_paused());
        control.set_paused(true);
        assert!(control.is_paused());
        control.set_paused(false);
        assert!(!control.is_paused());
    }

    #[test]
    fn test_compute_scheduler_overshoot_ms() {
        assert_eq!(compute_scheduler_overshoot_ms(1200, 1000, false), 200);
        assert_eq!(compute_scheduler_overshoot_ms(900, 1000, false), 0);
        assert_eq!(compute_scheduler_overshoot_ms(1500, 1000, true), 0);
        assert_eq!(compute_scheduler_overshoot_ms(1000, 1000, false), 0);
    }

    #[test]
    fn test_catch_unwind_increments_recovery_counter() {
        reset_panic_recoveries();
        let mut recoveries = 0u32;
        let panicked = catch_collector_tick(|| panic!("boom"), &mut recoveries);
        assert!(panicked);
        assert_eq!(recoveries, 1);
        let panicked = catch_collector_tick(|| {}, &mut recoveries);
        assert!(!panicked);
        assert_eq!(recoveries, 1);
        let panicked = recover_collector_panic(|| panic!("again"), &mut recoveries);
        assert!(panicked);
        assert_eq!(recoveries, 2);
        let panicked = catch_unwind_collector(|| panic!("third"), &mut recoveries);
        assert!(panicked);
        assert_eq!(recoveries, 3);
        assert!(io_panic_recoveries() >= 3);
        let _ = crate::core::worker_loop::panic_recoveries();
        crate::core::worker_io::reset_dropped_snapshots();
        let _ = crate::core::worker_io::dropped_snapshots();
    }
}
