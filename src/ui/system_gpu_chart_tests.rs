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
    assert_eq!(crate::ui::chart::window::WINDOWS[0], ChartWindow::OneMin);
}

#[test]
fn sample_key_dedups_repeated_epoch_but_keeps_progressing() {
    let key = sample_key(10.0, 7);
    assert_eq!(key, sample_key(10.0, 7));
    assert_ne!(key, sample_key(10.5, 7));
    assert_ne!(key, sample_key(10.0, 8));
}

#[test]
fn total_gpu_pct_is_none_without_engine_rows() {
    assert_eq!(total_gpu_pct(&GpuTelemetrySnapshot::default(), &[]), None);
}

#[test]
fn stale_pdh_never_renders_as_live() {
    let cap = adapter(7, false, 1000);
    let mut snap = GpuTelemetrySnapshot::default();
    snap.adapters.insert(
        7,
        AdapterMemoryTotals {
            luid: 7,
            dedicated_used_bytes: 500,
            dedicated_valid: true,
            ..Default::default()
        },
    );
    snap.engine_pct_by_luid.insert(7, 42.0);
    assert_eq!(adapter_usage(&snap, 7), Some((Some(500), None)));
    assert_eq!(total_gpu_pct(&snap, std::slice::from_ref(&cap)), Some(42.0));
    snap.stale = true;
    assert_eq!(adapter_usage(&snap, 7), None, "frozen VRAM must show --");
    assert_eq!(total_gpu_pct(&snap, &[cap]), None, "frozen engine must show --");
}

#[test]
fn engine_percent_never_mixes_global_max_with_an_adapter_scope() {
    let mut snap = GpuTelemetrySnapshot::default();
    snap.engine_pct_by_luid.insert(1, 90.0);
    assert_eq!(total_gpu_pct(&snap, &[]), None, "no adapter scope means unknown, not a global max");
    let cap = adapter(1, false, 1000);
    assert_eq!(total_gpu_pct(&snap, std::slice::from_ref(&cap)), Some(90.0));
}

#[test]
fn engine_total_uses_the_same_active_adapter_as_vram() {
    let igpu = adapter(1, true, 0);
    let dgpu = adapter(2, false, 2000);
    let mut snap = GpuTelemetrySnapshot::default();
    snap.engine_pct_by_luid.insert(1, 90.0);
    snap.engine_pct_by_luid.insert(2, 20.0);
    assert_eq!(
        total_gpu_pct(&snap, &[igpu, dgpu]),
        Some(20.0),
        "the dGPU is the VRAM owner, so its engine must be shown"
    );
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
    snap.adapters.insert(
        7,
        AdapterMemoryTotals {
            luid: 7,
            dedicated_used_bytes: 0,
            dedicated_valid: true,
            ..Default::default()
        },
    );
    assert_eq!(vram_usage_percent(&snap, &[cap]), Some(0.0), "a real zero still renders 0%");
}

#[test]
fn missing_dedicated_counter_is_unknown_not_zero_percent() {
    let cap = adapter(7, false, 1000);
    let mut snap = GpuTelemetrySnapshot::default();
    snap.adapters.insert(
        7,
        AdapterMemoryTotals {
            luid: 7,
            dedicated_used_bytes: 500,
            shared_valid: true,
            ..Default::default()
        },
    );
    assert_eq!(
        adapter_usage(&snap, 7),
        Some((None, Some(0))),
        "the unreadable Dedicated field stays a gap while Shared is real"
    );
    assert_eq!(
        vram_usage_percent(&snap, std::slice::from_ref(&cap)),
        None,
        "a missing Dedicated counter must not render 0%"
    );
}

#[test]
fn hybrid_laptop_uses_the_discrete_adapter_for_vram() {
    let igpu = adapter(1, true, 0);
    let dgpu = adapter(2, false, 2000);
    let mut snap = GpuTelemetrySnapshot::default();
    snap.adapters.insert(
        2,
        AdapterMemoryTotals {
            luid: 2,
            dedicated_used_bytes: 1000,
            dedicated_valid: true,
            ..Default::default()
        },
    );
    let caps = [igpu, dgpu];
    assert_eq!(vram_adapter(&caps).map(|a| a.luid), Some(2));
    assert_eq!(vram_usage_percent(&snap, &caps), Some(50.0), "dGPU VRAM is reported");
    assert!(vram_adapter(&[adapter(3, true, 0)]).is_none(), "an APU has no dedicated budget");
}

#[test]
fn chart_capacity_covers_the_fifteen_minute_window() {
    let need = ChartWindow::FifteenMin.seconds() as usize;
    assert!(CAP >= need, "CAP {CAP} must hold every second of the 15m window");
}
