import AppKit
import SwiftUI

@main
struct DiskMarkApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @StateObject private var store = BenchmarkStore()

    var body: some Scene {
        Window("DiskMark", id: "main") {
            ContentView()
                .environmentObject(store)
        }
        .windowResizability(.contentSize)
        .commands { AppCommands(store: store) }

        Window("History", id: "history") {
            HistoryView(history: store.history)
                .environmentObject(store)
        }
        .defaultSize(width: 720, height: 560)
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }
}

/// Menus, following CrystalDiskMark: File (save text / image), Edit (copy), Settings (test
/// data, profile, mode, mix, times, language), Window (history) and Help.
struct AppCommands: Commands {
    @ObservedObject var store: BenchmarkStore
    @Environment(\.openWindow) private var openWindow

    private var idle: Bool { store.running == nil }

    var body: some Commands {
        CommandGroup(replacing: .newItem) {}
        CommandGroup(replacing: .saveItem) {
            Button("Save Results...") { store.saveReport() }
                .keyboardShortcut("s")
                .disabled(!store.hasResults)
            Button("Save Image...") { store.saveImage() }
                .keyboardShortcut("s", modifiers: [.command, .option])
                .disabled(!store.hasResults)
        }
        CommandGroup(after: .pasteboard) {
            Divider()
            Button("Copy Results") { store.copyReport() }
                .keyboardShortcut("c", modifiers: [.command, .shift])
                .disabled(!store.hasResults)
            Button("Copy Image") { store.copyImage() }
                .keyboardShortcut("c", modifiers: [.command, .option])
                .disabled(!store.hasResults)
        }
        CommandMenu("Settings") {
            Group {
                Picker("Test Data", selection: $store.data) {
                    ForEach(TestData.allCases) { Text($0.title).tag($0) }
                }
                Picker("Profile", selection: $store.profile) {
                    ForEach(Profile.allCases) { Text($0.title).tag($0) }
                }
                Toggle("NVMe SSD", isOn: $store.nvme)
                Picker("Mode", selection: $store.mode) {
                    ForEach(TestMode.allCases) { Text($0.title).tag($0) }
                }
                Menu("Mix") {
                    Toggle("Mix Test", isOn: $store.mixEnabled)
                    Divider()
                    Picker("Mix Ratio", selection: $store.mixRead) {
                        ForEach(MixRatio.choices, id: \.self) { Text(MixRatio.label($0)).tag($0) }
                    }
                    .pickerStyle(.inline)
                }
                Divider()
                Picker("Measure Time", selection: $store.measureSecs) {
                    ForEach(BenchmarkStore.measureChoices, id: \.self) { Text("\(Int($0)) sec").tag($0) }
                }
                Picker("Interval Time", selection: $store.intervalSecs) {
                    ForEach(BenchmarkStore.intervalChoices, id: \.self) { Text("\(Int($0)) sec").tag($0) }
                }
                Divider()
                Button("Clear Results") { store.clearResults() }
                Button("Refresh Volumes") { store.refreshVolumes() }
                    .keyboardShortcut("r")
            }
            .disabled(!idle)
            Divider()
            Picker("Language", selection: Binding(
                get: { AppLanguage.current },
                set: { choice in
                    guard choice != AppLanguage.current else { return }
                    choice.store()
                    AppLanguage.offerRelaunch()
                }
            )) {
                ForEach(AppLanguage.allCases) { Text($0.label).tag($0) }
            }
        }
        CommandGroup(before: .windowList) {
            Button("History") { openWindow(id: "history") }
                .keyboardShortcut("y")
            Divider()
        }
        CommandGroup(replacing: .help) {
            Button("DiskMark on GitHub") {
                if let url = URL(string: "https://github.com/drnagel/DiskMark") {
                    NSWorkspace.shared.open(url)
                }
            }
            Text("Core \(CoreBridge.coreVersion)")
        }
    }
}
