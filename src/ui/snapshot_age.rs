//! Honest age of the newest accepted telemetry snapshot.
//!
//! The age is derived only from the moment the UI accepted a new latest
//! snapshot. It is never inferred from GPU/PDH freshness, which keeps its own
//! `stale`/epoch truth.

use std::time::Instant;

/// Seconds since the newest accepted snapshot, or `None` when no snapshot has
/// been accepted yet. A timestamp in the future is unknown, not fresh.
pub fn snapshot_age_secs(now: Instant, at: Option<Instant>) -> Option<f32> {
    let at = at?;
    now.checked_duration_since(at).map(|elapsed| elapsed.as_secs_f32())
}

/// Formats the snapshot age for truth surfaces: `--` when unknown, `<1 s` for a
/// sub-second age, whole seconds below a minute, then `2m 05s`.
pub fn snapshot_age_text(now: Instant, at: Option<Instant>) -> String {
    let Some(age) = snapshot_age_secs(now, at) else { return "--".to_owned() };
    if age < 1.0 {
        return "<1 s".to_owned();
    }
    let total = age.floor() as u64;
    if total < 60 {
        format!("{total} s")
    } else {
        format!("{}m {:02}s", total / 60, total % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn unknown_age_is_dashes_never_fresh_zero() {
        let now = Instant::now();
        assert_eq!(snapshot_age_secs(now, None), None);
        assert_eq!(snapshot_age_text(now, None), "--");
    }

    #[test]
    fn future_timestamp_is_unknown_not_fresh() {
        let now = Instant::now();
        let future = now.checked_add(Duration::from_secs(5)).unwrap();
        assert_eq!(snapshot_age_secs(now, Some(future)), None);
        assert_eq!(snapshot_age_text(now, Some(future)), "--");
    }

    #[test]
    fn sub_second_age_does_not_claim_zero() {
        let now = Instant::now();
        assert_eq!(snapshot_age_text(now, Some(now)), "<1 s");
        let recent = now.checked_sub(Duration::from_millis(420)).unwrap();
        assert_eq!(snapshot_age_text(now, Some(recent)), "<1 s");
    }

    #[test]
    fn seconds_and_minutes_are_plain() {
        let now = Instant::now();
        let twelve = now.checked_sub(Duration::from_secs(12)).unwrap();
        assert_eq!(snapshot_age_text(now, Some(twelve)), "12 s");
        let minute = now.checked_sub(Duration::from_secs(60)).unwrap();
        assert_eq!(snapshot_age_text(now, Some(minute)), "1m 00s");
        let two = now.checked_sub(Duration::from_secs(125)).unwrap();
        assert_eq!(snapshot_age_text(now, Some(two)), "2m 05s");
    }
}
