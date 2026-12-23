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
    static let mix = "mix"
    static let mixRead = "mixReadPercent"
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
    /// Adds CrystalDiskMark's "Mix" column: reads and writes interleaved.
    @Published var mixEnabled: Bool { didSet { save(mixEnabled, Keys.mix) } }
    /// Share of reads in the mix, in percent.
    @Published var mixRead: Int {
        didSet {
            save(mixRead, Keys.mixRead)
            if mixRead != oldValue { mix = Array(repeating: nil, count: tests.count) }
        }
    }
    @Published var measureSecs: Double { didSet { save(measureSecs, Keys.measure) } }
    @Published var intervalSecs: Double { didSet { save(intervalSecs, Keys.interval) } }
    @Published var selectedVolumeID: String? {
        didSet {
            save(selectedVolumeID, Keys.volume)
            if selectedVolumeID != oldValue { refreshDrive() }
        }
    }

    static let measureChoices: [Double] = [5, 10, 20, 30, 60]
    static let intervalChoices: [Double] = [0, 1, 3, 5, 10, 30, 60]

    // MARK: State

    @Published private(set) var volumes: [TestableVolume] = []
    /// Test names of the current profile, one per row ("SEQ1M Q8T1").
    @Published private(set) var tests: [String] = []
    @Published private(set) var read: [Measurement?] = []
    @Published private(set) var write: [Measurement?] = []
    @Published private(set) var mix: [Measurement?] = []
    @Published private(set) var running: RunTarget?
    @Published private(set) var active: ActiveCell?
    @Published private(set) var status = ""
    /// The drive behind the selected volume (nil while unknown or for network shares).
    @Published private(set) var drive: DriveInfo?
    /// Latest temperature reading of that drive, updated between tests.
    @Published private(set) var temperature: Int?
    /// Things that lower results right now (Low Power Mode, battery, snapshots).
    @Published private(set) var conditions: [Condition] = []
    /// How the drive behaved during the last run (heating, throttling).
    @Published private(set) var lastDrive: DriveReport?
    /// Signs that something disturbed the last run.
    @Published private(set) var notices: [Notice] = []
    @Published var comment = ""
    @Published var errorMessage: String?

    let history = HistoryStore()

    private var specs: [TestSpec?] = []
    private var lastConfig: BenchmarkConfig?
    private var lastVolume: VolumeInfo?
    private var lastStarted: UInt64 = 0
    private var currentRun: BenchmarkRun?
    private var driveGeneration = 0
    private var lastFinished = Date.distantPast
    /// Held while a benchmark runs, so macOS does not put the app to sleep (App Nap) or slow
    /// its disk requests when the window is covered, and the Mac does not go to sleep.
    private var activity: NSObjectProtocol?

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
        mixEnabled = d.bool(forKey: Keys.mix)
        let ratio = (d.object(forKey: Keys.mixRead) as? Int) ?? 70
        mixRead = MixRatio.choices.contains(ratio) ? ratio : 70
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
        // Low Power Mode and the power source change while the app is open.
        let local = NotificationCenter.default
        local.addObserver(forName: .NSProcessInfoPowerStateDidChange, object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in self?.refreshDrive() }
        }
        // The load of the Mac changes all the time: look again when the user comes back.
        local.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in self?.refreshDrive() }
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

    /// Result columns shown in the window.
    var columns: [Direction] {
        mixEnabled ? [.read, .write, .mix] : [.read, .write]
    }

    /// Whether a run measures this direction with the current settings.
    func measures(_ d: Direction) -> Bool {
        d == .mix ? mixEnabled : mode.includes(d)
    }

    var hasResults: Bool {
        [read, write, mix].contains { column in column.contains { $0 != nil } }
    }

    func value(row: Int, _ direction: Direction) -> Measurement? {
        let column: [Measurement?]
        switch direction {
        case .read: column = read
        case .write: column = write
        case .mix: column = mix
        }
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
        mix = Array(repeating: nil, count: tests.count)
        specs = Array(repeating: nil, count: tests.count)
        lastDrive = nil
        notices = []
    }

    func refreshVolumes() {
        do {
            volumes = try CoreBridge.volumes()
        } catch {
            errorMessage = error.localizedDescription
        }
        refreshDrive()
    }

    /// Reads the drive behind the selected volume and the current warnings, in the background.
    func refreshDrive() {
        guard running == nil, let volume = selectedVolume else {
            if selectedVolume == nil { drive = nil; temperature = nil; conditions = [] }
            return
        }
        driveGeneration += 1
        let generation = driveGeneration
        let device = volume.volume.device
        let mountPoint = volume.volume.mountPoint
        Task.detached(priority: .utility) {
            let info = CoreBridge.drive(device: device)
            let found = CoreBridge.conditions(mountPoint: mountPoint)
            await MainActor.run { [weak self] in
                guard let self, generation == self.driveGeneration, self.running == nil else { return }
                if self.drive?.bsdName != info?.bsdName { self.lastDrive = nil; self.notices = [] }
                self.drive = info
                self.temperature = info?.temperatureCelsius
                // Right after a benchmark the load is the benchmark's own.
                let ownLoad = Date().timeIntervalSince(self.lastFinished) < 120
                self.conditions = found.filter { !(ownLoad && $0.kind == "high_load") }
            }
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
        status = String(localized: "Stopping...")
    }

    private func start(_ target: RunTarget) {
        refreshVolumesQuietly()
        guard let volume = selectedVolume else {
            errorMessage = String(localized: "There is no volume to test.")
            return
        }
        guard volume.writable else {
            errorMessage = String(localized: "You cannot create files on \(volume.volume.name).")
            return
        }
        let needed = testSize + 64 * Sizes.mib
        if volume.volume.freeBytes < needed {
            errorMessage = String(localized: "There is not enough free space on \(volume.volume.name) for a \(Sizes.label(testSize)) test.")
            return
        }

        let rows: [Int]
        switch target {
        case .all: rows = Array(tests.indices)
        case .row(let r): rows = [r]
        }
        for r in rows {
            for d in Direction.allCases where measures(d) {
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
            write: mode.includes(.write),
            mix: mixEnabled,
            mixReadPercent: mixRead,
            monitorDrive: true
        )
        let run = BenchmarkRun()
        currentRun = run
        running = target
        lastDrive = nil
        notices = []
        activity = ProcessInfo.processInfo.beginActivity(options: .userInitiated, reason: "Measuring a drive")
        status = String(localized: "Starting...")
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

    /// Like refreshVolumes, without reading the drive again (the run will).
    private func refreshVolumesQuietly() {
        if let list = try? CoreBridge.volumes() { volumes = list }
    }

    private func setValue(_ m: Measurement?, row: Int, _ direction: Direction) {
        guard row < tests.count else { return }
        switch direction {
        case .read: read[row] = m
        case .write: write[row] = m
        case .mix: mix[row] = m
        }
    }

    private func label(_ d: Direction) -> String {
        d == .mix ? "\(d.title) \(MixRatio.label(mixRead))" : d.title
    }

    private func handle(_ event: CoreEvent, rows: [Int]) {
        guard running != nil else { return }
        let row = event.test.flatMap { $0 < rows.count ? rows[$0] : nil }
        switch event.type {
        case "preparing":
            let total = max(event.total ?? 1, 1)
            let pct = Int((event.written ?? 0) * 100 / total)
            status = String(localized: "Preparing test file... \(pct)%")
            active = nil
        case "waiting":
            status = String(localized: "Interval Time \(Int(event.seconds ?? 0)) sec")
            active = nil
        case "drive_status":
            if let t = event.temperatureCelsius { temperature = t }
        case "test_started":
            guard let row, let d = event.direction else { return }
            active = ActiveCell(row: row, direction: d, run: 1, runStarted: Date())
            status = "\(tests[row]) [\(label(d))] (1/\(runs))"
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
                status = "\(tests[row]) [\(label(d))] (\(next)/\(runs))"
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
        if let activity { ProcessInfo.processInfo.endActivity(activity) }
        activity = nil
        lastFinished = Date()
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
                lastDrive = result.drive
                notices = result.notices ?? []
                if let report = result.drive {
                    drive = report.drive
                    temperature = report.endTemperatureCelsius ?? temperature
                }
                for (i, r) in result.results.enumerated() where i < rows.count {
                    let row = rows[i]
                    specs[row] = r.spec
                    if let m = r.read { read[row] = m }
                    if let m = r.write { write[row] = m }
                    if let m = r.mix { mix[row] = m }
                }
                history.add(result: result, report: envelope.report ?? CoreBridge.report(for: result), comment: comment)
                refreshVolumes()
            } else if envelope.cancelled != true, let message = envelope.error {
                errorMessage = message
            }
        }
    }

    // MARK: Report

    /// The results shown in the window as one combined result (rows run separately included).
    private func combinedResult() -> BenchmarkResult? {
        guard var config = lastConfig, let volume = lastVolume else { return nil }
        var results: [TestResult] = []
        for row in tests.indices {
            guard let spec = specs[row], read[row] != nil || write[row] != nil || mix[row] != nil else { continue }
            results.append(TestResult(spec: spec, read: read[row], write: write[row], mix: mix[row]))
        }
        guard !results.isEmpty else { return nil }
        config.tests = results.map(\.spec)
        config.read = results.contains { $0.read != nil }
        config.write = results.contains { $0.write != nil }
        config.mix = results.contains { $0.mix != nil }
        config.mixReadPercent = mixRead
        return BenchmarkResult(config: config, volume: volume, results: results, startedUnix: lastStarted,
                               durationSecs: 0, drive: lastDrive, notices: notices)
    }

    /// Text report of every result shown in the window, plus the comment.
    func reportText() -> String? {
        guard let combined = combinedResult() else { return nil }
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

    private static func stamp() -> String {
        let f = DateFormatter()
        f.dateFormat = "yyyyMMdd-HHmmss"
        return f.string(from: Date())
    }

    func saveReport() {
        guard let text = reportText() else { return }
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.plainText]
        panel.nameFieldStringValue = "DiskMark-\(Self.stamp()).txt"
        if panel.runModal() == .OK, let url = panel.url {
            do {
                try text.write(to: url, atomically: true, encoding: .utf8)
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }

    // MARK: Image

    /// What the results image shows.
    func cardData() -> ResultsCardData {
        let volume = selectedVolume?.volume
        var settings = "\(runs) × \(Sizes.label(testSize))"
        if let volume { settings += " · \(volume.summary)" }
        var profileText = profile.title + (nvme ? " [NVMe SSD]" : "")
        if mixEnabled { profileText += " · Mix \(MixRatio.label(mixRead))" }
        var driveText: String?
        if let d = lastDrive?.drive ?? drive {
            driveText = "\(d.model) · \(d.interface)"
            if let report = lastDrive, let start = report.drive.temperatureCelsius {
                let top = report.maxTemperatureCelsius ?? start
                driveText! += top > start ? " · \(start)–\(top) °C" : " · \(start) °C"
            } else if let t = temperature {
                driveText! += " · \(t) °C"
            }
        }
        let rows = tests.indices.map { row in
            Dictionary(uniqueKeysWithValues: columns.compactMap { d in value(row: row, d).map { (d, $0) } })
        }
        return ResultsCardData(tests: tests, columns: columns, rows: rows, unit: unit, mixLabel: MixRatio.label(mixRead),
                               settings: settings, profile: profileText, drive: driveText,
                               comment: comment.trimmingCharacters(in: .whitespacesAndNewlines),
                               date: Date())
    }

    func copyImage() {
        guard let image = ResultsCard.render(cardData()) else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.writeObjects([image])
    }

    func saveImage() {
        guard let image = ResultsCard.render(cardData()), let png = image.pngData else { return }
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.png]
        panel.nameFieldStringValue = "DiskMark-\(Self.stamp()).png"
        if panel.runModal() == .OK, let url = panel.url {
            do {
                try png.write(to: url)
            } catch {
                errorMessage = error.localizedDescription
            }
        }
    }
}
