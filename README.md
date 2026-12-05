# DiskMark

**A free, open-source disk benchmark for macOS, inspired by CrystalDiskMark.**

DiskMark measures how fast a drive reads and writes, with the same tests CrystalDiskMark
uses on Windows (`SEQ1M Q8T1`, `SEQ1M Q1T1`, `RND4K Q32T1`, `RND4K Q1T1`), so results are
easy to understand and to compare. It works with any mounted volume: the internal SSD,
external USB / Thunderbolt drives, SD cards and network shares.

It is the sister project of [DiskInfoMac](https://github.com/drnagel/DiskInfoMac) and follows the same
design: a Rust engine, a command-line tool and, later, a native SwiftUI app.

> [!NOTE]
> DiskMark is an independent project. It is **not affiliated with, endorsed by or
> derived from the binaries of CrystalDiskMark** or Crystal Dew World. It does not use
> DiskSpd; it has its own I/O engine for macOS.

---

## Project status

| Phase | What | Status |
|---|---|---|
| 1 | Rust engine + `diskmark` command-line tool | ✅ Working |
| 2 | FFI + native SwiftUI app with a CrystalDiskMark-style window | Planned |
| 3 | Mix test, temperature while testing (via DiskInfoMac's engine), more units | Planned |
| 4 | Copy / save as image, history, Spanish, signed and notarized release | Planned |

See [docs/ROADMAP.md](docs/ROADMAP.md).

## The `diskmark` command

```text
$ diskmark                         # test the startup disk (your home folder)
$ diskmark /Volumes/MyDrive        # test another volume
$ diskmark -n 3 -s 4GiB --nvme     # 3 runs, 4 GiB test file, NVMe SSD tests
$ diskmark --report                # shareable text report, like CrystalDiskMark's "Copy"
$ diskmark --json                  # machine-readable output
```

| Option | Default | Meaning |
|---|---|---|
| `[FOLDER]` | home folder | Any writable folder on the volume to test |
| `-n, --runs` | 5 | Runs per test (1–9); the best run is kept |
| `-s, --size` | 1GiB | Test file size (16MiB–64GiB) |
| `-p, --profile` | default | `default`, `peak` or `real` |
| `--nvme` | off | NVMe SSD tests (`SEQ128K Q32T1`, `RND4K Q32T16`) |
| `-t, --test` | – | Custom tests, e.g. `seq1m-q8t1,rnd4k-q32t16` |
| `--measure` | 5 | Seconds per run |
| `--interval` | 5 | Pause before each test, in seconds |
| `--data` | random | `random` or `zeros` (CrystalDiskMark's "All 0x00") |
| `--read-only`, `--write-only` | – | Only one direction |
| `-u, --unit` | mbs | Grid unit: `mbs`, `gbs`, `iops`, `us` |

No administrator rights are needed. Ctrl-C cancels and deletes the test file.

### Profiles

| Profile | Tests | With `--nvme` |
|---|---|---|
| Default | SEQ1M Q8T1, SEQ1M Q1T1, RND4K Q32T1, RND4K Q1T1 | SEQ1M Q8T1, SEQ128K Q32T1, RND4K Q32T16, RND4K Q1T1 |
| Peak | SEQ1M Q8T1, RND4K Q32T1 | SEQ1M Q8T1, RND4K Q32T16 |
| Real World | SEQ1M Q1T1, RND4K Q1T1 | same |

## How it measures

1. A test file of the chosen size is created in a hidden folder (`.diskmark-<pid>`) inside
   the target folder. That folder is excluded from Spotlight and Time Machine. The file is
   preallocated and filled with random data (or zeros).
2. All read tests run first, then all write tests, as in CrystalDiskMark 8. Before each test
   there is a pause (`--interval`) so the drive can cool down and flush its cache.
3. Each run lasts `--measure` seconds. The best of `--runs` runs is kept.
4. The test folder is deleted at the end, after an error and after Ctrl-C.

macOS details:

- **No page cache.** macOS has no `O_DIRECT`. The file is opened with `F_NOCACHE` and
  `F_RDAHEAD=0`, and all buffers, offsets and lengths are page-aligned, so every request goes
  to the drive.
- **Queue depth.** macOS has neither io_uring nor IOCP, and POSIX AIO allows only a few
  requests per process. A queue depth of *Q* with *T* threads is emulated with *Q×T* threads
  doing synchronous `pread`/`pwrite`. Sequential tests share one cursor, so *Q* consecutive
  blocks are in flight at once, like a single thread with queue depth *Q*.
- **Writes really reach the drive.** Each write run ends with `F_FULLFSYNC`, which flushes the
  drive's volatile cache, inside the timed part. A plain `fsync` on macOS does not.
- **Units.** MB/s = 1,000,000 bytes/s; sizes are binary (1 GiB = 1024³ bytes). Latency is the
  mean time per request in microseconds.

## Limitations

- **Results are not identical to CrystalDiskMark on Windows.** The operating system, file
  system and I/O stack are different, and queue depth is emulated with threads. Numbers are
  comparable in magnitude, and between Macs, not to the decimal.
- **It tests a file on a volume, not the raw disk.** Testing `/dev/rdiskN` would need `sudo`
  and would destroy data when writing. CrystalDiskMark also tests a file.
- **APFS snapshots.** With local Time Machine snapshots, overwritten blocks go to new places
  (copy-on-write), which can lower write results slightly.
- **SSD wear.** A default run writes several GB. Avoid running very large tests often.
- **Small test sizes** fit in the SSD's fast cache (SLC cache) and give higher numbers than
  long transfers, exactly as on Windows.
- **Power and heat.** Low Power Mode, running on battery and a hot drive lower results.
- **4 KiB random writes on Apple Silicon are slow by design of macOS, not of the drive.**
  The memory page size on Apple Silicon is 16 KiB. An uncached write smaller than a page
  (4 KiB or 8 KiB) costs about as much as reading and rewriting the whole page. Measured on
  an M6 Mac, internal SSD and an external Thunderbolt SSD alike, at QD1:

  | Random write, QD1 | Internal SSD | External SSD |
  |---|---|---|
  | 4 KiB | ~8,400 IOPS | ~7,600 IOPS |
  | 8 KiB | ~8,400 IOPS | ~7,200 IOPS |
  | 16 KiB | ~40,000 IOPS | ~27,000 IOPS |

  So `RND4K` write results are much lower than the same drive would give on Windows. They
  are what a macOS program doing uncached 4 KiB writes really gets. Reads are not affected.
  Intel Macs use 4 KiB pages and should not show this. Running `--test rnd16k-q1t1` shows
  the drive's small-block write speed without this effect.

## Building

Requires Rust 1.80 or newer, on macOS.

```text
cargo build --release
./target/release/diskmark --help
cargo test
```

## Layout

| Path | What |
|---|---|
| `crates/diskmark-core` | Benchmark engine: test definitions, test file, I/O workers, reports |
| `crates/diskmark-cli` | The `diskmark` command |

## License

MIT. See [LICENSE](LICENSE).
