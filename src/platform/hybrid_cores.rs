//! Hybrid CPU detection (Windows only).
use std::sync::OnceLock;

#[cfg(all(test, target_os = "windows"))]
pub(crate) use super::hybrid_core_detect::{
    parse_core_records, read_record, GroupAffinity, LogicalProcessorInfoEx, ProcessorRelationship,
    REL,
};

/// Pure helper: split physical-core masks into P-core and E-core masks.
#[cfg(any(target_os = "windows", test))]
pub fn compute_hybrid_masks(cores: &[(u8, usize)], total: usize) -> Option<(usize, usize)> {
    if total == 0 || total > 64 || cores.is_empty() {
        return None;
    }
    let min_class = cores.iter().map(|c| c.0).min()?;
    let max_class = cores.iter().map(|c| c.0).max()?;
    if min_class == max_class {
        return None;
    }
    let mut p_mask = 0usize;
    let mut e_mask = 0usize;
    for (class, mask) in cores {
        if *class == max_class {
            p_mask |= *mask;
        } else {
            e_mask |= *mask;
        }
    }
    (p_mask != 0 && e_mask != 0).then_some((p_mask, e_mask))
}

static MASKS: OnceLock<Option<(usize, usize)>> = OnceLock::new();
/// Cached `(p_mask, e_mask)`; `None` on homogeneous or >64-logical-CPU systems.
pub fn query_hybrid_core_masks() -> Option<(usize, usize)> {
    #[cfg(target_os = "windows")]
    let detect = super::hybrid_core_detect::windows_detect;
    #[cfg(not(target_os = "windows"))]
    let detect = || None;
    *MASKS.get_or_init(detect)
}

#[cfg(test)]
#[path = "hybrid_cores_tests.rs"]
mod tests;
