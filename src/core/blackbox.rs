//! 60-second in-RAM black box: samples stutter signals and records freeze verdicts.
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use super::SystemSnapshot;

pub const BLACKBOX_CAPACITY: usize = 60;
/// Ring/window lifetime in seconds; verdicts and exports expire by monotonic time.
pub const BLACKBOX_WINDOW_SECS: u64 = 60;
const DISK_MB_S_THRESHOLD: f32 = 350.0;
const COMMIT_PCT_THRESHOLD: f32 = 88.0;
const PEAK_CORE_PCT_THRESHOLD: f32 = 92.0;
const JITTER_MS_THRESHOLD: f32 = 25.0;
const PACKET_LOSS_PCT_THRESHOLD: f32 = 5.0;

#[derive(Clone, Debug, PartialEq)]
pub struct BlackboxSample {
    /// Monotonic id used to expire a verdict when its sample leaves the ring.
    pub seq: u64,
    /// Monotonic capture time, immune to wall-clock changes and UI pause.
    pub captured: Instant,
    pub timestamp: String,
    pub cpu_pct: f32,
    pub peak_core_pct: f32,
    pub ram_pct: f32,
    pub commit_pct: f32,
    pub disk_mb_s: f32,
    pub ping_ms: f32,
    pub jitter_ms: f32,
    pub packet_loss_pct: f32,
    pub culprit_name: String,
    pub verdict: Option<String>,
}

/// Pure inputs for one stutter verdict evaluation.
pub struct VerdictInput<'a> {
    pub time: &'a str,
    pub peak_core_pct: f32,
    pub commit_pct: f32,
    pub disk_mb_s: f32,
    /// Peak of a *fresh* (ticks_ago <= 1) disk spike, 0 when the event is stale.
    pub disk_peak_mb_s: f32,
    pub jitter_ms: f32,
    pub packet_loss_pct: f32,
    pub disk_spike: bool,
    pub mem_pressure: bool,
    pub cpu_culprit: &'a str,
    pub disk_culprit: &'a str,
    pub mem_culprit: &'a str,
}

fn culprit_or_unknown(name: &str) -> &str {
    if name.trim().is_empty() {
        "unknown"
    } else {
        name
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerdictKind {
    Disk,
    Memory,
    Cpu,
    Network,
}

/// Resolves the winning signal in strict precedence order.
pub fn verdict_kind(input: &VerdictInput<'_>) -> Option<VerdictKind> {
    if input.disk_mb_s >= DISK_MB_S_THRESHOLD || input.disk_spike {
        Some(VerdictKind::Disk)
    } else if input.commit_pct > COMMIT_PCT_THRESHOLD && input.mem_pressure {
        Some(VerdictKind::Memory)
    } else if input.peak_core_pct > PEAK_CORE_PCT_THRESHOLD {
        Some(VerdictKind::Cpu)
    } else if input.jitter_ms > JITTER_MS_THRESHOLD
        || input.packet_loss_pct > PACKET_LOSS_PCT_THRESHOLD
    {
        Some(VerdictKind::Network)
    } else {
        None
    }
}

/// The culprit must come from the same predicate that fired the verdict.
pub fn culprit_for_verdict(kind: Option<VerdictKind>, disk: &str, mem: &str, cpu: &str) -> String {
    match kind {
        Some(VerdictKind::Disk) => culprit_or_unknown(disk).to_string(),
        Some(VerdictKind::Memory) => culprit_or_unknown(mem).to_string(),
        Some(VerdictKind::Cpu) => culprit_or_unknown(cpu).to_string(),
        Some(VerdictKind::Network) | None => String::new(),
    }
}

/// Evaluates the four freeze signals in precedence order; None means nominal.
pub fn evaluate_stutter_verdict(input: &VerdictInput<'_>) -> Option<String> {
    match verdict_kind(input)? {
        VerdictKind::Disk => {
            let peak =
                if input.disk_peak_mb_s > 0.0 { input.disk_peak_mb_s } else { input.disk_mb_s };
            Some(format!(
                "{} | Freeze risk: {} (Disk {:.0} MB/s)",
                input.time,
                culprit_or_unknown(input.disk_culprit),
                peak
            ))
        }
        VerdictKind::Memory => Some(format!(
            "{} | Memory thrash: {} (Commit {:.0}%)",
            input.time,
            culprit_or_unknown(input.mem_culprit),
            input.commit_pct
        )),
        VerdictKind::Cpu => Some(format!(
            "{} | 1-Core {:.0}% | top raw CPU: {}",
            input.time,
            input.peak_core_pct,
            culprit_or_unknown(input.cpu_culprit)
        )),
        VerdictKind::Network => {
            if input.jitter_ms <= JITTER_MS_THRESHOLD
                && input.packet_loss_pct > PACKET_LOSS_PCT_THRESHOLD
            {
                // Loss without latency: never report a fake "jitter 0 ms".
                Some(format!("{} | Net loss: {:.0}%", input.time, input.packet_loss_pct))
            } else {
                Some(format!(
                    "{} | Net spike: jitter {:.0} ms (loss {:.0}%)",
                    input.time, input.jitter_ms, input.packet_loss_pct
                ))
            }
        }
    }
}

#[derive(Default)]
struct Blackbox {
    samples: VecDeque<BlackboxSample>,
    last_verdict: Option<(u64, String)>,
    next_seq: u64,
    last_key: u64,
}

static BLACKBOX: OnceLock<Mutex<Blackbox>> = OnceLock::new();

fn state() -> &'static Mutex<Blackbox> {
    BLACKBOX.get_or_init(|| Mutex::new(Blackbox::default()))
}

fn key_for(snap: &SystemSnapshot) -> u64 {
    // Uptime is monotonic across a worker restart; snapshot_id resets to 1.
    let low = match snap.memory.as_ref().map(|m| m.snapshot_id).unwrap_or(0) {
        0 => (snap.cpu.as_ref().map(|c| c.total_pct).unwrap_or(0.0) * 10.0) as u64 & 0xFFFF,
        id => id & 0xFFFF,
    };
    (snap.uptime_secs << 16) | low
}

/// Snapshot -> ring sample construction lives in a companion module (line guard).
#[path = "blackbox_sample.rs"]
mod sample_mod;
use sample_mod::sample_from;

fn push_sample_locked(bb: &mut Blackbox, mut sample: BlackboxSample) {
    sample.seq = bb.next_seq;
    bb.next_seq = bb.next_seq.wrapping_add(1);
    if let Some(verdict) = &sample.verdict {
        bb.last_verdict = Some((sample.seq, verdict.clone()));
    }
    bb.samples.push_back(sample);
    while bb.samples.len() > BLACKBOX_CAPACITY {
        bb.samples.pop_front();
    }
}

#[cfg(test)]
fn push_sample(sample: BlackboxSample) {
    let mut bb = state().lock().unwrap_or_else(|e| e.into_inner());
    push_sample_locked(&mut bb, sample);
}

/// Records one new telemetry snapshot (deduplicated by snapshot identity).
pub fn observe(snap: Option<&SystemSnapshot>) {
    let Some(snap) = snap else { return };
    let key = key_for(snap);
    let mut bb = state().lock().unwrap_or_else(|e| e.into_inner());
    if bb.last_key == key {
        return;
    }
    bb.last_key = key;
    let sample = sample_from(snap);
    push_sample_locked(&mut bb, sample);
}

/// Most recent freeze verdict, only while its sample is inside the real 60 s window.
pub fn latest_verdict() -> Option<String> {
    let mut bb = state().lock().unwrap_or_else(|e| e.into_inner());
    let (seq, verdict) = bb.last_verdict.clone()?;
    let now = Instant::now();
    let fresh = bb.samples.iter().any(|s| {
        s.seq == seq
            && s.verdict.is_some()
            && now.saturating_duration_since(s.captured).as_secs() < BLACKBOX_WINDOW_SECS
    });
    if !fresh {
        bb.last_verdict = None;
        return None;
    }
    Some(verdict)
}

/// Clone of the samples still inside the 60-second monotonic window (for export).
pub fn snapshot_samples() -> Vec<BlackboxSample> {
    let now = Instant::now();
    let mut bb = state().lock().unwrap_or_else(|e| e.into_inner());
    // Pause/minimize stops pushes: old samples must age out even if the ring is not full.
    bb.samples
        .retain(|s| now.saturating_duration_since(s.captured).as_secs() < BLACKBOX_WINDOW_SECS);
    bb.samples.iter().cloned().collect()
}

#[cfg(test)]
pub fn sample_count() -> usize {
    state().lock().unwrap_or_else(|e| e.into_inner()).samples.len()
}

/// Writes the last minute of blackbox data to the config/portable directory.
pub fn export_lag_receipt() -> Result<PathBuf, String> {
    super::blackbox_export::export_lag_receipt()
}

#[cfg(test)]
#[path = "blackbox_tests.rs"]
mod tests;
