//! Outlier selection: one member that carries most of a fleet's load.
use std::sync::Arc;

use crate::modules::memory::formatters::format_bytes;

use super::model::{
    FleetMember, Outlier, OutlierKind, OUTLIER_CPU_FLEET_MIN_PCT, OUTLIER_CPU_SHARE,
    OUTLIER_DISK_FLEET_MIN_MB_S, OUTLIER_DISK_SHARE, OUTLIER_GROWTH_MIN_BYTES_PER_SEC,
    OUTLIER_GROWTH_SHARE, OUTLIER_MIN_LEAK_MB_PER_MIN, OUTLIER_RAM_FLEET_MIN_BYTES,
    OUTLIER_RAM_SHARE,
};

fn rank(kind: OutlierKind) -> u8 {
    match kind {
        OutlierKind::Leak => 0,
        OutlierKind::Growth => 1,
        OutlierKind::Ram => 2,
        OutlierKind::Cpu => 3,
        OutlierKind::Disk => 4,
    }
}

fn leak(m: &FleetMember) -> Option<Outlier> {
    let rate = m.leak_rate.filter(|r| *r >= OUTLIER_MIN_LEAK_MB_PER_MIN)?;
    Some(Outlier {
        member: m.id,
        kind: OutlierKind::Leak,
        share: 1.0,
        value: f64::from(rate),
        reason: Arc::from(format!("+{rate} MB/min")),
    })
}

fn growth(m: &FleetMember, total_positive: i64) -> Option<Outlier> {
    if total_positive <= 0 || m.delta_bytes_per_sec < OUTLIER_GROWTH_MIN_BYTES_PER_SEC {
        return None;
    }
    let share = m.delta_bytes_per_sec as f32 / total_positive as f32;
    if share < OUTLIER_GROWTH_SHARE {
        return None;
    }
    let mb_s = m.delta_bytes_per_sec as f64 / 1_048_576.0;
    Some(Outlier {
        member: m.id,
        kind: OutlierKind::Growth,
        share,
        value: m.delta_bytes_per_sec as f64,
        reason: Arc::from(format!("{mb_s:.1} MB/s = {:.0}% of fleet growth", share * 100.0)),
    })
}

fn ram(m: &FleetMember, fleet_ram: u64) -> Option<Outlier> {
    if fleet_ram < OUTLIER_RAM_FLEET_MIN_BYTES || fleet_ram == 0 {
        return None;
    }
    let share = m.ram_bytes as f32 / fleet_ram as f32;
    if share < OUTLIER_RAM_SHARE {
        return None;
    }
    Some(Outlier {
        member: m.id,
        kind: OutlierKind::Ram,
        share,
        value: m.ram_bytes as f64,
        reason: Arc::from(format!(
            "{} = {:.0}% of fleet RAM",
            format_bytes(m.ram_bytes),
            share * 100.0
        )),
    })
}

fn cpu(m: &FleetMember, fleet_cpu: f32) -> Option<Outlier> {
    if fleet_cpu < OUTLIER_CPU_FLEET_MIN_PCT || fleet_cpu <= 0.0 {
        return None;
    }
    let share = m.cpu_pct / fleet_cpu;
    if share < OUTLIER_CPU_SHARE {
        return None;
    }
    Some(Outlier {
        member: m.id,
        kind: OutlierKind::Cpu,
        share,
        value: f64::from(m.cpu_pct),
        reason: Arc::from(format!("{:.1}% = {:.0}% of fleet CPU", m.cpu_pct, share * 100.0)),
    })
}

fn disk(m: &FleetMember, fleet_disk: f32) -> Option<Outlier> {
    if fleet_disk < OUTLIER_DISK_FLEET_MIN_MB_S || fleet_disk <= 0.0 {
        return None;
    }
    let used = m.disk_read_mb_s + m.disk_write_mb_s;
    let share = used / fleet_disk;
    if share < OUTLIER_DISK_SHARE {
        return None;
    }
    Some(Outlier {
        member: m.id,
        kind: OutlierKind::Disk,
        share,
        value: f64::from(used),
        reason: Arc::from(format!("{used:.1} MB/s = {:.0}% of fleet disk", share * 100.0)),
    })
}

/// One candidate per member (its strongest kind), then a global priority sort:
/// leak > growth > RAM > CPU > disk, ties by share and PID. Top two survive so
/// the UI can render `!2` without inventing a second culprit.
pub(crate) fn select_outliers(
    members: &[FleetMember],
    fleet_cpu: f32,
    fleet_ram: u64,
    fleet_disk: f32,
) -> Arc<[Outlier]> {
    if members.len() < 2 {
        return Arc::from(Vec::new());
    }
    let total_positive: i64 =
        members.iter().map(|m| m.delta_bytes_per_sec.max(0)).fold(0i64, i64::saturating_add);
    let mut candidates: Vec<Outlier> = Vec::new();
    for m in members {
        let found = leak(m)
            .or_else(|| growth(m, total_positive))
            .or_else(|| ram(m, fleet_ram))
            .or_else(|| cpu(m, fleet_cpu))
            .or_else(|| disk(m, fleet_disk));
        if let Some(outlier) = found {
            candidates.push(outlier);
        }
    }
    candidates.sort_by(|a, b| {
        rank(a.kind)
            .cmp(&rank(b.kind))
            .then_with(|| b.share.total_cmp(&a.share))
            .then_with(|| a.member.pid.cmp(&b.member.pid))
            .then_with(|| a.member.start_time.cmp(&b.member.start_time))
    });
    candidates.truncate(2);
    Arc::from(candidates)
}
