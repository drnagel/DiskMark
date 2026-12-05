import AppKit
import Foundation
import UniformTypeIdentifiers

/// What is running: every test, or the test of one row.
enum RunTarget: Equatable {
    case all
    case row(Int)
}

/// The cell currently being measured.
struct ActiveCell: Equatable {
    var row: Int
    var direction: Direction
    var run: Int
    var runStarted: Date
}

private enum Keys {
    static let runs = "runs"
    static let testSize = "testSize"
    static let unit = "unit"
    static let profile = "profile"
    static let nvme = "nvme"
    static let data = "data"
    static let mode = "mode"
    static let measure = "measureSecs"
    static let interval = "intervalSecs"
    static let volume = "volume"
}

@MainActor
final class BenchmarkStore: ObservableObject {
    // MARK: Settings (saved)

    @Published var runs: Int { didSet { save(runs, Keys.runs) } }
    @Published var testSize: UInt64 { didSet { save(Int(testSize), Keys.testSize) } }
    @Published var unit: DisplayUnit { didSet { save(unit.rawValue, Keys.unit) } }
    @Published var profile: Profile { didSet { save(profile.rawValue, Keys.profile); reloadTests() } }
    @Published var nvme: Bool { didSet { save(nvme, Keys.nvme); reloadTests() } }
    @Published var data: TestData { didSet { save(data.rawValue, Keys.data) } }
    @Published var mode: TestMode { didSet { save(mode.rawValue, Keys.mode) } }
    @Published var measureSecs: Double { didSet { save(measureSecs, Keys.measure) } }
    @Published var intervalSecs: Double { didSet { save(intervalSecs, Keys.interval) } }
    @Published var selectedVolumeID: String? { didSet { save(selectedVolumeID, Keys.volume) } }

    static let measureChoices: [Double] = [5, 10, 20, 30, 60]
    static let intervalChoices: [Double] = [0, 1, 3, 5, 10, 30, 60]

    // MARK: State

    @Published private(set) var volumes: [TestableVolume] = []
    /// Test names of the current profile, one per row ("SEQ1M Q8T1").
    @Published private(set) var tests: [String] = []
    @Published private(set) var read: [Measurement?] = []
    @Published private(set) var write: [Measurement?] = []
    @Published private(set) var running: RunTarget?
    @Published private(set) var active: ActiveCell?
    @Published private(set) var status = ""
    @Published var comment = ""
    @Published var errorMessage: String?

    private var specs: [TestSpec?] = []
    private var lastConfig: BenchmarkConfig?
    private var lastVolume: VolumeInfo?
    private var lastStarted: UInt64 = 0
    private var currentRun: BenchmarkRun?

    init() {
        let d = UserDefaults.standard
        runs = (d.object(forKey: Keys.runs) as? Int).map { min(max($0, 1), 9) } ?? 5
        let size = (d.object(forKey: Keys.testSize) as? Int).map(UInt64.init) ?? Sizes.gib
        testSize = Sizes.testSizes.contains(size) ? size : Sizes.gib
        unit = d.string(forKey: Keys.unit).flatMap(DisplayUnit.init) ?? .mbs
        profile = d.string(forKey: Keys.profile).flatMap(Profile.init) ?? .standard
        nvme = d.bool(forKey: Keys.nvme)
        data = d.string(forKey: Keys.data).flatMap(TestData.init) ?? .random
        mode = d.string(forKey: Keys.mode).flatMap(TestMode.init) ?? .readWrite
        measureSecs = (d.object(forKey: Keys.measure) as? Double) ?? 5
        intervalSecs = (d.object(forKey: Keys.interval) as? Double) ?? 5
        selectedVolumeID = d.string(forKey: Keys.volume)
        reloadTests()
        refreshVolumes()

        let center = NSWorkspace.shared.notificationCenter
        for name in [NSWorkspace.didMountNotification, NSWorkspace.didUnmountNotification, NSWorkspace.didRenameVolumeNotification] {
            center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor in self?.refreshVolumes() }
            }
        }
    }

    private func save(_ value: Any?, _ key: String) {
        UserDefaults.standard.set(value, forKey: key)
    }

    // MARK: Derived

    var selectedVolume: TestableVolume? {
        volumes.first { $0.id == selectedVolumeID } ?? volumes.first
    }

    var windowTitle: String {
        status.isEmpty ? "DiskMark" : "DiskMark - \(status)"
    }

    var hasResults: Bool {
        read.contains { $0 != nil } || write.contains { $0 != nil }
    }

    func value(row: Int, _ direction: Direction) -> Measurement? {
        let column = direction == .read ? read : write
        return row < column.count ? column[row] : nil
    }

    // MARK: Actions

    func reloadTests() {
        guard running == nil else { return }
        tests = CoreBridge.profileTests(profile, nvme: nvme)
        clearResults()
    }

    func clearResults() {
        read = Array(repeating: nil, count: tests.count)
        write = Array(repeating: nil, count: tests.count)
        specs = Array(repeating: nil, count: tests.count)
    }

    func refreshVolumes() {
        do {
            volumes = try CoreBridge.volumes()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    /// Starts a run, or stops the one in progress.
    func toggle(_ target: RunTarget) {
        if running != nil {
            stop()
        } else {
            start(target)
        }
    }

    func stop() {
        currentRun?.cancel()
        status = "Stopping..."
    }

    private func start(_ target: RunTarget) {
        refreshVolumes()
        guard let volume = selectedVolume else {
            errorMessage = "There is no volume to test."
            return
        }
        guard volume.writable else {
            errorMessage = "You cannot create files on \(volume.volume.name)."
            return
        }
        let needed = testSize + 64 * Sizes.mib
        if volume.volume.freeBytes < needed {
            errorMessage = "There is not enough free space on \(volume.volume.name) for a \(Sizes.label(testSize)) test."
            return
        }

        let rows: [Int]
        switch target {
        case .all: rows = Array(tests.indices)
        case .row(let r): rows = [r]
        }
        for r in rows {
            for d in Direction.allCases where mode.includes(d) {
                setValue(nil, row: r, d)
            }
        }

        let request = RunRequest(
            profile: profile.rawValue,
            nvme: nvme,
            tests: rows.map { tests[$0] },
            testSize: testSize,
            runs: UInt32(runs),
            measureSecs: measureSecs,
            intervalSecs: intervalSecs,
            data: data.rawValue,
            read: mode.includes(.read),
            write: mode.includes(.write)
        )
        let run = BenchmarkRun()
        currentRun = run
        running = target
        status = "Starting..."
        let targetDir = volume.targetDir

        let onEvent: @MainActor @Sendable (CoreEvent) -> Void = { [weak self] event in
            self?.handle(event, rows: rows)
        }
        let onFinish: @MainActor @Sendable (Result<RunEnvelope, Error>) -> Void = { [weak self] outcome in
            self?.finish(outcome, rows: rows)
        }
        Task.detached(priority: .userInitiated) {
            let outcome = Result { try run.run(request: request, targetDir: targetDir) { event in
                Task { @MainActor in onEvent(event) }
            } }
            await onFinish(outcome)
        }
    }

    private func setValue(_ m: Measurement?, row: Int, _ direction: Direction) {
        guard row < tests.count else { return }
        switch direction {
        case .read: read[row] = m
        case .write: write[row] = m
        }
    }

    private func handle(_ event: CoreEvent, rows: [Int]) {
        guard running != nil else { return }
        let row = event.test.flatMap { $0 < rows.count ? rows[$0] : nil }
        switch event.type {
        case "preparing":
            let total = max(event.total ?? 1, 1)
            let pct = Int((event.written ?? 0) * 100 / total)
            status = "Preparing test file... \(pct)%"
            active = nil
        case "waiting":
            status = "Interval Time \(Int(event.seconds ?? 0)) sec"
            active = nil
        case "test_started":
            guard let row, let d = event.direction else { return }
            active = ActiveCell(row: row, direction: d, run: 1, runStarted: Date())
            status = "\(tests[row]) [\(d.title)] (1/\(runs))"
        case "run_completed":
            guard let row, let d = event.direction, let m = event.measurement, let n = event.run else { return }
            if let current = value(row: row, d), current.bytesPerSecond >= m.bytesPerSecond {
                // Keep the best so far.
            } else {
                setValue(m, row: row, d)
            }
            let next = Int(n) + 1
            if next <= runs {
                active = ActiveCell(row: row, direction: d, run: next, runStarted: Date())
                status = "\(tests[row]) [\(d.title)] (\(next)/\(runs))"
            }
        case "test_completed":
            guard let row, let d = event.direction, let best = event.best else { return }
            setValue(best, row: row, d)
            active = nil
        default:
            break
        }
    }

    private func finish(_ outcome: Result<RunEnvelope, Error>, rows: [Int]) {
        currentRun = nil
        running = nil
        active = nil
        status = ""
        switch outcome {
        case .failure(let error):
            errorMessage = error.localizedDescription
        case .success(let envelope):
            if let result = envelope.result {
                lastConfig = result.config
                lastVolume = result.volume
                lastStarted = result.startedUnix
                for (i, r) in result.results.enumerated() where i < rows.count {
                    let row = rows[i]
                    specs[row] = r.spec
                    if let m = r.read { read[row] = m }
                    if let m = r.write { write[row] = m }
                }
                refreshVolumes()
            } else if envelope.cancelled != true, let message = envelope.error {
                errorMessage = message
            }
        }
    }

    // MARK: Report

    /// Text report of every result shown in the window, plus the comment.
    func reportText() -> String? {
        guard var config = lastConfig, let volume = lastVolume else { return nil }
        var results: [TestResult] = []
        for row in tests.indices {
            guard let spec = specs[row], read[row] != nil || write[row] != nil else { continue }
            results.append(TestResult(spec: spec, read: read[row], write: write[row]))
        }
        guard !results.isEmpty else { return nil }
        config.tests = results.map(\.spec)
        config.read = results.contains { $0.read != nil }
        config.write = results.contains { $0.write != nil }
        let combined = BenchmarkResult(config: config, volume: volume, results: results, startedUnix: lastStarted, durationSecs: 0)
        var text = CoreBridge.report(for: combined)
        let note = comment.trimmingCharacters(in: .whitespacesAndNewlines)
        if !note.isEmpty { text += "Comment: \(note)\n" }
        return text
    }

    func copyReport() {
        guard let text = reportText() else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    func saveReport() {
        guard let text = reportText() else { return }
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.plainText]
        let stamp = DateFormatter()
        stamp.dateFormat = "yyyyMMdd-HHmmss"
        panel.nameFieldStringValue = "DiskMark-\(stamp.string(from: Date())).txt"
        if panel.runModal() == .OK, let url = panel.url {
            do {
                try text.write(to: url, atomically: true, encoding: .utf8)
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }
}
