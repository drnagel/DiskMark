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
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }
}

/// Menus, following CrystalDiskMark: File (copy / save), Settings (test data, profile,
/// mode, times) and Help.
struct AppCommands: Commands {
    @ObservedObject var store: BenchmarkStore

    private var idle: Bool { store.running == nil }

    var body: some Commands {
        CommandGroup(replacing: .newItem) {}
        CommandGroup(replacing: .saveItem) {
            Button("Save Results...") { store.saveReport() }
                .keyboardShortcut("s")
                .disabled(!store.hasResults)
        }
        CommandGroup(after: .pasteboard) {
            Divider()
            Button("Copy Results") { store.copyReport() }
                .keyboardShortcut("c", modifiers: [.command, .shift])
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
