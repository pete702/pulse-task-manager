//! Suspend/Resume menu actions extracted from the CPU row menu.
use crate::core::action::model::{ActionRequest, ActionVerb};
use crate::modules::cpu::table_menu::GroupTarget;
use crate::modules::cpu::table_menu_actions::{action_target, member_scope};
use crate::modules::cpu::table_state::CpuTableState;

/// Suspension state across a clone group: None when members disagree (mixed).
pub(crate) fn merged_suspended(flags: &[bool]) -> Option<bool> {
    let first = *flags.first()?;
    flags.iter().all(|f| *f == first).then_some(first)
}

fn spawn_suspend_resume(state: &mut CpuTableState, targets: Vec<GroupTarget>, verb: ActionVerb) {
    let scope = member_scope(state, &targets);
    let action_targets: Vec<_> = targets.iter().map(action_target).collect();
    state.submit_action_request(ActionRequest {
        verb,
        scope,
        targets: action_targets,
        prev_eco: Vec::new(),
    });
}

pub(crate) fn spawn_suspend(state: &mut CpuTableState, targets: Vec<GroupTarget>, _name: String) {
    spawn_suspend_resume(state, targets, ActionVerb::Freeze);
}

pub(crate) fn spawn_resume(state: &mut CpuTableState, targets: Vec<GroupTarget>, _name: String) {
    spawn_suspend_resume(state, targets, ActionVerb::Thaw);
}

#[cfg(test)]
mod tests {
    use super::merged_suspended;

    #[test]
    fn merged_suspended_detects_mixed_groups() {
        assert_eq!(merged_suspended(&[true, true, true]), Some(true));
        assert_eq!(merged_suspended(&[false, false]), Some(false));
        assert_eq!(merged_suspended(&[true, false]), None, "mixed group is never one state");
        assert_eq!(merged_suspended(&[]), None);
    }
}
