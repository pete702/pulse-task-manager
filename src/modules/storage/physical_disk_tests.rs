//! Physical disk helper tests.

use super::*;

#[test]
fn drive_letter_extraction() {
    assert_eq!(drive_letter("C:\\"), Some('C'));
    assert_eq!(drive_letter("D:"), Some('D'));
    assert_eq!(drive_letter("h:\\"), Some('H'));
    assert_eq!(drive_letter("X:"), Some('X'));
    assert_eq!(drive_letter(""), None);
    assert_eq!(drive_letter("\\\\Host\\Share"), None);
    assert_eq!(drive_letter("1:\\"), None);
}

#[test]
fn folder_mount_is_not_the_host_drive() {
    assert_eq!(classify_mount("C:\\"), MountKind::DriveRoot('C'));
    assert_eq!(classify_mount("c:"), MountKind::DriveRoot('C'));
    assert_eq!(classify_mount("D:\\"), MountKind::DriveRoot('D'));
    assert_eq!(classify_mount("C:\\Mounts\\Data"), MountKind::FolderMount);
    assert_eq!(classify_mount("C:\\Mounts\\Data\\"), MountKind::FolderMount);
    assert_eq!(classify_mount("D:\\Mnt"), MountKind::FolderMount);
    assert_eq!(drive_letter("C:\\Mounts\\Data"), None);
    assert_eq!(drive_letter("C:\\Mounts\\Data\\"), None);
}

#[test]
fn volume_guid_identity() {
    let guid = "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\";
    assert!(is_volume_guid(guid));
    assert!(is_volume_guid(guid.trim_end_matches('\\')));
    assert_eq!(classify_mount(guid), MountKind::VolumeGuid);
    assert!(!is_volume_guid("C:\\"));
    assert!(!is_volume_guid("\\\\?\\Volume{}"));
    assert!(!is_volume_guid("\\\\Host\\Share"));
    assert_eq!(classify_mount("\\\\Host\\Share"), MountKind::Other);
    assert_eq!(classify_mount(""), MountKind::Other);
}

#[test]
fn volume_open_path_has_no_trailing_backslash() {
    // CreateFileW on `\\?\Volume{...}\` fails with ERROR_PATH_NOT_FOUND (3).
    let guid = "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}\\";
    assert_eq!(volume_open_path(guid), "\\\\?\\Volume{11111111-2222-3333-4444-555555555555}");
    assert_eq!(volume_open_path("\\\\.\\C:"), "\\\\.\\C:");
    assert_eq!(volume_open_path("\\\\.\\C:\\"), "\\\\.\\C:");
}

#[test]
fn fallback_handling_empty() {
    assert_eq!(crate::modules::storage::disk_extents::physical_disks_for_mount(""), None);
    assert_eq!(perf_counters_for_mount(""), None);
    assert_eq!(perf_counters_for_mount("invalid"), None);
}

#[test]
fn handle_ttl_expiration() {
    use std::time::Duration;
    assert!(is_handle_expired(Duration::from_secs(301)));
    assert!(is_handle_expired(Duration::from_secs(300)));
    assert!(!is_handle_expired(Duration::from_secs(299)));
    assert!(!is_handle_expired(Duration::from_secs(0)));
}

#[test]
fn clear_handle_cache_does_not_panic() {
    clear_handle_cache();
}
