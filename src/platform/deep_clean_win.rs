//! Windows implementation of the admin deep-clean host.
//!
//! All destructive calls stay behind the `DeepCleanHost` trait so tests never
//! purge a real standby list or file cache.

use std::ffi::c_void;

use windows_sys::Win32::Foundation::{GetLastError, SetLastError, HANDLE};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES,
    TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Memory::SetSystemFileCacheSize;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use super::deep_clean::{DeepCleanHost, MemoryMetrics};
use super::handle::SafeHandle;
use super::target::ProcessTarget;
use super::trim::{trim_processes_working_sets, ReclaimReport};
use super::win32_api::collect_windows_kernel_metrics;

const ERROR_NOT_ALL_ASSIGNED: u32 = 1300;
const SE_PROFILE_SINGLE_PROCESS: &str = "SeProfileSingleProcessPrivilege";
const SE_INCREASE_QUOTA: &str = "SeIncreaseQuotaPrivilege";
const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
const MEMORY_PURGE_STANDBY_LIST: u32 = 4;

#[link(name = "ntdll")]
extern "system" {
    fn NtSetSystemInformation(
        system_information_class: u32,
        system_information: *mut c_void,
        system_information_length: u32,
    ) -> i32;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[allow(unsafe_code)]
fn enable_one_privilege(token: &SafeHandle, name: &str) -> Result<(), String> {
    let name_wide = wide(name);
    let mut state: TOKEN_PRIVILEGES = unsafe { std::mem::zeroed() };
    state.PrivilegeCount = 1;
    state.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
    if unsafe {
        LookupPrivilegeValueW(std::ptr::null(), name_wide.as_ptr(), &mut state.Privileges[0].Luid)
    } == 0
    {
        let error = unsafe { GetLastError() };
        return Err(format!("{name} lookup failed (Win32 error {error})"));
    }

    unsafe { SetLastError(0) };
    let adjusted = unsafe {
        AdjustTokenPrivileges(
            token.as_raw(),
            0,
            &state,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    let error = unsafe { GetLastError() };
    if adjusted == 0 {
        return Err(format!("{name} could not be enabled (Win32 error {error})"));
    }
    if error == ERROR_NOT_ALL_ASSIGNED {
        return Err(format!(
            "{name} is not assigned to this process token (ERROR_NOT_ALL_ASSIGNED {error})"
        ));
    }
    Ok(())
}

#[allow(unsafe_code)]
fn enable_required_privileges(need_file_cache: bool) -> Result<(), String> {
    let mut raw_token: HANDLE = 0;
    let opened = unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut raw_token)
    };
    if opened == 0 {
        let error = unsafe { GetLastError() };
        return Err(format!("OpenProcessToken failed (Win32 error {error})"));
    }
    let Some(token) = SafeHandle::from_raw(raw_token) else {
        return Err("OpenProcessToken returned an invalid handle".to_owned());
    };
    enable_one_privilege(&token, SE_PROFILE_SINGLE_PROCESS)?;
    if need_file_cache {
        enable_one_privilege(&token, SE_INCREASE_QUOTA)?;
    }
    Ok(())
}

#[allow(unsafe_code)]
fn flush_file_cache() -> Result<(), String> {
    if unsafe { SetSystemFileCacheSize(usize::MAX, usize::MAX, 0) } == 0 {
        let error = unsafe { GetLastError() };
        return Err(format!("SetSystemFileCacheSize failed (Win32 error {error})"));
    }
    Ok(())
}

#[allow(unsafe_code)]
fn purge_standby() -> Result<(), String> {
    let mut command = MEMORY_PURGE_STANDBY_LIST;
    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_MEMORY_LIST_INFORMATION,
            &mut command as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
    if status < 0 {
        return Err(format!(
            "NtSetSystemInformation(SystemMemoryListInformation=80) failed (NTSTATUS 0x{:08x})",
            status as u32
        ));
    }
    Ok(())
}

fn measure() -> MemoryMetrics {
    let kernel = collect_windows_kernel_metrics();
    if !kernel.is_valid {
        return MemoryMetrics::default();
    }
    let in_use_bytes = (kernel.physical_total_bytes > 0)
        .then_some(kernel.physical_total_bytes.saturating_sub(kernel.physical_available_bytes));
    MemoryMetrics {
        in_use_bytes,
        available_bytes: (kernel.physical_total_bytes > 0)
            .then_some(kernel.physical_available_bytes),
        os_cache_bytes: Some(kernel.system_cache_bytes),
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RealDeepCleanHost;

impl DeepCleanHost for RealDeepCleanHost {
    fn enable_privileges(&self, need_file_cache: bool) -> Result<(), String> {
        enable_required_privileges(need_file_cache)
    }
    fn trim_working_sets(&self, targets: &[ProcessTarget]) -> ReclaimReport {
        trim_processes_working_sets(targets)
    }
    fn flush_file_cache(&self) -> Result<(), String> {
        flush_file_cache()
    }
    fn purge_standby_list(&self) -> Result<(), String> {
        purge_standby()
    }
    fn measure(&self) -> MemoryMetrics {
        measure()
    }
}
