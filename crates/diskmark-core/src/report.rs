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
///   SEQ1M   Q8T1        6823.41        6105.88
/// ```
pub fn grid(result: &BenchmarkResult, unit: Unit) -> String {
    let mut out = String::new();
    let cfg = &result.config;
    let columns: Vec<(Direction, usize)> = cfg
        .directions()
        .into_iter()
        .map(|d| (d, if d == Direction::Read { 15 } else { 16 }))
        .collect();
    let mut header = format!("{:<14}", "");
    for &(dir, width) in &columns {
        header += &format!("{:>width$}", format!("{dir} ({})", unit.label()));
    }
    let _ = writeln!(out, "{}", header.trim_end());
    for r in &result.results {
        let mut line = format!("{:<8}{:<6}", r.spec.short_name(), r.spec.qt());
        for &(dir, width) in &columns {
            let cell = r
                .get(dir)
                .map(|m| unit.format(m))
                .unwrap_or_else(|| "-".into());
            line += &format!("{cell:>width$}");
        }
        let _ = writeln!(out, "{line}");
    }
    out
}

/// Latency table: mean and percentiles of every test, in microseconds.
///
/// ```text
///   Read latency (μs)             mean       p50       p99     p99.9        max
///     RND4K Q1T1                 64.30     61.00     95.00    210.00    1830.00
/// ```
pub fn latency_table(result: &BenchmarkResult) -> String {
    let mut out = String::new();
    for dir in result.config.directions() {
        let title = if dir == Direction::Mix {
            format!("Mix {} latency (μs)", result.config.mix_label())
        } else {
            format!("{dir} latency (μs)")
        };
        let _ = writeln!(
            out,
            "{title:<28}{:>10}{:>10}{:>10}{:>10}{:>11}",
            "mean", "p50", "p99", "p99.9", "max"
        );
        for r in &result.results {
            let Some(m) = r.get(dir) else { continue };
            let _ = writeln!(
                out,
                "  {:<26}{:>10.2}{:>10.2}{:>10.2}{:>10.2}{:>11.2}",
                r.spec.to_string(),
                m.mean_latency_us,
                m.p50_latency_us,
                m.p99_latency_us,
                m.p999_latency_us,
                m.max_latency_us
            );
        }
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

    for dir in cfg.directions() {
        let _ = writeln!(out);
        if dir == Direction::Mix {
            let _ = writeln!(
                out,
                "[Mix] Read {}%/Write {}%",
                cfg.mix_read_percent,
                100 - cfg.mix_read_percent
            );
        } else {
            let _ = writeln!(out, "[{dir}]");
        }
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
    if let Some(d) = &result.drive {
        let _ = writeln!(out, "  Drive: {}", d.drive.summary());
        let temps = match (d.drive.temperature_celsius, d.max_temperature_celsius) {
            (Some(a), Some(b)) if b > a => Some(format!("{a} °C at start, up to {b} °C")),
            (Some(a), _) => Some(format!("{a} °C")),
            _ => None,
        };
        if let Some(t) = temps {
            let _ = writeln!(out, "   Temp: {t}");
        }
        if d.throttled() {
            let _ = writeln!(
                out,
                "   Note: the drive slowed down to cool off {} time(s) during the test ({} s)",
                d.throttle_events, d.throttle_seconds
            );
        }
    }
    for n in &result.notices {
        let _ = writeln!(out, "   Note: {}", n.message);
    }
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
            slowest_bytes_per_second: mbps * 1e6,
            iops,
            mean_latency_us: lat,
            p50_latency_us: lat * 0.9,
            p99_latency_us: lat * 3.0,
            p999_latency_us: lat * 6.0,
            max_latency_us: lat * 20.0,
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
                mix: None,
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
            drive: None,
            notices: Vec::new(),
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
        assert_eq!(lines[1], "SEQ1M   Q8T1          6823.41           41.03");
        assert_eq!(lines.len(), 5);
        assert!(grid(&sample(), Unit::Iops).contains("10017.0"));
    }

    #[test]
    fn mix_column_and_section() {
        let mut r = sample();
        r.config.mix = true;
        for t in &mut r.results {
            t.mix = Some(m(500.0, 4000.0, 250.0));
        }
        let g = grid(&r, Unit::MBps);
        assert!(g.lines().next().unwrap().ends_with("Mix (MB/s)"));
        assert!(g.lines().nth(1).unwrap().ends_with("500.00"));
        let text = text_report(&r);
        assert!(text.contains("[Mix] Read 70%/Write 30%"));
        let lat = latency_table(&r);
        assert!(lat.contains("Mix R70%/W30% latency"));
        assert!(lat.contains("  RND4K Q1T1"));
    }

    #[test]
    fn drive_lines() {
        use crate::drive::{DriveInfo, DriveReport};
        let mut r = sample();
        let d = DriveInfo {
            bsd_name: "disk0".into(),
            model: "TEST SSD".into(),
            interface: "Apple Fabric".into(),
            internal: Some(true),
            solid_state: Some(true),
            health: "Good".into(),
            life_percent: Some(99),
            temperature_celsius: Some(38),
            warning_temperature_celsius: None,
            throttle_events: Some(0),
            throttle_seconds: Some(0),
        };
        let mut rep = DriveReport::new(d);
        rep.max_temperature_celsius = Some(46);
        rep.throttle_events = 1;
        rep.throttle_seconds = 3;
        r.drive = Some(rep);
        let text = text_report(&r);
        assert!(text.contains("  Drive: TEST SSD (Apple Fabric)"));
        assert!(text.contains("   Temp: 38 °C at start, up to 46 °C"));
        assert!(text.contains("cool off 1 time(s)"));
    }
}
