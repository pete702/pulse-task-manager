//! Single source of truth for human-readable units.
//!
//! Product convention (matches Windows and the approved mockups):
//! - memory, VRAM, disk capacity and byte throughput use binary steps (1024)
//!   with KB/MB/GB/TB labels;
//! - network throughput uses decimal steps (1000) with Mbps/Gbps labels.

const KB: f64 = 1024.0;
const MB: f64 = KB * 1024.0;
const GB: f64 = MB * 1024.0;
const TB: f64 = GB * 1024.0;

/// Formats a byte count with binary steps and the KB/MB/GB/TB label set.
pub fn bytes(value: u64) -> String {
    let v = value as f64;
    if v >= TB {
        format!("{:.2} TB", v / TB)
    } else if v >= GB {
        format!("{:.2} GB", v / GB)
    } else if v >= MB {
        format!("{:.2} MB", v / MB)
    } else if v >= KB {
        format!("{:.2} KB", v / KB)
    } else {
        format!("{value} B")
    }
}

/// Formats a byte throughput that is already expressed in binary MB/s.
pub fn disk_rate(mb_s: f32) -> String {
    format!("{:.1} MB/s", finite_non_negative(mb_s))
}

/// Formats network throughput given in decimal megabits per second.
pub fn net_rate(mbps: f32) -> String {
    let v = finite_non_negative(mbps);
    if v >= 1000.0 {
        format!("{:.2} Gbps", v / 1000.0)
    } else {
        format!("{v:.1} Mbps")
    }
}

fn finite_non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_use_binary_steps_and_windows_labels() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(1024), "1.00 KB");
        assert_eq!(bytes(1_048_576), "1.00 MB");
        assert_eq!(bytes(1_073_741_824), "1.00 GB");
        assert_eq!(bytes(2_147_483_648), "2.00 GB");
        assert_eq!(bytes(1_099_511_627_776), "1.00 TB");
    }

    #[test]
    fn disk_rates_are_binary_megabytes_per_second() {
        assert_eq!(disk_rate(0.0), "0.0 MB/s");
        assert_eq!(disk_rate(12.34), "12.3 MB/s");
        assert_eq!(disk_rate(-1.0), "0.0 MB/s");
        assert_eq!(disk_rate(f32::NAN), "0.0 MB/s");
        assert_eq!(disk_rate(f32::INFINITY), "0.0 MB/s");
    }

    #[test]
    fn network_rates_are_decimal_and_switch_to_gigabits() {
        assert_eq!(net_rate(999.9), "999.9 Mbps");
        assert_eq!(net_rate(1000.0), "1.00 Gbps");
        assert_eq!(net_rate(7000.0), "7.00 Gbps");
        assert_eq!(net_rate(-3.0), "0.0 Mbps");
        assert_eq!(net_rate(f32::NAN), "0.0 Mbps");
        assert_eq!(net_rate(f32::INFINITY), "0.0 Mbps");
    }
}
