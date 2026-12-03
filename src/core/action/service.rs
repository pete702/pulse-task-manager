//! One bounded action runner owned by the application, not a global.
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use super::model::{
    ActionOutcome, ActionReport, ActionRequest, ActionScope, ActionStatus, ActionTarget,
    ActionVerb, SkipReason, UndoToken,
};
use super::ops::{classify_error, ProcessOps, RealOps};

/// Legacy UI message: summary, optional single EcoQoS update, rollback pairs.
pub(crate) type ActionMsg = (String, Option<(u32, u64, bool)>, Vec<((u32, u64), Option<bool>)>);

type LegacyJob = Box<dyn FnOnce() -> ActionMsg + Send + 'static>;

enum JobKind {
    Legacy(LegacyJob),
    Request(ActionRequest),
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
            UndoToken::Resume(targets) => self.submit_resume(targets),
            UndoToken::RestoreEco(pairs) => self.submit_restore(pairs),
        }
    }

    fn submit_resume(&self, targets: &[ActionTarget]) -> Result<(), SubmitError> {
        if targets.is_empty() {
            return Ok(());
        }
        self.submit_request(ActionRequest {
            verb: ActionVerb::Thaw,
            scope: scope_for(targets),
            targets: targets.to_vec(),
            prev_eco: vec![None; targets.len()],
        })
    }

    fn submit_restore(&self, pairs: &[(ActionTarget, Option<bool>)]) -> Result<(), SubmitError> {
        let mut enable = Vec::new();
        let mut disable = Vec::new();
        for (target, prev) in pairs {
            if *prev == Some(true) {
                enable.push(target.clone());
            } else {
                disable.push(target.clone());
            }
        }
        if !enable.is_empty() {
            self.submit_eco(ActionVerb::Quiet, enable)?;
        }
        if !disable.is_empty() {
            self.submit_eco(ActionVerb::Unquiet, disable)?;
        }
        Ok(())
    }

    fn submit_eco(&self, verb: ActionVerb, targets: Vec<ActionTarget>) -> Result<(), SubmitError> {
        let prev_eco = vec![None; targets.len()];
        self.submit_request(ActionRequest { verb, scope: scope_for(&targets), targets, prev_eco })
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
                let report = executed.unwrap_or_else(|_| panic_report(fallback));
                if let Some(token) = report.undo.clone() {
                    push_journal(&journal, token);
                }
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

fn execute_request(ops: &dyn ProcessOps, request: ActionRequest) -> ActionReport {
    validate_request(&request);
    let mut outcomes = Vec::with_capacity(request.targets.len());
    let mut ok = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut reclaimed_bytes = 0u64;
    let mut frozen = Vec::new();
    let mut quieted: Vec<(ActionTarget, Option<bool>)> = Vec::new();

    for (index, target) in request.targets.iter().enumerate() {
        let prev = request.prev_eco.get(index).copied().flatten();
        match run_one(ops, request.verb, target) {
            Ok(reclaimed) => {
                ok += 1;
                if let Some(bytes) = reclaimed {
                    reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                }
                if request.verb == ActionVerb::Freeze {
                    frozen.push(target.clone());
                }
                if request.verb == ActionVerb::Quiet {
                    quieted.push((target.clone(), prev));
                }
                outcomes.push(ActionOutcome {
                    target: target.clone(),
                    status: ActionStatus::Ok,
                    detail: success_detail(request.verb, target, reclaimed),
                    reclaimed_bytes: reclaimed,
                });
            }
            Err(message) => {
                let reason = classify_error(&message);
                let status = if reason == SkipReason::Other {
                    failed += 1;
                    ActionStatus::Failed(message.clone())
                } else {
                    skipped += 1;
                    ActionStatus::Skipped(reason)
                };
                outcomes.push(ActionOutcome {
                    target: target.clone(),
                    status,
                    detail: format!("{}: {message}", reason.label()),
                    reclaimed_bytes: None,
                });
            }
        }
    }

    let undo = match request.verb {
        ActionVerb::Freeze if !frozen.is_empty() => Some(UndoToken::Resume(frozen)),
        ActionVerb::Quiet if !quieted.is_empty() => Some(UndoToken::RestoreEco(quieted)),
        _ => None,
    };
    let summary =
        build_summary(request.verb, request.targets.len(), ok, skipped, failed, reclaimed_bytes);
    ActionReport {
        verb: request.verb,
        scope: request.scope,
        total: request.targets.len(),
        ok,
        skipped,
        failed,
        reclaimed_bytes,
        outcomes,
        undo,
        summary,
    }
}

fn validate_request(request: &ActionRequest) {
    debug_assert!(ActionVerb::ALL.contains(&request.verb));
    if let Some(first) = request.targets.first() {
        debug_assert_eq!(request.scope.primary(), first.id);
    }
    debug_assert!(request.prev_eco.is_empty() || request.prev_eco.len() == request.targets.len());
}

fn run_one(
    ops: &dyn ProcessOps,
    verb: ActionVerb,
    target: &ActionTarget,
) -> Result<Option<u64>, String> {
    match verb {
        ActionVerb::Trim => ops.trim(target),
        ActionVerb::Freeze => ops.freeze(target).map(|()| None),
        ActionVerb::Thaw => ops.thaw(target).map(|()| None),
        ActionVerb::Quiet => ops.quiet(target).map(|()| None),
        ActionVerb::Unquiet => ops.unquiet(target).map(|()| None),
        ActionVerb::End => ops.end(target).map(|()| None),
    }
}

fn success_detail(verb: ActionVerb, target: &ActionTarget, reclaimed: Option<u64>) -> String {
    match (verb, reclaimed) {
        (ActionVerb::Trim, Some(bytes)) => {
            format!("Trimmed {} ({} bytes reclaimed)", target.name, bytes)
        }
        _ => format!("{} {} (PID {})", verb.label(), target.name, target.pid),
    }
}

fn panic_report(request: ActionRequest) -> ActionReport {
    let total = request.targets.len();
    let outcomes = request
        .targets
        .iter()
        .map(|target| ActionOutcome {
            target: target.clone(),
            status: ActionStatus::Failed(PANIC_FALLBACK.to_owned()),
            detail: PANIC_FALLBACK.to_owned(),
            reclaimed_bytes: None,
        })
        .collect();
    ActionReport {
        verb: request.verb,
        scope: request.scope,
        total,
        ok: 0,
        skipped: 0,
        failed: total,
        reclaimed_bytes: 0,
        outcomes,
        undo: None,
        summary: build_summary(request.verb, total, 0, 0, total, 0),
    }
}

fn build_summary(
    verb: ActionVerb,
    total: usize,
    ok: usize,
    skipped: usize,
    failed: usize,
    reclaimed: u64,
) -> String {
    let mut summary = format!("{}: {}/{} ok", verb.label(), ok, total);
    if skipped > 0 {
        summary.push_str(&format!(", {skipped} skipped"));
    }
    if failed > 0 {
        summary.push_str(&format!(", {failed} failed"));
    }
    if reclaimed > 0 {
        summary.push_str(&format!(", {reclaimed} bytes reclaimed"));
    }
    summary
}

fn scope_for(targets: &[ActionTarget]) -> ActionScope {
    let id = targets
        .first()
        .map_or_else(|| crate::modules::cpu::model::ProcessId::new(0, 0), |target| target.id);
    ActionScope::Member(id)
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
