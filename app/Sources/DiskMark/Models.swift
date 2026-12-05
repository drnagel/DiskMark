import Foundation

// Mirrors of the Rust core's JSON (snake_case keys are converted by the coders in CoreBridge).

struct Measurement: Codable, Equatable {
    var bytes: UInt64
    var ops: UInt64
    var elapsedSecs: Double
    var bytesPerSecond: Double
    var iops: Double
    var meanLatencyUs: Double
}

struct TestSpec: Codable, Equatable, Hashable {
    var access: String
    var blockSize: UInt64
    var queueDepth: UInt32
    var threads: UInt32
}

struct TestResult: Codable {
    var spec: TestSpec
    var read: Measurement?
    var write: Measurement?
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
    case read, write

    var title: String { self == .read ? "Read" : "Write" }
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
}

// MARK: - Settings

enum Profile: String, CaseIterable, Identifiable {
    case standard = "default"
    case peak
    case realWorld = "real_world"

    var id: String { rawValue }

    var title: String {
        switch self {
        case .standard: return "Default"
        case .peak: return "Peak Performance"
        case .realWorld: return "Real World Performance"
        }
    }
}

enum TestData: String, CaseIterable, Identifiable {
    case random, zeros
    var id: String { rawValue }
    var title: String { self == .random ? "Random" : "All 0x00" }
}

enum TestMode: String, CaseIterable, Identifiable {
    case readWrite, readOnly, writeOnly
    var id: String { rawValue }

    var title: String {
        switch self {
        case .readWrite: return "Read & Write"
        case .readOnly: return "Read Only"
        case .writeOnly: return "Write Only"
        }
    }

    func includes(_ d: Direction) -> Bool {
        switch self {
        case .readWrite: return true
        case .readOnly: return d == .read
        case .writeOnly: return d == .write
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

enum Sizes {
    static let mib: UInt64 = 1 << 20
    static let gib: UInt64 = 1 << 30
    static let testSizes: [UInt64] = [16, 32, 64, 128, 256, 512].map { $0 * mib }
        + [1, 2, 4, 8, 16, 32, 64].map { $0 * gib }

    static func label(_ bytes: UInt64) -> String {
        bytes >= gib ? "\(bytes / gib)GiB" : "\(bytes / mib)MiB"
    }
}
