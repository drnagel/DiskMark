//! Size parsing and formatting. All sizes are binary (1 KiB = 1024 bytes), as in
//! CrystalDiskMark; speeds are decimal (1 MB/s = 1,000,000 bytes/s).

pub const KIB: u64 = 1024;
pub const MIB: u64 = 1024 * KIB;
pub const GIB: u64 = 1024 * MIB;

/// Parses sizes such as `1GiB`, `1G`, `512MiB`, `512m`, `64k` or `4096`.
///
/// `MB`/`GB` are accepted as aliases of `MiB`/`GiB`, because test sizes are always binary.
pub fn parse_size(input: &str) -> Option<u64> {
    let s = input.trim().to_ascii_lowercase().replace(' ', "");
    let split = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(s.len());
    let (number, unit) = s.split_at(split);
    let value: f64 = number.parse().ok()?;
    let multiplier = match unit {
        "" | "b" => 1,
        "k" | "ki" | "kib" | "kb" => KIB,
        "m" | "mi" | "mib" | "mb" => MIB,
        "g" | "gi" | "gib" | "gb" => GIB,
        _ => return None,
    };
    let bytes = value * multiplier as f64;
    if !bytes.is_finite() || bytes < 0.0 || bytes > u64::MAX as f64 {
        return None;
    }
    Some(bytes.round() as u64)
}

/// `1 GiB`, `512 MiB`, `1.5 GiB`, `4 KiB`.
pub fn format_size_binary(bytes: u64) -> String {
    let (value, unit) = scale_binary(bytes);
    if (value - value.round()).abs() < 0.005 {
        format!("{} {unit}", value.round() as u64)
    } else {
        format!("{value:.1} {unit}")
    }
}

/// Block size label used in test names: `1MiB`, `4KiB`, `128KiB` (no space).
pub fn format_block(bytes: u64) -> String {
    format_size_binary(bytes).replace(' ', "")
}

fn scale_binary(bytes: u64) -> (f64, &'static str) {
    let b = bytes as f64;
    if bytes >= GIB {
        (b / GIB as f64, "GiB")
    } else if bytes >= MIB {
        (b / MIB as f64, "MiB")
    } else if bytes >= KIB {
        (b / KIB as f64, "KiB")
    } else {
        (b, "B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sizes() {
        assert_eq!(parse_size("1GiB"), Some(GIB));
        assert_eq!(parse_size("1g"), Some(GIB));
        assert_eq!(parse_size("1 GB"), Some(GIB));
        assert_eq!(parse_size("512MiB"), Some(512 * MIB));
        assert_eq!(parse_size("16m"), Some(16 * MIB));
        assert_eq!(parse_size("4k"), Some(4 * KIB));
        assert_eq!(parse_size("0.5G"), Some(512 * MIB));
        assert_eq!(parse_size("4096"), Some(4096));
        assert_eq!(parse_size("1TB"), None);
        assert_eq!(parse_size("abc"), None);
        assert_eq!(parse_size(""), None);
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(format_size_binary(GIB), "1 GiB");
        assert_eq!(format_size_binary(64 * GIB), "64 GiB");
        assert_eq!(format_size_binary(512 * MIB), "512 MiB");
        assert_eq!(format_size_binary(GIB + GIB / 2), "1.5 GiB");
        assert_eq!(format_block(MIB), "1MiB");
        assert_eq!(format_block(4 * KIB), "4KiB");
        assert_eq!(format_block(128 * KIB), "128KiB");
    }
}
