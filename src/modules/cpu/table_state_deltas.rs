//! RAM delta computation and the owned action-runner bridge for CpuTableState.
use std::collections::{HashMap, HashSet};
use std::time::Instant;

use crate::core::action::model::{ActionReport, ActionStatus, ActionVerb};
use crate::core::action::{ActionService, SubmitError};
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

    /// Queues a structured request and counts it until its report arrives.
    pub fn submit_action_request(
        &mut self,
        request: crate::core::action::model::ActionRequest,
    ) -> bool {
        self.last_action_msg = Some(("Working...".to_owned(), Instant::now()));
        self.last_action_report = None;
        #[cfg(test)]
        if self.force_unavailable_actions {
            self.last_action_msg =
                Some(("Action rejected: worker unavailable".to_owned(), Instant::now()));
            return false;
        }
        #[cfg(test)]
        if self.force_reject_actions {
            self.last_action_msg = Some(("Action rejected: queue full".to_owned(), Instant::now()));
            return false;
        }
        let svc = self.actions.get_or_insert_with(ActionService::new);
        match svc.submit_request(request) {
            Ok(()) => {
                self.pending_actions = self.pending_actions.saturating_add(1);
                true
            }
            Err(SubmitError::QueueFull) => {
                self.last_action_msg =
                    Some(("Action rejected: queue full".to_owned(), Instant::now()));
                false
            }
            Err(SubmitError::Unavailable) => {
                self.last_action_msg =
                    Some(("Action rejected: worker unavailable".to_owned(), Instant::now()));
                false
            }
        }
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
        if self.force_unavailable_actions {
            self.last_action_msg =
                Some(("Action rejected: worker unavailable".to_owned(), Instant::now()));
            return false;
        }
        #[cfg(test)]
        if self.force_reject_actions {
            self.last_action_msg = Some(("Action rejected: queue full".to_owned(), Instant::now()));
            return false;
        }
        let svc = self.actions.get_or_insert_with(ActionService::new);
        if svc.submit(job) {
            self.pending_actions = self.pending_actions.saturating_add(1);
            return true;
        }
        match svc.last_submit_error().unwrap_or(SubmitError::QueueFull) {
            SubmitError::QueueFull => {
                self.last_action_msg =
                    Some(("Action rejected: queue full".to_owned(), Instant::now()));
            }
            SubmitError::Unavailable => {
                self.last_action_msg =
                    Some(("Action rejected: worker unavailable".to_owned(), Instant::now()));
            }
        }
        false
    }

    pub fn poll_menu_action(&mut self) {
        let (collected, reports) = match self.actions.as_ref() {
            Some(svc) => (svc.poll(), svc.poll_reports()),
            None => (Vec::new(), Vec::new()),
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
        if messages.is_empty() && reports.is_empty() {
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
            let display =
                match msg.strip_prefix(crate::app_memory_deep_clean::DEEP_CLEAN_MSG_PREFIX) {
                    Some(rest) => {
                        self.memory_deep_clean_msg = Some(rest.to_owned());
                        rest.to_owned()
                    }
                    None => msg,
                };
            self.last_action_msg = Some((display, Instant::now()));
            self.dirty = true;
        }
        for report in reports {
            self.pending_actions = self.pending_actions.saturating_sub(1);
            self.last_action_report = Some(report.clone());
            self.apply_action_report(&report);
            if report.verb == ActionVerb::Trim
                && self.memory_trim_scope == Some(report.scope.primary())
            {
                self.memory_trim_msg = Some(crate::app_memory_trim::format_trim_result(&report));
                self.memory_trim_scope = None;
            }
            self.last_action_msg = Some((report.summary, Instant::now()));
            self.dirty = true;
            crate::core::request_process_scan();
            #[cfg(test)]
            {
                self.post_action_scan_requests = self.post_action_scan_requests.saturating_add(1);
            }
        }
    }

    /// Applies the EcoQoS half of a structured report without guessing a direction.
    fn apply_action_report(&mut self, report: &ActionReport) {
        if !matches!(report.verb, ActionVerb::Quiet | ActionVerb::Unquiet) {
            return;
        }
        for outcome in &report.outcomes {
            let key = (outcome.target.pid, outcome.target.id.start_time);
            match (&outcome.status, report.eco_enable) {
                (ActionStatus::Ok, Some(enable)) => {
                    self.record_eco_override(key.0, key.1, enable);
                    if enable {
                        crate::platform::qos::pending_insert(key, Some(true));
                    }
                }
                (ActionStatus::Ok, None) => {
                    // A mixed restore has no single report-wide value; its per-target
                    // previous state is the value that was just applied.
                    if let Some(prev) = outcome.eco_prev {
                        self.record_eco_override(key.0, key.1, prev);
                        if prev {
                            crate::platform::qos::pending_insert(key, Some(true));
                        }
                    } else {
                        self.apply_eco_rollbacks(&[(key, None)]);
                    }
                }
                (_, _) => self.apply_eco_rollbacks(&[(key, outcome.eco_prev)]),
            }
        }
    }

    /// Queues the inverse of the most recent reversible report.
    pub fn undo_last_action(&mut self) -> Result<(), SubmitError> {
        let Some(svc) = self.actions.as_ref() else {
            self.last_action_msg =
                Some(("Undo unavailable: worker unavailable".to_owned(), Instant::now()));
            return Err(SubmitError::Unavailable);
        };
        let had_undo = svc.has_undo();
        let result = svc.undo_last();
        match result {
            Ok(()) if had_undo => {
                self.last_action_msg = Some(("Undo queued".to_owned(), Instant::now()));
                Ok(())
            }
            Ok(()) => {
                self.last_action_msg = Some(("Nothing to undo".to_owned(), Instant::now()));
                Ok(())
            }
            Err(SubmitError::QueueFull) => {
                self.last_action_msg =
                    Some(("Undo rejected: queue full".to_owned(), Instant::now()));
                Err(SubmitError::QueueFull)
            }
            Err(SubmitError::Unavailable) => {
                self.last_action_msg =
                    Some(("Undo unavailable: worker unavailable".to_owned(), Instant::now()));
                Err(SubmitError::Unavailable)
            }
        }
    }

    /// True while at least one submitted action is still waiting for its result.
    pub(crate) fn actions_busy(&self) -> bool {
        self.pending_actions > 0
    }

    /// True when the action runner retains a reversible report.
    pub fn action_undo_available(&self) -> bool {
        self.actions.as_ref().is_some_and(|svc| svc.has_undo())
    }
}
