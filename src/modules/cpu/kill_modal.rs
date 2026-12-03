//! Kill confirmation modal helpers and protected PID guards.

pub(crate) fn is_protected_pid(pid: u32) -> bool {
    pid == 0 || pid == 4 || pid == std::process::id()
}
