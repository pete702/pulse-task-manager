use super::tray_icon::{full_nid, NotifyIconDataW, WM_TRAY};
use super::tray_win_core::{
    remove_icon, set_allow_real_close, show_tray_menu, CreateWindowExW, DefWindowProcW,
    DispatchMessageW, GetMessageW, GetModuleHandleW, Msg, PostMessageW, PostQuitMessage,
    RegisterClassW, Shell_NotifyIconW, TranslateMessage, WndClassW, MAIN_HWND, TRAY_CTX, TRAY_HWND,
    TRAY_TX,
};
use super::TrayAction;
use crate::platform::hotkey;
use std::sync::atomic::Ordering;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsZoomed,
    RegisterWindowMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW, WM_NULL,
};
const NIM_ADD: u32 = 0;
/// Second-launch wake from `instance_win`; the numeric value must stay in sync there.
const WM_APP_PULSE_WAKE: u32 = 0x0400 + 202;
fn repaint_tray() {
    if let Some(ctx) = TRAY_CTX.get() {
        ctx.request_repaint();
    }
}
/// Adds the tray icon, retries once, and keeps the failure badge honest.
fn add_icon_with(notify: impl Fn() -> bool) -> (bool, usize) {
    for attempt in 1..=2 {
        if notify() {
            crate::app_tray::TRAY_ICON_FAILED.store(false, Ordering::SeqCst);
            return (true, attempt);
        }
    }
    crate::app_tray::TRAY_ICON_FAILED.store(true, Ordering::SeqCst);
    (false, 2)
}
#[allow(unsafe_code)]
pub(super) fn try_add_icon(nid: &NotifyIconDataW) -> bool {
    add_icon_with(|| unsafe { Shell_NotifyIconW(NIM_ADD, nid) != 0 }).0
}
fn send_action(a: TrayAction) {
    if let Some(m) = TRAY_TX.get() {
        if let Ok(g) = m.lock() {
            if let Some(tx) = g.as_ref() {
                let _ = tx.send(a);
            }
        }
    }
}
/// Explorer broadcasts `TaskbarCreated` after a restart; the icon must be re-added.
fn taskbar_created_msg() -> u32 {
    static MSG: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MSG.get_or_init(|| {
        let name: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
        #[allow(unsafe_code)]
        unsafe {
            RegisterWindowMessageW(name.as_ptr())
        }
    })
}

/// Enumerates top-level windows WITHOUT an IsWindowVisible filter, so a hidden
/// "\u{25B2} PULSE" window is still found after SW_HIDE.
#[allow(unsafe_code)]
pub(super) fn find_main_hwnd() -> isize {
    unsafe extern "system" fn cb(hwnd: isize, lparam: isize) -> i32 {
        let found = lparam as *mut isize;
        if !found.is_null() && unsafe { *found } == 0 {
            let mut pid: u32 = 0;
            if unsafe { GetWindowThreadProcessId(hwnd, &mut pid) } != 0
                && pid == unsafe { GetCurrentProcessId() }
            {
                let mut buf = [0u16; 256];
                let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
                if n > 0 {
                    let title = String::from_utf16_lossy(&buf[..n as usize]);
                    if crate::platform::sys_metrics::is_pulse_main_window_title(&title) {
                        unsafe { *found = hwnd };
                        return 0;
                    }
                }
            }
        }
        1
    }
    let mut found: isize = 0;
    unsafe { EnumWindows(Some(cb), &mut found as *mut _ as isize) };
    found
}
pub(super) fn restore_target(hwnd: isize, cached: isize, looked_up: isize) -> isize {
    [hwnd, cached, looked_up].into_iter().find(|&v| v != 0).unwrap_or(0)
}
/// Restores from the tray thread: App::update() is paused while SW_HIDE is active.
#[allow(unsafe_code)]
pub(super) fn restore_window_now(hwnd: isize, notify: bool) {
    let target = restore_target(hwnd, MAIN_HWND.load(Ordering::SeqCst), find_main_hwnd());
    if target == 0 {
        return;
    }
    crate::core::worker_policy::set_tray_hidden(false);
    unsafe {
        const SW_SHOWMAXIMIZED: i32 = 3;
        if IsZoomed(target) != 0 {
            ShowWindow(target, SW_SHOWMAXIMIZED);
        } else if IsIconic(target) == 0 {
            ShowWindow(target, SW_SHOW);
        } else {
            ShowWindow(target, SW_RESTORE);
        }
        BringWindowToTop(target);
        SetForegroundWindow(target);
        PostMessageW(target, WM_NULL, 0, 0);
    }
    repaint_tray();
    if notify {
        send_action(TrayAction::Open);
    }
}
/// Low word of the tray callback lparam is the mouse message; the high word is the icon id.
fn tray_event(lparam: isize) -> u32 {
    (lparam as u32) & 0xFFFF
}

#[allow(unsafe_code)]
pub(super) fn tray_thread() {
    unsafe extern "system" fn wnd_proc(
        hwnd: isize,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        const WM_COMMAND: u32 = 0x0111;
        const WM_CLOSE: u32 = 0x0010;
        const WM_DESTROY: u32 = 0x0002;
        const WM_RBUTTONUP: u32 = 0x0205;
        const WM_CONTEXTMENU: u32 = 0x007B;
        const WM_LBUTTONUP: u32 = 0x0202;
        const WM_LBUTTONDBLCLK: u32 = 0x0203;
        const WM_HOTKEY: u32 = hotkey::WM_HOTKEY;
        let taskbar_created = taskbar_created_msg();
        match msg {
            x if x == WM_TRAY => {
                let ev = tray_event(lparam);
                if ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU {
                    show_tray_menu(hwnd);
                } else if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                    restore_window_now(MAIN_HWND.load(Ordering::SeqCst), true);
                }
                0
            }
            x if x != 0 && x == taskbar_created => {
                // Explorer restarted: restore the FULL icon (message callback + icon + tip).
                let _ = try_add_icon(&full_nid(hwnd, "PULSE"));
                0
            }
            x if x == WM_APP_PULSE_WAKE => {
                // A second launch asked us to come back, including from a minimized state.
                restore_window_now(MAIN_HWND.load(Ordering::SeqCst), true);
                0
            }
            WM_COMMAND => {
                let id = (wparam & 0xFFFF) as u32;
                match id {
                    1 => restore_window_now(MAIN_HWND.load(Ordering::SeqCst), true),
                    2 => {
                        send_action(TrayAction::TogglePause);
                        // Wake a paused eframe UI so Resume is applied immediately.
                        repaint_tray();
                    }
                    3 => {
                        set_allow_real_close(true);
                        remove_icon(hwnd);
                        let main = MAIN_HWND.load(Ordering::SeqCst);
                        if main != 0 {
                            PostMessageW(main, WM_CLOSE, 0, 0);
                        }
                        repaint_tray();
                        PostQuitMessage(0);
                        send_action(TrayAction::Exit);
                    }
                    _ => {}
                }
                0
            }
            x if x == WM_HOTKEY => {
                if hotkey::is_global_hotkey_enabled() && wparam as i32 == hotkey::HOTKEY_ID_MINI_HUD
                {
                    let main = MAIN_HWND.load(Ordering::SeqCst);
                    if crate::core::worker_policy::is_tray_hidden() {
                        restore_window_now(main, true);
                        hotkey::set_mini_hud_active(true);
                    } else {
                        hotkey::request_mini_hud_toggle();
                    }
                    // Wake winit/eframe even when the main window is unfocused.
                    if main != 0 {
                        PostMessageW(main, WM_NULL, 0, 0);
                    }
                    repaint_tray();
                }
                0
            }
            x if x == hotkey::WM_APP_REBIND_HOTKEY => {
                hotkey::rebind_global_hotkey(hwnd);
                repaint_tray();
                0
            }
            WM_CLOSE | WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }
    let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
    let class_name = to_wide("PulseTrayClass\0");
    let wc = WndClassW {
        style: 0,
        lpfn: wnd_proc,
        cb_cls: 0,
        cb_wnd: 0,
        hinst,
        hicon: 0,
        hcursor: 0,
        hbr: 0,
        menu: std::ptr::null(),
        class: class_name.as_ptr(),
    };
    unsafe {
        RegisterClassW(&wc);
        let title = to_wide("PulseTray\0");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            hinst,
            std::ptr::null_mut(),
        );
        if hwnd == 0 {
            // No host window means no icon and no hotkey target: report and stop.
            crate::app_tray::TRAY_ICON_FAILED.store(true, Ordering::SeqCst);
            return;
        }
        TRAY_HWND.store(hwnd, Ordering::SeqCst);
        hotkey::set_tray_hwnd(hwnd);
        let _hotkey_registered = hotkey::register_global_hotkey(hwnd);
        let _added = try_add_icon(&full_nid(hwnd, "PULSE"));
        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        hotkey::unregister_global_hotkey(hwnd);
        remove_icon(hwnd);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn try_add_icon_fail_retry_failed_sets_error_state() {
        use crate::app_tray::{tray_icon_failed, TRAY_ICON_FAILED};
        use crate::platform::tray::tray_icon::TRAY_FLAG_TEST_LOCK;
        let _guard = TRAY_FLAG_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        TRAY_ICON_FAILED.store(false, Ordering::SeqCst);
        assert_eq!(add_icon_with(|| false), (false, 2));
        assert!(tray_icon_failed());
        TRAY_ICON_FAILED.store(false, Ordering::SeqCst);
        assert_eq!(add_icon_with(|| true), (true, 1));
        assert!(!tray_icon_failed(), "a successful add clears the badge");
    }
    #[test]
    fn taskbar_created_message_is_stable() {
        let first = taskbar_created_msg();
        assert_ne!(first, 0, "RegisterWindowMessageW must return a valid id");
        assert_eq!(taskbar_created_msg(), first);
    }

    #[test]
    fn tray_event_masks_the_icon_id_high_word() {
        assert_eq!(super::tray_event(0x0001_0205), 0x0205);
        assert_eq!(super::tray_event(0x0205), 0x0205);
        assert_eq!(super::tray_event(-1), 0xFFFF);
    }
}
