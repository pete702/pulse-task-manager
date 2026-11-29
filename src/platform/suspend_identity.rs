//! FILETIME identity math shared by verified suspend and affinity actions.
const TICKS: u64 = 10_000_000;
const EPOCH: u64 = 11_644_473_600;

/// Pure FILETIME to Unix-seconds conversion used for the passport check.
pub(super) fn filetime_to_unix_secs(ft: u64) -> u64 {
    (ft / TICKS).saturating_sub(EPOCH)
}

/// Identity match: exact FILETIME when present, otherwise a +/-2s Unix-second fallback.
pub(super) fn filetime_identity_matches(
    expected_ct: Option<u64>,
    live: u64,
    start_unix: u64,
) -> bool {
    match expected_ct.filter(|&t| t != 0) {
        Some(expected) => live == expected,
        None => start_unix != 0 && filetime_to_unix_secs(live).abs_diff(start_unix) <= 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_filetime_beats_unix_second_window() {
        let live = (EPOCH + 3600) * TICKS;
        let start = filetime_to_unix_secs(live);
        assert!(filetime_identity_matches(Some(live), live, start));
        assert!(!filetime_identity_matches(Some(live + 1), live, start), "exact wins");
        assert!(filetime_identity_matches(None, live, start + 2));
        assert!(!filetime_identity_matches(None, live, start + 3));
        assert!(!filetime_identity_matches(None, live, 0), "no anchor must never match");
        assert!(filetime_identity_matches(Some(0), live, start), "zero exact falls back");
    }

    #[test]
    fn filetime_conversion_matches_unix_epoch() {
        assert_eq!(filetime_to_unix_secs((EPOCH + 3600) * TICKS), 3600);
        assert_eq!(filetime_to_unix_secs(0), 0);
    }
}
