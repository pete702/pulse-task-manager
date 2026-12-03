//! Pure per-disk I/O rate computation extracted from the storage collector.
use crate::modules::cpu::model::RawProcessCpuRow;
use crate::modules::storage::io_agg::{aggregate_io_by_disk, aggregate_io_by_letter, clamp_rate};
use crate::modules::storage::model::DiskVolumeInfo;
use crate::modules::storage::physical_disk;
use std::collections::HashMap;
use std::time::Instant;

/// Computes clamped per-disk rates plus fallback totals from process I/O.
pub(crate) fn per_disk_rates(
    all: &[(String, Option<u32>)],
    raw_processes: &[RawProcessCpuRow],
    volumes: &[DiskVolumeInfo],
    agg_read: f32,
    agg_write: f32,
    prev_per_disk: &mut HashMap<u32, (i64, i64, Instant)>,
    last_per_disk_rates: &mut HashMap<u32, (f32, f32)>,
) -> (f32, f32, HashMap<u32, (f32, f32)>) {
    per_disk_rates_with(
        all,
        raw_processes,
        volumes,
        agg_read,
        agg_write,
        prev_per_disk,
        last_per_disk_rates,
        physical_disk::perf_counters_for_mount,
        Instant::now(),
    )
}

/// Testable core with an injectable counter source and clock.
#[allow(clippy::too_many_arguments)]
fn per_disk_rates_with<F>(
    all: &[(String, Option<u32>)],
    raw_processes: &[RawProcessCpuRow],
    volumes: &[DiskVolumeInfo],
    agg_read: f32,
    agg_write: f32,
    prev_per_disk: &mut HashMap<u32, (i64, i64, Instant)>,
    last_per_disk_rates: &mut HashMap<u32, (f32, f32)>,
    counter_for: F,
    now: Instant,
) -> (f32, f32, HashMap<u32, (f32, f32)>)
where
    F: Fn(&str) -> Option<(i64, i64)>,
{
    let mut per_disk: HashMap<u32, (f32, f32)> = HashMap::new();
    let mut sums: HashMap<u32, (i64, i64)> = HashMap::new();
    let mut visited: Vec<u32> = Vec::new();
    for (mount, disk) in all {
        let key = match disk {
            Some(d) => Some(*d),
            None => physical_disk::drive_letter(mount).map(|ch| 0x8000_0000 | (ch as u32)),
        };
        let Some(disk) = key else { continue };
        if visited.contains(&disk) {
            continue;
        }
        // A failed mount must not block a sibling volume on the same disk.
        let Some((r, w)) = counter_for(mount) else { continue };
        visited.push(disk);
        let e = sums.entry(disk).or_insert((0, 0));
        e.0 += r;
        e.1 += w;
    }
    let mut any_rate = false;
    for (disk, (new_r, new_w)) in sums {
        match prev_per_disk.get(&disk).copied() {
            Some((old_r, old_w, at)) => {
                let dt = now.duration_since(at).as_secs_f64();
                if dt > 0.0 {
                    // Rollback guard: counter reset -> emit zero and re-seed baseline.
                    if new_r < old_r || new_w < old_w {
                        per_disk.insert(disk, (0.0, 0.0));
                        last_per_disk_rates.insert(disk, (0.0, 0.0));
                        prev_per_disk.insert(disk, (new_r, new_w, now));
                        any_rate = true;
                        continue;
                    }
                    if dt < 0.35 {
                        if let Some(prev) = last_per_disk_rates.get(&disk).copied() {
                            per_disk.insert(disk, prev);
                            any_rate = true;
                        }
                        continue;
                    }
                    if new_r >= old_r && new_w >= old_w {
                        let r = ((new_r - old_r) as f64 / dt / 1_048_576.0) as f32;
                        let w = ((new_w - old_w) as f64 / dt / 1_048_576.0) as f32;
                        per_disk.insert(disk, (r, w));
                        last_per_disk_rates.insert(disk, (r, w));
                        any_rate = true;
                    }
                    prev_per_disk.insert(disk, (new_r, new_w, now));
                }
            }
            None => {
                prev_per_disk.insert(disk, (new_r, new_w, now));
            }
        }
    }
    // Real per-disk counters are authoritative, even when they read zero. Process
    // I/O is attributed by the executable's drive, so mixing it with counters
    // counts the same bytes twice; only fall back when no disk exposed a counter.
    if visited.is_empty() {
        for (disk, fr_fw) in aggregate_io_by_disk(raw_processes, volumes) {
            let r = clamp_rate(fr_fw.0 as f32);
            let w = clamp_rate(fr_fw.1 as f32);
            if r + w > 0.0 {
                per_disk.insert(disk, (r, w));
            }
        }
    }
    let by_letter = aggregate_io_by_letter(raw_processes);
    for vol in volumes {
        if vol.physical_disk.is_some() {
            continue;
        }
        if let Some(l) = physical_disk::drive_letter(vol.mount_point.as_ref()) {
            let key = 0x8000_0000 | (l as u32);
            let need = match per_disk.get(&key) {
                None => true,
                Some((hr, hw)) => *hr == 0.0 && *hw == 0.0,
            };
            if need {
                if let Some((r, w)) = by_letter.get(&l) {
                    per_disk.insert(key, (clamp_rate(*r as f32), clamp_rate(*w as f32)));
                }
            }
        }
    }
    if any_rate {
        let (mut sr, mut sw) = (0.0f32, 0.0f32);
        for (r, w) in per_disk.values() {
            sr += r;
            sw += w;
        }
        (clamp_rate(sr), clamp_rate(sw), per_disk)
    } else {
        (agg_read, agg_write, per_disk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::storage::model::DiskMediaKind;
    use std::sync::Arc;

    fn vol(mount: &str, disk: Option<u32>) -> DiskVolumeInfo {
        let mut v = DiskVolumeInfo::new(
            Arc::from(mount),
            Arc::from(mount),
            Arc::from("NTFS"),
            DiskMediaKind::Ssd,
            1 << 40,
            1 << 39,
        );
        v.physical_disk = disk;
        v
    }

    fn row(pid: u32, letter: u8, read: f32) -> RawProcessCpuRow {
        RawProcessCpuRow {
            pid,
            drive_letter: Some(letter),
            disk_read_mb_s: read,
            ..Default::default()
        }
    }

    #[test]
    fn real_zero_counter_is_not_replaced_by_exe_attribution() {
        let all = [("C:\\".to_string(), Some(1u32)), ("D:\\".to_string(), Some(2u32))];
        let volumes = [vol("C:\\", Some(1)), vol("D:\\", Some(2))];
        let mut prev = HashMap::new();
        let mut last = HashMap::new();
        let now = Instant::now();
        let seed = |_m: &str| Some((0i64, 0i64));
        let _ = per_disk_rates_with(
            &all,
            &[row(9, b'D', 50.0)],
            &volumes,
            50.0,
            0.0,
            &mut prev,
            &mut last,
            seed,
            now,
        );
        let after = |m: &str| {
            if m == "C:\\" {
                Some((10 << 20, 0i64))
            } else {
                Some((0i64, 0i64))
            }
        };
        let (r, _w, per) = per_disk_rates_with(
            &all,
            &[row(9, b'D', 50.0)],
            &volumes,
            50.0,
            0.0,
            &mut prev,
            &mut last,
            after,
            now + std::time::Duration::from_secs(1),
        );
        assert_eq!(per.get(&1).copied(), Some((10.0, 0.0)));
        assert_eq!(
            per.get(&2).copied(),
            Some((0.0, 0.0)),
            "a real idle counter stays zero instead of inheriting exe I/O"
        );
        assert_eq!(r, 10.0, "the total must not include an exe-based duplicate");
    }

    #[test]
    fn process_attribution_is_used_only_without_any_counter() {
        let all = [("C:\\".to_string(), Some(1u32)), ("D:\\".to_string(), Some(2u32))];
        let volumes = [vol("C:\\", Some(1)), vol("D:\\", Some(2))];
        let mut prev = HashMap::new();
        let mut last = HashMap::new();
        let no_counters = |_m: &str| None;
        let (r, _w, per) = per_disk_rates_with(
            &all,
            &[row(9, b'D', 50.0)],
            &volumes,
            50.0,
            0.0,
            &mut prev,
            &mut last,
            no_counters,
            Instant::now(),
        );
        assert_eq!(
            per.get(&2).copied(),
            Some((50.0, 0.0)),
            "without counters the process attribution is the only signal"
        );
        assert_eq!(r, 50.0, "the global total still comes from processes");
    }
}
