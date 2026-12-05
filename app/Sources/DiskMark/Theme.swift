import AppKit
import SwiftUI

/// Look of the window, in the spirit of CrystalDiskMark's default theme: green test
/// buttons, white result cells with a meter bar and large numbers.
enum Theme {
    static let buttonTop = Color(red: 0.36, green: 0.74, blue: 0.33)
    static let buttonBottom = Color(red: 0.13, green: 0.52, blue: 0.16)
    static let buttonBorder = Color(red: 0.08, green: 0.38, blue: 0.10)
    static let stopTop = Color(red: 0.90, green: 0.38, blue: 0.32)
    static let stopBottom = Color(red: 0.70, green: 0.15, blue: 0.12)
    static let meter = Color(red: 0.42, green: 0.80, blue: 0.40)
    static let cellBackground = Color(nsColor: .textBackgroundColor)
    static let cellBorder = Color(nsColor: .separatorColor)

    static let buttonWidth: CGFloat = 96
    static let rowHeight: CGFloat = 58
}

/// A green CrystalDiskMark-style test button ("All", "SEQ1M / Q8T1"); red while it can stop.
struct TestButtonStyle: ButtonStyle {
    var isStop = false
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        let top = isStop ? Theme.stopTop : Theme.buttonTop
        let bottom = isStop ? Theme.stopBottom : Theme.buttonBottom
        configuration.label
            .font(.system(size: 15, weight: .bold))
            .foregroundStyle(.white)
            .shadow(color: .black.opacity(0.35), radius: 0, x: 0, y: -1)
            .multilineTextAlignment(.center)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(
                RoundedRectangle(cornerRadius: 5)
                    .fill(LinearGradient(colors: [top, bottom], startPoint: .top, endPoint: .bottom))
            )
            .overlay(RoundedRectangle(cornerRadius: 5).strokeBorder(isStop ? Theme.stopBottom : Theme.buttonBorder, lineWidth: 1))
            .brightness(configuration.isPressed ? -0.12 : 0)
            .saturation(isEnabled ? 1 : 0.25)
            .opacity(isEnabled ? 1 : 0.6)
            .contentShape(Rectangle())
    }
}

/// One result cell: meter bar, large number and, while measuring, a thin run progress bar.
struct ValueCell: View {
    var measurement: Measurement?
    var unit: DisplayUnit
    var activeSince: Date?
    var measureSecs: Double

    /// Meter length on a logarithmic scale of MB/s: 1 MB/s is empty, 100,000 MB/s full.
    private var meterFraction: CGFloat {
        guard let m = measurement else { return 0 }
        let mbps = max(m.bytesPerSecond / 1e6, 1)
        return CGFloat(min(log10(mbps) / 5, 1))
    }

    var body: some View {
        ZStack(alignment: .leading) {
            RoundedRectangle(cornerRadius: 3).fill(Theme.cellBackground)
            GeometryReader { geo in
                Rectangle()
                    .fill(LinearGradient(colors: [Theme.meter.opacity(0.25), Theme.meter.opacity(0.55)],
                                         startPoint: .leading, endPoint: .trailing))
                    .frame(width: geo.size.width * meterFraction)
                    .animation(.easeOut(duration: 0.4), value: meterFraction)
            }
            .clipShape(RoundedRectangle(cornerRadius: 3))

            Text(measurement.map { unit.format($0) } ?? "0.00")
                .font(.system(size: 34, weight: .regular).monospacedDigit())
                .foregroundStyle(measurement == nil ? Color.secondary.opacity(0.5) : Color.primary)
                .lineLimit(1)
                .minimumScaleFactor(0.5)
                .frame(maxWidth: .infinity, alignment: .trailing)
                .padding(.horizontal, 10)

            if let since = activeSince {
                TimelineView(.animation(minimumInterval: 0.1)) { context in
                    let progress = min(context.date.timeIntervalSince(since) / max(measureSecs, 0.1), 1)
                    GeometryReader { geo in
                        VStack {
                            Spacer()
                            Rectangle()
                                .fill(Color.accentColor)
                                .frame(width: geo.size.width * progress, height: 3)
                        }
                    }
                }
                .clipShape(RoundedRectangle(cornerRadius: 3))
            }
        }
        .overlay(
            RoundedRectangle(cornerRadius: 3)
                .strokeBorder(activeSince != nil ? Color.accentColor : Theme.cellBorder,
                              lineWidth: activeSince != nil ? 2 : 1)
        )
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(measurement.map { "\(unit.format($0)) \(unit.label)" } ?? "No result")
    }
}
