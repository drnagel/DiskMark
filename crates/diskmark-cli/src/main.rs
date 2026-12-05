//! `diskmark` — command-line disk benchmark for macOS.

use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};

use clap::{Parser, ValueEnum};
use diskmark_core::report::{self, volume_summary};
use diskmark_core::units::{format_size_binary, parse_size};
use diskmark_core::volume::volume_info;
use diskmark_core::{run, BenchmarkConfig, DataPattern, Error, Event, Profile, TestSpec, Unit};

#[derive(Parser, Debug)]
#[command(
    name = "diskmark",
    version,
    about = "Disk benchmark for macOS, inspired by CrystalDiskMark",
    after_help = "Examples:\n  diskmark                          test the startup disk (your home folder)\n  diskmark /Volumes/MyDrive         test an external drive\n  diskmark -n 3 -s 4GiB --nvme      3 runs, 4 GiB file, NVMe SSD tests\n  diskmark --test seq1m-q8t1,rnd4k-q32t16 --measure 10\n  diskmark --report > result.txt    shareable text report\n\nThe test file is created in a hidden folder inside the given folder and deleted at the end\n(also when cancelled with Ctrl-C). Writing tests wear SSDs slightly; avoid running very large\ntests often."
)]
struct Args {
    /// Folder to test in (any writable folder on the volume to test).
    /// Default: your home folder, which is on the startup disk.
    target: Option<PathBuf>,

    /// Runs per test, 1 to 9; the best one is kept.
    #[arg(short = 'n', long, default_value_t = 5, value_parser = clap::value_parser!(u32).range(1..=9))]
    runs: u32,

    /// Test file size, 16MiB to 64GiB (e.g. 512MiB, 1GiB, 8GiB).
    #[arg(short, long, default_value = "1GiB", value_parser = parse_size_arg)]
    size: u64,

    /// Test set.
    #[arg(short, long, value_enum, default_value_t = ProfileArg::Default)]
    profile: ProfileArg,

    /// Use the NVMe SSD variant of the profile (higher queue depths and thread counts).
    #[arg(long)]
    nvme: bool,

    /// Custom test list instead of a profile, comma separated (e.g. seq1m-q8t1,rnd4k-q32t1).
    #[arg(short, long = "test", value_name = "TEST", value_delimiter = ',', conflicts_with_all = ["profile", "nvme"])]
    tests: Vec<TestSpec>,

    /// Seconds per run.
    #[arg(long, default_value_t = 5.0, value_name = "SECONDS")]
    measure: f64,

    /// Pause before each test, in seconds.
    #[arg(long, default_value_t = 5.0, value_name = "SECONDS")]
    interval: f64,

    /// Test data.
    #[arg(long, value_enum, default_value_t = DataArg::Random)]
    data: DataArg,

    /// Only run the read tests.
    #[arg(long, conflicts_with = "write_only")]
    read_only: bool,

    /// Only run the write tests.
    #[arg(long)]
    write_only: bool,

    /// Unit of the results grid.
    #[arg(short, long, value_enum, default_value_t = UnitArg::Mbs)]
    unit: UnitArg,

    /// Print the full shareable text report instead of the grid.
    #[arg(long, conflicts_with = "json")]
    report: bool,

    /// Print JSON instead of text.
    #[arg(long)]
    json: bool,

    /// Do not show progress.
    #[arg(short, long)]
    quiet: bool,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum ProfileArg {
    Default,
    Peak,
    #[value(name = "real", alias = "real-world")]
    RealWorld,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum DataArg {
    Random,
    Zeros,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum UnitArg {
    #[value(name = "mbs", alias = "mb")]
    Mbs,
    #[value(name = "gbs", alias = "gb")]
    Gbs,
    Iops,
    #[value(name = "us", alias = "latency")]
    Us,
}

fn parse_size_arg(s: &str) -> Result<u64, String> {
    parse_size(s).ok_or_else(|| format!("'{s}' is not a size; use for example 512MiB or 1GiB"))
}

static CANCEL: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_: libc::c_int) {
    CANCEL.store(true, Ordering::Relaxed);
}

fn install_signal_handlers() {
    let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
    // SAFETY: the handler only stores to an atomic, which is async-signal-safe.
    unsafe {
        libc::signal(libc::SIGINT, handler);
        libc::signal(libc::SIGTERM, handler);
    }
}

fn main() -> ExitCode {
    let args = Args::parse();

    let mut config = match args.profile {
        ProfileArg::Default => BenchmarkConfig::new(Profile::Default, args.nvme),
        ProfileArg::Peak => BenchmarkConfig::new(Profile::Peak, args.nvme),
        ProfileArg::RealWorld => BenchmarkConfig::new(Profile::RealWorld, args.nvme),
    };
    if !args.tests.is_empty() {
        config.profile = None;
        config.nvme = false;
        config.tests = args.tests.clone();
    }
    config.test_size = args.size;
    config.runs = args.runs;
    config.measure_secs = args.measure;
    config.interval_secs = args.interval;
    config.data = match args.data {
        DataArg::Random => DataPattern::Random,
        DataArg::Zeros => DataPattern::Zeros,
    };
    config.read = !args.write_only;
    config.write = !args.read_only;
    if let Err(msg) = config.validate() {
        eprintln!("diskmark: {msg}");
        return ExitCode::from(2);
    }

    let target = match args
        .target
        .clone()
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
    {
        Some(t) => t,
        None => {
            eprintln!("diskmark: no folder given and HOME is not set");
            return ExitCode::from(2);
        }
    };

    let unit = match args.unit {
        UnitArg::Mbs => Unit::MBps,
        UnitArg::Gbs => Unit::GBps,
        UnitArg::Iops => Unit::Iops,
        UnitArg::Us => Unit::Micros,
    };

    let show_progress = !args.quiet && std::io::stderr().is_terminal();
    if !args.quiet {
        if let Ok(v) = volume_info(&target) {
            eprintln!(
                "Testing {} [{}] - {}, {} x{}, about {}",
                target.display(),
                volume_summary(&v),
                config.profile_name(),
                format_size_binary(config.file_size()),
                config.runs,
                format_duration(config.estimated_secs()),
            );
            eprintln!("Press Ctrl-C to cancel.");
        }
    }

    install_signal_handlers();
    let mut progress = Progress::new(show_progress, &config.tests);
    let result = run(&config, &target, &CANCEL, &mut |e| progress.event(e));
    progress.clear();

    let result = match result {
        Ok(r) => r,
        Err(Error::Cancelled) => {
            eprintln!("diskmark: cancelled; the test file was deleted");
            return ExitCode::from(130);
        }
        Err(e) => {
            eprintln!("diskmark: {e}");
            return ExitCode::from(1);
        }
    };

    if args.json {
        match serde_json::to_string_pretty(&result) {
            Ok(s) => println!("{s}"),
            Err(e) => {
                eprintln!("diskmark: {e}");
                return ExitCode::from(1);
            }
        }
    } else if args.report {
        print!("{}", report::text_report(&result));
    } else {
        println!();
        print!("{}", report::grid(&result, unit));
        println!();
        println!(
            "{} - {} (x{}) - {}",
            config.profile_name(),
            format_size_binary(config.file_size()),
            config.runs,
            volume_summary(&result.volume)
        );
    }
    ExitCode::SUCCESS
}

fn format_duration(secs: f64) -> String {
    let s = secs.round() as u64;
    if s < 60 {
        format!("{s} s")
    } else {
        format!("{} min {:02} s", s / 60, s % 60)
    }
}

/// One-line live progress on stderr.
struct Progress {
    enabled: bool,
    names: Vec<String>,
    current: String,
}

impl Progress {
    fn new(enabled: bool, tests: &[TestSpec]) -> Self {
        Progress {
            enabled,
            names: tests.iter().map(|t| t.to_string()).collect(),
            current: String::new(),
        }
    }

    fn line(&self, text: &str) {
        if self.enabled {
            let mut err = std::io::stderr().lock();
            let _ = write!(err, "\r\x1b[2K{text}");
            let _ = err.flush();
        }
    }

    fn clear(&self) {
        self.line("");
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Preparing { written, total } => {
                let pct = (written * 100).checked_div(total).unwrap_or(100);
                self.line(&format!("Preparing test file... {pct}%"));
            }
            Event::Waiting { seconds } => {
                self.line(&format!("Waiting {} s...", seconds.round() as u64));
            }
            Event::TestStarted { test, direction } => {
                self.current = format!("{:<13} {:<5}", self.names[test], direction.to_string());
                self.line(&format!("{} running...", self.current));
            }
            Event::RunCompleted {
                run, measurement, ..
            } => {
                self.line(&format!(
                    "{} run {run}: {:.2} MB/s",
                    self.current,
                    measurement.megabytes_per_second()
                ));
            }
            Event::TestCompleted { best, .. } => {
                if self.enabled {
                    self.line(&format!(
                        "{} {:>10.2} MB/s {:>12.1} IOPS {:>10.2} us\n",
                        self.current,
                        best.megabytes_per_second(),
                        best.iops,
                        best.mean_latency_us
                    ));
                }
            }
        }
    }
}
