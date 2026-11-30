//! GPU chart tests (companion of system_gpu_chart).
use super::*;
use crate::platform::dxgi_gpu::DxgiGpuAdapter;
use crate::platform::pdh_gpu_counters::AdapterMemoryTotals;

fn adapter(luid: u64, integrated: bool, limit: u64) -> DxgiGpuAdapter {
    DxgiGpuAdapter {
        name: format!("GPU {luid}"),
        luid,
        vendor_id: if integrated { 0x8086 } else { 0x10DE },
        device_id: 0x2882,
        adapter_kind: if integrated { "Integrated (Shared RAM)" } else { "Discrete VRAM" },
        integrated,
        dedicated_limit_bytes: limit,
        shared_limit_bytes: 500,
        dedicated_budget_bytes: limit,
    }
}

#[test]
fn default_window_is_one_minute() {
    assert_eq!(ChartWindow::default(), ChartWindow::OneMin);
    assert_eq!(WINDOWS[0], ChartWindow::OneMin);
}

#[test]
fn sample_key_dedups_repeated_epoch_but_keeps_progressing() {
    let key = sample_key(10, 7);
    assert_eq!(key, sample_key(10, 7));
    assert_ne!(key, sample_key(10, 8));
    assert_ne!(key, sample_key(11, 7));
}

#[test]
fn total_gpu_pct_is_none_without_engine_rows() {
    assert_eq!(total_gpu_pct(&GpuTelemetrySnapshot::default(), &[]), None);
}

#[test]
fn vram_percent_is_none_without_the_active_luid_totals() {
    let cap = adapter(7, false, 1000);
    let mut snap = GpuTelemetrySnapshot::default();
    assert_eq!(
        vram_usage_percent(&snap, std::slice::from_ref(&cap)),
        None,
        "missing totals are --"
    );
    snap.adapters
        .insert(7, AdapterMemoryTotals { luid: 7, dedicated_used_bytes: 0, ..Default::default() });
    assert_eq!(vram_usage_percent(&snap, &[cap]), Some(0.0), "a real zero still renders 0%");
}

#[test]
fn hybrid_laptop_uses_the_discrete_adapter_for_vram() {
    let igpu = adapter(1, true, 0);
    let dgpu = adapter(2, false, 2000);
    let mut snap = GpuTelemetrySnapshot::default();
    snap.adapters.insert(
        2,
        AdapterMemoryTotals { luid: 2, dedicated_used_bytes: 1000, ..Default::default() },
    );
    let caps = [igpu, dgpu];
    assert_eq!(vram_adapter(&caps).map(|a| a.luid), Some(2));
    assert_eq!(vram_usage_percent(&snap, &caps), Some(50.0), "dGPU VRAM is reported");
    assert!(vram_adapter(&[adapter(3, true, 0)]).is_none(), "an APU has no dedicated budget");
}

#[test]
fn stale_pdh_hides_frozen_header_numbers() {
    assert_eq!(
        header_texts(true, Some(80.0), Some(40.0), true),
        ("VRAM --".to_owned(), "GPU Engine --".to_owned())
    );
    assert_eq!(
        header_texts(false, Some(80.0), Some(40.0), true),
        ("VRAM 80.0%".to_owned(), "GPU Engine 40.0%".to_owned())
    );
    assert_eq!(header_texts(false, None, None, true).0, "VRAM --");
}

#[test]
fn chart_capacity_covers_the_fifteen_minute_window() {
    let need = ChartWindow::FifteenMin.seconds() as usize;
    assert!(CAP >= need, "CAP {CAP} must hold every second of the 15m window");
}
