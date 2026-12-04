//! Storage model tests: low-space thresholds, critical detection and grouping.
use super::*;

fn volume(mount: &str, kind: DiskMediaKind, total: u64, avail: u64) -> DiskVolumeInfo {
    DiskVolumeInfo::new(Arc::from(mount), Arc::from(mount), Arc::from("NTFS"), kind, total, avail)
}

#[test]
fn low_space_alert_summary() {
    let v = volume("E:\\", DiskMediaKind::Ssd, 100 * GIB, 0);
    let (crit, summary) = low_space_alert(&[v]);
    assert!(crit || !summary.is_empty());
    assert!(summary.contains("E:"));
}

#[test]
fn unknown_total_is_never_a_false_alarm() {
    let v = volume("Z:\\", DiskMediaKind::Unknown, 0, 0);
    let (crit, summary) = low_space_alert(&[v]);
    assert!(!crit, "a zero-byte volume must not be critical");
    assert!(summary.is_empty(), "and must not produce a summary line");
}

#[test]
fn small_volume_with_some_free_space_is_not_flagged() {
    // 8 GiB stick with 7 GiB free: the absolute 10 GiB rule must not fire.
    let usb = volume("F:", DiskMediaKind::Removable, 8 * GIB, 7 * GIB);
    let (crit, summary) = low_space_alert(&[usb]);
    assert!(!crit);
    assert!(summary.is_empty());
    // 32 GiB partition with 8 GiB free is 75% used -> still fine.
    let small = volume("G:", DiskMediaKind::Ssd, 32 * GIB, 8 * GIB);
    let (crit, summary) = low_space_alert(&[small]);
    assert!(!crit && summary.is_empty());
}

#[test]
fn large_volume_absolute_thresholds_still_apply() {
    // 5 GiB free on 200 GiB is 2.5% -> low by the absolute rule, but not yet critical.
    let big = volume("D:", DiskMediaKind::Hdd, 200 * GIB, 5 * GIB);
    let (crit, summary) = low_space_alert(&[big]);
    assert!(summary.contains("D:"), "5 GiB free on 200 GiB is low");
    assert!(!crit, "2.5% free is low, not critical");
    let huge = volume("D:", DiskMediaKind::Hdd, 500 * GIB, GIB);
    assert!(low_space_alert(&[huge]).0, "1 GiB free on 500 GiB is critical");
}

#[test]
fn system_drive_low_space_is_critical() {
    let c = volume("C:", DiskMediaKind::Ssd, 500 * GIB, 9 * GIB);
    let (crit, summary) = low_space_alert(&[c]);
    assert!(crit && summary.contains("C:"));
}

#[test]
fn badge_mapping() {
    assert_eq!(DiskMediaKind::Ssd.badge(), "SSD");
    assert_eq!(DiskMediaKind::Hdd.badge(), "HDD");
    assert_eq!(DiskMediaKind::Removable.badge(), "USB");
    assert_eq!(DiskMediaKind::Unknown.badge(), "DISK");
}

#[test]
fn volume_critical_detection() {
    let gb = GIB;
    let mk = |m: &str, kind: DiskMediaKind, total: u64, avail: u64| volume(m, kind, total, avail);
    let full = mk("C:", DiskMediaKind::Ssd, 100 * gb, 5 * gb);
    assert!((full.used_pct - 95.0).abs() < 0.5);
    assert!(full.is_critical_space);
    assert!(mk("D:", DiskMediaKind::Hdd, 500 * gb, 10 * gb).is_critical_space);
    assert!(!mk("E:", DiskMediaKind::Ssd, 500 * gb, 250 * gb).is_critical_space);
    assert!(!mk("F:", DiskMediaKind::Removable, 8 * gb, 7 * gb).is_critical_space);
    assert!(is_critical_space(used_pct_for(80 * gb, 9 * gb), 80 * gb, 9 * gb));
}

#[test]
fn group_by_disk_merges_partitions() {
    let gb = GIB;
    let mut c = volume("C:\\", DiskMediaKind::Ssd, 100 * gb, 60 * gb);
    c.physical_disks = Arc::from(vec![0u32]);
    c.read_mb_s = 14.2;
    c.write_mb_s = 3.1;
    let mut d = volume("D:\\", DiskMediaKind::Ssd, 200 * gb, 100 * gb);
    d.physical_disks = Arc::from(vec![0u32]);
    d.read_mb_s = 14.2;
    d.write_mb_s = 3.1;
    let mut h = volume("H:\\", DiskMediaKind::Hdd, 500 * gb, 250 * gb);
    h.physical_disks = Arc::from(vec![1u32]);
    let groups = group_physical_disks(&[c, d, h]);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].disk_indices.as_ref(), &[0]);
    assert_eq!(groups[0].volumes.len(), 2);
    assert!((groups[0].read_mb_s - 14.2).abs() < 0.5);
    assert!((groups[0].write_mb_s - 3.1).abs() < 0.5);
    assert_eq!(groups[1].disk_indices.as_ref(), &[1]);
}

#[test]
fn two_partitions_use_disk_rate_once() {
    let mk = |mount: &str, read: f32, write: f32| {
        let mut v = volume(mount, DiskMediaKind::Ssd, GIB, 0);
        v.physical_disks = Arc::from(vec![7u32]);
        v.read_mb_s = read;
        v.write_mb_s = write;
        v
    };
    let groups = group_physical_disks(&[mk("C:\\", 120.0, 40.0), mk("D:\\", 120.0, 40.0)]);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].volumes.len(), 2);
    assert!((groups[0].read_mb_s - 120.0).abs() < 0.01);
    assert!((groups[0].write_mb_s - 40.0).abs() < 0.01);
}

#[test]
fn spanned_volume_groups_once_by_exact_disk_set() {
    let mut spanned = volume("L:\\", DiskMediaKind::Ssd, 465 * GIB, 400 * GIB);
    spanned.physical_disks = Arc::from(vec![0u32, 1]);
    spanned.read_mb_s = 9.0;
    let mut mate = volume("N:\\", DiskMediaKind::Ssd, 100 * GIB, 50 * GIB);
    mate.physical_disks = Arc::from(vec![0u32, 1]);
    let mut other = volume("M:\\", DiskMediaKind::Hdd, 200 * GIB, 100 * GIB);
    other.physical_disks = Arc::from(vec![0u32, 2]);
    let groups = group_physical_disks(&[spanned, mate, other]);
    assert_eq!(groups.len(), 2, "different disk sets must not merge");
    assert_eq!(groups[0].disk_indices.as_ref(), &[0, 1]);
    assert_eq!(groups[0].volumes.len(), 2, "the equal set shares one group");
    assert!((groups[0].read_mb_s - 9.0).abs() < 0.01, "first volume seeds the group rate");
    assert_eq!(groups[1].disk_indices.as_ref(), &[0, 2]);
}

#[test]
fn empty_disk_sets_stay_separate() {
    let a = volume("C:\\Mounts\\A", DiskMediaKind::Unknown, GIB, GIB);
    let b = volume("C:\\Mounts\\B", DiskMediaKind::Unknown, GIB, GIB);
    let groups = group_physical_disks(&[a, b]);
    assert_eq!(groups.len(), 2);
    assert!(groups.iter().all(|g| g.disk_indices.is_empty()));
    assert!(groups.iter().all(|g| g.volumes.len() == 1));
}

#[test]
fn rate_key_single_disk_uses_index_even_for_folder_mounts() {
    let mut folder = volume("C:\\Mounts\\Data", DiskMediaKind::Ssd, GIB, GIB);
    folder.physical_disks = Arc::from(vec![3u32]);
    assert_eq!(rate_key_for_volume(&folder), Some(3));
}

#[test]
fn rate_key_spanned_uses_drive_letter() {
    let mut spanned = volume("L:\\", DiskMediaKind::Ssd, GIB, GIB);
    spanned.physical_disks = Arc::from(vec![0u32, 1]);
    assert_eq!(rate_key_for_volume(&spanned), Some(SPANNED_KEY_BASE | b'L' as u32));
}

#[test]
fn rate_key_unmapped_drive_root_uses_letter() {
    let unmapped = volume("D:\\", DiskMediaKind::Unknown, GIB, GIB);
    assert_eq!(rate_key_for_volume(&unmapped), Some(UNMAPPED_KEY_BASE | b'D' as u32));
}

#[test]
fn rate_key_spanned_folder_mount_is_none() {
    let mut folder = volume("C:\\Mounts\\Data", DiskMediaKind::Ssd, GIB, GIB);
    folder.physical_disks = Arc::from(vec![0u32, 1]);
    assert_eq!(rate_key_for_volume(&folder), None);
    let unknown_folder = volume("C:\\Mounts\\Unknown", DiskMediaKind::Unknown, GIB, GIB);
    assert_eq!(rate_key_for_volume(&unknown_folder), None);
}

#[test]
fn span_labels_render_disk_sets() {
    assert_eq!(span_label(&[0]), "Disk 0");
    assert_eq!(span_label(&[0, 1]), "Disk 0+1");
    assert_eq!(span_label(&[]), "Disk");
}
