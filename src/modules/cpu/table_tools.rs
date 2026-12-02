//! UI helpers for window picking and dropped-file lock reports.
use crate::app_cmd::AppCommand;
use crate::app_tabs::ActiveTab;
use crate::modules::cpu::model::RawProcessCpuRow;
use crate::modules::cpu::table_state::CpuTableState;
use crate::modules::cpu::table_tree::CpuViewMode;
use crate::theme::colors;
use eframe::egui;
use std::path::PathBuf;
use std::time::Instant;

/// Draws the pick-window toggle in the process table toolbar.
pub fn render_pick_button(ui: &mut egui::Ui) {
    let armed = crate::platform::pick_window::is_pick_window_armed();
    let label = if armed { "Picking... Esc" } else { "Pick Window" };
    let color = if armed { colors::ACCENT_AMBER } else { colors::ACCENT_CYAN };
    if crate::modules::cpu::table_menu::action_button(ui, true, label, color).clicked() {
        if armed {
            crate::platform::pick_window::cancel_pick_window();
        } else {
            crate::platform::pick_window::arm_pick_window();
        }
    }
}

/// Applies crosshair feedback and requests repaints while picking is armed.
/// Continuous polling is required because a click on another window removes focus.
pub fn render_pick_mode_feedback(ctx: &egui::Context) {
    if crate::platform::pick_window::is_pick_window_armed() {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}

/// Cross-tab selection when only a PID is known (lock reports, service rows).
pub(crate) fn select_pid(state: &mut CpuTableState, pid: u32, message: String) {
    select_pid_with_start(state, pid, None, message);
}

/// Cross-tab selection with the row's start time when the caller has it, so a
/// reused PID cannot bind the wrong process after the next scan.
pub(crate) fn select_pid_with_start(
    state: &mut CpuTableState,
    pid: u32,
    start_time: Option<u64>,
    message: String,
) {
    state.set_view_mode(CpuViewMode::Flat);
    state.quick_filter = crate::modules::cpu::quick_filter::ProcessQuickFilter::All;
    state.search_query.clear();
    state.selected_pid = Some(pid);
    state.selected_start_time = start_time;
    state.selected_name = None;
    state.selected_exe_path = None;
    state.mark_dirty();
    state.last_action_msg = Some((message, Instant::now()));
}

/// The live snapshot supplies the identity for a picked PID; `None` means the
/// process is not in the current frame and the next scan will resolve it.
fn start_time_for_pick(raw: &[RawProcessCpuRow], pid: u32) -> Option<u64> {
    raw.iter().find(|row| row.pid == pid).map(|row| row.start_time)
}

/// Resolves a picked window and selects its owning process in the table.
pub fn poll_pick_into_table(
    state: &mut CpuTableState,
    raw: &[RawProcessCpuRow],
    cmds: &mut Vec<AppCommand>,
) {
    if let Some(pid) = crate::platform::pick_window::poll_picked_window_pid(std::process::id()) {
        let start = start_time_for_pick(raw, pid);
        select_pid_with_start(state, pid, start, format!("Picked window -> PID {pid}"));
        cmds.push(AppCommand::SetTab(ActiveTab::Processes));
    }
}

/// Runs the read-only lock finder on dropped paths and selects the first holder.
pub fn handle_dropped_files(
    ctx: &egui::Context,
    state: &mut CpuTableState,
    cmds: &mut Vec<AppCommand>,
) {
    let paths: Vec<PathBuf> =
        ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    if !paths.is_empty() {
        start_lock_lookup(paths);
    }
    poll_lock_lookup(ctx, state, cmds);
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

/// Applies a finished lookup: selects the first holder or shows the honest summary.
pub fn apply_lock_report(
    state: &mut CpuTableState,
    cmds: &mut Vec<AppCommand>,
    report: crate::platform::file_lock::FileLockReport,
) {
    if let Some(&(pid, _)) = report.holders.first() {
        select_pid(state, pid, format!("Picked lock holder -> PID {pid}"));
        cmds.push(AppCommand::SetTab(ActiveTab::Processes));
    } else {
        state.last_action_msg = Some((report.summary, Instant::now()));
    }
}

/// Polls the background lookup without blocking; true when a result was applied.
pub fn poll_lock_lookup(
    ctx: &egui::Context,
    state: &mut CpuTableState,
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
    apply_lock_report(state, cmds, report);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picked_pid_selects_row_and_clears_non_matching_filter() {
        let mut state = CpuTableState::default();
        state.search_query = "zzz_no_match".to_owned();
        select_pid_with_start(&mut state, 4242, Some(9182), "Picked window -> PID 4242".to_owned());
        assert_eq!(state.selected_pid, Some(4242));
        assert_eq!(state.selected_start_time, Some(9182));
        assert!(state.search_query.is_empty());
        assert_eq!(
            state.last_action_msg.as_ref().map(|m| m.0.as_str()),
            Some("Picked window -> PID 4242")
        );
    }

    #[test]
    fn picked_pid_uses_the_snapshot_start_time() {
        let raw = vec![
            RawProcessCpuRow { pid: 10, start_time: 111, ..Default::default() },
            RawProcessCpuRow { pid: 20, start_time: 222, ..Default::default() },
        ];
        assert_eq!(start_time_for_pick(&raw, 20), Some(222));
        assert_eq!(start_time_for_pick(&raw, 99), None, "missing rows stay unresolved");
    }

    #[test]
    fn lock_report_selects_the_first_holder() {
        use crate::platform::file_lock::FileLockReport;
        let mut state = CpuTableState::default();
        let mut cmds = Vec::new();
        apply_lock_report(
            &mut state,
            &mut cmds,
            FileLockReport::new(vec![(77, "locker.exe".to_owned())], false),
        );
        assert_eq!(state.selected_pid, Some(77));
        assert!(state.last_action_msg.as_ref().unwrap().0.contains("PID 77"));
        assert!(matches!(cmds.first(), Some(AppCommand::SetTab(ActiveTab::Processes))));
    }

    #[test]
    fn empty_and_failed_reports_are_shown_verbatim() {
        use crate::platform::file_lock::FileLockReport;
        let mut state = CpuTableState::default();
        let mut cmds = Vec::new();
        apply_lock_report(&mut state, &mut cmds, FileLockReport::new(Vec::new(), false));
        assert!(state.last_action_msg.as_ref().unwrap().0.contains("No file lock holders"));
        apply_lock_report(
            &mut state,
            &mut cmds,
            FileLockReport::with_flags(Vec::new(), false, true, true),
        );
        let msg = &state.last_action_msg.as_ref().unwrap().0;
        assert!(msg.contains("Lock query failed"), "{msg}");
        assert!(cmds.is_empty(), "no tab switch without a holder");
    }
}
