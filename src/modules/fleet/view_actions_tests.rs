//! Pure tests for Fleet action scopes, verb toggles and report text.
use std::sync::Arc;

use crate::core::action::model::{
    ActionOutcome, ActionReport, ActionScope, ActionStatus, ActionTarget, ActionVerb, SkipReason,
};
use crate::modules::cpu::model::ProcessId;
use crate::modules::cpu::table_state::CpuTableState;
use crate::modules::fleet::model::{
    FleetCoverage, FleetKey, FleetMember, FleetRow, Outlier, OutlierKind,
};
use crate::modules::fleet::view_action_ui::{request_end, run_verb};
use crate::modules::fleet::view_state::{FleetSelection, FleetsViewState};

use super::{
    action_members, action_targets, disabled_reason, fleet_scope_id, freeze_verb,
    members_all_protected, outcome_line, quiet_verb, report_line, request_for, request_scope,
    FleetScope,
};

fn member(pid: u32, name: &str, eco: Option<bool>, suspended: bool) -> FleetMember {
    FleetMember {
        id: ProcessId::new(pid, 1),
        pid,
        name: Arc::from(name),
        cpu_pct: 0.0,
        raw_cpu_pct: 0.0,
        ram_bytes: 0,
        delta_bytes_per_sec: 0,
        disk_read_mb_s: 0.0,
        disk_write_mb_s: 0.0,
        gpu_pct: None,
        eco,
        suspended,
        is_hog: false,
        leak_rate: None,
        creation_time: Some(1),
        exe_path: Some(Arc::from("C:\\app.exe")),
        user: None,
        parent_pid: None,
        protected: false,
    }
}

fn protected_member(pid: u32, name: &str) -> FleetMember {
    let mut m = member(pid, name, None, false);
    m.protected = true;
    m
}

fn outlier(pid: u32) -> Outlier {
    Outlier {
        member: ProcessId::new(pid, 1),
        kind: OutlierKind::Cpu,
        share: 0.8,
        value: 50.0,
        reason: Arc::from("cpu share"),
    }
}

fn fleet(name: &str, members: Vec<FleetMember>, outliers: Vec<Outlier>) -> FleetRow {
    let count = members.len();
    let total = count.min(u16::MAX as usize) as u16;
    let protected_count = members.iter().filter(|m| m.protected).count();
    FleetRow {
        key: FleetKey { exe_path: None, name_lower: Arc::from(name), user: None },
        display_name: Arc::from(name),
        count,
        cpu_pct: 0.0,
        ram_bytes: 0,
        disk_read_mb_s: 0.0,
        disk_write_mb_s: 0.0,
        gpu_pct: None,
        eco: false,
        eco_mixed: false,
        hog_count: 0,
        leak_count: 0,
        suspended_count: 0,
        protected_count,
        outliers: Arc::from(outliers),
        members: Arc::from(members),
        coverage: FleetCoverage {
            cpu_measured: total,
            ram_measured: total,
            disk_measured: total,
            gpu_measured: 0,
            total,
        },
    }
}

fn target(pid: u32, name: &str) -> ActionTarget {
    ActionTarget {
        id: ProcessId::new(pid, 1),
        pid,
        name: Arc::from(name),
        creation_time: Some(1),
        exe_path: Some(Arc::from("C:\\app.exe")),
    }
}

#[test]
fn fleet_scope_targets_every_member_in_display_order() {
    let row = fleet(
        "app",
        vec![member(10, "a.exe", None, false), member(11, "b.exe", None, true)],
        vec![],
    );
    let selected = Some(FleetSelection::Fleet(row.key.clone()));
    let fleets = vec![row];
    let targets = action_targets(&fleets, &selected, FleetScope::Fleet);
    let pids: Vec<u32> = targets.iter().map(|t| t.pid).collect();
    assert_eq!(pids, vec![10, 11]);
    assert_eq!(targets[0].name.as_ref(), "a.exe");
    assert_eq!(targets[0].creation_time, Some(1));
}

#[test]
fn member_selection_resolves_both_its_fleet_and_the_member() {
    let row = fleet(
        "app",
        vec![member(10, "a.exe", None, false), member(11, "b.exe", None, false)],
        vec![],
    );
    let fleets = vec![row];
    let selected = Some(FleetSelection::Member(ProcessId::new(11, 1)));
    let fleet_targets = action_targets(&fleets, &selected, FleetScope::Fleet);
    let fleet_pids: Vec<u32> = fleet_targets.iter().map(|t| t.pid).collect();
    assert_eq!(fleet_pids, vec![10, 11]);
    let member_targets = action_targets(&fleets, &selected, FleetScope::Member);
    let member_pids: Vec<u32> = member_targets.iter().map(|t| t.pid).collect();
    assert_eq!(member_pids, vec![11]);
}

#[test]
fn outlier_scope_takes_only_the_first_outlier() {
    let row = fleet(
        "app",
        vec![member(10, "a.exe", None, false), member(11, "b.exe", None, false)],
        vec![outlier(11), outlier(10)],
    );
    let selected = Some(FleetSelection::Fleet(row.key.clone()));
    let fleets = vec![row];
    let targets = action_targets(&fleets, &selected, FleetScope::Outlier);
    let pids: Vec<u32> = targets.iter().map(|t| t.pid).collect();
    assert_eq!(pids, vec![11]);
}

#[test]
fn unresolvable_scopes_return_no_targets() {
    let row = fleet("app", vec![member(10, "a.exe", None, false)], vec![]);
    let fleets = vec![row.clone()];
    assert!(action_targets(&fleets, &None, FleetScope::Fleet).is_empty());
    assert!(action_targets(&fleets, &None, FleetScope::Outlier).is_empty());
    assert!(action_targets(&fleets, &None, FleetScope::Member).is_empty());
    let fleet_selected = Some(FleetSelection::Fleet(row.key.clone()));
    assert!(action_targets(&fleets, &fleet_selected, FleetScope::Outlier).is_empty());
    assert!(action_targets(&fleets, &fleet_selected, FleetScope::Member).is_empty());
    let missing = Some(FleetSelection::Member(ProcessId::new(99, 1)));
    assert!(action_targets(&fleets, &missing, FleetScope::Member).is_empty());
}

#[test]
fn freeze_becomes_thaw_only_when_every_target_is_suspended() {
    assert_eq!(freeze_verb(&[true, true]), ActionVerb::Thaw);
    assert_eq!(freeze_verb(&[true, false]), ActionVerb::Freeze);
    assert_eq!(freeze_verb(&[false]), ActionVerb::Freeze);
    assert_eq!(freeze_verb(&[]), ActionVerb::Freeze);
}

#[test]
fn quiet_becomes_unquiet_only_when_every_target_is_eco() {
    assert_eq!(quiet_verb(&[Some(true), Some(true)]), ActionVerb::Unquiet);
    assert_eq!(quiet_verb(&[Some(true), None]), ActionVerb::Quiet);
    assert_eq!(quiet_verb(&[Some(false)]), ActionVerb::Quiet);
    assert_eq!(quiet_verb(&[]), ActionVerb::Quiet);
}

#[test]
fn prev_eco_alignment_follows_member_order() {
    let row = fleet(
        "app",
        vec![
            member(10, "a.exe", None, false),
            member(11, "b.exe", Some(true), false),
            member(12, "c.exe", Some(false), false),
        ],
        vec![],
    );
    let selected = Some(FleetSelection::Fleet(row.key.clone()));
    let fleets = vec![row];
    let members = action_members(&fleets, &selected, FleetScope::Fleet);
    let prev: Vec<Option<bool>> = members.iter().map(|m| m.eco).collect();
    let targets = action_targets(&fleets, &selected, FleetScope::Fleet);
    assert_eq!(prev, vec![None, Some(true), Some(false)]);
    assert_eq!(prev.len(), targets.len());
    let pids: Vec<u32> = targets.iter().map(|t| t.pid).collect();
    assert_eq!(pids, vec![10, 11, 12]);
}

#[test]
fn disabled_reasons_cover_busy_and_empty_scopes() {
    let targets = vec![target(10, "a.exe")];
    assert_eq!(
        disabled_reason(FleetScope::Fleet, &[], false, false),
        Some("Select a fleet, outlier or member")
    );
    assert_eq!(disabled_reason(FleetScope::Outlier, &[], false, false), Some("No outlier"));
    assert_eq!(disabled_reason(FleetScope::Member, &[], false, false), Some("No member selected"));
    assert_eq!(disabled_reason(FleetScope::Fleet, &targets, true, false), Some("Working..."));
    assert_eq!(disabled_reason(FleetScope::Fleet, &targets, false, false), None);
}

#[test]
fn disabled_reason_prioritizes_busy_then_protection_then_empty() {
    let targets = vec![target(10, "svchost.exe")];
    assert_eq!(disabled_reason(FleetScope::Fleet, &targets, true, true), Some("Working..."));
    assert_eq!(
        disabled_reason(FleetScope::Fleet, &targets, false, true),
        Some("System protected - Windows blocks these actions")
    );
    assert_eq!(
        disabled_reason(FleetScope::Fleet, &[], false, true),
        Some("System protected - Windows blocks these actions")
    );
}

#[test]
fn members_all_protected_needs_a_nonempty_all_protected_slice() {
    let first = protected_member(10, "svchost.exe");
    let second = protected_member(11, "svchost.exe");
    let normal = member(12, "app.exe", None, false);
    assert!(!members_all_protected(&[]));
    assert!(members_all_protected(&[&first, &second]));
    assert!(!members_all_protected(&[&first, &normal]));
}

#[test]
fn all_protected_fleet_has_no_outlier_target_and_never_submits() {
    let row = fleet(
        "svchost",
        vec![protected_member(10, "svchost.exe"), protected_member(11, "svchost.exe")],
        vec![outlier(10)],
    );
    let selected = Some(FleetSelection::Fleet(row.key.clone()));
    let fleets = vec![row.clone()];
    assert!(action_targets(&fleets, &selected, FleetScope::Outlier).is_empty());

    let mut state =
        FleetsViewState { selected: Some(FleetSelection::Fleet(row.key)), ..Default::default() };
    let mut cpu = CpuTableState::default();
    run_verb(&fleets, &state, &mut cpu, ActionVerb::Trim);
    assert!(!cpu.actions_busy());
    assert!(cpu.last_action_msg.is_none());
    request_end(&fleets, &mut state);
    assert!(state.pending_end.is_none());
}

#[test]
fn request_for_keeps_scope_and_eco_alignment() {
    let one = target(10, "a.exe");
    let scope = ActionScope::Fleet(42);
    let request = request_for(ActionVerb::Quiet, scope, vec![one.clone()], vec![Some(true)]);
    assert_eq!(request.verb, ActionVerb::Quiet);
    assert_eq!(request.scope, ActionScope::Fleet(42));
    assert_eq!(request.targets.len(), 1);
    assert_eq!(request.prev_eco, vec![Some(true)]);
    assert!(request_scope(&[], &None, FleetScope::Fleet).is_none());

    let rows = vec![fleet("app", vec![member(10, "a.exe", None, false)], vec![])];
    let selected = Some(FleetSelection::Fleet(rows[0].key.clone()));
    assert_eq!(
        request_scope(&rows, &selected, FleetScope::Fleet),
        Some(ActionScope::Fleet(fleet_scope_id(&rows[0].key)))
    );
    assert!(request_scope(&rows, &selected, FleetScope::Outlier).is_none());
    let member_selected = Some(FleetSelection::Member(ProcessId::new(10, 1)));
    assert_eq!(
        request_scope(&rows, &member_selected, FleetScope::Member),
        Some(ActionScope::Member(ProcessId::new(10, 1)))
    );
}

#[test]
fn outcome_lines_cover_ok_skipped_and_failed() {
    let ok = ActionOutcome {
        target: target(42, "app.exe"),
        status: ActionStatus::Ok,
        detail: "done".to_owned(),
        reclaimed_bytes: Some(9),
        eco_prev: None,
    };
    assert_eq!(outcome_line(&ok), "app.exe (42): ok");
    let skipped = ActionOutcome {
        target: target(43, "app.exe"),
        status: ActionStatus::Skipped(SkipReason::Protected),
        detail: "protected: denied".to_owned(),
        reclaimed_bytes: None,
        eco_prev: None,
    };
    assert_eq!(outcome_line(&skipped), "app.exe (43): skipped: protected");
    let failed = ActionOutcome {
        target: target(44, "app.exe"),
        status: ActionStatus::Failed("access denied".to_owned()),
        detail: "access denied".to_owned(),
        reclaimed_bytes: None,
        eco_prev: None,
    };
    assert_eq!(outcome_line(&failed), "app.exe (44): failed: access denied");
}

#[test]
fn report_line_uses_the_summary_without_inventing_counts() {
    let report = ActionReport {
        verb: ActionVerb::Trim,
        scope: ActionScope::Member(ProcessId::new(10, 1)),
        total: 3,
        ok: 2,
        skipped: 1,
        failed: 0,
        reclaimed_bytes: 1024,
        outcomes: Vec::new(),
        undo: None,
        eco_enable: None,
        summary: "Trim: 2/3 ok, 1 skipped, 1024 bytes reclaimed".to_owned(),
    };
    assert_eq!(report_line(&report), "Last: Trim: 2/3 ok, 1 skipped, 1024 bytes reclaimed");
}
