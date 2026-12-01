//! CPU table group aggregation helpers.

use std::collections::HashMap;
use std::sync::Arc;

use crate::modules::cpu::model::ProcessCpuItem;

pub fn sanitize_group_cpu_percent(v: f32) -> f32 {
    if !v.is_finite() || v < 0.0 {
        0.0
    } else {
        v
    }
}

/// Formats the member count for a grouped clone row, e.g. "(3 procs)".
pub fn group_member_count_label(count: usize) -> String {
    format!("({count} procs)")
}

/// Clones share a name and, when the path is known, the exact executable:
/// unrelated binaries with the same file name must never merge. An unknown path
/// cannot prove identity, so such rows stay separate.
type GroupKey = (Arc<str>, Option<Arc<str>>, Option<(u32, u64)>);

fn group_key(item: &ProcessCpuItem) -> GroupKey {
    let name: Arc<str> = Arc::from(item.name.to_ascii_lowercase());
    let path = if item.exe_path.is_empty() {
        None
    } else {
        Some(Arc::<str>::from(item.exe_path.to_ascii_lowercase()))
    };
    let unique = path.is_none().then_some((item.pid, item.start_time));
    (name, path, unique)
}

/// Merges one member's EcoQoS into a group; disagreeing members become `Mixed`.
fn merge_group_eco(ex: &mut ProcessCpuItem, next: Option<bool>) {
    if ex.eco_mixed {
        return;
    }
    match (ex.eco_qos, next) {
        (Some(a), Some(b)) if a != b => {
            ex.eco_mixed = true;
            ex.eco_qos = None;
        }
        (None, Some(b)) => ex.eco_qos = Some(b),
        _ => {}
    }
}

pub fn aggregate_grouped_items(items: Vec<ProcessCpuItem>) -> Vec<ProcessCpuItem> {
    let mut grouped: HashMap<GroupKey, ProcessCpuItem> = HashMap::new();
    for mut item in items {
        item.cpu_pct = sanitize_group_cpu_percent(item.cpu_pct);
        let next_eco = item.eco_qos;
        let key = group_key(&item);
        grouped
            .entry(key)
            .and_modify(|ex| {
                let add_cpu = sanitize_group_cpu_percent(item.cpu_pct).min(100.0);
                ex.cpu_pct = (sanitize_group_cpu_percent(ex.cpu_pct) + add_cpu).clamp(0.0, 100.0);
                ex.raw_cpu_pct += item.raw_cpu_pct;
                ex.is_cpu_hog |= add_cpu >= crate::modules::cpu::model::CPU_HOG_THRESHOLD_PCT;
                ex.is_cpu_hog |=
                    item.raw_cpu_pct >= crate::modules::cpu::model::SINGLE_CORE_HOG_RAW_PCT;
                ex.ram_bytes = ex.ram_bytes.saturating_add(item.ram_bytes);
                ex.disk_read_mb_s += item.disk_read_mb_s;
                ex.disk_write_mb_s += item.disk_write_mb_s;
                ex.ram_delta_10s = ex.ram_delta_10s.saturating_add(item.ram_delta_10s);
                ex.clone_count += 1;
                ex.suspended |= item.suspended;
                merge_group_eco(ex, next_eco);
                ex.update_formatted();
            })
            .or_insert(item);
    }
    let mut out: Vec<ProcessCpuItem> = grouped.into_values().collect();
    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.pid.cmp(&b.pid))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_member_count_label_formats() {
        assert_eq!(group_member_count_label(3), "(3 procs)");
        assert_eq!(group_member_count_label(1), "(1 procs)");
    }

    fn item(pid: u32, name: &str, path: &str, eco: Option<bool>) -> ProcessCpuItem {
        let mut it = ProcessCpuItem::new(pid, Arc::from(name), 1.0, 100, None);
        it.exe_path = Arc::from(path);
        it.eco_qos = eco;
        it
    }

    #[test]
    fn exe_path_keeps_unrelated_binaries_apart() {
        let rows = aggregate_grouped_items(vec![
            item(1, "chrome.exe", "C:\\A\\chrome.exe", Some(true)),
            item(2, "chrome.exe", "C:\\B\\chrome.exe", Some(true)),
            item(3, "chrome.exe", "C:\\A\\chrome.exe", Some(true)),
        ]);
        assert_eq!(rows.len(), 2, "same name, different exe paths never merge");
        let a = rows.iter().find(|r| r.exe_path.as_ref() == "C:\\A\\chrome.exe").unwrap();
        assert_eq!((a.clone_count, a.eco_qos, a.eco_mixed), (2, Some(true), false));
        let b = rows.iter().find(|r| r.exe_path.as_ref() == "C:\\B\\chrome.exe").unwrap();
        assert_eq!(b.clone_count, 1);
    }

    #[test]
    fn unknown_paths_never_merge_by_name_only() {
        let rows = aggregate_grouped_items(vec![
            item(1, "svc.exe", "", Some(true)),
            item(2, "svc.exe", "", Some(true)),
        ]);
        assert_eq!(rows.len(), 2, "an unknown exe path cannot prove clone identity");
    }

    #[test]
    fn disagreeing_clone_members_report_mixed_eco() {
        let rows = aggregate_grouped_items(vec![
            item(1, "app.exe", "C:\\A\\app.exe", Some(true)),
            item(2, "app.exe", "C:\\A\\app.exe", Some(false)),
        ]);
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].eco_qos, rows[0].eco_mixed), (None, true));
        let agree = aggregate_grouped_items(vec![
            item(3, "ok.exe", "C:\\A\\ok.exe", Some(false)),
            item(4, "ok.exe", "C:\\A\\ok.exe", Some(false)),
        ]);
        assert_eq!((agree[0].eco_qos, agree[0].eco_mixed), (Some(false), false));
    }
}
