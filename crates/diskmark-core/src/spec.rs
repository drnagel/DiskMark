//! Test definitions (`SEQ1M Q8T1`, `RND4K Q32T1`, ...) and the CrystalDiskMark-style profiles.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::units::{format_block, KIB, MIB};

/// Sequential or random access.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Sequential,
    Random,
}

/// Read, write, or a mix of both (CrystalDiskMark's "Mix" column).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Read,
    Write,
    /// Reads and writes interleaved at random, in the ratio set by
    /// [`BenchmarkConfig::mix_read_percent`](crate::BenchmarkConfig::mix_read_percent).
    Mix,
}

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Direction::Read => "Read",
            Direction::Write => "Write",
            Direction::Mix => "Mix",
        })
    }
}

/// Upper limits that keep a single test reasonable.
pub const MAX_BLOCK_SIZE: u64 = 64 * MIB;
pub const MAX_QUEUE_DEPTH: u32 = 512;
pub const MAX_THREADS: u32 = 64;
/// Maximum number of requests in flight (queue depth × threads), i.e. worker threads.
pub const MAX_OUTSTANDING: u32 = 1024;

/// One benchmark test: access pattern, block size, queue depth and thread count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TestSpec {
    pub access: Access,
    pub block_size: u64,
    pub queue_depth: u32,
    pub threads: u32,
}

impl TestSpec {
    pub const fn seq(block_size: u64, queue_depth: u32, threads: u32) -> Self {
        TestSpec {
            access: Access::Sequential,
            block_size,
            queue_depth,
            threads,
        }
    }

    pub const fn rnd(block_size: u64, queue_depth: u32, threads: u32) -> Self {
        TestSpec {
            access: Access::Random,
            block_size,
            queue_depth,
            threads,
        }
    }

    /// Requests in flight at the same time (queue depth × threads).
    pub fn outstanding(&self) -> u32 {
        self.queue_depth * self.threads
    }

    /// `SEQ1M`, `RND4K`, `SEQ128K` — the name shown on CrystalDiskMark's buttons.
    pub fn short_name(&self) -> String {
        let prefix = match self.access {
            Access::Sequential => "SEQ",
            Access::Random => "RND",
        };
        let size = if self.block_size % MIB == 0 {
            format!("{}M", self.block_size / MIB)
        } else if self.block_size % KIB == 0 {
            format!("{}K", self.block_size / KIB)
        } else {
            format!("{}B", self.block_size)
        };
        format!("{prefix}{size}")
    }

    /// `Q8T1`.
    pub fn qt(&self) -> String {
        format!("Q{}T{}", self.queue_depth, self.threads)
    }

    /// Block size label: `1MiB`, `4KiB`.
    pub fn block_label(&self) -> String {
        format_block(self.block_size)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.block_size == 0 || self.block_size % (4 * KIB) != 0 {
            return Err(format!(
                "{self}: the block size must be a multiple of 4 KiB"
            ));
        }
        if self.block_size > MAX_BLOCK_SIZE {
            return Err(format!("{self}: the block size can be at most 64 MiB"));
        }
        if !(1..=MAX_QUEUE_DEPTH).contains(&self.queue_depth) {
            return Err(format!(
                "{self}: the queue depth must be 1 to {MAX_QUEUE_DEPTH}"
            ));
        }
        if !(1..=MAX_THREADS).contains(&self.threads) {
            return Err(format!(
                "{self}: the thread count must be 1 to {MAX_THREADS}"
            ));
        }
        if self.outstanding() > MAX_OUTSTANDING {
            return Err(format!(
                "{self}: queue depth × threads can be at most {MAX_OUTSTANDING}"
            ));
        }
        Ok(())
    }
}

impl fmt::Display for TestSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.short_name(), self.qt())
    }
}

impl FromStr for TestSpec {
    type Err = String;

    /// Accepts `SEQ1M Q8T1`, `seq1m-q8t1`, `RND4K_Q32T16`, `seq128kq32t1`.
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let bad =
            || format!("'{input}' is not a test name; use for example SEQ1M-Q8T1 or RND4K-Q32T1");
        let s: String = input
            .chars()
            .filter(|c| !matches!(c, ' ' | '-' | '_'))
            .collect::<String>()
            .to_ascii_uppercase();

        let (access, rest) = if let Some(r) = s.strip_prefix("SEQ") {
            (Access::Sequential, r)
        } else if let Some(r) = s.strip_prefix("RND") {
            (Access::Random, r)
        } else {
            return Err(bad());
        };

        let q_pos = rest.find('Q').ok_or_else(bad)?;
        let (size, qt) = rest.split_at(q_pos);
        let block_size = parse_block(size).ok_or_else(bad)?;

        let qt = &qt[1..];
        let t_pos = qt.find('T').ok_or_else(bad)?;
        let queue_depth: u32 = qt[..t_pos].parse().map_err(|_| bad())?;
        let threads: u32 = qt[t_pos + 1..].parse().map_err(|_| bad())?;

        let spec = TestSpec {
            access,
            block_size,
            queue_depth,
            threads,
        };
        spec.validate()?;
        Ok(spec)
    }
}

fn parse_block(s: &str) -> Option<u64> {
    let s = s
        .strip_suffix("IB")
        .or_else(|| s.strip_suffix('B'))
        .unwrap_or(s);
    let (num, mult) = match s.strip_suffix('K') {
        Some(n) => (n, KIB),
        None => (s.strip_suffix('M')?, MIB),
    };
    num.parse::<u64>().ok().map(|n| n * mult)
}

/// Test sets, as in CrystalDiskMark's Settings → Profile menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    /// The four standard tests.
    Default,
    /// Only the tests that show the drive's maximum speed.
    Peak,
    /// Only low queue depth tests, closer to everyday use.
    RealWorld,
}

impl Profile {
    /// The tests of this profile. `nvme` selects the "NVMe SSD" variant, which uses higher
    /// queue depths and thread counts that only fast SSDs can take advantage of.
    pub fn tests(self, nvme: bool) -> Vec<TestSpec> {
        let m = MIB;
        let k4 = 4 * KIB;
        match (self, nvme) {
            (Profile::Default, false) => vec![
                TestSpec::seq(m, 8, 1),
                TestSpec::seq(m, 1, 1),
                TestSpec::rnd(k4, 32, 1),
                TestSpec::rnd(k4, 1, 1),
            ],
            (Profile::Default, true) => vec![
                TestSpec::seq(m, 8, 1),
                TestSpec::seq(128 * KIB, 32, 1),
                TestSpec::rnd(k4, 32, 16),
                TestSpec::rnd(k4, 1, 1),
            ],
            (Profile::Peak, false) => vec![TestSpec::seq(m, 8, 1), TestSpec::rnd(k4, 32, 1)],
            (Profile::Peak, true) => vec![TestSpec::seq(m, 8, 1), TestSpec::rnd(k4, 32, 16)],
            (Profile::RealWorld, _) => vec![TestSpec::seq(m, 1, 1), TestSpec::rnd(k4, 1, 1)],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Profile::Default => "Default",
            Profile::Peak => "Peak Performance",
            Profile::RealWorld => "Real World Performance",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_test_names() {
        assert_eq!("SEQ1M Q8T1".parse(), Ok(TestSpec::seq(MIB, 8, 1)));
        assert_eq!("seq1m-q1t1".parse(), Ok(TestSpec::seq(MIB, 1, 1)));
        assert_eq!("RND4K_Q32T16".parse(), Ok(TestSpec::rnd(4 * KIB, 32, 16)));
        assert_eq!("seq128kq32t1".parse(), Ok(TestSpec::seq(128 * KIB, 32, 1)));
        assert_eq!("RND4KiB Q1T1".parse(), Ok(TestSpec::rnd(4 * KIB, 1, 1)));
        assert!("SEQ1M".parse::<TestSpec>().is_err());
        assert!("RND1K Q1T1".parse::<TestSpec>().is_err());
        assert!("RND4K Q0T1".parse::<TestSpec>().is_err());
        assert!("RND4K Q512T64".parse::<TestSpec>().is_err());
        assert!("XYZ4K Q1T1".parse::<TestSpec>().is_err());
    }

    #[test]
    fn names_round_trip() {
        for nvme in [false, true] {
            for p in [Profile::Default, Profile::Peak, Profile::RealWorld] {
                for t in p.tests(nvme) {
                    assert_eq!(t.to_string().parse::<TestSpec>(), Ok(t));
                    assert!(t.validate().is_ok());
                }
            }
        }
        assert_eq!(TestSpec::seq(MIB, 8, 1).to_string(), "SEQ1M Q8T1");
        assert_eq!(TestSpec::rnd(4 * KIB, 32, 16).to_string(), "RND4K Q32T16");
    }
}
