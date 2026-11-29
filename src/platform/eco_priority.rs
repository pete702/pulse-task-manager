//! Pure EcoQoS priority decisions and the shared pending-EcoQoS key.
#[cfg(any(target_os = "windows", test))]
pub(crate) const IDLE_CLASS: u32 = 0x0000_0040;
#[cfg(any(target_os = "windows", test))]
pub(crate) const NORMAL_CLASS: u32 = 0x0000_0020;

/// Enabling lowers to IDLE; an already-idle target needs no priority write at all.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn enable_priority_target(current: u32) -> Option<u32> {
    (current != IDLE_CLASS).then_some(IDLE_CLASS)
}

/// Disabling restores the saved class. With no saved entry (never stored or FIFO-evicted) it
/// only lifts IDLE to NORMAL and never writes IDLE_PRIORITY_CLASS.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn disable_priority_target(saved: Result<u32, String>, current: u32) -> Option<u32> {
    match saved {
        Ok(class) => (class != current).then_some(class),
        Err(_) => (current == IDLE_CLASS).then_some(NORMAL_CLASS),
    }
}

/// PENDING_ECO key shared with the CPU collector: `(pid, unix start seconds)`.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn eco_key(pid: u32, creation_time: u64) -> (u32, u64) {
    (pid, super::suspend_identity::filetime_to_unix_secs(creation_time))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enable_lowers_once_and_disable_restores_saved_class() {
        assert_eq!(enable_priority_target(NORMAL_CLASS), Some(IDLE_CLASS));
        assert_eq!(enable_priority_target(IDLE_CLASS), None);
        assert_eq!(disable_priority_target(Ok(NORMAL_CLASS), IDLE_CLASS), Some(NORMAL_CLASS));
        assert_eq!(disable_priority_target(Ok(IDLE_CLASS), IDLE_CLASS), None);
    }

    #[test]
    fn evicted_entry_never_forces_idle() {
        assert_eq!(disable_priority_target(Err("missing".into()), IDLE_CLASS), Some(NORMAL_CLASS));
        assert_eq!(disable_priority_target(Err("missing".into()), NORMAL_CLASS), None);
        assert_eq!(disable_priority_target(Err("missing".into()), 0x8000), None);
    }

    #[test]
    fn pending_key_uses_unix_start_seconds() {
        const TICKS: u64 = 10_000_000;
        const EPOCH: u64 = 11_644_473_600;
        assert_eq!(eco_key(4242, (EPOCH + 3600) * TICKS), (4242, 3600));
    }
}
