//! RAM delta computation and the owned action-runner bridge for CpuTableState.
use std::collections::{HashMap, HashSet};
use std::time::Instant;

use crate::core::action::ActionService;
use crate::modules::cpu::model::RawProcessCpuRow;

use super::CpuTableState;

impl CpuTableState {
    pub(crate) fn compute_ram_deltas(
        &mut self,
        rows: &[RawProcessCpuRow],
        now: Instant,
        scan_changed: bool,
        scan_generation: u64,
    ) -> HashMap<(u32, u64), i64> {
        if rows.is_empty() {
            self.ram_baseline.clear();
        }
        if self.ram_baseline.len() > rows.len() + 32 {
            let live: HashSet<(u32, u64)> = rows.iter().map(|r| (r.pid, r.start_time)).collect();
            self.ram_baseline.retain(|k, _| live.contains(k));
        }
        if !scan_changed {
            let mut deltas = HashMap::with_capacity(rows.len());
            for row in rows {
                let delta =
                    self.ram_baseline.get(&(row.pid, row.start_time)).map_or(0, |prev| prev.2);
                deltas.insert((row.pid, row.start_time), delta);
            }
            return deltas;
        }
        let mut deltas = HashMap::with_capacity(rows.len());
        for row in rows {
            let key = (row.pid, row.start_time);
            let delta = self.ram_baseline.get(&key).map_or(0, |prev| {
                let raw_dt = now.saturating_duration_since(prev.1).as_secs_f32();
                if raw_dt > 15.0 {
                    0
                } else {
                    // Minimum dt guard (raw_dt.max(1.0)) already enforces the floor.
                    let max_dt = 15.0_f32;
                    let dt = raw_dt.max(1.0).min(max_dt);
                    let scale = (10.0 / dt).min(10.0);
                    let diff = row.ram_bytes as i64 - prev.0 as i64;
                    ((diff as f32) * scale).round() as i64
                }
            });
            deltas.insert(key, delta);
        }
        self.ram_baseline = rows
            .iter()
            .map(|row| {
                let delta = deltas.get(&(row.pid, row.start_time)).copied().unwrap_or(0);
                ((row.pid, row.start_time), (row.ram_bytes, now, delta))
            })
            .collect();
        self.baseline_scan_gen = scan_generation;
        deltas
    }

    /// Queues a menu action through the owned runner. Returns false only when the
    /// job was not accepted (full queue or dead worker), so callers apply optimistic
    /// UI state only after a real submission.
    pub fn spawn_menu_action(
        &mut self,
        job: impl FnOnce() -> super::ActionMsg + Send + 'static,
    ) -> bool {
        self.last_action_msg = Some(("Working...".to_owned(), Instant::now()));
        #[cfg(test)]
        if self.force_reject_actions {
            self.last_action_msg = Some(("Action rejected: queue full".to_owned(), Instant::now()));
            return false;
        }
        let svc = self.actions.get_or_insert_with(ActionService::new);
        if !svc.submit(job) {
            self.last_action_msg = Some(("Action rejected: queue full".to_owned(), Instant::now()));
            return false;
        }
        self.pending_actions = self.pending_actions.saturating_add(1);
        true
    }

    pub fn poll_menu_action(&mut self) {
        let collected = match self.actions.as_ref() {
            Some(svc) => svc.poll(),
            None => Vec::new(),
        };
        #[cfg(test)]
        let messages = {
            let mut messages = collected;
            if let Some(rx) = self.test_action_rx.take() {
                messages.extend(rx.try_iter());
            }
            messages
        };
        #[cfg(not(test))]
        let messages = collected;
        if messages.is_empty() {
            return;
        }
        for (msg, eco, rollbacks) in messages {
            self.pending_actions = self.pending_actions.saturating_sub(1);
            if let Some((pid, st, on)) = eco {
                self.record_eco_override(pid, st, on);
                crate::platform::qos::pending_insert((pid, st), Some(on));
                crate::core::request_process_scan();
            }
            if !rollbacks.is_empty() {
                self.apply_eco_rollbacks(&rollbacks);
            }
            self.last_action_msg = Some((msg, Instant::now()));
            self.dirty = true;
        }
    }

    /// True while at least one submitted action is still waiting for its result.
    pub(crate) fn actions_busy(&self) -> bool {
        self.pending_actions > 0
    }
}
