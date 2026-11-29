//! Suspend/Resume menu actions extracted from the CPU row menu.
use crate::modules::cpu::table_menu::GroupTarget;
use crate::modules::cpu::table_state::CpuTableState;
use std::time::Instant;

/// True when this exact (pid, FILETIME) pair is already frozen by PULSE.
fn already_suspended(t: &GroupTarget) -> bool {
    crate::platform::suspend::is_process_suspended(t.pid, t.creation_time.unwrap_or(0))
}

/// Mixed clone groups: act only on targets that are not already in the wanted state.
fn should_act(suspended: bool, resume: bool) -> bool {
    suspended == resume
}

fn spawn_suspend_resume(
    state: &mut CpuTableState,
    targets: Vec<GroupTarget>,
    name: String,
    resume: bool,
) {
    let total = targets.len();
    state.last_action_msg = Some(("Working...".to_owned(), Instant::now()));
    state.spawn_menu_action(move || {
        let (mut ok, mut last) = (0, String::new());
        for t in targets {
            // Mixed clone groups: only suspend running targets, only resume suspended ones.
            if !should_act(already_suspended(&t), resume) {
                ok += 1;
                continue;
            }
            let path = t.exe_path.as_deref().unwrap_or("");
            let r = if resume {
                crate::platform::suspend::resume_process_verified(
                    t.pid,
                    t.start_time,
                    t.creation_time,
                    path,
                    &t.name,
                )
            } else {
                crate::platform::suspend::suspend_process_verified(
                    t.pid,
                    t.start_time,
                    t.creation_time,
                    path,
                    &t.name,
                )
            };
            ok += usize::from(r.ok);
            last = if r.ok { last } else { r.message };
        }
        let m = if total == 1 {
            if ok == 1 {
                let done = if resume { "Process resumed" } else { "Process suspended" };
                done.to_owned()
            } else if resume {
                format!("Resume blocked: {last}")
            } else {
                format!("Suspend blocked: {last}")
            }
        } else if resume {
            format!("Resumed {ok}/{total} processes in {name}")
        } else {
            format!("Suspended {ok}/{total} processes in {name}")
        };
        (m, None, Vec::new())
    });
}

pub(crate) fn spawn_suspend(state: &mut CpuTableState, targets: Vec<GroupTarget>, name: String) {
    spawn_suspend_resume(state, targets, name, false);
}

pub(crate) fn spawn_resume(state: &mut CpuTableState, targets: Vec<GroupTarget>, name: String) {
    spawn_suspend_resume(state, targets, name, true);
}

#[cfg(test)]
mod tests {
    use super::should_act;

    #[test]
    fn mixed_groups_act_only_in_the_wanted_direction() {
        assert!(should_act(false, false), "running target must be suspended");
        assert!(!should_act(true, false), "frozen target must not be suspended twice");
        assert!(should_act(true, true), "frozen target must be resumed");
        assert!(!should_act(false, true), "running target must not be resumed");
    }
}
