//! UI helpers for window picking and dropped-file lock reports.
use crate::app_cmd::AppCommand;
use crate::modules::cpu::model::{ProcessId, RawProcessCpuRow};
use crate::modules::cpu::table_state::CpuTableState;
use eframe::egui;
use std::path::PathBuf;
use std::time::Instant;

/// Applies crosshair feedback and requests repaints while picking is armed.
/// Continuous polling is required because a click on another window removes focus.
pub fn render_pick_mode_feedback(ctx: &egui::Context) {
    if crate::platform::pick_window::is_pick_window_armed() {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}

/// Exact identity for a PID from the current frame; a reused PID cannot bind.
fn exact_id(raw: &[RawProcessCpuRow], pid: u32) -> Option<ProcessId> {
    raw.iter().find(|row| row.pid == pid).map(|row| ProcessId::new(row.pid, row.start_time))
}

/// Resolves a picked window and asks Fleets to reveal its exact process.
pub fn poll_pick_into_table(
    state: &mut CpuTableState,
    raw: &[RawProcessCpuRow],
    cmds: &mut Vec<AppCommand>,
) {
    if let Some(pid) = crate::platform::pick_window::poll_picked_window_pid(std::process::id()) {
        match exact_id(raw, pid) {
            Some(id) => cmds.push(AppCommand::InspectInFleets(id)),
            None => {
                state.last_action_msg =
                    Some((format!("Picked PID {pid} is not in the current scan"), Instant::now()));
            }
        }
    }
}

/// Runs the read-only lock finder on dropped paths and reveals the first holder.
pub fn handle_dropped_files(
    ctx: &egui::Context,
    state: &mut CpuTableState,
    raw: &[RawProcessCpuRow],
    cmds: &mut Vec<AppCommand>,
) {
    let paths: Vec<PathBuf> =
        ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    if !paths.is_empty() {
        start_lock_lookup(paths);
    }
    poll_lock_lookup(ctx, state, raw, cmds);
}

type LockJob = std::thread::JoinHandle<crate::platform::file_lock::FileLockReport>;
static LOCK_JOB: std::sync::OnceLock<std::sync::Mutex<Option<LockJob>>> =
    std::sync::OnceLock::new();

fn lock_job_slot() -> &'static std::sync::Mutex<Option<LockJob>> {
    LOCK_JOB.get_or_init(|| std::sync::Mutex::new(None))
}

/// Starts the Restart Manager lookup off the UI thread so slow/network paths never freeze it.
pub fn start_lock_lookup(paths: Vec<PathBuf>) {
    let handle = std::thread::Builder::new()
        .name("pulse-lock-finder".into())
        .spawn(move || crate::platform::file_lock::find_file_locks(&paths))
        .ok();
    *lock_job_slot().lock().unwrap_or_else(|e| e.into_inner()) = handle;
}

/// Applies a finished lookup: reveals the exact holder or shows the honest summary.
pub fn apply_lock_report(
    state: &mut CpuTableState,
    raw: &[RawProcessCpuRow],
    cmds: &mut Vec<AppCommand>,
    report: crate::platform::file_lock::FileLockReport,
) {
    if let Some((pid, _name)) = report.holders.first() {
        match exact_id(raw, *pid) {
            Some(id) => cmds.push(AppCommand::InspectInFleets(id)),
            None => {
                state.last_action_msg = Some((
                    format!("Lock holder PID {pid} is not in the current scan"),
                    Instant::now(),
                ));
            }
        }
    } else {
        state.last_action_msg = Some((report.summary, Instant::now()));
    }
}

/// Polls the background lookup without blocking; true when a result was applied.
pub fn poll_lock_lookup(
    ctx: &egui::Context,
    state: &mut CpuTableState,
    raw: &[RawProcessCpuRow],
    cmds: &mut Vec<AppCommand>,
) -> bool {
    let mut slot = lock_job_slot().lock().unwrap_or_else(|e| e.into_inner());
    match slot.as_ref() {
        Some(handle) if handle.is_finished() => {}
        Some(_) => {
            drop(slot);
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return false;
        }
        None => return false,
    }
    let Some(handle) = slot.take() else { return false };
    drop(slot);
    let report = handle.join().unwrap_or_else(|_| {
        crate::platform::file_lock::FileLockReport::with_flags(Vec::new(), false, true, false)
    });
    apply_lock_report(state, raw, cmds, report);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_id_requires_the_pid_from_the_current_frame() {
        let raw = vec![
            RawProcessCpuRow { pid: 10, start_time: 111, ..Default::default() },
            RawProcessCpuRow { pid: 20, start_time: 222, ..Default::default() },
        ];
        assert_eq!(exact_id(&raw, 10), Some(ProcessId::new(10, 111)));
        assert_eq!(exact_id(&raw, 20), Some(ProcessId::new(20, 222)));
        assert_eq!(exact_id(&raw, 99), None, "missing rows stay unresolved");
    }

    #[test]
    fn lock_report_opens_the_exact_holder_in_fleets() {
        use crate::platform::file_lock::FileLockReport;
        let raw = vec![RawProcessCpuRow { pid: 77, start_time: 555, ..Default::default() }];
        let mut state = CpuTableState::default();
        let mut cmds = Vec::new();
        apply_lock_report(
            &mut state,
            &raw,
            &mut cmds,
            FileLockReport::new(vec![(77, "locker.exe".to_owned())], false),
        );
        assert!(matches!(
            cmds.first(),
            Some(AppCommand::InspectInFleets(id)) if *id == ProcessId::new(77, 555)
        ));
    }

    #[test]
    fn lock_holder_outside_the_scan_is_reported_not_navigated() {
        use crate::platform::file_lock::FileLockReport;
        let mut state = CpuTableState::default();
        let mut cmds = Vec::new();
        apply_lock_report(
            &mut state,
            &[],
            &mut cmds,
            FileLockReport::new(vec![(77, "locker.exe".to_owned())], false),
        );
        assert!(cmds.is_empty());
        assert!(state.last_action_msg.as_ref().unwrap().0.contains("not in the current scan"));
    }

    #[test]
    fn empty_and_failed_reports_are_shown_verbatim() {
        use crate::platform::file_lock::FileLockReport;
        let mut state = CpuTableState::default();
        let mut cmds = Vec::new();
        apply_lock_report(&mut state, &[], &mut cmds, FileLockReport::new(Vec::new(), false));
        assert!(state.last_action_msg.as_ref().unwrap().0.contains("No file lock holders"));
        apply_lock_report(
            &mut state,
            &[],
            &mut cmds,
            FileLockReport::with_flags(Vec::new(), false, true, true),
        );
        let msg = &state.last_action_msg.as_ref().unwrap().0;
        assert!(msg.contains("Lock query failed"), "{msg}");
        assert!(cmds.is_empty(), "no tab switch without a holder");
    }
}
