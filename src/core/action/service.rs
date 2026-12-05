//! One bounded action runner owned by the application, not a global.
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use self::service_exec::{
    execute_request, execute_restore, panic_request_report, panic_restore_report,
};
use super::model::{ActionReport, ActionRequest, ActionScope, ActionTarget, ActionVerb, UndoToken};
use super::ops::{ProcessOps, RealOps};

#[path = "service_exec.rs"]
mod service_exec;

/// Legacy UI message: summary, optional single EcoQoS update, rollback pairs.
pub(crate) type ActionMsg = (String, Option<(u32, u64, bool)>, Vec<((u32, u64), Option<bool>)>);

type LegacyJob = Box<dyn FnOnce() -> ActionMsg + Send + 'static>;

enum JobKind {
    Legacy(LegacyJob),
    Request(ActionRequest),
    RestoreEco(ActionScope, Vec<(ActionTarget, Option<bool>)>),
}

/// Queue depth: enough to absorb a burst, small enough to reject visibly.
pub const ACTION_QUEUE_CAP: usize = 8;

/// Number of reversible reports retained for the undo command.
pub const UNDO_JOURNAL_CAP: usize = 8;

const PANIC_FALLBACK: &str = "Action failed (internal error)";

type Journal = Arc<Mutex<VecDeque<UndoToken>>>;

/// Why a submission did not reach the worker queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmitError {
    QueueFull,
    Unavailable,
}

pub struct ActionService {
    tx: Option<SyncSender<JobKind>>,
    rx: Receiver<ActionMsg>,
    report_rx: Receiver<ActionReport>,
    journal: Journal,
    last_error: Mutex<Option<SubmitError>>,
    worker: Option<JoinHandle<()>>,
}

impl ActionService {
    pub fn new() -> Self {
        Self::spawn(Arc::new(RealOps))
    }

    fn spawn(ops: Arc<dyn ProcessOps>) -> Self {
        let (tx, job_rx) = mpsc::sync_channel::<JobKind>(ACTION_QUEUE_CAP);
        let (done_tx, rx) = mpsc::channel::<ActionMsg>();
        let (report_tx, report_rx) = mpsc::channel::<ActionReport>();
        let journal: Journal = Arc::new(Mutex::new(VecDeque::new()));
        let worker_journal = Arc::clone(&journal);
        let worker = thread::Builder::new()
            .name("pulse-action".into())
            .spawn(move || worker_loop(job_rx, done_tx, report_tx, ops, worker_journal))
            .ok();
        let tx = if worker.is_some() { Some(tx) } else { None };
        Self { tx, rx, report_rx, journal, last_error: Mutex::new(None), worker }
    }

    #[cfg(test)]
    pub(crate) fn with_ops(ops: Arc<dyn ProcessOps>) -> Self {
        Self::spawn(ops)
    }

    #[cfg(test)]
    pub(crate) fn without_worker() -> Self {
        let (_done_tx, rx) = mpsc::channel();
        let (_report_tx, report_rx) = mpsc::channel();
        Self {
            tx: None,
            rx,
            report_rx,
            journal: Arc::new(Mutex::new(VecDeque::new())),
            last_error: Mutex::new(None),
            worker: None,
        }
    }

    /// Legacy submission kept for the existing menu bridge.
    pub fn submit(&self, job: impl FnOnce() -> ActionMsg + Send + 'static) -> bool {
        self.submit_job(job).is_ok()
    }

    /// Legacy submission with an explicit rejection reason.
    pub fn submit_job(
        &self,
        job: impl FnOnce() -> ActionMsg + Send + 'static,
    ) -> Result<(), SubmitError> {
        self.enqueue(JobKind::Legacy(Box::new(job)))
    }

    /// Queues a structured request; one report is produced per accepted request.
    pub fn submit_request(&self, request: ActionRequest) -> Result<(), SubmitError> {
        self.enqueue(JobKind::Request(request))
    }

    fn enqueue(&self, job: JobKind) -> Result<(), SubmitError> {
        let result = match &self.tx {
            Some(tx) => match tx.try_send(job) {
                Ok(()) => Ok(()),
                Err(TrySendError::Full(_)) => Err(SubmitError::QueueFull),
                Err(TrySendError::Disconnected(_)) => Err(SubmitError::Unavailable),
            },
            None => Err(SubmitError::Unavailable),
        };
        let last = match &result {
            Ok(()) => None,
            Err(error) => Some(*error),
        };
        *self.last_error.lock().unwrap_or_else(|e| e.into_inner()) = last;
        result
    }

    /// Rejection reason for the most recent legacy submission.
    pub(crate) fn last_submit_error(&self) -> Option<SubmitError> {
        *self.last_error.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Drains every finished legacy job. Never blocks the UI thread.
    pub fn poll(&self) -> Vec<ActionMsg> {
        self.rx.try_iter().collect()
    }

    /// Drains every finished structured report. Never blocks the UI thread.
    pub fn poll_reports(&self) -> Vec<ActionReport> {
        self.report_rx.try_iter().collect()
    }

    /// True when at least one reversible report is waiting in the journal.
    pub fn has_undo(&self) -> bool {
        !self.journal.lock().unwrap_or_else(|e| e.into_inner()).is_empty()
    }

    /// Re-submits the inverse of the most recent reversible report.
    pub fn undo_last(&self) -> Result<(), SubmitError> {
        let Some(token) = self.pop_undo() else { return Ok(()) };
        let result = self.submit_undo(&token);
        if result.is_err() {
            self.push_undo(token);
        }
        result
    }

    fn pop_undo(&self) -> Option<UndoToken> {
        self.journal.lock().unwrap_or_else(|e| e.into_inner()).pop_back()
    }

    fn push_undo(&self, token: UndoToken) {
        let mut journal = self.journal.lock().unwrap_or_else(|e| e.into_inner());
        journal.push_back(token);
        while journal.len() > UNDO_JOURNAL_CAP {
            journal.pop_front();
        }
    }

    fn submit_undo(&self, token: &UndoToken) -> Result<(), SubmitError> {
        match token {
            UndoToken::Resume(scope, targets) => self.submit_resume(*scope, targets),
            UndoToken::RestoreEco(scope, pairs) => self.submit_restore(*scope, pairs),
        }
    }

    fn submit_resume(
        &self,
        scope: ActionScope,
        targets: &[ActionTarget],
    ) -> Result<(), SubmitError> {
        if targets.is_empty() {
            return Ok(());
        }
        self.submit_request(ActionRequest {
            verb: ActionVerb::Thaw,
            scope,
            targets: targets.to_vec(),
            prev_eco: vec![None; targets.len()],
        })
    }

    /// A mixed EcoQoS undo stays one job so every target is restored by one report.
    fn submit_restore(
        &self,
        scope: ActionScope,
        pairs: &[(ActionTarget, Option<bool>)],
    ) -> Result<(), SubmitError> {
        if pairs.is_empty() {
            return Ok(());
        }
        self.enqueue(JobKind::RestoreEco(scope, pairs.to_vec()))
    }

    /// Stops accepting work and joins the worker; safe to call more than once.
    pub fn shutdown_and_join(&mut self) {
        self.tx = None;
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn worker_loop(
    job_rx: Receiver<JobKind>,
    done_tx: Sender<ActionMsg>,
    report_tx: Sender<ActionReport>,
    ops: Arc<dyn ProcessOps>,
    journal: Journal,
) {
    while let Ok(job) = job_rx.recv() {
        match job {
            JobKind::Legacy(job) => {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                let msg = result.unwrap_or_else(|_| (PANIC_FALLBACK.to_owned(), None, Vec::new()));
                if done_tx.send(msg).is_err() {
                    break;
                }
            }
            JobKind::Request(request) => {
                let fallback = request.clone();
                let executed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    execute_request(ops.as_ref(), request)
                }));
                let report = executed.unwrap_or_else(|_| panic_request_report(fallback));
                if let Some(token) = report.undo.clone() {
                    push_journal(&journal, token);
                }
                if report_tx.send(report).is_err() {
                    break;
                }
            }
            JobKind::RestoreEco(scope, pairs) => {
                let fallback = pairs.clone();
                let executed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    execute_restore(ops.as_ref(), scope, pairs)
                }));
                let report = executed.unwrap_or_else(|_| panic_restore_report(scope, fallback));
                if report_tx.send(report).is_err() {
                    break;
                }
            }
        }
    }
}

fn push_journal(journal: &Journal, token: UndoToken) {
    let mut guard = journal.lock().unwrap_or_else(|e| e.into_inner());
    guard.push_back(token);
    while guard.len() > UNDO_JOURNAL_CAP {
        guard.pop_front();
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
#[path = "service_tests.rs"]
mod request_tests;
