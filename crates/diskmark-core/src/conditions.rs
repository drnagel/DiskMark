//! Things that lower results and are worth a warning before a benchmark: Low Power Mode,
//! running on battery, a very busy Mac, and local APFS snapshots on the volume (copy-on-write slows writes).

use std::process::Command;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionKind {
    LowPowerMode,
    Battery,
    /// More work is waiting for the processor than it has cores.
    HighLoad,
    Snapshots,
}

/// One warning. `message` is English; front ends can translate by `kind` (and `count`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub kind: ConditionKind,
    /// Number of snapshots, for [`ConditionKind::Snapshots`].
    pub count: Option<u32>,
    pub message: String,
}

/// Checks the conditions for a benchmark of the volume mounted at `mount_point`.
pub fn check(mount_point: &str) -> Vec<Condition> {
    let mut found = Vec::new();
    if let Some(out) = run("/usr/bin/pmset", &["-g"]) {
        if low_power_mode(&out) {
            found.push(Condition {
                kind: ConditionKind::LowPowerMode,
                count: None,
                message: "Low Power Mode is on, which can lower results.".into(),
            });
        }
    }
    if let Some(out) = run("/usr/bin/pmset", &["-g", "batt"]) {
        if on_battery(&out) {
            found.push(Condition {
                kind: ConditionKind::Battery,
                count: None,
                message: "The Mac is running on battery, which can lower results.".into(),
            });
        }
    }
    if let Some(load) = load_average() {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        if load > cores as f64 {
            found.push(Condition {
                kind: ConditionKind::HighLoad,
                count: None,
                message: format!(
                    "The Mac is very busy (load {load:.0} on {cores} cores), which can lower results."
                ),
            });
        }
    }
    // The startup disk's Data volume is listed by tmutil under "/".
    let target = if mount_point == "/System/Volumes/Data" {
        "/"
    } else {
        mount_point
    };
    if let Some(out) = run("/usr/bin/tmutil", &["listlocalsnapshots", target]) {
        let n = snapshot_count(&out);
        if n > 0 {
            found.push(Condition {
                kind: ConditionKind::Snapshots,
                count: Some(n),
                message: format!(
                    "The volume has {n} local snapshot{}; writes can be slightly slower.",
                    if n == 1 { "" } else { "s" }
                ),
            });
        }
    }
    found
}

fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Load average of the last minute.
fn load_average() -> Option<f64> {
    let mut load = [0.0f64; 1];
    // SAFETY: the buffer holds the one value asked for.
    (unsafe { libc::getloadavg(load.as_mut_ptr(), 1) } == 1).then_some(load[0])
}

/// `pmset -g`: " lowpowermode 1", or on some Macs " powermode 1" (1 = Low Power).
fn low_power_mode(pmset: &str) -> bool {
    pmset.lines().any(|line| {
        let mut parts = line.split_whitespace();
        matches!(
            (parts.next(), parts.next()),
            (Some("lowpowermode" | "powermode"), Some("1"))
        )
    })
}

/// `pmset -g batt`: "Now drawing from 'Battery Power'".
fn on_battery(batt: &str) -> bool {
    batt.lines()
        .next()
        .is_some_and(|l| l.contains("'Battery Power'"))
}

/// `tmutil listlocalsnapshots /`: one "com.apple.TimeMachine.…" line per snapshot.
fn snapshot_count(list: &str) -> u32 {
    list.lines()
        .filter(|l| l.trim_start().starts_with("com.apple."))
        .count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tool_output() {
        assert!(low_power_mode(
            "System-wide power settings:\n lowpowermode         1\n"
        ));
        assert!(low_power_mode(" powermode            1\n"));
        assert!(!low_power_mode(" lowpowermode         0\n powermode 2\n"));
        assert!(on_battery(
            "Now drawing from 'Battery Power'\n -InternalBattery-0"
        ));
        assert!(!on_battery("Now drawing from 'AC Power'\n"));
        assert_eq!(snapshot_count("Snapshots for disk /:\n"), 0);
        assert_eq!(
            snapshot_count(
                "Snapshots for disk /:\ncom.apple.TimeMachine.2026-12-01-101010.local\ncom.apple.TimeMachine.2026-12-02-101010.local\n"
            ),
            2
        );
    }

    #[test]
    fn check_runs() {
        // Whatever the Mac's state, this must not fail or panic.
        let _ = check("/");
    }
}
