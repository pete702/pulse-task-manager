//! Honest per-metric truth for the Fleets screen: value, source, age and scope.
//! Pure data only; the clickable popover lives in `view_truth_ui`.
use super::model::{FleetKey, FleetMember, FleetRow};
use super::view_row::{coverage_text, gib_text, pct_text, rate_text};
use crate::modules::cpu::model::ProcessId;

pub const SOURCE_CPU: &str = "sysinfo (normalized)";
pub const SOURCE_RAM: &str = "sysinfo (working set)";
pub const SOURCE_DISK: &str = "process I/O counters";
pub const SOURCE_GPU: &str = "PDH GPU Engine";

pub const NOTE_CPU: &str = "normalized to 100% of all logical cores; a sum can exceed 100%";
pub const NOTE_RAM: &str = "shared pages may be counted per process; not physical RAM";
pub const NOTE_DISK: &str = "physical-disk totals are separate and may absorb cache writes";
pub const NOTE_GPU: &str = "max engine across members; not a sum";

pub const UNAVAILABLE: &str = "Unavailable: no counter; value unknown, not zero";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TruthMetric {
    Cpu,
    Ram,
    Disk,
    Gpu,
}

/// A stable identity for the value under inspection. `FleetKey` is not `Copy`
/// because it owns `Arc<str>` paths, so this owner is cloned per frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TruthOwner {
    Fleet(FleetKey),
    Member(ProcessId),
}

#[derive(Clone, Copy, Debug)]
pub struct TruthClock {
    pub snapshot_age_secs: Option<f32>,
    pub gpu_stale: bool,
}

#[derive(Clone, Debug)]
pub struct TruthInfo {
    pub title: String,
    pub source: &'static str,
    pub age_secs: Option<f32>,
    pub scope: String,
    pub covered: u16,
    pub total: u16,
    pub note: &'static str,
    pub stale: bool,
}

pub fn metric_label(metric: TruthMetric) -> &'static str {
    match metric {
        TruthMetric::Cpu => "CPU",
        TruthMetric::Ram => "RAM",
        TruthMetric::Disk => "DISK",
        TruthMetric::Gpu => "GPU",
    }
}

fn metric_source(metric: TruthMetric) -> &'static str {
    match metric {
        TruthMetric::Cpu => SOURCE_CPU,
        TruthMetric::Ram => SOURCE_RAM,
        TruthMetric::Disk => SOURCE_DISK,
        TruthMetric::Gpu => SOURCE_GPU,
    }
}

fn metric_note(metric: TruthMetric) -> &'static str {
    match metric {
        TruthMetric::Cpu => NOTE_CPU,
        TruthMetric::Ram => NOTE_RAM,
        TruthMetric::Disk => NOTE_DISK,
        TruthMetric::Gpu => NOTE_GPU,
    }
}

fn fleet_value(f: &FleetRow, metric: TruthMetric) -> (String, u16) {
    let cov = f.coverage;
    match metric {
        TruthMetric::Cpu => {
            (coverage_text(cov.cpu_measured, cov.total, || pct_text(f.cpu_pct)), cov.cpu_measured)
        }
        TruthMetric::Ram => {
            (coverage_text(cov.ram_measured, cov.total, || gib_text(f.ram_bytes)), cov.ram_measured)
        }
        TruthMetric::Disk => (
            coverage_text(cov.disk_measured, cov.total, || {
                rate_text(f.disk_read_mb_s, f.disk_write_mb_s)
            }),
            cov.disk_measured,
        ),
        TruthMetric::Gpu => match f.gpu_pct {
            Some(v) => {
                let text = coverage_text(cov.gpu_measured, cov.total, || pct_text(v));
                (text, cov.gpu_measured)
            }
            None => ("--".to_owned(), 0),
        },
    }
}

fn member_value(m: &FleetMember, metric: TruthMetric) -> (String, u16) {
    match metric {
        TruthMetric::Cpu => {
            if m.cpu_pct.is_finite() {
                (pct_text(m.cpu_pct), 1)
            } else {
                ("--".to_owned(), 0)
            }
        }
        TruthMetric::Ram => (gib_text(m.ram_bytes), 1),
        TruthMetric::Disk => {
            let ok = m.disk_read_mb_s.is_finite() && m.disk_write_mb_s.is_finite();
            let text = rate_text(m.disk_read_mb_s, m.disk_write_mb_s);
            (text, if ok { 1 } else { 0 })
        }
        TruthMetric::Gpu => match m.gpu_pct.filter(|v| v.is_finite()) {
            Some(v) => (pct_text(v), 1),
            None => ("--".to_owned(), 0),
        },
    }
}

pub fn fleet_truth(f: &FleetRow, metric: TruthMetric, clock: TruthClock) -> TruthInfo {
    let (value, covered) = fleet_value(f, metric);
    let total = f.coverage.total;
    // CPU, RAM and disk are summed across members; GPU is the max engine.
    let scope = match metric {
        TruthMetric::Gpu => format!("fleet max of {} processes", f.count),
        TruthMetric::Cpu | TruthMetric::Ram | TruthMetric::Disk => {
            format!("fleet sum of {} processes", f.count)
        }
    };
    TruthInfo {
        title: format!("{} {value}", metric_label(metric)),
        source: metric_source(metric),
        age_secs: clock.snapshot_age_secs,
        scope,
        covered,
        total,
        note: metric_note(metric),
        // PDH staleness is its own truth; zero coverage is "unavailable", not stale.
        stale: metric == TruthMetric::Gpu && clock.gpu_stale,
    }
}

pub fn member_truth(
    _f: &FleetRow,
    m: &FleetMember,
    metric: TruthMetric,
    clock: TruthClock,
) -> TruthInfo {
    let (value, covered) = member_value(m, metric);
    TruthInfo {
        title: format!("{} {value}", metric_label(metric)),
        source: metric_source(metric),
        age_secs: clock.snapshot_age_secs,
        scope: format!("member {}", m.pid),
        covered,
        total: 1,
        note: metric_note(metric),
        // PDH staleness is its own truth; a missing member value is unavailable.
        stale: metric == TruthMetric::Gpu && clock.gpu_stale,
    }
}

/// `--` when unknown, `<1 s` below one second, whole seconds below a minute,
/// then `2m 05s`. Never invents a zero age.
pub fn age_text(secs: Option<f32>) -> String {
    let Some(age) = secs.filter(|s| s.is_finite() && *s >= 0.0) else {
        return "--".to_owned();
    };
    if age < 1.0 {
        return "<1 s".to_owned();
    }
    let total = age.floor() as u64;
    if total < 60 {
        format!("{total} s")
    } else {
        format!("{}m {:02}s", total / 60, total % 60)
    }
}

/// Ready-to-render ASCII lines. GPU freshness is its own truth, so its age line
/// names the snapshot age and the PDH state separately instead of inventing one.
pub fn truth_lines(info: &TruthInfo) -> Vec<String> {
    let is_gpu = info.source == SOURCE_GPU;
    let age = age_text(info.age_secs);
    let age_line = if is_gpu {
        let pdh = if info.stale { "stale" } else { "fresh" };
        format!("Age: {age} (snapshot); PDH {pdh}")
    } else {
        format!("Age: {age}")
    };
    let mut lines = vec![
        info.title.clone(),
        format!("Source: {}", info.source),
        age_line,
        format!("Scope: {}", info.scope),
        format!("Coverage: {} / {} members", info.covered, info.total),
        format!("Note: {}", info.note),
    ];
    if info.covered == 0 {
        lines.push(UNAVAILABLE.to_owned());
    }
    if is_gpu && info.stale {
        lines.push("STALE".to_owned());
    }
    lines
}
