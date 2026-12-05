//! Verified suspend/resume actions with identity binding and exit cleanup.
use std::sync::{Mutex, OnceLock};
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
#[link(name = "ntdll")]
extern "system" {
    fn NtSuspendProcess(ProcessHandle: isize) -> i32;
    fn NtResumeProcess(ProcessHandle: isize) -> i32;
}
#[cfg(target_os = "windows")]
const SUSPEND_ACCESS: u32 = 0x0800 | 0x1000;
#[cfg(target_os = "windows")]
use super::suspend_identity::filetime_identity_matches;
const BLOCKLIST: &str = "dwm.exe explorer.exe csrss.exe audiodg.exe textinputhost.exe svchost.exe winlogon.exe lsass.exe smss.exe services.exe sihost.exe taskmgr.exe";
/// Outcome of a verified mutating action, suitable for the status bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionResult {
    pub ok: bool,
    pub message: String,
}
impl ActionResult {
    #[cfg(any(target_os = "windows", test))]
    pub fn success(m: impl Into<String>) -> Self {
        Self { ok: true, message: m.into() }
    }
    pub fn failure(m: impl Into<String>) -> Self {
        Self { ok: false, message: m.into() }
    }
}
/// One frozen process bound to BOTH pid and its verified raw FILETIME creation time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SuspendedEntry {
    pub(crate) pid: u32,
    pub(crate) creation_time: u64,
}
static SUSPENDED: OnceLock<Mutex<Vec<SuspendedEntry>>> = OnceLock::new();
pub(crate) fn lock() -> std::sync::MutexGuard<'static, Vec<SuspendedEntry>> {
    SUSPENDED.get_or_init(|| Mutex::new(Vec::new())).lock().unwrap_or_else(|e| e.into_inner())
}

/// File-backed registry so a crashed session can resume frozen processes next launch.
fn registry_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("XDG_STATE_HOME").map(std::path::PathBuf::from))
        .or_else(|| {
            std::env::var_os("HOME").map(|h| {
                let mut p = std::path::PathBuf::from(h);
                p.push(".local");
                p.push("state");
                p
            })
        })?;
    Some(base.join("PULSE").join("suspended.txt"))
}

pub(crate) fn parse_registry(text: &str) -> Vec<SuspendedEntry> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut it = line.split(',');
        let (Some(pid), Some(ct)) = (it.next(), it.next()) else { continue };
        let (Ok(pid), Ok(ct)) = (pid.trim().parse::<u32>(), ct.trim().parse::<u64>()) else {
            continue;
        };
        if pid != 0 && ct != 0 {
            out.push(SuspendedEntry { pid, creation_time: ct });
        }
    }
    out
}

/// Writes the current registry; called on every suspend/resume.
pub fn persist_registry() {
    let Some(path) = registry_path() else { return };
    let entries = lock().clone();
    let mut out = String::new();
    for e in entries {
        out.push_str(&format!("{},{}\n", e.pid, e.creation_time));
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, out);
}

/// Restores a crashed session's registry and best-effort resumes every entry.
pub fn restore_registry_and_resume() {
    let Some(path) = registry_path() else { return };
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    {
        let mut reg = lock();
        for e in parse_registry(&text) {
            if !reg.iter().any(|x| x.pid == e.pid && x.creation_time == e.creation_time) {
                reg.push(e);
            }
        }
    }
    let _ = resume_all_suspended();
    // `apply_results` already wrote the survivors; delete the file only when the
    // registry is empty, otherwise the next crash would forget frozen processes.
    let remaining = lock().len();
    if keep_registry_file(remaining) {
        persist_registry();
    } else {
        let _ = std::fs::remove_file(path);
    }
}

/// A registry file is redundant only after every entry has been resolved.
pub(crate) fn keep_registry_file(remaining: usize) -> bool {
    remaining > 0
}
#[cfg(test)]
pub(crate) fn reset_registry() {
    lock().clear();
}
/// Pure identity check: a zero creation time can never confirm a binding.
pub(crate) fn matches_suspended_entry(e: &SuspendedEntry, pid: u32, ct: u64) -> bool {
    e.pid == pid && ct != 0 && e.creation_time == ct
}
/// True only for a (pid, creation_time) pair frozen by PULSE; never badges a reused pid.
#[cfg(any(target_os = "windows", test))]
pub fn is_process_suspended(pid: u32, ct: u64) -> bool {
    let mut reg = lock();
    let found = reg.iter().any(|e| matches_suspended_entry(e, pid, ct));
    if ct != 0 {
        reg.retain(|e| e.pid != pid || e.creation_time == ct);
    }
    found
}
/// Pure registry predicate: this exact (pid, FILETIME) pair is already frozen by PULSE.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn entry_present(entries: &[SuspendedEntry], pid: u32, ct: u64) -> bool {
    entries.iter().any(|e| matches_suspended_entry(e, pid, ct))
}
/// Single-lock snapshot for per-frame status columns and KPI counts.
pub fn suspended_pairs() -> Vec<(u32, u64)> {
    let reg = lock();
    reg.iter().map(|e| (e.pid, e.creation_time)).collect()
}
/// Hard blocklist: critical desktop/audio/shell/OS hosts, protected paths and self.
pub fn is_suspend_blocklisted(name: &str, path: &str, pid: u32, self_pid: u32) -> bool {
    if pid <= 4 || pid == self_pid {
        return true;
    }
    let base = name.rsplit(['\\', '/']).next().unwrap_or(name).trim();
    if BLOCKLIST.split_whitespace().any(|b| base.eq_ignore_ascii_case(b)) {
        return true;
    }
    crate::platform::handle::verify_pid_safety_gate_ex(pid, base, Some(path)).is_err()
}
/// Passport check returning the live raw FILETIME; used as the registry identity.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn passport(
    h: &crate::platform::handle::SafeHandle,
    expected_ct: Option<u64>,
    path: &str,
) -> Result<u64, &'static str> {
    use crate::platform::handle::{
        is_handle_critical, query_process_creation_time, query_process_image_path,
    };
    use crate::platform::protected::{full_paths_match, normalize_process_name};
    use windows_sys::Win32::System::Threading::GetProcessId;
    let ft = query_process_creation_time(h).ok_or("creation time query failed")?;
    if !filetime_identity_matches(expected_ct, ft) {
        return Err("identity mismatch");
    }
    let pid = unsafe { GetProcessId(h.as_raw()) };
    if pid == 0 {
        return Err("process id query failed");
    }
    let live = query_process_image_path(h).ok_or("image path query failed")?;
    if path.trim().is_empty() {
        // Fail closed: an empty expected path still checks the live name and path.
        let live_name = normalize_process_name(&live);
        if crate::platform::handle::verify_pid_safety_gate_ex(pid, &live_name, Some(&live)).is_err()
        {
            return Err("protected or critical process");
        }
    } else if !full_paths_match(path, &live) {
        return Err("image path mismatch");
    }
    if is_handle_critical(h) {
        return Err("critical process");
    }
    Ok(ft)
}
#[cfg(target_os = "windows")]
type Verified = (crate::platform::handle::SafeHandle, u64);
#[cfg(target_os = "windows")]
fn open_verified(
    pid: u32,
    expected_ct: Option<u64>,
    path: &str,
    action: &str,
) -> Result<Verified, ActionResult> {
    use crate::platform::handle::SafeHandle;
    let h = SafeHandle::open(SUSPEND_ACCESS, pid)
        .ok_or_else(|| ActionResult::failure(format!("{action} blocked: cannot open process")))?;
    let ct = passport(&h, expected_ct, path)
        .map_err(|r| ActionResult::failure(format!("{action} blocked: {r}")))?;
    Ok((h, ct))
}
/// Suspends a process only after the identity passport and blocklist pass. Idempotent per identity.
pub fn suspend_process_verified(
    pid: u32,
    _start: u64,
    creation_time: Option<u64>,
    path: &str,
    name: &str,
) -> ActionResult {
    if is_suspend_blocklisted(name, path, pid, std::process::id()) {
        return ActionResult::failure("Suspend blocked: protected or critical process");
    }
    #[cfg(target_os = "windows")]
    {
        let (h, ct) = match open_verified(pid, creation_time, path, "Suspend") {
            Ok(v) => v,
            Err(e) => return e,
        };
        if entry_present(&lock(), pid, ct) {
            return ActionResult::success(format!("Already suspended {name} (PID {pid})"));
        }
        #[allow(unsafe_code)]
        let status = unsafe { NtSuspendProcess(h.as_raw()) };
        if !nt_success(status) {
            return ActionResult::failure(format!("Suspend failed (NT status 0x{status:x})"));
        }
        let mut reg = lock();
        if !entry_present(&reg, pid, ct) {
            reg.push(SuspendedEntry { pid, creation_time: ct });
        }
        drop(reg);
        persist_registry();
        ActionResult::success(format!("Suspended {name} (PID {pid})"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (pid, creation_time, path, name);
        ActionResult::failure("Suspend unavailable on this platform")
    }
}
/// Resumes only a process previously suspended by PULSE, with identity re-check.
pub fn resume_process_verified(
    pid: u32,
    _start: u64,
    creation_time: Option<u64>,
    path: &str,
    name: &str,
) -> ActionResult {
    #[cfg(target_os = "windows")]
    {
        let (h, ct) = match open_verified(pid, creation_time, path, "Resume") {
            Ok(v) => v,
            Err(e) => return e,
        };
        if !is_process_suspended(pid, ct) {
            return ActionResult::failure("Resume blocked: not suspended by PULSE");
        }
        #[allow(unsafe_code)]
        let status = unsafe { NtResumeProcess(h.as_raw()) };
        if !nt_success(status) {
            return ActionResult::failure(format!("Resume failed (NT status 0x{status:x})"));
        }
        lock().retain(|e| !(e.pid == pid && e.creation_time == ct));
        persist_registry();
        ActionResult::success(format!("Resumed {name} (PID {pid})"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (pid, creation_time, path, name);
        ActionResult::failure("Resume unavailable on this platform")
    }
}
/// NT_SUCCESS is `status >= 0`; one policy for interactive actions and cleanup.
pub(crate) fn nt_success(status: i32) -> bool {
    status >= 0
}
/// A confirmed exit or a successful NT status drops the record.
pub(crate) fn should_remove_entry(st: Option<i32>, exited: bool) -> bool {
    exited || st.is_some_and(nt_success)
}
/// Pure per-entry decision: only confirmed exit or PID reuse drops a record.
pub(crate) fn resume_disposition(
    e: &SuspendedEntry,
    live: Option<u64>,
    st: Option<i32>,
    exited: bool,
) -> bool {
    if exited {
        return true;
    }
    match live {
        Some(ct) if matches_suspended_entry(e, e.pid, ct) => should_remove_entry(st, false),
        Some(_) => true,
        None => false,
    }
}
/// Probe: entry, live creation time, NtResumeProcess status, confirmed-exit flag.
pub(crate) type Probe = (SuspendedEntry, Option<u64>, Option<i32>, bool);
/// Applies probe outcomes to the registry; returns `(resumed, failed)` counts.
pub(crate) fn apply_results(r: &[Probe]) -> (usize, usize) {
    let removed: Vec<_> =
        r.iter().filter(|(e, live, st, ex)| resume_disposition(e, *live, *st, *ex)).collect();
    let resumed = removed.iter().filter(|(_, _, st, _)| st.is_some_and(nt_success)).count();
    lock().retain(|e| {
        !removed.iter().any(|(x, _, _, _)| x.pid == e.pid && x.creation_time == e.creation_time)
    });
    persist_registry();
    (resumed, r.len() - removed.len())
}
/// Best-effort resume of every frozen process; failed NtResumeProcess calls keep their entries.
#[allow(unsafe_code)]
pub fn resume_all_suspended() -> (usize, usize) {
    let entries: Vec<SuspendedEntry> = lock().clone();
    let mut results: Vec<Probe> = Vec::new();
    #[cfg(target_os = "windows")]
    {
        use crate::platform::handle::{query_process_creation_time, SafeHandle};
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_INVALID_PARAMETER};
        for e in &entries {
            let Some(h) = SafeHandle::open(SUSPEND_ACCESS, e.pid) else {
                let exited = unsafe { GetLastError() } == ERROR_INVALID_PARAMETER;
                results.push((e.clone(), None, None, exited));
                continue;
            };
            let Some(live) = query_process_creation_time(&h) else {
                let exited = unsafe { GetLastError() } == ERROR_INVALID_PARAMETER;
                results.push((e.clone(), None, None, exited));
                continue;
            };
            let st = if live == e.creation_time {
                #[allow(unsafe_code)]
                Some(unsafe { NtResumeProcess(h.as_raw()) })
            } else {
                None
            };
            results.push((e.clone(), Some(live), st, false));
        }
    }
    #[cfg(not(target_os = "windows"))]
    for e in &entries {
        results.push((e.clone(), None, None, false));
    }
    apply_results(&results)
}
/// Held for the application lifetime; resumes every frozen process on drop.
#[derive(Default)]
pub struct SuspendCleanupGuard;
impl Drop for SuspendCleanupGuard {
    fn drop(&mut self) {
        resume_all_suspended();
    }
}
