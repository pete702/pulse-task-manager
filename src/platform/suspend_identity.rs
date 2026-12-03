//! FILETIME identity math shared by verified suspend and affinity actions.
const TICKS: u64 = 10_000_000;
const EPOCH: u64 = 11_644_473_600;

/// Pure FILETIME to Unix-seconds conversion used for the passport check.
pub(super) fn filetime_to_unix_secs(ft: u64) -> u64 {
    (ft / TICKS).saturating_sub(EPOCH)
}

/// True only when an exact, nonzero FILETIME matches. A missing or zero
/// creation time can never confirm identity, no second-granularity fallback.
pub(super) fn filetime_identity_matches(expected_ct: Option<u64>, live: u64) -> bool {
    expected_ct.filter(|&t| t != 0).is_some_and(|expected| live == expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_exact_filetime_confirms_identity() {
        let live = (EPOCH + 3600) * TICKS;
        assert!(filetime_identity_matches(Some(live), live));
        assert!(!filetime_identity_matches(Some(live + 1), live), "exact wins");
        assert!(!filetime_identity_matches(None, live), "unknown never matches");
        assert!(
            !filetime_identity_matches(None, live),
            "the old +/-2s Unix window must not come back"
        );
        assert!(!filetime_identity_matches(Some(0), live), "zero is unknown, not identity");
    }

    #[test]
    fn filetime_conversion_matches_unix_epoch() {
        assert_eq!(filetime_to_unix_secs((EPOCH + 3600) * TICKS), 3600);
        assert_eq!(filetime_to_unix_secs(0), 0);
    }
}
