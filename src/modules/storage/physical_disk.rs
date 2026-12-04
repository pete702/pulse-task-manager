//! Physical disk mapping via Win32 IOCTLs (zero admin rights).
//! Maps volume mount point to STORAGE_DEVICE_NUMBER + DISK_PERFORMANCE.

#[cfg(target_os = "windows")]
use std::collections::HashMap;
#[cfg(target_os = "windows")]
use std::sync::{Mutex, OnceLock};

#[cfg(target_os = "windows")]
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
#[cfg(target_os = "windows")]
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetVolumeNameForVolumeMountPointW, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::IO::DeviceIoControl;

#[cfg(target_os = "windows")]
use crate::modules::storage::disk_perf::activity;
use crate::modules::storage::disk_perf::{DiskActivity, PerfSample};
pub use crate::modules::storage::disk_props::props_for_mount;

#[cfg(target_os = "windows")]
const IOCTL_STORAGE_GET_DEVICE_NUMBER: u32 = 0x002D1080;
#[cfg(target_os = "windows")]
const IOCTL_DISK_PERFORMANCE: u32 = 0x00070020;
#[cfg(target_os = "windows")]
const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;
#[cfg(target_os = "windows")]
const INVALID_HANDLE: HANDLE = -1isize as HANDLE;

#[cfg(target_os = "windows")]
#[repr(C)]
#[derive(Default)]
struct StorageDeviceNumber {
    device_type: u32,
    device_number: u32,
    partition_number: u32,
}

/// Classification of a mount string without touching the filesystem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountKind {
    /// A real drive root such as `C:\` or `D:`.
    DriveRoot(char),
    /// A volume mounted into a directory such as `C:\Mounts\Data`.
    FolderMount,
    /// A Win32 volume GUID path such as `\\?\Volume{...}\`.
    VolumeGuid,
    Other,
}

/// True when `path` looks like a `\\?\Volume{...}` identity.
pub fn is_volume_guid(path: &str) -> bool {
    let trimmed = path.trim_end_matches(['\\', '/']);
    if trimmed.len() < 12 {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("\\\\?\\volume{") && lower.ends_with('}') && trimmed.len() > 12
}

/// Distinguishes real drive roots from folder mounts and volume GUID paths.
pub fn classify_mount(mount: &str) -> MountKind {
    let bytes = mount.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        let letter = (bytes[0] as char).to_ascii_uppercase();
        let rest = &mount[2..];
        if rest.is_empty() || rest == "\\" || rest == "/" {
            return MountKind::DriveRoot(letter);
        }
        return MountKind::FolderMount;
    }
    if is_volume_guid(mount) {
        return MountKind::VolumeGuid;
    }
    MountKind::Other
}

/// Extracts a drive letter only for a real drive root like "C:\" or "C:".
/// A folder mount such as "C:\Mounts\Data" is not the C: drive.
pub fn drive_letter(mount: &str) -> Option<char> {
    match classify_mount(mount) {
        MountKind::DriveRoot(letter) => Some(letter),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
struct VolumeHandle(HANDLE);
#[cfg(target_os = "windows")]
impl Drop for VolumeHandle {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        if self.0 != 0 && self.0 != INVALID_HANDLE {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(any(target_os = "windows", test))]
pub fn is_handle_expired(age: std::time::Duration) -> bool {
    age >= std::time::Duration::from_secs(300)
}

#[cfg(target_os = "windows")]
struct CachedHandle {
    handle: VolumeHandle,
    last_used: std::time::Instant,
}

#[cfg(target_os = "windows")]
fn handle_cache() -> &'static Mutex<HashMap<String, CachedHandle>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CachedHandle>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn cached_volume(key: &str, open_path: &str) -> Option<isize> {
    {
        let mut cache = handle_cache().lock().unwrap_or_else(|e| e.into_inner());
        let expired = match cache.get(key) {
            Some(cached) => is_handle_expired(cached.last_used.elapsed()),
            None => false,
        };
        if expired {
            let _ = cache.remove(key);
        } else if let Some(cached) = cache.get_mut(key) {
            if !is_handle_expired(cached.last_used.elapsed()) {
                cached.last_used = std::time::Instant::now();
                return Some(cached.handle.0);
            }
        }
    }
    let volume = open_volume_path(open_path)?;
    let raw = volume.0;
    let mut cache = handle_cache().lock().unwrap_or_else(|e| e.into_inner());
    cache.retain(|_, cached| !is_handle_expired(cached.last_used.elapsed()));
    if cache.len() >= 32 && !cache.contains_key(key) {
        cache.clear();
    }
    let _ = cache.insert(
        key.to_owned(),
        CachedHandle { handle: volume, last_used: std::time::Instant::now() },
    );
    Some(raw)
}

#[cfg(target_os = "windows")]
pub(crate) fn evict_handle(key: &str) {
    let mut cache = handle_cache().lock().unwrap_or_else(|e| e.into_inner());
    let _ = cache.remove(key);
}

/// Resolves `mount` to its cache key plus a cached volume handle.
#[cfg(target_os = "windows")]
pub(crate) fn mount_handle(mount: &str) -> Option<(String, isize)> {
    let target = volume_target_for_mount(mount)?;
    let handle = cached_volume(&target.cache_key, &target.open_path)?;
    Some((target.cache_key, handle))
}

#[cfg(target_os = "windows")]
fn activity_cache() -> &'static Mutex<HashMap<String, PerfSample>> {
    static CACHE: OnceLock<Mutex<HashMap<String, PerfSample>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(target_os = "windows")]
pub fn clear_handle_cache() {
    let mut cache = handle_cache().lock().unwrap_or_else(|e| e.into_inner());
    cache.clear();
    let mut activity = activity_cache().lock().unwrap_or_else(|e| e.into_inner());
    activity.clear();
    crate::modules::storage::disk_props::clear_props_cache();
}

#[cfg(not(target_os = "windows"))]
pub fn clear_handle_cache() {
    crate::modules::storage::disk_props::clear_props_cache();
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn open_volume_path(path: &str) -> Option<VolumeHandle> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            0,
        )
    };
    if handle == 0 || handle == INVALID_HANDLE {
        None
    } else {
        Some(VolumeHandle(handle))
    }
}

/// A resolved Windows volume identity: cache key plus the path used to open it.
#[cfg(target_os = "windows")]
struct VolumeTarget {
    cache_key: String,
    open_path: String,
}

#[cfg(target_os = "windows")]
fn with_trailing_backslash(path: &str) -> String {
    if path.ends_with('\\') {
        path.to_owned()
    } else {
        format!("{path}\\")
    }
}

/// `CreateFileW` rejects a trailing backslash on a volume GUID path (error 3),
/// while `GetVolumeNameForVolumeMountPointW` returns exactly that form. Strip it
/// only for the open path; the trailing-slash identity stays the cache key.
#[cfg(any(target_os = "windows", test))]
fn volume_open_path(identity: &str) -> String {
    identity.trim_end_matches('\\').to_owned()
}

/// Resolves a mount point to its `\\?\Volume{...}` identity via Win32.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn volume_guid_for_mount_point(mount: &str) -> Option<String> {
    let path = with_trailing_backslash(mount);
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut buffer = [0u16; 512];
    let ok = unsafe {
        GetVolumeNameForVolumeMountPointW(wide.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32)
    };
    if ok == 0 {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let guid = String::from_utf16_lossy(&buffer[..len]);
    (!guid.is_empty()).then_some(guid)
}

/// Resolves any supported mount string to a volume identity and open path.
#[cfg(target_os = "windows")]
fn volume_target_for_mount(mount: &str) -> Option<VolumeTarget> {
    match classify_mount(mount) {
        MountKind::DriveRoot(_) | MountKind::FolderMount => {
            let guid = volume_guid_for_mount_point(mount)?;
            let open_path = volume_open_path(&guid);
            Some(VolumeTarget { cache_key: guid, open_path })
        }
        MountKind::VolumeGuid => {
            Some(VolumeTarget { cache_key: mount.to_owned(), open_path: volume_open_path(mount) })
        }
        MountKind::Other => None,
    }
}

/// Returns (physical_disk, partition) for a mount point, or None on failure.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn physical_disk_for_mount(mount: &str) -> Option<(u32, u32)> {
    let target = volume_target_for_mount(mount)?;
    let handle = cached_volume(&target.cache_key, &target.open_path)? as HANDLE;
    let mut out = StorageDeviceNumber::default();
    let mut returned: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_GET_DEVICE_NUMBER,
            std::ptr::null(),
            0,
            &mut out as *mut _ as *mut _,
            std::mem::size_of::<StorageDeviceNumber>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || returned < 12 {
        let mut buf = [0u8; 32];
        let mut returned2: u32 = 0;
        let ok2 = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
                std::ptr::null(),
                0,
                buf.as_mut_ptr() as *mut _,
                buf.len() as u32,
                &mut returned2,
                std::ptr::null_mut(),
            )
        };
        if ok2 != 0 && returned2 >= 12 {
            let num_extents = u32::from_ne_bytes(buf[0..4].try_into().unwrap_or([0; 4]));
            let disk_num = u32::from_ne_bytes(buf[8..12].try_into().unwrap_or([0; 4]));
            if num_extents >= 1 {
                return Some((disk_num, 0));
            }
        }
        evict_handle(&target.cache_key);
        return None;
    }
    Some((out.device_number, out.partition_number))
}

/// Returns (bytes_read, bytes_written) counters from DISK_PERFORMANCE, if any.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn perf_counters_for_mount(mount: &str) -> Option<(i64, i64)> {
    let target = volume_target_for_mount(mount)?;
    let handle = cached_volume(&target.cache_key, &target.open_path)? as HANDLE;
    let mut buf = [0u8; 128];
    let mut returned: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_DISK_PERFORMANCE,
            std::ptr::null(),
            0,
            buf.as_mut_ptr() as *mut _,
            buf.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || returned < 48 {
        evict_handle(&target.cache_key);
        return None;
    }
    let read = i64::from_ne_bytes(buf[0..8].try_into().ok()?);
    let written = i64::from_ne_bytes(buf[8..16].try_into().ok()?);
    Some((read, written))
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn read_perf_sample(handle: HANDLE) -> Option<PerfSample> {
    let mut buf = [0u8; 128];
    let mut returned: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_DISK_PERFORMANCE,
            std::ptr::null(),
            0,
            buf.as_mut_ptr() as *mut _,
            buf.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || returned < 64 {
        return None;
    }
    Some(PerfSample {
        bytes_read: i64::from_ne_bytes(buf[0..8].try_into().ok()?),
        bytes_written: i64::from_ne_bytes(buf[8..16].try_into().ok()?),
        read_time_100ns: i64::from_ne_bytes(buf[16..24].try_into().ok()?),
        write_time_100ns: i64::from_ne_bytes(buf[24..32].try_into().ok()?),
        idle_time_100ns: i64::from_ne_bytes(buf[32..40].try_into().ok()?),
        read_count: u32::from_ne_bytes(buf[40..44].try_into().ok()?),
        write_count: u32::from_ne_bytes(buf[44..48].try_into().ok()?),
        query_time_100ns: i64::from_ne_bytes(buf[56..64].try_into().ok()?),
    })
}

/// Returns one full `DISK_PERFORMANCE` sample for a mount, or None on failure.
#[cfg(target_os = "windows")]
pub fn perf_sample_for_mount(mount: &str) -> Option<PerfSample> {
    let (key, handle) = mount_handle(mount)?;
    let sample = read_perf_sample(handle as HANDLE);
    if sample.is_none() {
        evict_handle(&key);
    }
    sample
}

/// Computes active % and latency from the previous sample for this volume.
/// The first sample only seeds the baseline; a reset also re-seeds it.
#[cfg(target_os = "windows")]
pub fn activity_for_mount(mount: &str) -> Option<DiskActivity> {
    let (key, _handle) = mount_handle(mount)?;
    let sample = perf_sample_for_mount(mount)?;
    let mut cache = activity_cache().lock().unwrap_or_else(|e| e.into_inner());
    let previous = cache.get(&key).copied();
    if cache.len() >= 32 && !cache.contains_key(&key) {
        cache.clear();
    }
    let result = previous.and_then(|prev| activity(&prev, &sample));
    let _ = cache.insert(key, sample);
    result
}

#[cfg(not(target_os = "windows"))]
pub fn physical_disk_for_mount(_mount: &str) -> Option<(u32, u32)> {
    None
}
#[cfg(not(target_os = "windows"))]
pub fn perf_counters_for_mount(_mount: &str) -> Option<(i64, i64)> {
    None
}
#[cfg(not(target_os = "windows"))]
pub fn perf_sample_for_mount(_mount: &str) -> Option<PerfSample> {
    None
}
#[cfg(not(target_os = "windows"))]
pub fn activity_for_mount(mount: &str) -> Option<DiskActivity> {
    // No sample source off Windows; keep the same call path as the real build.
    perf_sample_for_mount(mount).map(|_| DiskActivity::default())
}

#[cfg(test)]
#[path = "physical_disk_tests.rs"]
mod tests;
