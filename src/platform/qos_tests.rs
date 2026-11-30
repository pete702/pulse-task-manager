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
fn repeat_enable_never_saves_idle_as_the_restore_target() {
    use crate::platform::eco_priority::NORMAL_CLASS;
    assert!(should_save_orig_priority(NORMAL_CLASS), "a normal class must be remembered");
    assert!(should_save_orig_priority(0x8000), "other classes are remembered verbatim");
    assert!(!should_save_orig_priority(IDLE_CLASS), "an already-idle target keeps its old save");
}
