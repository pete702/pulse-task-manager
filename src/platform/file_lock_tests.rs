//! Tests split from file_lock.rs for the 280-line guard.
use super::*;

fn paths(n: usize) -> Vec<PathBuf> {
    (0..n).map(|i| PathBuf::from(format!("C:\\data\\file{i}.bin"))).collect()
}

#[test]
fn restart_manager_session_key_buffer_is_33_wchars() {
    assert_eq!(RM_SESSION_KEY_CAP, 33);
    assert_eq!(RM_SESSION_KEY_CAP, CCH_RM_SESSION_KEY + 1);
}

#[test]
fn cap_paths_limits_to_max_lock_files() {
    assert_eq!(cap_paths(paths(MAX_LOCK_FILES + 10), MAX_LOCK_FILES).len(), MAX_LOCK_FILES);
    assert_eq!(cap_paths(paths(3), MAX_LOCK_FILES).len(), 3);
    assert!(cap_paths(Vec::new(), MAX_LOCK_FILES).is_empty());
}

#[test]
fn summary_lists_holders_with_pid() {
    let holders = vec![(4242, "app.exe".to_owned()), (99, "svc.exe".to_owned())];
    let report = FileLockReport::new(holders, false);
    assert_eq!(
        report.summary,
        "File locks held by 2 process(es): app.exe (PID 4242), svc.exe (PID 99)"
    );
    assert_eq!(report.holders.len(), 2);
}

#[test]
fn summary_with_no_holders_includes_cwd_note() {
    let report = FileLockReport::new(Vec::new(), true);
    assert!(report.summary.starts_with("No file lock holders detected."));
    assert!(report.summary.contains("folder cwd locks held by a shell are not reported by RM."));
    assert!(report.holders.is_empty());
}

#[test]
fn summary_with_holders_in_folder_includes_cwd_note() {
    let report = FileLockReport::new(vec![(7, "app.exe".to_owned())], true);
    assert!(report.summary.contains("app.exe (PID 7)"));
    assert!(report.summary.contains("folder cwd locks held by a shell are not reported by RM."));
}

#[test]
fn error_and_truncated_states_are_stated_explicitly() {
    let failed = FileLockReport::with_flags(Vec::new(), false, true, false);
    assert!(failed.error && !failed.truncated);
    assert!(failed.summary.starts_with("Lock query failed (Restart Manager error)."));
    assert!(!failed.summary.contains("No file lock holders detected"), "failure != empty");
    let clipped = FileLockReport::with_flags(vec![(7, "app.exe".to_owned())], false, false, true);
    assert!(!clipped.error && clipped.truncated);
    assert!(clipped.summary.contains("[truncated at 64 files/holders]"));
    assert!(clipped.summary.contains("app.exe (PID 7)"));
    let empty = FileLockReport::new(Vec::new(), false);
    assert!(!empty.error && !empty.truncated);
}

#[test]
fn collect_lock_files_reports_clipping() {
    let dir = std::env::temp_dir().join(format!("pulse_lock_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..(MAX_LOCK_FILES + 5) {
        std::fs::write(dir.join(format!("f{i}.bin")), b"x").unwrap();
    }
    let (files, clipped) = collect_lock_files(std::slice::from_ref(&dir));
    assert_eq!(files.len(), MAX_LOCK_FILES);
    assert!(clipped, "a 69-file folder must report truncation");
    let (few, clipped) = collect_lock_files(&[dir.join("f0.bin")]);
    assert_eq!((few.len(), clipped), (1, false));
    let _ = std::fs::remove_dir_all(&dir);
}
