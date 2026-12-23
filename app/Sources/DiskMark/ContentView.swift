import SwiftUI

/// The main window, laid out like CrystalDiskMark: settings row, then one row per test with
/// a green button and Read / Write (/ Mix) result cells, then warnings and a comment line.
struct ContentView: View {
    @EnvironmentObject private var store: BenchmarkStore

    private var isRunning: Bool { store.running != nil }

    /// 640 points with two result columns, wider with the mix column.
    static func width(columns: Int) -> CGFloat {
        columns > 2 ? 820 : 640
    }

    var body: some View {
        VStack(spacing: 6) {
            topRow
            header
            ForEach(Array(store.tests.enumerated()), id: \.offset) { row, name in
                testRow(row: row, name: name)
            }
            warnings
            footer
        }
        .padding(8)
        .frame(width: Self.width(columns: store.columns.count))
        .fixedSize(horizontal: false, vertical: true)
        .navigationTitle(store.windowTitle)
        .alert("DiskMark", isPresented: Binding(
            get: { store.errorMessage != nil },
            set: { if !$0 { store.errorMessage = nil } }
        )) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(store.errorMessage ?? "")
        }
    }

    // MARK: Rows

    private var topRow: some View {
        HStack(spacing: 6) {
            Button {
                store.toggle(.all)
            } label: {
                Text(store.running == .all ? "Stop" : "All")
                    .font(.system(size: 18, weight: .bold))
            }
            .buttonStyle(TestButtonStyle(isStop: store.running == .all))
            .disabled(isRunning && store.running != .all)
            .frame(width: Theme.buttonWidth, height: 40)
            .keyboardShortcut(.return, modifiers: .command)
            .help("Run every test (⌘↩)")

            HStack(spacing: 6) {
                Picker("Runs", selection: $store.runs) {
                    ForEach(1...9, id: \.self) { Text("\($0)").tag($0) }
                }
                .frame(width: 56)
                .help("Number of runs per test; the best one is kept")

                Picker("Test Size", selection: $store.testSize) {
                    ForEach(Sizes.testSizes, id: \.self) { Text(Sizes.label($0)).tag($0) }
                }
                .frame(width: 84)
                .help("Size of the test file")

                Picker("Volume", selection: Binding(
                    get: { store.selectedVolume?.id ?? "" },
                    set: { store.selectedVolumeID = $0 }
                )) {
                    ForEach(store.volumes) { v in
                        Text(v.volume.summary).tag(v.id)
                    }
                }
                .help("Volume to test")

                Picker("Unit", selection: $store.unit) {
                    ForEach(DisplayUnit.allCases) { Text($0.label).tag($0) }
                }
                .frame(width: 76)
                .help("Unit of the results")
            }
            .labelsHidden()
            .disabled(isRunning)
        }
    }

    private var header: some View {
        HStack(spacing: 6) {
            Color.clear.frame(width: Theme.buttonWidth, height: 1)
            ForEach(store.columns, id: \.self) { d in
                Text("\(d.title) (\(store.unit.label))")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(store.measures(d) ? .primary : .tertiary)
                    .frame(maxWidth: .infinity)
                    .help(d == .mix ? Text("Reads and writes mixed: \(MixRatio.label(store.mixRead))") : Text(""))
            }
        }
    }

    private func testRow(row: Int, name: String) -> some View {
        let parts = name.split(separator: " ", maxSplits: 1).map(String.init)
        let isThisRow = store.running == .row(row)
        return HStack(spacing: 6) {
            Button {
                store.toggle(.row(row))
            } label: {
                if isThisRow {
                    Text("Stop")
                } else {
                    VStack(spacing: 1) {
                        Text(parts.first ?? name)
                        Text(parts.count > 1 ? parts[1] : "").font(.system(size: 13, weight: .bold))
                    }
                }
            }
            .buttonStyle(TestButtonStyle(isStop: isThisRow))
            .disabled(isRunning && !isThisRow)
            .frame(width: Theme.buttonWidth)
            .help("Run \(name) only")

            ForEach(store.columns, id: \.self) { d in
                let m = store.value(row: row, d)
                ValueCell(
                    measurement: m,
                    unit: store.unit,
                    activeSince: store.active.flatMap { $0.row == row && $0.direction == d ? $0.runStarted : nil },
                    measureSecs: store.measureSecs
                )
                .opacity(store.measures(d) ? 1 : 0.45)
                .help(m.map { Text($0.latencySummary) } ?? Text(""))
            }
        }
        .frame(height: Theme.rowHeight)
    }

    /// Low Power Mode, battery, load, snapshots, and what went wrong during the last run.
    @ViewBuilder
    private var warnings: some View {
        let items = warningItems
        if !items.isEmpty {
            // Side by side when they fit, else one per line.
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 14) { warningLabels(items) }
                VStack(alignment: .leading, spacing: 2) { warningLabels(items) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .font(.callout)
            .foregroundStyle(Color.orange)
            .lineLimit(1)
            .padding(.horizontal, 4)
        }
    }

    private func warningLabels(_ items: [WarningItem]) -> some View {
        ForEach(items, id: \.text) { item in
            Label(item.text, systemImage: item.icon)
                .help(item.help)
        }
    }

    private struct WarningItem {
        var icon: String
        var text: String
        var help: String
    }

    private var warningItems: [WarningItem] {
        var items: [WarningItem] = []
        if let report = store.lastDrive, report.throttled {
            items.append(WarningItem(
                icon: "thermometer.high",
                text: String(localized: "The drive throttled \(Int(report.throttleEvents)) times"),
                help: String(localized: "The drive slowed itself down to cool off during the test, so some results are lower than the drive's real speed.")
            ))
        }
        for n in store.notices {
            items.append(WarningItem(icon: "exclamationmark.triangle", text: n.localizedMessage, help: n.help))
        }
        if !isRunning {
            for c in store.conditions {
                let icon: String
                switch c.kind {
                case "snapshots": icon = "clock.arrow.circlepath"
                case "battery": icon = "battery.25"
                case "high_load": icon = "gauge.high"
                default: icon = "leaf"
                }
                items.append(WarningItem(icon: icon, text: c.localizedMessage, help: c.help))
            }
        }
        return items
    }

    private var footer: some View {
        HStack(spacing: 8) {
            TextField("Comment", text: $store.comment)
                .textFieldStyle(.roundedBorder)
                .font(.system(size: 14))
            driveLabel
        }
        .padding(.top, 2)
    }

    /// "APPLE SSD AP0256Z · 38 °C", or the file system and device when the drive is unknown.
    @ViewBuilder
    private var driveLabel: some View {
        if let v = store.selectedVolume {
            let fs = "\(v.volume.fsType.uppercased()) · \(v.volume.device)"
            if let d = store.drive {
                HStack(spacing: 6) {
                    Text(d.model)
                        .lineLimit(1)
                        .truncationMode(.middle)
                    if let t = store.temperature {
                        Text("\(t) °C")
                            .monospacedDigit()
                            .foregroundStyle(temperatureColor(t, drive: d))
                    }
                }
                .font(.caption)
                .foregroundStyle(.secondary)
                .help("\(d.details)\n\(fs)\n\(v.targetDir)")
            } else {
                Text(fs)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .help(v.targetDir)
            }
        }
    }

    private func temperatureColor(_ t: Int, drive: DriveInfo) -> Color {
        let warning = drive.warningTemperatureCelsius ?? 70
        if t >= warning { return .red }
        if t >= warning - 10 { return .orange }
        return .secondary
    }
}
