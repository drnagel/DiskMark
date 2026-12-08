import CDiskMark
import Foundation

/// Thin wrapper around the Rust core's C interface.
enum CoreBridge {
    enum BridgeError: LocalizedError {
        case core(String)
        case decoding(Error)

        var errorDescription: String? {
            switch self {
            case .core(let message): return message
            case .decoding(let error): return String(localized: "Could not read the core's response: \(error.localizedDescription)")
            }
        }
    }

    static let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.keyDecodingStrategy = .convertFromSnakeCase
        return d
    }()

    static let encoder: JSONEncoder = {
        let e = JSONEncoder()
        e.keyEncodingStrategy = .convertToSnakeCase
        return e
    }()

    /// Takes ownership of a string returned by the core.
    fileprivate static func take(_ pointer: UnsafeMutablePointer<CChar>?) -> Data {
        guard let pointer else { return Data() }
        defer { diskmark_string_free(pointer) }
        return Data(bytes: pointer, count: strlen(pointer))
    }

    static func volumes() throws -> [TestableVolume] {
        let data = take(diskmark_volumes_json())
        let envelope: VolumesEnvelope
        do {
            envelope = try decoder.decode(VolumesEnvelope.self, from: data)
        } catch {
            throw BridgeError.decoding(error)
        }
        if let message = envelope.error { throw BridgeError.core(message) }
        return envelope.volumes ?? []
    }

    static func profileTests(_ profile: Profile, nvme: Bool) -> [String] {
        let data = profile.rawValue.withCString { take(diskmark_profile_tests_json($0, nvme)) }
        return (try? JSONDecoder().decode([String].self, from: data)) ?? []
    }

    /// CrystalDiskMark-style text report for a (possibly combined) result.
    static func report(for result: BenchmarkResult) -> String {
        guard let json = try? encoder.encode(result),
              let string = String(data: json, encoding: .utf8) else { return "" }
        let data = string.withCString { take(diskmark_report($0)) }
        return String(decoding: data, as: UTF8.self)
    }

    /// The drive behind a volume device, or nil. Slow (about half a second): call it off the
    /// main thread.
    static func drive(device: String) -> DriveInfo? {
        let data = device.withCString { take(diskmark_drive_json($0)) }
        return try? decoder.decode(DriveInfo?.self, from: data)
    }

    /// Warnings for a benchmark of the volume at `mountPoint`. Runs pmset and tmutil: call it
    /// off the main thread.
    static func conditions(mountPoint: String) -> [Condition] {
        let data = mountPoint.withCString { take(diskmark_conditions_json($0)) }
        return (try? decoder.decode([Condition].self, from: data)) ?? []
    }

    static var coreVersion: String {
        String(cString: diskmark_core_version())
    }
}

/// One benchmark run. `run` blocks, so call it off the main thread; `cancel` may be called
/// from any thread.
final class BenchmarkRun: @unchecked Sendable {
    private let token: OpaquePointer

    init() {
        token = diskmark_cancel_token_new()
    }

    deinit {
        diskmark_cancel_token_free(token)
    }

    func cancel() {
        diskmark_cancel(token)
    }

    private final class EventSink {
        let handler: (CoreEvent) -> Void
        init(_ handler: @escaping (CoreEvent) -> Void) { self.handler = handler }
    }

    func run(request: RunRequest, targetDir: String, onEvent: @escaping (CoreEvent) -> Void) throws -> RunEnvelope {
        let requestData = try CoreBridge.encoder.encode(request)
        let requestJSON = String(decoding: requestData, as: UTF8.self)

        let sink = Unmanaged.passRetained(EventSink(onEvent))
        defer { sink.release() }
        let callback: diskmark_event_callback = { json, context in
            guard let json, let context else { return }
            let sink = Unmanaged<EventSink>.fromOpaque(context).takeUnretainedValue()
            let data = Data(bytes: json, count: strlen(json))
            if let event = try? CoreBridge.decoder.decode(CoreEvent.self, from: data) {
                sink.handler(event)
            }
        }

        let output = requestJSON.withCString { req in
            targetDir.withCString { dir in
                diskmark_run(req, dir, token, callback, sink.toOpaque())
            }
        }
        let data = CoreBridge.take(output)
        do {
            return try CoreBridge.decoder.decode(RunEnvelope.self, from: data)
        } catch {
            throw CoreBridge.BridgeError.decoding(error)
        }
    }
}
