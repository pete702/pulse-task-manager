//! Error classification and the deterministic fake ops used by runner tests.
use std::sync::Arc;

use super::model::{ActionTarget, ActionVerb, SkipReason};
use super::ops::{classify_error, FakeOps, FakeReply, ProcessOps};
use crate::modules::cpu::model::ProcessId;
use crate::platform::process_error::ProcessError;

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
fn classify_error_maps_every_structured_reason() {
    assert_eq!(classify_error(&ProcessError::Protected), SkipReason::Protected);
    assert_eq!(classify_error(&ProcessError::AccessDenied), SkipReason::AccessDenied);
    assert_eq!(classify_error(&ProcessError::IdentityMismatch), SkipReason::IdentityMismatch);
    assert_eq!(classify_error(&ProcessError::NotFound), SkipReason::Exited);
    assert_eq!(classify_error(&ProcessError::Unsupported), SkipReason::Unsupported);
    assert_eq!(classify_error(&ProcessError::Other("Trim failed".to_owned())), SkipReason::Other);
}

#[test]
fn classify_error_keeps_legacy_suspend_messages_working() {
    assert_eq!(
        classify_error(&ProcessError::Other("Resume blocked: not suspended by PULSE".to_owned())),
        SkipReason::NotSuspended
    );
    assert_eq!(
        classify_error(&ProcessError::Other("Suspend blocked: critical".to_owned())),
        SkipReason::Protected
    );
    assert_eq!(
        classify_error(&ProcessError::Other("Suspend blocked: cannot open process".to_owned())),
        SkipReason::AccessDenied
    );
    assert_eq!(
        classify_error(&ProcessError::Other("Suspend failed (NT status 0x1)".to_owned())),
        SkipReason::Other
    );
}

#[test]
fn fake_ops_are_configurable_per_verb_and_pid() {
    let fake = FakeOps::new();
    fake.set(ActionVerb::Trim, 1, FakeReply::OkReclaim(4096));
    fake.set(ActionVerb::Trim, 2, FakeReply::Err(ProcessError::AccessDenied));

    let first = target(1);
    let second = target(2);
    assert_eq!(fake.trim(&first), Ok(Some(4096)));
    assert_eq!(fake.trim(&second), Err(ProcessError::AccessDenied));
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
