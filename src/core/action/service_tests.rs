//! Structured request execution, undo journal and rejection reason tests.
use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::core::action::model::{ActionScope, ActionStatus, SkipReason};
use crate::core::action::ops::{FakeOps, FakeReply, ProcessOps};
use crate::platform::process_error::ProcessError;

fn target(pid: u32) -> ActionTarget {
    ActionTarget {
        id: crate::modules::cpu::model::ProcessId::new(pid, 10),
        pid,
        name: Arc::from("app.exe"),
        creation_time: Some(10),
        exe_path: None,
    }
}

fn request(verb: ActionVerb, pids: &[u32], prev_eco: Vec<Option<bool>>) -> ActionRequest {
    let targets: Vec<_> = pids.iter().copied().map(target).collect();
    ActionRequest { verb, scope: ActionScope::Member(targets[0].id), targets, prev_eco }
}

fn wait_reports(svc: &ActionService, wanted: usize) -> Vec<ActionReport> {
    let mut reports = Vec::new();
    for _ in 0..500 {
        reports.extend(svc.poll_reports());
        if reports.len() >= wanted {
            return reports;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("expected {wanted} report(s), got {}", reports.len());
}

fn fake_service(fake: &Arc<FakeOps>) -> ActionService {
    let ops: Arc<dyn ProcessOps> = fake.clone();
    ActionService::with_ops(ops)
}

#[test]
fn partial_trim_reports_each_target_and_reclaimed_bytes() {
    let fake = Arc::new(FakeOps::new());
    fake.set(ActionVerb::Trim, 1, FakeReply::OkReclaim(100));
    fake.set(ActionVerb::Trim, 2, FakeReply::Err(ProcessError::IdentityMismatch));
    fake.set(ActionVerb::Trim, 3, FakeReply::Err(ProcessError::Protected));
    fake.set(ActionVerb::Trim, 4, FakeReply::Err(ProcessError::AccessDenied));
    fake.set(ActionVerb::Trim, 5, FakeReply::Err(ProcessError::NotFound));
    let mut svc = fake_service(&fake);

    svc.submit_request(request(ActionVerb::Trim, &[1, 2, 3, 4, 5], Vec::new()))
        .expect("request must queue");
    let reports = wait_reports(&svc, 1);
    let report = &reports[0];
    assert_eq!(report.total, 5);
    assert_eq!(report.ok, 1);
    assert_eq!(report.skipped, 4);
    assert_eq!(report.failed, 0);
    assert_eq!(report.reclaimed_bytes, 100);
    let statuses: Vec<_> = report.outcomes.iter().map(|o| o.status.clone()).collect();
    assert_eq!(
        statuses,
        vec![
            ActionStatus::Ok,
            ActionStatus::Skipped(SkipReason::IdentityMismatch),
            ActionStatus::Skipped(SkipReason::Protected),
            ActionStatus::Skipped(SkipReason::AccessDenied),
            ActionStatus::Skipped(SkipReason::Exited),
        ]
    );
    assert_eq!(report.outcomes[0].reclaimed_bytes, Some(100));
    assert!(report.summary.contains("1/5 ok"));
    svc.shutdown_and_join();
}

#[test]
fn unexpected_platform_error_is_a_failure_not_a_skip() {
    let fake = Arc::new(FakeOps::new());
    fake.set(ActionVerb::Trim, 7, FakeReply::Err(ProcessError::Other("Trim failed".to_owned())));
    let mut svc = fake_service(&fake);

    svc.submit_request(request(ActionVerb::Trim, &[7], Vec::new())).expect("request must queue");
    let reports = wait_reports(&svc, 1);
    let report = &reports[0];
    assert_eq!((report.ok, report.skipped, report.failed), (0, 0, 1));
    assert_eq!(report.outcomes[0].status, ActionStatus::Failed("Trim failed".to_owned()));
    assert!(report.summary.contains("1 failed"));
    svc.shutdown_and_join();
}

#[test]
fn trim_sums_reclaimed_bytes_and_keeps_per_member_statuses() {
    let fake = Arc::new(FakeOps::new());
    fake.set(ActionVerb::Trim, 1, FakeReply::OkReclaim(1024));
    fake.set(ActionVerb::Trim, 2, FakeReply::OkReclaim(2048));
    fake.set(ActionVerb::Trim, 3, FakeReply::Err(ProcessError::NotFound));
    fake.set(ActionVerb::Trim, 4, FakeReply::Err(ProcessError::Other("Trim failed".to_owned())));
    let mut svc = fake_service(&fake);

    svc.submit_request(request(ActionVerb::Trim, &[1, 2, 3, 4], Vec::new()))
        .expect("request must queue");
    let reports = wait_reports(&svc, 1);
    let report = &reports[0];
    assert_eq!((report.total, report.ok, report.skipped, report.failed), (4, 2, 1, 1));
    assert_eq!(report.reclaimed_bytes, 3072);
    assert_eq!(report.outcomes[0].reclaimed_bytes, Some(1024));
    assert_eq!(report.outcomes[1].reclaimed_bytes, Some(2048));
    assert_eq!(report.outcomes[2].reclaimed_bytes, None);
    assert_eq!(report.outcomes[3].reclaimed_bytes, None);
    let statuses: Vec<_> = report.outcomes.iter().map(|o| o.status.clone()).collect();
    assert_eq!(
        statuses,
        vec![
            ActionStatus::Ok,
            ActionStatus::Ok,
            ActionStatus::Skipped(SkipReason::Exited),
            ActionStatus::Failed("Trim failed".to_owned()),
        ]
    );
    assert!(report.summary.contains("2/4 ok"));
    assert!(report.summary.contains("3072 bytes reclaimed"));
    svc.shutdown_and_join();
}

#[test]
fn end_reports_each_member_status() {
    let fake = Arc::new(FakeOps::new());
    fake.set(ActionVerb::End, 1, FakeReply::Ok);
    fake.set(ActionVerb::End, 2, FakeReply::Err(ProcessError::AccessDenied));
    fake.set(
        ActionVerb::End,
        3,
        FakeReply::Err(ProcessError::Other("Terminate failed".to_owned())),
    );
    let mut svc = fake_service(&fake);

    svc.submit_request(request(ActionVerb::End, &[1, 2, 3], Vec::new()))
        .expect("request must queue");
    let reports = wait_reports(&svc, 1);
    let report = &reports[0];
    assert_eq!(report.verb, ActionVerb::End);
    assert_eq!((report.total, report.ok, report.skipped, report.failed), (3, 1, 1, 1));
    assert_eq!(report.reclaimed_bytes, 0);
    let statuses: Vec<_> = report.outcomes.iter().map(|o| o.status.clone()).collect();
    assert_eq!(
        statuses,
        vec![
            ActionStatus::Ok,
            ActionStatus::Skipped(SkipReason::AccessDenied),
            ActionStatus::Failed("Terminate failed".to_owned()),
        ]
    );
    let pids: Vec<_> = report.outcomes.iter().map(|o| o.target.pid).collect();
    assert_eq!(pids, vec![1, 2, 3]);
    svc.shutdown_and_join();
}

#[test]
fn freeze_and_thaw_report_each_member_status() {
    let fake = Arc::new(FakeOps::new());
    fake.set(ActionVerb::Freeze, 1, FakeReply::Ok);
    fake.set(ActionVerb::Freeze, 2, FakeReply::Err(ProcessError::Protected));
    fake.set(
        ActionVerb::Freeze,
        3,
        FakeReply::Err(ProcessError::Other("Suspend failed (NT status 0x1)".to_owned())),
    );
    let mut svc = fake_service(&fake);

    svc.submit_request(request(ActionVerb::Freeze, &[1, 2, 3], Vec::new()))
        .expect("request must queue");
    let reports = wait_reports(&svc, 1);
    let report = &reports[0];
    assert_eq!((report.total, report.ok, report.skipped, report.failed), (3, 1, 1, 1));
    assert_eq!(report.eco_enable, None);
    assert!(report.outcomes.iter().all(|o| o.eco_prev.is_none()));
    let statuses: Vec<_> = report.outcomes.iter().map(|o| o.status.clone()).collect();
    assert_eq!(
        statuses,
        vec![
            ActionStatus::Ok,
            ActionStatus::Skipped(SkipReason::Protected),
            ActionStatus::Failed("Suspend failed (NT status 0x1)".to_owned()),
        ]
    );

    fake.set(ActionVerb::Thaw, 4, FakeReply::Ok);
    fake.set(
        ActionVerb::Thaw,
        5,
        FakeReply::Err(ProcessError::Other("Resume blocked: not suspended".to_owned())),
    );
    fake.set(
        ActionVerb::Thaw,
        6,
        FakeReply::Err(ProcessError::Other("Resume failed (NT status 0x1)".to_owned())),
    );
    svc.submit_request(request(ActionVerb::Thaw, &[4, 5, 6], Vec::new()))
        .expect("request must queue");
    let reports = wait_reports(&svc, 1);
    let report = &reports[0];
    assert_eq!((report.total, report.ok, report.skipped, report.failed), (3, 1, 1, 1));
    let statuses: Vec<_> = report.outcomes.iter().map(|o| o.status.clone()).collect();
    assert_eq!(
        statuses,
        vec![
            ActionStatus::Ok,
            ActionStatus::Skipped(SkipReason::NotSuspended),
            ActionStatus::Failed("Resume failed (NT status 0x1)".to_owned()),
        ]
    );
    svc.shutdown_and_join();
}

#[test]
fn freeze_undo_submits_thaw_for_successful_targets() {
    let fake = Arc::new(FakeOps::new());
    fake.set(ActionVerb::Freeze, 2, FakeReply::Err(ProcessError::AccessDenied));
    let mut svc = fake_service(&fake);

    svc.submit_request(request(ActionVerb::Freeze, &[1, 2], Vec::new()))
        .expect("request must queue");
    let reports = wait_reports(&svc, 1);
    let undo = reports[0].undo.clone().expect("freeze must be undoable");
    assert_eq!(undo, UndoToken::Resume(ActionScope::Member(target(1).id), vec![target(1)]));

    svc.undo_last().expect("undo must queue");
    let undos = wait_reports(&svc, 1);
    assert_eq!(undos[0].verb, ActionVerb::Thaw);
    assert_eq!(undos[0].scope, ActionScope::Member(target(1).id));
    assert_eq!((undos[0].total, undos[0].ok), (1, 1));
    assert_eq!(
        fake.calls(),
        vec![(ActionVerb::Freeze, 1), (ActionVerb::Freeze, 2), (ActionVerb::Thaw, 1)]
    );
    svc.shutdown_and_join();
}

#[test]
fn quiet_undo_restores_previous_eco_state_in_one_report_and_skips_unknown() {
    let fake = Arc::new(FakeOps::new());
    let mut svc = fake_service(&fake);

    svc.submit_request(request(ActionVerb::Quiet, &[1, 2, 3], vec![Some(false), Some(true), None]))
        .expect("request must queue");
    let reports = wait_reports(&svc, 1);
    assert_eq!(reports[0].eco_enable, Some(true));
    assert_eq!(reports[0].outcomes[0].eco_prev, Some(false));
    assert_eq!(reports[0].outcomes[1].eco_prev, Some(true));
    assert_eq!(reports[0].outcomes[2].eco_prev, None);
    let undo = reports[0].undo.clone().expect("quiet must be undoable");
    assert_eq!(
        undo,
        UndoToken::RestoreEco(
            ActionScope::Member(target(1).id),
            vec![(target(1), Some(false)), (target(2), Some(true)), (target(3), None),]
        )
    );

    svc.undo_last().expect("undo must queue");
    let undos = wait_reports(&svc, 1);
    assert_eq!(undos.len(), 1, "a mixed EcoQoS undo is one job and one report");
    let undo_report = &undos[0];
    assert_eq!(undo_report.verb, ActionVerb::Quiet);
    assert_eq!(undo_report.eco_enable, None, "mixed restore has no single direction");
    assert_eq!(
        (undo_report.total, undo_report.ok, undo_report.skipped, undo_report.failed),
        (3, 2, 1, 0)
    );
    assert_eq!(undo_report.outcomes[0].eco_prev, Some(false));
    assert_eq!(undo_report.outcomes[1].eco_prev, Some(true));
    assert_eq!(undo_report.outcomes[2].status, ActionStatus::Skipped(SkipReason::Other));
    assert_eq!(undo_report.outcomes[2].eco_prev, None);
    assert!(undo_report.undo.is_none(), "an undo report is not journaled again");
    assert_eq!(
        fake.calls(),
        vec![
            (ActionVerb::Quiet, 1),
            (ActionVerb::Quiet, 2),
            (ActionVerb::Quiet, 3),
            (ActionVerb::Unquiet, 1),
            (ActionVerb::Quiet, 2),
        ],
        "known previous states are restored, unknown ones are never guessed"
    );
    svc.shutdown_and_join();
}

#[test]
fn journal_keeps_only_the_last_eight_undo_tokens() {
    let fake = Arc::new(FakeOps::new());
    let mut svc = fake_service(&fake);
    for pid in 0..10 {
        svc.submit_request(request(ActionVerb::Quiet, &[pid], vec![Some(false)]))
            .expect("request must queue");
        wait_reports(&svc, 1);
    }
    {
        let journal = svc.journal.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(journal.len(), UNDO_JOURNAL_CAP);
        let first = journal.front().expect("journal must not be empty");
        let UndoToken::RestoreEco(_, pairs) = first else { panic!("expected restore token") };
        assert_eq!(pairs[0].0.pid, 2, "oldest two entries must be evicted");
    }
    svc.shutdown_and_join();
}

#[test]
fn queue_full_and_unavailable_are_distinct() {
    let mut svc = ActionService::new();
    let (started_tx, started_rx) = mpsc::channel::<()>();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    svc.submit(move || -> ActionMsg {
        let _ = started_tx.send(());
        let _ = release_rx.recv();
        ("released".to_owned(), None, Vec::new())
    });
    started_rx.recv_timeout(Duration::from_secs(1)).expect("worker must start");
    for _ in 0..ACTION_QUEUE_CAP {
        assert!(svc.submit(|| ("queued".to_owned(), None, Vec::new())));
    }
    assert_eq!(
        svc.submit_request(request(ActionVerb::Trim, &[1], Vec::new())),
        Err(SubmitError::QueueFull)
    );
    let _ = release_tx.send(());
    svc.shutdown_and_join();
    assert_eq!(
        svc.submit_request(request(ActionVerb::Trim, &[1], Vec::new())),
        Err(SubmitError::Unavailable)
    );
    assert_eq!(
        svc.submit_job(|| ("late".to_owned(), None, Vec::new())),
        Err(SubmitError::Unavailable)
    );

    let unavailable = ActionService::without_worker();
    assert_eq!(
        unavailable.submit_request(request(ActionVerb::Trim, &[1], Vec::new())),
        Err(SubmitError::Unavailable)
    );
}

struct PanicOps;

impl ProcessOps for PanicOps {
    fn trim(&self, _: &ActionTarget) -> Result<Option<u64>, ProcessError> {
        panic!("ops panic")
    }
    fn freeze(&self, _: &ActionTarget) -> Result<(), ProcessError> {
        Ok(())
    }
    fn thaw(&self, _: &ActionTarget) -> Result<(), ProcessError> {
        Ok(())
    }
    fn quiet(&self, _: &ActionTarget) -> Result<(), ProcessError> {
        Ok(())
    }
    fn unquiet(&self, _: &ActionTarget) -> Result<(), ProcessError> {
        Ok(())
    }
    fn end(&self, _: &ActionTarget) -> Result<(), ProcessError> {
        Ok(())
    }
}

#[test]
fn request_panic_is_reported_and_worker_survives() {
    let mut svc = ActionService::with_ops(Arc::new(PanicOps));
    svc.submit_request(request(ActionVerb::Trim, &[1, 2], Vec::new())).expect("request must queue");
    let reports = wait_reports(&svc, 1);
    assert_eq!(reports[0].failed, 2);
    assert!(reports[0]
        .outcomes
        .iter()
        .all(|o| o.status == ActionStatus::Failed(PANIC_FALLBACK.to_owned())));

    assert!(svc.submit(|| ("alive".to_owned(), None, Vec::new())));
    let mut legacy = Vec::new();
    for _ in 0..200 {
        legacy = svc.poll();
        if !legacy.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(legacy[0].0, "alive");
    svc.shutdown_and_join();
}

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
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(got[0].0, "ok");

    assert!(svc.submit(|| -> ActionMsg { panic!("boom") }));
    let mut got = Vec::new();
    for _ in 0..100 {
        got = svc.poll();
        if !got.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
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
    assert_eq!(
        svc.submit_job(|| ("overflow".to_owned(), None, Vec::new())),
        Err(SubmitError::QueueFull),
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
