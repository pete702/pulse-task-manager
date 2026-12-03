//! Unit tests for the CPU table cache and clone grouping.
use super::*;
use crate::modules::cpu::kill_modal::is_protected_pid;

use std::sync::Arc;

fn raw(pid: u32, name: &str, cpu: f32, ram: u64) -> RawProcessCpuRow {
    RawProcessCpuRow {
        pid,
        name: Arc::from(name),
        cpu_usage: cpu,
        ram_bytes: ram,
        exe_path: Some(Arc::from(format!("C:\\test\\{name}"))),
        ..Default::default()
    }
}
fn raw_st(pid: u32, name: &str, cpu: f32, ram: u64, st: u64) -> RawProcessCpuRow {
    let mut r = raw(pid, name, cpu, ram);
    r.start_time = st;
    r
}

#[test]
fn defaults_first_and_group() {
    let mut state = CpuTableState::default();
    assert!(state.group_clones && state.sort_col == CpuSortCol::CpuPct && !state.sort_asc);
    let rows = vec![raw(10, "alpha.exe", 5.0, 1024)];
    assert!(state.rebuild_if_needed(0, &rows));
    let cached = state.cached_rows().unwrap();
    assert_eq!(cached.len(), 1);
    assert!((cached[0].cpu_pct - 5.0).abs() < f32::EPSILON);
}
#[test]
fn clone_group_sums_cpu_and_ram_once() {
    let mut state = CpuTableState::default();
    let rows = vec![
        raw(1, "chrome.exe", 2.0, 100),
        raw(2, "chrome.exe", 3.0, 200),
        raw(3, "notepad.exe", 1.0, 50),
    ];
    state.rebuild_if_needed(1, &rows);
    let cached = state.cached_rows().unwrap();
    assert_eq!(cached.len(), 2);
    let chrome = cached.iter().find(|i| i.name.as_ref() == "chrome.exe").unwrap();
    assert_eq!((chrome.clone_count, chrome.ram_bytes), (2, 300));
    assert!((chrome.cpu_pct - 5.0).abs() < f32::EPSILON);
}
#[test]
fn clone_group_variants() {
    let mut state = CpuTableState::default();
    state.rebuild_if_needed(1, &[raw(1, "Chrome.exe", 2.0, 100), raw(2, "chrome.exe", 3.0, 200)]);
    let cached = state.cached_rows().unwrap();
    assert_eq!((cached.len(), cached[0].clone_count, cached[0].ram_delta_10s), (1, 2, 0));
}
#[test]
fn sorts() {
    let mut state = CpuTableState::default();
    state.rebuild_if_needed(1, &[raw(1, "a.exe", 1.0, 100), raw(2, "b.exe", 2.0, 900)]);
    state.set_sort(CpuSortCol::RamBytes);
    assert_eq!(state.cached_rows().unwrap()[0].ram_bytes, 900);
    assert!(!state.sort_asc);
    let mut s2 = CpuTableState::default();
    s2.set_sort(CpuSortCol::Name);
    assert!(s2.sort_asc);
    s2.set_sort(CpuSortCol::Name);
    assert!(!s2.sort_asc);
    let mut s3 = CpuTableState::default();
    s3.rebuild_if_needed(1, &[raw(30, "c.exe", 1.0, 10), raw(10, "a.exe", 1.0, 10)]);
    s3.set_sort(CpuSortCol::Pid);
    assert_eq!(s3.cached_rows().unwrap()[0].pid, 10);
}
#[test]
fn search_filters() {
    let mut state = CpuTableState { search_query: "12".to_owned(), ..Default::default() };
    state.rebuild_if_needed(1, &[raw(123, "a.exe", 1.0, 10), raw(45, "b.exe", 1.0, 10)]);
    assert_eq!(state.cached_rows().unwrap()[0].pid, 123);
    let mut s2 = CpuTableState { search_query: "CHROME".to_owned(), ..Default::default() };
    s2.rebuild_if_needed(1, &[raw(1, "Chrome.exe", 1.0, 10), raw(2, "other.exe", 1.0, 10)]);
    assert_eq!(s2.cached_rows().unwrap()[0].name.as_ref(), "Chrome.exe");
}
#[test]
fn search_cache_no_storm() {
    let mut state =
        CpuTableState { search_query: "zzzz_no_match".to_owned(), ..Default::default() };
    let rows = vec![raw(1, "a.exe", 1.0, 10)];
    assert!(state.rebuild_if_needed(1, &rows));
    assert!(state.cached_rows().unwrap().is_empty());
    assert!(!state.rebuild_if_needed(1, &rows));
    let mut s2 = CpuTableState::default();
    let rows2 = vec![raw(1, "Chrome.exe", 1.0, 10), raw(2, "other.exe", 1.0, 10)];
    s2.search_query = "Chrome".to_owned();
    assert!(s2.rebuild_if_needed(1, &rows2));
    s2.search_query = " chrome ".to_owned();
    s2.mark_dirty();
    assert!(!s2.rebuild_if_needed(1, &rows2));
}
#[test]
fn ensure_sort_keeps_direction() {
    let mut state = CpuTableState::default();
    state.ensure_sort(CpuSortCol::CpuPct, false);
    assert!(!state.sort_asc);
    state.ensure_sort(CpuSortCol::CpuPct, true);
    assert!(state.sort_asc);
}
#[test]
fn pid_reuse_clears_selection() {
    let mut state = CpuTableState {
        selected_pid: Some(100),
        selected_start_time: Some(10),
        selected_name: Some("app.exe".into()),
        ..Default::default()
    };
    state.rebuild_if_needed(1, &[raw_st(100, "app.exe", 1.0, 10, 99)]);
    assert!(state.selected_pid.is_none() && state.selected_start_time.is_none());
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
fn context_menu_kill_arms_confirmation_without_spawning() {
    use crate::modules::cpu::model::ProcessCpuItem;
    use crate::modules::cpu::table_menu::arm_context_menu_kill;
    let mut state = CpuTableState::default();
    let mut item = ProcessCpuItem::new(42, Arc::from("app.exe"), 1.0, 100, None);
    item.start_time = 7;
    arm_context_menu_kill(&mut state, &item, true, &[]);
    assert_eq!(state.selected_pid, Some(42));
    assert!(state.confirm_kill.is_some() && !state.actions_busy());
}
#[test]
fn resolve_group_targets_collects_all_clones() {
    use crate::modules::cpu::{model::ProcessCpuItem, table_menu::resolve_group_targets};
    let mut item = ProcessCpuItem::new(10, Arc::from("chrome.exe"), 1.0, 100, None);
    item.start_time = 1;
    item.clone_count = 3;
    let mut r10 = raw_st(10, "chrome.exe", 1.0, 100, 1);
    r10.creation_time = Some(100);
    r10.exe_path = Some(Arc::from("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"));
    let mut r11 = raw_st(11, "Chrome.exe", 1.0, 100, 2);
    r11.creation_time = Some(200);
    r11.exe_path = Some(Arc::from("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"));
    let mut r12 = raw_st(12, "chrome.exe", 1.0, 100, 3);
    r12.creation_time = Some(300);
    r12.exe_path = Some(Arc::from("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"));
    let rows = vec![r10, r11, r12, raw_st(13, "other.exe", 1.0, 100, 4)];
    let grouped = resolve_group_targets(&item, true, &rows, &CpuTableState::default());
    let mut pids: Vec<_> = grouped.iter().map(|t| t.pid).collect();
    pids.sort_unstable();
    assert_eq!(pids, vec![10, 11, 12]);
    assert_eq!(resolve_group_targets(&item, false, &rows, &CpuTableState::default()).len(), 1);

    // Leader with no resolved exe_path collects only itself.
    let mut none_item = ProcessCpuItem::new(20, Arc::from("noexe.exe"), 1.0, 100, None);
    none_item.start_time = 1;
    none_item.clone_count = 3;
    let mut r20 = raw_st(20, "noexe.exe", 1.0, 100, 1);
    r20.exe_path = None;
    let mut r21 = raw_st(21, "noexe.exe", 1.0, 100, 2);
    r21.exe_path = None;
    let rows_none = vec![r20, r21];
    let none_grouped =
        resolve_group_targets(&none_item, true, &rows_none, &CpuTableState::default());
    assert_eq!(none_grouped.len(), 1);
    assert_eq!(none_grouped[0].pid, 20);
}
#[test]
fn resolve_excludes_same_name_different_exe() {
    use crate::modules::cpu::{model::ProcessCpuItem, table_menu::resolve_group_targets};
    let mut item = ProcessCpuItem::new(10, Arc::from("chrome.exe"), 1.0, 100, None);
    item.start_time = 1;
    item.clone_count = 2;
    item.exe_path = Arc::from("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe");
    let mut legit = raw_st(10, "chrome.exe", 1.0, 100, 1);
    legit.exe_path = Some(Arc::from("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"));
    let mut impostor = raw_st(99, "chrome.exe", 1.0, 100, 2);
    impostor.exe_path = Some(Arc::from("C:\\Temp\\chrome.exe"));
    let v = resolve_group_targets(&item, true, &[legit, impostor], &CpuTableState::default());
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].pid, 10);
}
#[test]
fn grouped_idle_clones_not_cpu_hog_but_hot_clone_is() {
    let mut state = CpuTableState::default();
    let rows: Vec<_> = (0..20).map(|i| raw(100 + i, "clone.exe", 1.5, 10)).collect();
    state.rebuild_if_needed(1, &rows);
    let cached = state.cached_rows().unwrap();
    assert_eq!(cached.len(), 1);
    assert!(!cached[0].is_cpu_hog);
    let mut state2 = CpuTableState::default();
    state2.rebuild_if_needed(1, &[raw(1, "hot.exe", 1.0, 10), raw(2, "hot.exe", 26.0, 10)]);
    assert!(state2.cached_rows().unwrap()[0].is_cpu_hog);
}
#[test]
fn dead_entries_pruned_from_ram_baseline() {
    let mut state = CpuTableState::default();
    let now = std::time::Instant::now();
    let rows = vec![raw(1, "a.exe", 1.0, 100), raw(2, "b.exe", 1.0, 100)];
    state.compute_ram_deltas(&rows, now, true, 1);
    let rows2 = vec![raw(1, "a.exe", 1.0, 100)];
    state.compute_ram_deltas(&rows2, now, false, 1);
    for i in 0..40 {
        state.ram_baseline.insert((1000 + i, 0), (10, now, 0));
    }
    state.compute_ram_deltas(&rows2, now, false, 1);
    assert!(!state.ram_baseline.contains_key(&(2, 0)));
    state.compute_ram_deltas(&[], now, true, 2);
    assert!(state.ram_baseline.is_empty());
}
#[test]
fn rejected_structured_request_does_not_count_pending() {
    use crate::core::action::model::{ActionRequest, ActionScope, ActionVerb};
    use crate::modules::cpu::model::ProcessId;
    let mut state = CpuTableState { force_reject_actions: true, ..Default::default() };
    let request = ActionRequest {
        verb: ActionVerb::Trim,
        scope: ActionScope::Member(ProcessId::new(0, 0)),
        targets: Vec::new(),
        prev_eco: Vec::new(),
    };
    assert!(!state.submit_action_request(request));
    assert!(state.last_action_msg.as_ref().unwrap().0.contains("queue full"));
    assert!(!state.actions_busy());
}

#[test]
fn unavailable_structured_request_does_not_count_pending() {
    use crate::core::action::model::{ActionRequest, ActionScope, ActionVerb};
    use crate::modules::cpu::model::ProcessId;
    let mut state = CpuTableState { force_unavailable_actions: true, ..Default::default() };
    let request = ActionRequest {
        verb: ActionVerb::End,
        scope: ActionScope::Member(ProcessId::new(0, 0)),
        targets: Vec::new(),
        prev_eco: Vec::new(),
    };
    assert!(!state.submit_action_request(request));
    assert!(state.last_action_msg.as_ref().unwrap().0.contains("worker unavailable"));
    assert!(!state.actions_busy());
}

#[test]
fn queue_full_does_not_clear_the_armed_kill() {
    use crate::modules::cpu::table_menu_actions::spawn_kill;
    let mut state = CpuTableState {
        force_reject_actions: true,
        selected_pid: Some(42),
        selected_start_time: Some(7),
        confirm_kill: Some((42, Vec::new(), std::time::Instant::now())),
        ..Default::default()
    };
    spawn_kill(&mut state, Vec::new(), "app".to_owned());
    assert!(state.confirm_kill.is_some(), "a busy worker must not consume the confirmation");
    assert_eq!(state.selected_pid, Some(42), "the row stays selected for the retry");
}

#[test]
fn accepted_end_clears_the_armed_kill() {
    use crate::core::action::ops::FakeOps;
    use crate::core::action::ActionService;
    use crate::modules::cpu::table_menu::GroupTarget;
    use crate::modules::cpu::table_menu_actions::spawn_kill;

    let fake = std::sync::Arc::new(FakeOps::new());
    let mut state = CpuTableState {
        selected_pid: Some(42),
        selected_start_time: Some(7),
        selected_name: Some("app.exe".to_owned()),
        confirm_kill: Some((42, Vec::new(), std::time::Instant::now())),
        actions: Some(ActionService::with_ops(fake)),
        ..Default::default()
    };
    let target = GroupTarget {
        pid: 42,
        name: "app.exe".to_owned(),
        start_time: 7,
        creation_time: Some(10),
        exe_path: None,
    };
    spawn_kill(&mut state, vec![target], "app".to_owned());
    assert!(state.confirm_kill.is_none(), "accepted End must consume the confirmation");
    assert!(state.selected_pid.is_none(), "accepted End must clear the selection");
    assert!(state.actions_busy());
}

#[test]
fn structured_request_is_counted_until_its_report_arrives() {
    use crate::core::action::model::{ActionRequest, ActionScope, ActionVerb};
    use crate::modules::cpu::model::ProcessId;
    let mut state = CpuTableState::default();
    let request = ActionRequest {
        verb: ActionVerb::Trim,
        scope: ActionScope::Member(ProcessId::new(1, 1)),
        targets: Vec::new(),
        prev_eco: Vec::new(),
    };
    assert!(state.submit_action_request(request));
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
fn eco_rollback_restores_prev_and_invalidates() {
    let mut state = CpuTableState::default();
    state.eco_overrides.insert((1, 0), EcoOverride { eco: true, generation: 0 });
    let (tx, rx) = std::sync::mpsc::channel();
    tx.send(("blocked".to_owned(), None, vec![((1, 0), None), ((2, 0), Some(false))])).unwrap();
    state.test_action_rx = Some(rx);
    state.poll_menu_action();
    assert!(
        !state.eco_overrides.contains_key(&(1, 0))
            && state.eco_overrides.get(&(2, 0)).map(|o| o.eco) == Some(false)
            && state.dirty
    );
}

#[test]
fn eco_rollback_restore_respects_fifo_cap_at_512() {
    let mut state = CpuTableState::default();
    for i in 0u32..512 {
        state.record_eco_override(i, i as u64, i % 2 == 0);
    }
    assert_eq!(state.eco_overrides.len(), 512);
    assert_eq!(state.eco_override_order.len(), 512);
    state.apply_eco_rollbacks(&[((0, 0), None)]);
    assert_eq!(state.eco_overrides.len(), 511);
    state.record_eco_override(999, 999, true);
    assert_eq!(state.eco_overrides.len(), 512);
    state.apply_eco_rollbacks(&[((0, 0), Some(false))]);
    assert_eq!(state.eco_overrides.len(), 512);
    assert_eq!(state.eco_override_order.len(), 512);
    assert_eq!(state.eco_overrides.get(&(0, 0)).map(|o| o.eco), Some(false));
    assert_eq!(state.eco_overrides.len(), state.eco_override_order.len());
}

#[test]
fn eco_override_expires_after_the_next_scan() {
    let mut state = CpuTableState { cached_scan_generation: 5, ..Default::default() };
    state.record_eco_override(10, 20, true);
    assert_eq!(state.eco_override(10, 20), Some(true), "applies to the recorded generation");
    state.cached_scan_generation = 6;
    assert_eq!(state.eco_override(10, 20), None, "the next scan is trusted again");
}

#[test]
fn eco_override_change_invalidates_the_table_cache() {
    let mut state = CpuTableState::default();
    let before = state.eco_rev;
    state.record_eco_override(1, 1, true);
    assert_ne!(state.eco_rev, before, "an override must force a rebuild");
    state.apply_eco_rollbacks(&[((1, 1), None)]);
    assert_eq!(state.eco_override(1, 1), None, "a failed action drops the optimistic value");
}

#[test]
fn eco_override_reaches_the_table_after_a_warm_cache() {
    let mut state = CpuTableState::default();
    let rows = vec![raw(1, "a.exe", 1.0, 10)];
    assert!(state.rebuild_if_needed(7, &rows));
    assert!(!state.rebuild_if_needed(7, &rows), "warm cache stays put");
    state.record_eco_override(1, 0, true);
    assert!(state.rebuild_if_needed(7, &rows), "the override must reach the rows");
}
#[test]
fn affinity_and_protected_pid_helpers() {
    assert!(is_protected_pid(0) && is_protected_pid(4) && is_protected_pid(std::process::id()));
    assert!(!is_protected_pid(999_999));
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
#[test]
fn affinity_action_dispatches_through_menu_worker() {
    let mut state = CpuTableState::default();
    let mode = crate::platform::hybrid_cores::AffinityMode::PCores;
    crate::modules::cpu::table_menu_affinity::spawn_affinity(&mut state, vec![], 0x1, 0x2, mode);
    assert!(wait_for_action(&mut state, "Affinity unchanged (no processes)"));
}
