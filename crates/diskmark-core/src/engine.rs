//! The benchmark runner.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::buffer::{AlignedBuf, Rng};
use crate::config::{BenchmarkConfig, DataPattern};
use crate::error::Error;
use crate::spec::{Access, Direction, TestSpec};
use crate::testfile::TestFile;
use crate::units::MIB;
use crate::volume::{volume_info, VolumeInfo};

/// Free space kept on top of the test file, so the volume is never filled completely.
const SPACE_MARGIN: u64 = 64 * MIB;
/// Stack size of I/O worker threads (up to 1024 of them; they need very little stack).
const WORKER_STACK: usize = 128 * 1024;

/// Result of one run (or the best run) of a test in one direction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    pub bytes: u64,
    pub ops: u64,
    pub elapsed_secs: f64,
    pub bytes_per_second: f64,
    pub iops: f64,
    /// Mean time per request, in microseconds.
    pub mean_latency_us: f64,
}

impl Measurement {
    fn new(bytes: u64, ops: u64, elapsed: Duration, latency_ns: u128) -> Self {
        let secs = elapsed.as_secs_f64().max(1e-9);
        Measurement {
            bytes,
            ops,
            elapsed_secs: secs,
            bytes_per_second: bytes as f64 / secs,
            iops: ops as f64 / secs,
            mean_latency_us: if ops == 0 {
                0.0
            } else {
                latency_ns as f64 / ops as f64 / 1000.0
            },
        }
    }

    /// MB/s (1 MB = 1,000,000 bytes), CrystalDiskMark's main unit.
    pub fn megabytes_per_second(&self) -> f64 {
        self.bytes_per_second / 1e6
    }
}

/// Results of one test in both directions (a row of CrystalDiskMark's window).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestResult {
    pub spec: TestSpec,
    pub read: Option<Measurement>,
    pub write: Option<Measurement>,
}

impl TestResult {
    pub fn get(&self, direction: Direction) -> Option<&Measurement> {
        match direction {
            Direction::Read => self.read.as_ref(),
            Direction::Write => self.write.as_ref(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkResult {
    pub config: BenchmarkConfig,
    pub volume: VolumeInfo,
    pub results: Vec<TestResult>,
    /// Start time, seconds since 1970.
    pub started_unix: u64,
    pub duration_secs: f64,
}

/// Progress reported while the benchmark runs. Serializes as `{"type": "preparing", ...}`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// Creating the test file.
    Preparing { written: u64, total: u64 },
    /// Pausing before a test.
    Waiting { seconds: f64 },
    /// A test starts (index into `config.tests`).
    TestStarted { test: usize, direction: Direction },
    /// A run finished (`run` counts from 1).
    RunCompleted {
        test: usize,
        direction: Direction,
        run: u32,
        measurement: Measurement,
    },
    /// All runs of a test finished; `best` is the run that is kept.
    TestCompleted {
        test: usize,
        direction: Direction,
        best: Measurement,
    },
}

/// Runs the benchmark in `target_dir` (any writable folder on the volume to test).
///
/// Reads run first for every test, then writes, as in CrystalDiskMark 8. Setting `cancel`
/// stops the benchmark within moments; the test file is always deleted.
pub fn run(
    config: &BenchmarkConfig,
    target_dir: &Path,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(Event),
) -> Result<BenchmarkResult, Error> {
    config.validate().map_err(Error::InvalidConfig)?;
    if !fs::metadata(target_dir)
        .map(|m| m.is_dir())
        .unwrap_or(false)
    {
        return Err(Error::InvalidTarget(target_dir.to_path_buf()));
    }
    let volume = volume_info(target_dir)?;
    let file_len = config.file_size();
    let needed = file_len + SPACE_MARGIN;
    if volume.free_bytes < needed {
        return Err(Error::InsufficientSpace {
            needed,
            available: volume.free_bytes,
        });
    }

    let started_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let clock = Instant::now();

    let test_file = TestFile::create(target_dir, file_len, config.data, cancel, &mut |w, t| {
        on_event(Event::Preparing {
            written: w,
            total: t,
        })
    })?;

    let mut results: Vec<TestResult> = config
        .tests
        .iter()
        .map(|&spec| TestResult {
            spec,
            read: None,
            write: None,
        })
        .collect();

    let directions = [
        (config.read, Direction::Read),
        (config.write, Direction::Write),
    ];
    for direction in directions.iter().filter(|d| d.0).map(|d| d.1) {
        for (index, spec) in config.tests.iter().enumerate() {
            wait(config.interval_secs, cancel, on_event)?;
            on_event(Event::TestStarted {
                test: index,
                direction,
            });
            let mut best: Option<Measurement> = None;
            for run in 1..=config.runs {
                let m = measure(&test_file, spec, direction, config, cancel)?;
                on_event(Event::RunCompleted {
                    test: index,
                    direction,
                    run,
                    measurement: m,
                });
                if best.map_or(true, |b| m.bytes_per_second > b.bytes_per_second) {
                    best = Some(m);
                }
            }
            let best = best.expect("at least one run");
            match direction {
                Direction::Read => results[index].read = Some(best),
                Direction::Write => results[index].write = Some(best),
            }
            on_event(Event::TestCompleted {
                test: index,
                direction,
                best,
            });
        }
    }
    drop(test_file);

    Ok(BenchmarkResult {
        config: config.clone(),
        volume,
        results,
        started_unix,
        duration_secs: clock.elapsed().as_secs_f64(),
    })
}

fn wait(secs: f64, cancel: &AtomicBool, on_event: &mut dyn FnMut(Event)) -> Result<(), Error> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    if secs <= 0.0 {
        return Ok(());
    }
    on_event(Event::Waiting { seconds: secs });
    let end = Instant::now() + Duration::from_secs_f64(secs);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let now = Instant::now();
        if now >= end {
            return Ok(());
        }
        thread::sleep((end - now).min(Duration::from_millis(50)));
    }
}

/// Start signal for worker threads, so they all begin at the same moment and the clock
/// starts only when every one of them is ready.
struct Gate {
    state: Mutex<GateState>,
    cv: Condvar,
    ready: AtomicUsize,
}

#[derive(Clone, Copy)]
enum GateState {
    Waiting,
    Go(Instant),
    Abort,
}

impl Gate {
    fn new() -> Self {
        Gate {
            state: Mutex::new(GateState::Waiting),
            cv: Condvar::new(),
            ready: AtomicUsize::new(0),
        }
    }

    /// Called by workers; returns the deadline, or `None` if the run was aborted.
    fn wait(&self) -> Option<Instant> {
        self.ready.fetch_add(1, Ordering::SeqCst);
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match *state {
                GateState::Waiting => {
                    state = self.cv.wait(state).unwrap_or_else(|e| e.into_inner());
                }
                GateState::Go(deadline) => return Some(deadline),
                GateState::Abort => return None,
            }
        }
    }

    fn open(&self, state: GateState) {
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = state;
        self.cv.notify_all();
    }
}

#[derive(Default)]
struct WorkerStats {
    ops: u64,
    latency_ns: u128,
    end: Option<Instant>,
}

struct RunParams<'a> {
    file: &'a fs::File,
    spec: TestSpec,
    direction: Direction,
    data: DataPattern,
    blocks: u64,
    next_block: &'a AtomicU64,
    gate: &'a Gate,
    cancel: &'a AtomicBool,
}

/// One timed run: `queue_depth × threads` workers issue requests until the measure time is
/// over. For writes, the drive's cache is flushed before the clock stops.
fn measure(
    test_file: &TestFile,
    spec: &TestSpec,
    direction: Direction,
    config: &BenchmarkConfig,
    cancel: &AtomicBool,
) -> Result<Measurement, Error> {
    let workers = spec.outstanding() as usize;
    let gate = Gate::new();
    // Sequential tests share one cursor: N workers keep N consecutive blocks in flight,
    // like a single thread with queue depth N. Each run starts at the beginning of the file.
    let next_block = AtomicU64::new(0);
    let params = RunParams {
        file: test_file.file(),
        spec: *spec,
        direction,
        data: config.data,
        blocks: test_file.len() / spec.block_size,
        next_block: &next_block,
        gate: &gate,
        cancel,
    };
    let measure_time = Duration::from_secs_f64(config.measure_secs);

    let outcome: io::Result<(Instant, Instant, u64, u128)> = thread::scope(|scope| {
        let mut handles = Vec::with_capacity(workers);
        for w in 0..workers {
            let params = &params;
            let spawned = thread::Builder::new()
                .name(format!("diskmark-io-{w}"))
                .stack_size(WORKER_STACK)
                .spawn_scoped(scope, move || worker(params, w as u64));
            match spawned {
                Ok(h) => handles.push(h),
                Err(e) => {
                    gate.open(GateState::Abort);
                    for h in handles {
                        let _ = h.join();
                    }
                    return Err(e);
                }
            }
        }
        while gate.ready.load(Ordering::SeqCst) < workers {
            thread::yield_now();
        }
        let start = Instant::now();
        gate.open(GateState::Go(start + measure_time));

        let mut end = start;
        let mut ops = 0u64;
        let mut latency = 0u128;
        let mut first_error = None;
        for h in handles {
            match h.join() {
                Ok(Ok(s)) => {
                    ops += s.ops;
                    latency += s.latency_ns;
                    if let Some(e) = s.end {
                        end = end.max(e);
                    }
                }
                Ok(Err(e)) => first_error = first_error.or(Some(e)),
                Err(_) => {
                    first_error = first_error
                        .or_else(|| Some(io::Error::other("an I/O worker thread panicked")))
                }
            }
        }
        match first_error {
            Some(e) => Err(e),
            None => Ok((start, end, ops, latency)),
        }
    });

    let (start, mut end, ops, latency) = outcome.map_err(|e| {
        let what = match direction {
            Direction::Read => "reading",
            Direction::Write => "writing",
        };
        Error::io(format!("{spec} failed while {what} the test file"), e)
    })?;
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    if direction == Direction::Write {
        test_file
            .full_sync()
            .map_err(|e| Error::io("cannot flush the drive's cache", e))?;
        end = Instant::now();
    }
    Ok(Measurement::new(
        ops * spec.block_size,
        ops,
        end - start,
        latency,
    ))
}

fn worker(p: &RunParams<'_>, index: u64) -> io::Result<WorkerStats> {
    use std::os::unix::fs::FileExt;

    let bs = p.spec.block_size;
    let mut buf = AlignedBuf::new(bs as usize);
    let mut rng = Rng::seeded(index + 1);
    let random_data = p.direction == Direction::Write && p.data == DataPattern::Random;
    if random_data {
        rng.fill(buf.as_mut_slice());
    }

    let Some(deadline) = p.gate.wait() else {
        return Ok(WorkerStats::default());
    };

    let mut stats = WorkerStats::default();
    let mut now = Instant::now();
    while now < deadline && !p.cancel.load(Ordering::Relaxed) {
        let block = match p.spec.access {
            Access::Sequential => p.next_block.fetch_add(1, Ordering::Relaxed) % p.blocks,
            Access::Random => rng.next_u64() % p.blocks,
        };
        let offset = block * bs;
        match p.direction {
            Direction::Read => p.file.read_exact_at(buf.as_mut_slice(), offset)?,
            Direction::Write => {
                if random_data {
                    rng.stamp_sectors(buf.as_mut_slice());
                }
                p.file.write_all_at(buf.as_slice(), offset)?
            }
        }
        let after = Instant::now();
        stats.latency_ns += (after - now).as_nanos();
        stats.ops += 1;
        now = after;
    }
    stats.end = Some(now);
    Ok(stats)
}
