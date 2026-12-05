//! Pure tests for fleet list emptiness, status badges, End snapshots and
//! inspection visibility. No egui windows are opened.
use std::sync::Arc;

use crate::core::action::model::{ActionScope, ActionTarget};
use crate::modules::cpu::model::ProcessId;

use super::model::{FleetCoverage, FleetKey, FleetMember, FleetRow};
use super::view_actions::{end_modal_action, EndModalAction, FleetScope};
use super::view_row::{eco_status_text, status_candidates, status_chips, ChipKind};
use super::view_state::{
    end_snapshot, fleet_empty_text, FleetFilter, FleetSelection, FleetsViewState,
};

fn member(pid: u32, name: &str, eco: Option<bool>, protected: bool) -> FleetMember {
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
        suspended: false,
        is_hog: false,
        leak_rate: None,
        creation_time: Some(1),
        exe_path: Some(Arc::from("C:\\app.exe")),
        user: None,
        parent_pid: None,
        protected,
    }
}

fn fleet(name: &str, members: Vec<FleetMember>) -> FleetRow {
    let count = members.len();
    let total = count.min(u16::MAX as usize) as u16;
    let protected_count = members.iter().filter(|m| m.protected).count();
    let eco = members.iter().any(|m| m.eco == Some(true));
    let eco_mixed = eco && members.iter().any(|m| m.eco == Some(false));
    FleetRow {
        key: FleetKey { exe_path: None, name_lower: Arc::from(name), user: None },
        display_name: Arc::from(name),
        count,
        cpu_pct: 0.0,
        ram_bytes: 0,
        disk_read_mb_s: 0.0,
        disk_write_mb_s: 0.0,
        gpu_pct: None,
        eco,
        eco_mixed,
        hog_count: 0,
        leak_count: 0,
        suspended_count: 0,
        protected_count,
        outliers: Arc::from(Vec::new()),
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
fn empty_list_wording_distinguishes_awaiting_matches_and_no_fleets() {
    assert_eq!(fleet_empty_text(true, 0, 0), Some("Awaiting telemetry"));
    assert_eq!(fleet_empty_text(false, 0, 0), Some("No fleets"));
    assert_eq!(fleet_empty_text(false, 3, 0), Some("No matches"));
    assert_eq!(fleet_empty_text(false, 3, 2), None);
    assert_eq!(fleet_empty_text(true, 3, 2), None, "visible rows always win");
}

#[test]
fn eco_status_names_all_eco_mixed_and_none() {
    let all = fleet(
        "app",
        vec![member(1, "a.exe", Some(true), false), member(2, "a.exe", Some(true), false)],
    );
    assert_eq!(eco_status_text(&all), Some("ECO 2".to_owned()));

    let mixed = fleet(
        "app",
        vec![member(3, "a.exe", Some(true), false), member(4, "a.exe", Some(false), false)],
    );
    assert!(mixed.eco_mixed);
    assert_eq!(eco_status_text(&mixed), Some("ECO MIX".to_owned()));

    let partial =
        fleet("app", vec![member(5, "a.exe", Some(true), false), member(6, "a.exe", None, false)]);
    assert_eq!(eco_status_text(&partial), Some("ECO 1".to_owned()));

    let none = fleet("app", vec![member(7, "a.exe", None, false)]);
    assert_eq!(eco_status_text(&none), None);
}

#[test]
fn status_chips_keep_protection_and_hog_leak_on_a_wide_cell() {
    let mut protected = fleet(
        "svchost",
        vec![member(1, "svchost.exe", None, true), member(2, "svchost.exe", None, true)],
    );
    protected.hog_count = 1;
    protected.leak_count = 1;
    let (chips, overflow) = status_chips(&protected, 150.0);
    let labels: Vec<&str> = chips.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(labels, vec!["SYS PROT", "HOG 1", "LEAK 1"]);
    assert_eq!(overflow, 0);
    assert_eq!(chips[0].1, ChipKind::Protected);
}

#[test]
fn status_chips_report_overflow_instead_of_silently_dropping_badges() {
    let mut protected = fleet(
        "svchost",
        vec![member(1, "svchost.exe", None, true), member(2, "svchost.exe", None, true)],
    );
    protected.hog_count = 1;
    protected.leak_count = 1;
    protected.suspended_count = 1;
    let candidates = status_candidates(&protected).len();
    assert_eq!(candidates, 4);

    let (chips, overflow) = status_chips(&protected, 60.0);
    assert!(overflow > 0, "a narrow cell must report hidden badges");
    assert_eq!(chips.len() + overflow, candidates);

    for width in [0.0_f32, 30.0, 60.0, 80.0, 150.0, 400.0] {
        let (chips, overflow) = status_chips(&protected, width);
        assert_eq!(chips.len() + overflow, candidates, "width {width} lost a badge");
    }
}

#[test]
fn end_snapshot_keeps_its_scope_when_the_live_scope_changes() {
    for (scope, label) in [
        (FleetScope::Fleet, "Fleet"),
        (FleetScope::Outlier, "Outlier"),
        (FleetScope::Member, "Member"),
    ] {
        let snapshot = end_snapshot(scope, ActionScope::Fleet(7), vec![target(10, "a.exe")]);
        assert_eq!(snapshot.scope_label(), label);
    }

    let targets = vec![target(10, "a.exe"), target(11, "b.exe")];
    let mut state = FleetsViewState {
        pending_end: Some(end_snapshot(FleetScope::Fleet, ActionScope::Fleet(7), targets.clone())),
        ..Default::default()
    };
    state.scope = FleetScope::Member;
    let stored = state.pending_end.as_ref().expect("pending snapshot");
    assert_eq!(stored.scope_label(), "Fleet");
    assert_eq!(stored.targets, targets);
}

#[test]
fn escape_closes_the_end_modal_and_wins_over_the_buttons() {
    assert_eq!(end_modal_action(false, false, true), EndModalAction::Close);
    assert_eq!(end_modal_action(true, false, true), EndModalAction::Close);
    assert_eq!(end_modal_action(false, true, false), EndModalAction::Close);
    assert_eq!(end_modal_action(true, false, false), EndModalAction::Submit);
    assert_eq!(end_modal_action(false, false, false), EndModalAction::Stay);
}

#[test]
fn focus_member_clears_filter_and_search_before_revealing_the_row() {
    let rows = vec![
        fleet("alpha", vec![member(1, "a.exe", None, false)]),
        fleet("beta", vec![member(2, "b.exe", None, false)]),
    ];
    let id = ProcessId::new(2, 1);
    let mut state = FleetsViewState {
        filter: FleetFilter::Outliers,
        search: "no-such-name".to_owned(),
        ..Default::default()
    };
    assert!(state.focus_member(&rows, id));
    assert_eq!(state.filter, FleetFilter::All);
    assert!(state.search.is_empty());
    assert!(state.expanded.contains(&rows[1].key));
    assert_eq!(state.selected, Some(FleetSelection::Member(id)));
    assert_eq!(state.scroll_to_member, Some(id));

    state.filter = FleetFilter::Outliers;
    state.search = "still-here".to_owned();
    assert!(!state.focus_member(&rows, ProcessId::new(2, 999)));
    assert_eq!(state.filter, FleetFilter::Outliers, "a failed focus changes nothing");
    assert_eq!(state.search, "still-here");
}
