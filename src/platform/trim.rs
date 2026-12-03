//! Working-set trim helpers for PULSE (split from actions.rs).

#[cfg(target_os = "windows")]
use windows_sys::Win32::Foundation::{GetLastError, HANDLE};
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::ProcessStatus::{
    K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::Threading::{
    GetProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
};

#[cfg(not(target_os = "windows"))]
use crate::platform::handle::verify_pid_safety_gate_ex;
#[cfg(target_os = "windows")]
use crate::platform::handle::{
    is_handle_critical, query_process_creation_time, query_process_image_path,
    verify_pid_safety_gate_ex, SafeHandle,
};
#[cfg(target_os = "windows")]
use crate::platform::protected::normalize_process_name;
use crate::platform::target::ProcessTarget;

/// Report of a reclaim operation (trim/purge) with structured skip categories.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReclaimReport {
    pub trimmed_count: usize,
    pub skipped_protected: usize,
    pub skipped_access_denied: usize,
    pub skipped_not_found_or_mismatch: usize,
    pub skipped_other: usize,
    pub reclaimed_bytes: u64,
}

impl ReclaimReport {
    #[cfg(test)]
    pub fn skipped_total(&self) -> usize {
        self.skipped_protected
            + self.skipped_access_denied
            + self.skipped_not_found_or_mismatch
            + self.skipped_other
    }
}

/// Reason why a trim/terminate operation was skipped or failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimSkipReason {
    Protected,
    AccessDenied,
    #[cfg(target_os = "windows")]
    NotFoundOrMismatch,
    #[cfg(target_os = "windows")]
    Other,
}

/// Maps a Win32 error code for handle-open/operation failures.
#[cfg(target_os = "windows")]
#[cfg(any(target_os = "windows", test))]
pub fn map_win32_error(code: u32) -> TrimSkipReason {
    #[cfg(target_os = "windows")]
    {
        match code {
            5 => TrimSkipReason::AccessDenied,
            6 | 87 => TrimSkipReason::NotFoundOrMismatch,
            _ => TrimSkipReason::Other,
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = code;
        TrimSkipReason::AccessDenied
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
unsafe fn query_working_set(handle: HANDLE) -> Option<u64> {
    let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
    pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let ok = K32GetProcessMemoryInfo(
        handle,
        &mut pmc as *mut _ as *mut _,
        std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
    );
    (ok != 0).then_some(pmc.WorkingSetSize as u64)
}

pub(crate) fn pre_handle_check(target: &ProcessTarget) -> Result<(), TrimSkipReason> {
    if target.pid == 0 || target.pid == 4 || target.pid == std::process::id() {
        return Err(TrimSkipReason::Protected);
    }
    if let Some(ep) = target.exe_path.as_deref().filter(|p| !p.trim().is_empty()) {
        if verify_pid_safety_gate_ex(target.pid, &target.name, Some(ep)).is_err() {
            return Err(TrimSkipReason::Protected);
        }
    }
    Ok(())
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub(crate) fn open_raw_checked(access: u32, pid: u32) -> Result<SafeHandle, TrimSkipReason> {
    let raw = unsafe { OpenProcess(access, 0, pid) };
    if raw == 0 || raw == -1isize as HANDLE {
        let err = unsafe { GetLastError() };
        return Err(map_win32_error(err));
    }
    SafeHandle::from_raw(raw).ok_or(TrimSkipReason::AccessDenied)
}

/// Fail closed: an unreadable live path can never be bypassed by an empty
/// snapshot path. A known expected path must also match the live one.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn path_identity_allows(expected: Option<&str>, live: Option<&str>) -> bool {
    let Some(live) = live else { return false };
    match expected.map(str::trim).filter(|p| !p.is_empty()) {
        Some(exp) => crate::platform::protected::full_paths_match(exp, live),
        None => true,
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub(crate) fn verify_live_query_handle(
    query: &SafeHandle,
    target: &ProcessTarget,
) -> Result<(), TrimSkipReason> {
    let Some(exp_ct) = target.creation_time.filter(|&t| t != 0) else {
        return Err(TrimSkipReason::NotFoundOrMismatch);
    };
    if query_process_creation_time(query) != Some(exp_ct) {
        return Err(TrimSkipReason::NotFoundOrMismatch);
    }
    if is_handle_critical(query) {
        return Err(TrimSkipReason::Protected);
    }
    let pid = unsafe { GetProcessId(query.as_raw()) };
    if pid == 0 {
        return Err(TrimSkipReason::NotFoundOrMismatch);
    }
    let live_path = query_process_image_path(query);
    if !path_identity_allows(target.exe_path.as_deref(), live_path.as_deref()) {
        return Err(TrimSkipReason::NotFoundOrMismatch);
    }
    let live = live_path.as_deref().ok_or(TrimSkipReason::NotFoundOrMismatch)?;
    let live_name = normalize_process_name(live);
    if verify_pid_safety_gate_ex(pid, &live_name, Some(live)).is_err() {
        return Err(TrimSkipReason::Protected);
    }
    Ok(())
}

/// Classifies a trim attempt from pre/post working-set samples.
#[cfg(target_os = "windows")]
pub fn trim_working_set_outcome(
    ws_before: Option<u64>,
    empty_ok: bool,
    empty_err: u32,
    ws_after: Option<u64>,
) -> Result<u64, TrimSkipReason> {
    let before = ws_before.ok_or(TrimSkipReason::Other)?;
    if !empty_ok {
        return Err(map_win32_error(empty_err));
    }
    let after = ws_after.ok_or(TrimSkipReason::NotFoundOrMismatch)?;
    Ok(before.saturating_sub(after))
}

/// One handle that can both sample and empty the working set: no second PID lookup.
#[cfg(target_os = "windows")]
pub(crate) fn trim_handle_access() -> u32 {
    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA
}

/// Per-process verified working set trim on ONE verified handle.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn trim_single_pid(target: &ProcessTarget) -> Result<u64, TrimSkipReason> {
    pre_handle_check(target)?;
    let handle = open_raw_checked(trim_handle_access(), target.pid)?;
    verify_live_query_handle(&handle, target)?;
    let ws_before = unsafe { query_working_set(handle.as_raw()) };
    let empty_ok = unsafe { K32EmptyWorkingSet(handle.as_raw()) } != 0;
    let empty_err = if empty_ok { 0 } else { unsafe { GetLastError() } };
    let ws_after = unsafe { query_working_set(handle.as_raw()) };
    trim_working_set_outcome(ws_before, empty_ok, empty_err, ws_after)
}

#[cfg(not(target_os = "windows"))]
pub fn trim_single_pid(target: &ProcessTarget) -> Result<u64, TrimSkipReason> {
    pre_handle_check(target)?;
    Err(TrimSkipReason::AccessDenied)
}

fn tally_skip(report: &mut ReclaimReport, reason: TrimSkipReason) {
    match reason {
        TrimSkipReason::Protected => report.skipped_protected += 1,
        TrimSkipReason::AccessDenied => report.skipped_access_denied += 1,
        #[cfg(target_os = "windows")]
        TrimSkipReason::NotFoundOrMismatch => report.skipped_not_found_or_mismatch += 1,
        #[cfg(target_os = "windows")]
        TrimSkipReason::Other => report.skipped_other += 1,
    }
}

/// Batch working-set trim with structured skip/failure counting.
pub fn trim_processes_working_sets(targets: &[ProcessTarget]) -> ReclaimReport {
    let mut report = ReclaimReport::default();
    for target in targets {
        match trim_single_pid(target) {
            Ok(reclaimed) => {
                report.trimmed_count += 1;
                report.reclaimed_bytes += reclaimed;
            }
            Err(reason) => tally_skip(&mut report, reason),
        }
    }
    report
}

/// Alias-free batch trim for selected/group targets.
pub fn trim_process_group(targets: &[ProcessTarget]) -> ReclaimReport {
    trim_processes_working_sets(targets)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(pid: u32) -> ProcessTarget {
        ProcessTarget { pid, creation_time: Some(1), name: "app.exe".to_owned(), exe_path: None }
    }

    #[test]
    fn pre_handle_check_blocks_kernel_and_self() {
        assert_eq!(pre_handle_check(&target(0)), Err(TrimSkipReason::Protected));
        assert_eq!(pre_handle_check(&target(4)), Err(TrimSkipReason::Protected));
        let me = target(std::process::id());
        assert_eq!(pre_handle_check(&me), Err(TrimSkipReason::Protected));
        assert_eq!(pre_handle_check(&target(999_999_999)), Ok(()));
    }

    #[test]
    fn path_identity_fails_closed_when_live_path_is_missing() {
        assert!(!path_identity_allows(None, None));
        assert!(!path_identity_allows(Some(r"C:\App\a.exe"), None));
        assert!(path_identity_allows(None, Some(r"C:\App\a.exe")));
        assert!(path_identity_allows(Some("  "), Some(r"C:\App\a.exe")));
        assert!(path_identity_allows(Some(r"C:\App\a.exe"), Some(r"C:\App\a.exe")));
        assert!(!path_identity_allows(Some(r"C:\App\a.exe"), Some(r"C:\Other\a.exe")));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn trim_handle_requests_query_and_quota_together() {
        let access = trim_handle_access();
        assert_ne!(access & PROCESS_QUERY_LIMITED_INFORMATION, 0, "working set sample needs query");
        assert_ne!(access & PROCESS_SET_QUOTA, 0, "K32EmptyWorkingSet needs quota");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn trim_outcome_requires_before_and_after_samples() {
        assert_eq!(trim_working_set_outcome(None, true, 0, Some(1)), Err(TrimSkipReason::Other));
        assert_eq!(trim_working_set_outcome(Some(4096), true, 0, Some(1024)), Ok(3072));
        assert_eq!(
            trim_working_set_outcome(Some(4096), false, 5, Some(4096)),
            Err(TrimSkipReason::AccessDenied)
        );
        assert_eq!(
            trim_working_set_outcome(Some(4096), true, 0, None),
            Err(TrimSkipReason::NotFoundOrMismatch)
        );
    }
}
