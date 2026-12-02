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

/// Suspension state across a clone group: None when members disagree (mixed).
pub(crate) fn merged_suspended(flags: &[bool]) -> Option<bool> {
    let first = *flags.first()?;
    flags.iter().all(|f| *f == first).then_some(first)
}

/// Honest summary: no-ops are reported as "already ...", never as fresh work.
fn suspend_summary(
    resume: bool,
    total: usize,
    ok: usize,
    already: usize,
    name: &str,
    last: &str,
) -> String {
    let (past, done, blocked) = if resume {
        ("Resumed", "Already running", "Resume blocked")
    } else {
        ("Suspended", "Already suspended", "Suspend blocked")
    };
    let failed = total.saturating_sub(ok + already);
    if total == 1 {
        if ok == 1 {
            return if resume { "Process resumed" } else { "Process suspended" }.to_owned();
        }
        if already == 1 && failed == 0 {
            return done.to_owned();
        }
        return format!("{blocked}: {last}");
    }
    if failed == 0 {
        if already == 0 {
            return format!("{past} {ok}/{total} processes in {name}");
        }
        if ok == 0 {
            return format!("{done} ({already})");
        }
        return format!("{past} {ok}, already {already} of {total} in {name}");
    }
    format!("{past} {ok}/{total} in {name}, already {already}, failed {failed}: {last}")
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
        let (mut ok, mut already, mut last) = (0, 0, String::new());
        for t in targets {
            // Mixed clone groups: only suspend running targets, only resume suspended ones.
            if !should_act(already_suspended(&t), resume) {
                already += 1;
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
        let m = suspend_summary(resume, total, ok, already, &name, &last);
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
    use super::{merged_suspended, should_act, suspend_summary};

    #[test]
    fn merged_suspended_detects_mixed_groups() {
        assert_eq!(merged_suspended(&[true, true, true]), Some(true));
        assert_eq!(merged_suspended(&[false, false]), Some(false));
        assert_eq!(merged_suspended(&[true, false]), None, "mixed group is never one state");
        assert_eq!(merged_suspended(&[]), None);
    }

    #[test]
    fn mixed_groups_act_only_in_the_wanted_direction() {
        assert!(should_act(false, false), "running target must be suspended");
        assert!(!should_act(true, false), "frozen target must not be suspended twice");
        assert!(should_act(true, true), "frozen target must be resumed");
        assert!(!should_act(false, true), "running target must not be resumed");
    }

    #[test]
    fn summary_counts_no_ops_as_already() {
        assert_eq!(suspend_summary(false, 5, 0, 5, "app", ""), "Already suspended (5)");
        assert_eq!(suspend_summary(true, 5, 0, 5, "app", ""), "Already running (5)");
        assert_eq!(
            suspend_summary(false, 5, 2, 3, "app", ""),
            "Suspended 2, already 3 of 5 in app"
        );
        assert_eq!(suspend_summary(true, 5, 2, 3, "app", ""), "Resumed 2, already 3 of 5 in app");
        assert_eq!(suspend_summary(false, 3, 3, 0, "app", ""), "Suspended 3/3 processes in app");
        assert_eq!(suspend_summary(true, 1, 0, 1, "app", ""), "Already running");
        assert_eq!(suspend_summary(false, 1, 1, 0, "app", ""), "Process suspended");
        assert_eq!(suspend_summary(false, 1, 0, 0, "app", "denied"), "Suspend blocked: denied");
        assert_eq!(
            suspend_summary(false, 3, 0, 1, "app", "Access denied"),
            "Suspended 0/3 in app, already 1, failed 2: Access denied",
            "a partial failure must not hide behind the already-suspended count"
        );
    }
}
