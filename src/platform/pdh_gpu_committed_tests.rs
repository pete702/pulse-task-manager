//! GPU `Total Committed` validity tests (companion of pdh_gpu_counters).
use super::*;
use crate::platform::dxgi_gpu::pack_luid;

const MIB: u64 = 1024 * 1024;

fn row_for(rows: CounterRows) -> ProcessGpuTelemetry {
    aggregate(rows, 1, 0).processes[&(3, pack_luid(1, 0))].clone()
}

#[test]
fn missing_total_committed_invalidates_paged_usage() {
    let inst = "pid_3_luid_0x00000000_0x00000001_phys_0";
    let mut rows = CounterRows {
        local: vec![(inst.to_string(), 10.0 * MIB as f64)],
        non_local: vec![(inst.to_string(), 5.0 * MIB as f64)],
        ..CounterRows::default()
    };
    let missing = row_for(rows.clone());
    assert!(missing.local_valid && missing.non_local_valid, "both VRAM counters were readable");
    assert!(!missing.committed_valid, "no Total Committed row was reported");
    assert!(!missing.paged_valid, "paged usage must stay a gap, not a fake 0.0 MB");
    rows.committed = vec![(inst.to_string(), 100.0 * MIB as f64)];
    let full = row_for(rows);
    assert!(full.committed_valid && full.paged_valid, "all three counters present");
    assert_eq!(full.paged_est_bytes, 85 * MIB);
}

#[test]
fn fallback_counters_stay_out_of_paged_validity() {
    let inst = "pid_3_luid_0x00000000_0x00000001_phys_0";
    let rows = CounterRows {
        committed: vec![(inst.to_string(), 100.0 * MIB as f64)],
        proc_dedicated: vec![(inst.to_string(), 10.0 * MIB as f64)],
        proc_shared: vec![(inst.to_string(), 5.0 * MIB as f64)],
        ..CounterRows::default()
    };
    let row = row_for(rows);
    assert!(row.local_valid && row.non_local_valid, "fallback bytes are still displayed");
    assert!(!row.paged_valid, "fallback values must not validate the paged estimate");
}
