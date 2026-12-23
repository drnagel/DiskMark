<div align="center">

<img src="docs/images/icon.png" width="128" height="128" alt="DiskMark icon">

# DiskMark

**How fast is your drive? Find out in one click.**<br>
A free, open-source disk benchmark for macOS, inspired by CrystalDiskMark.

[![Latest release](https://img.shields.io/github/v/release/drnagel/DiskMark?label=release&color=2ea043)](https://github.com/drnagel/DiskMark/releases/latest)
[![CI](https://github.com/drnagel/DiskMark/actions/workflows/ci.yml/badge.svg)](https://github.com/drnagel/DiskMark/actions/workflows/ci.yml)
![macOS 13+](https://img.shields.io/badge/macOS-13%2B-0a84ff?logo=apple&logoColor=white)
![Apple Silicon and Intel](https://img.shields.io/badge/Apple%20Silicon%20%2B%20Intel-universal-555)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

**[⬇︎ Download DiskMark.dmg](https://github.com/drnagel/DiskMark/releases/latest/download/DiskMark.dmg)**
&nbsp;·&nbsp; [All releases](https://github.com/drnagel/DiskMark/releases)
&nbsp;·&nbsp; [Features](#features)
&nbsp;·&nbsp; [Install](#install)
&nbsp;·&nbsp; [Command line](#the-diskmark-command)

<br>

<img src="docs/screenshots/light-mix.png" width="720" alt="DiskMark with read, write and mix results of an external SSD">

</div>

<br>

DiskMark measures how fast a drive reads and writes, with the same tests CrystalDiskMark uses
on Windows (`SEQ1M Q8T1`, `SEQ1M Q1T1`, `RND4K Q32T1`, `RND4K Q1T1`), so results are easy to
understand and to compare. It works with any mounted volume: the internal SSD, external USB /
Thunderbolt drives, SD cards and network shares.

<table>
  <tr>
    <td width="33%" align="center"><img src="docs/screenshots/dark-mix.png" alt="Read, write and mix results in dark mode"></td>
    <td width="33%" align="center"><img src="docs/screenshots/dark-running.png" alt="A test in progress, with the Stop button"></td>
    <td width="33%" align="center"><img src="docs/screenshots/compare.png" alt="Two results of the same drive compared"></td>
  </tr>
  <tr>
    <td align="center"><b>Dark mode</b><br><sub>Read, write and mix, with the drive's temperature</sub></td>
    <td align="center"><b>Live progress</b><br><sub>Current test outlined, Stop at any time</sub></td>
    <td align="center"><b>Compare</b><br><sub>Two results side by side, in any unit</sub></td>
  </tr>
</table>

<sub>Screenshots taken with an external NVMe SSD, a 256 MiB test file and two runs per test.</sub>

> [!NOTE]
> DiskMark is an independent project, **not affiliated with or endorsed by CrystalDiskMark**
> or Crystal Dew World. It does not use DiskSpd; it has its own I/O engine for macOS. Sister
> project of [DiskInfo](https://github.com/drnagel/DiskInfo), the CrystalDiskInfo-style disk
> health monitor.

## Features

### 🟩 The CrystalDiskMark window
- **All** runs every test; each **green button** runs only its test. While a test runs, its
  button turns into a red **Stop** button.
- **Read**, **Write** and optional **Mix** columns with large numbers and a meter bar
  (logarithmic scale). The cell being measured is outlined and shows the progress of the
  current run. Point at a result to see its latency: mean, p50, p99, p99.9 and maximum.
- The window title shows the test, the direction and the run: "RND4K Q1T1 [Read] (3/5)".
- Menus at the top: number of runs (1–9), test size (16 MiB–64 GiB), volume (with how full it
  is) and unit (MB/s, GB/s, IOPS, μs).

### 🧪 The same tests
- **Default** profile: `SEQ1M Q8T1`, `SEQ1M Q1T1`, `RND4K Q32T1`, `RND4K Q1T1`.
- **NVMe SSD** tests (`SEQ128K Q32T1`, `RND4K Q32T16`), **Peak** and **Real World** profiles.
- **Mix** test, as in CrystalDiskMark 8: reads and writes interleaved at random, 70 % / 30 %
  by default (from R90%/W10% to R10%/W90%).
- **Settings** menu: test data (random / all 0x00), mode (read & write, read only, write
  only), mix, measure time and interval time.

### 🎯 Honest numbers
- **No page cache**: the test file is opened with `F_NOCACHE`, so every request goes to the drive.
- **Writes really reach the drive**: each write run ends with `F_FULLFSYNC`, inside the timed part.
- **Best of N runs**, with a pause before each test so the drive can cool down.
- **Latency percentiles** for every test (median, p99, p99.9, maximum), not just the mean.
- **No App Nap, no low priority**: macOS can hold back the disk requests of an app whose
  window is covered. DiskMark asks it not to while a test runs, and keeps the Mac awake.
- **It tells you when a result is suspicious**: other programs were using the drive, runs
  were very different from each other, or large blocks came out slower than small ones.

### 🌡️ The drive, not just the volume
- The **drive model and temperature** under the comment line, read with the engine of
  [DiskInfo](https://github.com/drnagel/DiskInfo). The temperature is updated between tests.
- A warning when the drive **throttled** (slowed itself down to cool off) during the test,
  so you know when results are lower than its real speed.
- Warnings before you start for things that lower results: **Low Power Mode**, **running on
  battery**, a **very busy Mac** and **local Time Machine snapshots** on the volume.

### 💽 Any volume, nothing left behind
- Internal SSD, USB / Thunderbolt drives, SD cards and network shares. The list updates when
  drives are connected or ejected.
- No administrator password. The startup disk is tested in your home folder.
- The test file is hidden from Spotlight and Time Machine and **always deleted**, even after
  Stop, an error or Ctrl-C.

### 📋 Shareable results
- **Copy Results** (⇧⌘C) and **Save Results...** (⌘S) give a CrystalDiskMark-style text
  report of everything in the window, with your comment, the drive and its temperature.
- **Copy Image** (⌥⌘C) and **Save Image...** (⌥⌘S) give a picture of the results, in light
  or dark mode, ready to post.
- **History** (⌘Y): every finished benchmark is saved, grouped by drive, so you can compare
  a drive with itself over time. Kept on your Mac only.
- **Compare** two results side by side, with the change in percent, and **Export CSV…** for a
  spreadsheet, both in the History window.
- The `diskmark` command gives the same report, or JSON, for scripts.

### 🌍 English and Spanish
- The app follows the macOS language, or the one chosen in **Settings → Language**. The text
  report stays in English, like CrystalDiskMark's, so results can be compared anywhere.

## Install

1. Download **[DiskMark.dmg](https://github.com/drnagel/DiskMark/releases/latest/download/DiskMark.dmg)**
   (universal: Apple Silicon and Intel, macOS 13 or later).
2. Open it and drag **DiskMark** onto **Applications**.
3. The app is signed ad hoc but **not notarized**, so the first time, right-click it in
   Applications and choose **Open**. Or run:

   ```bash
   xattr -dr com.apple.quarantine /Applications/DiskMark.app
   ```

### With Homebrew

```bash
brew tap drnagel/diskmark https://github.com/drnagel/DiskMark
brew install --cask drnagel/diskmark/diskmark
```

The first start is the same as in step 3.

### For scripts

Every release also has **DiskMark.zip** with the same app. For scripts and installers, the
newest build is always at
`https://github.com/drnagel/DiskMark/releases/latest/download/DiskMark.zip` (the zip has
`DiskMark.app` at its root), with its checksum in `DiskMark.zip.sha256`. `DiskMark.dmg` and
`DiskMark.dmg.sha256` sit next to them. Releases are built by GitHub Actions
(`.github/workflows/release.yml`) when a version tag is pushed.

## The `diskmark` command

The same engine is available as a command-line tool.

```text
$ diskmark                         # test the startup disk (your home folder)
$ diskmark /Volumes/MyDrive        # test another volume
$ diskmark -n 3 -s 4GiB --nvme     # 3 runs, 4 GiB test file, NVMe SSD tests
$ diskmark --mix --latency         # also a 70/30 read/write mix, with latency percentiles
$ diskmark --report                # shareable text report, like CrystalDiskMark's "Copy"
$ diskmark --json                  # machine-readable output
```

No administrator rights are needed. Ctrl-C cancels and deletes the test file.

<details>
<summary><b>Options</b></summary>

<br>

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
| `--mix [READ%]` | off | Also a mixed read/write test; the value is the share of reads (default 70) |
| `--latency` | off | Also print mean, p50, p99, p99.9 and maximum latency of every test |
| `--no-drive` | off | Do not read the drive's model and temperature |
| `-u, --unit` | mbs | Grid unit: `mbs`, `gbs`, `iops`, `us` |

</details>

<details>
<summary><b>Profiles</b></summary>

<br>

| Profile | Tests | With `--nvme` |
|---|---|---|
| Default | SEQ1M Q8T1, SEQ1M Q1T1, RND4K Q32T1, RND4K Q1T1 | SEQ1M Q8T1, SEQ128K Q32T1, RND4K Q32T16, RND4K Q1T1 |
| Peak | SEQ1M Q8T1, RND4K Q32T1 | SEQ1M Q8T1, RND4K Q32T16 |
| Real World | SEQ1M Q1T1, RND4K Q1T1 | same |

</details>

To install the command into `~/.cargo/bin` from a clone of this repository:

```bash
cargo install --path crates/diskmark-cli
```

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
  (copy-on-write), which can lower write results slightly. DiskMark warns when there are some.
- **SSD wear.** A default run writes several GB. Avoid running very large tests often.
- **Small test sizes** fit in the SSD's fast cache (SLC cache) and give higher numbers than
  long transfers, exactly as on Windows.
- **Power, heat and other programs.** Low Power Mode, running on battery, a busy Mac and a hot
  drive lower results. DiskMark warns about the first three before a test and about thermal
  throttling after it. Other programs' use of the drive is measured in the pauses between
  tests, so it is not seen with an interval time of 0 or on drives macOS does not describe.
- **Drive data** (model, temperature, throttling) is available for NVMe drives, internal or
  in a Thunderbolt / USB4 enclosure. Through USB bridges macOS usually reports no
  temperature, so only the volume's details are shown.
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

## Building from source

Requirements: macOS 13 or later, a Rust toolchain (1.80+) from <https://rustup.rs>, and the
Xcode command-line tools (for Swift).

```bash
git clone https://github.com/drnagel/DiskMark.git
cd DiskMark

scripts/build-app.sh                          # the app -> dist/DiskMark.app
open dist/DiskMark.app

scripts/build-app.sh --universal --zip --dmg  # release packages -> dist/DiskMark.zip, .dmg

cargo build --release                         # the command -> target/release/diskmark
cargo test
```

`--universal` needs `rustup target add x86_64-apple-darwin`. With a Developer ID identity
in `DISKMARK_SIGN_IDENTITY`, the app is signed with it, and `--notarize` sends it to Apple's
notary service (see the comments at the top of `scripts/build-app.sh`). The app is signed ad hoc, which
is enough to run it on the Mac that built it. To keep it, drag `dist/DiskMark.app` to
`/Applications`.

<details>
<summary><b>Project layout</b></summary>

```text
crates/
  diskmark-core/   Library: test definitions, test file, I/O workers, latency histogram,
                   drive data (via diskinfo-core), warnings, notices, reports (no UI)
  diskmark-cli/    The `diskmark` command
  diskmark-ffi/    C interface (static library + header) used by the app
app/               SwiftUI app (Swift package)
scripts/
  build-app.sh     Builds and bundles dist/DiskMark.app (and optionally the zip and dmg)
  make-icon.swift  Draws the app icon from code
  make-social-preview.swift  Draws docs/images/social-preview.png (link preview image)
  update-cask.sh   Points the Homebrew cask at a release (used by the release workflow)
Casks/
  diskmark.rb      Homebrew cask
docs/
  ROADMAP.md       Planned phases
```

The command and the app call the same Rust core, so they always measure the same way.

</details>

## Roadmap

| Phase | What | Status |
|:---:|---|---|
| 1 | Rust engine + `diskmark` command-line tool | ✅ Done |
| 2 | Native SwiftUI app with a CrystalDiskMark-style window | ✅ Done |
| 3 | Mix test, drive temperature and throttling (via DiskInfo's engine), warnings, latency percentiles | ✅ Done |
| 4 | Save as image, history, Spanish, Developer ID signing and notarization (ready, needs an Apple Developer account) | ✅ Done |
| 5 | Reliable results (no App Nap, notices when something disturbs a test), comparison, CSV, Homebrew | ✅ Done |

Details in [docs/ROADMAP.md](docs/ROADMAP.md).

## License

[MIT](LICENSE) · DiskMark contributors
