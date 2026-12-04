//! Physical disk bus type and model via `IOCTL_STORAGE_QUERY_PROPERTY`.
//! The pure helpers are platform-independent and tested without any IOCTL.

use std::sync::Arc;

#[cfg(any(target_os = "windows", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BusKind {
    Nvme,
    Sata,
    Usb,
    Virtual,
    Other,
}

/// Maps `STORAGE_DEVICE_DESCRIPTOR.BusType` to a display class.
#[cfg(any(target_os = "windows", test))]
pub fn bus_kind(code: u32) -> BusKind {
    match code {
        0x11 => BusKind::Nvme,
        0x03 | 0x0B => BusKind::Sata,
        0x07 => BusKind::Usb,
        0x0E..=0x10 => BusKind::Virtual,
        _ => BusKind::Other,
    }
}

/// Human label for a bus. `None` means the disk cannot be classified, not "other".
#[cfg(any(target_os = "windows", test))]
pub fn media_label(bus: BusKind, seek_penalty: Option<bool>) -> Option<&'static str> {
    match bus {
        BusKind::Nvme => Some("NVMe"),
        BusKind::Sata => Some(match seek_penalty {
            Some(true) => "SATA HDD",
            Some(false) => "SATA SSD",
            None => "SATA",
        }),
        BusKind::Usb => Some(match seek_penalty {
            Some(true) => "USB HDD",
            Some(false) => "USB SSD",
            None => "USB",
        }),
        BusKind::Virtual => Some("VIRT"),
        BusKind::Other => None,
    }
}

/// Reads a NUL-terminated ASCII string at `offset`; empty or invalid -> `None`.
#[cfg(any(target_os = "windows", test))]
pub fn parse_cstr(buffer: &[u8], offset: u32) -> Option<String> {
    if offset == 0 {
        return None;
    }
    let start = offset as usize;
    if start >= buffer.len() {
        return None;
    }
    let tail = &buffer[start..];
    let end = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
    let text: String = tail[..end].iter().copied().filter(u8::is_ascii).map(char::from).collect();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.chars().take(64).collect())
}

/// Joins the vendor and product strings, collapsing a product that already
/// repeats the vendor.
#[cfg(any(target_os = "windows", test))]
pub fn model_from_offsets(
    buffer: &[u8],
    vendor_offset: u32,
    product_offset: u32,
) -> Option<String> {
    let vendor = parse_cstr(buffer, vendor_offset);
    let product = parse_cstr(buffer, product_offset);
    match (vendor, product) {
        (Some(v), Some(p)) => {
            if p.to_ascii_lowercase().contains(&v.to_ascii_lowercase()) {
                Some(p)
            } else {
                Some(format!("{v} {p}"))
            }
        }
        (Some(v), None) => Some(v),
        (None, Some(p)) => Some(p),
        (None, None) => None,
    }
}

/// Bus label plus model string for one physical disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskProps {
    pub bus: Option<Arc<str>>,
    pub model: Option<Arc<str>>,
}

/// Merges per-disk props for a spanned volume. Every member must be known;
/// known labels that differ become `MIXED`, unknown labels stay `None` (`--`).
pub fn merge_span_props(items: &[Option<DiskProps>]) -> Option<DiskProps> {
    let props: Vec<&DiskProps> =
        items.iter().map(|item| item.as_ref()).collect::<Option<Vec<_>>>()?;
    if props.is_empty() {
        return None;
    }
    Some(DiskProps {
        bus: merge_label(props.iter().map(|p| p.bus.as_deref())),
        model: merge_label(props.iter().map(|p| p.model.as_deref())),
    })
}

fn merge_label<'a>(values: impl Iterator<Item = Option<&'a str>>) -> Option<Arc<str>> {
    let mut known: Option<&'a str> = None;
    let mut unknown = false;
    let mut mixed = false;
    for value in values {
        match value {
            None => unknown = true,
            Some(text) => match known {
                None => known = Some(text),
                Some(prev) if prev == text => {}
                Some(_) => mixed = true,
            },
        }
    }
    if unknown {
        return None;
    }
    if mixed {
        return Some(Arc::from("MIXED"));
    }
    known.map(Arc::from)
}

#[cfg(target_os = "windows")]
pub use windows_impl::clear_props_cache;
#[cfg(target_os = "windows")]
pub use windows_impl::props_for_mount;
#[cfg(target_os = "windows")]
pub use windows_impl::props_for_physical_disk;

#[cfg(not(target_os = "windows"))]
pub fn props_for_mount(_mount: &str) -> Option<DiskProps> {
    None
}

#[cfg(not(target_os = "windows"))]
pub fn props_for_physical_disk(_index: u32) -> Option<DiskProps> {
    None
}

#[cfg(not(target_os = "windows"))]
pub fn clear_props_cache() {}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::{bus_kind, media_label, model_from_offsets, DiskProps};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
    const STORAGE_DEVICE_PROPERTY: u32 = 0;
    const STORAGE_DEVICE_SEEK_PENALTY_PROPERTY: u32 = 7;
    const PROPERTY_STANDARD_QUERY: u32 = 0;
    const MAX_CACHE: usize = 32;
    const INVALID_HANDLE: HANDLE = -1isize as HANDLE;

    #[repr(C)]
    struct StoragePropertyQuery {
        property_id: u32,
        query_type: u32,
        additional: [u8; 1],
    }

    /// Cached per volume GUID: props never change for a device.
    fn props_cache() -> &'static Mutex<HashMap<String, Option<DiskProps>>> {
        static CACHE: OnceLock<Mutex<HashMap<String, Option<DiskProps>>>> = OnceLock::new();
        CACHE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub fn clear_props_cache() {
        let mut cache = props_cache().lock().unwrap_or_else(|e| e.into_inner());
        cache.clear();
    }

    #[allow(unsafe_code)]
    fn query_property(handle: isize, property_id: u32, out: &mut [u8]) -> Option<u32> {
        let query = StoragePropertyQuery {
            property_id,
            query_type: PROPERTY_STANDARD_QUERY,
            additional: [0],
        };
        let mut returned: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_STORAGE_QUERY_PROPERTY,
                &query as *const _ as *const _,
                std::mem::size_of::<StoragePropertyQuery>() as u32,
                out.as_mut_ptr() as *mut _,
                out.len() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then_some(returned)
    }

    fn read_props(handle: isize) -> Option<DiskProps> {
        let mut device = [0u8; 1024];
        let device_len = query_property(handle, STORAGE_DEVICE_PROPERTY, &mut device)?;
        if device_len < 36 {
            return None;
        }
        let vendor_offset = u32::from_ne_bytes(device[12..16].try_into().ok()?);
        let product_offset = u32::from_ne_bytes(device[16..20].try_into().ok()?);
        let bus_type = u32::from_ne_bytes(device[28..32].try_into().ok()?);
        let mut seek = [0u8; 32];
        let seek_penalty = query_property(handle, STORAGE_DEVICE_SEEK_PENALTY_PROPERTY, &mut seek)
            .filter(|&len| len >= 9)
            .map(|_| seek[8] != 0);
        let bus = media_label(bus_kind(bus_type), seek_penalty).map(Arc::from);
        let model = model_from_offsets(&device, vendor_offset, product_offset).map(Arc::from);
        Some(DiskProps { bus, model })
    }

    /// Returns bus/model for `mount`, cached for the process lifetime.
    pub fn props_for_mount(mount: &str) -> Option<DiskProps> {
        let (key, handle) = crate::modules::storage::physical_disk::mount_handle(mount)?;
        {
            let cache = props_cache().lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = cache.get(&key) {
                return cached.clone();
            }
        }
        let props = read_props(handle);
        if props.is_none() {
            crate::modules::storage::physical_disk::evict_handle(&key);
        }
        let mut cache = props_cache().lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() >= MAX_CACHE && !cache.contains_key(&key) {
            cache.clear();
        }
        // A transient IOCTL failure must be retried, not cached as permanent "--".
        if props.is_some() {
            let _ = cache.insert(key, props.clone());
        }
        props
    }

    /// Owns a raw `\\.\PhysicalDriveN` handle and closes it on drop.
    struct DriveHandle(HANDLE);

    impl Drop for DriveHandle {
        #[allow(unsafe_code)]
        fn drop(&mut self) {
            if self.0 != 0 && self.0 != INVALID_HANDLE {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    /// Opens a physical drive with zero access, matching `open_volume_path`.
    #[allow(unsafe_code)]
    fn open_physical_drive(index: u32) -> Option<DriveHandle> {
        let path = format!("\\\\.\\PhysicalDrive{index}");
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
            Some(DriveHandle(handle))
        }
    }

    /// Returns bus/model for `\\.\PhysicalDrive{index}`, cached per index.
    pub fn props_for_physical_disk(index: u32) -> Option<DiskProps> {
        let key = format!("disk:{index}");
        {
            let cache = props_cache().lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = cache.get(&key) {
                return cached.clone();
            }
        }
        let handle = open_physical_drive(index)?;
        let props = read_props(handle.0);
        let mut cache = props_cache().lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() >= MAX_CACHE && !cache.contains_key(&key) {
            cache.clear();
        }
        if props.is_some() {
            let _ = cache.insert(key, props.clone());
        }
        props
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bus_codes_classify_as_expected() {
        assert_eq!(bus_kind(0x11), BusKind::Nvme);
        assert_eq!(bus_kind(0x03), BusKind::Sata);
        assert_eq!(bus_kind(0x0B), BusKind::Sata);
        assert_eq!(bus_kind(0x07), BusKind::Usb);
        assert_eq!(bus_kind(0x0E), BusKind::Virtual);
        assert_eq!(bus_kind(0x0F), BusKind::Virtual);
        assert_eq!(bus_kind(0x10), BusKind::Virtual);
        assert_eq!(bus_kind(0x00), BusKind::Other);
        assert_eq!(bus_kind(0x99), BusKind::Other);
    }

    #[test]
    fn media_labels_respect_seek_penalty() {
        assert_eq!(media_label(BusKind::Nvme, None), Some("NVMe"));
        assert_eq!(media_label(BusKind::Sata, Some(true)), Some("SATA HDD"));
        assert_eq!(media_label(BusKind::Sata, Some(false)), Some("SATA SSD"));
        assert_eq!(media_label(BusKind::Sata, None), Some("SATA"));
        assert_eq!(media_label(BusKind::Usb, Some(true)), Some("USB HDD"));
        assert_eq!(media_label(BusKind::Usb, Some(false)), Some("USB SSD"));
        assert_eq!(media_label(BusKind::Usb, None), Some("USB"));
        assert_eq!(media_label(BusKind::Virtual, None), Some("VIRT"));
        assert_eq!(media_label(BusKind::Other, None), None);
    }

    fn put(buffer: &mut [u8], offset: usize, text: &[u8]) {
        buffer[offset..offset + text.len()].copy_from_slice(text);
    }

    #[test]
    fn parse_cstr_rejects_offset_zero_and_out_of_range() {
        let buffer = b"SSD\0";
        assert_eq!(parse_cstr(buffer, 0), None);
        assert_eq!(parse_cstr(buffer, 99), None);
        assert_eq!(parse_cstr(buffer, 4), None, "offset at the end has no string");
    }

    #[test]
    fn parse_cstr_trims_and_drops_non_ascii() {
        let buffer = b"  A\xFFB  \0later";
        assert_eq!(parse_cstr(buffer, 0), None, "offset zero is unknown");
        // Offset 2 starts inside the padding; use a shifted copy instead.
        let mut shifted = [0u8; 32];
        shifted[4..12].copy_from_slice(b"  A\xFFB  \0");
        assert_eq!(parse_cstr(&shifted, 4).as_deref(), Some("AB"));
    }

    #[test]
    fn model_joins_vendor_and_product() {
        let mut buffer = [0u8; 64];
        put(&mut buffer, 4, b"WDC\0");
        put(&mut buffer, 20, b"Blue SN570\0");
        assert_eq!(model_from_offsets(&buffer, 4, 20).as_deref(), Some("WDC Blue SN570"));
    }

    #[test]
    fn model_collapses_duplicate_vendor() {
        let mut buffer = [0u8; 64];
        put(&mut buffer, 4, b"Samsung\0");
        put(&mut buffer, 20, b"Samsung SSD 990 PRO\0");
        assert_eq!(model_from_offsets(&buffer, 4, 20).as_deref(), Some("Samsung SSD 990 PRO"));
    }

    #[test]
    fn model_handles_missing_offsets() {
        let mut buffer = [0u8; 64];
        put(&mut buffer, 4, b"Only Vendor\0");
        assert_eq!(model_from_offsets(&buffer, 4, 0).as_deref(), Some("Only Vendor"));
        assert_eq!(model_from_offsets(&buffer, 0, 0), None);
    }

    fn props(bus: Option<&str>, model: Option<&str>) -> DiskProps {
        DiskProps { bus: bus.map(Arc::from), model: model.map(Arc::from) }
    }

    #[test]
    fn merge_span_keeps_equal_labels() {
        let merged = merge_span_props(&[
            Some(props(Some("NVMe"), Some("Samsung 990"))),
            Some(props(Some("NVMe"), Some("Samsung 990"))),
        ])
        .expect("equal props merge");
        assert_eq!(merged.bus.as_deref(), Some("NVMe"));
        assert_eq!(merged.model.as_deref(), Some("Samsung 990"));
    }

    #[test]
    fn merge_span_marks_differing_bus_as_mixed() {
        let merged = merge_span_props(&[
            Some(props(Some("NVMe"), Some("Samsung 990"))),
            Some(props(Some("SATA SSD"), Some("Samsung 990"))),
        ])
        .expect("known props merge");
        assert_eq!(merged.bus.as_deref(), Some("MIXED"));
        assert_eq!(merged.model.as_deref(), Some("Samsung 990"));
    }

    #[test]
    fn merge_span_marks_differing_model_as_mixed() {
        let merged = merge_span_props(&[
            Some(props(Some("NVMe"), Some("Samsung 990"))),
            Some(props(Some("NVMe"), Some("WD Black"))),
        ])
        .expect("known props merge");
        assert_eq!(merged.bus.as_deref(), Some("NVMe"));
        assert_eq!(merged.model.as_deref(), Some("MIXED"));
    }

    #[test]
    fn merge_span_any_unknown_is_none() {
        assert!(merge_span_props(&[]).is_none());
        assert!(merge_span_props(&[Some(props(Some("NVMe"), Some("X"))), None]).is_none());
        // An unknown field never turns into a fake "MIXED".
        let merged =
            merge_span_props(&[Some(props(Some("NVMe"), Some("X"))), Some(props(None, Some("X")))])
                .expect("known members merge");
        assert_eq!(merged.bus, None);
        assert_eq!(merged.model.as_deref(), Some("X"));
    }
}
