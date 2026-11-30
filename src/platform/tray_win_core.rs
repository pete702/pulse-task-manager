use super::tray_icon::{full_nid, mark_icon_alive, NotifyIconDataW};
use super::tray_win_thread::{find_main_hwnd, restore_window_now, tray_thread};
use super::TrayAction;
use egui::Context;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(test)]
pub(super) use super::tray_icon::encode_tray_tip;
#[repr(C)]
pub(super) struct WndClassW {
    pub(super) style: u32,
    pub(super) lpfn: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
    pub(super) cb_cls: i32,
    pub(super) cb_wnd: i32,
    pub(super) hinst: isize,
    pub(super) hicon: isize,
    pub(super) hcursor: isize,
    pub(super) hbr: isize,
    pub(super) menu: *const u16,
    pub(super) class: *const u16,
}
#[repr(C)]
pub(super) struct Point {
    pub(super) x: i32,
    pub(super) y: i32,
}
#[repr(C)]
pub(super) struct Msg {
    hwnd: isize,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
}
pub struct TrayGuard {
    handle: Option<thread::JoinHandle<()>>,
    hwnd: isize,
    _cleanup: crate::platform::suspend::SuspendCleanupGuard,
}

pub(super) static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
pub(super) static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
pub(super) static TRAY_CTX: OnceLock<Context> = OnceLock::new();
pub(super) static TRAY_TX: OnceLock<Mutex<Option<mpsc::Sender<TrayAction>>>> = OnceLock::new();
static ALLOW_REAL_CLOSE: AtomicBool = AtomicBool::new(false);
pub(super) static TRAY_ICON_REMOVED: AtomicBool = AtomicBool::new(false);
pub(super) const SHUTDOWN_WAIT_MS: u64 = 250;

pub(super) fn hide_target(cached: isize, stored: isize, looked_up: isize) -> isize {
    [cached, stored, looked_up].into_iter().find(|&v| v != 0).unwrap_or(0)
}

#[link(name = "kernel32")]
extern "system" {
    pub(super) fn GetModuleHandleW(name: *const u16) -> isize;
}
#[link(name = "user32")]
extern "system" {
    pub(super) fn RegisterClassW(wc: *const WndClassW) -> u16;
    pub(super) fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: isize,
        menu: isize,
        inst: isize,
        param: *mut std::ffi::c_void,
    ) -> isize;
    pub(super) fn DefWindowProcW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
    pub(super) fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
    pub(super) fn TranslateMessage(msg: *const Msg) -> i32;
    pub(super) fn DispatchMessageW(msg: *const Msg) -> isize;
    pub(super) fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
    pub(super) fn PostQuitMessage(code: i32);
    pub(super) fn GetCursorPos(pt: *mut Point) -> i32;
    pub(super) fn SetForegroundWindow(hwnd: isize) -> i32;
    pub(super) fn CreatePopupMenu() -> isize;
    pub(super) fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
    pub(super) fn TrackPopupMenu(
        menu: isize,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: isize,
        rect: *const std::ffi::c_void,
    ) -> i32;
    pub(super) fn DestroyMenu(menu: isize) -> i32;
    fn ShowWindow(hwnd: isize, ncmdshow: i32) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    pub(super) fn Shell_NotifyIconW(dwmessage: u32, lpdata: *const NotifyIconDataW) -> i32;
}

pub fn allow_real_close() -> bool {
    ALLOW_REAL_CLOSE.load(Ordering::SeqCst)
}
pub fn set_allow_real_close(v: bool) {
    ALLOW_REAL_CLOSE.store(v, Ordering::SeqCst)
}
#[allow(unsafe_code)]
pub fn hide_main_window(hwnd: isize) -> bool {
    let target = hide_target(hwnd, MAIN_HWND.load(Ordering::SeqCst), find_main_hwnd());
    if target == 0 {
        return false;
    }
    unsafe {
        ShowWindow(target, windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE);
    }
    MAIN_HWND.store(target, Ordering::SeqCst);
    true
}
pub fn restore_main_window(hwnd: isize) {
    restore_window_now(hwnd, false);
}

/// Full-width tray menu drawn on right-click (kept here so the thread stays small).
#[allow(unsafe_code)]
pub(super) fn show_tray_menu(hwnd: isize) {
    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }
    unsafe {
        let menu = CreatePopupMenu();
        for (i, label) in ["Open PULSE\0", "Pause / Resume\0", "Exit\0"].iter().enumerate() {
            AppendMenuW(menu, 0, i + 1, to_wide(label).as_ptr());
        }
        let mut pt = Point { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        const TPM_RIGHTBUTTON: u32 = 0x0002;
        const TPM_BOTTOMALIGN: u32 = 0x0020;
        TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        PostMessageW(hwnd, 0, 0, 0);
        DestroyMenu(menu);
    }
}

/// An icon that Exit already removed must never be re-added by a tooltip refresh.
pub(super) fn may_readd(removed: bool) -> bool {
    !removed
}

/// Keeps the icon alive across Explorer restarts and recomputes the failure badge.
#[allow(unsafe_code)]
pub fn update_tray_tooltip(text: &str) {
    let hwnd = TRAY_HWND.load(Ordering::SeqCst);
    if hwnd == 0 {
        return;
    }
    // Exit already deleted the icon: never MODIFY/NIM_ADD a ghost back onto the shell.
    if !may_readd(TRAY_ICON_REMOVED.load(Ordering::SeqCst)) {
        return;
    }
    let nid = full_nid(hwnd, text);
    const NIM_MODIFY: u32 = 1;
    const NIM_ADD: u32 = 0;
    let modified = mark_icon_alive(unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) } != 0);
    if modified || mark_icon_alive(unsafe { Shell_NotifyIconW(NIM_ADD, &nid) } != 0) {
        return;
    }
    crate::app_tray::TRAY_ICON_FAILED.store(true, Ordering::SeqCst);
    if crate::core::worker_policy::is_tray_hidden() {
        restore_main_window(MAIN_HWND.load(Ordering::SeqCst));
    }
}

/// Starts the tray thread; a spawn failure is reported, never panicked.
pub fn start_tray(main_hwnd: isize, ctx: egui::Context) -> (TrayGuard, mpsc::Receiver<TrayAction>) {
    MAIN_HWND.store(main_hwnd, Ordering::SeqCst);
    TRAY_ICON_REMOVED.store(false, Ordering::SeqCst);
    crate::app_tray::TRAY_ICON_FAILED.store(false, Ordering::SeqCst);
    let _ = TRAY_CTX.set(ctx);
    let (tx, rx) = mpsc::channel();
    let _ = TRAY_TX.set(Mutex::new(Some(tx)));
    let handle = thread::Builder::new().name("pulse-tray".into()).spawn(tray_thread).ok();
    let mut hwnd = 0isize;
    if handle.is_some() {
        // Short wait only: the tray thread creates its window before pumping messages.
        for _ in 0..20 {
            hwnd = TRAY_HWND.load(Ordering::SeqCst);
            if hwnd != 0 {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
    if hwnd == 0 {
        crate::app_tray::TRAY_ICON_FAILED.store(true, Ordering::SeqCst);
    }
    (TrayGuard { handle, hwnd, _cleanup: crate::platform::suspend::SuspendCleanupGuard }, rx)
}

impl Drop for TrayGuard {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        const WM_CANCELMODE: u32 = 0x001F;
        const WM_CLOSE: u32 = 0x0010;
        let hwnd = if self.hwnd != 0 { self.hwnd } else { TRAY_HWND.load(Ordering::SeqCst) };
        if hwnd != 0 {
            unsafe {
                PostMessageW(hwnd, WM_CANCELMODE, 0, 0);
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            remove_icon(hwnd);
        }
        if let Some(h) = self.handle.take() {
            let deadline = Instant::now() + Duration::from_millis(SHUTDOWN_WAIT_MS);
            while !h.is_finished() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(5));
            }
            if h.is_finished() {
                let _ = h.join();
            }
        }
        // The host window is gone: later tooltip updates must not touch a dead HWND.
        if TRAY_HWND.load(Ordering::SeqCst) == hwnd {
            TRAY_HWND.store(0, Ordering::SeqCst);
        }
    }
}

#[allow(unsafe_code)]
pub(super) fn remove_icon(hwnd: isize) {
    if TRAY_ICON_REMOVED.swap(true, Ordering::SeqCst) {
        return;
    }
    let mut nid = full_nid(hwnd, "");
    // NIM_DELETE only reads hwnd + uid; clear the rest so no stale icon state leaks.
    nid.u_flags = 0;
    nid.h_icon = 0;
    const NIM_DELETE: u32 = 2;
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tray::tray_icon::WM_TRAY;

    #[test]
    fn hide_target_prefers_non_zero_in_order() {
        assert_eq!(hide_target(7, 42, 99), 7);
        assert_eq!(hide_target(0, 42, 99), 42);
        assert_eq!(hide_target(0, 0, 99), 99);
        assert_eq!(hide_target(0, 0, 0), 0);
    }

    #[test]
    fn tray_icon_uses_the_pulse_callback_message() {
        assert_eq!(WM_TRAY, 0x400 + 200);
        assert_eq!(encode_tray_tip("PULSE")[0], b'P' as u16);
    }

    #[test]
    fn removed_icon_is_never_re_added() {
        assert!(!may_readd(true), "Exit already deleted the icon");
        assert!(may_readd(false), "a live icon may be re-added after an Explorer restart");
    }
}
