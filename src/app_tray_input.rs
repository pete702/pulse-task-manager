//! Tray action drain and Mini-HUD hotkey handling (split from app_tray.rs).
use crate::app::PulseApp;
#[cfg(target_os = "windows")]
use crate::app_cmd::AppCommand;
#[cfg(target_os = "windows")]
use crate::core::worker_policy;
use crate::platform::hotkey;
#[cfg(target_os = "windows")]
use crate::platform::tray;
#[cfg(target_os = "windows")]
use crate::platform::tray::TrayAction;

/// Applies queued tray-thread actions in arrival order.
pub(crate) fn drain_tray_actions(app: &mut PulseApp, ctx: &egui::Context) {
    #[cfg(target_os = "windows")]
    {
        let mut actions = Vec::new();
        if let Some(rx) = &app.tray_rx {
            while let Ok(a) = rx.try_recv() {
                actions.push(a);
            }
        }
        for action in actions {
            match action {
                TrayAction::Open => {
                    tray::restore_main_window(app.main_hwnd);
                    worker_policy::set_tray_hidden(false);
                    app.worker.request_process_scan();
                }
                TrayAction::TogglePause => app.apply_command(AppCommand::TogglePause),
                TrayAction::Exit => {
                    tray::set_allow_real_close(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, ctx);
    }
}

/// A global hotkey request or the local F9 fallback flips the Mini-HUD state.
pub(crate) fn handle_mini_hud_hotkey(ctx: &egui::Context) {
    #[cfg(target_os = "windows")]
    let global_registered = crate::app_tray::primary_hotkey_registered(
        hotkey::is_global_hotkey_enabled(),
        hotkey::hotkey_status_label(),
    );
    #[cfg(not(target_os = "windows"))]
    let global_registered = false;
    let local = ctx.input(|i| {
        crate::app_tray::local_toggle_pressed(
            i.focused,
            i.key_pressed(egui::Key::F9),
            i.modifiers.ctrl,
            i.modifiers.shift,
            global_registered,
        )
    });
    if hotkey::take_mini_hud_toggle_request() || local {
        hotkey::set_mini_hud_active(!hotkey::is_mini_hud_active());
    }
}
