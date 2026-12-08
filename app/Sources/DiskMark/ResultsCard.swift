import AppKit
import SwiftUI

/// Everything the results image shows.
struct ResultsCardData {
    var tests: [String]
    var columns: [Direction]
    var rows: [[Direction: Measurement]]
    var unit: DisplayUnit
    var mixLabel: String
    var settings: String
    var profile: String
    var drive: String?
    var comment: String
    var date: Date
}

/// The results as a picture (File > Save Image, Edit > Copy Image): the window's grid without
/// menus, plus the settings, the drive and the date, so it can be shared on its own.
struct ResultsCard: View {
    let data: ResultsCardData

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text("DiskMark")
                    .font(.system(size: 20, weight: .bold))
                Text(data.settings)
                    .font(.system(size: 13))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                Spacer()
                Text(data.date, format: .dateTime.year().month().day().hour().minute())
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
            }
            Text(data.profile)
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(.secondary)
            HStack(spacing: 6) {
                Color.clear.frame(width: Theme.buttonWidth, height: 1)
                ForEach(data.columns, id: \.self) { d in
                    Text("\(d.title) (\(data.unit.label))")
                        .font(.system(size: 15, weight: .semibold))
                        .frame(maxWidth: .infinity)
                }
            }
            ForEach(Array(data.tests.enumerated()), id: \.offset) { row, name in
                HStack(spacing: 6) {
                    TestLabel(name: name)
                        .frame(width: Theme.buttonWidth)
                    ForEach(data.columns, id: \.self) { d in
                        ValueCell(measurement: data.rows[row][d], unit: data.unit, activeSince: nil, measureSecs: 5)
                    }
                }
                .frame(height: Theme.rowHeight)
            }
            if !data.comment.isEmpty {
                Text(data.comment)
                    .font(.system(size: 14))
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(RoundedRectangle(cornerRadius: 4).fill(Theme.cellBackground))
                    .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(Theme.cellBorder))
            }
            HStack {
                if let drive = data.drive {
                    Text(drive)
                }
                Spacer()
                Text("github.com/drnagel/DiskMark")
            }
            .font(.system(size: 11))
            .foregroundStyle(.secondary)
        }
        .padding(12)
        .frame(width: ContentView.width(columns: data.columns.count))
        .background(Color(nsColor: .windowBackgroundColor))
    }

    /// Renders the card at twice the screen resolution, in the app's light or dark look.
    @MainActor
    static func render(_ data: ResultsCardData) -> NSImage? {
        let appearance = NSApp.effectiveAppearance
        let dark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        var image: NSImage?
        appearance.performAsCurrentDrawingAppearance {
            let renderer = ImageRenderer(content: ResultsCard(data: data)
                .environment(\.colorScheme, dark ? .dark : .light))
            renderer.scale = 2
            image = renderer.nsImage
        }
        return image
    }
}

/// A test name in the green button style, for the image (buttons cannot be rendered there).
struct TestLabel: View {
    let name: String

    var body: some View {
        let parts = name.split(separator: " ", maxSplits: 1).map(String.init)
        VStack(spacing: 1) {
            Text(parts.first ?? name)
            Text(parts.count > 1 ? parts[1] : "").font(.system(size: 13, weight: .bold))
        }
        .font(.system(size: 15, weight: .bold))
        .foregroundStyle(.white)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(
            RoundedRectangle(cornerRadius: 5)
                .fill(LinearGradient(colors: [Theme.buttonTop, Theme.buttonBottom], startPoint: .top, endPoint: .bottom))
        )
        .overlay(RoundedRectangle(cornerRadius: 5).strokeBorder(Theme.buttonBorder, lineWidth: 1))
    }
}

extension NSImage {
    var pngData: Data? {
        guard let tiff = tiffRepresentation, let rep = NSBitmapImageRep(data: tiff) else { return nil }
        return rep.representation(using: .png, properties: [:])
    }
}
