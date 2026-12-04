//! Tests for EcoQoS priority bookkeeping (split from qos.rs).

use super::*;
#[test]
fn pending_eco_fifo_evicts_earliest_at_cap() {
    let slot = PENDING_ECO.get_or_init(|| Mutex::new((HashMap::new(), VecDeque::new())));
    let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
    g.0.clear();
    g.1.clear();
    let (map, order) = &mut *g;
    for i in 0..513u32 {
        crate::util::insert_capped_fifo(map, order, 512, (i, 1), Some(true));
    }
    assert_eq!(g.0.len(), 512);
    assert!(!g.0.contains_key(&(0, 1)));
    assert!(g.0.contains_key(&(1, 1)));
    assert!(g.0.contains_key(&(512, 1)));
    assert_eq!(g.1.front().copied(), Some((1, 1)));
    g.0.clear();
    g.1.clear();
}

#[test]
fn already_idle_target_is_saved_once_and_repeat_enable_keeps_normal() {
    use crate::platform::eco_priority::NORMAL_CLASS;
    assert!(should_store_priority(NORMAL_CLASS, false), "a normal class must be remembered");
    assert!(should_store_priority(0x8000, false), "other classes are remembered verbatim");
    assert!(should_store_priority(IDLE_CLASS, false), "an already-idle target is saved once");
    assert!(!should_store_priority(IDLE_CLASS, true), "a repeat enable keeps the old normal save");
    assert!(should_store_priority(NORMAL_CLASS, true), "a new normal class still updates");
}

#[test]
fn qos_actions_return_structured_process_errors() {
    assert_eq!(trim_process_working_set(4, "System", None, None), Err(ProcessError::Protected));
    assert_eq!(open_process_file_location(4, "System", None, None), Err(ProcessError::Protected));
    assert_eq!(terminate_process(4, "System", None, None), Err(ProcessError::Protected));
    #[cfg(target_os = "windows")]
    assert_eq!(
        trim_process_working_set(123, "app.exe", None, None),
        Err(ProcessError::IdentityMismatch)
    );
    #[cfg(not(target_os = "windows"))]
    assert_eq!(
        set_process_eco_qos(123, "app.exe", None, None, true),
        Err(ProcessError::Unsupported)
    );
}
