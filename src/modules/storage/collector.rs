//! Storage collector: volume metadata plus aggregated process I/O.
use crate::modules::cpu::model::RawProcessCpuRow;
use crate::modules::storage::disk_props::{self, DiskProps};
use crate::modules::storage::io_agg::{aggregate_io, volumes_from_disks};
use crate::modules::storage::model::{
    rate_key_for_volume, DiskVolumeInfo, IoSpikeEvent, StorageSnapshot,
};
use crate::modules::storage::physical_disk;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use sysinfo::Disks;
pub const IO_SPIKE_THRESHOLD_MB_S: f64 = 350.0;
pub const DISK_LIST_REFRESH_TICKS: u64 = 5;
static FORCE_STORAGE_REFRESH: AtomicBool = AtomicBool::new(false);
pub fn request_storage_refresh() {
    FORCE_STORAGE_REFRESH.store(true, Ordering::Release);
}
pub fn should_refresh_disk_list(tick_count: u64, is_empty: bool, force: bool) -> bool {
    force || is_empty || tick_count.is_multiple_of(DISK_LIST_REFRESH_TICKS)
}
pub struct StorageCollector {
    disks: Disks,
    tick_counter: u32,
    cached_volumes: Arc<[DiskVolumeInfo]>,
    last_io_spike: Option<IoSpikeEvent>,
    last_scan_id: u64,
    prev_per_disk: HashMap<u32, (i64, i64, Instant)>,
    last_per_disk_rates: HashMap<u32, (f32, f32)>,
}
impl StorageCollector {
    pub fn new() -> Self {
        Self {
            disks: Disks::new(),
            tick_counter: 0,
            cached_volumes: Arc::from(Vec::new()),
            last_io_spike: None,
            last_scan_id: 0,
            prev_per_disk: HashMap::new(),
            last_per_disk_rates: HashMap::new(),
        }
    }
    pub fn collect(&mut self, raw_processes: &[RawProcessCpuRow], scan_id: u64) -> StorageSnapshot {
        prune_per_disk_maps(&mut self.prev_per_disk, &mut self.last_per_disk_rates);
        let force = FORCE_STORAGE_REFRESH.swap(false, Ordering::AcqRel);
        if should_refresh_disk_list(self.tick_counter as u64, self.cached_volumes.is_empty(), force)
        {
            self.disks.refresh_list();
            self.cached_volumes = Arc::from(volumes_from_disks(&self.disks));
        }
        let (agg_read, agg_write, top) = aggregate_io(raw_processes);
        let all: Vec<(String, Option<u32>)> = self
            .cached_volumes
            .iter()
            .map(|v| (v.mount_point.to_string(), rate_key_for_volume(v)))
            .collect();
        let rates = crate::modules::storage::collector_io::per_disk_rates(
            &all,
            agg_read,
            agg_write,
            &mut self.prev_per_disk,
            &mut self.last_per_disk_rates,
        );
        let read_total = rates.read_mb_s;
        let write_total = rates.write_mb_s;
        let volumes: Arc<[DiskVolumeInfo]> = Arc::from(
            self.cached_volumes
                .iter()
                .map(|v| {
                    let mut info = v.clone();
                    if let Some(key) = rate_key_for_volume(v) {
                        if let Some((r, w)) = rates.per_disk.get(&key) {
                            info.read_mb_s = *r;
                            info.write_mb_s = *w;
                        }
                    }
                    if let Some(activity) =
                        physical_disk::activity_for_mount(v.mount_point.as_ref())
                    {
                        info.active_pct = activity.active_pct;
                        info.latency_ms = activity.latency_ms;
                    }
                    apply_props(&mut info, v);
                    info
                })
                .collect::<Vec<_>>(),
        );
        let is_fresh_scan = !raw_processes.is_empty() && scan_id != self.last_scan_id;
        self.last_scan_id = scan_id;
        let total = read_total + write_total;
        let top_sum = top.as_ref().map(|t| t.2).unwrap_or(0.0);
        let spike_now = (total as f64) >= IO_SPIKE_THRESHOLD_MB_S
            || (top_sum as f64) >= IO_SPIKE_THRESHOLD_MB_S;
        let mut recorded = false;
        if is_fresh_scan && spike_now {
            if let Some((pid, name, peak)) = top.clone() {
                let (r, w) = top_rw(raw_processes, pid);
                self.last_io_spike = Some(IoSpikeEvent {
                    pid,
                    process_name: name,
                    peak_mb_s: peak,
                    read_mb_s: r,
                    write_mb_s: w,
                    timestamp_hms: Arc::from(crate::util::format_timestamp_now()),
                    ticks_ago: 0,
                });
                recorded = true;
            }
        }
        // An aggregate spike without a single top process still ages the stored event,
        // so `ticks_ago` never freezes on a scan that had no per-process row.
        if !recorded {
            age_last_spike(&mut self.last_io_spike);
        }
        let snapshot = StorageSnapshot {
            volumes: Arc::clone(&volumes),
            read_mb_s: read_total,
            write_mb_s: write_total,
            unattributed_read_mb_s: rates.unattributed_read_mb_s,
            unattributed_write_mb_s: rates.unattributed_write_mb_s,
            top_io_process: top,
            last_io_spike: self.last_io_spike.clone(),
        };
        self.tick_counter = self.tick_counter.wrapping_add(1);
        snapshot
    }
}

/// Bus/model for one volume. A spanned volume merges per-disk props; any
/// unknown member keeps the merged field unknown instead of guessing.
fn apply_props(info: &mut DiskVolumeInfo, v: &DiskVolumeInfo) {
    if v.physical_disks.len() > 1 {
        let items: Vec<Option<DiskProps>> = v
            .physical_disks
            .iter()
            .map(|&index| disk_props::props_for_physical_disk(index))
            .collect();
        if let Some(props) = disk_props::merge_span_props(&items) {
            info.bus = props.bus;
            info.model = props.model;
        }
    } else if let Some(props) = physical_disk::props_for_mount(v.mount_point.as_ref()) {
        info.bus = props.bus;
        info.model = props.model;
    }
}

fn prune_per_disk_maps(
    prev: &mut HashMap<u32, (i64, i64, Instant)>,
    rates: &mut HashMap<u32, (f32, f32)>,
) {
    if prev.len() > 32 {
        prev.clear();
        rates.clear();
    }
}
/// Ages a stored spike by one tick; drops it after ~2 minutes (120 ticks at 1 Hz).
fn age_last_spike(slot: &mut Option<IoSpikeEvent>) {
    let expired = match slot.as_mut() {
        Some(spike) => {
            spike.ticks_ago = spike.ticks_ago.saturating_add(1);
            spike.ticks_ago > 120
        }
        None => false,
    };
    if expired {
        *slot = None;
    }
}

fn top_rw(raw: &[RawProcessCpuRow], pid: u32) -> (f32, f32) {
    raw.iter()
        .find(|r| r.pid == pid)
        .map(|r| (r.disk_read_mb_s, r.disk_write_mb_s))
        .unwrap_or((0.0, 0.0))
}

impl Drop for StorageCollector {
    fn drop(&mut self) {
        crate::modules::storage::physical_disk::clear_handle_cache();
    }
}

impl Default for StorageCollector {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
mod refresh_tests {
    use super::*;
    #[test]
    fn refresh_at_five_ticks_and_empty() {
        assert!(should_refresh_disk_list(0, true, false));
        assert!(should_refresh_disk_list(5, false, false));
        assert!(should_refresh_disk_list(10, false, false));
        assert!(!should_refresh_disk_list(1, false, false));
        assert!(!should_refresh_disk_list(2, false, false));
        assert!(should_refresh_disk_list(3, false, true));
    }

    #[test]
    fn spike_ages_out_and_never_freezes() {
        let mut slot = Some(IoSpikeEvent { ticks_ago: 119, ..IoSpikeEvent::default() });
        age_last_spike(&mut slot);
        assert_eq!(slot.as_ref().map(|s| s.ticks_ago), Some(120), "still within the window");
        age_last_spike(&mut slot);
        assert!(slot.is_none(), "expired after 120 ticks");
        let mut empty: Option<IoSpikeEvent> = None;
        age_last_spike(&mut empty);
        assert!(empty.is_none());
    }

    #[test]
    fn prune_rates_with_prev() {
        let mut prev = HashMap::new();
        let mut rates = HashMap::new();
        for i in 0..33 {
            prev.insert(i, (0, 0, Instant::now()));
            rates.insert(i, (1.0, 2.0));
        }
        prune_per_disk_maps(&mut prev, &mut rates);
        assert!(prev.is_empty());
        assert!(rates.is_empty());
    }
}

#[cfg(test)]
#[path = "collector_tests.rs"]
mod tests;
