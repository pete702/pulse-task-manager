//! One bounded action runner owned by the application, not a global.
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};

/// Legacy UI message: summary, optional single EcoQoS update, rollback pairs.
pub(crate) type ActionMsg = (String, Option<(u32, u64, bool)>, Vec<((u32, u64), Option<bool>)>);

type Job = Box<dyn FnOnce() -> ActionMsg + Send + 'static>;

/// Queue depth: enough to absorb a burst, small enough to reject visibly.
pub const ACTION_QUEUE_CAP: usize = 8;

const PANIC_FALLBACK: &str = "Action failed (internal error)";

pub struct ActionService {
    tx: Option<SyncSender<Job>>,
    rx: Receiver<ActionMsg>,
    worker: Option<JoinHandle<()>>,
}

impl ActionService {
    pub fn new() -> Self {
        let (tx, job_rx) = mpsc::sync_channel::<Job>(ACTION_QUEUE_CAP);
        let (done_tx, rx) = mpsc::channel::<ActionMsg>();
        let worker = thread::Builder::new()
            .name("pulse-action".into())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                    let msg =
                        result.unwrap_or_else(|_| (PANIC_FALLBACK.to_owned(), None, Vec::new()));
                    if done_tx.send(msg).is_err() {
                        break;
                    }
                }
            })
            .ok();
        let tx = if worker.is_some() { Some(tx) } else { None };
        Self { tx, rx, worker }
    }

    /// True only when the job reached the queue. A full queue is a visible reject.
    pub fn submit(&self, job: impl FnOnce() -> ActionMsg + Send + 'static) -> bool {
        let Some(tx) = &self.tx else { return false };
        match tx.try_send(Box::new(job)) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => false,
        }
    }

    /// Drains every finished job. Never blocks the UI thread.
    pub fn poll(&self) -> Vec<ActionMsg> {
        self.rx.try_iter().collect()
    }

    /// Stops accepting work and joins the worker; safe to call more than once.
    pub fn shutdown_and_join(&mut self) {
        self.tx = None;
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for ActionService {
    fn drop(&mut self) {
        self.shutdown_and_join();
    }
}

impl Default for ActionService {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for ActionService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActionService")
            .field("accepting", &self.tx.is_some())
            .field("worker", &self.worker.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn worker_runs_jobs_and_survives_a_panic() {
        let mut svc = ActionService::new();
        assert!(svc.submit(|| ("ok".to_owned(), None, Vec::new())));
        let mut got = Vec::new();
        for _ in 0..100 {
            got = svc.poll();
            if !got.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(got[0].0, "ok");

        assert!(svc.submit(|| -> ActionMsg { panic!("boom") }));
        let mut got = Vec::new();
        for _ in 0..100 {
            got = svc.poll();
            if !got.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(got[0].0, PANIC_FALLBACK);
        svc.shutdown_and_join();
    }

    #[test]
    fn full_queue_is_rejected_instead_of_dropped_silently() {
        let svc = ActionService::new();
        let (started_tx, started_rx) = mpsc::channel::<()>();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let blocker = move || -> ActionMsg {
            let _ = started_tx.send(());
            let _ = release_rx.recv();
            ("released".to_owned(), None, Vec::new())
        };
        assert!(svc.submit(blocker), "the worker must take the blocker");
        started_rx.recv_timeout(Duration::from_secs(1)).expect("worker must start the blocker");
        for _ in 0..ACTION_QUEUE_CAP {
            assert!(svc.submit(|| ("queued".to_owned(), None, Vec::new())));
        }
        assert!(
            !svc.submit(|| ("overflow".to_owned(), None, Vec::new())),
            "the ninth job must be rejected visibly"
        );
        let _ = release_tx.send(());
    }

    #[test]
    fn shutdown_is_idempotent_and_joins() {
        let mut svc = ActionService::new();
        assert!(svc.submit(|| ("done".to_owned(), None, Vec::new())));
        svc.shutdown_and_join();
        svc.shutdown_and_join();
        assert!(!svc.submit(|| ("late".to_owned(), None, Vec::new())));
    }
}
