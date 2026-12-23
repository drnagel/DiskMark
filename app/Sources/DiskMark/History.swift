import AppKit
import Foundation
import SwiftUI
import UniformTypeIdentifiers

/// One finished benchmark, kept in the history.
struct HistoryEntry: Codable, Identifiable, Equatable {
    struct Row: Codable, Equatable {
        var name: String
        var read: Measurement?
        var write: Measurement?
        var mix: Measurement?

        func value(_ d: Direction) -> Measurement? {
            switch d {
            case .read: return read
            case .write: return write
            case .mix: return mix
            }
        }
    }

    var id = UUID()
    var date: Date
    var volumeName: String
    var driveModel: String?
    var profile: String
    var testSize: UInt64
    var runs: Int
    /// "R70%/W30%" when the mix test ran.
    var mixLabel: String?
    var rows: [Row]
    var comment: String
    /// The CrystalDiskMark-style text report of this run.
    var report: String
    var startTemperature: Int?
    var maxTemperature: Int?
    var throttled: Bool

    /// Entries are grouped by drive model, or by volume when the drive is not known.
    var driveKey: String { driveModel ?? volumeName }

    var columns: [Direction] {
        Direction.allCases.filter { d in rows.contains { $0.value(d) != nil } }
    }
}

/// The history of results, stored in ~/Library/Application Support/DiskMark/history.json.
@MainActor
final class HistoryStore: ObservableObject {
    @Published private(set) var entries: [HistoryEntry] = []

    static let limit = 1000

    private let url: URL? = {
        guard let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first else { return nil }
        return base.appendingPathComponent("DiskMark", isDirectory: true).appendingPathComponent("history.json")
    }()

    private static let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.dateDecodingStrategy = .iso8601
        return d
    }()

    private static let encoder: JSONEncoder = {
        let e = JSONEncoder()
        e.dateEncodingStrategy = .iso8601
        e.outputFormatting = [.prettyPrinted, .sortedKeys]
        return e
    }()

    init() {
        guard let url, let data = try? Data(contentsOf: url) else { return }
        entries = (try? Self.decoder.decode([HistoryEntry].self, from: data)) ?? []
    }

    /// Drives that have entries, most recently tested first.
    var driveKeys: [String] {
        var seen = Set<String>()
        return entries.compactMap { seen.insert($0.driveKey).inserted ? $0.driveKey : nil }
    }

    func add(result: BenchmarkResult, report: String, comment: String) {
        let rows = result.results.map { r in
            HistoryEntry.Row(name: r.spec.name, read: r.read, write: r.write, mix: r.mix)
        }
        guard !rows.isEmpty else { return }
        let config = result.config
        var profile = Profile(rawValue: config.profile ?? "")?.title ?? String(localized: "Custom")
        if config.nvme { profile += " [NVMe SSD]" }
        let note = comment.trimmingCharacters(in: .whitespacesAndNewlines)
        let entry = HistoryEntry(
            date: Date(timeIntervalSince1970: TimeInterval(result.startedUnix)),
            volumeName: result.volume.name,
            driveModel: result.drive?.drive.model,
            profile: profile,
            testSize: config.testSize,
            runs: Int(config.runs),
            mixLabel: config.mix == true ? MixRatio.label(config.mixReadPercent ?? 70) : nil,
            rows: rows,
            comment: note,
            report: note.isEmpty ? report : report + "Comment: \(note)\n",
            startTemperature: result.drive?.drive.temperatureCelsius,
            maxTemperature: result.drive?.maxTemperatureCelsius,
            throttled: result.drive?.throttled ?? false
        )
        entries.insert(entry, at: 0)
        if entries.count > Self.limit { entries.removeLast(entries.count - Self.limit) }
        persist()
    }

    func remove(_ ids: Set<HistoryEntry.ID>) {
        entries.removeAll { ids.contains($0.id) }
        persist()
    }

    func removeAll() {
        entries.removeAll()
        persist()
    }

    private func persist() {
        guard let url else { return }
        do {
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            try Self.encoder.encode(entries).write(to: url, options: .atomic)
        } catch {
            NSLog("DiskMark: could not save the history: \(error.localizedDescription)")
        }
    }
}

// MARK: - Window

/// Window > History: past results of each drive, newest first.
struct HistoryView: View {
    @EnvironmentObject private var store: BenchmarkStore
    @ObservedObject var history: HistoryStore
    @State private var driveFilter = ""
    @State private var selection = Set<HistoryEntry.ID>()
    @State private var confirmClear = false
    @State private var comparing = false
    @State private var exportError: String?

    private var shown: [HistoryEntry] {
        driveFilter.isEmpty ? history.entries : history.entries.filter { $0.driveKey == driveFilter }
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                Picker("Drive", selection: $driveFilter) {
                    Text("All Drives").tag("")
                    ForEach(history.driveKeys, id: \.self) { Text($0).tag($0) }
                }
                .frame(maxWidth: 320)
                Spacer()
                Text("Values in \(store.unit.label)")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            }
            .padding(10)
            Divider()
            if shown.isEmpty {
                VStack(spacing: 6) {
                    Image(systemName: "clock.arrow.circlepath")
                        .font(.system(size: 32))
                        .foregroundStyle(.secondary)
                    Text("No results yet")
                        .font(.headline)
                    Text("Every finished benchmark is saved here.")
                        .foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                List(selection: $selection) {
                    ForEach(shown) { entry in
                        HistoryRowView(entry: entry, unit: store.unit)
                            .tag(entry.id)
                            .contextMenu { menu(for: entry) }
                    }
                }
                .onDeleteCommand { history.remove(selection) }
            }
            Divider()
            HStack {
                Text("Results: \(shown.count)")
                    .font(.callout)
                    .foregroundStyle(.secondary)
                Spacer()
                Button("Compare") { comparing = true }
                    .disabled(comparison == nil)
                    .help("Compares the two selected results, or the selected one with the previous result of its drive")
                Button("Export CSV…") { exportCSV() }
                    .disabled(shown.isEmpty)
                    .help("Saves the selected results, or all those shown, for a spreadsheet")
                Button("Copy Report") { copy(selectedEntries.first) }
                    .disabled(selectedEntries.count != 1)
                Button("Delete") { history.remove(selection) }
                    .disabled(selection.isEmpty)
                Button("Clear History…") { confirmClear = true }
                    .disabled(history.entries.isEmpty)
            }
            .padding(10)
        }
        .frame(minWidth: 720, minHeight: 380)
        // What is no longer shown must not be compared, exported or deleted.
        .onChange(of: driveFilter) { _ in selection = [] }
        .sheet(isPresented: $comparing) {
            if let pair = comparison {
                CompareView(pair.0, pair.1, unit: store.unit)
            }
        }
        .alert("DiskMark", isPresented: Binding(get: { exportError != nil }, set: { if !$0 { exportError = nil } })) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(exportError ?? "")
        }
        .confirmationDialog("Delete all saved results?", isPresented: $confirmClear) {
            Button("Delete All", role: .destructive) { history.removeAll() }
        } message: {
            Text("This cannot be undone.")
        }
    }

    private var selectedEntries: [HistoryEntry] {
        history.entries.filter { selection.contains($0.id) }
    }

    /// The two selected results, or the selected one and the latest earlier result of the same
    /// drive that has a test in common.
    private var comparison: (HistoryEntry, HistoryEntry)? {
        let chosen = selectedEntries
        if chosen.count == 2 { return (chosen[0], chosen[1]) }
        guard chosen.count == 1, let entry = chosen.first else { return nil }
        let tests = Set(entry.rows.map(\.name))
        let earlier = history.entries.filter {
            $0.driveKey == entry.driveKey && $0.date < entry.date && !tests.isDisjoint(with: $0.rows.map(\.name))
        }
        return earlier.max { $0.date < $1.date }.map { ($0, entry) }
    }

    @ViewBuilder
    private func menu(for entry: HistoryEntry) -> some View {
        Button("Copy Report") { copy(entry) }
        Divider()
        Button("Delete") { history.remove([entry.id]) }
    }

    private func exportCSV() {
        let entries = selectedEntries.isEmpty ? shown : selectedEntries
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.commaSeparatedText]
        panel.nameFieldStringValue = "DiskMark-History.csv"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do {
            // The byte order mark makes Excel read accents correctly.
            try ("\u{FEFF}" + HistoryCSV.text(entries)).write(to: url, atomically: true, encoding: .utf8)
        } catch {
            exportError = error.localizedDescription
        }
    }

    private func copy(_ entry: HistoryEntry?) {
        guard let entry else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(entry.report, forType: .string)
    }
}

private struct HistoryRowView: View {
    let entry: HistoryEntry
    let unit: DisplayUnit

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline) {
                Text(entry.date, format: .dateTime.year().month().day().hour().minute())
                    .font(.headline)
                Text(entry.driveKey)
                    .foregroundStyle(.secondary)
                Spacer()
                if entry.throttled {
                    Label("Throttled", systemImage: "thermometer.high")
                        .labelStyle(.titleAndIcon)
                        .font(.caption)
                        .foregroundStyle(.orange)
                }
                if let t = entry.startTemperature {
                    let top = entry.maxTemperature ?? t
                    Text(top > t ? "\(t)–\(top) °C" : "\(t) °C")
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
            }
            Text(subtitle)
                .font(.caption)
                .foregroundStyle(.secondary)
            Grid(alignment: .trailing, horizontalSpacing: 18, verticalSpacing: 1) {
                GridRow {
                    Text("").gridColumnAlignment(.leading)
                    ForEach(entry.columns, id: \.self) { d in
                        Text(d == .mix ? "\(d.title) \(entry.mixLabel ?? "")" : d.title)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.secondary)
                    }
                }
                ForEach(Array(entry.rows.enumerated()), id: \.offset) { _, row in
                    GridRow {
                        Text(row.name)
                            .font(.caption.weight(.medium))
                            .gridColumnAlignment(.leading)
                        ForEach(entry.columns, id: \.self) { d in
                            Text(row.value(d).map { unit.format($0) } ?? "–")
                                .font(.callout.monospacedDigit())
                        }
                    }
                }
            }
            if !entry.comment.isEmpty {
                Text(entry.comment)
                    .font(.callout)
                    .italic()
            }
        }
        .padding(.vertical, 4)
    }

    private var subtitle: String {
        var parts = [entry.profile, "\(entry.runs) × \(Sizes.label(entry.testSize))", entry.volumeName]
        if let mix = entry.mixLabel { parts.append("Mix \(mix)") }
        return parts.joined(separator: " · ")
    }
}
