//! Benchmark settings.

use serde::{Deserialize, Serialize};

use crate::spec::{Profile, TestSpec};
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
        }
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
        if !self.read && !self.write {
            return Err("nothing to do: both read and write are turned off".into());
        }
        Ok(())
    }

    /// Rough duration estimate in seconds, not counting the test file creation.
    pub fn estimated_secs(&self) -> f64 {
        let directions = u32::from(self.read) + u32::from(self.write);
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
    }
}
