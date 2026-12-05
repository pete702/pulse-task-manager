//! Small vocabulary tests; runner behaviour lives in `service_tests`.
use std::sync::Arc;

use super::model::*;
use crate::modules::cpu::model::ProcessId;

fn target(pid: u32, start_time: u64, name: &str) -> ActionTarget {
    ActionTarget {
        id: ProcessId::new(pid, start_time),
        pid,
        name: Arc::from(name),
        creation_time: Some(start_time),
        exe_path: None,
    }
}

#[test]
fn verb_and_scope_labels_are_stable() {
    assert_eq!(ActionVerb::Trim.label(), "Trim");
    assert_eq!(ActionVerb::Freeze.label(), "Freeze");
    assert_eq!(ActionVerb::Thaw.label(), "Thaw");
    assert_eq!(ActionVerb::Quiet.label(), "Quiet");
    assert_eq!(ActionVerb::Unquiet.label(), "Unquiet");
    assert_eq!(ActionVerb::End.label(), "End");
    let id = ProcessId::new(7, 11);
    assert_eq!(ActionScope::Member(id).primary(), Some(id));
    assert_eq!(ActionScope::Fleet(9).primary(), None);
    assert_eq!(ActionScope::Outlier(9).primary(), None);
}

#[test]
fn skip_reason_labels_cover_every_variant() {
    let reasons = [
        SkipReason::Exited,
        SkipReason::Protected,
        SkipReason::AccessDenied,
        SkipReason::IdentityMismatch,
        SkipReason::NotSuspended,
        SkipReason::Unsupported,
        SkipReason::Other,
    ];
    for reason in reasons {
        assert!(!reason.label().is_empty());
        assert!(reason.label().is_ascii());
    }
}

#[test]
fn target_keeps_identity_and_optional_metadata() {
    let mut item = target(42, 99, "app.exe");
    item.exe_path = Some(Arc::from("C:\\app.exe"));
    assert_eq!(item.id, ProcessId::new(42, 99));
    assert_eq!(item.name.as_ref(), "app.exe");
    assert_eq!(item.exe_path.as_deref(), Some("C:\\app.exe"));

    let status = ActionStatus::Skipped(SkipReason::Protected);
    assert_eq!(status, ActionStatus::Skipped(SkipReason::Protected));
    assert_ne!(status, ActionStatus::Ok);
}
