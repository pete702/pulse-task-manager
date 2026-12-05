//! Structured action vocabulary shared by the runner, the ops layer and the UI.
use std::sync::Arc;

use crate::modules::cpu::model::ProcessId;

/// Every user intent the action runner understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionVerb {
    Trim,
    Freeze,
    Thaw,
    Quiet,
    Unquiet,
    End,
}

impl ActionVerb {
    /// Canonical vocabulary order; also keeps every variant linked for the UI.
    pub const ALL: [Self; 6] =
        [Self::Trim, Self::Freeze, Self::Thaw, Self::Quiet, Self::Unquiet, Self::End];

    /// Short ASCII label used in reports and status lines.
    pub fn label(self) -> &'static str {
        match self {
            Self::Trim => "Trim",
            Self::Freeze => "Freeze",
            Self::Thaw => "Thaw",
            Self::Quiet => "Quiet",
            Self::Unquiet => "Unquiet",
            Self::End => "End",
        }
    }
}

/// What the user selected. Fleet and Outlier carry a stable 64-bit fleet id so
/// the report and journal name the real scope instead of the first member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionScope {
    Member(ProcessId),
    Fleet(u64),
    Outlier(u64),
}

impl ActionScope {
    /// The member identity this scope anchors, when it is a single process.
    pub fn primary(self) -> Option<ProcessId> {
        match self {
            Self::Member(id) => Some(id),
            Self::Fleet(_) | Self::Outlier(_) => None,
        }
    }
}

/// A process identity captured at menu-open time. Every field is re-verified
/// by the platform layer before a mutating call is issued.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionTarget {
    pub id: ProcessId,
    pub pid: u32,
    pub name: Arc<str>,
    pub creation_time: Option<u64>,
    pub exe_path: Option<Arc<str>>,
}

/// Why a target was not acted upon. Skip reasons are expected, not errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason {
    Exited,
    Protected,
    AccessDenied,
    IdentityMismatch,
    NotSuspended,
    Unsupported,
    Other,
}

impl SkipReason {
    /// Short ASCII label used in generated summaries.
    pub fn label(self) -> &'static str {
        match self {
            Self::Exited => "exited",
            Self::Protected => "protected",
            Self::AccessDenied => "access denied",
            Self::IdentityMismatch => "identity mismatch",
            Self::NotSuspended => "not suspended",
            Self::Unsupported => "unsupported",
            Self::Other => "other",
        }
    }
}

/// Per-target terminal state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionStatus {
    Ok,
    Skipped(SkipReason),
    Failed(String),
}

/// One executed (or skipped) target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionOutcome {
    pub target: ActionTarget,
    pub status: ActionStatus,
    pub detail: String,
    pub reclaimed_bytes: Option<u64>,
    /// EcoQoS state observed before the action; None when unknown or not an eco action.
    pub eco_prev: Option<bool>,
}

/// Enough information to reverse the successful half of an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UndoToken {
    Resume(ActionScope, Vec<ActionTarget>),
    RestoreEco(ActionScope, Vec<(ActionTarget, Option<bool>)>),
}

/// One report per submitted request, including per-target outcomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionReport {
    pub verb: ActionVerb,
    pub scope: ActionScope,
    pub total: usize,
    pub ok: usize,
    pub skipped: usize,
    pub failed: usize,
    pub reclaimed_bytes: u64,
    pub outcomes: Vec<ActionOutcome>,
    pub undo: Option<UndoToken>,
    /// EcoQoS value applied by Quiet/Unquiet; None for other verbs and mixed restores.
    pub eco_enable: Option<bool>,
    pub summary: String,
}

/// A batch request captured on the UI thread and executed on the worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionRequest {
    pub verb: ActionVerb,
    pub scope: ActionScope,
    pub targets: Vec<ActionTarget>,
    /// Previous EcoQoS state per target, parallel to `targets`.
    pub prev_eco: Vec<Option<bool>>,
}
