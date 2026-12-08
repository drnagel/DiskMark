//! End-to-end runs on a small test file in a temporary folder.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use diskmark_core::units::MIB;
use diskmark_core::{run, BenchmarkConfig, Direction, Error, Event, Profile, TestSpec};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("diskmark-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn small_config() -> BenchmarkConfig {
    let mut c = BenchmarkConfig::new(Profile::Default, false);
    c.profile = None;
    c.tests = vec![
        "SEQ1M Q2T1".parse::<TestSpec>().unwrap(),
        "RND4K Q4T2".parse::<TestSpec>().unwrap(),
    ];
    c.test_size = 16 * MIB;
    c.runs = 2;
    c.measure_secs = 0.2;
    c.interval_secs = 0.0;
    c
}

fn leftovers(dir: &PathBuf) -> usize {
    std::fs::read_dir(dir).unwrap().count()
}

#[test]
fn runs_and_cleans_up() {
    let dir = temp_dir("run");
    let cancel = AtomicBool::new(false);
    let mut events = Vec::new();
    let result = run(&small_config(), &dir, &cancel, &mut |e| events.push(e)).unwrap();

    assert_eq!(result.results.len(), 2);
    for r in &result.results {
        for m in [r.read.unwrap(), r.write.unwrap()] {
            assert!(m.ops > 0, "{} did no I/O", r.spec);
            assert_eq!(m.bytes, m.ops * r.spec.block_size);
            assert!(m.bytes_per_second > 0.0);
            assert!(m.mean_latency_us > 0.0);
            assert!(m.elapsed_secs >= 0.2);
            assert!(m.p50_latency_us > 0.0 && m.p50_latency_us <= m.p99_latency_us);
            assert!(m.p99_latency_us <= m.p999_latency_us);
            assert!(m.p999_latency_us <= m.max_latency_us);
        }
        assert!(r.mix.is_none());
    }
    let runs = events
        .iter()
        .filter(|e| matches!(e, Event::RunCompleted { .. }))
        .count();
    assert_eq!(runs, 2 * 2 * 2);
    // Reads of every test come before any write.
    let first_write = events
        .iter()
        .position(|e| {
            matches!(
                e,
                Event::TestStarted {
                    direction: Direction::Write,
                    ..
                }
            )
        })
        .unwrap();
    assert!(!events[first_write..].iter().any(|e| matches!(
        e,
        Event::TestStarted {
            direction: Direction::Read,
            ..
        }
    )));
    let first = events
        .iter()
        .find(|e| !matches!(e, Event::DriveStatus { .. }))
        .unwrap();
    assert!(matches!(first, Event::Preparing { written: 0, .. }));

    assert_eq!(leftovers(&dir), 0, "test folder was not removed");
    let json = serde_json::to_string(&result).unwrap();
    assert!(json.contains("\"bytes_per_second\""));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn cancel_stops_and_cleans_up() {
    let dir = temp_dir("cancel");
    let cancel = AtomicBool::new(false);
    let mut config = small_config();
    config.measure_secs = 30.0;
    let err = run(&config, &dir, &cancel, &mut |e| {
        if matches!(e, Event::TestStarted { .. }) {
            cancel.store(true, Ordering::Relaxed);
        }
    })
    .unwrap_err();
    assert!(matches!(err, Error::Cancelled), "{err}");
    assert_eq!(leftovers(&dir), 0, "test folder was not removed");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn read_only_and_bad_target() {
    let dir = temp_dir("readonly");
    let cancel = AtomicBool::new(false);
    let mut config = small_config();
    config.write = false;
    let result = run(&config, &dir, &cancel, &mut |_| {}).unwrap();
    assert!(result
        .results
        .iter()
        .all(|r| r.read.is_some() && r.write.is_none()));

    let missing = dir.join("does-not-exist");
    assert!(matches!(
        run(&config, &missing, &cancel, &mut |_| {}),
        Err(Error::InvalidTarget(_))
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn mix_runs_after_reads_and_writes() {
    let dir = temp_dir("mix");
    let cancel = AtomicBool::new(false);
    let mut config = small_config();
    config.runs = 1;
    config.mix = true;
    config.mix_read_percent = 50;
    config.monitor_drive = false;
    let mut events = Vec::new();
    let result = run(&config, &dir, &cancel, &mut |e| events.push(e)).unwrap();
    for r in &result.results {
        let m = r.mix.expect("mix result");
        assert!(m.ops > 0);
    }
    let last_started = events
        .iter()
        .filter_map(|e| match e {
            Event::TestStarted { direction, .. } => Some(*direction),
            _ => None,
        })
        .next_back();
    assert_eq!(last_started, Some(Direction::Mix));
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::DriveStatus { .. })));
    assert!(result.drive.is_none());
    assert_eq!(leftovers(&dir), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}
