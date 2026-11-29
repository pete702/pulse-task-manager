//! Read-only Restart Manager file-lock discovery for dropped paths.
use std::path::PathBuf;

pub const MAX_LOCK_FILES: usize = 64;
#[cfg(any(target_os = "windows", test))]
const CCH_RM_SESSION_KEY: usize = 32;
#[cfg(any(target_os = "windows", test))]
pub(crate) const RM_SESSION_KEY_CAP: usize = CCH_RM_SESSION_KEY + 1;
#[cfg(target_os = "windows")]
const ERROR_MORE_DATA: u32 = 234;
const CWD_NOTE: &str = "Note: Restart Manager detects open file/DLL handles; folder cwd locks held by a shell are not reported by RM.";

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
#[link(name = "rstrtmgr")]
extern "system" {
    fn RmStartSession(session: *mut u32, flags: u32, key: *mut u16) -> u32;
    fn RmRegisterResources(
        session: u32,
        n_files: u32,
        files: *const *const u16,
        n_apps: u32,
        apps: *const RmUniqueProcess,
        n_services: u32,
        services: *const *const u16,
    ) -> u32;
    fn RmGetList(
        session: u32,
        needed: *mut u32,
        count: *mut u32,
        info: *mut RmProcessInfo,
        reboot_reasons: *mut u32,
    ) -> u32;
    fn RmEndSession(session: u32) -> u32;
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct RmUniqueProcess {
    pid: u32,
    start_time: windows_sys::Win32::Foundation::FILETIME,
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct RmProcessInfo {
    process: RmUniqueProcess,
    app_name: [u16; 256],
    service_name: [u16; 64],
    app_type: i32,
    app_status: u32,
    session_id: u32,
    restartable: i32,
}

/// Result of a lock query: locking process identities and a human-readable summary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileLockReport {
    pub holders: Vec<(u32, String)>,
    pub summary: String,
    /// True when the Restart Manager query itself failed (not an empty lock result).
    pub error: bool,
    /// True when more than 64 paths or 64 holders had to be clipped.
    pub truncated: bool,
}

impl FileLockReport {
    /// A successful, complete query result (tests and simple callers).
    #[cfg(test)]
    pub fn new(holders: Vec<(u32, String)>, had_directory: bool) -> Self {
        Self::with_flags(holders, had_directory, false, false)
    }

    /// Full constructor: `error` marks a failed RM query, `truncated` a clipped result.
    pub fn with_flags(
        holders: Vec<(u32, String)>,
        had_directory: bool,
        error: bool,
        truncated: bool,
    ) -> Self {
        let mut summary = if error {
            format!("Lock query failed (Restart Manager error). {CWD_NOTE}")
        } else {
            format_summary(&holders, had_directory)
        };
        if truncated && !error {
            summary.push_str(&format!(" [truncated at {MAX_LOCK_FILES} files/holders]"));
        }
        Self { holders, summary, error, truncated }
    }
}

/// Pure summary formatter; includes the cwd caveat for folders or empty results.
pub fn format_summary(holders: &[(u32, String)], had_directory: bool) -> String {
    if holders.is_empty() {
        return format!("No file lock holders detected. {CWD_NOTE}");
    }
    let mut text = format!("File locks held by {} process(es): ", holders.len());
    for (idx, (pid, name)) in holders.iter().enumerate() {
        if idx > 0 {
            text.push_str(", ");
        }
        text.push_str(&format!("{name} (PID {pid})"));
    }
    if had_directory {
        text.push(' ');
        text.push_str(CWD_NOTE);
    }
    text
}

/// Pure cap helper so capping can be tested without filesystem access.
pub fn cap_paths(paths: Vec<PathBuf>, cap: usize) -> Vec<PathBuf> {
    paths.into_iter().take(cap).collect()
}

/// Expands dropped files and directories into at most 64 concrete file paths.
/// The flag is true when a directory or drop list had to be clipped.
pub fn collect_lock_files(dropped: &[PathBuf]) -> (Vec<PathBuf>, bool) {
    let mut out = Vec::new();
    let mut clipped = false;
    for path in dropped {
        if out.len() >= MAX_LOCK_FILES {
            clipped = true;
            break;
        }
        if path.is_dir() {
            if let Ok(entries) = std::fs::read_dir(path) {
                for entry in entries.flatten() {
                    if out.len() >= MAX_LOCK_FILES {
                        clipped = true;
                        break;
                    }
                    let child = entry.path();
                    if child.is_file() {
                        out.push(child);
                    }
                }
            }
        } else if path.is_file() {
            out.push(path.clone());
        }
    }
    (cap_paths(out, MAX_LOCK_FILES), clipped)
}

/// Queries read-only lock holders for dropped paths; never mutates the processes.
#[allow(unsafe_code)]
pub fn find_file_locks(dropped_paths: &[PathBuf]) -> FileLockReport {
    let had_directory = dropped_paths.iter().any(|p| p.is_dir());
    let (files, clipped) = collect_lock_files(dropped_paths);
    #[cfg(target_os = "windows")]
    {
        if files.is_empty() {
            FileLockReport::with_flags(Vec::new(), had_directory, false, clipped)
        } else {
            unsafe { windows_find_locks(&files, had_directory, clipped) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = files;
        FileLockReport::with_flags(Vec::new(), had_directory, false, clipped)
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
unsafe fn windows_find_locks(
    files: &[PathBuf],
    had_directory: bool,
    clipped: bool,
) -> FileLockReport {
    use std::os::windows::ffi::OsStrExt;
    let failed = |truncated| FileLockReport::with_flags(Vec::new(), had_directory, true, truncated);
    let mut session = 0u32;
    let mut key = [0u16; RM_SESSION_KEY_CAP];
    if RmStartSession(&mut session, 0, key.as_mut_ptr()) != 0 {
        return failed(clipped);
    }
    struct SessionGuard(u32);
    impl Drop for SessionGuard {
        fn drop(&mut self) {
            unsafe {
                RmEndSession(self.0);
            }
        }
    }
    let _guard = SessionGuard(session);

    let wide: Vec<Vec<u16>> = files
        .iter()
        .map(|p| p.as_os_str().encode_wide().chain(std::iter::once(0)).collect())
        .collect();
    let ptrs: Vec<*const u16> = wide.iter().map(|v| v.as_ptr()).collect();
    if RmRegisterResources(
        session,
        ptrs.len() as u32,
        ptrs.as_ptr(),
        0,
        std::ptr::null(),
        0,
        std::ptr::null(),
    ) != 0
    {
        return failed(clipped);
    }

    let mut needed = 0u32;
    let mut count = 0u32;
    let mut reasons = 0u32;
    let rc = RmGetList(session, &mut needed, &mut count, std::ptr::null_mut(), &mut reasons);
    if rc != 0 && rc != ERROR_MORE_DATA {
        return failed(clipped);
    }
    if needed == 0 {
        // A genuine "nothing holds these files" answer, not an RM failure.
        return FileLockReport::with_flags(Vec::new(), had_directory, false, clipped);
    }
    let capacity = needed.min(MAX_LOCK_FILES as u32) as usize;
    let mut truncated = clipped || needed as usize > capacity;
    let mut info: Vec<RmProcessInfo> = (0..capacity).map(|_| std::mem::zeroed()).collect();
    count = capacity as u32;
    let rc = RmGetList(session, &mut needed, &mut count, info.as_mut_ptr(), &mut reasons);
    if rc != 0 && rc != ERROR_MORE_DATA {
        return failed(truncated);
    }
    truncated |= rc == ERROR_MORE_DATA;
    let holders = info[..(count as usize).min(capacity)]
        .iter()
        .map(|entry| {
            let name = String::from_utf16_lossy(&entry.app_name).trim_end_matches('\0').to_owned();
            (entry.process.pid, name)
        })
        .collect();
    FileLockReport::with_flags(holders, had_directory, false, truncated)
}

#[cfg(test)]
#[path = "file_lock_tests.rs"]
mod tests;
