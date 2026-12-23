//! Signs in the results that something disturbed the benchmark.

use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::engine::TestResult;
use crate::spec::{Access, Direction};

/// Other programs' traffic on the drive that is worth a notice, in bytes per second.
const BUSY_BYTES_PER_SECOND: f64 = 20e6;
/// Best run / slowest run from which a test counts as unstable.
const UNSTABLE_RATIO: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    /// Other programs were using the drive during the pauses between tests.
    DriveBusy,
    /// Large sequential blocks were slower than small random ones, which no drive does.
    SlowSequential,
    /// The runs of a test were very different from each other.
    UnstableRuns,
}

/// One notice about finished results. `message` is English; front ends can translate by `kind`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    pub kind: NoticeKind,
    /// Affected tests, "SEQ1M Q8T1 Write".
    pub tests: Vec<String>,
    /// Traffic of other programs in MB/s, for [`NoticeKind::DriveBusy`].
    pub megabytes_per_second: Option<f64>,
    pub message: String,
}

/// Looks for signs of disturbance. `busy` is the highest traffic of other programs seen, in
/// bytes per second.
pub(crate) fn find(results: &[TestResult], busy: Option<f64>) -> Vec<Notice> {
    let mut found = Vec::new();
    if let Some(b) = busy.filter(|&b| b >= BUSY_BYTES_PER_SECOND) {
        let mbps = b / 1e6;
        found.push(Notice {
            kind: NoticeKind::DriveBusy,
            tests: Vec::new(),
            megabytes_per_second: Some(mbps),
            message: format!(
                "other programs were using the drive during the test (up to {mbps:.0} MB/s)"
            ),
        });
    }
    let mut slow = Vec::new();
    let mut unstable = Vec::new();
    for dir in [Direction::Read, Direction::Write, Direction::Mix] {
        for r in results {
            let Some(m) = r.get(dir) else { continue };
            let name = format!("{} {dir}", r.spec);
            if m.slowest_bytes_per_second > 0.0
                && m.bytes_per_second > UNSTABLE_RATIO * m.slowest_bytes_per_second
            {
                unstable.push(name.clone());
            }
            // Only against random tests with no more requests in flight: a deep random test
            // can honestly beat a sequential one with queue depth 1.
            let beaten = r.spec.access == Access::Sequential
                && results.iter().any(|o| {
                    o.spec.access == Access::Random
                        && o.spec.block_size < r.spec.block_size
                        && o.spec.outstanding() <= r.spec.outstanding()
                        && o.get(dir)
                            .is_some_and(|x| x.bytes_per_second > m.bytes_per_second)
                });
            if beaten {
                slow.push(name);
            }
        }
    }
    if !slow.is_empty() {
        found.push(Notice {
            kind: NoticeKind::SlowSequential,
            message: format!(
                "{} slower than small random blocks; something probably held the test back, run it again",
                slow.join(", ")
            ),
            tests: slow,
            megabytes_per_second: None,
        });
    }
    if !unstable.is_empty() {
        found.push(Notice {
            kind: NoticeKind::UnstableRuns,
            message: format!(
                "very different speeds between runs: {}",
                unstable.join(", ")
            ),
            tests: unstable,
            megabytes_per_second: None,
        });
    }
    found
}

/// Bytes read and written on a whole disk (`disk0`) by every program since it was connected.
pub(crate) fn disk_traffic(bsd_name: &str) -> Option<f64> {
    let out = Command::new("/usr/sbin/iostat")
        .args(["-Id", bsd_name])
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    parse_iostat(&String::from_utf8_lossy(&out.stdout))
}

/// `iostat -Id disk0`: a header, then "KB/t xfrs MB" values.
fn parse_iostat(text: &str) -> Option<f64> {
    let values: Vec<f64> = text
        .lines()
        .last()?
        .split_whitespace()
        .map_while(|v| v.parse().ok())
        .collect();
    match values[..] {
        [_, _, mib] => Some(mib * 1_048_576.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Measurement;

    fn m(mbps: f64, slowest: f64) -> Measurement {
        Measurement {
            bytes: 0,
            ops: 0,
            elapsed_secs: 5.0,
            bytes_per_second: mbps * 1e6,
            slowest_bytes_per_second: slowest * 1e6,
            iops: 0.0,
            mean_latency_us: 0.0,
            p50_latency_us: 0.0,
            p99_latency_us: 0.0,
            p999_latency_us: 0.0,
            max_latency_us: 0.0,
        }
    }

    fn results(write: [f64; 4]) -> Vec<TestResult> {
        ["SEQ1M Q8T1", "SEQ1M Q1T1", "RND4K Q32T1", "RND4K Q1T1"]
            .iter()
            .zip(write)
            .map(|(name, w)| {
                let mut r = TestResult::new(name.parse().unwrap());
                r.set(Direction::Write, m(w, w));
                r
            })
            .collect()
    }

    #[test]
    fn held_back_sequential_writes_are_noticed() {
        // The numbers of https://github.com/drnagel/DiskMark/issues/1
        let n = find(&results([19.9, 10.8, 81.6, 20.6]), None);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].kind, NoticeKind::SlowSequential);
        assert_eq!(n[0].tests, ["SEQ1M Q8T1 Write", "SEQ1M Q1T1 Write"]);
    }

    #[test]
    fn normal_results_have_no_notices() {
        assert!(find(&results([2633.8, 1271.8, 78.4, 14.8]), Some(1e6)).is_empty());
        // A deep random test faster than a sequential one with queue depth 1 is fine.
        assert!(find(&results([5000.0, 1000.0, 1500.0, 60.0]), None).is_empty());
        // Older results do not know the slowest run.
        let mut r = results([2633.8, 1271.8, 78.4, 14.8]);
        r[0].set(Direction::Write, m(2633.8, 0.0));
        assert!(find(&r, None).is_empty());
    }

    #[test]
    fn busy_drive_and_unstable_runs() {
        let mut r = results([2633.8, 1271.8, 78.4, 14.8]);
        r[1].set(Direction::Write, m(1271.8, 300.0));
        let n = find(&r, Some(150e6));
        assert_eq!(n[0].kind, NoticeKind::DriveBusy);
        assert!(n[0].message.contains("150 MB/s"));
        assert_eq!(n[1].kind, NoticeKind::UnstableRuns);
        assert_eq!(n[1].tests, ["SEQ1M Q1T1 Write"]);
    }

    #[test]
    fn iostat_output() {
        let text = "              disk0 \n    KB/t xfrs   MB \n   32.77 7172689 229551.66 \n";
        assert_eq!(parse_iostat(text), Some(229551.66 * 1_048_576.0));
        assert_eq!(parse_iostat("iostat: could not record 'disk99'\n"), None);
        assert_eq!(parse_iostat(""), None);
    }
}
