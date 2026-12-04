//! Admin deep clean orchestration: working sets, optional file cache, standby.
//!
//! The pure runner enforces the destructive order and aborts before any
//! mutation when a required token privilege is missing. The Win32 calls live in
//! `deep_clean_win` and are reached only through the injectable host trait.

use crate::platform::target::ProcessTarget;
use crate::platform::trim::ReclaimReport;

#[cfg(target_os = "windows")]
pub use super::deep_clean_win::RealDeepCleanHost;

/// What the user selected in the confirmation modal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeepCleanOptions {
    /// Also call SetSystemFileCacheSize(-1, -1, 0) between trims and standby.
    pub flush_file_cache: bool,
}

/// Before/after memory block shown on the Memory tab. Unknown metrics stay None.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MemoryMetrics {
    pub in_use_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
    pub os_cache_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeepCleanError {
    /// A required privilege was not assigned; no deep-clean mutation ran.
    Privilege(String),
    /// The optional OS file-cache flush failed before standby was purged.
    FileCache(String),
    /// The final standby purge failed after the earlier steps completed.
    Standby(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeepCleanReport {
    pub before: MemoryMetrics,
    pub after: MemoryMetrics,
    pub processed: usize,
    pub skipped: usize,
    pub flush_file_cache: bool,
    pub error: Option<DeepCleanError>,
}

/// Injectable platform surface. Tests use a fake that records only the order.
pub trait DeepCleanHost: Send + Sync {
    /// Enables SeProfileSingleProcessPrivilege and, when requested,
    /// SeIncreaseQuotaPrivilege. Must fail before any other call on error.
    fn enable_privileges(&self, need_file_cache: bool) -> Result<(), String>;
    fn trim_working_sets(&self, targets: &[ProcessTarget]) -> ReclaimReport;
    fn flush_file_cache(&self) -> Result<(), String>;
    fn purge_standby_list(&self) -> Result<(), String>;
    fn measure(&self) -> MemoryMetrics;
}

fn skipped_total(report: &ReclaimReport) -> usize {
    report.skipped_protected
        + report.skipped_access_denied
        + report.skipped_not_found_or_mismatch
        + report.skipped_other
}

/// Runs one deep clean in the required order. A privilege failure returns
/// before the first memory mutation, so a denied token can never leave a
/// partially cleaned cache.
pub fn run_deep_clean(
    host: &dyn DeepCleanHost,
    targets: &[ProcessTarget],
    options: DeepCleanOptions,
) -> DeepCleanReport {
    let mut report =
        DeepCleanReport { flush_file_cache: options.flush_file_cache, ..Default::default() };
    if let Err(reason) = host.enable_privileges(options.flush_file_cache) {
        report.error = Some(DeepCleanError::Privilege(reason));
        return report;
    }

    report.before = host.measure();
    let reclaimed = host.trim_working_sets(targets);
    report.processed = reclaimed.trimmed_count;
    report.skipped = skipped_total(&reclaimed);

    if options.flush_file_cache {
        if let Err(reason) = host.flush_file_cache() {
            report.after = host.measure();
            report.error = Some(DeepCleanError::FileCache(reason));
            return report;
        }
    }

    if let Err(reason) = host.purge_standby_list() {
        report.error = Some(DeepCleanError::Standby(reason));
    }
    report.after = host.measure();
    report
}

#[cfg(not(target_os = "windows"))]
#[derive(Debug, Clone, Copy, Default)]
pub struct RealDeepCleanHost;

#[cfg(not(target_os = "windows"))]
impl DeepCleanHost for RealDeepCleanHost {
    fn enable_privileges(&self, _need_file_cache: bool) -> Result<(), String> {
        Err("AdjustTokenPrivileges requires Windows".to_owned())
    }
    fn trim_working_sets(&self, _targets: &[ProcessTarget]) -> ReclaimReport {
        ReclaimReport::default()
    }
    fn flush_file_cache(&self) -> Result<(), String> {
        Err("SetSystemFileCacheSize requires Windows".to_owned())
    }
    fn purge_standby_list(&self) -> Result<(), String> {
        Err("NtSetSystemInformation requires Windows".to_owned())
    }
    fn measure(&self) -> MemoryMetrics {
        MemoryMetrics::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct FakeHost {
        calls: Mutex<Vec<&'static str>>,
        privilege: Mutex<Result<(), String>>,
        trim: Mutex<ReclaimReport>,
        file_cache: Mutex<Result<(), String>>,
        standby: Mutex<Result<(), String>>,
        before: Mutex<MemoryMetrics>,
        after: Mutex<MemoryMetrics>,
    }

    impl Default for FakeHost {
        fn default() -> Self {
            Self {
                calls: Mutex::new(Vec::new()),
                privilege: Mutex::new(Ok(())),
                trim: Mutex::new(ReclaimReport::default()),
                file_cache: Mutex::new(Ok(())),
                standby: Mutex::new(Ok(())),
                before: Mutex::new(MemoryMetrics::default()),
                after: Mutex::new(MemoryMetrics::default()),
            }
        }
    }

    impl FakeHost {
        fn calls(&self) -> Vec<&'static str> {
            self.calls.lock().unwrap_or_else(|e| e.into_inner()).clone()
        }
    }

    impl DeepCleanHost for FakeHost {
        fn enable_privileges(&self, need_file_cache: bool) -> Result<(), String> {
            let name = if need_file_cache { "enable+file-cache" } else { "enable" };
            self.calls.lock().unwrap_or_else(|e| e.into_inner()).push(name);
            self.privilege.lock().unwrap_or_else(|e| e.into_inner()).clone()
        }
        fn trim_working_sets(&self, _targets: &[ProcessTarget]) -> ReclaimReport {
            self.calls.lock().unwrap_or_else(|e| e.into_inner()).push("trim");
            self.trim.lock().unwrap_or_else(|e| e.into_inner()).clone()
        }
        fn flush_file_cache(&self) -> Result<(), String> {
            self.calls.lock().unwrap_or_else(|e| e.into_inner()).push("file-cache");
            self.file_cache.lock().unwrap_or_else(|e| e.into_inner()).clone()
        }
        fn purge_standby_list(&self) -> Result<(), String> {
            self.calls.lock().unwrap_or_else(|e| e.into_inner()).push("standby");
            self.standby.lock().unwrap_or_else(|e| e.into_inner()).clone()
        }
        fn measure(&self) -> MemoryMetrics {
            self.calls.lock().unwrap_or_else(|e| e.into_inner()).push("measure");
            let after = *self.after.lock().unwrap_or_else(|e| e.into_inner());
            let before = *self.before.lock().unwrap_or_else(|e| e.into_inner());
            if after == MemoryMetrics::default() {
                before
            } else {
                after
            }
        }
    }

    fn target(pid: u32) -> ProcessTarget {
        ProcessTarget { pid, creation_time: Some(1), name: "app.exe".to_owned(), exe_path: None }
    }

    #[test]
    fn order_is_working_sets_then_optional_file_cache_then_standby_last() {
        let host = FakeHost::default();
        let report =
            run_deep_clean(&host, &[target(10)], DeepCleanOptions { flush_file_cache: true });
        assert_eq!(
            host.calls(),
            vec!["enable+file-cache", "measure", "trim", "file-cache", "standby", "measure"]
        );
        assert!(report.error.is_none());
        assert!(report.flush_file_cache);
        assert_eq!(host.calls().iter().position(|call| *call == "standby"), Some(4));
    }

    #[test]
    fn standby_stays_last_when_the_file_cache_is_not_selected() {
        let host = FakeHost::default();
        let report = run_deep_clean(&host, &[target(10)], DeepCleanOptions::default());
        assert_eq!(host.calls(), vec!["enable", "measure", "trim", "standby", "measure"]);
        assert!(!report.flush_file_cache);
        assert!(report.error.is_none());
    }

    #[test]
    fn privilege_failure_aborts_before_any_mutation() {
        let host = FakeHost::default();
        *host.privilege.lock().unwrap_or_else(|e| e.into_inner()) =
            Err("SeProfileSingleProcessPrivilege is not assigned (ERROR_NOT_ALL_ASSIGNED)"
                .to_owned());
        let report =
            run_deep_clean(&host, &[target(10)], DeepCleanOptions { flush_file_cache: true });
        assert_eq!(host.calls(), vec!["enable+file-cache"]);
        assert!(matches!(report.error, Some(DeepCleanError::Privilege(_))));
        assert_eq!(report.processed, 0);
        assert_eq!(report.skipped, 0);
        assert_eq!(report.before, MemoryMetrics::default());
        assert_eq!(report.after, MemoryMetrics::default());
    }

    #[test]
    fn file_cache_failure_stops_before_standby() {
        let host = FakeHost::default();
        *host.file_cache.lock().unwrap_or_else(|e| e.into_inner()) =
            Err("SetSystemFileCacheSize failed (Win32 error 5)".to_owned());
        let report =
            run_deep_clean(&host, &[target(10)], DeepCleanOptions { flush_file_cache: true });
        assert_eq!(
            host.calls(),
            vec!["enable+file-cache", "measure", "trim", "file-cache", "measure"]
        );
        assert!(matches!(report.error, Some(DeepCleanError::FileCache(_))));
    }

    #[test]
    fn processed_and_skipped_come_from_the_trim_report() {
        let host = FakeHost::default();
        *host.trim.lock().unwrap_or_else(|e| e.into_inner()) = ReclaimReport {
            trimmed_count: 3,
            skipped_protected: 1,
            skipped_access_denied: 2,
            skipped_not_found_or_mismatch: 4,
            skipped_other: 5,
            reclaimed_bytes: 7,
        };
        let report = run_deep_clean(&host, &[], DeepCleanOptions::default());
        assert_eq!(report.processed, 3);
        assert_eq!(report.skipped, 12);
    }
}
