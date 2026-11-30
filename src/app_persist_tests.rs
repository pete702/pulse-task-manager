//! Tests for persisted state and Mini-HUD geometry decisions (split from app_persist.rs).

use super::*;

#[test]
fn persist_guard_rejects_hud_and_strip_dimensions() {
    assert_eq!(MINI_HUD_HEIGHT, 124.0);
    assert!(!should_persist_window_size(true, 1180.0, 760.0));
    assert!(!should_persist_window_size(false, MINI_HUD_WIDTH, 124.0));
    assert!(!should_persist_window_size(false, MINI_HUD_WIDTH, 104.0));
    assert!(!should_persist_window_size(false, 332.0, 121.0));
    assert!(should_persist_window_size(false, 1180.0, 760.0));
    assert!(!should_persist_window_size(false, f32::NAN, 760.0));
    assert!(!Geometry::default().was_maximized);
}

#[test]
fn maximized_entry_keeps_saved_normal_size() {
    let saved = egui::vec2(1000.0, 640.0);
    assert_eq!(kept_size(true, Some(egui::vec2(1920.0, 1080.0)), Some(saved)), Some(saved));
    assert_eq!(
        kept_size(false, Some(egui::vec2(11.0, 7.0)), Some(saved)),
        Some(egui::vec2(11.0, 7.0))
    );
    assert_eq!(kept_size(false, None, Some(saved)), Some(saved));
}

#[test]
fn restored_normal_size_falls_back_when_missing_or_invalid() {
    assert_eq!(restored_normal_size(Some(egui::vec2(1000.0, 640.0))), egui::vec2(1000.0, 640.0));
    assert_eq!(restored_normal_size(None), egui::vec2(DEFAULT_WIDTH, DEFAULT_HEIGHT));
    assert_eq!(
        restored_normal_size(Some(egui::vec2(f32::NAN, 10.0))),
        egui::vec2(DEFAULT_WIDTH, DEFAULT_HEIGHT)
    );
}

#[test]
fn pending_snapshot_requires_newer_id_and_uptime() {
    assert!(should_apply_pending(10, Some(2), None, None));
    assert!(should_apply_pending(10, Some(3), Some(9), Some(2)));
    assert!(!should_apply_pending(8, Some(3), Some(9), Some(2)));
    assert!(!should_apply_pending(10, Some(2), Some(9), Some(2)));
    assert!(!should_apply_pending(10, Some(1), Some(9), Some(2)));
    assert!(!should_apply_pending(10, Some(3), Some(9), None));
}

#[test]
fn maximized_flag_survives_entering_the_mini_hud() {
    // Entering the HUD runs two follow-up frames with active == true.
    assert!(!may_clear_max(2, true), "entry follow-ups must keep the maximized flag");
    assert!(!may_clear_max(0, true), "the HUD itself must keep the maximized flag");
    assert!(may_clear_max(0, false), "a finished exit may clear it");
    assert!(!may_clear_max(1, false), "follow-ups of the restore keep it");
}
