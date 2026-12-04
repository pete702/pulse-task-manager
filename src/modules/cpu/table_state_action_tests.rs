//! Structured EcoQoS report handling for the CPU table state.
use super::*;
use crate::core::action::model::ActionVerb;
use crate::core::action::ops::{FakeOps, FakeReply};
use crate::core::action::ActionService;
use crate::modules::cpu::table_menu::GroupTarget;
use crate::modules::cpu::table_menu_actions::spawn_eco;
use crate::platform::process_error::ProcessError;

fn gt(pid: u32, start_time: u64) -> GroupTarget {
    GroupTarget {
        pid,
        name: "app.exe".to_owned(),
        start_time,
        creation_time: Some(start_time),
        exe_path: None,
    }
}

fn wait_for_report(state: &mut CpuTableState) {
    for _ in 0..500 {
        state.poll_menu_action();
        if !state.actions_busy() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("action report did not arrive");
}

#[test]
fn quiet_report_applies_overrides_and_rolls_back_failures() {
    let fake = std::sync::Arc::new(FakeOps::new());
    fake.set(ActionVerb::Quiet, 1, FakeReply::Ok);
    fake.set(ActionVerb::Quiet, 2, FakeReply::Err(ProcessError::AccessDenied));
    let mut state =
        CpuTableState { actions: Some(ActionService::with_ops(fake)), ..Default::default() };

    spawn_eco(&mut state, vec![gt(1, 10), gt(2, 20)], "app".to_owned(), true);
    assert_eq!(state.eco_override(1, 10), Some(true), "accepted submit is optimistic");
    assert_eq!(state.eco_override(2, 20), Some(true), "accepted submit is optimistic");
    wait_for_report(&mut state);
    assert_eq!(state.eco_override(1, 10), Some(true), "success keeps the applied value");
    assert_eq!(state.eco_override(2, 20), None, "failure restores the unknown previous state");
}

#[test]
fn unquiet_report_applies_false_and_rolls_back_to_the_known_previous_state() {
    let fake = std::sync::Arc::new(FakeOps::new());
    fake.set(ActionVerb::Unquiet, 3, FakeReply::Ok);
    fake.set(ActionVerb::Unquiet, 4, FakeReply::Err(ProcessError::Protected));
    let mut state =
        CpuTableState { actions: Some(ActionService::with_ops(fake)), ..Default::default() };
    state.record_eco_override(4, 40, true);

    spawn_eco(&mut state, vec![gt(3, 30), gt(4, 40)], "app".to_owned(), false);
    assert_eq!(state.eco_override(3, 30), Some(false));
    assert_eq!(state.eco_override(4, 40), Some(false));
    wait_for_report(&mut state);
    assert_eq!(state.eco_override(3, 30), Some(false), "success keeps the applied value");
    assert_eq!(state.eco_override(4, 40), Some(true), "failure restores the known previous state");
}

#[test]
fn queue_full_preserves_optimistic_eco_state_and_accepted_submit_applies_it() {
    let mut rejected = CpuTableState { force_reject_actions: true, ..Default::default() };
    spawn_eco(&mut rejected, vec![gt(5, 50)], "app".to_owned(), true);
    assert_eq!(rejected.eco_override(5, 50), None, "a rejected job must not change the row");

    let fake = std::sync::Arc::new(FakeOps::new());
    let mut accepted =
        CpuTableState { actions: Some(ActionService::with_ops(fake)), ..Default::default() };
    spawn_eco(&mut accepted, vec![gt(6, 60)], "app".to_owned(), true);
    assert_eq!(
        accepted.eco_override(6, 60),
        Some(true),
        "the optimistic value follows an accepted submit"
    );
    wait_for_report(&mut accepted);
}

#[test]
fn accepted_action_report_requests_an_immediate_rescan() {
    let fake = std::sync::Arc::new(FakeOps::new());
    fake.set(ActionVerb::Quiet, 8, FakeReply::Ok);
    let mut state =
        CpuTableState { actions: Some(ActionService::with_ops(fake)), ..Default::default() };

    let before = state.post_action_scan_requests;
    spawn_eco(&mut state, vec![gt(8, 80)], "app".to_owned(), true);
    wait_for_report(&mut state);
    assert_eq!(
        state.post_action_scan_requests,
        before + 1,
        "an accepted action report must schedule a fresh process scan"
    );
}

#[test]
fn shutdown_actions_is_idempotent_and_rejects_later_submits() {
    let fake = std::sync::Arc::new(FakeOps::new());
    let mut state =
        CpuTableState { actions: Some(ActionService::with_ops(fake)), ..Default::default() };

    state.shutdown_actions();
    state.shutdown_actions();

    spawn_eco(&mut state, vec![gt(7, 70)], "app".to_owned(), true);
    assert_eq!(state.eco_override(7, 70), None, "a stopped runner must reject the submission");
    assert!(!state.actions_busy(), "a rejected submission must not be counted");
    assert_eq!(
        state.last_action_msg.as_ref().map(|(m, _)| m.as_str()),
        Some("Action rejected: worker unavailable")
    );
}

#[test]
fn shutdown_actions_without_a_service_is_a_safe_no_op() {
    let mut state = CpuTableState::default();
    state.shutdown_actions();
    state.shutdown_actions();
}
