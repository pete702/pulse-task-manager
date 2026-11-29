//! NOTIFYICONDATAW construction, tip encoding and icon loading for the tray.
use std::sync::atomic::Ordering;

/// Tray callback message; Explorer restarts must re-add the icon with this same id.
pub(super) const WM_TRAY: u32 = 0x0400 + 200;

#[repr(C)]
pub(super) struct NotifyIconDataW {
    pub(super) cb_size: u32,
    pub(super) hwnd: isize,
    pub(super) uid: u32,
    pub(super) u_flags: u32,
    pub(super) callback_message: u32,
    pub(super) h_icon: isize,
    pub(super) sz_tip: [u16; 128],
    pub(super) dw_state: u32,
    pub(super) dw_state_mask: u32,
    pub(super) sz_info: [u16; 256],
    pub(super) u_version: u32,
    pub(super) sz_info_title: [u16; 64],
    pub(super) dw_info_flags: u32,
    pub(super) guid_item: [u8; 16],
    pub(super) h_balloon_icon: isize,
}

const NIF_MESSAGE: u32 = 1;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;
const IDI_APPLICATION: usize = 32512;

#[cfg(test)]
pub(super) static TRAY_FLAG_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> isize;
}
#[link(name = "user32")]
extern "system" {
    pub(super) fn LoadIconW(inst: isize, name: *const u16) -> isize;
}

/// Tooltip buffer: NUL-terminated, truncated to 127 UTF-16 code units.
pub fn encode_tray_tip(text: &str) -> [u16; 128] {
    let mut out = [0u16; 128];
    let mut i = 0usize;
    for c in text.encode_utf16() {
        if i >= 127 {
            break;
        }
        out[i] = c;
        i += 1;
    }
    out[i] = 0;
    out
}

/// Standard application icon, with a module-instance fallback.
#[allow(unsafe_code)]
pub(super) fn load_default_icon() -> isize {
    let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
    let icon = unsafe { LoadIconW(0, IDI_APPLICATION as *const u16) };
    if icon == 0 {
        unsafe { LoadIconW(hinst, IDI_APPLICATION as *const u16) }
    } else {
        icon
    }
}

/// Full icon payload (callback message + icon + tooltip) required after TaskbarCreated.
#[allow(unsafe_code)]
pub(super) fn full_nid(hwnd: isize, tip: &str) -> NotifyIconDataW {
    let mut nid: NotifyIconDataW = unsafe { std::mem::zeroed() };
    nid.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
    nid.hwnd = hwnd;
    nid.uid = 1;
    nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.callback_message = WM_TRAY;
    nid.h_icon = load_default_icon();
    nid.sz_tip = encode_tray_tip(tip);
    nid
}

/// Clears the persistent failure flag after any successful add/modify.
pub(super) fn mark_icon_alive(ok: bool) -> bool {
    if ok {
        crate::app_tray::TRAY_ICON_FAILED.store(false, Ordering::SeqCst);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tip_encoding_is_nul_terminated_and_truncated() {
        let tip = encode_tray_tip(&"a".repeat(200));
        assert_eq!(tip[127], 0);
        assert!(tip[..127].iter().all(|&c| c == b'a' as u16));
    }

    #[test]
    fn full_payload_constants_match_win32() {
        assert_eq!(NIF_MESSAGE | NIF_ICON | NIF_TIP, 7);
        assert_eq!(WM_TRAY, 0x0400 + 200);
    }

    #[test]
    fn failure_flag_is_cleared_only_on_success() {
        let _guard = TRAY_FLAG_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::app_tray::TRAY_ICON_FAILED.store(true, Ordering::SeqCst);
        assert!(!mark_icon_alive(false));
        assert!(
            crate::app_tray::TRAY_ICON_FAILED.load(Ordering::SeqCst),
            "a failed notify keeps the badge"
        );
        assert!(mark_icon_alive(true));
        assert!(!crate::app_tray::TRAY_ICON_FAILED.load(Ordering::SeqCst), "success clears it");
    }
}
