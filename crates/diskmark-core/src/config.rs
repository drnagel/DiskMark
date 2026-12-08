//! Benchmark settings.

use serde::{Deserialize, Serialize};

use crate::spec::{Direction, Profile, TestSpec};
use crate::units::{GIB, MIB};

/// What the test file and write buffers are filled with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DataPattern {
    /// Random bytes (default). Drives that compress data cannot cheat with it.
    Random,
    /// All zeros (CrystalDiskMark's "All 0x00"). Shows the effect of compression.
    Zeros,
}

pub const MIN_TEST_SIZE: u64 = 16 * MIB;
pub const MAX_TEST_SIZE: u64 = 64 * GIB;
pub const MAX_RUNS: u32 = 9;
/// CrystalDiskMark's default mix: 70 % reads, 30 % writes.
pub const DEFAULT_MIX_READ_PERCENT: u8 = 70;

fn default_mix_read_percent() -> u8 {
    DEFAULT_MIX_READ_PERCENT
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkConfig {
    /// Profile the tests come from, or `None` for a custom test list.
    pub profile: Option<Profile>,
    /// Whether the NVMe SSD variant of the profile is used.
    pub nvme: bool,
    /// Tests, in the order they run.
    pub tests: Vec<TestSpec>,
    /// Size of the test file in bytes (rounded down to a whole MiB).
    pub test_size: u64,
    /// Runs per test; the best one is kept.
    pub runs: u32,
    /// Duration of each run, in seconds.
    pub measure_secs: f64,
    /// Pause before each test, in seconds, so the drive can cool down and flush its cache.
    pub interval_secs: f64,
    pub data: DataPattern,
    pub read: bool,
    pub write: bool,
    /// Also run every test with reads and writes mixed (after the reads and the writes).
    #[serde(default)]
    pub mix: bool,
    /// Share of reads in the mix test, in percent (1–99).
    #[serde(default = "default_mix_read_percent")]
    pub mix_read_percent: u8,
    /// Read the drive's model and temperature (through DiskInfo's engine) before the
    /// benchmark and between tests, to report heating and thermal throttling.
    #[serde(default = "default_true")]
    pub monitor_drive: bool,
}

impl BenchmarkConfig {
    /// CrystalDiskMark's defaults: 1 GiB, 5 runs, 5 s per run, 5 s pause, random data.
    pub fn new(profile: Profile, nvme: bool) -> Self {
        BenchmarkConfig {
            profile: Some(profile),
            nvme,
            tests: profile.tests(nvme),
            test_size: GIB,
            runs: 5,
            measure_secs: 5.0,
            interval_secs: 5.0,
            data: DataPattern::Random,
            read: true,
            write: true,
            mix: false,
            mix_read_percent: DEFAULT_MIX_READ_PERCENT,
            monitor_drive: true,
        }
    }

    /// "R70%/W30%", the label of the mix column.
    pub fn mix_label(&self) -> String {
        format!(
            "R{}%/W{}%",
            self.mix_read_percent,
            100 - self.mix_read_percent
        )
    }

    /// Directions to run, in order.
    pub fn directions(&self) -> Vec<Direction> {
        let mut d = Vec::new();
        if self.read {
            d.push(Direction::Read);
        }
        if self.write {
            d.push(Direction::Write);
        }
        if self.mix {
            d.push(Direction::Mix);
        }
        d
    }

    /// Profile name for reports ("Custom" for a hand-picked test list).
    pub fn profile_name(&self) -> String {
        match self.profile {
            Some(p) if self.nvme => format!("{} [NVMe SSD]", p.name()),
            Some(p) => p.name().to_string(),
            None => "Custom".to_string(),
        }
    }

    /// Test file size actually used (rounded down to a whole MiB).
    pub fn file_size(&self) -> u64 {
        self.test_size / MIB * MIB
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.tests.is_empty() {
            return Err("there are no tests to run".into());
        }
        for t in &self.tests {
            t.validate()?;
        }
        if !(MIN_TEST_SIZE..=MAX_TEST_SIZE).contains(&self.file_size()) {
            return Err("the test size must be between 16 MiB and 64 GiB".into());
        }
        if let Some(t) = self.tests.iter().find(|t| t.block_size > self.file_size()) {
            return Err(format!("{t}: the block size is larger than the test size"));
        }
        if !(1..=MAX_RUNS).contains(&self.runs) {
            return Err(format!("the number of runs must be 1 to {MAX_RUNS}"));
        }
        if !(self.measure_secs > 0.0 && self.measure_secs <= 600.0) {
            return Err("the measure time must be more than 0 and at most 600 seconds".into());
        }
        if !(self.interval_secs >= 0.0 && self.interval_secs <= 600.0) {
            return Err("the interval must be 0 to 600 seconds".into());
        }
        if !self.read && !self.write && !self.mix {
            return Err("nothing to do: read, write and mix are all turned off".into());
        }
        if self.mix && !(1..=99).contains(&self.mix_read_percent) {
            return Err("the share of reads in the mix must be 1 to 99 %".into());
        }
        Ok(())
    }

    /// Rough duration estimate in seconds, not counting the test file creation.
    pub fn estimated_secs(&self) -> f64 {
        let directions = self.directions().len() as u32;
        let blocks = (self.tests.len() as u32 * directions) as f64;
        blocks * (self.runs as f64 * self.measure_secs + self.interval_secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let c = BenchmarkConfig::new(Profile::Default, false);
        assert!(c.validate().is_ok());
        assert_eq!(c.estimated_secs(), 8.0 * (5.0 * 5.0 + 5.0));
        assert_eq!(c.profile_name(), "Default");
    }

    #[test]
    fn rejects_bad_settings() {
        let mut c = BenchmarkConfig::new(Profile::Default, false);
        c.runs = 10;
        assert!(c.validate().is_err());
        let mut c = BenchmarkConfig::new(Profile::Default, false);
        c.test_size = 8 * MIB;
        assert!(c.validate().is_err());
        let mut c = BenchmarkConfig::new(Profile::Default, false);
        c.read = false;
        c.write = false;
        assert!(c.validate().is_err());
        let mut c = BenchmarkConfig::new(Profile::Default, false);
        c.mix = true;
        c.mix_read_percent = 100;
        assert!(c.validate().is_err());
    }

    #[test]
    fn mix_settings() {
        let mut c = BenchmarkConfig::new(Profile::Default, false);
        c.mix = true;
        assert!(c.validate().is_ok());
        assert_eq!(c.mix_label(), "R70%/W30%");
        assert_eq!(
            c.directions(),
            [Direction::Read, Direction::Write, Direction::Mix]
        );
        assert_eq!(c.estimated_secs(), 12.0 * (5.0 * 5.0 + 5.0));
    }

    #[test]
    fn old_json_without_mix_still_loads() {
        let mut v = serde_json::to_value(BenchmarkConfig::new(Profile::Peak, false)).unwrap();
        let o = v.as_object_mut().unwrap();
        o.remove("mix");
        o.remove("mix_read_percent");
        o.remove("monitor_drive");
        let c: BenchmarkConfig = serde_json::from_value(v).unwrap();
        assert!(!c.mix && c.monitor_drive && c.mix_read_percent == 70);
    }
}
