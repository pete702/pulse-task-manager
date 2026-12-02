//! Process actions for the CPU table context menu.
//! Provides EcoQoS, working-set trim, file location, and verified termination.
#[cfg(any(target_os = "windows", test))]
use super::eco_priority::IDLE_CLASS;
#[cfg(target_os = "windows")]
use super::eco_priority::{disable_priority_target, eco_key, enable_priority_target};
#[cfg(target_os = "windows")]
use crate::platform::actions::open_process_file_location as open_path;
use crate::platform::actions::terminate_process_group;
use crate::platform::handle::verify_pid_safety_gate;
#[cfg(target_os = "windows")]
use crate::platform::handle::{
    is_handle_critical, query_process_image_path, verify_handle_identity, SafeHandle,
};
use crate::platform::target::ProcessTarget;
use crate::platform::trim::{trim_single_pid, TrimSkipReason};
use std::collections::{HashMap, VecDeque};
#[cfg(target_os = "windows")]
use std::path::Path;
use std::sync::{Mutex, OnceLock};
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::Threading::{
    GetPriorityClass, GetProcessInformation, ProcessPowerThrottling, SetPriorityClass,
    SetProcessInformation, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
};
type EcoMap = (HashMap<(u32, u64), Option<bool>>, VecDeque<(u32, u64)>);
pub(crate) static PENDING_ECO: OnceLock<Mutex<EcoMap>> = OnceLock::new();
#[cfg(any(target_os = "windows", test))]
type PrioMap = (HashMap<(u32, u64), u32>, VecDeque<(u32, u64)>);
#[cfg(any(target_os = "windows", test))]
pub(crate) static ORIG_PRIORITY: OnceLock<Mutex<PrioMap>> = OnceLock::new();

pub fn is_system_process(name: &str) -> bool {
    verify_pid_safety_gate(u32::MAX, name).is_err()
}
pub(crate) fn pending_insert(key: (u32, u64), val: Option<bool>) {
    let slot = PENDING_ECO.get_or_init(|| Mutex::new((HashMap::new(), VecDeque::new())));
    let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
    let (map, order) = &mut *g;
    crate::util::insert_capped_fifo(map, order, 512, key, val);
}

/// Atomically drains pending EcoQoS overrides written by the menu worker.
/// The CPU collector applies them before probing so its 300 s cache cannot
/// roll the table back to the previous state.
pub(crate) fn take_pending_eco() -> HashMap<(u32, u64), Option<bool>> {
    let Some(slot) = PENDING_ECO.get() else { return HashMap::new() };
    let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
    let map = std::mem::take(&mut g.0);
    g.1.clear();
    map
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn resolve_restore_priority(key: (u32, u64)) -> Result<u32, String> {
    let slot = ORIG_PRIORITY.get_or_init(|| Mutex::new((HashMap::new(), VecDeque::new())));
    let g = slot.lock().unwrap_or_else(|e| e.into_inner());
    g.0.get(&key).copied().ok_or_else(|| "No saved priority class for this process".to_string())
}
/// An already-idle target must be remembered on first enable, but a repeat enable
/// (PULSE's own IDLE) must never overwrite the saved normal class.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn should_store_priority(orig: u32, has_entry: bool) -> bool {
    !has_entry || orig != IDLE_CLASS
}

pub(crate) fn target_for(
    pid: u32,
    name: &str,
    ct: Option<u64>,
    exe: Option<String>,
) -> Option<ProcessTarget> {
    #[cfg(target_os = "windows")]
    ct?;
    Some(ProcessTarget { pid, creation_time: ct, name: name.to_string(), exe_path: exe })
}
#[cfg(any(target_os = "windows", test))]
pub(crate) fn build_throttling_masks(enable: bool) -> (u32, u32) {
    #[cfg(target_os = "windows")]
    let c = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
    #[cfg(not(target_os = "windows"))]
    let c = 1u32;
    (c, if enable { c } else { 0 })
}
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn set_process_eco_qos(
    pid: u32,
    name: &str,
    creation_time: Option<u64>,
    exe_path: Option<String>,
    enable: bool,
) -> Result<(), String> {
    if is_system_process(name) {
        return Err("System process is protected".to_string());
    }
    verify_pid_safety_gate(pid, name).map_err(str::to_string)?;
    let ct = creation_time.ok_or_else(|| "Cannot read process creation time".to_string())?;
    let handle = SafeHandle::open(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION, pid)
        .ok_or_else(|| "Access denied while opening process".to_string())?;
    let ep = exe_path.as_deref().filter(|s| !s.trim().is_empty());
    if is_handle_critical(&handle) || !verify_handle_identity(&handle, name, Some(ct), ep) {
        return Err("Process identity verification failed".to_string());
    }
    let orig_prio = unsafe { GetPriorityClass(handle.as_raw()) };
    if orig_prio == 0 {
        return Err("Failed to read process priority class".to_string());
    }
    let target_prio = if enable {
        enable_priority_target(orig_prio)
    } else {
        disable_priority_target(resolve_restore_priority((pid, ct)), orig_prio)
    };
    if let Some(priority) = target_prio {
        if unsafe { SetPriorityClass(handle.as_raw(), priority) } == 0 {
            return Err("Failed to update process priority class for EcoQoS".to_string());
        }
    }
    let (control_mask, state_mask) = build_throttling_masks(enable);
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: control_mask,
        StateMask: state_mask,
    };
    let info_ok = unsafe {
        SetProcessInformation(
            handle.as_raw(),
            ProcessPowerThrottling,
            &state as *const _ as *const _,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
    if info_ok == 0 {
        let _ = unsafe { SetPriorityClass(handle.as_raw(), orig_prio) };
        return Err("Windows rejected EcoQoS power throttling state".to_string());
    }
    if enable {
        // Always remember the exact class (even IDLE) on the first enable, so disable can
        // restore it verbatim -- but a repeat enable must not overwrite a saved normal class.
        let has_entry = resolve_restore_priority((pid, ct)).is_ok();
        if should_store_priority(orig_prio, has_entry) {
            let slot = ORIG_PRIORITY.get_or_init(|| Mutex::new((HashMap::new(), VecDeque::new())));
            let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
            let (map, order) = &mut *g;
            crate::util::insert_capped_fifo(map, order, 512, (pid, ct), orig_prio);
        }
    } else if let Some(slot) = ORIG_PRIORITY.get() {
        let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
        let (map, order) = &mut *g;
        crate::util::remove_capped_fifo(map, order, &(pid, ct));
    }
    pending_insert(eco_key(pid, ct), Some(enable));
    Ok(())
}
#[cfg(not(target_os = "windows"))]
pub fn set_process_eco_qos(
    _: u32,
    _: &str,
    _: Option<u64>,
    _: Option<String>,
    _: bool,
) -> Result<(), String> {
    Err("EcoQoS requires Windows".to_string())
}
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn is_process_eco_qos(pid: u32) -> Option<bool> {
    if pid == 0 || pid == 4 {
        return Some(false);
    }
    let handle = SafeHandle::open(PROCESS_QUERY_LIMITED_INFORMATION, pid)?;
    if unsafe { GetPriorityClass(handle.as_raw()) } == 0 {
        return None;
    }
    let mut state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: 0,
        StateMask: 0,
    };
    let ok = unsafe {
        GetProcessInformation(
            handle.as_raw(),
            ProcessPowerThrottling,
            &mut state as *mut _ as *mut _,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
    (ok != 0).then_some(
        (state.ControlMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED) != 0
            && (state.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED) != 0,
    )
}
#[cfg(not(target_os = "windows"))]
pub fn is_process_eco_qos(_pid: u32) -> Option<bool> {
    None
}
pub fn trim_process_working_set(
    pid: u32,
    name: &str,
    ct: Option<u64>,
    exe: Option<String>,
) -> Result<(), String> {
    if is_system_process(name) {
        return Err("System process is protected".to_string());
    }
    let target = target_for(pid, name, ct, exe)
        .ok_or_else(|| "Cannot read process creation time".to_string())?;
    trim_single_pid(&target).map(|_| ()).map_err(|r| match r {
        TrimSkipReason::Protected => "Protected process".to_string(),
        TrimSkipReason::AccessDenied => "Access denied".to_string(),
        #[cfg(target_os = "windows")]
        TrimSkipReason::NotFoundOrMismatch => "Process identity mismatch or exited".to_string(),
        #[cfg(target_os = "windows")]
        TrimSkipReason::Other => "Trim failed".to_string(),
    })
}
pub fn open_process_file_location(
    pid: u32,
    name: &str,
    creation_time: Option<u64>,
    exe_path: Option<&str>,
) -> Result<(), String> {
    if is_system_process(name) {
        return Err("System process is protected".to_string());
    }
    if verify_pid_safety_gate(pid, name).is_err() {
        return Err("Process is protected by safety gate".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let ct = creation_time.ok_or_else(|| "Cannot read process creation time".to_string())?;
        if ct == 0 {
            return Err("Cannot read process creation time".to_string());
        }
        let handle = SafeHandle::open_process(pid)
            .ok_or_else(|| "Access denied while opening process".to_string())?;
        let ep = exe_path.filter(|s| !s.trim().is_empty());
        if is_handle_critical(&handle) || !verify_handle_identity(&handle, name, Some(ct), ep) {
            return Err("Blocked by process identity or safety check".to_string());
        }
        let live_path = query_process_image_path(&handle);
        let path = ep
            .map(str::to_owned)
            .or(live_path)
            .ok_or_else(|| "Cannot resolve executable path".to_string())?;
        open_path(Path::new(&path))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (creation_time, exe_path);
        Err("Open file location requires Windows".to_string())
    }
}
pub fn terminate_process(
    pid: u32,
    name: &str,
    ct: Option<u64>,
    exe: Option<String>,
) -> Result<(), String> {
    if is_system_process(name) {
        return Err("System process is protected".to_string());
    }
    let target = target_for(pid, name, ct, exe)
        .ok_or_else(|| "Cannot read process creation time".to_string())?;
    let report = terminate_process_group(&[target]);
    if report.succeeded == 0 {
        Err(report.format_status())
    } else {
        Ok(())
    }
}

#[cfg(test)]
#[path = "qos_tests.rs"]
mod tests;
