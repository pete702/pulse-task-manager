//! Request execution shared by the action worker: one report per job.
use super::PANIC_FALLBACK;
use crate::core::action::model::{
    ActionOutcome, ActionReport, ActionRequest, ActionScope, ActionStatus, ActionTarget,
    ActionVerb, SkipReason, UndoToken,
};
use crate::core::action::ops::{classify_error, ProcessOps};
use crate::platform::process_error::ProcessError;

pub(super) fn execute_request(ops: &dyn ProcessOps, request: ActionRequest) -> ActionReport {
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
                    eco_prev: prev,
                });
            }
            Err(error) => {
                let reason = classify_error(&error);
                let message = error.to_string();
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
                    eco_prev: prev,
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
        eco_enable: eco_enable_for(request.verb),
        summary,
    }
}

/// Restores each target to its captured EcoQoS state as one job/report.
/// Unknown previous states are skipped instead of guessing a direction.
pub(super) fn execute_restore(
    ops: &dyn ProcessOps,
    pairs: Vec<(ActionTarget, Option<bool>)>,
) -> ActionReport {
    let total = pairs.len();
    let scope = scope_for_pairs(&pairs);
    let known: Vec<bool> = pairs.iter().filter_map(|(_, prev)| *prev).collect();
    let (verb, eco_enable) = restore_mode(&known);
    let mut outcomes = Vec::with_capacity(total);
    let (mut ok, mut skipped, mut failed) = (0, 0, 0);

    for (target, prev) in pairs {
        let Some(enable) = prev else {
            skipped += 1;
            outcomes.push(ActionOutcome {
                target,
                status: ActionStatus::Skipped(SkipReason::Other),
                detail: "previous EcoQoS unknown; skipped".to_owned(),
                reclaimed_bytes: None,
                eco_prev: None,
            });
            continue;
        };
        let result = if enable { ops.quiet(&target) } else { ops.unquiet(&target) };
        match result {
            Ok(()) => {
                ok += 1;
                outcomes.push(ActionOutcome {
                    target,
                    status: ActionStatus::Ok,
                    detail: format!("Restored EcoQoS {}", if enable { "on" } else { "off" }),
                    reclaimed_bytes: None,
                    eco_prev: Some(enable),
                });
            }
            Err(error) => {
                let reason = classify_error(&error);
                let message = error.to_string();
                let status = if reason == SkipReason::Other {
                    failed += 1;
                    ActionStatus::Failed(message.clone())
                } else {
                    skipped += 1;
                    ActionStatus::Skipped(reason)
                };
                outcomes.push(ActionOutcome {
                    target,
                    status,
                    detail: format!("{}: {message}", reason.label()),
                    reclaimed_bytes: None,
                    eco_prev: Some(enable),
                });
            }
        }
    }

    ActionReport {
        verb,
        scope,
        total,
        ok,
        skipped,
        failed,
        reclaimed_bytes: 0,
        outcomes,
        undo: None,
        eco_enable,
        summary: build_restore_summary(total, ok, skipped, failed),
    }
}

fn eco_enable_for(verb: ActionVerb) -> Option<bool> {
    match verb {
        ActionVerb::Quiet => Some(true),
        ActionVerb::Unquiet => Some(false),
        _ => None,
    }
}

fn restore_mode(known: &[bool]) -> (ActionVerb, Option<bool>) {
    if known.is_empty() {
        return (ActionVerb::Quiet, None);
    }
    if known.iter().all(|value| *value) {
        (ActionVerb::Quiet, Some(true))
    } else if known.iter().all(|value| !*value) {
        (ActionVerb::Unquiet, Some(false))
    } else {
        (ActionVerb::Quiet, None)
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
) -> Result<Option<u64>, ProcessError> {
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

pub(super) fn panic_request_report(request: ActionRequest) -> ActionReport {
    let total = request.targets.len();
    let outcomes = request
        .targets
        .iter()
        .enumerate()
        .map(|(index, target)| ActionOutcome {
            target: target.clone(),
            status: ActionStatus::Failed(PANIC_FALLBACK.to_owned()),
            detail: PANIC_FALLBACK.to_owned(),
            reclaimed_bytes: None,
            eco_prev: request.prev_eco.get(index).copied().flatten(),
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
        eco_enable: eco_enable_for(request.verb),
        summary: build_summary(request.verb, total, 0, 0, total, 0),
    }
}

pub(super) fn panic_restore_report(pairs: Vec<(ActionTarget, Option<bool>)>) -> ActionReport {
    let total = pairs.len();
    let scope = scope_for_pairs(&pairs);
    let known: Vec<bool> = pairs.iter().filter_map(|(_, prev)| *prev).collect();
    let (verb, eco_enable) = restore_mode(&known);
    let outcomes = pairs
        .into_iter()
        .map(|(target, prev)| ActionOutcome {
            target,
            status: ActionStatus::Failed(PANIC_FALLBACK.to_owned()),
            detail: PANIC_FALLBACK.to_owned(),
            reclaimed_bytes: None,
            eco_prev: prev,
        })
        .collect();
    ActionReport {
        verb,
        scope,
        total,
        ok: 0,
        skipped: 0,
        failed: total,
        reclaimed_bytes: 0,
        outcomes,
        undo: None,
        eco_enable,
        summary: build_restore_summary(total, 0, 0, total),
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

fn build_restore_summary(total: usize, ok: usize, skipped: usize, failed: usize) -> String {
    let mut summary = format!("Undo EcoQoS: {ok}/{total} restored");
    if skipped > 0 {
        summary.push_str(&format!(", {skipped} skipped"));
    }
    if failed > 0 {
        summary.push_str(&format!(", {failed} failed"));
    }
    summary
}

pub(super) fn scope_for(targets: &[ActionTarget]) -> ActionScope {
    let id = targets
        .first()
        .map_or_else(|| crate::modules::cpu::model::ProcessId::new(0, 0), |target| target.id);
    ActionScope::Member(id)
}

fn scope_for_pairs(pairs: &[(ActionTarget, Option<bool>)]) -> ActionScope {
    let id = pairs
        .first()
        .map_or_else(|| crate::modules::cpu::model::ProcessId::new(0, 0), |(target, _)| target.id);
    ActionScope::Member(id)
}
