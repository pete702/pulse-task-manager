//! Storage telemetry model: volumes, I/O spikes, and history.
//! History itself lives in `history.rs` for the 280-line guard.

use std::sync::Arc;

use crate::modules::storage::physical_disk::drive_letter;

pub const GIB: u64 = 1024 * 1024 * 1024;
/// History/rate key base for a volume that spans more than one physical disk.
pub const SPANNED_KEY_BASE: u32 = 0x4000_0000;
/// History/rate key base for a drive root that could not be mapped to a disk.
pub const UNMAPPED_KEY_BASE: u32 = 0x8000_0000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiskMediaKind {
    Ssd,
    Hdd,
    Removable,
    #[default]
    Unknown,
}

impl DiskMediaKind {
    pub fn badge(self) -> &'static str {
        match self {
            DiskMediaKind::Ssd => "SSD",
            DiskMediaKind::Hdd => "HDD",
            DiskMediaKind::Removable => "USB",
            DiskMediaKind::Unknown => "DISK",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiskVolumeInfo {
    pub mount_point: Arc<str>,
    pub name: Arc<str>,
    pub fs_type: Arc<str>,
    pub kind: DiskMediaKind,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_pct: f32,
    pub is_critical_space: bool,
    /// Physical disks backing the volume, sorted and deduped. Empty means unknown.
    pub physical_disks: Arc<[u32]>,
    pub read_mb_s: f32,
    pub write_mb_s: f32,
    /// Share of the sample window the device was busy. None means unknown.
    pub active_pct: Option<f32>,
    /// Average time per completed I/O in the window. None means unknown.
    pub latency_ms: Option<f32>,
    /// Bus label such as "NVMe" or "SATA SSD". None means unknown.
    pub bus: Option<Arc<str>>,
    /// Vendor/model string. None means unknown.
    pub model: Option<Arc<str>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhysicalDiskGroup {
    pub disk_indices: Arc<[u32]>,
    pub kind: DiskMediaKind,
    pub read_mb_s: f32,
    pub write_mb_s: f32,
    pub volumes: Vec<DiskVolumeInfo>,
}

/// Groups volumes by their exact physical-disk set. A volume with no known
/// disk stays in its own single-volume group.
pub fn group_physical_disks(volumes: &[DiskVolumeInfo]) -> Vec<PhysicalDiskGroup> {
    let mut groups: Vec<PhysicalDiskGroup> = Vec::new();
    for vol in volumes {
        let indices = Arc::clone(&vol.physical_disks);
        if !indices.is_empty() {
            if let Some(existing) = groups.iter_mut().find(|g| g.disk_indices == indices) {
                existing.volumes.push(vol.clone());
                continue;
            }
        }
        groups.push(PhysicalDiskGroup {
            disk_indices: indices,
            kind: vol.kind,
            read_mb_s: vol.read_mb_s,
            write_mb_s: vol.write_mb_s,
            volumes: vec![vol.clone()],
        });
    }
    for group in &mut groups {
        // Every volume on one physical disk carries a copy of the disk rate.
        // Summing partitions would multiply the same reading by the partition count.
        if let Some(first) = group.volumes.first() {
            group.kind = first.kind;
            group.read_mb_s = first.read_mb_s;
            group.write_mb_s = first.write_mb_s;
        }
    }
    groups
}

/// Rate/history key: one disk -> its index; spanned -> `SPANNED_KEY_BASE | drive
/// letter`; unmapped drive root -> `UNMAPPED_KEY_BASE | drive letter`.
/// Spanned or unknown folder mounts without a drive letter return `None`.
pub fn rate_key_for_volume(v: &DiskVolumeInfo) -> Option<u32> {
    if v.physical_disks.len() == 1 {
        return Some(v.physical_disks[0]);
    }
    let letter = drive_letter(v.mount_point.as_ref())? as u32;
    if v.physical_disks.is_empty() {
        Some(UNMAPPED_KEY_BASE | letter)
    } else {
        Some(SPANNED_KEY_BASE | letter)
    }
}

/// Human label for a disk set: `Disk 0`, `Disk 0+1`, or `Disk` when unknown.
pub fn span_label(indices: &[u32]) -> String {
    if indices.is_empty() {
        return "Disk".to_owned();
    }
    let body = indices.iter().map(|index| index.to_string()).collect::<Vec<_>>().join("+");
    format!("Disk {body}")
}

impl DiskVolumeInfo {
    pub fn new(
        mount_point: Arc<str>,
        name: Arc<str>,
        fs_type: Arc<str>,
        kind: DiskMediaKind,
        total_bytes: u64,
        available_bytes: u64,
    ) -> Self {
        let used_pct = used_pct_for(total_bytes, available_bytes);
        let is_critical_space = is_critical_space(used_pct, total_bytes, available_bytes);
        Self {
            mount_point,
            name,
            fs_type,
            kind,
            total_bytes,
            available_bytes,
            used_pct,
            is_critical_space,
            physical_disks: Arc::from(Vec::new()),
            read_mb_s: 0.0,
            write_mb_s: 0.0,
            active_pct: None,
            latency_ms: None,
            bus: None,
            model: None,
        }
    }
}

pub fn used_pct_for(total_bytes: u64, available_bytes: u64) -> f32 {
    if total_bytes == 0 {
        return 0.0;
    }
    let used = total_bytes.saturating_sub(available_bytes) as f64 / total_bytes as f64 * 100.0;
    used.clamp(0.0, 100.0) as f32
}

pub fn is_critical_space(used_pct: f32, total_bytes: u64, available_bytes: u64) -> bool {
    used_pct >= 90.0 || (total_bytes >= 64 * GIB && available_bytes < 10 * GIB)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct IoSpikeEvent {
    pub pid: u32,
    pub process_name: Arc<str>,
    pub peak_mb_s: f32,
    pub read_mb_s: f32,
    pub write_mb_s: f32,
    pub timestamp_hms: Arc<str>,
    pub ticks_ago: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StorageSnapshot {
    pub volumes: Arc<[DiskVolumeInfo]>,
    pub read_mb_s: f32,
    pub write_mb_s: f32,
    /// Process I/O with no real per-disk counter behind it. It is included in
    /// the total but never guessed onto a volume by executable drive letter.
    pub unattributed_read_mb_s: f32,
    pub unattributed_write_mb_s: f32,
    pub top_io_process: Option<(u32, Arc<str>, f32)>,
    pub last_io_spike: Option<IoSpikeEvent>,
}

pub fn low_space_alert(volumes: &[DiskVolumeInfo]) -> (bool, String) {
    let mut low: Vec<String> = Vec::new();
    let mut critical = false;
    for v in volumes {
        // An unknown total (0 bytes) must never raise an alarm.
        if v.total_bytes == 0 {
            continue;
        }
        let free_pct = (100.0 - v.used_pct).max(0.0);
        let free_gb = v.available_bytes as f64 / 1_073_741_824.0;
        // Absolute thresholds only apply to volumes large enough to match is_critical_space().
        let large = v.total_bytes >= 64 * GIB;
        let abs_low = large && v.available_bytes < 10 * GIB;
        let is_low = free_pct < 10.0 || abs_low;
        if is_low {
            let letter = v.mount_point.chars().next().unwrap_or('?');
            low.push(format!("{}: ({:.1} GB)", letter, free_gb));
        }
        let abs_critical = large && v.available_bytes < 2 * GIB;
        if free_pct < 2.0 || abs_critical {
            critical = true;
        }
        let is_system = v.mount_point.to_ascii_uppercase().starts_with("C:");
        if is_system && is_low {
            critical = true;
        }
    }
    let summary =
        if low.is_empty() { String::new() } else { format!("Low free space: {}", low.join(", ")) };
    (critical, summary)
}

pub use crate::modules::storage::history::StorageHistory;
#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
