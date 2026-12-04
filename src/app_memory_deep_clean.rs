//! Memory-tab admin deep clean: target selection, confirmation, result text.
//!
//! The UI only captures identities. The destructive Win32 work runs on the
//! existing owned ActionService as a legacy job.

use eframe::egui;

use crate::app::PulseApp;
use crate::modules::cpu::model::RawProcessCpuRow;
use crate::modules::cpu::table_state::CpuTableState;
use crate::platform::deep_clean::{
    run_deep_clean, DeepCleanError, DeepCleanOptions, DeepCleanReport, RealDeepCleanHost,
};
use crate::platform::target::ProcessTarget;
use crate::ui::pill::{state_button, ButtonKind};

pub(crate) const DEEP_CLEAN_MSG_PREFIX: &str = "[deep-clean] ";
pub(crate) const DEEP_CLEAN_ADMIN_NOTE: &str =
    "Deep clean requires administrator rights. Restart PULSE as administrator.";
pub(crate) const DEEP_CLEAN_ABORT_PREFIX: &str = "Deep clean aborted";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeepCleanConfirm {
    pub(crate) targets: Vec<ProcessTarget>,
    pub(crate) flush_file_cache: bool,
}

impl DeepCleanConfirm {
    pub(crate) fn new(targets: Vec<ProcessTarget>) -> Self {
        Self { targets, flush_file_cache: false }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeepCleanDecision {
    Confirm,
    Cancel,
}

/// Admin-only gate, kept pure so the disabled state can be tested.
pub(crate) fn deep_clean_enabled(elevated: bool) -> bool {
    elevated
}

fn is_deep_clean_candidate(row: &RawProcessCpuRow, self_pid: u32) -> bool {
    if row.pid <= 4 || row.pid == self_pid {
        return false;
    }
    if row.creation_time.is_none_or(|ct| ct == 0) {
        return false;
    }
    let Some(path) = row.exe_path.as_deref().map(str::trim).filter(|p| !p.is_empty()) else {
        return false;
    };
    if crate::platform::handle::is_protected_process(row.pid, &row.name) {
        return false;
    }
    crate::platform::handle::verify_pid_safety_gate_ex(row.pid, &row.name, Some(path)).is_ok()
}

fn process_target(row: &RawProcessCpuRow) -> ProcessTarget {
    ProcessTarget {
        pid: row.pid,
        creation_time: row.creation_time,
        name: row.name.to_string(),
        exe_path: row.exe_path.as_deref().map(str::to_owned),
    }
}

/// Every accessible, verified process; unlike safe Trim this does not require
/// an inactive CPU sample. Protected and unidentified rows are skipped.
pub(crate) fn select_deep_clean_targets(
    rows: &[RawProcessCpuRow],
    self_pid: u32,
) -> Vec<ProcessTarget> {
    rows.iter().filter(|row| is_deep_clean_candidate(row, self_pid)).map(process_target).collect()
}

/// Queues the legacy deep-clean job on the existing owned ActionService.
pub(crate) fn submit_deep_clean(state: &mut CpuTableState, confirm: DeepCleanConfirm) -> bool {
    state.memory_deep_clean_msg = Some("Working...".to_owned());
    let DeepCleanConfirm { targets, flush_file_cache } = confirm;
    let accepted = state.spawn_menu_action(move || {
        let report =
            run_deep_clean(&RealDeepCleanHost, &targets, DeepCleanOptions { flush_file_cache });
        let text = format!("{DEEP_CLEAN_MSG_PREFIX}{}", format_deep_clean_report(&report));
        (text, None, Vec::new())
    });
    if !accepted {
        let message = state
            .last_action_msg
            .as_ref()
            .map(|(message, _)| message.clone())
            .unwrap_or_else(|| "Action rejected: worker unavailable".to_owned());
        state.memory_deep_clean_msg = Some(message);
    }
    accepted
}

impl PulseApp {
    /// Opens the confirmation modal; the admin button is disabled without elevation.
    pub(crate) fn begin_memory_deep_clean(&mut self) {
        if !deep_clean_enabled(crate::platform::handle::is_app_elevated()) {
            return;
        }
        let rows = self
            .latest_snapshot
            .as_ref()
            .and_then(|snap| snap.cpu.as_ref())
            .map(|cpu| cpu.raw_processes.as_ref())
            .unwrap_or(&[]);
        let targets = select_deep_clean_targets(rows, std::process::id());
        self.cpu_table_state.memory_deep_clean_pending = Some(DeepCleanConfirm::new(targets));
    }
}

fn format_metric(value: Option<u64>) -> String {
    value.map(crate::modules::memory::formatters::format_bytes).unwrap_or_else(|| "--".to_owned())
}

fn format_transition(label: &str, before: Option<u64>, after: Option<u64>) -> String {
    format!("{label} {} -> {}", format_metric(before), format_metric(after))
}

fn error_detail(error: &DeepCleanError) -> Option<String> {
    match error {
        DeepCleanError::Privilege(_) => None,
        DeepCleanError::FileCache(reason) => Some(format!("file cache: {reason}")),
        DeepCleanError::Standby(reason) => Some(format!("standby: {reason}")),
    }
}

/// One compact Memory-tab line with honest `--` for unavailable metrics.
pub(crate) fn format_deep_clean_report(report: &DeepCleanReport) -> String {
    let mut text = match &report.error {
        Some(DeepCleanError::Privilege(reason)) => {
            format!("{DEEP_CLEAN_ABORT_PREFIX} (privilege): {reason}")
        }
        _ => format!("Deep clean: {} processed, {} skipped", report.processed, report.skipped),
    };
    text.push_str(" | ");
    text.push_str(&format_transition(
        "In use",
        report.before.in_use_bytes,
        report.after.in_use_bytes,
    ));
    text.push_str(" | ");
    text.push_str(&format_transition(
        "Available",
        report.before.available_bytes,
        report.after.available_bytes,
    ));
    text.push_str(" | ");
    text.push_str(&format_transition(
        "OS Cache",
        report.before.os_cache_bytes,
        report.after.os_cache_bytes,
    ));
    if let Some(detail) = report.error.as_ref().and_then(error_detail) {
        text.push_str(" | Error: ");
        text.push_str(&detail);
    }
    text
}

/// Renders the English confirmation modal and reports the user's choice.
pub(crate) fn render_deep_clean_modal(
    ctx: &egui::Context,
    pending: &mut Option<DeepCleanConfirm>,
) -> Option<DeepCleanDecision> {
    let confirm = pending.as_mut()?;
    let mut decision = None;
    egui::Window::new("Deep clean memory?")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label(
                "Deep clean moves process working sets to standby and purges the standby cache.",
            );
            ui.label(
                "This frees the maximum RAM, but active apps will reload pages from disk \
                 (brief stutter possible).",
            );
            ui.add_space(8.0);
            ui.checkbox(&mut confirm.flush_file_cache, "Also flush OS system file cache");
            ui.label(
                "Forces a kernel file cache reset (extra disk reads and slower file I/O \
                 briefly; useful mainly after heavy file copies/archives).",
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Deep clean").clicked() {
                    decision = Some(DeepCleanDecision::Confirm);
                }
                if ui.button("Cancel").clicked() {
                    decision = Some(DeepCleanDecision::Cancel);
                }
            });
        });
    decision
}

/// Separate admin button for the Memory-tab header.
pub(crate) fn render_deep_clean_button(ui: &mut egui::Ui, elevated: bool) -> bool {
    let enabled = deep_clean_enabled(elevated);
    let label = if enabled { "Deep Clean" } else { "Requires administrator" };
    let response = state_button(ui, label, ButtonKind::Danger, enabled);
    if enabled {
        response.on_hover_text("Trim all processes and purge the standby cache").clicked()
    } else {
        response.on_hover_text(DEEP_CLEAN_ADMIN_NOTE).clicked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn row(
        pid: u32,
        name: &str,
        creation_time: Option<u64>,
        exe_path: Option<&str>,
    ) -> RawProcessCpuRow {
        RawProcessCpuRow {
            pid,
            name: Arc::from(name),
            creation_time,
            exe_path: exe_path.map(Arc::from),
            start_time: 1,
            ..Default::default()
        }
    }

    #[test]
    fn skip_rules_exclude_kernel_self_unidentified_and_protected_rows() {
        let self_pid = std::process::id();
        let rows = vec![
            row(0, "idle.exe", Some(1), Some(r"C:\Tools\idle.exe")),
            row(4, "system.exe", Some(1), Some(r"C:\Tools\system.exe")),
            row(self_pid, "pulse.exe", Some(1), Some(r"C:\Tools\pulse.exe")),
            row(100, "app.exe", None, Some(r"C:\Tools\app.exe")),
            row(101, "app.exe", Some(0), Some(r"C:\Tools\app.exe")),
            row(102, "app.exe", Some(1), None),
            row(103, "app.exe", Some(1), Some("  ")),
            row(104, "lsass.exe", Some(1), Some(r"C:\Tools\lsass.exe")),
            row(105, "app.exe", Some(1), Some(r"C:\Tools\app.exe")),
            row(106, "game.exe", Some(2), Some(r"D:\Games\game.exe")),
        ];
        let targets = select_deep_clean_targets(&rows, self_pid);
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].pid, 105);
        assert_eq!(targets[1].pid, 106);
    }

    #[test]
    fn confirmation_checkbox_defaults_to_off() {
        let confirm = DeepCleanConfirm::new(Vec::new());
        assert!(!confirm.flush_file_cache);
    }

    #[test]
    fn non_admin_button_is_disabled() {
        assert!(!deep_clean_enabled(false));
        assert!(deep_clean_enabled(true));
    }

    #[test]
    fn unknown_metrics_format_as_dashes_not_zero() {
        let report = DeepCleanReport::default();
        let text = format_deep_clean_report(&report);
        assert!(text.contains("In use -- -> --"), "{text}");
        assert!(text.contains("Available -- -> --"), "{text}");
        assert!(text.contains("OS Cache -- -> --"), "{text}");
        assert!(text.contains("0 processed, 0 skipped"), "{text}");
    }

    #[test]
    fn known_metrics_use_shared_byte_units() {
        let report = DeepCleanReport {
            before: crate::platform::deep_clean::MemoryMetrics {
                in_use_bytes: Some(8_u64 << 30),
                available_bytes: Some(8_u64 << 30),
                os_cache_bytes: Some(0),
            },
            after: crate::platform::deep_clean::MemoryMetrics {
                in_use_bytes: Some(6_u64 << 30),
                available_bytes: Some(10_u64 << 30),
                os_cache_bytes: Some(0),
            },
            processed: 12,
            skipped: 3,
            flush_file_cache: true,
            error: None,
        };
        let text = format_deep_clean_report(&report);
        assert!(text.contains("12 processed, 3 skipped"), "{text}");
        assert!(text.contains("8.00 GB -> 6.00 GB"), "{text}");
        assert!(text.contains("0 B -> 0 B"), "{text}");
    }

    #[test]
    fn privilege_failure_is_reported_as_an_abort() {
        let report = DeepCleanReport {
            error: Some(crate::platform::deep_clean::DeepCleanError::Privilege(
                "SeProfileSingleProcessPrivilege is not assigned".to_owned(),
            )),
            ..Default::default()
        };
        let text = format_deep_clean_report(&report);
        assert!(text.starts_with(DEEP_CLEAN_ABORT_PREFIX), "{text}");
        assert!(text.contains("SeProfileSingleProcessPrivilege is not assigned"), "{text}");
    }
}
