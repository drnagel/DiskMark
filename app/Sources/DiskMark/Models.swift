import Foundation

// Mirrors of the Rust core's JSON (snake_case keys are converted by the coders in CoreBridge).

struct Measurement: Codable, Equatable {
    var bytes: UInt64
    var ops: UInt64
    var elapsedSecs: Double
    var bytesPerSecond: Double
    /// Speed of the slowest run (nil or 0 in results of older versions).
    var slowestBytesPerSecond: Double?
    var iops: Double
    var meanLatencyUs: Double
    var p50LatencyUs: Double?
    var p99LatencyUs: Double?
    var p999LatencyUs: Double?
    var maxLatencyUs: Double?

    /// "Mean 61.3 μs · p50 61.4 · p99 86.0 · p99.9 151.6 · Max 454.6 μs", for tooltips.
    var latencySummary: String {
        let f = { (v: Double) in String(format: v >= 1000 ? "%.0f" : "%.1f", v) }
        var parts = [String(localized: "Mean \(f(meanLatencyUs)) μs")]
        if let p50 = p50LatencyUs, let p99 = p99LatencyUs, let p999 = p999LatencyUs, let mx = maxLatencyUs {
            parts += ["p50 \(f(p50))", "p99 \(f(p99))", "p99.9 \(f(p999))", String(localized: "Max \(f(mx)) μs")]
        }
        return parts.joined(separator: " · ")
    }
}

struct TestSpec: Codable, Equatable, Hashable {
    var access: String
    var blockSize: UInt64
    var queueDepth: UInt32
    var threads: UInt32

    /// "SEQ1M Q8T1", as the core names tests.
    var name: String {
        let prefix = access == "sequential" ? "SEQ" : "RND"
        let size = blockSize % Sizes.mib == 0 ? "\(blockSize / Sizes.mib)M" : "\(blockSize / 1024)K"
        return "\(prefix)\(size) Q\(queueDepth)T\(threads)"
    }
}

struct TestResult: Codable {
    var spec: TestSpec
    var read: Measurement?
    var write: Measurement?
    var mix: Measurement?
}

struct BenchmarkConfig: Codable {
    var profile: String?
    var nvme: Bool
    var tests: [TestSpec]
    var testSize: UInt64
    var runs: UInt32
    var measureSecs: Double
    var intervalSecs: Double
    var data: String
    var read: Bool
    var write: Bool
    var mix: Bool?
    var mixReadPercent: Int?
    var monitorDrive: Bool?
}

struct VolumeInfo: Codable, Equatable, Hashable {
    var name: String
    var mountPoint: String
    var device: String
    var fsType: String
    var totalBytes: UInt64
    var freeBytes: UInt64

    var usedBytes: UInt64 { totalBytes > freeBytes ? totalBytes - freeBytes : 0 }
    var usedPercent: Int { totalBytes == 0 ? 0 : Int(Double(usedBytes) * 100 / Double(totalBytes)) }

    /// "Macintosh HD: 66% (151/228GiB)", as in CrystalDiskMark's drive list.
    var summary: String {
        let gib = { (b: UInt64) in Int((Double(b) / 1_073_741_824).rounded()) }
        return "\(name): \(usedPercent)% (\(gib(usedBytes))/\(gib(totalBytes))GiB)"
    }
}

struct BenchmarkResult: Codable {
    var config: BenchmarkConfig
    var volume: VolumeInfo
    var results: [TestResult]
    var startedUnix: UInt64
    var durationSecs: Double
    var drive: DriveReport?
    var notices: [Notice]?
}

/// The physical drive behind a volume, read with DiskInfo's engine.
struct DriveInfo: Codable, Equatable {
    var bsdName: String
    var model: String
    var interface: String
    var `internal`: Bool?
    var solidState: Bool?
    var health: String
    var lifePercent: Int?
    var temperatureCelsius: Int?
    var warningTemperatureCelsius: Int?
    var throttleEvents: UInt64?
    var throttleSeconds: UInt64?

    var localizedHealth: String {
        switch health {
        case "Good": return String(localized: "Good")
        case "Caution": return String(localized: "Caution")
        case "Bad": return String(localized: "Bad")
        default: return String(localized: "Unknown")
        }
    }

    /// "Apple Fabric · Health Good (100 %)".
    var details: String {
        var parts = [interface]
        if `internal` == false { parts[0] += " " + String(localized: "(external)") }
        let life = lifePercent.map { " (\($0) %)" } ?? ""
        parts.append(String(localized: "Health") + " " + localizedHealth + life)
        return parts.joined(separator: " · ")
    }
}

struct DriveReport: Codable, Equatable {
    var drive: DriveInfo
    var maxTemperatureCelsius: Int?
    var endTemperatureCelsius: Int?
    var throttleEvents: UInt64
    var throttleSeconds: UInt64

    var throttled: Bool { throttleEvents > 0 || throttleSeconds > 0 }
}

/// Something that lowers results, reported by the core before a benchmark.
struct Condition: Codable, Equatable, Hashable {
    var kind: String
    var count: Int?
    var message: String

    var localizedMessage: String {
        switch kind {
        case "low_power_mode": return String(localized: "Low Power Mode is on")
        case "battery": return String(localized: "Running on battery")
        case "high_load": return String(localized: "The Mac is very busy")
        case "snapshots": return String(localized: "\(count ?? 0) local snapshots on this volume")
        default: return message
        }
    }

    var help: String {
        switch kind {
        case "low_power_mode", "battery":
            return String(localized: "The Mac may run slower to save energy, which lowers results.")
        case "high_load":
            return String(localized: "Other programs are using the processor heavily, which can lower results.")
        case "snapshots":
            return String(localized: "With local Time Machine snapshots, overwritten blocks are kept, so writes can be slightly slower.")
        default: return message
        }
    }
}

/// A sign that something disturbed a finished benchmark, reported by the core.
struct Notice: Codable, Equatable, Hashable {
    var kind: String
    var tests: [String]
    var megabytesPerSecond: Double?
    var message: String

    var localizedMessage: String {
        switch kind {
        case "drive_busy": return String(localized: "Other programs were using the drive")
        case "slow_sequential": return String(localized: "Sequential results look too low")
        case "unstable_runs": return String(localized: "Runs were very different")
        default: return message
        }
    }

    var help: String {
        switch kind {
        case "drive_busy":
            return String(localized: "They moved up to \(Int(megabytesPerSecond ?? 0)) MB/s between tests, so results can be lower than the drive's real speed.")
        case "slow_sequential":
            return String(localized: "Large blocks were slower than small ones, which no drive does. Something probably held the test back: run it again.")
                + "\n" + tests.joined(separator: "\n")
        case "unstable_runs":
            return String(localized: "The best run was more than twice as fast as the slowest one.")
                + "\n" + tests.joined(separator: "\n")
        default: return message
        }
    }
}

struct TestableVolume: Codable, Identifiable, Hashable {
    var volume: VolumeInfo
    var targetDir: String
    var isStartup: Bool
    var writable: Bool
    var id: String { volume.mountPoint }
}

struct RunEnvelope: Decodable, @unchecked Sendable {
    var result: BenchmarkResult?
    var report: String?
    var error: String?
    var cancelled: Bool?
}

struct VolumesEnvelope: Decodable {
    var volumes: [TestableVolume]?
    var error: String?
}

enum Direction: String, Codable, CaseIterable {
    case read, write, mix

    var title: String {
        switch self {
        case .read: return String(localized: "Read")
        case .write: return String(localized: "Write")
        case .mix: return String(localized: "Mix")
        }
    }
}

/// A progress event from the core: `{"type": "run_completed", ...}`.
struct CoreEvent: Decodable, @unchecked Sendable {
    var type: String
    var written: UInt64?
    var total: UInt64?
    var seconds: Double?
    var test: Int?
    var direction: Direction?
    var run: UInt32?
    var measurement: Measurement?
    var best: Measurement?
    var temperatureCelsius: Int?
}

struct RunRequest: Encodable, Sendable {
    var profile: String?
    var nvme: Bool
    var tests: [String]?
    var testSize: UInt64
    var runs: UInt32
    var measureSecs: Double
    var intervalSecs: Double
    var data: String
    var read: Bool
    var write: Bool
    var mix: Bool
    var mixReadPercent: Int
    var monitorDrive: Bool
}

// MARK: - Settings

enum Profile: String, CaseIterable, Identifiable {
    case standard = "default"
    case peak
    case realWorld = "real_world"

    var id: String { rawValue }

    var title: String {
        switch self {
        case .standard: return String(localized: "Default")
        case .peak: return String(localized: "Peak Performance")
        case .realWorld: return String(localized: "Real World Performance")
        }
    }
}

enum TestData: String, CaseIterable, Identifiable {
    case random, zeros
    var id: String { rawValue }
    var title: String { self == .random ? String(localized: "Random") : "All 0x00" }
}

enum TestMode: String, CaseIterable, Identifiable {
    case readWrite, readOnly, writeOnly
    var id: String { rawValue }

    var title: String {
        switch self {
        case .readWrite: return String(localized: "Read & Write")
        case .readOnly: return String(localized: "Read Only")
        case .writeOnly: return String(localized: "Write Only")
        }
    }

    /// Whether this mode runs reads or writes (the mix column has its own setting).
    func includes(_ d: Direction) -> Bool {
        switch (self, d) {
        case (_, .mix): return false
        case (.readWrite, _), (.readOnly, .read), (.writeOnly, .write): return true
        default: return false
        }
    }
}

enum DisplayUnit: String, CaseIterable, Identifiable {
    case mbs, gbs, iops, micros
    var id: String { rawValue }

    var label: String {
        switch self {
        case .mbs: return "MB/s"
        case .gbs: return "GB/s"
        case .iops: return "IOPS"
        case .micros: return "μs"
        }
    }

    func value(_ m: Measurement) -> Double {
        switch self {
        case .mbs: return m.bytesPerSecond / 1e6
        case .gbs: return m.bytesPerSecond / 1e9
        case .iops: return m.iops
        case .micros: return m.meanLatencyUs
        }
    }

    /// About six significant digits, like the CrystalDiskMark window.
    func format(_ m: Measurement) -> String {
        let v = value(m)
        if self == .gbs { return String(format: "%.3f", v) }
        if v >= 100_000 { return String(format: "%.0f", v) }
        if v >= 10_000 { return String(format: "%.1f", v) }
        return String(format: "%.2f", v)
    }
}

/// Share of reads in the mix test, as in CrystalDiskMark's Settings → Mix menu.
enum MixRatio {
    static let choices = [90, 80, 70, 60, 50, 40, 30, 20, 10]
    static func label(_ read: Int) -> String { "R\(read)%/W\(100 - read)%" }
}

enum Sizes {
    static let mib: UInt64 = 1 << 20
    static let gib: UInt64 = 1 << 30
    static let testSizes: [UInt64] = [16, 32, 64, 128, 256, 512].map { $0 * mib }
        + [1, 2, 4, 8, 16, 32, 64].map { $0 * gib }

    static func label(_ bytes: UInt64) -> String {
        bytes >= gib ? "\(bytes / gib)GiB" : "\(bytes / mib)MiB"
    }
}
