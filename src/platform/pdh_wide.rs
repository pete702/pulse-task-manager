//! UTF-16 helpers for the PDH/Win32 wide-string interop (split from pdh_gpu_counters).
#[cfg(target_os = "windows")]
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub(crate) unsafe fn read_wide(ptr: *const u16) -> String {
    let mut len = 0usize;
    while len < 512 && unsafe { *ptr.add(len) } != 0 {
        len += 1;
    }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) })
}
