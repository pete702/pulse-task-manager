//! Shared formatters for the memory module.

/// Formats bytes with the shared binary unit labels (KB/MB/GB/TB).
pub fn format_bytes(bytes: u64) -> String {
    crate::util::units::bytes(bytes)
}

/// System-cache subtitle, e.g. "OS Reserve * 13.4% of RAM".
pub fn system_cache_subtitle(pct: f64) -> String {
    let pct = if pct.is_finite() { pct.clamp(0.0, 100.0) } else { 0.0 };
    format!("OS Reserve * {pct:.1}% of RAM")
}

/// OS activity counts (processes, threads, handles).
pub fn os_activity(processes: u32, threads: u32, handles: u32) -> String {
    format!("{processes} processes | {threads} threads | {handles} handles")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(1_073_741_824), "1.00 GB");
        assert_eq!(format_bytes(1_048_576), "1.00 MB");
        assert_eq!(format_bytes(1024), "1.00 KB");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(2_147_483_648), "2.00 GB");
        assert_eq!(format_bytes(5_368_709_120), "5.00 GB");
    }

    #[test]
    fn cache_subtitle_clamps_and_formats() {
        assert_eq!(system_cache_subtitle(13.4), "OS Reserve * 13.4% of RAM");
        assert_eq!(system_cache_subtitle(f64::NAN), "OS Reserve * 0.0% of RAM");
        assert_eq!(system_cache_subtitle(-5.0), "OS Reserve * 0.0% of RAM");
        assert_eq!(system_cache_subtitle(120.0), "OS Reserve * 100.0% of RAM");
    }

    #[test]
    fn os_activity_counts_are_labelled() {
        assert_eq!(os_activity(5, 6, 7), "5 processes | 6 threads | 7 handles");
    }
}
