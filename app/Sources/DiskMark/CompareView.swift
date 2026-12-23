import SwiftUI

/// Two results of the history side by side, with the change from the older to the newer one.
struct CompareView: View {
    let older: HistoryEntry
    let newer: HistoryEntry
    let unit: DisplayUnit
    @Environment(\.dismiss) private var dismiss

    /// `entries` in any order.
    init(_ a: HistoryEntry, _ b: HistoryEntry, unit: DisplayUnit) {
        (older, newer) = a.date <= b.date ? (a, b) : (b, a)
        self.unit = unit
    }

    private struct Line: Identifiable {
        var name: String
        var direction: Direction
        var old: Measurement?
        var new: Measurement?
        var id: String { "\(direction.rawValue) \(name)" }
    }

    private var lines: [Line] {
        var names = older.rows.map(\.name)
        names += newer.rows.map(\.name).filter { !names.contains($0) }
        return Direction.allCases.flatMap { d in
            names.compactMap { name in
                let old = older.rows.first { $0.name == name }?.value(d)
                let new = newer.rows.first { $0.name == name }?.value(d)
                return old == nil && new == nil ? nil : Line(name: name, direction: d, old: old, new: new)
            }
        }
    }

    private var sameSettings: Bool {
        older.testSize == newer.testSize && older.runs == newer.runs
            && (older.mixLabel == nil || newer.mixLabel == nil || older.mixLabel == newer.mixLabel)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Compare Results").font(.title3.weight(.semibold))
            Grid(alignment: .trailing, horizontalSpacing: 22, verticalSpacing: 5) {
                GridRow(alignment: .bottom) {
                    Text(unit.label)
                        .foregroundStyle(.secondary)
                        .gridColumnAlignment(.leading)
                    title(older)
                    title(newer)
                    Text("Change").font(.headline)
                }
                ForEach(Direction.allCases, id: \.self) { d in
                    let group = lines.filter { $0.direction == d }
                    if !group.isEmpty {
                        Divider()
                        ForEach(group) { line in
                            GridRow {
                                Text("\(line.name) \(d.title)")
                                    .font(.callout.weight(.medium))
                                Text(line.old.map(unit.format) ?? "–")
                                Text(line.new.map(unit.format) ?? "–")
                                change(line)
                            }
                            .monospacedDigit()
                        }
                    }
                }
            }
            if !sameSettings {
                Label("The two tests used different settings, so they are not directly comparable.",
                      systemImage: "exclamationmark.triangle")
                    .font(.callout)
                    .foregroundStyle(.orange)
            }
            HStack {
                Spacer()
                Button("Close") { dismiss() }
                    .keyboardShortcut(.defaultAction)
            }
        }
        .padding(18)
        .frame(minWidth: 560)
    }

    private func title(_ e: HistoryEntry) -> some View {
        VStack(alignment: .trailing, spacing: 1) {
            Text(e.date, format: .dateTime.year().month().day().hour().minute()).font(.headline)
            Text(e.driveKey)
            Text("\(e.runs) × \(Sizes.label(e.testSize))")
        }
        .font(.caption)
        .foregroundStyle(.secondary)
    }

    @ViewBuilder
    private func change(_ line: Line) -> some View {
        if let old = line.old.map(unit.value), let new = line.new.map(unit.value), old > 0 {
            let pct = (new - old) / old * 100
            // Less latency is better; more of anything else is.
            let better = unit == .micros ? pct < 0 : pct > 0
            Text(String(format: "%+.1f %%", pct))
                // Runs of the same drive differ by a few percent anyway.
                .foregroundStyle(abs(pct) < 5 ? Color.secondary : (better ? Color.green : Color.red))
        } else {
            Text("–").foregroundStyle(.secondary)
        }
    }
}
