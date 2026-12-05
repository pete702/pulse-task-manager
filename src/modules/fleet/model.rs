//! Fleet model: an application (executable) is the primary unit, not a PID.
//! Pure data only: no egui, no sysinfo, no Win32 calls.
use std::sync::Arc;

use crate::modules::cpu::model::ProcessId;

/// A leak of at least 1 MB/min is the strongest outlier signal.
pub const OUTLIER_MIN_LEAK_MB_PER_MIN: u32 = 1;
/// Growth outlier: share of the fleet's total positive growth.
pub const OUTLIER_GROWTH_SHARE: f32 = 0.70;
/// Growth outlier: absolute member growth floor.
pub const OUTLIER_GROWTH_MIN_BYTES_PER_SEC: i64 = 1_048_576;
/// RAM outlier: share of fleet working set.
pub const OUTLIER_RAM_SHARE: f32 = 0.60;
/// RAM outlier: the fleet itself must be large enough to have a culprit.
pub const OUTLIER_RAM_FLEET_MIN_BYTES: u64 = 256 * 1024 * 1024;
/// CPU outlier: share of fleet normalized CPU.
pub const OUTLIER_CPU_SHARE: f32 = 0.60;
/// CPU outlier: the fleet itself must be visibly busy.
pub const OUTLIER_CPU_FLEET_MIN_PCT: f32 = 5.0;
/// Disk outlier: share of fleet process I/O.
pub const OUTLIER_DISK_SHARE: f32 = 0.60;
/// Disk outlier: the fleet itself must be visibly busy.
pub const OUTLIER_DISK_FLEET_MIN_MB_S: f32 = 0.5;

/// Grouping key: normalized executable path, or name when the path is unknown.
/// Users are never mixed: two accounts running the same binary are two fleets.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FleetKey {
    pub exe_path: Option<Arc<str>>,
    pub name_lower: Arc<str>,
    pub user: Option<Arc<str>>,
}

/// Strongest signal that made one member the fleet outlier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlierKind {
    Leak,
    Growth,
    Ram,
    Cpu,
    Disk,
}

/// One member that carries most of a fleet's load. `share` is the fraction used
/// by the threshold; `value` is the native measurement (MB/min, bytes/s, bytes,
/// percent, or MB/s) and `reason` is the ready-to-render explanation.
#[derive(Clone, Debug, PartialEq)]
pub struct Outlier {
    pub member: ProcessId,
    pub kind: OutlierKind,
    pub share: f32,
    pub value: f64,
    pub reason: Arc<str>,
}

/// How many members actually contributed each metric.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FleetCoverage {
    pub cpu_measured: u16,
    pub ram_measured: u16,
    pub disk_measured: u16,
    pub gpu_measured: u16,
    pub total: u16,
}

/// One live process inside a fleet. Numeric fields are already joined from the
/// CPU, memory and GPU snapshots by `(pid, start_time)`.
#[derive(Clone, Debug, PartialEq)]
pub struct FleetMember {
    pub id: ProcessId,
    pub pid: u32,
    pub name: Arc<str>,
    pub cpu_pct: f32,
    pub raw_cpu_pct: f32,
    pub ram_bytes: u64,
    pub delta_bytes_per_sec: i64,
    pub disk_read_mb_s: f32,
    pub disk_write_mb_s: f32,
    pub gpu_pct: Option<f32>,
    pub eco: Option<bool>,
    pub suspended: bool,
    pub is_hog: bool,
    pub leak_rate: Option<u32>,
    pub creation_time: Option<u64>,
    pub exe_path: Option<Arc<str>>,
    pub user: Option<Arc<str>>,
    pub parent_pid: Option<u32>,
    /// True when the path-aware safety gate rejects this exact member.
    pub protected: bool,
}

/// One application/fleet row with aggregated metrics and its members.
#[derive(Clone, Debug, PartialEq)]
pub struct FleetRow {
    pub key: FleetKey,
    pub display_name: Arc<str>,
    pub count: usize,
    pub cpu_pct: f32,
    pub ram_bytes: u64,
    pub disk_read_mb_s: f32,
    pub disk_write_mb_s: f32,
    pub gpu_pct: Option<f32>,
    pub eco: bool,
    pub eco_mixed: bool,
    pub hog_count: usize,
    pub leak_count: usize,
    pub suspended_count: usize,
    /// Members that the path-aware safety gate rejects.
    pub protected_count: usize,
    /// Zero, one or two members; the first entry is the action target.
    pub outliers: Arc<[Outlier]>,
    pub members: Arc<[FleetMember]>,
    pub coverage: FleetCoverage,
}

/// A fleet is fully protected only when it has members and every member is.
pub fn fleet_all_protected(f: &FleetRow) -> bool {
    f.count > 0 && f.protected_count >= f.count
}
