//! Kill confirmation modal helpers and protected PID guards.

pub(crate) fn is_protected_pid(pid: u32) -> bool {
    pid == 0 || pid == 4 || pid == std::process::id()
}

pub fn termination_status(
    ok: usize,
    total: usize,
    skipped_protected: usize,
    last_err: &str,
) -> String {
    if skipped_protected > 0 && ok == 0 && total == skipped_protected {
        return "Skipped protected/self process".to_owned();
    }
    if total <= 1 {
        if ok == 1 {
            "Task ended".to_owned()
        } else if skipped_protected > 0 {
            "Skipped protected/self process".to_owned()
        } else if last_err.is_empty() {
            "End blocked".to_owned()
        } else {
            format!("End blocked: {last_err}")
        }
    } else if skipped_protected > 0 {
        format!("Terminated {ok}/{total} (skipped {skipped_protected} protected/self)")
    } else {
        format!("Terminated {ok}/{total} processes")
    }
}

/// Summary for a clone-group terminate: a partial failure keeps its reason visible.
pub(crate) fn group_termination_status(
    ok: usize,
    total: usize,
    skipped_protected: usize,
    name: &str,
    last_err: &str,
) -> String {
    let failed = total.saturating_sub(ok + skipped_protected);
    if failed > 0 {
        return format!(
            "Terminated {ok}/{total} processes in {name} (skipped {skipped_protected} protected/self, failed {failed}: {last_err})"
        );
    }
    if skipped_protected > 0 {
        if ok == 0 {
            return "Skipped protected/self process".to_owned();
        }
        return format!(
            "Terminated {ok}/{total} processes in {name} group (skipped {skipped_protected} protected/self)"
        );
    }
    format!("Terminated {ok}/{total} processes in {name} group")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_termination_reports_partial_failures() {
        assert_eq!(
            group_termination_status(3, 5, 1, "app", "Access denied"),
            "Terminated 3/5 processes in app (skipped 1 protected/self, failed 1: Access denied)"
        );
        assert_eq!(
            group_termination_status(5, 5, 0, "app", ""),
            "Terminated 5/5 processes in app group"
        );
        assert_eq!(
            group_termination_status(4, 5, 1, "app", ""),
            "Terminated 4/5 processes in app group (skipped 1 protected/self)"
        );
        assert_eq!(group_termination_status(0, 2, 2, "app", ""), "Skipped protected/self process");
    }
}
