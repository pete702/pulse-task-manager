//! Platform operations behind the action runner, plus a fake for deterministic tests.
use crate::platform::process_error::ProcessError;
use crate::platform::qos;
use crate::platform::suspend::{resume_process_verified, suspend_process_verified, ActionResult};
use crate::platform::target::ProcessTarget;
use crate::platform::trim::trim_single_pid;

#[cfg(test)]
use super::model::ActionVerb;
use super::model::{ActionTarget, SkipReason};

/// The small, mockable surface the worker needs. Every method must be safe to
/// call from the single action thread.
pub trait ProcessOps: Send + Sync {
    fn trim(&self, target: &ActionTarget) -> Result<Option<u64>, ProcessError>;
    fn freeze(&self, target: &ActionTarget) -> Result<(), ProcessError>;
    fn thaw(&self, target: &ActionTarget) -> Result<(), ProcessError>;
    fn quiet(&self, target: &ActionTarget) -> Result<(), ProcessError>;
    fn unquiet(&self, target: &ActionTarget) -> Result<(), ProcessError>;
    fn end(&self, target: &ActionTarget) -> Result<(), ProcessError>;
}

/// Production operations: verified platform helpers only.
#[derive(Clone, Copy, Debug, Default)]
pub struct RealOps;

impl ProcessOps for RealOps {
    fn trim(&self, target: &ActionTarget) -> Result<Option<u64>, ProcessError> {
        if qos::is_system_process(&target.name) {
            return Err(ProcessError::Protected);
        }
        let process = ProcessTarget {
            pid: target.pid,
            creation_time: target.creation_time,
            name: target.name.to_string(),
            exe_path: target.exe_path.as_deref().map(str::to_owned),
        };
        trim_single_pid(&process).map(Some).map_err(ProcessError::from)
    }

    fn freeze(&self, target: &ActionTarget) -> Result<(), ProcessError> {
        map_suspend(suspend_process_verified(
            target.pid,
            target.id.start_time,
            target.creation_time,
            target.exe_path.as_deref().unwrap_or(""),
            &target.name,
        ))
    }

    fn thaw(&self, target: &ActionTarget) -> Result<(), ProcessError> {
        map_suspend(resume_process_verified(
            target.pid,
            target.id.start_time,
            target.creation_time,
            target.exe_path.as_deref().unwrap_or(""),
            &target.name,
        ))
    }

    fn quiet(&self, target: &ActionTarget) -> Result<(), ProcessError> {
        qos::set_process_eco_qos(
            target.pid,
            &target.name,
            target.creation_time,
            exe_string(target),
            true,
        )
    }

    fn unquiet(&self, target: &ActionTarget) -> Result<(), ProcessError> {
        qos::set_process_eco_qos(
            target.pid,
            &target.name,
            target.creation_time,
            exe_string(target),
            false,
        )
    }

    fn end(&self, target: &ActionTarget) -> Result<(), ProcessError> {
        qos::terminate_process(target.pid, &target.name, target.creation_time, exe_string(target))
    }
}

fn exe_string(target: &ActionTarget) -> Option<String> {
    target.exe_path.as_deref().map(str::to_owned)
}

fn map_suspend(result: ActionResult) -> Result<(), ProcessError> {
    if result.ok {
        Ok(())
    } else {
        Err(ProcessError::Other(result.message))
    }
}

/// Maps a structured platform error to an expected skip category. Unknown
/// failures stay `Other` so the runner can surface them as real failures.
pub fn classify_error(error: &ProcessError) -> SkipReason {
    match error {
        ProcessError::Protected => SkipReason::Protected,
        ProcessError::AccessDenied => SkipReason::AccessDenied,
        ProcessError::IdentityMismatch => SkipReason::IdentityMismatch,
        ProcessError::NotFound => SkipReason::Exited,
        ProcessError::Unsupported => SkipReason::Unsupported,
        ProcessError::Other(message) => classify_legacy_message(message),
    }
}

/// Suspend/resume still reports free-form messages; classify them once here so
/// the runner has a single SkipReason source.
fn classify_legacy_message(message: &str) -> SkipReason {
    let m = message.to_ascii_lowercase();
    if m.contains("not suspended") {
        SkipReason::NotSuspended
    } else if m.contains("identity") || m.contains("mismatch") || m.contains("reused") {
        SkipReason::IdentityMismatch
    } else if m.contains("not found")
        || m.contains("no such process")
        || m.contains("exited")
        || m.contains("does not exist")
        || m.contains("invalid parameter")
    {
        SkipReason::Exited
    } else if m.contains("access denied")
        || m.contains("cannot open process")
        || m.contains("permission")
    {
        SkipReason::AccessDenied
    } else if m.contains("protected")
        || m.contains("critical")
        || m.contains("system process")
        || m.contains("blocked")
    {
        SkipReason::Protected
    } else if m.contains("unsupported")
        || m.contains("unavailable")
        || m.contains("requires windows")
    {
        SkipReason::Unsupported
    } else {
        SkipReason::Other
    }
}

/// Canned per-(verb, pid) result for the fake.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FakeReply {
    Ok,
    OkReclaim(u64),
    Err(ProcessError),
}

/// Deterministic ops used by runner and classification tests.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct FakeOps {
    replies: std::sync::Mutex<std::collections::HashMap<(ActionVerb, u32), FakeReply>>,
    calls: std::sync::Mutex<Vec<(ActionVerb, u32)>>,
}

#[cfg(test)]
impl FakeOps {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&self, verb: ActionVerb, pid: u32, reply: FakeReply) {
        let mut replies = self.replies.lock().unwrap_or_else(|e| e.into_inner());
        replies.insert((verb, pid), reply);
    }

    pub fn calls(&self) -> Vec<(ActionVerb, u32)> {
        self.calls.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn run(&self, verb: ActionVerb, target: &ActionTarget) -> Result<Option<u64>, ProcessError> {
        self.calls.lock().unwrap_or_else(|e| e.into_inner()).push((verb, target.pid));
        let reply = self
            .replies
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&(verb, target.pid))
            .cloned()
            .unwrap_or(FakeReply::Ok);
        match reply {
            FakeReply::Ok => Ok(None),
            FakeReply::OkReclaim(bytes) => Ok(Some(bytes)),
            FakeReply::Err(message) => Err(message),
        }
    }
}

#[cfg(test)]
impl ProcessOps for FakeOps {
    fn trim(&self, target: &ActionTarget) -> Result<Option<u64>, ProcessError> {
        self.run(ActionVerb::Trim, target)
    }

    fn freeze(&self, target: &ActionTarget) -> Result<(), ProcessError> {
        self.run(ActionVerb::Freeze, target).map(|_| ())
    }

    fn thaw(&self, target: &ActionTarget) -> Result<(), ProcessError> {
        self.run(ActionVerb::Thaw, target).map(|_| ())
    }

    fn quiet(&self, target: &ActionTarget) -> Result<(), ProcessError> {
        self.run(ActionVerb::Quiet, target).map(|_| ())
    }

    fn unquiet(&self, target: &ActionTarget) -> Result<(), ProcessError> {
        self.run(ActionVerb::Unquiet, target).map(|_| ())
    }

    fn end(&self, target: &ActionTarget) -> Result<(), ProcessError> {
        self.run(ActionVerb::End, target).map(|_| ())
    }
}
