//! Production 3-point identity gate tests: one verified handle, no test-local copy.
use crate::platform::actions::terminate_handle_access;
use crate::platform::handle::{query_creation_time_by_pid, SafeHandle};
use crate::platform::target::ProcessTarget;
use crate::platform::trim::{verify_live_query_handle, TrimSkipReason};
use windows_sys::Win32::System::Threading::{PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE};

fn self_target(pid: u32, creation_time: Option<u64>) -> ProcessTarget {
    ProcessTarget { pid, creation_time, name: "pulse_manager.exe".to_owned(), exe_path: None }
}

fn self_handle() -> SafeHandle {
    SafeHandle::open(PROCESS_QUERY_LIMITED_INFORMATION, std::process::id())
        .expect("query handle for own process")
}

#[test]
fn verified_handle_requires_creation_time() {
    let pid = std::process::id();
    let handle = self_handle();
    let target = self_target(pid, None);
    assert_eq!(verify_live_query_handle(&handle, &target), Err(TrimSkipReason::NotFoundOrMismatch));
}

#[test]
fn verified_handle_rejects_reused_pid_filetime() {
    let pid = std::process::id();
    let live = query_creation_time_by_pid(pid).expect("live creation time");
    let handle = self_handle();
    let target = self_target(pid, Some(live + 1));
    assert_eq!(verify_live_query_handle(&handle, &target), Err(TrimSkipReason::NotFoundOrMismatch));
}

#[test]
fn verified_handle_blocks_self_even_with_exact_filetime() {
    let pid = std::process::id();
    let live = query_creation_time_by_pid(pid).expect("live creation time");
    let handle = self_handle();
    let target = self_target(pid, Some(live));
    assert_eq!(verify_live_query_handle(&handle, &target), Err(TrimSkipReason::Protected));
}

#[test]
fn terminate_handle_requests_query_and_terminate_together() {
    let access = terminate_handle_access();
    assert_ne!(access & PROCESS_QUERY_LIMITED_INFORMATION, 0, "identity needs query");
    assert_ne!(access & PROCESS_TERMINATE, 0, "termination needs terminate");
}
