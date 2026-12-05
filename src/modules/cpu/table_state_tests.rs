//! Unit tests for the shared process-tab state and the action-runner bridge.
use super::*;
use crate::core::action::model::{ActionRequest, ActionScope, ActionTarget, ActionVerb};
use crate::core::action::ops::{FakeOps, FakeReply};
use crate::core::action::ActionService;
use crate::modules::cpu::model::ProcessId;
use std::sync::Arc;

fn request(verb: ActionVerb, pid: u32, start_time: u64) -> ActionRequest {
    let target = ActionTarget {
        id: ProcessId::new(pid, start_time),
        pid,
        name: Arc::from("app.exe"),
        creation_time: Some(start_time),
        exe_path: None,
    };
    ActionRequest {
        verb,
        scope: ActionScope::Member(target.id),
        targets: vec![target],
        prev_eco: vec![None],
    }
}

#[test]
fn rejected_action_is_visible_and_does_not_queue() {
    let mut state = CpuTableState { force_reject_actions: true, ..Default::default() };
    let accepted = state.spawn_menu_action(|| ("ok".to_owned(), None, Vec::new()));
    assert!(!accepted);
    assert!(state.last_action_msg.as_ref().unwrap().0.contains("queue full"));
    assert!(!state.actions_busy());
}

#[test]
fn unavailable_action_is_visible_and_does_not_queue() {
    let mut state = CpuTableState { force_unavailable_actions: true, ..Default::default() };
    let accepted = state.spawn_menu_action(|| ("ok".to_owned(), None, Vec::new()));
    assert!(!accepted);
    assert!(state.last_action_msg.as_ref().unwrap().0.contains("worker unavailable"));
    assert!(!state.actions_busy());
}

#[test]
fn rejected_structured_request_does_not_count_pending() {
    let mut state = CpuTableState { force_reject_actions: true, ..Default::default() };
    assert!(!state.submit_action_request(request(ActionVerb::Trim, 0, 0)));
    assert!(state.last_action_msg.as_ref().unwrap().0.contains("queue full"));
    assert!(!state.actions_busy());
}

#[test]
fn unavailable_structured_request_does_not_count_pending() {
    let mut state = CpuTableState { force_unavailable_actions: true, ..Default::default() };
    assert!(!state.submit_action_request(request(ActionVerb::End, 0, 0)));
    assert!(state.last_action_msg.as_ref().unwrap().0.contains("worker unavailable"));
    assert!(!state.actions_busy());
}

#[test]
fn structured_request_is_counted_until_its_report_arrives() {
    let mut state = CpuTableState::default();
    assert!(state.submit_action_request(request(ActionVerb::Trim, 1, 1)));
    assert!(state.actions_busy());
    assert_eq!(state.pending_actions, 1, "an accepted request must be counted");
    for _ in 0..200 {
        state.poll_menu_action();
        if !state.actions_busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!state.actions_busy(), "the report must clear the pending counter");
    assert_eq!(state.pending_actions, 0);
}

#[test]
fn accepted_action_report_requests_an_immediate_rescan() {
    let fake = std::sync::Arc::new(FakeOps::new());
    fake.set(ActionVerb::Quiet, 8, FakeReply::Ok);
    let mut state =
        CpuTableState { actions: Some(ActionService::with_ops(fake)), ..Default::default() };

    let before = state.post_action_scan_requests;
    assert!(state.submit_action_request(request(ActionVerb::Quiet, 8, 80)));
    wait_for_report(&mut state);
    assert_eq!(
        state.post_action_scan_requests,
        before + 1,
        "an accepted action report must schedule a fresh process scan"
    );
}

#[test]
fn undo_counts_as_pending_and_clears_the_stale_report() {
    let fake = std::sync::Arc::new(FakeOps::new());
    fake.set(ActionVerb::Freeze, 9, FakeReply::Ok);
    fake.set(ActionVerb::Thaw, 9, FakeReply::Ok);
    let mut state =
        CpuTableState { actions: Some(ActionService::with_ops(fake)), ..Default::default() };

    assert!(state.submit_action_request(request(ActionVerb::Freeze, 9, 90)));
    wait_for_report(&mut state);
    assert!(state.action_undo_available());
    assert!(state.last_action_report.is_some());

    assert!(state.undo_last_action().is_ok());
    assert!(state.actions_busy(), "undo must show Working...");
    assert!(state.last_action_report.is_none(), "the stale report must not be shown");
    wait_for_report(&mut state);
    assert!(!state.actions_busy(), "the undo report must clear the pending counter");
}

#[test]
fn shutdown_actions_is_idempotent_and_rejects_later_submits() {
    let fake = std::sync::Arc::new(FakeOps::new());
    let mut state =
        CpuTableState { actions: Some(ActionService::with_ops(fake)), ..Default::default() };

    state.shutdown_actions();
    state.shutdown_actions();

    assert!(!state.submit_action_request(request(ActionVerb::Quiet, 7, 70)));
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

fn wait_for_action(state: &mut CpuTableState, wanted: &str) -> bool {
    for _ in 0..200 {
        state.poll_menu_action();
        if state.last_action_msg.as_ref().is_some_and(|m| m.0 == wanted) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    false
}

#[test]
fn persistent_menu_action_worker_executes_job() {
    let mut state = CpuTableState::default();
    state.spawn_menu_action(|| ("done".to_owned(), None, vec![]));
    assert!(wait_for_action(&mut state, "done"));
}

#[test]
fn panicking_menu_job_keeps_worker_alive() {
    let mut first = CpuTableState::default();
    first.spawn_menu_action(|| panic!("intentional menu job panic"));
    assert!(wait_for_action(&mut first, "Action failed (internal error)"));
    let mut second = CpuTableState::default();
    second.spawn_menu_action(|| ("after panic".to_owned(), None, vec![]));
    assert!(wait_for_action(&mut second, "after panic"));
}
