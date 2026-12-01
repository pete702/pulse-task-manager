#[cfg(any(target_os = "windows", test))]
use crate::platform::sys_metrics::is_pulse_main_window_title;
#[cfg(target_os = "windows")]
use std::sync::atomic::{AtomicIsize, Ordering};

/// Handle of the acquired single-instance mutex (0 = none held).
#[cfg(target_os = "windows")]
static INSTANCE_MUTEX_HANDLE: AtomicIsize = AtomicIsize::new(0);

pub struct SingleInstanceGuard;

pub enum AcquireOutcome {
    Primary(SingleInstanceGuard),
    #[cfg(target_os = "windows")]
    AlreadyRunning,
    #[cfg(target_os = "windows")]
    AlreadyRunningWoken,
    #[cfg(target_os = "windows")]
    Failed(u32),
}

#[cfg(target_os = "windows")]
#[path = "instance_win.rs"]
mod instance_win;

pub fn acquire_single_instance() -> AcquireOutcome {
    #[cfg(target_os = "windows")]
    {
        instance_win::acquire()
    }
    #[cfg(not(target_os = "windows"))]
    {
        AcquireOutcome::Primary(SingleInstanceGuard)
    }
}

#[cfg(any(target_os = "windows", test))]
pub fn decide_already_exists_outcome(woken: bool) -> bool {
    woken
}

#[cfg(target_os = "windows")]
fn close_mutex_handle(handle: isize) {
    if handle != 0 {
        #[allow(unsafe_code)]
        unsafe {
            use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
            CloseHandle(handle as HANDLE);
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        close_mutex_handle(INSTANCE_MUTEX_HANDLE.swap(0, Ordering::SeqCst));
    }
}

/// Closes the held mutex so a restarted elevated instance can acquire it.
#[cfg(target_os = "windows")]
pub fn release_single_instance_mutex() {
    let handle = INSTANCE_MUTEX_HANDLE.swap(0, Ordering::SeqCst);
    #[cfg(target_os = "windows")]
    close_mutex_handle(handle);
    #[cfg(not(target_os = "windows"))]
    let _ = handle;
}

/// Pure check: a valid handle is required and ERROR_ALREADY_EXISTS means another owner.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn reacquire_ok(handle: isize, last_error: u32) -> bool {
    const ERROR_ALREADY_EXISTS: u32 = 183;
    handle != 0 && last_error != ERROR_ALREADY_EXISTS
}

/// Bounded re-acquire attempts for a transient `CreateMutexW` failure.
#[cfg(target_os = "windows")]
const REACQUIRE_ATTEMPTS: u32 = 3;

#[cfg(any(target_os = "windows", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reacquire {
    Held,
    OtherOwner,
    Failed,
}

/// Pure: only a transient failure is retried, and only while attempts remain.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn reacquire_retry_needed(outcome: Reacquire, attempt: u32, attempts: u32) -> bool {
    matches!(outcome, Reacquire::Failed) && attempt + 1 < attempts
}

/// Re-acquires the mutex after a cancelled UAC prompt.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn reacquire_status() -> Reacquire {
    use windows_sys::Win32::Foundation::{GetLastError, SetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name: Vec<u16> = "Local\\PulseTaskManagerSingleInstance\0".encode_utf16().collect();
    unsafe {
        SetLastError(0);
    }
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) } as isize;
    let err = unsafe { GetLastError() };
    if handle == 0 {
        return Reacquire::Failed;
    }
    if !reacquire_ok(handle, err) {
        close_mutex_handle(handle);
        return Reacquire::OtherOwner;
    }
    INSTANCE_MUTEX_HANDLE.store(handle, Ordering::SeqCst);
    Reacquire::Held
}

/// Bounded 50 ms retry so a transient mutex failure never strands an unowned primary.
#[cfg(target_os = "windows")]
fn reacquire_with_retry() -> Reacquire {
    let mut attempt = 0u32;
    loop {
        let outcome = reacquire_status();
        if !reacquire_retry_needed(outcome, attempt, REACQUIRE_ATTEMPTS) {
            return outcome;
        }
        attempt += 1;
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Fail-closed policy: only `Held` keeps this process alive. Another owner, or a mutex path
/// that stays dead after the retries, closes the old process so no un-mutexed primary remains.
#[cfg(target_os = "windows")]
fn finish_restart(outcome: Reacquire) -> bool {
    match outcome {
        Reacquire::Held => false,
        Reacquire::OtherOwner | Reacquire::Failed => {
            admin_restart_teardown();
            true
        }
    }
}

/// Failed elevated relaunch without ownership: drop any stale handle and mark failure.
#[cfg(target_os = "windows")]
fn admin_restart_teardown() {
    close_mutex_handle(INSTANCE_MUTEX_HANDLE.swap(0, Ordering::SeqCst));
    crate::app_tray::mark_admin_restart_failed();
}

/// Restart arguments for the elevated relaunch (empty means no arguments).
pub fn build_restart_args(portable: bool) -> &'static str {
    if portable {
        "--portable"
    } else {
        ""
    }
}

/// `ShellExecuteW` reports success with a value strictly greater than 32.
pub fn shell_execute_succeeded(code: isize) -> bool {
    code > 32
}

/// Releases the instance mutex, relaunches elevated, and re-acquires on failure.
pub fn restart_as_admin(portable: bool) -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        release_single_instance_mutex();
        let exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(_) => return finish_restart(reacquire_with_retry()),
        };
        let file: Vec<u16> =
            exe.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        let verb: Vec<u16> = "runas\0".encode_utf16().collect();
        let params: Vec<u16> =
            build_restart_args(portable).encode_utf16().chain(std::iter::once(0)).collect();
        #[allow(unsafe_code)]
        let code = unsafe {
            ShellExecuteW(0, verb.as_ptr(), file.as_ptr(), params.as_ptr(), std::ptr::null(), 1)
        };
        if shell_execute_succeeded(code) {
            true
        } else {
            finish_restart(reacquire_with_retry())
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = build_restart_args(portable);
        let _ = shell_execute_succeeded(0);
        false
    }
}

#[cfg(any(target_os = "windows", test))]
pub fn basename_of(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

#[cfg(any(target_os = "windows", test))]
pub fn window_matches(
    current_pid: u32,
    candidate_pid: u32,
    title: &str,
    image_basename: &str,
) -> bool {
    candidate_pid != 0
        && candidate_pid != current_pid
        && is_pulse_main_window_title(title)
        && image_basename.eq_ignore_ascii_case("pulse_manager.exe")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::sys_metrics::is_pulse_main_window_title;

    #[test]
    fn instance_rules() {
        assert!(window_matches(200, 100, "PULSE", "pulse_manager.exe"));
        assert!(window_matches(200, 100, "\u{25B2} PULSE", "pulse_manager.exe"));
        assert!(!window_matches(200, 100, "", "pulse_manager.exe"));
        assert!(!window_matches(200, 100, "PulseTrayHost", "pulse_manager.exe"));
        assert!(!window_matches(200, 100, "PULSE", "other.exe"));
        assert!(!window_matches(200, 200, "PULSE", "pulse_manager.exe"));
        assert_eq!(basename_of("C:\\a\\pulse_manager.exe"), "pulse_manager.exe");
    }

    #[test]
    fn decide_already_exists_outcome_true() {
        assert!(decide_already_exists_outcome(true));
    }

    #[test]
    fn decide_already_exists_outcome_false() {
        assert!(!decide_already_exists_outcome(false));
    }

    #[test]
    fn shell_execute_success_threshold() {
        assert!(shell_execute_succeeded(33));
        assert!(!shell_execute_succeeded(32));
        assert!(!shell_execute_succeeded(5));
    }

    #[test]
    fn reacquire_rejects_already_exists_and_zero_handle() {
        assert!(reacquire_ok(42, 0));
        assert!(!reacquire_ok(42, 183));
        assert!(!reacquire_ok(0, 0));
        assert!(!reacquire_ok(0, 183));
    }

    #[test]
    fn reacquire_retries_only_transient_failure_with_attempts_left() {
        assert!(reacquire_retry_needed(Reacquire::Failed, 0, 3));
        assert!(reacquire_retry_needed(Reacquire::Failed, 1, 3));
        assert!(!reacquire_retry_needed(Reacquire::Failed, 2, 3));
        assert!(!reacquire_retry_needed(Reacquire::Held, 0, 3));
        assert!(!reacquire_retry_needed(Reacquire::OtherOwner, 0, 3));
    }

    #[test]
    fn restart_args_follow_portable_flag() {
        assert_eq!(build_restart_args(true), "--portable");
        assert_eq!(build_restart_args(false), "");
    }

    #[test]
    fn main_window_title_matches_both_real_titles() {
        assert!(is_pulse_main_window_title("\u{25B2} PULSE"));
        assert!(is_pulse_main_window_title("PULSE"));
        assert!(is_pulse_main_window_title("  \u{25B2} PULSE  "));
        assert!(!is_pulse_main_window_title(""));
        assert!(!is_pulse_main_window_title("PulseTrayHost"));
        assert!(!is_pulse_main_window_title("PULSE TRAY"));
    }
}
