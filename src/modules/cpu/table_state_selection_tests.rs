//! Selection identity tests for the CPU table.
use super::*;

fn raw_exe(pid: u32, name: &str, start_time: u64, exe: &str) -> RawProcessCpuRow {
    let mut row = RawProcessCpuRow {
        pid,
        name: Arc::from(name),
        cpu_usage: 1.0,
        ram_bytes: 10,
        start_time,
        ..Default::default()
    };
    row.exe_path = Some(Arc::from(exe));
    row
}

#[test]
fn group_fallback_respects_the_executable_path() {
    let rows = vec![
        raw_exe(1, "app.exe", 1, "C:\\B\\app.exe"),
        raw_exe(2, "app.exe", 2, "C:\\A\\app.exe"),
    ];
    let mut state = CpuTableState {
        selected_name: Some("app.exe".into()),
        selected_exe_path: Some("C:\\A\\app.exe".into()),
        ..Default::default()
    };
    state.rebuild_if_needed(1, &rows);
    assert_eq!(state.selected_pid, Some(2), "same name in another folder must not win");
    assert_eq!(state.selected_exe_path.as_deref(), Some("C:\\A\\app.exe"));
}

#[test]
fn pid_reuse_clears_the_executable_path() {
    let mut state = CpuTableState {
        selected_pid: Some(100),
        selected_start_time: Some(10),
        selected_name: Some("app.exe".into()),
        selected_exe_path: Some("C:\\A\\app.exe".into()),
        ..Default::default()
    };
    state.rebuild_if_needed(1, &[raw_exe(100, "app.exe", 99, "C:\\A\\app.exe")]);
    assert!(state.selected_pid.is_none() && state.selected_exe_path.is_none());
}
