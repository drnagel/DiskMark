import AppKit
import Foundation

/// App language. "System" follows macOS (System Settings > General > Language & Region).
/// The choice is stored as this app's `AppleLanguages` preference, which macOS reads at
/// launch, so a change takes effect after a restart. The text report and the `diskmark`
/// command stay in English, like CrystalDiskMark's, so results can be compared anywhere.
enum AppLanguage: String, CaseIterable, Identifiable {
    case system, en, es

    var id: String { rawValue }

    /// Language names are shown in their own language, as in macOS.
    var label: String {
        switch self {
        case .system: return String(localized: "System")
        case .en: return "English"
        case .es: return "Español"
        }
    }

    static var current: AppLanguage {
        guard let list = UserDefaults.standard.persistentDomain(forName: Bundle.main.bundleIdentifier ?? "")?["AppleLanguages"] as? [String],
              let first = list.first else { return .system }
        return first.hasPrefix("es") ? .es : .en
    }

    func store() {
        if self == .system {
            UserDefaults.standard.removeObject(forKey: "AppleLanguages")
        } else {
            UserDefaults.standard.set([rawValue], forKey: "AppleLanguages")
        }
    }

    /// Asks whether to restart now so the new language is used.
    @MainActor
    static func offerRelaunch() {
        let alert = NSAlert()
        alert.messageText = String(localized: "Restart DiskMark to change the language?")
        alert.informativeText = String(localized: "Results in the window will be cleared. The history is kept.")
        alert.addButton(withTitle: String(localized: "Restart Now"))
        alert.addButton(withTitle: String(localized: "Later"))
        if alert.runModal() == .alertFirstButtonReturn {
            relaunch()
        }
    }

    /// Starts a new copy of the app and quits this one.
    @MainActor
    static func relaunch() {
        let path = Bundle.main.bundlePath
        let task = Process()
        task.executableURL = URL(fileURLWithPath: "/bin/sh")
        task.arguments = ["-c", "sleep 0.7; /usr/bin/open \"$0\"", path]
        try? task.run()
        NSApp.terminate(nil)
    }
}
