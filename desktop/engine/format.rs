//! Human-readable formatting using consistent decimal SI units (1 KB = 1,000 B).
//! Raw exact byte counts remain intact in structured snapshots and JSON output.

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// Formats an exact byte count with decimal SI labels (`B`, `KB`, `MB`, `GB`, `TB`).
pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1_000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut idx = 0usize;
    while value >= 1_000.0 && idx + 1 < UNITS.len() {
        value /= 1_000.0;
        idx += 1;
    }
    if value >= 100.0 {
        format!("{value:.1} {}", UNITS[idx])
    } else {
        format!("{value:.2} {}", UNITS[idx])
    }
}

/// Formats bytes per second with decimal SI labels.
pub fn format_speed(bps: u64) -> String {
    format!("{}/s", format_bytes(bps))
}

/// Formats a duration in seconds as compact human-readable text.
pub fn format_duration(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    let rem = secs % 60;
    if days > 0 {
        format!("{days}d {hours:02}h")
    } else if hours > 0 {
        format!("{hours}h {mins:02}m {rem:02}s")
    } else if mins > 0 {
        format!("{mins}m {rem:02}s")
    } else {
        format!("{rem}s")
    }
}

/// Formats completion percentage clamped to `0.0%..=100.0%`, or `None` when total is unknown/zero.
pub fn format_percent(downloaded: u64, total: Option<u64>) -> Option<String> {
    let size = total.filter(|&s| s > 0)?;
    let pct = (downloaded as f64 / size as f64 * 100.0).clamp(0.0, 100.0);
    Some(format!("{pct:.1}%"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_si_byte_units_and_speeds() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(999), "999 B");
        assert_eq!(format_bytes(1_000), "1.00 KB");
        assert_eq!(format_bytes(243_683), "243.7 KB");
        assert_eq!(format_bytes(220_400_000), "220.4 MB");
        assert_eq!(format_bytes(1_520_000_000), "1.52 GB");
        assert_eq!(format_bytes(2_500_000_000_000), "2.50 TB");
        assert_eq!(format_speed(0), "0 B/s");
        assert_eq!(format_speed(1_500_000), "1.50 MB/s");
    }

    #[test]
    fn formats_durations_and_percentages() {
        assert_eq!(format_duration(0), "0s");
        assert_eq!(format_duration(42), "42s");
        assert_eq!(format_duration(65), "1m 05s");
        assert_eq!(format_duration(3_723), "1h 02m 03s");
        assert_eq!(format_duration(90_000), "1d 01h");
        assert_eq!(format_percent(0, None), None);
        assert_eq!(format_percent(0, Some(0)), None);
        assert_eq!(format_percent(50, Some(200)).as_deref(), Some("25.0%"));
        assert_eq!(format_percent(250, Some(200)).as_deref(), Some("100.0%"));
    }
}
