//! Blackbox sample construction: one SystemSnapshot -> one ring sample.
use std::time::Instant;

use super::SystemSnapshot;
use super::{
    culprit_for_verdict, evaluate_stutter_verdict, verdict_kind, BlackboxSample, VerdictInput,
};
use crate::util::format_timestamp_now;

fn top_cpu_culprit(snap: &SystemSnapshot) -> String {
    let Some(cpu) = &snap.cpu else { return String::new() };
    cpu.raw_processes
        .iter()
        .max_by(|a, b| a.raw_cpu_usage.total_cmp(&b.raw_cpu_usage))
        .map(|p| p.name.to_string())
        .unwrap_or_default()
}

fn top_disk_culprit(snap: &SystemSnapshot) -> String {
    if let Some(spike) = &snap.storage.last_io_spike {
        return spike.process_name.to_string();
    }
    if let Some((_pid, name, _mb)) = &snap.storage.top_io_process {
        return name.to_string();
    }
    let Some(cpu) = &snap.cpu else { return String::new() };
    cpu.raw_processes
        .iter()
        .max_by(|a, b| {
            (a.disk_read_mb_s + a.disk_write_mb_s)
                .total_cmp(&(b.disk_read_mb_s + b.disk_write_mb_s))
        })
        .map(|p| p.name.to_string())
        .unwrap_or_default()
}

/// Builds one ring sample with a monotonic capture time, live packet loss and
/// a disk-spike flag that only honours a fresh (`ticks_ago <= 1`) event.
pub(super) fn sample_from(snap: &SystemSnapshot) -> BlackboxSample {
    let timestamp = format_timestamp_now();
    let cpu_pct = snap.cpu.as_ref().map(|c| c.total_pct).unwrap_or(0.0);
    let peak_core_pct = snap.cpu.as_ref().map(|c| c.hottest_core_pct).unwrap_or(0.0);
    let ram_pct = snap.memory.as_ref().map(|m| m.ram_usage_percent()).unwrap_or(0.0);
    // Unknown commit is NaN, never 0.00: a fake zero hides real memory pressure.
    let commit_pct = snap
        .memory
        .as_ref()
        .filter(|m| m.commit_metrics_available())
        .map(|m| m.commit_usage_percent())
        .unwrap_or(f32::NAN);
    let disk_mb_s = snap.storage.read_mb_s + snap.storage.write_mb_s;
    let packet_loss_pct = snap.network.packet_loss_pct;
    let ping_ms = snap.network.ping_ms.unwrap_or(0.0);
    let jitter_ms = snap.network.jitter_ms.unwrap_or(0.0);
    // A retained spike ages up to 120 ticks; a stale one must not re-fire every second.
    let fresh_spike = snap.storage.last_io_spike.as_ref().filter(|s| s.ticks_ago <= 1);
    let disk_peak_mb_s = fresh_spike.map(|s| s.peak_mb_s).unwrap_or(0.0);
    let cpu_culprit = top_cpu_culprit(snap);
    let disk_culprit = top_disk_culprit(snap);
    let mem_culprit = snap
        .memory
        .as_ref()
        .and_then(|m| m.latest_spike.as_ref())
        .and_then(|s| s.growth_culprit_name())
        .map(str::to_string)
        .unwrap_or_default();
    let mem_pressure =
        snap.memory.as_ref().is_some_and(|m| m.latest_spike.is_some() || m.has_heavy_process);
    let input = VerdictInput {
        time: &timestamp,
        peak_core_pct,
        commit_pct,
        disk_mb_s,
        disk_peak_mb_s,
        jitter_ms,
        packet_loss_pct,
        disk_spike: fresh_spike.is_some(),
        mem_pressure,
        cpu_culprit: &cpu_culprit,
        disk_culprit: &disk_culprit,
        mem_culprit: &mem_culprit,
    };
    let kind = verdict_kind(&input);
    let verdict = evaluate_stutter_verdict(&input);
    let culprit_name = culprit_for_verdict(kind, &disk_culprit, &mem_culprit, &cpu_culprit);
    BlackboxSample {
        seq: 0,
        captured: Instant::now(),
        timestamp,
        cpu_pct,
        peak_core_pct,
        ram_pct,
        commit_pct,
        disk_mb_s,
        ping_ms,
        jitter_ms,
        packet_loss_pct,
        culprit_name,
        verdict,
    }
}
