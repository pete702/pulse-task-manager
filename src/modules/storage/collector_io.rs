//! Pure per-disk I/O rate computation extracted from the storage collector.
use crate::modules::storage::io_agg::clamp_rate;
use crate::modules::storage::physical_disk;
use std::collections::HashMap;
use std::time::Instant;

/// Counter-backed per-disk rates plus the process I/O that has no counter.
pub(crate) struct DiskIoRates {
    pub read_mb_s: f32,
    pub write_mb_s: f32,
    pub unattributed_read_mb_s: f32,
    pub unattributed_write_mb_s: f32,
    pub per_disk: HashMap<u32, (f32, f32)>,
}

/// Computes clamped per-disk rates from real counters, falling back to
/// explicitly unattributed process I/O when no counter produced a rate.
pub(crate) fn per_disk_rates(
    all: &[(String, Option<u32>)],
    agg_read: f32,
    agg_write: f32,
    prev_per_disk: &mut HashMap<u32, (i64, i64, Instant)>,
    last_per_disk_rates: &mut HashMap<u32, (f32, f32)>,
) -> DiskIoRates {
    per_disk_rates_with(
        all,
        agg_read,
        agg_write,
        prev_per_disk,
        last_per_disk_rates,
        physical_disk::perf_counters_for_mount,
        Instant::now(),
    )
}

/// Testable core with an injectable counter source and clock.
fn per_disk_rates_with<F>(
    all: &[(String, Option<u32>)],
    agg_read: f32,
    agg_write: f32,
    prev_per_disk: &mut HashMap<u32, (i64, i64, Instant)>,
    last_per_disk_rates: &mut HashMap<u32, (f32, f32)>,
    counter_for: F,
    now: Instant,
) -> DiskIoRates
where
    F: Fn(&str) -> Option<(i64, i64)>,
{
    let mut per_disk: HashMap<u32, (f32, f32)> = HashMap::new();
    let mut sums: HashMap<u32, (i64, i64)> = HashMap::new();
    let mut visited: Vec<u32> = Vec::new();
    for (mount, rate_key) in all {
        let key = match rate_key {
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
    if any_rate {
        let mut sum_read = 0.0f32;
        let mut sum_write = 0.0f32;
        for (r, w) in per_disk.values() {
            sum_read += r;
            sum_write += w;
        }
        DiskIoRates {
            read_mb_s: clamp_rate(sum_read),
            write_mb_s: clamp_rate(sum_write),
            unattributed_read_mb_s: 0.0,
            unattributed_write_mb_s: 0.0,
            per_disk,
        }
    } else {
        // No real counter produced a rate. Process I/O cannot be assigned to a
        // volume from the executable's drive letter, because the writes may go
        // to a different disk. Keep volume rates at zero and report the whole
        // process aggregate as explicitly unattributed.
        let read = clamp_rate(agg_read);
        let write = clamp_rate(agg_write);
        DiskIoRates {
            read_mb_s: read,
            write_mb_s: write,
            unattributed_read_mb_s: read,
            unattributed_write_mb_s: write,
            per_disk,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::cpu::model::RawProcessCpuRow;
    use crate::modules::storage::io_agg::aggregate_io;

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
        let mut prev = HashMap::new();
        let mut last = HashMap::new();
        let now = Instant::now();
        let seed = |_m: &str| Some((0i64, 0i64));
        let _ = per_disk_rates_with(&all, 50.0, 0.0, &mut prev, &mut last, seed, now);
        let after = |m: &str| {
            if m == "C:\\" {
                Some((10 << 20, 0i64))
            } else {
                Some((0i64, 0i64))
            }
        };
        let rates = per_disk_rates_with(
            &all,
            50.0,
            0.0,
            &mut prev,
            &mut last,
            after,
            now + std::time::Duration::from_secs(1),
        );
        assert_eq!(rates.per_disk.get(&1).copied(), Some((10.0, 0.0)));
        assert_eq!(
            rates.per_disk.get(&2).copied(),
            Some((0.0, 0.0)),
            "a real idle counter stays zero instead of inheriting exe I/O"
        );
        assert_eq!(rates.read_mb_s, 10.0, "the total must not include an exe-based duplicate");
        assert_eq!(rates.unattributed_read_mb_s, 0.0);
    }

    #[test]
    fn exe_drive_never_receives_process_fallback_without_counters() {
        // The process executable lives on C:, but its writes target D:.
        // Without counters there is no way to know that from the row.
        let all = [("C:\\".to_string(), Some(1u32)), ("D:\\".to_string(), Some(2u32))];
        let mut prev = HashMap::new();
        let mut last = HashMap::new();
        let (agg_read, agg_write, _) = aggregate_io(&[row(9, b'C', 50.0)]);
        let no_counters = |_m: &str| None;
        let rates = per_disk_rates_with(
            &all,
            agg_read,
            agg_write,
            &mut prev,
            &mut last,
            no_counters,
            Instant::now(),
        );
        assert_eq!(
            rates.per_disk.get(&1),
            None,
            "the exe drive must not receive process I/O it did not prove"
        );
        assert!(rates.per_disk.is_empty());
        assert_eq!(rates.unattributed_read_mb_s, 50.0);
        assert_eq!(rates.unattributed_write_mb_s, 0.0);
        assert_eq!(rates.read_mb_s, 50.0, "the total is unchanged by the attribution split");
        assert_eq!(rates.write_mb_s, 0.0);
    }

    #[test]
    fn unattributed_zero_once_counters_produce_rates() {
        let all = [("C:\\".to_string(), Some(1u32))];
        let mut prev = HashMap::new();
        let mut last = HashMap::new();
        let now = Instant::now();
        let _ = per_disk_rates_with(&all, 9.0, 1.0, &mut prev, &mut last, |_m| Some((0, 0)), now);
        let rates = per_disk_rates_with(
            &all,
            9.0,
            1.0,
            &mut prev,
            &mut last,
            |_m| Some((2 << 20, 1 << 20)),
            now + std::time::Duration::from_secs(2),
        );
        assert_eq!(rates.per_disk.get(&1).copied(), Some((1.0, 0.5)));
        assert_eq!(rates.read_mb_s, 1.0);
        assert_eq!(rates.write_mb_s, 0.5);
        assert_eq!(rates.unattributed_read_mb_s, 0.0);
        assert_eq!(rates.unattributed_write_mb_s, 0.0);
    }
}
