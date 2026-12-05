import SwiftUI

/// The main window, laid out like CrystalDiskMark: settings row, then one row per test with
/// a green button and Read / Write result cells, then a comment line.
struct ContentView: View {
    @EnvironmentObject private var store: BenchmarkStore

    private var isRunning: Bool { store.running != nil }

    var body: some View {
        VStack(spacing: 6) {
            topRow
            header
            ForEach(Array(store.tests.enumerated()), id: \.offset) { row, name in
                testRow(row: row, name: name)
            }
            footer
        }
        .padding(8)
        .frame(width: 640)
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

            VStack(spacing: 4) {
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
    }

    private var header: some View {
        HStack(spacing: 6) {
            Color.clear.frame(width: Theme.buttonWidth, height: 1)
            ForEach(Direction.allCases, id: \.self) { d in
                Text("\(d.title) (\(store.unit.label))")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(store.mode.includes(d) ? .primary : .tertiary)
                    .frame(maxWidth: .infinity)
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

            ForEach(Direction.allCases, id: \.self) { d in
                ValueCell(
                    measurement: store.value(row: row, d),
                    unit: store.unit,
                    activeSince: store.active.flatMap { $0.row == row && $0.direction == d ? $0.runStarted : nil },
                    measureSecs: store.measureSecs
                )
                .opacity(store.mode.includes(d) ? 1 : 0.45)
            }
        }
        .frame(height: Theme.rowHeight)
    }

    private var footer: some View {
        HStack(spacing: 6) {
            TextField("Comment", text: $store.comment)
                .textFieldStyle(.roundedBorder)
                .font(.system(size: 14))
            if let v = store.selectedVolume {
                Text("\(v.volume.fsType.uppercased()) · \(v.volume.device)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .help(v.targetDir)
            }
        }
        .padding(.top, 2)
    }
}
