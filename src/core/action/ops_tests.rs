//! Error classification and the deterministic fake ops used by runner tests.
use std::sync::Arc;

use super::model::{ActionTarget, ActionVerb, SkipReason};
use super::ops::{classify_error, FakeOps, FakeReply, ProcessOps};
use crate::modules::cpu::model::ProcessId;

fn target(pid: u32) -> ActionTarget {
    ActionTarget {
        id: ProcessId::new(pid, 10),
        pid,
        name: Arc::from("app.exe"),
        creation_time: Some(10),
        exe_path: None,
    }
}

#[test]
fn classify_error_maps_every_expected_reason() {
    assert_eq!(classify_error("Resume blocked: not suspended by PULSE"), SkipReason::NotSuspended);
    assert_eq!(
        classify_error("Process identity verification failed"),
        SkipReason::IdentityMismatch
    );
    assert_eq!(classify_error("image path mismatch"), SkipReason::IdentityMismatch);
    assert_eq!(classify_error("Trim: process not found"), SkipReason::Exited);
    assert_eq!(classify_error("status 6 (invalid parameter)"), SkipReason::Exited);
    assert_eq!(classify_error("Access denied while opening process"), SkipReason::AccessDenied);
    assert_eq!(classify_error("Suspend blocked: cannot open process"), SkipReason::AccessDenied);
    assert_eq!(classify_error("System process is protected"), SkipReason::Protected);
    assert_eq!(classify_error("protected or critical process"), SkipReason::Protected);
    assert_eq!(classify_error("EcoQoS requires Windows"), SkipReason::Unsupported);
    assert_eq!(classify_error("operation unsupported"), SkipReason::Unsupported);
    assert_eq!(classify_error("Trim failed"), SkipReason::Other);
}

#[test]
fn fake_ops_are_configurable_per_verb_and_pid() {
    let fake = FakeOps::new();
    fake.set(ActionVerb::Trim, 1, FakeReply::OkReclaim(4096));
    fake.set(ActionVerb::Trim, 2, FakeReply::Err("Access denied".to_owned()));

    let first = target(1);
    let second = target(2);
    assert_eq!(fake.trim(&first), Ok(Some(4096)));
    assert_eq!(fake.trim(&second), Err("Access denied".to_owned()));
    assert_eq!(fake.freeze(&first), Ok(()));
    assert_eq!(
        fake.calls(),
        vec![(ActionVerb::Trim, 1), (ActionVerb::Trim, 2), (ActionVerb::Freeze, 1)]
    );
}

#[test]
fn fake_ops_default_to_success() {
    let fake = FakeOps::new();
    assert_eq!(fake.quiet(&target(9)), Ok(()));
    assert_eq!(fake.unquiet(&target(9)), Ok(()));
    assert_eq!(fake.end(&target(9)), Ok(()));
}
