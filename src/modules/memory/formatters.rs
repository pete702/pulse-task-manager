//! Shared formatters for the memory module.

/// Formats bytes with the shared binary unit labels (KB/MB/GB/TB).
pub fn format_bytes(bytes: u64) -> String {
    crate::util::units::bytes(bytes)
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
}
