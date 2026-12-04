//! Snapshot ingestion helpers for PulseApp, split from app.rs for the 280-line guard.
use std::sync::Arc;

use crate::app::PulseApp;
use crate::core::SystemSnapshot;
use crate::ui::system_gpu_tab::system_gpu_chart as gpu_chart;

impl PulseApp {
    pub(crate) fn ingest_snapshot(&mut self, snap: &Arc<SystemSnapshot>) -> bool {
        let is_new = self.latest_snapshot.as_ref().is_none_or(|prev| {
            !Arc::ptr_eq(prev, snap)
                && !prev
                    .memory
                    .as_ref()
                    .zip(snap.memory.as_ref())
                    .is_some_and(|(a, b)| a.snapshot_id == b.snapshot_id)
        });
        if !is_new {
            return false;
        }
        if let Some(ref mem) = snap.memory {
            self.memory_history.push(mem);
            if let Some(ref cpu) = snap.cpu {
                self.cpu_history.push(cpu.total_pct, cpu.hottest_core_pct, mem.sample_elapsed_secs);
            }
        }
        crate::modules::storage::view::ingest_storage_snapshot(&mut self.storage_view_state, snap);
        crate::modules::network::view::ingest_network_snapshot(&mut self.network_view_state, snap);
        let adapters = crate::ui::system_gpu_tab::background_adapters();
        // A stale PDH snapshot is a retry copy of an old sample: never plot it as fresh.
        let gpu = snap.gpu.as_ref().filter(|g| !g.stale);
        let vram_pct = gpu.and_then(|g| gpu_chart::vram_usage_percent(g, &adapters));
        let gpu_pct = gpu.and_then(|g| gpu_chart::total_gpu_pct(g, &adapters));
        let snapshot_id = snap.memory.as_ref().map_or(0, |m| m.snapshot_id);
        let chart_now =
            snap.memory.as_ref().map_or(snap.uptime_secs as f64, |m| m.sample_elapsed_secs);
        let scope = gpu_chart::active_luid(&adapters);
        gpu_chart::push_sample(chart_now, snapshot_id, scope, gpu_pct, vram_pct);
        // Only an accepted new latest snapshot resets this; stale retries and
        // duplicate copies return above before reaching it.
        self.latest_snapshot_at = Some(std::time::Instant::now());
        self.latest_snapshot = Some(Arc::clone(snap));
        true
    }

    pub(crate) fn poll_snapshots(&mut self) -> bool {
        if self.telemetry_paused {
            let mut batch: Vec<Arc<SystemSnapshot>> = Vec::new();
            while let Ok(snap) = self.snapshot_rx.try_recv() {
                batch.push(snap);
            }
            batch.extend(self.worker.drain_overflow_snapshots());
            if !batch.is_empty() {
                if batch.len() > 1 {
                    batch.sort_by(|a, b| {
                        let ka = a.memory.as_ref().map(|m| m.sample_elapsed_secs).unwrap_or(0.0);
                        let kb = b.memory.as_ref().map(|m| m.sample_elapsed_secs).unwrap_or(0.0);
                        ka.total_cmp(&kb)
                    });
                }
                if let Some(newest) = batch.into_iter().last() {
                    self.paused_pending_snapshot = Some(newest);
                }
            }
            return false;
        }
        let mut batch: Vec<Arc<SystemSnapshot>> = Vec::new();
        while let Ok(snap) = self.snapshot_rx.try_recv() {
            batch.push(snap);
        }
        batch.extend(self.worker.drain_overflow_snapshots());
        if batch.is_empty() {
            return false;
        }
        if batch.len() > 1 {
            batch.sort_by(|a, b| {
                let ka = a.memory.as_ref().map(|m| m.sample_elapsed_secs).unwrap_or(0.0);
                let kb = b.memory.as_ref().map(|m| m.sample_elapsed_secs).unwrap_or(0.0);
                ka.total_cmp(&kb)
            });
        }
        let mut ingested = false;
        for snap in batch {
            if self.ingest_snapshot(&snap) {
                ingested = true;
            }
        }
        ingested
    }

    /// Single pause transition shared by the F10 hotkey, the tray menu and the
    /// top-bar button. Keeping the side effects here means every entry point
    /// behaves the same, including while the window is minimized to the tray.
    pub(crate) fn toggle_pause(&mut self) {
        self.telemetry_paused = !self.telemetry_paused;
        self.worker.set_paused(self.telemetry_paused);
        if self.telemetry_paused {
            // A frame captured before the pause must not resurface as "fresh".
            self.paused_pending_snapshot = None;
            return;
        }
        self.apply_pending_after_resume();
        self.worker.request_process_scan();
    }

    /// Applies the newest paused snapshot only when it is genuinely newer than
    /// the one already on screen; a stale or id-less frame is dropped.
    fn apply_pending_after_resume(&mut self) {
        let Some(pending) = self.paused_pending_snapshot.take() else { return };
        let latest = self.latest_snapshot.as_ref();
        let should_apply = crate::app_persist::should_apply_pending(
            pending.uptime_secs,
            pending.memory.as_ref().map(|m| m.snapshot_id),
            latest.map(|s| s.uptime_secs),
            latest.and_then(|s| s.memory.as_ref()).map(|m| m.snapshot_id),
        );
        if should_apply {
            let _ = self.ingest_snapshot(&pending);
        }
    }
}
