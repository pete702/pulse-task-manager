//! Memory spike event for "black box" logging.

use std::sync::Arc;

use crate::util::format_timestamp_now;

/// Why a process is attached to a spike. Only `Growth` is evidence of blame;
/// the other bases are shown as context and must never be called a culprit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpikeCulpritBasis {
    /// The process actually gained resident memory during this tick.
    Growth,
    /// Nothing grew; the largest flat working set is context only.
    Flat,
    /// Every process shrank; the largest resident is context only.
    Resident,
    /// No usable process list: attribution is unknown.
    #[default]
    Unknown,
}

/// Best-effort process context for one spike.
#[derive(Clone, Debug, PartialEq)]
pub struct SpikeCulprit {
    pub name: Arc<str>,
    pub pid: u32,
    pub ram_bytes: u64,
    pub basis: SpikeCulpritBasis,
}

/// Memory spike event for "black box" logging.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemorySpikeEvent {
    pub timestamp: Arc<str>,
    pub peak_ram_pct: f32,
    /// `None` when the process list was unavailable; never a guessed process.
    pub culprit: Option<SpikeCulprit>,
}

impl MemorySpikeEvent {
    /// A process that demonstrably grew. Context rows are deliberately excluded.
    pub fn growth_culprit_name(&self) -> Option<&str> {
        self.culprit
            .as_ref()
            .filter(|c| c.basis == SpikeCulpritBasis::Growth)
            .map(|c| c.name.as_ref())
    }
}

type RawRow = crate::modules::memory::model::RawProcessRow;

/// Spike attribution: real growth first, then a flat working set, then the largest resident.
fn spike_culprit(processes: &[RawRow]) -> (Option<&RawRow>, SpikeCulpritBasis) {
    if let Some(row) =
        processes.iter().filter(|r| r.delta_bytes_per_sec > 0).max_by_key(|r| r.delta_bytes_per_sec)
    {
        return (Some(row), SpikeCulpritBasis::Growth);
    }
    // Never claim growth for a process that is freeing RAM: prefer a flat working set.
    if let Some(row) =
        processes.iter().filter(|r| r.delta_bytes_per_sec == 0).max_by_key(|r| r.ram_bytes)
    {
        return (Some(row), SpikeCulpritBasis::Flat);
    }
    (processes.iter().max_by_key(|r| r.ram_bytes), SpikeCulpritBasis::Resident)
}

/// Detects memory spike events (RAM usage >= 85%). The event is always kept:
/// only the attribution degrades to `None` when the process list is empty.
pub fn detect_memory_spike(
    processes: &[RawRow],
    total_ram: u64,
    current_ram_pct: f32,
) -> Option<MemorySpikeEvent> {
    if current_ram_pct < crate::theme::LOAD_WARN_PCT || total_ram == 0 {
        return None;
    }
    let (row, basis) = spike_culprit(processes);
    let culprit = row.map(|row| SpikeCulprit {
        name: Arc::clone(&row.name),
        pid: row.pid,
        ram_bytes: row.ram_bytes,
        basis,
    });
    Some(MemorySpikeEvent {
        timestamp: Arc::from(format_timestamp_now()),
        peak_ram_pct: current_ram_pct,
        culprit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::memory::model::RawProcessRow;

    fn row(pid: u32, name: &str, ram_bytes: u64, delta: i64) -> RawProcessRow {
        RawProcessRow {
            pid,
            start_time: 0,
            name: Arc::from(name),
            ram_bytes,
            delta_bytes_per_sec: delta,
            exe_path: None,
            creation_time: None,
        }
    }

    #[test]
    fn growing_small_process_wins_over_static_large() {
        let rows = [
            row(100, "large_static.exe", 2 * 1024 * 1024 * 1024, 0),
            row(200, "small_growing.exe", 500 * 1024 * 1024, 100 * 1024 * 1024),
        ];
        let event = detect_memory_spike(&rows, 16 * 1024 * 1024 * 1024, 90.0);
        let culprit = event.and_then(|e| e.culprit).expect("growth must be attributed");
        assert_eq!(culprit.pid, 200);
        assert_eq!(culprit.name.as_ref(), "small_growing.exe");
        assert_eq!(culprit.basis, SpikeCulpritBasis::Growth);
    }

    #[test]
    fn shrinking_process_is_never_blamed_for_growth() {
        let rows = [
            row(100, "draining.exe", 4 * 1024 * 1024 * 1024, -200 * 1024 * 1024),
            row(200, "growing.exe", 100 * 1024 * 1024, 1024 * 1024),
        ];
        let event = detect_memory_spike(&rows, 16 * 1024 * 1024 * 1024, 90.0);
        let culprit = event.and_then(|e| e.culprit).expect("growing.exe must be attributed");
        assert_eq!(culprit.pid, 200, "positive growth wins over a larger shrinking delta");
        assert_eq!(culprit.name.as_ref(), "growing.exe");
        assert_eq!(culprit.basis, SpikeCulpritBasis::Growth);
    }

    #[test]
    fn flat_process_is_context_not_a_growth_culprit() {
        let rows = [
            row(100, "large_static.exe", 2 * 1024 * 1024 * 1024, 0),
            row(200, "small_shrinking.exe", 500 * 1024 * 1024, -1024),
        ];
        let event = detect_memory_spike(&rows, 16 * 1024 * 1024 * 1024, 90.0);
        let event = event.expect("a spike event must survive when nothing is growing");
        let culprit = event.culprit.clone().expect("context row is still useful");
        assert_eq!(culprit.pid, 100, "the flat process is the best context row");
        assert_eq!(culprit.basis, SpikeCulpritBasis::Flat);
        assert_eq!(event.growth_culprit_name(), None, "flat is not evidence of growth");
        assert_eq!(event.peak_ram_pct, 90.0);
    }

    #[test]
    fn all_shrinking_processes_still_record_the_spike() {
        let rows = [
            row(100, "large_static.exe", 2 * 1024 * 1024 * 1024, -1),
            row(200, "small_shrinking.exe", 500 * 1024 * 1024, -100 * 1024 * 1024),
        ];
        let event = detect_memory_spike(&rows, 16 * 1024 * 1024 * 1024, 90.0);
        let event = event.expect("the blackbox must not lose an 85%+ RAM spike");
        let culprit = event.culprit.clone().expect("resident context is still shown");
        assert_eq!(culprit.pid, 100, "resident context: the largest process");
        assert_eq!(culprit.basis, SpikeCulpritBasis::Resident);
        assert_eq!(culprit.ram_bytes, 2 * 1024 * 1024 * 1024);
        assert_eq!(event.growth_culprit_name(), None);
    }

    #[test]
    fn empty_process_list_keeps_the_event_with_unknown_attribution() {
        let rows: Vec<RawProcessRow> = Vec::new();
        let event = detect_memory_spike(&rows, 16 * 1024 * 1024 * 1024, 90.0)
            .expect("the event itself must not depend on the process list");
        assert_eq!(event.peak_ram_pct, 90.0);
        assert!(event.culprit.is_none(), "unknown, never a guessed process");
        assert_eq!(event.growth_culprit_name(), None);
    }

    #[test]
    fn below_threshold_returns_none() {
        let rows = [row(100, "large_static.exe", 2 * 1024 * 1024 * 1024, 0)];
        let event = detect_memory_spike(&rows, 16 * 1024 * 1024 * 1024, 84.9);
        assert!(event.is_none());
    }

    #[test]
    fn unknown_total_ram_returns_none() {
        let rows = [row(100, "large_static.exe", 2 * 1024 * 1024 * 1024, 0)];
        assert!(detect_memory_spike(&rows, 0, 90.0).is_none());
    }
}
