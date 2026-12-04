//! Safe Memory-tab trim: choose inactive processes and route one owned action request.

use std::sync::Arc;

use eframe::egui;

use crate::app::PulseApp;
use crate::core::action::model::{
    ActionReport, ActionRequest, ActionScope, ActionTarget, ActionVerb,
};
use crate::modules::cpu::model::{ProcessId, RawProcessCpuRow};
use crate::modules::cpu::table_state::CpuTableState;

pub(crate) const MIN_RAM_BYTES: u64 = 128 * 1024 * 1024;
/// Per logical core, not divided by thread count: 100.0 = one full core.
pub(crate) const INACTIVE_CORE_PCT: f32 = 5.0;
/// Combined read+write below this means the process is not using the disk.
pub(crate) const INACTIVE_DISK_MB_S: f32 = 0.5;
pub(crate) const MAX_TARGETS: usize = 64;
pub(crate) const CONFIRM_THRESHOLD: usize = 16;
pub(crate) const NOTHING_TO_TRIM: &str = "Nothing to trim (no inactive process >=128 MB)";
pub(crate) const TRIM_TRUTH_NOTE: &str =
    "Pages move to standby; apps may reload them from disk. Inactive means under 5% of one core and under 0.5 MB/s disk I/O; active and protected processes are skipped.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemoryTrimDecision {
    Confirm,
    Cancel,
}

/// More than 16 targets require an explicit confirmation.
pub(crate) fn needs_confirmation(count: usize) -> bool {
    count > CONFIRM_THRESHOLD
}

fn is_safe_inactive(row: &RawProcessCpuRow, self_pid: u32) -> bool {
    if row.ram_bytes < MIN_RAM_BYTES || row.pid <= 4 || row.pid == self_pid {
        return false;
    }
    if row.creation_time.is_none_or(|ct| ct == 0) {
        return false;
    }
    // Per-core load, not normalized: on 32 threads 1% of the whole machine is
    // 32% of a core, so the old total-CPU test called busy apps "inactive".
    if !row.raw_cpu_usage.is_finite()
        || row.raw_cpu_usage < 0.0
        || row.raw_cpu_usage >= INACTIVE_CORE_PCT
    {
        return false;
    }
    let io = row.disk_read_mb_s + row.disk_write_mb_s;
    if !io.is_finite() || io < 0.0 || io >= INACTIVE_DISK_MB_S {
        return false;
    }
    let path = row.exe_path.as_deref();
    if crate::platform::handle::verify_pid_safety_gate_ex(row.pid, &row.name, path).is_err() {
        return false;
    }
    !crate::platform::suspend::is_suspend_blocklisted(
        &row.name,
        path.unwrap_or(""),
        row.pid,
        self_pid,
    )
}

fn action_target(row: &RawProcessCpuRow) -> ActionTarget {
    ActionTarget {
        id: ProcessId::new(row.pid, row.start_time),
        pid: row.pid,
        name: Arc::clone(&row.name),
        creation_time: row.creation_time,
        exe_path: row.exe_path.as_ref().map(Arc::clone),
    }
}

/// Selects inactive, non-protected processes, largest RAM first, capped at 64.
pub(crate) fn select_trim_targets(rows: &[RawProcessCpuRow], self_pid: u32) -> Vec<ActionTarget> {
    let mut candidates: Vec<&RawProcessCpuRow> =
        rows.iter().filter(|row| is_safe_inactive(row, self_pid)).collect();
    candidates.sort_by(|a, b| b.ram_bytes.cmp(&a.ram_bytes).then_with(|| a.pid.cmp(&b.pid)));
    candidates.into_iter().take(MAX_TARGETS).map(action_target).collect()
}

/// One request through the existing owned action service.
pub(crate) fn submit_trim_targets(state: &mut CpuTableState, targets: Vec<ActionTarget>) -> String {
    if targets.is_empty() {
        state.memory_trim_msg = Some(NOTHING_TO_TRIM.to_owned());
        state.memory_trim_scope = None;
        return NOTHING_TO_TRIM.to_owned();
    }
    let first = targets[0].id;
    let submitted = state.submit_action_request(ActionRequest {
        verb: ActionVerb::Trim,
        scope: ActionScope::Member(first),
        targets,
        prev_eco: Vec::new(),
    });
    if submitted {
        state.memory_trim_scope = Some(first);
        state.memory_trim_msg = Some("Working...".to_owned());
    } else {
        state.memory_trim_scope = None;
        let msg = state
            .last_action_msg
            .as_ref()
            .map(|(message, _)| message.clone())
            .unwrap_or_else(|| "Action rejected: worker unavailable".to_owned());
        state.memory_trim_msg = Some(msg);
    }
    state.memory_trim_msg.clone().unwrap_or_default()
}

/// Result line shown on the Memory tab after a Trim report.
pub(crate) fn format_trim_result(report: &ActionReport) -> String {
    let mb = report.reclaimed_bytes as f64 / (1024.0 * 1024.0);
    let mut text = format!(
        "Trim: {}/{} ok, {mb:.1} MB freed, {} skipped",
        report.ok, report.total, report.skipped
    );
    if report.failed > 0 {
        text.push_str(&format!(", {} failed", report.failed));
    }
    text
}

impl PulseApp {
    /// Handles the Memory-tab Trim command using the latest CPU snapshot.
    pub(crate) fn begin_memory_trim(&mut self) {
        let rows = self
            .latest_snapshot
            .as_ref()
            .and_then(|snap| snap.cpu.as_ref())
            .map(|cpu| cpu.raw_processes.as_ref())
            .unwrap_or(&[]);
        let targets = select_trim_targets(rows, std::process::id());
        if targets.is_empty() {
            self.memory_trim_pending = None;
            self.cpu_table_state.memory_trim_msg = Some(NOTHING_TO_TRIM.to_owned());
            self.cpu_table_state.memory_trim_scope = None;
            return;
        }
        if needs_confirmation(targets.len()) {
            self.memory_trim_pending = Some(targets);
            return;
        }
        self.memory_trim_pending = None;
        submit_trim_targets(&mut self.cpu_table_state, targets);
    }

    pub(crate) fn submit_memory_trim(&mut self, targets: Vec<ActionTarget>) {
        submit_trim_targets(&mut self.cpu_table_state, targets);
    }
}

/// Renders the confirmation modal and reports the user's choice.
pub(crate) fn render_confirm_modal(
    ctx: &egui::Context,
    pending: &Option<Vec<ActionTarget>>,
) -> Option<MemoryTrimDecision> {
    let targets = pending.as_ref()?;
    let mut decision = None;
    egui::Window::new("Trim inactive processes?")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label(format!(
                "Trim working sets for {} inactive processes?",
                targets.len()
            ));
            ui.add_space(4.0);
            ui.label(
                "This frees RAM now, but their pages move to standby and apps may reload them from disk.",
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Confirm").clicked() {
                    decision = Some(MemoryTrimDecision::Confirm);
                }
                if ui.button("Cancel").clicked() {
                    decision = Some(MemoryTrimDecision::Cancel);
                }
            });
        });
    decision
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::action::ops::{FakeOps, FakeReply};
    use crate::core::action::ActionService;

    fn row(
        pid: u32,
        name: &str,
        ram_mb: u64,
        raw_cpu: f32,
        creation_time: Option<u64>,
    ) -> RawProcessCpuRow {
        RawProcessCpuRow {
            pid,
            name: Arc::from(name),
            cpu_usage: raw_cpu,
            raw_cpu_usage: raw_cpu,
            ram_bytes: ram_mb * 1024 * 1024,
            creation_time,
            start_time: 1,
            ..Default::default()
        }
    }

    fn row_io(
        pid: u32,
        name: &str,
        ram_mb: u64,
        raw_cpu: f32,
        read_mb_s: f32,
        write_mb_s: f32,
    ) -> RawProcessCpuRow {
        let mut row = row(pid, name, ram_mb, raw_cpu, Some(1));
        row.disk_read_mb_s = read_mb_s;
        row.disk_write_mb_s = write_mb_s;
        row
    }

    fn target(pid: u32) -> ActionTarget {
        ActionTarget {
            id: ProcessId::new(pid, 1),
            pid,
            name: Arc::from("app.exe"),
            creation_time: Some(1),
            exe_path: None,
        }
    }

    fn wait_for_report(state: &mut CpuTableState) {
        for _ in 0..500 {
            state.poll_menu_action();
            if !state.actions_busy() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("action report did not arrive");
    }

    #[test]
    fn ram_threshold_includes_exactly_128_mib() {
        let rows = vec![
            row(100, "small.exe", 127, 0.0, Some(1)),
            row(101, "large.exe", 128, 0.0, Some(1)),
        ];
        let targets = select_trim_targets(&rows, 999_999);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].pid, 101);
    }

    #[test]
    fn one_core_load_blocks_inactive_even_when_total_is_tiny() {
        // On 32 threads 25% of one core is ~0.8% of the machine; the old
        // total-CPU rule called this busy app "inactive".
        let rows = vec![
            row(100, "busy.exe", 512, 25.0, Some(1)),
            row(101, "quiet.exe", 512, 4.9, Some(1)),
        ];
        let targets = select_trim_targets(&rows, 999_999);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].pid, 101);
    }

    #[test]
    fn disk_io_blocks_inactive_even_with_idle_cpu() {
        let rows = vec![
            row_io(100, "copy.exe", 512, 0.0, 4.0, 1.0),
            row_io(101, "quiet.exe", 512, 0.0, 0.2, 0.2),
        ];
        let targets = select_trim_targets(&rows, 999_999);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].pid, 101);
    }

    #[test]
    fn thresholds_are_exclusive_boundaries() {
        let rows = vec![
            row(100, "core5.exe", 512, 5.0, Some(1)),
            row_io(101, "io5.exe", 512, 0.0, 0.3, 0.2),
            row(102, "ok.exe", 512, 4.99, Some(1)),
        ];
        let targets = select_trim_targets(&rows, 999_999);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].pid, 102);
    }

    #[test]
    fn non_finite_cpu_or_io_is_never_inactive() {
        let rows = vec![
            row(100, "nan_cpu.exe", 512, f32::NAN, Some(1)),
            row_io(101, "nan_io.exe", 512, 0.0, f32::NAN, 0.0),
            row_io(102, "inf_io.exe", 512, 0.0, f32::INFINITY, 0.0),
            row(103, "ok.exe", 512, 0.0, Some(1)),
        ];
        let targets = select_trim_targets(&rows, 999_999);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].pid, 103);
    }

    #[test]
    fn kernel_self_protected_and_unidentified_processes_are_skipped() {
        let self_pid = std::process::id();
        let rows = vec![
            row(0, "idle.exe", 512, 0.0, Some(1)),
            row(4, "system.exe", 512, 0.0, Some(1)),
            row(self_pid, "pulse.exe", 512, 0.0, Some(1)),
            row(100, "lsass.exe", 512, 0.0, Some(1)),
            row(101, "audiodg.exe", 512, 0.0, Some(1)),
            row(102, "app.exe", 512, 0.0, None),
            row(103, "app.exe", 512, 0.0, Some(0)),
            row(104, "app.exe", 512, 0.0, Some(1)),
        ];
        let targets = select_trim_targets(&rows, self_pid);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].pid, 104);
    }

    #[test]
    fn targets_are_sorted_by_ram_desc_and_capped_at_64() {
        let rows: Vec<RawProcessCpuRow> =
            (0..70).map(|i| row(100 + i, "app.exe", 128 + i as u64, 0.0, Some(1))).collect();
        let targets = select_trim_targets(&rows, 999_999);
        assert_eq!(targets.len(), MAX_TARGETS);
        assert_eq!(targets.first().map(|t| t.pid), Some(169));
        assert_eq!(targets.last().map(|t| t.pid), Some(106));
    }

    #[test]
    fn confirmation_required_only_above_16_targets() {
        assert!(!needs_confirmation(0));
        assert!(!needs_confirmation(16));
        assert!(needs_confirmation(17));
    }

    #[test]
    fn empty_selection_reports_nothing_to_trim() {
        let mut state = CpuTableState::default();
        let msg = submit_trim_targets(&mut state, Vec::new());
        assert_eq!(msg, NOTHING_TO_TRIM);
        assert_eq!(state.memory_trim_msg.as_deref(), Some(NOTHING_TO_TRIM));
        assert!(!state.actions_busy());
    }

    #[test]
    fn queue_full_rejection_is_visible_on_the_memory_tab() {
        let mut state = CpuTableState::with_rejecting_actions();
        let msg = submit_trim_targets(&mut state, vec![target(100)]);
        assert!(msg.contains("queue full"));
        assert_eq!(state.memory_trim_msg.as_deref(), Some(msg.as_str()));
        assert!(!state.actions_busy());
    }

    #[test]
    fn accepted_submission_uses_trim_verb_and_existing_service() {
        let fake = Arc::new(FakeOps::new());
        fake.set(ActionVerb::Trim, 100, FakeReply::OkReclaim(5 * 1024 * 1024));
        let mut state = CpuTableState::with_test_actions(ActionService::with_ops(fake.clone()));
        let msg = submit_trim_targets(&mut state, vec![target(100)]);
        assert_eq!(msg, "Working...");
        assert!(state.actions_busy());
        wait_for_report(&mut state);
        assert_eq!(fake.calls(), vec![(ActionVerb::Trim, 100)]);
        let result = state.memory_trim_msg.as_deref().unwrap_or_default();
        assert!(result.contains("1/1 ok"), "{result}");
        assert!(result.contains("5.0 MB freed"), "{result}");
        assert!(result.contains("0 skipped"), "{result}");
    }
}
