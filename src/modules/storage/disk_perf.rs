//! Pure delta math for `IOCTL_DISK_PERFORMANCE` samples.
//! No Win32 here: the collector feeds two snapshots and gets activity back.

/// One raw `DISK_PERFORMANCE` reading. Times are 100-ns units, `query_time` is a
/// FILETIME-style stamp used only to measure the length of the sample window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PerfSample {
    pub bytes_read: i64,
    pub bytes_written: i64,
    pub read_time_100ns: i64,
    pub write_time_100ns: i64,
    pub idle_time_100ns: i64,
    pub read_count: u32,
    pub write_count: u32,
    pub query_time_100ns: i64,
}

/// Derived activity for one sample window. Each field is `None` when the
/// counters cannot prove a value, so the UI can show `--` instead of a fake 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DiskActivity {
    pub active_pct: Option<f32>,
    pub latency_ms: Option<f32>,
}

#[cfg(any(target_os = "windows", test))]
fn finite_pct(value: f64) -> Option<f32> {
    if !value.is_finite() {
        return None;
    }
    let pct = value.clamp(0.0, 100.0) as f32;
    pct.is_finite().then_some(pct)
}

#[cfg(any(target_os = "windows", test))]
fn finite_ms(value: f64) -> Option<f32> {
    if !value.is_finite() {
        return None;
    }
    let ms = value as f32;
    ms.is_finite().then_some(ms)
}

#[cfg(any(target_os = "windows", test))]
fn counters_decreased(prev: &PerfSample, cur: &PerfSample) -> bool {
    cur.bytes_read < prev.bytes_read
        || cur.bytes_written < prev.bytes_written
        || cur.read_time_100ns < prev.read_time_100ns
        || cur.write_time_100ns < prev.write_time_100ns
        || cur.idle_time_100ns < prev.idle_time_100ns
        || cur.read_count < prev.read_count
        || cur.write_count < prev.write_count
}

/// Computes active % and average latency between two samples.
///
/// A non-positive query delta or any decreased monotonic counter means the
/// baseline is stale or reset; the caller must treat that as unknown, never as
/// zero activity.
#[cfg(any(target_os = "windows", test))]
pub fn activity(prev: &PerfSample, cur: &PerfSample) -> Option<DiskActivity> {
    let dq = cur.query_time_100ns - prev.query_time_100ns;
    if dq <= 0 {
        return None;
    }
    if counters_decreased(prev, cur) {
        return None;
    }
    let d_idle = cur.idle_time_100ns - prev.idle_time_100ns;
    let d_busy = (cur.read_time_100ns - prev.read_time_100ns)
        + (cur.write_time_100ns - prev.write_time_100ns);
    let dq_f = dq as f64;
    // A driver that keeps no time counters reports dq > 0 with zero idle and
    // zero busy. That is unknown, never 100% (nor a fake 0%).
    let usable_idle = d_idle > 0 && d_idle <= dq;
    if !usable_idle && d_busy == 0 {
        return Some(DiskActivity { active_pct: None, latency_ms: None });
    }
    let active = if usable_idle {
        100.0 * (1.0 - d_idle as f64 / dq_f)
    } else {
        // No trustworthy idle delta: busy time is the only bounded proof.
        100.0 * d_busy as f64 / dq_f
    };
    let ops =
        i64::from(cur.read_count - prev.read_count) + i64::from(cur.write_count - prev.write_count);
    let latency_ms = if ops == 0 || d_busy == 0 {
        None
    } else {
        // Busy time is 100-ns units: 10_000 units per millisecond.
        finite_ms((d_busy as f64 / ops as f64) / 10_000.0)
    };
    Some(DiskActivity { active_pct: finite_pct(active), latency_ms })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> PerfSample {
        PerfSample {
            bytes_read: 1_000,
            bytes_written: 2_000,
            read_time_100ns: 10_000,
            write_time_100ns: 5_000,
            idle_time_100ns: 100_000,
            read_count: 10,
            write_count: 5,
            query_time_100ns: 1_000_000,
        }
    }

    #[test]
    fn full_idle_window_is_zero_percent() {
        let prev = sample();
        let mut cur = sample();
        cur.query_time_100ns += 100_000;
        cur.idle_time_100ns += 100_000;
        let act = activity(&prev, &cur).expect("valid window");
        assert_eq!(act.active_pct, Some(0.0));
    }

    #[test]
    fn no_idle_window_is_hundred_percent() {
        let prev = sample();
        let mut cur = sample();
        cur.query_time_100ns += 200_000;
        cur.read_time_100ns += 200_000;
        cur.read_count += 1;
        let act = activity(&prev, &cur).expect("valid window");
        assert_eq!(act.active_pct, Some(100.0));
    }

    #[test]
    fn missing_time_counters_are_unknown_not_zero_or_hundred() {
        // A driver that never fills IdleTime/ReadTime/WriteTime must not claim
        // 100% (idle formula) or 0% (busy fallback): both are guesses.
        let prev = sample();
        let mut cur = sample();
        cur.query_time_100ns += 100_000;
        let act = activity(&prev, &cur).expect("valid window");
        assert_eq!(act.active_pct, None);
        assert_eq!(act.latency_ms, None);
    }

    #[test]
    fn non_positive_query_delta_is_unknown() {
        let prev = sample();
        let same = sample();
        assert_eq!(activity(&prev, &same), None, "dq == 0");
        let mut older = sample();
        older.query_time_100ns -= 1;
        assert_eq!(activity(&prev, &older), None, "dq < 0");
    }

    #[test]
    fn decreased_counter_is_unknown_not_zero() {
        let prev = sample();
        let mut cur = sample();
        cur.query_time_100ns += 10_000;
        cur.write_count -= 1;
        assert_eq!(activity(&prev, &cur), None);
        let mut bytes = sample();
        bytes.query_time_100ns += 10_000;
        bytes.bytes_read -= 1;
        assert_eq!(activity(&prev, &bytes), None);
    }

    #[test]
    fn idle_past_the_window_falls_back_to_busy_time() {
        let prev = sample();
        let mut cur = sample();
        cur.query_time_100ns += 1_000;
        cur.idle_time_100ns += 5_000;
        cur.read_time_100ns += 100;
        cur.write_time_100ns += 100;
        let act = activity(&prev, &cur).expect("valid window");
        assert_eq!(act.active_pct, Some(20.0));
    }

    #[test]
    fn one_op_with_ten_ms_busy_is_ten_ms() {
        let prev = sample();
        let mut cur = sample();
        cur.query_time_100ns += 100_000;
        cur.idle_time_100ns += 100_000;
        cur.read_time_100ns += 100_000;
        cur.read_count += 1;
        let act = activity(&prev, &cur).expect("valid window");
        assert_eq!(act.active_pct, Some(0.0));
        let latency = act.latency_ms.expect("one op has latency");
        assert!((latency - 10.0).abs() < 1e-6, "got {latency}");
    }

    #[test]
    fn zero_ops_with_time_counters_has_no_latency() {
        let prev = sample();
        let mut cur = sample();
        cur.query_time_100ns += 50_000;
        cur.idle_time_100ns += 50_000;
        let act = activity(&prev, &cur).expect("valid window");
        assert_eq!(act.active_pct, Some(0.0));
        assert_eq!(act.latency_ms, None);
    }

    #[test]
    fn op_without_busy_time_has_no_fake_zero_latency() {
        let prev = sample();
        let mut cur = sample();
        cur.query_time_100ns += 50_000;
        cur.idle_time_100ns += 50_000;
        cur.read_count += 1;
        let act = activity(&prev, &cur).expect("valid window");
        assert_eq!(act.active_pct, Some(0.0));
        assert_eq!(act.latency_ms, None, "no measured busy time is unknown, not 0 ms");
    }

    #[test]
    fn idle_past_window_without_busy_time_is_unknown() {
        let prev = sample();
        let mut cur = sample();
        cur.query_time_100ns += 1_000;
        cur.idle_time_100ns += 5_000;
        let act = activity(&prev, &cur).expect("valid window");
        assert_eq!(act.active_pct, None);
        assert_eq!(act.latency_ms, None);
    }

    #[test]
    fn non_finite_guard_never_returns_nan_or_inf() {
        assert_eq!(finite_pct(f64::NAN), None);
        assert_eq!(finite_pct(f64::INFINITY), None);
        assert_eq!(finite_ms(f64::NAN), None);
        assert_eq!(finite_ms(f64::NEG_INFINITY), None);
        assert_eq!(finite_pct(-5.0), Some(0.0));
        assert_eq!(finite_pct(150.0), Some(100.0));
    }
}
