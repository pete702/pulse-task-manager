//! Unit tests for PulseApp: ActiveTab, format_uptime and MemoryHistory integration.

use crate::app_tabs::ActiveTab;
use crate::modules::memory::history::MemoryHistory;
use crate::modules::memory::model::MemorySnapshot;
use crate::util::{format_uptime, sanitize_f32, sanitize_f64};

#[test]
fn test_format_uptime_table() {
    let cases = [
        (0, "0s"),
        (30, "30s"),
        (59, "59s"),
        (60, "1m 0s"),
        (90, "1m 30s"),
        (3599, "59m 59s"),
        (3600, "1h 0m 0s"),
        (7200, "2h 0m 0s"),
        (86399, "23h 59m 59s"),
        (86400, "1d 0h 0m 0s"),
        (90061, "1d 1h 1m 1s"),
        (172800, "2d 0h 0m 0s"),
        (90000, "1d 1h 0m 0s"),
    ];
    for (input, expected) in cases {
        assert_eq!(format_uptime(input), expected, "input {input}");
    }
}

#[test]
fn test_active_tab_all() {
    let tabs = ActiveTab::all();
    assert_eq!(tabs.len(), 5);
    assert_eq!(tabs[0], ActiveTab::Memory);
    assert_eq!(tabs[1], ActiveTab::Cpu);
    assert_eq!(tabs[2], ActiveTab::Storage);
    assert_eq!(tabs[3], ActiveTab::Network);
    assert_eq!(tabs[4], ActiveTab::System);
}

#[test]
fn test_active_tab_label_en() {
    assert_eq!(ActiveTab::Memory.label(), "Memory (RAM)");
    assert_eq!(ActiveTab::Cpu.label(), "Processor (CPU)");
    assert_eq!(ActiveTab::Storage.label(), "Storage");
    assert_eq!(ActiveTab::Network.label(), "Network");
    assert_eq!(ActiveTab::System.label(), "System & GPU");
}

#[test]
fn test_active_tab_short_labels_are_clean() {
    assert_eq!(ActiveTab::Processes.short_label(), "Processes");
    assert_eq!(ActiveTab::Cpu.short_label(), "Processor");
    for tab in ActiveTab::all_ordered() {
        assert!(!tab.short_label().contains('['));
        assert!(!tab.short_label().contains(']'));
    }
}

#[test]
fn test_memory_history_integration() {
    let mut history = MemoryHistory::new();
    let snap = MemorySnapshot {
        ram_total_bytes: 16_000_000_000,
        ram_used_bytes: 8_000_000_000,
        ram_available_bytes: 8_000_000_000,
        ram_free_bytes: 2_000_000_000,
        swap_total_bytes: 0,
        swap_used_bytes: 0,
        swap_free_bytes: 0,
        commit_total_bytes: 0,
        commit_limit_bytes: 0,
        kernel_paged_bytes: 0,
        kernel_nonpaged_bytes: 0,
        system_handles: 0,
        system_threads: 0,
        system_processes: 0,
        ..Default::default()
    };

    history.push(&snap);
    assert_eq!(history.len(), 1);
    assert!((history.peak_ram_percent - 50.0).abs() < f32::EPSILON);
}

#[test]
fn test_all_tabs_present_in_sidebar() {
    let tabs = ActiveTab::all();
    assert_eq!(tabs.len(), 5, "Should have 5 tabs: Memory, CPU, Storage, Network, System");
}

#[test]
fn test_sanitize_f32() {
    assert_eq!(sanitize_f32(1.5, 0.0), 1.5);
    assert_eq!(sanitize_f32(f32::NAN, 42.0), 42.0);
    assert_eq!(sanitize_f32(f32::INFINITY, 42.0), 42.0);
    assert_eq!(sanitize_f32(f32::NEG_INFINITY, -1.0), -1.0);
}

#[test]
fn test_sanitize_f64() {
    assert_eq!(sanitize_f64(2.5, 0.0), 2.5);
    assert_eq!(sanitize_f64(f64::NAN, 7.0), 7.0);
    assert_eq!(sanitize_f64(f64::INFINITY, 7.0), 7.0);
}

#[test]
fn test_should_use_fast_process_cadence() {
    use crate::app::should_use_fast_process_cadence;

    assert!(should_use_fast_process_cadence(ActiveTab::Processes));
    assert!(should_use_fast_process_cadence(ActiveTab::Cpu));
    assert!(!should_use_fast_process_cadence(ActiveTab::Memory));
    assert!(!should_use_fast_process_cadence(ActiveTab::Storage));
    assert!(!should_use_fast_process_cadence(ActiveTab::Network));
    assert!(!should_use_fast_process_cadence(ActiveTab::System));
}

#[test]
fn test_scan_mode_selection_from_ui_state() {
    use crate::app::scan_mode_for;
    use crate::core::worker_policy::ScanMode;

    assert_eq!(
        scan_mode_for(ActiveTab::Processes, true, false, false, false),
        ScanMode::Active,
        "focused master process view scans every second"
    );
    assert_eq!(
        scan_mode_for(ActiveTab::Cpu, true, false, false, false),
        ScanMode::Active,
        "focused CPU process view scans every second"
    );
    assert_eq!(
        scan_mode_for(ActiveTab::Memory, true, false, false, false),
        ScanMode::Background,
        "another visible tab scans every three seconds"
    );
    assert_eq!(
        scan_mode_for(ActiveTab::Processes, false, false, false, false),
        ScanMode::Background,
        "an unfocused process view falls back to the background cadence"
    );
    assert_eq!(
        scan_mode_for(ActiveTab::Processes, true, true, false, false),
        ScanMode::Tray,
        "minimized scans every five seconds"
    );
    assert_eq!(
        scan_mode_for(ActiveTab::Cpu, false, false, true, false),
        ScanMode::Tray,
        "tray-hidden scans every five seconds"
    );
    assert_eq!(
        scan_mode_for(ActiveTab::Processes, true, false, false, true),
        ScanMode::Paused,
        "pause wins over visibility"
    );
    assert_eq!(
        scan_mode_for(ActiveTab::Memory, false, true, true, true),
        ScanMode::Paused,
        "pause wins over minimize and tray"
    );
}

#[test]
fn test_repaint_delay_for_hidden_windows() {
    use crate::app::repaint_delay;
    use std::time::Duration;

    assert_eq!(repaint_delay(true, false), None, "tray-hidden renders on real events only");
    assert_eq!(repaint_delay(true, true), None, "tray-hidden wins over taskbar-minimized");
    assert_eq!(repaint_delay(false, true), Some(Duration::from_secs(5)));
    assert_eq!(repaint_delay(false, false), None, "visible windows repaint from input and data");
}

#[test]
fn test_failed_trim_backoff_window() {
    use crate::app_trim::{
        next_last_after_attempt, should_trigger_self_trim, SELF_TRIM_FAIL_BACKOFF_SECS,
    };
    use std::time::{Duration, Instant};

    let now = Instant::now();
    let failed = next_last_after_attempt(now, false);
    assert_eq!(now.duration_since(failed), Duration::from_secs(60 - SELF_TRIM_FAIL_BACKOFF_SECS));
    assert!(!should_trigger_self_trim(now.duration_since(failed), 0, false));
    let after_backoff = failed - Duration::from_secs(SELF_TRIM_FAIL_BACKOFF_SECS);
    assert!(should_trigger_self_trim(now.duration_since(after_backoff), 0, false));
    let ok = next_last_after_attempt(now, true);
    assert_eq!(ok, now);
}

#[test]
fn test_paused_snapshot_retention_and_resume_apply() {
    use crate::app::PulseApp;
    use crate::core::persist::PersistedState;
    use crate::core::{spawn_telemetry_worker, SystemSnapshot};
    use std::sync::{mpsc, Arc};

    let (worker, _rx) = spawn_telemetry_worker();
    let (tx, rx) = mpsc::sync_channel(8);
    let mut app = PulseApp::with_worker_and_state(worker, rx, PersistedState::default());

    let m1 = MemorySnapshot { snapshot_id: 1, ..Default::default() };
    let s1 = Arc::new(SystemSnapshot::new_with_jitter(10, 1.0, Some(m1), None, 0));
    tx.send(Arc::clone(&s1)).unwrap();
    assert!(app.poll_snapshots());
    assert_eq!(app.latest_snapshot.as_ref().unwrap().uptime_secs, 10);

    app.telemetry_paused = true;
    app.paused_pending_snapshot = None;

    for (id, up) in [(2u64, 20u64), (3, 30)] {
        let m = MemorySnapshot {
            snapshot_id: id,
            sample_elapsed_secs: up as f64,
            ..Default::default()
        };
        let s = Arc::new(SystemSnapshot::new_with_jitter(up, 1.0, Some(m), None, 0));
        tx.send(s).unwrap();
    }
    assert!(!app.poll_snapshots());
    assert_eq!(app.latest_snapshot.as_ref().unwrap().uptime_secs, 10);
    assert_eq!(app.paused_pending_snapshot.as_ref().unwrap().uptime_secs, 30);

    app.telemetry_paused = false;
    if let Some(pending) = app.paused_pending_snapshot.take() {
        let last_id =
            app.latest_snapshot.as_ref().and_then(|s| s.memory.as_ref()).map(|m| m.snapshot_id);
        let pending_id = pending.memory.as_ref().map(|m| m.snapshot_id);
        if pending_id.is_some() && pending_id != last_id {
            let _ = app.ingest_snapshot(&pending);
        }
    }
    assert_eq!(app.latest_snapshot.as_ref().unwrap().uptime_secs, 30);
    assert!(app.paused_pending_snapshot.is_none());
}

#[test]
fn test_resume_applies_pending_snapshot_without_memory() {
    use crate::app::PulseApp;
    use crate::core::persist::PersistedState;
    use crate::core::{spawn_telemetry_worker, SystemSnapshot};
    use std::sync::{mpsc, Arc};

    let (worker, _rx) = spawn_telemetry_worker();
    let (tx, rx) = mpsc::sync_channel(8);
    let mut app = PulseApp::with_worker_and_state(worker, rx, PersistedState::default());

    // Seed a current snapshot so latest_snapshot is Some.
    let s0 = Arc::new(SystemSnapshot::new(10, 1.0, None));
    tx.send(Arc::clone(&s0)).unwrap();
    assert!(app.poll_snapshots());
    assert!(app.latest_snapshot.is_some());

    // Pause and queue a pending snapshot that has no memory (memory == None).
    app.telemetry_paused = true;
    app.paused_pending_snapshot = None;
    let pending = Arc::new(SystemSnapshot::new(20, 1.0, None));
    app.paused_pending_snapshot = Some(Arc::clone(&pending));

    app.telemetry_paused = false;
    // Simulate resume path.
    if let Some(p) = app.paused_pending_snapshot.take() {
        let should_apply = app.latest_snapshot.is_none()
            || p.uptime_secs > app.latest_snapshot.as_ref().map(|s| s.uptime_secs).unwrap_or(0);
        if should_apply {
            let _ = app.ingest_snapshot(&p);
        }
    }
    assert_eq!(app.latest_snapshot.as_ref().unwrap().uptime_secs, 20);
    assert!(app.paused_pending_snapshot.is_none());
}

#[test]
fn toggle_pause_drops_stale_pending_and_applies_a_newer_one() {
    use crate::app::PulseApp;
    use crate::core::persist::PersistedState;
    use crate::core::{spawn_telemetry_worker, SystemSnapshot};
    use std::sync::{mpsc, Arc};

    let (worker, _rx) = spawn_telemetry_worker();
    let (_tx, rx) = mpsc::sync_channel(8);
    let mut app = PulseApp::with_worker_and_state(worker, rx, PersistedState::default());
    let first = MemorySnapshot { snapshot_id: 1, ..Default::default() };
    let frame = SystemSnapshot::new_with_jitter(10, 1.0, Some(first), None, 0);
    assert!(app.ingest_snapshot(&Arc::new(frame)));

    // A frame queued before the pause is stale and must be discarded.
    let stale = MemorySnapshot { snapshot_id: 2, ..Default::default() };
    app.paused_pending_snapshot =
        Some(Arc::new(SystemSnapshot::new_with_jitter(20, 1.0, Some(stale), None, 0)));
    app.toggle_pause();
    assert!(app.telemetry_paused);
    assert!(app.paused_pending_snapshot.is_none());

    // A genuinely newer frame captured during the pause is applied on resume.
    let newer = MemorySnapshot { snapshot_id: 3, sample_elapsed_secs: 30.0, ..Default::default() };
    app.paused_pending_snapshot =
        Some(Arc::new(SystemSnapshot::new_with_jitter(30, 1.0, Some(newer), None, 0)));
    app.toggle_pause();
    assert!(!app.telemetry_paused);
    assert_eq!(app.latest_snapshot.as_ref().unwrap().uptime_secs, 30);
    assert!(app.paused_pending_snapshot.is_none());
}

#[test]
fn duplicate_snapshot_does_not_reset_accepted_age() {
    use crate::app::PulseApp;
    use crate::core::persist::PersistedState;
    use crate::core::{spawn_telemetry_worker, SystemSnapshot};
    use std::sync::{mpsc, Arc};
    use std::time::{Duration, Instant};

    let (worker, _rx) = spawn_telemetry_worker();
    let (_tx, rx) = mpsc::sync_channel(8);
    let mut app = PulseApp::with_worker_and_state(worker, rx, PersistedState::default());
    assert_eq!(app.latest_snapshot_at, None, "unknown until a snapshot is accepted");

    let mem = MemorySnapshot { snapshot_id: 7, ..Default::default() };
    let snap = Arc::new(SystemSnapshot::new_with_jitter(10, 1.0, Some(mem), None, 0));
    assert!(app.ingest_snapshot(&snap));
    assert!(app.latest_snapshot_at.is_some());

    // Pretend the accepted sample is old, then try to replay it.
    let seeded = Instant::now() - Duration::from_secs(30);
    app.latest_snapshot_at = Some(seeded);
    assert!(!app.ingest_snapshot(&Arc::clone(&snap)), "same Arc is a stale retry");
    assert_eq!(app.latest_snapshot_at, Some(seeded), "same Arc must not reset the age");

    let same_id = Arc::new(SystemSnapshot::new_with_jitter(
        11,
        1.0,
        Some(MemorySnapshot { snapshot_id: 7, ..Default::default() }),
        None,
        0,
    ));
    assert!(!app.ingest_snapshot(&same_id), "same id is a duplicate copy");
    assert_eq!(app.latest_snapshot_at, Some(seeded), "duplicate copy must not reset the age");

    let newer = Arc::new(SystemSnapshot::new_with_jitter(
        20,
        1.0,
        Some(MemorySnapshot { snapshot_id: 8, ..Default::default() }),
        None,
        0,
    ));
    assert!(app.ingest_snapshot(&newer));
    assert!(app.latest_snapshot_at.is_some_and(|at| at > seeded), "a new snapshot resets the age");
}

#[test]
fn inspect_in_fleets_stores_origin_focus_and_target_tab() {
    use crate::app::PulseApp;
    use crate::app_cmd::AppCommand;
    use crate::core::persist::PersistedState;
    use crate::core::spawn_telemetry_worker;
    use crate::modules::cpu::model::ProcessId;
    use std::sync::mpsc;

    let (worker, _rx) = spawn_telemetry_worker();
    let (_tx, rx) = mpsc::sync_channel(8);
    let mut app = PulseApp::with_worker_and_state(worker, rx, PersistedState::default());
    app.active_tab = ActiveTab::Storage;
    let id = ProcessId::new(4242, 7);
    app.apply_command(AppCommand::InspectInFleets(id));
    assert_eq!(app.fleet_back_tab, Some(ActiveTab::Storage));
    assert_eq!(app.fleet_focus, Some(id));
    assert_eq!(app.active_tab, ActiveTab::Processes);
}

#[test]
fn leaving_fleets_clears_the_back_target() {
    use crate::app::clear_back_when_leaving_fleets;

    let mut back = Some(ActiveTab::Storage);
    clear_back_when_leaving_fleets(ActiveTab::Processes, &mut back);
    assert_eq!(back, Some(ActiveTab::Storage), "staying on Fleets keeps the origin");
    clear_back_when_leaving_fleets(ActiveTab::System, &mut back);
    assert_eq!(back, None);
}

#[test]
fn stale_gpu_is_separate_from_snapshot_age() {
    use crate::app::PulseApp;
    use crate::core::persist::PersistedState;
    use crate::core::{spawn_telemetry_worker, SystemSnapshot};
    use crate::platform::pdh_gpu_counters::GpuTelemetrySnapshot;
    use std::sync::{mpsc, Arc};

    let (worker, _rx) = spawn_telemetry_worker();
    let (_tx, rx) = mpsc::sync_channel(8);
    let mut app = PulseApp::with_worker_and_state(worker, rx, PersistedState::default());

    let mut frame = SystemSnapshot::new_with_jitter(
        10,
        1.0,
        Some(MemorySnapshot { snapshot_id: 4, ..Default::default() }),
        None,
        0,
    );
    frame.gpu = Some(GpuTelemetrySnapshot { epoch: 3, stale: true, ..Default::default() });
    assert!(app.ingest_snapshot(&Arc::new(frame)));

    let latest = app.latest_snapshot.as_ref().expect("accepted snapshot");
    let gpu = latest.gpu.as_ref().expect("gpu sample");
    assert!(gpu.stale, "PDH retry copy stays stale");
    assert!(app.latest_snapshot_at.is_some(), "snapshot age is its own truth");
    assert!(
        latest.gpu.as_ref().filter(|g| !g.stale).is_none(),
        "a fresh snapshot age must not make a stale GPU plottable"
    );
}
