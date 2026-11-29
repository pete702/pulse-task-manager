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
    c.physical_disk = Some(0);
    c.read_mb_s = 14.2;
    c.write_mb_s = 3.1;
    let mut d = volume("D:\\", DiskMediaKind::Ssd, 200 * gb, 100 * gb);
    d.physical_disk = Some(0);
    d.read_mb_s = 14.2;
    d.write_mb_s = 3.1;
    let mut h = volume("H:\\", DiskMediaKind::Hdd, 500 * gb, 250 * gb);
    h.physical_disk = Some(1);
    let groups = group_physical_disks(&[c, d, h]);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].disk_index, Some(0));
    assert_eq!(groups[0].volumes.len(), 2);
    assert!((groups[0].read_mb_s - 14.2).abs() < 0.5);
    assert!((groups[0].write_mb_s - 3.1).abs() < 0.5);
    assert_eq!(groups[1].disk_index, Some(1));
}

#[test]
fn two_partitions_use_disk_rate_once() {
    let mk = |mount: &str, read: f32, write: f32| {
        let mut v = volume(mount, DiskMediaKind::Ssd, GIB, 0);
        v.physical_disk = Some(7);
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
