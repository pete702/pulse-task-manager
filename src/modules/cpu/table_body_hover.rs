//! Pure helpers for CPU table row hover and copy text.
use crate::modules::cpu::model::{ProcessCpuItem, RawProcessCpuRow};
use crate::modules::cpu::proc_meta::ProcMeta;

/// Returns the executable path and lazily cached metadata for a display row.
pub(crate) fn row_meta<'a>(
    item: &ProcessCpuItem,
    raw_rows: &'a [RawProcessCpuRow],
) -> (&'a str, ProcMeta) {
    if let Some(r) = raw_rows.iter().find(|r| r.pid == item.pid && r.start_time == item.start_time)
    {
        let path = r.exe_path.as_deref().unwrap_or("");
        let meta = crate::modules::cpu::proc_meta::get_or_cache(
            item.pid,
            item.start_time,
            r.command_line.as_deref().unwrap_or(""),
            r.user.as_deref().unwrap_or(""),
        );
        (path, meta)
    } else {
        let meta = crate::modules::cpu::proc_meta::get_or_cache(item.pid, item.start_time, "", "");
        ("", meta)
    }
}

/// Builds the compact tooltip shown when hovering a process row.
/// The full command line stays available through Ctrl+C and the row menu.
pub(crate) fn hover_text(item: &ProcessCpuItem, raw_rows: &[RawProcessCpuRow]) -> String {
    let (path, _) = row_meta(item, raw_rows);
    let known = if path.is_empty() { None } else { Some(path) }
        .or_else(|| (!item.exe_path.is_empty()).then(|| item.exe_path.as_ref()));
    let exe = crate::modules::cpu::exe_cache::resolve_exe_cached(item.pid, item.start_time, known);
    let exe = truncate_middle(&exe, 96);
    let disk = item.disk_read_mb_s + item.disk_write_mb_s;
    let mut out = format!(
        "{} (PID {})\n{}\nCPU {} | RAM {} | DISK {:.1} MB/s\nRight-click for actions | Ctrl+C copies full details",
        item.name, item.pid, exe, item.cpu_text, item.ram_text, disk
    );
    if let Some(rate) = crate::modules::memory::leak_detector::get_process_leak_mb_per_min(
        item.pid,
        crate::util::process_identity(item.start_time, item.creation_time),
    ) {
        out.push_str(&format!("\nLEAK: +{rate} MB/min"));
    }
    if item.clone_count > 1 {
        out.push_str(&format!(
            "\nGroup: {}",
            crate::modules::cpu::table_groups::group_member_count_label(item.clone_count)
        ));
    }
    out
}

/// Keeps the head and tail of a long path so the file name stays readable.
fn truncate_middle(text: &str, max: usize) -> String {
    if text.chars().count() <= max || max < 12 {
        return text.to_owned();
    }
    let keep = max - 3;
    let tail: String = text.chars().skip(text.chars().count() - keep / 2).collect();
    let head: String = text.chars().take(keep - keep / 2).collect();
    format!("{head}...{tail}")
}

/// Builds the extended Ctrl+C summary for a process row.
pub(crate) fn copy_summary(item: &ProcessCpuItem, raw_rows: &[RawProcessCpuRow]) -> String {
    let (path, meta) = row_meta(item, raw_rows);
    crate::modules::cpu::proc_meta::format_process_copy_line(
        &item.name,
        item.pid,
        &item.ram_text,
        &item.cpu_text,
        path,
        &meta.command_line,
    )
}

#[cfg(test)]
mod tests {
    use super::truncate_middle;

    #[test]
    fn middle_truncation_keeps_both_ends() {
        let long = r"C:\Program Files\Vendor\Product\bin\very_long_executable_name.exe";
        let out = truncate_middle(long, 40);
        assert!(out.chars().count() <= 40);
        assert!(out.starts_with(r"C:\Program"));
        assert!(out.ends_with(".exe"));
        assert!(out.contains("..."));
        assert_eq!(truncate_middle("short.exe", 40), "short.exe");
        assert_eq!(truncate_middle(long, 4), long);
    }
}
