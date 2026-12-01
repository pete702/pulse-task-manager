//! One-shot snapshot for the open CPU row context menu.
use crate::modules::cpu::model::{ProcessCpuItem, RawProcessCpuRow};
use crate::modules::cpu::table_menu::{resolve_group_targets, GroupTarget};
use crate::modules::cpu::table_state::CpuTableState;
use eframe::egui;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct MenuSnapshot {
    pub pid: u32,
    pub start_time: u64,
    pub group_clones: bool,
    pub targets: Vec<GroupTarget>,
    pub suspended: Option<bool>,
}

fn snapshot_id() -> egui::Id {
    egui::Id::new("pulse_cpu_row_menu_snapshot")
}

pub(crate) fn matches(
    snapshot: &MenuSnapshot,
    pid: u32,
    start_time: u64,
    group_clones: bool,
) -> bool {
    snapshot.pid == pid
        && snapshot.start_time == start_time
        && snapshot.group_clones == group_clones
}

/// Resolves the clone group and suspension state once per open menu, not per frame.
pub(crate) fn snapshot_for(
    ui: &egui::Ui,
    item: &ProcessCpuItem,
    raw: &[RawProcessCpuRow],
    state: &CpuTableState,
) -> MenuSnapshot {
    if let Some(snapshot) = ui.ctx().data(|d| d.get_temp::<MenuSnapshot>(snapshot_id())) {
        if matches(&snapshot, item.pid, item.start_time, state.group_clones) {
            return snapshot;
        }
    }
    let targets = resolve_group_targets(item, state.group_clones, raw, state);
    let susp: std::collections::HashSet<(u32, u64)> =
        crate::platform::suspend::suspended_pairs().into_iter().collect();
    let flags: Vec<bool> = targets
        .iter()
        .map(|t| t.creation_time.is_some_and(|ct| susp.contains(&(t.pid, ct))))
        .collect();
    let suspended = crate::modules::cpu::table_menu_proc::merged_suspended(&flags);
    let snapshot = MenuSnapshot {
        pid: item.pid,
        start_time: item.start_time,
        group_clones: state.group_clones,
        targets,
        suspended,
    };
    ui.ctx().data_mut(|d| d.insert_temp(snapshot_id(), snapshot.clone()));
    snapshot
}

pub(crate) fn clear_menu_snapshot(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove_temp::<MenuSnapshot>(snapshot_id()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_matches_only_the_same_row_and_grouping() {
        let snap = MenuSnapshot {
            pid: 7,
            start_time: 11,
            group_clones: true,
            targets: Vec::new(),
            suspended: None,
        };
        assert!(matches(&snap, 7, 11, true));
        assert!(!matches(&snap, 8, 11, true), "another PID rebuilds");
        assert!(!matches(&snap, 7, 12, true), "PID reuse rebuilds");
        assert!(!matches(&snap, 7, 11, false), "grouping change rebuilds");
    }
}
