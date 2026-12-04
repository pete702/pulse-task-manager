//! Storage I/O helpers split from collector for the 280-line guard.

use std::cmp::Ordering;
use std::sync::Arc;

use sysinfo::{DiskKind, Disks};

use crate::modules::cpu::model::RawProcessCpuRow;
use crate::modules::storage::model::{DiskMediaKind, DiskVolumeInfo};

pub const TOP_IO_MIN_MB_S: f32 = 0.05;

pub fn media_kind(disk: &sysinfo::Disk) -> DiskMediaKind {
    if disk.is_removable() {
        DiskMediaKind::Removable
    } else {
        match disk.kind() {
            DiskKind::SSD => DiskMediaKind::Ssd,
            DiskKind::HDD => DiskMediaKind::Hdd,
            DiskKind::Unknown(_) => DiskMediaKind::Unknown,
        }
    }
}

pub fn volumes_from_disks(disks: &Disks) -> Vec<DiskVolumeInfo> {
    let mut volumes: Vec<DiskVolumeInfo> = disks
        .list()
        .iter()
        .map(|d| {
            let mount = d.mount_point().to_string_lossy().into_owned();
            let mut info = DiskVolumeInfo::new(
                Arc::from(mount.clone()),
                Arc::from(d.name().to_string_lossy().into_owned()),
                Arc::from(d.file_system().to_string_lossy().into_owned()),
                media_kind(d),
                d.total_space(),
                d.available_space(),
            );
            if let Some(disks) =
                crate::modules::storage::disk_extents::physical_disks_for_mount(&mount)
            {
                info.physical_disks = Arc::from(disks);
            }
            info
        })
        .collect();
    volumes.sort_by(|a, b| {
        a.physical_disks
            .first()
            .copied()
            .unwrap_or(99)
            .cmp(&b.physical_disks.first().copied().unwrap_or(99))
            .then_with(|| a.mount_point.as_ref().cmp(b.mount_point.as_ref()))
    });
    volumes
}

pub fn clamp_rate(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 100_000.0)
    } else {
        0.0
    }
}

/// Aggregates per-process disk I/O. Top process tie-break: higher total wins;
/// on a tie, the lexicographically smaller (case-insensitive) name wins, then
/// the smaller PID. Returns `None` top when all processes are idle (neutral).
#[allow(clippy::type_complexity)]
pub fn aggregate_io(raw: &[RawProcessCpuRow]) -> (f32, f32, Option<(u32, Arc<str>, f32)>) {
    let mut read_total = 0.0f32;
    let mut write_total = 0.0f32;
    let mut top: Option<(u32, Arc<str>, f32)> = None;
    for row in raw {
        let rr = clamp_rate(row.disk_read_mb_s);
        let ww = clamp_rate(row.disk_write_mb_s);
        read_total += rr;
        write_total += ww;
        let sum = rr + ww;
        if sum > TOP_IO_MIN_MB_S {
            let is_better = top.as_ref().is_some_and(|(best_pid, best_name, best)| {
                if sum != *best {
                    sum > *best
                } else {
                    row.name
                        .to_ascii_lowercase()
                        .cmp(&best_name.to_ascii_lowercase())
                        .then_with(|| row.pid.cmp(best_pid))
                        == Ordering::Less
                }
            });
            if top.is_none() || is_better {
                top = Some((row.pid, Arc::clone(&row.name), sum));
            }
        }
    }
    (read_total, write_total, top)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_rate_rejects_non_finite_and_negative() {
        assert_eq!(clamp_rate(f32::NAN), 0.0);
        assert_eq!(clamp_rate(-5.0), 0.0);
        assert_eq!(clamp_rate(12.5), 12.5);
        assert_eq!(clamp_rate(200_000.0), 100_000.0);
    }
}
