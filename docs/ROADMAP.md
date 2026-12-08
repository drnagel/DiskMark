# Roadmap

## Phase 1 — engine and command-line tool ✅

- Test definitions (`SEQ1M Q8T1`, …), Default / Peak / Real World profiles, NVMe SSD variants.
- Uncached test file (`F_NOCACHE`, `F_RDAHEAD`), preallocated, random or zero data, hidden from
  Spotlight and Time Machine, always deleted.
- Queue depth emulated with worker threads; best of N timed runs; `F_FULLFSYNC` after writes.
- Progress events and a cancel flag (ready for the app).
- CrystalDiskMark-style text report, results grid, JSON.

## Phase 2 — the app ✅

- `diskmark-ffi` crate (C ABI, JSON in/out, progress callback), as in DiskInfo.
- SwiftUI window in the CrystalDiskMark layout: green test buttons on the left, Read / Write
  columns with large numbers and a fill bar, runs / size / volume / unit menus, comment line.
- Volume menu listing mounted volumes with used % ("Macintosh HD: 15% (13/228GiB)").
- Stop button, live progress.

## Phase 3 — more measurements ✅

- Mix test (read 70 % / write 30 %, configurable from R90%/W10% to R10%/W90%).
- Drive model, interface and temperature in the window, read with DiskInfo's
  `diskinfo-core`; warn when the drive throttles during the test.
- Warnings for Low Power Mode, battery power and local APFS snapshots.
- Latency percentiles (p50, p99, p99.9, maximum) in the app and with `diskmark --latency`.

## Phase 4 — everyday use ✅

- Copy results as text; copy or save them as an image.
- History of results per drive (Window → History).
- Spanish translation, with a language setting.
- Universal build and GitHub releases with a DMG and a zip.
- Developer ID signing and notarization: `scripts/build-app.sh --notarize` and the release
  workflow do it when a Developer ID certificate and Apple ID are configured (repository
  secrets); until then releases stay signed ad hoc.
