//! Pure Fleet action model: scopes, target resolution, verb toggles and text.
//! No egui, no worker and no snapshots: every helper is testable in isolation.
use std::sync::Arc;

use crate::core::action::model::{
    ActionOutcome, ActionReport, ActionRequest, ActionScope, ActionStatus, ActionTarget, ActionVerb,
};

use super::model::{fleet_all_protected, FleetMember, FleetRow};
use super::view_state::FleetSelection;

/// Which rows the action bar acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleetScope {
    Fleet,
    Outlier,
    Member,
}

impl FleetScope {
    /// Short label used by scope pills and the End confirmation.
    pub fn label(self) -> &'static str {
        match self {
            Self::Fleet => "Fleet",
            Self::Outlier => "Outlier",
            Self::Member => "Member",
        }
    }
}

fn fleet_for_selection<'a>(
    fleets: &'a [FleetRow],
    selected: &Option<FleetSelection>,
) -> Option<&'a FleetRow> {
    match selected.as_ref()? {
        FleetSelection::Fleet(key) => fleets.iter().find(|f| &f.key == key),
        FleetSelection::Member(id) => fleets.iter().find(|f| f.members.iter().any(|m| &m.id == id)),
    }
}

fn member_for_selection<'a>(
    fleets: &'a [FleetRow],
    selected: &Option<FleetSelection>,
) -> Option<&'a FleetMember> {
    let FleetSelection::Member(id) = selected.as_ref()? else {
        return None;
    };
    fleets.iter().flat_map(|f| f.members.iter()).find(|m| &m.id == id)
}

/// Members for the chosen scope in stable display order. Fleet is every live
/// member of the selected fleet; outlier is only the first culprit; member is
/// just the selected process. Empty when the scope cannot be resolved.
pub fn action_members<'a>(
    fleets: &'a [FleetRow],
    selected: &Option<FleetSelection>,
    scope: FleetScope,
) -> Vec<&'a FleetMember> {
    match scope {
        FleetScope::Fleet => fleet_for_selection(fleets, selected)
            .map(|f| f.members.iter().collect())
            .unwrap_or_default(),
        FleetScope::Outlier => {
            let Some(fleet) = fleet_for_selection(fleets, selected) else {
                return Vec::new();
            };
            // An all-protected fleet has no actionable outlier target.
            if fleet_all_protected(fleet) {
                return Vec::new();
            }
            let Some(outlier) = fleet.outliers.first() else {
                return Vec::new();
            };
            fleet.members.iter().filter(|m| m.id == outlier.member).take(1).collect()
        }
        FleetScope::Member => member_for_selection(fleets, selected).into_iter().collect(),
    }
}

fn target_from_member(member: &FleetMember) -> ActionTarget {
    ActionTarget {
        id: member.id,
        pid: member.pid,
        name: Arc::clone(&member.name),
        creation_time: member.creation_time,
        exe_path: member.exe_path.as_ref().map(Arc::clone),
    }
}

/// Targets for the chosen scope, aligned with [`action_members`].
pub fn action_targets(
    fleets: &[FleetRow],
    selected: &Option<FleetSelection>,
    scope: FleetScope,
) -> Vec<ActionTarget> {
    action_members(fleets, selected, scope).into_iter().map(target_from_member).collect()
}

/// `[Freeze]` or `[Thaw]`: Thaw only when every target is already suspended.
pub fn freeze_verb(targets_are_suspended: &[bool]) -> ActionVerb {
    if !targets_are_suspended.is_empty() && targets_are_suspended.iter().all(|s| *s) {
        ActionVerb::Thaw
    } else {
        ActionVerb::Freeze
    }
}

/// `[Quiet]` or `[Unquiet]`: Unquiet only when every target is already eco.
pub fn quiet_verb(eco: &[Option<bool>]) -> ActionVerb {
    if !eco.is_empty() && eco.iter().all(|value| *value == Some(true)) {
        ActionVerb::Unquiet
    } else {
        ActionVerb::Quiet
    }
}

/// Stable session identity for a fleet's action report and journal entry.
pub fn fleet_scope_id(key: &super::model::FleetKey) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

/// The scope the runner records. Fleet and Outlier keep their real identity
/// instead of pretending the first member is the whole action.
pub fn request_scope(
    fleets: &[FleetRow],
    selected: &Option<FleetSelection>,
    scope: FleetScope,
) -> Option<ActionScope> {
    let fleet = fleet_for_selection(fleets, selected)?;
    match scope {
        FleetScope::Fleet => Some(ActionScope::Fleet(fleet_scope_id(&fleet.key))),
        FleetScope::Outlier => (!fleet.outliers.is_empty() && !fleet_all_protected(fleet))
            .then(|| ActionScope::Outlier(fleet_scope_id(&fleet.key))),
        FleetScope::Member => match selected {
            Some(FleetSelection::Member(id)) => Some(ActionScope::Member(*id)),
            _ => None,
        },
    }
}

/// Thin request builder so the UI and its tests share one shape.
pub fn request_for(
    verb: ActionVerb,
    scope: ActionScope,
    targets: Vec<ActionTarget>,
    prev_eco: Vec<Option<bool>>,
) -> ActionRequest {
    ActionRequest { verb, scope, targets, prev_eco }
}

/// True when the targets are non-empty and every one is system protected.
pub fn members_all_protected(members: &[&FleetMember]) -> bool {
    !members.is_empty() && members.iter().all(|m| m.protected)
}

/// Why the action buttons are unavailable, or None when they can run.
pub fn disabled_reason(
    scope: FleetScope,
    targets: &[ActionTarget],
    busy: bool,
    all_protected: bool,
) -> Option<&'static str> {
    if busy {
        return Some("Working...");
    }
    if all_protected {
        return Some("System protected - Windows blocks these actions");
    }
    if targets.is_empty() {
        return Some(match scope {
            FleetScope::Fleet => "Select a fleet, outlier or member",
            FleetScope::Outlier => "No outlier",
            FleetScope::Member => "No member selected",
        });
    }
    None
}

/// One detail row: `name (pid): ok / skipped: reason / failed: msg`.
pub fn outcome_line(outcome: &ActionOutcome) -> String {
    let base = format!("{} ({}): ", outcome.target.name, outcome.target.pid);
    match &outcome.status {
        ActionStatus::Ok => format!("{base}ok"),
        ActionStatus::Skipped(reason) => format!("{base}skipped: {}", reason.label()),
        ActionStatus::Failed(message) => format!("{base}failed: {message}"),
    }
}

/// The persistent result line under the action bar.
pub fn report_line(report: &ActionReport) -> String {
    format!("Last: {}", report.summary)
}

/// What the End confirmation should do after one frame of input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndModalAction {
    Submit,
    Close,
    Stay,
}

/// Escape always closes and wins over the buttons; Cancel closes; End submits.
pub fn end_modal_action(confirm: bool, cancel: bool, escape: bool) -> EndModalAction {
    if escape || cancel {
        EndModalAction::Close
    } else if confirm {
        EndModalAction::Submit
    } else {
        EndModalAction::Stay
    }
}

#[cfg(test)]
#[path = "view_actions_tests.rs"]
mod view_actions_tests;
