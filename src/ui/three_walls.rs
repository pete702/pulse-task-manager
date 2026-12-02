//! Three Walls badge: at-a-glance Windows memory pressure indicator.

use crate::core::SystemSnapshot;
use crate::modules::memory::model::MemorySnapshot;

/// Honest Three Walls badge state: optimal, elevated, memory wall, or unconfirmed telemetry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallState {
    Unconfirmed,
    Optimal,
    Elevated,
    MemoryWall,
}

impl WallState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unconfirmed => "[ [~] INITIALIZING TELEMETRY ]",
            Self::Optimal => "[ * SYSTEM OPTIMAL ]",
            Self::Elevated => "[ * RAM ELEVATED ]",
            Self::MemoryWall => "[ ^ MEMORY WALL ]",
        }
    }
}

fn wall_from_pcts(ram: f32, commit: f32) -> WallState {
    if !ram.is_finite() || !commit.is_finite() {
        return WallState::Unconfirmed;
    }
    if ram >= crate::theme::LOAD_WARN_PCT {
        WallState::MemoryWall
    } else if ram >= crate::theme::LOAD_ELEVATED_PCT || commit >= 80.0 {
        WallState::Elevated
    } else {
        WallState::Optimal
    }
}

fn evaluate_memory(mem: &MemorySnapshot) -> WallState {
    // Never claim "optimal" without confirmed kernel/RAM telemetry.
    if mem.snapshot_id == 0 || mem.ram_total_bytes == 0 || !mem.kernel_metrics_valid {
        return WallState::Unconfirmed;
    }
    let (ram, commit) = (mem.ram_usage_percent(), mem.commit_charge_pct());
    if !ram.is_finite() || !commit.is_finite() {
        return WallState::Unconfirmed;
    }
    wall_from_pcts(ram, commit)
}

/// Evaluates the badge state for a telemetry snapshot.
pub fn evaluate(snap: &SystemSnapshot) -> WallState {
    match snap.memory.as_ref() {
        Some(mem) => evaluate_memory(mem),
        None => WallState::Unconfirmed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(ram_used: u64, commit_used: u64) -> SystemSnapshot {
        let mem = MemorySnapshot {
            ram_total_bytes: 100,
            ram_used_bytes: ram_used,
            commit_total_bytes: commit_used,
            commit_limit_bytes: 100,
            snapshot_id: 1,
            kernel_metrics_valid: true,
            ..Default::default()
        };
        SystemSnapshot::new(1, 10.0, Some(mem))
    }

    #[test]
    fn test_memory_wall_state() {
        assert_eq!(evaluate(&snapshot(90, 10)), WallState::MemoryWall);
        assert_eq!(WallState::MemoryWall.label(), "[ ^ MEMORY WALL ]");
    }

    #[test]
    fn test_ram_elevated_state() {
        assert_eq!(evaluate(&snapshot(75, 10)), WallState::Elevated);
        assert_eq!(evaluate(&snapshot(50, 85)), WallState::Elevated);
        assert_eq!(WallState::Elevated.label(), "[ * RAM ELEVATED ]");
    }

    #[test]
    fn test_optimal_state_and_missing_memory() {
        assert_eq!(evaluate(&snapshot(50, 50)), WallState::Optimal);
        assert_eq!(evaluate(&SystemSnapshot::new(1, 10.0, None)), WallState::Unconfirmed);
        assert_eq!(WallState::Optimal.label(), "[ * SYSTEM OPTIMAL ]");
        assert_eq!(WallState::Unconfirmed.label(), "[ [~] INITIALIZING TELEMETRY ]");
    }

    #[test]
    fn test_both_cpu_and_memory_none() {
        let snap = SystemSnapshot::new(1, 10.0, None);
        assert!(snap.cpu.is_none());
        assert!(snap.memory.is_none());
        assert_eq!(evaluate(&snap), WallState::Unconfirmed);
    }

    #[test]
    fn test_unconfirmed_until_telemetry_is_valid() {
        let mut mem = MemorySnapshot {
            ram_total_bytes: 100,
            ram_used_bytes: 10,
            commit_total_bytes: 10,
            commit_limit_bytes: 100,
            snapshot_id: 0,
            kernel_metrics_valid: true,
            ..Default::default()
        };
        assert_eq!(evaluate_memory(&mem), WallState::Unconfirmed);
        mem.snapshot_id = 3;
        mem.kernel_metrics_valid = false;
        assert_eq!(evaluate_memory(&mem), WallState::Unconfirmed);
        mem.kernel_metrics_valid = true;
        assert_eq!(evaluate_memory(&mem), WallState::Optimal);
    }

    #[test]
    fn test_non_finite_is_unconfirmed() {
        assert_eq!(wall_from_pcts(f32::NAN, 50.0), WallState::Unconfirmed);
        assert_eq!(wall_from_pcts(50.0, f32::NAN), WallState::Unconfirmed);
        assert_eq!(wall_from_pcts(f32::INFINITY, 50.0), WallState::Unconfirmed);
        assert_eq!(wall_from_pcts(50.0, f32::INFINITY), WallState::Unconfirmed);
        assert_eq!(wall_from_pcts(f32::NEG_INFINITY, 50.0), WallState::Unconfirmed);
    }
}
