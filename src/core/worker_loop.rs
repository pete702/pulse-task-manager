use crate::core::worker::WorkerControl;
use crate::core::{
    worker_io::{compute_scheduler_overshoot_ms, publish, PublishResult, Wakeup},
    worker_policy::*,
    LatestSlot, SnapshotTx, SystemSnapshot,
};
use crate::modules::cpu::collector::{collect_cpu, warmup_cpu, CpuCollector};
use crate::modules::cpu::model::{CpuSnapshot, RawProcessCpuRow};
use crate::modules::memory::collector::{collect_memory, collect_process_memory};
use crate::modules::memory::delta_tracker::ProcessDeltaTracker;
use crate::modules::memory::model::RawProcessRow;
use crate::modules::network::collector::NetworkCollector;
use crate::modules::storage::collector::StorageCollector;
use crate::platform::pdh_gpu::GpuTelemetrySnapshot;
use crate::platform::win32_api::own_working_set_mb;
use crate::platform::win32_cpu::init_cpu_brand_and_base_mhz;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use sysinfo::System;

pub(crate) struct SpawnedWorker {
    pub rx: mpsc::Receiver<Arc<SystemSnapshot>>,
    pub latest: LatestSlot,
    pub is_minimized: Arc<AtomicBool>,
    pub shutdown: Arc<AtomicBool>,
    pub handle: Option<thread::JoinHandle<()>>,
    pub control: Arc<WorkerControl>,
}

static PRIMARY_CONTROL: OnceLock<Arc<WorkerControl>> = OnceLock::new();
fn primary_control() -> &'static Arc<WorkerControl> {
    PRIMARY_CONTROL.get_or_init(|| Arc::new(WorkerControl::default()))
}

/// Counts recovered collector panics (global).
#[cfg(test)]
pub fn panic_recoveries() -> u32 {
    crate::core::worker_io::panic_recoveries()
}

pub fn spawn_worker(wakeup: Option<Wakeup>, scan_mode: Arc<AtomicU8>) -> SpawnedWorker {
    let (tx, rx): (SnapshotTx, mpsc::Receiver<Arc<SystemSnapshot>>) = mpsc::sync_channel(2);
    let latest = LatestSlot::new();
    let is_minimized = Arc::new(AtomicBool::new(false));
    let shutdown = Arc::new(AtomicBool::new(false));
    let wakeup = wakeup.unwrap_or_else(|| Arc::new(|| {}));
    let latest_worker = latest.clone();
    let minimized_worker = is_minimized.clone();
    let shutdown_worker = shutdown.clone();
    let wakeup_worker = wakeup.clone();
    let scan_mode_worker = scan_mode;
    let control = Arc::new(WorkerControl::default());
    let _ = PRIMARY_CONTROL.set(Arc::clone(&control));
    control.alive.store(true, Ordering::SeqCst);
    let control_worker = Arc::clone(&control);
    let handle =
        match thread::Builder::new().name("pulse-telemetry-worker".into()).spawn(move || {
            let _exit_guard = ControlExitGuard(Arc::clone(&control_worker));
            control_worker.set_thread(thread::current());
            let start_time = Instant::now();
            let mut sys = System::new();
            warmup_cpu(&mut sys);
            thread::sleep(Duration::from_millis(120));
            init_cpu_brand_and_base_mhz(&mut sys);
            let mut last_spike = None;
            let mut delta_tracker = ProcessDeltaTracker::new();
            let mut cpu_collector = CpuCollector::new();
            let mut storage_collector = StorageCollector::new();
            let mut network_collector = NetworkCollector::new();
            let mut last_gpu: Option<GpuTelemetrySnapshot> = None;
            let mut last_processes: Arc<Vec<RawProcessRow>> = Arc::new(Vec::new());
            let mut last_cpu_raw_rows: Arc<[RawProcessCpuRow]> = Arc::from(Vec::new());
            let mut last_heavy = false;
            let mut was_minimized = false;
            let mut tick: u64 = 0;
            let mut panic_recoveries: u32 = 0;
            let mut process_scan_id: u64 = 0;
            let mut paused_accum = Duration::ZERO;
            let mut last_cpu_tick =
                Instant::now().checked_sub(Duration::from_secs(2)).unwrap_or_else(Instant::now);
            let mut last_cpu: Option<CpuSnapshot> = None;
            let mut last_timestamp_s = 0.0;
            let mut collector_primed = false;
            let mut last_scan_tick: u64 = 0;
            let mut scan_guard = ScanGuard::default();
            loop {
                if shutdown_worker.load(Ordering::Acquire) {
                    break;
                }
                if control_worker.paused.load(Ordering::SeqCst)
                    && !control_worker.scan_requested.load(Ordering::SeqCst)
                {
                    let pause_start = Instant::now();
                    thread::park_timeout(Duration::from_millis(250));
                    paused_accum = paused_accum.saturating_add(pause_start.elapsed());
                    continue;
                }
                let tick_start = Instant::now();
                let is_min = minimized_worker.load(Ordering::Relaxed);
                let wake = was_minimized && !is_min;
                let force_request = control_worker.take_scan_request();
                was_minimized = is_min;
                let due = last_cpu_tick.elapsed() >= Duration::from_millis(450);
                if !due && !force_request && last_cpu.is_some() {
                    thread::park_timeout(Duration::from_millis(50));
                    continue;
                }
                let tick_work = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let now_ticks = start_time.elapsed().saturating_sub(paused_accum).as_secs();
                    let ticks_since_scan = now_ticks.saturating_sub(last_scan_tick);
                    let mode = ScanMode::from_u8(scan_mode_worker.load(Ordering::Relaxed));
                    let do_scan = scan_guard.should_scan(
                        mode,
                        ticks_since_scan,
                        wake || force_request,
                        tick == 0,
                        now_ticks,
                    );
                    let candidate_s =
                        start_time.elapsed().saturating_sub(paused_accum).as_secs_f64();
                    let mut cpu = if should_collect_cpu(due, force_request, last_cpu.is_some()) {
                        last_cpu_tick = Instant::now();
                        last_timestamp_s = candidate_s.max(last_timestamp_s + 1e-3);
                        collect_cpu(&mut sys)
                    } else {
                        last_cpu.clone().unwrap_or_default()
                    };
                    let logical_cores = cpu.logical_cores;
                    let mut memory = collect_memory(&mut sys);
                    let scan_start = Instant::now();
                    let mut scanned = false;
                    if do_scan {
                        let rows = cpu_collector.collect_process_cpu(&mut sys, logical_cores);
                        if !rows.is_empty() || !collector_primed {
                            collector_primed = true;
                            scanned = true;
                            last_scan_tick = now_ticks;
                            process_scan_id = process_scan_id.wrapping_add(1);
                            last_cpu_raw_rows = Arc::from(rows);
                            cpu.raw_processes = Arc::clone(&last_cpu_raw_rows);
                            cpu.process_count = last_cpu_raw_rows.len();
                            cpu.process_scan_id = process_scan_id;
                            last_cpu = Some(cpu.clone());
                            let result = collect_process_memory(
                                &mut sys,
                                memory.ram_total_bytes,
                                memory.ram_usage_percent(),
                                &mut delta_tracker,
                                true,
                                true,
                            );
                            let shared = Arc::new(result.processes);
                            last_processes = Arc::clone(&shared);
                            memory.processes = shared;
                            memory.has_heavy_process = result.has_heavy_process;
                            last_heavy = result.has_heavy_process;
                            last_spike = result.spike;
                        }
                    }
                    let scan_duration_ms = scan_start.elapsed().as_secs_f32() * 1000.0;
                    if scanned {
                        scan_guard.observe(now_ticks, scan_duration_ms);
                    }
                    if !scanned {
                        cpu.raw_processes = Arc::clone(&last_cpu_raw_rows);
                        cpu.process_count = last_cpu_raw_rows.len();
                        memory.processes = Arc::clone(&last_processes);
                        memory.has_heavy_process = last_heavy;
                        if memory.ram_usage_percent() < HIGH_RAM_PRESSURE_PCT {
                            last_spike = None;
                        }
                    }
                    cpu.process_scan_id = process_scan_id;
                    cpu.total_pct = cpu.total_pct.max(0.0);
                    cpu.hottest_core_pct = cpu.hottest_core_pct.max(0.0);
                    memory.latest_spike.clone_from(&last_spike);
                    memory.scan_duration_ms = scan_duration_ms;
                    memory.snapshot_id = tick + 1;
                    memory.process_scan_id = process_scan_id;
                    memory.sample_elapsed_secs = last_timestamp_s;
                    memory.channel_overflows = latest_worker.overflow_count();
                    let storage = storage_collector.collect(&cpu.raw_processes, process_scan_id);
                    let network = network_collector.collect();
                    // GPU is sampled every foreground 1 Hz tick. Repeated PDH epochs are
                    // harmless: ingestion dedups by (uptime, snapshot_id), not by PDH epoch.
                    if !is_min && !is_tray_hidden() {
                        last_gpu = Some(crate::platform::pdh_gpu::sample_gpu_telemetry());
                    } else {
                        last_gpu = None;
                    }
                    let elapsed = tick_start.elapsed();
                    let base_sleep = worker_tick_interval(
                        crate::core::worker_policy::telemetry_slowdown(is_min, is_tray_hidden()),
                    );
                    let since_scan = now_ticks.saturating_sub(last_scan_tick);
                    let until_scan = scan_guard
                        .interval_ticks(mode, now_ticks)
                        .map(|interval| interval.saturating_sub(since_scan))
                        .filter(|&secs| secs > 0)
                        .map(Duration::from_secs);
                    let cadence_sleep = until_scan.map_or(base_sleep, |d| d.min(base_sleep));
                    let sleep_dur =
                        cadence_sleep.saturating_sub(elapsed).max(Duration::from_millis(50));
                    let before_sleep = Instant::now();
                    thread::park_timeout(sleep_dur);
                    let was_forced_unpark = control_worker.take_forced_unpark();
                    let elapsed_ms = before_sleep.elapsed().as_millis() as u32;
                    let target_ms = sleep_dur.as_millis() as u32;
                    let os_scheduler_jitter_ms =
                        compute_scheduler_overshoot_ms(elapsed_ms, target_ms, was_forced_unpark);
                    let mut snapshot_obj = SystemSnapshot::new_with_jitter(
                        System::uptime(),
                        own_working_set_mb(),
                        Some(memory),
                        Some(cpu),
                        os_scheduler_jitter_ms,
                    );
                    snapshot_obj.storage = storage;
                    snapshot_obj.network = network;
                    snapshot_obj.gpu = last_gpu.clone();
                    let snapshot = Arc::new(snapshot_obj);
                    match publish(&tx, &latest_worker, snapshot, &wakeup_worker, is_min) {
                        PublishResult::Disconnected => {
                            shutdown_worker.store(true, Ordering::SeqCst);
                        }
                        PublishResult::Sent | PublishResult::Full => {}
                    }
                    tick = tick.wrapping_add(1);
                }));
                if tick_work.is_err() {
                    panic_recoveries = panic_recoveries.saturating_add(1);
                    crate::core::worker_io::record_panic_recovery();
                    eprintln!(
                        "pulse worker: collector tick panicked; recovered (count={})",
                        panic_recoveries
                    );
                    thread::park_timeout(Duration::from_millis(50));
                }
            }
        }) {
            Ok(h) => Some(h),
            Err(_) => {
                control.alive.store(false, Ordering::SeqCst);
                None
            }
        };
    SpawnedWorker { rx, latest, is_minimized, shutdown, handle, control }
}

pub fn request_process_scan() -> bool {
    primary_control().request_scan()
}

struct ControlExitGuard(Arc<WorkerControl>);
impl Drop for ControlExitGuard {
    fn drop(&mut self) {
        self.0.exit_cleanup();
    }
}
