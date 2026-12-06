<p align="center">
  <img src="docs/images/icon.png" width="128" height="128" alt="DiskMark icon">
</p>

<h1 align="center">DiskMark</h1>

<p align="center">
  <b>A free, open-source disk benchmark for macOS, inspired by CrystalDiskMark.</b><br>
  Sequential and random read / write speed of any drive, in one simple window.
</p>

<p align="center">
  <a href="https://github.com/drnagel/DiskMark/releases/latest"><img src="https://img.shields.io/github/v/release/drnagel/DiskMark?label=release&color=2ea043" alt="Latest release"></a>
  <a href="https://github.com/drnagel/DiskMark/releases"><img src="https://img.shields.io/github/downloads/drnagel/DiskMark/total?color=2ea043" alt="Downloads"></a>
  <a href="https://github.com/drnagel/DiskMark/actions/workflows/ci.yml"><img src="https://github.com/drnagel/DiskMark/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/macOS-13%2B-black?logo=apple" alt="macOS 13 or later">
  <img src="https://img.shields.io/badge/Apple%20Silicon%20%7C%20Intel-universal-555" alt="Universal app">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT License"></a>
</p>

<p align="center">
  <a href="https://github.com/drnagel/DiskMark/releases/latest/download/DiskMark.dmg"><b>⬇️ Download DiskMark.dmg</b></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/drnagel/DiskMark/releases/latest/download/DiskMark.zip">ZIP</a>
  &nbsp;·&nbsp;
  <a href="https://github.com/drnagel/DiskMark/releases">All releases</a>
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/light.png" alt="DiskMark in light mode with the NVMe SSD tests"></td>
    <td width="50%"><img src="docs/images/dark.png" alt="DiskMark in dark mode with the default tests"></td>
  </tr>
  <tr>
    <td align="center"><sub>Light mode · NVMe SSD tests</sub></td>
    <td align="center"><sub>Dark mode · default tests</sub></td>
  </tr>
</table>

## ✨ Highlights

| Feature | What it does |
|---|---|
| 🟩 **The CrystalDiskMark layout** | Green test buttons, big Read / Write numbers and a meter bar per test. |
| 🧪 **The same tests** | `SEQ1M Q8T1`, `SEQ1M Q1T1`, `RND4K Q32T1`, `RND4K Q1T1`, plus NVMe SSD, Peak and Real World profiles. |
| 💽 **Any volume** | Internal SSD, USB / Thunderbolt drives, SD cards and network shares. No administrator rights. |
| 🎯 **Honest numbers** | No page cache (`F_NOCACHE`), writes flushed to the drive with `F_FULLFSYNC`, best of N runs. |
| 📋 **Shareable results** | Copy or save a CrystalDiskMark-style text report, with your comment. |
| ⌨️ **Command-line tool too** | `diskmark` for scripts, with text, report and JSON output. |
| 🧹 **Leaves nothing behind** | The test file is hidden from Spotlight and Time Machine and always deleted, even after Stop or Ctrl-C. |

> [!NOTE]
> DiskMark is an independent project. It is **not affiliated with, endorsed by or
> derived from the binaries of CrystalDiskMark** or Crystal Dew World. It does not use
> DiskSpd; it has its own I/O engine for macOS. Sister project of
> [DiskInfoMac](https://github.com/drnagel/DiskInfoMac), the CrystalDiskInfo-style health monitor.

## 📦 Install

1. Download **[DiskMark.dmg](https://github.com/drnagel/DiskMark/releases/latest/download/DiskMark.dmg)**
   (macOS 13 or later, Apple Silicon and Intel).
2. Open it and drag **DiskMark** onto **Applications**.
3. The app is not notarized yet, so the first time, right-click it and choose **Open**, or run:

   ```bash
   xattr -dr com.apple.quarantine /Applications/DiskMark.app
   ```

<details>
<summary>Stable download links (for installers and scripts)</summary>

The latest version is always at these addresses, each with its SHA-256 in a `.sha256` file of
the same name:

- `https://github.com/drnagel/DiskMark/releases/latest/download/DiskMark.dmg`
- `https://github.com/drnagel/DiskMark/releases/latest/download/DiskMark.zip`

</details>

## 🖥️ The app

One window, laid out like CrystalDiskMark:

- **All** runs every test; each green button runs only its test. While a test runs, its
  button turns into a red **Stop** button.
- Menus at the top: number of runs (1–9), test size (16 MiB–64 GiB), volume (with how full
  it is) and unit (MB/s, GB/s, IOPS, μs).
- **Read** and **Write** columns with large numbers and a meter bar (logarithmic scale). The
  cell being measured is outlined and shows the progress of the current run; the window
  title shows the test, the direction and the run ("RND4K Q1T1 [Read] (3/5)").
- A comment line, included when results are copied.
- **Settings** menu: test data (random / all 0x00), profile (Default, Peak, Real World),
  NVMe SSD, mode (read & write, read only, write only), measure time and interval time.
- **Edit → Copy Results** (⇧⌘C) and **File → Save Results...** (⌘S) give the
  CrystalDiskMark-style text report of everything in the window.

The volume list updates when drives are connected or ejected. The startup disk is tested in
your home folder; other volumes at their top level.

## ⌨️ The `diskmark` command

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

## 🔬 How it measures

<details>
<summary>The test file, the order of the tests and the macOS details</summary>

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

</details>

## ⚠️ Limitations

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

## 🛠️ Building

<details>
<summary>Build the command, the app and the release files from source</summary>

Requires Rust 1.80 or newer, on macOS.

```text
cargo build --release
./target/release/diskmark --help
cargo test
scripts/build-app.sh          # builds dist/DiskMark.app (needs Xcode or the Swift toolchain)
open dist/DiskMark.app
```

`scripts/build-app.sh --universal` builds for Apple Silicon and Intel (needs
`rustup target add x86_64-apple-darwin`). The app is signed ad hoc; the first time, open it
with right-click → Open. `--zip` and `--dmg` also write `dist/DiskMark.zip` and
`dist/DiskMark.dmg`, as published in the releases.

</details>

## 🗺️ Project status

| Phase | What | Status |
|---|---|---|
| 1 | Rust engine + `diskmark` command-line tool | ✅ Done |
| 2 | Native SwiftUI app with a CrystalDiskMark-style window | ✅ Released |
| 3 | Mix test, drive temperature while testing (via DiskInfoMac's engine), warnings | Planned |
| 4 | Save as image, history, Spanish, signed and notarized release | Planned |

Details in [docs/ROADMAP.md](docs/ROADMAP.md).

## 📁 Layout

| Path | What |
|---|---|
| `crates/diskmark-core` | Benchmark engine: test definitions, test file, I/O workers, reports |
| `crates/diskmark-cli` | The `diskmark` command |
| `crates/diskmark-ffi` | C interface for the app (JSON in and out, progress callback, cancellation) |
| `app/` | SwiftUI app (Swift package) |
| `scripts/` | App build script and icon generator |

## 📄 License

MIT. See [LICENSE](LICENSE).
