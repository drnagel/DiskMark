import Foundation

/// History as CSV: one line per test and direction, for spreadsheets and scripts. Numbers use
/// a decimal point and column names stay in English, whatever the app's language.
enum HistoryCSV {
    static let header = [
        "date", "drive", "volume", "profile", "test_size_bytes", "runs", "test", "direction",
        "read_percent", "mb_per_s", "slowest_run_mb_per_s", "iops", "mean_us", "p50_us", "p99_us",
        "p99_9_us", "max_us", "start_celsius", "max_celsius", "throttled", "comment",
    ]

    static func text(_ entries: [HistoryEntry]) -> String {
        let dates = ISO8601DateFormatter()
        var lines = [header.joined(separator: ",")]
        for e in entries {
            for row in e.rows {
                for d in Direction.allCases {
                    guard let m = row.value(d) else { continue }
                    let slowest = m.slowestBytesPerSecond.flatMap { $0 > 0 ? $0 / 1e6 : nil }
                    let fields: [String] = [
                        dates.string(from: e.date), e.driveModel ?? "", e.volumeName, e.profile,
                        String(e.testSize), String(e.runs), row.name, d.rawValue,
                        d == .mix ? readPercent(e.mixLabel) : "",
                        number(m.bytesPerSecond / 1e6), number(slowest), number(m.iops),
                        number(m.meanLatencyUs), number(m.p50LatencyUs), number(m.p99LatencyUs),
                        number(m.p999LatencyUs), number(m.maxLatencyUs),
                        e.startTemperature.map(String.init) ?? "", e.maxTemperature.map(String.init) ?? "",
                        e.throttled ? "yes" : "no", e.comment,
                    ]
                    lines.append(fields.map(quoted).joined(separator: ","))
                }
            }
        }
        return lines.joined(separator: "\r\n") + "\r\n"
    }

    /// "R70%/W30%" → "70".
    private static func readPercent(_ label: String?) -> String {
        String((label ?? "").dropFirst().prefix { $0.isNumber })
    }

    private static func number(_ v: Double?) -> String {
        v.map { String(format: "%.3f", $0) } ?? ""
    }

    private static func quoted(_ s: String) -> String {
        // Unicode scalars, because Swift sees "\r\n" as a single character.
        let special = s.unicodeScalars.contains { ",\"\r\n".unicodeScalars.contains($0) }
        return special ? "\"" + s.replacingOccurrences(of: "\"", with: "\"\"") + "\"" : s
    }
}
