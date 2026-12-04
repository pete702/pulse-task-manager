//! Volume-to-physical-disk extents via `IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS`.
//! The pure parser is platform-independent and tested without any IOCTL.

#[cfg(target_os = "windows")]
use windows_sys::Win32::Foundation::{GetLastError, HANDLE};
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::IO::DeviceIoControl;

#[cfg(target_os = "windows")]
use crate::modules::storage::physical_disk::{evict_handle, mount_handle};

#[cfg(target_os = "windows")]
const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;
#[cfg(target_os = "windows")]
const ERROR_MORE_DATA: u32 = 234;
#[cfg(target_os = "windows")]
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
/// `VOLUME_DISK_EXTENTS`: u32 count + u32 padding, then 24-byte extents.
#[cfg(any(target_os = "windows", test))]
const HEADER_BYTES: usize = 8;
#[cfg(any(target_os = "windows", test))]
const EXTENT_BYTES: usize = 24;
#[cfg(target_os = "windows")]
const MAX_EXTENTS: usize = 64;

/// Parses a `VOLUME_DISK_EXTENTS` buffer into sorted, deduped disk numbers.
/// `returned` is the byte count reported by `DeviceIoControl`; a short read
/// clamps the extent count instead of panicking.
#[cfg(any(target_os = "windows", test))]
pub fn parse_disk_extents(buffer: &[u8], returned: u32) -> Vec<u32> {
    if returned < HEADER_BYTES as u32 {
        return Vec::new();
    }
    let usable = buffer.len().min(returned as usize);
    if usable < HEADER_BYTES {
        return Vec::new();
    }
    let count = u32::from_ne_bytes(buffer[0..4].try_into().unwrap_or([0; 4])) as usize;
    let fits = (usable - HEADER_BYTES) / EXTENT_BYTES;
    let extents = count.min(fits);
    let mut disks = Vec::with_capacity(extents);
    for i in 0..extents {
        // DISK_EXTENT.DiskNumber sits at extent offset +0.
        let at = HEADER_BYTES + i * EXTENT_BYTES;
        disks.push(u32::from_ne_bytes(buffer[at..at + 4].try_into().unwrap_or([0; 4])));
    }
    disks.sort_unstable();
    disks.dedup();
    disks
}

/// Returns every physical disk backing `mount`, or `None` when unmapped.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn physical_disks_for_mount(mount: &str) -> Option<Vec<u32>> {
    let (key, handle) = mount_handle(mount)?;
    let cap = HEADER_BYTES + EXTENT_BYTES * MAX_EXTENTS;
    let mut size = HEADER_BYTES + EXTENT_BYTES;
    for _attempt in 0..4 {
        let mut buf = vec![0u8; size];
        let mut returned: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                handle as HANDLE,
                IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
                std::ptr::null(),
                0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok != 0 {
            let disks = parse_disk_extents(&buf, returned);
            if !disks.is_empty() {
                return Some(disks);
            }
            break;
        }
        let error = unsafe { GetLastError() };
        if error != ERROR_MORE_DATA && error != ERROR_INSUFFICIENT_BUFFER {
            break;
        }
        let count = u32::from_ne_bytes(buf[0..4].try_into().unwrap_or([0; 4])) as usize;
        let by_count = if count > 0 { HEADER_BYTES + EXTENT_BYTES * count } else { 0 };
        let next = by_count.max(returned as usize).min(cap);
        if next <= size {
            break;
        }
        size = next;
    }
    evict_handle(&key);
    None
}

#[cfg(not(target_os = "windows"))]
pub fn physical_disks_for_mount(_mount: &str) -> Option<Vec<u32>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(indices: &[u32], count: u32) -> Vec<u8> {
        let slots = indices.len().max(1);
        let mut buf = vec![0u8; HEADER_BYTES + EXTENT_BYTES * slots];
        buf[0..4].copy_from_slice(&count.to_ne_bytes());
        for (i, disk) in indices.iter().enumerate() {
            let at = HEADER_BYTES + i * EXTENT_BYTES;
            buf[at..at + 4].copy_from_slice(&disk.to_ne_bytes());
        }
        buf
    }

    #[test]
    fn zero_extents_is_empty() {
        let buf = buffer(&[], 0);
        assert_eq!(parse_disk_extents(&buf, buf.len() as u32), Vec::<u32>::new());
    }

    #[test]
    fn one_extent_returns_its_disk() {
        let buf = buffer(&[5], 1);
        assert_eq!(parse_disk_extents(&buf, buf.len() as u32), vec![5]);
    }

    #[test]
    fn two_extents_return_both_disks() {
        let buf = buffer(&[0, 1], 2);
        assert_eq!(parse_disk_extents(&buf, buf.len() as u32), vec![0, 1]);
    }

    #[test]
    fn truncated_buffer_clamps_the_count() {
        let mut buf = buffer(&[0, 1], 2);
        buf.truncate(HEADER_BYTES + EXTENT_BYTES + 4);
        assert_eq!(
            parse_disk_extents(&buf, HEADER_BYTES as u32 + 2 * EXTENT_BYTES as u32),
            vec![0]
        );
    }

    #[test]
    fn short_returned_size_is_rejected() {
        let buf = buffer(&[0], 1);
        assert!(parse_disk_extents(&buf, 0).is_empty());
        assert!(parse_disk_extents(&buf, 7).is_empty());
        assert!(parse_disk_extents(&buf[..4], 8).is_empty());
    }

    #[test]
    fn duplicates_are_removed_and_disks_sorted() {
        let buf = buffer(&[1, 1, 0], 3);
        assert_eq!(parse_disk_extents(&buf, buf.len() as u32), vec![0, 1]);
    }
}
