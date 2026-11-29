//! RAM delta computation for CpuTableState.
use std::collections::{HashMap, HashSet};
use std::sync::{mpsc, Mutex, OnceLock};
use std::thread;
use std::time::Instant;

use crate::modules::cpu::model::RawProcessCpuRow;

use super::CpuTableState;

type MenuJob = Box<dyn FnOnce() -> super::ActionMsg + Send>;
type QueuedMenuJob = (MenuJob, mpsc::Sender<super::ActionMsg>);
static ACTION_WORKER: OnceLock<Mutex<Option<mpsc::Sender<QueuedMenuJob>>>> = OnceLock::new();

const PANIC_FALLBACK: &str = "Action failed (internal error)";

fn failed_msg() -> super::ActionMsg {
    (PANIC_FALLBACK.to_owned(), None, Vec::new())
}

fn worker_slot() -> &'static Mutex<Option<mpsc::Sender<QueuedMenuJob>>> {
    ACTION_WORKER.get_or_init(|| Mutex::new(None))
}

/// Drops a dead sender so the next action respawns the worker instead of bricking.
fn reset_action_worker() {
    *worker_slot().lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn spawn_menu_worker() -> Option<mpsc::Sender<QueuedMenuJob>> {
    let (tx, rx) = mpsc::channel::<QueuedMenuJob>();
    let spawned = thread::Builder::new().name("pulse-menu-action".into()).spawn(move || {
        while let Ok((job, done_tx)) = rx.recv() {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            let _ = done_tx.send(result.unwrap_or_else(|_| failed_msg()));
        }
    });
    // A failed spawn stores nothing, so the next action can try again.
    spawned.ok().map(|_| tx)
}

fn action_worker() -> Option<mpsc::Sender<QueuedMenuJob>> {
    let mut slot = worker_slot().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(tx) = slot.as_ref() {
        return Some(tx.clone());
    }
    let tx = spawn_menu_worker()?;
    *slot = Some(tx.clone());
    Some(tx)
}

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
    /// Queues a menu action. Returns false when the job was NOT accepted (busy or no worker),
    /// so callers only apply optimistic UI state after real submission.
    pub fn spawn_menu_action(
        &mut self,
        job: impl FnOnce() -> super::ActionMsg + Send + 'static,
    ) -> bool {
        if self.action_rx.is_some() {
            return false;
        }
        self.last_action_msg = Some(("Working...".to_owned(), Instant::now()));
        let Some(worker) = action_worker() else {
            self.last_action_msg =
                Some(("Action failed (worker unavailable)".to_owned(), Instant::now()));
            return false;
        };
        let (done_tx, done_rx) = mpsc::channel();
        self.action_rx = Some(done_rx);
        let wrapped: MenuJob = Box::new(job);
        if worker.send((wrapped, done_tx)).is_err() {
            reset_action_worker();
            self.action_rx = None;
            self.last_action_msg =
                Some(("Action failed (worker disconnected)".to_owned(), Instant::now()));
            return false;
        }
        true
    }
    pub fn poll_menu_action(&mut self) {
        if let Some(rx) = self.action_rx.take() {
            match rx.try_recv() {
                Ok((msg, eco, rollbacks)) => {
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
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.action_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.action_rx = None;
                    self.last_action_msg =
                        Some(("Action failed (worker disconnected)".to_owned(), Instant::now()));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn spawned_worker_runs_jobs_and_survives_a_panic() {
        let tx = spawn_menu_worker().expect("menu worker must spawn");
        let (done_tx, done_rx) = mpsc::channel();
        tx.send((Box::new(|| ("ok".to_owned(), None, Vec::new())), done_tx)).unwrap();
        assert_eq!(done_rx.recv_timeout(Duration::from_secs(2)).unwrap().0, "ok");
        let (done_tx, done_rx) = mpsc::channel();
        tx.send((Box::new(|| -> super::super::ActionMsg { panic!("boom") }), done_tx)).unwrap();
        assert_eq!(
            done_rx.recv_timeout(Duration::from_secs(2)).unwrap().0,
            PANIC_FALLBACK,
            "a panicking job must not kill the worker"
        );
    }
}
