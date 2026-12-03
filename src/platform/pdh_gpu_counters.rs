//! Pure PDH GPU parsing, aggregation and snapshot types (no Win32 calls).
#[cfg(any(target_os = "windows", test))]
use crate::platform::dxgi_gpu::pack_luid;
use std::collections::HashMap;
#[cfg(target_os = "windows")]
use std::collections::VecDeque;
/// Per-process GPU telemetry aggregated from PDH counters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProcessGpuTelemetry {
    pub pid: u32,
    /// Adapter LUID this process was sampled on; None when the instance name had no adapter.
    pub luid: Option<u64>,
    pub local_bytes: u64,
    pub non_local_bytes: u64,
    pub total_committed_bytes: u64,
    pub paged_est_bytes: u64,
    pub gpu_pct: Option<f32>,
    /// False means the PDH counter was unavailable, not that the value was zero.
    pub local_valid: bool,
    pub non_local_valid: bool,
    /// `Total Committed` was present for this (pid, luid); without it paged usage is unknown.
    pub committed_valid: bool,
    /// Paged estimate is only meaningful when all three PDH counters were readable.
    pub paged_valid: bool,
}
/// System-wide memory totals for one adapter, matched by exact packed LUID.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AdapterMemoryTotals {
    pub luid: u64,
    pub dedicated_used_bytes: u64,
    pub shared_used_bytes: u64,
    /// False means the adapter Dedicated counter was unavailable, not zero.
    pub dedicated_valid: bool,
    /// False means the adapter Shared counter was unavailable, not zero.
    pub shared_valid: bool,
    pub shared_is_spill: bool,
}
/// Cached snapshot of all GPU telemetry for one successful collection tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GpuTelemetrySnapshot {
    pub adapters: HashMap<u64, AdapterMemoryTotals>,
    pub processes: HashMap<(u32, u64), ProcessGpuTelemetry>,
    /// Total GPU engine utilization per adapter LUID, summed from raw engine rows.
    pub engine_pct_by_luid: HashMap<u64, f32>,
    pub epoch: u64,
    /// True when the last PDH collection failed and these values are a frozen retry copy.
    pub stale: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg(target_os = "windows")]
pub struct GpuHistorySample {
    pub epoch: u64,
    pub dedicated_used_bytes: u64,
    pub shared_used_bytes: u64,
    pub busiest_gpu_pct: f32,
}
#[derive(Clone, Debug, Default)]
#[cfg(target_os = "windows")]
pub struct GpuHistoryRing {
    samples: VecDeque<GpuHistorySample>,
    cap: usize,
}
#[cfg(target_os = "windows")]
impl GpuHistoryRing {
    pub fn with_cap(cap: usize) -> Self {
        Self { samples: VecDeque::new(), cap: cap.max(1) }
    }
    pub fn push(&mut self, sample: GpuHistorySample) {
        if self.samples.len() == self.cap.max(1) {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }
    pub fn len(&self) -> usize {
        self.samples.len()
    }
}
#[derive(Clone, Debug, Default)]
#[cfg(any(target_os = "windows", test))]
pub struct CounterRows {
    pub local: Vec<(String, f64)>,
    pub non_local: Vec<(String, f64)>,
    pub committed: Vec<(String, f64)>,
    pub proc_dedicated: Vec<(String, f64)>,
    pub proc_shared: Vec<(String, f64)>,
    pub adapter_dedicated: Vec<(String, f64)>,
    pub adapter_shared: Vec<(String, f64)>,
    pub engines: Vec<(String, f64)>,
}
#[cfg(target_os = "windows")]
macro_rules! all_empty {
    ($($v:expr),+) => { true $(&& $v.is_empty())+ };
}
#[cfg(target_os = "windows")]
impl CounterRows {
    pub fn is_empty(&self) -> bool {
        all_empty!(
            self.local,
            self.non_local,
            self.committed,
            self.proc_dedicated,
            self.proc_shared,
            self.adapter_dedicated,
            self.adapter_shared,
            self.engines
        )
    }
}
/// Finds a `luid_0xHIGH_0xLOW` token anywhere in an instance name, so both
/// adapter rows and per-engine rows resolve the same way.
#[cfg(any(target_os = "windows", test))]
pub fn parse_adapter_luid(instance: &str) -> Option<u64> {
    let start = instance.find("luid_")? + "luid_".len();
    let rest = instance[start..].strip_prefix("0x")?;
    let (high_s, rest) = rest.split_once('_')?;
    let low_s = rest.split('_').next()?.trim_start_matches("0x");
    let (high, low) = (u32::from_str_radix(high_s, 16).ok()?, u32::from_str_radix(low_s, 16).ok()?);
    Some(pack_luid(low, high as i32))
}
/// Parses `pid_1234_luid_0x..._0x..._...` into `(pid, packed_luid)`.
#[cfg(any(target_os = "windows", test))]
pub fn parse_engine_pid_luid(instance: &str) -> Option<(u32, u64)> {
    let tail = instance.strip_prefix("pid_")?;
    let (pid_s, luid_part) = tail.split_once('_')?;
    let pid: u32 = pid_s.parse().ok()?;
    Some((pid, parse_adapter_luid(luid_part)?))
}
#[cfg(any(target_os = "windows", test))]
pub fn parse_pdh_gpu_instance_pid(instance_name: &str) -> Option<u32> {
    instance_name.strip_prefix("pid_")?.split('_').next()?.parse().ok()
}
/// More than 128 MiB of Non-Local usage means VRAM spilled into system RAM.
pub fn is_vram_spill(non_local_bytes: u64) -> bool {
    non_local_bytes > 128 * 1024 * 1024
}
/// Rejects driver glitches and clamps the display value to 0..=100.
#[cfg(any(target_os = "windows", test))]
pub fn clean_engine_pct(raw: f64) -> Option<f32> {
    (raw.is_finite() && (0.0..=1000.0).contains(&raw)).then_some((raw as f32).clamp(0.0, 100.0))
}
#[cfg(any(target_os = "windows", test))]
pub fn paged_estimate(total_committed: u64, local: u64, non_local: u64) -> u64 {
    total_committed.saturating_sub(local.saturating_add(non_local))
}
pub use super::pdh_gpu_ai::detect_ai_model_tag;
#[cfg(any(target_os = "windows", test))]
fn positive(value: f64) -> u64 {
    value.max(0.0) as u64
}
#[cfg(any(target_os = "windows", test))]
fn pid_key(name: &str) -> Option<(u32, u64)> {
    parse_engine_pid_luid(name).or_else(|| parse_pdh_gpu_instance_pid(name).map(|p| (p, 0)))
}
#[cfg(any(target_os = "windows", test))]
fn pid_amounts(rows: Vec<(String, f64)>) -> HashMap<(u32, u64), u64> {
    let mut out: HashMap<(u32, u64), u64> = HashMap::new();
    for (name, value) in rows {
        if let Some(key) = pid_key(&name) {
            let slot = out.entry(key).or_insert(0);
            *slot = slot.saturating_add(positive(value));
        }
    }
    out
}
#[cfg(any(target_os = "windows", test))]
fn accumulate_pid<F: Fn(&mut ProcessGpuTelemetry, u64)>(
    rows: Vec<(String, f64)>,
    processes: &mut HashMap<(u32, u64), ProcessGpuTelemetry>,
    set: F,
) {
    for (name, value) in rows {
        if let Some(key) = pid_key(&name) {
            set(processes.entry(key).or_default(), positive(value));
        }
    }
}
/// Multi-adapter engine rows without a LUID segment inherit this PID's unique memory LUID.
#[cfg(any(target_os = "windows", test))]
fn resolve_engine_luid(
    pid: u32,
    raw_luid: u64,
    solo_luid: u64,
    processes: &HashMap<(u32, u64), ProcessGpuTelemetry>,
) -> u64 {
    if raw_luid != 0 {
        return raw_luid;
    }
    if solo_luid != 0 {
        return solo_luid;
    }
    let mut found: Option<u64> = None;
    for (row_pid, luid) in processes.keys() {
        if *row_pid != pid || *luid == 0 {
            continue;
        }
        match found {
            None => found = Some(*luid),
            Some(prev) if prev != *luid => return 0,
            Some(_) => {}
        }
    }
    found.unwrap_or(0)
}
/// Aggregates PDH rows into a snapshot keyed by (PID, LUID) and by LUID.
#[cfg(any(target_os = "windows", test))]
pub fn aggregate(rows: CounterRows, epoch: u64, _history_len: usize) -> GpuTelemetrySnapshot {
    let mut adapters: HashMap<u64, AdapterMemoryTotals> = HashMap::new();
    for (name, value) in rows.adapter_dedicated {
        if let Some(luid) = parse_adapter_luid(&name) {
            let totals = adapters.entry(luid).or_default();
            totals.dedicated_used_bytes =
                totals.dedicated_used_bytes.saturating_add(positive(value));
            totals.dedicated_valid = true;
        }
    }
    for (name, value) in rows.adapter_shared {
        if let Some(luid) = parse_adapter_luid(&name) {
            let totals = adapters.entry(luid).or_default();
            totals.shared_used_bytes = totals.shared_used_bytes.saturating_add(positive(value));
            totals.shared_valid = true;
        }
    }
    for (luid, totals) in adapters.iter_mut() {
        totals.luid = *luid;
        // An unreadable Shared counter is unknown, not zero, so it cannot be spill.
        totals.shared_is_spill = totals.shared_valid && is_vram_spill(totals.shared_used_bytes);
    }
    let mut processes: HashMap<(u32, u64), ProcessGpuTelemetry> = HashMap::new();
    accumulate_pid(rows.local, &mut processes, |r, v| {
        r.local_bytes += v;
        r.local_valid = true;
    });
    accumulate_pid(rows.non_local, &mut processes, |r, v| {
        r.non_local_bytes += v;
        r.non_local_valid = true;
    });
    accumulate_pid(rows.committed, &mut processes, |r, v| {
        r.total_committed_bytes += v;
        r.committed_valid = true;
    });
    // Freeze the paged estimate on primary counters: fallback Dedicated/Shared
    // values are display-only and must never validate a substituted estimate.
    for row in processes.values_mut() {
        row.paged_est_bytes =
            paged_estimate(row.total_committed_bytes, row.local_bytes, row.non_local_bytes);
        row.paged_valid = row.committed_valid && row.local_valid && row.non_local_valid;
    }
    let dedicated = pid_amounts(rows.proc_dedicated);
    let shared = pid_amounts(rows.proc_shared);
    for (key, v) in dedicated {
        let row = processes.entry(key).or_default();
        if !row.local_valid {
            row.local_bytes += v;
            row.local_valid = true;
        }
    }
    for (key, v) in shared {
        let row = processes.entry(key).or_default();
        if !row.non_local_valid {
            row.non_local_bytes += v;
            row.non_local_valid = true;
        }
    }
    let solo_luid = if adapters.len() == 1 { *adapters.keys().next().unwrap_or(&0) } else { 0 };
    // Engine rows may omit the LUID. Resolve each one against the PID's memory
    // rows first, so adapter totals and the per-process row share one attribution.
    let mut engine_pct_by_luid: HashMap<u64, f32> = HashMap::new();
    let mut engines: Vec<(u32, u64, f32)> = Vec::new();
    for (name, value) in rows.engines {
        let Some(pct) = clean_engine_pct(value) else { continue };
        let pid = parse_pdh_gpu_instance_pid(&name);
        let raw_luid = parse_adapter_luid(&name).unwrap_or(0);
        let luid = match pid {
            Some(pid) => resolve_engine_luid(pid, raw_luid, solo_luid, &processes),
            None if raw_luid != 0 => raw_luid,
            None => solo_luid,
        };
        if luid != 0 {
            *engine_pct_by_luid.entry(luid).or_insert(0.0) += pct;
        }
        if let Some(pid) = pid {
            engines.push((pid, luid, pct));
        }
    }
    for value in engine_pct_by_luid.values_mut() {
        *value = value.clamp(0.0, 100.0);
    }
    for (pid, luid, pct) in engines {
        let row = processes.entry((pid, luid)).or_default();
        row.gpu_pct = Some(row.gpu_pct.map_or(pct, |old| old.max(pct)));
    }
    for ((pid, luid), row) in processes.iter_mut() {
        row.pid = *pid;
        row.luid = (*luid != 0).then_some(*luid);
    }
    GpuTelemetrySnapshot { adapters, processes, engine_pct_by_luid, epoch, stale: false }
}
#[cfg(target_os = "windows")]
pub(crate) use super::pdh_wide::{read_wide, wide};

#[cfg(test)]
#[path = "pdh_gpu_committed_tests.rs"]
mod committed_tests;
