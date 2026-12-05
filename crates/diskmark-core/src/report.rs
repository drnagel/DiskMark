//! Text output: the CrystalDiskMark-style shareable report and the results grid.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::config::DataPattern;
use crate::engine::{BenchmarkResult, Measurement};
use crate::spec::{Access, Direction};
use crate::sysinfo;
use crate::units::{format_size_binary, GIB};
use crate::volume::VolumeInfo;

const RULE: &str = "------------------------------------------------------------------------------";

/// Unit shown in the results grid (CrystalDiskMark's unit menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    /// MB/s (1 MB = 1,000,000 bytes).
    MBps,
    /// GB/s (1 GB = 1,000,000,000 bytes).
    GBps,
    /// Requests per second.
    Iops,
    /// Mean latency in microseconds.
    Micros,
}

impl Unit {
    pub fn label(self) -> &'static str {
        match self {
            Unit::MBps => "MB/s",
            Unit::GBps => "GB/s",
            Unit::Iops => "IOPS",
            Unit::Micros => "μs",
        }
    }

    pub fn value(self, m: &Measurement) -> f64 {
        match self {
            Unit::MBps => m.bytes_per_second / 1e6,
            Unit::GBps => m.bytes_per_second / 1e9,
            Unit::Iops => m.iops,
            Unit::Micros => m.mean_latency_us,
        }
    }

    /// Formats a value the way the CrystalDiskMark window does: about 6 significant digits.
    pub fn format(self, m: &Measurement) -> String {
        let v = self.value(m);
        match self {
            Unit::GBps => format!("{v:.3}"),
            _ if v >= 100_000.0 => format!("{v:.0}"),
            _ if v >= 10_000.0 => format!("{v:.1}"),
            _ => format!("{v:.2}"),
        }
    }
}

/// "Samsung 2TB: 24% (430/1862GiB)", like CrystalDiskMark's drive list.
pub fn volume_summary(v: &VolumeInfo) -> String {
    let gib = |b: u64| (b as f64 / GIB as f64).round() as u64;
    format!(
        "{}: {}% ({}/{}GiB)",
        v.name,
        v.used_percent(),
        gib(v.used_bytes()),
        gib(v.total_bytes)
    )
}

/// The results grid, as in the application window:
///
/// ```text
///                   Read (MB/s)   Write (MB/s)
///   SEQ1M  Q8T1         6823.41        6105.88
/// ```
pub fn grid(result: &BenchmarkResult, unit: Unit) -> String {
    let mut out = String::new();
    let cfg = &result.config;
    let mut header = format!("{:<14}", "");
    if cfg.read {
        header += &format!("{:>15}", format!("Read ({})", unit.label()));
    }
    if cfg.write {
        header += &format!("{:>16}", format!("Write ({})", unit.label()));
    }
    let _ = writeln!(out, "{}", header.trim_end());
    for r in &result.results {
        let mut line = format!("{:<7}{:<7}", r.spec.short_name(), r.spec.qt());
        for (enabled, dir, width) in [
            (cfg.read, Direction::Read, 15),
            (cfg.write, Direction::Write, 16),
        ] {
            if enabled {
                let cell = r
                    .get(dir)
                    .map(|m| unit.format(m))
                    .unwrap_or_else(|| "-".into());
                line += &format!("{cell:>width$}");
            }
        }
        let _ = writeln!(out, "{line}");
    }
    out
}

/// The full plain-text report, laid out like CrystalDiskMark's "Copy" text so results can be
/// pasted in forums and compared.
pub fn text_report(result: &BenchmarkResult) -> String {
    let mut out = String::new();
    let cfg = &result.config;
    let _ = writeln!(out, "{RULE}");
    let _ = writeln!(
        out,
        "DiskMark {} - disk benchmark for macOS",
        env!("CARGO_PKG_VERSION")
    );
    let _ = writeln!(out, "{RULE}");
    let _ = writeln!(out, "* MB/s = 1,000,000 bytes/s");
    let _ = writeln!(out, "* KB = 1000 bytes, KiB = 1024 bytes");

    for (enabled, dir) in [(cfg.read, Direction::Read), (cfg.write, Direction::Write)] {
        if !enabled {
            continue;
        }
        let _ = writeln!(out);
        let _ = writeln!(out, "[{dir}]");
        for r in &result.results {
            let Some(m) = r.get(dir) else { continue };
            let kind = match r.spec.access {
                Access::Sequential => "SEQ",
                Access::Random => "RND",
            };
            let _ = writeln!(
                out,
                "  {kind}{:>8} (Q={:>3}, T={:>2}): {:>9.3} MB/s [{:>9.1} IOPS] <{:>9.2} us>",
                r.spec.block_label(),
                r.spec.queue_depth,
                r.spec.threads,
                m.megabytes_per_second(),
                m.iops,
                m.mean_latency_us
            );
        }
    }

    let data = match cfg.data {
        DataPattern::Random => "Random",
        DataPattern::Zeros => "All 0x00",
    };
    let _ = writeln!(out);
    let _ = writeln!(out, "Profile: {}", cfg.profile_name());
    let _ = writeln!(
        out,
        "   Test: {} (x{}) [{}]",
        format_size_binary(cfg.file_size()),
        cfg.runs,
        volume_summary(&result.volume)
    );
    let _ = writeln!(
        out,
        " Volume: {} ({}, {})",
        result.volume.mount_point, result.volume.fs_type, result.volume.device
    );
    let _ = writeln!(out, "   Data: {data}");
    let _ = writeln!(
        out,
        "   Time: Measure {} sec / Interval {} sec",
        trim_float(cfg.measure_secs),
        trim_float(cfg.interval_secs)
    );
    let _ = writeln!(
        out,
        "   Date: {}",
        sysinfo::local_datetime(result.started_unix)
    );
    let model = sysinfo::model()
        .map(|m| format!(" / {m}"))
        .unwrap_or_default();
    let _ = writeln!(
        out,
        "     OS: {} / {}{model}",
        sysinfo::os_version(),
        sysinfo::cpu_name()
    );
    out
}

fn trim_float(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BenchmarkConfig;
    use crate::engine::TestResult;
    use crate::spec::Profile;

    fn m(mbps: f64, iops: f64, lat: f64) -> Measurement {
        Measurement {
            bytes: 0,
            ops: 0,
            elapsed_secs: 5.0,
            bytes_per_second: mbps * 1e6,
            iops,
            mean_latency_us: lat,
        }
    }

    fn sample() -> BenchmarkResult {
        let config = BenchmarkConfig::new(Profile::Default, false);
        let results = config
            .tests
            .iter()
            .map(|&spec| TestResult {
                spec,
                read: Some(m(6823.41, 6507.3, 1228.56)),
                write: Some(m(41.03, 10017.0, 99.5)),
            })
            .collect();
        BenchmarkResult {
            config,
            volume: VolumeInfo {
                name: "Samsung 2TB".into(),
                mount_point: "/Volumes/Samsung 2TB".into(),
                device: "/dev/disk7s1".into(),
                fs_type: "apfs".into(),
                total_bytes: 2000 * GIB,
                free_bytes: 1500 * GIB,
            },
            results,
            started_unix: 0,
            duration_secs: 240.0,
        }
    }

    #[test]
    fn report_lines_match_crystaldiskmark_layout() {
        let text = text_report(&sample());
        assert!(text.contains(
            "  SEQ    1MiB (Q=  8, T= 1):  6823.410 MB/s [   6507.3 IOPS] <  1228.56 us>"
        ));
        assert!(text.contains("  RND    4KiB (Q= 32, T= 1):"));
        assert!(text.contains("   Test: 1 GiB (x5) [Samsung 2TB: 25% (500/2000GiB)]"));
        assert!(text.contains("Profile: Default"));
        assert!(text.contains("   Time: Measure 5 sec / Interval 5 sec"));
    }

    #[test]
    fn grid_layout() {
        let g = grid(&sample(), Unit::MBps);
        let lines: Vec<&str> = g.lines().collect();
        assert_eq!(lines[0], "                  Read (MB/s)    Write (MB/s)");
        assert_eq!(lines[1], "SEQ1M  Q8T1           6823.41           41.03");
        assert_eq!(lines.len(), 5);
        assert!(grid(&sample(), Unit::Iops).contains("10017.0"));
    }
}
