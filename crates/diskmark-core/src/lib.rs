//! Disk benchmark engine for macOS, used by DiskMark.
//!
//! The engine measures the sequential and random read/write speed of a volume the same way
//! CrystalDiskMark does on Windows: it creates a test file, then runs each test (for example
//! `SEQ1M Q8T1` or `RND4K Q32T1`) for a fixed time, several times, and keeps the best run.
//!
//! macOS has no `O_DIRECT`, so the page cache is bypassed with `F_NOCACHE` and read-ahead is
//! turned off with `F_RDAHEAD`. A queue depth of N is emulated with N threads doing
//! synchronous `pread`/`pwrite`, because macOS has neither io_uring nor IOCP, and POSIX AIO
//! is limited to a few requests per process.
//!
//! ```no_run
//! use std::sync::atomic::AtomicBool;
//! use diskmark_core::{run, BenchmarkConfig, Profile};
//!
//! let config = BenchmarkConfig::new(Profile::Default, false);
//! let cancel = AtomicBool::new(false);
//! let result = run(&config, std::path::Path::new("/tmp"), &cancel, &mut |_event| {}).unwrap();
//! println!("{}", diskmark_core::report::text_report(&result));
//! ```

#[cfg(not(target_os = "macos"))]
compile_error!("diskmark-core only supports macOS");

mod buffer;
pub mod conditions;
pub mod config;
pub mod drive;
pub mod engine;
mod error;
mod latency;
pub mod notices;
mod priority;
pub mod report;
pub mod spec;
pub mod sysinfo;
mod testfile;
pub mod units;
pub mod volume;

pub use conditions::{Condition, ConditionKind};
pub use config::{BenchmarkConfig, DataPattern};
pub use drive::{DriveInfo, DriveReport};
pub use engine::{run, BenchmarkResult, Event, Measurement, TestResult};
pub use error::Error;
pub use notices::{Notice, NoticeKind};
pub use report::Unit;
pub use spec::{Access, Direction, Profile, TestSpec};
pub use volume::{list_volumes, TestableVolume, VolumeInfo};
